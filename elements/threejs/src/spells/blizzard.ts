// Blizzard (after Ultra Elements' blizzard.js; the Z3D engine's version is spells/blizzard.rs):
// snow driven sideways in streaks at every depth, a whiteout and drift streams on the floor, gusts,
// frost creeping out from the storm's heart, targets icing over, a flash-freeze as it dies.

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import type { Expr } from "../fx";
import { Emitter } from "../pool";
import { premultipliedBlend, sceneViewZ } from "../scene";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import { sceneLight } from "../volumes";
import { ss } from "./ice";

const {
  abs, cameraPosition, cameraProjectionMatrix, cameraViewMatrix, dot, exp, float, floor, Fn, fract, If, instanceIndex, length, max, min, mix, normalize, positionGeometry,
  positionWorld, screenSize, screenUV, select, sin, sqrt, uniform, varying, vec2, vec3, vec4,
} = TSL as Expr;

const NB = 2;
const TOP = 7.5;
const TAU = Math.PI * 2;
const MAX_FLAKES = 20000;
const smooth = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

interface StormU {
  bz0: Expr;
  bz1: Expr;
  bz2: Expr;
  bz3: Expr;
  sunDir: Expr;
  sunColor: Expr;
  ambient: Expr;
}

// (no assignments: it's used outside Fn, in the vertex node)
const hash31 = (p: Expr): Expr => {
  const p0 = fract(vec3(p).mul(vec3(0.1031, 0.103, 0.0973)));
  const p3 = p0.add(dot(p0, p0.yzx.add(33.33)));
  return fract(p3.xxy.add(p3.yzz).mul(p3.zyx));
};
const hgPhase = (mu: Expr, g: number) => float((1 - g * g) / (4 * Math.PI)).div(float(1 + g * g).sub(mu.mul(2 * g)).pow(1.5));
const lum = (c: Expr) => dot(c, vec3(0.2126, 0.7152, 0.0722));

function stormShape(u: StormU) {
  const frame = (p: Expr) => {
    const q = p.xz.sub(u.bz0.xy);
    return vec2(dot(q, u.bz1.xy), q.x.mul(u.bz1.y).sub(q.y.mul(u.bz1.x)));
  };
  const shape = (f: Expr, r: Expr) => {
    const x = select(f.x.greaterThan(0), f.x.div(u.bz3.z), f.x);
    return float(1).sub(ss(0.4, 1, length(vec2(x, f.y)).div(r)));
  };
  return { frame, shape };
}

