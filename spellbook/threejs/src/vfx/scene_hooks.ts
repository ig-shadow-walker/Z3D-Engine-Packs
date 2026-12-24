// Scene hooks (the reference's vfx/SceneHooks.js): how a spell changes the world around it
// rather than only drawing in it. There are six: the key light, the grade, the ground's age, a
// hole in the world, gravity and disruption. A spell borrows one, writes to it every frame and
// gives it back; the last to borrow drives, and a hook nobody wrote to for a few frames is taken
// back.
//
//   this.sun = this.borrow(sceneHooks.acquire(Hook.KEY_LIGHT, this));
//   this.sun.aim(azimuth, elevation).tint(colour).brightness(4).blend(weight);   // every frame
//
// The reference's hooks reach into its own stage: its sun, its grading pass, its floor's
// material, its draw order. A game's stage isn't the pack's to change, so each hook keeps what
// it shows with things of the pack's own:
//
// - key light, grade: one screen-wide shape (hook_stage.wesl) that reads the picture of the
//   game's stage and gives it back relit (all but the sky) and regraded. The game's sun doesn't
//   move, so shadows keep their direction. Shapes that shade by the sun themselves can follow the borrowed one
//   through `keyLightUniforms()`.
// - age: a lit sheet over the floor (hook_age.wesl) with the same wear.
// - hole: a solid sphere in the background's colour (hook_hole.wesl).
// - gravity, disruption: numbers only, as in the reference: `gravityAt`, `disruptAt`, and
//   hook_fields.wesl for shaders.
//
// Points given to a hook are in cast space (the floor at 0); the floor's height is the
// borrowing spell's.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { environment } from "../environment";
import { frame, fx } from "../frame";
import { clamp, lerp, saturate } from "../math";
import { makeShape, type Shape } from "../wesl";
import { disruptBlock as _disrupt, gradeBlock as _grade, gravityBlock as _gravity, hookFieldsWesl, keyBlock as _key, neutraliseDisrupt, neutraliseGravity, neutraliseKey, smooth01 } from "./hook_fields";
import { acquireGroundQuad } from "./quads";
import ageWesl from "./hook_age.wesl?raw";
import holeWesl from "./hook_hole.wesl?raw";
import stageWesl from "./hook_stage.wesl?raw";

export { disruptUniforms, gradeUniforms, gravityUniforms, hookFieldsWesl, keyLightUniforms } from "./hook_fields";

/** The six hooks. */
export const Hook = Object.freeze({
  KEY_LIGHT: "keyLight",
  GRADE: "grade",
  AGE: "age",
  HOLE: "hole",
  GRAVITY: "gravity",
  DISRUPT: "disrupt",
} as const);
export type HookId = (typeof Hook)[keyof typeof Hook];

const HOOK_IDS: readonly HookId[] = Object.freeze([Hook.KEY_LIGHT, Hook.GRADE, Hook.AGE, Hook.HOLE, Hook.GRAVITY, Hook.DISRUPT]);

/** Frames a borrowed hook may go without a write before it's taken back. */
const LEASE_FRAMES = 8;

// The reference's own stage (its settings.environment and settings.post): what `brightness()`
// and the grade's numbers are measured against.
const STAGE_SUN_INTENSITY = 2.6;
const STAGE_SUN_COLOR = "#e8f3ff";
const STAGE_SATURATION = 1.08;
const STAGE_TEMPERATURE = -0.03;
const STAGE_LIFT = -0.008;
const STAGE_VIGNETTE = 0.52;
/** How much of a lit floor's light is the sun's (the rest is the sky's, which the key light hook
 * leaves alone): set by comparing Dawnbreak with the reference. */
const KEY_SHARE = 0.6;
/** Metres the aged sheet lies above the floor. */
const AGE_LIFT = 0.02;

const _dirBase = new THREE.Vector3();
const _dirWant = new THREE.Vector3();
const _dirOut = new THREE.Vector3();
const _colOut = new THREE.Color();
const _gain = new THREE.Vector3();

/** The direction a sun's light travels, from where the sun stands: azimuth around the stage,
 * elevation above the horizon, in radians. */
