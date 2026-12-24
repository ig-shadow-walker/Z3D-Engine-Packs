// Ink spreading on the floor (the reference's vfx/InkDiffusion.js): one ground quad of ink that
// spreads through a fingering front, glossy at the wet leading edge and matte behind it, as a
// bloom, a clean wash, or a splatter (a mass thrown along the cast with a crown of teeth on its
// rim and droplets flung ahead).
//
// Nothing is simulated: the front's radius is worked out from the cast's age, so a standing
// pattern follows its settings. `coarse` (the widest finger) is the one setting that changes what
// the pattern is; set it against the field's radius first.
//
//   // In a spell's createShaders():
//   this.ink = new InkDiffusion(this.group, { mode: InkMode.BLOOM, sources: 4 });
//   this.shapes.push(this.ink.shape);     // so the real floor's height reaches its shader
//   // In onSpawn():   this.ink.roll();
//   // Each frame:     this.ink.setPlacement(centre, this.direction); this.ink.update(this.age, params);
//   // In onDestroy(): this.ink.reset();

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { fx } from "../frame";
import { rand } from "../random";
import { makeShape, type Shape } from "../wesl";
import inkWesl from "./ink_diffusion.wesl?raw";

/** What the field draws: fixed when it's made. */
export const InkMode = Object.freeze({
  /** Fingered blooms from scattered nuclei: ink dropped into water. */
  BLOOM: 0,
  /** A mass thrown along the cast, a crown of teeth on its rim, droplets ahead of it. */
  SPLATTER: 1,
  /** A clean disc with no fingers: a wash of water. */
  WASH: 2,
});

export const INK_MODE_NAMES = ["bloom", "splatter", "wash"];

/** The most nuclei and droplets a field can have. */
export const MAX_INK_SOURCES = 4;
export const MAX_INK_SATELLITES = 16;

/** Every setting with its default: metres, seconds, 0..1 shares. */
export function inkDiffusionParams() {
  return {
    radius: 6, // metres: the field's extent
    height: 0.02, // metres above the floor

    // The spread.
    spread: 2.6, // metres of front radius one second in
    spreadPower: 0.5, // the power of time it grows by (0.5: diffusion)
    edge: 0.09, // metres: the edge's width
    clipSoft: 0.8, // metres the mass fades out over as it reaches `radius`
    sources: 1, // live nuclei
    sourceScatter: 0.35, // the share of the radius the later nuclei scatter over
    sourceDelay: 0.18, // seconds each later nucleus starts behind the first

    // The fingers.
    finger: 0.5, // their size overall; 0 gives a disc
    fingerMax: 0.75, // its cap, as a share of the front's radius
    coarse: 2.4, // metres: the widest lobe
    onset: 0.55, // front radii a wavelength before a lobe of that size appears
    growth: 0.9, // how fast a lobe grows with the front's travel
    growthMax: 1.5, // where it levels off

    // The film.
    core: 0.5, // the least thickness inside the blob
    falloff: 5.5, // metres the thickness falls off over from a nucleus
    film: 0.6, // the least opacity inside the ink
    granulation: 0.22, // pigment settling into the paper
    granScale: 1.6, // features a metre
    ring: 0.55, // the line left at the edge
    ringWidth: 0.12, // metres

    // Wet and dry.
    dryTime: 1.6, // seconds for the gloss to fall to 1/e
    wetDarken: 0.35, // how far the wet film is pulled towards colorWet
    gloss: 0.22, // the shine on the wet film
    glossPower: 44, // its tightness
    meniscus: 0.55, // how far the film tips at its edge

    // Splatter: the mass.
    massAlong: 1.35, // its stretch along the cast
    massAcross: 0.8, // and across it
    massLead: 0.22, // the share of the front the mass sits forward by
    massRear: 1.45, // over 1 blunts the trailing edge
    crown: 0.35, // the share of the front the teeth add
    crownSpacing: 0.55, // metres of rim a tooth
    crownSharp: 7, // how narrow a tooth is
    crownGate: 2.2, // how tightly the crown keeps to the leading arc

    // Splatter: the droplets.
    satellites: 12, // live droplets
    satMin: 0.055, // metres: the smallest droplet
    satMax: 0.42, // metres: the largest
    satAlpha: 2.3, // the power law between
    throwNear: 1.6, // metres to the nearest droplet
    throwFar: 9, // metres to the furthest (sizes the quad too)
    throwCurve: 1.7, // the distances' bias
    throwSpread: 0.22, // how wide they scatter, as a share of the distance
    satTail: 2.4, // a droplet's tail, in its own radii
    satDelay: 0.42, // seconds the furthest lands behind the mass
    satJitter: 0.12, // seconds of slop on that
    satPop: 0.06, // seconds a droplet takes to appear

    // The mark.
    opacity: 1,
    fade: 1, // the spell's own fade, 0..1
    ceiling: 0.62, // the brightest the ink may be
    softFade: 0.25, // metres of fade against what it touches
    tint: 0.05, // where in the colours a film of no thickness sits
    tintDensity: 1.05, // how far thickness walks it

    colorWash: "#a89a88" as string | THREE.Color, // the thinnest film
    colorBody: "#4c433b" as string | THREE.Color,
    colorDeep: "#1a1613" as string | THREE.Color,
    colorPool: "#080706" as string | THREE.Color,
    colorRing: "#2e2019" as string | THREE.Color, // the line at the edge
    colorWet: "#100c09" as string | THREE.Color, // what the wet film is pulled towards
    colorGloss: "#c8ced2" as string | THREE.Color, // the shine on it
  };
}

