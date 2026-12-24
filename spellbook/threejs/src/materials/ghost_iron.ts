// Ghost iron (the reference's GhostIronMaterial.js): the soul chain's links, lit metal with a glow
// inside each ring. One link's geometry, instanced; each link's axes and position ride in fx1..fx3
// and its station, dice and break in fx4.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import ghostIronWesl from "./ghost_iron.wesl?raw";

const TAU = Math.PI * 2;

/** Steps round one link's stadium centreline. */
export const LINK_RINGS = 44;
/** Facets round the bar a link is bent from. */
export const LINK_SIDES = 8;

/** The per-link attributes, kept across rebuilds of the link's shape. */
export interface LinkAttributes {
  fx1: THREE.InstancedBufferAttribute;
  fx2: THREE.InstancedBufferAttribute;
  fx3: THREE.InstancedBufferAttribute;
  fx4: THREE.InstancedBufferAttribute;
}

export function createLinkAttributes(capacity: number): LinkAttributes {
  const make = () => new THREE.InstancedBufferAttribute(new Float32Array(capacity * 4), 4).setUsage(THREE.DynamicDrawUsage);
  return { fx1: make(), fx2: make(), fx3: make(), fx4: make() };
}

/** One link swept in metres (the reference's `_buildLinkGeometry`): a stadium centreline, so the
 * flanks are parallel, with `length` and `width` its outer extents. fx0 = (normal, the cosine of
 * the vertex's angle round the bar against the ring's outward direction). */
export function createLinkGeometry(length: number, width: number, bar: number, links: LinkAttributes): THREE.InstancedBufferGeometry {
  const cap = Math.max(0.002, (width - bar) * 0.5);
  const straight = Math.max(0, (length - width) * 0.5);
  const bore = bar * 0.5;
  const perimeter = 4 * straight + TAU * cap;

  const vertices = LINK_RINGS * LINK_SIDES;
  const position = new Float32Array(vertices * 3);
  const a = new Float32Array(vertices * 4);

  for (let i = 0; i < LINK_RINGS; i++) {
    const s = (i / LINK_RINGS) * perimeter;
    // Walked anticlockwise from the bottom-left of the bottom flank, so (t.y, -t.x) faces out.
    let cx: number;
    let cy: number;
    let tx: number;
    let ty: number;
    if (s < 2 * straight) {
      cx = -straight + s;
      cy = -cap;
      tx = 1;
      ty = 0;
    } else if (s < 2 * straight + Math.PI * cap) {
      const phi = -Math.PI * 0.5 + (s - 2 * straight) / cap;
      cx = straight + cap * Math.cos(phi);
      cy = cap * Math.sin(phi);
      tx = -Math.sin(phi);
      ty = Math.cos(phi);
    } else if (s < 4 * straight + Math.PI * cap) {
      cx = straight - (s - 2 * straight - Math.PI * cap);
      cy = cap;
      tx = -1;
      ty = 0;
    } else {
      const phi = Math.PI * 0.5 + (s - 4 * straight - Math.PI * cap) / cap;
      cx = -straight + cap * Math.cos(phi);
      cy = cap * Math.sin(phi);
      tx = -Math.sin(phi);
      ty = Math.cos(phi);
    }
    const ox = ty;
    const oy = -tx;
    for (let j = 0; j < LINK_SIDES; j++) {
      const k = i * LINK_SIDES + j;
      const alpha = (j / LINK_SIDES) * TAU;
      const ca = Math.cos(alpha);
      const sn = Math.sin(alpha);
      position[k * 3] = cx + ox * ca * bore;
      position[k * 3 + 1] = cy + oy * ca * bore;
      position[k * 3 + 2] = sn * bore;
      a[k * 4] = ox * ca;
      a[k * 4 + 1] = oy * ca;
      a[k * 4 + 2] = sn;
      a[k * 4 + 3] = ca;
    }
  }

  // Closed both ways; (v00, v10, v01) winds to the outward normal.
  const index = new Uint16Array(LINK_RINGS * LINK_SIDES * 6);
  let w = 0;
  for (let i = 0; i < LINK_RINGS; i++) {
    const iNext = (i + 1) % LINK_RINGS;
    for (let j = 0; j < LINK_SIDES; j++) {
      const jNext = (j + 1) % LINK_SIDES;
      const v00 = i * LINK_SIDES + j;
      const v01 = i * LINK_SIDES + jNext;
      const v10 = iNext * LINK_SIDES + j;
      const v11 = iNext * LINK_SIDES + jNext;
      index[w++] = v00;
      index[w++] = v10;
      index[w++] = v01;
      index[w++] = v01;
      index[w++] = v10;
      index[w++] = v11;
    }
  }

  const geometry = new THREE.InstancedBufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(position, 3));
  geometry.setAttribute("fx0", new THREE.BufferAttribute(a, 4));
  geometry.setAttribute("fx1", links.fx1);
  geometry.setAttribute("fx2", links.fx2);
  geometry.setAttribute("fx3", links.fx3);
  geometry.setAttribute("fx4", links.fx4);
  geometry.setIndex(new THREE.BufferAttribute(index, 1));
  geometry.instanceCount = 0;
  // Placed by the vertex shader.
  geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
  return geometry;
}

/** The links' shape: lit, see-through yet writing depth, both faces. */
export function ghostIronShape(geometry: THREE.BufferGeometry): ShapeOptions {
  const v = () => new THREE.Color();
  return {
    name: "soulchain.links",
    source: ghostIronWesl,
    geometry,
    blend: "blend",
    lit: true,
    doubleSided: true,
    depthWrite: true,
    uniforms: {
      uColorIron: v(), uColorIronDeep: v(), uColorSoul: v(), uColorGhost: v(), uColorBreak: v(),
      uPit: 0.55, uPitScale: 42, uSoulGlow: 2.2, uSoulInner: 2.6, uSoulPulse: 0.7, uPulseScale: 1.6, uPulseSpeed: 1.1,
      uRim: 1.4, uRimPower: 3.2, uBreakGlow: 3.5, uRoughness: 0.44, uMetalness: 0.85, uOpacity: 1,
    },
  };
}

/** The palette and every shading control from the live settings; `opacity` is the material's. */
export function syncGhostIron(shape: Shape, opacity: number): void {
  const c = settings.soulchain;
  const g = settings.global;
  const u = shape.u;
  u.uColorIron.value.copy(getColor(c.colorIron));
  u.uColorIronDeep.value.copy(getColor(c.colorIronDeep));
  u.uColorSoul.value.copy(getColor(c.colorSoul));
  u.uColorGhost.value.copy(getColor(c.colorGhost));
  u.uColorBreak.value.copy(getColor(c.colorBreak));
  u.uPit.value = c.ironPit * g.shaderIntensity;
  u.uPitScale.value = c.ironPitScale * g.noiseFrequency;
  u.uSoulGlow.value = c.soulGlow * g.glow;
  u.uSoulInner.value = c.soulInner;
  u.uSoulPulse.value = c.soulPulse;
  u.uPulseScale.value = c.soulPulseScale;
  u.uPulseSpeed.value = c.soulPulseSpeed * g.noiseSpeed;
  u.uRim.value = c.ghostRim * g.fresnel;
  u.uRimPower.value = c.ghostRimPower;
  u.uBreakGlow.value = c.breakGlow * g.glow;
  u.uRoughness.value = Math.min(1, c.ironRough);
  u.uMetalness.value = Math.min(1, c.ironMetal);
  u.uOpacity.value = opacity;
}
