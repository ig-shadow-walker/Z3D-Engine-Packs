// Dust Devils (wind; the Z3D engine's spells/dust_devils.rs, the same spell). Three small twisters
// spin up round the target and dance: point vortices carried round by each other's flow on a soft
// tether, so they weave and braid. Each is a vortex in the pool's forces, a raymarched dust column
// (a capsule volume), sunlit dust sheets peeling off it, a rolling skirt, leaves and grit, and a
// dark track scoured into the floor. At the end the devils spiral into one another and the merged
// column blows out in a rolling dust ring with a shock through every particle.
//
// Ported from Ultra Elements' dust-devils.js (MIT, see the pack's LICENSE-ultra-elements).

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import type { Expr } from "../fx";
import { Emitter, type Force, type ParticlePool } from "../pool";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import type { AnalyticRibbons, Ribbon } from "../trails";
import { sceneLight, type Volume } from "../volumes";
import { smooth, srgbScaled, sstep } from "./wind";

// TSL's own types fight mixed float/vector maths (see fx.ts `Expr`).
const { atan, cameraPosition, clamp, cos, dot, exp, float, length, max, mix, normalize, pow, select, sin, uniform, vec3, vec4 } = TSL as Expr;

const N = 3;
const NH = 5;
const NV = 6;
const TAU = Math.PI * 2;
const GAM = [1, 0.8, 0.62];
const H0 = 5.2;
const MERGE = 1.6;
const TAIL = 1.6;

const backOut = (x: number) => {
  x = Math.min(1, Math.max(0, x));
  const c = 1.7;
  return 1 + (c + 1) * (x - 1) ** 3 + c * (x - 1) ** 2;
};

interface Look {
  size: number;
  strength: number;
  weave: number;
  spread: number;
  duration: number;
  dust: number;
  debris: number;
  streaks: number;
  grit: number;
  refraction: number;
  tracks: number;
  sand: THREE.Color;
  air: THREE.Color;
}

function look(s: Table): Look {
  return {
    size: number(s, "size", 1),
    strength: number(s, "strength", 1),
    weave: number(s, "weave", 1),
    spread: number(s, "spread", 1),
    duration: number(s, "duration", 4.4),
    dust: number(s, "dust", 1),
    debris: number(s, "debris", 1),
    streaks: number(s, "streaks", 1),
    grit: number(s, "grit", 1),
    refraction: number(s, "refraction", 1),
    tracks: number(s, "tracks", 1),
    sand: colour(s, "sand", "#a28b6c"),
    air: colour(s, "air", "#fff1dc"),
  };
}

type EmitterName = "gather" | "gust" | "dust" | "skirt" | "stir" | "kick" | "burst" | "plume" | "leaf" | "leafBurst" | "pebble" | "mote" | "haze";
type Emitters = Record<EmitterName, Emitter>;

function emitters(pool: ParticlePool): Emitters {
  const e = (name: string, shape: Emitter["shape"], radius: number, spread: number, radial: number) => new Emitter(pool.kind(`dust-devils.${name}`) ?? 0, shape, radius, spread, radial);
  return {
    gather: e("streak", "shell", 1.5, 0.4, -3.5),
    gust: e("streak", "sphere", 0.3, 2, 5),
    dust: e("dust", "ring", 0.5, 0.35, 0.15),
    skirt: e("skirt", "ring", 0.9, 0.4, 1.1),
    stir: e("skirt", "disk", 0.8, 0.3, 0.4),
    kick: e("skirt", "sphere", 0.3, 1.2, 0),
    burst: e("burst", "ring", 0.8, 0.7, 6.5),
    plume: e("burst", "sphere", 0.7, 0.8, 0),
    leaf: e("leaf", "ring", 0.9, 0.9, -0.4),
    leafBurst: e("leaf", "ring", 0.6, 1.6, 4),
    pebble: e("pebble", "ring", 0.6, 0.8, 0),
    mote: e("mote", "ring", 0.6, 0.6, 0),
    haze: e("haze", "ring", 0.5, 0.3, 0),
  };
}

function cloneEmitters(e: Emitters): Emitters {
  const out = {} as Emitters;
  for (const k of Object.keys(e) as EmitterName[]) out[k] = e[k].clone();
  return out;
}

interface Column {
  v: Volume;
  u: { dev: Expr; dev2: Expr; dev3: Expr; sand: Expr };
  used: boolean;
}

