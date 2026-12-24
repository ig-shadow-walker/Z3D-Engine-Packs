// Glacier (the reference's GlacierMaterial.js): blades of ice you look through, lit from inside,
// that crystallise upward behind a freeze front and shatter plate by plate.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { type Solid } from "../geometry";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import glacierWesl from "./glacier.wesl?raw";

/** The instanced attributes of a crown of blades. */
export interface GlacierInstances {
  /** (x, y, z, seed) a blade. */
  place: THREE.InstancedBufferAttribute;
  /** Its lean and turn, a quaternion. */
  turn: THREE.InstancedBufferAttribute;
  /** (radius, height, birth flash 1..0, how far it has frozen 0..1). */
  size: THREE.InstancedBufferAttribute;
  /** x: how far it has broken up, 0..1. */
  state: THREE.InstancedBufferAttribute;
}

export function createGlacierInstances(count: number): GlacierInstances {
  const attribute = () => new THREE.InstancedBufferAttribute(new Float32Array(count * 4), 4).setUsage(THREE.DynamicDrawUsage);
  return { place: attribute(), turn: attribute(), size: attribute(), state: attribute() };
}

/** `solid` (a crystal) drawn once an instance. */
export function createGlacierGeometry(solid: Solid, instances: GlacierInstances): THREE.InstancedBufferGeometry {
  const geometry = new THREE.InstancedBufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(solid.positions), 3));
  geometry.setIndex(solid.indices);
  geometry.setAttribute("fx0", instances.place);
  geometry.setAttribute("fx1", instances.turn);
  geometry.setAttribute("fx2", instances.size);
  geometry.setAttribute("fx3", instances.state);
  geometry.instanceCount = 0;
  return geometry;
}

/** Translucent, both walls drawn, writing depth (the reference's `createGlacierMaterial`). */
export function glacierShape(geometry: THREE.BufferGeometry): ShapeOptions {
  const v = () => new THREE.Color();
  return {
    name: "Glacier blades",
    source: glacierWesl,
    geometry,
    blend: "blend",
    doubleSided: true,
    depthWrite: true,
    uniforms: {
      uColorGlass: v(), uColorEdge: v(), uColorPrismA: v(), uColorPrismB: v(), uColorCore: v(), uColorTip: v(),
      uBody: 0.5, uEdgePower: 2.2, uEdgeGain: 2.4, uDispersion: 0.5, uPipe: 1.2, uTipBias: 1.8, uBands: 3, uPulseSpeed: 0.3, uTipStart: 0.8, uTipGlow: 2,
      uStria: 0.6, uStriaScale: 6, uEnvIntensity: 0.6, uSpecular: 2, uBirthGlow: 3, uFrontRough: 0.2, uFrontWidth: 0.12, uFrontGlow: 4,
      uShatterScale: 5, uShatterEdge: 0.12, uShatterGlow: 3, uGlow: 1, uOpacity: 1, uGlobalGlow: 1,
    },
  };
}

/** The palette and every shading control from the spell's settings (the reference's `sync`). */
export function syncGlacier(shape: Shape): void {
  const c = settings.glacier;
  const g = settings.global;
  const u = shape.u;
  u.uColorGlass.value.copy(getColor(c.colorGlass));
  u.uColorEdge.value.copy(getColor(c.colorEdge));
  u.uColorPrismA.value.copy(getColor(c.colorPrismA));
  u.uColorPrismB.value.copy(getColor(c.colorPrismB));
  u.uColorCore.value.copy(getColor(c.colorCore));
  u.uColorTip.value.copy(getColor(c.colorTip));
  u.uBody.value = c.body;
  u.uEdgePower.value = c.edgePower;
  u.uEdgeGain.value = c.edgeGain * g.fresnel;
  u.uDispersion.value = c.dispersion;
  u.uPipe.value = c.pipe * g.shaderIntensity;
  u.uTipBias.value = c.tipBias;
  u.uBands.value = c.bands;
  u.uPulseSpeed.value = c.pulseSpeed * g.noiseSpeed;
  u.uTipStart.value = c.tipStart;
  u.uTipGlow.value = c.tipGlow;
  u.uStria.value = c.stria * g.shaderIntensity;
  u.uStriaScale.value = c.striaScale * g.noiseFrequency;
  u.uEnvIntensity.value = c.envIntensity;
  u.uSpecular.value = c.specular;
  u.uBirthGlow.value = c.birthGlow;
  u.uFrontRough.value = c.frontRough * g.noiseStrength;
  u.uFrontWidth.value = c.frontWidth;
  u.uFrontGlow.value = c.frontGlow;
  u.uShatterScale.value = c.shatterScale * g.noiseFrequency;
  u.uShatterEdge.value = c.shatterEdge;
  u.uShatterGlow.value = c.shatterGlow;
  u.uGlow.value = c.glow * g.glow;
  u.uOpacity.value = c.opacity * g.opacity;
  u.uGlobalGlow.value = g.glow;
}
