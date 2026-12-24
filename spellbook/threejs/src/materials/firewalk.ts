// Firewalk's two shapes (the reference's materials/FirewalkMaterial.js): the burning soles on the
// floor (`firewalk_sole.wesl`) and the pillar of flame each throws (`firewalk_pillar.wesl`). Both
// place every print from the same numbers, written by `syncPlacement`, so a pillar always stands
// on its own print.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { saturate } from "../math";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import pillarWesl from "./firewalk_pillar.wesl?raw";
import soleWesl from "./firewalk_sole.wesl?raw";

/** Where a walk's prints are (the reference's `createFirewalkPlacement`). */
export interface Placement {
  origin: THREE.Vector3;
  forward: THREE.Vector3;
  side: THREE.Vector3;
  start: number;
  step: number;
  stride: number;
  wander: number;
  lift: number;
  now: number;
}

/** Each print's four numbers (footfall number, dice roll, wander roll, birth time), one `fx0` an
 * instance: the one attribute both meshes share (the reference's `createPrintAttributes`). */
export function createPrintAttribute(capacity: number): THREE.InstancedBufferAttribute {
  const data = new Float32Array(capacity * 4);
  for (let i = 0; i < capacity; i++) {
    data[i * 4] = i;
    data[i * 4 + 3] = -1;
  }
  return new THREE.InstancedBufferAttribute(data, 4).setUsage(THREE.DynamicDrawUsage);
}

/** One unit quad a print (the reference's `printQuad`): on the floor (`ground`) or standing. */
export function createPrintGeometry(prints: THREE.InstancedBufferAttribute, ground: boolean): THREE.InstancedBufferGeometry {
  const geometry = new THREE.InstancedBufferGeometry();
  const position = ground
    ? new Float32Array([-0.5, 0, -0.5, 0.5, 0, -0.5, 0.5, 0, 0.5, -0.5, 0, 0.5])
    : new Float32Array([-0.5, -0.5, 0, 0.5, -0.5, 0, 0.5, 0.5, 0, -0.5, 0.5, 0]);
  geometry.setAttribute("position", new THREE.BufferAttribute(position, 3));
  geometry.setIndex(new THREE.BufferAttribute(new Uint16Array([0, 1, 2, 0, 2, 3]), 1));
  geometry.setAttribute("fx0", prints);
  geometry.instanceCount = 0;
  geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
  return geometry;
}

function placementUniforms() {
  return {
    uOrigin: new THREE.Vector3(), uForward: new THREE.Vector3(0, 0, 1), uSide: new THREE.Vector3(1, 0, 0),
    uStart: 0.9, uStep: 1.15, uStride: 0.32, uWander: 0.05, uLift: 0.015, uNow: 0,
  };
}

/** The soles (the reference's `createSoleMaterial`): alpha-blended, under the pillars. */
export function soleShape(geometry: THREE.BufferGeometry): ShapeOptions {
  const v = () => new THREE.Color();
  return {
    name: "Firewalk soles",
    source: soleWesl,
    geometry,
    blend: "blend",
    readsDepth: true,
    depthWrite: false,
    uniforms: {
      ...placementUniforms(),
      uFootLength: 0.3, uFootWidth: 0.115, uPad: 0.12, uToeOut: 0.13,
      uHeelWidth: 0.78, uBallWidth: 1, uArchCut: 0.42, uSoleRound: 0.02, uToeSize: 0.03, uToeSpread: 0.92, uToeGap: 0.016,
      uRim: 0.016, uHalo: 0.1, uEdge: 0.006, uRollTime: 0.16, uFlashTime: 0.09, uCoolTime: 1.6, uCharTime: 0.5,
      uGrain: 5.5, uVein: 0.6, uRagged: 0.03, uOpacity: 1, uGlow: 2.2, uFade: 1, uSoftFade: 0.3,
      uColorFlash: v(), uColorEmber: v(), uColorChar: v(), uColorAsh: v(), uColorHalo: v(), uGlobalGlow: 1,
    },
  };
}