/** A devil's column medium (dust_devils.rs's devils_column.wesl). */
function columnSample(u: Column["u"], fx: Fx) {
  const sh = fx.shared;
  return (pw: Expr, _pl: Expr, ctx: { dt: Expr; time: Expr }) => {
    const { dev, dev2, dev3 } = u;
    const H = dev.z, t = pw.y.div(H), tc = min1(t), s = dev3.y;
    const q = pw.xz.sub(dev.xy.add(dev2.xy.mul(tc.mul(tc))).add(dev2.zw.mul(sin(tc.mul(Math.PI)))));
    const r = length(q);
    const R = mix(dev3.x, s, pow(max(tc, 0), 1.35));
    const Rk = s.mul(1.5), hk = s.mul(0.4).add(0.12);
    const tw = atan(q.y, q.x).add(dev3.z).add(pw.y.mul(1.3).div(max(s, 0.3)));
    const np = vec3(r.mul(0.6).div(s).add(dev.w), tw.mul(3 / TAU), pw.y.mul(0.2).div(s).sub(ctx.time.mul(0.45)));
    const n1 = sh.noise3(np);
    const n2 = sh.noise3(np.mul(vec3(2.3, 2.0, 2.6)).add(vec3(0.21, 0, 0.43)));
    const detail = float(1).sub(sstep(0.15, 0.5, ctx.dt.div(s)));
    const n = n1.mul(0.65).add(n2.mul(0.35).sub(0.175).mul(detail)).add(float(1).sub(detail).mul(0.0875));
    const streak = sstep(0.38, 0.7, n);
    const e = r.sub(R.mul(0.72)).div(R.mul(0.32));
    const wall = exp(e.mul(e).negate()).add(exp(r.mul(r).negate().div(R.mul(R).mul(0.15))).mul(0.15));
    const top = float(1).sub(sstep(0.65, 1.1, t.add(n1.sub(0.5).mul(0.4))));
    const skirt = exp(pw.y.negate().div(hk)).mul(float(1).sub(sstep(Rk.mul(0.35), Rk, r.add(n1.sub(0.5).mul(0.8).mul(Rk)))));
    const sigma0 = dev3.w.mul(wall.mul(float(1.25).sub(tc.mul(0.7))).mul(top).mul(mix(0.1, 1, streak)).add(skirt.mul(0.9).mul(n2.add(0.4)))).div(s);
    const inside = t.greaterThanEqual(0).and(t.lessThanEqual(1.2)).and(r.lessThanEqual(max(R.mul(1.9), Rk.mul(1.5))));
    return { sigma: select(inside, sigma0, float(0)), albedo: u.sand.mul(n2.mul(0.35).add(0.8)), emission: vec3(0) };
  };
}

function min1(x: Expr): Expr {
  return x.min(1);
}

interface Devil {
  x: number; z: number; vx: number; vz: number; sx: number; sz: number;
  scale: number; env: number; fade: number; boost: number; spin: number; ph: number; absorbed: boolean;
  force: number | null; forceObj: Force | null; vol: Column | null; helix: (Ribbon | null)[]; hp: Float32Array;
  mx: number; mz: number; lx: number; lz: number; bx: number; bz: number;
}

const devil = (): Devil => ({
  x: 0, z: 0, vx: 0, vz: 0, sx: 0, sz: 0, scale: 1, env: 0, fade: 1, boost: 0, spin: 0, ph: 0, absorbed: false,
  force: null, forceObj: null, vol: null, helix: new Array(NH).fill(null), hp: new Float32Array(NH * 5),
  mx: 0, mz: 0, lx: 0, lz: 0, bx: 0, bz: 0,
});

export class Cast {
  e: Emitters | null = null;
  d: Devil[] = [devil(), devil(), devil()];
  cx = 0;
  cz = 0;
  L = 0;
  hitT = 0;
  merging = false;
  collapsed = false;
  tc = 0;
  mergeAt = 0;
  merged = -1;
  light: number | null = null;
  shock: number | null = null;
  shockObj: Force | null = null;
  shockT = 0;
  seedF = 0;
  a0 = 0;
  ph0 = 0;
  contact = new Float32Array(N * 3);
}

