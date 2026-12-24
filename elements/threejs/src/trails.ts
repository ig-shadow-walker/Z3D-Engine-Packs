// Ribbons for three.js games (the engine's vfx::trails; after Ultra Elements' Ribbons.js):
//
// - Trails follow a moving point (comet tails, missiles, thrown rocks): 64 trails of 48 points,
//   drawn each frame as camera-facing strips - a thin hot core, a wide glow round it, and (when a
//   trail has `distortion`) a heat shimmer bending the scene behind.
// - Analytic ribbons have their whole centreline computed in the vertex shader from t and four
//   vec4s per ribbon (auroras, tendrils, orbiting streaks), from a spell's own TSL `path`.
//
//   const t = fx.trails.acquire();            // null when all 64 are live
//   if (t) { t.width = 0.08; t.color.set(1, 0.5, 0.2); }
//   t?.push(pos);                             // every frame
//   t?.release();                             // fades over fadeTime
//
//   const tendrils = fx.trails.ribbons({ name: "Tendrils", max: 18, segments: 40,
//     path: (t, r) => vec4(r.p0.xyz.add(vec3(0, t.mul(r.p1.x), 0)), r.p1.w.mul(t.oneMinus())) });
//   const h = tendrils.acquire();             // { p0..p3: Vector4, color, intensity, release() }
//
// Strips are never drawn thinner than 1.5 pixels (the width they lack comes back as intensity,
// `aa`). Distortion amounts are metres of apparent displacement at the strip's depth.

import * as THREE from "three/webgpu";
import {
  attribute, cameraPosition, cameraProjectionMatrix, cameraViewMatrix, clamp, cross, dot, exp, float, length, max, normalize, screenSize,
  screenUV, select, uniform, varying, vec2, vec3, vec4, viewportSharedTexture,
} from "three/tsl";
import { shapeMaterial, type Expr, type FxShared } from "./fx";

export const MAX_TRAILS = 64;
export const POINTS = 48;

/** The camera's projection y scale (projectionMatrix[1][1]), set each frame. */
const projY = uniform(1);

/** Pixels per metre at view depth 1. */
export function pxPerMetre(): Expr {
  return screenSize.y.mul(0.5).mul(projY);
}

/** [world half width to expand by, aa (true width / drawn width)]. */
export function wireHalfWidth(width: Expr, viewZ: Expr): [Expr, Expr] {
  const px = width.mul(pxPerMetre()).div(max(viewZ, 1e-3));
  const clamped = max(px, 1.5);
  return [width.mul(0.5).mul(clamped).div(max(px, 1e-6)), px.div(clamped)];
}

/** The unit side vector of a strip through p with tangent t, facing the camera. */
export function stripSide(p: Expr, t: Expr): Expr {
  const s = cross(t, p.sub(cameraPosition));
  return select(length(s).greaterThan(1e-7), normalize(s), vec3(1, 0, 0));
}

export function viewDepth(p: Expr): Expr {
  return cameraViewMatrix.mul(vec4(p, 1)).z.negate();
}

/** The screen offset (fraction of the screen, y up) of 1 m of apparent displacement along dir at p. */
export function distortPerMetre(p: Expr, dir: Expr, viewZ: Expr): Expr {
  const vp = cameraProjectionMatrix.mul(cameraViewMatrix);
  const a = vp.mul(vec4(p, 1));
  const b = vp.mul(vec4(p.add(dir.mul(viewZ).mul(0.01)), 1));
  const px = b.xy.div(b.w).sub(a.xy.div(a.w)).mul(screenSize);
  const d = select(dot(px, px).greaterThan(1e-12), normalize(px), vec2(1, 0));
  const h = projY.mul(0.5).div(max(viewZ, 1e-3));
  return d.mul(vec2(h.mul(screenSize.y).div(screenSize.x), h));
}

export function clipOf(p: Expr): Expr {
  return cameraProjectionMatrix.mul(cameraViewMatrix).mul(vec4(p, 1));
}

/** The scene behind, shifted by `offset` (a fraction of the screen, y up), premultiplied: for
 * "refract" materials. Coverage is none where nothing moves, so the strip's edges never show. */
