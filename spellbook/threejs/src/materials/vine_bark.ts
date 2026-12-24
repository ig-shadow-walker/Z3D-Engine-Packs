// Bark on the vine (the reference's VineBarkMaterial.js): a lit solid swept along the vine's curve
// each frame, painted in stem coordinates (metres from the root, and the angle round the section
// as a cosine and a sine), with sap pulsing in the grooves and a wet highlight on top.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import vineBarkWesl from "./vine_bark.wesl?raw";

/** The bark's mesh for `nodes` rings of `sides` facets: `position` in cast space, `fx0` =
 * (outward normal, metres from the root), `fx1` = (cos, sin of the angle round the section). The
 * caller rewrites `position` and `fx0` every frame. */
export function createBarkGeometry(nodes: number, sides: number): THREE.BufferGeometry {
  const vertices = nodes * sides;
  const ring = new Float32Array(vertices * 4);
  for (let i = 0; i < nodes; i++) {
    for (let j = 0; j < sides; j++) {
      const k = i * sides + j;
      const angle = (j / sides) * Math.PI * 2;
      ring[k * 4] = Math.cos(angle);
      ring[k * 4 + 1] = Math.sin(angle);
    }
  }

  // (v00, v01, v10) and (v01, v11, v10) of each lattice cell, wound so the outward normal faces out.
  const index = new Uint16Array((nodes - 1) * sides * 6);
  let w = 0;
  for (let i = 0; i < nodes - 1; i++) {
    for (let j = 0; j < sides; j++) {
      const jn = (j + 1) % sides;
      const v00 = i * sides + j;
      const v01 = i * sides + jn;
      const v10 = (i + 1) * sides + j;
      const v11 = (i + 1) * sides + jn;
      index[w++] = v00;
      index[w++] = v01;
      index[w++] = v10;
      index[w++] = v01;
      index[w++] = v11;
      index[w++] = v10;
    }
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(vertices * 3), 3).setUsage(THREE.DynamicDrawUsage));
  geometry.setAttribute("fx0", new THREE.BufferAttribute(new Float32Array(vertices * 4), 4).setUsage(THREE.DynamicDrawUsage));
  geometry.setAttribute("fx1", new THREE.BufferAttribute(ring, 4));
  geometry.setIndex(new THREE.BufferAttribute(index, 1));
  // Placed by the sweep: the mesh's own bounds mean nothing.
  geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
  return geometry;
}

/** The bark's shape: solid and lit, front faces only, writing depth (it hides the sap tube inside
 * it). Blended so it can fade. */
export function vineBarkShape(geometry: THREE.BufferGeometry): ShapeOptions {
  const color = () => new THREE.Color();
  return {
    name: "vinelash.bark",
    source: vineBarkWesl,
    geometry,
    blend: "blend",
    lit: true,
    doubleSided: false,
    depthWrite: true,
    uniforms: {
      uColorBark: color(), uColorDeep: color(), uColorSap: color(), uColorSheen: color(), uColorWither: color(),
      uRidgeScale: 0.55, uRidgeBands: 3.6, uGrain: 0.32, uGrainScale: 9.0, uGrainBands: 7.0, uDepth: 0.85,
      uRough: 0.72, uRoughWet: 0.24, uSapGlow: 1.5, uSapPulse: 0.55, uSapPulseScale: 1.4, uSapPulseSpeed: 2.4,
      uSheen: 1.6, uSheenPower: 5.5, uGlisten: 0.9, uGlistenScale: 26.0, uGlistenSpeed: 0.7, uWither: 0, uOpacity: 1,
    },
  };
}

/** The palette and every shading control from the live settings. */
export function syncVineBark(shape: Shape): void {
  const c = settings.vinelash;
  const g = settings.global;
  const u = shape.u;

  u.uColorBark.value.copy(getColor(c.colorBark));
  u.uColorDeep.value.copy(getColor(c.colorBarkDeep));
  u.uColorSap.value.copy(getColor(c.colorSap));
  u.uColorSheen.value.copy(getColor(c.colorSheen));
  u.uColorWither.value.copy(getColor(c.colorWither));

  u.uRidgeScale.value = c.barkRidgeScale * g.noiseFrequency;
  u.uRidgeBands.value = c.barkRidgeBands * g.noiseFrequency;
  u.uGrain.value = c.barkGrain * g.shaderIntensity;
  u.uGrainScale.value = c.barkGrainScale * g.noiseFrequency;
  u.uGrainBands.value = c.barkGrainBands * g.noiseFrequency;
  u.uDepth.value = c.barkDepth * c.barkRidge;
  u.uRough.value = c.barkRoughness;
  u.uRoughWet.value = c.barkRoughnessWet;
  u.uSapGlow.value = c.sapGlow * g.glow;
  u.uSapPulse.value = c.sapPulse;
  u.uSapPulseScale.value = c.sapPulseScale;
  u.uSapPulseSpeed.value = c.sapPulseSpeed * g.noiseSpeed;
  u.uSheen.value = c.sheen * g.shaderIntensity;
  u.uSheenPower.value = c.sheenPower;
  u.uGlisten.value = c.glisten;
  u.uGlistenScale.value = c.glistenScale * g.noiseFrequency;
  u.uGlistenSpeed.value = c.glistenSpeed * g.noiseSpeed;
}
