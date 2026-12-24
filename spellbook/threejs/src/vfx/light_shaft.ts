// Light in air (the reference's vfx/LightShaft.js): volumetric shafts, each pixel a real
// in-scattering integral through a cone of lit air (light_shaft.wesl), stopped by the scene's
// depth, landing in a bright band on the ground that comes from the same integral.
//
// One instanced draw for every shaft: a tapered hull a shaft, only ever a bound, drawn from its
// back faces with no depth test (the march stops at the scene's depth itself, feathered over
// `contact` metres). The brightness carries the Henyey-Greenstein phase of the angle between the
// view ray and the shaft's axis (`anisotropy`). A shaft's only state is four unitless dice and
// its index: every metre is worked out in the shader from `update()`'s numbers each frame.
//
//   this.shafts = new LightShaft(this.group, { layout: ShaftLayout.LINE, capacity: 8 });   // createShaders
//   const _shaft = lightShaftParams();                                                        // module scope
//   this.shafts.roll(seed);                                                                    // onSpawn
//   this.shafts.setPlacement(anchor, this.direction, up);                                      // every frame
//   _shaft.count = c.shaftCount;
//   _shaft.sweep = this.u;
//   this.shafts.update(_shaft);
//   const lit = this.shafts.irradianceAt(point, _shaft);   // 0..1, for a particle in the beam
//
// `up` is the shafts' own up: the light travels along `-up`.

import * as THREE from "three/webgpu";
import { putColor } from "../color";
import { frame, fx } from "../frame";
import { rand } from "../random";
import { settings } from "../settings";
import { makeShape, type Shape } from "../wesl";
import lightShaftWesl from "./light_shaft.wesl?raw";

/** How the shafts are laid out round the anchor (a number in the shader, free to change). */
export const ShaftLayout = Object.freeze({
  SINGLE: 0,
  LINE: 1,
  RING: 2,
  SCATTER: 3,
});

export const SHAFT_LAYOUT_NAMES = Object.freeze(["SINGLE", "LINE", "RING", "SCATTER"]);

/** Every key with its default (metres, seconds, radians). Hold one at module scope, fill it
 * every frame, hand it to `update()`. */
export function lightShaftParams() {
  return {
    // The rank.
    layout: ShaftLayout.SINGLE as number,
    count: 1, // shafts drawn; kept to the capacity
    spacing: 3.2, // metres between shafts (LINE)
    ring: 4, // metres (RING, SCATTER's reach)
    scatter: 0.4, // metres of slop in where each stands
    seed: 0,

    // The shaft.
    length: 9, // metres, mouth to foot
    radiusMouth: 0.5,
    radiusFoot: 1.6,
    lengthJitter: 0.15, // 0..1
    radiusJitter: 0.2, // 0..1
    hullPad: 1.35, // how much wider than the shaft the hull is

    // The medium.
    steps: 28, // samples, kept to maxSteps
    jitter: 0.9, // 0..1 dither on the first sample
    density: 0.5, // per metre: in-scattering
    extinct: 0.06, // per metre down the shaft
    soft: 0.55, // widens the gaussian core
    axialCurve: 0.55, // how the medium thins towards the mouth
    axialMouth: 0.4, // 0..1 density at the mouth
    anisotropy: 0.62, // -0.95..0.95 Henyey-Greenstein g
    contact: 0.7, // metres of feather where the shaft meets the scene

    // The canopy.
    gobo: 0.55, // 0..1 how much of the shaft the gaps eat
    goboScale: 0.5, // cycles a metre across the shaft
    goboBias: 0.18, // bigger is more open sky
    goboDrift: 0.08, // radians a second the canopy stirs

    // Dust.
    mote: 0.7, // 0 turns the lattice off
    moteScale: 2.6, // cells a metre
    moteSize: 0.13, // 0..1 of a cell
    moteFall: 0.09, // cells a second the lattice drifts down

    // The ground.
    bounce: 0.9, // how much of the landed light comes back
    poolSoft: 0.75, // widens the band's gaussian
    landBand: 0.5, // metres either side of the foot plane that count

    // The beats.
    fade: 1,
    sweep: 0.5, // 0..1 where the lit window is along the rank
    sweepWidth: 1, // 0..1 of the rank lit at once; 1 lights it all

    intensity: 1,
    colorMouth: "#fff4d6" as string | THREE.Color,
    colorFoot: "#ffd79a" as string | THREE.Color,
    colorMote: "#fffbee" as string | THREE.Color,
    colorPool: "#ffe6b4" as string | THREE.Color,

    // The global multipliers (1 is neutral).
    noiseStrength: 1,
    noiseFrequency: 1,
    noiseSpeed: 1,
    opacityScale: 1,
  };
}

