// Sheet ice (the reference's SheetIceMaterial.js): the thin, curling plates of Rimewalker. Clear
// face-on and deep edge-on, a lip that lights once a plate has rolled, world-space rime grain and
// glints, and a sublimation front that eats the corridor from the caster's end. The roll itself
// is in the shader's vertex stage, clocked off the growth field's birth flash.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import sheetIceWesl from "./sheet_ice.wesl?raw";

/** The plate material (the reference's `createSheetIceMaterial`): see-through, both sides drawn,
 * writing depth so the plates sort against each other. */
export function sheetIceMaterial(): Omit<ShapeOptions, "geometry"> {
  return {
    name: "Rime plates",
    source: sheetIceWesl,
    blend: "blend",
    lit: true,
    doubleSided: true,
    depthWrite: true,
    uniforms: {
      // The roll.
      uCurl: 2.5, uCurlDelay: 0.34, uCurlSpread: 0.55, uCurlHinge: -0.06, uCurlDir: new THREE.Vector2(0, 1),
      // The sublimation front.
      uSublimeOrigin: new THREE.Vector3(), uSublimeDir: new THREE.Vector3(0, 0, 1), uSublimeFront: -1e4, uSublimeEdge: 1.1, uSublimeGlow: 2.2, uColorSublime: new THREE.Color(),
      // The sheet.
      uColorSheet: new THREE.Color(), uColorDeep: new THREE.Color(), uColorLip: new THREE.Color(), uColorGlow: new THREE.Color(),
      uDepthTint: 1.15, uDepthPower: 1.5, uTranslucency: 0.9, uFresnel: 1.6, uFresnelPower: 2.2,
      uLipGlow: 1.8, uLipWidth: 0.45, uLipPower: 1.6, uGrain: 0.4, uGrainScale: 4.5,
      uGlint: 1.3, uGlintScale: 26, uGlintSpeed: 0.5, uGlow: 1.25, uBirthGlow: 2.6, uBirthPower: 6,
      uOpacity: 1, uRoughness: 0.14,
    },
  };
}

/** The palette and every shading control from the live settings (the reference material's
 * `sync`). */
export function syncSheetIce(u: Shape["u"]): void {
  const c = settings.rime;
  const g = settings.global;

  u.uColorSheet.value.copy(getColor(c.colorSheet));
  u.uColorDeep.value.copy(getColor(c.colorDeep));
  u.uColorLip.value.copy(getColor(c.colorLip));
  u.uColorGlow.value.copy(getColor(c.colorGlow));
  u.uColorSublime.value.copy(getColor(c.colorSublime));

  u.uCurl.value = c.curl;
  u.uCurlDelay.value = Math.min(0.95, c.curlDelay);
  u.uCurlSpread.value = c.curlSpread * g.randomness;
  u.uCurlHinge.value = c.curlHinge;

  u.uDepthTint.value = c.depthTint;
  u.uDepthPower.value = c.depthPower;
  u.uTranslucency.value = c.translucency;
  u.uFresnel.value = c.fresnel * g.fresnel;
  u.uFresnelPower.value = c.fresnelPower;
  u.uLipGlow.value = c.lipGlow;
  u.uLipWidth.value = Math.min(0.99, c.lipWidth);
  u.uLipPower.value = c.lipPower;
  u.uGrain.value = c.grain * g.shaderIntensity;
  u.uGrainScale.value = c.grainScale * g.noiseFrequency;
  u.uGlint.value = c.glint * g.shaderIntensity;
  u.uGlintScale.value = c.glintScale;
  u.uGlintSpeed.value = c.glintSpeed * g.noiseSpeed;
  u.uGlow.value = c.glow * g.glow;
  u.uBirthGlow.value = c.birthGlow;
  u.uBirthPower.value = Math.max(0.5, c.birthPower);
  u.uSublimeEdge.value = Math.max(0.02, c.sublimeEdge);
  u.uSublimeGlow.value = c.sublimeGlow;

  u.uOpacity.value = c.opacity * g.opacity;
  u.uRoughness.value = c.roughness;
}
