// A hole, not a decal (the reference's vfx/Portal.js): a disc or a slit with something behind it.
//
// One shape, drawn premultiplied: the interior is opaque black with three parallaxing star shells
// and a nebula (it removes the stage), the fracture rim and its crown of cracks are added light.
// `open` is not a scale: it sweeps a threshold over a ragged field, so the hole tears open and
// closes in the same places. `parallax` (1 is geometrically honest) is the number that makes it a
// hole in space instead of a hole in a wall.
//
// The depth test is on and depth writing off, so nearer solid things hide it; with `writeDepth`
// the solid part of the hole also writes depth (hiding later transparents, with a hard edge).
//
//   // In createShaders():
//   this.rift = new Portal({ renderOrder: 7, name: "voidrift.rift" });
//   this.group.add(this.rift.object3D);
//   this.shapes.push(...this.rift.shapes);
//   // Each frame:     this.rift.setPlacement(centre, this.direction, up); this.rift.update({ radiusX, radiusY, open, seam });
//   // In onDestroy(): this.rift.visible = false;
//
// Pair it with a DistortionField in LENS mode at the same anchor for the ring of bent floor round
// the edge: the portal bends nothing itself.

import * as THREE from "three/webgpu";
import { putColor } from "../color";
import { fx } from "../frame";
import { settings } from "../settings";
import { makeShape, type Shape } from "../wesl";
import { uprightQuad } from "./quads";
import portalWesl from "./portal.wesl?raw";

/** A portal that is visible on the first frame (the reference's DEFAULTS). */
const DEFAULTS = {
  radiusX: 1.6,
  radiusY: 1.6,
  margin: 0.45,
  open: 1,
  seam: 0,
  tearJag: 0.65,
  tearScale: 1.8,
  tearCrawl: 0.12,
  edgeSoft: 0.045,
  seed: 0,
  opacity: 1,

  rim: 0.035,
  rimGlow: 2.4,
  core: 0.01,
  coreGlow: 5,
  throat: 0.16,
  throatGlow: 0.6,

  crackCount: 14,
  crackWidth: 0.09,
  crackLength: 0.22,
  crackGlow: 1.8,

  parallax: 1.6,
  swirl: 0.05,
  interiorFade: 0.35,

  starSize: 0.045,
  starTwinkle: 0.35,
  starGain: 1,
  starScaleA: 2.6,
  starScaleB: 5.2,
  starScaleC: 9.5,
  starDepthA: 2.5,
  starDepthB: 7,
  starDepthC: 18,
  starDriftA: 0.03,
  starDriftB: 0.017,
  starDriftC: 0.008,

  nebulaScale: 0.22,
  nebulaSpeed: 0.05,
  nebulaGain: 0.55,
  nebulaDepth: 11,

  colorVoid: "#000000",
  colorRim: "#b07aff",
  colorCore: "#ffffff",
  colorCrack: "#8a5fd0",
  colorThroat: "#3a1a6a",
  colorStarA: "#ffffff",
  colorStarB: "#c0d0ff",
  colorStarC: "#8a7aff",
  colorNebulaA: "#12061f",
  colorNebulaB: "#5a2ea0",
};

type ColorKey = "colorVoid" | "colorRim" | "colorCore" | "colorCrack" | "colorThroat" | "colorStarA" | "colorStarB" | "colorStarC" | "colorNebulaA" | "colorNebulaB";

/** A portal's numbers for a frame: what is left out reads as the default. */
export type PortalParams = Partial<Omit<typeof DEFAULTS, ColorKey>> & Partial<Record<ColorKey, string | THREE.Color>>;

export interface PortalOptions {
  /** Face the camera instead of using `setPlacement`. */
  billboard?: boolean;
  /** Punch the aperture into the depth buffer. */
  writeDepth?: boolean;
  renderOrder?: number;
  name?: string;
}

const num = (v: number | undefined | null, d: number): number => (v === undefined || v === null ? d : v);

const _ax = new THREE.Vector3();
const _ay = new THREE.Vector3();
const _n = new THREE.Vector3();

export class Portal {
  /** Its shape: add it to the spell's `shapes`. */
  readonly shapes: Shape[] = [];
  readonly mesh: THREE.Mesh;
  readonly material: THREE.Material;
  private readonly surface: Shape;

