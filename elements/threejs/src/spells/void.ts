// Void: Singularity and Rift (three.js), after Ultra Elements' void.js; the Z3D engine's version is
// spells/void.rs, with the same file (void.spell.toml).
//
// Singularity: the charge drains the light round the focus and a horizon forms inside it, its disk
// igniting; it drifts out wobbling, traced by the lens (fx.lens): the shadow, the banded Kepler disk
// arching over it, the Einstein ring. Matter streams in under its attractor; six dark tendrils;
// corruption seeps along the floor. It implodes for 0.3 s, then lets go: a photographic-negative
// shell, the disk blown out as a white-hot ring, a shock shell, sparks, smoke, distortion rings.
// Rift: a jagged tear (TSL below) with the scene round it sheared and shattered, a burning edge,
// a funnel of wall narrowing to stars inside; rocks and dust dragged in; it zips shut.

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import type { Bolt } from "../bolts";
import { blackbodyRGB, type Expr } from "../fx";
import type { Pattern } from "../ground";
import type { EffectLight } from "../lights";
import { Emitter, type Force, type ParticlePool } from "../pool";
import { premultipliedBlend, sceneColor, sceneViewZ } from "../scene";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import type { AnalyticRibbons, Ribbon, RibbonFrag } from "../trails";

const {
  abs, cameraPosition, cameraProjectionMatrix, cameraViewMatrix, clamp, cos, cross, dot, exp, float, floor, fract, Fn, fwidth, If, int, Loop, Break, Continue,
  length, max, min, mix, normalize, positionWorld, pow, screenUV, select, sin, smoothstep, step, uniform, vec2, vec3, vec4, Discard,
} = TSL as Expr;

const MAX_VOIDS = 2;
const TENDRILS = 8;
// The hole's scale: shadow radius (m) at size 1, b_c = 3 sqrt(3) / 2 r_s, Einstein ring over
// shadow, the disk's outer edge (r_s), the disk's emission scale.
const SHADOW = 0.34, B_CRIT = 2.598, EINSTEIN = 2.0, DISK_OUT = 13, DISK_I = 10;
// The rift's half height, half width (size 1) and metres per repeat of its torn edge.
const RIFT_H = 1.7, RIFT_W = 0.5, JAG_M = 12;
const FUNNEL = 10, STARS = 3;
const UP = new THREE.Vector3(0, 1, 0);

const smooth = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
const seeded = (seed: number, k: number) => ((Math.imul(seed, 2654435761) ^ Math.imul(k, 40503)) >>> 0) % 1000;

interface P {
  size: number;
  speed: number;
  gravity: number;
  lensing: number;
  disk: number;
  temperature: number;
  beaming: number;
  tendrils: number;
  corruption: number;
  collapse: number;
  hold: number;
  tint: THREE.Color;
  edge: THREE.Color;
}

function read(s: Table): P {
  return {
    size: number(s, "size", 1),
    speed: number(s, "speed", 6),
    gravity: number(s, "gravity", 1),
    lensing: number(s, "lensing", 1),
    disk: number(s, "disk", 1),
    temperature: number(s, "temperature", 4800),
    beaming: number(s, "beaming", 0.35),
    tendrils: number(s, "tendrils", 1),
    corruption: number(s, "corruption", 1),
    collapse: number(s, "collapse", 1),
    hold: number(s, "hold", 2.6),
    tint: colour(s, "tint", "#ffffff"),
    edge: colour(s, "edge", "#9a4dff"),
  };
}

const diskColor = (p: P, k: number, out = new THREE.Color()) => blackbodyRGB(p.temperature * 0.85 * k, out).multiply(p.tint);

// --- TSL ---------------------------------------------------------------------------------------

const hash12 = (p: Expr): Expr => {
  const a = fract(vec3(p.x, p.y, p.x).mul(0.1031)).toVar();
  a.addAssign(dot(a, a.yzx.add(33.33)));
  return fract(a.x.add(a.y).mul(a.z));
};

/** A world point on the screen, 0..1 with y down (as screenUV). */
const worldToUV = (p: Expr): Expr => {
  const c = cameraProjectionMatrix.mul(cameraViewMatrix).mul(vec4(p, 1));
  const n = c.xy.div(c.w);
  return vec2(n.x.mul(0.5).add(0.5), float(0.5).sub(n.y.mul(0.5)));
};
const viewZ = (p: Expr): Expr => cameraViewMatrix.mul(vec4(p, 1)).z.negate();

/** One octave of the torn edge: random values per segment joined by straight lines. */
const oct = (t: Expr, segs: number, salt: number): Expr => {
  const x = t.mul(segs);
  const i = floor(x);
  const f = x.sub(i);
  const i0 = i.sub(floor(i.div(segs)).mul(segs));
  const i1p = i0.add(1);
  const i1 = i1p.sub(floor(i1p.div(segs)).mul(segs));
  return mix(hash12(vec2(i0, salt)), hash12(vec2(i1, salt)), f);
};

/** r: centre line, g and b: left and right edge, a: edge burn (the original's jag texture). */
const jag = (x: Expr): Expr => {
  const t = fract(x);
  return vec4(
    oct(t, 22, 1).mul(0.62).add(oct(t, 70, 2).mul(0.27)).add(oct(t, 220, 3).mul(0.11)),
    oct(t, 30, 4).mul(0.5).add(oct(t, 90, 5).mul(0.32)).add(oct(t, 270, 6).mul(0.18)),
    oct(t, 26, 7).mul(0.5).add(oct(t, 84, 8).mul(0.32)).add(oct(t, 250, 9).mul(0.18)),
    oct(t, 40, 10).mul(0.55).add(oct(t, 170, 11).mul(0.45)),
  );
};

