// Solar Flare for three.js games (the light element's hero spell): a miniature sun ignites over a
// holy sigil at the focus, flies, and bursts into a flare: the prominence lifts off, an arcade of
// post-flare loops forms and drains, two flare ribbons burn on the floor. See the Z3D engine's
// solar_flare.rs for the full description; the two are kept alike. Ported from Ultra Elements'
// light/solar-flare.js (MIT, see the pack's LICENSE-ultra-elements). Settings, presets, timings and
// particle kinds are in solar-flare.spell.toml.

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import type { Expr } from "../fx";
import { Emitter, type Force } from "../pool";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Sigil } from "../sigils";
import type { Ribbon, AnalyticRibbons } from "../trails";
import type { Volume } from "../volumes";
import type { Table } from "../toml";
import { newLook, Stars } from "./star";

const { clamp, cos, float, length, mix, select, sin, smoothstep, abs, fract, normalize, cross, pow, max, exp, uniform, vec3, vec4 } = TSL as Expr;

const MAX_SUNS = 3;
const SURF = 4, SS = 5;
const ARC = 9, AS = 10, RS = 20;
const ROPE = ARC;
const NL = ARC + 1, MAXSTR = ARC * AS + RS;
const TAU = Math.PI * 2;
const UP = new THREE.Vector3(0, 1, 0);

const sstep = (e0: number, e1: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - e0) / (e1 - e0)));
  return t * t * (3 - 2 * t);
};
const easeOutBack = (x: number) => 1 + 2.70158 * (x - 1) ** 3 + 1.70158 * (x - 1) ** 2;

interface Look {
  size: number; speed: number; intensity: number; pulse: number; loops: number; flare: number; granules: number; corona: number; sparks: number; glow: number; haze: number;
  core: THREE.Color; glowCol: THREE.Color; loopCol: THREE.Color; lightCol: THREE.Color; promCol: THREE.Color;
}

function look(s: Table): Look {
  const core = colour(s, "core", "#ffd27a"), glowCol = colour(s, "color", "#ff560c");
  return {
    size: number(s, "size", 1), speed: number(s, "speed", 8), intensity: number(s, "intensity", 1), pulse: number(s, "pulse", 1), loops: number(s, "loops", 1),
    flare: number(s, "flare", 1), granules: number(s, "granules", 8), corona: number(s, "corona", 1), sparks: number(s, "sparks", 1), glow: number(s, "glow", 1), haze: number(s, "haze", 1),
    core, glowCol, loopCol: glowCol.clone().lerp(core, 0.45), lightCol: glowCol.clone().lerp(core, 0.5), promCol: glowCol.clone().lerp(core, 0.2),
  };
}

class Emitters {
  gather: Emitter; motes: Emitter; spark: Emitter; footSpark: Emitter; plasma: Emitter; ember: Emitter; rain: Emitter;
  constructor(kind: (n: string) => number) {
    this.gather = new Emitter(kind("mote"), "shell", 1.6, 0.2, -2.8);
    this.gather.lifeScale = 0.32 / 2.5;   // the original's emitter life: the motes die as they arrive
    this.motes = new Emitter(kind("mote"), "disk", 1.5, 0.6, 0);
    this.spark = new Emitter(kind("spark"), "sphere", 0.25, 3, 5);
    this.footSpark = new Emitter(kind("spark"), "sphere", 0.08, 2.2, 2.5);
    this.plasma = new Emitter(kind("plasma"), "shell", 0.4, 0.5, 0.3);
    this.ember = new Emitter(kind("ember"), "disk", 1.2, 0.6, 0);
    this.rain = new Emitter(kind("rain"), "sphere", 0.05, 0.3, 0);
  }
  clone(): Emitters {
    const e = Object.create(Emitters.prototype) as Emitters;
    for (const k of Object.keys(this) as (keyof Emitters)[]) (e as unknown as Record<string, Emitter>)[k] = (this[k] as Emitter).clone();
    return e;
  }
}

const v3s = (n: number) => Array.from({ length: n }, () => new THREE.Vector3());

export class Cast {
  em: Emitters | null = null;
  star: number | null = null;
  burst: number | null = null;
  light: number | null = null;
  sigil: Sigil | null = null;
  force: number | null = null;
  forceObj: Force | null = null;
  rib: (number | null)[] = [null, null];
  str: (Ribbon | null)[] = [];
  sl = new Uint8Array(MAXSTR);
  ss = new Float32Array(MAXSTR);
  la = v3s(SURF); lb = v3s(SURF); lt0 = new Float32Array(SURF).fill(-99); llife = new Float32Array(SURF).fill(1); lh = new Float32Array(SURF);
  fa = v3s(NL); fb = v3s(NL); fu = v3s(NL); fh = new Float32Array(NL); fw = new Float32Array(NL); fdelay = new Float32Array(NL);
  G = new THREE.Vector3(); P = new THREE.Vector3(0, 0, -1); Q = new THREE.Vector3(1, 0, 0);
  R0 = 0.5; dist = 0; total = 1; ph = 0; pulse = 0; splatT = 0; frame = 0; age = 0; shockR = 0; rot = 0; ribT = 0; flash = 0; starSeed = 0;
}

