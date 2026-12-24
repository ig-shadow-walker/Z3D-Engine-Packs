// Arcane Volley's two draws (the reference's VolleyMaterial.js): the trails and the heads, both
// placed by the same flight in `volley.wesl`. `boltPointJS` is that flight on the CPU, for the
// light and the motes: change one and change the other.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import volleyWesl from "./volley.wesl?raw";

/** The most bolts: `bolts` stops here, and the geometry is built for it. */
export const MAX_BOLTS = 8;

/** Lateral : vertical cycles over the flight, a bolt. Near-coprime, so the bolts cross at
 * irregular intervals instead of all reaching their widest point together. */
const RATIOS = [
  [1, 2],
  [2, 3],
  [3, 2],
  [2, 1],
  [3, 4],
  [1, 3],
  [4, 3],
  [5, 3],
];

/** The two draws. */
export const VolleyPass = Object.freeze({ TRAIL: 0, HEAD: 1 });

/** A cast's own state. */
export interface VolleyState {
  hand: THREE.Vector3;
  target: THREE.Vector3;
  side: THREE.Vector3;
  seed: number;
  count: number;
  qHead: number;
  qTail: number;
  fade: number;
}

/** One quad a bolt, corners (±1, ±1), instanced (the reference's `createHeadQuadGeometry`). */
export function createHeadQuadGeometry(bolts: number): THREE.InstancedBufferGeometry {
  const count = Math.max(1, Math.round(bolts));
  const positions = new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]);
  const indices = new Uint16Array([0, 1, 2, 0, 2, 3]);
  const strands = new Float32Array(count * 4);
  for (let i = 0; i < count; i++) strands[i * 4] = i;

  const geometry = new THREE.InstancedBufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setAttribute("fx0", new THREE.InstancedBufferAttribute(strands, 4));
  geometry.setIndex(new THREE.BufferAttribute(indices, 1));
  geometry.instanceCount = count;
  // Placed by the vertex shader; its own bounds mean nothing.
  geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
  return geometry;
}

/** One draw (the reference's `createVolleyTrailMaterial` / `createVolleyHeadMaterial`). */
export function volleyShape(geometry: THREE.BufferGeometry, pass: number): ShapeOptions {
  const head = pass === VolleyPass.HEAD;
  return {
    name: head ? "Volley heads" : "Volley trails",
    source: volleyWesl,
    geometry,
    blend: "add",
    readsDepth: true,
    uniforms: {
      uPass: pass,
      uHand: new THREE.Vector3(), uTarget: new THREE.Vector3(0, 0, 1), uSide: new THREE.Vector3(1, 0, 0), uSeed: 0, uCount: 7,
      uRatio: RATIOS.map(([a, b]) => new THREE.Vector4(a, b, 0, 0)),
      uWeaveSide: 1.9, uWeaveUp: 1.2, uWeaveTurns: 1, uWeavePhase: Math.PI * 0.5, uWeaveDecay: 1.5, uPathCurve: 1,
      uOrbitTurns: 1.2, uOrbitStart: 0.25, uChargeCurve: 0.8,
      uQHead: 0, uQTail: 0, uFade: 1,
      uWidth: 0.13, uTaper: 1.5, uFlicker: 0.1, uFlickerSpeed: 20,
      uCoreSharp: head ? 3.4 : 2.4, uCoreWidth: 0.36, uHaloFalloff: 2.4, uHaloOpacity: 0.6, uOpacity: 1, uGlow: head ? 2.4 : 2.0, uSoftFade: head ? 0.35 : 0.5,
      uColorA: new THREE.Color(0.16, 0.1, 0.29), uColorB: new THREE.Color(0.54, 0.37, 0.82), uColorC: new THREE.Color(0.88, 0.75, 1), uColorD: new THREE.Color(1, 1, 1),
      uSize: 0.11, uSoft: 1.1, uColorCore: new THREE.Color(1, 1, 1), uColorRim: new THREE.Color(0.6, 0.4, 0.9),
      uGlobalGlow: 1,
    },
  };
}

