// Starfall for three.js games, arcane's hero spell (after Ultra Elements' arcane/starfall.js; the Z3D
// engine's version is the pack's spells/starfall.rs).
//
// A pocket of night opens over the target: a raymarched lens of dark nebula whose spiral arms unfurl
// and turn, sprinkled with twinkling stars, while an arcane circle draws itself on the floor. Then
// stars ignite inside it and streak down in parallel: spiked heads, white-hot glittering trains and
// soft glow trains, each carrying a light. They land in starburst flares, stardust and shock rings;
// the last and largest strikes the target as a nova (flash, punch, hitstop, a push on particles).

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import { shapeMaterial, type Expr } from "../fx";
import { Emitter } from "../pool";
import type { Sigil } from "../sigils";
import type { CastCtx, Fx, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import type { Ribbon } from "../trails";
import type { Volume } from "../volumes";
import { hash11, pixelWorld, Pops, sceneDist, SpriteSlots, type Sprite } from "./arcane";

const {
  abs, atan, cameraProjectionMatrix, cameraViewMatrix, clamp, cos, Discard, dot, exp, float, floor, fract, If, length, log, max, mix, pow, select, sin,
  smoothstep, sqrt, step, uniform, varying, vec2, vec3, vec4,
} = TSL as Expr;

const TAU = Math.PI * 2;
const MAX_STARS = 25, MAX_SKY = 150, MAX_TRAILS = 32, SLOTS = 3;
const UP = new THREE.Vector3(0, 1, 0);
const sstep = THREE.MathUtils.smoothstep;

interface P {
  stars: number; radius: number; duration: number; height: number; angle: number; speed: number; trail: number; size: number; sparkles: number;
  intensity: number; sky: number; night: number; color: THREE.Color; core: THREE.Color; glow: THREE.Color;
}

function read(s: Table): P {
  return {
    stars: Math.max(1, Math.min(MAX_STARS - 1, Math.round(number(s, "stars", 18)))), radius: number(s, "radius", 3.2), duration: number(s, "duration", 1.6),
    height: number(s, "height", 8.5), angle: number(s, "angle", 26), speed: number(s, "speed", 30), trail: number(s, "trail", 6), size: number(s, "size", 1),
    sparkles: number(s, "sparkles", 1), intensity: number(s, "intensity", 1), sky: number(s, "sky", 1), night: number(s, "night", 1),
    color: colour(s, "color", "#ff4fd8"), core: colour(s, "core", "#fff1fc"), glow: colour(s, "glow", "#7a3dff"),
  };
}

// Star heads, impact flares (sky = false) and canopy stars (sky = true).
function spriteMaterial(shared: Fx["shared"], sky: boolean): (a: Expr, b: Expr, v: Expr, corner: Expr) => THREE.Material {
  return (a, b, _v, corner) => {
    const vp = cameraViewMatrix.mul(vec4(a.xyz, 1));
    const viewZ = max(vp.z.negate(), 0.05);
    const s = max(a.w, pixelWorld(viewZ).mul(sky ? 3 : 6));
    const aa = a.w.div(s);
    const rot = sky ? float(0) : select(b.w.lessThan(1), b.w.sub(0.5).mul(0.5), float(0));
    const cs = vec2(cos(rot), sin(rot));
    const qv = vec2(cs.x.mul(corner.x).sub(cs.y.mul(corner.y)), cs.y.mul(corner.x).add(cs.x.mul(corner.y)));
    const clip = cameraProjectionMatrix.mul(vec4(vp.xy.add(corner.xy.mul(s)), vp.z, 1));
    const m = shapeMaterial("add", vec4(0));
    m.vertexNode = select(a.w.greaterThan(0), clip, vec4(2, 2, 2, 1));
    const q = varying(qv);
    const col = varying(sky ? b.rgb.mul(aa).mul(aa) : b.rgb.mul(aa).mul(aa).mul(smoothstep(0.2, 0.8, viewZ)));
    const t = varying(b.w);
    const r2 = dot(q, q);
    const spikes = (qq: Expr, w: number, p: number): Expr => {
      const ab = abs(qq);
      return exp(ab.y.mul(-w)).mul(pow(max(float(1).sub(ab.x), 0), p)).add(exp(ab.x.mul(-w)).mul(pow(max(float(1).sub(ab.y), 0), p)));
    };
    let out: Expr;
    if (sky) {
      const ab = abs(q);
      const sp = exp(ab.y.mul(-16)).mul(pow(max(float(1).sub(ab.x), 0), 3)).add(exp(ab.x.mul(-16)).mul(pow(max(float(1).sub(ab.y), 0), 3)));
      const e = float(1).sub(r2);
      out = col.mul(exp(r2.mul(-30)).mul(1.5).add(sp.mul(0.4))).mul(e).mul(e);
    } else {
      const white = vec3(max(col.r, max(col.g, col.b)));
      const dq = vec2(q.x.mul(0.7071).sub(q.y.mul(0.7071)), q.x.mul(0.7071).add(q.y.mul(0.7071)));
      // falling star
      const core = exp(r2.mul(-900)), inner = exp(r2.mul(-110));
      const halo = exp(r2.mul(-16)).mul(0.3).add(exp(sqrt(r2).mul(-7)).mul(0.1));
      const sp = spikes(q, 150, 3).add(spikes(dq.mul(1.9), 170, 4).mul(0.4));
      const star = white.mul(core.mul(3).add(inner.mul(0.7))).add(col.mul(inner.add(halo).add(sp.mul(0.7))));
      // impact flare
      const x = clamp(t.sub(1), 0, 1), f = float(1).sub(x), r = sqrt(r2);
      const y = r.sub(0.06).sub(x.mul(0.8)).div(x.mul(0.07).add(0.02));
      const ring = exp(y.mul(y).negate()).mul(f).mul(f);
      const fl = exp(r2.mul(x.mul(260).add(40)).negate()).mul(f).mul(f).mul(f);
      const L = f.mul(0.7).add(0.3);
      const sp2 = spikes(q.div(L), 130, 2.5).add(spikes(dq.mul(1.6).div(L), 150, 3.5).mul(0.45)).mul(f).mul(f);
      const flare = white.mul(fl).mul(2.5).add(col.mul(ring.mul(1.3).add(fl.mul(2)).add(sp2.mul(0.9)).add(exp(r2.mul(-6)).mul(0.12).mul(f))));
      const edge = float(1).sub(r2);
      out = select(t.lessThan(1), star, flare).mul(edge).mul(edge);
    }
    m.colorNode = TSL.Fn(() => {
      If(r2.greaterThanEqual(1), () => {
        Discard();
      });
      return vec4(shared.emit(out), 1);
    })();
    return m;
  };
}

interface Star {
  at: number; s: THREE.Vector3; pos: THREE.Vector3; dir: THREE.Vector3; len: number; dist: number; v: number; size: number;
  state: 0 | 1 | 2 | 3; age: number; train: number; core: Ribbon | null; glow: Ribbon | null; finale: boolean; ph: number;
}
interface Slot { light: number | null; star: Star | null; flash: number; follow: number }
interface Emitters { spark: Emitter | null; glitter: Emitter | null; gather: Emitter | null; rise: Emitter | null; dust: Emitter | null; wisp: Emitter | null; smoke: Emitter | null; ejecta: Emitter | null; puff: Emitter | null }

export class Cast {
  on = false;
  em: Emitters | null = null;
  centre = new THREE.Vector3();
  sky = new THREE.Vector3();
  fall = new THREE.Vector3();
  tilt = new THREE.Vector3();
  q = new THREE.Quaternion();
  R = 3; Rc = 4; Hc = 1.3;
  n = 0; launched = 0; landed = 0;
  bt = 0; grow = 0; dis = 0; spin = 0; pulse = 0; sky01 = 0; time = 0; kick = 0;
  vol: CanopySlot | null = null;
  sigil: Sigil | null = null;
  light: number | null = null;
  push: number | null = null;
  pushT = 0;
  pushAt = new THREE.Vector3();
  skyStars = new Float32Array(MAX_SKY * 4);
  stars: Star[] = [];
  slots: Slot[] = Array.from({ length: SLOTS }, () => ({ light: null, star: null, flash: 0, follow: 0 }));
  pops = new Pops();
  sprite: number | null = null;
  skySprite: number | null = null;
}

interface CanopySlot {
  vol: Volume;
  busy: boolean;
  u: { sky: Expr; sky2: Expr; sky3: Expr; core: Expr; color: Expr; glow: Expr; scale: Expr };
}

const _a = new THREE.Vector3(), _b = new THREE.Vector3();

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const shared = fx.shared;
  // the canopies: a lens of night sky (two casts at once)
  const canopies: CanopySlot[] = [0, 1].map((i) => {
    const u = {
      sky: uniform(new THREE.Vector4()), sky2: uniform(new THREE.Vector4(3, 2.2, 0.3, 0)), sky3: uniform(new THREE.Vector4()),
      core: uniform(new THREE.Vector3()), color: uniform(new THREE.Vector3()), glow: uniform(new THREE.Vector3()),
      scale: uniform(new THREE.Vector3(1, 1, 1)),
    };
    const volScale = u.scale;
    const vol = fx.volumes.add({
      name: `Starfall canopy ${i}`, shape: "sphere", maxSteps: 12,
      sample: (_pw: Expr, pl: Expr) => {
        const e2 = dot(pl, pl);
        const r = length(pl.xz), y = pl.y;
        const reveal = float(1).sub(smoothstep(u.sky.x.mul(1.25).sub(0.35), u.sky.x.mul(1.25), r));
        const spin = u.sky.w.mul(float(0.75).div(r.add(0.35)).add(0.45));
        const c = cos(spin), s = sin(spin);
        const q = vec2(c.mul(pl.x).add(s.mul(pl.z)), s.negate().mul(pl.x).add(c.mul(pl.z)));
        const arms = cos(atan(q.y, q.x).mul(u.sky2.x).add(log(max(r, 0.03)).mul(u.sky2.y))).mul(0.5).add(0.5);
        const np = vec3(q.mul(volScale.x).mul(0.085), y.mul(volScale.y).mul(0.08)).add(u.sky2.w);
        const n1 = shared.noise3(np), n2 = shared.noise3(np.mul(2.7).add(0.31));
        const n = n1.mul(0.65).add(n2.mul(0.35));
        const body = float(1).sub(smoothstep(0.78, 1.0, sqrt(e2).add(n.sub(0.5).mul(0.45))));
        const keep = smoothstep(u.sky.y.mul(1.3).sub(0.25), u.sky.y.mul(1.3), n.add(float(1).sub(r).mul(0.3)));
        const d = body.mul(reveal).mul(keep).mul(step(e2, 1)).max(0);
        const sigma = u.sky2.z.mul(d).mul(n.mul(0.6).add(0.6));
        const lane = arms.mul(n.mul(1.2).add(0.25));
        const grain = shared.noise3(np.mul(7.3).add(1.7));
        const wisp = smoothstep(0.55, 1.0, lane).add(smoothstep(0.3, 0.9, lane).mul(0.15)).mul(grain.mul(grain).mul(1.1).add(0.35));
        const core = exp(r.mul(r).mul(-22)).mul(exp(y.mul(y).mul(-4)));
        const col = mix(vec3(0.62, 0.68, 0.95), mix(u.glow, u.color, smoothstep(0.6, 1.2, lane)), 0.4);
        const rim = body.mul(float(1).sub(body)).mul(4).mul(reveal);
        const emission = vec3(0.004, 0.006, 0.02).add(col.mul(wisp).mul(0.42).mul(float(1).sub(smoothstep(0.1, 1.0, r)).mul(0.7).add(0.3)))
          .add(mix(u.core, vec3(1.0, 0.9, 0.75), 0.5).mul(core).mul(0.7)).mul(d)
          .add(mix(u.glow, u.color, 0.5).mul(rim).mul(0.1)).mul(u.sky.z).mul(u.sky3.x.mul(1.2).add(1));
        return { sigma, albedo: vec3(0), emission };
      },
    });
    vol.visible = false;
    return { vol, busy: false, u };
  });
  // the trains: white-hot cores and soft glows
  const tc = { core: uniform(new THREE.Vector3()), color: uniform(new THREE.Vector3()), glow: uniform(new THREE.Vector3()) };
  const path = (t: Expr, r: { p0: Expr; p1: Expr }) => vec4(mix(r.p0.xyz, r.p1.xyz, t), r.p0.w.mul(pow(max(float(1).sub(t), 0), 1.1)));
  const cores = fx.trails.ribbons({
    name: "Starfall trains", max: MAX_TRAILS, segments: 16, path,
    emission: (r) => {
      const t = r.uv.x, y = r.uv.y, s = t.mul(r.p2.y);
      const c = mix(mix(tc.core, tc.color, smoothstep(0.02, 0.3, t)), tc.glow, smoothstep(0.4, 1.0, t));
      const core = exp(y.mul(y).mul(-9)), soft = exp(y.mul(y).mul(-2.2)).mul(0.3);
      const fall = pow(max(float(1).sub(t), 0), 2.4).add(exp(t.mul(-30)).mul(0.25));
      const g = s.mul(6).add(r.p2.x), cell = floor(g);
      const on = step(0.76, hash11(cell.mul(1.37).add(floor(shared.time.mul(18).add(hash11(cell.add(3.1)).mul(9))))));
      const gx = fract(g).sub(0.5).mul(3);
      const sp = on.mul(exp(gx.mul(gx).negate())).mul(exp(y.mul(y).mul(-3))).mul(float(1).sub(t));
      return r.color.mul(c.mul(core.add(soft)).mul(fall).add(tc.core.mul(sp).mul(1.6))).mul(r.aa);
    },
  });
  const glows = fx.trails.ribbons({
    name: "Starfall train glows", max: MAX_TRAILS, segments: 12, path,
    emission: (r) => {
      const t = r.uv.x, y = r.uv.y;
      const c = mix(tc.color, tc.glow, smoothstep(0.05, 0.8, t));
      const g = max(exp(y.mul(y).mul(-3.5)).sub(0.03), 0);
      const k = float(1).sub(t);
      return r.color.mul(c).mul(g).mul(k).mul(k).mul(k).mul(r.aa);
    },
  });
  const sprites = new SpriteSlots(fx.scene, "Starfall sprites", 128, spriteMaterial(shared, false));
  const skySprites = new SpriteSlots(fx.scene, "Starfall canopy stars", MAX_SKY, spriteMaterial(shared, true));

  const emitters = (fx: Fx): Emitters => {
    const e = (kind: string, shape: Emitter["shape"], radius: number, spread: number, radial: number) => {
      const k = fx.pool.kind(kind);
      return k === undefined ? null : new Emitter(k, shape, radius, spread, radial);
    };
    return {
      spark: e("arcane.spark", "sphere", 0.08, 3.2, 3.5), glitter: e("arcane.sparkle", "sphere", 0.06, 0.8, 0), gather: e("arcane.sparkle", "shell", 3, 0.2, -1.6),
      rise: e("arcane.mote", "ring", 3, 0.2, 0), dust: e("starfall.dust", "sphere", 0.1, 2.2, 2.4), wisp: e("starfall.wisp", "disk", 3, 0.25, 0),
      smoke: e("starfall.smoke", "sphere", 0.06, 0.25, 0), ejecta: e("earth.pebble", "sphere", 0.12, 2.2, 4.5), puff: e("earth.dust", "sphere", 0.25, 0.8, 1.6),
    };
  };
  const burst = (fx: Fx, e: Emitter | null, pos: THREE.Vector3, vel: THREE.Vector3, count: number) => {
    if (!e) return;
    e.pos.copy(pos); e.vel.copy(vel); fx.pool.burst(e, count); e.vel.set(0, 0, 0);
  };
  const rate = (fx: Fx, e: Emitter | null, pos: THREE.Vector3, vel: THREE.Vector3, perSecond: number, dt: number) => {
    if (!e) return;
    e.pos.copy(pos); e.vel.copy(vel); fx.pool.rate(e, perSecond, dt); e.vel.set(0, 0, 0);
  };

  const schedule = (c: CastCtx, fx: Fx, p: P, d: Cast) => {
    const n = p.stars, D = p.duration;
    d.n = n + 1; d.launched = 0; d.landed = 0;
    const order = Array.from({ length: n }, (_, i) => i);
    for (let i = n - 1; i > 0; i--) { const j = Math.floor(fx.rand() * (i + 1)), t = order[i]; order[i] = order[j]; order[j] = t; }
    const a0 = fx.rand() * TAU;
    const tgt = c.target !== null ? fx.targets[c.target] : null;
    d.stars = [];
    for (let k = 0; k <= n; k++) {
      const fin = k === n;
      const ph = fx.rand();
      const l = new THREE.Vector3();
      let size: number;
      if (fin) {
        if (tgt) l.set(tgt.pos.x, 0, tgt.pos.z); else l.copy(d.centre);
        size = p.size * 1.9;
      } else {
        const i = order[k];
        const r = d.R * Math.sqrt((i + 0.5) / n) * (0.8 + 0.3 * fx.rand()), a = a0 + i * 2.39996 + (fx.rand() - 0.5) * 0.6;
        l.set(d.centre.x + Math.cos(a) * r, 0, d.centre.z + Math.sin(a) * r);
        size = p.size * (0.7 + 0.5 * fx.rand());
      }
      const dir = d.fall.clone();
      _a.copy(d.sky).addScaledVector(d.tilt, -d.Hc * 0.3);
      const len = _b.subVectors(l, _a).dot(d.tilt) / dir.dot(d.tilt);
      const s = l.clone().addScaledVector(dir, -len);
      const v = p.speed * (fin ? 0.75 : 0.85 + 0.3 * fx.rand());
      const at = fin ? D * 0.95 : D * 0.82 * sstep((k + 0.5 * fx.rand()) / n, -0.15, 1.15);
      d.stars.push({ at, s, pos: s.clone(), dir, len, dist: 0, v, size, state: 0, age: 0, train: 0, core: null, glow: null, finale: fin, ph });
    }
  };

  const launch = (fx: Fx, p: P, d: Cast, st: Star) => {
    st.state = 1; st.age = 0; st.dist = 0; st.pos.copy(st.s);
    st.core = cores.acquire(); st.glow = glows.acquire();
    d.pops.add(st.s, 0.6 * st.size, p.core, 3 * p.intensity, 0.3, fx.rand() * TAU);
    let best: Slot | null = null, bi = 1e9;
    for (const sl of d.slots) {
      if (sl.light === null) continue;
      const k = Math.max(sl.flash, sl.follow);
      if (k < bi) { bi = k; best = sl; }
    }
    if (best) {
      best.star = st; best.flash = 0;
      const L = fx.lights.get(best.light);
      if (L) L.range = 7 * st.size;
    }
    d.launched++;
  };

  const land = (c: CastCtx, fx: Fx, p: P, d: Cast, st: Star) => {
    st.state = 2; st.age = 0;
    st.train = Math.min(st.dist, p.trail * st.size);
    d.landed++;
    d.pulse = Math.min(1.5, d.pulse + (st.finale ? 1.2 : 0.35));
    const g = st.pos, fin = st.finale, z = st.size;
    for (const sl of d.slots) if (sl.star === st) {
      sl.star = null; sl.follow = 0;
      sl.flash = (fin ? 55 : 38) * z * p.intensity;
      const L = fx.lights.get(sl.light);
      if (L) { L.range = (fin ? 9 : 5.5) * Math.sqrt(z); L.pos.copy(g).addScaledVector(UP, 0.45); }
    }
    d.pops.add(g, (fin ? 2.2 : 1.25) * z, p.color, 6 * p.intensity, fin ? 0.6 : 0.35, fx.rand() * TAU);
    d.pops.add(_a.copy(g).addScaledVector(UP, 0.05), 0.55 * z, p.core, (fin ? 3.5 : 5) * p.intensity, fin ? 0.3 : 0.18, fx.rand() * TAU);
    const em = d.em!;
    const at = g.clone().addScaledVector(UP, 0.05);
    burst(fx, em.spark, at, new THREE.Vector3(0, fin ? 3 : 1.8, 0).addScaledVector(st.dir, -1.2), (fin ? 420 : 80) * p.sparkles * Math.min(z, 1.5));
    if (em.dust) em.dust.radial = fin ? 3.4 : 2.2;
    burst(fx, em.dust, at, new THREE.Vector3(0, fin ? 3.5 : 2, 0), (fin ? 260 : 36) * p.sparkles);
    if (em.glitter) em.glitter.spread = fin ? 3 : 1.6;
    burst(fx, em.glitter, at, UP, (fin ? 260 : 50) * p.sparkles);
    if (em.glitter) em.glitter.spread = 0.8;
    const onFloor = g.y < 2.6;
    fx.shocks.spawn({ pos: new THREE.Vector3(g.x, 0.03, g.z), radius0: 0.1, radius1: (fin ? 6.5 : 1.8) * z, duration: fin ? 0.7 : 0.38, thickness: fin ? 0.8 : 0.3, distortion: fin ? 0.05 : 0.02, color: p.color.clone(), intensity: (fin ? 3 : 1.4) * p.intensity, ground: onFloor });
    if (onFloor) {
      const seed = (c.seed + d.landed * 17) % 100;
      fx.ground.splat({ x: g.x, z: g.z, seed, radius: (fin ? 1.6 : 0.75) * z, glow: fin ? 0.9 : 0.4, corruption: fin ? 1.5 : 0.75, pattern: fin ? "radial" : "ring", heat: fin ? 0.9 : 0.35, char: fin ? 0.7 : 0.3, crack: fin ? 0.8 : 0.15 * z });
      if (fin) fx.ground.splat({ x: g.x, z: g.z, seed, radius: d.R, glow: 0.6, corruption: 0.6, pattern: "ring" });
      burst(fx, em.ejecta, g.clone().addScaledVector(UP, 0.08), new THREE.Vector3(0, fin ? 4.5 : 2.6, 0).addScaledVector(st.dir, -1.5), (fin ? 70 : 5) * Math.min(z, 1.6));
      burst(fx, em.puff, g.clone().addScaledVector(UP, 0.2), new THREE.Vector3(0, fin ? 1.2 : 0.6, 0), (fin ? 46 : 5) * Math.min(z, 1.6));
    }
    const reach = (fin ? 3.2 : 1.3) * z;
    for (const t of fx.targets) if (Math.hypot(t.pos.x - g.x, t.pos.z - g.z) <= reach) fx.mark(t.object, (s) => (s.corrupt = Math.max(s.corrupt, fin ? 0.8 : 0.25)));
    if (fin) {
      fx.impacts.add("holy", new THREE.Vector3(g.x, Math.max(g.y, 0) + 0.8, g.z), 3.2 * z, 0.7, 3.5, p.color);
      d.kick += fx.reduced ? Math.min(0.14 * p.intensity, 0.15) : 0.14 * p.intensity;
      fx.shake += 0.5;
      if (!fx.reduced) { fx.kick.addPunch(2.5, 0.08); fx.hitstop(0.06); }
      d.pushAt.set(g.x, Math.max(g.y, 0) + 0.3, g.z);
      d.push = fx.pool.addForce({ type: "shell", pos: d.pushAt.clone(), radius: 0.3, width: 1.2, strength: 60 });
      d.pushT = 0;
    } else fx.shake += 0.07 * z;
  };

  const release = (fx: Fx, d: Cast) => {
    for (const st of d.stars) { st.core?.release(); st.glow?.release(); st.core = st.glow = null; st.state = 3; }
    for (const sl of d.slots) { fx.lights.release(sl.light); sl.light = null; sl.star = null; sl.flash = sl.follow = 0; }
    if (d.vol) { d.vol.vol.visible = false; d.vol.busy = false; }
    d.sigil?.release(); fx.lights.release(d.light);
    if (d.push !== null) fx.pool.removeForce(d.push);
    d.vol = null; d.sigil = null; d.light = null; d.push = null;
    sprites.release(d.sprite); skySprites.release(d.skySprite); d.sprite = d.skySprite = null;
    d.on = false;
  };

  const placeTrain = (p: P, st: Star, I: number) => {
    const len = st.state === 1 ? Math.min(st.dist, p.trail * st.size) : st.train;
    _b.copy(st.pos).addScaledVector(st.dir, -Math.max(len, 0.01));
    if (st.core) {
      st.core.p0.set(st.pos.x, st.pos.y, st.pos.z, 0.11 * st.size);
      st.core.p1.set(_b.x, _b.y, _b.z, 0);
      st.core.p2.set(st.ph * 97, Math.max(len, 0.01), 0, 0);
      st.core.intensity = 9 * I;
    }
    if (st.glow) {
      st.glow.p0.set(st.pos.x, st.pos.y, st.pos.z, 0.85 * st.size);
      st.glow.p1.set(_b.x, _b.y, _b.z, 0);
      st.glow.p2.set(0, Math.max(len, 0.01), 0, 0);
      st.glow.intensity = 2 * I;
    }
  };

  return {
    newCast: () => new Cast(),

    phase(s, fx, c, d, name) {
      const p = read(s);
      if (name === "charge") {
        const kd = fx.pool.kind("starfall.dust"), kw = fx.pool.kind("starfall.wisp");
        if (kd !== undefined) fx.pool.setColors(kd, p.core, p.color);
        if (kw !== undefined) fx.pool.setColors(kw, p.core, p.glow);
        d.on = true; d.em = emitters(fx);
        d.grow = 0; d.dis = 0; d.spin = (c.seed % 628) / 100; d.pulse = 0; d.bt = 0; d.sky01 = 0; d.kick = 0; d.time = 0;
        d.pops.clear();
        c.durations.charge = 1.1; c.durations.impact = p.duration + 0.55; c.durations.linger = 2.4;
        d.R = p.radius; d.Rc = p.radius * 1.7 + 1.0; d.Hc = 1.3 + 0.12 * p.radius;
        const tgt = c.target !== null ? fx.targets[c.target] : null;
        if (tgt) d.centre.set(tgt.pos.x, 0, tgt.pos.z); else d.centre.set(c.to.x, 0, c.to.z);
        const side = c.seed & 1 ? 1 : -1, tanA = Math.tan(THREE.MathUtils.degToRad(p.angle));
        _a.set(-c.dir.z * side, 0, c.dir.x * side).addScaledVector(_b.set(-c.dir.x, 0, -c.dir.z), 0.35);
        if (_a.lengthSq() < 1e-6) _a.set(1, 0, 0);
        _a.normalize();
        d.fall.copy(_a).multiplyScalar(tanA).addScaledVector(UP, -1).normalize();
        const H = Math.max(p.height, d.Hc + 5);
        d.sky.copy(d.centre).addScaledVector(d.fall, -H / -d.fall.y);
        d.tilt.set(c.dir.x, 0, c.dir.z);
        if (d.tilt.lengthSq() < 1e-6) d.tilt.set(0, 0, -1);
        d.tilt.normalize().multiplyScalar(0.7).add(UP).normalize();
        d.q.setFromUnitVectors(UP, d.tilt);
        schedule(c, fx, p, d);
        for (let i = 0; i < MAX_SKY; i++) {
          const o = i * 4;
          d.skyStars[o] = fx.rand() * TAU; d.skyStars[o + 1] = Math.sqrt(fx.rand()) * 0.88;
          d.skyStars[o + 2] = -0.75 + fx.rand() * 0.9; d.skyStars[o + 3] = fx.rand();
        }
        d.vol = canopies.find((v) => !v.busy) ?? null;
        if (d.vol) {
          d.vol.busy = true; d.vol.vol.visible = false;
          d.vol.u.sky2.value.set(3, 2.4, 1.6 * p.night, (c.seed % 997) * 0.013);
        }
        d.sigil = fx.sigils.acquire({ style: "arcane", pos: new THREE.Vector3(d.centre.x, 0.02, d.centre.z), normal: UP.clone(), radius: d.R, color: p.color.clone(), intensity: 0, reveal: 0, rotation: d.spin, seed: c.seed % 1000 });
        d.light = fx.lights.acquire();
        const L = fx.lights.get(d.light);
        if (L) { L.range = d.Rc * 2.2 + 4; L.intensity = 0; L.color.copy(p.glow).lerp(p.color, 0.5); L.pos.copy(d.sky).addScaledVector(d.tilt, -d.Hc - 0.6); L.end = null; }
        for (const sl of d.slots) {
          sl.light = fx.lights.acquire(); sl.star = null; sl.flash = sl.follow = 0;
          const S = fx.lights.get(sl.light);
          if (S) { S.intensity = 0; S.color.copy(p.color).lerp(p.core, 0.35); S.shadows = true; S.range = 7; S.end = null; }
        }
        d.push = null;
        d.sprite = sprites.acquire();
        d.skySprite = skySprites.acquire();
        if (p.night > 0) fx.ground.splat({ x: d.centre.x, z: d.centre.z, radius: d.R * 1.1, corruption: 0.45 * p.night, pattern: "noise", seed: c.seed % 100 });
      } else if (name === "impact") {
        d.bt = 0;
        fx.shake += 0.1;
      } else if (name === "done") release(fx, d);
    },

    update(s, fx, c, d, dt) {
      if (!d.on) return;
      const p = read(s), I = p.intensity;
      tc.core.value.set(p.core.r, p.core.g, p.core.b);
      tc.color.value.set(p.color.r, p.color.g, p.color.b);
      tc.glow.value.set(p.glow.r, p.glow.g, p.glow.b);
      d.time += dt;
      d.spin += dt * (0.35 + 0.5 * d.pulse);
      d.pulse = Math.max(0, d.pulse - dt * 3);
      const em = d.em!;
      let sigI = 0;
      if (c.phase === "charge") {
        const k = c.t / c.durations.charge;
        d.grow = sstep(k, 0.02, 0.95);
        d.sky01 = sstep(k, 0.15, 0.9);
        if (d.sigil) { d.sigil.reveal = sstep(k, 0, 0.85); sigI = (1 + 2.5 * k) * I; }
        if (em.rise) em.rise.radius = d.R;
        rate(fx, em.rise, _a.set(d.centre.x, 0.05, d.centre.z), _b.set(0, 2.5 + 3 * k, 0), 700 * k * p.sparkles, dt);
        if (em.gather) em.gather.radius = d.Rc * 0.8;
        rate(fx, em.gather, d.sky, _b.set(0, 0, 0), 600 * d.grow * p.sparkles, dt);
      } else if (c.phase === "impact") {
        d.grow = 1; d.sky01 = 1;
        d.bt += dt;
        sigI = (1.6 + 2.5 * d.pulse) * I;
        if (d.sigil) d.sigil.reveal = 1;
        while (d.launched < d.n && d.bt >= d.stars[d.launched].at) launch(fx, p, d, d.stars[d.launched]);
      } else {
        const t = c.t / c.durations.linger;
        d.dis = sstep(t, 0.05, 0.85);
        d.sky01 = 1 - sstep(t, 0, 0.7);
        if (d.sigil) d.sigil.reveal = 1 - sstep(t, 0.2, 0.9);
        sigI = 1.6 * I * (1 - t);
        if (t < 0.6) {
          if (em.wisp) em.wisp.radius = d.R;
          rate(fx, em.wisp, _a.set(d.centre.x, 0.1, d.centre.z), _b.set(0, 0.5, 0), 220 * p.sparkles * (1 - t / 0.6), dt);
        }
      }
      if (d.sigil) { d.sigil.intensity = sigI; d.sigil.rotation = d.spin * 0.25; }
      for (let i = 0; i < d.launched; i++) {
        const st = d.stars[i];
        if (st.state === 1) {
          st.age += dt;
          const v = st.v + 25 * st.age;
          st.dist = Math.min(st.len, st.dist + v * dt);
          st.pos.copy(st.s).addScaledVector(st.dir, st.dist);
          if (st.dist >= st.len || (st.dist > 1 && st.pos.y < 6.5 && sceneDist(st.pos, fx.targets) < 0.04)) land(c, fx, p, d, st);
          else {
            rate(fx, em.glitter, st.pos, _b.copy(st.dir).multiplyScalar(-1.5), 260 * p.sparkles * Math.min(st.size, 1.5), dt);
            const sm = st.finale ? 1 : Math.max(0, st.size - 1.2);
            if (sm > 0) rate(fx, em.smoke, st.pos, _b.copy(st.dir).multiplyScalar(-0.6), 170 * sm, dt);
          }
        } else if (st.state === 2) {
          st.age += dt;
          st.train = Math.max(0, st.train - dt * 6);
          if (st.train <= 0.02 || st.age > 0.7) { st.state = 3; st.core?.release(); st.glow?.release(); st.core = st.glow = null; }
        }
        if (st.state === 1 || st.state === 2) {
          const f = st.state === 1 ? Math.min(1, st.age / 0.06) : Math.exp(-st.age * 4.5) * (1 - st.age / 0.7);
          placeTrain(p, st, I * f * (st.finale ? 1.6 : 1) * Math.min(st.size, 1.6));
        }
      }
      for (const sl of d.slots) {
        const L = fx.lights.get(sl.light);
        if (!L) continue;
        sl.flash *= Math.exp(-dt / 0.11);
        const st = sl.star;
        if (st && st.state === 1) { L.pos.copy(st.pos); sl.follow = 9 * st.size * I * Math.min(1, st.age / 0.08); } else sl.follow = 0;
        L.intensity = Math.max(sl.flash, sl.follow);
      }
      const SL = fx.lights.get(d.light);
      if (SL) { SL.pos.copy(d.sky).addScaledVector(d.tilt, -d.Hc - 0.6); SL.intensity = (5 * d.sky01 + 6 * d.pulse) * I * p.sky; }
      if (d.push !== null) {
        d.pushT += dt;
        fx.pool.removeForce(d.push);
        d.push = d.pushT > 0.5 ? null : fx.pool.addForce({ type: "shell", pos: d.pushAt.clone(), radius: 0.3 + 9 * d.pushT, width: 1.2, strength: 60 * Math.max(0, 1 - d.pushT / 0.5) });
      }
      const v = d.vol;
      if (v) {
        v.vol.visible = d.grow > 0.01 && d.dis < 0.995 && p.sky + p.night > 0;
        if (v.vol.visible) {
          v.vol.position.copy(d.sky);
          v.vol.quaternion.copy(d.q);
          v.vol.scale.set(d.Rc, d.Hc, d.Rc);
          v.vol.floor = null;
          v.u.sky.value.set(d.grow, d.dis, 1.4 * I * p.sky, d.spin);
          v.u.sky2.value.z = 1.6 * p.night;
          v.u.sky3.value.x = d.pulse;
          v.u.core.value.set(p.core.r, p.core.g, p.core.b);
          v.u.color.value.set(p.color.r, p.color.g, p.color.b);
          v.u.glow.value.set(p.glow.r, p.glow.g, p.glow.b);
          v.u.scale.value.set(d.Rc, d.Hc, d.Rc);
        }
      }
      d.kick *= Math.exp(-dt * 7);
      fx.kick.level += d.kick;
      // heads, flares, canopy stars
      const spr: Sprite[] = [];
      for (let i = 0; i < d.launched; i++) {
        const st = d.stars[i];
        if (st.state !== 1) continue;
        const fl = 0.8 + 0.2 * Math.sin(st.age * 41 + st.ph * 13) * Math.sin(st.age * 17 + st.ph * 7) + (0.25 * Math.max(0, Math.sin(st.age * 9 + st.ph * 31) - 0.7)) / 0.3;
        const k = (st.finale ? 9 : 6) * I * Math.min(1, st.age / 0.05) * fl;
        spr.push([
          st.pos.x, st.pos.y, st.pos.z, (st.finale ? 2.4 : 1.5) * st.size * (1 + 0.08 * Math.sin(st.age * 50 + st.ph * 9)),
          (p.color.r * 0.6 + p.core.r * 0.4) * k, (p.color.g * 0.6 + p.core.g * 0.4) * k, (p.color.b * 0.6 + p.core.b * 0.4) * k, (st.ph + st.age * 0.5) % 1,
          0, 0, 0, 0,
        ]);
      }
      d.pops.draw(dt, spr);
      sprites.draw(d.sprite, spr);
      const sky: Sprite[] = [];
      const vis = d.sky01 * p.sky;
      if (vis > 0.01) for (let i = 0; i < MAX_SKY; i++) {
        const q = i * 4, r01 = d.skyStars[q + 1];
        if (r01 > d.grow * 1.2 - 0.1) continue;
        const ang = d.skyStars[q] - d.spin * (0.45 + 0.75 / (0.35 + r01));
        const ph = d.skyStars[q + 3], tw = 0.55 + 0.45 * Math.sin(d.time * (3 + 5 * ph) + ph * 40);
        const kk = 5 * I * vis * tw * tw * (0.3 + ph * ph);
        _a.set(Math.cos(ang) * r01 * d.Rc, d.skyStars[q + 2] * d.Hc, Math.sin(ang) * r01 * d.Rc).applyQuaternion(d.q).add(d.sky);
        const w = ph * 0.7;
        sky.push([_a.x, _a.y, _a.z, 0.04 + 0.14 * ph * ph * ph, (p.core.r * (1 - w) + p.color.r * w) * kk, (p.core.g * (1 - w) + p.color.g * w) * kk, (p.core.b * (1 - w) + p.color.b * w) * kk, 0, 0, 0, 0, 0]);
      }
      skySprites.draw(d.skySprite, sky);
    },
  };
}
