// What effect shapes can read of the scene behind them (the three.js side of the engine's
// scene.wesl): its colour (the viewport so far) and depth, and the shared optics of refracting
// surfaces, after Ultra Elements' Refraction.js. Screen UVs here are 0..1 with y down, as
// three's `screenUV` on both backends.

import * as THREE from "three/webgpu";
import { cameraFar, cameraNear, clamp, dot, exp, float, perspectiveDepthToViewZ, positionView, screenUV, vec3, viewportDepthTexture, viewportSharedTexture } from "three/tsl";
import type { Expr } from "./fx";

/** Premultiplied colour over the scene: out = src.rgb + dst * (1 - src.a). (rgb is NOT multiplied
 * by alpha here, so added glow survives where coverage is 0.) */
export function premultipliedBlend(m: THREE.Material): void {
  m.transparent = true;
  m.depthWrite = false;
  m.premultipliedAlpha = false;
  m.blending = THREE.CustomBlending;
  m.blendEquation = THREE.AddEquation;
  m.blendSrc = THREE.OneFactor;
  m.blendDst = THREE.OneMinusSrcAlphaFactor;
  m.blendEquationAlpha = THREE.AddEquation;
  m.blendSrcAlpha = THREE.OneFactor;
  m.blendDstAlpha = THREE.OneMinusSrcAlphaFactor;
}

/** The scene so far at `uv` (drawn after it: give the mesh a high renderOrder). */
export function sceneColor(uv: Expr = screenUV): Expr {
  return viewportSharedTexture(uv).rgb;
}

/** Metres along the view axis to the opaque scene at `uv`. */
export function sceneViewZ(uv: Expr = screenUV): Expr {
  return perspectiveDepthToViewZ(viewportDepthTexture(uv), cameraNear, cameraFar).negate();
}

/** This fragment's metres along the view axis. */
export function fragmentViewZ(): Expr {
  return positionView.z.negate();
}

/** 0 where this fragment touches the scene behind it, 1 `dist` metres in front. */
export function softFade(dist: number, uv: Expr = screenUV): Expr {
  return clamp(sceneViewZ(uv).sub(fragmentViewZ()).div(dist), 0, 1);
}

/** Schlick. cosTheta = dot(n, v). */
export function fresnel(cosTheta: Expr, f0: number): Expr {
  const m = float(1).sub(clamp(cosTheta, 0, 1));
  const m2 = m.mul(m);
  return float(f0).add(float(1 - f0).mul(m2).mul(m2).mul(m));
}

/** Transmittance after `dist` metres of a medium with `absorption` (1/m) per channel. */
export function beerLambert(absorption: Expr, dist: Expr): Expr {
  return exp(absorption.negate().mul(dist));
}

/** A world point on the screen (0..1, y down), from JS. */
export function worldToScreenUV(p: THREE.Vector3, camera: THREE.Camera, out = new THREE.Vector2()): THREE.Vector2 {
  const v = _v.copy(p).project(camera);
  return out.set(v.x * 0.5 + 0.5, 0.5 - v.y * 0.5);
}

const _v = new THREE.Vector3();

/** Luminance (Rec. 709). */
export function luminance(c: Expr): Expr {
  return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

