// Fire: Fireball and Inferno (the Z3D engine's spells/fire.rs, the same spell).
//
// Fireball: a raymarched teardrop whose flames stream back past the ball into licking tongues,
// with licks, smoke, embers and a hot trail; it bursts into a simulated fireball (the gas fluid)
// that boils, rolls and cools into dark smoke, with sparks, glowing debris, a dust ring, a
// shockwave and heat in the ground that keeps burning. Inferno: the ground heats in a ring, then a
// roaring column of simulated fire erupts, swirled by a vortex, under heat haze.
//
// Ported from Ultra Elements' fire.js (MIT, see the pack's LICENSE-ultra-elements).

import * as THREE from "three/webgpu";
import { clamp, float, length, max, mix, positionWorld, pow, screenUV, sqrt, uniform, uv, vec2, vec3, vec4 } from "three/tsl";
import type { Expr, FxShared } from "../fx";
import { blackbodyRGB } from "../fx";
import type { FluidDomain } from "../fluid";
import type { EffectLight } from "../lights";
import { Emitter, type Force, type ParticlePool } from "../pool";
import { premultipliedBlend, sceneColor } from "../scene";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import type { Trail } from "../trails";
import type { Volume } from "../volumes";

/** Flame-ish kinds follow temperature and tint: [kind, hot x T, cold x T]. */
const HOT_KINDS: [string, number, number][] = [["flame", 1.25, 0.38], ["ember", 1.1, 0.5], ["spark", 1.45, 0.6]];

export const smooth = (e0: number, e1: number, x: number): number => {
  const t = Math.min(1, Math.max(0, (x - e0) / (e1 - e0)));
  return t * t * (3 - 2 * t);
};

/** A smoothstep in TSL that's defined for either order of edges. */
export function sstep(e0: Expr, e1: Expr, x: Expr): Expr {
  const t = clamp(float(x).sub(e0).div(float(e1).sub(e0)), 0, 1);
  return t.mul(t).mul(float(3).sub(t.mul(2)));
}

interface Look {
  size: number;
  temperature: number;
  intensity: number;
  soot: number;
  embers: number;
  smoke: number;
  haze: number;
  scorch: number;
  height: number;
  tint: THREE.Color;
}

function look(s: Table): Look {
  return {
    size: number(s, "size", 1),
    temperature: number(s, "temperature", 1900),
    intensity: number(s, "intensity", 1),
    soot: number(s, "soot", 1),
    embers: number(s, "embers", 1),
    smoke: number(s, "smoke", 1),
    haze: number(s, "haze", 1),
    scorch: number(s, "scorch", 1),
    height: number(s, "height", 1),
    tint: colour(s, "tint", "#ffffff"),
  };
}

const lightColor = (l: { tint: THREE.Color }, t: number, out = new THREE.Color()): THREE.Color => blackbodyRGB(t, out).multiply(l.tint);

/** Recolours flame-ish kinds for a temperature and tint (fire.js, phoenix.js). */
export function retint(pool: ParticlePool, prefix: string, kinds: [string, number, number][], temperature: number, tint: THREE.Color): void {
  const white = tint.r > 0.97 && tint.g > 0.97 && tint.b > 0.97;
  for (const [name, a, b] of kinds) {
    const id = pool.kind(`${prefix}.${name}`);
    if (id === undefined) continue;
    if (white) pool.setTemp(id, [temperature * a, temperature * b]);
    else {
      pool.setTemp(id, null);
      pool.setColors(id, blackbodyRGB(temperature * a).multiply(tint), blackbodyRGB(temperature * b).multiply(tint).multiplyScalar((b / a) ** 3));
    }
  }
}

// --- the fireball's medium (fire_ball.wesl) ----------------------------------------------------

interface Ball {
  v: Volume;
  ball: Expr;
  ball2: Expr;
  pos: Expr;
  tint: Expr;
  rot: Expr;
}

