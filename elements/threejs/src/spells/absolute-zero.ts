// Absolute Zero (after Ultra Elements' absolute-zero.js; the Z3D engine's version is
// spells/absolute_zero.rs). A bell of freezing fog drops onto the target; inside, the scene drains
// to a cold monochrome while frost crawls in and targets ice over; then it flips to a negative and
// bursts into panes, glints and a frost nova.

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import type { Expr } from "../fx";
import { Emitter } from "../pool";
import { premultipliedBlend, sceneColor, sceneViewZ } from "../scene";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import { sceneLight } from "../volumes";
import { hash33, ss } from "./ice";

const {
  abs, Break, cameraPosition, cameraViewMatrix, clamp, cross, dot, exp, float, floor, Fn, fract, fwidth, If, int, length, Loop, max, min, mix, normalize, positionWorld,
  pow, screenCoordinate, screenUV, sin, sqrt, step, uniform, vec3, vec4,
} = TSL as Expr;

const MAX_DOMES = 2;
const BOX = new THREE.Vector3(1.75, 1.2, 1.75);
const RINGS = [0.1, 0.36, 0.62, 0.88, 1.14, 1.4];
const smooth = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
const LUM = [0.2126, 0.7152, 0.0722];

interface DomeUniforms {
  dome: Expr;
  a: Expr;
  b: Expr;
  c: Expr;
  tint: Expr;
  glow: Expr;
  sunDir: Expr;
  sunColor: Expr;
  ambient: Expr;
}

