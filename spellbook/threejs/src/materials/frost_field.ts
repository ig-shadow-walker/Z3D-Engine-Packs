// Frost field (the reference's FrostFieldMaterial.js): the sheet of ice a crown stands on, and
// the curtain of cold air standing on its boundary.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import frostFieldWesl from "./frost_field.wesl?raw";
import frostVeilWesl from "./frost_veil.wesl?raw";

/** The sheet this frame (the reference's field `state`, and where its mesh was put). */
export interface FrostFieldState {
  /** The middle of the footprint, at the sheet's height. */
  centre: THREE.Vector3;
  radius: number;
  quadSize: number;
  freeze: number;
  fade: number;
  seed: number;
}

/** The curtain this frame (the reference's veil `state`, and where its mesh was put). */
export interface FrostVeilState {
  /** The middle of the ring, at half the curtain's height. */
  centre: THREE.Vector3;
  radius: number;
  height: number;
  turn: number;
  fade: number;
  seed: number;
}

/** A flat unit square about the origin (the reference's `PlaneGeometry(1, 1)` laid on the floor). */
export function createFrostFieldGeometry(): THREE.BufferGeometry {
  return new THREE.PlaneGeometry(1, 1, 1, 1).rotateX(-Math.PI / 2);
}

/** An open unit cylinder: radius 1, height 1 about the origin. */
export function createFrostVeilGeometry(): THREE.BufferGeometry {
  return new THREE.CylinderGeometry(1, 1, 1, 72, 12, true);
}

/** Added light on the floor (the reference's `createFrostFieldMaterial`). */
export function frostFieldShape(geometry: THREE.BufferGeometry): ShapeOptions {
  return {
    name: "Frost field",
    source: frostFieldWesl,
    geometry,
    blend: "add",
    uniforms: {
      uCentre: new THREE.Vector3(), uQuadSize: 1, uRadius: 1, uBoundary: 0.4, uBoundaryGlow: 1.6, uFill: 0.3, uFalloff: 1.6, uPlates: 0.6, uPlateScale: 1.4, uSeam: 0.8,
      uFingers: 0.9, uFingerScale: 0.9, uWarp: 0.6, uCrawl: 0.05, uRings: 3, uRingSpeed: 0.2, uSweep: 0.3, uSweepSpeed: 0.1, uCore: 0.6, uCoreSize: 0.3, uPulse: 0.1, uPulseSpeed: 0.4,
      uFreeze: 0, uSeed: 0, uFade: 1, uOpacity: 1, uColorField: new THREE.Color(), uColorEdge: new THREE.Color(), uGlobalGlow: 1,
    },
  };
}

/** Added light, faded where it meets the scene (the reference's `createFrostVeilMaterial`). */
export function frostVeilShape(geometry: THREE.BufferGeometry): ShapeOptions {
  return {
    name: "Frost veil",
    source: frostVeilWesl,
    geometry,
    blend: "add",
    readsDepth: true,
    uniforms: {
      uCentre: new THREE.Vector3(), uRadius: 1, uHeight: 1, uTurn: 0, uFlare: 0.3, uBillow: 0.2, uScale: 0.6, uStretch: 0.3, uFlow: 0.3, uErode: 0.8, uFalloff: 1.4, uSoftFade: 0.6,
      uSeed: 0, uFade: 1, uOpacity: 0.5, uColorVeil: new THREE.Color(), uColorCrest: new THREE.Color(), uGlobalGlow: 1,
    },
  };
}

/** The sheet's numbers from the spell's settings (the reference's field `sync`). */
export function syncFrostField(shape: Shape, state: FrostFieldState): void {
  const c = settings.glacier;
  const g = settings.global;
  const u = shape.u;
  u.uCentre.value.copy(state.centre);
  u.uQuadSize.value = state.quadSize;
  u.uRadius.value = state.radius;
  u.uFreeze.value = state.freeze;
  u.uFade.value = state.fade;
  u.uSeed.value = state.seed;
  u.uBoundary.value = c.fieldBoundary;
  u.uBoundaryGlow.value = c.fieldBoundaryGlow;
  u.uFill.value = c.fieldFill;
  u.uFalloff.value = c.fieldFalloff;
  u.uPlates.value = c.fieldPlates;
  u.uPlateScale.value = c.fieldPlateScale * g.noiseFrequency;
  u.uSeam.value = c.fieldSeam * g.shaderIntensity;
  u.uFingers.value = c.fieldFingers * g.shaderIntensity;
  u.uFingerScale.value = c.fieldFingerScale * g.noiseFrequency;
  u.uWarp.value = c.fieldWarp * g.noiseStrength;
  u.uCrawl.value = c.fieldCrawl * g.noiseSpeed;
  u.uRings.value = c.fieldRings;
  u.uRingSpeed.value = c.fieldRingSpeed;
  u.uSweep.value = c.fieldSweep;
  u.uSweepSpeed.value = c.fieldSweepSpeed;
  u.uCore.value = c.fieldCore;
  u.uCoreSize.value = c.fieldCoreSize;
  u.uPulse.value = c.fieldPulse;
  u.uPulseSpeed.value = c.fieldPulseSpeed;
  u.uOpacity.value = c.fieldOpacity * g.opacity;
  u.uColorField.value.copy(getColor(c.colorField));
  u.uColorEdge.value.copy(getColor(c.colorFieldEdge));
  u.uGlobalGlow.value = g.glow;
}

/** The curtain's numbers from the spell's settings (the reference's veil `sync`). */
export function syncFrostVeil(shape: Shape, state: FrostVeilState): void {
  const c = settings.glacier;
  const g = settings.global;
  const u = shape.u;
  u.uCentre.value.copy(state.centre);
  u.uRadius.value = state.radius;
  u.uHeight.value = state.height;
  u.uTurn.value = state.turn;
  u.uFade.value = state.fade;
  u.uSeed.value = state.seed;
  u.uFlare.value = c.veilFlare;
  u.uBillow.value = c.veilBillow * g.noiseStrength;
  u.uScale.value = c.veilScale * g.noiseFrequency;
  u.uStretch.value = c.veilStretch;
  u.uFlow.value = c.veilFlow * g.noiseSpeed;
  u.uErode.value = c.veilErode;
  u.uFalloff.value = c.veilFalloff;
  u.uSoftFade.value = c.veilSoftFade;
  u.uOpacity.value = c.veil * g.opacity;
  u.uColorVeil.value.copy(getColor(c.colorVeil));
  u.uColorCrest.value.copy(getColor(c.colorVeilCrest));
  u.uGlobalGlow.value = g.glow;
}
