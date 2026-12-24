// Portal (void, three.js), after Ultra Elements' void/portal.js; the Z3D engine's version is
// spells/portal.rs, with the same file (portal.spell.toml). Two linked portals: A between the
// caster and the target facing the caster, B behind the target facing it. Each opens as a slit that
// tears wide, then clears into a view out of the other (the camera's ray carried through the pair,
// read from the frame where it lands); a stream of motes pours into A and out of B into the target's
// back; orbit forces spin rim sparks; lights, void sigils, corruption; the rims go unstable and pop.

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import type { Expr } from "../fx";
import type { Pattern } from "../ground";
import type { EffectLight } from "../lights";
import { Emitter, type Force, type ParticlePool } from "../pool";
import { premultipliedBlend, sceneColor, softFade } from "../scene";
import type { Sigil } from "../sigils";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";

const {
  atan, cameraPosition, cameraProjectionMatrix, cameraViewMatrix, clamp, cos, cross, dot, exp, float, floor, fract, Fn, If, length, max, mix, normalize,
  positionWorld, pow, screenUV, sin, smoothstep, step, uniform, vec2, vec3, vec4, Discard, abs,
} = TSL as Expr;

const MAX = 2;
const UP = new THREE.Vector3(0, 1, 0);

const clamp01 = (x: number) => Math.min(1, Math.max(0, x));
const smooth = (a: number, b: number, x: number) => {
  const t = clamp01((x - a) / (b - a));
  return t * t * (3 - 2 * t);
};
const win = (x: number, Ti: number) => smooth(0, 0.12, x) * (1 - smooth(Ti - 0.5, Ti - 0.3, x));
const backOut = (x: number) => {
  const y = clamp01(x) - 1;
  return 1 + 2.4 * y * y * y + 1.4 * y * y;
};

interface P {
  size: number;
  reach: number;
  speed: number;
  stream: number;
  sparks: number;
  clarity: number;
  swirl: number;
  ripple: number;
  corruption: number;
  rim: THREE.Color;
  core: THREE.Color;
}

function read(s: Table): P {
  return {
    size: number(s, "size", 1),
    reach: number(s, "reach", 1),
    speed: number(s, "speed", 16),
    stream: number(s, "stream", 1),
    sparks: number(s, "sparks", 1),
    clarity: number(s, "clarity", 1),
    swirl: number(s, "swirl", 1),
    ripple: number(s, "ripple", 1),
    corruption: number(s, "corruption", 1),
    rim: colour(s, "rim", "#9a4dff"),
    core: colour(s, "core", "#efe4ff"),
  };
}

// --- TSL ---------------------------------------------------------------------------------------

const hash12 = (p: Expr): Expr => {
  const a = fract(vec3(p.x, p.y, p.x).mul(0.1031)).toVar();
  a.addAssign(dot(a, a.yzx.add(33.33)));
  return fract(a.x.add(a.y).mul(a.z));
};
const worldToUV = (p: Expr): Expr => {
  const c = cameraProjectionMatrix.mul(cameraViewMatrix).mul(vec4(p, 1));
  const n = c.xy.div(c.w);
  return vec2(n.x.mul(0.5).add(0.5), float(0.5).sub(n.y.mul(0.5)));
};

