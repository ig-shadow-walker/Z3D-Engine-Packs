// The snare (the reference's SnareMaterial.js): the cage, a tower of lightning ribbons whose
// paths the vertex shader makes (drawn as a wide halo and a hot core), and the charged circle on
// the floor under it.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import snareWesl from "./snare.wesl?raw";
import snareFieldWesl from "./snare_field.wesl?raw";

/** The two passes the cage is drawn in: the same ribbons, a different width and profile. */
export const SnarePass = Object.freeze({
  CORE: 0, // the hot filaments
  GLOW: 1, // the wide halo they sit in
});

/** A cast's own state, for the cage. */
export interface SnareState {
  /** The trap's point on the floor. */
  centre: THREE.Vector3;
  /** Where the leash leaves the caster, and its travelling tip. */
  hand: THREE.Vector3;
  front: THREE.Vector3;
  /** The footprint in metres, eased by the snap; the column's height in metres. */
  radius: number;
  height: number;
  fade: number;
  seed: number;
  /** How many ribbons each role has now. */
  counts: { leash: number; column: number; tendril: number; rim: number };
}

/** A cast's own state, for the field. */
export interface SnareFieldState {
  /** Its middle, in the cast's space. */
  centre: THREE.Vector3;
  /** Radians it's turned about its middle. */
  turn: number;
  radius: number;
  quadSize: number;
  fade: number;
  seed: number;
}

/** One pass of the cage (the reference's `createSnareCageMaterial`). */
export function snareCageShape(geometry: THREE.BufferGeometry, pass: number = SnarePass.CORE): ShapeOptions {
  const glow = pass === SnarePass.GLOW;
  return {
    name: glow ? "Snare cage halo" : "Snare cage core",
    source: snareWesl,
    geometry,
    blend: "add",
    readsDepth: true,
    doubleSided: true,
    replace: [["const CAGE_GLOW: bool = false;", `const CAGE_GLOW: bool = ${glow};`]],
    uniforms: {
      uCentre: new THREE.Vector3(), uHand: new THREE.Vector3(), uFront: new THREE.Vector3(0, 0, 1),
      uRadius: 4.4, uHeight: 6.2, uSeed: 0, uRestrike: 21, uFade: 1,
      uCountLeash: 3, uCountColumn: 8, uCountTendril: 12, uCountRim: 7,
      uLeashSag: -0.35, uLeashSpread: 0.22, uLeashCling: 0.12, uLeashKink: 0.3, uLeashWidth: 1,
      uHeightCurve: 0.85, uThroat: 0.07, uColumnSpread: 0.17, uColumnCurve: 1.35, uColumnFlare: 0.12, uColumnTwist: 0.55, uColumnSpin: 0.4, uColumnKink: 0.24, uColumnWidth: 1.6, uColumnTaper: 0.55,
      uTendrilInner: 0.06, uTendrilReach: 1, uTendrilCurve: 0.8, uTendrilWander: 0.9, uTendrilArch: 0.22, uTendrilHug: 0.05, uTendrilSpin: 0.05, uTendrilKink: 0.18, uTendrilWidth: 0.75, uTendrilDim: 0.8,
      uRimSpan: 0.19, uRimSpeed: 0.28, uRimHeight: 0.35, uRimJitter: 0.16, uRimKink: 0.12, uRimWidth: 0.7, uRimDim: 0.9,
      uJitter: 1, uJitterScale: 1.4, uOctaves: 4, uJitterFalloff: 0.55, uCrawl: 2.4, uPinch: 0.16,
      uWidth: 0.032, uWidthScale: glow ? 6.2 : 1, uPassOpacity: glow ? 0.44 : 1, uStrandFlash: 0.45, uFlickerSpeed: 30, uFlicker: 0.26,
      uCoreSharp: 4.4, uGlowFalloff: 2.3, uSoftFade: 0.7, uOpacity: 1, uGlow: 2.2,
      uColorCore: new THREE.Color(1, 1, 1), uColorInner: new THREE.Color(0.86, 0.82, 1), uColorOuter: new THREE.Color(0.56, 0.42, 1), uColorHalo: new THREE.Color(0.16, 0.05, 0.55),
      uGlobalGlow: 1,
    },
  };
}

