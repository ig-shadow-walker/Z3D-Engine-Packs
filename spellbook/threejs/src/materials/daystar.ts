// The daystar (the reference's materials/DaystarMaterial.js): the sun Dawnbreak sweeps across
// the sky, drawn on one camera-facing quad.

import * as THREE from "three/webgpu";
import { uprightQuad } from "../vfx/quads";
import type { ShapeOptions } from "../wesl";
import daystarWesl from "./daystar.wesl?raw";

/** The disc's shape (the reference's `createDaystarMaterial` on its upright quad). */
export function daystarShape(): ShapeOptions {
  return {
    name: "Daystar",
    source: daystarWesl,
    geometry: uprightQuad(),
    blend: "add",
    depthTest: true,
    uniforms: {
      uCentre: new THREE.Vector3(),
      uSize: 3,
      uSpan: 4,
      uSeed: 0,
      uFade: 0,
      uWarm: 0,
      uSoft: 0.12,
      uLimb: 0.35,
      uHalo: 3.4,
      uHaloFalloff: 2.6,
      uFlare: 0.55,
      uFlareLength: 0.85,
      uFlareWidth: 0.18,
      uGranule: 0.35,
      uGranuleScale: 1.6,
      uGranuleSpeed: 0.15,
      uGlow: 2.4,
      uShaderIntensity: 1,
      uOpacity: 1,
      uColorCore: new THREE.Color(1, 0.98, 0.9),
      uColorLow: new THREE.Color(1, 0.55, 0.22),
      uColorHalo: new THREE.Color(1, 0.78, 0.45),
    },
  };
}
