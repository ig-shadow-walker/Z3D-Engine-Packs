// The glacial lance (the reference's GlacialLanceMaterial): the lance's faceted ice for a growth
// field (createLanceMaterial) and the shards that converge on it while it forms
// (createIntakeMaterial), with the lance's and the shards' geometry.
import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { crystal, type CrystalOptions } from "../geometry";
import { clamp, hash11, lerp } from "../math";
import { settings } from "../settings";
import { growthDisruptUniforms } from "../vfx/growth_field";
import type { Shape, ShapeOptions } from "../wesl";
import lanceWesl from "./glacial_lance.wesl?raw";
import intakeWesl from "./glacial_lance_intake.wesl?raw";

const TAU = Math.PI * 2;

/** The most shards the intake draws. */
export const MAX_INTAKE = 256;

export interface LanceShape {
  facets: number;
  swell: number;
  tailWidth: number;
  tipCurve: number;
  flute: number;
  fluteTwist: number;
  bodyJitter: number;
}

/** The lance on a growth field's unit shape (the reference's createLanceGeometry): a fluted
 * spindle, the tail at y = 0 and the point at y = 1, its widest at `swell`. Flat shaded. */
export function createLanceGeometry(variant: number, shape: Partial<LanceShape> | null): THREE.BufferGeometry {
  const seed = 9.7 + variant * 31.3;
  const facets = clamp(Math.round(shape?.facets ?? 7), 4, 20);
  const swell = clamp(shape?.swell ?? 0.26, 0.05, 0.9);
  const tailWidth = clamp(shape?.tailWidth ?? 0.22, 0.02, 1);
  const tipCurve = Math.max(0.2, shape?.tipCurve ?? 1.35);
  const flute = clamp(shape?.flute ?? 0.28, 0, 0.8);
  const fluteTwist = shape?.fluteTwist ?? 0.5;
  const jitter = clamp(shape?.bodyJitter ?? 0.12, 0, 0.8);

  const sides = facets * 2;
  const heights = [0.03, swell * 0.45, swell, lerp(swell, 1, 0.35), lerp(swell, 1, 0.68), lerp(swell, 1, 0.88)];
  const profile = (t: number) => {
    const r = t <= swell ? tailWidth + (1 - tailWidth) * Math.pow(t / Math.max(swell, 1e-3), 0.65) : Math.pow(1 - (t - swell) / Math.max(1 - swell, 1e-3), tipCurve);
    return r * 0.5;
  };

  const rings = heights.map((t, ringIndex) => {
    const base = profile(t);
    const spin = fluteTwist * t * (TAU / facets);
    const ring: number[][] = [];
    for (let j = 0; j < sides; j++) {
      const angle = (j / sides) * TAU + spin;
      const groove = j % 2 === 0 ? 1 : 1 - flute;
      const wobble = 1 + (hash11(seed * 7.3 + ringIndex * 13.1 + j * 3.7) - 0.5) * jitter * 0.6;
      const radius = Math.max(0.002, base * groove * wobble);
      ring.push([Math.cos(angle) * radius, t, Math.sin(angle) * radius]);
    }
    return ring;
  });

  const tail = [0, 0, 0];
  const tip = [(hash11(seed * 17.3) - 0.5) * 0.04 * jitter, 1, (hash11(seed * 19.9) - 0.5) * 0.04 * jitter];

  const positions: number[] = [];
  const tri = (p: number[], q: number[], r: number[]) => positions.push(p[0], p[1], p[2], q[0], q[1], q[2], r[0], r[1], r[2]);
  for (let j = 0; j < sides; j++) {
    const k = (j + 1) % sides;
    tri(tail, rings[0][j], rings[0][k]);
    for (let r = 0; r < rings.length - 1; r++) {
      tri(rings[r][j], rings[r + 1][j], rings[r][k]);
      tri(rings[r][k], rings[r + 1][j], rings[r + 1][k]);
    }
    tri(rings[rings.length - 1][j], tip, rings[rings.length - 1][k]);
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.computeVertexNormals();
  return geometry;
}

/** One crystal (the reference's createCrystalGeometry), as a triangle soup. */
function crystalTriangles(options: CrystalOptions): Float32Array {
  const solid = crystal(options);
  const out = new Float32Array(solid.indices.length * 3);
  solid.indices.forEach((index, i) => {
    out[i * 3] = solid.positions[index * 3];
    out[i * 3 + 1] = solid.positions[index * 3 + 1];
    out[i * 3 + 2] = solid.positions[index * 3 + 2];
  });
  return out;
}

/** A shard the lance breaks into (the reference's createLanceFragmentGeometry): a long crystal,
 * centred, a little slimmer than it is tall. */
export function createLanceFragmentGeometry(variant: number): THREE.BufferGeometry {
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(crystalTriangles({ seed: 11.3 + variant * 23.9, sides: 5, taper: 0.1, roughness: 0.55, bend: 0.3 }), 3));
  geometry.computeVertexNormals();
  geometry.translate(0, -0.5, 0);
  geometry.scale(0.8, 1.0, 0.8);
  return geometry;
}

