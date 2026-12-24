// The beam (the reference's BeamMaterial.js): a sustained column of light whose whole shape the
// vertex shader makes, drawn in six passes over four meshes: the tube three times (halo, shell,
// core), the coils' ribbons, the shock discs and the charge held in the hands.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import beamWesl from "./beam.wesl?raw";

/** The passes a beam is drawn in. */
export const BeamPass = Object.freeze({
  CORE: 0, // the white-hot rod
  SHELL: 1, // the sheath around it
  HALO: 2, // the wide outer bloom
  COIL: 3, // ribbons spiralling around the column
  RING: 4, // shock discs racing downrange
  ORB: 5, // the charge in the caster's hands
});

const NAMES = ["Beam core", "Beam shell", "Beam halo", "Beam coils", "Beam discs", "Beam charge"];

/** A cast's own state. */
export interface BeamState {
  /** The hands, and where the column lands, in the cast's space. */
  origin: THREE.Vector3;
  target: THREE.Vector3;
  side: THREE.Vector3;
  /** How far the leading edge has got, 0 to 1. */
  progress: number;
  fade: number;
  widthFade: number;
  /** The wind-up, 0 to 1. */
  charge: number;
  seed: number;
  coils: number;
  rings: number;
  /** The charge's size, in metres (it sits at `origin`). */
  orbSize: number;
}

/** The charge's mesh: a unit sphere (the reference's icosahedron of detail 4). */
export function createBeamOrbGeometry(): THREE.BufferGeometry {
  const geometry = new THREE.IcosahedronGeometry(1, 4);
  geometry.setAttribute("fx0", new THREE.BufferAttribute(new Float32Array(geometry.attributes.position.count * 4), 4));
  return geometry;
}

/** One pass of a beam over `geometry` (the reference's `createBeamMaterial`). */
export function beamShape(geometry: THREE.BufferGeometry, pass: number = BeamPass.CORE): ShapeOptions {
  return {
    name: NAMES[pass],
    source: beamWesl,
    geometry,
    blend: "add",
    readsDepth: true,
    doubleSided: true,
    replace: [["const BEAM_PASS: i32 = 0;", `const BEAM_PASS: i32 = ${pass};`]],
    uniforms: {
      uOrigin: new THREE.Vector3(), uTarget: new THREE.Vector3(0, 0, 1), uSide: new THREE.Vector3(1, 0, 0),
      uSeed: 0, uProgress: 0, uFade: 1, uWidthFade: 1, uCharge: 0,
      uRadius: 0.62, uRadiusNear: 0.22, uRadiusCurve: 0.7, uRadiusScale: 1, uFlare: 0.9, uFlareWidth: 0.22,
      uThrob: 0.06, uThrobScale: 2.4, uThrobSpeed: 1.6, uWander: 0.06, uWanderScale: 0.9, uWanderSpeed: 0.7,
      uRipple: 0.12, uRippleBands: 1.6, uRippleScale: 3.2, uRippleSpeed: 2.4,
      uStreak: 0.9, uStreakSharp: 0.45, uStreakScale: 5.5, uStreakBands: 2.6, uStreakGlow: 1.1, uFlowSpeed: 7,
      uCoreSharp: 1.4, uCoreFill: 0.85, uEdgePower: 2.2, uShellRim: 0.9, uShellFill: 0.18, uHaloRim: 3.4, uPassOpacity: 1,
      uMouthGlow: 1.5, uMouthLength: 0.1, uTipGlow: 1.6, uTipLength: 0.06,
      uCoils: 4, uCoilTurns: 2.2, uCoilSpeed: 0.9, uCoilRadius: 1.35, uCoilFlare: 0.8, uCoilWidth: 0.1, uCoilWidthTip: 1.8, uCoilSharp: 2.2, uCoilPulse: 0.6, uCoilPulseFreq: 3, uCoilPulseSpeed: 1.6,
      uRingCount: 6, uRingSpeed: 1.3, uRingInner: 1.15, uRingOuter: 2.1, uRingSwell: 0.5, uRingFade: 0.15, uRingSharp: 1.6,
      uOrbTurbulence: 0.22, uOrbScale: 2.2, uOrbFlow: 0.8, uOrbBands: 5, uOrbRim: 1.8, uOrbCentre: new THREE.Vector3(), uOrbSize: 1,
      uOpacity: 1, uGlow: 2.2, uSoftFade: 0.6,
      uColorCore: new THREE.Color(1, 1, 1), uColorInner: new THREE.Color(0.82, 0.96, 1), uColorOuter: new THREE.Color(0.29, 0.78, 1), uColorHalo: new THREE.Color(0.05, 0.2, 0.85),
      uColorCoil: new THREE.Color(1, 0.86, 0.5), uColorCoilEdge: new THREE.Color(1, 0.45, 0.12), uColorRing: new THREE.Color(0.6, 0.94, 1),
      uGlobalGlow: 1,
    },
  };
}

