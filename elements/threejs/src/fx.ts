// What every effect shape's TSL shares (the three.js side of the engine's fx.wesl): the baked
// noise (the same fields the Z3D engine bakes: public/packs/elements/noise), the blackbody table,
// time, and turning an effect's brightness into light. Effect shapes are ordinary meshes with a
// node material from `shapeMaterial`, added to `fx.scene`.
//
// Sampling contract (Ultra Elements'): the noise textures repeat, one unit across; noise3 is a
// Perlin-Worley fbm in 0..1, worley3 an inverted Worley fbm, curl3 a divergence-free field around
// -1..1, blackbody(kelvin) a colour with luminance 1.

import * as THREE from "three/webgpu";
import { clamp, float, log, texture, texture3D, uniform, vec2 } from "three/tsl";
import { premultipliedBlend } from "./scene";

/** A TSL expression of any type. TSL's own types change between three.js releases and fight
 * mixed float/vector maths, so effect shaders pass expressions around as `Expr`. */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type Expr = any;
type Node = Expr;

/** How a shape is drawn over the scene (as the engine's FxBlend). */
export type FxBlend = "add" | "premultiplied" | "blend" | "opaque" | "refract";

function blackbodyTable(): Float32Array {
  const g = (x: number, mu: number, s1: number, s2: number) => {
    const t = (x - mu) / (x < mu ? s1 : s2);
    return Math.exp(-0.5 * t * t);
  };
  const out = new Float32Array(256 * 4);
  for (let i = 0; i < 256; i++) {
    const kelvin = 500 * Math.pow(40, (i + 0.5) / 256);
    let X = 0, Y = 0, Z = 0;
    for (let k = 0; k < 95; k++) {
      const l = 360 + k * 5;
      const b = 1 / (l ** 5 * (Math.exp(1.4387769e7 / (l * kelvin)) - 1));
      X += b * (1.056 * g(l, 599.8, 37.9, 31.0) + 0.362 * g(l, 442.0, 16.0, 26.7) - 0.065 * g(l, 501.1, 20.4, 26.2));
      Y += b * (0.821 * g(l, 568.8, 46.9, 40.5) + 0.286 * g(l, 530.9, 16.3, 31.1));
      Z += b * (1.217 * g(l, 437.0, 11.8, 36.0) + 0.681 * g(l, 459.0, 26.0, 13.8));
    }
    X /= Y;
    Z /= Y;
    const r = Math.max(0, 3.2404542 * X - 1.5371385 - 0.4985314 * Z);
    const gg = Math.max(0, -0.969266 * X + 1.8760108 + 0.041556 * Z);
    const b = Math.max(0, 0.0556434 * X - 0.2040259 + 1.0572252 * Z);
    const lum = 0.2126 * r + 0.7152 * gg + 0.0722 * b;
    out.set([r / lum, gg / lum, b / lum, 1], i * 4);
  }
  return out;
}

const TABLE = blackbodyTable();

/** A blackbody's colour at `kelvin` (linear, luminance 1), as the shaders' `blackbody()`. */
export function blackbodyRGB(kelvin: number, out = new THREE.Color()): THREE.Color {
  const u = Math.min(1, Math.max(0, Math.log(kelvin / 500) / Math.log(40)));
  const x = Math.min(255, Math.max(0, u * 256 - 0.5));
  const i = Math.min(254, Math.floor(x)), t = x - i, a = i * 4, b = a + 4;
  return out.setRGB(TABLE[a] + (TABLE[b] - TABLE[a]) * t, TABLE[a + 1] + (TABLE[b + 1] - TABLE[a + 1]) * t, TABLE[a + 2] + (TABLE[b + 2] - TABLE[a + 2]) * t, THREE.LinearSRGBColorSpace);
}

