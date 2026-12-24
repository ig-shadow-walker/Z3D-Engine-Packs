// A lens flare anchored to a world point (the reference's vfx/LensFlare.js): the core with its iris
// starburst and halo, the anamorphic streak, the wide iris ring and a train of ghosts along the
// line from the source through the frame's centre.
//
// It belongs to the camera, not the world: one instanced quad drawn after everything with no
// depth test, placed in NDC by its shader (sizes are fractions of the frame), and dimmed by hand:
// the depth buffer is read round the source's screen point with a disc of taps, and the whole
// flare is scaled by the share of that disc that is showing. One draw call for every element.
//
//   const _f = lensFlareParams();                 // module scope
//   // In createShaders():
//   this.flare = new LensFlare({ ghosts: 8, name: "solarlens" });
//   this.group.add(this.flare.object3D);
//   this.shapes.push(...this.flare.shapes);
//   // Each frame:
//   this.flare.setAnchor(point);
//   _f.intensity = ...; this.flare.update(_f);
//   this.flare.visible = _f.intensity > 0.005;

import * as THREE from "three/webgpu";
import { putColor } from "../color";
import { fx } from "../frame";
import { settings } from "../settings";
import { makeShape, type Shape } from "../wesl";
import lensFlareWesl from "./lens_flare.wesl?raw";

/** Instance roles, in instance order. */
export const FlareRole = Object.freeze({
  /** The source itself: hot core, iris starburst, tight halo. */
  CORE: 0,
  /** The horizontal anamorphic smear. */
  STREAK: 1,
  /** The wide, dim, chromatic iris ring. */
  RING: 2,
  /** Index 3 and up: the ghost train. */
  GHOST: 3,
});

/** Elements that exist whatever the ghost count. */
const FIXED_INSTANCES = 3;

/** The most ghosts a flare can hold. */
export const MAX_FLARE_GHOSTS = 8;

/** The occlusion kernel's ceiling. */
const MAX_OCC_TAPS = 9;

/** Every key with its default (the reference's DEFAULTS). Sizes are fractions of the frame's
 * height unless said otherwise. */
const DEFAULTS = {
  // Master.
  intensity: 1, // multiplies every element
  opacity: 1,
  seed: 0, // spike jitter, ghost scatter, streak grain
  headroom: 6, // linear-light ceiling of the hue-preserving shoulder

  // Occlusion.
  occlusion: 1, // 0..1: how much the depth test dims the flare
  occRadius: 0.02, // screen fraction: the source's apparent half-size
  occTaps: 7, // 1..9 kernel taps
  occFade: 0.6, // metres over which the depth compare feathers
  occSpin: 0, // radians: turns the kernel off the pixel grid

  // Framing.
  edgeStart: 0.8, // |NDC| where the flare starts fading out of frame
  edgeEnd: 1.35, // |NDC| where it is gone

  // Core and starburst.
  coreSize: 0.02,
  coreGlow: 2.4,
  burstBlades: 6, // odd counts throw twice as many spikes
  burstLength: 0.12,
  burstSharp: 26,
  burstJitter: 0.35, // 0..1 per-spike length variation
  burstSpin: 0.35, // radians
  haloSize: 0.05,
  haloWidth: 0.35, // a fraction of haloSize
  haloGlow: 0.7,

  // Anamorphic streak.
  streakLength: 0.3, // a fraction of the frame's WIDTH, per side
  streakThickness: 0.014,
  streakFalloff: 2.2,
  streakTight: 9,
  streakGlow: 1.3,
  streakTilt: 0, // radians off horizontal
  streakGrain: 0.35,
  streakChroma: 0.7, // 0..1 mix towards colorStreakEdge at the ends

  // Ghost train.
  ghosts: 5, // 0..8
  ghostSpacing: 0.34, // the first ghost, a fraction of source to centre
  ghostStride: 0.3, // added per ghost
  ghostScatter: 0.1,
  ghostSize: 0.045,
  ghostSizeStep: 0.88, // multiplied per ghost
  ghostSizeScatter: 0.25,
  ghostBlades: 6, // one iris for the whole flare
  ghostRound: 0.1, // 0 polygon, 1 disc
  ghostRoundStep: 0.14,
  ghostSpin: 0.5, // radians per ghost
  ghostFill: 0.3,
  ghostRim: 0.9,
  ghostRimWidth: 0.14, // in apothems
  ghostSoft: 0.22,
  ghostChroma: 0.5,
  ghostGlow: 1,

  // Iris ring.
  ring: 1, // 0 hides it
  ringSpacing: 1.15, // a fraction of source to centre; past 1 is the far side
  ringSize: 0.26,
  ringWidth: 0.03,
  ringBlades: 6,
  ringChroma: 1,
  ringGlow: 0.45,

  colorCore: "#fff4dc",
  colorHalo: "#ffd7a0",
  colorStreak: "#bfe4ff",
  colorStreakEdge: "#2f5cff",
  colorGhostA: "#ffd9a0",
  colorGhostB: "#ff7fae",
  colorGhostC: "#7fe0d0",
  colorGhostD: "#8fa8ff",
  colorRing: "#9fd8ff",
};

