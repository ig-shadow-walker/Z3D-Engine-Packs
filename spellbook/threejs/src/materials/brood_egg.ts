// A brood egg (the reference's materials/BroodEggMaterial.js): the material of a two-piece
// chitin shell that inflates, thins and splits, for a growth field whose shape is the two
// half-shells Broodburst builds. The pose and the shading are in brood_egg.wesl.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import broodEggWesl from "./brood_egg.wesl?raw";

/** The egg material for a growth field (the reference's `createBroodEggMaterial`): see-through,
 * both sides (once the seam gives you look straight into the shell), writing depth. */
export function broodEggMaterial(): Omit<ShapeOptions, "geometry"> {
  const v = () => new THREE.Color();
  return {
    name: "Brood eggs",
    source: broodEggWesl,
    blend: "blend",
    lit: true,
    doubleSided: true,
    depthWrite: true,
    uniforms: {
      // The swell: where on the ramp (0..1) it starts, where the seam gives, how much of the
      // ramp the seam takes to open, and where the husk stops being there.
      uSwellAt: 0.08, uSplitAt: 0.62, uSplitSpan: 0.22, uHuskAt: 0.9,
      uSwell: 0.42, uSwellCurve: 1.8, uBulge: 0.3, uStretch: 0.24, uThrob: 0.055, uThrobRate: 7.0,
      // The split.
      uGape: 1.25, uGapeSlide: 0.12, uGapeLift: 0.06, uGapeCurve: 0.6,
      // The shell.
      uVeins: 0.85, uVeinScale: 5.5, uVeinBands: 2.6, uVeinSharp: 0.62, uMottle: 0.35, uMottleScale: 2.2,
      uRimWidth: 0.55, uRimDark: 0.7, uRimGlow: 1.6, uFresnel: 1.2, uFresnelPower: 2.4,
      uThin: 2.2, uThinPower: 3.0, uBroodGlow: 2.6, uBroodRise: 1.7,
      uGlow: 1.0,
      // 0..1, the whole clutch's alpha.
      uHuskFade: 1.0,
      uRoughness: 0.48,
      uColorShell: v(), uColorBelly: v(), uColorVein: v(), uColorBrood: v(), uColorRim: v(),
    },
  };
}

/** The palette and every shading control from the settings (the reference material's `sync`).
 * `fade`: 1 while the clutch stands, down to 0 as it dies. */
export function syncBroodEgg(u: Shape["u"], fade: number): void {
  const c = settings.broodburst;
  const g = settings.global;

  u.uSwellAt.value = c.swellAt;
  u.uSplitAt.value = c.splitAt;
  u.uSplitSpan.value = c.splitSpan;
  u.uHuskAt.value = c.huskAt;
  u.uSwell.value = c.swell;
  u.uSwellCurve.value = c.swellCurve;
  u.uBulge.value = c.bulge;
  u.uStretch.value = c.stretch;
  u.uThrob.value = c.throb;
  u.uThrobRate.value = c.throbRate;

  u.uGape.value = c.gape;
  u.uGapeSlide.value = c.gapeSlide;
  u.uGapeLift.value = c.gapeLift;
  u.uGapeCurve.value = c.gapeCurve;

  u.uVeins.value = c.veins * g.shaderIntensity;
  u.uVeinScale.value = c.veinScale * g.noiseFrequency;
  u.uVeinBands.value = c.veinBands * g.noiseFrequency;
  u.uVeinSharp.value = c.veinSharp;
  u.uMottle.value = c.mottle * g.noiseStrength;
  u.uMottleScale.value = c.mottleScale * g.noiseFrequency;
  u.uRimWidth.value = c.rimWidth;
  u.uRimDark.value = c.rimDark;
  u.uRimGlow.value = c.rimGlow;
  u.uFresnel.value = c.shellFresnel * g.fresnel;
  u.uFresnelPower.value = c.shellFresnelPower;
  u.uThin.value = c.thin * g.shaderIntensity;
  u.uThinPower.value = c.thinPower;
  u.uBroodGlow.value = c.broodGlow;
  u.uBroodRise.value = c.broodRise;
  u.uGlow.value = c.shellGlow * g.glow;
  u.uHuskFade.value = fade;
  u.uRoughness.value = c.shellRoughness;

  u.uColorShell.value.copy(getColor(c.colorShell));
  u.uColorBelly.value.copy(getColor(c.colorBelly));
  u.uColorVein.value.copy(getColor(c.colorVein));
  u.uColorBrood.value.copy(getColor(c.colorBrood));
  u.uColorRim.value.copy(getColor(c.colorRim));
}