export type LightShaftParams = ReturnType<typeof lightShaftParams>;
type Params = Partial<LightShaftParams>;

export interface LightShaftOptions {
  /** The most shafts. */
  capacity?: number;
  /** The first layout; `update` sets it after. */
  layout?: number;
  /** The hull's sides (it is only a bound). */
  sides?: number;
  /** The most samples the march takes. */
  maxSteps?: number;
  renderOrder?: number;
  name?: string | null;
}

const _along = new THREE.Vector3(0, 0, 1);
const _up = new THREE.Vector3(0, 1, 0);
const _side = new THREE.Vector3(1, 0, 0);
const _axis = new THREE.Vector3(0, -1, 0);
const _foot = new THREE.Vector3();
const _rel = new THREE.Vector3();

/** A deterministic 0..1 stream from one integer seed. */
function diceStream(seed: number): () => number {
  let t = (seed * 1013904223 + 1664525) >>> 0;
  return () => {
    t = (t + 0x6d2b79f5) >>> 0;
    let x = Math.imul(t ^ (t >>> 15), 1 | t);
    x = (x + Math.imul(x ^ (x >>> 7), 61 | x)) ^ x;
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };
}

export class LightShaft {
  readonly parent: THREE.Object3D | null;
  readonly capacity: number;
  readonly maxSteps: number;
  readonly geometry: THREE.InstancedBufferGeometry;
  readonly material: THREE.Material;
  readonly mesh: THREE.Mesh;
  private readonly fxShape: Shape;
  private _count = 0;
  /** Four unitless rolls a shaft: the only state a cast keeps. */
  private readonly _dice: Float32Array;

  constructor(parent: THREE.Object3D | null, options: LightShaftOptions = {}) {
    const { capacity = 6, layout = ShaftLayout.SINGLE as number, sides = 14, maxSteps = 48, renderOrder = 10, name = null } = options;

    this.parent = parent;
    this.capacity = Math.max(1, Math.round(capacity));
    this.maxSteps = Math.max(4, Math.round(maxSteps));

    this._dice = new Float32Array(this.capacity * 4);
    const slots = new Float32Array(this.capacity * 4);
    for (let i = 0; i < this.capacity; i++) slots[i * 4] = i;

    // Capped: a ray straight down the axis of an open tube would find no back face.
    const hull = new THREE.CylinderGeometry(1, 1, 1, Math.max(3, Math.round(sides)), 1, false);
    const geometry = new THREE.InstancedBufferGeometry();
    geometry.setAttribute("position", hull.getAttribute("position"));
    geometry.setIndex(hull.getIndex());
    geometry.setAttribute("fx0", new THREE.InstancedBufferAttribute(slots, 4));
    geometry.setAttribute("fx1", new THREE.InstancedBufferAttribute(this._dice, 4));
    geometry.instanceCount = 0;
    // Placed in the world by the vertex shader.
    geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
    this.geometry = geometry;
    this.roll(0);

    const c = () => new THREE.Color();
    this.fxShape = makeShape(fx, {
      name: name ?? `LightShaft:${SHAFT_LAYOUT_NAMES[layout] ?? layout}`,
      source: lightShaftWesl,
      geometry,
      blend: "add",
      readsDepth: true,
      // Occlusion is part of the integral, not a test.
      depthTest: false,
      uniforms: {
        uAnchor: new THREE.Vector3(), uAlong: new THREE.Vector3(0, 0, 1), uSide: new THREE.Vector3(1, 0, 0), uUp: new THREE.Vector3(0, 1, 0),
        uLayout: layout, uCount: 1, uSpacing: 3.2, uRing: 4, uScatter: 0.4, uSeed: 0,
        uLength: 9, uRadiusMouth: 0.5, uRadiusFoot: 1.6, uLengthJitter: 0.15, uRadiusJitter: 0.2, uHullPad: 1.35,
        uFade: 1, uSweep: 0.5, uSweepWidth: 1,
        uSteps: 28, uMaxSteps: this.maxSteps, uJitter: 0.9, uDensity: 0.5, uExtinct: 0.06, uSoft: 0.55, uAxialCurve: 0.55, uAxialMouth: 0.4, uAnisotropy: 0.62, uContact: 0.7,
        uGobo: 0.55, uGoboScale: 0.5, uGoboBias: 0.18, uGoboDrift: 0.08,
        uMote: 0.7, uMoteScale: 2.6, uMoteSize: 0.13, uMoteFall: 0.09,
        uBounce: 0.9, uPoolSoft: 0.75, uLandBand: 0.5,
        uIntensity: 1,
        uColorMouth: c().setRGB(1, 0.96, 0.84), uColorFoot: c().setRGB(1, 0.84, 0.6), uColorMote: c().setRGB(1, 0.98, 0.93), uColorPool: c().setRGB(1, 0.9, 0.7),
        uGlobalGlow: 1, uShaderIntensity: 1,
      },
    });
    this.material = this.fxShape.material;
    // Drawn from the hull's back faces, so every ray into it gets exactly one fragment.
    this.material.side = THREE.BackSide;
    this.mesh = this.fxShape.mesh;
    this.mesh.renderOrder = renderOrder;
    this.mesh.frustumCulled = false;
    this.mesh.visible = false;
    this.fxShape.u.uSeed.value = 0;

    parent?.add(this.mesh);
  }