function makeBall(fx: Fx, i: number): Ball {
  const S: FxShared = fx.shared;
  const ball: Expr = uniform(new THREE.Vector4());
  const ball2: Expr = uniform(new THREE.Vector4());
  const pos = uniform(new THREE.Vector3());
  const tint = uniform(new THREE.Vector3(1, 1, 1));
  const rot: Expr = uniform(new THREE.Matrix3());
  const fireL = (t: Expr, tref: Expr): Expr => {
    const k = t.div(tref);
    const k2 = k.mul(k);
    return S.blackbody(t).mul(k2.mul(k2).mul(sstep(700, 1000, t)));
  };
  const v = fx.volumes.add({
    name: `Fireball ${i + 1}`,
    shape: "capsule",
    maxSteps: 32,
    sample: (pw, _pl, { dt, time: _time }) => {
      const r = ball.x, tNow = ball.w, len = ball2.x;
      const q: Expr = rot.mul(pw.sub(pos));
      const u = q.y.negate().div(len);
      const uc = clamp(u, 0, 1);
      const d0 = r.mul(sqrt(max(float(1).sub(uc.mul(0.9)), 0))).sub(length(vec3(q.x, max(q.y, 0), q.z)));
      const amp = r.mul(uc.mul(0.7).add(0.32));
      const inside = d0.greaterThanEqual(amp.negate()).and(u.lessThanEqual(1.3)).select(float(1), float(0));
      const s: Expr = float(0.34).div(r);
      let np: Expr = vec3(q.x, q.y.mul(mix(1, 0.6, uc)).add(ball2.y.mul(tNow)), q.z).mul(s);
      np = np.add(S.curl3(np.mul(0.4).add(vec3(0, tNow.mul(0.1), ball2.w))).mul(0.3)).add(ball2.w);
      const n1 = S.noise3(np);
      const n2 = S.noise3(np.mul(1.9).add(vec3(0.37, s.mul(tNow).mul(0.5), 0.11)));
      const detail = float(1).sub(sstep(0.35, 0.9, dt.div(r)));
      const d = d0.add(n1.sub(0.5).mul(2).mul(amp)).add(n2.sub(0.5).mul(0.7).mul(amp).mul(detail)).sub(r.mul(0.3).mul(uc));
      const tail = float(1).sub(sstep(0.8, 1.25, u));
      const body = sstep(0, r.mul(0.5), d).mul(tail);
      const cell = mix(0.5, S.noise3v(np.mul(1.5).add(vec3(0, s.mul(tNow).mul(0.35), 0))).b, detail);
      const fold = float(1).sub(cell);
      const heat = clamp(pow(clamp(d.div(r), 0, 1), 1.15).mul(1.9).mul(float(1).sub(uc.mul(0.55))).add(n2.sub(0.5).mul(0.2)).add(cell.sub(0.5).mul(0.45)), 0, 1);
      const temp = mix(760, ball.y.mul(1.45), heat);
      const sf = body.mul(cell.mul(cell).mul(4).add(1)).div(r).mul(inside);
      const soot = sstep(r.mul(-0.3), r.mul(0.2), d)
        .mul(float(1).sub(sstep(0, 0.45, heat)))
        .mul(max(sstep(0.42, 0.75, n2), fold.mul(fold).mul(0.7)))
        .mul(sstep(-0.25, 0.7, u))
        .mul(tail);
      const ss = soot.mul(ball2.z).mul(8).div(r).mul(inside);
      const sigma = sf.add(ss);
      return { sigma, emission: sf.mul(fireL(temp, ball.y)).mul(tint).mul(ball.z), albedo: vec3(0.02, 0.018, 0.016).mul(ss.div(max(sigma, 1e-4))) };
    },
  });
  v.visible = false;
  v.g = 0.35;
  return { v, ball, ball2, pos, tint, rot };
}

// --- heat haze (fire_haze.wesl) ------------------------------------------------------------------

interface Haze {
  mesh: THREE.Mesh;
  a: Expr;
  b: Expr;
}

function makeHaze(fx: Fx, i: number): Haze {
  const S = fx.shared;
  const a = uniform(new THREE.Vector4());
  const b = uniform(new THREE.Vector4());
  const m = new THREE.MeshBasicNodeMaterial();
  const x = uv().x.mul(2).sub(1);
  const h = uv().y;
  const mask = float(1).sub(x.mul(x)).mul(sstep(0, 0.08, h)).mul(float(1).sub(sstep(0.5, 1, h)));
  const w = positionWorld;
  const np = vec3(w.x.mul(0.8), w.y.mul(0.28).sub(S.time.mul(0.9)), w.z.mul(0.8));
  const n = vec2(S.noise3(np), S.noise3(np.zxy.mul(1.3).add(0.37))).sub(0.5);
  // about as far as the original's apparent displacement at a few metres
  const off = n.mul(b.y.mul(mask).mul(mask)).mul(0.25);
  const cover = clamp(mask.mul(4), 0, 1);
  m.colorNode = vec4(sceneColor(clamp(screenUV.add(vec2(off.x, off.y.negate())), 0, 1)).mul(cover), cover);
  m.side = THREE.DoubleSide;
  premultipliedBlend(m);
  const mesh = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), m);
  mesh.name = `Fire haze ${i + 1}`;
  mesh.frustumCulled = false;
  mesh.visible = false;
  mesh.renderOrder = 900;
  fx.scene.add(mesh);
  return { mesh, a, b };
}

// --- the spell ------------------------------------------------------------------------------------

class Kit {
  lick: Emitter;
  flame: Emitter;
  muzzle: Emitter;
  pillar: Emitter;
  blast: Emitter;
  ember: Emitter;
  spark: Emitter;
  smoke: Emitter;
  dust: Emitter;
  debris: Emitter;
  groundFlame: Emitter;

