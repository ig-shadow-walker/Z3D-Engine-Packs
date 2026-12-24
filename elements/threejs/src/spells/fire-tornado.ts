// Fire Tornado for three.js games (hybrid, fire + wind): a spiral fuse burns in, a flaming funnel
// erupts, wanders, drags every loose particle round and up, and dies back to smoke. See the Z3D
// engine's fire_tornado.rs for the description; the two are kept alike. Ported from Ultra
// Elements' fire-tornado.js (MIT, see the pack's LICENSE-ultra-elements). Settings, presets,
// timings and kinds are in fire-tornado.spell.toml.

import * as THREE from "three/webgpu";
import { abs, clamp, cos, exp, float, max, min, mix, pow, select, sin, uniform, vec3, vec4 } from "three/tsl";
import { blackbodyRGB, type Expr } from "../fx";
import { Emitter, type Force, type ParticlePool } from "../pool";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import type { AnalyticRibbons, Ribbon, RibbonFrag } from "../trails";

const NH = 12, NC = 6, NA = 2;
const TAU = Math.PI * 2;
const TH = 3.3 * Math.PI;
const HOT_KINDS: [string, number, number][] = [["flame", 1.25, 0.38], ["ember", 1.1, 0.5], ["draft", 1.2, 0.55], ["spark", 1.45, 0.6]];
const clamp01 = (x: number) => Math.min(1, Math.max(0, x));
const smooth = (a: number, b: number, x: number) => {
  const t = clamp01((x - a) / (b - a));
  return t * t * (3 - 2 * t);
};
/** smoothstep that tolerates reversed edges (TSL's follows WGSL's, which doesn't). */
const ss = (e0: Expr | number, e1: Expr | number, x: Expr): Expr => {
  const k = clamp(x.sub(e0).div(float(e1).sub(e0)), 0, 1);
  return k.mul(k).mul(float(3).sub(k.mul(2)));
};
const rAt = (hn: number) => 0.4 + 0.85 * Math.pow(hn, 1.5);
const spiralR = (th: number, sz: number) => (0.3 + (0.9 * th) / Math.PI) * sz;

class Emitters {
  draft!: Emitter; lift!: Emitter; flame!: Emitter; foot!: Emitter; ember!: Emitter; burst!: Emitter; spark!: Emitter; smoke!: Emitter; haze!: Emitter; skirt!: Emitter;
  constructor(pool: ParticlePool | null, from?: Emitters) {
    const names = ["draft", "lift", "flame", "foot", "ember", "burst", "spark", "smoke", "haze", "skirt"] as const;
    if (from) {
      for (const n of names) this[n] = from[n].clone();
      return;
    }
    const k = (n: string) => pool!.kind(`fire-tornado.${n}`) ?? 0;
    this.draft = new Emitter(k("draft"), "ring", 3, 0.4, -3);
    this.lift = new Emitter(k("ember"), "disk", 2.5, 0.6, 0);
    this.flame = new Emitter(k("flame"), "ring", 1, 0.6, 0.3);
    this.foot = new Emitter(k("flame"), "ring", 0.7, 0.8, -0.4);
    this.ember = new Emitter(k("ember"), "ring", 1, 0.8, 0);
    this.burst = new Emitter(k("flame"), "disk", 0.8, 1.6, 2);
    this.spark = new Emitter(k("spark"), "sphere", 0.4, 6, 4);
    this.smoke = new Emitter(k("smoke"), "ring", 1.5, 0.6, 0.8);
    this.haze = new Emitter(k("haze"), "ring", 1, 0.4, 0);
    this.skirt = new Emitter(k("dust"), "ring", 1.6, 0.5, 1.2);
  }
}

interface Look {
  size: number; height: number; spin: number; duration: number; wander: number; temperature: number; intensity: number;
  flames: number; embers: number; smoke: number; dust: number; haze: number; scorch: number; tint: THREE.Color;
}

function look(s: Table): Look {
  return {
    size: number(s, "size", 1), height: number(s, "height", 1), spin: number(s, "spin", 1), duration: number(s, "duration", 4.5),
    wander: number(s, "wander", 1), temperature: number(s, "temperature", 1900), intensity: number(s, "intensity", 1),
    flames: number(s, "flames", 1), embers: number(s, "embers", 1), smoke: number(s, "smoke", 1), dust: number(s, "dust", 1),
    haze: number(s, "haze", 1), scorch: number(s, "scorch", 1), tint: colour(s, "tint", "#ffffff"),
  };
}