function domeMaterial(fx: Fx, u: DomeUniforms): THREE.MeshBasicNodeMaterial {
  const shared = fx.shared;
  const m = new THREE.MeshBasicNodeMaterial();
  premultipliedBlend(m);
  m.side = THREE.BackSide;
  m.depthTest = false;
  m.fog = false;
  const lum = (c: Expr) => dot(c, vec3(LUM[0], LUM[1], LUM[2]));
  const fogD = (q: Expr, drift: Expr) => {
    const n = shared.noise3v(q.mul(0.55).add(drift));
    const wf = n.g.mul(0.625).add(n.b.mul(0.25)).add(n.a.mul(0.125));
    const h = max(q.y, 0), r = length(q);
    const edge = n.r.sub(0.5).mul(0.4).add(0.84);
    const bell = ss(edge.add(0.14), edge.sub(0.3), r).mul(mix(1, 0.07, ss(0, 0.9, h)));
    const skirt = exp(h.mul(-7)).mul(ss(u.a.y.mul(0.6).add(1), 0.8, length(q.xz).add(n.r.sub(0.5).mul(0.6)))).mul(u.a.y);
    const d = max(bell, skirt);
    return clamp(d.sub(float(1).sub(wf).mul(0.5).mul(float(1).sub(d.mul(0.6)))).mul(1.6), 0, 1);
  };
  m.colorNode = Fn(() => {
    const C = u.dome.xyz, R = u.dome.w;
    const ro = cameraPosition, rd = normalize(positionWorld.sub(ro));
    const box = vec3(BOX.x, BOX.y, BOX.z).mul(R);
    const o = ro.sub(C).div(box), dv = rd.div(box);
    const qa = dot(dv, dv), qb = dot(o, dv), h0 = qb.mul(qb).sub(qa.mul(dot(o, o).sub(1)));
    const hs = sqrt(max(h0, 0));
    const t0 = qb.negate().sub(hs).div(qa).toVar(), t1 = qb.negate().add(hs).div(qa).toVar();
    const ry = mix(float(1e-6), rd.y, step(1e-6, abs(rd.y)));
    const tp = C.y.sub(ro.y).div(ry);
    If(rd.y.greaterThan(0), () => {
      t0.assign(max(t0, tp));
    }).Else(() => {
      t1.assign(min(t1, tp));
    });
        const tScene = sceneViewZ(screenUV).div(max(cameraViewMatrix.mul(vec4(rd, 0)).z.negate(), 1e-3));
    const oq = ro.sub(C).div(R);
    const bq = dot(oq, rd), hq = bq.mul(bq).sub(dot(oq, oq)).add(1.44);
    const sq = sqrt(max(hq, 0));
    const sA = mix(float(1e9), bq.negate().sub(sq).mul(R), step(0, hq)), sB = mix(float(-1e9), bq.negate().add(sq).mul(R), step(0, hq));
    const ty = C.y.add(R.mul(0.5)).sub(ro.y).div(ry);
    const tIn = max(max(t0, 0), min(sA, min(tp, ty))), tOut = min(min(t1, tScene), max(sB, max(tp, ty)));
    const covered = h0.greaterThan(0).and(tOut.greaterThan(tIn));
    const N = int(u.c.w);
    const dt = tOut.sub(tIn).div(float(N));
    const t = tIn.add(dt.mul(hash33(vec3(screenCoordinate.xy, 17)).x)).toVar();
    const time = shared.time;
    const drift = vec3(u.b.w, time.mul(-0.07), time.mul(0.03)).add(vec3(0, time.mul(-0.25), 0).mul(u.a.z));
    const sigma = u.c.x.mul(u.a.w).mul(0.75);
    const T = float(1).toVar(), tau = float(0).toVar(), scat = float(0).toVar(), hS = float(0).toVar();
    Loop(16, ({ i }: Expr) => {
      If(i.greaterThanEqual(N).or(T.lessThan(0.02)), () => {
        Break();
      });
      const q = ro.add(rd.mul(t)).sub(C).div(R);
      const s = fogD(q, drift).mul(sigma).mul(dt);
      const A = T.mul(float(1).sub(exp(s.negate())));
      scat.addAssign(A);
      hS.addAssign(A.mul(clamp(q.y, 0, 1)));
      tau.addAssign(s);
      T.subAssign(A);
      t.addAssign(dt);
    });
    const wS = max(scat, 1e-4);
    const mu = dot(rd, u.sunDir);
    const hg = float(0.08 * (1 - 0.09)).div(pow(float(1.09).sub(mu.mul(0.6)), 1.5));
    const irr0 = u.ambient.mul(1.15).add(u.sunColor.mul(hg.add(0.18)));
    const irr = mix(irr0, vec3(lum(irr0)).mul(vec3(0.86, 0.95, 1.1)), 0.7).mul(hS.div(wS).mul(0.3).add(0.8));
    const fog = vec3(0.84, 0.91, 0.97).mul(irr).add(u.glow.mul(u.a.z.mul(u.a.z).mul(0.35).add(0.03))).mul(scat);
    // grade: cold monochrome, and a log-space negative for the burst
    const L = lum(sceneColor(screenUV));
    const Lm = max(lum(u.ambient.add(u.sunColor.mul(0.25))).mul(0.35), 1e-4);
    const lneg = min(Lm.mul(Lm).div(max(L, Lm.mul(0.15))), Lm.mul(6));
    const mono = u.tint.mul(mix(L, lneg, u.b.y)).mul(1.1);
    const dmin = length(cross(oq, rd));
    const gd = u.a.x.mul(float(1).sub(exp(tau.mul(-1.5).sub(u.a.w.mul(0.5).mul(ss(1.15, 0.3, dmin)))))).mul(max(u.b.x, u.b.y));
    // diamond dust: three shells of 4 cm cells, one facet in twelve catching the light
    const dust = vec3(0).toVar();
    const pixA = length(fwidth(rd));
    for (let k = 0; k < 3; k++) {
      const rr = R.mul(0.3 + 0.27 * k);
      const oc = ro.sub(C).sub(vec3(0, R.mul(0.15), 0));
      const bb = dot(oc, rd), hh = bb.mul(bb).sub(dot(oc, oc)).add(rr.mul(rr));
      const sh = sqrt(max(hh, 0));
      const tk0 = bb.negate().sub(sh), tk1 = bb.negate().add(sh);
      const in0 = tk0.greaterThanEqual(tIn).and(tk0.lessThanEqual(tOut));
      const tk = in0.select(tk0, tk1);
      const ok = hh.greaterThan(0).and(tk.greaterThanEqual(tIn)).and(tk.lessThanEqual(tOut));
      const gq = ro.add(rd.mul(tk)).sub(C).mul(25).add(7.31 * k).add(u.b.w);
      const gh = hash33(floor(gq));
      const nf = normalize(gh.mul(2).sub(1));
      const spec = pow(max(dot(nf, normalize(u.sunDir.sub(rd))), 0), 300);
      const tw = pow(sin(time.mul(gh.z.mul(6).add(4)).add(gh.y.mul(60))).mul(0.5).add(0.5), 8);
      const spot = ss(0.3, 0, length(fract(gq).sub(0.5).sub(gh.sub(0.5).mul(0.4))));
      const fade = ss(1.2, 0.4, tk.mul(25).mul(pixA));
      dust.addAssign(step(0.92, gh.x).mul(spot).mul(fade).mul(u.sunColor.mul(spec).mul(40).add(irr.mul(2).add(u.glow.mul(0.5)).mul(tw))).mul(ok.select(float(1), float(0))));
    }
    const dustK = u.c.y.mul(u.a.w).mul(ss(0, 0.15, u.a.x.add(u.a.w.mul(0.1))));
    const keep = T.mul(float(1).sub(gd));
    const add = shared.emit(fog.add(dust.mul(dustK).mul(mix(1, T, 0.5)))).add(T.mul(mono).mul(gd));
    return covered.select(vec4(add, float(1).sub(keep)), vec4(0));
  })();
  return m;
}

