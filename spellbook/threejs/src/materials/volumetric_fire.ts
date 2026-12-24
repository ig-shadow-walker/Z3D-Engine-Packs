// The meteor's fire trail (the reference's VolumetricFireMaterial.js): a black-body volume
// raymarched inside a camera-facing proxy hull (a RibbonGeometry with its frame).

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import fireWesl from "./volumetric_fire.wesl?raw";

/** How far past the nominal tube radius the fringe shred can push density (the shader's
 * `REACH_HI`). */
export const FIRE_SHRED_REACH = 1.55;

/** The volume's whole outward reach in units of the tube radius: what the hull has to contain
 * (the 1.3 is margin, so the cap's silhouette never sits on the hull's edge). */
export function fireHullReach(): number {
  return FIRE_SHRED_REACH * (1 + settings.meteor.trailBulge) * 1.3;
}

/** Premultiplied, no depth test (the march clips itself on the scene's depth). */
export function fireShape(geometry: THREE.BufferGeometry): ShapeOptions {
  const v = (r: number, g: number, b: number) => new THREE.Color(r, g, b);
  return {
    name: "meteor.trail",
    source: fireWesl,
    geometry,
    blend: "premultiplied",
    readsDepth: true,
    depthTest: false,
    uniforms: {
      uColorCore: v(1, 0.96, 0.82), uColorMid: v(1, 0.69, 0.18), uColorEdge: v(1, 0.24, 0.06), uColorSmoke: v(0.14, 0.1, 0.09),
      uRadius: 0.95, uHeadSize: 2.1, uPlume: 1.8, uWakeSpread: 1.1, uStreamLength: 6, uArcLength: 7, uTailPad: 0.3, uDetachment: 0.5, uSoftness: 0.45, uShred: 1.35, uBulge: 0.28, uBulgeScale: 0.5,
      uFlow: 2.4, uBuoyancy: 2.6, uSwirl: 0.45, uSwirlSpeed: 0.9, uVortex: 1.15, uRingFreq: 0.55, uRingSpeed: 1.6, uNoiseFrequency: 3.2, uNoiseStrength: 0.9, uWarp: 0.2, uTongue: 0.5, uStreamStretch: 0.3, uWisp: 0, uFlicker: 0.45, uLick: 3.2, uOctaves: 5,
      uTempCore: 3500, uTempEdge: 1550, uEmissionCurve: 2.6, uHeatFocus: 1, uHeatFalloff: 1.15, uHeatFollow: 0.2, uTailHeat: 0.5, uPalette: 0, uScatter: 0.9, uScatterFalloff: 2.2,
      uDensity: 1.35, uSoot: 1.5, uCoreClarity: 0.62, uEmission: 6.5, uOpacity: 1, uSteps: 44, uSeed: 0, uHeadFade: 0, uTailFade: 0.1, uShaderIntensity: 1, uGlobalGlow: 1,
    },
  };
}

/** The settings' values (the reference's `sync`). The hull's numbers (uRadius, uStreamLength,
 * uArcLength, uTailPad) are the spell's to write after. */
export function syncFire(shape: Shape): void {
  const c = settings.meteor;
  const g = settings.global;
  const u = shape.u;

  u.uRadius.value = c.trailWidth;
  u.uHeadSize.value = c.trailHeadSize;
  u.uPlume.value = c.trailPlume;
  u.uWakeSpread.value = c.trailWakeSpread;
  u.uDetachment.value = c.trailDetachment;
  u.uSoftness.value = c.trailSoftness;
  u.uShred.value = c.trailShred;
  u.uBulge.value = c.trailBulge;
  u.uBulgeScale.value = c.trailBulgeScale;

  u.uFlow.value = c.trailSpeed * g.noiseSpeed;
  u.uBuoyancy.value = c.trailBuoyancy * g.noiseSpeed;
  u.uSwirl.value = c.trailCurl * g.turbulence;
  u.uSwirlSpeed.value = c.trailSpeed * 0.35 * g.noiseSpeed;
  u.uVortex.value = c.trailVortex * g.turbulence;
  u.uRingFreq.value = c.trailRingFrequency;
  u.uRingSpeed.value = c.trailRingSpeed * g.noiseSpeed;
  u.uNoiseFrequency.value = c.trailNoiseFrequency * g.noiseFrequency;
  u.uNoiseStrength.value = 0.28 * c.trailTurbulence * c.trailNoiseStrength * g.turbulence * g.noiseStrength;
  u.uWarp.value = c.trailWarp * g.turbulence;
  u.uTongue.value = c.trailTongue;
  u.uStreamStretch.value = c.trailStreamStretch;
  u.uWisp.value = c.trailWisps;
  u.uFlicker.value = c.trailFlicker;
  u.uLick.value = c.trailLick;
  u.uOctaves.value = c.trailOctaves;

  u.uTempCore.value = c.trailTempCore;
  u.uTempEdge.value = c.trailTempEdge;
  u.uEmissionCurve.value = c.trailEmissionCurve;
  u.uHeatFocus.value = c.trailHeatFocus;
  u.uHeatFalloff.value = c.trailHeatFalloff;
  u.uHeatFollow.value = c.trailHeatFollow;
  u.uTailHeat.value = c.trailTailHeat;
  u.uPalette.value = c.trailPalette;
  u.uScatter.value = c.trailScatter;
  u.uScatterFalloff.value = c.trailScatterFalloff;

  u.uDensity.value = c.trailDensity;
  u.uSoot.value = c.trailSoot;
  u.uCoreClarity.value = c.trailCoreClarity;
  u.uEmission.value = c.trailGlow * 2.4;
  u.uOpacity.value = c.trailOpacity * g.opacity;
  u.uSteps.value = c.trailSteps;
  u.uTailFade.value = c.trailTailFade;

  // The palette is shared with the rock's seams and the detonation.
  u.uColorCore.value.copy(getColor(c.colorHot));
  u.uColorMid.value.copy(getColor(c.colorFlameMid));
  u.uColorEdge.value.copy(getColor(c.colorFlameEdge));
  u.uColorSmoke.value.copy(getColor(c.colorFlameSmoke));

  u.uShaderIntensity.value = g.shaderIntensity;
  u.uGlobalGlow.value = g.glow;
}
