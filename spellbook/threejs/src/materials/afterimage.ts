// Afterimage's body (the reference's AfterimageMaterial.js): a fan of slivers flying the line and
// the frozen copies of it left behind, all one shape whose shader works every copy's instant out
// from the cast's age.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import afterimageWesl from "./afterimage.wesl?raw";

/** The most blades a fan has. */
export const MAX_FINS = 4;
/** The most frozen copies behind the live body. */
export const MAX_SNAPS = 8;

const RINGS = 16;
const SIDES = 10;

/**
 * One sliver: a turned shape along +y from 0 to 1, radius 1 at its widest, both ends coming to a
 * point (its radius is sin(pi y) to `profile`, the shader's AI_PROFILE). `uv` is the cosine and
 * sine of the angle round it: the shader works the normal out from them.
 */
function createSliverGeometry(profile = 0.62): THREE.BufferGeometry {
  const position: number[] = [];
  const uv: number[] = [];
  const index: number[] = [];
  for (let r = 0; r <= RINGS; r++) {
    const y = r / RINGS;
    const radius = Math.pow(Math.max(Math.sin(Math.PI * y), 0), profile);
    for (let s = 0; s <= SIDES; s++) {
      const theta = (s / SIDES) * Math.PI * 2;
      const cos = Math.cos(theta);
      const sin = Math.sin(theta);
      position.push(radius * cos, y, radius * sin);
      uv.push(cos, sin);
    }
  }
  for (let r = 0; r < RINGS; r++) {
    for (let s = 0; s < SIDES; s++) {
      const a = r * (SIDES + 1) + s;
      const b = a + SIDES + 1;
      index.push(a, b, a + 1, b, b + 1, a + 1);
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(position, 3));
  geometry.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
  geometry.setIndex(index);
  return geometry;
}

/**
 * `(MAX_SNAPS + 1) * MAX_FINS` copies of one sliver, with (copy, fin, dice) for each in `fx0`.
 * Made once and never rewritten: only `instanceCount` moves, and since the copies come live body
 * first, `(snaps + 1) * MAX_FINS` shows `snaps` frozen copies.
 */
export function createAfterimageGeometry(): THREE.InstancedBufferGeometry {
  const source = createSliverGeometry();
  const geometry = new THREE.InstancedBufferGeometry();
  geometry.setIndex(source.getIndex());
  geometry.setAttribute("position", source.getAttribute("position"));
  geometry.setAttribute("uv", source.getAttribute("uv"));

  const total = (MAX_SNAPS + 1) * MAX_FINS;
  const which = new Float32Array(total * 4);
  for (let k = 0; k <= MAX_SNAPS; k++) {
    for (let f = 0; f < MAX_FINS; f++) {
      const i = k * MAX_FINS + f;
      which[i * 4] = k;
      which[i * 4 + 1] = f;
      // Fixed dice: they outlive every cast.
      which[i * 4 + 2] = (i * 0.6180339887) % 1;
    }
  }
  geometry.setAttribute("fx0", new THREE.InstancedBufferAttribute(which, 4));
  geometry.instanceCount = MAX_FINS;
  return geometry;
}

/** The body's shape (the reference's `createAfterimageMaterial`): added light, both faces, no
 * depth written, so copies seen through each other add up. For `ability.shape(...)`. */
export function afterimageShape(geometry: THREE.BufferGeometry): ShapeOptions {
  return {
    name: "Afterimage",
    source: afterimageWesl,
    geometry,
    blend: "add",
    readsDepth: true,
    doubleSided: true,
    uniforms: {
      uAge: 0, uSnapGap: 0.12, uSpeed: 18, uLength: 18, uFlightCurve: 1,
      uOrigin: new THREE.Vector3(), uDir: new THREE.Vector3(0, 0, 1), uSide: new THREE.Vector3(1, 0, 0),
      uLiftNear: 1.2, uLift: 1.0, uArc: 0.35, uSway: 0.2, uSwayWaves: 1.2, uSeed: 0,
      uFins: 3, uSplay: 0.4, uFinGap: 0.08, uRoll: 0, uRollSpeed: 1.4, uHoldSpin: 0.15,
      uLenNear: 0.5, uLen: 1.9, uRadNear: 0.1, uRad: 0.16, uFlatten: 0.45, uOpenCurve: 0.8,
      uHoldLife: 2.4, uHoldShrink: 0.05, uHoldSink: 0.05,
      uColorLive: new THREE.Color("#f6e3b4"), uColorHeld: new THREE.Color("#8d8570"), uColorRim: new THREE.Color("#ffeec8"), uColorCore: new THREE.Color("#ffffff"),
      uRim: 1.1, uRimPower: 2.4, uCore: 0.9, uBandScale: 3.0, uBandSpeed: 0.6, uBandGlow: 0.35,
      uErode: 0.85, uErodeScale: 2.6, uEdge: 0.16, uEdgeGlow: 1.6, uHoldDim: 0.55,
      uGlow: 1.5, uGlobalGlow: 1, uOpacity: 1, uFade: 1, uSoftFade: 0.5,
    },
  };
}

/** A cast's own part of the shader's numbers: its frame, how far it reaches, its clock, its one
 * dice roll and its fade. */
export interface AfterimageState {
  origin: THREE.Vector3;
  dir: THREE.Vector3;
  side: THREE.Vector3;
  length: number;
  age: number;
  seed: number;
  fade: number;
}

/** Writes the spell's settings and this frame's cast into the shader (the reference material's `sync`). */
export function syncAfterimage(shape: Shape, state: AfterimageState): void {
  const c = settings.afterimage;
  const g = settings.global;
  const u = shape.u;

  u.uAge.value = state.age;
  u.uSeed.value = state.seed;
  u.uFade.value = state.fade;
  u.uOrigin.value.copy(state.origin);
  u.uDir.value.copy(state.dir);
  u.uSide.value.copy(state.side);
  u.uLength.value = state.length;

  u.uSnapGap.value = c.snapGap;
  u.uSpeed.value = c.speed * g.speed;
  u.uFlightCurve.value = c.flightCurve;

  u.uLiftNear.value = c.liftNear;
  u.uLift.value = c.lift;
  u.uArc.value = c.arc;
  u.uSway.value = c.sway;
  u.uSwayWaves.value = c.swayWaves;

  u.uFins.value = c.fins;
  u.uSplay.value = c.splay;
  u.uFinGap.value = c.finGap;
  u.uRoll.value = c.roll;
  u.uRollSpeed.value = c.rollSpeed;
  u.uHoldSpin.value = c.holdSpin;

  u.uLenNear.value = c.lengthNear;
  u.uLen.value = c.bladeLength;
  u.uRadNear.value = c.radiusNear;
  u.uRad.value = c.bladeRadius;
  u.uFlatten.value = c.flatten;
  u.uOpenCurve.value = c.openCurve;

  u.uHoldLife.value = c.holdLife;
  u.uHoldShrink.value = c.holdShrink;
  u.uHoldSink.value = c.holdSink;

  u.uColorLive.value.copy(getColor(c.colorLive));
  u.uColorHeld.value.copy(getColor(c.colorHeld));
  u.uColorRim.value.copy(getColor(c.colorRim));
  u.uColorCore.value.copy(getColor(c.colorCore));
  u.uRim.value = c.rim;
  u.uRimPower.value = c.rimPower;
  u.uCore.value = c.core;
  u.uBandScale.value = c.bandScale;
  u.uBandSpeed.value = c.bandSpeed;
  u.uBandGlow.value = c.bandGlow;
  u.uErode.value = c.erode;
  u.uErodeScale.value = c.erodeScale;
  u.uEdge.value = c.erodeEdge;
  u.uEdgeGlow.value = c.edgeGlow;
  u.uHoldDim.value = c.holdDim;
  u.uGlow.value = c.glow * g.glow;
  u.uGlobalGlow.value = g.glow;
  u.uOpacity.value = c.opacity * g.opacity;
  u.uSoftFade.value = c.softFade;
}