export function refractScene(offset: Expr): Expr {
  const alpha = clamp(length(offset.mul(screenSize)).mul(3), 0, 1);
  const c = viewportSharedTexture(screenUV.add(vec2(offset.x, offset.y.negate()))).rgb;
  return vec4(c.mul(alpha), alpha);
}

/** One trail. Its look resets on acquire and may change every frame. */
export class Trail {
  width = 0.06;
  intensity = 4;
  glow = 6;
  glowIntensity = 0.3;
  distortion = 0;
  taper = 1;
  fadeTime = 0.4;
  spacing = 0.08;
  readonly color = new THREE.Color(1, 1, 1);
  active = false;
  released = false;
  head = 0;
  count = 0;
  lastPush = 0;
  readonly last = new THREE.Vector3();
  /** xyz: position, w: when pushed. */
  readonly points = new Float32Array(POINTS * 4);

  constructor(private readonly owner: Trails) {}

  reset(): void {
    Object.assign(this, { width: 0.06, intensity: 4, glow: 6, glowIntensity: 0.3, distortion: 0, taper: 1, fadeTime: 0.4, spacing: 0.08 });
    this.color.setRGB(1, 1, 1);
    this.active = true;
    this.released = false;
    this.head = this.count = 0;
  }

  /** Moves the head to p; a new point is kept once it's `spacing` from the last. */
  push(p: THREE.Vector3): void {
    if (this.released) return;
    if (this.count > 0 && this.last.distanceToSquared(p) >= this.spacing * this.spacing) {
      this.head = (this.head + 1) % POINTS;
      this.count = Math.min(this.count + 1, POINTS);
      this.last.copy(p);
    } else if (this.count === 0) {
      this.count = 1;
      this.last.copy(p);
    }
    this.points.set([p.x, p.y, p.z, this.owner.time], this.head * 4);
    this.lastPush = this.owner.time;
  }

  /** Lets it go: it fades over fadeTime, then its slot is free. */
  release(): void {
    this.released = true;
  }

  /** Its i-th point from the head (0: the newest): [x, y, z, time pushed]. */
  point(i: number): number[] {
    const o = ((this.head - i + POINTS) % POINTS) * 4;
    return [this.points[o], this.points[o + 1], this.points[o + 2], this.points[o + 3]];
  }
}

/** What a ribbon's shade functions get (varyings): uv (x along 0..1, y across -1..1), depth, the
 * thin-wire intensity, screen distortion per metre, the ribbon's four vec4s and colour. */
export interface RibbonFrag {
  uv: Expr;
  viewZ: Expr;
  aa: Expr;
  dist: Expr;
  p0: Expr;
  p1: Expr;
  p2: Expr;
  p3: Expr;
  color: Expr;
}

/** A set of analytic ribbons to make. */
export interface RibbonsDesc {
  name: string;
  /** How many can be live (16). */
  max?: number;
  /** Segments along each (64). */
  segments?: number;
  /** The centreline at t (0..1): a vec4 with the point in xyz and the width in w. */
  path: (t: Expr, r: { p0: Expr; p1: Expr; p2: Expr; p3: Expr }) => Expr;
  /** Added light (default: a soft core in the ribbon's colour); null: none. */
  emission?: ((r: RibbonFrag) => Expr) | null;
  /** Blended colour: a premultiplied vec4. */
  media?: (r: RibbonFrag) => Expr;
  /** Heat shimmer: signed metres along the +uv.y side (odd in uv.y pushes the scene apart). */
  distortion?: (r: RibbonFrag) => Expr;
}

export interface Ribbon {
  readonly p0: THREE.Vector4;
  readonly p1: THREE.Vector4;
  readonly p2: THREE.Vector4;
  readonly p3: THREE.Vector4;
  readonly color: THREE.Color;
  intensity: number;
  active: boolean;
  release(): void;
}

function stripIndices(index: Uint32Array, at: number, base: number, segments: number): number {
  for (let i = 0; i < segments; i++) {
    const a = base + i * 2;
    index.set([a, a + 1, a + 2, a + 1, a + 3, a + 2], at);
    at += 6;
  }
  return at;
}

