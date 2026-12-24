// A hailstone (the reference's HailMaterial.js): clear ice with a cloudy core, lit by the scene.
// The body of a Projectile: its per-stone inputs are the ones the Projectile gives every body.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import hailWesl from "./hail.wesl?raw";

/** The stones' shape: `geometry` is the Projectile's merged bodies. */
export function hailShape(geometry: THREE.BufferGeometry): ShapeOptions {
  return {
    name: "Hail:stones",
    source: hailWesl,
    geometry,
    blend: "opaque",
    lit: true,
    doubleSided: false,
    uniforms: {
      uColorIce: new THREE.Color(), uColorMilk: new THREE.Color(), uColorRim: new THREE.Color(), uColorGlint: new THREE.Color(),
      uMilk: 0.72, uMilkScale: 3.1, uFacetTint: 0.3, uRim: 1.3, uRimPower: 2.4, uGlint: 1.0, uGlintScale: 7.5, uLead: 0.75, uLeadSharp: 2.6,
      // The heading of the fall, length 1: the facets that face it catch the light.
      uHeading: new THREE.Vector3(0, -1, 0),
      uGlow: 1.15, uRoughness: 0.42,
      // The stones' stretch along their fall (the reference's normal is scaled by it).
      uStretch: 2.2,
    },
  };
}

/** The palette and every shading control from the live settings. `heading`: the direction of the
 * fall, length 1. */
export function syncHail(shape: Shape, heading: THREE.Vector3 | null = null): void {
  const c = settings.hail;
  const g = settings.global;
  const u = shape.u;

  u.uRoughness.value = c.iceRoughness;
  u.uStretch.value = c.stoneStretch;

  u.uColorIce.value.copy(getColor(c.colorIce));
  u.uColorMilk.value.copy(getColor(c.colorMilk));
  u.uColorRim.value.copy(getColor(c.colorRim));
  u.uColorGlint.value.copy(getColor(c.colorGlint));

  u.uMilk.value = c.iceMilk;
  u.uMilkScale.value = c.iceMilkScale * g.noiseFrequency;
  u.uFacetTint.value = c.iceFacetTint * g.randomness;
  u.uRim.value = c.iceRim * g.fresnel;
  u.uRimPower.value = c.iceRimPower;
  u.uGlint.value = c.iceGlint * g.shaderIntensity;
  u.uGlintScale.value = c.iceGlintScale * g.noiseFrequency;
  u.uLead.value = c.iceLead;
  u.uLeadSharp.value = c.iceLeadSharp;
  u.uGlow.value = c.iceGlow * g.glow;

  if (heading) u.uHeading.value.copy(heading);
}