function snowMaterial(fx: Fx, u: StormU, sf: Expr[], color: Expr, count: Expr): THREE.MeshBasicNodeMaterial {
  const m = new THREE.MeshBasicNodeMaterial();
  premultipliedBlend(m);
  m.side = THREE.DoubleSide;
  m.fog = false;
  const { frame, shape } = stormShape(u);
  const [sf0, sf1, sf2, sf3, sf4, sf5] = sf;
  const id = float(instanceIndex);
  const h = hash31(id.mul(0.7131).add(0.5)), g = hash31(id.mul(1.731).add(19.19));
  const k = float(1).sub(sf3.w).add(sf3.w.mul(2).mul(g.x));
  const fl = sf3.z.mul(vec3(sin(sf0.w.mul(2.3).add(g.x.mul(TAU))), sin(sf0.w.mul(3.7).add(g.y.mul(TAU))).mul(0.6), sin(sf0.w.mul(1.9).add(g.z.mul(TAU)))));
  const p0 = h.mul(sf1.xyz).add(sf2.xyz.mul(sf1.w.mul(k))).add(fl);
  const lo = sf0.xyz.sub(sf1.xyz.mul(0.5));
  const mm = p0.sub(lo);
  const p = lo.add(mm.sub(sf1.xyz.mul(floor(mm.div(sf1.xyz)))));
  const q = abs(p.sub(sf0.xyz)).div(sf1.xyz.mul(0.5));
  const gateS = sqrt(max(shape(frame(p), u.bz0.z.mul(2.6)), 0));
  const gate = float(1).sub(ss(0.7, 1, max(q.x, max(q.y, q.z)))).mul(u.bz1.w.mul(gateS).mul(exp(p.y.negate().div(u.bz2.z.mul(1.6))).mul(0.65).add(0.35)).mul(float(1).sub(ss(u.bz3.y.mul(0.6), u.bz3.y, p.y))));
  const tail = p.sub(sf2.xyz.mul(sf2.w.mul(k)));
  const hv = cameraViewMatrix.mul(vec4(p, 1)).xyz, tv = cameraViewMatrix.mul(vec4(tail, 1)).xyz;
  const viewZ = hv.z.negate();
  const pxW = viewZ.mul(2).div(cameraProjectionMatrix.mul(vec4(0, 1, 0, 0)).y.mul(screenSize.y));
  const r = sf3.x.mul(0.5).mul(g.y.mul(0.9).add(0.55));
  const w = max(r.add(sf4.z.mul(max(float(1.6).sub(viewZ), 0))), pxW.mul(0.7));
  const aa = r.div(w);
  const axis = tv.xy.sub(hv.xy);
  const len = length(axis);
  const dir = select(len.greaterThan(1e-5), axis.div(max(len, 1e-5)), vec2(1, 0));
  const perp = vec2(dir.y.negate(), dir.x);
  const corner = positionGeometry;
  const along = select(corner.x.lessThan(0), w.negate(), len.add(w));
  const off = dir.mul(along).add(perp.mul(corner.y).mul(w));
  const hidden = id.greaterThanEqual(count).or(gate.lessThan(0.004)).or(p.y.lessThan(0.01)).or(viewZ.lessThan(sf4.w.mul(0.3))).or(tv.z.negate().lessThan(0.05));
  m.vertexNode = select(hidden, vec4(2, 2, 2, 1), cameraProjectionMatrix.mul(vec4(hv.add(vec3(off, 0)), 1)));
  const vUv = varying(vec2(select(corner.x.lessThan(0), float(-1), float(1)), corner.y));
  const vSoft = varying(len.div(len.add(w.mul(2))));
  const vA = varying(select(hidden, float(0), sf3.y.mul(gate).mul(aa).mul(sqrt(w.mul(2).div(len.add(w.mul(2))))).mul(ss(sf4.w.mul(0.3), sf4.w, viewZ))));
  const v = normalize(cameraPosition.sub(p));
  const sunVis = float(1).sub(u.bz1.w.mul(0.45).mul(shape(frame(p), u.bz0.z.mul(1.6))));
  const L = u.sunColor.mul(hgPhase(dot(u.sunDir, v.negate()), 0.6).mul(4 * Math.PI).mul(sf4.x).mul(sunVis)).add(u.ambient.mul(sf4.y));
  const vCol = varying(color.mul(mix(L, vec3(lum(L)), sf5.x)));
  m.colorNode = Fn(() => {
    const x = vUv.x.mul(0.5).add(0.5), e = float(1).sub(vSoft).mul(0.5);
    const dx = select(x.lessThan(e), e.sub(x).div(max(e, 1e-3)), select(x.greaterThan(float(1).sub(e)), x.sub(float(1).sub(e)).div(max(e, 1e-3)), float(0)));
    const a = vA.mul(exp(dx.mul(dx).add(vUv.y.mul(vUv.y)).mul(-3))).mul(mix(1, 0.45, x)).clamp(0, 1);
    return vec4(fx.shared.emit(vCol).mul(a), a);
  })();
  return m;
}

