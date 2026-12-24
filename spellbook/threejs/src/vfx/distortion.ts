// Refraction emitters (the reference's vfx/Distortion.js): a quad, or a hull, that shifts the
// scene seen through it. Heat shimmer, a gravity lens, a shock ring, a vacuum blade and a
// refracting hull.
//
// The reference draws these into an offset buffer that a later pass bends the frame by. Here the
// shape reads the frame behind it directly (the "refract" blend), so there is no buffer and no
// pass: the emitter's maths and that pass's decode are both in distortion.wesl.
//
// Amplitude and mask are separate: `strength` is how far the scene moves, the mode's own falloff
// (`window`, `spread`, `wake`, `cut`) and `opacity` are where. Fade an emitter with `opacity`.
// Magnitudes are fractions of the screen's width, not metres; `perspective` 1 makes one shrink
// with distance like a thing in the world.
//
//   // In createShaders():
//   this.blade = new DistortionField({ mode: DistortionMode.BLADE, facing: DistortionFacing.WORLD, renderOrder: 2, name: "slipstream.blade" });
//   this.group.add(this.blade.object3D);
//   this.shapes.push(...this.blade.shapes);
//   // In onSpawn():   this.blade.visible = true;
//   // Each frame:     this.blade.setBasis(axis, up); this.blade.setAnchor(anchor); this.blade.update({ width, height, cut, strength });
//   // In onDestroy(): this.blade.visible = false;
//
// A hull (`geometry`) needs normals; it is placed by its mesh (`object3D.position`, `.quaternion`,
// `.scale`), read in `update`.

import * as THREE from "three/webgpu";
import { putColor } from "../color";
import { fx } from "../frame";
import { settings } from "../settings";
import { makeShape, type Shape } from "../wesl";
import distortionWesl from "./distortion.wesl?raw";
import edgeWesl from "./distortion_edge.wesl?raw";

export const DistortionMode = Object.freeze({
  /** Shimmer rising off something hot, strongest at its base. */
  HEAT: 0,
  /** A gravity well: the shift goes as 1/r² inside a falloff. */
  LENS: 1,
  /** A travelling ring of compression then rarefaction. */
  SHOCK: 2,
  /** A razor-thin plane, strongest seen edge-on, with a hairline at its cutting edge. */
  BLADE: 3,
  /** A hull that bends what is behind it along its own normal. */
  REFRACT: 4,
});

/** How an emitter's quad faces. */
export const DistortionFacing = Object.freeze({
  /** Faces the camera. */
  BILLBOARD: "billboard",
  /** Stands along the world's up and turns about it to face the camera. */
  UPRIGHT: "upright",
  /** Lies flat on the floor. */
  GROUND: "ground",
  /** Along the axes given with `setBasis()`. */
  WORLD: "world",
});

const FACING_NUMBER: Record<string, number> = { billboard: 0, upright: 1, ground: 2, world: 3 };

// Emitters draw after a spell's other shapes: the reference bends the finished frame.
const ORDER = 100;

const DEFAULTS = {
  strength: 0.35,
  opacity: 1,
  seed: 0,
  depthReject: 1,
  depthFade: 0.35,
  perspective: 0,
  perspectiveRef: 12,

  // Lens and shock.
  radius: 3,
  window: 0.55,
  core: 0.16,
  maxOffset: 1.6,
  invert: 0,
  fold: 0,
  swirl: 0,

  // Shock.
  wave: 1,
  thickness: 0.45,
  compression: 1,
  rarefaction: 0.7,
  rings: 1,
  ringGap: 0.9,
  ringDecay: 0.8,

  // Heat.
  frequency: 1.1,
  speed: 1.4,
  sourceBias: 1.4,
  spread: 0.8,
  vertical: 0.35,
  flicker: 0.25,

  // Blade.
  cut: 1,
  grazing: 1.5,
  edge: 0.06,
  edgeGain: 2.2,
  wake: 1,
  edgeGlow: 3,
  edgeColor: "#ffffff",

  // Blade and refract.
  ripple: 0,
  rippleScale: 1.6,
  rippleSpeed: 1.2,

  // Refract.
  power: 1.6,
};

/** An emitter's numbers for a frame: what is left out reads as the default. */
export type DistortionParams = Partial<Omit<typeof DEFAULTS, "edgeColor">> & {
  /** The quad's size in metres (a hull's comes from its mesh). */
  width?: number;
  height?: number;
  edgeColor?: string | THREE.Color;
};

