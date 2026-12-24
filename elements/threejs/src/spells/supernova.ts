// Supernova for three.js games (light + fire + void): a red giant swells over the target,
// pulsates, implodes into an instant of black hole and explodes into a cooling fireball, a
// condensation dome and ring, a refracting blast and a pulsar sweeping two beams through the
// smoke. See the Z3D engine's supernova.rs for the full description; the two are kept alike.
// Ported from Ultra Elements' light/supernova.js (MIT, see the pack's LICENSE-ultra-elements).
// Settings, presets, timings and particle kinds are in supernova.spell.toml.

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import { shapeMaterial, type Expr } from "../fx";
import { Emitter, type Force } from "../pool";
import { sceneViewZ } from "../scene";
import type { CastCtx, Fx, Phase, Spell, SpellFile, TargetInfo } from "../spell";
import { colour, number } from "../spell";
import type { Sigil } from "../sigils";
import type { AnalyticRibbons, Ribbon } from "../trails";
import type { Volume } from "../volumes";
import { sceneLight } from "../volumes";
import type { Table } from "../toml";
import { newLook, Stars } from "./star";

const { abs, cameraPosition, cameraProjectionMatrix, cameraViewMatrix, clamp, cos, cross, dot, exp, float, length, max, min, mix, normalize, positionGeometry, pow, select, sin, smoothstep, sqrt, step, uniform, varying, vec2, vec3, vec4 } = TSL as Expr;

const MAX_N = 2;
const TI = 0.55;
const UP = new THREE.Vector3(0, 1, 0);
const WHITE = new THREE.Color(1, 1, 1), FIRE = new THREE.Color(1, 0.42, 0.13);

const sstep = (e0: number, e1: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - e0) / (e1 - e0)));
  return t * t * (3 - 2 * t);
};
const easeOutBack = (x: number) => 1 + 2.70158 * (x - 1) ** 3 + 1.70158 * (x - 1) ** 2;
const ss = (e0: Expr, e1: Expr, x: Expr): Expr => {
  const t = clamp(x.sub(e0).div(e1.sub(e0)), 0, 1);
  return t.mul(t).mul(float(3).sub(t.mul(2)));
};

interface Look {
  size: number; intensity: number; collapse: number; blast: number; fireball: number; soot: number; rays: number; lensing: number; pulsar: number; sparks: number; smoke: number; granules: number;
  star: THREE.Color; limb: THREE.Color; shock: THREE.Color; filament: THREE.Color; void: THREE.Color; giantLight: THREE.Color; core: THREE.Color;
}

function look(s: Table): Look {
  const star = colour(s, "star", "#ffb468"), limb = colour(s, "limb", "#d42a08"), shock = colour(s, "shock", "#bfe9ff"), vd = colour(s, "void", "#8a3dff");
  return {
    size: number(s, "size", 1), intensity: number(s, "intensity", 1), collapse: number(s, "collapse", 1), blast: number(s, "blast", 1), fireball: number(s, "fireball", 1),
    soot: number(s, "soot", 1), rays: number(s, "rays", 1), lensing: number(s, "lensing", 1), pulsar: number(s, "pulsar", 1), sparks: number(s, "sparks", 1), smoke: number(s, "smoke", 1),
    granules: number(s, "granules", 3), star, limb, shock, filament: colour(s, "filament", "#ff4a2a"), void: vd,
    giantLight: limb.clone().lerp(star, 0.5), core: shock.clone().lerp(vd, 0.35),
  };
}

class Emitters {
  gather: Emitter; wind: Emitter; inMote: Emitter; spark: Emitter; ejecta: Emitter; flame: Emitter; dust: Emitter; smoke: Emitter; mote: Emitter;
  constructor(kind: (n: string) => number) {
    this.gather = new Emitter(kind("mote"), "shell", 2.2, 0.2, -3.2);
    this.gather.lifeScale = 0.45 / 2.5;
    this.wind = new Emitter(kind("wind"), "shell", 1, 0.3, 1.4);
    this.inMote = new Emitter(kind("void_mote"), "shell", 3.2, 0.3, -7);
    this.spark = new Emitter(kind("spark"), "shell", 0.4, 3, 12);
    this.ejecta = new Emitter(kind("ejecta"), "shell", 0.5, 2.5, 10);
    this.flame = new Emitter(kind("flame"), "shell", 0.5, 1.2, 8);
    this.dust = new Emitter(kind("dust"), "ring", 1.2, 0.9, 11);
    this.smoke = new Emitter(kind("smoke"), "sphere", 1, 0.4, 0);
    this.mote = new Emitter(kind("mote"), "disk", 2.5, 0.5, 0);
  }
  clone(): Emitters {
    const e = Object.create(Emitters.prototype) as Emitters;
    for (const k of Object.keys(this) as (keyof Emitters)[]) (e as unknown as Record<string, Emitter>)[k] = (this[k] as Emitter).clone();
    return e;
  }
}