function airMaterial(fx: Fx, u: StormU, cyl: Expr, albedo: Expr): THREE.MeshBasicNodeMaterial {
  const m = new THREE.MeshBasicNodeMaterial();
  premultipliedBlend(m);
  m.side = THREE.BackSide;
  m.depthTest = false;
  m.fog = false;
  const shared = fx.shared;
  const { frame, shape } = stormShape(u);
  const air = (p: Expr) => {
    const f = frame(p);
    const s = shape(f, u.bz0.z.mul(1.7));
    const y = max(p.y, 0);
    const n = shared.noise3(vec3(f.x.sub(u.bz1.z).mul(0.035), y.mul(0.22).sub(u.bz0.w.mul(0.02)), f.y.mul(0.16)).add(u.bz3.w));
    const gust = mix(1, n.mul(n).mul(3.6).add(0.1), u.bz2.w);
    return max(s, 0).mul(u.bz2.x).mul(u.bz1.w).mul(gust).mul(exp(y.negate().div(u.bz2.z))).mul(float(1).sub(ss(u.bz3.y.mul(0.5), u.bz3.y, y)));
  };
  const drift = (xz: Expr) => {
    const f = frame(vec3(xz.x, 0, xz.y));
    const s = shape(f, u.bz0.z.mul(2));
    const b = f.y.add(sin(f.x.mul(0.3).add(u.bz0.w.mul(0.9)).add(u.bz3.w.mul(5))).mul(0.6));
    const n = shared.noise3(vec3(f.x.sub(u.bz1.z.mul(1.6)).mul(0.07), u.bz0.w.mul(0.05), b.mul(0.28)).add(u.bz3.w.mul(1.7)));
    return max(s, 0).mul(ss(0.3, 0.75, n));
  };
  m.colorNode = Fn(() => {
    const o = cameraPosition, rd = normalize(positionWorld.sub(o));
        const tS = min(sceneViewZ(screenUV).div(max(cameraViewMatrix.mul(vec4(rd, 0)).z.negate(), 1e-3)), select(rd.y.lessThan(-1e-4), o.y.negate().div(min(rd.y, -1e-4)), float(1e9))).toVar();
    const oc = o.xz.sub(cyl.xy);
    const A = dot(rd.xz, rd.xz), B = dot(oc, rd.xz), C = dot(oc, oc).sub(cyl.z.mul(cyl.z));
    const disc = B.mul(B).sub(A.mul(C));
    const sq = sqrt(max(disc, 0));
    const t0 = max(B.negate().sub(sq).div(max(A, 1e-6)), 0).toVar(), t1 = min(tS, B.negate().add(sq).div(max(A, 1e-6))).toVar();
    If(rd.y.greaterThan(1e-4), () => {
      t1.assign(min(t1, cyl.w.sub(o.y).div(rd.y)));
    }).ElseIf(rd.y.lessThan(-1e-4), () => {
      t0.assign(max(t0, cyl.w.sub(o.y).div(rd.y)));
    });
    const sunC = mix(u.sunColor, vec3(lum(u.sunColor)), 0.85);
    const sunL = sunC.mul(hgPhase(dot(u.sunDir, rd), 0.4).mul(4 * Math.PI * 0.22));
    const sky = vec3(lum(u.ambient)).mul(vec3(0.88, 0.95, 1.1)).mul(1.3);
    const col = vec3(0).toVar();
    const T = float(1).toVar();
    const dt = t1.sub(t0).div(8);
    const sP = air(o.add(rd.mul(t0))).toVar();
    for (let i = 1; i <= 8; i++) {
      const t = t0.add(dt.mul(i));
      const sNow = air(o.add(rd.mul(t)));
      const sg = sNow.add(sP).mul(0.5);
      sP.assign(sNow);
      const a = T.mul(float(1).sub(exp(sg.negate().mul(dt))));
      col.addAssign(a.mul(sunL.mul(exp(sg.mul(-7))).add(sky.mul(exp(sg.mul(-4)).mul(0.45).add(0.55)))));
      T.mulAssign(exp(sg.negate().mul(dt)));
    }
    If(tS.lessThanEqual(t1.add(0.05)).and(rd.y.lessThan(-0.01)).and(o.y.add(rd.y.mul(tS)).lessThan(0.1)), () => {
      const L = min(float(0.25).div(rd.y.negate()), 2.5);
      const dd = drift(o.add(rd.mul(tS)).xz).mul(0.6).add(drift(o.add(rd.mul(tS.sub(L))).xz).mul(0.4));
      const a = T.mul(float(1).sub(exp(u.bz2.y.mul(u.bz1.w).mul(dd).mul(L).negate())));
      col.addAssign(a.mul(sunL.mul(0.5).add(sky.mul(1.35))));
      T.mulAssign(float(1).sub(a.div(max(T, 1e-4))));
    });
    const alpha = float(1).sub(T);
    const ok = disc.greaterThan(0).and(t1.greaterThan(t0)).and(alpha.greaterThan(0.003));
    return select(ok, vec4(shared.emit(albedo.mul(col)), alpha), vec4(0));
  })();
  return m;
}

function look(s: Table) {
  return {
    radius: number(s, "radius", 4),
    duration: number(s, "duration", 6),
    strength: number(s, "strength", 1),
    wind: number(s, "wind", 10),
    angle: number(s, "angle", 25),
    snow: number(s, "snow", 1),
    visibility: number(s, "visibility", 1),
    spindrift: number(s, "spindrift", 1),
    streaks: number(s, "streaks", 1),
    hail: number(s, "hail", 1),
    refraction: number(s, "refraction", 1),
    frost: number(s, "frost", 1),
    freeze: number(s, "freeze", 1),
    air: colour(s, "air", "#dcecff"),
    glow: colour(s, "glow", "#86d2ff"),
  };
}
type Look = ReturnType<typeof look>;

