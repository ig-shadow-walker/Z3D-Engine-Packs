// Singularity's two own draws (the reference's SingularityMaterial.js): the infall, a ribbon per
// stream on a closed-form in-spiral (`singularity.wesl`), and the event horizon, a camera-facing
// disc darker than what it covers (`singularity_horizon.wesl`).

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import infallWesl from "./singularity.wesl?raw";
import horizonWesl from "./singularity_horizon.wesl?raw";

/** The cast's beats and place, handed to both draws. */
export interface WellState {
  /** The well, in cast space. */
  centre: THREE.Vector3;
  age: number;
  seed: number;
  /** How much of the well exists, how far through the pull, the outward throw, the master fade. */
  open: number;
  pull: number;
  blow: number;
  fade: number;
  /** Streams drawn. */
  count: number;
}

/** The infall (the reference's `createInfallMaterial`), on `createBoltRibbonGeometry`. */
export function infallShape(geometry: THREE.BufferGeometry): ShapeOptions {
  return {
    name: "Singularity:infall",
    source: infallWesl,
    geometry,
    blend: "add",
    readsDepth: true,
    uniforms: {
      uAge: 0, uCentre: new THREE.Vector3(), uSeed: 0, uCount: 1,
      uFallTime: 2.4, uRadiusInner: 1.8, uRadiusOuter: 4.8, uHorizon: 0.6, uOrbitRate: 1.05, uInclination: 0.42, uFlatten: 0.55, uEject: 0, uTrailTime: 0.55, uWobble: 0.1, uWobbleTurns: 3,
      uWidth: 0.07, uWidthTail: 0.15, uWidthCurve: 1.5, uWidthNear: 1.8, uEnter: 0.12, uExit: 0.06, uOpen: 0, uFade: 1,
      uCoreSharp: 2.6, uHeat: 0.72, uGlow: 2.2, uGlobalGlow: 1, uOpacity: 1, uSoftFade: 0.4,
      uColorTail: new THREE.Color("#3a1f7a"), uColorHead: new THREE.Color("#b58cff"), uColorCore: new THREE.Color("#ffffff"), uColorHalo: new THREE.Color("#160a2e"),
    },
  };
}

/** The horizon (the reference's `createHorizonMaterial`): one quad, placed by the shader. */
export function horizonShape(): ShapeOptions {
  const geometry = new THREE.PlaneGeometry(1, 1, 1, 1);
  geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
  return {
    name: "Singularity:horizon",
    source: horizonWesl,
    geometry,
    blend: "blend",
    readsDepth: true,
    uniforms: {
      uCentre: new THREE.Vector3(), uSize: 1,
      uRadius: 0.62, uEdge: 0.05, uRing: 1.16, uRingWidth: 0.05, uRingGlow: 3.4, uDoppler: 0.55, uHalo: 0.42, uHaloGlow: 1.4, uRim: 0.5, uShimmer: 0.12, uShimmerRate: 0.7,
      uOpacity: 1, uFade: 1, uSoftFade: 0.3, uGlobalGlow: 1,
      uColorVoid: new THREE.Color("#0a0612"), uColorRim: new THREE.Color("#6a3fd0"), uColorRing: new THREE.Color("#ffffff"), uColorHalo: new THREE.Color("#8a5cf0"),
    },
  };
}

/** The settings and the cast's beats into the infall. The disc is narrower while the well forms
 * and while the pull hauls it in. */
export function syncInfall(shape: Shape, state: WellState): void {
  const c = settings.singularity;
  const g = settings.global;
  const u = shape.u;

  u.uCentre.value.copy(state.centre);
  u.uAge.value = state.age;
  u.uSeed.value = state.seed;
  u.uCount.value = state.count;
  u.uOpen.value = state.open;
  u.uFade.value = state.fade;

  const wide = c.discOuter * c.zoneRadius;
  const tight = c.discInner * c.zoneRadius;
  const draw = 1 - c.discDraw * state.pull;
  u.uRadiusOuter.value = wide * (c.discSeed + (1 - c.discSeed) * state.open) * draw;
  u.uRadiusInner.value = tight * (c.discSeed + (1 - c.discSeed) * state.open) * draw;
  u.uHorizon.value = c.horizonRadius * c.discSwallow;

  u.uFallTime.value = Math.max(0.05, c.fallTime * (1 - c.fallSpeedUp * state.pull));
  u.uOrbitRate.value = c.orbitRate * (1 + c.orbitPull * state.pull);
  u.uInclination.value = c.inclination;
  u.uFlatten.value = c.flatten;
  u.uEject.value = c.ejectDistance * state.blow * g.explosionIntensity;
  u.uTrailTime.value = c.trailTime;
  u.uWobble.value = c.streamWobble * g.randomness * g.noiseStrength;
  u.uWobbleTurns.value = c.streamWobbleTurns * g.noiseFrequency;

  u.uWidth.value = c.streamWidth;
  u.uWidthTail.value = c.streamWidthTail;
  u.uWidthCurve.value = c.streamWidthCurve;
  u.uWidthNear.value = c.streamWidthNear;
  u.uEnter.value = c.streamEnter;
  u.uExit.value = c.streamExit;

  u.uCoreSharp.value = c.streamCoreSharp;
  u.uHeat.value = c.streamHeat;
  u.uGlow.value = c.streamGlow * g.glow;
  u.uGlobalGlow.value = g.glow;
  u.uOpacity.value = c.streamOpacity * g.opacity;
  u.uSoftFade.value = c.streamSoftFade;
  u.uColorTail.value.copy(getColor(c.colorStreamTail));
  u.uColorHead.value.copy(getColor(c.colorStreamHead));
  u.uColorCore.value.copy(getColor(c.colorStreamCore));
  u.uColorHalo.value.copy(getColor(c.colorStreamHalo));
}

/** The settings and the cast's beats into the horizon. It opens out of nothing and is torn open
 * by the collapse before it goes. */
export function syncHorizon(shape: Shape, state: WellState): void {
  const c = settings.singularity;
  const g = settings.global;
  const u = shape.u;

  u.uCentre.value.copy(state.centre);

  const radius = c.horizonRadius * (c.horizonSeed + (1 - c.horizonSeed) * state.open) * (1 + c.horizonBurst * state.blow);
  u.uRadius.value = radius;
  u.uEdge.value = c.horizonEdge;
  u.uRing.value = c.horizonRing;
  u.uRingWidth.value = c.horizonRingWidth;
  u.uRingGlow.value = c.horizonRingGlow * g.glow;
  u.uDoppler.value = c.horizonDoppler;
  u.uHalo.value = c.horizonHalo;
  u.uHaloGlow.value = c.horizonHaloGlow * g.glow;
  u.uRim.value = c.horizonRim;
  u.uShimmer.value = c.horizonShimmer * g.noiseStrength;
  u.uShimmerRate.value = c.horizonShimmerRate * g.noiseSpeed;
  u.uOpacity.value = c.horizonOpacity * g.opacity;
  u.uFade.value = state.fade;
  u.uSoftFade.value = c.horizonSoftFade;
  u.uGlobalGlow.value = g.glow;

  // The quad covers the ring and the halo's whole tail.
  u.uSize.value = radius * c.horizonRing + c.horizonHalo * 4 + c.horizonRingWidth * 3;

  u.uColorVoid.value.copy(getColor(c.colorVoid));
  u.uColorRim.value.copy(getColor(c.colorRim));
  u.uColorRing.value.copy(getColor(c.colorRing));
  u.uColorHalo.value.copy(getColor(c.colorHorizonHalo));
}