export interface DistortionOptions {
  mode?: number;
  /** Left out: by the mode (a hull and a blade the world's axes, heat upright, the rest facing
   * the camera). */
  facing?: string;
  /** A hull to draw instead of the quad (with normals): for `DistortionMode.REFRACT`. */
  geometry?: THREE.BufferGeometry | null;
  /** Draws the blade's bright hairline too (`DistortionMode.BLADE` only). */
  edge?: boolean;
  renderOrder?: number;
  name?: string;
}

// Where the anchor sits on the quad: heat rises from its base, a blade is drawn from its near end.
const PIVOT: Record<number, [number, number]> = {
  [DistortionMode.HEAT]: [0.5, 0],
  [DistortionMode.LENS]: [0.5, 0.5],
  [DistortionMode.SHOCK]: [0.5, 0.5],
  [DistortionMode.BLADE]: [0, 0.5],
  [DistortionMode.REFRACT]: [0.5, 0.5],
};

const num = (v: number | undefined | null, d: number): number => (v === undefined || v === null ? d : v);

const _ax = new THREE.Vector3();
const _ay = new THREE.Vector3();
const _n = new THREE.Vector3();

let _quad: THREE.BufferGeometry | null = null;

/** The emitters' own unit quad, standing in the xy plane (never disposed by its users). */
function quad(): THREE.BufferGeometry {
  if (!_quad) {
    _quad = new THREE.PlaneGeometry(1, 1);
    _quad.name = "vfx.distortionQuad";
    // (The shader reads a hull's normal from here; a quad's is unread.)
    _quad.setAttribute("fx0", new THREE.BufferAttribute(new Float32Array(4 * 4), 4));
  }
  return _quad;
}

/** Gives a hull what the shader reads: its normals as the first extra attribute, and uvs. */
function prepareHull(geometry: THREE.BufferGeometry): void {
  const normal = geometry.getAttribute("normal");
  if (!normal) throw new Error("DistortionField: a hull needs normals.");
  // The same attribute under a second name, so a hull that rewrites its normals stays right.
  if (!geometry.getAttribute("fx0")) geometry.setAttribute("fx0", normal);
  if (!geometry.getAttribute("uv")) geometry.setAttribute("uv", new THREE.BufferAttribute(new Float32Array(geometry.getAttribute("position").count * 2), 2));
}

export class DistortionField {
  readonly mode: number;
  readonly facing: string;
  readonly isHull: boolean;
  /** Its shapes (the emitter, then the blade's hairline if it has one): add them to the spell's
   * `shapes`. */
  readonly shapes: Shape[] = [];
  readonly mesh: THREE.Mesh;
  readonly material: THREE.Material;
  edgeMesh: THREE.Mesh | null = null;
  edgeMaterial: THREE.Material | null = null;
  private readonly field: Shape;
  private edgeShape: Shape | null = null;
  private shown = false;