export class Cast {
  em: Emitters | null = null;
  helix: (Ribbon | null)[] = new Array(NH).fill(null);
  cores: (Ribbon | null)[] = new Array(NC).fill(null);
  vortex: Extract<Force, { type: "vortex" }> | null = null;
  vortexSlot = -1;
  light: number | null = null;
  hp = new Float32Array(NH * 5);
  centre = new THREE.Vector3();
  base = new THREE.Vector3();
  prev = new THREE.Vector3();
  vel = new THREE.Vector3();
  lean = new THREE.Vector3();
  env = 0;
  age = 0;
  th = TH;
  nextSplat = 0;
  hitT = 0;
  seedF = 0;
  phase0 = 0;
  H = 0;
  flash = 0;
}

export function spell(_file: SpellFile, fx0: Fx): Spell<Cast> {
  const emitters = new Emitters(fx0.pool);
  const hotIds = HOT_KINDS.map(([k]) => fx0.pool.kind(`fire-tornado.${k}`) ?? 0);
  const hot = uniform(new THREE.Color()), mid = uniform(new THREE.Color()), cool = uniform(new THREE.Color());
  const fireRamp = (h: Expr): Expr => select(h.lessThan(0.5), mix(cool, mid, h.mul(2)), mix(mid, hot, h.mul(2).sub(1)));
  const time = fx0.shared.time;
  const flame = (r: RibbonFrag) => {
    const u = r.uv.x, v = r.uv.y, av = abs(v), seed = r.p3.x;
    const n = fx0.shared.noise3(vec3(u.mul(0.8).sub(time.mul(0.7)).add(seed), av.mul(0.08).add(seed.mul(0.3)), time.mul(0.05)));
    const n2 = fx0.shared.noise3(vec3(u.mul(2.1).sub(time.mul(1.6)).add(seed.mul(1.9)), v.mul(0.12), seed.add(0.4)));
    const fl = n.mul(0.6).add(n2.mul(0.4));
    const ends = ss(0, 0.04, u).mul(float(1).sub(ss(r.p3.y.sub(0.25), r.p3.y, u)));
    const h = clamp(float(1).sub(u).mul(1.05).add(fl.sub(0.5).mul(0.6)).sub(av.mul(0.35)).mul(r.p3.w), 0, 1);
    const tongue = ss(0.32, 0.72, fl.add(float(1).sub(u).mul(0.22)));
    const edge = ss(0, 0.5, float(1).sub(av).sub(fl.sub(0.45).mul(1.2)));
    const g = edge.mul(tongue).mul(exp(v.mul(v).mul(-1.2))).mul(ends);
    return { u, v, n, fl, ends, h, edge, g };
  };
  // p0: foot; p1: height, foot radius, top radius, turns; p2: angle, lean x, lean z, width; p3: seed, reveal, distortion, heat.
  const path = (t: Expr, r: { p0: Expr; p1: Expr; p2: Expr; p3: Expr }): Expr => {
    const rad = mix(r.p1.y, r.p1.z, pow(t, 1.5)).mul(sin(t.mul(7).add(r.p3.x.mul(6.2831853)).add(time.mul(3.1))).mul(0.1).add(1));
    const th = r.p2.x.add(t.mul(r.p1.w).mul(6.2831853));
    const width = r.p2.w.mul(mix(0.55, 1.5, t)).mul(ss(0, 0.05, t));
    const p = r.p0.xyz.add(vec3(r.p2.y, 0, r.p2.z).mul(t.mul(t))).add(vec3(cos(th).mul(rad), t.mul(r.p1.x), sin(th).mul(rad)));
    return vec4(p, width);
  };
  const ribs: AnalyticRibbons = fx0.trails.ribbons({
    name: "Fire tornado flames",
    max: NH * 3,
    segments: 64,
    path,
    // The flame's glow and its soot in one premultiplied pass (the soot hides what's behind, never
    // the flame's own light), as the original's FX pass.
    emission: null,
    media: (r) => {
      const f = flame(r);
      const alpha = clamp(max(f.edge.mul(f.ends).mul(ss(0.5, 0.95, f.u)).mul(ss(0.35, 0.65, f.n)).mul(0.3), min(f.g.mul(0.4), 0.65)).mul(r.aa), 0, 1);
      return vec4(fx0.shared.emit(fireRamp(f.h).mul(r.color).mul(f.g).mul(r.aa)).add(vec3(0.03, 0.025, 0.021).mul(alpha)), alpha);
    },
    distortion: (r) => {
      const f = flame(r);
      return r.p3.z.mul(f.v).mul(exp(f.v.mul(f.v).mul(-3))).mul(2.33).mul(f.ends);
    },
  });
  const cores: AnalyticRibbons = fx0.trails.ribbons({
    name: "Fire tornado cores",
    max: NC * 3,
    segments: 64,
    path,
    emission: (r) => {
      const f = flame(r);
      const core = exp(f.v.mul(f.v).mul(-5)).mul(ss(0.38, 0.8, f.fl.add(float(1).sub(f.u).mul(0.2)))).mul(f.ends);
      return fireRamp(clamp(f.h.add(0.2), 0, 1)).mul(r.color).mul(core).mul(r.aa);
    },
  });

  const _c = new THREE.Color(), _d = new THREE.Color();
  const tintNow = new THREE.Color();
  function retint(fx: Fx, l: Look): void {
    const T = l.temperature;
    tintNow.copy(l.tint);
    blackbodyRGB(T * 1.45, hot.value).multiply(tintNow).multiplyScalar(0.95);
    blackbodyRGB(T, mid.value).multiply(tintNow).multiplyScalar(0.5);
    blackbodyRGB(T * 0.7, cool.value).multiply(tintNow).multiplyScalar(0.2);
    const white = tintNow.r > 0.97 && tintNow.g > 0.97 && tintNow.b > 0.97;
    HOT_KINDS.forEach(([, a, b], i) => {
      if (white) fx.pool.setTemp(hotIds[i], [T * a, T * b]);
      else {
        fx.pool.setTemp(hotIds[i], null);
        fx.pool.setColors(hotIds[i], blackbodyRGB(T * a, _c).multiply(tintNow), blackbodyRGB(T * b, _d).multiply(tintNow).multiplyScalar((b / a) ** 3));
      }
    });
  }
  const lightColor = (l: Look, T: number, out: THREE.Color) => blackbodyRGB(T, out).multiply(l.tint);
  function splat(fx: Fx, x: number, z: number, radius: number, heat: number, char: number, pattern: string, seed: number, x2 = x, z2 = z, width = 0): void {
    fx.ground.splat({ x, z, radius, heat, char, pattern, seed, x2, z2, width });
  }
  function releaseAll(fx: Fx, d: Cast): void {
    for (let i = 0; i < NH; i++) {
      d.helix[i]?.release();
      d.helix[i] = null;
    }
    for (let i = 0; i < NC; i++) {
      d.cores[i]?.release();
      d.cores[i] = null;
    }
    if (d.vortexSlot >= 0) fx.pool.removeForce(d.vortexSlot);
    d.vortexSlot = -1;
    d.vortex = null;
    fx.lights.release(d.light);
    d.light = null;
  }

  function gather(fx: Fx, c: CastCtx, d: Cast, em: Emitters, l: Look, dt: number): void {
    const k = Math.min(1, c.t / c.durations.charge), sz = l.size, cx = d.centre.x, cz = d.centre.z;
    const th = TH * (1 - smooth(0, 0.95, k));
    if (d.th - th > 0.32 || (k >= 1 && d.th > 0)) {
      for (let a = 0; a < NA; a++) {
        const o = d.phase0 + a * Math.PI, t0 = Math.min(TH, d.th + 0.12);
        const r0 = spiralR(t0, sz), r1 = spiralR(th, sz);
        splat(fx, cx + Math.cos(t0 + o) * r0, cz + Math.sin(t0 + o) * r0, 0.3, 0.95 * l.scorch, 0.85 * l.scorch, "line", (c.seed + a * 13 + th * 7) % 97,
          cx + Math.cos(th + o) * r1, cz + Math.sin(th + o) * r1, (0.12 + (0.1 * th) / TH) * sz);
        em.spark.pos.set(cx + Math.cos(th + o) * r1, 0.1, cz + Math.sin(th + o) * r1); em.spark.vel.set(0, 2, 0); fx.pool.burst(em.spark, 14 * l.embers);
      }
      d.th = th;
    }
    em.draft.pos.set(cx, 0.15, cz); em.draft.radius = 3.2 * sz; fx.pool.rate(em.draft, 500 * l.flames * (0.3 + 0.7 * k), dt);
    em.lift.pos.set(cx, 0.1, cz); em.lift.radius = 2.4 * sz; em.lift.vel.set(0, 1.4, 0); fx.pool.rate(em.lift, 160 * l.embers * k, dt);
    const V = d.vortex;
    if (V) {
      V.pos.set(cx, 0, cz);
      V.radius = sz; V.circulation = 10 * sz * k * l.spin; V.lift = 1.5 * k; V.inflow = 1.5 * k; V.height = 3;
    }
    const L = fx.lights.get(d.light);
    if (L) {
      L.pos.set(cx, 0.4, cz);
      L.end = (L.end ?? new THREE.Vector3()).set(cx, 0.6, cz);
      L.intensity = 10 * k * l.intensity;
    }
  }

  const _a = new THREE.Vector3();
  function place(c: CastCtx, d: Cast, l: Look, dt: number): void {
    const b = d.base, w = l.wander * l.size, a = d.age, e = smooth(0, 1.5, a);
    d.prev.copy(b);
    b.set(d.centre.x + Math.sin(a * 0.9 + d.seedF * 6) * 0.45 * w * e, 0, d.centre.z + Math.sin(a * 0.7 + d.seedF * 4 + 1.3) * 0.45 * w * e);
    if (dt > 0) d.vel.lerp(_a.subVectors(b, d.prev).divideScalar(dt), 1 - Math.exp(-dt * 4));
    c.pos.copy(b);
  }

  function funnel(fx: Fx, c: CastCtx, d: Cast, em: Emitters, l: Look, dt: number): void {
    const sz = l.size, e = d.env, b = d.base, a = d.age;
    const H = (d.H = Math.max(0.4, 7 * sz * l.height * (1 - Math.exp(-a * 4)) * (0.6 + 0.4 * e)));
    const V = d.vortex;
    if (V) {
      V.pos.copy(b);
      V.radius = 0.85 * sz; V.circulation = 30 * l.spin * sz * e; V.lift = 7 * e; V.inflow = e; V.height = H * 1.1;
    }
    d.lean.set(-d.vel.x * 0.35 + Math.sin(a * 1.1 + d.seedF * 4) * 0.45 * sz, 0, -d.vel.z * 0.35 + Math.cos(a * 0.8 + d.seedF * 2) * 0.45 * sz);
    const reveal = 1.15 * smooth(0, 0.6, a) * (1 - 0.45 * (1 - e)), unwind = 1 + (1 - e) * 0.7, omega = 3.4 * l.spin * (0.4 + 0.6 * e);
    for (let i = 0; i < NH; i++) {
      const o = i * 5, hp = d.hp, h = d.helix[i];
      const ang = hp[o + 4] - a * omega * (0.8 + 0.25 * hp[o]);
      if (h) {
        h.p0.set(b.x, 0.02, b.z, 0);
        h.p1.set(H * hp[o + 3], hp[o + 1] * sz, hp[o + 2] * sz * unwind, -hp[o]);
        h.p2.set(ang, d.lean.x, d.lean.z, 0.45 * sz);
        h.p3.set(hp[o + 4] / TAU, reveal, 0.06 * l.haze * e, 0.6 + 0.4 * e);
        h.intensity = 1.1 * l.intensity * Math.min(1, e * 1.4);
      }
      const k = i < NC ? d.cores[i] : null;
      if (k && h) {
        k.p0.copy(h.p0); k.p1.copy(h.p1); k.p2.copy(h.p2); k.p3.copy(h.p3);
        k.p2.w = 0.05 * sz;
        k.intensity = 0.55 * l.intensity * Math.min(1, e * 1.4);
      }
    }
    const lean = d.lean;
    for (let j = 0; j < 3; j++) {
      const hn = j === 0 ? fx.rand() * 0.25 : fx.rand() * 0.85;
      em.flame.pos.set(b.x + lean.x * hn * hn, hn * H, b.z + lean.z * hn * hn);
      em.flame.radius = rAt(hn) * sz * 0.6;
      em.flame.vel.set(0, 2.5, 0); em.flame.sizeScale = sz * (0.7 + 0.8 * hn);
      fx.pool.rate(em.flame, 260 * l.flames * e, dt);
    }
    em.foot.pos.set(b.x, 0.15, b.z); em.foot.radius = 0.75 * sz; em.foot.vel.set(0, 3.5, 0); em.foot.sizeScale = sz; fx.pool.rate(em.foot, 300 * l.flames * e, dt);
    const hn = fx.rand();
    em.ember.pos.set(b.x + lean.x * hn * hn, hn * H * 0.7, b.z + lean.z * hn * hn); em.ember.radius = rAt(hn) * sz;
    em.ember.vel.set(0, 2.5, 0); fx.pool.rate(em.ember, 380 * l.embers * e, dt);
    em.lift.pos.set(b.x, 0.1, b.z); em.lift.radius = 2.2 * sz; em.lift.vel.set(0, 1.2, 0); fx.pool.rate(em.lift, 160 * l.embers * e, dt);
    const hs = 0.55 + 0.45 * fx.rand();
    em.smoke.pos.set(b.x + lean.x * hs * hs, H * hs, b.z + lean.z * hs * hs); em.smoke.radius = rAt(hs) * sz * 0.85; em.smoke.vel.set(0, 1.6, 0); em.smoke.sizeScale = sz * (0.6 + 0.7 * hs);
    fx.pool.rate(em.smoke, (34 + 30 * (1 - e)) * l.smoke * Math.min(1, a * 2) * (c.phase === "linger" && c.t > c.durations.linger - 0.5 ? 0 : 1), dt);
    const hh = 0.1 + 0.7 * fx.rand();
    em.haze.pos.set(b.x + lean.x * hh * hh, hh * H, b.z + lean.z * hh * hh); em.haze.radius = rAt(hh) * sz * 0.8; em.haze.sizeScale = sz; em.haze.vel.set(0, 1.5, 0);
    fx.pool.rate(em.haze, 40 * l.haze * e, dt);
    em.skirt.pos.set(b.x, 0.15, b.z); em.skirt.radius = 1.7 * sz; em.skirt.sizeScale = sz; fx.pool.rate(em.skirt, 70 * l.dust * e, dt);
    if (a >= d.nextSplat && e > 0.3) {
      d.nextSplat = a + 0.25;
      splat(fx, b.x, b.z, 1.3 * sz, 0.03 * l.scorch, 0.35 * l.scorch, "ring", (c.seed + a * 11) % 97, b.x, b.z, 0.5 * sz);
    }
    d.hitT -= dt;
    if (d.hitT <= 0) {
      d.hitT = 0.25;
      const R = 2.4 * sz;
      for (const t of fx.targets) {
        const dist = Math.hypot(t.pos.x - b.x, t.pos.z - b.z);
        if (dist < R) fx.mark(t.object, (st) => (st.burn = Math.max(st.burn, (1.2 - dist / R) * e)));
      }
    }
    const L = fx.lights.get(d.light);
    if (L) {
      const flick = 0.8 + 0.2 * Math.sin(c.age * 29 + c.seed) * Math.sin(c.age * 11.3) + 0.06 * Math.sin(c.age * 67);
      L.pos.set(b.x, 0.3, b.z);
      L.end = (L.end ?? new THREE.Vector3()).set(b.x + lean.x * 0.4, Math.max(0.6, H * 0.6), b.z + lean.z * 0.4);
      const fade = c.phase === "linger" ? Math.max(0, 1 - c.t / c.durations.linger) : 1;
      L.intensity = 34 * l.intensity * flick * e + 2.5 * l.intensity * (1 - e) * fade;
    }
  }

  return {
    newCast: () => new Cast(),

    phase(s: Table, fx: Fx, c: CastCtx, d: Cast, p: Phase): void {
      const l = look(s);
      retint(fx, l);
      if (p === "charge") {
        releaseAll(fx, d);
        c.durations.linger = l.duration;
        d.em = new Emitters(null, emitters);
        d.centre.set(c.to.x, 0, c.to.z);
        d.base.copy(d.centre); d.prev.copy(d.centre); d.vel.set(0, 0, 0);
        d.env = 0; d.age = 0; d.th = TH; d.nextSplat = 0; d.hitT = 0; d.H = 0; d.flash = 0;
        d.seedF = (c.seed % 997) / 997; d.phase0 = d.seedF * TAU;
        d.vortex = { type: "vortex", pos: d.centre.clone(), axis: new THREE.Vector3(0, 1, 0), radius: l.size, circulation: 0, lift: 0, inflow: 0, height: 3 };
        d.vortexSlot = fx.pool.addForce(d.vortex);
        d.light = fx.lights.acquire();
        const L = fx.lights.get(d.light);
        if (L) {
          L.pos.copy(d.centre);
          L.end = d.centre.clone().setY(0.2);
          L.range = 12 * l.size; L.shadows = true; L.intensity = 0;
          lightColor(l, l.temperature, L.color);
        }
      } else if (p === "impact") {
        const em = d.em;
        if (!em) return;
        const x = d.centre.x, z = d.centre.z, sz = l.size;
        d.age = 0;
        for (let i = 0; i < NH; i++) {
          const o = i * 5;
          d.hp[o] = 2.2 + 1.1 * fx.rand();
          d.hp[o + 1] = 0.22 + 0.28 * fx.rand();
          d.hp[o + 2] = 0.95 + 0.55 * fx.rand();
          d.hp[o + 3] = 0.75 + 0.3 * fx.rand();
          d.hp[o + 4] = ((i + 0.35 * fx.rand()) * TAU) / NH;
          d.helix[i] = ribs.acquire();
          if (d.helix[i]) d.helix[i]!.intensity = 0;
          if (i < NC) {
            d.cores[i] = cores.acquire();
            if (d.cores[i]) d.cores[i]!.intensity = 0;
          }
        }
        em.burst.pos.set(x, 0.3, z); em.burst.radius = 0.6 * sz; em.burst.vel.set(0, 7, 0); em.burst.sizeScale = sz; fx.pool.burst(em.burst, 220 * l.flames);
        em.spark.pos.set(x, 0.4, z); em.spark.vel.set(0, 4, 0); fx.pool.burst(em.spark, 500 * l.embers);
        em.skirt.pos.set(x, 0.15, z); em.skirt.radius = 1.2 * sz; fx.pool.burst(em.skirt, 40 * l.dust);
        fx.shocks.spawn({ pos: new THREE.Vector3(x, 0.05, z), radius0: 0.4, radius1: 6 * sz, duration: 0.6, thickness: 0.7, distortion: 0.05 * l.haze, intensity: 0, ground: true });
        splat(fx, x, z, 1.6 * sz, 0.45 * l.scorch, 0.7 * l.scorch, "noise", c.seed % 89);
        fx.impacts.add("scorch", new THREE.Vector3(x, 1, z), 2.8 * sz, 1, l.duration + 3, lightColor(l, l.temperature, new THREE.Color()));
        d.flash = Math.max(d.flash, 0.12 * l.intensity);
        fx.shake += 0.4;
        if (!fx.reduced) fx.kick.addPunch(1.5, 0.1);
      } else if (p === "done") releaseAll(fx, d);
    },

    update(s: Table, fx: Fx, c: CastCtx, d: Cast, dt: number): void {
      const em = d.em;
      if (!em) return;
      const l = look(s);
      d.flash *= Math.exp(-dt * 7);
      fx.kick.level += d.flash;
      if (c.phase === "charge") {
        gather(fx, c, d, em, l, dt);
        return;
      }
      d.age += dt;
      d.env = c.phase === "linger" ? 1 - smooth(c.durations.linger - 1.4, c.durations.linger, c.t) : smooth(0, c.durations.impact, c.t);
      place(c, d, l, dt);
      funnel(fx, c, d, em, l, dt);
    },
  };
}
