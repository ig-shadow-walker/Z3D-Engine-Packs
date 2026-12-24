// The elements pack for three.js games: elemental spells rebuilt from Ultra Elements (MIT, see the
// pack's LICENSE-ultra-elements). z3d copies this folder into a game as src/packs/elements/ and the
// spell files and baked noise into public/packs/elements/ (the same files the Z3D engine's version
// reads).
//
//   const elements = await Elements.create(game);
//   elements.target(dummy);                         // things spells strike
//   elements.cast({ spell: "lightning", form: "Thunderstrike", from: focus, to: point, target: dummy });

import * as THREE from "three/webgpu";
import { component, type Game } from "../../z3d";
import { Bolts } from "./bolts";
import { Debris } from "./debris";
import { FxShared } from "./fx";
import { GroundField } from "./ground";
import { Impacts } from "./impacts";
import { FluidVolumes } from "./fluid";
import { ParticleFluid } from "./water";
import { Metaballs } from "./metaballs";
import { Lens } from "./lens";
import { CameraKick, EffectLights } from "./lights";
import { kindFromTable, ParticlePool } from "./pool";
import { Shockwaves } from "./shocks";
import { Sigils } from "./sigils";
import { Fx, readSpell, settings, type CastCtx, type Phase, type Spell, type SpellFile, type SpellStatus, type Systems, type TargetInfo, type Timing } from "./spell";
import { makeSpell, SPELLS } from "./spells";
import { Spikes } from "./spikes";
import { parseToml } from "./toml";
import { Trails } from "./trails";
import { Volumes } from "./volumes";

export type { Phase, SpellStatus } from "./spell";
export { SPELLS } from "./spells";

export interface CastOptions {
  /** The spell's file name: "lightning", "fire", ... (`SPELLS`). */
  spell: string;
  /** One of its forms (empty or left out: the first). */
  form?: string;
  /** The caster's focus. */
  from: THREE.Vector3;
  /** Where it lands. */
  to: THREE.Vector3;
  /** What it strikes (marked with `elements.target`). */
  target?: THREE.Object3D;
  /** One of its presets. */
  preset?: string;
  /** The same seed casts the same spell (left out: from the game's random numbers). */
  seed?: number;
}

/** A cast's state, as z3d's tools see it (`z3d query CastState`). */
export interface CastState {
  spell: string;
  form: string;
  phase: Phase;
  t: number;
  age: number;
  seed: number;
  shape: string;
}

interface Running {
  options: CastOptions;
  file: SpellFile;
  spell: Spell;
  state: CastState;
  object: THREE.Object3D;
  data: unknown;
  pos: THREE.Vector3;
  vel: THREE.Vector3;
  travelled: number;
  /** Its phases' lengths, as the spell may have changed them. */
  durations: Timing;
}

export class Elements {
  readonly pool = new ParticlePool();
  readonly bolts: Bolts;
  readonly lights: EffectLights;
  readonly kick = new CameraKick();
  readonly shared: FxShared;
  readonly systems: Systems;
  private readonly files = new Map<string, SpellFile>();
  private readonly spells = new Map<string, Spell>();
  private readonly casts: Running[] = [];
  private readonly targets: THREE.Object3D[] = [];
  private readonly base = `${import.meta.env.BASE_URL}packs/elements/`;

  private constructor(readonly game: Game) {
    this.bolts = new Bolts(this.pool.brightness);
    this.lights = new EffectLights(game.scene);
    this.shared = new FxShared(this.pool.brightness, this.pool.noiseTexture);
    const scene = game.scene;
    const shared = this.shared;
    this.systems = {
      scene,
      shared,
      pool: this.pool,
      bolts: this.bolts,
      lights: this.lights,
      kick: this.kick,
      hitstop: (seconds) => game.clock.hitstop(seconds),
      shocks: new Shockwaves(scene, shared),
      trails: new Trails(scene, shared),
      ground: new GroundField(scene, shared),
      impacts: new Impacts(scene, shared),
      sigils: new Sigils(scene, shared),
      spikes: new Spikes(scene, shared),
      volumes: new Volumes(scene, shared),
      lens: new Lens(scene, shared),
      fluid: new FluidVolumes(scene, shared),
      water: new ParticleFluid(scene, shared),
      metaballs: new Metaballs(scene, shared),
    };
    this.systems.fluid.pool = this.pool;
    this.systems.water.pool = this.pool;
    this.systems.water.ground = this.systems.ground;
    scene.add(this.pool.glow, this.pool.media, this.bolts.cores, this.bolts.glows);
    this.systems.sigils.useLights(this.lights);
    this.pool.effectLights = this.lights;
    const debris = new Debris(scene, this.pool);
    game.each((time) => this.tick(time.delta, time.feelDelta));
    game.beforeDraw((camera) => {
      const height = game.renderer.domElement.height || innerHeight;
      this.pool.draw(camera, height, game.scene);
      debris.update();
      this.bolts.draw(camera, height);
      this.lights.update();
    });
  }