type ColorKey = "colorCore" | "colorHalo" | "colorStreak" | "colorStreakEdge" | "colorGhostA" | "colorGhostB" | "colorGhostC" | "colorGhostD" | "colorRing";

/** A flare's numbers for a frame: what is left out reads as the default. */
export type LensFlareParams = Partial<Omit<typeof DEFAULTS, ColorKey>> & Partial<Record<ColorKey, string | THREE.Color>>;

/** Every key with its default. */
export function lensFlareParams(): typeof DEFAULTS {
  return { ...DEFAULTS };
}

export interface LensFlareOptions {
  /** Ghosts built: the capacity `ghosts` in the params is clamped to. */
  ghosts?: number;
  /** Default 3000: after the scene. */
  renderOrder?: number;
  name?: string;
}

const num = (v: number | undefined | null, d: number): number => (v === undefined || v === null ? d : v);

const _anchor = new THREE.Vector3();

export class LensFlare {
  /** How many ghosts exist: `update` can't draw more. */
  readonly capacity: number;
  /** Its shape: add it to the spell's `shapes`. */
  readonly shapes: Shape[] = [];
  readonly geometry: THREE.InstancedBufferGeometry;
  readonly mesh: THREE.Mesh;
  readonly material: THREE.Material;
  private readonly surface: Shape;
  private _visible = false;

