// The sheet a jet throws where it lands (the reference's DeflectionSheetMaterial.js): the jet's
// in-plane momentum spread round the contact point by the Poisson kernel, a crown lifted by the
// reversed normal momentum, thinning as q / r with a bright rim. Added, both faces, soft against
// the scene.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import deflectionSheetWesl from "./deflection_sheet.wesl?raw";

/** The cast's own frame for the sheet this frame. */
export interface SheetState {
  contact: THREE.Vector3;
  normal: THREE.Vector3;
  axis: THREE.Vector3;
  binormal: THREE.Vector3;
  /** The in-plane momentum fraction, 0..0.985. */
  k: number;
  /** The reversed normal momentum, 0..1. */
  crown: number;
  /** 0..1 of the fan that exists yet. */
  open: number;
  age: number;
  seed: number;
  fade: number;
}

/** The sheet's shape (the reference's `createDeflectionSheetMaterial`) on the beam tube's grid. */
export function deflectionSheetShape(geometry: THREE.BufferGeometry): ShapeOptions {
  const color = (hex: string) => new THREE.Color(hex);
  return {
    name: "torrent.sheet",
    source: deflectionSheetWesl,
    geometry,
    blend: "add",
    readsDepth: true,
    doubleSided: true,
    uniforms: {
      uContact: new THREE.Vector3(), uNormal: new THREE.Vector3(0, 1, 0), uAxis: new THREE.Vector3(0, 0, 1), uBinormal: new THREE.Vector3(1, 0, 0),
      uK: 0.6, uReach: 3.4, uFanPower: 0.8, uOpen: 0, uCrown: 0.12, uCrownFall: 1.6,
      uFingers: 13, uFingerDepth: 0.22, uFingerScale: 3.2, uFingerSpeed: 4.5,
      uRipple: 0.06, uRippleScale: 2.4, uRippleSpeed: 3.0, uAge: 0, uSeed: 0,
      uThin: 1.6, uBody: 0.65, uRimWidth: 0.16, uRimGain: 0.5, uFresnel: 2.6, uSpecular: 0.9, uGloss: 40,
      uOpacity: 1, uGlow: 1.3, uSoftFade: 0.3, uFade: 1,
      uColorSheet: color("#1f7f9a"), uColorThin: color("#0b3a4c"), uColorRim: color("#d6f6ff"), uColorSpray: color("#ffffff"),
      uGlobalGlow: 1,
    },
  };
}

/** Writes the live settings and the cast's frame into the sheet. */
export function syncDeflectionSheet(shape: Shape, state: SheetState): void {
  const c = settings.torrent;
  const g = settings.global;
  const u = shape.u;

  u.uContact.value.copy(state.contact);
  u.uNormal.value.copy(state.normal);
  u.uAxis.value.copy(state.axis);
  u.uBinormal.value.copy(state.binormal);

  u.uK.value = state.k;
  u.uOpen.value = state.open;
  u.uAge.value = state.age;
  u.uSeed.value = state.seed;
  u.uFade.value = state.fade;

  u.uReach.value = c.fanReach;
  u.uFanPower.value = c.fanPower;
  // Scaled by the reflection's own normal component.
  u.uCrown.value = c.fanCrown * state.crown;
  u.uCrownFall.value = c.fanCrownFall;
  u.uFingers.value = c.fanFingers;
  u.uFingerDepth.value = c.fanFingerDepth * g.randomness;
  u.uFingerScale.value = c.fanFingerScale * g.noiseFrequency;
  u.uFingerSpeed.value = c.fanFingerSpeed * g.noiseSpeed;
  u.uRipple.value = c.fanRipple * g.noiseStrength;
  u.uRippleScale.value = c.fanRippleScale * g.noiseFrequency;
  u.uRippleSpeed.value = c.fanRippleSpeed * g.noiseSpeed;

  u.uThin.value = c.fanThin;
  u.uBody.value = c.fanBody;
  u.uRimWidth.value = c.fanRimWidth;
  u.uRimGain.value = c.fanRimGain;
  u.uFresnel.value = c.fanFresnel * g.fresnel;
  u.uSpecular.value = c.fanSpecular;
  u.uGloss.value = c.fanGloss;
  u.uOpacity.value = c.fanOpacity * g.opacity;
  u.uGlow.value = c.fanGlow * g.glow;
  u.uSoftFade.value = c.fanSoftFade;

  u.uColorSheet.value.copy(getColor(c.colorSheet));
  u.uColorThin.value.copy(getColor(c.colorSheetThin));
  u.uColorRim.value.copy(getColor(c.colorSheetRim));
  u.uColorSpray.value.copy(getColor(c.colorSheetSpray));
  u.uGlobalGlow.value = g.glow;
}