  constructor(pool: ParticlePool) {
    const k = (name: string) => pool.kind(`fire.${name}`) ?? 0;
    this.lick = new Emitter(k("flame"), "shell", 0.32, 0.9, 1.3);
    this.flame = new Emitter(k("flame"), "sphere", 0.2, 0.5, 0);
    this.muzzle = new Emitter(k("flame"), "cone", 0.15, 0.6, 7);
    this.muzzle.angle = 0.5;
    this.pillar = new Emitter(k("flame"), "disk", 1, 0.7, -0.6);
    this.blast = new Emitter(k("flame"), "sphere", 0.6, 2.2, 5);
    this.blast.lifeScale = 2.6;
    this.ember = new Emitter(k("ember"), "sphere", 0.25, 1.2, 0);
    this.spark = new Emitter(k("spark"), "sphere", 0.3, 8, 4);
    this.smoke = new Emitter(k("smoke"), "sphere", 0.5, 0.6, 0);
    this.dust = new Emitter(k("dust"), "ring", 0.8, 0.3, 7);
    this.debris = new Emitter(k("debris"), "sphere", 0.4, 4, 6);
    this.groundFlame = new Emitter(k("flame"), "sphere", 0.15, 0.3, 0);
    this.groundFlame.lifeScale = 1.8;
    this.groundFlame.sizeScale = 1.4;
  }

  clone(): Kit {
    const k = Object.create(Kit.prototype) as Kit;
    for (const [key, value] of Object.entries(this)) (k as unknown as Record<string, Emitter>)[key] = (value as Emitter).clone();
    return k;
  }
}

export class Cast {
  kit: Kit | null = null;
  light: number | null = null;
  ball: Ball | null = null;
  readonly home = new THREE.Vector3();
  fluid: FluidDomain | null = null;
  trail: Trail | null = null;
  vortex: (Force & { type: "vortex" }) | null = null;
  vortexSlot: number | null = null;
  haze: Haze | null = null;
  age = 0;
  nextSplat = 0;
  ground = 0;
  flash = 0;
}

