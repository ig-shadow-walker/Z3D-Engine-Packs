// A lump of the pool in the air (the reference's MagmaBlobMaterial.js): melt that chills into
// cracked black plates over its flight. The body of a Projectile: its per-blob inputs are the
// ones the Projectile gives every body.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import magmaBlobWesl from "./magma_blob.wesl?raw";

/** The blobs' shape: `geometry` is the Projectile's merged bodies. Transparent but writing depth,
 * both faces, soft against the scene. */
export function magmaBlobShape(geometry: THREE.BufferGeometry): ShapeOptions {
  return {
    name: "MagmaBlob",
    source: magmaBlobWesl,
    geometry,
    blend: "blend",
    readsDepth: true,
    depthWrite: true,
    doubleSided: true,
    uniforms: {
      uColorHot: new THREE.Color("#ffe08a"), uColorMelt: new THREE.Color("#ff5a12"), uColorCrust: new THREE.Color("#120806"), uColorSeam: new THREE.Color("#ff8a2a"),
      uCrust: 0.85, uCrustGrow: 1.4, uCrackScale: 2.6, uCrackWidth: 0.22, uSeamGlow: 1.2, uRim: 0.8, uRimPower: 2.0, uShade: 0.55, uAmbient: 0.22,
      uFlashGain: 2.4, uGlow: 1.6, uOpacity: 1, uSoftFade: 0.2, uGlobalGlow: 1,
    },
  };
}

/** The palette and every shading control from the live settings. */
export function syncMagmaBlob(shape: Shape): void {
  const c = settings.magma;
  const g = settings.global;
  const u = shape.u;
  u.uColorHot.value.copy(getColor(c.colorBlobHot));
  u.uColorMelt.value.copy(getColor(c.colorBlobMelt));
  u.uColorCrust.value.copy(getColor(c.colorBlobCrust));
  u.uColorSeam.value.copy(getColor(c.colorBlobSeam));
  u.uCrust.value = c.blobCrust;
  u.uCrustGrow.value = c.blobCrustGrow;
  u.uCrackScale.value = c.blobCrackScale * g.noiseFrequency;
  u.uCrackWidth.value = c.blobCrackWidth;
  u.uSeamGlow.value = c.blobSeamGlow;
  u.uRim.value = c.blobRim;
  u.uRimPower.value = c.blobRimPower;
  u.uShade.value = c.blobShade;
  u.uAmbient.value = c.blobAmbient;
  u.uFlashGain.value = c.blobFlashGain;
  u.uGlow.value = c.blobGlow * g.glow;
  u.uOpacity.value = c.blobOpacity * g.opacity;
  u.uSoftFade.value = c.blobSoftFade;
  u.uGlobalGlow.value = g.glow;
}
