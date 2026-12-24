// Spells in three.js games: their files (public/packs/elements/spells/<id>.spell.toml, shared
// with the Z3D engine's version of the pack), casting them, and what spells strike.

import * as THREE from "three/webgpu";
import { component } from "../../z3d";
import type { Bolts } from "./bolts";
import type { FxShared } from "./fx";
import type { GroundField } from "./ground";
import type { Impacts } from "./impacts";
import type { FluidVolumes } from "./fluid";
import type { ParticleFluid } from "./water";
import type { Metaballs } from "./metaballs";
import type { Lens } from "./lens";
import type { CameraKick, EffectLights } from "./lights";
import { pcg } from "./noise";
import type { ParticlePool } from "./pool";
import type { Shockwaves } from "./shocks";
import type { Sigils } from "./sigils";
import type { Spikes } from "./spikes";
import type { Table, Value } from "./toml";
import type { Trails } from "./trails";
import type { Volumes } from "./volumes";

export type Phase = "loading" | "charge" | "release" | "travel" | "impact" | "linger" | "done";

export interface Timing {
  charge: number;
  impact: number;
  linger: number;
  sustain: number;
}

export interface SpellFile {
  id: string;
  name: string;
  element: string;
  forms: string[];
  shape: string;
  timing: Timing;
  params: Table;
  ranges: Table;
  presets: Record<string, Table>;
  kinds: Record<string, Table>;
  /** Projectiles: metres a second (a `speed` setting wins). */
  speed?: number;
  /** Projectiles: how close to the floor or a target counts as a hit. */
  radius?: number;
  /** Lobbed projectiles: their first upward speed. */
  lob?: number;
  /** Forms with a shape of their own. */
  formShapes: Record<string, string>;
}

export function readSpell(table: Table): SpellFile {
  const t = (table.timing ?? {}) as Table;
  return {
    id: String(table.id),
    name: String(table.name),
    element: String(table.element ?? ""),
    forms: ((table.forms ?? []) as Value[]).map(String),
    shape: String(table.shape),
    timing: { charge: Number(t.charge ?? 0.5), impact: Number(t.impact ?? 0.2), linger: Number(t.linger ?? 2), sustain: Number(t.sustain ?? 4) },
    params: (table.params ?? {}) as Table,
    ranges: (table.ranges ?? {}) as Table,
    presets: (table.presets ?? {}) as Record<string, Table>,
    kinds: (table.kinds ?? {}) as Record<string, Table>,
    speed: typeof table.speed === "number" ? table.speed : undefined,
    radius: typeof table.radius === "number" ? table.radius : undefined,
    lob: typeof table.lob === "number" ? table.lob : undefined,
    formShapes: (table.form_shapes ?? {}) as Record<string, string>,
  };
}

/** A spell's settings with `preset` laid over them. */
export function settings(file: SpellFile, preset: string): Table {
  return { ...file.params, ...(file.presets[preset] ?? {}) };
}

export function number(s: Table, key: string, fallback: number): number {
  const v = s[key];
  return typeof v === "number" ? v : fallback;
}

export function colour(s: Table, key: string, fallback: string): THREE.Color {
  const v = s[key];
  return new THREE.Color(typeof v === "string" ? v : fallback);
}

/** One target as spells see it: its base on the floor, and its crown's height. */
export interface TargetInfo {
  object: THREE.Object3D;
  pos: THREE.Vector3;
  top: number;
}

export interface SpellStatus {
  shock: number;
  burn: number;
  freeze: number;
  wet: number;
  corrupt: number;
  dissolve: number;
}

/** Every effect system spells use. */
export interface Systems {
  scene: THREE.Scene;
  shared: FxShared;
  pool: ParticlePool;
  bolts: Bolts;
  lights: EffectLights;
  kick: CameraKick;
  hitstop: (seconds: number) => void;
  shocks: Shockwaves;
  trails: Trails;
  ground: GroundField;
  impacts: Impacts;
  sigils: Sigils;
  spikes: Spikes;
  volumes: Volumes;
  lens: Lens;
  fluid: FluidVolumes;
  water: ParticleFluid;
  metaballs: Metaballs;
}