  constructor({ ghosts = MAX_FLARE_GHOSTS, renderOrder = 3000, name }: LensFlareOptions = {}) {
    this.capacity = Math.max(0, Math.min(MAX_FLARE_GHOSTS, Math.round(ghosts)));
    const total = FIXED_INSTANCES + this.capacity;

    // A 2x2 plane: its position is already the -1..1 quad.
    const base = new THREE.PlaneGeometry(2, 2, 1, 1);
    const geometry = new THREE.InstancedBufferGeometry();
    geometry.index = base.index;
    geometry.setAttribute("position", base.attributes.position);
    geometry.setAttribute("uv", base.attributes.uv);
    const roles = new Float32Array(total * 4);
    for (let i = 0; i < total; i++) {
      roles[i * 4] = i < FIXED_INSTANCES ? i : FlareRole.GHOST;
      roles[i * 4 + 1] = i < FIXED_INSTANCES ? 0 : i - FIXED_INSTANCES;
    }
    geometry.setAttribute("fx0", new THREE.InstancedBufferAttribute(roles, 4));
    geometry.instanceCount = total;
    this.geometry = geometry;

    const c = (hex: string) => new THREE.Color(hex);
    this.surface = makeShape(fx, {
      name: name ? `${name}:flare` : "LensFlare",
      source: lensFlareWesl,
      geometry,
      blend: "add",
      readsDepth: true,
      depthLookups: true,
      // On the lens, so in front of everything: the occlusion is the shader's own.
      depthTest: false,
      doubleSided: true,
      uniforms: {
        uAnchor: new THREE.Vector3(),
        uOcclusion: DEFAULTS.occlusion, uOccRadius: DEFAULTS.occRadius, uOccTaps: DEFAULTS.occTaps, uOccFade: DEFAULTS.occFade, uOccSpin: DEFAULTS.occSpin,
        uEdgeStart: DEFAULTS.edgeStart, uEdgeEnd: DEFAULTS.edgeEnd,
        uIntensity: DEFAULTS.intensity, uOpacity: DEFAULTS.opacity, uSeed: DEFAULTS.seed, uHeadroom: DEFAULTS.headroom,
        uCoreSize: DEFAULTS.coreSize, uCoreGlow: DEFAULTS.coreGlow,
        uBurstBlades: DEFAULTS.burstBlades, uBurstLength: DEFAULTS.burstLength, uBurstSharp: DEFAULTS.burstSharp, uBurstJitter: DEFAULTS.burstJitter, uBurstSpin: DEFAULTS.burstSpin,
        uHaloSize: DEFAULTS.haloSize, uHaloWidth: DEFAULTS.haloWidth, uHaloGlow: DEFAULTS.haloGlow,
        uStreakLength: DEFAULTS.streakLength, uStreakThickness: DEFAULTS.streakThickness, uStreakFalloff: DEFAULTS.streakFalloff, uStreakTight: DEFAULTS.streakTight,
        uStreakGlow: DEFAULTS.streakGlow, uStreakTilt: DEFAULTS.streakTilt, uStreakGrain: DEFAULTS.streakGrain, uStreakChroma: DEFAULTS.streakChroma,
        uGhostCount: DEFAULTS.ghosts, uGhostSpacing: DEFAULTS.ghostSpacing, uGhostStride: DEFAULTS.ghostStride, uGhostScatter: DEFAULTS.ghostScatter,
        uGhostSize: DEFAULTS.ghostSize, uGhostSizeStep: DEFAULTS.ghostSizeStep, uGhostSizeScatter: DEFAULTS.ghostSizeScatter, uGhostBlades: DEFAULTS.ghostBlades,
        uGhostRound: DEFAULTS.ghostRound, uGhostRoundStep: DEFAULTS.ghostRoundStep, uGhostSpin: DEFAULTS.ghostSpin, uGhostFill: DEFAULTS.ghostFill,
        uGhostRim: DEFAULTS.ghostRim, uGhostRimWidth: DEFAULTS.ghostRimWidth, uGhostSoft: DEFAULTS.ghostSoft, uGhostChroma: DEFAULTS.ghostChroma, uGhostGlow: DEFAULTS.ghostGlow,
        uRing: DEFAULTS.ring, uRingSpacing: DEFAULTS.ringSpacing, uRingSize: DEFAULTS.ringSize, uRingWidth: DEFAULTS.ringWidth,
        uRingBlades: DEFAULTS.ringBlades, uRingChroma: DEFAULTS.ringChroma, uRingGlow: DEFAULTS.ringGlow,
        uColorCore: c(DEFAULTS.colorCore), uColorHalo: c(DEFAULTS.colorHalo), uColorStreak: c(DEFAULTS.colorStreak), uColorStreakEdge: c(DEFAULTS.colorStreakEdge),
        uColorGhostA: c(DEFAULTS.colorGhostA), uColorGhostB: c(DEFAULTS.colorGhostB), uColorGhostC: c(DEFAULTS.colorGhostC), uColorGhostD: c(DEFAULTS.colorGhostD),
        uColorRing: c(DEFAULTS.colorRing),
        uGlobalGlow: 1, uShaderIntensity: 1,
      },
    });
    this.shapes.push(this.surface);
    this.mesh = this.surface.mesh;
    this.material = this.surface.material;
    this.mesh.name = name || "LensFlare";
    this.mesh.renderOrder = renderOrder;
    this.mesh.visible = false;
  }