export type InkDiffusionParams = ReturnType<typeof inkDiffusionParams>;

const DEFAULT_PARAMS = inkDiffusionParams();

const _flat = new THREE.Vector3();
const _col = (value: string | THREE.Color): THREE.Color => (typeof value === "string" ? getColor(value) : value);

export interface InkOptions {
  mode?: number;
  /** The most nuclei (1 to 4) and droplets (1 to 16) it will ever draw. */
  sources?: number;
  satellites?: number;
  renderOrder?: number;
  name?: string | null;
}

export class InkDiffusion {
  readonly mode: number;
  readonly sources: number;
  readonly satellites: number;
  /** Its shape: add it to the spell's `shapes`. */
  readonly shape: Shape;
  readonly mesh: THREE.Mesh;
  readonly material: THREE.Material;
  readonly geometry: THREE.BufferGeometry;
  /** The cast's number for the paper's grain. */
  seed = 0;
  private readonly sourceDice: THREE.Vector4[];
  private readonly satDice: THREE.Vector4[];
  private readonly anchor = new THREE.Vector3();
  private yaw = 0;
  private _age = 0;
  private readonly p = inkDiffusionParams();

  constructor(parent: THREE.Object3D | null, { mode = InkMode.BLOOM as number, sources = 4, satellites = 16, renderOrder = 6, name = null }: InkOptions = {}) {
    this.mode = mode;
    this.sources = Math.max(1, Math.min(MAX_INK_SOURCES, Math.round(sources)));
    this.satellites = Math.max(1, Math.min(MAX_INK_SATELLITES, Math.round(satellites)));

    // The ground quad: -0.5..0.5 in x and z.
    this.geometry = new THREE.PlaneGeometry(1, 1, 1, 1).rotateX(-Math.PI / 2);
    this.sourceDice = Array.from({ length: MAX_INK_SOURCES }, () => new THREE.Vector4());
    this.satDice = Array.from({ length: MAX_INK_SATELLITES }, () => new THREE.Vector4());

    const d = DEFAULT_PARAMS;
    this.shape = makeShape(fx, {
      name: name ?? `InkDiffusion:${INK_MODE_NAMES[mode] ?? mode}`,
      source: inkWesl,
      geometry: this.geometry,
      blend: "blend",
      readsDepth: true,
      replace: [
        ["const INK_MODE: i32 = 0;", `const INK_MODE: i32 = ${mode};`],
        ["const INK_SOURCES: i32 = 4;", `const INK_SOURCES: i32 = ${this.sources};`],
        ["const INK_SATELLITES: i32 = 16;", `const INK_SATELLITES: i32 = ${this.satellites};`],
      ],
      uniforms: {
        uAnchor: new THREE.Vector3(), uAxisAlong: new THREE.Vector3(0, 0, 1), uAxisAcross: new THREE.Vector3(1, 0, 0), uQuadSize: new THREE.Vector2(1, 1),
        uAge: 0, uSeed: 0, uRadius: d.radius,
        uSpread: d.spread, uSpreadPower: d.spreadPower, uEdge: d.edge, uClipSoft: d.clipSoft, uSources: d.sources, uSourceScatter: d.sourceScatter, uSourceDelay: d.sourceDelay,
        uFinger: d.finger, uFingerMax: d.fingerMax, uCoarse: d.coarse, uOnset: d.onset, uGrowth: d.growth, uGrowthMax: d.growthMax,
        uCore: d.core, uFalloff: d.falloff, uFilm: d.film, uGranulation: d.granulation, uGranScale: d.granScale, uRing: d.ring, uRingWidth: d.ringWidth,
        uDryTime: d.dryTime, uWetDarken: d.wetDarken, uGloss: d.gloss, uGlossPower: d.glossPower, uMeniscus: d.meniscus,
        uMassAlong: d.massAlong, uMassAcross: d.massAcross, uMassLead: d.massLead, uMassRear: d.massRear,
        uCrown: d.crown, uCrownSpacing: d.crownSpacing, uCrownSharp: d.crownSharp, uCrownGate: d.crownGate,
        uSatellites: d.satellites, uSatMin: d.satMin, uSatMax: d.satMax, uSatAlpha: d.satAlpha,
        uThrowNear: d.throwNear, uThrowFar: d.throwFar, uThrowCurve: d.throwCurve, uThrowSpread: d.throwSpread,
        uSatTail: d.satTail, uSatDelay: d.satDelay, uSatJitter: d.satJitter, uSatPop: d.satPop,
        uOpacity: d.opacity, uFade: d.fade, uCeiling: d.ceiling, uSoftFade: d.softFade, uTint: d.tint, uTintDensity: d.tintDensity,
        uColorWash: new THREE.Color("#a89a88"), uColorBody: new THREE.Color("#4c433b"), uColorDeep: new THREE.Color("#1a1613"), uColorPool: new THREE.Color("#080706"),
        uColorRing: new THREE.Color("#2e2019"), uColorWet: new THREE.Color("#100c09"), uColorGloss: new THREE.Color("#c8ced2"),
        // Each nucleus: x, y its scatter (-1..1), z its noise phase, w its crown's phase.
        uSourceDice: this.sourceDice,
        // Each droplet: x its size roll, y its sideways roll, z its delay roll, w spare.
        uSatDice: this.satDice,
      },
    });
    this.mesh = this.shape.mesh;
    this.material = this.shape.material;
    this.mesh.renderOrder = renderOrder;
    this.mesh.visible = false;
    parent?.add(this.mesh);

    this.roll(0);
  }

