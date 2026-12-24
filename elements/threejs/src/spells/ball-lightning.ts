// Ball Lightning for three.js games (the Z3D engine's spells/ball_lightning.rs; after Ultra
// Elements' ball-lightning.js, MIT). A plasma sphere swells out of converging micro-arcs, drifts
// slowly and erratically to the target throwing snapped arcs at what's near, destabilises as it
// closes in, then collapses and detonates: a burst of branching bolts, a restrike, a flash shell,
// shock rings, sparks, beads, a Lichtenberg burn and floor crawl arcs.

import * as THREE from "three/webgpu";
import { cameraPosition, clamp, dot, exp, float, fwidth, length, max, mix, normalize, positionLocal, positionWorld, pow, screenUV, sin, cos, smoothstep, uniform, uv, vec2, vec3, vec4 } from "three/tsl";
import type { Expr } from "../fx";
import { Emitter } from "../pool";
import { fragmentViewZ, premultipliedBlend, sceneColor, softFade } from "../scene";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import type { Trail } from "../trails";

const MAX_BALLS = 3, N_FIL = 3, N_ARC = 2, MAX_BLAST = 14, MAX_CRAWL = 8, COLLAPSE = 0.1;
const TAU = Math.PI * 2;
const SCORCH = new THREE.Color(1, 0.4, 0.1);
const smooth = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
const backOut = (x: number) => {
  const u = x - 1;
  return 1 + 2.70158 * u * u * u + 1.70158 * u * u;
};
const flicker = (t: number, s: number) => 0.8 + 0.2 * Math.sin(t * 31 + s) * Math.sin(t * 13.7 + s * 0.3) + 0.07 * Math.sin(t * 71 + s);

/** Hash without Sine (Dave Hoskins), as the shaders' hash31. */
function hash31(p: number, out: THREE.Vector3): THREE.Vector3 {
  const fr = (x: number) => x - Math.floor(x);
  let x = fr(p * 0.1031), y = fr(p * 0.103), z = fr(p * 0.0973);
  const d = x * (y + 33.33) + y * (z + 33.33) + z * (x + 33.33);
  x += d; y += d; z += d;
  return out.set(fr((x + x) * z), fr((x + y) * y), fr((y + z) * x));
}

interface Look {
  size: number; speed: number; wander: number; intensity: number; arcs: number; reach: number; instability: number; blast: number; bolts: number; sparks: number;
  core: THREE.Color; glow: THREE.Color; plasma: THREE.Color; glowDim: THREE.Color; light: THREE.Color;
}

function look(s: Table): Look {
  const core = colour(s, "core", "#eef3ff"), glow = colour(s, "glow", "#5b78ff");
  return {
    size: number(s, "size", 1), speed: number(s, "speed", 3.6), wander: number(s, "wander", 1), intensity: number(s, "intensity", 1),
    arcs: number(s, "arcs", 1), reach: number(s, "reach", 5.5), instability: number(s, "instability", 1), blast: number(s, "blast", 1),
    bolts: Math.min(MAX_BLAST, Math.max(0, Math.round(number(s, "bolts", 12)))), sparks: number(s, "sparks", 1),
    core, glow, plasma: colour(s, "plasma", "#a48dff"), glowDim: glow.clone().multiplyScalar(0.08), light: core.clone().lerp(glow, 0.55),
  };
}

class Kit {
  constructor(
    public spark: Emitter, public drip: Emitter, public bead: Emitter, public mote: Emitter,
    public ozone: Emitter, public smoke: Emitter, public lineSpark: Emitter,
  ) {}
  clone(): Kit {
    return new Kit(this.spark.clone(), this.drip.clone(), this.bead.clone(), this.mote.clone(), this.ozone.clone(), this.smoke.clone(), this.lineSpark.clone());
  }
}

interface Arc { h: number | null; age: number; life: number; end: THREE.Vector3; dir: THREE.Vector3 }

export class Cast {
  kit: Kit | null = null;
  ball: number | null = null;
  fil: (number | null)[] = new Array(N_FIL).fill(null);
  arcs: Arc[] = Array.from({ length: N_ARC }, () => ({ h: null, age: 0, life: 0, end: new THREE.Vector3(), dir: new THREE.Vector3() }));
  blast: (number | null)[] = new Array(MAX_BLAST).fill(null);
  nb = 0;
  crawl: (number | null)[] = new Array(MAX_CRAWL).fill(null);
  nc = 0;
  l1: number | null = null;
  l2: number | null = null;
  force: number | null = null;
  trail: Trail | null = null;
  perp = new THREE.Vector3(); g = new THREE.Vector3(); arcEnd = new THREE.Vector3();
  s = 0; dist = 1; amp = 0; ph1 = 0; ph2 = 0; ph3 = 0; nextArc = 0; reseed = 0; inst = 0; r = 0; kick = 0; arcLight = 0;
  det = false; boom = 0; restrike = false; wet = false; bseed = 0; flash = 0;
}