function dynamic(geo: THREE.BufferGeometry, name: string, count: number, size: number): THREE.BufferAttribute {
  const a = new THREE.BufferAttribute(new Float32Array(count * size), size);
  a.setUsage(THREE.DynamicDrawUsage);
  geo.setAttribute(name, a);
  return a;
}

/** A set of analytic ribbons sharing a path. */
export class AnalyticRibbons {
  readonly ribbons: Ribbon[];
  readonly meshes: THREE.Mesh[] = [];
  private readonly geometry = new THREE.BufferGeometry();
  private readonly attrs: THREE.BufferAttribute[];
  private readonly segments: number;

  constructor(scene: THREE.Scene, shared: FxShared, desc: RibbonsDesc) {
    const max = desc.max ?? 16;
    const segments = (this.segments = Math.max(1, desc.segments ?? 64));
    const verts = max * (segments + 1) * 2;
    const geo = this.geometry;
    this.attrs = [dynamic(geo, "position", verts, 3), dynamic(geo, "uv", verts, 2), ...["aP0", "aP1", "aP2", "aP3", "aColor"].map((n) => dynamic(geo, n, verts, 4))];
    geo.setIndex(new THREE.BufferAttribute(new Uint32Array(max * segments * 6), 1));
    geo.setDrawRange(0, 0);
    this.ribbons = Array.from({ length: max }, () => ({
      p0: new THREE.Vector4(), p1: new THREE.Vector4(), p2: new THREE.Vector4(), p3: new THREE.Vector4(),
      color: new THREE.Color(1, 1, 1), intensity: 1, active: false,
      release() { this.active = false; },
    }));

    const uvA: Expr = attribute("uv", "vec2");
    const r: { p0: Expr; p1: Expr; p2: Expr; p3: Expr } = { p0: attribute("aP0", "vec4"), p1: attribute("aP1", "vec4"), p2: attribute("aP2", "vec4"), p3: attribute("aP3", "vec4") };
    const colorA: Expr = attribute("aColor", "vec4");
    const t: Expr = uvA.x;
    const h = 0.5 / segments;
    const c = desc.path(t, r);
    const tangent = desc.path(t.add(h).min(1), r).xyz.sub(desc.path(t.sub(h).max(0), r).xyz);
    const p = c.xyz;
    const side = stripSide(p, tangent);
    const viewZ = viewDepth(p);
    const [hw, aa] = wireHalfWidth(c.w, viewZ);
    const clip = select(colorA.w.greaterThan(0), clipOf(p.add(side.mul(uvA.y).mul(hw))), vec4(2, 2, 2, 1));
    const frag: RibbonFrag = {
      uv: varying(uvA), viewZ: varying(viewZ), aa: varying(aa), dist: varying(distortPerMetre(p, side, viewZ)),
      p0: varying(r.p0), p1: varying(r.p1), p2: varying(r.p2), p3: varying(r.p3), color: varying(colorA.xyz),
    };
    const add = (blend: "add" | "premultiplied" | "refract", color: Expr, label: string) => {
      const m = shapeMaterial(blend, color);
      m.vertexNode = clip;
      const mesh = new THREE.Mesh(geo, m);
      mesh.name = `${desc.name} (${label})`;
      mesh.frustumCulled = false;
      mesh.visible = false;
      scene.add(mesh);
      this.meshes.push(mesh);
    };
    if (desc.media) add("premultiplied", desc.media(frag), "media");
    const emission = desc.emission === undefined ? (f: RibbonFrag) => {
      const v = float(1).sub(f.uv.y.mul(f.uv.y));
      return f.color.mul(v).mul(v).mul(f.aa);
    } : desc.emission;
    if (emission) add("add", vec4(shared.emit(emission(frag)), 1), "emission");
    if (desc.distortion) add("refract", refractScene(frag.dist.mul(desc.distortion(frag))), "distortion");
  }

