// A flat reflector (the reference's vfx/Mirror.js): a quad that shows what lies along the
// reflected view ray, blurred by a jittered disc of `roughness × blurRadius`, stretched along the
// normal's screen direction, rippled in world metres, weighted by a fresnel term over a base
// colour, and cut to a rectangle or an ellipse with a soft edge.
//
// The reference renders the scene a second time from a camera mirrored about the plane into a
// small picture (capped at two a frame, handed out by priority). There is no second scene pass
// here: each fragment works out the mirrored camera's ray for every lookup the reference makes in
// that picture and reads the stand-in sky (`env_reflect`) along it. So the reflection has no
// objects in it and no parallax; `resolution`, `priority` and the budget are kept and reported but
// change nothing.
//
//   // In createShaders():
//   this.sheet = new Mirror({ doubleSided: false, name: "BlackIce:sheet" });
//   this.group.add(this.sheet.object3D);
//   this.shapes.push(...this.sheet.shapes);
//   // Each frame:     this.sheet.setPlacement(centre, UP, this.direction); this.sheet.update(params);
//   //                 this.sheet.visible = params.opacity > 0.02;
//   // In onDestroy(): this.sheet.visible = false;

import * as THREE from "three/webgpu";
import { putColor } from "../color";
import { fx } from "../frame";
import { makeShape, type Shape } from "../wesl";
import { uprightQuad } from "./quads";
import mirrorWesl from "./mirror.wesl?raw";

/** The cap on reflection renders a frame and the live tally (the reference's `mirrorBudget`).
 * There is no reflection pass, so every visible mirror reflects every frame and nothing is
 * skipped or costs a draw. */
export const mirrorBudget = {
  max: 2,
  live: 0,
  rendered: 0,
  skipped: 0,
  calls: 0,
  triangles: 0,
};

/** Sets the cap (0..8). Kept for the reference's API; it limits nothing here. */
export function setMirrorBudget(n: number): number {
  mirrorBudget.max = Math.max(0, Math.min(8, Math.round(n)));
  return mirrorBudget.max;
}

/** Every key, its default and its unit (the reference's DEFAULTS). */
const DEFAULTS = {
  // The surface.
  width: 4,
  height: 4,
  opacity: 1,
  edgeFade: 0.12,
  corner: 0,
  seed: 0,

  // The reflection. `resolution` is kept and reported only.
  resolution: 384,
  reflectivity: 0.85,
  fresnel: 0.35,
  fresnelPower: 2.4,

  // Roughness.
  roughness: 0.25,
  blurRadius: 0.035,
  blurTaps: 6,
  roughStretch: 1.2,

  // Disturbance.
  ripple: 0,
  rippleScale: 1.4,
  rippleSpeed: 0.5,

  // Scheduling (kept only).
  priority: 1,

  colorTint: "#ffffff",
  colorBase: "#0a1116",
};

type ColorKey = "colorTint" | "colorBase";

/** A mirror's numbers for a frame: what is left out reads as the default. */
export type MirrorParams = Partial<Omit<typeof DEFAULTS, ColorKey>> & Partial<Record<ColorKey, string | THREE.Color>>;

/** Every key with its default. */
export function mirrorParams(): typeof DEFAULTS {
  return { ...DEFAULTS };
}

export interface MirrorOptions {
  /** The reflection picture's edge in pixels (64..1024). Kept and reported only. */
  resolution?: number;
  renderOrder?: number;
  /** Reflects from both sides (the plane turns to face the eye). Single-sided and seen from
   * behind, it shows only its base colour. */
  doubleSided?: boolean;
  depthWrite?: boolean;
  name?: string;
}

const num = (v: number | undefined | null, d: number): number => (v === undefined || v === null ? d : v);
const clampResolution = (v: number): number => Math.max(64, Math.min(1024, Math.round(v)));

const _normal = new THREE.Vector3();
const _ax = new THREE.Vector3();
const _ay = new THREE.Vector3();

export class Mirror {
  /** Its shape: add it to the spell's `shapes`. */
  readonly shapes: Shape[] = [];
  readonly mesh: THREE.Mesh;
  readonly material: THREE.Material;
  readonly doubleSided: boolean;
  /** Claim on the per-frame budget (re-read every update). Kept only. */
  priority = DEFAULTS.priority;
  /** What the last reflection cost: always 0, there is no pass. */
  lastCalls = 0;
  lastTriangles = 0;
  private readonly surface: Shape;
  private _resolution: number;
  private _visible = false;
  private _disposed = false;