export function lightDirection(out: THREE.Vector3, azimuth: number, elevation: number): THREE.Vector3 {
  const cosE = Math.cos(elevation);
  out.set(-Math.cos(azimuth) * cosE, -Math.sin(elevation), -Math.sin(azimuth) * cosE);
  return out.normalize();
}

// The ageing field, for the aged ground's shape (and `ageAt`).
const _age = {
  uAgeField: new THREE.Vector4(0, 0, 0, 0),
  uAgeShape: new THREE.Vector4(0.35, 0, 0, 0),
  uAgeMix: new THREE.Vector4(0, 0, 0, 0),
  uAgeBleach: 0,
  uAgeRustColor: new THREE.Color("#7a3b1c"),
  uAgeDustColor: new THREE.Color("#8a8375"),
  uAgeMossColor: new THREE.Color("#3d5a20"),
  uAgeGrain: 1.4,
};

function neutraliseAge(): void {
  _age.uAgeField.set(0, 0, 0, 0);
  _age.uAgeShape.set(0.35, 0, 0, 0);
  _age.uAgeMix.set(0, 0, 0, 0);
  _age.uAgeBleach = 0;
}

// What the screen-wide stage shape does to the picture.
const _stage = {
  keyGain: new THREE.Vector3(1, 1, 1),
  /** What saturation is multiplied by, what's added to temperature and to lift. */
  grade: new THREE.Vector4(1, 0, 0, 0),
  /** The vignette before and now. */
  vignette: new THREE.Vector2(STAGE_VIGNETTE, STAGE_VIGNETTE),
};

// The grade as shapes drawn after the stage read it (hook_fields' gradeBlock).
function publishGrade(): void {
  const g = _stage.grade;
  const v = _stage.vignette;
  const held = Math.abs(g.x - 1) + Math.abs(g.y) + Math.abs(g.z) >= 1e-4 || Math.abs(v.x - v.y) >= 1e-4;
  _grade.uGradeMix.set(g.x, g.y, g.z, held ? 1 : 0);
  _grade.uGradeVignette.set(v.x, v.y, 0, 0);
}

function stageUntouched(): boolean {
  const k = _stage.keyGain;
  const g = _stage.grade;
  return Math.abs(k.x - 1) + Math.abs(k.y - 1) + Math.abs(k.z - 1) < 1e-4 && Math.abs(g.x - 1) + Math.abs(g.y) + Math.abs(g.z) < 1e-4 && Math.abs(_stage.vignette.x - _stage.vignette.y) < 1e-4;
}

/** A borrowed hook. Every write also keeps the hook (`hold`); writing through one that was
 * released or taken back does nothing. */
export class HookToken {
  serial = 0;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  owner: any = null;
  active = false;
  /** Whether this borrower is the one the world follows. */
  driving = false;
  seen = 0;
  hooks: SceneHooks | null = null;
  /** How much of the hook's effect shows, 0 to 1. */
  weight = 1;
  /** The height of the floor the borrower's cast stands on. */
  floor = 0;

  constructor(readonly hook: HookId) {
    this.reset();
  }

  reset(): void {
    this.weight = 1;
  }

  blend(weight: number): this {
    this.weight = weight;
    return this.hold();
  }

  /** Keeps the hook on a frame with nothing to say. */
  hold(): this {
    if (this.active && this.hooks) this.seen = this.hooks._frame;
    return this;
  }

  release(): void {
    this.hooks?._release(this, this.serial);
  }
}

export class KeyLightToken extends HookToken {
  azimuth = 0;
  elevation = 0;
  aimed = false;
  color!: THREE.Color;
  tinted = false;
  intensity = 1;
  lit = false;

  reset(): void {
    this.weight = 1;
    this.azimuth = 0;
    this.elevation = 0;
    this.aimed = false;
    this.color = this.color ?? new THREE.Color();
    this.color.setRGB(1, 1, 1);
    this.tinted = false;
    this.intensity = 1;
    this.lit = false;
  }

  /** Where the sun stands, in radians. Without it the direction is left alone. */
  aim(azimuth: number, elevation: number): this {
    this.azimuth = azimuth;
    this.elevation = elevation;
    this.aimed = true;
    return this.hold();
  }

