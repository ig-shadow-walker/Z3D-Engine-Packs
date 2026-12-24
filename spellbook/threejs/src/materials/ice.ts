// Ice (the reference's IceMaterial.js): crystals lit by the scene, tinted by their thickness,
// cracked, veined, rimed at the base and glinting, with a flash as each one erupts.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { type Solid } from "../geometry";
import { settings } from "../settings";
import { disruptUniforms, hookFieldsWesl } from "../vfx/hook_fields";
import type { Shape, ShapeOptions } from "../wesl";
import iceWesl from "./ice.wesl?raw";

/** The instanced attributes of a field of crystals: where each stands, how it leans, its size. */
export interface IceInstances {
  /** (x, y, z, seed) a crystal. */
  place: THREE.InstancedBufferAttribute;
  /** Its lean and turn, a quaternion. */
  turn: THREE.InstancedBufferAttribute;
  /** (radius, height, birth flash 1..0, 0). */
  size: THREE.InstancedBufferAttribute;
}

export function createIceInstances(count: number): IceInstances {
  const attribute = () => new THREE.InstancedBufferAttribute(new Float32Array(count * 4), 4).setUsage(THREE.DynamicDrawUsage);
  return { place: attribute(), turn: attribute(), size: attribute() };
}

/** `solid` (a crystal) drawn once an instance. */
export function createIceGeometry(solid: Solid, instances: IceInstances): THREE.InstancedBufferGeometry {
  const geometry = new THREE.InstancedBufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(solid.positions), 3));
  geometry.setIndex(solid.indices);
  geometry.setAttribute("fx0", instances.place);
  geometry.setAttribute("fx1", instances.turn);
  geometry.setAttribute("fx2", instances.size);
  geometry.instanceCount = 0;
  return geometry;
}

/** Translucent, the walls facing the camera only (the reference's `createIceMaterial`). */
export function iceShape(geometry: THREE.BufferGeometry): ShapeOptions {
  const v = () => new THREE.Color();
  return {
    name: "Ice crystals",
    source: iceWesl,
    includes: [hookFieldsWesl],
    geometry,
    blend: "blend",
    lit: true,
    doubleSided: false,
    depthWrite: true,
    uniforms: {
      uColorDeep: v(), uColorIce: v(), uColorRim: v(), uColorCore: v(),
      uDensity: 0.85, uFresnel: 1.4, uFresnelPower: 2.6, uTranslucency: 0.6, uFacetSharp: 0.55, uFracture: 0.7, uFractureScale: 2.4, uVeins: 0.45, uVeinScale: 3,
      uSparkle: 0.9, uSparkleScale: 46, uSparkleSpeed: 0.7, uFrostLine: 0.6, uGlow: 1, uEdgeGlow: 1, uBirthGlow: 3, uOpacity: 0.9,
      // The scene hooks' disruption field: the hooks' own vectors, so the crystals follow them.
      ...disruptUniforms(),
    },
  };
}

/** The palette and every shading control from the spell's settings (the reference's `sync`). */
export function syncIce(shape: Shape): void {
  const c = settings.ice;
  const g = settings.global;
  const u = shape.u;
  u.uColorDeep.value.copy(getColor(c.colorDeep));
  u.uColorIce.value.copy(getColor(c.colorIce));
  u.uColorRim.value.copy(getColor(c.colorRim));
  u.uColorCore.value.copy(getColor(c.colorCore));
  u.uDensity.value = c.depthTint;
  u.uFresnel.value = c.fresnel * g.fresnel;
  u.uFresnelPower.value = c.fresnelPower;
  u.uTranslucency.value = c.translucency;
  u.uFacetSharp.value = c.facetSharp;
  u.uFracture.value = c.fracture * g.shaderIntensity;
  u.uFractureScale.value = c.fractureScale * g.noiseFrequency;
  u.uVeins.value = c.veins * g.shaderIntensity;
  u.uVeinScale.value = c.veinScale * g.noiseFrequency;
  u.uSparkle.value = c.glint * g.shaderIntensity;
  u.uSparkleScale.value = c.glintScale;
  u.uSparkleSpeed.value = c.glintSpeed * g.noiseSpeed;
  u.uFrostLine.value = c.frostLine;
  u.uGlow.value = c.glow * g.glow;
  u.uEdgeGlow.value = c.edgeGlow;
  u.uBirthGlow.value = c.birthGlow;
  u.uOpacity.value = c.opacity * g.opacity;
}