/** The rift's material (the original's RIFT_FRAG, as void_rift.wesl). */
function riftMaterial(fx: Fx, U: Expr[]): THREE.MeshBasicNodeMaterial {
  const sh = fx.shared;
  const time = sh.time;
  // u0: centre, open; u1: right, half height; u2: up, half width; u3: towards camera, seed;
  // u4: reach, shear, flare; u5: rim; u6: hot edge.
  const tear = (q: Expr, grow: Expr | number): Expr => {
    const h = U[1].w.mul(U[4].x);
    const y = q.y.div(max(h, 1e-3));
    const o = jag(q.y.div(JAG_M).add(U[3].w));
    const cx = o.x.sub(0.5).mul(0.62);
    const env = pow(max(float(1).sub(y.mul(y)), 0), 0.6).mul(float(1).add(sin(y.mul(2.3).add(U[3].w.mul(40))).mul(0.3)));
    const w = U[2].w.mul(U[0].w).mul(grow).mul(env);
    const d = max(cx.sub(w.mul(o.y.mul(1.3).add(0.35))).sub(q.x), q.x.sub(cx).sub(w.mul(o.z.mul(1.3).add(0.35))));
    return vec3(d.add(max(abs(y).sub(1), 0).mul(h)), cx, o.w);
  };
  const color = Fn(() => {
    const c = U[0].xyz, rr = U[1].xyz, up = U[2].xyz, n = U[3].xyz;
    const seed = U[3].w.mul(50);
    const shear = U[4].y, flare = U[4].z;
    const rim = U[5].xyz, hot = U[6].xyz;
    const w = positionWorld;
    const q = vec2(dot(w.sub(c), rr), dot(w.sub(c), up)).toVar();
    const tr = tear(q, 1);
    const d = tr.x, cx = tr.y, burn = tr.z;
    If(d.greaterThan(1.9), () => {
      Discard();
    });
    const px = max(max(fwidth(q.x), fwidth(q.y)), 1e-5);
    const inside = float(1).sub(smoothstep(px.negate(), px, d));
    const dOut = max(d, 0);
    const near = exp(dOut.div(-0.2));
    const col = vec3(0).toVar();
    const glow = vec3(0).toVar();
    If(inside.lessThan(1), () => {
      // Space pushed aside and slid past itself, opposite ways on each side of the tear ...
      const side = select(q.x.lessThan(cx), float(-1), float(1));
      const fall = exp(dOut.div(-0.5)).mul(float(1).sub(smoothstep(1.0, 1.9, dOut)));
      const off = vec2(side.negate().mul(0.3), side.mul(0.5).add(sin(time.mul(1.7).add(q.y.mul(2))).mul(0.05))).mul(fall.mul(shear)).toVar();
      // ... and close in it has shattered like glass: each shard looks somewhere else.
      const g = q.mul(2.7).add(seed);
      const ig = floor(g);
      const id = vec2(0).toVar(), id2 = vec2(0).toVar();
      const f1 = float(9).toVar(), f2 = float(9).toVar();
      for (let y = -1; y <= 1; y++) {
        for (let x = -1; x <= 1; x++) {
          const cc = ig.add(vec2(x, y));
          const hh = vec2(hash12(cc), hash12(cc.add(19.7)));
          const l = length(g.sub(cc).sub(hh));
          If(l.lessThan(f1), () => {
            f2.assign(f1);
            f1.assign(l);
            id2.assign(id);
            id.assign(hh);
          }).ElseIf(l.lessThan(f2), () => {
            f2.assign(l);
            id2.assign(hh);
          });
        }
      }
      off.addAssign(id.sub(0.5).mul(exp(dOut.div(-0.38)).mul(0.42).mul(shear)));
      const uv0 = screenUV;
      const duv = worldToUV(w.add(rr.mul(off.x)).add(up.mul(off.y))).sub(uv0).toVar();
      // A lookup landing on something in front of the tear falls back to straight through.
      const zs = viewZ(w);
      duv.mulAssign(smoothstep(zs.sub(0.3), zs.add(0.3), sceneViewZ(clamp(uv0.add(duv), 0, 1))));
      const ca = near.mul(0.05).add(0.012);
      const at = (k: Expr) => sceneColor(clamp(uv0.add(duv.mul(k)), 0, 1));
      col.assign(vec3(at(ca.add(1)).x, at(float(1)).y, at(float(1).sub(ca)).z));
      col.mulAssign(float(1).sub(min(near.mul(0.6).mul(shear), 0.8)));
      const crack = float(1).sub(smoothstep(0, max(px.mul(2), 0.035), f2.sub(f1))).mul(exp(dOut.div(-0.16))).mul(step(0.3, id.x.mul(id2.y).add(id2.x.mul(id.y))));
      glow.addAssign(rim.mul(crack.mul(burn.mul(burn).mul(0.8).add(0.08)).mul(flare).mul(min(shear.mul(2), 1))));
    });
    If(inside.greaterThan(0), () => {
      // Inside: a funnel of burning wall closing on a throat, then stars at their own depths.
      const rd = normalize(w.sub(cameraPosition));
      const rp = vec3(dot(rd, rr), dot(rd, up), max(dot(rd, n).negate(), 0.3));
      const sl = rp.xy.div(rp.z);
      const zPrev = float(0).toVar(), dPrev = min(d, -1e-3).toVar();
      const hit = float(0).toVar();
      const wall = vec3(0).toVar();
      Loop({ start: int(1), end: int(FUNNEL + 1), type: "int", condition: "<" }, ({ i }: Expr) => {
        const f = float(i).div(FUNNEL);
        const z = f.mul(f).mul(2.4);
        const p = q.add(sl.mul(z));
        const dd = tear(p, mix(1, 0.3, float(1).sub(exp(z.div(-0.9))))).x;
        If(dd.greaterThan(0), () => {
          const zh = mix(zPrev, z, clamp(dPrev.negate().div(dd.sub(dPrev)), 0, 1));
          const ph = q.add(sl.mul(zh));
          const n1 = sh.noise3(vec3(ph.y.mul(3.1), zh.mul(1.3).sub(time.mul(0.8)), seed));
          const n2 = sh.noise3(vec3(ph.y.mul(11), zh.mul(2.6).sub(time.mul(1.4)), seed.add(3)));
          const st = n1.mul(n1).mul(n1).mul(n2.mul(n2).mul(2.4).add(0.2));
          wall.assign(rim.mul(exp(zh.mul(-4.5)).mul(st.mul(1.3).add(0.02)).add(exp(zh.mul(-0.8)).mul(0.006)).mul(flare)).add(hot.mul(exp(zh.div(-0.025)).mul(0.5).mul(flare))));
          hit.assign(1);
          Break();
        });
        zPrev.assign(z);
        dPrev.assign(dd);
      });
      const sky = vec3(0).toVar();
      If(hit.lessThan(0.5), () => {
        const tints = [rim.mul(0.4), vec3(0.07, 0.02, 0.2), vec3(0.2, 0.015, 0.09)];
        for (let k = 0; k < 3; k++) {
          const dk = 4 + 6 * k;
          const uv = q.div(dk).add(sl).mul(1.9 + k * 0.7).add(seed);
          const nn = sh.noise3(vec3(uv, time.mul(0.03).add(k * 3.7)));
          const m = nn.mul(sh.noise3(vec3(uv.mul(2.7), k * 5.1)).mul(1.1).add(0.35));
          sky.addAssign(tints[k].mul(m.mul(m)));
        }
        Loop({ start: int(0), end: int(STARS), type: "int", condition: "<" }, ({ i }: Expr) => {
          const fj = float(i);
          const dj = pow(2.4, fj).mul(5);
          const uv = q.div(dj).add(sl).mul(fj.mul(45).add(60)).add(fj.mul(37)).add(seed);
          const ic = floor(uv);
          const fr = uv.sub(ic).sub(0.5);
          const h = hash12(ic.add(fj.mul(13)));
          If(h.lessThan(0.76), () => {
            Continue();
          });
          const o = vec2(hash12(ic.add(3.1)), hash12(ic.add(7.7))).sub(0.5);
          const e = fr.sub(o.mul(0.7));
          const gg = fract(h.mul(57));
          sky.addAssign(mix(vec3(0.72, 0.8, 1.0), vec3(1.0, 0.68, 0.6), fract(h.mul(19))).mul(gg.mul(gg).mul(gg).mul(gg).mul(11).add(0.5).mul(exp(dot(e, e).mul(-110)))));
        });
      });
      col.mulAssign(float(1).sub(inside));
      glow.assign(glow.mul(float(1).sub(inside)).add(select(hit.greaterThan(0.5), wall, sky).mul(inside)));
    });
    // The edge: a thin, broken line of white fire with a violet burn round it.
    const ad = abs(d);
    const rw = max(px.mul(0.9), 0.0045);
    const cr = smoothstep(0.42, 0.72, burn).mul(sh.noise3(vec3(q.y.mul(4.3), time.mul(1.9), seed)).mul(2.2).add(0.15));
    glow.addAssign(hot.mul(exp(ad.div(rw).negate()).mul(cr.mul(2.6).add(0.1))).add(rim.mul(exp(ad.div(rw.mul(3.5)).negate()).mul(cr.mul(0.9).add(0.03)).add(exp(ad.div(-0.12)).mul(0.035)))).mul(flare));
    return vec4(col.add(sh.emit(glow)), 1);
  })();
  const m = new THREE.MeshBasicNodeMaterial();
  m.colorNode = color;
  m.side = THREE.DoubleSide;
  m.fog = false;
  m.lights = false;
  premultipliedBlend(m);
  return m;
}

