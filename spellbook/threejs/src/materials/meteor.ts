// Burning rock (the reference's MeteorMaterial.js): the meteor and its debris, lit, with lava
// seams welded to each rock's own space. The rocks are placed on the CPU into one mesh:
// `position` where the vertex is (cast space), `fx0` = (the vertex on the unit rock, the rock's
// seed), `fx1` = (its heat, 0, 0, 0).

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import meteorWesl from "./meteor.wesl?raw";

/** One placed rock. */
export interface RockPlace {
  position: THREE.Vector3;
  rotation: THREE.Quaternion;
  scale: number;
  seed: number;
  heat: number;
}

/** Room for `slots` copies of a unit rock (`template`: its separate triangles' corners). */
export function createRockGeometry(template: Float32Array, slots: number): THREE.BufferGeometry {
  const corners = template.length / 3;
  const geometry = new THREE.BufferGeometry();
  const dynamic = (size: number) => new THREE.BufferAttribute(new Float32Array(Math.max(3, corners * slots) * size), size).setUsage(THREE.DynamicDrawUsage);
  geometry.setAttribute("position", dynamic(3));
  geometry.setAttribute("fx0", dynamic(4));
  geometry.setAttribute("fx1", dynamic(4));
  geometry.setDrawRange(0, 0);
  geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1000);
  return geometry;
}

const _p = new THREE.Vector3();

/** Copies the unit rock to each place. */
export function placeRocks(geometry: THREE.BufferGeometry, template: Float32Array, places: RockPlace[]): void {
  const position = geometry.getAttribute("position") as THREE.BufferAttribute;
  const local = geometry.getAttribute("fx0") as THREE.BufferAttribute;
  const heat = geometry.getAttribute("fx1") as THREE.BufferAttribute;
  const pa = position.array as Float32Array;
  const la = local.array as Float32Array;
  const ha = heat.array as Float32Array;
  const corners = template.length / 3;
  let v = 0;
  for (const place of places) {
    for (let k = 0; k < corners; k++, v++) {
      const x = template[k * 3];
      const y = template[k * 3 + 1];
      const z = template[k * 3 + 2];
      _p.set(x, y, z).multiplyScalar(place.scale).applyQuaternion(place.rotation).add(place.position);
      pa[v * 3] = _p.x;
      pa[v * 3 + 1] = _p.y;
      pa[v * 3 + 2] = _p.z;
      la[v * 4] = x;
      la[v * 4 + 1] = y;
      la[v * 4 + 2] = z;
      la[v * 4 + 3] = place.seed;
      ha[v * 4] = place.heat;
    }
  }
  position.needsUpdate = true;
  local.needsUpdate = true;
  heat.needsUpdate = true;
  geometry.setDrawRange(0, v);
}

export function meteorShape(geometry: THREE.BufferGeometry): ShapeOptions {
  const v = () => new THREE.Color();
  return {
    name: "meteor.rock",
    source: meteorWesl,
    geometry,
    blend: "opaque",
    lit: true,
    doubleSided: false,
    uniforms: {
      uColorRock: v(), uColorChar: v(), uColorCrack: v(), uColorHot: v(), uHeading: new THREE.Vector3(0, 0, 1),
      uCrackScale: 2.4, uCrackWidth: 0.1, uCrackBranches: 0.65, uCrackGlow: 3.2, uFlow: 0.7, uFlowSpeed: 0.9, uRockScale: 3.4, uFacetTint: 0.35,
      uCavity: 0.45, uSoot: 0.8, uRimHeat: 1.1, uLead: 1.6, uLeadSharp: 2.6, uCharge: 0, uGlow: 1,
    },
  };
}

/** The palette and every shading control from the settings (the reference's `sync`). */
export function syncMeteor(shape: Shape, charge: number, heading: THREE.Vector3): void {
  const c = settings.meteor;
  const g = settings.global;
  const u = shape.u;
  u.uColorRock.value.copy(getColor(c.colorRock));
  u.uColorChar.value.copy(getColor(c.colorChar));
  u.uColorCrack.value.copy(getColor(c.colorCrack));
  u.uColorHot.value.copy(getColor(c.colorHot));
  u.uHeading.value.copy(heading);
  u.uCrackScale.value = c.crackScale * g.noiseFrequency;
  u.uCrackWidth.value = c.crackWidth;
  u.uCrackBranches.value = c.crackBranches;
  u.uCrackGlow.value = c.crackGlow * g.shaderIntensity;
  u.uFlow.value = c.crackFlow;
  u.uFlowSpeed.value = c.crackFlowSpeed * g.noiseSpeed;
  u.uRockScale.value = c.rockScale * g.noiseFrequency;
  u.uFacetTint.value = c.facetTint * g.randomness;
  u.uCavity.value = c.cavity;
  u.uSoot.value = c.soot;
  u.uRimHeat.value = c.rimHeat * g.fresnel;
  u.uLead.value = c.leadGlow;
  u.uLeadSharp.value = c.leadSharp;
  u.uCharge.value = charge;
  u.uGlow.value = c.glow * g.glow;
}
