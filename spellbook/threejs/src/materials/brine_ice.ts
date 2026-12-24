// Brine ice (the reference's BrineIceMaterial.js): Brinelock's frozen splash fingers. Milky at the
// foot and glass at the tip, bright down the axis, cracked by world-space expansion seams,
// glinting, and a flash of light as each finger locks. A growth field's material, lit.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import { growthDisruptUniforms } from "../vfx/growth_field";
import type { Shape, ShapeOptions } from "../wesl";
import brineIceWesl from "./brine_ice.wesl?raw";

/** The ice: see-through, both sides drawn (the far wall of a finger shows through the near one),
 * writing depth. */
export function brineIceMaterial(): Omit<ShapeOptions, "geometry"> {
  return {
    name: "Brinelock ice",
    source: brineIceWesl,
    blend: "blend",
    lit: true,
    doubleSided: true,
    depthWrite: true,
    uniforms: {
      uColorIce: new THREE.Color(), uColorAerated: new THREE.Color(), uColorSeam: new THREE.Color(), uColorFlash: new THREE.Color(),
      uAerate: 0.75, uAeratePower: 2.1, uDepthTint: 0.9, uPipe: 1.6, uPipePower: 3.4, uTranslucency: 0.85,
      uSeamScale: 3.2, uSeamStretch: 3.6, uSeamWidth: 0.16, uSeamGlow: 1.5,
      uFresnel: 1.5, uFresnelPower: 2.6, uGlint: 1.1, uGlintScale: 22, uGlintSpeed: 0.35, uGlow: 1.2, uFlashGlow: 3.4, uFlashPower: 2.2,
      uOpacity: 1, uRoughness: 0.08,
      ...growthDisruptUniforms(),
    },
  };
}

/** The palette and every shading control from the live settings (the reference material's
 * `sync`). `iceEnvIntensity` has no counterpart: the lit surface has no environment map strength. */
export function syncBrineIce(u: Shape["u"]): void {
  const c = settings.brinelock;
  const g = settings.global;

  u.uColorIce.value.copy(getColor(c.colorIce));
  u.uColorAerated.value.copy(getColor(c.colorAerated));
  u.uColorSeam.value.copy(getColor(c.colorSeam));
  u.uColorFlash.value.copy(getColor(c.colorIceFlash));

  u.uAerate.value = c.aerate;
  u.uAeratePower.value = Math.max(0.05, c.aeratePower);
  u.uDepthTint.value = c.iceDepthTint;
  u.uPipe.value = c.icePipe;
  u.uPipePower.value = Math.max(0.2, c.icePipePower);
  u.uTranslucency.value = c.iceTranslucency;

  u.uSeamScale.value = c.seamScale * g.noiseFrequency;
  u.uSeamStretch.value = c.seamStretch;
  u.uSeamWidth.value = c.seamWidth;
  u.uSeamGlow.value = c.seamGlow * g.shaderIntensity;

  u.uFresnel.value = c.iceFresnel * g.fresnel;
  u.uFresnelPower.value = c.iceFresnelPower;
  u.uGlint.value = c.iceGlint * g.shaderIntensity;
  u.uGlintScale.value = c.iceGlintScale;
  u.uGlintSpeed.value = c.iceGlintSpeed * g.noiseSpeed;
  u.uGlow.value = c.iceGlow * g.glow;
  u.uFlashGlow.value = c.lockGlow;
  u.uFlashPower.value = Math.max(0.5, c.lockGlowPower);

  u.uOpacity.value = c.iceOpacity * g.opacity;
  u.uRoughness.value = c.iceRoughness;
}
