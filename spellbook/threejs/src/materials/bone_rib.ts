// Dry bone (the reference's materials/BoneRibMaterial.js): a rib for a growth field (a bulb, a
// neck, a long blade and a knuckle) and its chalk material, with no sheen, a surface that
// lightens at a grazing angle, a capped warm scatter where the bone is thin, and a dirty birth.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { hash11, lerp, saturate, smoothstep } from "../math";
import { settings } from "../settings";
import { growthDisruptUniforms } from "../vfx/growth_field";
import type { Shape, ShapeOptions } from "../wesl";
import boneRibWesl from "./bone_rib.wesl?raw";

const TAU = Math.PI * 2;

export interface BoneRibShape {
  ribSides?: number;
  ribRings?: number;
  ribFlatten?: number;
  ribTwist?: number;
  ribGroove?: number;
  ribHead?: number;
  ribNeck?: number;
  ribShaft?: number;
  ribTaper?: number;
  ribKnuckle?: number;
  ribWarp?: number;
}

interface Rib {
  headSwell: number;
  neck: number;
  shaft: number;
  taper: number;
  knuckle: number;
}

/** A rib's radius `t` of the way along it (0 at the buried head, 1 at the tip), as a share of
 * the unit footprint: the bulb of the head, the pinch above it, the blade, and the small swell
 * before the end. */
function ribRadius(t: number, s: Rib): number {
  // The head: a bulb that has died away by a tenth of the way up.
  const bulb = Math.exp(-Math.pow(t / 0.1, 2)) * Math.max(0, s.headSwell - s.neck);
  const body = s.neck + (s.shaft - s.neck) * smoothstep(0.06, 0.34, t);
  // Past the shoulder the blade thins out, slowly and then quickly.
  const fall = Math.pow(1 - saturate((t - 0.34) / 0.66), 0.75);
  const bladed = s.taper + (body - s.taper) * (t <= 0.34 ? 1 : fall);
  const knuckle = s.knuckle * Math.exp(-Math.pow((t - 0.8) / 0.07, 2));
  return Math.max(0.02, bladed + bulb + knuckle) * 0.5;
}

/** One rib on a growth field's unit shape, shaded smooth. It's straight: a field turns each
 * instance about its own axis, so the cage's curve is in the lean. */