/** Every intake shard in one geometry (the reference's createIntakeGeometry): each corner carries
 * its normal and its shard's seed (`0.13 + i·φ`) in `fx0`; the draw range picks how many show. */
export function createIntakeGeometry(): THREE.BufferGeometry {
  const corners = crystalTriangles({ seed: 4.2, sides: 5, taper: 0.16, roughness: 0.5, bend: 0.25 });
  const shard = new THREE.BufferGeometry();
  shard.setAttribute("position", new THREE.BufferAttribute(corners, 3));
  shard.translate(0, -0.5, 0);
  shard.computeVertexNormals();
  const p = shard.getAttribute("position");
  const n = shard.getAttribute("normal");
  const per = p.count;

  const positions = new Float32Array(per * MAX_INTAKE * 3);
  const fx0 = new Float32Array(per * MAX_INTAKE * 4);
  for (let i = 0; i < MAX_INTAKE; i++) {
    const seed = 0.13 + i * 0.6180339887;
    for (let k = 0; k < per; k++) {
      const v = i * per + k;
      positions[v * 3] = p.getX(k);
      positions[v * 3 + 1] = p.getY(k);
      positions[v * 3 + 2] = p.getZ(k);
      fx0[v * 4] = n.getX(k);
      fx0[v * 4 + 1] = n.getY(k);
      fx0[v * 4 + 2] = n.getZ(k);
      fx0[v * 4 + 3] = seed;
    }
  }
  shard.dispose();

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setAttribute("fx0", new THREE.BufferAttribute(fx0, 4));
  geometry.userData.perShard = per;
  geometry.setDrawRange(0, 0);
  return geometry;
}

/** The lance's ice for a growth field: see-through, both sides drawn, writing depth. */
export function lanceMaterial(): Omit<ShapeOptions, "geometry"> {
  const v = () => new THREE.Color();
  return {
    name: "Shatterlance:lance",
    source: lanceWesl,
    blend: "blend",
    lit: true,
    doubleSided: true,
    depthWrite: true,
    uniforms: {
      uColorIce: v(), uColorDeep: v(), uColorSeam: v(), uColorRim: v(),
      uDepthTint: 1.3, uFresnel: 2.0, uFresnelPower: 2.3, uFacetSharp: 0.62,
      uFracture: 0.3, uFractureScale: 5.0, uVeins: 0.28, uVeinScale: 2.6,
      uSeamGlow: 2.4, uSeamCount: 3.5, uSeamWidth: 0.35, uSeamTwist: 0.5,
      uGlint: 1.4, uGlintScale: 22, uGlintSpeed: 0.6, uGlow: 1.4,
      uCharge: 0, uChargeGlow: 3.0, uOpacity: 1, uRoughness: 0.1,
      ...growthDisruptUniforms(),
    },
  };
}