  constructor({ billboard = false, writeDepth = false, renderOrder = 6, name = "Portal" }: PortalOptions = {}) {
    const c = () => new THREE.Color();
    this.surface = makeShape(fx, {
      name: `${name}:surface`,
      source: portalWesl,
      geometry: uprightQuad(),
      blend: "premultiplied",
      doubleSided: true,
      uniforms: {
        uBillboard: billboard ? 1 : 0, uWriteDepth: writeDepth ? 1 : 0,
        uAnchor: new THREE.Vector3(), uSize: new THREE.Vector2(1, 1), uAxisX: new THREE.Vector3(1, 0, 0), uAxisY: new THREE.Vector3(0, 1, 0),
        uRadii: new THREE.Vector2(DEFAULTS.radiusX, DEFAULTS.radiusY),
        uOpen: DEFAULTS.open, uSeam: DEFAULTS.seam, uTearJag: DEFAULTS.tearJag, uTearScale: DEFAULTS.tearScale, uTearCrawl: DEFAULTS.tearCrawl,
        uEdgeSoft: DEFAULTS.edgeSoft, uSeed: DEFAULTS.seed, uOpacity: DEFAULTS.opacity,
        uRim: DEFAULTS.rim, uRimGlow: DEFAULTS.rimGlow, uCore: DEFAULTS.core, uCoreGlow: DEFAULTS.coreGlow, uThroat: DEFAULTS.throat, uThroatGlow: DEFAULTS.throatGlow,
        uCrackCount: DEFAULTS.crackCount, uCrackWidth: DEFAULTS.crackWidth, uCrackLength: DEFAULTS.crackLength, uCrackGlow: DEFAULTS.crackGlow,
        uParallax: DEFAULTS.parallax, uSwirl: DEFAULTS.swirl, uInteriorFade: DEFAULTS.interiorFade,
        uStarSize: DEFAULTS.starSize, uStarTwinkle: DEFAULTS.starTwinkle, uStarGain: DEFAULTS.starGain,
        uStarScale: new THREE.Vector3(DEFAULTS.starScaleA, DEFAULTS.starScaleB, DEFAULTS.starScaleC),
        uStarDepth: new THREE.Vector3(DEFAULTS.starDepthA, DEFAULTS.starDepthB, DEFAULTS.starDepthC),
        uStarDrift: new THREE.Vector3(DEFAULTS.starDriftA, DEFAULTS.starDriftB, DEFAULTS.starDriftC),
        uNebulaScale: DEFAULTS.nebulaScale, uNebulaSpeed: DEFAULTS.nebulaSpeed, uNebulaGain: DEFAULTS.nebulaGain, uNebulaDepth: DEFAULTS.nebulaDepth,
        uColorVoid: c(), uColorRim: c(), uColorCore: c(), uColorCrack: c(), uColorThroat: c(),
        uColorStarA: c(), uColorStarB: c(), uColorStarC: c(), uColorNebulaA: c(), uColorNebulaB: c(),
        uGlobalGlow: 1, uShaderIntensity: 1,
      },
    });
    this.shapes.push(this.surface);
    this.mesh = this.surface.mesh;
    this.material = this.surface.material;
    // Premultiplied shapes don't write depth unless asked.
    this.material.depthWrite = writeDepth;
    this.mesh.name = name;
    this.mesh.renderOrder = renderOrder;
    this.mesh.visible = false;
    this.update({});
  }

  /** What to add to the spell's group. */
  get object3D(): THREE.Mesh {
    return this.mesh;
  }

  get visible(): boolean {
    return this.mesh.visible;
  }

  set visible(v: boolean) {
    this.mesh.visible = !!v;
  }

  /** Places the aperture: `anchor` its centre, `along` its local +X (a slit's length), `up` its
   * local +Y made square to it. The plane faces `along × up`. */
  setPlacement(anchor: THREE.Vector3, along: THREE.Vector3, up: THREE.Vector3): this {
    const u = this.surface.u;
    u.uAnchor.value.copy(anchor);
    _ax.copy(along).normalize();
    _n.crossVectors(_ax, up).normalize();
    _ay.crossVectors(_n, _ax).normalize();
    u.uAxisX.value.copy(_ax);
    u.uAxisY.value.copy(_ay);
    return this;
  }