  /** Sets the pack up and loads its spell files and noise. */
  static async create(game: Game): Promise<Elements> {
    const elements = new Elements(game);
    await elements.shared.load(elements.base);
    for (const id of SPELLS) await elements.load(id);
    return elements;
  }

  /** How bright effects are against the scene (1: as authored, the original's units). */
  get brightness(): number {
    return this.pool.brightness.value as number;
  }
  set brightness(value: number) {
    this.pool.brightness.value = value;
  }

  /** Loads (or reloads, after changing it) a spell's file. */
  async load(id: string): Promise<void> {
    const url = `${this.base}spells/${id}.spell.toml`;
    const response = await fetch(url);
    if (!response.ok) throw new Error(`Couldn't load ${url} (${response.status}).`);
    const file = readSpell(parseToml(await response.text()));
    for (const [name, table] of Object.entries(file.kinds)) this.pool.register(`${file.id}.${name}`, kindFromTable(table));
    this.files.set(id, file);
    if (!this.spells.has(id)) {
      const spell = makeSpell(file, this.fx([], 1));
      if (spell) this.spells.set(id, spell);
    }
  }

  /** Marks something spells strike and chain between (`SpellTarget` for z3d's tools). */
  target(object: THREE.Object3D): void {
    component(object, "SpellTarget", {});
    if (!this.targets.includes(object)) this.targets.push(object);
  }

  /** Casts a spell; returns its state (also on an object named Cast, for z3d's tools). */
  cast(options: CastOptions): CastState {
    const file = this.files.get(options.spell);
    const spell = this.spells.get(options.spell);
    if (!file || !spell) throw new Error(`There's no spell called ${options.spell} (the pack has ${SPELLS.join(", ")}).`);
    const form = options.form || file.forms[0] || "";
    if (file.forms.length && !file.forms.includes(form)) throw new Error(`${file.name} has no form ${form} (it has ${file.forms.join(", ")}).`);
    const object = new THREE.Object3D();
    object.name = "Cast";
    const seed = options.seed ?? Math.floor(this.game.random.next() * 1e6) + 1;
    const shape = file.formShapes[form] ?? file.shape;
    const state = component<CastState>(object, "CastState", { spell: file.id, form, phase: "loading", t: 0, age: 0, seed, shape });
    this.game.scene.add(object);
    this.casts.push({ options, file, spell, state, object, data: spell.newCast(), pos: options.from.clone(), vel: new THREE.Vector3(), travelled: 0, durations: { ...file.timing } });
    return state;
  }

  private readonly _box = new THREE.Box3();
  private readonly _camera = new THREE.Vector3();

  private targetInfos(): TargetInfo[] {
    return this.targets.map((object) => {
      this._box.setFromObject(object);
      const pos = new THREE.Vector3();
      object.getWorldPosition(pos);
      return { object, pos: new THREE.Vector3(pos.x, Math.max(this._box.min.y, 0), pos.z), top: this._box.max.y };
    });
  }

  private fx(targets: TargetInfo[], rng: number): Fx {
    return new Fx(this.systems, this.game.camera.getWorldPosition(this._camera).clone(), targets, this.kick.strength < 0.5, rng >>> 0);
  }