  tint(color: THREE.Color | string): this {
    if (typeof color === "string") this.color.copy(getColor(color));
    else if (color) this.color.copy(color);
    this.tinted = true;
    return this.hold();
  }

  /** The sun's strength, where the reference's stage sun is 2.6. */
  brightness(intensity: number): this {
    this.intensity = intensity;
    this.lit = true;
    return this.hold();
  }
}

export class GradeToken extends HookToken {
  saturation = 1;
  hasSaturation = false;
  temperature = 0;
  hasTemperature = false;
  lift = 0;
  hasLift = false;
  vignette = 0;
  hasVignette = false;

  reset(): void {
    this.weight = 1;
    this.saturation = 1;
    this.hasSaturation = false;
    this.temperature = 0;
    this.hasTemperature = false;
    this.lift = 0;
    this.hasLift = false;
    this.vignette = 0;
    this.hasVignette = false;
  }

  /** 0 is monochrome; the reference's stage stands at 1.08. */
  saturate(value: number): this {
    this.saturation = value;
    this.hasSaturation = true;
    return this.hold();
  }

  /** Above 0 warm, below cool. */
  temper(value: number): this {
    this.temperature = value;
    this.hasTemperature = true;
    return this.hold();
  }

  /** The black level: below 0 crushes. */
  raise(value: number): this {
    this.lift = value;
    this.hasLift = true;
    return this.hold();
  }

  /** How much darker the corners are, 0 to 1. */
  darken(value: number): this {
    this.vignette = value;
    this.hasVignette = true;
    return this.hold();
  }
}

class PlacedToken extends HookToken {
  centre!: THREE.Vector3;

  at(x: number, y: number, z: number): this {
    this.centre.set(x, y, z);
    return this.hold();
  }

  atPoint(point: THREE.Vector3): this {
    this.centre.copy(point);
    return this.hold();
  }
}

export class AgeToken extends PlacedToken {
  radius = 0;
  edge = 0.35;
  amount = 0;
  inner = 0;
  rust = 0;
  dust = 0;
  moss = 0;
  pit = 0;
  bleach = 0;
  grain = 1.4;
  rustColor!: THREE.Color;
  dustColor!: THREE.Color;
  mossColor!: THREE.Color;

  reset(): void {
    this.weight = 1;
    this.centre = this.centre ?? new THREE.Vector3();
    this.centre.set(0, 0, 0);
    this.radius = 0;
    this.edge = 0.35;
    this.amount = 0;
    this.inner = 0;
    this.rust = 0;
    this.dust = 0;
    this.moss = 0;
    this.pit = 0;
    this.bleach = 0;
    this.grain = 1.4;
    this.rustColor = this.rustColor ?? new THREE.Color();
    this.dustColor = this.dustColor ?? new THREE.Color();
    this.mossColor = this.mossColor ?? new THREE.Color();
    this.rustColor.set("#7a3b1c");
    this.dustColor.set("#8a8375");
    this.mossColor.set("#3d5a20");
  }

  /** The disc: its radius, its edge's softness (a share of the radius), its strength and the
   * share of the radius left untouched in the middle. */
  field(radius: number, edge: number, amount: number, inner = 0): this {
    this.radius = radius;
    this.edge = edge;
    this.amount = amount;
    this.inner = inner;
    return this.hold();
  }

  wear(rust: number, dust: number, moss: number, pit: number, bleach: number): this {
    this.rust = rust;
    this.dust = dust;
    this.moss = moss;
    this.pit = pit;
    this.bleach = bleach;
    return this.hold();
  }

  /** The patches' size in metres. */
  scale(metres: number): this {
    this.grain = metres;
    return this.hold();
  }

  colours(rust?: THREE.Color | string, dust?: THREE.Color | string, moss?: THREE.Color | string): this {
    if (rust) this.rustColor.copy(typeof rust === "string" ? getColor(rust) : rust);
    if (dust) this.dustColor.copy(typeof dust === "string" ? getColor(dust) : dust);
    if (moss) this.mossColor.copy(typeof moss === "string" ? getColor(moss) : moss);
    return this.hold();
  }
}

export class HoleToken extends PlacedToken {
  radius = 0;
  squash = 1;