// u0: centre, radius; u1: normal, opening; u2: right; u3: clarity, ripple, gain, seed;
// u4: swirl, twist, -, instability; u5: rim; u6: partner centre, look; u7: partner normal, radius;
// u8: partner right.
function edgeFns(fx: Fx, U: Expr[]) {
  const sh = fx.shared;
  const time = sh.time;
  const portalEdge = (a: Expr, seed: Expr, instab: Expr): Expr => {
    const e = float(1)
      .add(sin(a.mul(5).add(time.mul(3.7)).add(seed)).mul(0.022))
      .add(sin(a.mul(11).sub(time.mul(6.1)).add(seed.mul(2))).mul(0.016))
      .add(sh.noise3(vec3(cos(a).mul(0.3), sin(a).mul(0.3), time.mul(0.22).add(seed.mul(0.013)))).sub(0.5).mul(0.05));
    return e.add(instab.mul(sin(a.mul(3).add(time.mul(23))).mul(0.07).add(sin(a.mul(7).sub(time.mul(31))).mul(0.05))));
  };
  /** x: signed distance (radius units), y: angle, z: ellipse radius. */
  const portalDist = (q: Expr, ox: Expr, seed: Expr, instab: Expr): Expr => {
    const qe = vec2(q.x.div(ox), q.y);
    const re = length(qe);
    const a = atan(qe.y, qe.x);
    const g = length(vec2(q.x.div(ox.mul(ox)), q.y)).div(max(re, 1e-4));
    return vec3(re.sub(portalEdge(a, seed, instab)).div(max(g, 1e-4)), a, re);
  };
  const portalQ = (w: Expr): Expr => {
    const c = U[0];
    const n = U[1].xyz, u = U[2].xyz;
    const v = cross(n, u);
    return vec2(dot(w.sub(c.xyz), u), dot(w.sub(c.xyz), v)).div(max(c.w, 1e-4));
  };
  return { portalDist, portalQ };
}