/** Writes the spell's settings and the cast's state into one pass (the reference's cage `sync`). */
export function syncSnareCage(shape: Shape, pass: number, state: SnareState): void {
  const c = settings.snare;
  const g = settings.global;
  const u = shape.u;
  const glow = pass === SnarePass.GLOW;

  u.uCentre.value.copy(state.centre);
  u.uHand.value.copy(state.hand);
  u.uFront.value.copy(state.front);
  u.uRadius.value = state.radius;
  u.uHeight.value = state.height;
  u.uSeed.value = state.seed;
  u.uFade.value = state.fade;

  u.uCountLeash.value = state.counts.leash;
  u.uCountColumn.value = state.counts.column;
  u.uCountTendril.value = state.counts.tendril;
  u.uCountRim.value = state.counts.rim;

  u.uRestrike.value = c.restrike;

  u.uLeashSag.value = c.leashSag;
  u.uLeashSpread.value = c.leashSpread;
  u.uLeashCling.value = c.leashCling;
  u.uLeashKink.value = c.leashKink;
  u.uLeashWidth.value = c.leashWidth;

  u.uHeightCurve.value = c.heightCurve;
  u.uThroat.value = c.throat;
  u.uColumnSpread.value = c.columnSpread;
  u.uColumnCurve.value = c.columnCurve;
  u.uColumnFlare.value = c.columnFlare;
  u.uColumnTwist.value = c.columnTwist;
  u.uColumnSpin.value = c.columnSpin;
  u.uColumnKink.value = c.columnKink;
  u.uColumnWidth.value = c.columnWidth;
  u.uColumnTaper.value = c.columnTaper;

  u.uTendrilInner.value = c.tendrilInner;
  u.uTendrilReach.value = c.tendrilReach;
  u.uTendrilCurve.value = c.tendrilCurve;
  u.uTendrilWander.value = c.tendrilWander;
  u.uTendrilArch.value = c.tendrilArch;
  u.uTendrilHug.value = c.tendrilHug;
  u.uTendrilSpin.value = c.tendrilSpin;
  u.uTendrilKink.value = c.tendrilKink;
  u.uTendrilWidth.value = c.tendrilWidth;
  u.uTendrilDim.value = c.tendrilDim;

  u.uRimSpan.value = c.rimSpan;
  u.uRimSpeed.value = c.rimSpeed;
  u.uRimHeight.value = c.rimHeight;
  u.uRimJitter.value = c.rimJitter;
  u.uRimKink.value = c.rimKink;
  u.uRimWidth.value = c.rimWidth;
  u.uRimDim.value = c.rimDim;

  // The kinks are where the randomness and noise multipliers bite.
  u.uJitter.value = c.jitter * g.randomness * g.noiseStrength;
  u.uJitterScale.value = c.jitterScale * g.noiseFrequency;
  u.uOctaves.value = Math.round(c.octaves);
  u.uJitterFalloff.value = c.jitterFalloff;
  u.uCrawl.value = c.crawl * g.noiseSpeed;
  u.uPinch.value = c.pinch;

  u.uWidth.value = c.width;
  u.uWidthScale.value = glow ? c.glowWidth : 1;
  u.uPassOpacity.value = glow ? c.glowOpacity : 1;

  u.uStrandFlash.value = c.strandFlash;
  u.uFlickerSpeed.value = c.flickerSpeed;
  u.uFlicker.value = c.flicker;
  u.uCoreSharp.value = c.coreSharp;
  u.uGlowFalloff.value = c.glowFalloff;
  u.uSoftFade.value = c.softFade;
  u.uOpacity.value = c.opacity * g.opacity;
  u.uGlow.value = c.glow;
  u.uGlobalGlow.value = g.glow;

  u.uColorCore.value.copy(getColor(c.colorCore));
  u.uColorInner.value.copy(getColor(c.colorInner));
  u.uColorOuter.value.copy(getColor(c.colorOuter));
  u.uColorHalo.value.copy(getColor(c.colorHalo));
}

/** A flat unit square about the origin, laid on the floor. */
export function createSnareFieldGeometry(): THREE.BufferGeometry {
  return new THREE.PlaneGeometry(1, 1, 1, 1).rotateX(-Math.PI / 2);
}

/** The charged circle on the floor (the reference's `createSnareFieldMaterial`). */
export function snareFieldShape(geometry: THREE.BufferGeometry): ShapeOptions {
  return {
    name: "Snare field",
    source: snareFieldWesl,
    geometry,
    blend: "add",
    doubleSided: true,
    uniforms: {
      uCentre: new THREE.Vector3(), uTurn: 0, uQuadSize: 12, uRadius: 4.4, uBoundary: 0.4, uBoundaryGlow: 2.6, uFill: 0.3, uFalloff: 1.7,
      uVeins: 1, uVeinScale: 1.5, uVeinSharp: 0.72, uWarp: 0.55, uCrawl: 0.5, uRings: 2.4, uRingSpeed: 0.8, uSpokes: 20, uSpokeLength: 0.5, uSpin: 0.05,
      uCore: 1.3, uCoreSize: 0.22, uPulse: 0.3, uPulseSpeed: 3.4, uSeed: 0, uFade: 1, uOpacity: 1,
      uColorField: new THREE.Color(0.56, 0.42, 1), uColorEdge: new THREE.Color(1, 1, 1), uGlobalGlow: 1,
    },
  };
}

/** The field's numbers from the spell's settings (the reference's field `sync`). */
export function syncSnareField(shape: Shape, state: SnareFieldState): void {
  const c = settings.snare;
  const g = settings.global;
  const u = shape.u;

  u.uCentre.value.copy(state.centre);
  u.uTurn.value = state.turn;
  u.uQuadSize.value = state.quadSize;
  u.uRadius.value = state.radius;
  u.uFade.value = state.fade;
  u.uSeed.value = state.seed;

  u.uBoundary.value = c.fieldBoundary;
  u.uBoundaryGlow.value = c.fieldBoundaryGlow;
  u.uFill.value = c.fieldFill;
  u.uFalloff.value = c.fieldFalloff;
  u.uVeins.value = c.fieldVeins * g.shaderIntensity;
  u.uVeinScale.value = c.fieldVeinScale * g.noiseFrequency;
  u.uVeinSharp.value = c.fieldVeinSharp;
  u.uWarp.value = c.fieldWarp * g.noiseStrength;
  u.uCrawl.value = c.fieldCrawl * g.noiseSpeed;
  u.uRings.value = c.fieldRings;
  u.uRingSpeed.value = c.fieldRingSpeed;
  u.uSpokes.value = Math.max(0, Math.round(c.fieldSpokes));
  u.uSpokeLength.value = c.fieldSpokeLength;
  u.uSpin.value = c.fieldSpin;
  u.uCore.value = c.fieldCore;
  u.uCoreSize.value = c.fieldCoreSize;
  u.uPulse.value = c.fieldPulse;
  u.uPulseSpeed.value = c.fieldPulseSpeed;
  u.uOpacity.value = c.fieldOpacity * g.opacity;
  u.uGlobalGlow.value = g.glow;

  u.uColorField.value.copy(getColor(c.colorField));
  u.uColorEdge.value.copy(getColor(c.colorFieldEdge));
}