class Emitters {
  constructor(
    readonly gather: Emitter,
    readonly mote: Emitter,
    readonly snow: Emitter,
    readonly drift: Emitter,
    readonly hail: Emitter,
    readonly glint: Emitter,
  ) {}
  clone(): Emitters {
    return new Emitters(this.gather.clone(), this.mote.clone(), this.snow.clone(), this.drift.clone(), this.hail.clone(), this.glint.clone());
  }
}

interface Slot {
  busy: boolean;
  u: StormU;
  air: THREE.Mesh;
  cyl: Expr;
  albedo: Expr;
  snow: THREE.Mesh;
  geo: THREE.InstancedBufferGeometry;
  sf: Expr[];
  sfColor: Expr;
  count: Expr;
}

export class Cast {
  e: Emitters | null = null;
  slot: Slot | null = null;
  push: number | null = null;
  vortex: number | null = null;
  light: number | null = null;
  readonly g = new THREE.Vector3();
  readonly W = new THREE.Vector3(1, 0, 0);
  age = 0;
  env = 0;
  adv = 0;
  clock = 0;
  gust = 1;
  seedF = 0;
  nextSplat = 0;
  nextLee = 0;
  frozeAll = false;
}

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const pool = fx.pool;
  const kind = (name: string) => pool.kind(`blizzard.${name}`) ?? 0;
  const base = new Emitters(
    new Emitter(kind("streak"), "shell", 1.7, 0.4, -3.5),
    new Emitter(kind("mote"), "shell", 1.3, 0.1, -2.2),
    new Emitter(kind("flake"), "disk", 3, 0.9, 0),
    new Emitter(kind("drift"), "line", 0.3, 0.5, 0),
    new Emitter(kind("chip"), "disk", 3, 1.2, 0),
    new Emitter(kind("glint"), "disk", 3, 1.5, 0),
  );
  const cylGeo = new THREE.CylinderGeometry(1, 1, 1, 40, 1, false).translate(0, 0.5, 0);
  const plane = new THREE.PlaneGeometry(2, 2);
  const slots: Slot[] = [];
  for (let i = 0; i < NB; i++) {
    const u: StormU = {
      bz0: uniform(new THREE.Vector4()),
      bz1: uniform(new THREE.Vector4(1, 0, 0, 0)),
      bz2: uniform(new THREE.Vector4(0.1, 1, 2, 1)),
      bz3: uniform(new THREE.Vector4(10, 7, 2, 0)),
      sunDir: uniform(new THREE.Vector3(0, 1, 0)),
      sunColor: uniform(new THREE.Vector3(1, 1, 1)),
      ambient: uniform(new THREE.Vector3(0.2, 0.2, 0.25)),
    };
    const cyl = uniform(new THREE.Vector4(0, 0, 1, TOP)), albedo = uniform(new THREE.Vector3(1, 1, 1));
    const air = new THREE.Mesh(cylGeo, airMaterial(fx, u, cyl, albedo));
    air.frustumCulled = false;
    air.visible = false;
    air.renderOrder = 860;
    air.name = `Blizzard air ${i}`;
    fx.scene.add(air);
    const geo = new THREE.InstancedBufferGeometry();
    geo.index = plane.index;
    geo.setAttribute("position", plane.getAttribute("position"));
    geo.instanceCount = 0;
    const sf = [0, 1, 2, 3, 4, 5].map(() => uniform(new THREE.Vector4()));
    const sfColor = uniform(new THREE.Vector3(1, 1, 1)), count = uniform(0);
    const snow = new THREE.Mesh(geo, snowMaterial(fx, u, sf, sfColor, count));
    snow.frustumCulled = false;
    snow.visible = false;
    snow.renderOrder = 870;
    snow.name = `Blizzard snow ${i}`;
    fx.scene.add(snow);
    slots.push({ busy: false, u, air, cyl, albedo, snow, geo, sf, sfColor, count });
  }

  const splat = (fx: Fx, x: number, z: number, radius: number, frost: number, pattern: string, seed: number, width = 0, x2 = x, z2 = z) =>
    fx.ground.splat({ x, z, x2, z2, radius, frost, pattern, seed: seed % 100, width });

  function releaseAll(d: Cast) {
    if (d.slot) {
      d.slot.busy = false;
      d.slot.air.visible = false;
      d.slot.snow.visible = false;
      d.slot.geo.instanceCount = 0;
      d.slot = null;
    }
    if (d.push !== null) pool.removeForce(d.push);
    if (d.vortex !== null) pool.removeForce(d.vortex);
    d.push = d.vortex = null;
    fx.lights.release(d.light);
    d.light = null;
  }

  function frame(fx: Fx, d: Cast, l: Look, dt: number, e: number) {
    d.gust = 0.78 + 0.22 * Math.sin(d.clock * 1.13 + d.seedF * 9) * Math.sin(d.clock * 0.41 + 1) + 0.18 * Math.max(0, Math.sin(d.clock * 2.7 + d.seedF * 4)) ** 6;
    const v = l.wind * l.strength * d.gust * (0.25 + 0.75 * e);
    d.adv += v * dt;
    d.clock += dt;
    const s = d.slot;
    if (!s) return;
    const g = d.g, W = d.W, R = l.radius, u = s.u, rh = 3.3 * R + 1;
    u.bz0.value.set(g.x, g.z, R, d.clock);
    u.bz1.value.set(W.x, W.z, d.adv, e);
    u.bz2.value.set(0.09 * l.visibility * (0.7 + 0.5 * d.gust), 1.4 * l.spindrift, 4.5, 1);
    u.bz3.value.set(0, TOP, 2.2, d.seedF * 13);
    sceneLight(fx.scene, u.sunDir.value, u.sunColor.value, u.ambient.value);
    s.air.position.set(g.x + W.x * 1.2 * R, 0, g.z + W.z * 1.2 * R);
    s.air.scale.set(rh, TOP, rh);
    s.cyl.value.set(s.air.position.x, s.air.position.z, rh, TOP);
    s.albedo.value.set(l.air.r, l.air.g, l.air.b);
    s.air.visible = e > 0.01;
    const cam = fx.camera;
    const cx = g.x + W.x * 1.1 * R - cam.x, cz = g.z + W.z * 1.1 * R - cam.z, cd = Math.hypot(cx, cz), ck = cd > 5 ? 5 / cd : 1;
    s.sf[0].value.set(cam.x + cx * ck, 0.5 * TOP, cam.z + cz * ck, d.clock);
    s.sf[1].value.set(20, TOP, 20, d.adv);
    s.sf[2].value.set(W.x, -0.16, W.z, v * (1 / 40) * l.streaks + 0.01);
    s.sf[3].value.set(0.02, 1, 0.12, 0.3);
    s.sf[4].value.set(0.4, 2.6, 0.03 * l.refraction, 0.3);
    s.sf[5].value.set(0.85, 0, 0, 0);
    const c = l.air.clone().lerp(new THREE.Color(1, 1, 1), 0.75);
    s.sfColor.value.set(c.r, c.g, c.b);
    const n = e > 0.01 ? Math.min(MAX_FLAKES, Math.round(16000 * l.snow)) : 0;
    s.geo.instanceCount = n;
    s.count.value = n;
    s.snow.visible = n > 0;
  }

  function gusts(d: Cast, l: Look, e: number) {
    const g = d.g, W = d.W, R = l.radius, sp = l.strength;
    if (d.push !== null) pool.setForce(d.push, { type: "push", pos: new THREE.Vector3(g.x - W.x * 2.2 * R, 0.8, g.z - W.z * 2.2 * R), dir: W.clone(), speed: l.wind * sp * d.gust, radius: 2.4 * R, length: 6 * R, grip: 1.6 * e });
    if (d.vortex !== null) pool.setForce(d.vortex, { type: "vortex", pos: g.clone(), axis: new THREE.Vector3(0, 1, 0), radius: 0.45 * R, circulation: 10 * R * sp * e, lift: 0.4 * e, inflow: 0.6 * e, height: 5 });
  }

  function driftLine(em: Emitter, d: Cast, R: number, back: number) {
    const cx = d.g.x - d.W.x * R * back, cz = d.g.z - d.W.z * R * back;
    em.pos.set(cx + d.W.z * R, 0.12, cz - d.W.x * R);
    em.end.set(cx - d.W.z * R, 0.12, cz + d.W.x * R);
  }

  function storm(fx: Fx, c: CastCtx, d: Cast, l: Look, e: Emitters, dt: number) {
    const g = d.g, W = d.W, R = l.radius, env = d.env;
    const k = Math.min(1, d.age / Math.max(l.duration, 0.1));
    gusts(d, l, env);
    e.snow.pos.set(g.x - W.x * 0.5 * R, 0.6 + 3.2 * fx.rand(), g.z - W.z * 0.5 * R); e.snow.radius = 0.9 * R;
    e.snow.vel.set(W.x * 5, -0.8, W.z * 5); pool.rate(e.snow, 700 * l.snow * env, dt);
    driftLine(e.drift, d, R, 0.9);
    e.drift.vel.set(W.x * l.wind * 0.8, 0.25, W.z * l.wind * 0.8); e.drift.sizeScale = 0.7 + 0.4 * fx.rand();
    pool.rate(e.drift, 45 * l.spindrift * env * d.gust, dt);
    e.hail.pos.set(g.x, 4.2, g.z); e.hail.radius = 0.9 * R; e.hail.vel.set(W.x * 3, -7, W.z * 3); e.hail.sizeScale = 0.6;
    pool.rate(e.hail, 8 * l.hail * env, dt);
    e.glint.pos.set(g.x, 3.0, g.z); e.glint.radius = 0.9 * R; e.glint.vel.set(W.x * 4, -2, W.z * 4);
    pool.rate(e.glint, 24 * l.hail * env, dt);
    if (l.frost > 0 && d.age >= d.nextSplat && env > 0.2) {
      d.nextSplat = d.age + 0.3;
      splat(fx, g.x, g.z, 1, (0.3 + 0.4 * Math.max(0, R * (0.25 + 0.75 * k) - 0.6)) * l.frost, "radial", c.seed + 3);
      const a = fx.rand() * TAU, r = R * Math.sqrt(fx.rand()) * (0.3 + 0.7 * k);
      const x = g.x + Math.cos(a) * r, z = g.z + Math.sin(a) * r, len = 1.2 + 2.5 * fx.rand();
      splat(fx, x, z, 0.9, 1.1 * l.frost * env, "line", c.seed + 7 + ((d.nextSplat * 10) | 0), 0.12 + 0.12 * fx.rand(), x + W.x * len, z + W.z * len);
    }
    fx.targets.forEach((t, i) => {
      const dist = Math.hypot(t.pos.x - g.x, t.pos.z - g.z);
      if (dist > 1.6 * R) return;
      const near = 1 - 0.45 * Math.min(1, dist / R);
      if (l.freeze > 0) fx.mark(t.object, (st) => (st.freeze = Math.max(st.freeze, Math.min(1, k * l.freeze * near * 1.2))));
      if (l.frost > 0 && d.age >= d.nextLee && env > 0.3) splat(fx, t.pos.x + W.x * 0.4, t.pos.z + W.z * 0.4, 0.5, 1.2 * l.frost, "line", c.seed + 31 + i, 0.18, t.pos.x + W.x * 2.4, t.pos.z + W.z * 2.4);
    });
    if (d.age >= d.nextLee) d.nextLee = d.age + 0.9;
    const L = fx.lights.get(d.light);
    if (L) { L.pos.set(g.x, 1.4, g.z); L.range = 1.8 * R + 2; L.intensity = 2.5 * env; }
  }

  function flashFreeze(fx: Fx, c: CastCtx, d: Cast, l: Look, e: Emitters) {
    const g = d.g, R = l.radius;
    d.frozeAll = true;
    if (l.frost > 0) {
      splat(fx, g.x, g.z, R * 0.95, 1.2 * l.frost, "noise", c.seed + 19);
      splat(fx, g.x + d.W.x * R * 0.5, g.z + d.W.z * R * 0.5, R * 1.1, l.frost, "noise", c.seed + 23);
    }
    fx.impacts.add("frost", new THREE.Vector3(g.x, 0.8, g.z), R * 1.3, 1, 7, l.glow);
    e.glint.pos.set(g.x, 0.15, g.z); e.glint.radius = R; e.glint.vel.set(0, 1.6, 0); pool.burst(e.glint, 220 * l.hail);
    if (l.freeze > 0) for (const t of fx.targets) if (Math.hypot(t.pos.x - g.x, t.pos.z - g.z) < 1.2 * R) fx.mark(t.object, (st) => (st.freeze = 1));
    fx.shake += 0.15;
  }

  return {
    newCast: () => new Cast(),

    phase(s, fx, c, d, p: Phase) {
      const l = look(s);
      if (p === "charge") {
        releaseAll(d);
        d.e = base.clone();
        c.durations.linger = l.duration + 1.6;
        d.g.set(c.to.x, 0, c.to.z);
        let dx = c.to.x - c.from.x, dz = c.to.z - c.from.z;
        const len = Math.hypot(dx, dz) || 1, an = (l.angle * Math.PI) / 180;
        dx /= len;
        dz /= len;
        d.W.set(-dz * Math.cos(an) - dx * Math.sin(an), 0, dx * Math.cos(an) - dz * Math.sin(an)).normalize();
        d.age = 0; d.env = 0; d.adv = 0; d.clock = 0; d.gust = 1; d.nextSplat = 0; d.nextLee = 0.6; d.frozeAll = false;
        d.seedF = (c.seed % 997) / 997;
        d.slot = slots.find((sl) => !sl.busy) ?? null;
        if (d.slot) d.slot.busy = true;
        d.push = pool.addForce({ type: "push", pos: d.g.clone(), dir: d.W.clone(), speed: 0, radius: 1, length: 1, grip: 0 });
        d.vortex = pool.addForce({ type: "vortex", pos: d.g.clone(), axis: new THREE.Vector3(0, 1, 0), radius: 1, circulation: 0, lift: 0, inflow: 0, height: 5 });
        d.light = fx.lights.acquire();
        const L = fx.lights.get(d.light);
        if (L) { L.range = 9; L.intensity = 0; L.color.copy(l.glow).lerp(new THREE.Color(1, 1, 1), 0.55); L.shadows = false; }
      } else if (p === "release") {
        fx.shake += 0.08;
      } else if (p === "impact") {
        d.age = 0;
        const e = d.e;
        if (!e) return;
        const g = d.g, R = l.radius, W = d.W;
        e.snow.pos.set(g.x - W.x * R, 1.2, g.z - W.z * R); e.snow.radius = R; e.snow.vel.set(W.x * 9, 0.5, W.z * 9); pool.burst(e.snow, 500 * l.snow);
        driftLine(e.drift, d, R, 1);
        e.drift.vel.set(W.x * 10, 0.6, W.z * 10); e.drift.sizeScale = 1.1; pool.burst(e.drift, 60 * l.spindrift);
        if (l.frost > 0) splat(fx, g.x, g.z, 0.55 * R, 0.9 * l.frost, "noise", c.seed + 5);
        fx.impacts.add("frost", new THREE.Vector3(g.x, 0.8, g.z), R * 1.1, 0.5, l.duration + 3, l.glow);
        fx.shake += 0.25;
        if (!fx.reduced) fx.kick.addPunch(0.6, 0.12);
      } else if (p === "done") releaseAll(d);
    },

    update(s, fx, c, d, dt) {
      const l = look(s), e = d.e;
      if (!e) return;
      d.age += dt;
      const R = l.radius;
      if (c.phase === "charge") {
        const k = Math.min(1, c.t / c.durations.charge);
        e.gather.pos.copy(c.from); pool.rate(e.gather, 260 * l.streaks * (0.3 + 0.7 * k), dt);
        if (k < 0.8) { e.mote.pos.copy(c.from); e.mote.vel.set(0, 0, 0); pool.rate(e.mote, 600 * (1 - k / 0.8), dt); }
        const env = 0.3 * k * k;
        d.env = env;
        gusts(d, l, env);
        driftLine(e.drift, d, R, 1.1);
        e.drift.vel.set(d.W.x * 4, 0.3, d.W.z * 4); e.drift.sizeScale = 0.8; pool.rate(e.drift, 30 * l.spindrift * k, dt);
        const L = fx.lights.get(d.light);
        if (L) { L.pos.set(d.g.x, 1.6, d.g.z); L.intensity = 1.5 * k; }
        frame(fx, d, l, dt, env);
        return;
      }
      const Ld = c.durations.linger;
      d.env = c.phase === "linger" ? 1 - smooth(Ld - 1.6, Ld - 0.1, c.t) : 0.3 + 0.7 * smooth(0, 0.35, c.t);
      if (c.phase === "linger" && !d.frozeAll && c.t >= Ld - 1.4) flashFreeze(fx, c, d, l, e);
      storm(fx, c, d, l, e, dt);
      frame(fx, d, l, dt, d.env);
    },
  };
}