/** The intake's shape: ordinary transparency, both sides, writing depth. */
export function intakeShape(geometry: THREE.BufferGeometry): ShapeOptions {
  const v = () => new THREE.Vector3();
  const c = () => new THREE.Color();
  return {
    name: "Shatterlance:intake",
    source: intakeWesl,
    geometry,
    blend: "blend",
    doubleSided: true,
    depthWrite: true,
    uniforms: {
      uHub: v(), uAxis: new THREE.Vector3(0, 0, 1), uSide: new THREE.Vector3(1, 0, 0), uUp: new THREE.Vector3(0, 1, 0),
      uAssembly: 0, uStagger: 0.55, uSphere: 4.5, uSpread: 3.2, uLanceHalf: 2.1, uLanceRadius: 0.42,
      uSize: 0.22, uSpin: 6, uEase: 3, uSeed: 0, uFade: 1,
      uColorA: c(), uColorB: c(), uColorEdge: c(),
      uOpacity: 0.95, uGlow: 1.6, uRim: 1.2, uRimPower: 2.2, uShade: 1, uAmbient: 0.35, uGlobalGlow: 1,
    },
  };
}

/** The lance's palette and shading from the settings (the reference material's `sync`), with the
 * charge. */
export function syncLance(u: Shape["u"], charge: number): void {
  const c = settings.shatterlance;
  const g = settings.global;
  u.uColorIce.value.copy(getColor(c.colorIce));
  u.uColorDeep.value.copy(getColor(c.colorDeep));
  u.uColorSeam.value.copy(getColor(c.colorSeam));
  u.uColorRim.value.copy(getColor(c.colorRim));
  u.uDepthTint.value = c.depthTint;
  u.uFresnel.value = c.fresnel * g.fresnel;
  u.uFresnelPower.value = c.fresnelPower;
  u.uFacetSharp.value = c.facetSharp;
  u.uFracture.value = c.fracture * g.shaderIntensity;
  u.uFractureScale.value = c.fractureScale * g.noiseFrequency;
  u.uVeins.value = c.veins * g.shaderIntensity;
  u.uVeinScale.value = c.veinScale * g.noiseFrequency;
  u.uSeamGlow.value = c.seamGlow;
  u.uSeamCount.value = Math.max(0.5, c.seamCount);
  u.uSeamWidth.value = c.seamWidth;
  u.uSeamTwist.value = c.seamTwist;
  u.uGlint.value = c.glint * g.shaderIntensity;
  u.uGlintScale.value = c.glintScale;
  u.uGlintSpeed.value = c.glintSpeed * g.noiseSpeed;
  u.uGlow.value = c.glow * g.glow;
  u.uCharge.value = charge;
  u.uChargeGlow.value = c.chargeGlow;
  u.uOpacity.value = c.opacity * g.opacity;
  u.uRoughness.value = c.roughness;
}

/** The intake's numbers from the settings (the reference material's `sync`). */
export function syncIntake(u: Shape["u"]): void {
  const c = settings.shatterlance;
  const g = settings.global;
  u.uColorA.value.copy(getColor(c.colorIntakeA));
  u.uColorB.value.copy(getColor(c.colorIntakeB));
  u.uColorEdge.value.copy(getColor(c.colorIntakeEdge));
  u.uStagger.value = Math.min(0.95, c.intakeStagger);
  u.uSphere.value = c.intakeSphere;
  u.uSpread.value = c.intakeSpread;
  u.uSize.value = c.intakeSize;
  u.uSpin.value = c.intakeSpin;
  u.uEase.value = Math.max(1, c.intakeEase);
  u.uOpacity.value = c.intakeOpacity * g.opacity;
  u.uGlow.value = c.intakeGlow * g.glow;
  u.uRim.value = c.intakeRim;
  u.uRimPower.value = c.intakeRimPower;
  u.uShade.value = c.intakeShade;
  u.uAmbient.value = c.intakeAmbient;
  u.uGlobalGlow.value = g.glow;
}