function look(s: Table) {
  const tint = colour(s, "tint", "#a9d8ff"), glow = colour(s, "glow", "#62d4ff");
  return {
    radius: number(s, "radius", 3.6),
    drop: number(s, "drop", 2.6),
    hold: number(s, "hold", 2.6),
    desaturate: number(s, "desaturate", 0.85),
    negative: number(s, "negative", 1),
    haze: number(s, "haze", 1),
    lens: number(s, "lens", 1),
    frost: number(s, "frost", 1),
    cracks: number(s, "cracks", 1),
    shards: number(s, "shards", 1),
    dust: number(s, "dust", 1),
    mist: number(s, "mist", 1),
    glints: number(s, "glints", 1),
    tint: new THREE.Vector3(tint.r, tint.g, tint.b),
    glow,
    glowV: new THREE.Vector3(glow.r, glow.g, glow.b).multiplyScalar(2.2),
    light: glow.clone().lerp(new THREE.Color(1, 1, 1), 0.4),
  };
}
type Look = ReturnType<typeof look>;

class Emitters {
  constructor(
    readonly mote: Emitter,
    readonly rimMist: Emitter,
    readonly blastMist: Emitter,
    readonly floorMist: Emitter,
    readonly dust: Emitter,
    readonly glint: Emitter,
    readonly pane: Emitter,
    readonly chip: Emitter,
  ) {}
  clone(): Emitters {
    return new Emitters(this.mote.clone(), this.rimMist.clone(), this.blastMist.clone(), this.floorMist.clone(), this.dust.clone(), this.glint.clone(), this.pane.clone(), this.chip.clone());
  }
}

interface Dome {
  mesh: THREE.Mesh;
  u: DomeUniforms;
}