// --- the spell -----------------------------------------------------------------------------------

class Emitters {
  disk: Emitter; mote: Emitter; drain: Emitter; spark: Emitter; smoke: Emitter; ash: Emitter;
  debris: Emitter; dust: Emitter; zip: Emitter; seam: Emitter; seamSmoke: Emitter;
  constructor(pool: ParticlePool) {
    const k = (name: string) => pool.kind(`void.${name}`) ?? 0;
    this.disk = new Emitter(k("disk"), "sphere", 0.05, 0.2, 0);
    this.mote = new Emitter(k("mote"), "shell", 2.4, 0.3, -1.5);
    this.drain = new Emitter(k("drain"), "shell", 1.8, 0.2, -0.8);
    this.spark = new Emitter(k("spark"), "shell", 0.3, 3, 14);
    this.smoke = new Emitter(k("smoke"), "sphere", 0.6, 1, 5);
    this.ash = new Emitter(k("ash"), "line", 0.05, 0.4, 1.6);
    this.debris = new Emitter(k("debris"), "sphere", 0.12, 0.7, 0);
    this.dust = new Emitter(k("dust"), "sphere", 0.25, 0.3, 0);
    this.zip = new Emitter(k("spatter"), "sphere", 0.05, 1.2, 2.6);
    this.seam = new Emitter(k("spatter"), "line", 0.03, 1.0, 4.5);
    this.seamSmoke = new Emitter(k("smoke"), "line", 0.12, 0.5, 1.4);
  }
}

type Grav = Extract<Force, { type: "attract" }> | Extract<Force, { type: "shell" }>;

export class Cast {
  em: Emitters | null = null;
  slot: number | null = null;
  light: number | null = null;
  grav: Grav | null = null;
  force: number | null = null;
  scar: number | null = null;
  banged = false;
  splatT = 0;
  dist = 0;
  total = 0;
  ph = 0;
  shockR = 0;
  side = new THREE.Vector3(1, 0, 0);
  base = new THREE.Vector3();
  R = 0;
  E = 0;
  lens = 0;
  rs = 0.1;
  din = 3;
  dout = DISK_OUT;
  dI = 0;
  dT = 1;
  phase = 0;
  bend = 1;
  shad = 1;
  twist = 0;
  dOn = false;
  pos = new THREE.Vector3();
  vel = new THREE.Vector3();
  axis = new THREE.Vector3(0, 1, 0);
  e1 = new THREE.Vector3(1, 0, 0);
  e2 = new THREE.Vector3(0, 0, 1);
  held = false;
  wrote = new THREE.Vector3();
  tend: Ribbon[] = [];
  tdir = Array.from({ length: TENDRILS }, () => new THREE.Vector3(1, 0, 0));
  tcyc = new Int32Array(TENDRILS);
  trate = new Float32Array(TENDRILS).fill(1);
  toff = new Float32Array(TENDRILS);
  tlen = new Float32Array(TENDRILS).fill(1);
  tlash = new Uint8Array(TENDRILS);
  rOn = false;
  open = 0;
  reach = 0.3;
  shear = 0;
  flare = 0.3;
  lean = 0;
  face = new THREE.Vector3(0, 0, 1);
  riftSeed = 0;
  invT = -1;
  invAmt = 1;
  flash = 0;
}

interface Rift {
  mesh: THREE.Mesh;
  u: Expr[];
}

class Kit {
  readonly rifts: Rift[] = [];
  readonly ribbons: AnalyticRibbons;
  private readonly busy = [false, false];