function surfaceMaterial(fx: Fx, U: Expr[]): THREE.MeshBasicNodeMaterial {
  const sh = fx.shared;
  const time = sh.time;
  const { portalDist, portalQ } = edgeFns(fx, U);
  const color = Fn(() => {
    const c = U[0], look = U[3], look2 = U[4], rim = U[5].xyz;
    const w = positionWorld;
    const vq = portalQ(w);
    const ox = max(U[1].w, 0.03);
    const pd = portalDist(vq, ox, look.w, look2.w);
    const d = pd.x, a = pd.y, re = pd.z;
    If(d.greaterThan(0), () => {
      Discard();
    });
    const e = d.negate();
    const edge = re.sub(d);
    const rn = clamp(re.div(max(edge, 1e-3)), 0, 1);
    const sw = a.add(float(2.2).div(rn.add(0.3))).sub(time.mul(1.1));
    const neb = sh.fbm3(vec3(cos(sw).mul(rn).mul(0.45), sin(sw).mul(rn).mul(0.45), time.mul(0.06).add(look.w.mul(0.01))));
    const glow = rim.mul(pow(neb, 2.2).mul(0.05).add(pow(neb, 6.0).mul(0.12))).add(vec3(0.002, 0, 0.004)).toVar();
    glow.addAssign(vec3(0.8, 0.85, 1.0).mul(step(0.993, hash12(floor(vq.mul(70)).add(look.w)))).mul(sin(time.mul(4).add(vq.x.mul(30))).mul(0.4).add(0.4)));
    const col = vec3(0).toVar();
    const reveal = smoothstep(0.0, 0.35, look.x.mul(1.35).sub(rn));
    If(reveal.greaterThan(0), () => {
      const tw = look2.y.mul(rn).mul(rn).mul(rn);
      const ct = cos(tw), st = sin(tw);
      const q0 = vec2(ct.mul(vq.x).sub(st.mul(vq.y)), st.mul(vq.x).add(ct.mul(vq.y)));
      const rl = length(q0);
      const q = q0.add(q0.div(max(rl, 1e-3)).mul(look.y.mul(0.022).mul(sin(rl.mul(24).sub(time.mul(13)))).mul(exp(rl.mul(-2.2)))));
      // The camera's ray carried through the pair and on out of the partner to what it looks at.
      const n = U[1].xyz, u = U[2].xyz, v = cross(n, u);
      const rd = normalize(w.sub(cameraPosition));
      const pc = U[6], pn = U[7].xyz, pu = U[8].xyz, pv = cross(pn, pu);
      const at = pc.xyz.add(pu.mul(q.x.negate()).add(pv.mul(q.y)).mul(U[7].w));
      const dir = pu.mul(dot(rd, u).negate()).add(pv.mul(dot(rd, v))).add(pn.mul(dot(rd, n).negate()));
      const uv = worldToUV(at.add(dir.mul(pc.w)));
      const inside = step(0, uv.x).mul(step(uv.x, 1)).mul(step(0, uv.y)).mul(step(uv.y, 1));
      // Where that lands off the screen, the scene straight behind the surface instead.
      col.assign(mix(sceneColor(screenUV), sceneColor(clamp(uv, 0, 1)), inside).mul(reveal));
      glow.mulAssign(float(1).sub(reveal));
    });
    const em = e.mul(c.w);
    const dark = smoothstep(0.02, 0.16, em);
    col.mulAssign(dark);
    glow.assign(mix(rim.mul(0.01), glow, dark));
    const crackle = sh.noise3(vec3(a.mul(0.5), time.mul(1.4), look.w.mul(0.02))).mul(0.9).add(0.55);
    glow.addAssign(rim.mul(exp(em.div(-0.12)).mul(1.2)).add(mix(rim, vec3(1, 1, 1), 0.6).mul(exp(em.div(-0.022)).mul(5))).mul(crackle).mul(look.z));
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

function ringMaterial(fx: Fx, U: Expr[]): THREE.MeshBasicNodeMaterial {
  const sh = fx.shared;
  const time = sh.time;
  const { portalDist, portalQ } = edgeFns(fx, U);
  const color = Fn(() => {
    const c = U[0], look = U[3], look2 = U[4], rim = U[5].xyz;
    const w = positionWorld;
    const vq = portalQ(w);
    const ox = max(U[1].w, 0.03);
    const pd = portalDist(vq, ox, look.w, look2.w);
    const dm = pd.x.mul(c.w), a = pd.y, re = pd.z;
    const ad = abs(dm), out = step(0, dm);
    const fil0 = sh.noise3(vec3(cos(a).mul(0.4).add(time.mul(0.03)), sin(a).mul(0.4), dm.mul(0.5).sub(time.mul(0.5)).add(look.w.mul(0.01))));
    const fil = pow(clamp(fil0.mul(1.7).sub(0.45), 0, 1), 3);
    const e = rim.mul(look.z).mul(exp(ad.div(-0.035)).mul(2.2).add(out.mul(exp(dm.div(-0.16)).mul(0.7).add(fil.mul(exp(dm.div(-0.25))).mul(4)))));
    const n = U[1].xyz, u = U[2].xyz, v = cross(n, u);
    const qe = vec2(vq.x.div(ox), vq.y);
    const tg = vec2(qe.y.negate(), qe.x).div(max(re, 1e-3));
    const reach = exp(ad.div(-0.35)).mul(smoothstep(-0.25, 0.0, dm));
    const amt = look2.x.mul(reach).mul(c.w);
    const o = worldToUV(c.xyz);
    const ju = worldToUV(c.xyz.add(u.mul(0.1))).sub(o).mul(10);
    const jv = worldToUV(c.xyz.add(v.mul(0.1))).sub(o).mul(10);
    const dist = ju.mul(tg.x).add(jv.mul(tg.y)).mul(amt);
    const s = softFade(0.15);
    const cover = clamp(reach.mul(3), 0, 1).mul(s);
    const behind = sceneColor(clamp(screenUV.add(dist.mul(s)), 0, 1));
    return vec4(behind.mul(cover).add(sh.emit(e.mul(s))), cover);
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

interface Drawn {
  surface: THREE.Mesh;
  ring: THREE.Mesh;
  u: Expr[];
}

class Kit {
  readonly drawn: Drawn[] = [];
  private readonly busy = [false, false];
  private tinted = "";

  constructor(fx: Fx) {
    const geometry = new THREE.PlaneGeometry(2, 2);
    for (let i = 0; i < MAX * 2; i++) {
      const u = Array.from({ length: 9 }, () => uniform(new THREE.Vector4()));
      const surface = new THREE.Mesh(geometry, surfaceMaterial(fx, u));
      const ring = new THREE.Mesh(geometry, ringMaterial(fx, u));
      surface.name = `Portal ${i}`;
      ring.name = `Portal ${i} glow`;
      for (const m of [surface, ring]) {
        m.frustumCulled = false;
        m.renderOrder = 900;
        m.visible = false;
        fx.scene.add(m);
      }
      ring.renderOrder = 901;
      this.drawn.push({ surface, ring, u });
    }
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

  retint(pool: ParticlePool, p: P): void {
    const key = p.rim.getHexString() + p.core.getHexString();
    if (key === this.tinted) return;
    this.tinted = key;
    const white = new THREE.Color(1, 1, 1);
    const set = (name: string, a: THREE.Color, b: THREE.Color) => {
      const id = pool.kind(`portal.${name}`);
      if (id !== undefined) pool.setColors(id, a, b);
    };
    set("stream", p.core, p.core.clone().lerp(p.rim, 0.8));
    set("jet", p.core, p.rim);
    set("splash", p.core.clone().lerp(white, 0.5), p.rim);
    set("spark", p.core, p.rim);
  }
}

class Emitters {
  stream: Emitter; jet: Emitter; spark: Emitter; splash: Emitter; moteIn: Emitter; moteOut: Emitter; pop: Emitter; smoke: Emitter;
  constructor(pool: ParticlePool) {
    const k = (name: string) => pool.kind(name) ?? 0;
    this.stream = new Emitter(k("portal.stream"), "line", 0.05, 0, 0);
    this.jet = new Emitter(k("portal.jet"), "line", 0.05, 0.7, 0);
    this.spark = new Emitter(k("portal.spark"), "line", 0.03, 0.5, 0);
    this.splash = new Emitter(k("portal.splash"), "sphere", 0.15, 3, 3);
    this.moteIn = new Emitter(k("void.mote"), "shell", 2.2, 0.3, -1.6);
    this.moteOut = new Emitter(k("void.mote"), "cone", 0.15, 0.4, 2.6);
    this.moteOut.angle = 0.9;
    this.pop = new Emitter(k("void.spark"), "shell", 0.25, 2, 7);
    this.smoke = new Emitter(k("void.smoke"), "sphere", 0.4, 0.6, 1.5);
  }
}

class Portal {
  c = new THREE.Vector3();
  n = new THREE.Vector3(0, 0, 1);
  u = new THREE.Vector3(1, 0, 0);
  R = 0;
  ox = 0.03;
  clarity = 0;
  ripple = 0;
  gain = 0;
  instab = 0;
  seed = 0;
  look = 1;
  light: number | null = null;
  sigil: Sigil | null = null;
  orbit: Extract<Force, { type: "orbit" }> | null = null;
  orbitSlot: number | null = null;
  v(out: THREE.Vector3): THREE.Vector3 {
    return out.crossVectors(this.n, this.u);
  }
}

export class Cast {
  em: Emitters | null = null;
  slot: number | null = null;
  q = [new Portal(), new Portal()];
  hit: number | null = null;
  attr: Extract<Force, { type: "attract" }> | null = null;
  push: Extract<Force, { type: "push" }> | null = null;
  attrSlot: number | null = null;
  pushSlot: number | null = null;
  hitT = 0;
  popped = 0;
  released = false;
  flash = 0;
}

const _a = new THREE.Vector3(), _b = new THREE.Vector3(), _h = new THREE.Vector3(), _sd = new THREE.Vector3(), _t = new THREE.Vector3();
const _m = new THREE.Matrix4();

const light = (fx: Fx, i: number | null): EffectLight | null => fx.lights.get(i);

function splat(fx: Fx, x: number, z: number, radius: number, amount: number, pattern: Pattern, seed: number, width = 0): void {
  fx.ground.splat({ x, z, radius, corruption: amount, glow: 0, pattern, seed: seed % 100, width });
}

function shock(fx: Fx, pos: THREE.Vector3, r1: number, distortion: number): void {
  fx.shocks.spawn({ pos: pos.clone(), radius0: 0.15, radius1: r1, duration: 0.45, thickness: 0.5, distortion, ground: false });
}

function addFlash(fx: Fx, d: Cast, amount: number): void {
  d.flash = Math.max(d.flash, fx.reduced && amount > 0.3 ? Math.min(amount, 0.15) : amount);
}

function place(d: Cast, c: CastCtx, p: P, camera: THREE.Vector3): void {
  const [A, B] = d.q, R0 = p.size;
  _h.subVectors(c.to, c.from).setY(0);
  if (_h.lengthSq() < 1e-4) _h.set(0, 0, -1);
  _h.normalize();
  _sd.crossVectors(_h, UP);
  const dist = Math.hypot(c.to.x - c.from.x, c.to.z - c.from.z);
  A.c.copy(c.from).addScaledVector(_h, Math.min(2.8, dist * 0.35)).setY(Math.max(c.from.y, R0 + 0.45));
  A.n.copy(_h).negate();
  const sg = Math.sign(_t.subVectors(camera, c.to).dot(_sd)) || 1;
  B.c.copy(c.to).addScaledVector(_h, 2.8 * p.reach).addScaledVector(_sd, sg * 1.5 * p.reach).setY(R0 + 0.55);
  _t.copy(c.to).setY(THREE.MathUtils.clamp(c.to.y, 0.9, 1.4));
  B.n.subVectors(_t, B.c).normalize();
  d.q.forEach((q, i) => {
    q.u.crossVectors(UP, q.n).normalize();
    q.seed = (c.seed % 997) * 0.37 + i * 13.1;
  });
  A.look = Math.max(B.c.distanceTo(_t), 0.5);
  B.look = Math.max(A.c.distanceTo(c.from), 0.5);
}

function animate(q: Portal, c: CastCtx, p: P, lag: number): number {
  const T = c.age - lag, Tc = c.durations.charge, Te = Tc + c.durations.impact;
  const slit = smooth(0.15, 0.38, T), open = backOut((T - 0.4) / 0.55);
  q.R = p.size * slit;
  q.ox = 0.03 + 0.97 * Math.max(0, open);
  q.clarity = p.clarity * smooth(0.75, 1.25, T);
  q.gain = slit * (1.9 - 0.9 * smooth(0.4, 0.9, T)) * (0.9 + 0.1 * Math.sin(c.age * 37 + lag * 10));
  q.ripple = 0;
  q.instab = 0;
  const rel = c.age - Tc - lag;
  if (rel > 0 && T < Te + 0.1) q.ripple = p.ripple * smooth(0, 0.2, rel) * (1 - smooth(c.durations.impact - 0.45, c.durations.impact, rel));
  const tl = T - Te;
  if (tl > 0) {
    q.instab = smooth(0, 0.5, tl);
    q.clarity *= 1 - smooth(0.2, 0.55, tl);
    const close = smooth(0.5, 0.88, tl);
    q.ox = Math.max(0.03, q.ox * (1 - close));
    q.R *= 1 - 0.25 * close;
    q.gain *= 1 + 1.6 * q.instab + 2 * close;
    if (tl >= 0.9) q.R = 0;
  }
  return tl;
}

function comb(q: Portal, o: THREE.Vector3, f: number, half: number, em: Emitter): void {
  q.v(_b);
  _a.copy(q.u).multiplyScalar(Math.cos(f) * half).addScaledVector(_b, Math.sin(f) * half);
  em.pos.copy(o).add(_a);
  em.end.copy(o).sub(_a);
}

function pop(fx: Fx, em: Emitters, q: Portal, c: CastCtx, p: P, i: number): void {
  em.pop.pos.copy(q.c);
  em.pop.radial = 7 * p.size;
  fx.pool.burst(em.pop, 500 * p.sparks + 150);
  em.smoke.pos.copy(q.c);
  em.smoke.sizeScale = 0.6 * p.size;
  fx.pool.burst(em.smoke, 14);
  shock(fx, q.c, 3.2 * p.size, 0.07);
  splat(fx, q.c.x, q.c.z, 1.4 * p.size, 1.6 * p.corruption, "radial", c.seed + i);
  const L = light(fx, q.light);
  if (L) {
    L.intensity = 40;
    L.range = 9;
  }
}

function draw(kit: Kit, fx: Fx, p: P, d: Cast, slot: number): void {
  for (let k = 0; k < 2; k++) {
    const q = d.q[k], partner = d.q[k ^ 1], D = kit.drawn[slot * 2 + k];
    const on = q.R > 0.002;
    D.surface.visible = D.ring.visible = on;
    if (!on) continue;
    const v = q.v(_b);
    const u = D.u;
    u[0].value.set(q.c.x, q.c.y, q.c.z, q.R);
    u[1].value.set(q.n.x, q.n.y, q.n.z, q.ox);
    u[2].value.set(q.u.x, q.u.y, q.u.z, 0);
    u[3].value.set(q.clarity, q.ripple, q.gain, q.seed);
    u[4].value.set(0.05 * p.swirl * (0.6 + q.instab), 0.35 * p.swirl, 0, q.instab);
    u[5].value.set(p.rim.r, p.rim.g, p.rim.b, 0);
    u[6].value.set(partner.c.x, partner.c.y, partner.c.z, q.look);
    u[7].value.set(partner.n.x, partner.n.y, partner.n.z, Math.max(partner.R, q.R));
    u[8].value.set(partner.u.x, partner.u.y, partner.u.z, 0);
    _m.makeBasis(q.u, v, q.n);
    const ox = Math.max(q.ox, 0.03);
    D.surface.position.copy(q.c);
    D.surface.quaternion.setFromRotationMatrix(_m);
    D.surface.scale.set(ox * 1.15 * q.R, 1.15 * q.R, 1);
    D.ring.position.copy(q.c).addScaledVector(_t.subVectors(fx.camera, q.c).normalize(), 0.05);
    D.ring.quaternion.copy(D.surface.quaternion);
    D.ring.scale.set((ox * 1.1 + 0.6) * q.R, 1.75 * q.R, 1);
  }
}

function update(fx: Fx, c: CastCtx, p: P, d: Cast, em: Emitters, dt: number): void {
  const [A, B] = d.q, Tc = c.durations.charge, Ti = c.durations.impact;
  const tlA = animate(A, c, p, 0), tlB = animate(B, c, p, 0.1);
  const v = p.speed, start = 2.8 * Math.min(1, A.c.distanceTo(c.from) / 2.8);
  const tau = start / v, rel = c.age - Tc;
  for (const q of d.q) {
    const open = q.R > 0 ? (smooth(0.3, 1, q.ox) * q.R) / p.size : 0;
    const L = light(fx, q.light);
    if (L) {
      L.pos.copy(q.c).addScaledVector(q.n, 0.45);
      L.color.copy(p.rim);
      L.intensity = Math.max(L.intensity * Math.exp(-dt * 6), 10 * q.gain * (q.R > 0 ? 1 : 0));
    }
    if (q.sigil) {
      q.sigil.reveal = smooth(0, 0.95, c.age);
      q.sigil.intensity = 2.4 * (1 - smooth(0.6, 1.8, c.age - Tc - Ti));
      q.sigil.rotation += dt * (q === A ? 0.4 : -0.4);
      if (q.sigil.intensity <= 0) {
        q.sigil.release();
        q.sigil = null;
      }
    }
    if (q.orbit) {
      q.orbit.pos.copy(q.c);
      q.orbit.gm = 22 * q.R * open;
      q.orbit.grip = 1.4 * open;
    }
    if (open > 0.2 && p.sparks > 0) {
      const ang = fx.rand() * Math.PI * 2, a2 = ang + 0.4, sp = q === A ? 1 : -1;
      const rr = q.R * 1.02;
      q.v(_b);
      em.spark.pos.copy(q.c).addScaledVector(q.u, Math.cos(ang) * rr * q.ox).addScaledVector(_b, Math.sin(ang) * rr);
      em.spark.end.copy(q.c).addScaledVector(q.u, Math.cos(a2) * rr * q.ox).addScaledVector(_b, Math.sin(a2) * rr);
      _t.subVectors(em.spark.end, em.spark.pos).normalize();
      em.spark.vel.copy(_t).multiplyScalar(4.5 * sp).addScaledVector(_a.subVectors(em.spark.pos, q.c).normalize(), 0.8);
      fx.pool.rate(em.spark, 700 * p.sparks * (0.4 + q.gain * 0.5 + q.instab * 1.5), dt);
    }
  }
  if (c.phase === "charge") {
    const k = smooth(0.35, 1, c.t / Tc);
    em.moteIn.pos.copy(A.c);
    em.moteIn.radius = 2.2 * p.size;
    fx.pool.rate(em.moteIn, 900 * k, dt);
    em.moteOut.pos.copy(B.c).addScaledVector(B.n, -0.1);
    em.moteOut.axis.copy(B.n);
    em.moteOut.vel.copy(B.n).multiplyScalar(1.2);
    fx.pool.rate(em.moteOut, 500 * k, dt);
  }
  const inRate = 4800 * p.stream * win(rel, Ti), outRate = 4800 * p.stream * win(rel - tau, Ti);
  if (inRate > 0 && A.R > 0) {
    const o = new THREE.Vector3().copy(A.c).addScaledVector(A.n, start);
    for (let j = 0; j < 2; j++) {
      comb(A, o, 18 * rel + j * Math.PI * 0.5, 0.24 * p.size, em.stream);
      em.stream.vel.copy(A.n).multiplyScalar(-v);
      em.stream.lifeScale = (start + 0.1) / v;
      fx.pool.rate(em.stream, inRate * 0.5, dt);
    }
  }
  if (outRate > 0 && B.R > 0) {
    const o = new THREE.Vector3().copy(B.c).addScaledVector(B.n, -0.08);
    for (let j = 0; j < 2; j++) {
      comb(B, o, Math.PI - 18 * (rel - tau) - j * Math.PI * 0.5, 0.24 * p.size, em.jet);
      em.jet.vel.copy(B.n).multiplyScalar(v);
      // They splash on the target in the original (pool particles collide with it): here they
      // live their flight to it.
      em.jet.lifeScale = Math.max(B.c.distanceTo(c.to.clone().setY(1.1)), 0.5) / v / 0.6;
      fx.pool.rate(em.jet, outRate * 0.5, dt);
    }
    const k = outRate / (4800 * Math.max(p.stream, 1e-3));
    const H = light(fx, d.hit);
    if (H) {
      H.pos.copy(c.to).addScaledVector(B.n, -0.5);
      H.color.copy(p.rim);
      H.intensity = 22 * k * (0.8 + 0.2 * Math.sin(c.age * 47));
    }
    d.hitT -= dt;
    if (d.hitT <= 0) {
      d.hitT = 0.2;
      const t = c.target !== null ? fx.targets[c.target] : null;
      if (t && t.pos.distanceTo(_a.copy(B.c).setY(0)) < 5) fx.mark(t.object, (st) => (st.corrupt = Math.max(st.corrupt, 0.9)));
      splat(fx, c.to.x, c.to.z, 0.9 * p.size, 0.9 * p.corruption * k, "noise", c.seed + c.age * 31);
      em.splash.pos.copy(c.to).addScaledVector(B.n, -0.3);
      em.splash.vel.copy(B.n).multiplyScalar(-2);
      fx.pool.burst(em.splash, 40 * p.stream * k);
    }
  } else {
    const H = light(fx, d.hit);
    if (H) H.intensity *= Math.exp(-dt * 8);
  }
  if (!d.released && rel > Ti - 0.3 + tau && c.target !== null) {
    d.released = true;
    fx.impacts.add("corruption", c.to.clone(), 1.6 * p.size, 1, 8, p.rim);
    fx.shake += 0.22;
  }
  const oA = A.R > 0 ? smooth(0.3, 1, A.ox) : 0, oB = B.R > 0 ? smooth(0.3, 1, B.ox) : 0;
  if (d.attr) {
    d.attr.pos.copy(A.c);
    d.attr.strength = 9 * oA;
  }
  if (d.push) {
    d.push.pos.copy(B.c);
    d.push.dir.copy(B.n);
    d.push.speed = 7 * oB;
    d.push.radius = Math.max(B.R, 0.01);
    d.push.grip = 2 * oB;
  }
  if (tlA >= 0.9 && !(d.popped & 1)) {
    d.popped |= 1;
    pop(fx, em, A, c, p, 0);
    addFlash(fx, d, 0.1);
    fx.shake += 0.3;
  }
  if (tlB >= 0.9 && !(d.popped & 2)) {
    d.popped |= 2;
    pop(fx, em, B, c, p, 1);
    fx.shake += 0.25;
    if (!fx.reduced) fx.kick.addPunch(1.5, 0.08);
  }
}

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const kit = new Kit(fx);
  return {
    newCast: () => new Cast(),
    phase(s, fx, c, d, name: Phase) {
      const p = read(s);
      kit.retint(fx.pool, p);
      if (name === "charge") {
        d.em = new Emitters(fx.pool);
        d.slot = kit.takeSlot();
        d.hit = fx.lights.acquire();
        d.attr = { type: "attract", pos: c.from.clone(), strength: 0, softening: 0.4, swallow: 0.2, reach: 5 };
        d.push = { type: "push", pos: c.to.clone(), dir: new THREE.Vector3(0, 1, 0), speed: 0, radius: 1, length: 4, grip: 0 };
        d.attrSlot = fx.pool.addForce(d.attr);
        d.pushSlot = fx.pool.addForce(d.push);
        d.hitT = 0;
        d.popped = 0;
        d.released = false;
        d.flash = 0;
        const H = light(fx, d.hit);
        if (H) {
          H.range = 6;
          H.intensity = 0;
          H.color.copy(p.rim);
        }
        if (d.slot === null) return;
        place(d, c, p, fx.camera);
        d.q.forEach((q, i) => {
          q.R = 0;
          q.light = fx.lights.acquire();
          const L = light(fx, q.light);
          if (L) {
            L.range = 7.5;
            L.intensity = 0;
            L.shadows = true;
            L.color.copy(p.rim);
          }
          q.sigil = fx.sigils.acquire({ style: "void", pos: new THREE.Vector3(q.c.x, 0.03, q.c.z), radius: 1.3 * p.size, seed: Math.floor(q.seed), color: p.rim, intensity: 0, reveal: 0 });
          q.orbit = { type: "orbit", pos: q.c.clone(), axis: q.n.clone().multiplyScalar(i === 0 ? 1 : -1), gm: 0, inner: 0.25, outer: 1.9 * p.size, grip: 0 };
          q.orbitSlot = fx.pool.addForce(q.orbit);
        });
      } else if (name === "release") {
        fx.shake += 0.18;
        addFlash(fx, d, 0.08);
        const em = d.em;
        if (d.slot === null || !em) return;
        d.q.forEach((q, i) => {
          shock(fx, q.c, 3 * p.size, 0.06);
          splat(fx, q.c.x, q.c.z, 1.5 * p.size, 1.2 * p.corruption, "ring", c.seed + i, 0.35);
          fx.impacts.add("corruption", _a.copy(q.c).setY(0.3).clone(), 1.8 * p.size, 0.7, 6, p.rim);
          em.pop.pos.copy(q.c);
          em.pop.radial = 4;
          fx.pool.burst(em.pop, 120 * p.sparks);
        });
      } else if (name === "done") {
        for (const slot of [d.attrSlot, d.pushSlot]) if (slot !== null) fx.pool.removeForce(slot);
        d.attrSlot = d.pushSlot = null;
        d.attr = d.push = null;
        fx.lights.release(d.hit);
        d.hit = null;
        for (const q of d.q) {
          fx.lights.release(q.light);
          q.light = null;
          q.sigil?.release();
          q.sigil = null;
          if (q.orbitSlot !== null) fx.pool.removeForce(q.orbitSlot);
          q.orbitSlot = null;
          q.orbit = null;
          q.R = 0;
        }
        if (d.slot !== null) {
          draw(kit, fx, p, d, d.slot);
          kit.freeSlot(d.slot);
          d.slot = null;
        }
      }
    },
    update(s, fx, c, d, dt) {
      const p = read(s);
      if (d.slot === null || !d.em) return;
      update(fx, c, p, d, d.em, dt);
      draw(kit, fx, p, d, d.slot);
      d.flash *= Math.exp(-dt * 7);
      fx.kick.level += d.flash;
    },
  };
}
