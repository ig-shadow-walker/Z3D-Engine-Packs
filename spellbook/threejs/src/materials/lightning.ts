// Lightning (the reference's LightningMaterial.js): a bolt of filaments whose whole path the
// vertex shader makes, drawn as a wide halo and a hot core over the same ribbons.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import lightningWesl from "./lightning.wesl?raw";

/** The two passes a bolt is drawn in: the same ribbons, a different width and profile. */
export const BoltPass = Object.freeze({
  CORE: 0, // the hot filament
  GLOW: 1, // the wide halo it sits in
});

/** A cast's own state. */
export interface BoltState {
  /** The hand and the impact point, in the cast's space. */
  origin: THREE.Vector3;
  target: THREE.Vector3;
  side: THREE.Vector3;
  /** How far the strike front has got, 0 to 1. */
  progress: number;
  fade: number;
  seed: number;
  strands: number;
}

/** One pass of a bolt (the reference's `createLightningMaterial`). */
export function lightningShape(geometry: THREE.BufferGeometry, pass: number = BoltPass.CORE): ShapeOptions {
  const glow = pass === BoltPass.GLOW;
  return {
    name: glow ? "Lightning halo" : "Lightning core",
    source: lightningWesl,
    geometry,
    blend: "add",
    readsDepth: true,
    uniforms: {
      uPass: pass,
      uOrigin: new THREE.Vector3(), uTarget: new THREE.Vector3(0, 0, 1), uSide: new THREE.Vector3(1, 0, 0),
      uSag: 0.2, uSeed: 0, uRestrike: 24, uProgress: 0, uFade: 1, uStrands: 9, uSpread: 0.75, uSpreadNear: 0.05, uSpreadCurve: 1.6, uTwist: 0.45, uTwistSpeed: 0.8, uBranchDim: 0.72,
      uJitter: 0.34, uJitterScale: 0.85, uOctaves: 4, uJitterFalloff: 0.55, uCrawl: 3.2, uPinch: 0.14, uConverge: 0.8,
      uWidth: 0.085, uWidthTip: 0.5, uWidthCurve: 1, uCoreWidth: 2.1, uCoreSharp: 3.4, uGlowFalloff: 2.4, uWidthScale: glow ? 8 : 1, uPassOpacity: glow ? 0.32 : 1, uSoftFade: 0.5,
      uFlicker: 0.3, uFlickerSpeed: 34, uStrandFlash: 0.5, uTipGlow: 2, uTipLength: 0.08, uOpacity: 1, uGlow: 2.3,
      uColorCore: new THREE.Color(1, 1, 1), uColorInner: new THREE.Color(0.78, 0.92, 1), uColorOuter: new THREE.Color(0.22, 0.62, 1), uColorHalo: new THREE.Color(0.04, 0.24, 0.78),
      uGlobalGlow: 1,
    },
  };
}

/** Writes the spell's settings and the cast's state into one pass (the reference's `sync`). */
export function syncLightning(shape: Shape, pass: number, state: BoltState): void {
  const c = settings.thunder;
  const g = settings.global;
  const u = shape.u;
  const glow = pass === BoltPass.GLOW;

  u.uOrigin.value.copy(state.origin);
  u.uTarget.value.copy(state.target);
  u.uSide.value.copy(state.side);
  u.uSeed.value = state.seed;
  u.uProgress.value = state.progress;
  u.uFade.value = state.fade;
  u.uStrands.value = state.strands;

  u.uSag.value = c.sag;
  u.uRestrike.value = c.restrike;
  u.uSpread.value = c.spread;
  u.uSpreadNear.value = c.spreadNear;
  u.uSpreadCurve.value = c.spreadCurve;
  u.uTwist.value = c.twist;
  u.uTwistSpeed.value = c.twistSpeed;
  u.uBranchDim.value = c.branchDim;

  // The kinks are where the randomness and noise multipliers bite.
  u.uJitter.value = c.jitter * g.randomness * g.noiseStrength;
  u.uJitterScale.value = c.jitterScale * g.noiseFrequency;
  u.uOctaves.value = Math.round(c.octaves);
  u.uJitterFalloff.value = c.jitterFalloff;
  u.uCrawl.value = c.crawl * g.noiseSpeed;
  u.uPinch.value = c.pinch;
  u.uConverge.value = c.converge;

  u.uWidth.value = c.width;
  u.uWidthTip.value = c.widthTip;
  u.uWidthCurve.value = c.widthCurve;
  u.uCoreWidth.value = c.coreWidth;
  u.uCoreSharp.value = c.coreSharp;
  u.uGlowFalloff.value = c.glowFalloff;
  u.uWidthScale.value = glow ? c.glowWidth : 1;
  u.uPassOpacity.value = glow ? c.glowOpacity : 1;
  u.uSoftFade.value = c.softFade;

  u.uFlicker.value = c.flicker;
  u.uFlickerSpeed.value = c.flickerSpeed;
  u.uStrandFlash.value = c.strandFlash;
  u.uTipGlow.value = c.tipGlow;
  u.uTipLength.value = c.tipLength;

  u.uOpacity.value = c.opacity * g.opacity;
  u.uGlow.value = c.glow;
  u.uGlobalGlow.value = g.glow;

  u.uColorCore.value.copy(getColor(c.colorCore));
  u.uColorInner.value.copy(getColor(c.colorInner));
  u.uColorOuter.value.copy(getColor(c.colorOuter));
  u.uColorHalo.value.copy(getColor(c.colorHalo));
}