  get object3D(): THREE.Mesh {
    return this.mesh;
  }

  get uniforms(): Shape["u"] {
    return this.shape.u;
  }

  get drawCalls(): number {
    return 1;
  }

  /** Seconds since the cast began, as `update` last took them. */
  get age(): number {
    return this._age;
  }

  setVisible(visible: boolean): this {
    this.mesh.visible = visible;
    return this;
  }

  /** Places the field: `anchor` its middle (the spell's space), `along` the way its +z points
   * (flattened): the way droplets are thrown and the mass is stretched. */
  setPlacement(anchor: THREE.Vector3, along: THREE.Vector3): this {
    this.anchor.copy(anchor);
    _flat.copy(along);
    _flat.y = 0;
    if (_flat.lengthSq() < 1e-8) _flat.set(0, 0, 1);
    _flat.normalize();
    this.yaw = Math.atan2(_flat.x, _flat.z);
    return this;
  }

  /** Rolls the nuclei's and droplets' dice again: at the start of a cast. `seed` is the cast's
   * number for the paper's grain. */
  roll(seed: number = rand() * 100): this {
    this.seed = seed;
    this.shape.u.uSeed.value = seed;
    for (let i = 0; i < this.sources; i++) {
      // Scatter x and z (-1..1), the octaves' noise phase, the crown's phase.
      this.sourceDice[i].set(rand() * 2 - 1, rand() * 2 - 1, rand() * 100, rand());
    }
    for (let i = 0; i < this.satellites; i++) {
      this.satDice[i].set(rand(), rand(), rand(), rand());
    }
    return this;
  }