  reset(): void {
    this.weight = 1;
    this.centre = this.centre ?? new THREE.Vector3();
    this.centre.set(0, 0, 0);
    this.radius = 0;
    this.squash = 1;
  }

  /** The sphere's radius, and its height as a share of its width. */
  size(radius: number, squash = 1): this {
    this.radius = radius;
    this.squash = squash;
    return this.hold();
  }
}

export class GravityToken extends PlacedToken {
  radius = 0;
  edge = 0.25;
  inside = 1;
  outside = 1;

  reset(): void {
    this.weight = 1;
    this.centre = this.centre ?? new THREE.Vector3();
    this.centre.set(0, 0, 0);
    this.radius = 0;
    this.edge = 0.25;
    this.inside = 1;
    this.outside = 1;
  }

  well(radius: number, edge = 0.25): this {
    this.radius = radius;
    this.edge = edge;
    return this.hold();
  }

  /** Gravity's scale inside the well and outside it. */
  scale(inside: number, outside = 1): this {
    this.inside = inside;
    this.outside = outside;
    return this.hold();
  }
}

export class DisruptToken extends PlacedToken {
  radius = 0;
  edge = 0.35;
  drain = 0;
  fracture = 0;
  dim = 0;
  grain = 6;

  reset(): void {
    this.weight = 1;
    this.centre = this.centre ?? new THREE.Vector3();
    this.centre.set(0, 0, 0);
    this.radius = 0;
    this.edge = 0.35;
    this.drain = 0;
    this.fracture = 0;
    this.dim = 0;
    this.grain = 6;
  }

  region(radius: number, edge = 0.35): this {
    this.radius = radius;
    this.edge = edge;
    return this.hold();
  }

  /** How much colour is drained, how much breaks into shards and how much is dimmed, 0 to 1. */
  power(drain: number, fracture: number, dim: number): this {
    this.drain = drain;
    this.fracture = fracture;
    this.dim = dim;
    return this.hold();
  }

  /** A shard's size in pixels. */
  shardSize(pixels: number): this {
    this.grain = pixels;
    return this.hold();
  }
}

interface TokenTypes {
  keyLight: KeyLightToken;
  grade: GradeToken;
  age: AgeToken;
  hole: HoleToken;
  gravity: GravityToken;
  disrupt: DisruptToken;
}

const TOKEN_TYPES: { [K in HookId]: new (hook: HookId) => TokenTypes[K] } = {
  keyLight: KeyLightToken,
  grade: GradeToken,
  age: AgeToken,
  hole: HoleToken,
  gravity: GravityToken,
  disrupt: DisruptToken,
};

/** The ledger of borrowed hooks, and what they publish. */
export class SceneHooks {
  private readonly _stacks = new Map<HookId, HookToken[]>();
  private readonly _owned = new Map<HookId, WeakMap<object, HookToken>>();
  private _held = 0;
  _frame = 0;
  private readonly _warned = new Set<string>();
  private _scene: THREE.Object3D | null = null;
  private _camera: THREE.PerspectiveCamera | null = null;
  private _stageShape: Shape | null = null;
  private _holeShape: Shape | null = null;
  private _ageShape: Shape | null = null;
  readonly stats = { acquired: 0, released: 0, reclaimed: 0, applies: 0 };

  constructor() {
    for (const id of HOOK_IDS) {
      this._stacks.set(id, []);
      this._owned.set(id, new WeakMap());
    }
  }

  /** Where the hooks' own shapes are drawn: the game's scene. A spell's first `acquire` does
   * this by itself. */
  install(world: { scene?: THREE.Object3D | null; camera?: THREE.PerspectiveCamera | null } = {}): this {
    this._scene = world.scene ?? null;
    this._camera = world.camera ?? null;
    return this;
  }

  uninstall(): this {
    return this.dispose();
  }

  /** The reference lists a material's hook numbers for its editor here; there is nothing to do. */
  observe<T>(material: T): T {
    return material;
  }