  get object3D(): THREE.Mesh {
    return this.mesh;
  }

  /** One, for any number of shafts. */
  get drawCalls(): number {
    return 1;
  }

  /** Shafts drawn now: the spell's `instanceCount`. */
  get instanceCount(): number {
    return this._count;
  }

  get layout(): number {
    return this.fxShape.u.uLayout.value;
  }

  set layout(value: number) {
    this.fxShape.u.uLayout.value = value;
  }

  get visible(): boolean {
    return this.mesh.visible;
  }

  set visible(value: boolean) {
    this.mesh.visible = value;
  }

  /** The frame the rank is laid out in: `anchor` on the floor, `along` the rank's heading, `up`
   * the shafts' own up (they point down `-up`). */
  setPlacement(anchor: THREE.Vector3 | null, along?: THREE.Vector3 | null, up?: THREE.Vector3 | null): this {
    const u = this.fxShape.u;
    if (anchor) u.uAnchor.value.copy(anchor);

    _along.copy(along ?? _along);
    if (_along.lengthSq() < 1e-8) _along.set(0, 0, 1);
    _along.normalize();

    _up.copy(up ?? _up);
    if (_up.lengthSq() < 1e-8) _up.set(0, 1, 0);
    _up.normalize();

    _side.crossVectors(_up, _along);
    if (_side.lengthSq() < 1e-8) _side.set(1, 0, 0);
    _side.normalize();

    u.uAlong.value.copy(_along);
    u.uUp.value.copy(_up);
    u.uSide.value.copy(_side);
    return this;
  }

  /** Rolls every shaft's dice again: the only place they're written. */
  roll(seed: number = rand() * 100): this {
    const next = diceStream(Math.floor(Math.abs(seed) * 1013) + 7);
    for (let i = 0; i < this._dice.length; i++) this._dice[i] = next();
    this.geometry.getAttribute("fx1").needsUpdate = true;
    if (this.fxShape) this.fxShape.u.uSeed.value = seed;
    return this;
  }

  /** Leaves it ready to use again: nothing drawn, hidden. */
  reset(): this {
    this._count = 0;
    this.geometry.instanceCount = 0;
    this.mesh.visible = false;
    return this;
  }