  constructor(fx: Fx) {
    const geometry = new THREE.PlaneGeometry(2, 2);
    for (let i = 0; i < MAX_VOIDS; i++) {
      const u = Array.from({ length: 7 }, () => uniform(new THREE.Vector4()));
      const mesh = new THREE.Mesh(geometry, riftMaterial(fx, u));
      mesh.name = `Void rift ${i}`;
      mesh.frustumCulled = false;
      mesh.renderOrder = 900;
      mesh.visible = false;
      fx.scene.add(mesh);
      this.rifts.push({ mesh, u });
    }
    const time = fx.shared.time;
    this.ribbons = fx.trails.ribbons({
      name: "Void tendrils",
      max: MAX_VOIDS * TENDRILS,
      segments: 40,
      // p0: base, seed; p1: direction, length; p2: width, amplitude, twist, extension; p3: wave
      // speed, wave number, -, darkness.
      path: (t: Expr, r: Expr) => {
        const dir = normalize(r.p1.xyz);
        const t0 = select(abs(dir.y).lessThan(0.99), normalize(cross(dir, vec3(0, 1, 0))), vec3(1, 0, 0));
        const b1 = cross(t0, dir);
        const s = t.mul(r.p2.w), L = r.p1.w, seed = r.p0.w;
        const ph = time.mul(r.p3.x).sub(s.mul(r.p3.y)).add(seed.mul(6.2832));
        const wv0 = vec2(sin(ph), cos(ph.mul(0.71).add(seed.mul(3))).mul(0.8)).add(vec2(sin(ph.mul(2.3).add(1.7)), sin(ph.mul(1.9).add(seed))).mul(0.35));
        const tw = r.p2.z.mul(s).add(seed);
        const c = cos(tw), sn = sin(tw);
        const wv = vec2(c.mul(wv0.x).add(sn.mul(wv0.y)), sn.negate().mul(wv0.x).add(c.mul(wv0.y)));
        const width = r.p2.x.mul(pow(max(float(1).sub(t), 0), 0.75)).mul(smoothstep(0, 0.06, t.add(0.01))).mul(step(0.02, r.p2.w));
        const p = r.p0.xyz.add(dir.mul(s.mul(L))).add(t0.mul(wv.x).add(b1.mul(wv.y)).mul(r.p2.y.mul(s).mul(s).mul(L)));
        return vec4(p, width);
      },
      emission: (r: RibbonFrag) => {
        const v = abs(r.uv.y), t = r.uv.x;
        const edge = smoothstep(0.45, 0.85, v).mul(float(1).sub(smoothstep(0.9, 1.0, v)));
        const flick = sin(t.mul(11).sub(time.mul(9)).add(r.p0.w.mul(9))).mul(sin(t.mul(4.3).add(time.mul(3.1)))).mul(0.25).add(0.75);
        return r.color.mul(edge).mul(flick).mul(t.add(0.4)).mul(r.aa);
      },
      media: (r: RibbonFrag) => {
        const v = abs(r.uv.y);
        const v2 = v.mul(v);
        const a = clamp(float(1).sub(v2.mul(v2)).mul(r.p3.w).mul(r.aa), 0, 1);
        return vec4(vec3(0.003, 0, 0.008).mul(a), a);
      },
    });
  }

  takeSlot(): number | null {
    const i = this.busy.indexOf(false);
    if (i < 0) return null;
    this.busy[i] = true;
    return i;
  }

  freeSlot(i: number): void {
    this.busy[i] = false;
  }
}

const _a = new THREE.Vector3(), _b = new THREE.Vector3(), _r = new THREE.Vector3(), _t = new THREE.Vector3();
const _c = new THREE.Color(), _c2 = new THREE.Color();
const _m = new THREE.Matrix4();

const light = (fx: Fx, i: number | null): EffectLight | null => fx.lights.get(i);

function corrupt(fx: Fx, c: CastCtx, pos: THREE.Vector3, radius: number, amount: number, pattern: Pattern, crack = 0): void {
  fx.ground.splat({ x: pos.x, z: pos.z, radius, corruption: amount, crack, pattern, seed: (c.seed + c.age * 37) % 100 });
}

function solid(fx: Fx, p: THREE.Vector3, r: number): boolean {
  return p.y < r || fx.targets.some((t) => Math.hypot(p.x - t.pos.x, p.z - t.pos.z) < 0.35 + r && p.y > t.pos.y - r && p.y < t.top + r);
}

function syncForce(fx: Fx, d: Cast): void {
  if (d.grav && d.force === null) d.force = fx.pool.addForce(d.grav);
  else if (!d.grav && d.force !== null) {
    fx.pool.removeForce(d.force);
    d.force = null;
  }
}

/** The pull: set it (a new object replaces the old in the pool's slot). */
function setGrav(fx: Fx, d: Cast, g: Grav | null): void {
  d.grav = g;
  if (d.force !== null) {
    fx.pool.removeForce(d.force);
    d.force = null;
  }
  syncForce(fx, d);
}

function releaseTendrils(d: Cast): void {
  for (const h of d.tend) h.release();
  d.tend.length = 0;
}

function syncSlot(kit: Kit, fx: Fx, p: P, d: Cast, i: number): void {
  const LN = fx.lens;
  const on = d.lens > 0 || d.dOn;
  if (on) {
    LN.set(i, d.pos, Math.max(d.E, 1e-3), Math.max(d.R, 1e-4), Math.max(d.lens, 1e-3));
    if (d.dOn) {
      const D = LN.lenses[i].disk;
      D.on = true;
      D.axis.copy(d.axis);
      D.rs = d.rs;
      D.inner = d.din;
      D.outer = d.dout;
      D.temperature = p.temperature * d.dT;
      D.beaming = 0.5 + 1.5 * p.beaming;
      D.intensity = d.dI;
      D.tint.copy(p.tint);
      D.phase = d.phase;
      D.spin = 2.4;
      D.bend = d.bend;
      D.shadow = d.shad;
      D.twist = d.twist;
    }
    d.wrote.copy(d.pos);
    d.held = true;
  } else if (d.held) {
    // Only clear the slot if it still holds what we wrote (Supernova may have taken it).
    const l = LN.lenses[i];
    if (l.pos.equals(d.wrote)) {
      l.strength = 0;
      l.disk.on = false;
    }
    d.held = false;
  }
  if (on || d.invT >= 0) LN.active = true;
  else if (!LN.lenses.some((l) => l.strength > 1e-4) && LN.shell.amount <= 0) LN.active = false;
  const rift = kit.rifts[i];
  rift.mesh.visible = d.rOn;
  if (d.rOn) riftPose(fx, p, d, rift);
}

function riftPose(fx: Fx, p: P, d: Cast, rift: Rift): void {
  const ca = Math.cos(d.lean), sa = Math.sin(d.lean);
  _a.set(fx.camera.x - d.pos.x, 0, fx.camera.z - d.pos.z).normalize();
  const k = Math.max(-1, Math.min(1, d.face.dot(_a) * 4));
  const n = _b.copy(_a).addScaledVector(d.face, 0.7 * k).normalize();
  const r0 = _r.crossVectors(UP, n).normalize();
  const right = new THREE.Vector3().copy(r0).multiplyScalar(ca).addScaledVector(UP, -sa);
  const up = new THREE.Vector3().copy(UP).multiplyScalar(ca).addScaledVector(r0, sa);
  rift.mesh.position.copy(d.pos);
  rift.mesh.quaternion.setFromRotationMatrix(_m.makeBasis(right, up, n));
  rift.mesh.scale.set((RIFT_W + 2) * p.size + 0.4, (RIFT_H + 2) * p.size + 0.2, 1);
  const rim = _c.copy(p.edge).multiplyScalar(2.2);
  const hot = _c2.copy(p.edge).lerp(new THREE.Color(1, 1, 1), 0.82).multiplyScalar(3.4);
  const u = rift.u;
  u[0].value.set(d.pos.x, d.pos.y, d.pos.z, d.open);
  u[1].value.set(right.x, right.y, right.z, RIFT_H * p.size);
  u[2].value.set(up.x, up.y, up.z, RIFT_W * p.size);
  u[3].value.set(n.x, n.y, n.z, d.riftSeed);
  u[4].value.set(d.reach, d.shear, d.flare, 0);
  u[5].value.set(rim.r, rim.g, rim.b, 0);
  u[6].value.set(hot.r, hot.g, hot.b, 0);
}

