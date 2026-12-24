// Colours from the spells' settings ("#rrggbb"), kept so a frame makes none (utils/color.js).

import * as THREE from "three/webgpu";

const cache = new Map<string, THREE.Color>();

/** The colour for a hex string. Shared: don't change it. */
export function getColor(hex: string): THREE.Color {
  let c = cache.get(hex);
  if (!c) {
    c = new THREE.Color(hex);
    cache.set(hex, c);
  }
  return c;
}

export function copyColor(target: THREE.Color, hex: string): THREE.Color {
  return target.copy(getColor(hex));
}

export function makeColor(hex: string): THREE.Color {
  return getColor(hex).clone();
}

export function putColor(target: THREE.Color, value: string | THREE.Color | undefined, fallback: string | THREE.Color): THREE.Color {
  const v = value ?? fallback;
  return target.copy(typeof v === "string" ? getColor(v) : v);
}