/** Everything a spell can do in a tick. */
export class Fx {
  shake = 0;
  readonly scene: THREE.Scene;
  readonly shared: FxShared;
  readonly pool: ParticlePool;
  readonly bolts: Bolts;
  readonly lights: EffectLights;
  readonly kick: CameraKick;
  readonly hitstop: (seconds: number) => void;
  readonly shocks: Shockwaves;
  readonly trails: Trails;
  readonly ground: GroundField;
  readonly impacts: Impacts;
  readonly sigils: Sigils;
  readonly spikes: Spikes;
  readonly volumes: Volumes;
  readonly lens: Lens;
  /** Gas-grid fluids (fire balls, smoke, steam, toxic clouds). */
  readonly fluid: FluidVolumes;
  /** The particle fluid (water and acid that splash, sheet and flood). */
  readonly water: ParticleFluid;
  /** Raymarched liquid blobs (acid orbs). */
  readonly metaballs: Metaballs;
  constructor(
    systems: Systems,
    readonly camera: THREE.Vector3,
    readonly targets: TargetInfo[],
    /** Less motion and flashing (the players' setting). */
    readonly reduced: boolean,
    private rng: number,
  ) {
    this.scene = systems.scene;
    this.shared = systems.shared;
    this.pool = systems.pool;
    this.bolts = systems.bolts;
    this.lights = systems.lights;
    this.kick = systems.kick;
    this.hitstop = systems.hitstop;
    this.shocks = systems.shocks;
    this.trails = systems.trails;
    this.ground = systems.ground;
    this.impacts = systems.impacts;
    this.sigils = systems.sigils;
    this.spikes = systems.spikes;
    this.volumes = systems.volumes;
    this.lens = systems.lens;
    this.fluid = systems.fluid;
    this.water = systems.water;
    this.metaballs = systems.metaballs;
  }

  rand(): number {
    this.rng = pcg(this.rng);
    return this.rng / 4294967296;
  }

  seedInt(): number {
    return Math.floor(this.rand() * 16777215);
  }

  mark(object: THREE.Object3D, change: (s: SpellStatus) => void): void {
    const status = (object.userData.SpellStatus as SpellStatus | undefined) ?? component<SpellStatus>(object, "SpellStatus", { shock: 0, burn: 0, freeze: 0, wet: 0, corrupt: 0, dissolve: 0 });
    change(status);
  }
}

/** A spell, as its module writes it: what it does as a cast enters each phase and every frame.
 * `C` is what one cast keeps between frames (made fresh by `newCast`). */
export interface Spell<C = unknown> {
  newCast(): C;
  phase(s: Table, fx: Fx, c: CastCtx, d: C, phase: Phase): void;
  update(s: Table, fx: Fx, c: CastCtx, d: C, dt: number): void;
  /** A projectile's own flight (homing, arcs): moves `c.pos`, returns true when it hits. Left
   * out: it flies straight at its speed and hits the floor, a target or where it was aimed. */
  travel?(s: Table, fx: Fx, c: CastCtx, d: C, dt: number): boolean;
  /** Every frame, once, whether or not it has casts running (shared shapes, scene-wide state);
   * after the casts' updates. */
  tick?(fx: Fx, dt: number): void;
}

/** One cast as its spell sees it. */
export interface CastCtx {
  form: string;
  from: THREE.Vector3;
  to: THREE.Vector3;
  target: number | null;
  seed: number;
  phase: Phase;
  t: number;
  durations: Timing;
  /** How it travels: strike, projectile, beam, area or self. */
  shape: string;
  /** Where it is: the focus while charging, the projectile in flight, where it struck. */
  pos: THREE.Vector3;
  /** A projectile's velocity (spells may steer it in `update`). */
  vel: THREE.Vector3;
  /** From `from` towards `to`, normalised. */
  dir: THREE.Vector3;
  /** Metres a projectile has flown. */
  travelled: number;
  /** Seconds since the cast began. */
  age: number;
}
