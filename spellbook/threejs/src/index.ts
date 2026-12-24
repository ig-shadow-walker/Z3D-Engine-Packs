// The spellbook: a hundred spell effects in fifteen schools, each drawn with its own shaders and
// set by its own file (public/packs/spellbook/spells/<id>.spell.toml).
//
//   const spellbook = await Spellbook.create(game);
//   spellbook.cast({ spell: "featherfall", from: caster.position, to: point });
//
// A cast runs along the ground from `from` towards `to` (area spells land at `to`), on the floor
// at `from`'s height. A spell's code and shaders load the first time it's cast (or `warm`ed).
// Needs WebGPU (the renderer's WebGL2 fallback can't run these shaders).

import * as THREE from "three/webgpu";
import type { Game } from "../../z3d";
import { component } from "../../z3d";
import { Ability, type Context, type Phase } from "./ability";
import { CameraShake, ScreenFlash } from "./feel";
import { frame, fx } from "./frame";
import { LightPool } from "./lights";
import { SPELLS, type SpellId } from "./list";
import { GLOW_GAIN } from "./wesl";
import { BurstSystem } from "./effects/bursts";
import { DecalSystem } from "./effects/decals";
import { FissureSystem } from "./effects/fissures";
import { environment } from "./environment";
import { ParticleEngine } from "./particles";
import { randomState, seedState, useRandom } from "./random";
import { infos, readSpell, settings, type SpellInfo } from "./settings";
import { sceneHooks } from "./vfx/scene_hooks";

export { SCHOOLS, SPELLS, type SpellId } from "./list";
export { settings, type SpellInfo } from "./settings";

export interface CastOptions {
  spell: SpellId | string;
  /** Where it's cast from (its height is the floor the spell runs on). */
  from: THREE.Vector3;
  /** Where it's aimed. */
  to: THREE.Vector3;
  /** The same seed gives the same cast. */
  seed?: number;
  /** The caster's own object, for spells that echo it (mirage, echostep): they copy its meshes. */
  caster?: THREE.Object3D;
}

/** A cast's state (also on an object named Cast in the scene, for z3d's tools). */
export interface CastState {
  spell: string;
  phase: "loading" | Phase;
  age: number;
  /** 0 to 1 along its path. */
  u: number;
  /** Where its head (or centre) is now. */
  pos: THREE.Vector3;
  seed: number;
  /** Why it couldn't run, if it couldn't. */
  error: string | null;
}

interface Running {
  options: CastOptions;
  state: CastState;
  object: THREE.Object3D;
  ability: Ability | null;
  random: number;
}

type AbilityClass = new (element: string, ctx: Context) => Ability;

const CODE = import.meta.glob<{ default: AbilityClass }>("./abilities/*/*.ts");

export class Spellbook {
  /** Multipliers over every spell (speed, glow, particle counts, shake, flash…): 1 is as the files say. */
  readonly settings = settings.global;
  /** The most casts running at once: starting another ends the oldest. */
  maxCasts = 8;
  readonly ctx: Context;
  private readonly base = `${import.meta.env.BASE_URL}packs/spellbook/`;
  private readonly code = new Map<string, () => Promise<{ default: AbilityClass }>>();
  private readonly pools = new Map<string, Ability[]>();
  private readonly loading = new Map<string, Promise<boolean>>();
  private readonly casts: Running[] = [];
  private readonly root = new THREE.Group();
  private readonly _dir = new THREE.Vector3();

  private constructor(readonly game: Game) {
    this.root.name = "Spellbook";
    game.scene.add(this.root);
    for (const [path, load] of Object.entries(CODE)) this.code.set(path.slice(path.lastIndexOf("/") + 1, -3), load);
    this.ctx = {
      scene: this.root,
      camera: game.camera,
      particles: new ParticleEngine(this.root),
      lights: new LightPool(this.root),
      shake: new CameraShake(game.shake),
      flash: new ScreenFlash(this.root),
      bursts: new BurstSystem(this.root),
      decals: new DecalSystem(this.root),
      fissures: new FissureSystem(this.root),
      environment,
    };
    game.each((time) => this.tick(time.delta));
    game.beforeDraw(() => this.beforeDraw());
  }

  static async create(game: Game): Promise<Spellbook> {
    if (game.backend !== "webgpu") console.warn("The spellbook's shaders need WebGPU: its spells won't draw on the WebGL2 fallback.");
    return new Spellbook(game);
  }

  /** How bright glowing effects are against the scene (1: as authored). */
  get brightness(): number {
    return (fx.gain.value as number) * GLOW_GAIN;
  }
  set brightness(value: number) {
    fx.gain.value = value / GLOW_GAIN;
  }

  /** Every spell's id. */
  spells(): readonly string[] {
    return SPELLS;
  }

  /** A spell's name, school, range and the like (once it's been warmed or cast). */
  info(id: string): SpellInfo | undefined {
    return infos.get(id);
  }