  /** A free ribbon (reset: white, intensity 1, zeros); null when all are live. */
  acquire(): Ribbon | null {
    for (const r of this.ribbons) {
      if (r.active) continue;
      r.active = true;
      r.intensity = 1;
      r.color.setRGB(1, 1, 1);
      r.p0.set(0, 0, 0, 0);
      r.p1.set(0, 0, 0, 0);
      r.p2.set(0, 0, 0, 0);
      r.p3.set(0, 0, 0, 0);
      return r;
    }
    return null;
  }

  update(): void {
    const [pos, uv, a0, a1, a2, a3, ac] = this.attrs.map((a) => a.array as Float32Array);
    const index = this.geometry.index!.array as Uint32Array;
    const per = (this.segments + 1) * 2;
    let n = 0, at = 0;
    for (const r of this.ribbons) {
      if (!r.active || r.intensity <= 0) continue;
      const base = n * per;
      for (let i = 0; i <= this.segments; i++) {
        for (let s = 0; s < 2; s++) {
          const v = base + i * 2 + s;
          pos.set([r.p0.x, r.p0.y, r.p0.z], v * 3);
          uv.set([i / this.segments, s ? 1 : -1], v * 2);
          a0.set([r.p0.x, r.p0.y, r.p0.z, r.p0.w], v * 4);
          a1.set([r.p1.x, r.p1.y, r.p1.z, r.p1.w], v * 4);
          a2.set([r.p2.x, r.p2.y, r.p2.z, r.p2.w], v * 4);
          a3.set([r.p3.x, r.p3.y, r.p3.z, r.p3.w], v * 4);
          ac.set([r.color.r * r.intensity, r.color.g * r.intensity, r.color.b * r.intensity, 1], v * 4);
        }
      }
      at = stripIndices(index, at, base, this.segments);
      n++;
    }
    for (const a of this.attrs) a.needsUpdate = n > 0;
    this.geometry.index!.needsUpdate = n > 0;
    this.geometry.setDrawRange(0, at);
    for (const m of this.meshes) m.visible = n > 0;
  }
}

/** Every trail and set of analytic ribbons. */
export class Trails {
  time = 0;
  readonly trails: Trail[];
  private readonly sets: AnalyticRibbons[] = [];
  private readonly geometry = new THREE.BufferGeometry();
  private readonly attrs: THREE.BufferAttribute[];
  private readonly core: THREE.Mesh;
  private readonly glow: THREE.Mesh;
  private readonly shimmer: THREE.Mesh;

  constructor(
    readonly scene: THREE.Scene,
    readonly shared: FxShared,
  ) {
    this.trails = Array.from({ length: MAX_TRAILS }, () => new Trail(this));
    const verts = MAX_TRAILS * POINTS * 2;
    const geo = this.geometry;
    this.attrs = [dynamic(geo, "position", verts, 3), dynamic(geo, "uv", verts, 2), dynamic(geo, "aShape", verts, 4), dynamic(geo, "aColor", verts, 4), dynamic(geo, "aLook", verts, 4)];
    geo.setIndex(new THREE.BufferAttribute(new Uint32Array(MAX_TRAILS * (POINTS - 1) * 6), 1));
    geo.setDrawRange(0, 0);

    const p: Expr = attribute("position", "vec3");
    const uvA: Expr = attribute("uv", "vec2");
    const shape: Expr = attribute("aShape", "vec4");
    const col: Expr = attribute("aColor", "vec4");
    const look: Expr = attribute("aLook", "vec4");
    const viewZ = viewDepth(p);
    const side = stripSide(p, shape.xyz);
    const across: Expr = varying(uvA.y);

    // The core: a thin hot strip.
    const [coreW, coreAA] = wireHalfWidth(shape.w, viewZ);
    const coreColor: Expr = varying(col.xyz.mul(look.x).mul(coreAA));
    const v = float(1).sub(across.mul(across));
    const core = shapeMaterial("add", vec4(shared.emit(coreColor.mul(v).mul(v)), 1));
    core.vertexNode = clipOf(p.add(side.mul(uvA.y).mul(coreW)));

    // The glow: wide, gaussian across, faded in over the first two points.
    const cap = look.z;
    const [glowW, glowAA] = wireHalfWidth(shape.w.mul(look.y).mul(cap.mul(0.6).add(0.4)), viewZ);
    const glowClip = clipOf(p.add(side.mul(uvA.y).mul(glowW)));
    const glowColor: Expr = varying(col.xyz.mul(col.w).mul(look.x).mul(glowAA).mul(cap));
    const g = max(exp(across.mul(across).mul(-4)).sub(0.0183), 0);
    const glow = shapeMaterial("add", vec4(shared.emit(glowColor.mul(g)), 1));
    glow.vertexNode = glowClip;

    // The shimmer: a derivative-of-gaussian lens across the strip.
    const dist: Expr = varying(distortPerMetre(p, side, viewZ).mul(look.w).mul(look.x));
    const shimmer = shapeMaterial("refract", refractScene(dist.mul(across.mul(exp(across.mul(across).mul(-3))).mul(2.33))));
    shimmer.vertexNode = glowClip;

    const mesh = (m: THREE.Material, name: string) => {
      const x = new THREE.Mesh(geo, m);
      x.name = name;
      x.frustumCulled = false;
      x.visible = false;
      scene.add(x);
      return x;
    };
    this.core = mesh(core, "Trails (core)");
    this.glow = mesh(glow, "Trails (glow)");
    this.shimmer = mesh(shimmer, "Trails (shimmer)");
  }