/** The pillars (the reference's `createPillarMaterial`): added light, because it is fire. */
export function pillarShape(geometry: THREE.BufferGeometry): ShapeOptions {
  const v = () => new THREE.Color();
  return {
    name: "Firewalk pillars",
    source: pillarWesl,
    geometry,
    blend: "add",
    readsDepth: true,
    depthWrite: false,
    uniforms: {
      ...placementUniforms(),
      uHeight: 1.3, uWidth: 0.22, uRiseTime: 0.2, uFallTime: 0.9, uLean: 0.18, uWaver: 0.06, uWaverRate: 3.1,
      uTaper: 1.35, uBulge: 0.55, uNoiseScale: 1.6, uNoiseSpeed: 2.4, uErosion: 0.9, uOpacity: 1, uGlow: 1.7, uFade: 1, uSoftFade: 0.4,
      uColorA: v(), uColorB: v(), uColorC: v(), uColorD: v(), uGlobalGlow: 1,
    },
  };
}

/** The numbers both shapes place the prints from (the reference's `_syncPlacement`). */
export function syncPlacement(shape: Shape, p: Placement): void {
  const u = shape.u;
  u.uOrigin.value.copy(p.origin);
  u.uForward.value.copy(p.forward);
  u.uSide.value.copy(p.side);
  u.uStart.value = p.start;
  u.uStep.value = p.step;
  u.uStride.value = p.stride;
  u.uWander.value = p.wander;
  u.uLift.value = p.lift;
  u.uNow.value = p.now;
}

/** The soles' numbers (the reference's `_syncSole`). */
export function syncSole(shape: Shape, fade: number): void {
  const c = settings.firewalk;
  const g = settings.global;
  const u = shape.u;
  u.uFootLength.value = c.footLength;
  u.uFootWidth.value = c.footWidth;
  u.uPad.value = c.solePad;
  u.uToeOut.value = c.toeOut;

  u.uHeelWidth.value = c.heelWidth;
  u.uBallWidth.value = c.ballWidth;
  u.uArchCut.value = saturate(c.archCut);
  u.uSoleRound.value = c.soleRound;
  u.uToeSize.value = c.toeSize;
  u.uToeSpread.value = c.toeSpread;
  u.uToeGap.value = c.toeGap;

  u.uRim.value = c.soleRim;
  u.uHalo.value = c.soleHalo;
  u.uEdge.value = c.soleEdge;
  u.uRollTime.value = c.rollTime;
  u.uFlashTime.value = c.flashTime;
  // The global lifetime multiplier: this is the sole's whole life.
  u.uCoolTime.value = c.coolTime * g.particleLifetime;
  u.uCharTime.value = c.charTime;
  u.uGrain.value = c.soleGrain * g.noiseFrequency;
  u.uVein.value = c.soleVein;
  u.uRagged.value = c.soleRagged * g.noiseStrength;
  u.uOpacity.value = c.soleOpacity * g.opacity;
  u.uGlow.value = c.soleGlow * g.glow;
  u.uFade.value = fade;
  u.uSoftFade.value = c.soleSoftFade;

  u.uColorFlash.value.copy(getColor(c.colorFlash));
  u.uColorEmber.value.copy(getColor(c.colorEmber));
  u.uColorChar.value.copy(getColor(c.colorChar));
  u.uColorAsh.value.copy(getColor(c.colorAsh));
  u.uColorHalo.value.copy(getColor(c.colorHalo));
  u.uGlobalGlow.value = g.glow;
}

/** The pillars' numbers (the reference's `_syncPillars`). */
export function syncPillars(shape: Shape, fade: number): void {
  const c = settings.firewalk;
  const g = settings.global;
  const u = shape.u;
  u.uHeight.value = c.pillarHeight;
  u.uWidth.value = c.pillarWidth;
  u.uRiseTime.value = c.pillarRise;
  u.uFallTime.value = c.pillarFall * g.lifetime;
  u.uLean.value = c.pillarLean;
  u.uWaver.value = c.pillarWaver;
  u.uWaverRate.value = c.pillarWaverRate;

  u.uTaper.value = c.pillarTaper;
  u.uBulge.value = c.pillarBulge;
  u.uNoiseScale.value = c.pillarNoiseScale * g.noiseFrequency;
  u.uNoiseSpeed.value = c.pillarNoiseSpeed * g.noiseSpeed;
  u.uErosion.value = c.pillarErosion * g.noiseStrength;
  u.uOpacity.value = c.pillarOpacity * g.opacity;
  u.uGlow.value = c.pillarGlow * g.glow;
  u.uFade.value = fade;
  u.uSoftFade.value = c.pillarSoftFade;

  u.uColorA.value.copy(getColor(c.colorPillarA));
  u.uColorB.value.copy(getColor(c.colorPillarB));
  u.uColorC.value.copy(getColor(c.colorPillarC));
  u.uColorD.value.copy(getColor(c.colorPillarD));
  u.uGlobalGlow.value = g.glow;
}
