// The mycelium seep (the reference's materials/MyceliumSeepMaterial.js): light arriving from
// under the floor, let out only through the stone's seams and pores. One additive floor quad.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import { disruptUniforms, hookFieldsWesl } from "../vfx/hook_fields";
import { acquireGroundQuad } from "../vfx/quads";
import type { Shape, ShapeOptions } from "../wesl";
import seepWesl from "./mycelium_seep.wesl?raw";

/** The beats a cast owns; everything with a unit comes off the settings. */
export interface SeepState {
  length: number;
  grow: number;
  retreat: number;
  fade: number;
  seed: number;
}

/** The seep quad's shape (the reference's `createMyceliumSeepMaterial` on the ground quad). */
export function myceliumSeepShape(): ShapeOptions {
  return {
    name: "MyceliumSeep",
    source: seepWesl,
    includes: [hookFieldsWesl],
    geometry: acquireGroundQuad(),
    blend: "add",
    readsDepth: true,
    depthTest: true,
    depthWrite: false,
    uniforms: {
      uCentre: new THREE.Vector3(),
      uYaw: 0,
      uQuadSize: new THREE.Vector2(12, 20),
      uLength: 16,
      uHalfWidth: 2.4,
      uTaper: 0.25,
      uBack: 0.8,
      uEdge: 0.5,
      uRagged: 0.7,
      uRaggedScale: 0.5,
      uWarp: 0.8,
      uGrow: 0,
      uRetreat: 0,
      uSeed: 0,

      uCell: 0.42,
      uStretch: 2.2,
      uJitter: 0.9,
      uCore: 0.012,
      uSpread: 0.55,
      uDepthMin: 0.02,
      uDepthMax: 0.22,
      uDepthPitch: 0.35,
      uAbsorb: 4.5,
      uParallax: 1,
      uBranch: 0.5,
      uBranchScale: 2.7,

      uPulseSpacing: 3.2,
      uPulseSpeed: 2.4,
      uPulseSharp: 7,
      uPulseGain: 0.8,

      uStoneStep: 0.35,
      uSeamLevel: 0.05,
      uSeamWidth: 0.07,
      uSeamWeight: 1,
      uSeamRelief: 0.55,
      uSeamGlow: 0.35,
      uPorePitch: 9,
      uPoreCut: 0.68,
      uPoreWeight: 0.45,
      uPolishSeal: 0.85,
      uBleed: 0.06,

      uFade: 1,
      uOpacity: 1,
      uEmissive: 1,
      uDepthFade: 0.5,
      uColorDeep: new THREE.Color(0.09, 0.28, 0.3),
      uColorShallow: new THREE.Color(0.45, 0.95, 0.72),
      uColorPulse: new THREE.Color(0.75, 1, 0.68),
      uColorSeam: new THREE.Color(0.16, 0.42, 0.38),
      uGlobalGlow: 1,

      // The scene hooks' disruption field by identity, so a Spellbreak in the lane reaches it.
      ...disruptUniforms(),
    },
  };
}

/** Every number re-resolved from `settings.mycelium` (the reference's `userData.sync`). Returns
 * the quad's size in metres (x across, y downrange); placement is the caller's. */
export function seepSync(shape: Shape, state: SeepState): THREE.Vector2 {
  const c = settings.mycelium;
  const g = settings.global;
  const u = shape.u;

  const length = Math.max(0.4, state.length);

  u.uLength.value = length;
  u.uGrow.value = state.grow;
  u.uRetreat.value = state.retreat;
  u.uFade.value = state.fade;
  u.uSeed.value = state.seed;

  u.uHalfWidth.value = Math.max(0.05, c.laneHalfWidth);
  u.uTaper.value = c.laneTaper;
  u.uBack.value = Math.max(0, c.laneBack);
  u.uEdge.value = Math.max(0.01, c.laneEdge);
  u.uRagged.value = c.laneRagged * g.noiseStrength;
  u.uRaggedScale.value = Math.max(0.02, c.laneRaggedScale * g.noiseFrequency);
  u.uWarp.value = c.laneWarp * g.noiseStrength;

  u.uCell.value = Math.max(0.03, c.webCell);
  u.uStretch.value = Math.max(0.05, c.webStretch);
  u.uJitter.value = c.webJitter;
  u.uCore.value = Math.max(0.001, c.webCore);
  u.uSpread.value = Math.max(0, c.webSpread);
  u.uDepthMin.value = Math.max(0, c.webDepthMin);
  u.uDepthMax.value = Math.max(c.webDepthMin + 0.005, c.webDepthMax);
  u.uDepthPitch.value = Math.max(0.01, c.webDepthPitch * g.noiseFrequency);
  u.uAbsorb.value = Math.max(0, c.webAbsorb);
  u.uParallax.value = c.webParallax;
  u.uBranch.value = c.webBranch;
  u.uBranchScale.value = Math.max(1, c.webBranchScale);

  u.uPulseSpacing.value = Math.max(0.05, c.pulseSpacing);
  u.uPulseSpeed.value = c.pulseSpeed * g.noiseSpeed;
  u.uPulseSharp.value = Math.max(1, c.pulseSharp);
  u.uPulseGain.value = c.pulseGain * g.shaderIntensity;

  u.uStoneStep.value = Math.max(0.02, c.stoneStep);
  u.uSeamLevel.value = c.seamLevel;
  u.uSeamWidth.value = Math.max(0.002, c.seamWidth);
  u.uSeamWeight.value = c.seamWeight;
  u.uSeamRelief.value = c.seamRelief;
  u.uSeamGlow.value = c.seamGlow * g.glow;
  u.uPorePitch.value = Math.max(0.1, c.porePitch * g.noiseFrequency);
  u.uPoreCut.value = c.poreCut;
  u.uPoreWeight.value = c.poreWeight;
  u.uPolishSeal.value = c.polishSeal;
  u.uBleed.value = c.stoneBleed;

  u.uEmissive.value = c.seepEmissive * g.glow;
  u.uOpacity.value = c.seepOpacity * g.opacity;
  u.uDepthFade.value = Math.max(0.01, c.seepDepthFade);
  u.uColorDeep.value.copy(getColor(c.colorSeepDeep));
  u.uColorShallow.value.copy(getColor(c.colorSeepShallow));
  u.uColorPulse.value.copy(getColor(c.colorSeepPulse));
  u.uColorSeam.value.copy(getColor(c.colorSeepSeam));
  u.uGlobalGlow.value = g.glow;

  // The quad, re-derived every frame so a drag re-scales the canvas.
  const pad = Math.max(0.01, c.laneEdge) + Math.abs(c.laneRagged) + 0.4;
  const across = (Math.max(0.05, c.laneHalfWidth) + pad) * 2;
  const down = length + Math.max(0, c.laneBack) * 2 + pad * 2;
  u.uQuadSize.value.set(across, down);
  return u.uQuadSize.value;
}
