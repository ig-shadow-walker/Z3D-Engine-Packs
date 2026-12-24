// Ice (after Ultra Elements' ice.js; the Z3D engine's version is spells/ice.rs). Glacial Spike: a
// faceted crystal grows at the focus behind a glowing front, flies as a refracting shard and
// lands as a frost nova (spikes, frost crawling out, a shock, frozen targets). Ice Wall: a frost
// line races along the floor and a curved row of big ice spikes erupts across the cast.

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import type { Expr } from "../fx";
import { Emitter } from "../pool";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import type { Trail } from "../trails";
import { sceneLight } from "../volumes";

const {
  abs, attribute, cameraPosition, cameraProjectionMatrix, cameraViewMatrix, clamp, cross, dFdx, dFdy, dot, exp, float, floor, Fn, fract, fwidth, length,
  max, min, mix, modelWorldMatrix, normalize, positionGeometry, pow, reflect, refract, sin, sqrt, step, uniform, varying, vec2, vec3, vec4, viewportSharedTexture,
} = TSL as Expr;

const MAX_SHARDS = 3;
const ZAXIS = new THREE.Vector3(0, 0, 1);
const smooth = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

function lcg(seed: number): () => number {
  let s = seed >>> 0 || 1;
  return () => (s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 4294967296;
}

/** The glacial spike: a hexagonal crystal along +z (back at z = -1, tip at the origin) and 7 small
 * crystals off its back half; per vertex the crystal's growth axis and edge distances. */
export function shardGeometry(seed: number): THREE.BufferGeometry {
  const rand = lcg(seed);
  const pos: number[] = [], ga: number[] = [], gb: number[] = [], edge: number[] = [];
  const e1 = new THREE.Vector3(), e2 = new THREE.Vector3(), ab = new THREE.Vector3();
  type Crystal = { base: THREE.Vector3; axis: THREE.Vector3; len: number; start: number };
  function tri(A: THREE.Vector3, B: THREE.Vector3, C: THREE.Vector3, cr: Crystal, f0: boolean, f1: boolean, f2: boolean) {
    pos.push(A.x, A.y, A.z, B.x, B.y, B.z, C.x, C.y, C.z);
    const area2 = e1.subVectors(B, A).cross(e2.subVectors(C, A)).length();
    const h = [area2 / Math.max(ab.subVectors(B, C).length(), 1e-6), area2 / Math.max(ab.subVectors(A, C).length(), 1e-6), area2 / Math.max(ab.subVectors(A, B).length(), 1e-6)];
    const off = [f0 ? 0 : 8, f1 ? 0 : 8, f2 ? 0 : 8];
    for (let v = 0; v < 3; v++) {
      edge.push((v === 0 ? h[0] : 0) + off[0], (v === 1 ? h[1] : 0) + off[1], (v === 2 ? h[2] : 0) + off[2]);
      ga.push(cr.base.x, cr.base.y, cr.base.z, cr.len);
      gb.push(cr.axis.x, cr.axis.y, cr.axis.z, cr.start);
    }
  }
  function crystal(base: THREE.Vector3, axis: THREE.Vector3, rings: number[][], tip: number, start: number, back: boolean) {
    const s = new THREE.Vector3(rand() - 0.5, rand() - 0.5, rand() - 0.5).cross(axis).normalize();
    const u = new THREE.Vector3().crossVectors(axis, s);
    const tw = rand() * Math.PI * 2;
    const R = rings.map(([hh, r]) =>
      Array.from({ length: 6 }, (_, k) => {
        const t = tw + (k * Math.PI) / 3 + (rand() - 0.5) * 0.1, rr = r * (0.92 + rand() * 0.16);
        return base.clone().addScaledVector(axis, hh).addScaledVector(s, Math.cos(t) * rr).addScaledVector(u, Math.sin(t) * rr);
      }),
    );
    const cr = { base, axis, len: tip, start };
    const last = R.length - 1;
    for (let i = 0; i < last; i++) {
      const a = R[i], b = R[i + 1], ringA = i === 0, ringB = i + 1 === last;
      for (let k = 0; k < 6; k++) {
        const j = (k + 1) % 6;
        tri(a[k], a[j], b[j], cr, true, false, ringA);
        tri(a[k], b[j], b[k], cr, ringB, true, false);
      }
    }
    const apex = base.clone().addScaledVector(axis, tip);
    for (let k = 0; k < 6; k++) tri(R[last][k], R[last][(k + 1) % 6], apex, cr, true, true, true);
    if (back) for (let k = 0; k < 6; k++) tri(base, R[0][(k + 1) % 6], R[0][k], cr, true, true, true);
  }
  const Z = new THREE.Vector3(0, 0, 1);
  crystal(new THREE.Vector3(0, 0, -1), Z, [[0.1, 0.06], [0.28, 0.095], [0.48, 0.1], [0.66, 0.085], [0.8, 0.06]], 1, 0, true);
  for (let i = 0; i < 7; i++) {
    const phi = (i / 7) * Math.PI * 2 + rand() * 0.6, radial = new THREE.Vector3(Math.cos(phi), Math.sin(phi), 0);
    const fwd = i % 3 === 2;
    const axis = radial.clone().multiplyScalar(fwd ? 0.4 : 0.8).add(new THREE.Vector3(0, 0, fwd ? 0.9 : -0.35 - rand() * 0.4)).normalize();
    const base = radial.clone().multiplyScalar(0.04).setZ(-0.92 + rand() * 0.38);
    const w = 0.022 + rand() * 0.024, L = (fwd ? 0.22 : 0.1) + rand() * 0.12;
    const tip = L + w * (1.3 + rand() * 0.9);
    crystal(base, axis, [[0, w * 1.1], [L, w]], tip, 0.3 + rand() * 0.4, false);
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("aGrowA", new THREE.Float32BufferAttribute(ga, 4));
  g.setAttribute("aGrowB", new THREE.Float32BufferAttribute(gb, 4));
  g.setAttribute("aEdge", new THREE.Float32BufferAttribute(edge, 3));
  g.computeBoundingSphere();
  return g;
}

/** Hash without Sine (Dave Hoskins, MIT). */
export const hash33 = (q: Expr): Expr => {
  const p0 = fract(q.mul(vec3(0.1031, 0.103, 0.0973)));
  const p3 = p0.add(dot(p0, p0.yxz.add(33.33)));
  return fract(p3.xxy.add(p3.yxx).mul(p3.zyx));
};

/** Smoothstep that allows reversed edges. */
export const ss = (e0: Expr, e1: Expr, x: Expr): Expr => {
  const t = clamp(x.sub(e0).div(float(e1).sub(e0)), 0, 1);
  return t.mul(t).mul(float(3).sub(t.mul(2)));
};

interface ShardUniforms {
  shard: Expr;
  look: Expr;
  look2: Expr;
  absorb: Expr;
  inscat: Expr;
  glow: Expr;
  rot0: Expr;
  rot1: Expr;
  rot2: Expr;
  sunDir: Expr;
  sunColor: Expr;
  ambient: Expr;
}

function shardMaterial(fx: Fx, u: ShardUniforms): THREE.MeshBasicNodeMaterial {
  const shared = fx.shared;
  const m = new THREE.MeshBasicNodeMaterial();
  m.transparent = true;
  m.depthWrite = true;
  m.side = THREE.FrontSide;
  m.toneMapped = true;
  m.fog = false;
  const growA = attribute("aGrowA", "vec4"), growB = attribute("aGrowB", "vec4"), edgeA = attribute("aEdge", "vec3");
  const p0 = positionGeometry;
  const g = clamp(u.shard.x.sub(growB.w).div(max(float(1).sub(growB.w), 1e-3)), 0, 1);
  const h = dot(p0.sub(growA.xyz), growB.xyz), hmax = g.mul(growA.w);
  const p1 = p0.sub(growB.xyz.mul(max(h.sub(hmax), 0)));
  const rad = p1.sub(growA.xyz).sub(growB.xyz.mul(min(h, hmax)));
  const p2 = p1.sub(rad.mul(float(1).sub(mix(0.3, 1, sqrt(g)))));
  m.positionNode = p2;
  const vLocal = varying(p2), vRest = varying(p0), vEdge = varying(edgeA), vFront = varying(hmax.sub(min(h, hmax)));
  const vWorld = varying(modelWorldMatrix.mul(vec4(p2, 1)).xyz);
  m.colorNode = Fn(() => {
    const N = normalize(cross(dFdx(vWorld), dFdy(vWorld))).toVar();
    const V = normalize(cameraPosition.sub(vWorld));
    N.assign(N.mul(dot(N, V).sign()));
    const NoV = max(dot(N, V), 1e-3);
    const ior = u.look.x, S = u.look2.y, gg = clamp(u.shard.x, 0.05, 1), seed = u.shard.z;
    // through the body: the analytic thickness of the main crystal's ellipsoid
    const R = refract(V.negate(), N, float(1).div(ior));
    const ld = vec3(dot(u.rot0, R), dot(u.rot1, R), dot(u.rot2, R));
    const sg = mix(0.3, 1, sqrt(gg));
    const ax = vec3(sg.mul(0.1), sg.mul(0.1), gg.mul(0.5));
    const oo = vLocal.sub(vec3(0, 0, gg.mul(0.5).sub(1))).div(ax), dd = ld.div(ax);
    const qa = dot(dd, dd), qb = dot(oo, dd), qc = dot(oo, oo).sub(1);
    const tL = max(max(qb.negate().add(sqrt(max(qb.mul(qb).sub(qa.mul(qc)), 0))).div(qa), 0), 0.03);
    const thick = tL.mul(S);
    const clip = cameraProjectionMatrix.mul(cameraViewMatrix).mul(vec4(vWorld.add(R.mul(thick.mul(u.look2.x))), 1));
    const ndc = clip.xy.div(clip.w);
    const bg = viewportSharedTexture(clamp(vec2(ndc.x.mul(0.5).add(0.5), float(0.5).sub(ndc.y.mul(0.5))), 0.002, 0.998)).rgb;
    const Tr = exp(u.absorb.negate().mul(thick));
    // light: the sun (sharp GGX on the flat facet) and the sky
    const NoL = max(dot(N, u.sunDir), 0);
    const H = normalize(u.sunDir.add(V));
    const a = 0.0009, nh = max(dot(N, H), 0);
    const dg = nh.mul(nh).mul(a * a - 1).add(1);
    const sunSpec = float(a * a).div(dg.mul(dg).mul(Math.PI)).mul(float(0.5).div(mix(NoV.mul(NoL).mul(2), NoL.add(NoV), a))).mul(NoL).mul(Math.PI);
    const irr = u.ambient.add(u.sunColor.mul(NoL));
    const irrOmni = u.ambient.add(u.sunColor.mul(0.5));
    // fake interior: veils, bubbles and cracks from 3 taps along the refracted ray
    const scat = float(0).toVar();
    for (let i = 1; i <= 3; i++) {
      const f = i * 0.25;
      const q = vRest.add(ld.mul(tL).mul(f)).mul(S).add(seed);
      const n = shared.noise3v(q.mul(1.1));
      const b = shared.noise3v(q.mul(4.5).add(0.37)).a;
      const veil = ss(0.62, 0.9, n.r).mul(0.25);
      const bubble = ss(0.9, 0.97, b).mul(2.2);
      const crack = ss(0.025, 0, abs(n.g.sub(0.55))).mul(ss(0.35, 0.6, n.r)).mul(1.6);
      scat.addAssign(veil.add(bubble).add(crack).mul(exp(u.absorb.y.negate().mul(thick).mul(f))));
    }
    scat.mulAssign(u.look.z.div(3));
    // frost: rime on the crystal edges, a rough rim at grazing angles, a frosted tail
    const fp = vRest.mul(S);
    const fe = shared.noise3v(fp.mul(2.6).add(seed.mul(1.7)));
    const ed = min(min(vEdge.x, vEdge.y), vEdge.z).mul(S);
    const ew = fe.r.mul(fe.r).mul(1.75).add(0.25).mul(0.014);
    const frost = ss(ew, ew.mul(0.1), ed.sub(fe.g.sub(0.5).mul(0.008))).toVar();
    frost.assign(max(frost, pow(float(1).sub(NoV), 2.5).mul(ss(0.35, 0.75, fe.b.add(0.15))).mul(u.look2.z)));
    frost.assign(max(frost, ss(-0.6, -0.95, vRest.z.add(fe.a.sub(0.5).mul(0.25))).mul(0.9)));
    frost.assign(clamp(frost.mul(u.look.y), 0, 1));
    // compose: the transmitted scene, cyan in-scatter, interior, Fresnel sky and highlights, frost
    const m1 = float(1).sub(NoV), m2 = m1.mul(m1);
    const F = float(0.018).add(m2.mul(m2).mul(m1).mul(0.982));
    const up = reflect(V.negate(), N).y;
    const refl = u.ambient.mul(mix(0.35, 1.6, clamp(up.mul(0.5).add(0.5), 0, 1)));
    const body = bg.mul(Tr).add(u.inscat.mul(irrOmni).mul(0.5).mul(float(1).sub(dot(Tr, vec3(0.3333))))).add(vec3(0.8, 0.92, 1).mul(irrOmni).mul(scat).mul(0.25));
    const col = body.mul(float(1).sub(F)).add(refl.mul(F).add(u.sunColor.mul(F).mul(sunSpec)).mul(float(1).sub(frost.mul(0.8)))).toVar();
    col.assign(mix(col, vec3(0.85, 0.93, 1).mul(irr), frost.mul(0.85)));
    // glints: micro-facets twinkling with the view; faded when sub-pixel
    const gq = fp.mul(42);
    const gh = hash33(floor(gq).add(floor(V.mul(5)).mul(17)).add(seed));
    const tw = pow(sin(shared.time.mul(7).add(gh.y.mul(60))).mul(0.5).add(0.5), 6);
    const spot = ss(0.35, 0, length(fract(gq).sub(0.5).sub(gh.sub(0.5).mul(0.4))));
    const glint = step(0.9, gh.x).mul(spot).mul(tw).mul(ss(1.2, 0.4, length(fwidth(gq)))).mul(frost.add(0.35));
    col.addAssign(irr.mul(6).mul(glint).mul(u.look.w));
    // growth front: the forming cap glows; a faint cold core in flight
    const band = exp(vFront.mul(-45)).mul(u.shard.y);
    col.addAssign(shared.emit(u.glow.mul(band.mul(5).add(u.shard.w.mul(scat.mul(0.35).add(pow(float(1).sub(NoV), 3).mul(0.6)).add(0.04))))));
    return vec4(col, 1);
  })();
  return m;
}

/** The settings, read from the file (with the cast's preset). */
function look(s: Table) {
  const tint = colour(s, "tint", "#a8dcff"), glow = colour(s, "glow", "#5fd0ff");
  const k = 6 * number(s, "clarity", 1);
  return {
    size: number(s, "size", 1),
    frost: number(s, "frost", 1),
    glints: number(s, "glints", 1),
    mist: number(s, "mist", 1),
    motes: number(s, "motes", 1),
    shards: number(s, "shards", 1),
    nova: number(s, "nova", 1),
    spikes: number(s, "spikes", 8),
    wallSpikes: number(s, "wall_spikes", 11),
    wallHeight: number(s, "wall_height", 3),
    wallWidth: number(s, "wall_width", 7.5),
    wallCurve: number(s, "wall_curve", 1),
    absorb: new THREE.Vector3(-Math.log(Math.max(tint.r, 0.01)), -Math.log(Math.max(tint.g, 0.01)), -Math.log(Math.max(tint.b, 0.01))).multiplyScalar(k),
    inscat: new THREE.Vector3(tint.r * tint.r, tint.g * tint.g, tint.b * tint.b).multiplyScalar(0.6),
    glow3: new THREE.Vector3(glow.r, glow.g, glow.b).multiplyScalar(3),
    look: new THREE.Vector4(number(s, "ior", 1.31), number(s, "frost", 1), number(s, "interior", 1), number(s, "glints", 1)),
    glow,
    light: glow.clone().lerp(new THREE.Color(1, 1, 1), 0.35),
  };
}
type Look = ReturnType<typeof look>;

class Emitters {
  constructor(
    readonly mist: Emitter,
    readonly trailMist: Emitter,
    readonly novaMist: Emitter,
    readonly lineMist: Emitter,
    readonly mote: Emitter,
    readonly glint: Emitter,
    readonly lineGlint: Emitter,
    readonly shard: Emitter,
    readonly chip: Emitter,
    readonly groundMist: Emitter,
  ) {}
  clone(): Emitters {
    return new Emitters(this.mist.clone(), this.trailMist.clone(), this.novaMist.clone(), this.lineMist.clone(), this.mote.clone(), this.glint.clone(), this.lineGlint.clone(), this.shard.clone(), this.chip.clone(), this.groundMist.clone());
  }
}

interface Shard {
  mesh: THREE.Mesh;
  u: ShardUniforms;
}

/** What one cast keeps between frames. */
export class Cast {
  e: Emitters | null = null;
  shard: Shard | null = null;
  light: number | null = null;
  trail: Trail | null = null;
  spin = 0;
  boom = 0;
  ring = false;
  front = 1;
  flash = 0;
  nextMist = 0;
  readonly ground = new THREE.Vector3();
  readonly last = new THREE.Vector3();
  readonly wallC = new THREE.Vector3();
  readonly wallA = new THREE.Vector3();
  readonly wallB = new THREE.Vector3();
  readonly dirH = new THREE.Vector3();
}

const _a = new THREE.Vector3(), _b = new THREE.Vector3(), _d = new THREE.Vector3(), _perp = new THREE.Vector3();
const _q = new THREE.Quaternion(), _q2 = new THREE.Quaternion(), _m = new THREE.Matrix4();

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const pool = fx.pool;
  const kind = (name: string) => pool.kind(`ice.${name}`) ?? 0;
  const base = new Emitters(
    new Emitter(kind("mist"), "sphere", 0.25, 0.25, 0),
    new Emitter(kind("mist"), "sphere", 0.1, 0.35, 0),
    new Emitter(kind("mist"), "ring", 0.7, 0.35, 2.4),
    new Emitter(kind("mist"), "line", 0.35, 0.6, 0),
    new Emitter(kind("mote"), "shell", 1.3, 0.1, -2.2),
    new Emitter(kind("glint"), "sphere", 0.25, 4.5, 3),
    new Emitter(kind("glint"), "line", 0.3, 2.5, 0),
    new Emitter(kind("shard"), "sphere", 0.25, 2, 4),
    new Emitter(kind("chip"), "sphere", 0.05, 1.4, 0),
    new Emitter(kind("groundmist"), "sphere", 0.2, 0.15, 0),
  );
  const geo = shardGeometry(4242);
  const shards: Shard[] = [];
  for (let i = 0; i < MAX_SHARDS; i++) {
    const u: ShardUniforms = {
      shard: uniform(new THREE.Vector4()),
      look: uniform(new THREE.Vector4(1.31, 1, 1, 1)),
      look2: uniform(new THREE.Vector4(3, 1, 1, 0)),
      absorb: uniform(new THREE.Vector3()),
      inscat: uniform(new THREE.Vector3()),
      glow: uniform(new THREE.Vector3()),
      rot0: uniform(new THREE.Vector3(1, 0, 0)),
      rot1: uniform(new THREE.Vector3(0, 1, 0)),
      rot2: uniform(new THREE.Vector3(0, 0, 1)),
      sunDir: uniform(new THREE.Vector3(0, 1, 0)),
      sunColor: uniform(new THREE.Vector3(1, 1, 1)),
      ambient: uniform(new THREE.Vector3(0.2, 0.2, 0.25)),
    };
    const mesh = new THREE.Mesh(geo, shardMaterial(fx, u));
    mesh.name = `Ice shard ${i}`;
    mesh.visible = false;
    mesh.frustumCulled = false;
    mesh.renderOrder = 800;
    fx.scene.add(mesh);
    shards.push({ mesh, u });
  }
  const take = () => shards.find((s) => !s.mesh.visible) ?? null;
  const drop = (d: Cast) => {
    if (d.shard) d.shard.mesh.visible = false;
    d.shard = null;
  };
  function pose(s: Shard, l: Look, pos: THREE.Vector3, dir: THREE.Vector3, spin: number, growth: number, front: number, seed: number, inner: number) {
    const m = s.mesh;
    m.visible = true;
    m.position.copy(pos);
    _q.setFromUnitVectors(ZAXIS, _d.copy(dir).normalize());
    _q2.setFromAxisAngle(ZAXIS, spin);
    m.quaternion.multiplyQuaternions(_q, _q2);
    m.scale.setScalar(l.size);
    _m.makeRotationFromQuaternion(m.quaternion);
    const e = _m.elements;
    s.u.rot0.value.set(e[0], e[1], e[2]);
    s.u.rot1.value.set(e[4], e[5], e[6]);
    s.u.rot2.value.set(e[8], e[9], e[10]);
    s.u.shard.value.set(growth, front, seed, inner);
    s.u.look.value.copy(l.look);
    s.u.look2.value.set(3, l.size, 1, 0);
    s.u.absorb.value.copy(l.absorb);
    s.u.inscat.value.copy(l.inscat);
    s.u.glow.value.copy(l.glow3);
    sceneLight(fx.scene, s.u.sunDir.value, s.u.sunColor.value, s.u.ambient.value);
  }
  const splat = (fx: Fx, x: number, z: number, radius: number, frost: number, pattern: string, seed: number, x2 = x, z2 = z, width = 0, lobe = 0) =>
    fx.ground.splat({ x, z, radius, frost, pattern, seed, x2, z2, width, lobe });
  const shock = (fx: Fx, l: Look, pos: THREE.Vector3, radius0: number, radius1: number, duration: number, thickness: number, distortion: number, intensity: number, ground: boolean) =>
    fx.shocks.spawn({ pos: pos.clone(), radius0, radius1, duration, thickness, distortion, color: l.glow, intensity, ground });
  const spike = (fx: Fx, pos: THREE.Vector3, dir: THREE.Vector3, height: number, radius: number, delay: number, rise: number, life: number, crumble: number, seed: number) =>
    fx.spikes.spawn({ pos: pos.clone(), dir: dir.clone(), height, radius, material: "ice", delay, rise, life, crumble, seed: seed & 0xffffff });
  const wallPoint = (C: THREE.Vector3, perp: THREE.Vector3, dirH: THREE.Vector3, s: number, curve: number, D: number, out: THREE.Vector3) =>
    out.copy(C).addScaledVector(perp, s).addScaledVector(dirH, (-curve * s * s) / (2 * Math.max(D, 1)));
  const freeze = (fx: Fx, i: number, amount: number) => fx.mark(fx.targets[i].object, (s) => (s.freeze = Math.max(s.freeze, amount)));

  function nova(fx: Fx, c: CastCtx, l: Look, d: Cast, e: Emitters) {
    const g = d.ground.set(c.pos.x, 0, c.pos.z), s = l.nova;
    const n = Math.round(l.spikes), a0 = fx.rand() * Math.PI * 2;
    for (let i = 0; i < n; i++) {
      const ang = a0 + (i / Math.max(n, 1)) * Math.PI * 2 + (fx.rand() - 0.5) * 0.3, r = (1.45 + fx.rand() * 0.4) * s;
      _a.set(g.x + Math.cos(ang) * r, 0, g.z + Math.sin(ang) * r);
      _b.set(Math.cos(ang) * (0.35 + fx.rand() * 0.25), 1, Math.sin(ang) * (0.35 + fx.rand() * 0.25));
      const height = (1.4 + fx.rand() * 0.9) * s, radius = (0.34 + fx.rand() * 0.14) * s, delay = 0.02 + fx.rand() * 0.07, life = 4.4 + fx.rand() * 0.8;
      spike(fx, _a, _b, height, radius, delay, 0.16, life, 0.9, c.seed * 31 + i * 7919);
    }
    e.shard.pos.copy(c.pos); e.shard.vel.set(0, 2, 0); e.shard.sizeScale = l.size; pool.burst(e.shard, 48 * l.shards);
    e.glint.pos.copy(c.pos); e.glint.vel.set(0, 2.5, 0); pool.burst(e.glint, 280 * l.glints);
    e.novaMist.pos.copy(g).setY(0.3); e.novaMist.radius = 0.7 * s; e.novaMist.sizeScale = 1.2 * s; pool.burst(e.novaMist, 42 * l.mist);
    e.mist.pos.copy(c.pos); e.mist.vel.set(0, -1, 0); e.mist.sizeScale = s; pool.burst(e.mist, 18 * l.mist);
    splat(fx, g.x, g.z, 1.2 * s, 1.8 * l.frost, "radial", c.seed % 100);
    shock(fx, l, _a.copy(g).setY(0.03), 0.4, 4.4 * s, 0.55, 0.5, 0.05, 1.2, true);
    shock(fx, l, c.pos, 0.2, 2.4 * s, 0.3, 0.4, 0.035, 0, false);
    fx.impacts.add("frost", g, 3.6 * s, 1, 7, l.glow);
    const L = fx.lights.get(d.light);
    if (L) { L.intensity = 28; L.range = 11 * s; L.pos.copy(c.pos).setY(Math.max(c.pos.y, 0.8)); }
    d.flash = Math.max(d.flash, 0.16);
    fx.shake += 0.35;
    if (!fx.reduced) { fx.kick.addPunch(1.5, 0.06); fx.hitstop(0.04); }
    const R = 2.6 * s;
    fx.targets.forEach((t, i) => {
      const dist = Math.hypot(t.pos.x - g.x, t.pos.z - g.z);
      if (i === c.target || dist < R) freeze(fx, i, i === c.target ? 1 : 1 - (0.5 * dist) / R);
    });
  }

  function wall(fx: Fx, c: CastCtx, l: Look, d: Cast, e: Emitters) {
    const C = d.wallC, dirH = d.dirH;
    const n = Math.round(l.wallSpikes), half = l.wallWidth / 2;
    const D = Math.hypot(C.x - c.from.x, C.z - c.from.z);
    _perp.set(-dirH.z, 0, dirH.x);
    wallPoint(C, _perp, dirH, -half, l.wallCurve, D, d.wallA);
    wallPoint(C, _perp, dirH, half, l.wallCurve, D, d.wallB);
    for (let i = 0; i < n; i++) {
      const u = n > 1 ? i / (n - 1) : 0.5, s = (u - 0.5) * 2 * half, edge = Math.abs(u - 0.5) * 2, back = i % 2 === 1;
      wallPoint(C, _perp, dirH, s, l.wallCurve, D, _a).addScaledVector(dirH, back ? -0.45 : 0.1);
      const h = l.wallHeight * (1 - 0.35 * edge * edge) * (back ? 0.78 : 1) * (0.9 + 0.2 * fx.rand());
      _b.copy(dirH).multiplyScalar(0.18 + 0.1 * fx.rand()).addScaledVector(_perp, (u - 0.5) * 0.5 + (fx.rand() - 0.5) * 0.15).setY(1);
      const radius = ((0.42 + 0.12 * fx.rand()) * h) / 2.8 + 0.12, delay = 0.04 + edge * 0.22 + fx.rand() * 0.03, life = 5 + fx.rand() * 0.4;
      spike(fx, _a, _b, h, radius, delay, 0.22, life, 1, c.seed * 17 + i * 104729);
      if (i < 14) splat(fx, _a.x, _a.z, 0.8, 0.85 * l.frost, "radial", (c.seed + i * 13) % 100);
    }
    e.lineMist.pos.copy(d.wallA).setY(0.4); e.lineMist.end.copy(d.wallB).setY(0.4); e.lineMist.vel.copy(dirH).multiplyScalar(-0.8); e.lineMist.sizeScale = 1.3; pool.burst(e.lineMist, 180 * l.mist);
    e.lineGlint.pos.copy(d.wallA).setY(0.6); e.lineGlint.end.copy(d.wallB).setY(0.6); e.lineGlint.vel.set(0, 3, 0); pool.burst(e.lineGlint, 500 * l.glints);
    e.shard.pos.copy(C).setY(0.3); e.shard.vel.set(0, 3, 0); e.shard.sizeScale = 0.6 * l.size; pool.burst(e.shard, 20 * l.shards);
    shock(fx, l, _a.copy(C).setY(0.03), 0.3, 3.2, 0.45, 0.45, 0.035, 0.8, true);
    fx.impacts.add("frost", C, half + 1, 1, 7, l.glow);
    const L = fx.lights.get(d.light);
    if (L) { L.intensity = 14; L.range = 9; L.pos.copy(C).setY(1.8); }
    fx.shake += 0.4;
    if (!fx.reduced) fx.kick.addPunch(1, 0.08);
    fx.targets.forEach((t, i) => {
      _d.set(t.pos.x - C.x, 0, t.pos.z - C.z);
      const along = _d.dot(_perp), across = _d.dot(dirH);
      if (Math.abs(along) < half + 0.5 && Math.abs(across + (l.wallCurve * along * along) / (2 * Math.max(D, 1))) < 1.2) freeze(fx, i, 0.7);
    });
  }

  // Mist breathing off frosted floor (the original's field emitter, on the CPU).
  function groundMist(fx: Fx, e: Emitters, d: Cast, l: Look, c: CastCtx, dt: number) {
    const centre = c.form === "Ice Wall" ? d.wallC : d.ground;
    const reach = c.form === "Ice Wall" ? l.wallWidth * 0.6 : 3.4 * l.nova;
    d.nextMist += dt * 40 * l.mist;
    while (d.nextMist >= 1) {
      d.nextMist -= 1;
      const a = fx.rand() * Math.PI * 2, r = reach * Math.sqrt(fx.rand());
      const x = centre.x + Math.cos(a) * r, z = centre.z + Math.sin(a) * r;
      if (fx.ground.at(x, z)[3] > 0.3) {
        e.groundMist.pos.set(x, 0.1, z);
        e.groundMist.vel.set(0, 0.15, 0);
        pool.burst(e.groundMist, 1);
      }
    }
  }

  return {
    newCast: () => new Cast(),

    phase(s, fx, c, d, p: Phase) {
      const l = look(s);
      if (p === "charge") {
        fx.spikes.look.iceAbsorb.copy(l.absorb).multiplyScalar(0.35);
        fx.spikes.look.iceLook.copy(l.look);
        fx.spikes.look.iceGlow.copy(l.glow3).multiplyScalar(0.87);
        d.e = base.clone();
        d.shard = take();
        if (d.shard) d.shard.mesh.visible = true;
        d.front = 1;
        d.light = fx.lights.acquire();
        const L = fx.lights.get(d.light);
        if (L) { L.range = 7; L.intensity = 0; L.color.copy(l.light); L.shadows = true; }
        d.trail = null; d.boom = 0; d.ring = false; d.flash = 0; d.nextMist = 0;
        d.spin = (c.seed % 628) / 100;
      } else if (p === "release") {
        fx.shake += 0.1;
        const e = d.e!;
        if (c.form === "Ice Wall") {
          _a.copy(c.from).addScaledVector(c.dir, 0.6 * l.size);
          e.glint.pos.copy(_a); e.glint.vel.set(0, -1, 0); pool.burst(e.glint, 120 * l.glints);
          e.mist.pos.copy(_a); e.mist.vel.set(0, -1.5, 0); e.mist.sizeScale = l.size; pool.burst(e.mist, 30 * l.mist);
          drop(d);
        } else {
          d.trail = fx.trails.acquire();
          const t = d.trail;
          if (t) { t.width = 0.05 * l.size; t.intensity = 1.2; t.glow = 5; t.glowIntensity = 0.2; t.distortion = 0; t.fadeTime = 0.35; t.color.copy(l.light); }
          e.mist.pos.copy(c.from); e.mist.vel.copy(c.dir).multiplyScalar(2); e.mist.sizeScale = l.size; pool.burst(e.mist, 25 * l.mist);
        }
      } else if (p === "travel") {
        if (c.form === "Ice Wall") {
          d.dirH.set(c.to.x - c.from.x, 0, c.to.z - c.from.z);
          const D = d.dirH.length();
          d.dirH.multiplyScalar(1 / Math.max(D, 1e-3));
          const wd = Math.min(Math.max(D - 2.5, 3), D * 0.85);
          d.wallC.set(c.from.x, 0, c.from.z).addScaledVector(d.dirH, wd);
          c.pos.set(c.from.x, 0.05, c.from.z).addScaledVector(d.dirH, 0.8);
          d.last.copy(c.pos);
        } else c.pos.addScaledVector(c.dir, 1.15 * l.size);
      } else if (p === "impact") {
        d.trail?.release();
        d.trail = null;
        drop(d);
        if (c.form === "Ice Wall") wall(fx, c, l, d, d.e!);
        else nova(fx, c, l, d, d.e!);
      } else if (p === "done") {
        fx.lights.release(d.light);
        d.light = null;
        d.trail?.release();
        d.trail = null;
        drop(d);
      }
    },

    travel(_s, _fx, c, d, dt) {
      if (c.form !== "Ice Wall") {
        // straight flight, as the runner's own
        c.pos.addScaledVector(c.vel, dt);
        c.travelled += c.vel.length() * dt;
        const struck = c.travelled > 1 && (c.pos.y < 0.12 || _fx.targets.some((t) => Math.hypot(c.pos.x - t.pos.x, c.pos.z - t.pos.z) < 0.47 && c.pos.y > t.pos.y - 0.12 && c.pos.y < t.top + 0.12));
        const past = _d.subVectors(c.to, c.pos).dot(c.dir) <= 0;
        if (past && c.t <= c.durations.sustain) c.pos.copy(c.to);
        return struck || past || c.t > c.durations.sustain;
      }
      d.last.copy(c.pos);
      const step = 30 * dt, rem = Math.hypot(d.wallC.x - c.pos.x, d.wallC.z - c.pos.z);
      if (rem <= step) { c.pos.set(d.wallC.x, 0.05, d.wallC.z); return true; }
      c.pos.addScaledVector(d.dirH, step);
      return false;
    },

    update(s, fx, c, d, dt) {
      const l = look(s), e = d.e;
      if (!e) return;
      const L = fx.lights.get(d.light), seed = (c.seed % 97) * 0.37;
      d.flash *= Math.exp(-dt * 7);
      fx.kick.level += d.flash;
      if (c.phase === "charge") {
        const k = c.t / c.durations.charge, grow = smooth(0.04, 0.92, k);
        d.spin += dt * 0.8;
        _a.copy(c.from).addScaledVector(c.dir, 1.15 * l.size);
        if (d.shard) pose(d.shard, l, _a, c.dir, d.spin, grow, 1, seed, 1.6 * k);
        _b.copy(c.from).addScaledVector(c.dir, 0.6 * l.size);
        e.mist.pos.copy(_b); e.mist.vel.set(0, -0.5, 0); e.mist.sizeScale = 0.7 * l.size; pool.rate(e.mist, 150 * l.mist, dt);
        e.mote.pos.copy(_b); e.mote.vel.set(0, 0, 0); pool.rate(e.mote, 1300 * l.motes, dt);
        if (L) { L.pos.copy(_b); L.intensity = 9 * k * (0.85 + 0.15 * Math.sin(c.age * 23)); }
        return;
      }
      if (c.phase === "travel") {
        if (c.form === "Ice Wall") {
          splat(fx, d.last.x, d.last.z, 0.3, 0.5 * l.frost, "line", c.seed % 100, c.pos.x, c.pos.z, 0.2);
          e.lineMist.pos.copy(d.last).setY(0.2); e.lineMist.end.copy(c.pos).setY(0.2); e.lineMist.vel.set(0, 0.3, 0); e.lineMist.sizeScale = 0.8; pool.rate(e.lineMist, 260 * l.mist, dt);
          e.glint.pos.copy(c.pos); e.glint.vel.set(0, 2.5, 0); pool.rate(e.glint, 500 * l.glints, dt);
          if (L) { L.pos.copy(c.pos).setY(0.5); L.intensity = 10; }
        } else {
          d.spin += dt * 9;
          _d.copy(c.vel).normalize();
          d.front = Math.max(0, d.front - dt * 6);
          if (d.shard) pose(d.shard, l, c.pos, _d, d.spin, 1, d.front, seed, 0.6);
          _a.copy(c.pos).addScaledVector(_d, -0.75 * l.size);
          d.trail?.push(_a);
          e.trailMist.pos.copy(_a); e.trailMist.vel.copy(c.vel).multiplyScalar(0.06); e.trailMist.sizeScale = 0.55 * l.size; pool.rate(e.trailMist, 130 * l.mist, dt);
          e.chip.pos.copy(_a); e.chip.vel.copy(c.vel).multiplyScalar(0.5); pool.rate(e.chip, 30 * l.shards, dt);
          e.glint.pos.copy(_a); e.glint.vel.copy(c.vel).multiplyScalar(0.25); pool.rate(e.glint, 160 * l.glints, dt);
          if (L) { L.pos.copy(c.pos); L.intensity = 8; }
        }
        return;
      }
      // impact + linger
      d.boom += dt;
      const g = d.ground;
      if (L) {
        L.intensity *= Math.exp(-dt / 0.25);
        if (c.phase === "linger") L.intensity = Math.max(L.intensity, 1.5 * Math.max(0, 1 - c.t / 2));
      }
      if (c.form === "Ice Wall") {
        if (d.boom < 3) { e.lineMist.pos.copy(d.wallA).setY(1.2); e.lineMist.end.copy(d.wallB).setY(1.2); e.lineMist.vel.set(0, -0.4, 0); e.lineMist.sizeScale = 1; pool.rate(e.lineMist, 70 * l.mist * (1 - d.boom / 3), dt); }
      } else {
        if (!d.ring && d.boom > 0.12) { d.ring = true; splat(fx, g.x, g.z, 3.4 * l.nova, 0.45 * l.frost, "ring", (c.seed + 7) % 100, g.x, g.z, 0.32 * l.nova, 0.22); }
        if (d.boom < 2.5) { e.mist.pos.copy(g).setY(0.35); e.mist.vel.set(0, 0, 0); e.mist.sizeScale = 1.2; pool.rate(e.mist, 45 * l.mist * (1 - d.boom / 2.5), dt); }
      }
      groundMist(fx, e, d, l, c, dt);
    },
  };
}