  /** Borrows a hook for `owner` (the spell). The newest borrower drives; borrowing again while
   * still holding gives the same token back. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  acquire<K extends HookId>(hook: K, owner: any = null): TokenTypes[K] {
    const stack = this._stacks.get(hook);
    if (!stack) throw new Error(`[SceneHooks] no such hook: ${String(hook)}`);
    if (!this._scene && owner?.ctx?.scene) this.install({ scene: owner.ctx.scene, camera: owner.ctx.camera });

    const store = this._owned.get(hook)!;
    const mine = owner ? store.get(owner) : null;
    if (mine && mine.active) return mine.hold() as TokenTypes[K];

    const token = (mine ?? new TOKEN_TYPES[hook](hook)) as TokenTypes[K];
    if (owner && !mine) store.set(owner, token);

    token.reset();
    token.hooks = this;
    token.owner = owner;
    token.floor = typeof owner?.floor === "number" ? owner.floor : frame.castFloor;
    token.active = true;
    token.serial++;
    token.seen = this._frame;

    if (stack.length === 0) this._held++;
    for (const other of stack) other.driving = false;
    stack.push(token);
    token.driving = true;

    this.stats.acquired++;
    return token;
  }

  isHeld(hook: HookId): boolean {
    return (this._stacks.get(hook)?.length ?? 0) > 0;
  }

  driver<K extends HookId>(hook: K): TokenTypes[K] | null {
    const stack = this._stacks.get(hook);
    return stack && stack.length ? (stack[stack.length - 1] as TokenTypes[K]) : null;
  }

  /** How many hooks are borrowed. */
  get heldCount(): number {
    return this._held;
  }

  /** Gives back everything `owner` holds; how many hooks that was. */
  reclaim(owner: unknown): number {
    let n = 0;
    for (const id of HOOK_IDS) {
      const stack = this._stacks.get(id)!;
      for (let i = stack.length - 1; i >= 0; i--) {
        if (stack[i].owner === owner) {
          this._release(stack[i], stack[i].serial);
          n++;
        }
      }
    }
    return n;
  }

  releaseAll(): this {
    for (const id of HOOK_IDS) {
      const stack = this._stacks.get(id)!;
      for (let i = stack.length - 1; i >= 0; i--) this._release(stack[i], stack[i].serial);
    }
    return this;
  }

  _release(token: HookToken, serial: number): boolean {
    if (!token || !token.active || token.serial !== serial) return false;
    const stack = this._stacks.get(token.hook)!;
    const at = stack.indexOf(token);
    if (at >= 0) stack.splice(at, 1);

    token.active = false;
    token.driving = false;
    token.owner = null;
    token.hooks = null;

    if (stack.length === 0) {
      this._held = Math.max(0, this._held - 1);
      this._restore(token.hook);
    } else {
      stack[stack.length - 1].driving = true;
    }
    this.stats.released++;
    return true;
  }

  // A hook nobody holds goes back to leaving the world alone.
  private _restore(hook: HookId): void {
    switch (hook) {
      case Hook.KEY_LIGHT:
        neutraliseKey();
        _stage.keyGain.set(1, 1, 1);
        this._drawStage();
        break;
      case Hook.GRADE:
        _stage.grade.set(1, 0, 0, 0);
        _stage.vignette.set(STAGE_VIGNETTE, STAGE_VIGNETTE);
        publishGrade();
        this._drawStage();
        break;
      case Hook.AGE:
        neutraliseAge();
        if (this._ageShape) this._ageShape.mesh.visible = false;
        break;
      case Hook.HOLE:
        if (this._holeShape) this._holeShape.mesh.visible = false;
        break;
      case Hook.GRAVITY:
        neutraliseGravity();
        break;
      case Hook.DISRUPT:
        neutraliseDisrupt();
        break;
      default:
        break;
    }
  }

  /** Works out what every held hook's driver asks for and shows it. The spellbook runs it once
   * a frame, after the casts; a spell that reads `gravityAt`, `disruptAt` or `ageAt` straight
   * after writing may run it too. */
  apply(): void {
    if (this._held === 0) return;
    this._frame++;
    this.stats.applies++;

    this._sweep();
    if (this._held === 0) return;

    if (this.isHeld(Hook.KEY_LIGHT)) this._applyKeyLight(this.driver(Hook.KEY_LIGHT));
    if (this.isHeld(Hook.GRADE)) this._applyGrade(this.driver(Hook.GRADE));
    if (this.isHeld(Hook.AGE)) this._applyAge(this.driver(Hook.AGE));
    if (this.isHeld(Hook.HOLE)) this._applyHole(this.driver(Hook.HOLE));
    if (this.isHeld(Hook.GRAVITY)) this._applyGravity(this.driver(Hook.GRAVITY));
    if (this.isHeld(Hook.DISRUPT)) this._applyDisrupt(this.driver(Hook.DISRUPT));
    this._drawStage();
  }