  /** Hides it, ready for the next cast. */
  reset(): this {
    this._age = 0;
    this.shape.u.uAge.value = 0;
    this.mesh.visible = false;
    return this;
  }

  private resolve(params: Partial<InkDiffusionParams>): InkDiffusionParams {
    const p = this.p as Record<string, unknown>;
    const defaults = DEFAULT_PARAMS as Record<string, unknown>;
    const given = params as Record<string, unknown>;
    for (const key in defaults) {
      const value = given[key];
      p[key] = value === undefined ? defaults[key] : value;
    }
    return this.p;
  }

  /** Gives the shader this frame's numbers. `now` is the cast's age in seconds: the front's
   * radius is worked out from it. */
  update(now: number, params?: Partial<InkDiffusionParams>): void {
    const p = this.resolve(params ?? DEFAULT_PARAMS);
    const u = this.shape.u;

    this._age = Math.max(0, now);
    u.uAge.value = this._age;
    u.uRadius.value = p.radius;

    u.uSpread.value = p.spread;
    u.uSpreadPower.value = p.spreadPower;
    u.uEdge.value = p.edge;
    u.uClipSoft.value = p.clipSoft;
    u.uSources.value = Math.max(0, Math.min(this.sources, Math.round(p.sources)));
    u.uSourceScatter.value = p.sourceScatter;
    u.uSourceDelay.value = p.sourceDelay;

    u.uFinger.value = p.finger;
    u.uFingerMax.value = p.fingerMax;
    u.uCoarse.value = p.coarse;
    u.uOnset.value = p.onset;
    u.uGrowth.value = p.growth;
    u.uGrowthMax.value = p.growthMax;

    u.uCore.value = p.core;
    u.uFalloff.value = p.falloff;
    u.uFilm.value = p.film;
    u.uGranulation.value = p.granulation;
    u.uGranScale.value = p.granScale;
    u.uRing.value = p.ring;
    u.uRingWidth.value = p.ringWidth;

    u.uDryTime.value = p.dryTime;
    u.uWetDarken.value = p.wetDarken;
    u.uGloss.value = p.gloss;
    u.uGlossPower.value = p.glossPower;
    u.uMeniscus.value = p.meniscus;

    u.uMassAlong.value = p.massAlong;
    u.uMassAcross.value = p.massAcross;
    u.uMassLead.value = p.massLead;
    u.uMassRear.value = p.massRear;
    u.uCrown.value = p.crown;
    u.uCrownSpacing.value = p.crownSpacing;
    u.uCrownSharp.value = p.crownSharp;
    u.uCrownGate.value = p.crownGate;

    u.uSatellites.value = Math.max(0, Math.min(this.satellites, Math.round(p.satellites)));
    u.uSatMin.value = p.satMin;
    u.uSatMax.value = p.satMax;
    u.uSatAlpha.value = p.satAlpha;
    u.uThrowNear.value = p.throwNear;
    u.uThrowFar.value = p.throwFar;
    u.uThrowCurve.value = p.throwCurve;
    u.uThrowSpread.value = p.throwSpread;
    u.uSatTail.value = p.satTail;
    u.uSatDelay.value = p.satDelay;
    u.uSatJitter.value = p.satJitter;
    u.uSatPop.value = p.satPop;

    u.uOpacity.value = p.opacity;
    u.uFade.value = p.fade;
    u.uCeiling.value = p.ceiling;
    u.uSoftFade.value = p.softFade;
    u.uTint.value = p.tint;
    u.uTintDensity.value = p.tintDensity;

    u.uColorWash.value.copy(_col(p.colorWash));
    u.uColorBody.value.copy(_col(p.colorBody));
    u.uColorDeep.value.copy(_col(p.colorDeep));
    u.uColorPool.value.copy(_col(p.colorPool));
    u.uColorRing.value.copy(_col(p.colorRing));
    u.uColorWet.value.copy(_col(p.colorWet));
    u.uColorGloss.value.copy(_col(p.colorGloss));

    // The quad covers the zone and its soft edge, and in a splatter the furthest droplet's throw.
    let extent = Math.max(p.radius, 0.1);
    if (this.mode === InkMode.SPLATTER) {
      extent = Math.max(extent, p.throwFar + p.satMax * (1 + p.satTail) + p.edge * 2);
    }
    extent += p.edge * 2 + p.clipSoft;
    const size = extent * 2;
    u.uQuadSize.value.set(size, size);

    // The shader places the quad: its middle, and the way its +z and +x point.
    u.uAnchor.value.set(this.anchor.x, p.height, this.anchor.z);
    u.uAxisAlong.value.set(Math.sin(this.yaw), 0, Math.cos(this.yaw));
    u.uAxisAcross.value.set(Math.cos(this.yaw), 0, -Math.sin(this.yaw));

    this.mesh.visible = p.opacity > 0 && p.fade > 0;
  }