function infall(fx: Fx, d: Cast, em: Emitters, dt: number, GM: number, rate: number): void {
  const rim = d.dout * d.rs;
  for (let i = 0; i < 4; i++) {
    const rr = rim * (0.8 + 0.7 * fx.rand()), a = fx.rand() * Math.PI * 2, el = (fx.rand() - 0.5) * 0.7;
    _r.copy(d.e1).multiplyScalar(Math.cos(a)).addScaledVector(d.e2, Math.sin(a));
    _t.crossVectors(d.axis, _r);
    const v = Math.sqrt(GM / rr);
    em.disk.pos.copy(d.pos).addScaledVector(_r, rr * Math.cos(el)).addScaledVector(d.axis, rr * Math.sin(el));
    em.disk.vel.copy(d.vel).addScaledVector(_t, v * (0.35 + 0.35 * fx.rand())).addScaledVector(_r, -0.3 * v).addScaledVector(d.axis, -v * Math.sin(el) * 0.8);
    em.disk.radius = 0.05 * rr;
    em.disk.spread = 0.05 * v;
    fx.pool.rate(em.disk, rate / 4, dt);
  }
}

function tendrils(c: CastCtx, p: P, d: Cast, ext: number): void {
  d.tend.forEach((h, i) => {
    const a = d.toff[i] + i * 1.047 + c.age * 1.1, el = (i % 2 ? 1 : -1) * (0.45 + 0.2 * Math.sin(c.age * 1.3 + i));
    _a.copy(d.e1).multiplyScalar(Math.cos(a)).addScaledVector(d.e2, Math.sin(a)).addScaledVector(d.axis, el).normalize();
    _b.copy(d.pos).addScaledVector(_a, d.R * 1.1);
    h.p0.set(_b.x, _b.y, _b.z, d.toff[i]);
    h.p1.set(_a.x, _a.y, _a.z, d.tlen[i]);
    h.p2.set(0.08 * p.size, 0.12, -2.2, ext);
    h.p3.set(5, 7, 0, 0.85);
    h.color.copy(p.edge);
    h.intensity = 1.2 * p.tendrils;
  });
}

function addFlash(fx: Fx, d: Cast, amount: number): void {
  d.flash = Math.max(d.flash, fx.reduced && amount > 0.3 ? Math.min(amount, 0.15) : amount);
}

function bang(fx: Fx, c: CastCtx, p: P, d: Cast, em: Emitters, R0: number): void {
  d.banged = true;
  const pos = c.pos, cp = p.collapse;
  if (d.slot !== null) {
    d.R = 0;
    d.E = 2.6 * R0;
    d.shad = 0;
    d.bend = 0;
    releaseTendrils(d);
  }
  setGrav(fx, d, { type: "shell", pos: pos.clone(), radius: 0.3, width: 1.4, strength: 170 * cp });
  d.shockR = 0.3;
  d.invT = 0;
  const shell = fx.lens.shell;
  shell.pos.copy(pos);
  shell.radius = 0.25;
  shell.amount = 0;
  d.invAmt = fx.reduced ? 0.35 : Math.min(1, 0.6 + 0.4 * cp);
  em.spark.pos.copy(pos);
  em.spark.radial = 14 * Math.sqrt(cp);
  fx.pool.burst(em.spark, 3000 * cp);
  em.smoke.pos.copy(pos);
  em.smoke.sizeScale = p.size;
  fx.pool.burst(em.smoke, 50 * Math.max(cp, 0.3));
  fx.shocks.spawn({ pos: pos.clone(), radius0: 0.2, radius1: 9 * p.size, duration: 0.7, thickness: 1.4, distortion: 0.18 * cp, ground: false });
  fx.shocks.spawn({ pos: new THREE.Vector3(pos.x, 0.05, pos.z), radius0: 0.2, radius1: 7 * p.size, duration: 0.55, thickness: 0.7, distortion: 0.08 * cp, ground: true });
  corrupt(fx, c, pos, 2.2 * p.size, 2.3 * p.corruption, "radial");
  fx.impacts.add("corruption", pos, 4 * p.size, 1, 10, p.edge);
  const L = light(fx, d.light);
  if (L) {
    L.color.copy(p.edge).lerp(diskColor(p, 2, _c2), 0.5);
    L.intensity = 50 * cp;
    L.range = 14;
    L.pos.copy(pos);
  }
  addFlash(fx, d, 0.3 * cp);
  fx.shake += 0.65 * cp;
  if (!fx.reduced) {
    fx.kick.addPunch(3.5, 0.09);
    fx.hitstop(0.07);
  }
  for (const t of fx.targets) {
    const dist = Math.hypot(t.pos.x - pos.x, t.pos.z - pos.z), reach = 4 * p.size;
    if (dist < reach) fx.mark(t.object, (st) => (st.corrupt = Math.max(st.corrupt, 1 - dist / reach + 0.4)));
  }
}