  /** Works every metre out again from a frame's numbers (every frame). */
  update(p: Params): void {
    const u = this.fxShape.u;
    const g = settings.global;

    const nf = p.noiseFrequency ?? 1;
    const ns = p.noiseStrength ?? 1;
    const nsp = p.noiseSpeed ?? 1;

    const count = Math.max(0, Math.min(this.capacity, Math.round(p.count ?? 1)));
    this._count = count;
    this.geometry.instanceCount = count;
    this.mesh.visible = count > 0 && (p.fade ?? 1) > 0.0005;

    u.uLayout.value = p.layout ?? ShaftLayout.SINGLE;
    u.uCount.value = Math.max(1, count);
    u.uSpacing.value = p.spacing ?? 3.2;
    u.uRing.value = Math.max(0, p.ring ?? 4);
    u.uScatter.value = Math.max(0, p.scatter ?? 0.4);
    if (p.seed !== undefined && p.seed !== null) u.uSeed.value = p.seed;

    u.uLength.value = Math.max(0.05, p.length ?? 9);
    u.uRadiusMouth.value = Math.max(0.01, p.radiusMouth ?? 0.5);
    u.uRadiusFoot.value = Math.max(0.01, p.radiusFoot ?? 1.6);
    u.uLengthJitter.value = Math.max(0, Math.min(1, p.lengthJitter ?? 0.15));
    u.uRadiusJitter.value = Math.max(0, Math.min(1, p.radiusJitter ?? 0.2));
    u.uHullPad.value = Math.max(1, p.hullPad ?? 1.35);

    u.uFade.value = (p.fade ?? 1) * (p.opacityScale ?? 1);
    u.uSweep.value = p.sweep ?? 0.5;
    u.uSweepWidth.value = Math.max(0.01, p.sweepWidth ?? 1);

    // The medium.
    u.uSteps.value = Math.max(4, Math.min(this.maxSteps, Math.round(p.steps ?? 28)));
    u.uMaxSteps.value = this.maxSteps;
    u.uJitter.value = Math.max(0, p.jitter ?? 0.9);
    u.uDensity.value = Math.max(0, p.density ?? 0.5);
    u.uExtinct.value = Math.max(0, p.extinct ?? 0.06);
    u.uSoft.value = Math.max(0.02, p.soft ?? 0.55);
    u.uAxialCurve.value = Math.max(0, p.axialCurve ?? 0.55);
    u.uAxialMouth.value = Math.max(0, Math.min(1, p.axialMouth ?? 0.4));
    u.uAnisotropy.value = Math.max(-0.95, Math.min(0.95, p.anisotropy ?? 0.62));
    u.uContact.value = Math.max(0.001, p.contact ?? 0.7);

    // The canopy.
    u.uGobo.value = Math.max(0, Math.min(1, (p.gobo ?? 0.55) * ns));
    u.uGoboScale.value = Math.max(0.01, (p.goboScale ?? 0.5) * nf);
    u.uGoboBias.value = p.goboBias ?? 0.18;
    u.uGoboDrift.value = (p.goboDrift ?? 0.08) * nsp;

    // Dust.
    u.uMote.value = Math.max(0, p.mote ?? 0.7);
    u.uMoteScale.value = Math.max(0.01, (p.moteScale ?? 2.6) * nf);
    u.uMoteSize.value = Math.max(0.001, Math.min(0.9, p.moteSize ?? 0.13));
    u.uMoteFall.value = (p.moteFall ?? 0.09) * nsp;

    // The ground.
    u.uBounce.value = Math.max(0, p.bounce ?? 0.9);
    u.uPoolSoft.value = Math.max(0.02, p.poolSoft ?? 0.75);
    u.uLandBand.value = Math.max(0.001, p.landBand ?? 0.5);

    u.uIntensity.value = Math.max(0, p.intensity ?? 1);
    putColor(u.uColorMouth.value, p.colorMouth, "#fff4d6");
    putColor(u.uColorFoot.value, p.colorFoot, "#ffd79a");
    putColor(u.uColorMote.value, p.colorMote, "#fffbee");
    putColor(u.uColorPool.value, p.colorPool, "#ffe6b4");

    // The reference's shared glow and shader intensity.
    u.uGlobalGlow.value = g.glow;
    u.uShaderIntensity.value = g.shaderIntensity;
    this.fxShape.floor.value = frame.castFloor;
  }