  // What the shader works out, worked out here too (from what `update` was last given), so
  // particles and projectiles can be put exactly where the ink is.

  /** The front's radius of nucleus `i`, in metres, before the fingers. */
  frontRadius(i = 0): number {
    const p = this.p;
    const age = Math.max(0, this._age - p.sourceDelay * i);
    return p.spread * Math.pow(age, Math.max(p.spreadPower, 0.05));
  }

  /** Where nucleus `i` is, in the spell's space. */
  sourcePoint(i: number, out: THREE.Vector3): THREE.Vector3 {
    const p = this.p;
    out.copy(this.anchor);
    if (i <= 0) return out;
    const dice = this.sourceDice[Math.min(i, this.sources - 1)];
    const x = dice.x * p.sourceScatter * p.radius;
    const z = dice.y * p.sourceScatter * p.radius;
    return this.toWorld(x, z, out);
  }

  /** Droplet `i`'s radius in metres: the same power law the shader draws. */
  satelliteSize(i: number): number {
    const p = this.p;
    const dice = this.satDice[Math.min(Math.max(i, 0), this.satellites - 1)];
    const a = Math.max(p.satAlpha, 1.05);
    const lo = Math.max(p.satMin, 1e-3);
    const hi = Math.max(p.satMax, lo * 1.001);
    const loA = Math.pow(lo, -a);
    const hiA = Math.pow(hi, -a);
    return Math.pow(dice.x * (hiA - loA) + loA, -1 / a);
  }

  /** Metres along the cast droplet `i` lands at. */
  satelliteReach(i: number): number {
    const p = this.p;
    const dice = this.satDice[Math.min(Math.max(i, 0), this.satellites - 1)];
    const t = Math.pow(1 - dice.x, Math.max(p.throwCurve, 0.05));
    return p.throwNear + (p.throwFar - p.throwNear) * t;
  }

  /** Where droplet `i`'s head lands, in the spell's space. */
  satellitePoint(i: number, out: THREE.Vector3): THREE.Vector3 {
    const p = this.p;
    const dice = this.satDice[Math.min(Math.max(i, 0), this.satellites - 1)];
    const reach = this.satelliteReach(i);
    const across = (dice.y - 0.5) * 2 * p.throwSpread * reach;
    out.copy(this.anchor);
    out.y = p.height;
    return this.toWorld(across, reach, out);
  }

  /** Seconds since droplet `i` landed (negative: it hasn't yet). */
  satelliteAge(i: number): number {
    const p = this.p;
    const dice = this.satDice[Math.min(Math.max(i, 0), this.satellites - 1)];
    return this._age - p.satDelay * (this.satelliteReach(i) / Math.max(p.throwFar, 1e-3)) - dice.z * p.satJitter;
  }

  /** The field's (across, along) in the spell's space, at the field's height. */
  private toWorld(across: number, along: number, out: THREE.Vector3): THREE.Vector3 {
    const s = Math.sin(this.yaw);
    const c = Math.cos(this.yaw);
    out.x = this.anchor.x + across * c + along * s;
    out.z = this.anchor.z - across * s + along * c;
    out.y = this.p.height;
    return out;
  }

  dispose(): void {
    this.mesh.parent?.remove(this.mesh);
    this.material.dispose();
    this.geometry.dispose();
  }
}