  /** Loads a spell's file, code and shaders ahead of its first cast. False if it couldn't. */
  warm(id: string): Promise<boolean> {
    if (this.pools.has(id)) return Promise.resolve(true);
    const pending = this.loading.get(id);
    if (pending) return pending;
    const load = (async () => {
      const code = this.code.get(id);
      if (!code) throw new Error(SPELLS.includes(id as SpellId) ? `The spell ${id} has no three.js code in this pack yet.` : `There's no spell called ${id}.`);
      const url = `${this.base}spells/${id}.spell.toml`;
      const response = await fetch(url);
      if (!response.ok) throw new Error(`Couldn't load ${url} (${response.status}).`);
      readSpell(await response.text());
      const Type = (await code()).default;
      const first = new Type(id, this.ctx).init();
      first.group.visible = false;
      this.root.add(first.group);
      this.pools.set(id, [first]);
      (this.types ??= new Map()).set(id, Type);
      return true;
    })();
    const settled = load.catch((error: unknown) => {
      console.error(`Spellbook: ${error instanceof Error ? error.message : error}`);
      this.errors.set(id, error instanceof Error ? error.message : String(error));
      return false;
    }).finally(() => this.loading.delete(id));
    this.loading.set(id, settled);
    return settled;
  }

  private types: Map<string, AbilityClass> | null = null;
  private readonly errors = new Map<string, string>();

  /** Casts a spell. It starts once its code is in (at once if it was warmed). */
  cast(options: CastOptions): CastState {
    const object = new THREE.Object3D();
    object.name = "Cast";
    const seed = options.seed ?? Math.floor(this.game.random.next() * 1e6) + 1;
    const state = component<CastState>(object, "CastState", { spell: options.spell, phase: "loading", age: 0, u: 0, pos: options.from.clone(), seed, error: null });
    this.game.scene.add(object);
    this.casts.push({ options: { ...options, from: options.from.clone(), to: options.to.clone() }, state, object, ability: null, random: seedState(seed) });
    void this.warm(options.spell);
    return state;
  }

  /** Ends every cast now. */
  clear(): void {
    for (const cast of [...this.casts]) this.end(cast);
  }

  private acquire(id: string): Ability {
    const pool = this.pools.get(id)!;
    const free = pool.find((a) => !a.isActive && !this.casts.some((c) => c.ability === a));
    if (free) return free;
    const ability = new (this.types!.get(id)!)(id, this.ctx).init();
    this.root.add(ability.group);
    pool.push(ability);
    return ability;
  }

  private end(cast: Running): void {
    cast.ability?.destroy();
    cast.ability = null;
    cast.state.phase = "done";
    cast.object.parent?.remove(cast.object);
    const i = this.casts.indexOf(cast);
    if (i >= 0) this.casts.splice(i, 1);
  }

  private use(cast: Running): void {
    useRandom(cast.random);
    frame.castFloor = cast.ability?.floor ?? 0;
  }

  private tick(dt: number): void {
    const before = fx.time.value as number;
    fx.time.value = (before + dt) % 3600;
    frame.uDelta.value = dt;
    // The clock wrapped: particles' birth times no longer mean anything.
    if ((fx.time.value as number) < before) this.ctx.particles.reset();

    for (const cast of [...this.casts]) {
      if (!cast.ability) {
        const id = cast.options.spell;
        if (this.errors.has(id)) {
          cast.state.error = this.errors.get(id)!;
          this.end(cast);
          continue;
        }
        if (!this.pools.has(id)) continue;
        const running = this.casts.filter((c) => c.ability);
        if (running.length >= this.maxCasts) this.end(running[0]);
        const info = infos.get(id)!;
        const ability = this.acquire(id);
        cast.ability = ability;
        const { from, to } = cast.options;
        this._dir.set(to.x - from.x, 0, to.z - from.z);
        let distance = this._dir.length();
        if (distance < 1e-4) this._dir.set(0, 0, -1);
        distance = Math.min(Math.max(distance, info.minRange), info.range);
        this.use(cast);
        ability.floor = from.y;
        frame.castFloor = from.y;
        ability.caster = cast.options.caster ?? null;
        ability.spawn(from, this._dir, distance);
        cast.random = randomState();
      }
      const ability = cast.ability;
      this.use(cast);
      ability.update(dt);
      cast.random = randomState();
      cast.state.phase = ability.phase;
      cast.state.age = ability.age;
      cast.state.u = ability.u;
      cast.state.pos.set(ability.position.x, ability.position.y + ability.floor, ability.position.z);
      if (ability.isFinished) this.end(cast);
    }
    frame.castFloor = 0;
    this.ctx.decals.update(dt);
    this.ctx.fissures.update(dt);
    this.ctx.bursts.update(dt);
    this.ctx.lights.update(dt);
    this.ctx.flash.update(dt);
    sceneHooks.apply();
  }

  private readonly _sun = new THREE.Vector3();

  private beforeDraw(): void {
    this.ctx.particles.flush(fx.time.value as number);
    // The scene's sun, for shaders that shade by it themselves.
    let sun: THREE.DirectionalLight | null = null;
    for (const child of this.game.scene.children) {
      if ((child as THREE.DirectionalLight).isDirectionalLight && child.visible) {
        sun = child as THREE.DirectionalLight;
        break;
      }
    }
    if (sun) {
      this._sun.copy(sun.position).sub(sun.target.position);
      if (this._sun.lengthSq() > 1e-8) (fx.sunDir.value as THREE.Vector3).copy(this._sun.normalize());
      // In the engine's units (a three.js sun of 2.6 is the engine's 6000 lux: 0.6).
      (fx.sunColor.value as THREE.Vector3).set(sun.color.r, sun.color.g, sun.color.b).multiplyScalar(sun.intensity * 0.23);
    }
  }
}
