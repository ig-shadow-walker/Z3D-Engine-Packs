// Photon beams (the reference's PhotonBeamMaterial.js): a lattice of thin gaussian beams in one
// instanced draw, each pixel the closed-form line integral of a beam along the view ray.

import * as THREE from "three/webgpu";
import type { ShapeOptions } from "../wesl";
import photonBeamWesl from "./photon_beam.wesl?raw";

/** Beams the geometry is made for: 3 × 5 × 5 = 75 is a 5-node lattice. */
export const MAX_PHOTON_BEAMS = 96;

/** The instanced hull: a capped unit cylinder a beam, only ever a bound; `fx0.x` is the beam's
 * index. */
export function createPhotonBeamGeometry(capacity = MAX_PHOTON_BEAMS, sides = 6): THREE.InstancedBufferGeometry {
  const count = Math.max(1, Math.round(capacity));
  const slots = new Float32Array(count * 4);
  for (let i = 0; i < count; i++) slots[i * 4] = i;

  const hull = new THREE.CylinderGeometry(1, 1, 1, Math.max(3, Math.round(sides)), 1, false);
  const geometry = new THREE.InstancedBufferGeometry();
  geometry.setAttribute("position", hull.getAttribute("position"));
  geometry.setIndex(hull.getIndex());
  geometry.setAttribute("fx0", new THREE.InstancedBufferAttribute(slots, 4));
  geometry.instanceCount = 0;
  // Placed in the world by the vertex shader.
  geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
  return geometry;
}

/** The lattice: added light, no depth test (the integral stops at the scene's depth itself).
 * The spell draws it from the hull's back faces. */
export function photonBeamShape(geometry: THREE.BufferGeometry): ShapeOptions {
  return {
    name: "Photonlattice:beams",
    source: photonBeamWesl,
    geometry,
    blend: "add",
    readsDepth: true,
    depthTest: false,
    uniforms: {
      uAnchor: new THREE.Vector3(), uAlong: new THREE.Vector3(0, 0, 1), uSide: new THREE.Vector3(1, 0, 0), uUp: new THREE.Vector3(0, 1, 0),
      uGrid: new THREE.Vector3(4, 4, 4), uSpan: new THREE.Vector3(3, 2, 3), uLift: 2.4, uOverhang: 0.5, uSpin: 0, uSeed: 0,
      uRadius: 0.05, uHaloScale: 4, uHullPad: 3.2,
      uAssemble: 0, uStagger: 0.55, uFlicker: 0.16, uFlickerSpeed: 1.4, uFade: 1,
      uDensity: 2.4, uCoreGain: 1, uHaloGain: 0.35, uEndTaper: 0.14, uEndTint: 0.6, uPulse: 0, uPulseAt: 0.5, uPulseWidth: 0.16, uIntensity: 1,
      uColorCore: new THREE.Color(1, 0.98, 0.9), uColorHalo: new THREE.Color(0.62, 0.85, 1), uColorEnd: new THREE.Color(1, 0.78, 0.45),
      uGlobalGlow: 1, uShaderIntensity: 1,
    },
  };
}

/** How many beams a node count gives: three families of plane-grids. */
export function photonBeamCount(gx: number, gy: number, gz: number): number {
  const x = Math.max(1, Math.round(gx));
  const y = Math.max(1, Math.round(gy));
  const z = Math.max(1, Math.round(gz));
  return Math.min(MAX_PHOTON_BEAMS, y * z + x * z + x * y);
}
