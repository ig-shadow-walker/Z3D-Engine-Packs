// Light for three.js games: Judgment and Radiant Lance (the Z3D engine's spells/light.rs; after
// Ultra Elements' light.js, MIT).
//
// Judgment: a storm deck races out from over the target and the sun goes (a raymarched slab of
// cloud dimming the scene's sun and sky light); a hole tears open and blazes, a thin ray drops
// through, then the shaft slams open: a sheath of dust lit through the cloud gaps, a kernel of
// braided plasma lanes, helical threads. Impact: an air and a ground shock, a force shell, a dust
// ring, rock and molten spatter, the floor fractured and glowing.
// Radiant Lance: a held beam from the focus: a core ribbon, a soft volume sheath, motes streaming
// along it, a contact flare, glow splats where it lands, a line light.

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import { shapeMaterial, type Expr, type FxShared } from "../fx";
import type { Force } from "../pool";
import { Emitter } from "../pool";
import type { Sigil } from "../sigils";
import type { CastCtx, Fx, Phase, Spell, SpellFile, TargetInfo } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import type { AnalyticRibbons, Ribbon } from "../trails";
import type { Volume } from "../volumes";

const { abs, clamp, cos, distance, dot, exp, float, Fn, If, Loop, Break, Discard, length, max, min, mix, normalize, positionWorld, cameraPosition, pow, sin, step, uniform, vec2, vec3, vec4 } = TSL as Expr;

const HALO = 1.6;
const SKY = 22;
const DECK_Y = 13;
const DECK_H = 8;

const sstep = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
const easeOutBack = (x: number) => 1 + 2.70158 * (x - 1) ** 3 + 1.70158 * (x - 1) ** 2;
/** smoothstep that also works with reversed edges (WGSL's doesn't). */
const ss = (e0: Expr | number, e1: Expr | number, x: Expr): Expr => {
  const t = clamp(x.sub(e0).div(float(e1).sub(e0)), 0, 1);
  return t.mul(t).mul(float(3).sub(t.mul(2)));
};

interface BeamU {
  beam: Expr;
  beam2: Expr;
  src: Expr;
  dir: Expr;
  core: Expr;
  glow: Expr;
}

function beamUniforms(): BeamU {
  return {
    beam: uniform(new THREE.Vector4()),
    beam2: uniform(new THREE.Vector4(1, 1, 0.5, 0)),
    src: uniform(new THREE.Vector4()),
    dir: uniform(new THREE.Vector4(0, -1, 0, 1)),
    core: uniform(new THREE.Vector3(1, 1, 1)),
    glow: uniform(new THREE.Vector3(1, 0.6, 0.2)),
  };
}

/** HG in-scatter of the beam's own light towards the eye, eased looking down the column. */
function phase(u: BeamU, pw: Expr, k: number): Expr {
  const mu = dot(u.dir.xyz, normalize(cameraPosition.sub(pw)));
  const g = u.beam.z, g2 = g.mul(g);
  const mu2 = mu.mul(mu);
  return pow(float(1).add(g2).div(max(float(1).add(g2).sub(g.mul(2).mul(mu)), 1e-3)), 1.5).div(float(1).add(mu2.mul(mu2).mul(k)));
}

/** Radiant Lance's sheath (BEAM_GLSL). */
function beamSample(shared: FxShared, u: BeamU) {
  return (pw: Expr, pl: Expr) => {
    const time = shared.time;
    const R = u.beam2.x, L = u.beam2.y, S = u.dir.w, seed = u.src.w;
    const r = length(pl.xz).mul(S).div(R);
    const inside = float(1).sub(step(HALO, r));
    const s = dot(pw.sub(u.src.xyz), u.dir.xyz);
    const a = time.mul(0.13);
    const qq = pl.xz.mul(S);
    const q = vec2(cos(a).mul(qq.x).sub(sin(a).mul(qq.y)), sin(a).mul(qq.x).add(cos(a).mul(qq.y)));
    const n = shared.noise3v(vec3(q.mul(0.42), s.mul(0.006).sub(time.mul(0.045))).add(seed));
    const r0 = clamp(n.r.mul(0.6).add(n.b.mul(0.4)).mul(2).sub(0.55), 0, 1);
    const rays = mix(float(1), r0.mul(r0).mul(1.7).add(0.18), u.beam.y);
    const body = exp(r.mul(r).mul(-3)).mul(0.45).add(0.55).mul(ss(1, 0.55, r)).add(exp(max(r.sub(0.6), 0).mul(-3)).mul(0.2).mul(ss(HALO, HALO - 0.3, r)));
    const core = exp(r.mul(r).mul(-30));
    const along = ss(0, u.beam2.z, s.div(L)).mul(ss(u.beam.w, u.beam.w.sub(0.8), s)).mul(ss(L.add(R.mul(0.6)), L, s));
    const dc = pw.sub(u.src.xyz).sub(u.dir.xyz.mul(L));
    const flare = u.beam2.w.mul(exp(dot(dc, dc).negate().div(R.mul(R).mul(0.3)))).mul(step(s, u.beam.w.add(0.01)));
    const e = body.mul(rays).add(core.mul(1.4)).mul(along).mul(phase(u, pw, 5)).add(flare).mul(inside);
    const emission = mix(u.glow, u.core, clamp(core.mul(1.3).add(flare.mul(0.5)), 0, 1)).mul(e.mul(u.beam.x));
    return { sigma: R.mul(1e-6), albedo: vec3(0), emission };
  };
}