  constructor({ mode = DistortionMode.HEAT as number, facing, geometry = null, edge = false, renderOrder = 0, name }: DistortionOptions = {}) {
    this.mode = mode;
    this.isHull = geometry !== null;
    this.facing =
      facing ||
      (this.isHull ? DistortionFacing.WORLD : mode === DistortionMode.HEAT ? DistortionFacing.UPRIGHT : mode === DistortionMode.BLADE ? DistortionFacing.WORLD : DistortionFacing.BILLBOARD);
    const pivot = PIVOT[mode] || [0.5, 0.5];
    if (geometry) prepareHull(geometry);

    this.field = makeShape(fx, {
      name: name ? `${name}:distortion` : "DistortionField",
      source: distortionWesl,
      geometry: geometry || quad(),
      blend: "refract",
      readsDepth: true,
      // Opaque things in front cut it through `depthReject`, feathered, as the reference's do.
      depthTest: false,
      doubleSided: !this.isHull,
      uniforms: {
        uMode: mode, uFacing: FACING_NUMBER[this.facing] ?? 0, uHull: this.isHull ? 1 : 0,
        uAnchor: new THREE.Vector3(), uSize: new THREE.Vector2(1, 1), uPivot: new THREE.Vector2(pivot[0], pivot[1]),
        uAxisX: new THREE.Vector3(1, 0, 0), uAxisY: new THREE.Vector3(0, 1, 0),
        uHullC0: new THREE.Vector3(1, 0, 0), uHullC1: new THREE.Vector3(0, 1, 0), uHullC2: new THREE.Vector3(0, 0, 1), uHullC3: new THREE.Vector3(),
        uStrength: DEFAULTS.strength, uOpacity: DEFAULTS.opacity, uSeed: DEFAULTS.seed,
        uDepthReject: DEFAULTS.depthReject, uDepthFade: DEFAULTS.depthFade, uPerspective: DEFAULTS.perspective, uPerspectiveRef: DEFAULTS.perspectiveRef,
        uPostScale: 0.045,
        uRadius: DEFAULTS.radius, uWindow: DEFAULTS.window, uCore: DEFAULTS.core, uMaxOffset: DEFAULTS.maxOffset, uInvert: DEFAULTS.invert, uFold: DEFAULTS.fold, uSwirl: DEFAULTS.swirl,
        uWave: DEFAULTS.wave, uThickness: DEFAULTS.thickness, uCompression: DEFAULTS.compression, uRarefaction: DEFAULTS.rarefaction,
        uRings: DEFAULTS.rings, uRingGap: DEFAULTS.ringGap, uRingDecay: DEFAULTS.ringDecay,
        uFrequency: DEFAULTS.frequency, uSpeed: DEFAULTS.speed, uSourceBias: DEFAULTS.sourceBias, uSpread: DEFAULTS.spread, uVertical: DEFAULTS.vertical, uFlicker: DEFAULTS.flicker,
        uCut: DEFAULTS.cut, uGrazing: DEFAULTS.grazing, uEdge: DEFAULTS.edge, uEdgeGain: DEFAULTS.edgeGain, uWake: DEFAULTS.wake,
        uRipple: DEFAULTS.ripple, uRippleScale: DEFAULTS.rippleScale, uRippleSpeed: DEFAULTS.rippleSpeed,
        uPower: DEFAULTS.power,
        uShaderIntensity: 1,
      },
    });
    this.shapes.push(this.field);
    this.mesh = this.field.mesh;
    this.material = this.field.material;
    this.mesh.name = name || "DistortionField";
    this.mesh.renderOrder = ORDER + renderOrder;
    this.mesh.visible = false;

    if (edge && mode === DistortionMode.BLADE) {
      const u = this.field.u;
      this.edgeShape = makeShape(fx, {
        name: name ? `${name}:edge` : "DistortionBladeEdge",
        source: edgeWesl,
        geometry: quad(),
        blend: "add",
        uniforms: {
          uFacing: FACING_NUMBER[this.facing] ?? 0,
          // The emitter's own vectors, so the hairline follows it.
          uAnchor: u.uAnchor.value, uSize: u.uSize.value, uPivot: u.uPivot.value, uAxisX: u.uAxisX.value, uAxisY: u.uAxisY.value,
          uCut: DEFAULTS.cut, uEdge: DEFAULTS.edge, uOpacity: DEFAULTS.opacity,
          uColorEdge: new THREE.Color(DEFAULTS.edgeColor), uEdgeGlow: DEFAULTS.edgeGlow, uGlobalGlow: 1,
        },
      });
      this.shapes.push(this.edgeShape);
      this.edgeMesh = this.edgeShape.mesh;
      this.edgeMaterial = this.edgeShape.material;
      this.edgeMesh.name = `${name || "DistortionField"}:edge`;
      this.edgeMesh.renderOrder = 14;
      this.edgeMesh.visible = false;
      this.mesh.add(this.edgeMesh);
    }
  }

  /** What to add to the spell's group. */
  get object3D(): THREE.Mesh {
    return this.mesh;
  }

  get visible(): boolean {
    return this.shown;
  }

  set visible(v: boolean) {
    const on = !!v;
    this.shown = on;
    this.mesh.visible = on;
    if (this.edgeMesh) this.edgeMesh.visible = on;
  }

  /** The point in the spell's space the quad is built round. A hull keeps it as its centre for
   * the maths that needs one. */
  setAnchor(v: THREE.Vector3): this {
    this.field.u.uAnchor.value.copy(v);
    return this;
  }

  setAnchorXYZ(x: number, y: number, z: number): this {
    this.field.u.uAnchor.value.set(x, y, z);
    return this;
  }

  /** The quad's axes for `DistortionFacing.WORLD`: `along` is its local +X, and its +Y is `up`
   * made square to it. */
  setBasis(along: THREE.Vector3, up: THREE.Vector3): this {
    _ax.copy(along).normalize();
    _n.crossVectors(_ax, up).normalize();
    _ay.crossVectors(_n, _ax).normalize();
    this.field.u.uAxisX.value.copy(_ax);
    this.field.u.uAxisY.value.copy(_ay);
    return this;
  }

