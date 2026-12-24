// Sunspear's javelin (the reference's SunspearMaterial.js): one additive pass over a faceted
// spindle, bright and pointed. The body of a Projectile.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import sunspearWesl from "./sunspear.wesl?raw";

/** The javelin's shape: `geometry` is the Projectile's merged bodies. */
export function sunspearShape(geometry: THREE.BufferGeometry): ShapeOptions {
  return {
    name: "Sunspear:spear",
    source: sunspearWesl,
    geometry,
    blend: "add",
    readsDepth: true,
    // The spindle is thin enough that its far side shows all the time.
    doubleSided: true,
    uniforms: {
      uColorCore: new THREE.Color("#ffffff"), uColorFire: new THREE.Color("#ffe07a"), uColorEdge: new THREE.Color("#ff9a1f"),
      uCore: 0.34, uFalloff: 2.2, uHead: 0.62, uHeadGain: 2.4, uFresnel: 1.5, uFresnelPower: 2.0,
      uNoise: 0.55, uNoiseScale: 4.5, uNoiseSpeed: 2.6, uGlow: 3.2, uOpacity: 1, uSoft: 0.4, uFade: 1, uGlobalGlow: 1,
      // The body's long axis in the world, and its stretch along it: the reference turns the
      // normal by the instance matrix itself (scale included), which leans it towards the axis.
      uAxis: new THREE.Vector3(0, 1, 0), uStretch: 5.2,
    },
  };
}

/** Every shading control from the live settings. `fade`: 1 while the spear is in the air, 0
 * once it has landed. `axis`: the body's long axis in the world (its +Y turned as the Projectile
 * turns it). */
export function syncSunspear(shape: Shape, fade: number, axis: THREE.Vector3): void {
  const c = settings.sunspear;
  const g = settings.global;
  const u = shape.u;

  u.uColorCore.value.copy(getColor(c.colorSpearCore));
  u.uColorFire.value.copy(getColor(c.colorSpearFire));
  u.uColorEdge.value.copy(getColor(c.colorSpearEdge));

  u.uCore.value = Math.max(0.01, c.spearCore);
  u.uFalloff.value = c.spearFalloff;
  u.uHead.value = c.spearHead;
  u.uHeadGain.value = c.spearHeadGain;
  u.uFresnel.value = c.spearFresnel * g.fresnel;
  u.uFresnelPower.value = c.spearFresnelPower;
  u.uNoise.value = c.spearNoise * g.noiseStrength;
  u.uNoiseScale.value = c.spearNoiseScale * g.noiseFrequency;
  u.uNoiseSpeed.value = c.spearNoiseSpeed * g.noiseSpeed;
  u.uGlow.value = c.spearGlow * g.glow;
  u.uOpacity.value = c.spearOpacity * g.opacity;
  u.uSoft.value = c.spearSoftFade;
  u.uFade.value = fade;
  u.uGlobalGlow.value = g.glow;
  u.uAxis.value.copy(axis);
  u.uStretch.value = Math.max(0.01, c.spearStretch);
}