/** Judgment's kernel: braided plasma lanes (KERNEL_GLSL). */
function kernelSample(shared: FxShared, u: BeamU) {
  return (pw: Expr, pl: Expr) => {
    const time = shared.time;
    const R = u.beam2.x, L = u.beam2.y, S = u.dir.w, seed = u.src.w;
    const r = length(pl.xz).mul(S).div(R);
    const inside = float(1).sub(step(HALO, r));
    const s = dot(pw.sub(u.src.xyz), u.dir.xyz);
    const along = ss(0, 1.5, s).mul(ss(u.beam.w, u.beam.w.sub(0.8), s)).mul(ss(L.add(R.mul(0.6)), L, s));
    const a = s.mul(0.2).add(time.mul(1.1));
    const ca = cos(a), sa = sin(a);
    const qq = pl.xz.mul(S);
    const q = vec2(ca.mul(qq.x).sub(sa.mul(qq.y)), sa.mul(qq.x).add(ca.mul(qq.y)));
    const n = shared.noise3v(vec3(q.mul(0.42), s.mul(0.022).sub(time.mul(0.7))).add(seed));
    const l1 = float(1).sub(abs(n.r.mul(2).sub(1)));
    const lane = l1.mul(l1).mul(l1);
    const knot = shared.noise3(vec3(q.mul(0.16), s.mul(0.05).sub(time.mul(2.1))).add(seed.mul(1.7)));
    const lanes = mix(float(1), lane.mul(3.4).mul(knot.mul(1.6).add(0.35)).add(0.16), u.beam.y);
    const env = exp(r.mul(r).mul(-2)).mul(ss(HALO, 0.75, r));
    const hot = exp(r.mul(r).mul(-7));
    const dc = pw.sub(u.src.xyz).sub(u.dir.xyz.mul(L));
    const flare = u.beam2.w.mul(exp(dot(dc, dc).negate().div(R.mul(R).mul(0.5)))).mul(step(s, u.beam.w.add(0.01)));
    const e = env.mul(lanes.mul(0.8).add(0.2)).add(hot.mul(lanes).mul(0.9)).mul(along).mul(phase(u, pw, 5)).add(flare).mul(inside);
    const emission = mix(u.glow, u.core, clamp(hot.mul(lanes).mul(0.75).add(flare.mul(0.4)).add(0.15), 0, 1)).mul(e.mul(u.beam.x));
    return { sigma: R.mul(1e-6), albedo: vec3(0), emission };
  };
}

/** Judgment's sheath: dust in the light through the cloud gaps (SHEATH_GLSL). */
function sheathSample(shared: FxShared, u: BeamU) {
  return (pw: Expr, pl: Expr) => {
    const time = shared.time;
    const R = u.beam2.x.mul(HALO), L = u.beam2.y, S = u.dir.w, seed = u.src.w;
    const s = dot(pw.sub(u.src.xyz), u.dir.xyz);
    const k = clamp(s.div(L), 0, 1);
    const Rz = R.mul(k.mul(0.58).add(0.42));
    const q = pl.xz.mul(S).div(Rz);
    const r = length(q);
    const inside = float(1).sub(step(1, r));
    const along = ss(0, 0.05, k).mul(ss(u.beam.w, u.beam.w.sub(1), s)).mul(ss(L.add(0.5), L, s));
    const n = shared.noise3v(vec3(q.mul(0.34).add(seed), time.mul(0.03)));
    const b0 = ss(0.32, 0.72, n.r.mul(0.7).add(n.g.mul(0.3)));
    const blades = mix(float(1), b0.mul(b0).mul(1.7).add(0.03), u.beam.y);
    const dp = pw.mul(0.2).add(vec3(sin(pw.y.mul(0.4).add(time.mul(0.5))).mul(0.13), time.mul(0.2), 0)).add(seed);
    const d0 = shared.noise3(dp);
    const dust = d0.mul(d0).mul(2.5).add(0.12).add(u.beam2.z.mul(1.8).mul(exp(L.sub(s).mul(-0.5))).mul(ss(0.25, 0.7, d0)));
    const body = ss(1, 0.62, r).mul(exp(r.mul(r).mul(-2.6)).mul(0.7).add(0.3));
    const emission = mix(u.glow, u.core, exp(r.mul(r).mul(-5)).mul(0.55)).mul(body.mul(blades).mul(dust).mul(along).mul(phase(u, pw, 3)).mul(u.beam.x).mul(inside));
    return { sigma: u.beam2.x.mul(1e-6), albedo: vec3(0), emission };
  };
}

function setBeam(u: BeamU, src: THREE.Vector3, dir: THREE.Vector3, R: number, L: number, S: number) {
  u.src.value.set(src.x, src.y, src.z, u.src.value.w);
  u.dir.value.set(dir.x, dir.y, dir.z, S);
  u.beam2.value.x = R;
  u.beam2.value.y = L;
}

interface BeamVol {
  v: Volume;
  u: BeamU;
  busy: boolean;
}

const _up = new THREE.Vector3(0, 1, 0);
const _a = new THREE.Vector3();
const _b = new THREE.Vector3();

/** Places a beam volume along src -> end (the contact), radius R. */
function placeBeam(b: BeamVol, src: THREE.Vector3, end: THREE.Vector3, R: number): void {
  _a.subVectors(end, src);
  const L = Math.max(_a.length(), 1e-3);
  _a.divideScalar(L);
  b.v.quaternion.setFromUnitVectors(_up, _a);
  b.v.position.copy(src).addScaledVector(_a, 0.5 * L);
  b.v.scale.set(R * HALO, 0.5 * L + R * HALO, R * HALO);
  setBeam(b.u, src, _a, R, L, R * HALO);
}

