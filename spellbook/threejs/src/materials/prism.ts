// Prism Lance's two shaders (the reference's PrismMaterial.js): the refracting solid, and the fan
// of coloured child beams drawn in one instanced draw.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import prismWesl from "./prism.wesl?raw";
import prismFanWesl from "./prism_fan.wesl?raw";

/** The most child beams: `children` stops here, and so does the fan geometry. */
export const MAX_CHILDREN = 8;

const TAU = Math.PI * 2;

/** A triangular bipyramid in unit space: equator radius 1 at y = 0, apexes at y = ±1. Six faces,
 * none sharing a vertex, so each shades flat. */
export function createBipyramidGeometry(): THREE.BufferGeometry {
  const positions: number[] = [];
  const equator: number[][] = [];
  for (let i = 0; i < 3; i++) {
    const a = (i / 3) * TAU + Math.PI * 0.5;
    equator.push([Math.cos(a), 0, Math.sin(a)]);
  }
  const push = (p: number[]) => positions.push(p[0], p[1], p[2]);
  const apex = [0, 1, 0];
  const nadir = [0, -1, 0];
  for (let i = 0; i < 3; i++) {
    const a = equator[i];
    const b = equator[(i + 1) % 3];
    // Wound so the face normal points away from the axis.
    push(apex);
    push(b);
    push(a);
    push(nadir);
    push(a);
    push(b);
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
  return geometry;
}

/** The solid: see-through glass, drawn from both sides without writing depth so its back faces
 * show through the front ones. */
export function prismShape(geometry: THREE.BufferGeometry): ShapeOptions {
  const v = () => new THREE.Color();
  return {
    name: "Prismlance:prism",
    source: prismWesl,
    geometry,
    blend: "blend",
    uniforms: {
      uCentre: new THREE.Vector3(), uScale: new THREE.Vector3(1, 1, 1),
      uAxisX: new THREE.Vector3(1, 0, 0), uAxisY: new THREE.Vector3(0, 1, 0), uAxisZ: new THREE.Vector3(0, 0, 1),
      uEnvIntensity: 1, uEnvMix: 0.6, uIor: 1.62, uDispersion: 0.06, uFresnelPower: 2.6, uFresnelScale: 1.1,
      uFacet: 0.6, uFacetScale: 5.5, uGlow: 1.4, uOpacity: 0.35, uFade: 0, uLoad: 0, uLoadGlow: 1.6,
      uCrack: 0, uCrackScale: 6, uCrackEdge: 0.12, uCrackGlow: 2.4, uSeed: 0,
      uColorBody: v(), uColorRim: v(), uColorFire: v(), uColorSkyUp: v(), uColorSkyDown: v(),
      uGlobalGlow: 1,
    },
  };
}

/** The solid's state from the cast: `basis` is its rotation, `scale` (radius, length, radius). */
export interface PrismState {
  centre: THREE.Vector3;
  basis: THREE.Matrix4;
  scale: THREE.Vector3;
  fade: number;
  load: number;
  crack: number;
  seed: number;
}

/** Writes the settings and the cast's state into the solid's shader. */
export function syncPrism(shape: Shape, state: PrismState): void {
  const c = settings.prismlance;
  const g = settings.global;
  const u = shape.u;
  u.uCentre.value.copy(state.centre);
  u.uScale.value.copy(state.scale);
  state.basis.extractBasis(u.uAxisX.value, u.uAxisY.value, u.uAxisZ.value);
  u.uFade.value = state.fade;
  u.uLoad.value = state.load;
  u.uCrack.value = state.crack;
  u.uSeed.value = state.seed;

  u.uEnvIntensity.value = c.prismEnvIntensity;
  u.uEnvMix.value = c.prismEnvMix;
  u.uIor.value = c.prismIor;
  u.uDispersion.value = c.prismDispersion;
  u.uFresnelPower.value = c.prismFresnelPower;
  u.uFresnelScale.value = c.prismFresnelScale * g.fresnel;
  u.uFacet.value = c.prismFacet * g.noiseStrength;
  u.uFacetScale.value = c.prismFacetScale * g.noiseFrequency;
  u.uGlow.value = c.prismGlow * g.glow;
  u.uOpacity.value = c.prismOpacity * g.opacity;
  u.uLoadGlow.value = c.prismLoadGlow;
  u.uCrackScale.value = c.prismCrackScale * g.noiseFrequency;
  u.uCrackEdge.value = c.prismCrackEdge;
  u.uCrackGlow.value = c.prismCrackGlow;

  u.uColorBody.value.copy(getColor(c.colorPrismBody));
  u.uColorRim.value.copy(getColor(c.colorPrismRim));
  u.uColorFire.value.copy(getColor(c.colorPrismFire));
  u.uColorSkyUp.value.copy(getColor(c.colorPrismSkyUp));
  u.uColorSkyDown.value.copy(getColor(c.colorPrismSkyDown));
  u.uGlobalGlow.value = g.glow;
}

/** The fan: one additive ribbon a child, instanced. */
export function prismFanShape(geometry: THREE.BufferGeometry): ShapeOptions {
  const v = () => new THREE.Color(1, 1, 1);
  const children: THREE.Vector4[] = [];
  for (let i = 0; i < MAX_CHILDREN; i++) children.push(new THREE.Vector4(1, 1, 1, 0));
  return {
    name: "Prismlance:fan",
    source: prismFanWesl,
    geometry,
    blend: "add",
    readsDepth: true,
    uniforms: {
      uPrism: new THREE.Vector3(), uTarget: new THREE.Vector3(0, 0, 1), uSide: new THREE.Vector3(1, 0, 0),
      uSeed: 0, uCount: 6, uFade: 1, uProgress: 0,
      uSpread: 0.9, uDispersion: 2.2, uBowBias: 1, uBowCurve: 1, uSpin: 0.12, uWave: 0.12, uWaveScale: 2.4, uWaveSpeed: 1.1,
      uWidth: 0.16, uWidthTip: 0.6, uFlicker: 0.12, uFlickerSpeed: 24, uWhite: 0,
      uCoreSharp: 2.6, uCoreWidth: 0.34, uHaloFalloff: 2.6, uHaloOpacity: 0.5, uTipGlow: 1.4, uTipLength: 0.07,
      uOpacity: 1, uGlow: 2.1, uSoftFade: 0.5,
      uChildColor: children, uColorCore: v(), uColorCollapse: v(),
      uGlobalGlow: 1,
    },
  };
}

/** The fan's state from the cast. */
export interface FanState {
  prism: THREE.Vector3;
  target: THREE.Vector3;
  side: THREE.Vector3;
  progress: number;
  fade: number;
  seed: number;
  count: number;
  white: number;
}

const CHILD_KEYS = ["colorChild1", "colorChild2", "colorChild3", "colorChild4", "colorChild5", "colorChild6", "colorChild7", "colorChild8"] as const;

/** Writes the settings and the cast's state into the fan's shader. */
export function syncPrismFan(shape: Shape, state: FanState): void {
  const c = settings.prismlance;
  const g = settings.global;
  const u = shape.u;
  u.uPrism.value.copy(state.prism);
  u.uTarget.value.copy(state.target);
  u.uSide.value.copy(state.side);
  u.uSeed.value = state.seed;
  u.uCount.value = state.count;
  u.uFade.value = state.fade;
  u.uProgress.value = state.progress;
  u.uWhite.value = state.white;

  u.uSpread.value = c.fanSpread;
  u.uDispersion.value = c.fanDispersion;
  u.uBowBias.value = c.fanBow;
  u.uBowCurve.value = c.fanBowCurve;
  u.uSpin.value = c.fanSpin * g.animationSpeed;
  u.uWave.value = c.fanWave * g.noiseStrength;
  u.uWaveScale.value = c.fanWaveScale * g.noiseFrequency;
  u.uWaveSpeed.value = c.fanWaveSpeed * g.noiseSpeed;

  u.uWidth.value = c.fanWidth;
  u.uWidthTip.value = c.fanWidthTip;
  u.uFlicker.value = c.fanFlicker;
  u.uFlickerSpeed.value = c.fanFlickerSpeed;

  u.uCoreSharp.value = c.fanCoreSharp;
  u.uCoreWidth.value = c.fanCoreWidth;
  u.uHaloFalloff.value = c.fanHaloFalloff;
  u.uHaloOpacity.value = c.fanHaloOpacity;
  u.uTipGlow.value = c.fanTipGlow;
  u.uTipLength.value = c.fanTipLength;
  u.uOpacity.value = c.fanOpacity * g.opacity;
  u.uGlow.value = c.fanGlow * g.glow;
  u.uSoftFade.value = c.fanSoftFade;

  // Eight pickers, none derived from another.
  const boxes = u.uChildColor.value as THREE.Vector4[];
  for (let i = 0; i < MAX_CHILDREN; i++) {
    const color = getColor(c[CHILD_KEYS[i]]);
    boxes[i].set(color.r, color.g, color.b, 0);
  }
  u.uColorCore.value.copy(getColor(c.colorFanCore));
  u.uColorCollapse.value.copy(getColor(c.colorCollapse));
  u.uGlobalGlow.value = g.glow;
}