  /** What to add to the spell's group. */
  get object3D(): THREE.Mesh {
    return this.mesh;
  }

  /** Always one. */
  get drawCalls(): number {
    return 1;
  }

  get visible(): boolean {
    return this._visible;
  }

  set visible(v: boolean) {
    this._visible = !!v;
    this.mesh.visible = this._visible;
  }

  /** Pins the flare to a point in the spell's space, metres. */
  setAnchor(v: THREE.Vector3): this {
    this.surface.u.uAnchor.value.copy(v);
    return this;
  }

  setAnchorXYZ(x: number, y: number, z: number): this {
    this.surface.u.uAnchor.value.set(x, y, z);
    return this;
  }

  /** Where the flare hangs now. */
  anchor(out: THREE.Vector3 = _anchor): THREE.Vector3 {
    return out.copy(this.surface.u.uAnchor.value);
  }

  /** Feeds it a frame's numbers (every frame). Keep the object at module scope and refill it. */
  update(p: LensFlareParams): this {
    const u = this.surface.u;
    const g = settings.global;

    u.uIntensity.value = num(p.intensity, DEFAULTS.intensity);
    u.uOpacity.value = num(p.opacity, DEFAULTS.opacity);
    u.uSeed.value = num(p.seed, DEFAULTS.seed);
    u.uHeadroom.value = num(p.headroom, DEFAULTS.headroom);

    // (The reference turns the test off without a depth buffer; there always is one here.)
    u.uOcclusion.value = num(p.occlusion, DEFAULTS.occlusion);
    u.uOccRadius.value = num(p.occRadius, DEFAULTS.occRadius);
    u.uOccTaps.value = Math.max(1, Math.min(MAX_OCC_TAPS, num(p.occTaps, DEFAULTS.occTaps)));
    u.uOccFade.value = num(p.occFade, DEFAULTS.occFade);
    u.uOccSpin.value = num(p.occSpin, DEFAULTS.occSpin);

    u.uEdgeStart.value = num(p.edgeStart, DEFAULTS.edgeStart);
    u.uEdgeEnd.value = num(p.edgeEnd, DEFAULTS.edgeEnd);

    u.uCoreSize.value = num(p.coreSize, DEFAULTS.coreSize);
    u.uCoreGlow.value = num(p.coreGlow, DEFAULTS.coreGlow);
    u.uBurstBlades.value = num(p.burstBlades, DEFAULTS.burstBlades);
    u.uBurstLength.value = num(p.burstLength, DEFAULTS.burstLength);
    u.uBurstSharp.value = num(p.burstSharp, DEFAULTS.burstSharp);
    u.uBurstJitter.value = num(p.burstJitter, DEFAULTS.burstJitter);
    u.uBurstSpin.value = num(p.burstSpin, DEFAULTS.burstSpin);
    u.uHaloSize.value = num(p.haloSize, DEFAULTS.haloSize);
    u.uHaloWidth.value = num(p.haloWidth, DEFAULTS.haloWidth);
    u.uHaloGlow.value = num(p.haloGlow, DEFAULTS.haloGlow);

    u.uStreakLength.value = num(p.streakLength, DEFAULTS.streakLength);
    u.uStreakThickness.value = num(p.streakThickness, DEFAULTS.streakThickness);
    u.uStreakFalloff.value = num(p.streakFalloff, DEFAULTS.streakFalloff);
    u.uStreakTight.value = num(p.streakTight, DEFAULTS.streakTight);
    u.uStreakGlow.value = num(p.streakGlow, DEFAULTS.streakGlow);
    u.uStreakTilt.value = num(p.streakTilt, DEFAULTS.streakTilt);
    u.uStreakGrain.value = num(p.streakGrain, DEFAULTS.streakGrain);
    u.uStreakChroma.value = num(p.streakChroma, DEFAULTS.streakChroma);

    const ghosts = Math.max(0, Math.min(this.capacity, Math.round(num(p.ghosts, DEFAULTS.ghosts))));
    u.uGhostCount.value = ghosts;
    u.uGhostSpacing.value = num(p.ghostSpacing, DEFAULTS.ghostSpacing);
    u.uGhostStride.value = num(p.ghostStride, DEFAULTS.ghostStride);
    u.uGhostScatter.value = num(p.ghostScatter, DEFAULTS.ghostScatter);
    u.uGhostSize.value = num(p.ghostSize, DEFAULTS.ghostSize);
    u.uGhostSizeStep.value = num(p.ghostSizeStep, DEFAULTS.ghostSizeStep);
    u.uGhostSizeScatter.value = num(p.ghostSizeScatter, DEFAULTS.ghostSizeScatter);
    u.uGhostBlades.value = num(p.ghostBlades, DEFAULTS.ghostBlades);
    u.uGhostRound.value = num(p.ghostRound, DEFAULTS.ghostRound);
    u.uGhostRoundStep.value = num(p.ghostRoundStep, DEFAULTS.ghostRoundStep);
    u.uGhostSpin.value = num(p.ghostSpin, DEFAULTS.ghostSpin);
    u.uGhostFill.value = num(p.ghostFill, DEFAULTS.ghostFill);
    u.uGhostRim.value = num(p.ghostRim, DEFAULTS.ghostRim);
    u.uGhostRimWidth.value = num(p.ghostRimWidth, DEFAULTS.ghostRimWidth);
    u.uGhostSoft.value = num(p.ghostSoft, DEFAULTS.ghostSoft);
    u.uGhostChroma.value = num(p.ghostChroma, DEFAULTS.ghostChroma);
    u.uGhostGlow.value = num(p.ghostGlow, DEFAULTS.ghostGlow);

    u.uRing.value = num(p.ring, DEFAULTS.ring);
    u.uRingSpacing.value = num(p.ringSpacing, DEFAULTS.ringSpacing);
    u.uRingSize.value = num(p.ringSize, DEFAULTS.ringSize);
    u.uRingWidth.value = num(p.ringWidth, DEFAULTS.ringWidth);
    u.uRingBlades.value = num(p.ringBlades, DEFAULTS.ringBlades);
    u.uRingChroma.value = num(p.ringChroma, DEFAULTS.ringChroma);
    u.uRingGlow.value = num(p.ringGlow, DEFAULTS.ringGlow);

    putColor(u.uColorCore.value, p.colorCore || undefined, DEFAULTS.colorCore);
    putColor(u.uColorHalo.value, p.colorHalo || undefined, DEFAULTS.colorHalo);
    putColor(u.uColorStreak.value, p.colorStreak || undefined, DEFAULTS.colorStreak);
    putColor(u.uColorStreakEdge.value, p.colorStreakEdge || undefined, DEFAULTS.colorStreakEdge);
    putColor(u.uColorGhostA.value, p.colorGhostA || undefined, DEFAULTS.colorGhostA);
    putColor(u.uColorGhostB.value, p.colorGhostB || undefined, DEFAULTS.colorGhostB);
    putColor(u.uColorGhostC.value, p.colorGhostC || undefined, DEFAULTS.colorGhostC);
    putColor(u.uColorGhostD.value, p.colorGhostD || undefined, DEFAULTS.colorGhostD);
    putColor(u.uColorRing.value, p.colorRing || undefined, DEFAULTS.colorRing);

    // The reference's shared glow and shader intensity.
    u.uGlobalGlow.value = g.glow;
    u.uShaderIntensity.value = g.shaderIntensity;

    // Ghosts the count has switched off are never drawn.
    this.geometry.instanceCount = FIXED_INSTANCES + ghosts;
    return this;
  }

  dispose(): void {
    this.visible = false;
    this.geometry.dispose();
    this.material.dispose();
    this.mesh.parent?.remove(this.mesh);
  }
}
