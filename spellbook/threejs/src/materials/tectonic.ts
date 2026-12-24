// Tectonic Slam's fissures (the reference's TectonicMaterial.js): one ribbon strip drawn twice,
// the gash (blended) and the underglow (added), placed entirely in the vertex shader from a
// unitless walk.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { clamp } from "../math";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import tectonicWesl from "./tectonic.wesl?raw";

/** The most main arms in one slam: the network is always generated for this many and the `arms`
 * setting culls them in the shader. */
export const MAX_FISSURE_ARMS = 8;

/** Which of the two passes over the ribbon a shape draws. */
export const FissurePass = Object.freeze({
  /** The open crack: dark seam, hot floor, white tip. */
  GASH: 0,
  /** The ember light it throws onto the stone either side. */
  UNDERGLOW: 1,
});

const TAU = Math.PI * 2;

/** What a cast hands both passes: dice and clocks only. */
export interface FissureState {
  centre: THREE.Vector3;
  age: number;
  fade: number;
  seed: number;
  spin: number;
}

/** One pass of the network (the reference's `createFissureMaterial`). */
export function fissureShape(pass: number, geometry: THREE.BufferGeometry): ShapeOptions {
  const glow = pass === FissurePass.UNDERGLOW;
  return {
    name: glow ? "TectonicUnderglow" : "TectonicGash",
    source: tectonicWesl,
    geometry,
    blend: glow ? "add" : "blend",
    doubleSided: true,
    uniforms: {
      uPass: pass,
      uCentre: new THREE.Vector3(),
      uRadius: 7,
      uAge: 0,
      uSpin: 0,
      uArms: 5,
      uArmJitter: 0.22,
      uWander: 1.1,
      uSpeedMin: 9,
      uSpeedMax: 17,
      uWidth: 0.5,
      uWidthScale: glow ? 3.4 : 1,
      uOpenLag: 0.9,
      uForkFrac: 0.7,
      uForkLength: 0.8,
      uFade: 1,
      uSeed: 0,
      uTipFeather: 0.3,
      uHeat: 1.6,
      uCool: 1.1,
      uPulse: 3.2,
      uFlicker: 0.35,
      uTipFlash: 1.6,
      uGrain: 0.45,
      uPassOpacity: glow ? 0.5 : 1,
      uGlobalGlow: 1,
      uShaderIntensity: 1,
      uColorSeam: new THREE.Color(0.05, 0.04, 0.03),
      uColorRed: new THREE.Color(0.5, 0.13, 0.03),
      uColorEmber: new THREE.Color(1, 0.48, 0.16),
      uColorHot: new THREE.Color(1, 0.85, 0.63),
    },
  };
}

/** Writes the live settings and the cast's dice into one pass. */
export function syncFissure(shape: Shape, pass: number, state: FissureState): void {
  const c = settings.tectonic;
  const g = settings.global;
  const u = shape.u;
  const glow = pass === FissurePass.UNDERGLOW;

  u.uCentre.value.copy(state.centre);
  u.uCentre.value.y = c.fissureHeight;
  u.uAge.value = state.age;
  u.uFade.value = state.fade;
  u.uSeed.value = state.seed;
  // A 0..1 dice on the CPU; the turn is applied here.
  u.uSpin.value = state.spin * TAU;

  u.uRadius.value = Math.max(0.2, c.zoneRadius);
  u.uArms.value = clamp(Math.round(c.arms), 1, MAX_FISSURE_ARMS);
  u.uArmJitter.value = c.armJitter;
  u.uWander.value = c.wander * g.randomness;
  u.uSpeedMin.value = Math.max(0.2, c.fissureSpeed) * g.speed;
  u.uSpeedMax.value = Math.max(0.2, c.fissureSpeed * (1 + Math.max(0, c.speedSpread))) * g.speed;

  u.uWidth.value = c.fissureWidth;
  u.uWidthScale.value = glow ? c.glowWidth : 1;
  u.uOpenLag.value = c.openLag;
  u.uTipFeather.value = c.tipFeather;
  u.uForkFrac.value = c.forks;
  u.uForkLength.value = c.forkLength;

  u.uHeat.value = c.emberHeat * g.shaderIntensity;
  u.uCool.value = c.emberCool;
  u.uPulse.value = c.emberPulse;
  u.uFlicker.value = c.emberFlicker;
  u.uTipFlash.value = c.tipFlash;
  u.uGrain.value = c.fissureGrain * g.noiseStrength;
  u.uPassOpacity.value = (glow ? c.glowOpacity : c.gashOpacity) * g.opacity;
  u.uGlobalGlow.value = g.glow;
  u.uShaderIntensity.value = g.shaderIntensity;

  u.uColorSeam.value.copy(getColor(c.colorSeam));
  u.uColorRed.value.copy(getColor(c.colorMagma));
  u.uColorEmber.value.copy(getColor(c.colorEmber));
  u.uColorHot.value.copy(getColor(c.colorHot));
}