/** One ball's shapes and their uniforms. */
interface Ball {
  body: THREE.Mesh;
  halo: THREE.Mesh;
  uBall: Expr; uBall2: Expr; uLook: Expr; uHalo: Expr; uCore: Expr; uGlow: Expr; uVein: Expr;
  arcs: Expr[];
  free: boolean;
}

function makeBall(fx: Fx, sphere: THREE.BufferGeometry, quad: THREE.BufferGeometry): Ball {
  const { shared } = fx;
  const uBall = uniform(new THREE.Vector4()), uBall2 = uniform(new THREE.Vector4()), uLook = uniform(new THREE.Vector4()), uHalo = uniform(new THREE.Vector4());
  const uCore = uniform(new THREE.Vector3()), uGlow = uniform(new THREE.Vector3()), uVein = uniform(new THREE.Vector3());
  // The four tumbling arcs' hashes (per cast, from its seed).
  const arcs = [0, 1, 2, 3].map(() => uniform(new THREE.Vector3()));
  // Body: three travelling sine lobes wobble the shell.
  const n = normalize(positionLocal);
  const t = uBall2.x, s = uBall2.z;
  const w = sin(dot(n, vec3(2.1, 1.3, -1.7)).mul(2).add(t.mul(5.3)).add(s))
    .add(sin(dot(n, vec3(-1.1, 2.4, 0.9)).mul(3.1).sub(t.mul(7.9)).add(s.mul(2))).mul(0.6))
    .add(sin(dot(n, vec3(1.9, -2.2, 2.6)).mul(4.7).add(t.mul(12.3))).mul(0.35));
  const body = new THREE.MeshBasicNodeMaterial();
  body.positionNode = uBall.xyz.add(n.mul(uBall.w).mul(float(1).add(uBall2.y.mul(w).mul(0.5))));
  {
    const C = uBall.xyz;
    const V = normalize(cameraPosition.sub(positionWorld));
    const nn = normalize(positionWorld.sub(C));
    const NoV = clamp(dot(nn, V), 0, 1);
    const inst = uBall2.w;
    const nb = nn.sub(V.mul(NoV.mul(2)));
    const dc2 = float(1).sub(NoV.mul(NoV));
    const sp = float(1).add(inst.mul(1.5));
    const ca: Expr = cos(t.mul(0.6).mul(sp)), sa: Expr = sin(t.mul(0.6).mul(sp));
    const rot = (q: Expr) => vec3(ca.mul(q.x).add(sa.mul(q.z)), q.y, sa.negate().mul(q.x).add(ca.mul(q.z)));
    const qf = rot(nn), qb = rot(nb);
    const ts = t.mul(sp);
    const shellArcs = (q: Expr) => {
      let acc: Expr = float(0);
      for (let k = 0; k < 4; k++) {
        const h = arcs[k];
        const a1 = ts.mul(h.x.mul(1.1).add(0.6)).add(h.y.mul(6.2832));
        const a2 = ts.mul(h.z.mul(0.7).add(0.4)).add(k * 1.7);
        const N = vec3(cos(a1).mul(sin(a2)), cos(a2), sin(a1).mul(sin(a2)));
        const jit = shared.noise3(q.mul(0.42).add(vec3(k * 0.31, ts.mul(0.35), s))).sub(0.5);
        const d = dot(q, N).add(jit.mul(0.5));
        const wd = max(0.022, fwidth(d).mul(1.2));
        const on = smoothstep(-0.2, 0.6, sin(ts.mul(h.y.mul(5).add(9)).add(k * 2.3)));
        acc = acc.add(exp(d.mul(d).negate().div(wd.mul(wd))).mul(on).mul(float(0.022).div(wd)));
      }
      return acc;
    };
    const vf = shellArcs(qf), vb = shellArcs(qb);
    const churn = shared.noise3(qf.add(qb).mul(0.3).add(vec3(0, ts.mul(-0.25), s)));
    const bodyK = pow(max(NoV, 0), 1.5).mul(churn.mul(1.5).add(0.3));
    const core = exp(dc2.negate().div(uLook.y.mul(uLook.y)));
    const edge = smoothstep(0, 0.12, NoV);
    const sheath = smoothstep(0, 0.12, NoV).mul(float(1).sub(smoothstep(0.12, 0.5, NoV)));
    const col = uGlow.mul(bodyK.mul(4.5).add(0.4).add(sheath.mul(2.6).mul(churn.mul(0.8).add(0.6))))
      .add(uCore.mul(core).mul(inst.mul(16).add(22)))
      .add(mix(uVein, uCore, 0.35).mul(vf.mul(14).add(vb.mul(5))).mul(uLook.z));
    body.colorNode = vec4(shared.emit(col.mul(uLook.x).add(uCore.mul(uLook.w).mul(30)).mul(edge)), 1);
  }
  body.transparent = true;
  body.depthWrite = false;
  body.blending = THREE.AdditiveBlending;
  body.side = THREE.FrontSide;
  body.toneMapped = true;
  const bodyMesh = new THREE.Mesh(sphere, body);
  // Corona: glow, and ionised air shimmering just outside the shell.
  const halo = new THREE.MeshBasicNodeMaterial();
  {
    const p = uv().mul(2).sub(1);
    const r = length(p), rr = r.mul(uHalo.x);
    const rim = float(1).sub(smoothstep(0.55, 1, r));
    const h = exp(max(rr.sub(0.8), 0).mul(-2)).mul(rim);
    const inner = exp(rr.mul(rr).mul(-2));
    const e = uGlow.mul(h).add(uCore.mul(inner).mul(0.25)).mul(uHalo.y.mul(2.2)).mul(softFade(0.35));
    const ring = smoothstep(0.8, 1.4, rr).mul(rim);
    const np = vec3(p.mul(2.2), uHalo.w.mul(0.6));
    const dn = vec2(shared.noise3(np), shared.noise3(np.yxz.add(0.37))).sub(0.5);
    const perM = vec2(0.5, 0.5).div(max(fragmentViewZ(), 0.1));
    const bent = sceneColor(screenUV.add(dn.mul(uHalo.z.mul(ring)).mul(perM))).mul(ring);
    halo.colorNode = vec4(bent.add(shared.emit(e)), ring);
  }
  premultipliedBlend(halo);
  halo.side = THREE.DoubleSide;
  const haloMesh = new THREE.Mesh(quad, halo);
  for (const m of [bodyMesh, haloMesh]) {
    m.frustumCulled = false;
    m.visible = false;
    fx.scene.add(m);
  }
  haloMesh.renderOrder = 10;
  return { body: bodyMesh, halo: haloMesh, uBall, uBall2, uLook, uHalo, uCore, uGlow, uVein, arcs, free: true };
}