  // Takes back hooks nobody wrote to for a while.
  private _sweep(): void {
    for (const id of HOOK_IDS) {
      const stack = this._stacks.get(id)!;
      for (let i = stack.length - 1; i >= 0; i--) {
        const token = stack[i];
        if (this._frame - token.seen <= LEASE_FRAMES) continue;
        const name = token.owner?.id ?? token.owner?.constructor?.name ?? "an anonymous owner";
        const key = `${id}:${name}`;
        if (!this._warned.has(key)) {
          this._warned.add(key);
          console.warn(`[SceneHooks] reclaimed '${id}' from ${name}: no write for ${LEASE_FRAMES} frames. Call token.hold() on a frame with nothing to say, or token.release() when done.`);
        }
        this._release(token, token.serial);
        this.stats.reclaimed++;
      }
    }
  }

  /** The direction the game's own sun's light travels (the reference's
   * `lightDirection(sunAzimuth, sunElevation)` of its stage): where the key light blends from. */
  sunDirection(out: THREE.Vector3): THREE.Vector3 {
    return out.copy(fx.sunDir.value as THREE.Vector3).negate().normalize();
  }

  private _applyKeyLight(token: KeyLightToken | null): void {
    if (!token) return;
    const w = saturate(token.weight);

    this.sunDirection(_dirBase);
    if (token.aimed) {
      lightDirection(_dirWant, token.azimuth, token.elevation);
      _dirOut.copy(_dirBase).lerp(_dirWant, w);
      if (_dirOut.lengthSq() < 1e-8) _dirOut.copy(_dirWant);
      _dirOut.normalize();
    } else {
      _dirOut.copy(_dirBase);
    }
    _key.uKeyDir.set(-_dirOut.x, -_dirOut.y, -_dirOut.z, token.aimed ? 1 : 0);

    _gain.set(1, 1, 1);
    if (token.tinted) {
      const stage = getColor(STAGE_SUN_COLOR);
      _colOut.copy(stage).lerp(token.color, w);
      _gain.set(_colOut.r / stage.r, _colOut.g / stage.g, _colOut.b / stage.b);
    }
    if (token.lit) _gain.multiplyScalar(lerp(STAGE_SUN_INTENSITY, token.intensity, w) / STAGE_SUN_INTENSITY);
    _key.uKeyColor.set(_gain.x, _gain.y, _gain.z, 1);
    // A floor takes less light from a lower sun.
    const facing = token.aimed ? Math.max(-_dirOut.y, 0) / Math.max(-_dirBase.y, 0.05) : 1;
    _stage.keyGain.set(1 + KEY_SHARE * (_gain.x * facing - 1), 1 + KEY_SHARE * (_gain.y * facing - 1), 1 + KEY_SHARE * (_gain.z * facing - 1));
  }

  private _applyGrade(token: GradeToken | null): void {
    if (!token) return;
    const w = saturate(token.weight);
    _stage.grade.set(1, 0, 0, 0);
    _stage.vignette.set(STAGE_VIGNETTE, STAGE_VIGNETTE);
    if (token.hasSaturation) _stage.grade.x = lerp(STAGE_SATURATION, token.saturation, w) / STAGE_SATURATION;
    if (token.hasTemperature) _stage.grade.y = lerp(STAGE_TEMPERATURE, token.temperature, w) - STAGE_TEMPERATURE;
    if (token.hasLift) _stage.grade.z = lerp(STAGE_LIFT, token.lift, w) - STAGE_LIFT;
    if (token.hasVignette) _stage.vignette.y = lerp(STAGE_VIGNETTE, token.vignette, w);
    publishGrade();
  }