  private tick(dt: number, feelDt: number): void {
    const targets = this.targetInfos();
    this.shared.time.value = ((this.shared.time.value as number) + dt) % 3600;
    let shake = 0;
    for (const cast of [...this.casts]) {
      const { file, spell } = cast;
      const s = settings(file, cast.options.preset ?? "");
      const fx = this.fx(targets, cast.state.seed ^ Math.floor(cast.state.age * 1000) ^ 0x51ed270b);
      const ctx: CastCtx = {
        form: cast.state.form,
        from: cast.options.from,
        to: cast.options.to,
        target: cast.options.target ? targets.findIndex((t) => t.object === cast.options.target) : null,
        seed: cast.state.seed,
        phase: cast.state.phase,
        t: cast.state.t,
        durations: cast.durations,
        shape: cast.state.shape,
        pos: cast.pos,
        vel: cast.vel,
        dir: cast.options.to.clone().sub(cast.options.from).normalize(),
        travelled: cast.travelled,
        age: cast.state.age,
      };
      if (ctx.target === -1) ctx.target = null;
      const enter = (p: Phase) => {
        ctx.phase = p;
        ctx.t = 0;
        spell.phase(s, fx, ctx, cast.data, p);
      };
      if (ctx.phase === "loading") enter("charge");
      else {
        ctx.t += dt;
        ctx.age += dt;
        let hit = false;
        if (ctx.phase === "charge") {
          ctx.pos.copy(ctx.from);
          if (ctx.t >= ctx.durations.charge) {
            enter("release");
            if (ctx.shape === "projectile") {
              const speed = typeof s.speed === "number" ? s.speed : (file.speed ?? 15);
              ctx.vel.copy(ctx.dir).multiplyScalar(speed);
              ctx.vel.y += file.lob ?? 0;
              enter("travel");
            } else if (ctx.shape === "beam") enter("travel");
            else {
              if (ctx.shape !== "self") ctx.pos.copy(ctx.to);
              enter("impact");
            }
          }
        } else if (ctx.phase === "travel") {
          if (ctx.shape === "projectile") hit = spell.travel ? spell.travel(s, fx, ctx, cast.data, dt) : fly(ctx, file, targets, dt);
          else hit = ctx.t >= ctx.durations.sustain;
        } else if (ctx.phase === "impact" && ctx.t >= ctx.durations.impact) enter("linger");
        else if (ctx.phase === "linger" && ctx.t >= ctx.durations.linger) enter("done");
        if (hit) enter("impact");
        else if (ctx.phase !== "done") spell.update(s, fx, ctx, cast.data, dt);
      }
      shake += fx.shake;
      cast.state.phase = ctx.phase;
      cast.state.t = ctx.t;
      cast.state.age = ctx.age;
      cast.travelled = ctx.travelled;
      if (ctx.phase === "done") {
        this.game.scene.remove(cast.object);
        this.casts.splice(this.casts.indexOf(cast), 1);
      }
    }
    for (const spell of this.spells.values()) {
      if (!spell.tick) continue;
      const fx = this.fx(targets, 0x7a1151ed);
      spell.tick(fx, dt);
      shake += fx.shake;
    }
    if (shake > 0) this.game.shake.add(shake);
    for (const t of this.targets) {
      const st = t.userData.SpellStatus as SpellStatus | undefined;
      if (st) {
        const k = Math.exp(-dt * 1.5);
        st.shock *= k;
        st.burn *= k;
        st.freeze *= k;
        st.wet *= k;
        st.corrupt *= k;
        st.dissolve *= k;
      }
    }
    this.pool.step(dt);
    const camera = this.game.camera;
    const sys = this.systems;
    for (const system of [sys.shocks, sys.trails, sys.ground, sys.impacts, sys.sigils, sys.spikes, sys.volumes, sys.lens, sys.fluid, sys.metaballs, sys.water]) system.update(dt, camera);
    this.kick.apply(this.game.renderer, camera, feelDt);
  }
}

const _d = new THREE.Vector3();

/** A projectile's straight (or lobbed) flight; true when it hits the floor, a target, or passes
 * where it was aimed. */
function fly(c: CastCtx, file: SpellFile, targets: TargetInfo[], dt: number): boolean {
  const lob = (file.lob ?? 0) !== 0;
  if (lob) c.vel.y -= 9.81 * dt;
  c.pos.addScaledVector(c.vel, dt);
  c.travelled += c.vel.length() * dt;
  const r = file.radius ?? 0.3;
  const struck =
    c.travelled > 1 &&
    (c.pos.y < r || targets.some((t) => Math.hypot(c.pos.x - t.pos.x, c.pos.z - t.pos.z) < 0.35 + r && c.pos.y > t.pos.y - r && c.pos.y < t.top + r));
  const passed = !lob && _d.subVectors(c.to, c.pos).dot(c.dir) <= 0;
  const late = c.t > c.durations.sustain;
  if (passed && !late) c.pos.copy(c.to);
  return struck || passed || late;
}
