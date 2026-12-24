// One drop of the geyser's column on its way back down (the reference's GeyserDropMaterial.js): a
// lens with its hot spot on the far side, white with air where it tore off and clearing as it
// falls. The body of a Projectile: its per-drop inputs are the ones the Projectile gives every body.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import geyserDropWesl from "./geyser_drop.wesl?raw";

/** The drops' shape: `geometry` is the Projectile's merged bodies. Transparent, not writing depth
 * (a hundred drops sorting against one another punch holes in the ones behind), both faces. */
export function geyserDropShape(geometry: THREE.BufferGeometry): ShapeOptions {
  return {
    name: "GeyserDrop",
    source: geyserDropWesl,
    geometry,
    blend: "blend",
    readsDepth: true,
    depthWrite: false,
    doubleSided: true,
    uniforms: {
      uColorClear: new THREE.Color("#bfeef6"), uColorFroth: new THREE.Color("#ffffff"), uColorSpot: new THREE.Color("#eafcff"), uColorRim: new THREE.Color("#67d4e6"),
      uIor: 1.333, uSpot: 2.2, uSpotPower: 14, uRim: 0.9, uRimPower: 2.2, uFroth: 0.85, uFrothFade: 1.3, uAmbient: 0.35, uShade: 0.7, uFlashGain: 1.8,
      uGlow: 1.2, uOpacity: 1, uSoftFade: 0.18, uGlobalGlow: 1,
    },
  };
}

/** The four pickers and every shading control from the live settings. */
export function syncGeyserDrop(shape: Shape): void {
  const c = settings.geyser;
  const g = settings.global;
  const u = shape.u;
  u.uColorClear.value.copy(getColor(c.colorDropClear));
  u.uColorFroth.value.copy(getColor(c.colorDropFroth));
  u.uColorSpot.value.copy(getColor(c.colorDropSpot));
  u.uColorRim.value.copy(getColor(c.colorDropRim));
  u.uIor.value = Math.max(1.001, c.dropIor);
  u.uSpot.value = c.dropSpot;
  u.uSpotPower.value = c.dropSpotPower;
  u.uRim.value = c.dropRim * g.fresnel;
  u.uRimPower.value = c.dropRimPower;
  u.uFroth.value = c.dropFroth;
  u.uFrothFade.value = c.dropFrothFade;
  u.uAmbient.value = c.dropAmbient;
  u.uShade.value = c.dropShade;
  u.uFlashGain.value = c.dropFlashGain;
  u.uGlow.value = c.dropGlow * g.glow;
  u.uOpacity.value = c.dropOpacity * g.opacity;
  u.uSoftFade.value = c.dropSoftFade;
  u.uGlobalGlow.value = g.glow;
}