  /** Feeds it a frame's numbers. */
  update(p: DistortionParams): this {
    const u = this.field.u;
    const g = settings.global;

    if (this.isHull) {
      // The hull's own place, turn and size (the reference's model matrix).
      this.mesh.updateMatrix();
      const e = this.mesh.matrix.elements;
      u.uHullC0.value.set(e[0], e[1], e[2]);
      u.uHullC1.value.set(e[4], e[5], e[6]);
      u.uHullC2.value.set(e[8], e[9], e[10]);
      u.uHullC3.value.set(e[12], e[13], e[14]);
    } else {
      u.uSize.value.set(num(p.width, 1), num(p.height, 1));
    }

    const opacity = num(p.opacity, DEFAULTS.opacity);
    const cut = num(p.cut, DEFAULTS.cut);
    const edge = num(p.edge, DEFAULTS.edge);
    u.uOpacity.value = opacity;
    u.uCut.value = cut;
    u.uEdge.value = edge;

    u.uStrength.value = num(p.strength, DEFAULTS.strength);
    u.uSeed.value = num(p.seed, DEFAULTS.seed);
    u.uDepthReject.value = num(p.depthReject, DEFAULTS.depthReject);
    u.uDepthFade.value = num(p.depthFade, DEFAULTS.depthFade);
    u.uPerspective.value = num(p.perspective, DEFAULTS.perspective);
    u.uPerspectiveRef.value = num(p.perspectiveRef, DEFAULTS.perspectiveRef);

    // The reference's master gain (its post setting is 1).
    u.uPostScale.value = g.distortion;
    u.uShaderIntensity.value = g.shaderIntensity;

    u.uRadius.value = num(p.radius, DEFAULTS.radius);
    u.uWindow.value = num(p.window, DEFAULTS.window);
    u.uCore.value = num(p.core, DEFAULTS.core);
    u.uMaxOffset.value = num(p.maxOffset, DEFAULTS.maxOffset);
    u.uInvert.value = num(p.invert, DEFAULTS.invert);
    u.uFold.value = num(p.fold, DEFAULTS.fold);
    u.uSwirl.value = num(p.swirl, DEFAULTS.swirl);

    u.uWave.value = num(p.wave, DEFAULTS.wave);
    u.uThickness.value = num(p.thickness, DEFAULTS.thickness);
    u.uCompression.value = num(p.compression, DEFAULTS.compression);
    u.uRarefaction.value = num(p.rarefaction, DEFAULTS.rarefaction);
    u.uRings.value = num(p.rings, DEFAULTS.rings);
    u.uRingGap.value = num(p.ringGap, DEFAULTS.ringGap);
    u.uRingDecay.value = num(p.ringDecay, DEFAULTS.ringDecay);

    u.uFrequency.value = num(p.frequency, DEFAULTS.frequency);
    u.uSpeed.value = num(p.speed, DEFAULTS.speed);
    u.uSourceBias.value = num(p.sourceBias, DEFAULTS.sourceBias);
    u.uSpread.value = num(p.spread, DEFAULTS.spread);
    u.uVertical.value = num(p.vertical, DEFAULTS.vertical);
    u.uFlicker.value = num(p.flicker, DEFAULTS.flicker);

    u.uGrazing.value = num(p.grazing, DEFAULTS.grazing);
    u.uEdgeGain.value = num(p.edgeGain, DEFAULTS.edgeGain);
    u.uWake.value = num(p.wake, DEFAULTS.wake);

    u.uRipple.value = num(p.ripple, DEFAULTS.ripple);
    u.uRippleScale.value = num(p.rippleScale, DEFAULTS.rippleScale);
    u.uRippleSpeed.value = num(p.rippleSpeed, DEFAULTS.rippleSpeed);

    u.uPower.value = num(p.power, DEFAULTS.power);

    if (this.edgeShape) {
      const e = this.edgeShape.u;
      e.uCut.value = cut;
      e.uEdge.value = edge;
      e.uOpacity.value = opacity;
      putColor(e.uColorEdge.value, p.edgeColor, DEFAULTS.edgeColor);
      e.uEdgeGlow.value = num(p.edgeGlow, DEFAULTS.edgeGlow);
      e.uGlobalGlow.value = g.glow;
    }
    return this;
  }

  dispose(): void {
    this.visible = false;
    this.material.dispose();
    this.edgeMaterial?.dispose();
    this.mesh.parent?.remove(this.mesh);
  }
}