const _a = new THREE.Vector3();
const _b = new THREE.Vector3();
const _p = new THREE.Vector3();
const _m4 = new THREE.Matrix4();
const _q = new THREE.Quaternion();
const Y = new THREE.Vector3(0, 1, 0);
const DOWN = new THREE.Vector3(0, -1, 0);

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const base = new Kit(fx.pool);
  const balls = [0, 1, 2].map((i) => makeBall(fx, i));
  const hazes = [0, 1, 2].map((i) => makeHaze(fx, i));

  const L = (fx: Fx, d: Cast): EffectLight | null => (d.light === null ? null : fx.lights.get(d.light));

  function retintAll(fx: Fx, l: Look): void {
    retint(fx.pool, "fire", HOT_KINDS, l.temperature, l.tint);
    const id = fx.pool.kind("fire.debris");
    if (id !== undefined) {
      const e = lightColor(l, l.temperature * 0.8);
      e.multiplyScalar(1 / Math.max(e.r, e.g, e.b, 1e-4));
      fx.pool.setColors(id, new THREE.Color("#2a2220"), e);
    }
  }

  function placeBall(b: Ball, l: Look, pos: THREE.Vector3, vel: THREE.Vector3, r: number, intensity: number, time: number, tail: number, flow: number, seed: number): void {
    const sp = vel.length();
    const dir = sp > 1e-4 ? _a.copy(vel).divideScalar(sp) : _a.copy(Y);
    const front = r * 1.45, back = tail + r * 0.35, ra = r * 1.5;
    b.v.quaternion.setFromUnitVectors(Y, dir);
    b.v.scale.set(ra, Math.max((front + back) * 0.5, ra), ra);
    b.v.position.copy(pos).addScaledVector(dir, (front - back) * 0.5);
    (b.ball.value as THREE.Vector4).set(r, l.temperature, intensity, time);
    (b.ball2.value as THREE.Vector4).set(tail, flow, l.soot, seed);
    (b.pos.value as THREE.Vector3).copy(pos);
    (b.tint.value as THREE.Vector3).set(l.tint.r, l.tint.g, l.tint.b);
    _q.copy(b.v.quaternion).invert();
    (b.rot.value as THREE.Matrix3).setFromMatrix4(_m4.makeRotationFromQuaternion(_q));
  }

  function setHaze(h: Haze, base: THREE.Vector3, halfWidth: number, height: number, strength: number): void {
    (h.a.value as THREE.Vector4).set(base.x, base.y, base.z, halfWidth);
    (h.b.value as THREE.Vector4).set(height, strength, 0, 0);
  }

  function placeHazes(camera: THREE.Vector3): void {
    for (const h of hazes) {
      if (!h.mesh.visible) continue;
      const a = h.a.value as THREE.Vector4, height = (h.b.value as THREE.Vector4).x;
      _p.set(camera.x - a.x, 0, camera.z - a.z);
      if (_p.lengthSq() < 1e-8) _p.set(0, 0, 1);
      h.mesh.position.set(a.x, a.y + height * 0.5, a.z);
      h.mesh.quaternion.setFromUnitVectors(_b.set(0, 0, 1), _p.normalize());
      h.mesh.scale.set(a.w, height * 0.5, 1);
    }
  }

  function splat(fx: Fx, x: number, z: number, radius: number, heat: number, char: number, pattern: string, seed: number, width = 0): void {
    fx.ground.splat({ x, z, radius, heat, char, pattern, seed, width });
  }

  function lookFluid(f: FluidDomain, l: Look): void {
    f.temperature = l.temperature;
    f.tint.copy(l.tint);
    f.emission = 6.5 * l.intensity;
    f.sootDensity = 3.2;
    f.flameDensity = 0.9;
    f.sootYield = 0.75 * l.soot;
    f.sootColor.setRGB(0.09, 0.085, 0.08);
  }

  function src(f: FluidDomain, pos: THREE.Vector3, radius: number, fuel: number, temp: number, soot: number, burst: boolean, noise: number, noiseScale: number, seed: number, vel: THREE.Vector3, radial: number, coupling: number): void {
    f.emit({ pos, radius, fuel, temp, soot, burst, noise, noiseScale, seed, vel, radial, coupling });
  }

  function flash(fx: Fx, d: Cast, amount: number): void {
    d.flash = Math.min(2, Math.max(d.flash, fx.reduced ? Math.min(amount, 0.15) : amount));
  }

  function groundFlames(fx: Fx, c: CastCtx, l: Look, d: Cast, kit: Kit, dt: number): void {
    const N = 12, reach = 3 * l.size, centre = c.form === "Fireball" ? c.pos : c.to;
    const hot: THREE.Vector3[] = [];
    for (let i = 0; i < N; i++) {
      const a = fx.rand() * Math.PI * 2, r = reach * Math.sqrt(fx.rand());
      const x = centre.x + Math.cos(a) * r, z = centre.z + Math.sin(a) * r;
      if (fx.ground.at(x, z)[0] > 0.35) hot.push(new THREE.Vector3(x, 0.05, z));
    }
    if (!hot.length) return;
    d.ground += 60 * (hot.length / N) * reach * reach * dt;
    while (d.ground >= 1) {
      d.ground -= 1;
      kit.groundFlame.pos.copy(hot[Math.floor(fx.rand() * hot.length) % hot.length]);
      kit.groundFlame.vel.set(0, 0.8, 0);
      fx.pool.burst(kit.groundFlame, 1);
    }
  }

  function explode(fx: Fx, c: CastCtx, l: Look, d: Cast, kit: Kit): void {
    const pos = c.pos, s = l.size;
    const f = (d.fluid = fx.fluid.acquire({ size: [8.5 * s, 10 * s, 8.5 * s] }));
    if (f) {
      f.position.set(pos.x, 0.5 * f.size.y - f.h, pos.z);
      lookFluid(f, l);
      Object.assign(f, {
        ignition: 0.25, burnRate: 2.6, heatPerFuel: 0.5, expansion: 1.2, cooling: 0.35, radiative: 0.5, sootYield: 0.7 * l.soot, sootDensity: 3.6, flameDensity: 3.5,
        sootDecay: 0.06, fuelDecay: 0.2, buoyancy: 8, sootWeight: 0.35, vorticity: 7, damping: 0.25, forceCoupling: 0.6,
        turbulence: 14, turbulenceFreq: 0.45 / s, sootCool: 0.9, detailFreq: 0.4 / s, detailErode: 0.3, detailHeat: 0.4, emptyBelow: 0.05,
      });
      f.detailCenter.copy(pos);
    } else {
      kit.blast.pos.copy(pos); kit.blast.radius = 0.6 * s; kit.blast.vel.set(0, 1.5, 0); kit.blast.sizeScale = 2.2 * s; fx.pool.burst(kit.blast, 300 * s);
      kit.smoke.pos.copy(pos).setY(pos.y + 0.8 * s); kit.smoke.radius = s; kit.smoke.vel.set(0, 0.6, 0); kit.smoke.sizeScale = 1.25 * s; fx.pool.burst(kit.smoke, 140 * l.smoke);
    }
    kit.spark.pos.copy(pos); kit.spark.vel.set(0, 1, 0); fx.pool.burst(kit.spark, 380 * l.embers);
    kit.debris.pos.copy(pos); kit.debris.vel.set(0, 3, 0); kit.debris.sizeScale = s; fx.pool.burst(kit.debris, 70 * s);
    kit.ember.pos.copy(pos); kit.ember.vel.set(0, 2, 0); fx.pool.burst(kit.ember, 160 * l.embers);
    kit.dust.pos.set(pos.x, 0.15, pos.z); kit.dust.sizeScale = 0.8 * s; fx.pool.burst(kit.dust, 45 * s);
    fx.shocks.spawn({ pos: pos.clone(), radius0: 0.3, radius1: 7 * s, duration: 0.5, thickness: 0.8, distortion: 0.035 * l.haze, intensity: 0, ground: false });
    splat(fx, pos.x, pos.z, 2.6 * s * l.scorch, 0.45, 0.9, "noise", c.seed);
    fx.impacts.add("scorch", pos.clone(), 3.2 * s, 0.6, 9, lightColor(l, l.temperature));
    const li = L(fx, d);
    if (li) { li.intensity = 60 * l.intensity; li.range = 16 * s; li.pos.copy(pos).setY(pos.y + 0.6); }
    d.haze = hazes.find((h) => !h.mesh.visible) ?? null;
    if (d.haze) d.haze.mesh.visible = true;
    flash(fx, d, 0.2 * l.intensity);
    fx.shake += 0.5;
    if (!fx.reduced) { fx.kick.addPunch(3, 0.08); fx.hitstop(0.05); }
    for (const t of fx.targets) {
      const dist = Math.hypot(t.pos.x - pos.x, t.pos.z - pos.z);
      if (dist < 3 * s) fx.mark(t.object, (st) => (st.burn = Math.max(st.burn, 1 - dist / (3 * s) + 0.3)));
    }
  }

  function updateExplosion(fx: Fx, c: CastCtx, l: Look, d: Cast, kit: Kit, dt: number, flick: number): void {
    const a = (d.age += dt), s = l.size, pos = c.pos, sd = (c.seed % 97) * 0.37;
    let heat = 3 * Math.exp(-a * 1.5);
    const f = d.fluid;
    if (f) {
      if (a <= dt + 1e-4) {
        src(f, pos, 1.3 * s, 2.0, 1.05, 0.05, true, 0.85, 2.2 / s, sd, _p.set(0, 0, 0), 7 * s, 400);
        for (let i = 0; i < 3; i++) {
          const ang = sd * 3 + i * 2.1, r = 0.75 * s;
          _b.set(Math.cos(ang) * r, (i - 1) * 0.35 * s, Math.sin(ang) * r);
          src(f, _a.set(pos.x + _b.x, Math.max(pos.y + _b.y, 0.45 * s), pos.z + _b.z), 0.85 * s, 1.8, 1.0, 0.05, true, 0.8, 2.6 / s, sd + i * 1.7, _p.set(_b.x * 5.5, _b.y * 5.5 + 1.5, _b.z * 5.5), 3 * s, 200);
          const r2 = 1.55 * s, a2 = ang + 1.05;
          _b.set(Math.cos(a2) * r2, (1 - i) * 0.45 * s + 0.35 * s, Math.sin(a2) * r2);
          src(f, _a.set(pos.x + _b.x, Math.max(pos.y + _b.y, 0.4 * s), pos.z + _b.z), 0.55 * s, 0.6, 0.45, 0.7, true, 0.9, 3 / s, sd + 4 + i * 2.3, _p.set(_b.x * 3, _b.y * 3 + 1, _b.z * 3), 1.5 * s, 200);
        }
      } else if (a < 0.16) {
        src(f, pos, 0.8 * s, 9, 0.8, 0, false, 0.5, 1.4 / s, sd + 5, _p.set(0, 1, 0), 5 * s, 30);
      }
      f.sootErode = 1.6 * smooth(1.5, 4.4, a);
      f.emission = (3.6 + 4 * Math.exp(-a / 0.18)) * l.intensity;
      const grow = 1 - Math.exp(-a / 0.45);
      f.detailCenter.set(pos.x, pos.y + 1.1 * s * Math.min(a, 3), pos.z);
      f.detailFreq = 0.4 / (s * (0.75 + 0.75 * grow));
      heat = f.heat;
      if (a > 5.2) { f.release(); d.fluid = null; }
    }
    if (d.haze) {
      d.haze.mesh.visible = a < 3.5;
      setHaze(d.haze, _a.set(pos.x, Math.max(0, pos.y - 0.5), pos.z), 2.6 * s, 6 * s, 0.07 * l.haze * Math.min(1, heat / 2));
    }
    if (!d.fluid && c.phase === "linger" && c.t < 2) {
      kit.smoke.pos.set(pos.x, pos.y + 2.4 * s + 1.2 * c.t, pos.z); kit.smoke.radius = 0.9 * s; kit.smoke.vel.set(0, 1.2, 0); kit.smoke.sizeScale = 1.4 * s; fx.pool.rate(kit.smoke, 4 * l.smoke, dt);
    }
    const li = L(fx, d);
    if (li) {
      li.pos.set(pos.x, pos.y + 0.6 + Math.min(2.5 * s, a * 1.4 * s), pos.z);
      li.intensity = Math.min(70, 16 * heat) * l.intensity * (0.85 + 0.15 * flick);
      li.range = 16 * s;
    }
  }

  function erupt(fx: Fx, c: CastCtx, l: Look, d: Cast, kit: Kit): void {
    const x = c.to.x, z = c.to.z, s = l.size, H = 8.5 * s * l.height;
    const f = (d.fluid = fx.fluid.acquire({ size: [4.2 * s, H, 4.2 * s], res: Math.round(fx.fluid.res * 1.25) }));
    if (f) {
      f.position.set(x, 0.5 * f.size.y - f.h, z);
      lookFluid(f, l);
      Object.assign(f, {
        ignition: 0.2, burnRate: 4.5, heatPerFuel: 0.85, expansion: 0.15, cooling: 1.0, radiative: 0.6,
        sootDecay: 0.18, fuelDecay: 0.6, buoyancy: 6.5, sootWeight: 0.25, vorticity: 9, damping: 0.2, forceCoupling: 0.15,
        turbulence: 9, turbulenceFreq: 0.6 / s, sootCool: 1, detailFreq: 0.55 / s, detailErode: 0.25, detailHeat: 0.35,
      });
      f.sootYield = 0.45 * l.soot;
      f.detailCenter.set(x, 0, z);
      src(f, _a.set(x, 0.6 * s, z), 0.8 * s, 2.0, 1.0, 0.05, true, 0.85, 2.4 / s, (c.seed % 83) * 0.41 + 7, _p.set(0, 11 * s, 0), 0, 300);
    } else {
      kit.pillar.pos.set(x, 0.1, z); kit.pillar.radius = 0.95 * s; kit.pillar.vel.set(0, 3.5, 0); kit.pillar.sizeScale = 1.3 * s; fx.pool.burst(kit.pillar, 300 * s);
    }
    d.haze = hazes.find((h) => !h.mesh.visible) ?? null;
    if (d.haze) d.haze.mesh.visible = true;
    d.vortex = { type: "vortex", pos: new THREE.Vector3(x, 0, z), axis: new THREE.Vector3(0, 1, 0), radius: 0.9 * s, circulation: 9 * s, lift: 5, inflow: 1.2, height: 7 * s * l.height };
    d.vortexSlot = fx.pool.addForce(d.vortex);
    splat(fx, x, z, 2.4 * s, 0.5 * l.scorch, 0.7, "noise", c.seed);
    splat(fx, x, z, 2.1 * s, 0.25 * l.scorch, 1.1 * l.scorch, "ring", c.seed + 1, 0.45 * s);
    fx.impacts.add("scorch", new THREE.Vector3(x, 0.8, z), 2.6 * s, 0.6, 8, lightColor(l, l.temperature));
    kit.spark.pos.set(x, 0.4, z); kit.spark.vel.set(0, 4, 0); fx.pool.burst(kit.spark, 260 * l.embers);
    kit.dust.pos.set(x, 0.15, z); kit.dust.sizeScale = s; fx.pool.burst(kit.dust, 70 * s);
    fx.shocks.spawn({ pos: new THREE.Vector3(x, 0, z), radius0: 0.5, radius1: 6 * s, duration: 0.6, thickness: 0.7, distortion: 0.03 * l.haze, intensity: 0, ground: true });
    const li = L(fx, d);
    if (li) { li.range = 12 * s; li.shadows = true; li.end = new THREE.Vector3(x, 0.6, z); }
    flash(fx, d, 0.12 * l.intensity);
    fx.shake += 0.35;
  }

  function updateInferno(fx: Fx, c: CastCtx, l: Look, d: Cast, kit: Kit, dt: number, flick: number): void {
    const a = (d.age += dt), x = c.to.x, z = c.to.z, s = l.size, sd = (c.seed % 83) * 0.41;
    const burn = c.durations.sustain, die = smooth(burn, burn + 1.3, a), on = 1 - die;
    const R = 0.95 * s;
    let heat = 4 * on;
    const f = d.fluid;
    if (f) {
      if (a < 0.3) {
        const k = 1 - a / 0.3;
        src(f, _a.set(x, 0.4, z), 0.75 * R, 10 * k, k, 0, false, 0.8, 2 / s, sd + 5 + a, _p.set(0, 11 * s, 0), 0, 25);
      }
      f.detailCenter.set(x, 2.2 * s * a, z);
      if (on > 0.02) {
        const ramp = smooth(0.05, 0.75, a) * on;
        src(f, _a.set(x, 0.2, z), 1.25 * R * (0.45 + 0.55 * ramp), 1.3 * ramp, 0.55 * ramp, 0, true, 0.85, 1.6 / s, sd, _p.set(0, 2.2, 0), -0.6, 6);
        src(f, _a.set(x, 0.35, z), 0.65 * R, 1.6 * ramp, 0.8 * ramp, 0, true, 0.5, 2.2 / s, sd + 3, _p.set(0, 4.5, 0), 0, 10);
      }
      f.sootDecay = 0.18 + 0.6 * smooth(burn + 1.5, burn + 4, a);
      f.emission = 6.5 * l.intensity;
      heat = f.heat;
      if (a > burn + 4.6) { f.release(); d.fluid = null; }
    }
    const H = Math.max(0.6, 6 * s * l.height * Math.min(1, heat / 6));
    if (d.haze) {
      d.haze.mesh.visible = a < burn + 2.2;
      setHaze(d.haze, _a.set(x, 0, z), 2.2 * s, H * 1.6 + 2, 0.09 * l.haze * (1 - 0.7 * die));
    }
    if (on > 0.01) {
      kit.ember.pos.set(x, 0.5, z); kit.ember.radius = R; kit.ember.vel.set(0, 2, 0); fx.pool.rate(kit.ember, 260 * l.embers * on, dt);
      if (Math.floor(a * 4) !== Math.floor((a - dt) * 4)) splat(fx, x, z, 2 * s, 0.25 * l.scorch, 0.15, "noise", c.seed + a);
      for (const t of fx.targets) if (Math.hypot(t.pos.x - x, t.pos.z - z) < 1.6 * s) fx.mark(t.object, (st) => (st.burn = Math.max(st.burn, 0.9)));
    }
    if (d.vortex) d.vortex.height = 7 * s * l.height * on;
    const li = L(fx, d);
    if (li) {
      li.pos.set(x, 0.3, z);
      li.end = new THREE.Vector3(x, Math.max(0.6, H * 0.6), z);
      const after = c.phase === "linger" ? 3 * l.intensity * Math.max(0, 1 - c.t / c.durations.linger) * die : 0;
      li.intensity = Math.min(40, 5 * heat) * l.intensity * (0.8 + 0.2 * flick) + after;
    }
  }

  function release(fx: Fx, d: Cast): void {
    if (d.light !== null) fx.lights.release(d.light);
    d.light = null;
    if (d.vortexSlot !== null) fx.pool.removeForce(d.vortexSlot);
    d.vortexSlot = null;
    d.vortex = null;
    d.trail?.release();
    d.trail = null;
    d.fluid?.release();
    d.fluid = null;
    if (d.ball) d.ball.v.visible = false;
    d.ball = null;
    if (d.haze) d.haze.mesh.visible = false;
    d.haze = null;
  }

  return {
    newCast: () => new Cast(),

    // Fireball flies like any projectile; Inferno erupts at the target with no flight.
    travel(_s, fx, c, _d, dt) {
      if (c.form === "Inferno") {
        c.pos.copy(c.to);
        return true;
      }
      c.pos.addScaledVector(c.vel, dt);
      c.travelled += c.vel.length() * dt;
      const r = 0.35;
      const struck = c.travelled > 1 && (c.pos.y < r || fx.targets.some((t) => Math.hypot(c.pos.x - t.pos.x, c.pos.z - t.pos.z) < 0.35 + r && c.pos.y > t.pos.y - r && c.pos.y < t.top + r));
      const passed = _p.subVectors(c.to, c.pos).dot(c.dir) <= 0;
      const late = c.t > c.durations.sustain;
      if (passed && !late) c.pos.copy(c.to);
      return struck || passed || late;
    },

    phase(s, fx, c, d, p: Phase) {
      const l = look(s);
      retintAll(fx, l);
      if (p === "charge") {
        release(fx, d);
        d.kit = base.clone();
        d.light = fx.lights.acquire();
        const li = L(fx, d);
        if (li) { li.range = 9; li.intensity = 0; li.shadows = true; lightColor(l, l.temperature, li.color); }
        d.ball = c.form === "Fireball" ? (balls.find((b) => !b.v.visible) ?? null) : null;
        d.home.copy(c.from).addScaledVector(c.dir, 0.6 * l.size).setY(c.from.y + 0.12 * l.size);
        if (d.ball) { d.ball.v.visible = true; placeBall(d.ball, l, d.home, DOWN, 0.01, 0, 0, 0.02, 2, c.seed % 89); }
        d.age = 0; d.nextSplat = 0; d.ground = 0; d.flash = 0;
      } else if (p === "release") {
        fx.shake += 0.12;
        if (c.form === "Fireball") {
          c.pos.copy(d.home);
          d.trail = fx.trails.acquire();
          const t = d.trail;
          if (t) { t.width = 0.09 * l.size; t.intensity = 2.5 * l.intensity; t.glow = 3; t.glowIntensity = 0.22; t.fadeTime = 0.14; t.distortion = 0.1 * l.haze; lightColor(l, l.temperature * 1.15, t.color); }
          const k = d.kit ?? base;
          k.muzzle.pos.copy(c.pos); k.muzzle.axis.copy(c.dir); k.muzzle.vel.copy(c.dir).multiplyScalar(3); k.muzzle.sizeScale = l.size; fx.pool.burst(k.muzzle, 70 * l.size);
        }
      } else if (p === "impact") {
        if (d.ball) d.ball.v.visible = false;
        d.ball = null;
        d.trail?.release();
        d.trail = null;
        const k = d.kit ?? (d.kit = base.clone());
        if (c.form === "Fireball") explode(fx, c, l, d, k);
        else erupt(fx, c, l, d, k);
      } else if (p === "done") release(fx, d);
    },

    update(s, fx, c, d, dt) {
      const l = look(s);
      const kit = d.kit ?? (d.kit = base.clone());
      const flick = 0.8 + 0.2 * Math.sin(c.age * 31 + c.seed) * Math.sin(c.age * 13.7) + 0.06 * Math.sin(c.age * 71);
      if (c.phase === "charge") {
        const k = c.t / c.durations.charge, at = c.form === "Fireball" ? d.home : c.pos;
        if (d.ball) {
          const e = smooth(0, 0.8, k);
          placeBall(d.ball, l, at, DOWN, 0.4 * l.size * (0.15 + 0.85 * e), 6 * l.intensity * (0.4 + 0.6 * e), c.age, 0.42 * l.size * (0.5 + e), 2.8, c.seed % 89);
        }
        kit.flame.pos.copy(at); kit.flame.vel.set(0, 0.6, 0); kit.flame.sizeScale = l.size * 0.5; fx.pool.rate(kit.flame, 140 * l.size, dt);
        const ang = c.age * 9;
        kit.ember.pos.copy(at).addScaledVector(_a.set(Math.sin(ang), 0.3, Math.cos(ang)), 0.9);
        kit.ember.vel.subVectors(at, kit.ember.pos).multiplyScalar(2.5).addScaledVector(_a.set(Math.cos(ang), 0, -Math.sin(ang)), 2);
        fx.pool.rate(kit.ember, 180 * l.embers, dt);
        const li = L(fx, d);
        if (li) { li.pos.copy(at); li.intensity = 14 * k * flick * l.intensity; }
        if (c.form === "Inferno") {
          if (c.t >= d.nextSplat) { d.nextSplat = c.t + 0.15; splat(fx, c.to.x, c.to.z, 1.7 * l.size * (0.6 + 0.4 * k), 0.3 * l.scorch, 0.2, "ring", c.seed + c.t, 0.35 * l.size); }
          kit.ember.pos.set(c.to.x, 0.15, c.to.z); kit.ember.vel.set(0, 1.5, 0); fx.pool.rate(kit.ember, 90 * l.embers * k, dt);
        }
      } else if (c.phase === "travel") {
        const R = 0.4 * l.size, sp = c.vel.length();
        if (d.ball) placeBall(d.ball, l, c.pos, c.vel, R, 4.5 * l.intensity, c.age, R * 2.8, 3 + 0.4 * sp, c.seed % 89);
        kit.lick.pos.copy(c.pos); kit.lick.radius = 0.8 * R; kit.lick.vel.copy(c.vel).multiplyScalar(0.42); kit.lick.sizeScale = l.size; fx.pool.rate(kit.lick, 1600 * l.size, dt);
        kit.smoke.pos.copy(c.pos).addScaledVector(c.dir, -1.2 * R); kit.smoke.radius = 0.3 * l.size; kit.smoke.vel.set(0, 0.7, 0).addScaledVector(c.vel, 0.04); kit.smoke.sizeScale = 0.6 * l.size; fx.pool.rate(kit.smoke, 75 * l.smoke, dt);
        kit.ember.pos.copy(c.pos); kit.ember.vel.copy(c.vel).multiplyScalar(0.2); fx.pool.rate(kit.ember, 200 * l.embers, dt);
        d.trail?.push(c.pos);
        const li = L(fx, d);
        if (li) { li.pos.copy(c.pos); li.intensity = 18 * flick * l.intensity; }
      } else if (c.form === "Fireball") updateExplosion(fx, c, l, d, kit, dt, flick);
      else updateInferno(fx, c, l, d, kit, dt, flick);
      if (c.phase === "impact" || c.phase === "linger") groundFlames(fx, c, l, d, kit, dt);
      placeHazes(fx.camera);
      d.flash *= Math.exp(-dt * 7);
      fx.kick.level += d.flash;
    },
  };
}