const UP = new THREE.Vector3(0, 1, 0);

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const E = emitters(fx.pool);
  const time = fx.shared.time;
  const sun = uniform(new THREE.Vector3(1, 1, 1));
  const sky = uniform(new THREE.Vector3(0.1, 0.1, 0.12));
  const sunDir = uniform(new THREE.Vector3(0.3, 0.9, 0.2));
  const _sd = new THREE.Vector3(), _sc = new THREE.Vector3(), _am = new THREE.Vector3();
  const sandU = uniform(new THREE.Vector3(0.36, 0.26, 0.15));

  const shade = (f: { uv: Expr; p0: Expr; p3: Expr }) => {
    const u = f.uv.x, v = f.uv.y;
    const ends = sstep(0, 0.07, u).mul(float(1).sub(sstep(0.7, 1, u))).mul(float(1).sub(sstep(f.p3.z.sub(0.15), f.p3.z, u)));
    const n = fx.shared.noise3v(vec3(u.mul(1.3).sub(time.mul(0.42)).add(f.p0.w), v.mul(0.11).add(f.p0.w.mul(0.7)), u.mul(0.2).add(f.p0.w.mul(0.31))));
    const edge = exp(v.mul(v).mul(-2.2));
    const body = float(0.3).add(sstep(0.3, 0.7, n.r.add(edge.sub(0.5).mul(0.25))).mul(0.7));
    const alpha = f.p3.w.mul(edge).mul(body).mul(ends).mul(float(1).sub(u.mul(0.5)));
    const distortion = f.p0.y.mul(v).mul(exp(v.mul(v).mul(-3))).mul(2.33).mul(ends).mul(f.p3.w.mul(3).min(1));
    return { alpha, g: n.g, distortion };
  };

  const ribs: AnalyticRibbons = fx.trails.ribbons({
    name: "Dust devil sheets",
    max: 48,
    segments: 48,
    path: (t, r) => {
      const { p0, p1, p2, p3 } = r;
      const rr = mix(p1.y, p1.z, pow(t, 1.35)).mul(float(1).add(sin(t.mul(8).add(p0.w.mul(TAU)).sub(time.mul(3.3))).mul(0.11)));
      const column = p1.w.equal(0);
      const th = p2.x.add(t.mul(p1.w).mul(TAU));
      const rad = select(column, float(0), rr);
      const w = select(column, rr.mul(2), p2.w.mul(mix(0.4, 1.3, t)));
      const axis = vec3(p2.y, 0, p2.z).mul(t.mul(t)).add(vec3(p3.x, 0, p3.y).mul(sin(t.mul(Math.PI))));
      return vec4(vec3(p0.x, 0.02, p0.z).add(axis).add(vec3(cos(th).mul(rad), t.mul(p1.x), sin(th).mul(rad))), w);
    },
    emission: null,
    media: (f) => {
      const s = shade(f);
      const vd = normalize(cameraPosition.sub(vec3(f.p0.x, 0.02, f.p0.z)).sub(vec3(0, f.p1.x.mul(f.uv.x), 0)));
      const mu = dot(sunDir, vd.negate());
      const g = 0.35, g2 = g * g;
      const hg = float(1 - g2).div(float(4 * Math.PI).mul(pow(float(1 + g2).sub(mu.mul(2 * g)), 1.5)));
      const light = sun.mul(hg).mul(4 * Math.PI * 0.6).add(sky.mul(1.4));
      const alpha = clamp(s.alpha.mul(f.aa), 0, 1);
      return vec4(fx.shared.emit(f.color.mul(light).mul(s.g.mul(0.3).add(0.8))).mul(alpha), alpha);
    },
    distortion: (f) => shade(f).distortion,
  });

  const columns: Column[] = Array.from({ length: NV }, (_, i) => {
    const u = { dev: uniform(new THREE.Vector4()), dev2: uniform(new THREE.Vector4()), dev3: uniform(new THREE.Vector4()), sand: sandU };
    const v = fx.volumes.add({ name: `Dust devil ${i + 1}`, shape: "capsule", sample: columnSample(u, fx), maxSteps: 24 });
    v.visible = false;
    v.g = 0.4;
    v.shadowTap = 0.5;
    return { v, u, used: false };
  });

  function releaseAll(fx: Fx, st: Cast): void {
    for (const dv of st.d) {
      if (dv.vol) {
        dv.vol.used = false;
        dv.vol.v.visible = false;
        dv.vol = null;
      }
      for (let i = 0; i < NH; i++) {
        dv.helix[i]?.release();
        dv.helix[i] = null;
      }
      if (dv.force !== null) fx.pool.removeForce(dv.force);
      dv.force = null;
      dv.forceObj = null;
    }
    fx.lights.release(st.light);
    st.light = null;
    if (st.shock !== null) fx.pool.removeForce(st.shock);
    st.shock = null;
    st.shockObj = null;
  }

  function braid(st: Cast, l: Look, i: number, L: number): [number, number] {
    const R = 2.0 * l.spread * (1 + 0.45 * Math.sin(1.6 * l.weave * L + (i * TAU) / N + st.ph0));
    const a = st.a0 + 0.75 * l.weave * L + (i * TAU) / N;
    return [st.cx + Math.cos(a) * R, st.cz + Math.sin(a) * R];
  }

  function dance(st: Cast, l: Look, dt: number): void {
    const steps = Math.max(1, Math.ceil(dt * 90)), h = dt / steps, d = st.d, s0 = d[0];
    const mk = st.merging ? smooth(0, 0.8, st.L - st.mergeAt) : 0;
    const k = 1.6 + 2.4 * mk, lag = 1 - Math.exp(-h * (3 + 3 * mk)), delta2 = 0.3;
    for (let n = 0; n < steps; n++) {
      const L = st.L - dt + (n + 1) * h;
      for (let i = 0; i < N; i++) {
        const a = d[i];
        if (a.absorbed) continue;
        let ux = 0, uz = 0;
        for (let j = 0; j < N; j++) {
          const b = d[j];
          if (j === i || b.absorbed) continue;
          const dx = a.x - b.x, dz = a.z - b.z, g = (13 * l.strength * b.scale * b.env) / (TAU * (dx * dx + dz * dz + delta2));
          ux += g * dz;
          uz -= g * dx;
        }
        const [bx, bz] = braid(st, l, i, L);
        let tx = bx + (st.cx - bx) * mk, tz = bz + (st.cz - bz) * mk;
        if (i > 0 && mk > 0) {
          tx += (s0.x - tx) * mk;
          tz += (s0.z - tz) * mk;
        }
        ux -= k * (a.x - tx);
        uz -= k * (a.z - tz);
        const sp = Math.hypot(ux, uz), cap = 6;
        if (sp > cap) {
          ux *= cap / sp;
          uz *= cap / sp;
        }
        a.vx += (ux - a.vx) * lag;
        a.vz += (uz - a.vz) * lag;
      }
      for (const a of d) {
        if (a.absorbed) continue;
        a.x += a.vx * h;
        a.z += a.vz * h;
      }
    }
  }

  function devilFrame(fx: Fx, c: CastCtx, st: Cast, e: Emitters, l: Look, dv: Devil, i: number, dt: number, grow: number, unwind: number, charging: boolean): void {
    const en = dv.env * dv.fade, s = dv.scale * (1 + dv.boost), H = H0 * s * grow;
    const sm = 1 - Math.exp(-dt * 3);
    dv.sx += (dv.vx - dv.sx) * sm;
    dv.sz += (dv.vz - dv.sz) * sm;
    dv.spin += ((dt * 3.4 * l.strength) / Math.sqrt(s)) * (0.4 + 0.6 * en) * (1 + 2 * dv.boost);
    dv.lx = -dv.sx * 0.45 * s + Math.sin(st.L * 1.1 + dv.ph * 3) * 0.3 * s;
    dv.lz = -dv.sz * 0.45 * s + Math.cos(st.L * 0.9 + dv.ph * 2) * 0.3 * s;
    dv.bx = Math.sin(st.L * 1.7 + dv.ph) * 0.28 * s;
    dv.bz = Math.cos(st.L * 1.4 + dv.ph * 1.3) * 0.28 * s;
    const F = dv.forceObj;
    if (F && F.type === "vortex") {
      F.pos.set(dv.x, 0, dv.z);
      F.radius = 0.45 * s;
      F.circulation = 13 * s * l.strength * en;
      F.lift = 3.6 * l.strength * en;
      F.inflow = 0.6 * l.strength * en;
      F.height = Math.max(H, 1) * 1.05;
    }
    const on = en > 0.01 ? 1 : 0, hp = dv.hp, col = dv.vol;
    if (col) {
      const rT = 0.78 * s * unwind, ra = Math.max(1.9 * rT, 2.25 * rT) + 0.5 * Math.hypot(dv.lx, dv.lz) + Math.hypot(dv.bx, dv.bz) + 0.1;
      (col.u.dev.value as THREE.Vector4).set(dv.x, dv.z, Math.max(H, 0.3), st.seedF * 5 + i * 0.37);
      (col.u.dev2.value as THREE.Vector4).set(dv.lx, dv.lz, dv.bx, dv.bz);
      (col.u.dev3.value as THREE.Vector4).set(0.24 * s * unwind, rT, -dv.spin, 1.6 * en * l.dust);
      col.v.position.set(dv.x + 0.5 * dv.lx, 0.5 * H, dv.z + 0.5 * dv.lz);
      col.v.scale.set(ra, 0.5 * H + 0.3, ra);
      col.v.visible = on > 0;
    }
    for (let j = 0; j < NH; j++) {
      const r = dv.helix[j], o = j * 5;
      if (!r) continue;
      r.p0.set(dv.x, 0.03 * l.refraction, dv.z, hp[o + 4] / TAU + st.seedF + i * 0.31);
      r.p1.set(H * hp[o + 3], hp[o + 1] * s * unwind, hp[o + 2] * s * unwind, -hp[o]);
      r.p2.set(hp[o + 4] - dv.spin * (0.85 + 0.1 * hp[o]), dv.lx, dv.lz, 0.5 * s);
      r.p3.set(dv.bx, dv.bz, 1.15, 0.38 * en * l.dust);
      r.color.copy(l.sand);
      r.intensity = on;
    }
    if (en < 0.02) return;
    if (charging) {
      e.stir.pos.set(dv.x, 0.1, dv.z);
      e.stir.radius = 0.7 * s;
      e.stir.sizeScale = 0.5 * s;
      e.stir.vel.set(0, 0.3, 0);
      fx.pool.rate(e.stir, 170 * l.dust * en, dt);
      e.leaf.pos.set(dv.x, 0.15, dv.z);
      e.leaf.radius = 0.8 * s;
      e.leaf.vel.set(0, 1.6, 0);
      fx.pool.rate(e.leaf, 30 * l.debris * en, dt);
      return;
    }
    const hn = Math.pow(fx.rand(), 1.3), bend = Math.sin(Math.PI * hn);
    e.dust.pos.set(dv.x + dv.lx * hn * hn + dv.bx * bend, hn * H, dv.z + dv.lz * hn * hn + dv.bz * bend);
    e.dust.radius = (0.25 + 0.6 * Math.pow(hn, 1.35)) * s;
    e.dust.sizeScale = s * (0.45 + 0.5 * hn);
    e.dust.vel.set(dv.sx * 0.3, 0.9, dv.sz * 0.3);
    fx.pool.rate(e.dust, 90 * l.dust * en, dt);
    e.skirt.pos.set(dv.x, 0.12, dv.z);
    e.skirt.radius = 0.75 * s;
    e.skirt.sizeScale = s;
    e.skirt.vel.set(dv.sx * 0.4, 0.25, dv.sz * 0.4);
    fx.pool.rate(e.skirt, 100 * l.dust * en, dt);
    e.mote.pos.set(dv.x, 0.3 + 1.2 * fx.rand() * s, dv.z);
    e.mote.radius = 0.6 * s;
    e.mote.vel.set(0, 1.4, 0);
    fx.pool.rate(e.mote, 70 * l.grit * en, dt);
    e.leaf.pos.set(dv.x, 0.2, dv.z);
    e.leaf.radius = 0.9 * s;
    e.leaf.vel.set(0, 2.6, 0);
    fx.pool.rate(e.leaf, 7 * l.debris * en, dt);
    e.pebble.pos.set(dv.x, 0.15, dv.z);
    e.pebble.radius = 0.55 * s;
    e.pebble.vel.set(0, 3.8, 0);
    fx.pool.rate(e.pebble, 9 * l.debris * en, dt);
    const hz = 0.15 + 0.6 * fx.rand();
    e.haze.pos.set(dv.x + dv.lx * hz * hz, hz * H, dv.z + dv.lz * hz * hz);
    e.haze.radius = 0.5 * s;
    e.haze.sizeScale = 0.5 * s;
    e.haze.vel.set(0, 0.8, 0);
    fx.pool.rate(e.haze, 6 * l.refraction * en, dt);
    const mdx = dv.x - dv.mx, mdz = dv.z - dv.mz;
    if (mdx * mdx + mdz * mdz > 0.36 && l.tracks > 0 && en > 0.4) {
      fx.ground.splat({ pattern: "line", x: dv.mx, z: dv.mz, x2: dv.x, z2: dv.z, width: 0.26 * s, radius: 0.26 * s, char: 0.45 * l.tracks * en, seed: (c.seed + i * 17 + Math.floor(st.L * 10)) % 100 });
      dv.mx = dv.x;
      dv.mz = dv.z;
    }
  }

  function buffet(fx: Fx, st: Cast, e: Emitters, l: Look, dt: number): void {
    st.hitT -= dt;
    for (let k = 0; k < st.contact.length; k++) st.contact[k] = Math.max(0, st.contact[k] - dt);
    if (st.hitT > 0) return;
    st.hitT = 0.15;
    for (let i = 0; i < N; i++) {
      const dv = st.d[i], en = dv.env * dv.fade, s = dv.scale * (1 + dv.boost), R = 1.3 * s;
      if (en < 0.2) continue;
      for (let m = 0; m < fx.targets.length && m < 3; m++) {
        const t = fx.targets[m], dx = t.pos.x - dv.x, dz = t.pos.z - dv.z;
        if (Math.hypot(dx, dz) > R) continue;
        if (st.contact[i * 3 + m] <= 0) {
          st.contact[i * 3 + m] = 1.2;
          e.kick.pos.set(t.pos.x, 0.5, t.pos.z);
          e.kick.vel.set(dz * 1.5, 1.2, -dx * 1.5);
          e.kick.sizeScale = 0.8;
          fx.pool.burst(e.kick, 40 * l.dust);
        }
      }
    }
  }

  function blowOut(fx: Fx, c: CastCtx, st: Cast, e: Emitters, l: Look): void {
    const s0 = st.d[0], s = s0.scale * (1 + s0.boost), x = s0.x, z = s0.z;
    st.collapsed = true;
    st.tc = st.L;
    for (const dv of st.d) {
      if (dv === s0) continue;
      dv.absorbed = true;
      dv.fade = 0;
      if (dv.force !== null) fx.pool.removeForce(dv.force);
      dv.force = null;
      dv.forceObj = null;
    }
    e.burst.pos.set(x, 0.3, z);
    e.burst.radius = 0.9 * s;
    e.burst.radial = 6.5 * Math.sqrt(l.size);
    e.burst.sizeScale = 1.1 * s;
    e.burst.vel.set(0, 0.5, 0);
    fx.pool.burst(e.burst, 300 * l.dust);
    e.burst.radial = 3 * Math.sqrt(l.size);
    e.burst.spread = 1.4;
    fx.pool.burst(e.burst, 140 * l.dust);
    e.burst.spread = 0.7;
    e.plume.pos.set(x, 2.2 * s, z);
    e.plume.radius = 1.0 * s;
    e.plume.sizeScale = s;
    e.plume.vel.set(0, 1.6, 0);
    fx.pool.burst(e.plume, 110 * l.dust);
    e.leafBurst.pos.set(x, 0.6, z);
    e.leafBurst.vel.set(0, 5.5, 0);
    fx.pool.burst(e.leafBurst, 70 * l.debris);
    e.pebble.pos.set(x, 0.2, z);
    e.pebble.radius = 0.8;
    e.pebble.vel.set(0, 4.5, 0);
    fx.pool.burst(e.pebble, 40 * l.debris);
    e.gust.pos.set(x, 1.2, z);
    e.gust.vel.set(0, 1, 0);
    fx.pool.burst(e.gust, 220 * l.streaks);
    fx.shocks.spawn({ pos: new THREE.Vector3(x, 0.05, z), radius0: 0.4, radius1: 6.5 * s, duration: 0.7, thickness: 0.8, distortion: 0.06 * l.refraction, ground: true, intensity: 0 });
    fx.shocks.spawn({ pos: new THREE.Vector3(x, 1.4, z), radius0: 0.4, radius1: 3.5 * s, duration: 0.4, thickness: 0.6, distortion: 0.035 * l.refraction, ground: false, intensity: 0 });
    if (l.tracks > 0) fx.ground.splat({ pattern: "ring", x, z, radius: 2.4 * s, width: 0.55 * s, char: 0.4 * l.tracks, seed: c.seed % 97 });
    st.shockObj = { type: "shell", pos: new THREE.Vector3(x, 0.8, z), radius: 0.3, width: 1.2, strength: 45 * l.strength };
    st.shock = fx.pool.addForce(st.shockObj);
    st.shockT = 0;
    fx.shake += 0.32;
    if (!fx.reduced) {
      fx.kick.addPunch(1.6, 0.1);
      fx.hitstop(0.035);
    }
    c.durations.linger = Math.min(c.durations.linger, c.t + TAIL);
  }

  function applyColors(l: Look): void {
    const hi = srgbScaled(l.sand, 1.1);
    for (const k of ["dust-devils.dust", "dust-devils.skirt", "dust-devils.burst"]) {
      const id = fx.pool.kind(k);
      if (id !== undefined) fx.pool.setColors(id, l.sand, hi);
    }
    (sandU.value as THREE.Vector3).set(l.sand.r, l.sand.g, l.sand.b);
  }

  return {
    newCast: () => new Cast(),

    phase(s: Table, fx: Fx, c: CastCtx, st: Cast, p: Phase): void {
      const l = look(s);
      applyColors(l);
      if (p === "charge") {
        releaseAll(fx, st);
        sceneLight(fx.scene, _sd, _sc, _am);
        (sun.value as THREE.Vector3).copy(_sc);
        (sky.value as THREE.Vector3).copy(_am).multiplyScalar(1 / Math.PI);
        (sunDir.value as THREE.Vector3).copy(_sd);
        st.e = cloneEmitters(E);
        st.L = st.hitT = st.shockT = 0;
        st.merging = st.collapsed = false;
        st.merged = -1;
        st.seedF = (c.seed % 997) / 997;
        st.contact.fill(0);
        st.mergeAt = l.duration;
        c.durations.linger = l.duration + MERGE + TAIL - c.durations.impact;
        st.cx = c.to.x;
        st.cz = c.to.z;
        st.a0 = Math.atan2(c.to.z - c.from.z, c.to.x - c.from.x) + Math.PI / 2 + fx.rand() * 0.6;
        st.ph0 = fx.rand() * TAU;
        for (let i = 0; i < N; i++) {
          const dv = st.d[i];
          [dv.x, dv.z] = braid(st, l, i, 0);
          dv.vx = dv.vz = dv.sx = dv.sz = 0;
          dv.scale = l.size * GAM[i];
          dv.env = 0;
          dv.fade = 1;
          dv.boost = 0;
          dv.spin = fx.rand() * TAU;
          dv.ph = fx.rand() * TAU;
          dv.absorbed = false;
          dv.mx = dv.x;
          dv.mz = dv.z;
          for (let j = 0; j < NH; j++) {
            const o = j * 5;
            dv.hp[o] = 2.0 + 1.0 * fx.rand();
            dv.hp[o + 1] = 0.22 + 0.1 * fx.rand();
            dv.hp[o + 2] = 0.8 + 0.35 * fx.rand();
            dv.hp[o + 3] = 0.82 + 0.22 * fx.rand();
            dv.hp[o + 4] = ((j + 0.35 * fx.rand()) * TAU) / NH;
            dv.helix[j] = ribs.acquire();
          }
          dv.forceObj = { type: "vortex", pos: new THREE.Vector3(dv.x, 0, dv.z), axis: UP.clone(), radius: 0.5, circulation: 0, lift: 0, inflow: 0, height: 1 };
          dv.force = fx.pool.addForce(dv.forceObj);
          dv.vol = columns.find((col) => !col.used) ?? null;
          if (dv.vol) dv.vol.used = true;
        }
        st.light = fx.lights.acquire();
        const L = fx.lights.get(st.light);
        if (L) {
          L.range = 5;
          L.intensity = 0;
          L.color.copy(l.air).lerp(l.sand, 0.4);
        }
      } else if (p === "release") {
        fx.lights.release(st.light);
        st.light = null;
        fx.shake += 0.12;
        const e = st.e;
        if (!e) return;
        e.gust.pos.copy(c.from);
        e.gust.vel.subVectors(c.to, c.from).setY(0).setLength(7);
        fx.pool.burst(e.gust, 120 * l.streaks);
        for (const dv of st.d) {
          const sc = dv.scale;
          e.skirt.pos.set(dv.x, 0.12, dv.z);
          e.skirt.radius = 0.7 * sc;
          e.skirt.sizeScale = sc;
          e.skirt.vel.set(0, 0.6, 0);
          fx.pool.burst(e.skirt, 70 * l.dust);
          e.leafBurst.pos.set(dv.x, 0.3, dv.z);
          e.leafBurst.vel.set(0, 3.5, 0);
          fx.pool.burst(e.leafBurst, 8 * l.debris);
          fx.shocks.spawn({ pos: new THREE.Vector3(dv.x, 0.05, dv.z), radius0: 0.2, radius1: 3.2 * sc, duration: 0.5, thickness: 0.5, distortion: 0.04 * l.refraction, ground: true, intensity: 0 });
        }
      } else if (p === "done") releaseAll(fx, st);
    },

    update(s: Table, fx: Fx, c: CastCtx, st: Cast, dt: number): void {
      const l = look(s), d = st.d;
      const e = st.e ?? (st.e = cloneEmitters(E));
      if (c.phase === "charge") {
        const k = Math.min(1, c.t / c.durations.charge);
        e.gather.pos.copy(c.from);
        fx.pool.rate(e.gather, 520 * l.streaks * (0.3 + 0.7 * k), dt);
        const L = fx.lights.get(st.light);
        if (L) {
          L.pos.copy(c.from);
          L.intensity = 3 * k;
        }
        for (let i = 0; i < N; i++) {
          d[i].env = 0.25 + 0.45 * k;
          devilFrame(fx, c, st, e, l, d[i], i, dt, 0.12 + 0.16 * k, 1.25 - 0.25 * k, true);
        }
        return;
      }
      st.L += dt;
      const L = st.L;
      if (!st.merging && L >= st.mergeAt) st.merging = true;
      if (!st.collapsed) dance(st, l, dt);
      const s0 = d[0];
      if (st.merging && !st.collapsed) {
        let left = 0;
        for (let i = 1; i < N; i++) {
          const dv = d[i];
          if (dv.absorbed) continue;
          if (dv.fade < 1) dv.fade = Math.max(0, dv.fade - dt / 0.3);
          else if (Math.hypot(dv.x - s0.x, dv.z - s0.z) < 0.5 * (dv.scale + s0.scale)) {
            dv.fade -= 1e-3;
            s0.boost += 0.2;
            e.kick.pos.set(s0.x, 0.6, s0.z);
            e.kick.vel.set(0, 2, 0);
            e.kick.sizeScale = 1.2 * s0.scale;
            fx.pool.burst(e.kick, 70 * l.dust);
            fx.shake += 0.08;
          }
          if (dv.fade <= 0) {
            dv.absorbed = true;
            if (dv.force !== null) fx.pool.removeForce(dv.force);
            dv.force = null;
            dv.forceObj = null;
          } else left++;
        }
        if (left === 0 && st.merged < 0) st.merged = L;
        if ((st.merged >= 0 && L > st.merged + 0.5) || L > st.mergeAt + MERGE) blowOut(fx, c, st, e, l);
      }
      const up = smooth(0, 0.6, L), grow = 0.28 + 0.72 * backOut(L / 0.55);
      for (let i = 0; i < N; i++) {
        const dv = d[i];
        if (dv.absorbed && i > 0) {
          dv.env = 0;
          devilFrame(fx, c, st, e, l, dv, i, dt, grow, 1, false);
          continue;
        }
        let g = grow, unwind = 1;
        if (st.collapsed) {
          const x = smooth(0, 0.9, L - st.tc);
          dv.env = 1 - x;
          unwind = 1 + 1.3 * x;
          g = grow * (1 + 0.25 * x);
        } else dv.env = 0.55 + 0.45 * up;
        dv.boost = Math.min(dv.boost, 0.5);
        devilFrame(fx, c, st, e, l, dv, i, dt, g, unwind, false);
      }
      buffet(fx, st, e, l, dt);
      if (st.shock !== null && st.shockObj && st.shockObj.type === "shell") {
        st.shockT += dt;
        const x = st.shockT / 0.7;
        if (x >= 1) {
          fx.pool.removeForce(st.shock);
          st.shock = null;
          st.shockObj = null;
        } else {
          st.shockObj.radius = 0.3 + 7 * Math.sqrt(x);
          st.shockObj.strength = 45 * l.strength * (1 - x);
        }
      }
    },
  };
}

