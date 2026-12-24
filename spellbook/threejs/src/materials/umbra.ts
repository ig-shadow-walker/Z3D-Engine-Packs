// The umbra (the reference's materials/UmbraMaterial.js): the moon's disc over Eclipse's sun,
// drawn on one floor quad.

import * as THREE from "three/webgpu";
import { gradeUniforms, hookFieldsWesl } from "../vfx/hook_fields";
import { acquireGroundQuad } from "../vfx/quads";
import type { ShapeOptions } from "../wesl";
import umbraWesl from "./umbra.wesl?raw";

/** The disc's shape (the reference's `createUmbraMaterial` on the ground quad). */
export function umbraShape(): ShapeOptions {
  return {
    name: "Umbra",
    source: umbraWesl,
    includes: [hookFieldsWesl],
    geometry: acquireGroundQuad(),
    blend: "blend",
    depthTest: true,
    depthWrite: false,
    uniforms: {
      uCentre: new THREE.Vector3(),
      uRadius: 1,
      uReach: 1.4,
      uSeed: 0,
      uFade: 0,
      uEdge: 0.05,
      uShade: 1,
      uOpacity: 0.96,
      uRim: 1.5,
      uRimWidth: 0.09,
      uBead: 0,
      uBeadCount: 9,
      uBeadSize: 0.13,
      uBeadWidth: 0.07,
      uBeadSpin: 0.1,
      uColorUmbra: new THREE.Color(0.02, 0.015, 0.04),
      uColorLimb: new THREE.Color(0.85, 0.78, 1),
      uColorBead: new THREE.Color(1, 0.96, 0.88),
      uGlobalGlow: 1,
      uShaderIntensity: 1,
      // Graded with the picture while the spell holds the grade hook.
      ...gradeUniforms(),
    },
  };
}