export function spell(_file: SpellFile, fx0: Fx): Spell<Cast> {
  const kind = (name: string) => fx0.pool.kind(`ball-lightning.${name}`) ?? 0;
  const kit = new Kit(
    new Emitter(kind("spark"), "sphere", 0.12, 5, 3),
    new Emitter(kind("spark"), "sphere", 0.25, 1.2, 0),
    new Emitter(kind("bead"), "sphere", 0.2, 3.5, 2.5),
    new Emitter(kind("mote"), "shell", 1.5, 0.15, 0),
    new Emitter(kind("ozone"), "sphere", 0.35, 0.3, 0),
    new Emitter(kind("smoke"), "disk", 1.1, 0.4, 0),
    new Emitter(kind("spark"), "line", 0.04, 2, 0),
  );
  const sphere = new THREE.IcosahedronGeometry(1, 4);
  const quad = new THREE.PlaneGeometry(2, 2);
  const balls = Array.from({ length: MAX_BALLS }, () => makeBall(fx0, sphere, quad));
  const _h = new THREE.Vector3();

  const takeBall = () => {
    const i = balls.findIndex((b) => b.free);
    if (i < 0) return null;
    balls[i].free = false;
    return i;
  };
  const dropBall = (i: number | null) => {
    if (i === null) return;
    const b = balls[i];
    b.body.visible = b.halo.visible = false;
    b.free = true;
  };
  function pose(fx: Fx, l: Look, i: number, C: THREE.Vector3, R: number, I: number, wob: number, inst: number, veins: number, flash: number, hx: number, hi: number, hd: number, seed: number) {
    const b = balls[i], t = fx.shared.time.value as number;
    b.body.visible = b.halo.visible = true;
    b.uBall.value.set(C.x, C.y, C.z, R);
    b.uBall2.value.set(t, wob, seed, inst);
    b.uLook.value.set(I, 0.36 + 0.14 * inst, veins, flash);
    b.uHalo.value.set(hx, hi, hd, t);
    b.uCore.value.set(l.core.r, l.core.g, l.core.b);
    b.uGlow.value.set(l.glow.r, l.glow.g, l.glow.b);
    b.uVein.value.set(l.plasma.r, l.plasma.g, l.plasma.b);
    for (let k = 0; k < 4; k++) b.arcs[k].value.copy(hash31(k * 7.13 + seed * 3.1, _h));
    b.halo.position.copy(C);
    b.halo.scale.setScalar(R * hx);
    b.halo.lookAt(fx.camera);
  }

  function bolt(fx: Fx, l: Look, a: THREE.Vector3, b: THREE.Vector3, branches: number, sub: number, jag: number, width: number, glowWidth: number, reveal: number, snap: boolean): number | null {
    return fx.bolts.acquire({ a: a.clone(), b: b.clone(), branches, subBranches: sub, jag, width, glowWidth, reveal, snapToFloor: snap, seed: fx.seedInt(), branchSeed: fx.seedInt(), color: l.core, glowColor: l.glowDim, intensity: 0 });
  }
  const splat = (fx: Fx, x: number, z: number, radius: number, heat: number, char: number, glow: number, seed: number) =>
    fx.ground.splat({ x, z, radius, heat, char, glow, pattern: "lichtenberg", seed: seed % 1000 });

  function releaseAll(fx: Fx, d: Cast) {
    for (const list of [d.fil, d.blast, d.crawl]) for (let i = 0; i < list.length; i++) { fx.bolts.release(list[i]); list[i] = null; }
    for (const a of d.arcs) { fx.bolts.release(a.h); a.h = null; }
    d.nb = d.nc = 0;
    fx.lights.release(d.l1); fx.lights.release(d.l2); d.l1 = d.l2 = null;
    if (d.force !== null) fx.pool.removeForce(d.force);
    d.force = null;
    d.trail?.release(); d.trail = null;
    dropBall(d.ball); d.ball = null;
  }

  const _a = new THREE.Vector3(), _b = new THREE.Vector3(), _c = new THREE.Vector3(), _d = new THREE.Vector3();
  function pathAt(c: CastCtx, d: Cast, l: Look, s: number, out: THREE.Vector3) {
    const env = Math.sin(Math.PI * Math.min(s, 1)), w = l.wander;
    const lat = d.amp * w * env * (0.65 * Math.sin(TAU * 1.15 * s + d.ph1) + 0.35 * Math.sin(TAU * 2.6 * s + d.ph2));
    out.lerpVectors(c.from, c.to, Math.min(s, 1)).addScaledVector(d.perp, lat);
    out.y += 0.35 * w * env * Math.sin(TAU * 1.7 * s + d.ph3);
    return out;
  }

  function spawnArc(fx: Fx, c: CastCtx, l: Look, d: Cast, k: Kit, arc: Arc) {
    const C = c.pos, R = d.r;
    let best = l.reach * l.size, hit: THREE.Object3D | null = null;
    for (const t of fx.targets) {
      const dist = Math.hypot(t.pos.x - C.x, t.pos.z - C.z) - 0.35;
      if (dist < best && fx.rand() < 0.8) { best = dist; hit = t.object; _c.set(t.pos.x, t.pos.y + 0.7 + 0.8 * fx.rand(), t.pos.z); }
    }
    if (!hit) {
      const ang = fx.rand() * TAU, r = (0.3 + 1.1 * fx.rand()) * l.size + 0.25 * C.y;
      _c.set(C.x + Math.cos(ang) * r, 0.01, C.z + Math.sin(ang) * r);
    }
    arc.end.copy(_c);
    arc.dir.subVectors(_c, C).normalize();
    _a.copy(C).addScaledVector(arc.dir, R * 0.9);
    const len = _a.distanceTo(_c);
    arc.h = bolt(fx, l, _a, _c, len > 2.5 ? 5 : 2, len > 2.5 ? 6 : 2, 0.15 + 0.04 * fx.rand(), (0.012 + 0.003 * Math.min(len, 5)) * l.size, 10, 1, false);
    if (arc.h === null) return;
    arc.age = 0;
    arc.life = 0.1 + 0.08 * fx.rand();
    k.spark.pos.copy(_c); k.spark.vel.copy(arc.dir).multiplyScalar(-1.5); fx.pool.burst(k.spark, 110 * l.sparks);
    d.kick = 1; d.arcLight = 1; d.arcEnd.copy(_c);
    if (!hit) splat(fx, _c.x, _c.z, 0.55 * l.size, 0.25, 0.55, 0.35, fx.seedInt());
    else fx.mark(hit, (st) => { st.shock = 1; });
  }

  function updateArcs(fx: Fx, c: CastCtx, l: Look, d: Cast, dt: number) {
    for (const a of d.arcs) {
      const h = fx.bolts.get(a.h);
      if (!h) continue;
      a.age += dt;
      if (a.age > a.life) { fx.bolts.release(a.h); a.h = null; continue; }
      h.a.copy(c.pos).addScaledVector(a.dir, d.r * 0.9);
      h.intensity = (fx.rand() < 0.8 ? 1 : 0.15) * 70 * Math.sqrt(1 - a.age / a.life) * l.intensity;
      if (fx.rand() < 0.35) h.branchSeed = fx.seedInt();
    }
  }

  function addBlast(fx: Fx, l: Look, d: Cast, k: Kit, C: THREE.Vector3, end: THREE.Vector3, width: number) {
    if (d.nb >= MAX_BLAST) return false;
    _d.subVectors(end, C).normalize();
    _a.copy(C).addScaledVector(_d, d.r * 0.4);
    const h = bolt(fx, l, _a, end, 5, 7, 0.13, width * l.size, 11, 0, false);
    if (h === null) return false;
    d.blast[d.nb++] = h;
    if (d.nb <= 6) {
      const mid = fx.bolts.point(h, 0.5, _b);
      if (mid) { k.lineSpark.pos.copy(mid); k.lineSpark.end.copy(end); fx.pool.burst(k.lineSpark, 120 * l.sparks); }
    }
    return true;
  }

  function detonate(fx: Fx, c: CastCtx, l: Look, d: Cast, k: Kit) {
    d.det = true; d.boom = 0;
    const C = c.pos, g = d.g.set(C.x, 0, C.z), bl = l.blast, s = l.size;
    for (let i = 0; i < N_FIL; i++) { fx.bolts.release(d.fil[i]); d.fil[i] = null; }
    d.wet = (fx.ground.at(g.x, g.z)[2] ?? 0) > 0.3;
    const n = l.bolts;
    d.nb = 0;
    let splats = 0;
    for (const t of fx.targets) {
      if (d.nb >= n) break;
      if (Math.hypot(t.pos.x - C.x, t.pos.z - C.z) < 5.5 * bl) addBlast(fx, l, d, k, C, _c.set(t.pos.x, t.pos.y + 0.6 + 0.9 * fx.rand(), t.pos.z), 0.024);
    }
    const a0 = fx.rand() * TAU;
    for (let kk = 0; d.nb < n; kk++) {
      const ang = a0 + kk * 2.4 + (fx.rand() - 0.5) * 0.5;
      if (kk % 5 < 3) {
        const r = (2.2 + 3 * fx.rand()) * bl;
        _c.set(C.x + Math.cos(ang) * r, 0.01, C.z + Math.sin(ang) * r);
        if (splats < 6) { splat(fx, _c.x, _c.z, 0.9 * s, 0.3, 0.7, 0.3, fx.seedInt()); splats++; }
      } else {
        const el = 0.1 + 0.55 * fx.rand(), r = (2.4 + 2 * fx.rand()) * bl;
        _c.set(C.x + Math.cos(ang) * Math.cos(el) * r, C.y + Math.sin(el) * r, C.z + Math.sin(ang) * Math.cos(el) * r);
      }
      if (!addBlast(fx, l, d, k, C, _c, 0.02)) break;
    }
    d.nc = 0;
    const nCrawl = Math.min(MAX_CRAWL, 6);
    for (let i = 0; i < nCrawl; i++) {
      const ang = (i / nCrawl) * TAU + fx.rand(), len = (d.wet ? 4 + 5 * fx.rand() : 1.2 + 1.8 * fx.rand()) * bl;
      _a.copy(g).setY(0.05);
      _b.set(g.x + Math.cos(ang) * len, 0.02, g.z + Math.sin(ang) * len);
      const h = bolt(fx, l, _a, _b, 2, 2, 0.18, 0.012, 8, 1, true);
      if (h !== null) d.crawl[d.nc++] = h;
    }
    splat(fx, g.x, g.z, 3.2 * bl, 0.8, 1, 0.3, c.seed);
    if (d.wet) splat(fx, g.x, g.z, 6 * bl, 0, 0, 0.7, c.seed + 777);
    fx.impacts.add("electric", g, 3.4 * bl, 0.25, 0.7, l.core);
    fx.impacts.add("scorch", g, 2.4 * bl, 0.9, 9, SCORCH);
    fx.shocks.spawn({ pos: _a.copy(g).setY(0.04), radius0: 0.3, radius1: 6 * bl, duration: 0.45, thickness: 0.5, distortion: 0.05, color: l.glow, intensity: 1.3, ground: true });
    fx.shocks.spawn({ pos: C.clone(), radius0: 0.2, radius1: 3.4 * bl, duration: 0.32, thickness: 0.5, distortion: 0.07, color: l.glow, intensity: 0, ground: false });
    k.spark.pos.copy(C); k.spark.vel.set(0, 1.5, 0); fx.pool.burst(k.spark, 2000 * l.sparks);
    k.bead.pos.copy(C); k.bead.vel.set(0, 2.5, 0); fx.pool.burst(k.bead, 140 * l.sparks);
    k.smoke.pos.copy(g).setY(0.3); fx.pool.burst(k.smoke, 150);
    k.ozone.pos.copy(C); k.ozone.radius = 0.8; k.ozone.vel.set(0, 0.5, 0); fx.pool.burst(k.ozone, 120);
    const L1 = fx.lights.get(d.l1);
    if (L1) { L1.pos.copy(C); L1.range = 18 * bl; L1.intensity = 220 * l.intensity; }
    const L2 = fx.lights.get(d.l2);
    if (L2) { L2.pos.copy(g).setY(0.3); L2.range = 9 * bl; L2.intensity = 50 * l.intensity; }
    if (d.force !== null) fx.pool.removeForce(d.force);
    d.force = fx.pool.addForce({ type: "shell", pos: C.clone(), radius: 0.5, width: 1.2, strength: 45 });
    flash(fx, 0.42 * l.intensity);
    fx.shake += 0.6;
    if (!fx.reduced) { fx.kick.addPunch(2.5, 0.07); fx.hitstop(0.06); }
    const RD = 4.5 * bl;
    fx.targets.forEach((t, i) => {
      const dist = Math.hypot(t.pos.x - C.x, t.pos.z - C.z);
      if (i === c.target || dist < RD) {
        const kk = Math.max(0, 1 - dist / RD);
        fx.mark(t.object, (st) => { st.shock = 1; st.burn = Math.max(st.burn, 0.35 * kk); });
      }
    });
  }

  /** The original's fx.flash: an exposure kick settling in about a third of a second (gentler
   * for less-motion players), held on the cast and added to the camera each frame. */
  let flashing: Cast | null = null;
  function flash(_fx: Fx, amount: number) {
    if (flashing) flashing.flash += _fx.reduced ? Math.min(amount, 0.15) : amount;
  }

  function update(fx: Fx, c: CastCtx, l: Look, d: Cast, k: Kit, dt: number) {
    const fl = flicker(c.age, c.seed % 17), R0 = 0.32 * l.size, C = c.pos;
    d.kick *= Math.exp(-dt * 22);
    d.arcLight *= Math.exp(-dt * 30);
    const L1 = fx.lights.get(d.l1), L2 = fx.lights.get(d.l2);
    if (c.phase === "charge") {
      const kk = c.t / c.durations.charge, grow = backOut(smooth(0.08, 0.85, kk));
      d.r = R0 * Math.max(grow, 0.02);
      if (d.ball !== null) pose(fx, l, d.ball, C, d.r, (0.35 + 0.75 * kk) * fl * l.intensity, 0.08, 0, 0.4 + 0.6 * kk, 0, 3.4, 1.6 * kk * l.intensity, 0.02 * kk, d.bseed);
      d.reseed -= dt;
      for (let i = 0; i < N_FIL; i++) {
        const h = fx.bolts.get(d.fil[i]);
        if (!h) continue;
        if (d.reseed <= 0) {
          _a.set(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).normalize();
          h.a.copy(C).addScaledVector(_a, (1.1 - 0.75 * kk) * l.size);
          h.b.copy(C);
          h.seed = fx.seedInt(); h.branches = 1; h.subBranches = 1;
        }
        h.intensity = 26 * l.intensity * (0.3 + 0.7 * kk) * (fx.rand() < 0.75 ? 1 : 0);
      }
      if (d.reseed <= 0) d.reseed = 0.05;
      k.mote.pos.copy(C); k.mote.vel.set(0, 0, 0); fx.pool.rate(k.mote, 1700 * l.sparks * kk, dt);
      if (L1) { L1.pos.copy(C); L1.intensity = 12 * kk * fl * l.intensity; }
      setAttract(fx, d, C, 20, 0.15, 3);
      return;
    }
    if (c.phase === "travel") {
      const inst = d.inst * l.instability;
      const R = (d.r = R0 * (1 + 0.04 * Math.sin(c.age * 11) + 0.1 * inst * Math.sin(c.age * 37) * Math.sin(c.age * 5.3) + 0.12 * inst));
      const I = (0.9 + 0.35 * inst) * (fl + 0.35 * d.kick) * l.intensity;
      if (d.ball !== null) pose(fx, l, d.ball, C, R, I, 0.06 + 0.2 * inst, inst, 1 + 1.3 * inst, 0.25 * d.kick, 3.4, (1.5 + 0.8 * d.kick + inst) * l.intensity, 0.03 * l.size, d.bseed);
      d.reseed -= dt;
      for (let i = 0; i < N_FIL; i++) {
        const h = fx.bolts.get(d.fil[i]);
        if (!h) continue;
        const th = c.age * (1.3 + 0.45 * i) * (1 + inst) + i * 2.1, ph = Math.sin(c.age * (0.9 + 0.3 * i) + i) * 1.2;
        _a.set(Math.cos(ph) * Math.cos(th), Math.sin(ph), Math.cos(ph) * Math.sin(th));
        h.a.copy(C).addScaledVector(_a, -0.25 * R);
        h.b.copy(C).addScaledVector(_a, 0.95 * R);
        if (d.reseed <= 0) { h.seed = fx.seedInt(); h.branchSeed = fx.seedInt(); h.branches = 2; h.subBranches = 0; h.jag = 0.3; }
        h.intensity = (30 + 20 * inst) * l.intensity * (0.6 + 0.4 * fx.rand());
      }
      if (d.reseed <= 0) d.reseed = 0.06 - 0.03 * inst;
      d.nextArc -= dt;
      if (d.nextArc <= 0 && l.arcs > 0) {
        for (const a of d.arcs) if (a.h === null) { spawnArc(fx, c, l, d, k, a); break; }
        d.nextArc = ((0.36 - 0.24 * Math.min(inst, 1)) * (0.6 + 0.8 * fx.rand())) / l.arcs;
      }
      updateArcs(fx, c, l, d, dt);
      k.drip.pos.copy(C); k.drip.radius = R; k.drip.vel.copy(c.vel).multiplyScalar(0.3); fx.pool.rate(k.drip, (30 + 90 * inst) * l.sparks, dt);
      k.bead.pos.copy(C); k.bead.radius = 0.8 * R; k.bead.vel.copy(c.vel).multiplyScalar(0.2); fx.pool.rate(k.bead, (5 + 20 * inst) * l.sparks, dt);
      k.ozone.pos.copy(C); k.ozone.vel.set(0, 0.2, 0); fx.pool.rate(k.ozone, 45, dt);
      d.trail?.push(C);
      if (L1) { L1.pos.copy(C); L1.intensity = (13 + 8 * inst + 22 * d.kick) * fl * l.intensity; }
      if (L2) { L2.pos.lerpVectors(C, d.arcEnd, 0.7); L2.intensity = 22 * d.arcLight * l.intensity; }
      setAttract(fx, d, C, 6, 0, 1.6);
      return;
    }
    if (!d.det) {
      const kk = Math.min(1, c.t / COLLAPSE);
      const R = d.r * (1 - 0.55 * kk * kk * kk);
      if (d.ball !== null) pose(fx, l, d.ball, C, R, (1.3 + 3 * kk * kk) * l.intensity, 0.25 * (1 - kk), 1, 2.4 * (1 - kk), 0.6 * kk, 3.4, (2.5 + 4 * kk) * l.intensity, 0.05 * l.size, d.bseed);
      for (let i = 0; i < N_FIL; i++) {
        const h = fx.bolts.get(d.fil[i]);
        if (h) { h.b.copy(C); h.intensity = 30 * l.intensity * (fx.rand() < 0.8 ? 1 : 0); h.seed = fx.seedInt(); }
      }
      if (L1) L1.intensity = (20 + 40 * kk) * l.intensity;
      setAttract(fx, d, C, 40, 0, 3);
      if (c.t >= COLLAPSE) detonate(fx, c, l, d, k);
      return;
    }
    const a = (d.boom += dt), bl = l.blast, fade = c.phase === "linger" ? Math.max(0, 1 - c.t / c.durations.linger) : 1;
    if (d.ball !== null) {
      if (a > 0.55) { dropBall(d.ball); d.ball = null; }
      else {
        const out = 1 - smooth(0.12, 0.55, a);
        pose(fx, l, d.ball, C, d.r * (0.45 + 2.6 * bl * (1 - Math.exp(-a * 13))), (0.5 + 2.2 * Math.exp(-a / 0.05)) * out * l.intensity, 0.3, 1, 2.2 * out, 0.06 * Math.exp(-a / 0.04), 2.6, 3.2 * out * out * l.intensity, 0.06 * out * l.size, d.bseed);
      }
    }
    const restriking = !d.restrike && a >= 0.16;
    for (let i = 0; i < d.nb; i++) {
      const h = fx.bolts.get(d.blast[i]);
      if (!h) continue;
      if (a < 0.07) { h.reveal = a / 0.07; h.intensity = 10 * l.intensity; }
      else {
        h.reveal = 1;
        if (restriking) { h.branchSeed = fx.seedInt(); h.intensity = 55 * l.intensity; }
        else if (a < 0.07 + dt * 1.5) h.intensity = 75 * l.intensity;
        else h.intensity *= Math.exp(-dt * 13);
        if (h.intensity < 0.2) { fx.bolts.release(d.blast[i]); d.blast[i] = null; }
      }
    }
    if (restriking) {
      d.restrike = true;
      flash(fx, 0.18 * l.intensity);
      k.spark.pos.copy(C); k.spark.vel.set(0, 1, 0); fx.pool.burst(k.spark, 500 * l.sparks);
      if (L1) L1.intensity = 130 * l.intensity;
    }
    for (let i = 0; i < d.nc; i++) {
      const h = fx.bolts.get(d.crawl[i]);
      if (!h) continue;
      h.intensity = fx.rand() < 0.4 * fade + 0.1 ? 32 * l.intensity * fade : 0;
      if (fx.rand() < 0.2) h.branchSeed = fx.seedInt();
    }
    if (d.force !== null) {
      fx.pool.removeForce(d.force);
      d.force = a < 0.45 ? fx.pool.addForce({ type: "shell", pos: C.clone(), radius: 0.5 + 9 * bl * Math.pow(a / 0.45, 0.4), width: 1.2, strength: 45 * (1 - a / 0.45) }) : null;
    }
    if (L1) {
      L1.intensity *= Math.exp(-dt / 0.13);
      if (c.phase === "linger") L1.intensity = Math.max(L1.intensity, 3 * fl * fade * l.intensity);
    }
    if (L2) L2.intensity *= Math.exp(-dt / 0.09);
    if (c.phase === "linger" && fade > 0.3) { k.ozone.pos.copy(d.g).setY(0.4); k.ozone.radius = 1.2; k.ozone.vel.set(0, 0.3, 0); fx.pool.rate(k.ozone, 70 * fade, dt); }
  }

  function setAttract(fx: Fx, d: Cast, pos: THREE.Vector3, strength: number, swallow: number, reach: number) {
    if (d.force === null) return;
    fx.pool.removeForce(d.force);
    d.force = fx.pool.addForce({ type: "attract", pos: pos.clone(), strength, softening: 0.5, swallow, reach });
  }

  return {
    newCast: () => new Cast(),

    travel(s, fx, c, d, dt) {
      const l = look(s);
      const surge = Math.min(1, c.t / 0.6) * (1 + 0.28 * Math.sin(c.t * 2.3 + d.ph2));
      d.s += (l.speed * surge * dt) / d.dist;
      _b.copy(c.pos);
      pathAt(c, d, l, d.s, c.pos);
      const j = 0.035 * l.size * (1 + 2.5 * d.inst * l.instability);
      c.pos.x += j * Math.sin(c.age * 7.3); c.pos.y += j * Math.sin(c.age * 9.1 + 1); c.pos.z += j * Math.sin(c.age * 6.7 + 2);
      if (dt > 0) c.vel.subVectors(c.pos, _b).divideScalar(dt);
      c.travelled += _b.distanceTo(c.pos);
      d.inst = smooth(0, 1, 1 - ((1 - d.s) * d.dist) / 3.2);
      const r = d.r * 0.7, p = c.pos;
      const solid = p.y < r || fx.targets.some((t) => Math.hypot(p.x - t.pos.x, p.z - t.pos.z) < 0.35 + r && p.y > t.pos.y - r && p.y < t.top + r);
      return d.s >= 1 || (c.travelled > 1 && solid) || c.t > c.durations.sustain;
    },

    phase(s, fx, c, d, p: Phase) {
      const l = look(s);
      if (p === "charge") {
        releaseAll(fx, d);
        const spark = fx.pool.kind("ball-lightning.spark"), bead = fx.pool.kind("ball-lightning.bead");
        if (spark !== undefined) fx.pool.setColors(spark, l.core.clone().lerp(l.glow, 0.15), l.glow.clone().lerp(l.core, 0.25));
        if (bead !== undefined) fx.pool.setColors(bead, l.core.clone(), l.plasma.clone().lerp(l.glow, 0.4));
        d.kit = kit.clone();
        d.ball = takeBall();
        for (let i = 0; i < N_FIL; i++) d.fil[i] = bolt(fx, l, c.from, c.from, 0, 0, 0.25, 0.008 * l.size, 7, 1, false);
        d.l1 = fx.lights.acquire();
        const L1 = fx.lights.get(d.l1);
        if (L1) { L1.range = 9; L1.intensity = 0; L1.color.copy(l.light); L1.shadows = true; }
        d.l2 = fx.lights.acquire();
        const L2 = fx.lights.get(d.l2);
        if (L2) { L2.range = 8; L2.intensity = 0; L2.color.copy(l.core).lerp(l.glow, 0.3); }
        d.force = fx.pool.addForce({ type: "attract", pos: c.from.clone(), strength: 20, softening: 0.5, swallow: 0.15, reach: 3 });
        d.s = 0; d.inst = 0; d.r = 0; d.kick = 0; d.arcLight = 0; d.reseed = 0; d.det = false; d.boom = 0; d.restrike = false;
        d.nextArc = 0.25;
        d.ph1 = fx.rand() * TAU; d.ph2 = fx.rand() * TAU; d.ph3 = fx.rand() * TAU; d.bseed = (c.seed % 97) * 0.37;
      } else if (p === "release") {
        d.dist = Math.max(c.from.distanceTo(c.to), 1);
        d.perp.crossVectors(c.dir, _c.set(0, 1, 0));
        if (d.perp.lengthSq() < 1e-6) d.perp.set(1, 0, 0);
        d.perp.normalize();
        d.amp = Math.min(1.7, 0.16 * d.dist);
        fx.shake += 0.1;
        if (d.kit) { d.kit.spark.pos.copy(c.from); d.kit.spark.vel.copy(c.dir).multiplyScalar(2); fx.pool.burst(d.kit.spark, 80 * l.sparks); }
        setAttract(fx, d, c.from, 6, 0, 1.6);
        const t = (d.trail = fx.trails.acquire());
        if (t) { t.width = 0.2 * l.size; t.intensity = 2.2 * l.intensity; t.glow = 4; t.glowIntensity = 0.4; t.fadeTime = 0.5; t.distortion = 0.04; t.color.copy(l.glow).lerp(l.core, 0.3); }
      } else if (p === "impact") {
        for (const a of d.arcs) { fx.bolts.release(a.h); a.h = null; }
        d.trail?.release(); d.trail = null;
      } else if (p === "done") releaseAll(fx, d);
    },

    update(s, fx, c, d, dt) {
      if (!d.kit) return;
      flashing = d;
      update(fx, c, look(s), d, d.kit, dt);
      d.flash *= Math.exp(-dt * 7);
      fx.kick.level += d.flash;
    },
  };
}