  private _applyAge(token: AgeToken | null): void {
    if (!token) return;
    const w = saturate(token.weight);
    _age.uAgeField.set(token.centre.x, token.centre.y + token.floor, token.centre.z, Math.max(0, token.radius));
    _age.uAgeShape.set(clamp(token.edge, 0.001, 1), saturate(token.amount) * w, clamp(token.inner, 0, 0.999), 0);
    _age.uAgeMix.set(saturate(token.rust), saturate(token.dust), saturate(token.moss), saturate(token.pit));
    _age.uAgeBleach = saturate(token.bleach);
    _age.uAgeGrain = Math.max(0.05, token.grain);
    _age.uAgeRustColor.copy(token.rustColor);
    _age.uAgeDustColor.copy(token.dustColor);
    _age.uAgeMossColor.copy(token.mossColor);

    const shown = _age.uAgeField.w > 0 && _age.uAgeShape.y > 0;
    if (!shown && !this._ageShape) return;
    const shape = this._ensureAge();
    if (!shape) return;
    shape.mesh.visible = shown;
    shape.u.uBleach.value = _age.uAgeBleach;
    shape.u.uGrain.value = _age.uAgeGrain;
  }

  private _ensureAge(): Shape | null {
    if (this._ageShape) return this._ageShape;
    if (!this._scene) return null;
    // The vectors and colours are the field's own, so the shape follows them.
    const shape = makeShape(fx, {
      name: "Scene hooks aged ground",
      source: ageWesl,
      geometry: acquireGroundQuad(),
      blend: "blend",
      lit: true,
      includes: [hookFieldsWesl],
      uniforms: { uField: _age.uAgeField, uForm: _age.uAgeShape, uWear: _age.uAgeMix, uBleach: 0, uGrain: 1.4, uLift: AGE_LIFT, uRustColor: _age.uAgeRustColor, uDustColor: _age.uAgeDustColor, uMossColor: _age.uAgeMossColor },
    });
    shape.mesh.visible = false;
    this._scene.add(shape.mesh);
    this._ageShape = shape;
    return shape;
  }

  private _applyHole(token: HoleToken | null): void {
    if (!token) return;
    const r = Math.max(0, token.radius) * saturate(token.weight);
    if (r <= 1e-4 && !this._holeShape) return;
    const shape = this._ensureHole();
    if (!shape) return;
    const mesh = shape.mesh;
    mesh.visible = r > 1e-4;
    if (!mesh.visible) return;
    mesh.position.set(token.centre.x, token.centre.y + token.floor, token.centre.z);
    mesh.scale.set(r, r * Math.max(0.01, token.squash), r);
    mesh.updateMatrix();
    // What shows through a hole: the game's background colour.
    const background = (this._scene as THREE.Scene | null)?.background as THREE.Color | null | undefined;
    (shape.u.uColor.value as THREE.Color).copy(background?.isColor ? background : environment.backgroundColor);
  }

  private _ensureHole(): Shape | null {
    if (this._holeShape) return this._holeShape;
    if (!this._scene) return null;
    const shape = makeShape(fx, { name: "Scene hooks hole", source: holeWesl, geometry: new THREE.SphereGeometry(1, 32, 16), blend: "opaque", uniforms: { uColor: new THREE.Color(0, 0, 0) } });
    const mesh = shape.mesh;
    mesh.renderOrder = -1000;
    mesh.castShadow = false;
    mesh.receiveShadow = false;
    mesh.matrixAutoUpdate = false;
    mesh.visible = false;
    this._scene.add(mesh);
    this._holeShape = shape;
    return shape;
  }

  private _applyGravity(token: GravityToken | null): void {
    if (!token) return;
    const w = saturate(token.weight);
    _gravity.uGravityWell.set(token.centre.x, token.centre.y + token.floor, token.centre.z, Math.max(0, token.radius));
    _gravity.uGravityMix.set(lerp(token.outside, token.inside, w), token.outside, clamp(token.edge, 0.001, 1), 0);
  }

  private _applyDisrupt(token: DisruptToken | null): void {
    if (!token) return;
    const w = saturate(token.weight);
    _disrupt.uDisruptRegion.set(token.centre.x, token.centre.y + token.floor, token.centre.z, Math.max(0, token.radius));
    _disrupt.uDisruptPower.set(saturate(token.drain) * w, saturate(token.fracture) * w, saturate(token.dim) * w, clamp(token.edge, 0.001, 1));
    _disrupt.uDisruptShard.x = Math.max(1, token.grain);
  }

