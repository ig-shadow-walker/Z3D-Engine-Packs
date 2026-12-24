// Feathers (the reference's FeatherMaterial.js): each a strip bent into a cupped vane, whose
// whole fall (flutter or tumble, a gust, coming to rest) the shader works out from the cast's age.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { settings } from "../settings";
import type { ShapeOptions, Shape } from "../wesl";
import featherWesl from "./feather.wesl?raw";

/** `count` feathers: a 5 by 14 strip each, with four random numbers a feather in `fx0`. */
export function createFeatherGeometry(count: number): THREE.InstancedBufferGeometry {
  const plane = new THREE.PlaneGeometry(1, 1, 5, 14);
  const geometry = new THREE.InstancedBufferGeometry();
  geometry.setIndex(plane.getIndex());
  geometry.setAttribute("position", plane.getAttribute("position"));
  geometry.setAttribute("uv", plane.getAttribute("uv"));
  geometry.setAttribute("fx0", new THREE.InstancedBufferAttribute(new Float32Array(count * 4), 4).setUsage(THREE.DynamicDrawUsage));
  geometry.instanceCount = 0;
  return geometry;
}

export function featherShape(geometry: THREE.BufferGeometry): ShapeOptions {
  const v = () => new THREE.Color();
  return {
    name: "Feathers",
    source: featherWesl,
    geometry,
    blend: "blend",
    lit: true,
    uniforms: {
      uAge: 0, uFade: 1, uOrigin: new THREE.Vector3(), uRadius: 4, uCeiling: 5, uCeilingVary: 0.3, uStagger: 1, uFloor: 0, uWind: new THREE.Vector2(),
      uSize: 0.4, uSizeVary: 0.3, uVaneWidth: 0.2, uWidthBias: 1, uTaper: 1, uLeadFrac: 0.5, uQuill: 0.1, uCup: 0.2, uArch: 0.1, uBarb: 0.05, uBarbFreq: 8, uPivot: 0.4,
      uSink: 0.5, uLift: 0.5, uSwing: 1, uFlutterRate: 2, uFlutterVary: 0.3, uPitch: 0.6, uSpin: 0.5, uTumbleShare: 0.2, uTumbleRate: 5, uTumbleDrift: 0.4, uTumbleSink: 1, uTumbleBob: 0.1,
      uCatchGain: 0.3, uCatchWidth: 0.4, uCatchWindow: 3, uBirthFade: 0.4, uSettleTime: 0.4,
      uColorQuill: v(), uColorVane: v(), uColorTip: v(), uColorGlow: v(),
      uRachis: 1, uBarbLines: 0.3, uBarbCount: 30, uGrain: 0.2, uGrainScale: 6, uFresnel: 0.3, uFresnelPower: 3, uTranslucency: 0.5, uTranslucencyPower: 3, uGlow: 1, uOpacity: 1,
    },
  };
}

/** Writes the spell's settings and the cast's state into the feathers' shader. */
export function syncFeathers(shape: Shape, centre: THREE.Vector3, age: number, fade: number): void {
  const c = settings.featherfall;
  const g = settings.global;
  const u = shape.u;
  u.uAge.value = age;
  u.uFade.value = fade;
  u.uOrigin.value.copy(centre);
  u.uRadius.value = c.zoneRadius;
  u.uCeiling.value = c.ceiling;
  u.uCeilingVary.value = c.ceilingVary;
  u.uStagger.value = c.stagger;
  u.uFloor.value = c.floorHeight;
  u.uWind.value.set(c.windX, c.windZ);
  u.uSize.value = c.featherSize;
  u.uSizeVary.value = c.featherSizeVary;
  u.uVaneWidth.value = c.vaneWidth;
  u.uWidthBias.value = c.widthBias;
  u.uTaper.value = c.taper;
  u.uLeadFrac.value = c.leadFrac;
  u.uQuill.value = c.quill;
  u.uCup.value = c.cup;
  u.uArch.value = c.arch;
  u.uBarb.value = c.barb;
  u.uBarbFreq.value = c.barbFreq;
  u.uPivot.value = c.pivot;
  u.uSink.value = c.sink * g.speed;
  u.uLift.value = c.lift;
  u.uSwing.value = c.swing * g.speed;
  u.uFlutterRate.value = c.flutterRate;
  u.uFlutterVary.value = c.flutterVary;
  u.uPitch.value = c.pitch;
  u.uSpin.value = c.spin;
  u.uTumbleShare.value = c.tumbleShare;
  u.uTumbleRate.value = c.tumbleRate;
  u.uTumbleDrift.value = c.tumbleDrift * g.speed;
  u.uTumbleSink.value = c.tumbleSink * g.speed;
  u.uTumbleBob.value = c.tumbleBob;
  u.uCatchGain.value = c.catchGain;
  u.uCatchWidth.value = c.catchWidth;
  u.uCatchWindow.value = c.catchWindow;
  u.uBirthFade.value = c.birthFade;
  u.uSettleTime.value = c.settleTime;
  u.uColorQuill.value.copy(getColor(c.colorQuill));
  u.uColorVane.value.copy(getColor(c.colorVane));
  u.uColorTip.value.copy(getColor(c.colorTip));
  u.uColorGlow.value.copy(getColor(c.colorGlow));
  u.uRachis.value = c.rachis;
  u.uBarbLines.value = c.barbLines;
  u.uBarbCount.value = c.barbCount;
  u.uGrain.value = c.grain;
  u.uGrainScale.value = c.grainScale * g.noiseFrequency;
  u.uFresnel.value = c.fresnel;
  u.uFresnelPower.value = c.fresnelPower;
  u.uTranslucency.value = c.translucency;
  u.uTranslucencyPower.value = c.translucencyPower;
  u.uGlow.value = c.glow * g.glow;
  u.uOpacity.value = c.opacity * g.opacity;
}