  /** Where shaft `index` meets the ground (cast space): the numbers the shader reads, or `p`'s. */
  footPoint(index: number, p: Params | null, out: THREE.Vector3): THREE.Vector3 {
    const u = this.fxShape.u;
    const i = Math.max(0, Math.min(this.capacity - 1, Math.round(index)));
    const d0 = this._dice[i * 4];
    const d1 = this._dice[i * 4 + 1];
    const d2 = this._dice[i * 4 + 2];
    const d3 = this._dice[i * 4 + 3];

    const count = Math.max(1, this._count);
    const layout = p?.layout ?? u.uLayout.value;
    const along = u.uAlong.value as THREE.Vector3;
    const side = u.uSide.value as THREE.Vector3;
    const ring = Math.max(0, p?.ring ?? u.uRing.value);
    const scatter = Math.max(0, p?.scatter ?? u.uScatter.value);
    const spacing = p?.spacing ?? u.uSpacing.value;
    const seed = p?.seed ?? u.uSeed.value;

    out.copy(u.uAnchor.value);
    if (layout === ShaftLayout.LINE) {
      out.addScaledVector(along, (i - (count - 1) * 0.5) * spacing);
    } else if (layout === ShaftLayout.RING) {
      const bearing = Math.PI * 2 * (i / count) + seed;
      out.addScaledVector(side, Math.cos(bearing) * ring);
      out.addScaledVector(along, Math.sin(bearing) * ring);
    } else if (layout === ShaftLayout.SCATTER) {
      const bearing = Math.PI * 2 * d0;
      const reach = Math.sqrt(d1) * ring;
      out.addScaledVector(side, Math.cos(bearing) * reach);
      out.addScaledVector(along, Math.sin(bearing) * reach);
    }
    out.addScaledVector(side, (d2 - 0.5) * scatter);
    out.addScaledVector(along, (d3 - 0.5) * scatter);
    return out;
  }

  /** Where shaft `index` enters (cast space). */
  mouthPoint(index: number, p: Params | null, out: THREE.Vector3): THREE.Vector3 {
    const u = this.fxShape.u;
    const i = Math.max(0, Math.min(this.capacity - 1, Math.round(index)));
    const jitter = p?.lengthJitter ?? u.uLengthJitter.value;
    const len = Math.max(0.05, (p?.length ?? u.uLength.value) * (1 + (this._dice[i * 4] - 0.5) * jitter));
    this.footPoint(i, p, out);
    return out.addScaledVector(u.uUp.value, len);
  }

  /** How brightly the shafts light a point (cast space), 0..1, the strongest shaft: the radial
   * gaussian, the axial curve and the extinction, without the canopy (a smooth envelope for a
   * particle's brightness). */
  irradianceAt(point: THREE.Vector3, p: Params | null): number {
    const u = this.fxShape.u;
    const count = this._count;
    if (count <= 0) return 0;

    _axis.copy(u.uUp.value).negate();
    const soft = Math.max(0.02, p?.soft ?? u.uSoft.value);
    const curve = Math.max(0.001, p?.axialCurve ?? u.uAxialCurve.value);
    const mouth = Math.max(0, Math.min(1, p?.axialMouth ?? u.uAxialMouth.value));
    const extinct = Math.max(0, p?.extinct ?? u.uExtinct.value);
    const rJit = p?.radiusJitter ?? u.uRadiusJitter.value;
    const lJit = p?.lengthJitter ?? u.uLengthJitter.value;
    const rMouth0 = Math.max(0.01, p?.radiusMouth ?? u.uRadiusMouth.value);
    const rFoot0 = Math.max(0.01, p?.radiusFoot ?? u.uRadiusFoot.value);
    const len0 = Math.max(0.05, p?.length ?? u.uLength.value);
    const fade = (p?.fade ?? u.uFade.value) * (p?.intensity ?? u.uIntensity.value);

    let best = 0;
    for (let i = 0; i < count; i++) {
      const len = Math.max(0.05, len0 * (1 + (this._dice[i * 4] - 0.5) * lJit));
      const jr = 1 + (this._dice[i * 4 + 1] - 0.5) * rJit;

      this.footPoint(i, p, _foot);
      // The mouth is `len` up the axis from the foot; `a` runs down from it.
      _rel.copy(point).sub(_foot);
      const axialUp = -_rel.dot(_axis);
      const a = len - axialUp;
      if (a < 0 || a > len) continue;

      const k = a / len;
      const rad = Math.max(0.01, (rMouth0 + (rFoot0 - rMouth0) * k) * jr);
      const axialLen = _rel.dot(_axis);
      const perp2 = Math.max(0, _rel.lengthSq() - axialLen * axialLen);
      const fall = Math.exp(-perp2 / Math.max(rad * rad * soft, 1e-6));
      const axial = mouth + (1 - mouth) * Math.pow(k, curve);
      const lit = fall * axial * Math.exp(-extinct * a);
      if (lit > best) best = lit;
    }
    return Math.max(0, Math.min(1, best * fade));
  }

  dispose(): void {
    this.parent?.remove(this.mesh);
    this.geometry.dispose();
    this.material.dispose();
  }
}