/** The storm deck (DECK_FRAG): stacked slices of cloud lit from the holes, the blaze above. */
function deckMaterial(shared: FxShared, u: { deck: Expr; deck2: Expr; c: Expr; h0: Expr; h1: Expr; lit: Expr; hot: Expr; dark: Expr }): THREE.MeshBasicNodeMaterial {
  const deckD = Fn(([p]: [Expr]) => {
    const dv = p.xz.sub(u.c.xy);
    const rc = length(dv);
    const a = u.deck2.x.div(rc.mul(0.085).add(1));
    const ca = cos(a), sa = sin(a);
    const q = vec2(ca.mul(dv.x).sub(sa.mul(dv.y)), sa.mul(dv.x).add(ca.mul(dv.y))).add(u.c.xy);
    const h = p.y.sub(u.deck.x).div(u.deck.y);
    const n = shared.noise3v(vec3(q.mul(0.011), u.deck2.y));
    const m = shared.noise3(vec3(q.mul(0.03), h.mul(0.12).add(u.deck2.y.mul(1.7))));
    const d = n.r.mul(0.5).add(m.mul(0.62)).sub(0.56).add(h.sub(0.5).mul(1.05)).toVar();
    d.addAssign(ss(u.deck.w, u.deck.w.sub(24), rc).mul(u.deck.z).sub(1).mul(1.3));
    for (const hole of [u.h0, u.h1]) {
      const R = hole.z;
      const r = distance(p.xz, hole.xy);
      const rim = R.mul(n.g.mul(0.6).add(0.72));
      d.subAssign(float(1).sub(ss(rim, rim.add(3.5).add(R.mul(0.35)), r)).mul(1.4).mul(step(0.01, R)));
    }
    return d;
  });
  const color = Fn(() => {
    const vw = positionWorld;
    const rd = normalize(vw.sub(cameraPosition));
    If(rd.y.lessThan(0.012), () => {
      Discard();
    });
    const N = u.deck2.z;
    const tAll = u.deck.y.div(rd.y);
    const dt = tAll.div(N);
    const p = vw.add(rd.mul(dt.mul(0.5))).toVar();
    const T = float(1).toVar();
    const scat = vec3(0).toVar();
    const fine = shared.noise3(vec3(vw.xz.mul(0.11), u.deck2.y.mul(3)));
    const big = shared.noise3(vec3(vw.xz.mul(0.007).add(0.3), u.deck2.y.mul(0.5)));
    Loop(16, ({ i }: { i: Expr }) => {
      If(float(i).greaterThanEqual(N).or(T.lessThan(0.03)), () => {
        Break();
      });
      const d = deckD(p);
      If(d.greaterThan(0), () => {
        const sg = clamp(d.mul(4), 0, 1).mul(2.2);
        const h = clamp(p.y.sub(u.deck.x).div(u.deck.y), 0, 1);
        const lit = vec3(0).toVar();
        for (const hole of [u.h0, u.h1]) {
          const I = hole.w;
          const v = vec3(hole.x, u.deck.x.add(u.deck.y.mul(0.35)), hole.y).sub(p);
          const l = length(v);
          const tau = max(deckD(p.add(v.div(max(l, 1e-3)).mul(min(2.6, l)))), 0).mul(2.4);
          lit.addAssign(u.lit.mul(I.mul(exp(l.div(-5)).mul(1.1).add(exp(l.div(-14)).mul(0.12))).mul(exp(tau.negate()).mul(0.85).add(0.15))).mul(step(0.0001, I)));
        }
        const c = u.dark.mul(float(1.2).sub(h.mul(1.05))).mul(big.mul(1.6).add(0.3)).add(lit).mul(fine.mul(0.6).add(0.7));
        const tr = exp(sg.negate().mul(min(dt, 5)));
        const a = T.mul(float(1).sub(tr));
        scat.addAssign(c.mul(a));
        T.mulAssign(tr);
      });
      p.addAssign(rd.mul(dt));
    });
    const em = vec3(0).toVar();
    const pt = vw.add(rd.mul(tAll));
    for (const hole of [u.h0, u.h1]) {
      const R = hole.z;
      const dv = pt.xz.sub(hole.xy);
      const l = length(dv);
      const r = l.div(max(R, 0.01));
      const st = shared.noise3(vec3(dv.div(max(l, 1e-3)).mul(0.6), shared.time.mul(0.05)));
      em.addAssign(u.hot.mul(hole.w.mul(ss(1.3, 0.15, r)).mul(st.mul(st).mul(1.7).add(0.3))).mul(step(0.01, R)));
    }
    const far = ss(150, 70, distance(vw.xz, cameraPosition.xz));
    const alpha = clamp(float(1).sub(T).mul(far), 0, 0.999);
    const col = scat.div(max(float(1).sub(T), 1e-3));
    return vec4(shared.emit(col.mul(alpha).add(em.mul(T).mul(far))), alpha);
  });
  return shapeMaterial("premultiplied", color());
}

interface Look {
  intensity: number;
  width: number;
  sigil: number;
  tilt: number;
  rays: number;
  scatter: number;
  motes: number;
  feathers: number;
  glow: number;
  storm: number;
  dust: number;
  molten: number;
  lance: number;
  core: THREE.Color;
  color: THREE.Color;
  light: THREE.Color;
  sig: THREE.Color;
}

function look(s: Table): Look {
  const core = colour(s, "core", "#fff4dc"), color = colour(s, "color", "#ffb84a");
  return {
    intensity: number(s, "intensity", 1),
    width: number(s, "width", 2),
    sigil: number(s, "sigil", 1.5),
    tilt: number(s, "tilt", 18),
    rays: number(s, "rays", 0.85),
    scatter: number(s, "scatter", 0.35),
    motes: number(s, "motes", 1),
    feathers: number(s, "feathers", 1),
    glow: number(s, "glow", 1),
    storm: number(s, "storm", 1),
    dust: number(s, "dust", 1),
    molten: number(s, "molten", 1),
    lance: number(s, "lance", 0.6),
    core,
    color,
    light: color.clone().lerp(core, 0.4),
    sig: color.clone().lerp(core, 0.25),
  };
}

class Emitters {
  constructor(
    readonly mote: Emitter,
    readonly ringMote: Emitter,
    readonly gather: Emitter,
    readonly feather: Emitter,
    readonly stream: Emitter,
    readonly spark: Emitter,
    readonly fleck: Emitter,
    readonly dust: Emitter,
    readonly rock: Emitter,
    readonly molten: Emitter,
  ) {}
  clone(): Emitters {
    return new Emitters(this.mote.clone(), this.ringMote.clone(), this.gather.clone(), this.feather.clone(), this.stream.clone(), this.spark.clone(), this.fleck.clone(), this.dust.clone(), this.rock.clone(), this.molten.clone());
  }
}

export class Cast {
  em: Emitters | null = null;
  src = new THREE.Vector3();
  end = new THREE.Vector3();
  g = new THREE.Vector3();
  dir = new THREE.Vector3();
  vol: BeamVol | null = null;
  sheath: BeamVol | null = null;
  core: Ribbon | null = null;
  sigil: Sigil | null = null;
  light: number | null = null;
  fill: number | null = null;
  vortex: number | null = null;
  vortexF: Force | null = null;
  blast: number | null = null;
  blastF: (Force & { type: "shell" }) | null = null;
  holy: { age: number } | null = null;
  thr: (Ribbon | null)[] = [null, null, null, null];
  hole = -1;
  blastR = 0;
  r1 = 0;
  L = 0;
  splatT = 0;
  rot = 0;
}