  /** A trail with the default look; null when all 64 are live. */
  acquire(): Trail | null {
    const t = this.trails.find((t) => !t.active);
    if (!t) return null;
    t.reset();
    return t;
  }

  /** Makes a set of analytic ribbons (once, when a spell sets up). */
  ribbons(desc: RibbonsDesc): AnalyticRibbons {
    const set = new AnalyticRibbons(this.scene, this.shared, desc);
    this.sets.push(set);
    return set;
  }

  /** Each frame, after the spells (moves and draws). */
  update(dt: number, camera: THREE.Camera): void {
    this.time += dt;
    projY.value = camera.projectionMatrix.elements[5];
    const [pos, uv, shape, col, look] = this.attrs.map((a) => a.array as Float32Array);
    const index = this.geometry.index!.array as Uint32Array;
    let base = 0, at = 0, distorts = false;
    for (const t of this.trails) {
      if (!t.active) continue;
      if (t.released && this.time - t.lastPush > t.fadeTime) {
        t.active = false;
        continue;
      }
      const n = t.count;
      if (n < 2) continue;
      distorts ||= t.distortion > 0;
      for (let i = 0; i < n; i++) {
        const c = t.point(i);
        const a = t.point(Math.max(i - 1, 0));
        const b = t.point(Math.min(i + 1, n - 1));
        const u = i / (n - 1);
        const fade = Math.min(1, Math.max(0, 1 - (this.time - c[3]) / Math.max(t.fadeTime, 1e-3)));
        const width = t.width * (1 - u * t.taper);
        const k = Math.min(1, Math.max(0, i / 2));
        const cap = k * k * (3 - 2 * k);
        for (let s = 0; s < 2; s++) {
          const v = base + i * 2 + s;
          pos.set([c[0], c[1], c[2]], v * 3);
          uv.set([u, s ? 1 : -1], v * 2);
          shape.set([a[0] - b[0], a[1] - b[1], a[2] - b[2], width], v * 4);
          col.set([t.color.r * t.intensity, t.color.g * t.intensity, t.color.b * t.intensity, t.glowIntensity], v * 4);
          look.set([fade * fade, t.glow, cap, t.distortion], v * 4);
        }
      }
      at = stripIndices(index, at, base, n - 1);
      base += n * 2;
    }
    for (const a of this.attrs) a.needsUpdate = at > 0;
    this.geometry.index!.needsUpdate = at > 0;
    this.geometry.setDrawRange(0, at);
    this.core.visible = this.glow.visible = at > 0;
    this.shimmer.visible = at > 0 && distorts;
    for (const set of this.sets) set.update();
  }
}
