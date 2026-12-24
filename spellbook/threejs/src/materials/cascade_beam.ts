// The cascade's beam (the reference's CascadeBeamMaterial.js): every leg between the panes in one
// instanced draw. The geometry is a tube in parameter space, instanced by leg with the leg's
// index in `fx0.x`; the shader places each between its two points.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import cascadeBeamWesl from "./cascade_beam.wesl?raw";

/** Legs the shader can carry: four panes plus the run to the floor. */
export const MAX_BEAM_SEGMENTS = 5;

/** The column every leg is drawn on: `nodes` rings of `sides` facets, each vertex (t, a, 0) with
 * t 0..1 along the leg and a once around (the seam column doubled so a reaches 1), instanced by
 * leg. */
export function createCascadeBeamGeometry(nodes = 24, sides = 18, segments = MAX_BEAM_SEGMENTS): THREE.InstancedBufferGeometry {
  const steps = Math.max(2, Math.round(nodes));
  const facets = Math.max(3, Math.round(sides));
  const columns = facets + 1;
  const count = Math.max(1, Math.round(segments));

  const positions = new Float32Array(steps * columns * 3);
  let v = 0;
  for (let i = 0; i < steps; i++) {
    const t = i / (steps - 1);
    for (let j = 0; j < columns; j++) {
      positions[v++] = t;
      positions[v++] = j / facets;
      positions[v++] = 0;
    }
  }

  const indices = new Uint16Array((steps - 1) * facets * 6);
  let k = 0;
  for (let i = 0; i < steps - 1; i++) {
    for (let j = 0; j < facets; j++) {
      const a = i * columns + j;
      const b = a + columns;
      indices[k++] = a;
      indices[k++] = b;
      indices[k++] = a + 1;
      indices[k++] = b;
      indices[k++] = b + 1;
      indices[k++] = a + 1;
    }
  }

  const segmentIndex = new Float32Array(count * 4);
  for (let i = 0; i < count; i++) segmentIndex[i * 4] = i;

  const geometry = new THREE.InstancedBufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setAttribute("fx0", new THREE.InstancedBufferAttribute(segmentIndex, 4));
  geometry.setIndex(new THREE.BufferAttribute(indices, 1));
  geometry.instanceCount = count;
  // Placed in the world by the vertex shader.
  geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
  return geometry;
}

const v4 = (): THREE.Vector4[] => Array.from({ length: MAX_BEAM_SEGMENTS }, () => new THREE.Vector4());

/** The beam's shape: added light, both walls, soft where it meets the scene. */
export function cascadeBeamShape(geometry: THREE.BufferGeometry): ShapeOptions {
  const span = v4();
  span.forEach((s, i) => s.set(i / MAX_BEAM_SEGMENTS, (i + 1) / MAX_BEAM_SEGMENTS, 0, 0));
  return {
    name: "RefractCascade:beam",
    source: cascadeBeamWesl,
    geometry,
    blend: "add",
    readsDepth: true,
    doubleSided: true,
    uniforms: {
      uFrom: v4(),
      uTo: v4(),
      uSpan: span,
      uCount: 1,
      uProgress: 1,
      uTipSoft: 0.02,
      uRadiusNear: 0.09,
      uRadiusFar: 0.06,
      uRadiusCurve: 1,
      uThrob: 0.06,
      uThrobBands: 7,
      uThrobSpeed: 5,
      uLoss: 0.86,
      uSeed: 0,
      uColorCore: new THREE.Color("#ffffff"),
      uColorInner: new THREE.Color("#ffeec2"),
      uColorOuter: new THREE.Color("#ffb43c"),
      uColorHalo: new THREE.Color("#5fd8ff"),
      uCoreSharp: 2.2,
      uCoreTight: 3.4,
      uRimPower: 2.6,
      uRim: 0.9,
      uBands: 9,
      uBandDepth: 0.4,
      uBandSpeed: 6,
      uBandStagger: 1.1,
      uGrain: 0.35,
      uGrainScale: 14,
      uGrainSpeed: 1.4,
      uTipGlow: 2.2,
      uTipLength: 0.05,
      uGlow: 2.8,
      uOpacity: 1,
      uSoft: 0.35,
      uFade: 1,
      uGlobalGlow: 1,
    },
  };
}