export class Cast {
  em: Emitters | null = null;
  star: number | null = null;
  fb: number | null = null;
  sh: number | null = null;
  light: number | null = null;
  force: number | null = null;
  forceObj: Force | null = null;
  sigil: Sigil | null = null;
  arcs: (Ribbon | null)[] = [null, null, null, null];
  S = new THREE.Vector3(); G = new THREE.Vector3(); e1 = new THREE.Vector3(); e2 = new THREE.Vector3(); ax = new THREE.Vector3();
  Rg = 0; ph = 0; ring = 0; lastPeak = -9; rot = 0; banged = false; shockR = 0; lens = 0; E = 0; hz = 0; seed = 0; starSeed = 0; flash = 0;
  hit: THREE.Object3D[] = [];
  sigilCol = new THREE.Color();
  lensSlot: number | null = null;
  lensPos = new THREE.Vector3();
  lensStr = 0;
}

interface Ball {
  v: Volume;
  busy: boolean;
  u: { fb: Expr; fb2: Expr; pos: Expr; glow: Expr };
}

interface Shell {
  mesh: THREE.Mesh;
  busy: boolean;
  u: { a: Expr; b: Expr; c: Expr; d: Expr; hot: Expr; shock: Expr; core: Expr };
}

const _a = new THREE.Vector3(), _b = new THREE.Vector3(), _fp = new THREE.Vector3(), _v = new THREE.Vector3();
const mid = (t: TargetInfo, out: THREE.Vector3) => out.copy(t.pos).setY(t.pos.y + (t.top - t.pos.y) * 0.5);

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const kind = (n: string) => fx.pool.kind(`supernova.${n}`) ?? 0;
  const emitters = new Emitters(kind);
  const stars = new Stars(fx, "Supernova", MAX_N);
  const sh = fx.shared;
  // the sun and the sky in the original's units, read off the scene each frame
  const sunDirV = new THREE.Vector3(0, 1, 0), sunColV = new THREE.Vector3(1, 1, 1), ambV = new THREE.Vector3(0.1, 0.1, 0.12);
  const sunDir = uniform(sunDirV), sunCol = uniform(sunColV), amb = uniform(ambV);

  // --- the explosion mass: a pyroclastic fireball (Volumes) ---
  const balls: Ball[] = Array.from({ length: MAX_N }, (_, i) => {
    const u = { fb: uniform(new THREE.Vector4(1, 0, 0, 0)), fb2: uniform(new THREE.Vector4(9000, 1, 1, 0)), pos: uniform(new THREE.Vector3()), glow: uniform(new THREE.Color(1, 0.3, 0.2)) };
    const fireL = (T: Expr, Tref: number) => {
      const k = T.div(Tref).mul(T.div(Tref));
      return sh.blackbody(T).mul(k.mul(k).mul(smoothstep(700, 1000, T)));
    };
    const v = fx.volumes.add({
      name: `Supernova fireball ${i}`, shape: "sphere", maxSteps: 28,
      sample: (pw: Expr, _pl: Expr, ctx: { dt: Expr }) => {
        const R = u.fb.x, age = u.fb.y, sd = u.fb.w, m = u.fb2.w;
        const q = pw.sub(u.pos);
        const rh = length(vec2(q.x, q.z)), a = R.mul(0.55).mul(m), b = R.mul(float(1).sub(m.mul(0.4)));
        const w = vec2(rh.sub(a), q.y.mul(m.mul(0.35).add(1)));
        const r = length(w).div(b);
        const ang = age.mul(-1.7).mul(m), ca = cos(ang), sa = sin(ang);
        const wr = vec2(ca.mul(w.x).sub(sa.mul(w.y)), sa.mul(w.x).add(ca.mul(w.y)));
        const hd = select(rh.greaterThan(1e-4), vec3(q.x, 0, q.z).div(max(rh, 1e-4)), vec3(1, 0, 0));
        const qr = hd.mul(wr.x.add(a)).add(vec3(0, wr.y, 0));
        const np0 = qr.div(R).mul(0.4).add(vec3(sd, age.mul(-0.1), sd.mul(0.61)));
        const np = np0.add(sh.curl3(np0.mul(0.5).add(vec3(0, age.mul(0.05), sd))).mul(0.16));
        const n1 = sh.noise3(np);
        const detail = float(1).sub(smoothstep(0.25, 0.7, ctx.dt.div(R)));
        const n2 = sh.noise3(np.mul(2.1).add(vec3(0.37, 0.11, 0.73)));
        const d = float(1).sub(r).add(n1.sub(0.5).mul(0.8)).add(n2.sub(0.5).mul(0.22).mul(detail)).mul(smoothstep(-0.2, 0.6, pw.y));
        const body = smoothstep(0, 0.25, d);
        const heat = clamp(d.mul(2.5).add(n2.sub(0.5).mul(0.6)).add(n1.sub(0.5).mul(0.4)), 0, 1);
        const Ts = exp(age.div(-0.5)).mul(2000).add(1000);
        const Tc = u.fb2.x.sub(1500).mul(exp(age.div(-0.7))).add(1500);
        const T = mix(Ts, Tc, heat.mul(heat));
        const sf = body.mul(3.5).div(R);
        const cold = float(1).sub(smoothstep(1100, 1700, T));
        const soot = body.mul(cold).mul(smoothstep(0.7, 2, age)).mul(u.fb2.y);
        const ssv = soot.mul(7).div(R);
        const sigma = sf.mul(float(1).sub(cold.mul(0.75))).add(ssv).mul(u.fb2.z);
        let ridge = float(1).sub(abs(n2.mul(2).sub(1)));
        ridge = ridge.mul(ridge);
        ridge = ridge.mul(ridge);
        ridge = ridge.mul(ridge);
        const emission = sf.mul(u.fb2.z).mul(fireL(T, 2500)).mul(u.fb.z)
          .add(u.glow.mul(ridge.mul(body).mul(smoothstep(0.6, 1.6, age)).mul(u.fb2.z).mul(u.fb.z).mul(0.35).div(R)));
        const on = r.lessThanEqual(1.45).and(d.greaterThan(0));
        return {
          sigma: select(on, sigma, 0),
          albedo: vec3(0.028, 0.025, 0.023).mul(ssv.div(max(sigma, 1e-4))),
          emission: select(on, emission, vec3(0)),
        };
      },
    });
    v.g = 0.3;
    return { v, busy: false, u };
  });

  // --- the shell: condensation dome, glare and shafts, wind nebula ---
  const shells: Shell[] = Array.from({ length: MAX_N }, (_, i) => {
    const u = {
      a: uniform(new THREE.Vector4()), b: uniform(new THREE.Vector4(0, 1, 0.2, 0)), c: uniform(new THREE.Vector4()), d: uniform(new THREE.Vector4()),
      hot: uniform(new THREE.Color(1, 1, 1)), shock: uniform(new THREE.Color(0.5, 0.9, 1)), core: uniform(new THREE.Color(0.4, 0.6, 1)),
    };
    // the quad: in front of the sphere, or the whole screen from inside
    const R = max(u.a.w, u.c.z), c = u.a.xyz, toC = c.sub(cameraPosition), D = length(toC);
    const f = toC.div(D), up = select(abs(f.y).lessThan(0.99), vec3(0, 1, 0), vec3(1, 0, 0));
    const side = normalize(cross(f, up)), vv = cross(side, f);
    const Dn = D.sub(R.mul(0.98));
    const p = cameraPosition.add(f.mul(Dn)).add(side.mul(positionGeometry.x).add(vv.mul(positionGeometry.y)).mul(Dn.mul(R).div(sqrt(max(D.mul(D).sub(R.mul(R)), 1e-6))).mul(1.02)));
    const inside = D.lessThan(R.mul(1.02));
    const invPV: Expr = (TSL as Expr).cameraWorldMatrix.mul((TSL as Expr).cameraProjectionMatrixInverse);
    const wIn = invPV.mul(vec4(positionGeometry.x, positionGeometry.y, 0.5, 1));
    const world = varying(select(inside, wIn.xyz.div(wIn.w), p));
    const clip = select(R.lessThanEqual(0), vec4(2, 2, 2, 1), select(inside, vec4(positionGeometry.x, positionGeometry.y, 0.001, 1), cameraProjectionMatrix.mul(cameraViewMatrix).mul(vec4(p, 1))));
    const viewDepth = (q: Expr) => cameraViewMatrix.mul(vec4(q, 1)).z.negate();

    const Rs = u.a.w, age = u.b.x, L = u.c.z, sd = u.b.w;
    const rd = normalize(world.sub(cameraPosition));
    const tc = dot(c.sub(cameraPosition), rd);
    const dv = cameraPosition.add(rd.mul(tc)).sub(c);
    const rho = length(dv);
    const zs = sceneViewZ();
    const zc = viewDepth(c.add(dv));
    const visC = clamp(zs.sub(zc).div(0.6), 0, 1).mul(step(0, tc));
    // the condensation dome: two walls of a thin patchy shell of lit fog
    const th = u.b.z, Ri = Rs.mul(float(1).sub(th));
    const ho = sqrt(max(Rs.mul(Rs).sub(rho.mul(rho)), 0)), hi = select(rho.lessThan(Ri), sqrt(max(Ri.mul(Ri).sub(rho.mul(rho)), 0)), 0);
    const tm = ho.add(hi).mul(0.5), seg = min(ho.sub(hi).div(max(Rs.mul(th), 1e-4)), 5);
    const domeOn = Rs.greaterThan(0).and(rho.lessThan(Rs)).and(u.d.x.greaterThan(0));
    const wall = (sgn: number) => {
      const pw = c.add(dv).add(rd.mul(tm.mul(sgn)));
      const n = pw.sub(c).div(max(Rs, 1e-4));
      const vis = clamp(zs.sub(viewDepth(pw)).div(0.4), 0, 1).mul(step(0.05, tc.add(tm.mul(sgn))));
      const np = n.mul(1.1).add(vec3(sd, age.mul(0.25), sd.mul(0.7)));
      const f1 = sh.noise3(np), f2 = sh.noise3(np.mul(2.7).add(0.31));
      const fog = smoothstep(0.45, 0.85, f1.mul(0.7).add(f2.mul(0.45))).mul(ss(float(0.6), float(-0.4), n.y).mul(0.45).add(0.55));
      const a = clamp(seg.mul(0.1).mul(fog).mul(u.d.x), 0, 0.6).mul(vis);
      const lit = sunCol.mul(max(dot(n, sunDir), 0).mul(0.4).add(0.18)).add(amb.mul(2.2)).add(u.shock.mul(u.d.y));
      return [lit, a];
    };
    const [lit0, a0] = wall(-1);
    const [lit1, a1] = wall(1);
    const media = select(domeOn, lit0.mul(a0).add(lit1.mul(a1).mul(float(1).sub(a0))), vec3(0));
    const alpha = select(domeOn, a0.add(a1.mul(float(1).sub(a0))), 0);
    // the flash: glare and a few soft shafts from the centre
    const dir = dv.div(max(rho, 1e-4));
    const s1 = sh.noise3(dir.mul(2.2).add(sd)), s2 = sh.noise3(dir.mul(5.1).add(sd.mul(1.3)));
    const x = rho.div(max(L, 1e-4));
    const shafts = s1.mul(s1).mul(s1).mul(1.5).add(pow(s2, 5).mul(2)).mul(exp(x.div(-0.1)).add(exp(x.div(-0.3)).mul(0.25))).mul(ss(float(1), float(0.5), x));
    const glare = exp(x.div(-0.015)).mul(2).add(exp(x.div(-0.06)).mul(0.5)).add(exp(x.div(-0.25)).mul(0.12));
    const flashEm = u.hot.mul(glare.mul(u.c.x).add(shafts.mul(u.c.y)).mul(visC));
    // the pulsar's wind nebula
    const qn = rho.div(max(L.mul(0.3), 1e-4));
    const wisp = sh.noise3(dv.div(max(L, 1e-4)).mul(2.4).add(vec3(sd, age.mul(-0.15), age.mul(0.06))));
    const neb = u.core.mul(exp(qn.mul(qn).negate()).mul(wisp.mul(wisp).mul(1.8).add(0.25)).mul(u.c.w).mul(visC));
    const em = flashEm.add(neb).mul(u.b.y);
    const outside = rho.greaterThan(max(Rs, L));
    const m = shapeMaterial("premultiplied", select(outside, vec4(0), vec4(sh.emit(media.add(em)), alpha)));
    m.vertexNode = clip;
    m.depthTest = true;
    const mesh = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), m);
    mesh.name = `Supernova shell ${i}`;
    mesh.frustumCulled = false;
    mesh.visible = false;
    fx.scene.add(mesh);
    return { mesh, busy: false, u };
  });

  // --- the arcs: the condensation ring and the pulsar's beams ---
  const ringClump = (f: Expr) => {
    const y = f.uv.y, a = f.uv.x.mul(6.2831853);
    const d = vec3(cos(a), sin(a), f.p3.x);
    const n = sh.noise3(d.mul(1.1).add(vec3(0, y.mul(0.12), sh.time.mul(0.05))));
    const n2 = sh.noise3(d.mul(3.1).add(vec3(0.5, y.mul(0.3), 0.2)));
    return [smoothstep(0.25, 0.75, n.mul(0.75).add(n2.mul(0.45))), n2];
  };
  const arcs: AnalyticRibbons = fx.trails.ribbons({
    name: "Supernova arcs", max: MAX_N * 4, segments: 96,
    path: (t: Expr, r: Expr) => {
      const a = t.mul(6.2831853);
      const wob = r.p2.w.mul(sin(a.mul(3).add(r.p3.x.mul(6.2831))).mul(0.6).add(sin(a.mul(7).add(r.p3.x.mul(11))).mul(0.4))).add(1);
      const ring = vec4(r.p0.xyz.add(r.p1.xyz.mul(cos(a)).add(r.p2.xyz.mul(sin(a))).mul(r.p0.w.mul(wob))), r.p1.w);
      const beam = vec4(mix(r.p0.xyz, r.p1.xyz, t), mix(r.p0.w, r.p1.w, t));
      return select(r.p3.y.greaterThan(0.5), ring, beam);
    },
    emission: (f: Expr) => {
      const y = f.uv.y, t = f.uv.x;
      const [clump] = ringClump(f);
      const ring = f.color.mul(f.p3.w.mul(exp(y.mul(y).mul(-5))).mul(clump.add(0.3)));
      const along = smoothstep(0, 0.03, t).mul(pow(max(float(1).sub(t), 0), 1.6));
      const smoke = sh.noise3(vec3(t.mul(2.4).sub(sh.time.mul(0.2)), y.mul(0.15), f.p3.x)).mul(0.9).add(0.45);
      const c = f.color, grey = vec3(max(c.x, max(c.y, c.z)));
      const beam = mix(c, grey, 0.5).mul(exp(y.mul(y).mul(-9))).mul(exp(t.mul(-6)).mul(0.7).add(0.3)).add(c.mul(exp(y.mul(y).mul(-1.8))).mul(0.35).mul(smoke)).mul(along);
      return select(f.p3.y.greaterThan(0.5), ring, beam).mul(f.aa);
    },
    media: (f: Expr) => {
      const y = f.uv.y;
      const [clump, n2] = ringClump(f);
      const prof = exp(y.mul(y).mul(-2.2)).mul(sin(y.mul(3).add(n2.mul(6))).mul(0.25).add(0.75));
      const alpha = clamp(prof.mul(clump).mul(f.p3.z), 0, 0.9);
      const media = sunCol.mul(0.42).add(amb.mul(2.2)).add(f.color.mul(f.p3.w.mul(0.6)));
      return select(f.p3.y.greaterThan(0.5), vec4(sh.emit(media.mul(alpha)), alpha), vec4(0));
    },
  });

  const star = newLook();
  const placeStar = (d: Cast, pos: THREE.Vector3, R: number, I: number, l: Look, pulse: number, ring: number, ext: number, spots: number, core: THREE.Color, limb: THREE.Color, cor = 1.2) => {
    star.a.set(pos.x, pos.y, pos.z, R);
    star.b.set(l.granules, 0.12, pulse, I);
    star.c.set(cor, ext, 0.9, 0.05);
    star.d.set(d.starSeed, 0.78, spots, ring);
    star.core.copy(core);
    star.limb.copy(limb);
    stars.place(d.star, star);
  };
  const arcsOff = (d: Cast) => {
    for (let k = 0; k < 4; k++) {
      d.arcs[k]?.release();
      d.arcs[k] = null;
    }
  };
  const releaseAll = (fx: Fx, d: Cast) => {
    stars.release(d.star);
    d.star = null;
    if (d.fb !== null) {
      balls[d.fb].busy = false;
      balls[d.fb].v.visible = false;
    }
    if (d.sh !== null) {
      const s = shells[d.sh];
      s.busy = false;
      s.mesh.visible = false;
      (s.u.a.value as THREE.Vector4).w = 0;
      (s.u.c.value as THREE.Vector4).z = 0;
    }
    d.fb = d.sh = null;
    arcsOff(d);
    fx.lights.release(d.light);
    d.light = null;
    d.sigil?.release();
    d.sigil = null;
    if (d.force !== null) fx.pool.removeForce(d.force);
    d.force = null;
    d.forceObj = null;
    d.lens = 0;
    lensUpdate(fx, d);
  };
  // the lens: ours prefers slot 1, takes slot 0 only when 1 is held by someone else, and only
  // ever clears a slot still holding what we wrote
  const lensUpdate = (fx: Fx, d: Cast) => {
    const L = fx.lens;
    const mine = (i: number) => i === d.lensSlot && L.lenses[i].strength === d.lensStr && L.lenses[i].pos.equals(d.lensPos);
    const free = (i: number) => !(L.lenses[i].strength > 1e-4) || mine(i);
    if (d.lens > 1e-3) {
      const slot = free(1) ? 1 : free(0) ? 0 : null;
      if (d.lensSlot !== null && slot !== d.lensSlot && mine(d.lensSlot)) L.lenses[d.lensSlot].strength = 0;
      d.lensSlot = slot;
      if (slot !== null) {
        L.set(slot, d.S, Math.max(d.E, 1e-3), d.hz, d.lens);
        d.lensPos.copy(L.lenses[slot].pos);
        d.lensStr = L.lenses[slot].strength;
        L.active = true;
      }
    } else if (d.lensSlot !== null) {
      if (mine(d.lensSlot)) L.lenses[d.lensSlot].strength = 0;
      d.lensSlot = null;
      if (L.lenses.every((s) => !(s.strength > 1e-4)) && !(L.shell.amount > 1e-4)) L.active = false;
    }
  };
  const splat = (fx: Fx, x: number, z: number, radius: number, heat: number, char: number, glow: number, pattern: string, seed: number, width = 0) =>
    fx.ground.splat({ x, z, radius, heat, char, glow, pattern, seed: seed % 100, width });

  const implode = (fx: Fx, d: Cast, l: Look, x: number, dt: number) => {
    const I = l.intensity, cl = l.collapse, em = d.em!;
    const R = d.Rg * Math.max(0.06, 1 - Math.pow(x, 2.2));
    const core = l.star.clone().lerp(WHITE, sstep(0.2, 0.9, x)), limb = l.limb.clone().lerp(l.shock, sstep(0.3, 1, x));
    placeStar(d, d.S, R, (2 + 10 * x * x * x) * I, l, 0.4 * x, 0, 2.6 + 1.5 * x, 0.6 * (1 - x), core, limb);
    d.E = (0.25 + 0.4 * x) * l.size;
    d.hz = 0.2 * l.size * sstep(0.85, 1, x) * Math.min(cl, 1);
    d.lens = l.lensing * cl * (0.1 + 0.7 * x * x);
    if (d.forceObj && d.forceObj.type === "attract") d.forceObj.strength = 80 * cl * x * x;
    em.wind.pos.copy(d.S); em.wind.radius = R; fx.pool.rate(em.wind, 100 * l.sparks * (1 - x), dt);
    em.inMote.pos.copy(d.S); em.inMote.radius = 3.2 * l.size; fx.pool.rate(em.inMote, 1400 * x * cl * l.sparks, dt);
    const L = fx.lights.get(d.light);
    if (L) {
      L.pos.copy(d.S);
      L.color.copy(l.giantLight).lerp(l.void, x);
      L.intensity = 26 * I * (1 - sstep(0, 0.8, x)) + 1;
    }
    if (d.sigil) {
      d.sigil.radius = 2.3 * l.size * (1 - 0.85 * Math.pow(x, 1.5));
      d.sigil.intensity = (4 + 10 * x) * I;
      d.sigil.color.copy(d.sigilCol).lerp(l.void, x);
    }
    fx.shake += (0.04 + 0.2 * x * x) * dt * 6;
    const reach = 7 * l.size;
    for (const t of fx.targets) {
      const dist = mid(t, _a).distanceTo(d.S);
      if (dist <= reach) fx.mark(t.object, (s) => (s.corrupt = Math.max(s.corrupt, 0.5 * x * (1 - dist / reach))));
    }
  };

  const bang = (fx: Fx, c: CastCtx, d: Cast, l: Look) => {
    d.banged = true;
    const I = l.intensity, s = l.size, bl = l.blast, G = d.G, Sx = d.S, em = d.em!;
    d.flash = Math.max(d.flash, 0.35 * I);
    fx.shake += 1;
    if (!fx.reduced) {
      fx.kick.addPunch(5, 0.25);
      fx.hitstop(0.08);
    }
    d.sigil?.release();
    d.sigil = null;
    const fi = balls.findIndex((b) => !b.busy);
    d.fb = fi < 0 ? null : fi;
    if (d.fb !== null) balls[d.fb].busy = true;
    else {
      em.flame.pos.copy(Sx); em.flame.vel.set(0, 0.5, 0); fx.pool.burst(em.flame, 160 * bl);
    }
    const si = shells.findIndex((b) => !b.busy);
    d.sh = si < 0 ? null : si;
    if (d.sh !== null) {
      shells[d.sh].busy = true;
      shells[d.sh].mesh.visible = true;
    }
    arcsOff(d);
    for (let k = 0; k < 4; k++) {
      const h = arcs.acquire();
      if (!h) break;
      h.intensity = 0;
      d.arcs[k] = h;
    }
    _a.set(Math.cos(d.rot), 0, Math.sin(d.rot));
    d.ax.copy(UP).addScaledVector(_a, 0.55).normalize();
    fx.shocks.spawn({ pos: Sx.clone(), radius0: 0.4, radius1: 7 * s * bl, duration: 0.9, thickness: 1.2, distortion: 0.12 * bl, color: l.shock, intensity: 0, ground: false });
    fx.shocks.spawn({ pos: G.clone().setY(G.y + 0.02), radius0: 0.8, radius1: 10 * s * bl, duration: 1.1, thickness: 1, distortion: 0.05 * bl, color: l.shock, intensity: 0, ground: true });
    em.spark.pos.copy(Sx); em.spark.vel.set(0, 2, 0); fx.pool.burst(em.spark, 120 * l.sparks);
    em.ejecta.pos.copy(Sx); em.ejecta.vel.set(0, 3, 0); fx.pool.burst(em.ejecta, 320 * l.sparks * bl);
    em.dust.pos.copy(G).setY(G.y + 0.2); em.dust.radius = 1.2 * s; em.dust.vel.set(0, 0.5, 0); fx.pool.burst(em.dust, 260 * l.smoke * bl);
    splat(fx, G.x, G.z, 3 * s, 0.35, 0.8, 0, "noise", c.seed);
    splat(fx, G.x, G.z, 4.4 * s * bl, 0, 0.45, 0, "radial", c.seed + 1);
    splat(fx, G.x, G.z, 2.6 * s, 0.25, 0.4, 0.5, "ring", c.seed + 2, 0.5 * s);
    fx.impacts.add("scorch", G, 3.5 * s, 0.8, 6, FIRE);
    if (d.force !== null) fx.pool.removeForce(d.force);
    d.forceObj = { type: "shell", pos: Sx.clone(), radius: 0.4, width: 1.4, strength: 0 };
    d.force = fx.pool.addForce(d.forceObj);
    d.shockR = 0.4;
    const L = fx.lights.get(d.light);
    if (L) {
      L.range = 14;
      L.pos.copy(Sx);
    }
  };

  const afterglow = (fx: Fx, c: CastCtx, d: Cast, l: Look, tb: number, lx: number, dt: number) => {
    const I = l.intensity, s = l.size, bl = l.blast, em = d.em!;
    const fade = 1 - sstep(0.55, 1, lx);
    const pulsarOn = sstep(0.9, 1.4, tb) * l.pulsar * (1 - sstep(0.7, 1, lx));
    const Rf = 0.25 + 1.7 * s * Math.sqrt(bl) * Math.pow(1 - Math.exp(-tb * 5.5), 0.55) + 0.12 * tb;
    _fp.copy(d.S);
    _fp.y += 0.45 * Math.pow(Math.max(tb - 0.3, 0), 1.4);
    if (d.fb !== null) {
      const b = balls[d.fb];
      b.v.visible = Rf > 1e-3 && fade > 1e-3;
      b.v.position.copy(_fp);
      b.v.scale.setScalar(Rf * 1.45);
      (b.u.fb.value as THREE.Vector4).set(Rf, tb, l.fireball * I, d.seed);
      (b.u.fb2.value as THREE.Vector4).set(5500, l.soot, fade, sstep(0.8, 2.6, tb));
      (b.u.pos.value as THREE.Vector3).copy(_fp);
      (b.u.glow.value as THREE.Color).copy(l.filament);
      if (fade <= 0) {
        b.busy = false;
        b.v.visible = false;
        d.fb = null;
      }
    }
    if (d.star !== null) {
      const R = (0.07 + 0.35 * Math.exp(-tb / 0.05)) * s * (1 - sstep(0.85, 1, lx));
      placeStar(d, d.S, R, (10 + 60 * Math.exp(-tb / 0.08)) * I, l, 0.5, 0, 8, 0, WHITE, l.shock, 1.2 * Math.max(Math.exp(-tb / 0.1), pulsarOn));
    }
    d.lens = 0;
    const front = 0.4 + (7 * s * bl - 0.4) * Math.pow(Math.min(tb / 0.9, 1), 0.4);
    const cond = sstep(0.02, 0.05, tb) * (1 - sstep(0.08, 0.22, tb));
    if (d.sh !== null) {
      const u = shells[d.sh].u, glare = 2.5 * Math.exp(-tb / 0.07), shafts = 1.2 * l.rays * Math.exp(-tb / 0.15);
      (u.a.value as THREE.Vector4).set(d.S.x, d.S.y, d.S.z, cond > 0 ? front : 0);
      (u.b.value as THREE.Vector4).set(tb, I, 0.14, d.seed);
      (u.c.value as THREE.Vector4).set(glare, shafts, (1.6 + 4.4 * Math.exp(-tb / 0.15)) * s, 0.45 * pulsarOn);
      (u.d.value as THREE.Vector4).set(cond * bl, 2 * Math.exp(-tb / 0.1), 0, 0);
      (u.hot.value as THREE.Color).copy(WHITE).lerp(l.shock, 0.3);
      (u.shock.value as THREE.Color).copy(l.shock);
      (u.core.value as THREE.Color).copy(l.core);
      shells[d.sh].mesh.visible = cond > 0 || glare + shafts > 0.01 || pulsarOn > 0.001;
    }
    const xr = Math.min(tb / 1.1, 1), rr = 0.4 + 9 * s * bl * Math.pow(xr, 0.45);
    const ring = d.arcs[0], wide = d.arcs[1];
    if (ring) {
      ring.p0.set(d.S.x, d.S.y, d.S.z, rr); ring.p1.set(d.e1.x, d.e1.y, d.e1.z, 0.22 * s * (1 + 2.5 * xr)); ring.p2.set(d.e2.x, d.e2.y, d.e2.z, 0.03);
      ring.p3.set(d.seed * 0.1, 1, 0.75 * sstep(0.02, 0.08, tb) * (1 - xr) ** 1.2, 3 * Math.exp(-tb / 0.08));
      ring.color.copy(l.shock); ring.intensity = I;
    }
    if (wide) {
      wide.p0.set(d.S.x, d.S.y, d.S.z, rr * 0.9); wide.p1.set(d.e1.x, d.e1.y, d.e1.z, 0.6 * s * (1 + 2 * xr)); wide.p2.set(d.e2.x, d.e2.y, d.e2.z, 0.05);
      wide.p3.set(d.seed * 0.1 + 0.3, 1, 0.3 * sstep(0.04, 0.12, tb) * (1 - xr) ** 1.5, 0);
      wide.color.copy(l.shock); wide.intensity = I;
    }
    const om = c.age * 7.5, ca = Math.cos(om), sa = Math.sin(om);
    _a.set(d.ax.x * ca - d.ax.z * sa, d.ax.y, d.ax.x * sa + d.ax.z * ca);
    const len = 5.5 * s * sstep(0.9, 1.3, tb);
    for (let k = 0; k < 2; k++) {
      const h = d.arcs[2 + k];
      if (!h) continue;
      const sg = k ? -1 : 1;
      h.p0.set(d.S.x + _a.x * sg * 0.05, d.S.y + _a.y * sg * 0.05, d.S.z + _a.z * sg * 0.05, 0.03 * s);
      h.p1.set(d.S.x + _a.x * sg * len, d.S.y + _a.y * sg * len, d.S.z + _a.z * sg * len, 0.3 * s);
      h.p2.set(0, 0, 0, 0);
      h.p3.set(k * 0.5, 0, 0, 0);
      h.color.copy(l.shock).lerp(l.void, 0.2);
      h.intensity = 1.2 * I * pulsarOn;
    }
    const L = fx.lights.get(d.light);
    if (L) {
      _v.subVectors(fx.camera, d.S).normalize();
      const beat = Math.abs(_a.dot(_v));
      L.pos.copy(_fp);
      L.color.copy(l.shock).lerp(FIRE, sstep(0.03, 0.6, tb));
      L.intensity = (150 * Math.exp(-tb / 0.08) + 70 * Math.exp(-tb / 0.6) + 14 * Math.exp(-tb / 2) * fade + 8 * pulsarOn * (0.6 + 0.8 * beat)) * I;
      L.range = 14 - 4 * sstep(0.3, 1.5, tb);
    }
    const F = d.forceObj;
    if (F && F.type === "shell") {
      d.shockR += dt * 16;
      F.radius = d.shockR;
      F.strength = 150 * bl * Math.max(0, 1 - d.shockR / 14);
      if (d.shockR > 14 && d.force !== null) {
        fx.pool.removeForce(d.force);
        d.force = null;
        d.forceObj = null;
      }
    }
    const reach = 10 * s * bl;
    for (const t of fx.targets) {
      if (d.hit.includes(t.object)) continue;
      const dist = mid(t, _b).distanceTo(d.S);
      if (dist > front) continue;
      d.hit.push(t.object);
      if (dist > reach) continue;
      const k = 1 - dist / reach;
      fx.mark(t.object, (st) => (st.burn = Math.max(st.burn, 0.9 * k + 0.2)));
    }
    if (tb > 0.5 && lx < 0.8) {
      em.smoke.pos.copy(_fp).setY(_fp.y + 0.6 * Rf); em.smoke.radius = 0.6 * Rf; em.smoke.vel.set(0, 1, 0); fx.pool.rate(em.smoke, 14 * l.smoke * (1 - lx), dt);
    }
    if (lx > 0 && lx < 0.85) {
      em.mote.pos.copy(d.G).setY(d.G.y + 0.05); em.mote.radius = 2.6 * s; em.mote.vel.set(0, 1.2, 0); fx.pool.rate(em.mote, 80 * l.sparks * (1 - lx), dt);
    }
  };

  return {
    newCast: () => new Cast(),

    phase(s, fx, c, d, p: Phase) {
      const l = look(s);
      if (p === "charge") {
        releaseAll(fx, d);
        Object.assign(d, new Cast());
        d.em = emitters.clone();
        d.G.set(c.to.x, 0, c.to.z);
        d.Rg = 0.9 * l.size;
        d.S.set(c.to.x, d.G.y + 2 + d.Rg, c.to.z);
        d.rot = (c.seed % 628) / 100;
        d.seed = (c.seed % 89) * 0.37;
        d.starSeed = (c.seed % 97) * 0.173;
        d.star = stars.acquire();
        placeStar(d, d.S, 0, 0, l, 0, 0, 2.6, 0.6, l.star, l.limb);
        d.light = fx.lights.acquire();
        const L = fx.lights.get(d.light);
        if (L) {
          L.range = 10;
          L.intensity = 0;
          L.shadows = true;
          L.color.copy(l.giantLight);
          L.pos.copy(d.S);
        }
        d.sigilCol.copy(l.star);
        d.sigil = fx.sigils.acquire({ style: "holy", pos: d.G.clone().setY(d.G.y + 0.03), normal: UP, radius: 2.3 * l.size, color: l.star, seed: c.seed % 1000, rotation: d.rot, reveal: 0, intensity: 0 });
        _a.subVectors(fx.camera, d.S).setY(0);
        if (_a.lengthSq() < 1e-4) _a.set(0, 0, 1);
        _a.normalize();
        _b.copy(UP).addScaledVector(_a, 0.3).normalize();
        d.e1.crossVectors(_b, _a).normalize();
        d.e2.crossVectors(_b, d.e1);
      } else if (p === "impact") {
        d.forceObj = { type: "attract", pos: d.S.clone(), strength: 0, softening: 0.4, swallow: 0.15, reach: 9 };
        d.force = fx.pool.addForce(d.forceObj);
        fx.shocks.spawn({ pos: d.S.clone(), radius0: 4 * l.size, radius1: 0.3, duration: TI, thickness: 1, distortion: 0.035 * l.collapse, color: l.shock, intensity: 0, ground: false });
        fx.shake += 0.2;
      } else if (p === "done") releaseAll(fx, d);
    },

    update(s, fx, c, d, dt) {
      const l = look(s), I = l.intensity, em = d.em;
      sceneLight(fx.scene, sunDirV, sunColV, ambV);
      d.rot += dt * (c.phase === "charge" ? 0.8 : 6);
      d.flash *= Math.exp(-dt * 7);
      fx.kick.level += d.flash;
      if (d.sigil) d.sigil.rotation = d.rot;
      if (!em) return;
      if (c.phase === "charge") {
        const k = c.t / c.durations.charge;
        const grow = easeOutBack(sstep(0.08, 0.5, k));
        const amp = 0.06 * sstep(0.45, 1, k);
        d.ph += dt * (4 + 22 * k * k);
        const wob = Math.sin(d.ph);
        if (wob > 0.97 && c.age - d.lastPeak > 0.2) d.lastPeak = c.age;
        const since = c.age - d.lastPeak;
        d.ring = k > 0.45 && since < 0.7 ? 1 + since * 3 : 0;
        const R = Math.max(d.Rg * grow * (1 + amp * wob), 0.04 * sstep(0, 0.08, k));
        const pulse = amp * 8 * Math.max(wob, 0);
        placeStar(d, d.S, R, (1.1 + 1.2 * k) * I * (1 + 0.5 * pulse), l, pulse, d.ring, 2.6, 0.6, l.star, l.limb);
        em.gather.pos.copy(d.S); fx.pool.rate(em.gather, 700 * (1 - sstep(0.2, 0.6, k)) * l.sparks, dt);
        em.wind.pos.copy(d.S); em.wind.radius = R; fx.pool.rate(em.wind, 140 * l.sparks * sstep(0.3, 0.6, k), dt);
        const L = fx.lights.get(d.light);
        if (L) {
          L.pos.copy(d.S);
          L.range = 10;
          L.color.copy(l.giantLight);
          L.intensity = 26 * grow * (1 + 0.6 * pulse) * I;
        }
        if (d.sigil) {
          d.sigil.reveal = sstep(0, 0.6, k);
          d.sigil.intensity = (1.5 + 2.5 * k) * I;
          d.sigil.radius = 2.3 * l.size;
        }
      } else {
        const t = c.phase === "impact" ? c.t : c.durations.impact + c.t;
        const lx = c.phase === "linger" ? c.t / c.durations.linger : 0;
        if (t < TI) implode(fx, d, l, t / TI, dt);
        else {
          if (!d.banged) bang(fx, c, d, l);
          afterglow(fx, c, d, l, t - TI, lx, dt);
        }
      }
      lensUpdate(fx, d);
    },
  };
}