function rift(fx: Fx, c: CastCtx, p: P, d: Cast, em: Emitters, dt: number): void {
  const pos = d.slot !== null ? d.pos : c.to, sz = p.size, H = RIFT_H * sz;
  if (c.phase === "travel") {
    const open = smooth(0, 0.5, c.t), reach = 0.85 + 0.15 * smooth(0, 0.25, c.t);
    if (d.slot !== null) {
      d.open = (0.03 + 0.97 * open) * (1 + 0.05 * Math.sin(c.age * 3.1) * Math.sin(c.age * 7.3));
      d.reach = reach;
      d.shear = p.lensing * (0.14 + 0.86 * smooth(0, 0.35, c.t));
      d.flare = 1.1 + 1.2 * (1 - open);
      riftTendrils(fx, c, p, d, em, 1);
    }
    const g = d.grav;
    if (g && g.type === "attract") {
      g.pos.copy(pos);
      g.strength = 34 * sz * p.gravity;
      g.softening = 0.4;
      g.swallow = 0.5;
      g.reach = 9;
    }
    for (let i = 0; i < 2; i++) {
      const a = fx.rand() * Math.PI * 2, r = (1.6 + 4.2 * fx.rand()) * sz;
      em.debris.pos.set(pos.x + Math.cos(a) * r, 0.1, pos.z + Math.sin(a) * r);
      em.debris.vel.set(0, 1.4 + 2.2 * fx.rand(), 0);
      fx.pool.rate(em.debris, 26 * open, dt);
      const a2 = fx.rand() * Math.PI * 2, r2 = (2 + 3.6 * fx.rand()) * sz;
      em.dust.pos.set(pos.x + Math.cos(a2) * r2, 0.18, pos.z + Math.sin(a2) * r2);
      em.dust.vel.set(0, 0.5, 0);
      fx.pool.rate(em.dust, 11 * open, dt);
    }
    em.spark.pos.copy(pos).addScaledVector(UP, (fx.rand() - 0.5) * 1.7 * H);
    em.spark.radial = 2.2;
    fx.pool.rate(em.spark, 18 * open, dt);
    em.mote.pos.copy(pos);
    em.mote.radius = 2.6 * sz;
    fx.pool.rate(em.mote, 45 * open, dt);
    em.ash.pos.copy(pos).addScaledVector(UP, -0.9 * H);
    em.ash.end.copy(pos).addScaledVector(UP, 0.9 * H);
    fx.pool.rate(em.ash, 50 * open, dt);
    d.splatT -= dt;
    if (d.splatT <= 0 && p.corruption > 0) {
      d.splatT = 0.3;
      const a = fx.rand() * Math.PI * 2, r = (0.8 + 2.8 * smooth(0, p.hold, c.t) * (0.5 + 0.5 * fx.rand())) * sz;
      _a.set(pos.x + Math.cos(a) * r, 0, pos.z + Math.sin(a) * r);
      corrupt(fx, c, _a, (0.9 + 0.5 * fx.rand()) * sz, 0.42 * p.corruption, "noise");
    }
    const L = light(fx, d.light);
    if (L) {
      L.pos.copy(pos);
      L.color.copy(p.edge);
      L.intensity = 11 * open * (0.8 + 0.2 * Math.sin(c.age * 31) * Math.sin(c.age * 13));
    }
    for (const t of fx.targets) {
      const dist = Math.hypot(t.pos.x - pos.x, t.pos.z - pos.z);
      if (dist < 3.2 * sz) fx.mark(t.object, (st) => (st.corrupt = Math.max(st.corrupt, 1.2 - dist / (3.2 * sz))));
    }
    return;
  }
  if (c.phase === "impact") {
    const k = Math.min(1, c.t / 0.16);
    if (d.slot !== null && d.rOn) {
      d.open = (1 - k) * (1 - k);
      d.shear = p.lensing * (1 + 0.8 * Math.sin(k * Math.PI)) * (1 - k * k);
      d.flare = 2 + 7 * k;
      riftTendrils(fx, c, p, d, em, 1 - k);
      const yz = 0.92 * H * (1 - k);
      em.zip.pos.copy(pos).addScaledVector(UP, yz);
      fx.pool.burst(em.zip, 16 * p.collapse);
      em.zip.pos.copy(pos).addScaledVector(UP, -yz);
      fx.pool.burst(em.zip, 16 * p.collapse);
      if (k >= 1) d.rOn = false;
    }
    if (k >= 1 && !d.banged) {
      d.banged = true;
      em.seam.pos.copy(pos).addScaledVector(UP, -0.55 * H);
      em.seam.end.copy(pos).addScaledVector(UP, 0.55 * H);
      em.seam.vel.set(0, 0.8, 0);
      fx.pool.burst(em.seam, 240 * p.collapse);
      em.ash.pos.copy(em.seam.pos);
      em.ash.end.copy(em.seam.end);
      fx.pool.burst(em.ash, 90);
      const a = pos.clone().addScaledVector(UP, -0.85 * H), b = pos.clone().addScaledVector(UP, 0.85 * H);
      const scar: Partial<Bolt> = {
        a, b, branches: 2, subBranches: 2, jag: 0.06, width: 0.014,
        color: p.edge.clone().lerp(new THREE.Color(1, 1, 1), 0.6), glowColor: p.edge.clone().multiplyScalar(0.12),
        intensity: 26 * p.collapse, glowWidth: 7, reveal: 1, snapToFloor: false,
        seed: (Math.imul(c.seed, 7) + 3) & 0xffffff, branchSeed: (Math.imul(c.seed, 13) + 5) & 0xffffff,
      };
      d.scar = fx.bolts.acquire(scar);
      em.seamSmoke.pos.copy(a);
      em.seamSmoke.end.copy(b);
      em.seamSmoke.sizeScale = 0.4 * sz;
      fx.pool.burst(em.seamSmoke, 22);
      fx.shocks.spawn({ pos: pos.clone(), radius0: 0.1, radius1: 5 * sz, duration: 0.5, thickness: 0.9, distortion: 0.12 * p.collapse, ground: false });
      setGrav(fx, d, { type: "shell", pos: pos.clone(), radius: 0.2, width: 1, strength: 60 * p.collapse });
      d.shockR = 0.2;
      const L = light(fx, d.light);
      if (L) L.intensity = 12 * p.collapse;
      addFlash(fx, d, 0.12 * p.collapse);
      fx.shake += 0.3 * p.collapse;
      releaseTendrils(d);
    }
  }
  const g = d.grav;
  if (g && g.type === "shell") {
    d.shockR += dt * 12;
    g.radius = d.shockR;
    g.strength = 60 * p.collapse * Math.max(0, 1 - d.shockR / 6);
    if (d.shockR > 6) setGrav(fx, d, null);
  }
  if (d.scar !== null) {
    const b = fx.bolts.get(d.scar);
    if (b) b.intensity *= Math.exp(-dt * 6);
    if (!b || b.intensity < 0.3) {
      fx.bolts.release(d.scar);
      d.scar = null;
    }
  }
  const L = light(fx, d.light);
  if (L) L.intensity *= Math.exp(-dt * 6);
}

function riftTendrils(fx: Fx, c: CastCtx, p: P, d: Cast, em: Emitters, gate: number): void {
  const n = d.tend.length;
  const tgt = c.target !== null ? fx.targets[c.target] : null;
  for (let i = 0; i < n; i++) {
    const h = d.tend[i], ph = c.t * d.trate[i] + d.toff[i], cyc = Math.floor(ph), f = ph - cyc;
    if (cyc !== d.tcyc[i]) {
      d.tcyc[i] = cyc;
      d.tlash[i] = 0;
      const dir = d.tdir[i];
      dir.set(fx.rand() - 0.5, (fx.rand() - 0.35) * 0.9, fx.rand() - 0.5).normalize();
      if (tgt && fx.rand() < 0.6) dir.addScaledVector(_a.set(tgt.pos.x, 0.5 + 1.2 * fx.rand(), tgt.pos.z).sub(d.pos).normalize(), 1.4).normalize();
      d.tlen[i] = (2.4 + 1.1 * fx.rand()) * p.size;
    }
    const e = gate * (ph < 0 ? 0 : f < 0.2 ? 1 - (1 - f / 0.2) ** 3 : f < 0.7 ? 1 : 1 - smooth(0.7, 1, f));
    const dir = d.tdir[i], y = ((i + 0.5) / n - 0.5) * 2.2 * p.size;
    _b.copy(d.pos).addScaledVector(UP, y);
    h.p0.set(_b.x, _b.y, _b.z, i * 0.37 + 0.1);
    h.p1.set(dir.x, dir.y, dir.z, d.tlen[i]);
    h.p2.set(0.055 * p.size, 0.16, 1.2, e);
    h.p3.set(10, 9, 0, 0.85);
    h.color.copy(p.edge);
    h.intensity = 0.55 * p.tendrils;
    if (gate >= 1 && ph > 0 && f >= 0.2 && !d.tlash[i]) {
      d.tlash[i] = 1;
      _b.addScaledVector(dir, d.tlen[i]);
      em.spark.pos.copy(_b);
      em.spark.radial = 4;
      fx.pool.burst(em.spark, 40);
      if (tgt && _b.distanceTo(_a.set(tgt.pos.x, 1.1, tgt.pos.z)) < 1.4) fx.mark(tgt.object, (st) => (st.corrupt = 1));
    }
  }
}