/** The first surface along a ray (the floor or a target's body) within `max`; 0 if none. */
function raycast(targets: TargetInfo[], from: THREE.Vector3, dir: THREE.Vector3, maxDist: number): number {
  let best = maxDist + 1;
  if (dir.y < -1e-4) {
    const t = from.y / -dir.y;
    if (t > 0) best = Math.min(best, t);
  }
  for (const t of targets) {
    const ox = from.x - t.pos.x, oz = from.z - t.pos.z;
    const a = dir.x * dir.x + dir.z * dir.z;
    if (a < 1e-8) continue;
    const b = ox * dir.x + oz * dir.z, c = ox * ox + oz * oz - 0.35 * 0.35;
    const h = b * b - a * c;
    if (h < 0) continue;
    const s = (-b - Math.sqrt(h)) / a;
    const y = from.y + dir.y * s;
    if (s > 0 && y > t.pos.y && y < t.top) best = Math.min(best, s);
  }
  return best <= maxDist ? best : 0;
}

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const shared = fx.shared, P = fx.pool;
  const kind = (name: string) => P.kind(`light.${name}`) ?? 0;
  const gather = new Emitter(kind("mote"), "shell", 1, 0.2, -2.4);
  gather.lifeScale = 0.25;
  const kit = new Emitters(
    new Emitter(kind("mote"), "disk", 1, 0.6, 0),
    new Emitter(kind("mote"), "ring", 1.5, 0.25, 0),
    gather,
    new Emitter(kind("feather"), "line", 0.8, 0.6, 0),
    new Emitter(kind("stream"), "line", 0.12, 0.6, 0),
    new Emitter(kind("spark"), "sphere", 0.25, 3, 4),
    new Emitter(kind("fleck"), "line", 1.5, 0.25, 0),
    new Emitter(kind("dust"), "ring", 1, 0.4, 11),
    new Emitter(kind("rock"), "disk", 1, 2, 4.5),
    new Emitter(kind("molten"), "disk", 0.8, 3, 3.5),
  );

  const volume = (make: (s: FxShared, u: BeamU) => (pw: Expr, pl: Expr) => { sigma: Expr; albedo: Expr; emission: Expr }, name: string, steps: number): BeamVol => {
    const u = beamUniforms();
    const v = fx.volumes.add({ name, shape: "capsule", sample: make(shared, u), maxSteps: steps });
    v.visible = false;
    return { v, u, busy: false };
  };
  const beams = [0, 1, 2, 3].map(() => volume(beamSample, "Light beam", 16));
  const kernels = [0, 1].map(() => volume(kernelSample, "Judgment kernel", 16));
  const sheaths = [0, 1].map(() => volume(sheathSample, "Judgment sheath", 12));

  const time = shared.time;
  // Radiant Lance's core: a straight strip (CORE_PATH, CORE_SHADE)
  const cores: AnalyticRibbons = fx.trails.ribbons({
    name: "Radiant Lance core",
    max: 6,
    segments: 12,
    path: (t, r) => vec4(mix(r.p0.xyz, r.p1.xyz, t), r.p0.w),
    emission: (r) => {
      const y = r.uv.y, s = r.uv.x.mul(r.p2.y);
      const hot = exp(y.mul(y).mul(-22)), soft = exp(y.mul(y).mul(-3.5)).mul(0.3);
      const flow = sin(s.mul(2.7).sub(time.mul(40)).add(r.p2.x)).mul(sin(s.mul(1.1).sub(time.mul(21)).add(r.p2.x.mul(1.7)))).mul(0.18).add(0.82);
      const k = ss(0, r.p2.z, r.uv.x).mul(ss(r.p2.w, r.p2.w.sub(0.5), s));
      const c = r.color;
      const peak = max(c.r, max(c.g, c.b));
      return mix(c, vec3(peak), 0.65).mul(hot).add(c.mul(soft)).mul(flow).mul(k).mul(r.aa);
    },
  });
  // Judgment's helical threads (THREAD_PATH, THREAD_SHADE)
  const threads: AnalyticRibbons = fx.trails.ribbons({
    name: "Judgment threads",
    max: 8,
    segments: 48,
    path: (t, r) => {
      const ax = r.p1.xyz.sub(r.p0.xyz);
      const dir = ax.div(max(r.p3.y, 1e-3));
      const tx = normalize(mix(vec3(1, 0, 0), dir.cross(vec3(0, 1, 0)), step(abs(dir.y), 0.99)));
      const ty = tx.cross(dir);
      const s = t.mul(r.p3.y), seed = r.p1.w;
      const ph = s.mul(r.p2.y).add(seed.mul(6.283)).add(time.mul(r.p3.x));
      const rr = r.p2.x.mul(sin(s.mul(0.41).add(seed.mul(5)).add(time.mul(2.3))).mul(0.4).add(0.5).add(sin(s.mul(1.7).sub(time.mul(8)).add(seed.mul(9))).mul(0.1)));
      const width = r.p0.w.mul(sin(s.mul(0.9).add(seed.mul(3)).sub(time.mul(5))).mul(0.4).add(0.6));
      return vec4(r.p0.xyz.add(ax.mul(t)).add(tx.mul(cos(ph)).add(ty.mul(sin(ph))).mul(rr)), width);
    },
    emission: (r) => {
      const y = r.uv.y, s = r.uv.x.mul(r.p3.y);
      const prof = exp(y.mul(y).mul(-5));
      const w = sin(s.mul(1.3).sub(time.mul(34)).add(r.p1.w.mul(19))).mul(sin(s.mul(0.37).sub(time.mul(11)).add(r.p1.w.mul(7)))).mul(0.5).add(0.5);
      const flow = w.mul(w).mul(0.75).add(0.25);
      const k = ss(0.5, 3, s).mul(ss(r.p2.w, r.p2.w.sub(0.5), s));
      return r.color.mul(prof).mul(flow).mul(k).mul(r.aa);
    },
  });

  // the storm deck: one for every cast, two holes
  const deckU = {
    deck: uniform(new THREE.Vector4(DECK_Y, DECK_H, 0, 0)),
    deck2: uniform(new THREE.Vector4(0, 0.37, 9, 0)),
    c: uniform(new THREE.Vector2()),
    h0: uniform(new THREE.Vector4()),
    h1: uniform(new THREE.Vector4()),
    lit: uniform(new THREE.Vector3(1, 0.8, 0.5)),
    hot: uniform(new THREE.Vector3(1, 1, 1)),
    dark: uniform(new THREE.Vector3(0.05, 0.06, 0.08)),
  };
  const deck = new THREE.Mesh(new THREE.PlaneGeometry(2, 2).rotateX(-Math.PI / 2), deckMaterial(shared, deckU));
  deck.position.set(0, DECK_Y, 0);
  deck.scale.set(170, 1, 170);
  deck.frustumCulled = false;
  deck.visible = false;
  deck.renderOrder = 4;
  deck.name = "Judgment storm deck";
  fx.scene.add(deck);
  const holes = [deckU.h0.value as THREE.Vector4, deckU.h1.value as THREE.Vector4];
  const holeBusy = [false, false];
  let cover = 0, front = 0, dim = 0, spin = 0;

  // the storm takes the sun and most of the sky light, and gives it back as it clears
  let suns: THREE.Light[] | null = null, skies: THREE.Light[] = [];
  let sunBase: number[] = [], skyBase: number[] = [], sunW: number[] = [], skyW: number[] = [];
  let dimmed = false;
  function stormApply(x: number, cv: number) {
    if (!suns) {
      suns = [];
      skies = [];
      fx.scene.traverse((o) => {
        if ((o as THREE.DirectionalLight).isDirectionalLight) suns!.push(o as THREE.Light);
        else if ((o as THREE.HemisphereLight).isHemisphereLight || (o as THREE.AmbientLight).isAmbientLight) skies.push(o as THREE.Light);
      });
    }
    const e = Math.max(x, 0.9 * cv);
    const now = suns.map((l) => l.intensity), skyNow = skies.map((l) => l.intensity);
    if (!dimmed) {
      if (e <= 0) return;
      sunBase = now;
      skyBase = skyNow;
      dimmed = true;
    } else if (now.some((v, i) => v !== sunW[i]) || skyNow.some((v, i) => v !== skyW[i])) {
      sunBase = now;
      skyBase = skyNow;
    }
    suns.forEach((l, i) => (l.intensity = sunBase[i] * (1 - 0.9 * x)));
    skies.forEach((l, i) => (l.intensity = skyBase[i] * (1 - 0.72 * x)));
    sunW = suns.map((l) => l.intensity);
    skyW = skies.map((l) => l.intensity);
    if (e <= 0) dimmed = false;
  }

  const axisAt = (d: Cast, y: number, out: THREE.Vector3) => out.copy(d.g).lerp(d.src, (y - d.g.y) / (d.src.y - d.g.y));
  const splat = (x: number, z: number, radius: number, glow: number, pattern: string, seed: number, heat = 0, char = 0, crack = 0) =>
    fx.ground.splat({ x, z, radius, glow, pattern, seed: seed % 100, heat, char, crack });
  const lightOf = (fx: Fx, i: number | null) => fx.lights.get(i);
  const coreV = (u: BeamU, p: Look) => {
    (u.core.value as THREE.Vector3).set(p.core.r, p.core.g, p.core.b);
    (u.glow.value as THREE.Vector3).set(p.color.r, p.color.g, p.color.b);
  };

  function release(fx: Fx, d: Cast) {
    for (const v of [d.vol, d.sheath]) {
      if (v) {
        v.v.visible = false;
        v.busy = false;
      }
    }
    d.vol = d.sheath = null;
    d.thr.forEach((h, j) => {
      h?.release();
      d.thr[j] = null;
    });
    if (d.hole >= 0) {
      holeBusy[d.hole] = false;
      holes[d.hole].set(0, 0, 0, 0);
      d.hole = -1;
    }
    d.core?.release();
    d.sigil?.release();
    d.core = d.sigil = null;
    fx.lights.release(d.light);
    fx.lights.release(d.fill);
    d.light = d.fill = null;
    if (d.vortex !== null) fx.pool.removeForce(d.vortex);
    if (d.blast !== null) fx.pool.removeForce(d.blast);
    d.vortex = d.blast = null;
    d.holy = null;
  }

  function beamParticles(fx: Fx, d: Cast, p: Look, em: Emitters, R: number, dt: number, k: number) {
    if (k <= 0) return;
    em.mote.pos.copy(d.g).setY(d.g.y + 0.05);
    em.mote.radius = R * 0.28;
    em.mote.vel.set(0, 1.2, 0);
    fx.pool.rate(em.mote, 420 * p.motes * k, dt);
    axisAt(d, d.g.y + 2, em.feather.pos);
    axisAt(d, d.g.y + 9, em.feather.end);
    em.feather.radius = R * 0.25;
    em.feather.vel.set(0, -0.3, 0);
    fx.pool.rate(em.feather, 45 * p.feathers * k, dt);
    axisAt(d, d.g.y + 0.5, em.fleck.pos);
    axisAt(d, d.g.y + 11, em.fleck.end);
    em.fleck.radius = R * 0.62;
    em.fleck.vel.set(0, -0.12, 0);
    fx.pool.rate(em.fleck, 1300 * p.dust * k, dt);
    em.dust.pos.copy(d.g).setY(d.g.y + 0.1);
    em.dust.radius = Math.max(R * 0.32, 0.4);
    em.dust.radial = 3;
    em.dust.vel.set(0, 0.8, 0);
    em.dust.sizeScale = 0.8;
    fx.pool.rate(em.dust, 34 * p.dust * k, dt);
  }

  // Judgment lands: the pillar slams open (the rest animates in update)
  function slam(fx: Fx, c: CastCtx, p: Look, d: Cast) {
    const em = d.em!;
    const g = d.g, R1 = d.r1, m = p.molten;
    flash = Math.max(flash, 0.5 * p.intensity);
    fx.shake += 0.6;
    if (!fx.reduced) {
      fx.kick.addPunch(2.6, 0.08);
      fx.hitstop(0.05);
    }
    splat(g.x, g.z, R1 * 2.4, 0.9 * p.glow, "radial", c.seed, 1.8 * m, 0.9 * m, 0);
    splat(g.x, g.z, R1 * 3.6, 0.3 * p.glow, "noise", c.seed + 7, 1.0 * m, 0.8 * m, 0);
    splat(g.x, g.z, R1 * 2.0, 0, "lichtenberg", c.seed + 3, 0, 0.2, 3.2 * m);
    splat(g.x, g.z, p.sigil * 1.05, 1.2 * p.glow, "ring", c.seed + 1);
    d.holy = fx.impacts.add("holy", _a.copy(g).setY(g.y - 1), 2.4, 0.5 * p.glow, 3.5, p.light);
    fx.shocks.spawn({ pos: _a.copy(g).setY(g.y + 0.02), radius0: R1 * 0.6, radius1: 15, duration: 0.75, thickness: 0.9, distortion: 0.05, color: p.color, intensity: 2.6 * p.intensity, ground: true });
    fx.shocks.spawn({ pos: _a.copy(g).setY(g.y + 1.4), radius0: R1, radius1: 9, duration: 0.4, thickness: 1.1, distortion: 0.1, color: p.color, intensity: 0, ground: false });
    d.blastR = R1;
    d.blastF = { type: "shell", pos: g.clone().setY(g.y + 0.3), radius: R1, width: 2.2, strength: 130 };
    d.blast = fx.pool.addForce(d.blastF);
    em.dust.pos.copy(g).setY(g.y + 0.12);
    em.dust.radius = R1 * 1.25;
    em.dust.vel.set(0, 0.5, 0);
    em.dust.radial = 13;
    em.dust.sizeScale = 1;
    fx.pool.burst(em.dust, 150 * p.dust);
    em.dust.radial = 6;
    em.dust.sizeScale = 1.3;
    fx.pool.burst(em.dust, 70 * p.dust);
    em.rock.pos.copy(g).setY(g.y + 0.1);
    em.rock.radius = R1 * 1.2;
    em.rock.vel.set(0, 5.5, 0);
    fx.pool.burst(em.rock, 44 * m);
    em.molten.pos.copy(g).setY(g.y + 0.06);
    em.molten.radius = R1 * 0.9;
    em.molten.vel.set(0, 3.2, 0);
    fx.pool.burst(em.molten, 420 * m);
    em.spark.pos.copy(g).setY(g.y + 0.1);
    em.spark.radius = R1 * 0.5;
    em.spark.vel.set(0, 3, 0);
    fx.pool.burst(em.spark, 300 * p.motes);
    em.mote.pos.copy(g).setY(g.y + 0.05);
    em.mote.radius = R1;
    em.mote.vel.set(0, 3.5, 0);
    em.mote.spread = 1.6;
    em.mote.radial = 1.2;
    fx.pool.burst(em.mote, 400 * p.motes);
    em.mote.spread = 0.6;
    em.mote.radial = 0;
    axisAt(d, g.y + 2, em.feather.pos);
    axisAt(d, g.y + 9, em.feather.end);
    em.feather.radius = R1 * 0.8;
    em.feather.vel.set(0, -0.2, 0);
    fx.pool.burst(em.feather, 16 * p.feathers);
    const L = lightOf(fx, d.light);
    if (L) {
      L.range = 44;
      axisAt(d, g.y + 11, L.pos);
      L.color.copy(p.light);
    }
    const F = lightOf(fx, d.fill);
    if (F) F.pos.copy(g).setY(g.y + 0.9);
    d.vortexF = { type: "vortex", pos: g.clone(), axis: new THREE.Vector3(0, 1, 0), radius: R1 * 0.7, circulation: 3.5, lift: 1.4, inflow: 0.4, height: 9 };
    d.vortex = fx.pool.addForce(d.vortexF);
  }

  function judgment(fx: Fx, c: CastCtx, p: Look, d: Cast, dt: number) {
    const em = d.em!;
    const base = 4.4 * p.intensity, st = p.storm;
    let Rk = 0, Rs = 0, Ik = 0, Is = 0, head = d.L + 5, thr = 0, thrW = 0.035, holeR: number, holeI: number, cov: number, fr = 200, dm: number;
    const L = lightOf(fx, d.light), F = lightOf(fx, d.fill), sg = d.sigil;
    if (c.phase === "charge") {
      const k = c.t / c.durations.charge;
      if (sg) {
        sg.reveal = sstep(0, 0.85, k);
        sg.intensity = (2 + 4 * k) * p.intensity;
      }
      if (L) L.intensity = 30 * k * k * p.intensity;
      em.ringMote.pos.copy(d.g).setY(d.g.y + 0.05);
      em.ringMote.radius = p.sigil * 0.92;
      em.ringMote.vel.set(0, 0.7, 0);
      fx.pool.rate(em.ringMote, 450 * k * p.motes, dt);
      em.dust.pos.copy(d.g).setY(d.g.y + 0.1);
      em.dust.radius = p.sigil * 2.2;
      em.dust.radial = -2.6;
      em.dust.vel.set(0, 0.3, 0);
      em.dust.sizeScale = 0.45;
      fx.pool.rate(em.dust, 40 * k * p.dust, dt);
      cov = st;
      fr = 10 + 170 * k * k;
      dm = st * sstep(0.05, 0.8, k);
      const x = Math.min(1, Math.max(0, (k - 0.4) / 0.6));
      holeR = 3.4 * x * x;
      holeI = 9 * x * x * x * p.intensity;
      if (k > 0.6) {
        const y = (k - 0.6) / 0.4;
        Rk = 0.12;
        Ik = base * 3.5;
        head = d.L * y * y + 0.6;
        thr = 26 * y * p.intensity;
        thrW = 0.02;
      }
    } else if (c.phase === "impact") {
      const t = c.t;
      Rk = Math.max(0.12, d.r1 * easeOutBack(Math.min(t / 0.12, 1)));
      Rs = d.r1 * 3.1 * (1 - Math.exp(-t * 14));
      Ik = base * (1 + 2.0 * Math.exp(-t / 0.07));
      Is = 0.42 * p.intensity * (1 + 1.3 * Math.exp(-t / 0.14));
      thr = 16 * p.intensity * (1 + 1.5 * Math.exp(-t / 0.07));
      cov = st;
      dm = st;
      holeR = 3.4 + 4 * (1 - Math.exp(-t * 6));
      holeI = 9 * p.intensity * (1 + 2 * Math.exp(-t / 0.1));
      if (L) L.intensity = 3000 * p.intensity * (1 + 1.2 * Math.exp(-t / 0.09));
      if (F) F.intensity = 70 * p.molten * (1 + Math.exp(-t / 0.2));
      if (sg) sg.intensity = 7 * p.intensity * Math.exp(-t / 0.15) + 1.5 * p.intensity;
      if (d.holy) d.holy.age = 0;
      beamParticles(fx, d, p, em, Rs, dt, 1);
    } else {
      const t = c.t, Lg = c.durations.linger, y = Math.min(1, Math.max(0, (t - 1.0) / 0.5)), q = (1 - y) * (1 - y);
      Rk = y < 1 ? d.r1 + (0.04 - d.r1) * y ** 1.5 : 0;
      Rs = d.r1 * 3.1 * (1 - 0.65 * y);
      Ik = base * q;
      Is = 0.42 * p.intensity * q;
      thr = 16 * p.intensity * q;
      holeR = Math.max(0, 7.4 * (1 - sstep(0.9, 2.1, t)));
      holeI = 9 * p.intensity * q;
      cov = st * (1 - sstep(1.5, Lg, t));
      dm = st * (1 - sstep(1.1, Lg - 0.8, t));
      if (L) L.intensity = 3000 * p.intensity * q + 14 * p.intensity * Math.max(0, 1 - t / 2);
      if (F) F.intensity = 70 * p.molten * Math.exp(-t / 1.1);
      if (sg) {
        sg.intensity = 1.5 * p.intensity * (1 - t / Lg);
        sg.reveal = 1 - sstep(0.3, 0.8, t / Lg);
      }
      if (d.vortex !== null && t > 1.6) {
        fx.pool.removeForce(d.vortex);
        d.vortex = null;
      }
      beamParticles(fx, d, p, em, Math.max(Rs, 0.3), dt, q);
    }
    if (d.blast !== null && d.blastF) {
      d.blastR += dt * 21;
      d.blastF.radius = d.blastR;
      d.blastF.strength = 130 * Math.max(0, 1 - d.blastR / 17);
      if (d.blastR > 17) {
        fx.pool.removeForce(d.blast);
        d.blast = null;
      }
    }
    cover = Math.max(cover, cov);
    front = Math.max(front, fr);
    dim = Math.max(dim, dm);
    if (d.hole >= 0) {
      axisAt(d, DECK_Y + 0.4 * DECK_H, _a);
      holes[d.hole].set(_a.x, _a.z, holeR, holeI);
      if (d.hole === 0 || !holeBusy[0]) (deckU.c.value as THREE.Vector2).set(_a.x, _a.z);
    }
    const ke = d.vol, sh = d.sheath;
    if (ke) {
      ke.v.visible = Rk > 0.01 && Ik > 0.01;
      if (ke.v.visible) {
        placeBeam(ke, d.src, d.g, Rk);
        ke.u.beam.value.set(Ik, p.rays, p.scatter, head);
        ke.u.beam2.value.w = 0.18;
        coreV(ke.u, p);
      }
    }
    if (sh) {
      sh.v.visible = Rs > 0.05 && Is > 0.005;
      if (sh.v.visible) {
        placeBeam(sh, d.src, d.g, Rs / HALO);
        sh.u.beam.value.set(Is, p.rays, p.scatter, head);
        sh.u.beam2.value.z = c.phase === "charge" ? 0 : Math.min(2, Math.max(0, p.dust));
        coreV(sh.u, p);
      }
    }
    d.thr.forEach((h, j) => {
      if (!h) return;
      h.intensity = thr * (0.6 + 0.4 * ((j * 2.3) % 1));
      if (thr <= 0.01) return;
      h.p0.set(d.src.x, d.src.y, d.src.z, thrW * (j === 0 ? 1.3 : 1));
      h.p1.set(d.g.x, d.g.y, d.g.z, ((c.seed % 83) * 0.137 + j * 0.31) % 1);
      h.p2.set(Math.max(Rk, 0.05) * (0.16 + 0.11 * j), (j & 1 ? -1 : 1) * (0.5 + 0.13 * j), 0, head);
      h.p3.set(1.2 + j * 0.4, d.L, 0, 0);
      h.color.copy(p.core);
    });
    if (c.phase !== "charge" && Rk > 0.2) {
      d.splatT -= dt;
      if (d.splatT <= 0) {
        d.splatT = 0.2;
        const m = p.molten;
        splat(d.g.x, d.g.z, Rk * 2.2, 0.3 * p.glow, "noise", c.seed + c.age * 10, 0.8 * m, 0.3 * m, 0);
      }
    }
  }

  function lance(fx: Fx, c: CastCtx, p: Look, d: Cast, dt: number) {
    const em = d.em!;
    const v = d.vol, L = lightOf(fx, d.light), base = 30 * p.intensity, sg = d.sigil;
    let R = 0, I = 0, core = 0, head = d.L + 1;
    if (c.phase === "charge") {
      const k = c.t / c.durations.charge;
      if (sg) {
        sg.reveal = k ** 0.7;
        sg.intensity = 5 * k * p.intensity;
      }
      em.gather.pos.copy(c.from);
      fx.pool.rate(em.gather, 900 * k * p.motes, dt);
      if (L) L.intensity = 14 * k * p.intensity;
    } else if (c.phase === "travel") {
      const t = c.t;
      head = Math.min(d.L + 1, t * 160);
      R = d.r1 * (1 + 0.05 * Math.sin(c.age * 47) * Math.sin(c.age * 13));
      I = base * (1 + 1.2 * Math.exp(-t / 0.08));
      core = 16 * p.intensity * (1 + Math.exp(-t / 0.08));
      if (sg) {
        sg.reveal = 1;
        sg.intensity = 7 * p.intensity;
      }
      if (L) L.intensity = 45 * p.intensity * (1 + Math.exp(-t / 0.1)) * (0.92 + 0.08 * Math.sin(c.age * 31));
      if (d.holy) d.holy.age = 0;
      if (head >= d.L) {
        em.stream.pos.copy(c.from);
        em.stream.end.copy(d.end);
        em.stream.vel.copy(d.dir).multiplyScalar(9);
        fx.pool.rate(em.stream, 1500 * p.motes, dt);
        em.spark.pos.copy(d.end);
        em.spark.radius = 0.15;
        em.spark.vel.copy(d.dir).multiplyScalar(-1.5);
        fx.pool.rate(em.spark, 350 * p.motes, dt);
        em.mote.pos.copy(d.end);
        em.mote.radius = 0.25;
        em.mote.vel.set(0, 1.4, 0);
        fx.pool.rate(em.mote, 250 * p.motes, dt);
        d.splatT -= dt;
        if (d.splatT <= 0) {
          d.splatT = 0.15;
          splat(d.end.x, d.end.z, d.end.y < 0.4 ? 1.1 : 0.8, 0.3 * p.glow, "radial", c.seed + c.age * 10);
        }
      }
    } else {
      const t = c.t, y = c.phase === "impact" ? Math.min(1, Math.max(0, t / c.durations.impact)) : 1;
      R = y < 1 ? d.r1 * (1 - y) ** 2 + 0.01 : 0;
      I = base * (1 - y) ** 2;
      core = 16 * p.intensity * (1 - y) ** 3;
      if (L) L.intensity *= Math.exp(-dt / 0.12);
      if (sg) {
        sg.intensity = 7 * p.intensity * (1 - y * 0.5);
        sg.reveal = c.phase === "linger" ? 1 - sstep(0, 0.7, t / c.durations.linger) : 1;
      }
    }
    if (v) {
      v.v.visible = R > 0.01 && I > 0.01;
      if (v.v.visible) {
        placeBeam(v, c.from, d.end, R);
        v.u.beam.value.set(I, p.rays * 0.6, p.scatter, head);
        v.u.beam2.value.z = Math.min(0.5, 0.35 / Math.max(d.L, 1e-3));
        v.u.beam2.value.w = 1.6;
        coreV(v.u, p);
      }
    }
    const h = d.core;
    if (h) {
      h.p0.set(c.from.x, c.from.y, c.from.z, 0.2 * p.lance);
      h.p1.set(d.end.x, d.end.y, d.end.z, 0);
      h.p2.set((cores.ribbons.indexOf(h) * 7.31) % 6.28, c.from.distanceTo(d.end), Math.min(0.5, 0.2 / Math.max(d.L, 1e-3)), head);
      h.color.copy(p.core);
      _b.subVectors(d.end, c.from).normalize();
      const al = Math.abs(_b.dot(_a.subVectors(c.from, fx.camera).normalize()));
      h.intensity = core * (1 - al ** 6);
    }
  }

  // the flash (decays by itself) and the storm's gloom: added to the camera's exposure each frame
  let flash = 0;

  return {
    newCast: () => new Cast(),

    phase(s: Table, fx: Fx, c: CastCtx, d: Cast, name: Phase): void {
      const p = look(s), J = c.form !== "Radiant Lance";
      if (name === "charge") {
        const T = c.durations;
        if (J) {
          T.charge = 1.3;
          T.impact = 0.55;
          T.linger = 3.4;
        } else {
          T.charge = 0.45;
          T.impact = 0.3;
          T.linger = 1.4;
        }
        Object.assign(d, new Cast());
        d.em = kit.clone();
        d.rot = (c.seed % 628) / 100;
        if (J) {
          const i = kernels.findIndex((k) => !k.busy);
          if (i >= 0) {
            d.vol = kernels[i];
            d.sheath = sheaths[i];
            d.vol.busy = d.sheath.busy = true;
            d.vol.u.src.value.w = (c.seed % 997) / 97;
            d.sheath.u.src.value.w = (c.seed % 389) / 41;
          }
          for (let j = 0; j < 4; j++) {
            const h = (d.thr[j] = threads.acquire());
            if (h) h.intensity = 0;
          }
          const hi = holeBusy.indexOf(false);
          if (hi >= 0) {
            holeBusy[hi] = true;
            holes[hi].set(0, 0, 0, 0);
            d.hole = hi;
          }
          d.fill = fx.lights.acquire();
          const F = lightOf(fx, d.fill);
          if (F) {
            F.color.setRGB(1, 0.42, 0.12);
            F.intensity = 0;
            F.range = 13;
            F.end = null;
          }
        } else {
          const b = beams.find((v) => !v.busy);
          if (b) {
            d.vol = b;
            b.busy = true;
            b.u.src.value.w = (c.seed % 997) / 97;
          }
          d.core = cores.acquire();
          if (d.core) d.core.intensity = 0;
        }
        d.light = fx.lights.acquire();
        const L = lightOf(fx, d.light);
        if (L) {
          L.color.copy(p.light);
          L.intensity = 0;
          L.shadows = true;
          L.end = null;
        }
        if (J) {
          d.g.set(c.to.x, 0, c.to.z);
          const side = c.seed & 1 ? 1 : -1, tan = Math.tan(THREE.MathUtils.degToRad(p.tilt)) * SKY;
          _a.set(-c.dir.z, 0, c.dir.x).normalize().multiplyScalar(side * tan * 0.35);
          d.src.set(d.g.x + _a.x + c.dir.x * tan, d.g.y + SKY, d.g.z + _a.z + c.dir.z * tan);
          d.dir.subVectors(d.g, d.src).normalize();
          d.end.copy(d.g);
          d.L = d.src.distanceTo(d.g);
          d.r1 = 0.5 * p.width;
          d.sigil = fx.sigils.acquire({ style: "holy", pos: d.g, normal: _up, radius: p.sigil, color: p.sig, seed: c.seed % 1000, rotation: d.rot, reveal: 0, intensity: 0 });
          if (L) {
            L.range = 11;
            L.pos.copy(d.g).setY(d.g.y + 2.8);
          }
        } else {
          d.src.copy(c.from);
          d.dir.subVectors(c.to, c.from).normalize();
          d.sigil = fx.sigils.acquire({ style: "holy", pos: _a.copy(c.from).addScaledVector(d.dir, 0.32), normal: d.dir, radius: 0.5, color: p.sig, seed: c.seed % 1000, rotation: d.rot, reveal: 0, intensity: 0 });
          if (L) {
            L.range = 6;
            L.pos.copy(c.from);
          }
        }
      } else if (name === "travel") {
        const dist = c.from.distanceTo(c.to);
        const hit = raycast(fx.targets, c.from, d.dir, dist + 0.6);
        if (hit > 0.3) d.end.copy(c.from).addScaledVector(d.dir, hit);
        else d.end.copy(c.to);
        d.L = c.from.distanceTo(d.end);
        d.r1 = 0.5 * p.lance;
        const L = lightOf(fx, d.light);
        if (L) {
          L.range = 9;
          L.pos.copy(c.from);
          L.end = d.end.clone();
        }
        d.holy = fx.impacts.add("holy", d.end, 1.1, 1.2 * p.glow, 1.2, p.light);
        flash = Math.max(flash, 0.12 * p.intensity);
        fx.shake += 0.15;
      } else if (name === "impact") {
        if (J) slam(fx, c, p, d);
        else if (d.em) {
          const em = d.em;
          em.spark.pos.copy(d.end);
          em.spark.vel.set(0, 1.5, 0);
          fx.pool.burst(em.spark, 260 * p.motes);
          em.mote.pos.copy(d.end);
          em.mote.radius = 0.3;
          em.mote.vel.set(0, 2.2, 0);
          fx.pool.burst(em.mote, 200 * p.motes);
          splat(d.end.x, d.end.z, 1.4, 0.8 * p.glow, "ring", c.seed + 3);
          fx.shake += 0.18;
        }
      } else if (name === "done") release(fx, d);
    },

    update(s: Table, fx: Fx, c: CastCtx, d: Cast, dt: number): void {
      const p = look(s);
      if (!d.em) return;
      d.rot += dt * (c.form === "Radiant Lance" ? 2.6 : 0.35);
      if (d.sigil) {
        d.sigil.rotation = d.rot;
        d.sigil.color.copy(p.sig);
      }
      if (c.form === "Radiant Lance") lance(fx, c, p, d, dt);
      else judgment(fx, c, p, d, dt);
    },

    tick(fx: Fx, dt: number): void {
      const camY = fx.camera.y, seen = cover * (1 - sstep(DECK_Y - 3, DECK_Y - 1, camY));
      deck.visible = seen > 0.002;
      if (deck.visible) {
        spin += dt * (0.14 + 0.45 * dim);
        (deckU.deck.value as THREE.Vector4).set(DECK_Y, DECK_H, seen, front);
        (deckU.deck2.value as THREE.Vector4).set(spin, 0.37 + spin * 0.012, 9, 0);
      }
      stormApply(dim, seen);
      cover = dim = front = 0;
      flash *= Math.exp(-dt * 7);
      if (flash > 1e-3) fx.kick.level += flash;
    },
  };
}