  /** Feeds it a frame's numbers (every frame). */
  update(p: PortalParams): this {
    const u = this.surface.u;
    const g = settings.global;

    const rx = num(p.radiusX, DEFAULTS.radiusX);
    const ry = num(p.radiusY, DEFAULTS.radiusY);
    const margin = num(p.margin, DEFAULTS.margin);
    u.uRadii.value.set(rx, ry);
    // The quad holds the aperture and the crown of cracks.
    u.uSize.value.set(rx * 2 * (1 + margin), ry * 2 * (1 + margin));

    u.uOpen.value = num(p.open, DEFAULTS.open);
    u.uSeam.value = num(p.seam, DEFAULTS.seam);
    u.uTearJag.value = num(p.tearJag, DEFAULTS.tearJag);
    u.uTearScale.value = num(p.tearScale, DEFAULTS.tearScale);
    u.uTearCrawl.value = num(p.tearCrawl, DEFAULTS.tearCrawl);
    u.uEdgeSoft.value = num(p.edgeSoft, DEFAULTS.edgeSoft);
    u.uSeed.value = num(p.seed, DEFAULTS.seed);
    u.uOpacity.value = num(p.opacity, DEFAULTS.opacity);

    u.uRim.value = num(p.rim, DEFAULTS.rim);
    u.uRimGlow.value = num(p.rimGlow, DEFAULTS.rimGlow);
    u.uCore.value = num(p.core, DEFAULTS.core);
    u.uCoreGlow.value = num(p.coreGlow, DEFAULTS.coreGlow);
    u.uThroat.value = num(p.throat, DEFAULTS.throat);
    u.uThroatGlow.value = num(p.throatGlow, DEFAULTS.throatGlow);

    u.uCrackCount.value = num(p.crackCount, DEFAULTS.crackCount);
    u.uCrackWidth.value = num(p.crackWidth, DEFAULTS.crackWidth);
    u.uCrackLength.value = num(p.crackLength, DEFAULTS.crackLength);
    u.uCrackGlow.value = num(p.crackGlow, DEFAULTS.crackGlow);

    u.uParallax.value = num(p.parallax, DEFAULTS.parallax);
    u.uSwirl.value = num(p.swirl, DEFAULTS.swirl);
    u.uInteriorFade.value = num(p.interiorFade, DEFAULTS.interiorFade);

    u.uStarSize.value = num(p.starSize, DEFAULTS.starSize);
    u.uStarTwinkle.value = num(p.starTwinkle, DEFAULTS.starTwinkle);
    u.uStarGain.value = num(p.starGain, DEFAULTS.starGain);
    u.uStarScale.value.set(num(p.starScaleA, DEFAULTS.starScaleA), num(p.starScaleB, DEFAULTS.starScaleB), num(p.starScaleC, DEFAULTS.starScaleC));
    u.uStarDepth.value.set(num(p.starDepthA, DEFAULTS.starDepthA), num(p.starDepthB, DEFAULTS.starDepthB), num(p.starDepthC, DEFAULTS.starDepthC));
    u.uStarDrift.value.set(num(p.starDriftA, DEFAULTS.starDriftA), num(p.starDriftB, DEFAULTS.starDriftB), num(p.starDriftC, DEFAULTS.starDriftC));

    u.uNebulaScale.value = num(p.nebulaScale, DEFAULTS.nebulaScale);
    u.uNebulaSpeed.value = num(p.nebulaSpeed, DEFAULTS.nebulaSpeed);
    u.uNebulaGain.value = num(p.nebulaGain, DEFAULTS.nebulaGain);
    u.uNebulaDepth.value = num(p.nebulaDepth, DEFAULTS.nebulaDepth);

    putColor(u.uColorVoid.value, p.colorVoid || undefined, DEFAULTS.colorVoid);
    putColor(u.uColorRim.value, p.colorRim || undefined, DEFAULTS.colorRim);
    putColor(u.uColorCore.value, p.colorCore || undefined, DEFAULTS.colorCore);
    putColor(u.uColorCrack.value, p.colorCrack || undefined, DEFAULTS.colorCrack);
    putColor(u.uColorThroat.value, p.colorThroat || undefined, DEFAULTS.colorThroat);
    putColor(u.uColorStarA.value, p.colorStarA || undefined, DEFAULTS.colorStarA);
    putColor(u.uColorStarB.value, p.colorStarB || undefined, DEFAULTS.colorStarB);
    putColor(u.uColorStarC.value, p.colorStarC || undefined, DEFAULTS.colorStarC);
    putColor(u.uColorNebulaA.value, p.colorNebulaA || undefined, DEFAULTS.colorNebulaA);
    putColor(u.uColorNebulaB.value, p.colorNebulaB || undefined, DEFAULTS.colorNebulaB);

    // The reference's shared glow and shader intensity.
    u.uGlobalGlow.value = g.glow;
    u.uShaderIntensity.value = g.shaderIntensity;
    return this;
  }

  dispose(): void {
    this.mesh.visible = false;
    this.material.dispose();
    this.mesh.parent?.remove(this.mesh);
  }
}
