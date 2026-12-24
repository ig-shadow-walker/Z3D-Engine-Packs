// Soap film (the reference's ThinFilmMaterial.js): a cage of bubbles placed in the vertex shader
// from four dice each, coloured by thin-film interference worked out in the shader.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import thinFilmWesl from "./thin_film.wesl?raw";

/** What a cast hands the film: a point, a clock and two 0..1 beats. */
export interface FilmState {
  centre: THREE.Vector3;
  age: number;
  seed: number;
  fade: number;
  collapse: number;
}

/** One unit sphere, instanced `capacity` times, with each bubble's dice: `fx0` = (direction on
 * the cage, seed), `fx1` = (size fraction, pop roll, 0, 0). */
export function createBubbleGeometry(capacity = 64, segments = 26, rings = 18): THREE.InstancedBufferGeometry {
  const source = new THREE.SphereGeometry(1, segments, rings);
  const geometry = new THREE.InstancedBufferGeometry();
  geometry.setIndex(new THREE.BufferAttribute(Uint16Array.from(source.getIndex()!.array), 1));
  geometry.setAttribute("position", new THREE.BufferAttribute(Float32Array.from(source.getAttribute("position").array), 3));
  source.dispose();
  geometry.setAttribute("fx0", new THREE.InstancedBufferAttribute(new Float32Array(capacity * 4), 4));
  geometry.setAttribute("fx1", new THREE.InstancedBufferAttribute(new Float32Array(capacity * 4), 4));
  geometry.instanceCount = 0;
  // Placed in the vertex shader: the mesh's own bounds mean nothing.
  geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
  return geometry;
}

/** The cage's shape (the reference's `createThinFilmMaterial`): added, double sided, soft against
 * the scene. */
export function thinFilmShape(geometry: THREE.BufferGeometry): ShapeOptions {
  const color = (hex: string) => new THREE.Color(hex);
  return {
    name: "bubblecage.film",
    source: thinFilmWesl,
    geometry,
    blend: "add",
    readsDepth: true,
    doubleSided: true,
    uniforms: {
      uAge: 0, uCentre: new THREE.Vector3(), uSeed: 0, uFade: 1,
      uCageRadius: 3.2, uCageSquash: 0.72, uBreathe: 0.05, uBreatheSpeed: 0.35, uJostle: 0.16, uJostleSpeed: 0.4,
      uBubbleRadius: 0.9, uStagger: 0.5, uInflate: 0.35, uOvershoot: 0.22, uSwell: 0.1,
      uPopAt: 2.1, uPopSpread: 1.7, uBurstTime: 0.16, uRuptureJitter: 0.7,
      uThickness: 420, uIor: 1.34, uDrain: 0.55, uDrainSeed: 0.3, uMarble: 0.3, uMarbleScale: 2.1, uFlow: 0.25, uThinRate: 0.72,
      uReflect: 0.06, uFresnel: 3.4, uFilmGain: 9, uFilmSat: 1, uRim: 0.35, uRimPower: 3, uSheen: 1.4, uSheenSharp: 90, uBurstFlash: 1.6, uBurstWidth: 0.12,
      uOpacity: 1, uGlow: 1.5, uSoftFade: 0.35, uGlobalGlow: 1,
      uColorBody: color("#bfe8ff"), uColorBlack: color("#0a1420"), uColorSheen: color("#ffffff"), uColorRim: color("#4fd8d0"),
    },
  };
}

/** Writes the live settings and the cast's beats into the film. */
export function syncThinFilm(shape: Shape, state: FilmState): void {
  const c = settings.bubblecage;
  const g = settings.global;
  const u = shape.u;

  u.uCentre.value.copy(state.centre);
  u.uAge.value = state.age;
  u.uSeed.value = state.seed;
  u.uFade.value = state.fade;

  u.uCageRadius.value = c.zoneRadius * c.cageRadius;
  u.uCageSquash.value = c.cageSquash;
  u.uBreathe.value = c.cageBreathe;
  u.uBreatheSpeed.value = c.cageBreatheSpeed * g.noiseSpeed;
  u.uJostle.value = c.cageJostle * g.randomness;
  u.uJostleSpeed.value = c.cageJostleSpeed * g.noiseSpeed;

  u.uBubbleRadius.value = c.zoneRadius * c.bubbleRadius;
  u.uStagger.value = c.bubbleStagger;
  u.uInflate.value = c.bubbleInflate;
  u.uOvershoot.value = c.bubbleOvershoot;
  u.uSwell.value = c.bubbleSwell;

  // The fade pulls every remaining bubble's deadline towards now.
  u.uPopAt.value = Math.max(0.05, c.popTime * (1 - c.popCollapse * state.collapse));
  u.uPopSpread.value = c.popSpread * (1 - state.collapse);
  u.uBurstTime.value = c.popBurstTime;
  u.uRuptureJitter.value = c.popJitter;

  u.uThickness.value = c.filmThickness;
  u.uIor.value = c.filmIor;
  u.uDrain.value = c.filmDrain;
  u.uDrainSeed.value = c.filmDrainSeed;
  u.uMarble.value = c.filmMarble * g.noiseStrength;
  u.uMarbleScale.value = c.filmMarbleScale * g.noiseFrequency;
  u.uFlow.value = c.filmFlow * g.noiseSpeed;
  u.uThinRate.value = c.filmThinRate;

  u.uReflect.value = c.filmReflect;
  u.uFresnel.value = c.filmFresnel * g.fresnel;
  u.uFilmGain.value = c.filmGain * g.shaderIntensity;
  u.uFilmSat.value = c.filmSaturation;
  u.uRim.value = c.filmRim;
  u.uRimPower.value = c.filmRimPower;
  u.uSheen.value = c.filmSheen;
  u.uSheenSharp.value = c.filmSheenSharp;
  u.uBurstFlash.value = c.popFlash;
  u.uBurstWidth.value = c.popRimWidth;

  u.uOpacity.value = c.filmOpacity * g.opacity;
  u.uGlow.value = c.filmGlow * g.glow;
  u.uSoftFade.value = c.filmSoftFade;
  u.uGlobalGlow.value = g.glow;

  u.uColorBody.value.copy(getColor(c.colorFilmBody));
  u.uColorBlack.value.copy(getColor(c.colorFilmBlack));
  u.uColorSheen.value.copy(getColor(c.colorFilmSheen));
  u.uColorRim.value.copy(getColor(c.colorFilmRim));
}