interface Burst {
  v: Volume;
  busy: boolean;
  u: { burst: Expr; pos: Expr; core: Expr; col: Expr };
}

const _a = new THREE.Vector3(), _b = new THREE.Vector3(), _c = new THREE.Vector3(), _m = new THREE.Vector3(), _e = new THREE.Vector3(), _v = new THREE.Vector3();

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const kind = (n: string) => fx.pool.kind(`solar-flare.${n}`) ?? 0;
  const emitters = new Emitters(kind);
  const stars = new Stars(fx, "Solar Flare", MAX_SUNS);
  const sh = fx.shared;
  const bursts: Burst[] = Array.from({ length: MAX_SUNS }, (_, i) => {
    const u = { burst: uniform(new THREE.Vector4(1, 0, 0, 0)), pos: uniform(new THREE.Vector3()), core: uniform(new THREE.Color()), col: uniform(new THREE.Color()) };
    const v = fx.volumes.add({
      name: `Solar Flare burst ${i}`, shape: "sphere", maxSteps: 16,
      sample: (pw: Expr) => {
        // a turbulent plasma bubble that hollows out as it grows and cools from core to limb colour
        const R = u.burst.x, age = u.burst.y;
        const q = pw.sub(u.pos).div(R);
        const r = length(q);
        const np = q.mul(0.45).add(vec3(u.burst.w, age.mul(-0.25), u.burst.w.mul(0.61)));
        const n1 = sh.noise3(np), n2 = sh.noise3(np.mul(1.9).add(vec3(0.13, 0.4, 0.7)));
        const b = smoothstep(0.3, 0.75, n1.mul(0.7).add(n2.mul(0.3)));
        const hollow = smoothstep(0, 0.35, age), rr = r.add(n2.sub(0.5).mul(0.3));
        const t1 = clamp(rr.sub(1).div(-0.25), 0, 1), e0 = hollow.mul(0.55).add(0.05), e1 = hollow.mul(0.45).add(0.35);
        const t2 = clamp(rr.sub(e0).div(e1.sub(e0)), 0, 1);
        const shell = t1.mul(t1).mul(float(3).sub(t1.mul(2))).mul(t2).mul(t2).mul(float(3).sub(t2.mul(2)));
        const heat = clamp(float(1.15).sub(age.mul(2.6)).add(b.mul(0.45)).sub(r.mul(0.3)), 0, 1);
        const em = mix(u.col, u.core, heat.mul(heat)).mul(heat.mul(0.88).add(0.12).mul(shell).mul(b.mul(1.6).add(0.15)).mul(u.burst.z).div(R));
        return { sigma: R.mul(1e-6), albedo: vec3(0), emission: select(r.greaterThan(1), vec3(0), em) };
      },
    });
    return { v, busy: false, u };
  });
  const loops: AnalyticRibbons = fx.trails.ribbons({
    name: "Solar Flare loops", max: 224, segments: 40,
    path: (t: Expr, r: Expr) => {
      const A = r.p0.xyz, ch = r.p1.xyz.sub(A), U = r.p2.xyz;
      const s = sin(t.mul(Math.PI)), lift = pow(max(s, 0), 0.6);
      const side = normalize(cross(ch, U).add(vec3(1e-6)));
      const ph = fract(sin(r.p3.x.mul(91.7)).mul(4375.85)).mul(6.2832).add(t.mul(r.p3.y).mul(6.2832)).add(sh.time.mul(0.25));
      const p = A.add(ch.mul(t.add(r.p3.z.mul(t.sub(0.5)).mul(lift)))).add(U.mul(r.p1.w.mul(lift)))
        .add(side.mul(cos(ph)).add(U.mul(sin(ph))).mul(r.p2.w.mul(r.p3.x).mul(s.mul(0.75).add(0.25))));
      return vec4(p, r.p0.w.mul(s.mul(0.45).add(0.55)));
    },
    emission: (f: Expr) => {
      const y = f.uv.y, s = abs(f.uv.x.mul(2).sub(1)), sd = f.p3.x.mul(13), heat = f.p3.w, tm = sh.time;
      const core = exp(y.mul(y).mul(-4));
      const patchy = smoothstep(0.38, 0.8, sh.noise3v(vec3(f.uv.x.mul(2.3).add(sd), sd.mul(0.37), tm.mul(0.04))).r)
        .mul(smoothstep(0.3, 0.7, sh.noise3v(vec3(f.uv.x.mul(7.1).add(sd.mul(1.7)), sd.mul(0.53).add(0.4), tm.mul(0.07))).r).mul(0.65).add(0.35));
      const k = smoothstep(0.55, 0.85, sh.noise3v(vec3(s.mul(2).sub(tm.mul(0.45)), sd.mul(0.71), sd.mul(0.11).add(0.5))).r);
      const feet = exp(float(1).sub(s).mul(-10)), top = exp(s.mul(s).mul(-14));
      const body = patchy.mul(0.94).add(0.06).mul(mix(s.mul(s).mul(0.75).add(0.25), 1, heat));
      return f.color.mul(core).mul(body.mul(0.7).add(heat.mul(0.7).add(0.3).mul(top)).add(feet.mul(1.1)).add(k.mul(1.6).mul(float(1).sub(heat.mul(0.5))))).mul(f.aa);
    },
  });
  const star = newLook();

  const placeStar = (d: Cast, pos: THREE.Vector3, R: number, I: number, l: Look) => {
    star.a.set(pos.x, pos.y, pos.z, R);
    star.b.set(l.granules, 0.3, d.pulse * l.pulse * 0.35, I);
    star.c.set(0.9 * l.corona, 2.6, 0.3, 0.06 * l.haze);
    star.d.set(d.starSeed, 0.66, 0.5, 0);
    star.core.copy(l.core);
    star.limb.copy(l.glowCol);
    stars.place(d.star, star);
  };
  const dropStar = (d: Cast) => {
    stars.release(d.star);
    d.star = null;
  };
  const dropBurst = (d: Cast) => {
    if (d.burst === null) return;
    bursts[d.burst].v.visible = false;
    bursts[d.burst].busy = false;
    d.burst = null;
  };
  const dropStrands = (d: Cast) => {
    for (const h of d.str) h?.release();
    d.str = [];
  };
  const takeStrands = (d: Cast, n: number) => {
    dropStrands(d);
    for (let k = 0; k < n; k++) {
      const h = loops.acquire();
      if (!h) break;
      h.intensity = 0;
      d.str.push(h);
      d.ss[k] = fx.rand();
    }
  };
  const splat = (fx: Fx, x: number, z: number, radius: number, heat: number, char: number, glow: number, pattern: string, seed: number) =>
    fx.ground.splat({ x, z, radius, heat, char, glow, pattern, seed: seed % 100 });
  const pulseClock = (c: CastCtx, d: Cast) => {
    const T = 0.55, n = Math.floor(c.age / T), tp = c.age - n * T;
    d.pulse = tp < 0.08 ? tp / 0.08 : Math.exp(-(tp - 0.08) / 0.2);
  };
  const spawnLoop = (fx: Fx, c: CastCtx, d: Cast, i: number) => {
    const z = 2 * fx.rand() - 1, az = fx.rand() * TAU, s = Math.sqrt(1 - z * z);
    _m.set(s * Math.cos(az), z, s * Math.sin(az));
    _v.subVectors(c.pos, fx.camera).normalize();
    _m.addScaledVector(_v, -_v.dot(_m) * 0.7).normalize();
    const a = 0.3 * (sh.time.value as number), ca = Math.cos(a), sa = Math.sin(a);
    _m.set(ca * _m.x - sa * _m.z, _m.y, sa * _m.x + ca * _m.z);
    _e.set(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).cross(_m);
    if (_e.lengthSq() < 1e-6) _e.set(1, 0, 0).cross(_m);
    _e.normalize();
    const ang = 0.14 + 0.22 * fx.rand();
    d.la[i].copy(_m).multiplyScalar(Math.cos(ang)).addScaledVector(_e, -Math.sin(ang));
    d.lb[i].copy(_m).multiplyScalar(Math.cos(ang)).addScaledVector(_e, Math.sin(ang));
    d.lt0[i] = c.age;
    d.llife[i] = 0.8 + 0.7 * fx.rand();
    d.lh[i] = 0.3 + 0.5 * fx.rand();
  };
  const surfaceLoops = (fx: Fx, c: CastCtx, d: Cast, l: Look, R: number, gate: number) => {
    const a = 0.3 * (sh.time.value as number), ca = Math.cos(a), sa = Math.sin(a), C = c.pos;
    for (let i = 0; i < SURF; i++) {
      let x = (c.age - d.lt0[i]) / d.llife[i];
      if (x >= 1 || x < 0) {
        spawnLoop(fx, c, d, i);
        x = 0;
      }
      const h = d.lh[i] * (1 - (1 - Math.min(x / 0.3, 1)) ** 3) * (1 - 0.2 * sstep(0.6, 1, x));
      const vis = sstep(0, 0.18, x) * (1 - sstep(0.65, 1, x)), heat = 1 - sstep(0.2, 0.9, x);
      const A = d.la[i], B = d.lb[i];
      _a.set(ca * A.x + sa * A.z, A.y, -sa * A.x + ca * A.z);
      _b.set(ca * B.x + sa * B.z, B.y, -sa * B.x + ca * B.z);
      _c.addVectors(_a, _b);
      const sag = R * (1 - 0.5 * _c.length());
      _c.normalize();
      for (let s = 0; s < SS; s++) {
        const hd = d.str[i * SS + s];
        if (!hd) continue;
        hd.p0.set(C.x + _a.x * R, C.y + _a.y * R, C.z + _a.z * R, 0.014 * R);
        hd.p1.set(C.x + _b.x * R, C.y + _b.y * R, C.z + _b.z * R, sag + h * R);
        hd.p2.set(_c.x, _c.y, _c.z, 0.07 * R);
        hd.p3.set(d.ss[i * SS + s], 0.6, 0.35, heat);
        hd.color.copy(l.glowCol).lerp(l.core, heat);
        hd.intensity = 5 * l.loops * l.intensity * vis * gate * (0.75 + 0.25 * Math.sin(c.age * (5 + s) + s * 2.1));
      }
    }
  };
  const releaseAll = (fx: Fx, d: Cast) => {
    dropStar(d);
    dropBurst(d);
    dropStrands(d);
    fx.lights.release(d.light);
    fx.lights.release(d.rib[0]);
    fx.lights.release(d.rib[1]);
    d.light = d.rib[0] = d.rib[1] = null;
    d.sigil?.release();
    d.sigil = null;
    if (d.force !== null) fx.pool.removeForce(d.force);
    d.force = null;
    d.forceObj = null;
  };
  const marks = (fx: Fx, at: THREE.Vector3, reach: number, amount: (dist: number) => number) => {
    for (const t of fx.targets) {
      const dist = Math.hypot(t.pos.x - at.x, t.pos.z - at.z);
      if (dist < reach) fx.mark(t.object, (s) => (s.burn = Math.max(s.burn, amount(dist))));
    }
  };

  const layout = (fx: Fx, d: Cast, fl: number) => {
    const G = d.G, Pv = d.P, Qv = d.Q;
    const lean = 0.2 + 0.25 * fx.rand();
    for (let j = 0; j < ARC; j++) {
      const u = j / (ARC - 1);
      const along = (u - 0.5) * 2.8 * fl + 0.06 * fl * (fx.rand() - 0.5);
      const w = fl * (0.4 + 0.14 * fx.rand() + 0.1 * u), shf = 0.18 * fl * (1 - u);
      d.fa[j].copy(G).addScaledVector(Pv, along + shf).addScaledVector(Qv, -w);
      d.fb[j].copy(G).addScaledVector(Pv, along - shf).addScaledVector(Qv, w);
      d.fu[j].copy(UP).addScaledVector(Pv, lean + 0.1 * (fx.rand() - 0.5)).addScaledVector(Qv, 0.16 * (fx.rand() - 0.5)).normalize();
      d.fh[j] = fl * (0.9 + 0.3 * u + 0.45 * fx.rand());
      d.fw[j] = 0.06 * fl;
      d.fdelay[j] = 0.1 + 0.11 * j;
    }
    d.fa[ROPE].copy(G).addScaledVector(Pv, -2.1 * fl).addScaledVector(Qv, 0.15 * fl);
    d.fb[ROPE].copy(G).addScaledVector(Pv, 2.1 * fl).addScaledVector(Qv, -0.15 * fl);
    d.fu[ROPE].copy(UP).addScaledVector(Qv, 0.12).normalize();
    d.fdelay[ROPE] = 0;
  };

  const slam = (fx: Fx, c: CastCtx, d: Cast, l: Look) => {
    const I = l.intensity, fl = l.flare * l.size, pos = c.pos, em = d.em!;
    d.G.set(pos.x, 0, pos.z);
    d.age = 0;
    d.ribT = 0;
    const G = d.G;
    d.flash = Math.max(d.flash, 0.35 * I);
    fx.shake += 0.5;
    if (!fx.reduced) {
      fx.kick.addPunch(2.5, 0.08);
      fx.hitstop(0.06);
    }
    d.P.set(c.dir.x, 0, c.dir.z);
    if (d.P.lengthSq() < 1e-6) d.P.set(0, 0, -1);
    d.P.normalize();
    d.Q.set(-d.P.z, 0, d.P.x);
    layout(fx, d, fl);
    takeStrands(d, MAXSTR);
    for (let k = 0; k < d.str.length; k++) d.sl[k] = k < ARC * AS ? Math.floor(k / AS) : ROPE;
    for (let k = 0; k < Math.min(d.str.length, ARC * AS); k++) if (k % AS) d.ss[k] = ((k % AS) - 1 + fx.rand()) / (AS - 1);
    d.burst = bursts.findIndex((b) => !b.busy);
    if (d.burst < 0) d.burst = null;
    else {
      const b = bursts[d.burst];
      b.busy = true;
      b.v.visible = true;
      b.v.floor = null;
      b.v.position.copy(pos);
      b.v.scale.setScalar(0.4);
      (b.u.burst.value as THREE.Vector4).set(0.35, 0, 0, 0);
      (b.u.pos.value as THREE.Vector3).copy(pos);
    }
    em.spark.pos.copy(pos); em.spark.radius = 0.3; em.spark.vel.set(0, 2, 0); fx.pool.burst(em.spark, 30 * l.sparks);
    em.plasma.pos.copy(pos); em.plasma.radius = 0.5; em.plasma.vel.set(0, 1.5, 0); em.plasma.radial = 2.5; fx.pool.burst(em.plasma, 160 * l.sparks); em.plasma.radial = 0.3;
    em.motes.pos.copy(G).setY(G.y + 0.05); em.motes.radius = 1.6 * fl; em.motes.vel.set(0, 3, 0); em.motes.spread = 1.4; fx.pool.burst(em.motes, 90 * l.sparks); em.motes.spread = 0.6;
    fx.shocks.spawn({ pos: G.clone().setY(G.y + 0.02), radius0: 0.5, radius1: 7 * fl, duration: 0.7, thickness: 0.7, distortion: 0.04 * l.haze, color: l.glowCol, intensity: 0.25 * I, ground: true });
    fx.shocks.spawn({ pos: pos.clone(), radius0: 0.3, radius1: 4.5 * fl, duration: 0.45, thickness: 0.9, distortion: 0.09 * l.haze, color: l.glowCol, intensity: 0, ground: false });
    splat(fx, G.x, G.z, 1.2 * fl, 0.9, 0.35, 0, "noise", c.seed);
    splat(fx, G.x, G.z, 0.9 * fl, 0, 0, 1.6 * l.glow, "radial", c.seed + 2);
    fx.impacts.add("holy", _a.copy(G).setY(G.y + 0.8), 3.2 * fl, 1.3 * l.glow, 4, l.lightCol);
    fx.impacts.add("scorch", G, 1.6 * fl, 0.6, 6, l.glowCol);
    d.shockR = 0.3;
    d.forceObj = { type: "shell", pos: pos.clone(), radius: 0.3, width: 1.2, strength: 60 * l.flare };
    d.force = fx.pool.addForce(d.forceObj);
    const L = fx.lights.get(d.light);
    if (L) {
      L.range = 12 * Math.sqrt(fl);
      L.pos.copy(G).setY(G.y + 1.4);
    }
    for (let r = 0; r < 2; r++) {
      d.rib[r] = fx.lights.acquire();
      const h = fx.lights.get(d.rib[r]);
      if (h) {
        h.range = 6 * Math.sqrt(fl);
        h.intensity = 0;
        h.shadows = false;
        h.color.copy(l.lightCol);
      }
    }
    const reach = 3.2 * fl;
    marks(fx, pos, reach, (dist) => 1 - dist / reach + 0.3);
  };

  const flare = (fx: Fx, c: CastCtx, d: Cast, l: Look, tt: number, lx: number, dt: number) => {
    const fl = l.flare * l.size, fade = 1 - sstep(0.55, 1, lx), I = l.intensity, em = d.em!;
    const xr = tt / 1.5;
    for (let k = 0; k < d.str.length; k++) {
      const h = d.str[k];
      if (!h) continue;
      const j = d.sl[k], sd = d.ss[k];
      const A = d.fa[j], B = d.fb[j], Uv = d.fu[j];
      if (j === ROPE) {
        const hgt = fl * (0.6 + 7.5 * Math.pow(Math.min(xr, 1.3), 1.8));
        h.p0.set(A.x, A.y, A.z, 0.06 * fl * (1 + xr) * (1.4 - 0.8 * sd));
        h.p1.set(B.x, B.y, B.z, hgt);
        h.p2.set(Uv.x, Uv.y, Uv.z, fl * (0.18 + 0.5 * xr));
        h.p3.set(sd, 1.6, 0.55, 0.55);
        h.color.copy(l.promCol).lerp(l.core, 0.6 * (1 - sd * sd));
        h.intensity = 1.3 * (1 - 0.5 * sd * sd) * l.loops * I * sstep(0, 0.08, tt) * (1 - sstep(0.4, 0.9, xr)) * (0.7 + 0.3 * Math.sin(tt * 9 + sd * 20));
        continue;
      }
      const x = tt - d.fdelay[j], g = easeOutBack(Math.min(1, Math.max(0, x / 0.45))), on = sstep(0, 0.1, x);
      const heat = 1 - sstep(0.8, 2.6, x), haze = k % AS === 0;
      h.p0.set(A.x, A.y, A.z, (haze ? 0.42 : 0.009 + 0.016 * (1 - sd)) * fl);
      h.p1.set(B.x, B.y, B.z, d.fh[j] * g * (1 + 0.06 * lx));
      h.p2.set(Uv.x, Uv.y, Uv.z, haze ? 0 : d.fw[j] * (1 + 0.5 * lx));
      h.p3.set(sd, (k % 7 === 3 ? -1 : 1) * (0.7 + 0.9 * ((k * 0.618) % 1)), 0.25, heat);
      h.color.copy(l.glowCol).lerp(l.core, heat * (1 - 0.8 * sd * sd));
      h.intensity = (haze ? 3 : 0.75 * (1 - 0.75 * sd * sd)) * l.loops * I * on * fade * (1 + 1.5 * Math.exp(-Math.max(x, 0) / 0.2)) * (0.75 + 0.25 * Math.sin(tt * (3 + 4 * sd) + k * 1.7));
    }
    const G = d.G, Pv = d.P, Qv = d.Q, w = fl * (0.45 + 0.55 * sstep(0.1, 2.6, tt)), Lr = 1.6 * fl;
    for (let r = 0; r < 2; r++) {
      const lt = fx.lights.get(d.rib[r]), sgn = r ? 1 : -1;
      if (!lt) continue;
      lt.pos.copy(G).addScaledVector(Qv, sgn * w).setY(G.y + 0.5);
      lt.intensity = 18 * I * l.glow * sstep(0.05, 0.3, tt) * (1 - sstep(0.35, 0.95, lx)) * (0.85 + 0.15 * Math.sin(tt * 13 + r * 2));
    }
    d.ribT -= dt;
    if (d.ribT <= 0 && lx < 0.6) {
      d.ribT = 0.12;
      for (let r = 0; r < 2; r++) {
        const sgn = r ? 1 : -1, u0 = (fx.rand() - 0.65) * 2 * Lr, len = (0.25 + 0.5 * fx.rand()) * Lr;
        const q0 = sgn * w + 0.12 * fl * (fx.rand() - 0.5), q1 = sgn * w + 0.12 * fl * (fx.rand() - 0.5);
        _a.copy(G).addScaledVector(Pv, u0).addScaledVector(Qv, q0);
        _b.copy(G).addScaledVector(Pv, u0 + len).addScaledVector(Qv, q1);
        const glow = (0.5 + 0.9 * fx.rand()) * l.glow * (1 - lx), width = (0.05 + 0.07 * fx.rand()) * fl;
        fx.ground.splat({ x: _a.x, z: _a.z, x2: _b.x, z2: _b.z, radius: 0.3, heat: 0.12, char: 0.04, glow, pattern: "line", seed: (c.seed + 40 + r + (d.frame & 31)) % 100, width });
      }
    }
    if (lx < 0.6) {
      for (let s = 0; s < 2; s++) {
        const f = (d.frame * 2 + s) % (ARC * 2), j = f >> 1;
        if (tt < d.fdelay[j]) continue;
        em.footSpark.pos.copy(f & 1 ? d.fb[j] : d.fa[j]).setY(d.G.y + 0.05);
        em.footSpark.vel.set(0, 2.2, 0);
        fx.pool.rate(em.footSpark, 160 * l.sparks * (1 - lx / 0.6), dt);
      }
    }
    if (tt > 0.6 && lx < 0.85 && d.str.length) {
      const k = Math.min(d.str.length - 1, Math.floor(fx.rand() * Math.min(d.str.length, ARC * AS))), t = 0.3 + 0.4 * fx.rand();
      const h = d.str[k];
      if (h && tt > d.fdelay[d.sl[k]] + 0.5) {
        loopPoint(h, t, em.rain.pos);
        em.rain.vel.set(0, -0.5, 0);
        fx.pool.rate(em.rain, 110 * l.loops * (1 - lx), dt);
      }
    }
  };

  const aftermath = (fx: Fx, c: CastCtx, d: Cast, l: Look, dt: number) => {
    const I = l.intensity, em = d.em!;
    d.age += dt;
    const tt = d.age, lx = c.phase === "linger" ? c.t / c.durations.linger : 0;
    if (d.star !== null) {
      const R = d.R0 * (1 + 0.5 * sstep(0, 0.04, tt)) * (1 - sstep(0.03, 0.14, tt));
      placeStar(d, c.pos, R, 6 * I * (1 + 3 * sstep(0, 0.05, tt)), l);
      if (R <= 1e-3) dropStar(d);
    }
    if (d.burst !== null) {
      if (tt > 0.6) dropBurst(d);
      else {
        const b = bursts[d.burst], fl = l.flare * l.size, R = 0.3 + 0.65 * fl * (1 - Math.exp(-tt * 9));
        b.v.position.copy(c.pos);
        b.v.scale.setScalar(R * 1.02);
        (b.u.burst.value as THREE.Vector4).set(R, tt, 1.5 * I * (1 - sstep(0.08, 0.45, tt)), (c.seed % 89) * 0.37);
        (b.u.pos.value as THREE.Vector3).copy(c.pos);
        (b.u.core.value as THREE.Color).copy(l.core);
        (b.u.col.value as THREE.Color).copy(l.glowCol);
      }
    }
    flare(fx, c, d, l, tt, lx, dt);
    const G = d.G, fl = l.flare * l.size;
    const F = d.forceObj;
    if (F && F.type === "shell") {
      d.shockR += dt * 14;
      F.radius = d.shockR;
      F.strength = 60 * l.flare * Math.max(0, 1 - d.shockR / 8);
      if (d.shockR > 8 && d.force !== null) {
        fx.pool.removeForce(d.force);
        d.forceObj = { type: "vortex", pos: G.clone(), axis: new THREE.Vector3(0, 1, 0), radius: 1.1 * fl, circulation: 3, lift: 2.4, inflow: 0.6, height: 4 * fl };
        d.force = fx.pool.addForce(d.forceObj);
      }
    }
    if (d.forceObj && d.forceObj.type === "vortex") d.forceObj.lift = 2.4 * (1 - lx);
    const L = fx.lights.get(d.light);
    if (L) {
      L.pos.copy(G).setY(G.y + 1.4 * fl + 1.5 * sstep(0, 1.2, tt));
      const flick = 0.85 + 0.15 * Math.sin(c.age * 29 + c.seed) * Math.sin(c.age * 11.3);
      L.intensity = (100 * Math.exp(-tt / 0.14) + 34 * (1 - lx) ** 1.5 * flick) * I;
    }
    if (lx < 0.8) {
      em.motes.pos.copy(G).setY(G.y + 0.05); em.motes.radius = 1.4 * fl; em.motes.vel.set(0, 1.4, 0); fx.pool.rate(em.motes, 60 * l.sparks * (1 - lx), dt);
      em.ember.pos.copy(G).setY(G.y + 0.1); em.ember.radius = 1.2 * fl; em.ember.vel.set(0, 1.2, 0); fx.pool.rate(em.ember, 60 * l.sparks * (1 - lx), dt);
    }
    marks(fx, G, 2 * fl, () => 0.6 * (1 - lx));
  };

  return {
    newCast: () => new Cast(),

    travel(s, fx, c, d, dt) {
      return travelStep(look(s), fx, c, d, dt);
    },

    phase(s, fx, c, d, p: Phase) {
      const l = look(s);
      if (p === "charge") {
        releaseAll(fx, d);
        Object.assign(d, new Cast());
        d.em = emitters.clone();
        d.R0 = 0.5 * l.size;
        d.total = c.from.distanceTo(c.to);
        d.ph = fx.rand() * TAU;
        d.rot = (c.seed % 628) / 100;
        d.starSeed = (c.seed % 97) * 0.173;
        d.star = stars.acquire();
        placeStar(d, c.from, 0, 0, l);
        d.light = fx.lights.acquire();
        const L = fx.lights.get(d.light);
        if (L) {
          L.range = 7;
          L.intensity = 0;
          L.shadows = true;
          L.color.copy(l.lightCol);
          L.pos.copy(c.from);
        }
        d.sigil = fx.sigils.acquire({ style: "holy", pos: c.from.clone().addScaledVector(c.dir, 0.05), normal: c.dir.clone(), radius: 0.95 * l.size, color: l.loopCol, seed: c.seed % 1000, rotation: d.rot, reveal: 0, intensity: 0 });
        takeStrands(d, SURF * SS);
      } else if (p === "release") {
        d.flash = Math.max(d.flash, 0.08 * l.intensity);
        fx.shake += 0.15;
        const em = d.em!;
        em.spark.pos.copy(c.from);
        em.spark.radius = d.R0;
        em.spark.vel.copy(c.dir).multiplyScalar(4);
        fx.pool.burst(em.spark, 120 * l.sparks);
      } else if (p === "impact") slam(fx, c, d, l);
      else if (p === "done") releaseAll(fx, d);
    },

    update(s, fx, c, d, dt) {
      const l = look(s), I = l.intensity, em = d.em;
      d.frame++;
      d.rot += dt * (c.phase === "charge" ? 1.4 : 3);
      d.flash *= Math.exp(-dt * 7);
      fx.kick.level += d.flash;
      if (d.sigil) d.sigil.rotation = d.rot;
      if (!em) return;
      if (c.phase === "charge") {
        const k = c.t / c.durations.charge;
        const R = d.R0 * easeOutBack(sstep(0.12, 0.72, k)) * (1 - 0.12 * sstep(0.82, 1, k)) * (1 + 0.03 * Math.sin(c.age * 31) * k);
        pulseClock(c, d);
        d.pulse *= sstep(0.4, 0.8, k);
        placeStar(d, c.from, R, (2 + 3 * k) * I, l);
        surfaceLoops(fx, c, d, l, R, sstep(0.4, 0.85, k));
        em.gather.pos.copy(c.from);
        fx.pool.rate(em.gather, 700 * (1 - k) * l.sparks, dt);
        const L = fx.lights.get(d.light);
        if (L) {
          L.pos.copy(c.from);
          L.intensity = 16 * k * k * I;
        }
        if (d.sigil) {
          d.sigil.reveal = sstep(0, 0.8, k);
          d.sigil.intensity = (1 + 2.5 * k) * I;
        }
        return;
      }
      if (c.phase === "travel") {
        pulseClock(c, d);
        const R = d.R0 * (0.88 + 0.12 * easeOutBack(Math.min(c.t / 0.18, 1))) * (1 + 0.03 * d.pulse * l.pulse);
        placeStar(d, c.pos, R, 4 * I, l);
        surfaceLoops(fx, c, d, l, R, 1);
        em.plasma.pos.copy(c.pos); em.plasma.radius = R * 0.9; em.plasma.vel.copy(c.vel).multiplyScalar(0.45); fx.pool.rate(em.plasma, 70 * l.sparks, dt);
        em.spark.pos.copy(c.pos); em.spark.radius = R * 0.8; em.spark.vel.copy(c.vel).multiplyScalar(0.3); fx.pool.rate(em.spark, 18 * l.sparks * (1 + 2 * d.pulse), dt);
        const L = fx.lights.get(d.light);
        if (L) {
          L.pos.copy(c.pos);
          L.range = 9;
          L.intensity = (18 + 8 * d.pulse * l.pulse) * I;
        }
        if (d.sigil) {
          const x = c.t / 0.5;
          d.sigil.reveal = 1 - sstep(0, 1, x);
          d.sigil.intensity = 3 * I * (1 - x);
          if (x >= 1) {
            d.sigil.release();
            d.sigil = null;
          }
        }
        d.splatT -= dt;
        if (d.splatT <= 0 && c.pos.y < 3.2) {
          d.splatT = 0.1;
          splat(fx, c.pos.x, c.pos.z, 0.75 * l.size, 0.08, 0, 0.35 * l.glow * (1 - c.pos.y / 3.2), "radial", c.seed + d.frame);
        }
        const reach = 1.6 * l.size;
        marks(fx, c.pos, reach, (dist) => 0.35 * (1 - dist / reach));
        return;
      }
      aftermath(fx, c, d, l, dt);
    },
  };
}

