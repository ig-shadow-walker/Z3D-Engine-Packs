// Beads of blood on inclined orbits (the reference's BeadOrbitMaterial.js): solid spheres flown
// entirely in the shader from a dice roll and an index each.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { rand } from "../random";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import beadOrbitWesl from "./bead_orbit.wesl?raw";

/** The most beads; `beadCount` clamps here. */
export const MAX_BEADS = 96;

/** What the spell hands the beads each frame: a world point, the cast's age and seed, the live
 * count, and four beats. */
export interface BeadState {
  centre: THREE.Vector3;
  age: number;
  seed: number;
  count: number;
  climb: number;
  seal: number;
  reveal: number;
  fade: number;
}

/** One unit icosphere instanced `capacity` times, with each bead's dice and index in `fx0`. */
export function createBeadGeometry(capacity: number, detail = 1): THREE.InstancedBufferGeometry {
  const source = new THREE.IcosahedronGeometry(1, detail);
  const geometry = new THREE.InstancedBufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute((source.getAttribute("position").array as Float32Array).slice(), 3));
  if (source.index) geometry.setIndex(new THREE.BufferAttribute(source.index.array.slice(), 1));
  source.dispose();

  const dice = new Float32Array(capacity * 4);
  for (let i = 0; i < capacity; i++) {
    dice[i * 4] = rand();
    dice[i * 4 + 1] = i;
  }
  geometry.setAttribute("fx0", new THREE.InstancedBufferAttribute(dice, 4));
  geometry.instanceCount = capacity;
  // Placed entirely by the vertex shader.
  geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
  return geometry;
}

/** The beads' shape: solid bodies that write depth, so they pass in front of and behind the mist
 * and each other. */
export function beadOrbitShape(geometry: THREE.BufferGeometry): ShapeOptions {
  const v = () => new THREE.Color();
  return {
    name: "SanguinePact:beads",
    source: beadOrbitWesl,
    geometry,
    blend: "blend",
    depthWrite: true,
    doubleSided: false,
    uniforms: {
      uAge: 0, uCentre: new THREE.Vector3(), uSeed: 0,
      uCount: 48, uRadius: 3, uRadiusJitter: 0.2, uEccentric: 0.45, uTilt: 0.9, uTiltSpread: 0.6, uNodeJitter: 0.15, uSpin: 0.24, uSpinJitter: 0.3,
      uClimbBase: 0.1, uClimbTop: 3.4, uClimb: 0, uWobble: 0.1, uWobbleRate: 1.6,
      uSeal: 0, uRimRadius: 3.6, uRimHeight: 0.5, uMerge: 1, uMergeStretch: 2.4,
      uBeadSize: 0.12, uSizeJitter: 0.35, uReveal: 1, uRevealSpread: 0.35,
      uAmbient: 0.14, uWrap: 0.6, uSpecular: 1.6, uGloss: 42, uFresnel: 1.1, uGlow: 1, uOpacity: 1, uFade: 1, uTintAlong: 0.5, uTintJitter: 0.25,
      uColorBody: v(), uColorDeep: v(), uColorRim: v(), uColorSheen: v(), uGlobalGlow: 1,
    },
  };
}

/** Every dimension from the live settings, and the cast's state. */
export function syncBeadOrbit(shape: Shape, state: BeadState): void {
  const c = settings.sanguinepact;
  const g = settings.global;
  const u = shape.u;

  u.uAge.value = state.age;
  u.uCentre.value.copy(state.centre);
  u.uSeed.value = state.seed;
  u.uCount.value = state.count;
  u.uClimb.value = state.climb;
  u.uSeal.value = state.seal;
  u.uReveal.value = state.reveal;
  u.uFade.value = state.fade;

  // The footprint the aim promised drives the orbit and the rim.
  const zone = Math.max(0.05, c.zoneRadius);
  u.uRadius.value = zone * c.orbitScale;
  u.uRadiusJitter.value = c.orbitRadiusJitter * g.randomness;
  u.uEccentric.value = c.orbitEccentric;
  u.uTilt.value = c.orbitTilt;
  u.uTiltSpread.value = c.orbitTiltSpread * g.randomness;
  u.uNodeJitter.value = c.orbitNodeJitter * g.randomness;
  u.uSpin.value = c.orbitSpin;
  u.uSpinJitter.value = c.orbitSpinJitter * g.randomness;

  u.uClimbBase.value = c.beadClimbBase;
  u.uClimbTop.value = c.beadClimbTop;
  u.uWobble.value = c.beadWobble;
  u.uWobbleRate.value = c.beadWobbleRate;

  u.uRimRadius.value = zone * c.rimScale;
  u.uRimHeight.value = c.rimHeight;
  u.uMerge.value = c.rimMerge;
  u.uMergeStretch.value = c.rimMergeStretch;

  u.uBeadSize.value = c.beadSize;
  u.uSizeJitter.value = c.beadSizeJitter * g.randomness;
  u.uRevealSpread.value = c.beadRevealSpread;

  u.uAmbient.value = c.beadAmbient;
  u.uWrap.value = c.beadWrap;
  u.uSpecular.value = c.beadSpecular;
  u.uGloss.value = c.beadGloss;
  u.uFresnel.value = c.beadFresnel * g.fresnel;
  u.uGlow.value = c.beadGlow * g.glow;
  u.uOpacity.value = c.beadOpacity * g.opacity;
  u.uTintAlong.value = c.beadTintAlong;
  u.uTintJitter.value = c.beadTintJitter;

  u.uColorBody.value.copy(getColor(c.colorBeadBody));
  u.uColorDeep.value.copy(getColor(c.colorBeadDeep));
  u.uColorRim.value.copy(getColor(c.colorBeadRim));
  u.uColorSheen.value.copy(getColor(c.colorBeadSheen));
  u.uGlobalGlow.value = g.glow;
}