/** Writes the settings and the cast's state into one draw (the reference's `sync`). */
export function syncVolley(shape: Shape, pass: number, state: VolleyState): void {
  const c = settings.arcanevolley;
  const g = settings.global;
  const u = shape.u;

  u.uHand.value.copy(state.hand);
  u.uTarget.value.copy(state.target);
  u.uSide.value.copy(state.side);
  u.uSeed.value = state.seed;
  u.uCount.value = state.count;
  u.uQHead.value = state.qHead;
  u.uQTail.value = state.qTail;
  u.uFade.value = state.fade;

  u.uWeaveSide.value = c.weaveSide;
  u.uWeaveUp.value = c.weaveUp;
  u.uWeaveTurns.value = c.weaveTurns;
  u.uWeavePhase.value = c.weavePhase;
  u.uWeaveDecay.value = c.weaveDecay;
  u.uPathCurve.value = c.pathCurve;
  u.uOrbitTurns.value = c.orbitTurns;
  u.uOrbitStart.value = c.orbitStart;
  u.uChargeCurve.value = c.chargeCurve;
  u.uGlobalGlow.value = g.glow;

  if (pass === VolleyPass.HEAD) {
    u.uSize.value = c.headSize;
    u.uCoreSharp.value = c.headCoreSharp;
    u.uSoft.value = c.headSoft;
    u.uGlow.value = c.headGlow * g.glow;
    u.uOpacity.value = c.headOpacity * g.opacity;
    u.uSoftFade.value = c.headSoftFade;
    u.uColorCore.value.copy(getColor(c.colorHeadCore));
    u.uColorRim.value.copy(getColor(c.colorHeadRim));
    return;
  }
  u.uWidth.value = c.trailWidth;
  u.uTaper.value = c.trailTaper;
  u.uFlicker.value = c.trailFlicker;
  u.uFlickerSpeed.value = c.trailFlickerSpeed;
  u.uCoreSharp.value = c.trailCoreSharp;
  u.uCoreWidth.value = c.trailCoreWidth;
  u.uHaloFalloff.value = c.trailHaloFalloff;
  u.uHaloOpacity.value = c.trailHaloOpacity;
  u.uOpacity.value = c.trailOpacity * g.opacity;
  u.uGlow.value = c.trailGlow * g.glow;
  u.uSoftFade.value = c.trailSoftFade;
  u.uColorA.value.copy(getColor(c.colorTrailA));
  u.uColorB.value.copy(getColor(c.colorTrailB));
  u.uColorC.value.copy(getColor(c.colorTrailC));
  u.uColorD.value.copy(getColor(c.colorTrailD));
}

/** Where bolt `bolt` is at `q` (see `volley.wesl`), given the frame across the flight. */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export function boltPointJS(c: any, seed: number, bolt: number, count: number, q: number, hand: THREE.Vector3, target: THREE.Vector3, n1: THREE.Vector3, n2: THREE.Vector3, out: THREE.Vector3): THREE.Vector3 {
  const TAU = Math.PI * 2;
  const tau = q < 0 ? 0 : q > 1 ? 1 : q;
  const wind = q < -1 ? -1 : q > 0 ? 0 : q;
  const ratio = RATIOS[Math.max(0, Math.min(MAX_BOLTS - 1, bolt))];

  let phase = (bolt / Math.max(1, count)) * TAU + seed;
  phase += wind * c.orbitTurns * TAU;

  const grow = Math.pow(Math.max(0, 1 + wind), Math.max(0.05, c.chargeCurve));
  const gate = c.orbitStart + (1 - c.orbitStart) * grow;
  const decay = Math.pow(1 - tau, Math.max(0.01, c.weaveDecay)) * gate;

  out.copy(hand).lerp(target, Math.pow(tau, Math.max(0.05, c.pathCurve)));
  out.addScaledVector(n1, c.weaveSide * decay * Math.sin(TAU * ratio[0] * c.weaveTurns * tau + phase));
  out.addScaledVector(n2, c.weaveUp * decay * Math.sin(TAU * ratio[1] * c.weaveTurns * tau + phase + c.weavePhase));
  return out;
}