/** Writes the spell's settings and the cast's state into one pass (the reference's `sync`). */
export function syncBeam(shape: Shape, pass: number, state: BeamState): void {
  const c = settings.beam;
  const g = settings.global;
  const u = shape.u;

  u.uOrigin.value.copy(state.origin);
  u.uTarget.value.copy(state.target);
  u.uSide.value.copy(state.side);
  u.uSeed.value = state.seed;
  u.uProgress.value = state.progress;
  u.uFade.value = state.fade;
  u.uWidthFade.value = state.widthFade;
  u.uCharge.value = state.charge;

  u.uRadius.value = c.radius;
  u.uRadiusNear.value = c.radiusNear;
  u.uRadiusCurve.value = c.radiusCurve;
  u.uFlare.value = c.flare;
  u.uFlareWidth.value = c.flareWidth;
  u.uThrob.value = c.throb;
  u.uThrobScale.value = c.throbScale;
  u.uThrobSpeed.value = c.throbSpeed * g.animationSpeed;

  u.uWander.value = c.wander * g.randomness * g.noiseStrength;
  u.uWanderScale.value = c.wanderScale * g.noiseFrequency;
  u.uWanderSpeed.value = c.wanderSpeed * g.noiseSpeed;

  u.uRipple.value = c.ripple * g.noiseStrength;
  u.uRippleBands.value = c.rippleBands;
  u.uRippleScale.value = c.rippleScale * g.noiseFrequency;
  u.uRippleSpeed.value = c.rippleSpeed * g.noiseSpeed;

  u.uStreak.value = c.streak;
  u.uStreakSharp.value = c.streakSharp;
  u.uStreakScale.value = c.streakScale * g.noiseFrequency;
  u.uStreakBands.value = c.streakBands;
  u.uStreakGlow.value = c.streakGlow;
  u.uFlowSpeed.value = c.flowSpeed * g.noiseSpeed;

  u.uCoreSharp.value = c.coreSharp;
  u.uCoreFill.value = c.coreFill;
  u.uEdgePower.value = c.edgePower;
  u.uShellRim.value = c.shellRim;
  u.uShellFill.value = c.shellFill;
  u.uHaloRim.value = c.haloRim;

  u.uMouthGlow.value = c.mouthGlow;
  u.uMouthLength.value = c.mouthLength;
  u.uTipGlow.value = c.tipGlow;
  u.uTipLength.value = c.tipLength;

  u.uCoils.value = state.coils;
  u.uCoilTurns.value = c.coilTurns;
  u.uCoilSpeed.value = c.coilSpeed;
  u.uCoilRadius.value = c.coilRadius;
  u.uCoilFlare.value = c.coilFlare;
  u.uCoilWidth.value = c.coilWidth;
  u.uCoilWidthTip.value = c.coilWidthTip;
  u.uCoilSharp.value = c.coilSharp;
  u.uCoilPulse.value = c.coilPulse;
  u.uCoilPulseFreq.value = c.coilPulseFreq;
  u.uCoilPulseSpeed.value = c.coilPulseSpeed;

  u.uRingCount.value = state.rings;
  u.uRingSpeed.value = c.ringSpeed;
  u.uRingInner.value = c.ringInner;
  u.uRingOuter.value = c.ringOuter;
  u.uRingSwell.value = c.ringSwell;
  u.uRingFade.value = c.ringFade;
  u.uRingSharp.value = c.ringSharp;

  u.uOrbTurbulence.value = c.orbTurbulence * g.turbulence;
  u.uOrbScale.value = c.orbScale;
  u.uOrbFlow.value = c.orbFlow * g.noiseSpeed;
  u.uOrbBands.value = c.orbBands;
  u.uOrbRim.value = c.orbRim;
  u.uOrbCentre.value.copy(state.origin);
  u.uOrbSize.value = state.orbSize;

  // Each pass is the same column at a different width and brightness.
  switch (pass) {
    case BeamPass.CORE:
      u.uRadiusScale.value = c.coreWidth;
      u.uPassOpacity.value = 1;
      u.uGlow.value = c.glow;
      break;
    case BeamPass.SHELL:
      u.uRadiusScale.value = c.shellWidth;
      u.uPassOpacity.value = c.shellOpacity;
      u.uGlow.value = c.glow;
      break;
    case BeamPass.HALO:
      u.uRadiusScale.value = c.haloWidth;
      u.uPassOpacity.value = c.haloOpacity;
      u.uGlow.value = c.glow * 0.8;
      break;
    case BeamPass.COIL:
      u.uRadiusScale.value = 1;
      u.uPassOpacity.value = c.coilOpacity;
      u.uGlow.value = c.coilGlow;
      break;
    case BeamPass.RING:
      u.uRadiusScale.value = 1;
      u.uPassOpacity.value = c.ringOpacity;
      u.uGlow.value = c.ringGlow;
      break;
    default:
      u.uRadiusScale.value = 1;
      u.uPassOpacity.value = c.orbOpacity;
      u.uGlow.value = c.orbGlow;
      break;
  }

  u.uOpacity.value = c.opacity * g.opacity;
  u.uSoftFade.value = c.softFade;
  u.uGlobalGlow.value = g.glow;

  u.uColorCore.value.copy(getColor(c.colorCore));
  u.uColorInner.value.copy(getColor(c.colorInner));
  u.uColorOuter.value.copy(getColor(c.colorOuter));
  u.uColorHalo.value.copy(getColor(c.colorHalo));
  u.uColorCoil.value.copy(getColor(c.colorCoil));
  u.uColorCoilEdge.value.copy(getColor(c.colorCoilEdge));
  u.uColorRing.value.copy(getColor(c.colorRing));
}
