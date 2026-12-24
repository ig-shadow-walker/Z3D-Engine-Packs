// Petals (the reference's PetalMaterial.js): procedurally shaded, procedurally posed flowers for
// Bloomburst. Every petal is stored once, unbent, as (along, across, bearing, dice), and the shader
// bends it from a closed bud to an open flower on each instance's own clock (the growth field's
// birth flash), then throws it in the release. Shaded with a base-to-tip gradient, a vein fan, a
// world-space grain, backlit translucency and a heart glow.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import petalWesl from "./petal.wesl?raw";

/** The flower material (the reference's `createPetalMaterial`): see-through, both sides drawn (a
 * petal has no back), writing depth. */
export function petalMaterial(): Omit<ShapeOptions, "geometry"> {
  return {
    name: "Bloomburst flowers",
    source: petalWesl,
    blend: "blend",
    lit: true,
    doubleSided: true,
    depthWrite: true,
    uniforms: {
      // The stalk and the heart, in the flower's own unit space.
      uStemTop: 0.42, uStemRadius: 0.045, uHeartRadius: 0.085,
      // The blade.
      uWidth: 0.3, uWidthBias: 0.78, uTaper: 0.72, uCrease: 0.42, uCup: 0.34,
      // The two poses: (mid.radial, mid.up, tip.radial, tip.up).
      uBud: new THREE.Vector4(0.02, 0.34, 0.06, 0.68), uOpen: new THREE.Vector4(0.3, 0.42, 0.62, 0.16),
      uUnfurlCurve: 1.5, uPetalStagger: 0.28, uOpenDelay: 0.35,
      // The release (`throw` is a reserved word in WGSL).
      uRelease: 0, uReleaseThrow: 0.9, uLift: 0.55, uSpin: 1.35, uShrink: 0.85, uWilt: 0.65,
      // Colour.
      uColorStem: new THREE.Color(), uColorBase: new THREE.Color(), uColorMid: new THREE.Color(),
      uColorTip: new THREE.Color(), uColorVein: new THREE.Color(), uColorHeart: new THREE.Color(),
      uVeins: 0.55, uVeinCount: 5, uGrain: 0.22, uGrainScale: 7.5, uFresnel: 1.1, uFresnelPower: 2.6,
      uTranslucency: 1.8, uTranslucencyPower: 4, uGlow: 1, uEdgeGlow: 0.7, uHeartGlow: 2.4, uBirthGlow: 1.6,
      uOpacity: 1, uRoughness: 0.62,
    },
  };
}

/** The pose, the palette and every shading control from the live settings (the reference
 * material's `sync`). `release`: 0..1, how far the petals have let go (the fade clock). */
export function syncPetal(u: Shape["u"], release = 0): void {
  const c = settings.bloomburst;
  const g = settings.global;

  u.uStemTop.value = c.stemFrac;
  u.uStemRadius.value = c.stemRadius;
  u.uHeartRadius.value = c.heartRadius;

  u.uWidth.value = c.petalWidth;
  u.uWidthBias.value = c.petalWidthBias;
  u.uTaper.value = c.petalTaper;
  u.uCrease.value = c.petalCrease;
  u.uCup.value = c.petalCup;

  u.uBud.value.set(c.budMidOut, c.budMidUp, c.budTipOut, c.budTipUp);
  u.uOpen.value.set(c.openMidOut, c.openMidUp, c.openTipOut, c.openTipUp);
  u.uUnfurlCurve.value = c.unfurlCurve;
  u.uPetalStagger.value = c.petalStagger;
  // The share of the field's birth ramp (rise + unfurl long) spent climbing.
  u.uOpenDelay.value = c.riseTime / Math.max(1e-3, c.riseTime + c.unfurlTime);

  u.uRelease.value = release;
  u.uReleaseThrow.value = c.releaseThrow;
  u.uLift.value = c.releaseLift;
  u.uSpin.value = c.releaseSpin;
  u.uShrink.value = c.releaseShrink;
  u.uWilt.value = c.stemWilt;

  u.uColorStem.value.copy(getColor(c.colorStem));
  u.uColorBase.value.copy(getColor(c.colorPetalBase));
  u.uColorMid.value.copy(getColor(c.colorPetalMid));
  u.uColorTip.value.copy(getColor(c.colorPetalTip));
  u.uColorVein.value.copy(getColor(c.colorVein));
  u.uColorHeart.value.copy(getColor(c.colorHeart));

  u.uVeins.value = c.veins * g.shaderIntensity;
  u.uVeinCount.value = c.veinCount;
  u.uGrain.value = c.grain * g.shaderIntensity;
  u.uGrainScale.value = c.grainScale * g.noiseFrequency;
  u.uFresnel.value = c.fresnel * g.fresnel;
  u.uFresnelPower.value = c.fresnelPower;
  u.uTranslucency.value = c.translucency;
  u.uTranslucencyPower.value = c.translucencyPower;
  u.uGlow.value = c.petalGlow * g.glow;
  u.uEdgeGlow.value = c.edgeGlow;
  u.uHeartGlow.value = c.heartGlow;
  u.uBirthGlow.value = c.birthGlow;

  u.uOpacity.value = c.petalOpacity * g.opacity;
  u.uRoughness.value = c.petalRoughness;
}