export function createBoneRibGeometry(variant = 0, shape: BoneRibShape | null = {}): THREE.BufferGeometry {
  const sides = Math.max(4, Math.round(shape?.ribSides ?? 7));
  const rings = Math.max(5, Math.round(shape?.ribRings ?? 12));
  const twist = shape?.ribTwist ?? 0.18;
  const groove = saturate(shape?.ribGroove ?? 0.3);
  const s: Rib = { headSwell: shape?.ribHead ?? 1.05, neck: shape?.ribNeck ?? 0.52, shaft: shape?.ribShaft ?? 0.7, taper: shape?.ribTaper ?? 0.1, knuckle: shape?.ribKnuckle ?? 0.2 };
  const warp = shape?.ribWarp ?? 0.28;

  // The same variant always builds the same rib.
  const seed = 3.17 + variant * 11.9;
  const phase = hash11(seed * 1.7) * TAU;
  // Each variant is a slightly different bone.
  const lengthBias = 1 + (hash11(seed * 2.3) - 0.5) * 0.22;
  const flatten = saturate(saturate(shape?.ribFlatten ?? 0.44) * (1 + (hash11(seed * 3.9) - 0.5) * 0.4));

  const positions: number[] = [];
  const indices: number[] = [];

  for (let ring = 0; ring < rings; ring++) {
    const u = ring / (rings - 1);
    // Rings crowd toward both ends, where the shape is.
    const t = Math.min(0.985, u - Math.sin(u * TAU) * 0.09);
    const roll = phase + twist * t * TAU;
    const radius = ribRadius(t, s) * lerp(1, lengthBias, t);

    for (let i = 0; i < sides; i++) {
      const a = (i / sides) * TAU + roll;
      const ca = Math.cos(a);
      const sa = Math.sin(a);
      // The groove: a channel down one face, along the blade only.
      const cut = groove * Math.pow(Math.max(0, -sa), 3) * smoothstep(0.22, 0.4, t) * smoothstep(0.95, 0.78, t);
      // The surface's irregularity.
      const wobble = 1 + (hash11(seed * 7.3 + ring * 13.1 + i * 3.7) - 0.5) * warp * (0.3 + 0.7 * t);
      const rx = radius * wobble * (1 - cut);
      const rz = radius * wobble * (1 - flatten) * (1 - cut);
      positions.push(ca * rx, t, sa * rz);
    }
  }

  for (let ring = 0; ring < rings - 1; ring++) {
    for (let i = 0; i < sides; i++) {
      const j = (i + 1) % sides;
      const v0 = ring * sides + i;
      const v1 = ring * sides + j;
      const v2 = (ring + 1) * sides + i;
      const v3 = (ring + 1) * sides + j;
      indices.push(v0, v1, v2, v1, v3, v2);
    }
  }

  // The tip, and the underside.
  const apex = positions.length / 3;
  positions.push(0, 1, 0);
  const lastRing = (rings - 1) * sides;
  for (let i = 0; i < sides; i++) {
    const j = (i + 1) % sides;
    indices.push(lastRing + i, lastRing + j, apex);
  }
  const floorCentre = positions.length / 3;
  positions.push(0, 0, 0);
  for (let i = 0; i < sides; i++) {
    const j = (i + 1) % sides;
    indices.push(floorCentre, j, i);
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.setIndex(indices);
  // Averaged across the seams, so the blade shades smooth.
  geometry.computeVertexNormals();
  return geometry;
}

/** The bone material for a growth field (the reference's `createBoneMaterial`): see-through when
 * its opacity drops, the walls of one side, writing depth. */
export function boneMaterial(): Omit<ShapeOptions, "geometry"> {
  const v = () => new THREE.Color();
  return {
    name: "Bone ribs",
    source: boneRibWesl,
    blend: "blend",
    lit: true,
    doubleSided: false,
    depthWrite: true,
    uniforms: {
      uColorBone: v(), uColorShade: v(), uColorMarrow: v(), uColorStain: v(), uColorGrime: v(),
      uGrain: 0.35, uGrainScale: 6.5, uGrainBands: 2.2, uPit: 0.45, uPitScale: 24.0, uPitCut: 0.55,
      uChalk: 0.55, uChalkPower: 2.6, uRough: 0.94, uRoughPit: 0.4,
      uSss: 0.9, uSssPower: 3.2, uSssDistort: 0.35, uSssAmbient: 0.18, uSssCeiling: 0.5, uThinBase: 0.15, uThinEdge: 0.65,
      uStain: 0.7, uStainHeight: 0.26, uGrime: 0.85, uWither: 0, uOpacity: 1,
      ...growthDisruptUniforms(),
    },
  };
}

/** The palette and every shading control from the settings (the reference material's `sync`). */
export function syncBone(u: Shape["u"]): void {
  const c = settings.bonecage;
  const g = settings.global;

  u.uColorBone.value.copy(getColor(c.colorBone));
  u.uColorShade.value.copy(getColor(c.colorBoneShade));
  u.uColorMarrow.value.copy(getColor(c.colorMarrow));
  u.uColorStain.value.copy(getColor(c.colorStain));
  u.uColorGrime.value.copy(getColor(c.colorGrime));

  u.uGrain.value = c.boneGrain * g.shaderIntensity;
  u.uGrainScale.value = c.boneGrainScale * g.noiseFrequency;
  u.uGrainBands.value = c.boneGrainBands * g.noiseFrequency;
  u.uPit.value = c.bonePit * g.shaderIntensity;
  u.uPitScale.value = c.bonePitScale * g.noiseFrequency;
  u.uPitCut.value = c.bonePitCut;

  u.uChalk.value = c.boneChalk * g.shaderIntensity;
  u.uChalkPower.value = c.boneChalkPower;
  u.uRough.value = c.boneRoughness;
  u.uRoughPit.value = c.boneRoughnessPit;

  // The global glow may scale the scatter; the ceiling is applied on top of it.
  u.uSss.value = c.sssStrength * g.glow;
  u.uSssPower.value = c.sssPower;
  u.uSssDistort.value = c.sssDistort;
  u.uSssAmbient.value = c.sssAmbient;
  u.uSssCeiling.value = c.sssCeiling;
  u.uThinBase.value = c.sssThinBase;
  u.uThinEdge.value = c.sssThinEdge;

  u.uStain.value = c.stainAmount;
  u.uStainHeight.value = c.stainHeight;
  u.uGrime.value = c.grimeAmount;
}

/** How far through its death the bone is, 0..1. */
export function setBoneWither(u: Shape["u"], wither: number): void {
  u.uWither.value = saturate(wither);
}