  constructor({ resolution = 384, renderOrder = 4, doubleSided = true, depthWrite = false, name }: MirrorOptions = {}) {
    this.doubleSided = doubleSided;
    this._resolution = clampResolution(resolution);
    this.surface = makeShape(fx, {
      name: name ? `${name}:mirror` : "Mirror",
      source: mirrorWesl,
      geometry: uprightQuad(),
      blend: "blend",
      doubleSided: true,
      depthWrite,
      uniforms: {
        uAnchor: new THREE.Vector3(),
        uSize: new THREE.Vector2(DEFAULTS.width, DEFAULTS.height),
        uAxisX: new THREE.Vector3(1, 0, 0),
        uAxisY: new THREE.Vector3(0, 0, 1),
        uDoubleSided: doubleSided ? 1 : 0,
        uRoughness: DEFAULTS.roughness,
        uBlurRadius: DEFAULTS.blurRadius,
        uBlurTaps: DEFAULTS.blurTaps,
        uRoughStretch: DEFAULTS.roughStretch,
        uReflectivity: DEFAULTS.reflectivity,
        uFresnel: DEFAULTS.fresnel,
        uFresnelPower: DEFAULTS.fresnelPower,
        uRipple: DEFAULTS.ripple,
        uRippleScale: DEFAULTS.rippleScale,
        uRippleSpeed: DEFAULTS.rippleSpeed,
        uOpacity: DEFAULTS.opacity,
        uEdgeFade: DEFAULTS.edgeFade,
        uCorner: DEFAULTS.corner,
        uSeed: DEFAULTS.seed,
        uColorTint: new THREE.Color(DEFAULTS.colorTint),
        uColorBase: new THREE.Color(DEFAULTS.colorBase),
      },
    });
    this.shapes.push(this.surface);
    this.mesh = this.surface.mesh;
    this.material = this.surface.material;
    this.mesh.name = name || "Mirror";
    this.mesh.renderOrder = renderOrder;
    this.mesh.visible = false;
  }

  /** What to add to the spell's group. */
  get object3D(): THREE.Mesh {
    return this.mesh;
  }

  /** One: the surface. */
  get drawCalls(): number {
    return 1;
  }

  /** The reflection picture's edge in pixels. */
  get resolution(): number {
    return this._resolution;
  }

  /** Visible mirrors are counted in `mirrorBudget.live`. */
  get visible(): boolean {
    return this._visible;
  }

  set visible(v: boolean) {
    const on = !!v && !this._disposed;
    if (on === this._visible) return;
    this._visible = on;
    this.mesh.visible = on;
    mirrorBudget.live = on ? mirrorBudget.live + 1 : Math.max(0, mirrorBudget.live - 1);
    mirrorBudget.rendered = mirrorBudget.live;
  }

  /** Puts the plane somewhere (every frame): `anchor` its centre, `normal` the surface normal
   * (world up for a floor), `along` an in-plane hint for the `width` axis, made square to the
   * normal. */
  setPlacement(anchor: THREE.Vector3, normal: THREE.Vector3, along: THREE.Vector3): this {
    const u = this.surface.u;
    _normal.copy(normal).normalize();
    _ax.copy(along);
    _ax.addScaledVector(_normal, -_ax.dot(_normal));
    if (_ax.lengthSq() < 1e-8) {
      // `along` was parallel to the normal: any in-plane axis will do.
      _ax.set(1, 0, 0).addScaledVector(_normal, -_normal.x);
      if (_ax.lengthSq() < 1e-8) _ax.set(0, 0, 1).addScaledVector(_normal, -_normal.z);
    }
    _ax.normalize();
    _ay.crossVectors(_normal, _ax).normalize();
    u.uAnchor.value.copy(anchor);
    u.uAxisX.value.copy(_ax);
    u.uAxisY.value.copy(_ay);
    return this;
  }

  /** Feeds it a frame's numbers (every frame). */
  update(p: MirrorParams): this {
    const u = this.surface.u;

    u.uSize.value.set(num(p.width, DEFAULTS.width), num(p.height, DEFAULTS.height));

    u.uRoughness.value = num(p.roughness, DEFAULTS.roughness);
    u.uBlurRadius.value = num(p.blurRadius, DEFAULTS.blurRadius);
    u.uBlurTaps.value = num(p.blurTaps, DEFAULTS.blurTaps);
    u.uRoughStretch.value = num(p.roughStretch, DEFAULTS.roughStretch);

    u.uReflectivity.value = num(p.reflectivity, DEFAULTS.reflectivity);
    u.uFresnel.value = num(p.fresnel, DEFAULTS.fresnel);
    u.uFresnelPower.value = num(p.fresnelPower, DEFAULTS.fresnelPower);

    u.uRipple.value = num(p.ripple, DEFAULTS.ripple);
    u.uRippleScale.value = num(p.rippleScale, DEFAULTS.rippleScale);
    u.uRippleSpeed.value = num(p.rippleSpeed, DEFAULTS.rippleSpeed);

    u.uOpacity.value = num(p.opacity, DEFAULTS.opacity);
    u.uEdgeFade.value = num(p.edgeFade, DEFAULTS.edgeFade);
    u.uCorner.value = num(p.corner, DEFAULTS.corner);
    u.uSeed.value = num(p.seed, DEFAULTS.seed);

    putColor(u.uColorTint.value, p.colorTint || undefined, DEFAULTS.colorTint);
    putColor(u.uColorBase.value, p.colorBase || undefined, DEFAULTS.colorBase);

    this.priority = num(p.priority, DEFAULTS.priority);
    this._resolution = clampResolution(num(p.resolution, DEFAULTS.resolution));
    return this;
  }

  dispose(): void {
    this.visible = false;
    this._disposed = true;
    this.material.dispose();
    this.mesh.parent?.remove(this.mesh);
  }
}