/** A repeating 3D RGBA8 texture (filled by `FxShared.load`). */
export function volume(size: number): THREE.Data3DTexture {
  const t = new THREE.Data3DTexture(new Uint8Array(size * size * size * 4).fill(128), size, size, size);
  t.format = THREE.RGBAFormat;
  t.type = THREE.UnsignedByteType;
  t.minFilter = t.magFilter = THREE.LinearFilter;
  t.wrapS = t.wrapT = t.wrapR = THREE.RepeatWrapping;
  t.unpackAlignment = 1;
  t.needsUpdate = true;
  return t;
}

/** The shared inputs of effect shaders. */
export class FxShared {
  /** Seconds of game time (wrapping at an hour). */
  readonly time = uniform(0);
  readonly noiseTexture: THREE.Data3DTexture;
  readonly curlTexture = volume(64);
  readonly blackbodyTexture: THREE.DataTexture;

  constructor(
    /** How bright effects are (the pool's brightness, `elements.brightness`). */
    readonly gain: THREE.UniformNode<"float", number>,
    /** The noise texture to fill (the particle pool's, which its media puffs sample). */
    noise: THREE.Data3DTexture = volume(64),
  ) {
    this.noiseTexture = noise;
    const t = new THREE.DataTexture(TABLE, 256, 1, THREE.RGBAFormat, THREE.FloatType);
    t.minFilter = t.magFilter = THREE.LinearFilter;
    t.needsUpdate = true;
    this.blackbodyTexture = t;
  }

  /** Loads the baked noise (64³ noise and curl, RGBA8). */
  async load(base: string): Promise<void> {
    const get = async (name: string, into: THREE.Data3DTexture) => {
      const response = await fetch(`${base}noise/${name}`);
      if (!response.ok) throw new Error(`Couldn't load ${base}noise/${name} (${response.status}).`);
      (into.image as { data: Uint8Array }).data = new Uint8Array(await response.arrayBuffer());
      into.needsUpdate = true;
    };
    await Promise.all([get("noise64.bin", this.noiseTexture), get("curl64.bin", this.curlTexture)]);
  }

  noise3v(p: Node): Node {
    return texture3D(this.noiseTexture, p, float(0));
  }
  noise3(p: Node): Node {
    return this.noise3v(p).r;
  }
  worley3(p: Node): Node {
    return this.noise3v(p).g;
  }
  curl3(p: Node): Node {
    return texture3D(this.curlTexture, p, float(0)).rgb.mul(2).sub(1);
  }
  fbm3(p: Node): Node {
    return this.noise3(p).mul(0.7).add(this.noise3(p.mul(2.63).add(0.37)).mul(0.3));
  }
  blackbody(kelvin: Node): Node {
    const u = clamp(log(kelvin.div(500)).div(Math.log(40)), 0, 1);
    return texture(this.blackbodyTexture, vec2(u, 0.5)).rgb;
  }
  /** An effect's colour in the original's units, as light in the scene. */
  emit(c: Node): Node {
    return c.mul(this.gain);
  }
}

/** A node material for an effect shape: `color` is its output (premultiplied for
 * "premultiplied" and "refract"; rgb only for "add" and "opaque"). */
export function shapeMaterial(blend: FxBlend, color: Node, options: { doubleSided?: boolean; depthTest?: boolean } = {}): THREE.MeshBasicNodeMaterial {
  const m = new THREE.MeshBasicNodeMaterial();
  m.colorNode = color;
  m.side = options.doubleSided === false ? THREE.FrontSide : THREE.DoubleSide;
  m.depthTest = options.depthTest ?? true;
  m.toneMapped = true;
  m.fog = false;
  m.lights = false;
  switch (blend) {
    case "add":
      m.transparent = true;
      m.depthWrite = false;
      m.blending = THREE.AdditiveBlending;
      break;
    case "premultiplied":
    case "refract":
      // One plus (1 - alpha): colour already multiplied by coverage, added glow kept where the
      // coverage is 0 (three's premultipliedAlpha would multiply rgb by alpha again).
      premultipliedBlend(m);
      break;
    case "blend":
      m.transparent = true;
      m.depthWrite = false;
      break;
    case "opaque":
      break;
  }
  return m;
}