export interface BeamState {
  progress: number;
  fade: number;
  seed: number;
}

/** The live settings and this frame's polyline (`legs + 1` points, the hand first). Each leg's
 * share of the path is worked out from where the points are now, so the front crosses every leg
 * at one speed. */
export function syncCascadeBeam(u: Shape["u"], nodes: THREE.Vector3[], legs: number, state: BeamState): void {
  const c = settings.refractcascade;
  const g = settings.global;
  const count = Math.max(1, Math.min(MAX_BEAM_SEGMENTS, Math.round(legs)));

  let total = 0;
  for (let i = 0; i < count; i++) total += nodes[i].distanceTo(nodes[i + 1]);
  total = Math.max(total, 1e-4);

  const from = u.uFrom.value as THREE.Vector4[];
  const to = u.uTo.value as THREE.Vector4[];
  const span = u.uSpan.value as THREE.Vector4[];
  let cursor = 0;
  for (let i = 0; i < MAX_BEAM_SEGMENTS; i++) {
    const live = i < count;
    const a = nodes[live ? i : count];
    const b = nodes[live ? i + 1 : count];
    from[i].set(a.x, a.y, a.z, 0);
    to[i].set(b.x, b.y, b.z, 0);
    const length = live ? a.distanceTo(b) : 0;
    span[i].set(cursor / total, (cursor + length) / total, 0, 0);
    cursor += length;
  }

  u.uCount.value = count;
  u.uProgress.value = state.progress;
  u.uTipSoft.value = Math.max(1e-4, c.beamTipSoft);
  u.uSeed.value = state.seed;

  u.uRadiusNear.value = c.beamRadiusNear;
  u.uRadiusFar.value = c.beamRadiusFar;
  u.uRadiusCurve.value = c.beamRadiusCurve;
  u.uThrob.value = c.beamThrob;
  u.uThrobBands.value = c.beamThrobBands;
  u.uThrobSpeed.value = c.beamThrobSpeed * g.animationSpeed;
  u.uLoss.value = c.bounceLoss;

  u.uColorCore.value.copy(getColor(c.colorBeamCore));
  u.uColorInner.value.copy(getColor(c.colorBeamInner));
  u.uColorOuter.value.copy(getColor(c.colorBeamOuter));
  u.uColorHalo.value.copy(getColor(c.colorBeamHalo));

  u.uCoreSharp.value = c.beamCoreSharp;
  u.uCoreTight.value = c.beamCoreTight;
  u.uRimPower.value = c.beamRimPower;
  u.uRim.value = c.beamRim * g.fresnel;
  u.uBands.value = c.beamBands;
  u.uBandDepth.value = c.beamBandDepth;
  u.uBandSpeed.value = c.beamBandSpeed * g.animationSpeed;
  u.uBandStagger.value = c.beamBandStagger;
  u.uGrain.value = c.beamGrain * g.noiseStrength;
  u.uGrainScale.value = c.beamGrainScale * g.noiseFrequency;
  u.uGrainSpeed.value = c.beamGrainSpeed * g.noiseSpeed;
  u.uTipGlow.value = c.beamTipGlow;
  u.uTipLength.value = c.beamTipLength;
  u.uGlow.value = c.beamGlow * g.glow;
  u.uOpacity.value = c.beamOpacity * g.opacity;
  u.uSoft.value = c.beamSoftFade;
  u.uFade.value = state.fade;
  // The reference's shared glow, applied on top of uGlow as it does.
  u.uGlobalGlow.value = g.glow;
}
