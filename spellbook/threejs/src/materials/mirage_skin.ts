// The mirage's skin (the reference's MirageSkinMaterial.js): a body drawn only by how it bends
// the scene behind it.

import * as THREE from "three/webgpu";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import skinWesl from "./mirage_skin.wesl?raw";

/** The share of the frame's width the reference's refraction pass moves the scene by, for a
 * strength of 1. */
const PASS_SCALE = 0.045;

/**
 * The skin on a figure's geometry (the reference's `createMirageSkinMaterial`). Both faces are
 * drawn: a limb is a closed hull, and the far wall is half the bend. For `ability.shape(...)`.
 */
export function mirageSkinShape(geometry: THREE.BufferGeometry): ShapeOptions {
  return {
    name: "Mirage",
    source: skinWesl,
    geometry,
    blend: "refract",
    readsDepth: true,
    doubleSided: true,
    uniforms: {
      uStrength: 0.62, uPower: 1.35,
      uRipple: 0.16, uRippleScale: 2.4, uRippleSpeed: 1.7,
      uOpacity: 0.95, uDepthReject: 1, uDepthFade: 0.3,
      uPerspective: 0.35, uPerspectiveRef: 10,
      uFade: 1, uShaderIntensity: 1, uDistortion: PASS_SCALE,
    },
  };
}

/** Every refraction control from the spell's settings (the reference material's `sync`). */
export function syncMirageSkin(shape: Shape, fade: number): void {
  const c = settings.mirage;
  const g = settings.global;
  const u = shape.u;
  u.uStrength.value = c.bodyStrength;
  u.uPower.value = c.refractPower;
  u.uRipple.value = c.refractRipple;
  u.uRippleScale.value = c.refractRippleScale;
  u.uRippleSpeed.value = c.refractRippleSpeed;
  u.uOpacity.value = c.refractOpacity;
  u.uDepthReject.value = c.refractDepthReject;
  u.uDepthFade.value = c.refractDepthFade;
  u.uPerspective.value = c.refractPerspective;
  u.uPerspectiveRef.value = c.refractPerspectiveRef;
  u.uFade.value = fade;
  u.uShaderIntensity.value = g.shaderIntensity;
  u.uDistortion.value = PASS_SCALE * g.distortion;
}