  // The stage's wash: before every other effect, over the opaque scene.
  private _drawStage(): void {
    const shown = !stageUntouched();
    if (!shown && !this._stageShape) return;
    if (!this._stageShape) {
      if (!this._scene) return;
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array([-1, -1, 0, 3, -1, 0, -1, 3, 0]), 3));
      geometry.setAttribute("fx0", new THREE.BufferAttribute(new Float32Array(12), 4));
      // The vectors are the stage's own, so the shape follows them.
      this._stageShape = makeShape(fx, { name: "Scene hooks stage", source: stageWesl, includes: [hookFieldsWesl], geometry, blend: "refract", depthTest: false, readsDepth: true, uniforms: { uKeyGain: _stage.keyGain, uGrade: _stage.grade, uVignette: _stage.vignette, uSky: 1e9 } });
      this._stageShape.mesh.renderOrder = -1000;
      this._scene.add(this._stageShape.mesh);
    }
    this._stageShape.mesh.visible = shown;
    // An empty pixel's depth reads as the camera's far distance: the sky, which the key light
    // doesn't light.
    if (this._camera) this._stageShape.u.uSky.value = this._camera.far * 0.999;
  }

  /** Gravity's scale at a point of the running cast's space: 1 outside every well. */
  gravityAt(x: number, y: number, z: number): number {
    const well = _gravity.uGravityWell;
    if (well.w <= 0) return 1;
    const mix = _gravity.uGravityMix;
    const edge = clamp(mix.z, 0.001, 1);
    const d = Math.hypot(x - well.x, y + frame.castFloor - well.y, z - well.z);
    const k = 1 - smooth01(well.w * (1 - edge), well.w, d);
    return mix.y + (mix.x - mix.y) * k;
  }

  /** 0..1: how far inside the disrupted region a point of the running cast's space is. */
  disruptAt(x: number, y: number, z: number): number {
    const region = _disrupt.uDisruptRegion;
    if (region.w <= 0) return 0;
    const edge = clamp(_disrupt.uDisruptPower.w, 0.001, 1);
    const d = Math.hypot(x - region.x, y + frame.castFloor - region.y, z - region.z);
    return 1 - smooth01(region.w * (1 - edge), region.w, d);
  }

  /** 0..1: how aged the ground is at (x, z). */
  ageAt(x: number, z: number): number {
    const f = _age.uAgeField;
    if (f.w <= 0) return 0;
    const shape = _age.uAgeShape;
    const d = Math.hypot(x - f.x, z - f.z);
    const edge = clamp(shape.x, 0.001, 1);
    const inner = clamp(shape.z, 0, 0.999) * f.w;
    const rise = smooth01(inner * (1 - edge), inner + 1e-3, d);
    const fall = 1 - smooth01(f.w * (1 - edge), f.w, d);
    return rise * fall * saturate(shape.y);
  }

  /** Who holds what, newest last. */
  describe(): string {
    const parts: string[] = [];
    for (const id of HOOK_IDS) {
      const stack = this._stacks.get(id)!;
      if (!stack.length) continue;
      const names = stack.map((t) => t.owner?.id ?? t.owner?.constructor?.name ?? "?");
      parts.push(`${id}[${names.join(" < ")}]`);
    }
    return parts.length ? parts.join(" ") : "nothing held";
  }

  dispose(): this {
    this.releaseAll();
    for (const shape of [this._stageShape, this._holeShape, this._ageShape]) {
      if (!shape) continue;
      shape.mesh.parent?.remove(shape.mesh);
      shape.material.dispose();
    }
    this._holeShape?.mesh.geometry.dispose();
    this._stageShape?.mesh.geometry.dispose();
    this._stageShape = null;
    this._holeShape = null;
    this._ageShape = null;
    this._scene = null;
    this._camera = null;
    return this;
  }
}

/** The spellbook's ledger. There is one world, so there is one of these. */
export const sceneHooks = new SceneHooks();