function update(kit: Kit, fx: Fx, c: CastCtx, p: P, d: Cast, em: Emitters, dt: number): void {
  const R0 = SHADOW * p.size, rs0 = R0 / B_CRIT, I0 = DISK_I * p.disk;
  const g = d.grav;
  if (c.phase === "charge") {
    const k = c.t / c.durations.charge;
    if (c.form === "Rift") {
      d.open = 0.03 * k;
      d.reach = 0.3 + 0.55 * k * k;
      d.shear = 0.14 * k * k;
      d.flare = 0.3 + 0.8 * k;
      if (g && g.type === "attract") g.strength = 12 * k * p.gravity;
      return;
    }
    em.mote.pos.copy(c.from);
    em.mote.radius = 2.4;
    fx.pool.rate(em.mote, 1800 * k, dt);
    em.drain.pos.copy(c.from);
    em.drain.radius = 1.8;
    fx.pool.rate(em.drain, 90, dt);
    if (g && g.type === "attract") g.strength = 4 + 30 * k;
    if (d.slot !== null) {
      const gg = smooth(0.4, 1, k), ig = smooth(0.55, 1, k);
      d.R = R0 * gg;
      d.E = EINSTEIN * d.R;
      d.lens = p.lensing * gg;
      d.rs = Math.max(rs0 * gg, 1e-3);
      d.shad = Math.min(1, gg * 4);
      d.din = 3;
      d.dout = 3 + 4 * ig;
      d.dI = I0 * ig * ig;
      d.dOn = p.disk > 0 && gg > 0.01;
      d.twist = 0;
      d.phase += dt * (1 + 2 * (1 - ig));
      d.pos.copy(c.from);
      const L = light(fx, d.light);
      if (L) {
        L.pos.copy(c.from);
        diskColor(p, 1, L.color);
        L.intensity = 6 * p.disk * ig;
      }
    }
    return;
  }
  if (c.form === "Rift") {
    rift(fx, c, p, d, em, dt);
    return;
  }
  if (c.phase === "travel") {
    const GM = 45 * p.size * p.gravity;
    if (g && g.type === "attract") {
      g.pos.copy(c.pos);
      g.strength = GM;
      g.softening = 0.12;
      g.swallow = rs0 * 1.6;
      g.reach = 30;
    }
    if (d.slot !== null) {
      d.pos.copy(c.pos);
      d.vel.copy(c.vel);
      d.R = R0;
      d.E = EINSTEIN * R0;
      d.lens = p.lensing;
      d.rs = rs0;
      d.shad = 1;
      d.bend = 1;
      d.din = 3;
      d.dout = 7 + (DISK_OUT - 7) * smooth(0, 0.45, c.t);
      d.dI = I0 * (1 + 0.06 * Math.sin(c.age * 5.3) * Math.sin(c.age * 3.1));
      d.dT = 1;
      d.dOn = p.disk > 0;
      d.twist = 0.25 * p.lensing;
      d.phase += dt;
      if (p.disk > 0) infall(fx, d, em, dt, GM, 1500 * p.disk);
      tendrils(c, p, d, Math.min(1, c.t / 0.35));
    }
    d.splatT -= dt;
    if (d.splatT <= 0 && p.corruption > 0) {
      d.splatT = 0.2;
      corrupt(fx, c, c.pos, 0.8 * p.size, 1.25 * p.corruption, "noise");
    }
    const L = light(fx, d.light);
    if (L) {
      L.pos.copy(c.pos);
      diskColor(p, 1, L.color);
      L.intensity = 16 * p.disk;
    }
    for (const t of fx.targets) {
      const dist = Math.hypot(t.pos.x - c.pos.x, t.pos.z - c.pos.z);
      if (dist < 2.5 * p.size) fx.mark(t.object, (st) => (st.corrupt = Math.max(st.corrupt, 0.6 * (1 - dist / (2.5 * p.size)))));
    }
    return;
  }
  if (c.phase === "impact") {
    const t = c.t;
    if (t < 0.3) {
      const k = t / 0.3, GM = 45 * p.size * p.gravity, cp = Math.min(p.collapse, 1.5);
      if (g && g.type === "attract") {
        g.pos.copy(c.pos);
        g.strength = GM * (1 + 10 * k * p.collapse);
        g.swallow = rs0 * 1.6;
      }
      if (d.slot !== null) {
        d.vel.set(0, 0, 0);
        d.rs = rs0 * (1 - (0.55 * k * k * cp) / 1.5);
        d.R = d.rs * B_CRIT;
        d.E = EINSTEIN * R0;
        d.lens = p.lensing * (1 + 0.5 * k * k);
        d.twist = p.lensing * (0.25 + 1.2 * k * k * cp);
        d.din = 3 - 1.3 * k;
        d.dout = (DISK_OUT * (1 - 0.55 * k) * rs0) / d.rs;
        d.dI = I0 * (1 + 3 * k * k * cp);
        d.dT = 1 + 0.7 * k * cp;
        d.phase += dt * (1 + 6 * k * k);
        if (p.disk > 0) infall(fx, d, em, dt, GM * (1 + 4 * k), 4000 * p.disk * (1 - k));
        tendrils(c, p, d, 1 - k);
      }
      const L = light(fx, d.light);
      if (L) {
        L.intensity = 16 * p.disk * (1 + 1.5 * k * k);
        diskColor(p, 1 + 0.7 * k, L.color);
      }
      return;
    }
    if (!d.banged) bang(fx, c, p, d, em, R0);
    const k = (t - 0.3) / 0.12, kr = (t - 0.3) / 0.4;
    if (d.slot !== null) {
      d.lens = Math.max(0, p.lensing * 1.5 * (1 - k));
      d.twist = p.lensing * 1.4 * Math.max(0, 1 - k);
      if (kr < 1 && p.disk > 0) {
        const rw = 0.5 + 6 * p.size * (1 - (1 - kr) ** 2.5);
        d.din = (0.85 * rw) / d.rs;
        d.dout = (1.25 * rw) / d.rs;
        d.dI = I0 * 0.9 * Math.max(p.collapse, 0.3) * (1 - kr) ** 3;
        d.dT = 1.5 - 0.7 * kr;
        d.phase += dt * 3;
      } else d.dOn = false;
    }
  }
  const gs = d.grav;
  if (gs && gs.type === "shell") {
    d.shockR += dt * 16;
    gs.radius = d.shockR;
    gs.strength = 170 * p.collapse * Math.max(0, 1 - d.shockR / 14);
    if (d.shockR > 14) setGrav(fx, d, null);
  }
  const L = light(fx, d.light);
  if (L) L.intensity *= Math.exp(-dt * 5);
  if (c.phase === "linger") {
    d.lens = 0;
    d.dOn = false;
  }
  if (d.invT >= 0) {
    d.invT += dt;
    const k = d.invT / 0.2, shell = fx.lens.shell;
    if (k >= 1) {
      shell.amount = 0;
      d.invT = -1;
    } else {
      shell.radius = 0.25 + 6 * p.size * (1 - (1 - k) ** 2);
      shell.thickness = 0.08 + 0.2 * shell.radius;
      shell.amount = d.invAmt * (1 - k) ** 1.5;
    }
  }
  void kit;
}

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const kit = new Kit(fx);
  return {
    newCast: () => new Cast(),
    travel(s, fx, c, d, dt) {
      const p = read(s);
      if (c.form === "Rift") {
        c.pos.copy(d.slot !== null ? d.pos : c.to);
        c.vel.set(0, 0, 0);
        return c.t >= p.hold;
      }
      d.dist += p.speed * dt;
      d.base.copy(c.from).addScaledVector(c.dir, Math.min(d.dist, d.total));
      const w = 0.2 * p.size * Math.min(1, d.dist / 1.2);
      _t.copy(c.pos);
      c.pos.copy(d.base).addScaledVector(d.side, Math.sin(c.t * 3.7 + d.ph) * w).addScaledVector(UP, Math.sin(c.t * 2.6 + d.ph * 1.7) * w * 0.6);
      if (dt > 0) c.vel.subVectors(c.pos, _t).divideScalar(dt);
      c.travelled = d.dist;
      return d.dist >= d.total || (d.dist > 1 && solid(fx, c.pos, 0.35 * p.size)) || c.t > 10;
    },
    phase(s, fx, c, d, name: Phase) {
      const p = read(s);
      if (name === "charge") {
        if (c.form === "Rift") c.durations.charge = 0.6;
        d.em = new Emitters(fx.pool);
        d.slot = kit.takeSlot();
        d.light = fx.lights.acquire();
        d.banged = false;
        d.splatT = 0;
        d.dist = 0;
        d.shockR = 0;
        d.ph = fx.rand() * Math.PI * 2;
        d.scar = null;
        d.invT = -1;
        d.flash = 0;
        d.total = c.from.distanceTo(c.to);
        const L = light(fx, d.light);
        if (L) {
          L.range = 9;
          L.intensity = 0;
          L.shadows = true;
        }
        d.R = d.E = d.lens = d.dI = 0;
        d.dOn = false;
        d.tend.length = 0;
        d.pos.copy(c.from);
        d.vel.set(0, 0, 0);
        if (c.form === "Rift") {
          _a.subVectors(c.to, c.from).setY(0).normalize();
          d.pos.copy(c.to).addScaledVector(_a, c.target !== null ? -1.15 : 0);
          d.pos.y = RIFT_H * p.size + 0.15;
          d.face.copy(_a).negate();
          d.lean = (fx.rand() - 0.5) * 0.3;
          d.riftSeed = seeded(c.seed, 3) / 1000;
          d.rOn = d.slot !== null;
          d.open = 0;
          d.reach = 0.3;
          d.shear = 0;
          d.flare = 0.3;
          setGrav(fx, d, { type: "attract", pos: d.pos.clone(), strength: 0, softening: 0.4, swallow: 0.5, reach: 9 });
        } else {
          _a.set(fx.camera.x - c.from.x, 0, fx.camera.z - c.from.z).normalize();
          d.axis.copy(UP).addScaledVector(_a, 0.23).normalize();
          d.e1.crossVectors(d.axis, c.dir).normalize();
          if (d.e1.lengthSq() < 0.5) d.e1.set(1, 0, 0);
          d.e2.crossVectors(d.axis, d.e1);
          d.phase = fx.rand() * 30;
          d.bend = 1;
          d.shad = 1;
          d.dT = 1;
          d.din = 3;
          d.dout = DISK_OUT;
          setGrav(fx, d, { type: "attract", pos: c.from.clone(), strength: 0, softening: 0.3, swallow: 0.15, reach: 6 });
        }
        d.side.crossVectors(c.dir, UP).normalize();
      } else if (name === "release") {
        fx.shake += 0.15;
        if (d.slot === null) return;
        if (c.form === "Singularity") {
          for (let i = 0; i < 6; i++) {
            const h = kit.ribbons.acquire();
            if (!h) break;
            d.tend.push(h);
            d.toff[i] = fx.rand() * Math.PI * 2;
            d.tlen[i] = (1.6 + 0.8 * fx.rand()) * p.size;
          }
        } else {
          for (let i = 0; i < 3; i++) {
            const h = kit.ribbons.acquire();
            if (!h) break;
            d.tend.push(h);
            d.trate[i] = 1 / (1.1 + 0.6 * fx.rand());
            d.toff[i] = -0.35 - 0.7 * fx.rand();
            d.tcyc[i] = -99;
          }
          corrupt(fx, c, d.pos, 1.5 * p.size, 0.7 * p.corruption, "radial");
          corrupt(fx, c, d.pos, 3.2 * p.size, 0.22 * p.corruption, "lichtenberg", 1.5);
          fx.impacts.add("corruption", d.pos, 3 * p.size, 0.8, p.hold + 4, p.edge);
        }
      } else if (name === "impact") d.banged = false;
      else if (name === "done") {
        fx.lights.release(d.light);
        d.light = null;
        setGrav(fx, d, null);
        if (d.scar !== null) fx.bolts.release(d.scar);
        d.scar = null;
        releaseTendrils(d);
        if (d.slot !== null) {
          d.lens = 0;
          d.dOn = false;
          d.rOn = false;
          syncSlot(kit, fx, p, d, d.slot);
          if (d.invT >= 0) fx.lens.shell.amount = 0;
          kit.freeSlot(d.slot);
          d.slot = null;
        }
      }
    },
    update(s, fx, c, d, dt) {
      const p = read(s);
      if (!d.em) return;
      update(kit, fx, c, p, d, d.em, dt);
      if (d.slot !== null) syncSlot(kit, fx, p, d, d.slot);
      d.flash *= Math.exp(-dt * 7);
      fx.kick.level += d.flash;
    },
  };
}

