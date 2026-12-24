// Astral stone (the reference's materials/AstralStoneMaterial.js): obelisks of dark stone with a
// starfield in them, clipped by the gate's plane, with a hot lip where they cross it. A growth
// field's material.
//
// Drawn see-through and writing depth, as the native half does. The reference's depth material
// for the shadow pass (the same clip in the shadow map) has no counterpart: a shape's shadow is
// the engine's own.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import { growthDisruptUniforms } from "../vfx/growth_field";
import type { Shape, ShapeOptions } from "../wesl";
import astralStoneWesl from "./astral_stone.wesl?raw";

/** The material (the reference's `createAstralStoneMaterial`): one face of each wall, flat shaded. */
export function astralStoneMaterial(): Omit<ShapeOptions, "geometry"> {
  return {
    name: "Astral stone",
    source: astralStoneWesl,
    blend: "blend",
    lit: true,
    doubleSided: false,
    depthWrite: true,
    uniforms: {
      uGatePoint: new THREE.Vector3(),
      uGateNormal: new THREE.Vector3(0, 1, 0),
      uColorDeep: new THREE.Color("#0d1024"),
      uColorFace: new THREE.Color("#3a3f66"),
      uColorVein: new THREE.Color("#b9a6ff"),
      uColorLip: new THREE.Color("#e6dcff"),
      uColorBirth: new THREE.Color("#ffffff"),
      uFaceCurve: 1.4,
      uVeins: 0.85,
      uVeinScale: 1.6,
      uVeinSharp: 0.62,
      uSpecks: 0.7,
      uSpeckScale: 11.0,
      uGrain: 0.35,
      uGrainScale: 5.5,
      uSeedOffset: 3.1,
      uFresnel: 0.9,
      uFresnelPower: 3.0,
      uGlow: 1.4,
      uBirthGlow: 2.2,
      uLipWidth: 0.22,
      uLipGlow: 2.6,
      uRoughness: 0.72,
      uMetalness: 0.08,
      ...growthDisruptUniforms(),
    },
  };
}

/** Everything again from the settings (the reference's `userData.sync`): `point` and `normal` are
 * the gate's plane, in cast space. (The reference's `stoneEnv`, the environment map's strength,
 * has nothing to drive here.) */
export function syncAstralStone(u: Shape["u"], point: THREE.Vector3, normal: THREE.Vector3): void {
  const c = settings.astralgate;
  const g = settings.global;

  u.uGatePoint.value.copy(point);
  u.uGateNormal.value.copy(normal);

  u.uColorDeep.value.copy(getColor(c.colorStoneDeep));
  u.uColorFace.value.copy(getColor(c.colorStoneFace));
  u.uColorVein.value.copy(getColor(c.colorStoneVein));
  u.uColorLip.value.copy(getColor(c.colorLip));
  u.uColorBirth.value.copy(getColor(c.colorBirth));

  u.uFaceCurve.value = c.stoneFaceCurve;
  u.uVeins.value = c.stoneVeins * g.shaderIntensity;
  u.uVeinScale.value = c.stoneVeinScale * g.noiseFrequency;
  u.uVeinSharp.value = c.stoneVeinSharp;
  u.uSpecks.value = c.stoneSpecks * g.shaderIntensity;
  u.uSpeckScale.value = c.stoneSpeckScale * g.noiseFrequency;
  u.uGrain.value = c.stoneGrain * g.shaderIntensity;
  u.uGrainScale.value = c.stoneGrainScale * g.noiseFrequency;
  u.uSeedOffset.value = c.stoneSeedOffset;

  u.uFresnel.value = c.stoneFresnel * g.fresnel;
  u.uFresnelPower.value = c.stoneFresnelPower;
  u.uGlow.value = c.stoneGlow * g.glow;
  u.uBirthGlow.value = c.birthGlow * g.glow;

  u.uLipWidth.value = c.lipWidth;
  u.uLipGlow.value = c.lipGlow * g.glow;

  u.uRoughness.value = c.stoneRoughness;
  u.uMetalness.value = c.stoneMetalness;
}
