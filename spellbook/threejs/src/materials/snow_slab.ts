// Wind-packed snow (the reference's SnowSlabMaterial.js): a block broken out of a slab, solid and
// lit by the scene, with a raw fracture face against the flow, strata level in the world and a
// hashed grain. For a growth field's instances only.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import snowSlabWesl from "./snow_slab.wesl?raw";

/** The slab material (the reference's `createSnowSlabMaterial`): an opaque solid, faceted, the
 * walls of one side. */
export function snowSlabMaterial(): Omit<ShapeOptions, "geometry"> {
  return {
    name: "Avalanche slabs",
    source: snowSlabWesl,
    blend: "opaque",
    lit: true,
    doubleSided: false,
    uniforms: {
      uColorCrust: new THREE.Color(), uColorFracture: new THREE.Color(), uColorShade: new THREE.Color(), uColorGlow: new THREE.Color(),
      // Unit heading of the flow: the crown face points at minus this.
      uFlow: new THREE.Vector3(0, 0, 1),
      uStrata: 0.4, uStrataScale: 9.0, uGrain: 0.22, uGrainScale: 34.0, uFracture: 1.1, uFractureSharp: 1.9,
      uRim: 0.7, uRimPower: 2.6, uGlow: 0.85, uBirthGlow: 1.6, uRough: 0.86,
    },
  };
}

/** The palette and every shading control from the settings (the reference material's `sync`).
 * `flow`: the avalanche's unit heading. */
export function syncSnowSlab(u: Shape["u"], flow: THREE.Vector3 | null = null): void {
  const c = settings.avalanche;
  const g = settings.global;

  u.uRough.value = c.slabRoughness;

  u.uColorCrust.value.copy(getColor(c.colorCrust));
  u.uColorFracture.value.copy(getColor(c.colorFracture));
  u.uColorShade.value.copy(getColor(c.colorShade));
  u.uColorGlow.value.copy(getColor(c.colorSlabGlow));

  u.uStrata.value = c.strata;
  u.uStrataScale.value = c.strataScale * g.noiseFrequency;
  u.uGrain.value = c.grain * g.randomness;
  u.uGrainScale.value = c.grainScale * g.noiseFrequency;
  u.uFracture.value = c.fracture;
  u.uFractureSharp.value = c.fractureSharp;
  u.uRim.value = c.slabRim * g.fresnel;
  u.uRimPower.value = c.slabRimPower;
  u.uGlow.value = c.slabGlow * g.glow;
  u.uBirthGlow.value = c.slabBirthGlow * g.shaderIntensity;

  if (flow) u.uFlow.value.copy(flow);
}