/** The sun's flight: straight at its speed with a little bob; hits the floor, a target or where it
 * was aimed. */
function travelStep(l: Look, fx: Fx, c: CastCtx, d: Cast, dt: number): boolean {
  d.dist += l.speed * dt;
  _v.copy(c.pos);
  c.pos.copy(c.from).addScaledVector(c.dir, Math.min(d.dist, d.total)).addScaledVector(UP, Math.sin(c.t * 5.3 + d.ph) * 0.06 * Math.min(1, d.dist));
  if (dt > 0) c.vel.subVectors(c.pos, _v).divideScalar(dt);
  c.travelled = d.dist;
  const near = fx.targets.some((t) => Math.hypot(c.pos.x - t.pos.x, c.pos.z - t.pos.z) < 0.35 + 0.8 * d.R0 && c.pos.y < t.top + 0.8 * d.R0);
  return d.dist >= d.total || (d.dist > 1 && (c.pos.y < 0.8 * d.R0 || near)) || c.t > 10;
}

/** The loop path's centreline without the strand offset (coronal rain), as the shader's. */
export function loopPoint(h: Ribbon, t: number, out: THREE.Vector3): THREE.Vector3 {
  const s = Math.sin(Math.PI * t), lift = Math.pow(Math.max(s, 0), 0.6), k = t + h.p3.z * (t - 0.5) * lift;
  return out.set(
    h.p0.x + (h.p1.x - h.p0.x) * k + h.p2.x * h.p1.w * lift,
    h.p0.y + (h.p1.y - h.p0.y) * k + h.p2.y * h.p1.w * lift,
    h.p0.z + (h.p1.z - h.p0.z) * k + h.p2.z * h.p1.w * lift,
  );
}
