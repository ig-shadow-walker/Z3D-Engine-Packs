// The ember trails (the reference's materials/EmberTrailMaterial.js): one camera-facing ribbon per
// bird of a Swarm, the flock's own closed-form path evaluated backwards in each bird's clock. The
// path numbers have the flock's names and are copied from the flock's uniforms every frame
// (`copyFlockPath`); the reference shares the uniform objects themselves.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { createBoltRibbonGeometry } from "../geometry";
import type { Swarm } from "../vfx/swarm";
import type { Shape, ShapeOptions } from "../wesl";
import trailWesl from "./ember_trail.wesl?raw";

/** The path uniforms the trail borrows from the flock (listed, not derived by prefix). */
const FLOCK_UNIFORMS = [
  "uSeed",
  "uLeadMode",
  "uLeadA",
  "uLeadB",
  "uForward",
  "uSideAxis",
  "uLeadRise",
  "uLeadS",
  "uLeadRate",
  "uOrbitRadius",
  "uOrbitHeight",
  "uOrbitTurns",
  "uLattice",
  "uSpacingSide",
  "uSpacingUp",
  "uLag",
  "uJitter",
  "uChurn",
  "uBreathe",
  "uBreatheRate",
  "uWander",
  "uWanderScale",
  "uWanderSpeed",
  "uGather",
] as const;

/** One ribbon of `nodes` nodes per bird; fx0 = (the bird's seed, its slot, 0, 0). */
export function emberTrailGeometry(nodes: number, birds: number): THREE.InstancedBufferGeometry {
  const geometry = createBoltRibbonGeometry(nodes, birds);
  const strands = new Float32Array(Math.max(1, birds) * 4);
  for (let i = 0; i < birds; i++) strands[i * 4 + 1] = i;
  geometry.setAttribute("fx0", new THREE.InstancedBufferAttribute(strands, 4).setUsage(THREE.DynamicDrawUsage));
  return geometry;
}

/** The trails' shape (the reference's `createEmberTrailMaterial`). */
export function emberTrailShape(geometry: THREE.InstancedBufferGeometry): ShapeOptions {
  return {
    name: "EmberTrail",
    source: trailWesl,
    geometry,
    blend: "add",
    readsDepth: true,
    depthTest: true,
    depthWrite: false,
    uniforms: {
      uSeed: 0,
      uLeadMode: 1,
      uLeadA: new THREE.Vector3(),
      uLeadB: new THREE.Vector3(0, 0, 1),
      uForward: new THREE.Vector3(0, 0, 1),
      uSideAxis: new THREE.Vector3(1, 0, 0),
      uLeadRise: 0,
      uLeadS: 0,
      uLeadRate: 1,
      uOrbitRadius: 3,
      uOrbitHeight: 1.5,
      uOrbitTurns: 1,
      uLattice: new THREE.Vector3(6, 3, 8),
      uSpacingSide: 0.5,
      uSpacingUp: 0.35,
      uLag: 0.5,
      uJitter: 0.12,
      uChurn: 0.7,
      uBreathe: 0.18,
      uBreatheRate: 1.6,
      uWander: 0.14,
      uWanderScale: 0.5,
      uWanderSpeed: 0.5,
      uGather: 1,

      uSpan: 0.34,
      uWidth: 0.09,
      uWidthTaper: 1.5,
      uLift: 0.35,
      uSag: 0.4,
      uWobble: 0.5,
      uWobbleScale: 0.7,
      uWobbleSpeed: 0.6,
      uReveal: 1,
      uRevealSpread: 0.35,
      uFade: 1,

      uColorA: new THREE.Color(1, 1, 1),
      uColorB: new THREE.Color(1, 1, 1),
      uColorC: new THREE.Color(1, 1, 1),
      uColorD: new THREE.Color(1, 1, 1),
      uTint: 0.1,
      uTintAlong: 0.7,
      uTintJitter: 0.15,
      uCore: 1.6,
      uHeadBias: 0.45,
      uOpacity: 1,
      uGlow: 1.6,
      uSoftFade: 0.4,
      uGlobalGlow: 1,
    },
  };
}

/** The flock's path numbers, as its shader has them this frame. */
export function copyFlockPath(trail: Shape, flock: Swarm): void {
  const from = flock.uniforms;
  const to = trail.u;
  for (const name of FLOCK_UNIFORMS) {
    const v = from[name].value;
    if (typeof v === "number") to[name].value = v;
    else (to[name].value as THREE.Vector3).copy(v as THREE.Vector3);
  }
}

/** The flock's per-bird seeds into the ribbons, slot for slot (after every `roll`). */
export function copyFlockSeeds(geometry: THREE.InstancedBufferGeometry, flock: Swarm): void {
  const source = flock.geometry.getAttribute("fx0").array;
  const strands = geometry.getAttribute("fx0") as THREE.InstancedBufferAttribute;
  for (let i = 0; i < strands.count; i++) strands.array[i * 4] = source[i * 4];
  strands.needsUpdate = true;
}

/** Four pickers into the trail gradient. */
export function setTrailGradient(trail: Shape, a: string, b: string, c: string, d: string): void {
  const u = trail.u;
  (u.uColorA.value as THREE.Color).copy(getColor(a));
  (u.uColorB.value as THREE.Color).copy(getColor(b));
  (u.uColorC.value as THREE.Color).copy(getColor(c));
  (u.uColorD.value as THREE.Color).copy(getColor(d));
}