export class Cast {
  e: Emitters | null = null;
  dome: Dome | null = null;
  light: number | null = null;
  force: number | null = null;
  readonly g = new THREE.Vector3();
  a = 0;
  y = 0;
  R = 1;
  seed = 0;
  next = 0;
  shattered = false;
  sh = 0;
  fill = false;
  forceT = -1;
  flash = 0;
}

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const pool = fx.pool;
  const kind = (name: string) => pool.kind(`absolute-zero.${name}`) ?? 0;
  const base = new Emitters(
    new Emitter(kind("mote"), "shell", 1.3, 0.1, -2.2),
    new Emitter(kind("chill"), "ring", 3, 0.3, 0),
    new Emitter(kind("chill"), "ring", 3, 0.4, 2.8),
    new Emitter(kind("chill"), "disk", 3, 0.15, 0),
    new Emitter(kind("dust"), "sphere", 2, 0.12, 0),
    new Emitter(kind("glint"), "ring", 3, 2.5, 0),
    new Emitter(kind("pane"), "ring", 3, 2.5, 0),
    new Emitter(kind("chip"), "ring", 3, 2, 0),
  );
  const geo = new THREE.SphereGeometry(1, 40, 20);
  const domes: Dome[] = [];
  for (let i = 0; i < MAX_DOMES; i++) {
    const u: DomeUniforms = {
      dome: uniform(new THREE.Vector4()),
      a: uniform(new THREE.Vector4()),
      b: uniform(new THREE.Vector4()),
      c: uniform(new THREE.Vector4(1, 1, 0, 12)),
      tint: uniform(new THREE.Vector3(1, 1, 1)),
      glow: uniform(new THREE.Vector3(1, 1, 1)),
      sunDir: uniform(new THREE.Vector3(0, 1, 0)),
      sunColor: uniform(new THREE.Vector3(1, 1, 1)),
      ambient: uniform(new THREE.Vector3(0.2, 0.2, 0.25)),
    };
    const mesh = new THREE.Mesh(geo, domeMaterial(fx, u));
    mesh.name = `Absolute Zero bell ${i}`;
    mesh.visible = false;
    mesh.frustumCulled = false;
    mesh.renderOrder = 850;
    fx.scene.add(mesh);
    domes.push({ mesh, u });
  }
  function setDome(d: Cast, l: Look, y: number, R: number, grade: number, rime: number, crack: number, shell: number, neg: number) {
    const dm = d.dome;
    if (!dm) return;
    dm.mesh.visible = true;
    dm.mesh.position.set(d.g.x, y, d.g.z);
    dm.mesh.scale.copy(BOX).multiplyScalar(R);
    dm.u.dome.value.set(d.g.x, y, d.g.z, R);
    dm.u.a.value.set(grade, rime, crack, shell);
    dm.u.b.value.set(l.desaturate, neg, l.lens, d.seed);
    dm.u.c.value.set(l.haze, l.glints, 0, 12);
    dm.u.tint.value.copy(l.tint);
    dm.u.glow.value.copy(l.glowV);
    sceneLight(fx.scene, dm.u.sunDir.value, dm.u.sunColor.value, dm.u.ambient.value);
  }
  const hide = (d: Cast) => {
    if (d.dome) d.dome.mesh.visible = false;
    d.dome = null;
  };
  const splat = (fx: Fx, x: number, z: number, radius: number, frost: number, pattern: string, seed: number, width = 0) => fx.ground.splat({ x, z, radius, frost, pattern, seed: seed % 100, width });
  const shock = (fx: Fx, l: Look, x: number, y: number, z: number, radius0: number, radius1: number, duration: number, thickness: number, distortion: number, intensity: number, ground: boolean) =>
    fx.shocks.spawn({ pos: new THREE.Vector3(x, y, z), radius0, radius1, duration, thickness, distortion, color: l.glow, intensity, ground });

  function slam(fx: Fx, c: CastCtx, l: Look, d: Cast, e: Emitters) {
    const g = d.g, R = d.R;
    d.a = 0;
    d.next = 0;
    setDome(d, l, 0, R, 0.25, 0, 0, 1, 0);
    splat(fx, g.x, g.z, R, 1.35 * l.frost, "ring", c.seed + 5, 0.3);
    splat(fx, g.x, g.z, 1, (0.25 + 0.4 * (R - 0.6)) * l.frost, "radial", c.seed + 9);
    fx.impacts.add("frost", new THREE.Vector3(g.x, 0.8, g.z), R * 1.15, 1, 8, l.glow);
    e.blastMist.pos.set(g.x, 0.25, g.z); e.blastMist.radius = R; e.blastMist.radial = 2.8; e.blastMist.sizeScale = 1.1; e.blastMist.vel.set(0, 0.2, 0); pool.burst(e.blastMist, 60 * l.mist);
    e.glint.pos.set(g.x, 0.1, g.z); e.glint.radius = R; e.glint.radial = 1.5; e.glint.vel.set(0, 2.2, 0); pool.burst(e.glint, 320 * l.glints);
    e.chip.pos.set(g.x, 0.08, g.z); e.chip.radius = R; e.chip.radial = 1.2; e.chip.vel.set(0, 2.5, 0); e.chip.sizeScale = 1; pool.burst(e.chip, 50 * l.shards);
    shock(fx, l, g.x, 0.03, g.z, R, R + 3.2, 0.55, 0.5, 0.05, 0.9, true);
    const L = fx.lights.get(d.light);
    if (L) { L.intensity = 70; L.range = 15; }
    if (d.force !== null) d.forceT = 0;
    d.flash = Math.max(d.flash, 0.08);
    fx.shake += 0.35;
    if (!fx.reduced) fx.kick.addPunch(1.2, 0.07);
  }

  function shatter(fx: Fx, c: CastCtx, l: Look, d: Cast, e: Emitters) {
    const g = d.g, R = d.R;
    d.shattered = true;
    d.sh = 0;
    RINGS.forEach((ph, i) => {
      const cr = Math.cos(ph), sr = Math.sin(ph), k = 0.3 + 0.7 * cr;
      e.pane.pos.set(g.x, R * sr, g.z); e.pane.radius = R * cr; e.pane.radial = 6.5 * cr + 1; e.pane.vel.set(0, 6 * sr + 1.5, 0);
      pool.burst(e.pane, 70 * k * l.shards);
      if (i & 1) return;
      e.chip.pos.copy(e.pane.pos); e.chip.radius = e.pane.radius; e.chip.radial = 8 * cr + 1; e.chip.vel.set(0, 7 * sr + 2, 0); e.chip.sizeScale = 1;
      pool.burst(e.chip, 80 * k * l.shards);
      e.glint.pos.copy(e.pane.pos); e.glint.radius = e.pane.radius; e.glint.radial = 9 * cr + 2; e.glint.vel.set(0, 8 * sr + 2, 0);
      pool.burst(e.glint, 420 * k * l.glints);
    });
    e.blastMist.pos.set(g.x, 0.3, g.z); e.blastMist.radius = 0.8 * R; e.blastMist.radial = 5; e.blastMist.sizeScale = 1.3; e.blastMist.vel.set(0, 0.6, 0); pool.burst(e.blastMist, 70 * l.mist);
    splat(fx, g.x, g.z, R + 0.4, 1.25 * l.frost, "ring", c.seed + 17, 0.35);
    shock(fx, l, g.x, 0.45 * R, g.z, 0.9 * R, 2.3 * R, 0.5, 0.7, 0.07, 1.4, false);
    shock(fx, l, g.x, 0.03, g.z, 0.8 * R, 2.6 * R, 0.7, 0.6, 0.05, 0.8, true);
    fx.impacts.add("frost", new THREE.Vector3(g.x, 0.8, g.z), R * 1.6, 1, 7, l.glow);
    const L = fx.lights.get(d.light);
    if (L) { L.intensity = 90; L.range = 18; L.pos.set(g.x, 0.5 * R, g.z); }
    if (d.force !== null) d.forceT = 0;
    d.flash = Math.max(d.flash, 0.15);
    fx.shake += 0.55;
    if (!fx.reduced) { fx.kick.addPunch(2.5, 0.08); fx.hitstop(0.06); }
    fx.targets.forEach((t) => {
      const dist = Math.hypot(t.pos.x - g.x, t.pos.z - g.z);
      if (dist < 2 * R) fx.mark(t.object, (s) => (s.freeze = Math.max(s.freeze, dist < R ? 1 : 0.6)));
    });
  }

  return {
    newCast: () => new Cast(),

    phase(s, fx, c, d, p: Phase) {
      const l = look(s);
      if (p === "charge") {
        d.e = base.clone();
        d.g.set(c.to.x, 0, c.to.z);
        d.R = l.radius; d.a = 0; d.y = l.drop; d.next = 0; d.shattered = false; d.sh = 0; d.fill = false; d.forceT = -1; d.flash = 0;
        d.seed = (c.seed % 97) * 0.37;
        c.durations.linger = l.hold + 3.4;
        d.dome = domes.find((dm) => !dm.mesh.visible) ?? null;
        setDome(d, l, d.y, d.R * 0.75, 0, 0, 0, 0, 0);
        d.light = fx.lights.acquire();
        const L = fx.lights.get(d.light);
        if (L) { L.range = 9; L.intensity = 0; L.color.copy(l.light); L.shadows = true; }
        d.force = pool.addForce({ type: "push", pos: new THREE.Vector3(d.g.x, -0.3, d.g.z), dir: new THREE.Vector3(0, 1, 0), speed: 0, radius: d.R, length: d.R + 0.6, grip: 0 });
      } else if (p === "release") {
        fx.shake += 0.08;
      } else if (p === "impact") {
        if (d.e) slam(fx, c, l, d, d.e);
      } else if (p === "done") {
        hide(d);
        fx.lights.release(d.light);
        d.light = null;
        if (d.force !== null) pool.removeForce(d.force);
        d.force = null;
      }
    },

    update(s, fx, c, d, dt) {
      const l = look(s), e = d.e;
      if (!e) return;
      const g = d.g, R = d.R, L = fx.lights.get(d.light);
      d.flash *= Math.exp(-dt * 7);
      fx.kick.level += d.flash;
      if (c.phase === "charge") {
        const t = c.t, T = c.durations.charge;
        if (t < 0.75) { e.mote.pos.copy(c.from); e.mote.vel.set(0, 0, 0); pool.rate(e.mote, 1100 * l.dust * (1 - t / 0.75), dt); }
        const form = smooth(0.05, 0.6, t), u = Math.min(1, Math.max(0, (t - 0.7) / (T - 0.7)));
        const sw = 1 - Math.pow(1 - form, 3);
        d.y = l.drop * (1 - Math.pow(u, 2.5));
        setDome(d, l, d.y, R * (0.25 + 0.75 * sw), 0.25 * form, 0, 0, form, 0);
        e.rimMist.pos.set(g.x, d.y + 0.1, g.z); e.rimMist.radius = R * 0.95 * sw; e.rimMist.vel.set(0, -1.5 - 4 * u, 0); e.rimMist.sizeScale = 0.8;
        pool.rate(e.rimMist, 120 * l.mist * form, dt);
        e.dust.pos.set(g.x, d.y + 0.45 * R, g.z); e.dust.radius = 0.6 * R * sw; e.dust.vel.set(0, -3 * u, 0); pool.rate(e.dust, 220 * l.dust * form, dt);
        if (t > 0.2 && t < 0.75 && t >= d.next) { d.next = t + 0.12; splat(fx, g.x, g.z, R, 0.55 * smooth(0.2, 0.7, t) * l.frost, "ring", c.seed + 3, 0.1 * R); }
        if (L) { L.pos.set(g.x, d.y + 0.3 * R, g.z); L.range = 12; L.intensity = 22 * form; }
        return;
      }
      d.a += dt;
      const a = d.a, hold = l.hold;
      if (!d.shattered) {
        const grade = smooth(0, 0.8 * hold, a) * 0.75 + 0.25, rime = smooth(0.1, hold, a);
        const crack = l.cracks > 0 ? Math.pow(smooth(hold - 0.75, hold, a), 1.5) : 0;
        const neg = l.negative * smooth(hold - 0.12, hold, a);
        setDome(d, l, 0, R, grade, rime, crack, 1, neg);
        if (!d.fill && a > 0.5 * hold) { d.fill = true; splat(fx, g.x, g.z, R * 0.95, 0.7 * l.frost, "noise", c.seed + 11); }
        e.dust.pos.set(g.x, 0.45 * R, g.z); e.dust.radius = 0.55 * R; e.dust.vel.set(0, 0, 0); pool.rate(e.dust, 320 * l.dust, dt);
        e.floorMist.pos.set(g.x, 0.1, g.z); e.floorMist.radius = 0.85 * R; e.floorMist.vel.set(0, 0.05, 0); pool.rate(e.floorMist, 60 * l.mist, dt);
        if (d.force !== null && d.forceT < 0)
          pool.setForce(d.force, { type: "push", pos: new THREE.Vector3(g.x, -0.3, g.z), dir: new THREE.Vector3(0, 1, 0), speed: 0, radius: R, length: R + 0.6, grip: 2.5 * smooth(0.2, 0.8, a) });
        for (const t of fx.targets) if (Math.hypot(t.pos.x - g.x, t.pos.z - g.z) < R) fx.mark(t.object, (st) => (st.freeze = Math.max(st.freeze, Math.min(1, 0.2 + a / hold))));
        if (crack > 0.02 && c.t >= d.next) { d.next = c.t + 0.22; fx.shake += 0.06 + 0.12 * crack; }
        if (L) { L.pos.set(g.x, 0.6 * R, g.z); L.intensity = Math.max(L.intensity * Math.exp(-dt / 0.2), 26 + 30 * crack); L.range = 15; }
        if (a >= hold) shatter(fx, c, l, d, e);
      } else {
        d.sh += dt;
        const back = 1 - smooth(0.02, 0.3, d.sh);
        setDome(d, l, 0, R * (1 + 0.7 * smooth(0, 0.5, d.sh)), back, 1, 1 - smooth(0, 0.15, d.sh), 1 - smooth(0.05, 0.7, d.sh), l.negative * Math.max(0, 1 - d.sh / 0.15));
        if (d.sh > 0.7) hide(d);
        if (L) L.intensity *= Math.exp(-dt / 0.3);
        if (d.sh < 2.5) { e.floorMist.pos.set(g.x, 0.1, g.z); e.floorMist.radius = R; e.floorMist.vel.set(0, 0.05, 0); pool.rate(e.floorMist, 30 * l.mist * (1 - d.sh / 2.5), dt); }
      }
      if (d.force !== null && d.forceT >= 0) {
        d.forceT += dt;
        const k = d.forceT / 0.45;
        if (k >= 1) {
          d.forceT = -1;
          if (d.shattered) { pool.removeForce(d.force); d.force = null; }
        } else {
          const radius = R * (d.shattered ? 0.9 + 1.6 * Math.pow(k, 0.4) : 1 + 0.8 * k);
          pool.setForce(d.force, { type: "shell", pos: new THREE.Vector3(g.x, 0.6, g.z), radius, width: 1.4, strength: (d.shattered ? 55 : 30) * (1 - k) });
        }
      }
    },
  };
}
