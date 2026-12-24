// Lightning for three.js games: Thunderstrike and Chain Arc, timed against high-speed strike
// footage (see the Z3D engine's lightning.rs for the full description; the two are kept alike).
// Ported from Ultra Elements' lightning.js (MIT, see the pack's LICENSE-ultra-elements). Settings,
// presets, timings and particle kinds are in lightning.spell.toml.

import * as THREE from "three/webgpu";
import { Emitter, type ParticlePool } from "../pool";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";

const SOUND_SPEED = 343;
const LEADER = 0.26, LEADER_STEPS = 16, RISE = 1 / 30, DART = 1 / 30;
const PEAK = [1, 0.62, 0.42, 0.3, 0.22];
const CORE_WIDTH = [0.16, 0.1, 0.075, 0.06, 0.05];
const BOLT_INTENSITY = 38, LIGHT_GAIN = 60;
const MAX_CRAWL = 6, MAX_CHAIN = 3, MAX_STREAMERS = 3, CHARGE_ARCS = 4;
const GLOOM = 0.45, SHOCK = 0.15;
const WARM = new THREE.Color("#ffa487"), EMBER = new THREE.Color("#ff7a2e");
const clamp01 = (x: number) => Math.min(1, Math.max(0, x));

export class Kit {
  spark: Emitter; ember: Emitter; mote: Emitter; ozone: Emitter; ion: Emitter; cloud: Emitter; smoke: Emitter;
  constructor(pool: ParticlePool) {
    const kind = (name: string) => pool.kind(`lightning.${name}`) ?? 0;
    this.spark = new Emitter(kind("spark"), "sphere", 0.06, 7, 2);
    this.ember = new Emitter(kind("ember"), "sphere", 0.08, 3.6, 2.4);
    this.mote = new Emitter(kind("mote"), "shell", 2.2, 0.2, 0);
    this.ozone = new Emitter(kind("ozone"), "sphere", 1.4, 0.3, 0);
    this.ion = new Emitter(kind("ion"), "sphere", 0.45, 0.7, 0);
    this.cloud = new Emitter(kind("cloud"), "disk", 4, 0.3, 0);
    this.smoke = new Emitter(kind("smoke"), "disk", 1.2, 0.4, 0);
  }
  clone(): Kit {
    const k = Object.create(Kit.prototype) as Kit;
    for (const key of ["spark", "ember", "mote", "ozone", "ion", "cloud", "smoke"] as const) k[key] = this[key].clone();
    return k;
  }
}

interface Look {
  intensity: number; branches: number; jag: number; restrikes: number; sparks: number; crawl: number; cloud: number;
  core: THREE.Color; glowDim: THREE.Color; light: THREE.Color; leader: THREE.Color; warmGlow: THREE.Color;
}

function look(s: Table): Look {
  const core = colour(s, "core", "#d6e6ff"), glow = colour(s, "glow", "#5b78ff");
  return {
    intensity: number(s, "intensity", 1),
    branches: Math.max(0, Math.round(number(s, "branches", 8))),
    jag: number(s, "jag", 0.085),
    restrikes: Math.min(PEAK.length, Math.max(1, Math.round(number(s, "restrikes", 3)))),
    sparks: number(s, "sparks", 1),
    crawl: number(s, "crawl", 1),
    cloud: number(s, "cloud", 1),
    core,
    glowDim: glow.clone().multiplyScalar(0.11),
    light: core.clone().lerp(glow, 0.35),
    leader: core.clone().lerp(glow, 0.6),
    warmGlow: WARM.clone().lerp(glow, 0.5).multiplyScalar(0.05),
  };
}

export class Cast {
  kit: Kit | null = null;
  arcs: (number | null)[] = new Array(CHARGE_ARCS).fill(null);
  crawl: (number | null)[] = new Array(MAX_CRAWL).fill(null);
  nc = 0;
  streamers: (number | null)[] = new Array(MAX_STREAMERS).fill(null);
  ns = 0;
  tips = Array.from({ length: MAX_STREAMERS }, () => new THREE.Vector3());
  main: number | null = null;
  light: number | null = null;
  hot: number | null = null;
  attract: number | null = null;
  sky = new THREE.Vector3(); g = new THREE.Vector3(); f = new THREE.Vector3(); hp = new THREE.Vector3();
  at = new Float32Array(PEAK.length);
  rev = new Float32Array(LEADER_STEPS);
  strikes = 0; n = 0; reseed = 0; thunderAt = 0; thunder = false; punched = false; flash = 0;
  order = new Int32Array(MAX_CHAIN); hops = 0;
}

const seeded = (c: CastCtx, k: number) => ((Math.imul(c.seed, 2654435761) + Math.imul(k, 40503)) >>> 0) & 0xffffff;

function bolt(fx: Fx, l: Look, a: THREE.Vector3, b: THREE.Vector3, branches: number, sub: number, jag: number, width: number, glowWidth: number, reveal: number, snap: boolean, seed: number, branchSeed: number, branchLevel: number): number | null {
  return fx.bolts.acquire({
    a, b, branches, subBranches: sub, jag, width, glowWidth, reveal, snapToFloor: snap, seed, branchSeed, branchLevel,
    color: l.core, glowColor: l.glowDim, intensity: 0, rough: 0.62, fine: true, vary: 1,
  });
}

function releaseAll(fx: Fx, d: Cast): void {
  for (const list of [d.arcs, d.crawl, d.streamers]) {
    list.forEach((h, i) => {
      fx.bolts.release(h);
      list[i] = null;
    });
  }
  d.nc = d.ns = 0;
  fx.bolts.release(d.main);
  d.main = null;
  fx.lights.release(d.light);
  fx.lights.release(d.hot);
  d.light = d.hot = null;
  if (d.attract !== null) fx.pool.removeForce(d.attract);
  d.attract = null;
}

const _v = new THREE.Vector3();

function hangLight(fx: Fx, d: Cast): void {
  const m = fx.bolts.get(d.main), L = fx.lights.get(d.light);
  if (!m || !L) return;
  const end = fx.bolts.point(d.main, 0.85, new THREE.Vector3())!;
  end.y = Math.max(end.y, 2.8);
  L.end = end;
  L.pos.copy(m.a).sub(end).multiplyScalar(1.8).add(end);
}

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const kit = new Kit(fx.pool);
  return {
    newCast: () => new Cast(),
    phase: (s, fx, c, d, p) => phase(kit, s, fx, c, d, p),
    update: (s, fx, c, d, dt) => update(kit, s, fx, c, d, dt),
  };
}

function phase(kit: Kit, s: Table, fx: Fx, c: CastCtx, d: Cast, p: Phase): void {
  const l = look(s);
  if (p === "charge") {
    releaseAll(fx, d);
    d.kit = kit.clone();
    for (let i = 0; i < CHARGE_ARCS; i++) d.arcs[i] = bolt(fx, l, c.from, _v.set(c.from.x, 2, c.from.z), 0, 0, 0.25, 0.012, 8, 1, false, fx.seedInt(), fx.seedInt(), 1);
    d.light = fx.lights.acquire();
    const L = fx.lights.get(d.light);
    if (L) {
      L.range = 7;
      L.color.copy(l.light);
    }
    d.hot = fx.lights.acquire();
    const H = fx.lights.get(d.hot);
    if (H) H.range = 9;
    d.attract = fx.pool.addForce({ type: "attract", pos: c.from.clone(), strength: 30, softening: 0.6, swallow: 0.12, reach: 3.5 });
    d.sky.set(c.to.x + (fx.rand() - 0.5) * 5, 18, c.to.z + (fx.rand() - 0.5) * 5);
    d.strikes = 0;
    d.reseed = 0;
    d.thunder = d.punched = false;
    d.flash = 0;
  } else if (p === "impact") {
    d.arcs.forEach((h, i) => {
      fx.bolts.release(h);
      d.arcs[i] = null;
    });
    if (d.attract !== null) fx.pool.removeForce(d.attract);
    d.attract = null;
    if (c.form === "Thunderstrike") startStrike(fx, c, l, d);
    else startChain(fx, c, l, d);
  } else if (p === "done") releaseAll(fx, d);
}

function update(kit: Kit, s: Table, fx: Fx, c: CastCtx, d: Cast, dt: number): void {
  const l = look(s);
  const k = d.kit ?? kit.clone();
  if (c.phase === "charge") updateCharge(fx, c, l, d, k, dt);
  else if (c.form === "Thunderstrike") updateStrike(fx, c, l, d, k, dt);
  else updateChain(fx, c, l, d, k, dt);
  const amount = c.phase === "charge" ? c.t / c.durations.charge : c.phase === "linger" ? 1 - c.t / c.durations.linger : 1;
  d.flash *= Math.exp(-dt * 7);
  fx.kick.level += d.flash - GLOOM * (c.form === "Thunderstrike" ? 1 : 0.5) * amount;
  d.kit = k;
}

function updateCharge(fx: Fx, c: CastCtx, l: Look, d: Cast, kit: Kit, dt: number): void {
  const k = c.t / c.durations.charge;
  d.reseed -= dt;
  const reseed = d.reseed <= 0;
  for (const h of d.arcs) {
    const b = fx.bolts.get(h);
    if (!b) continue;
    if (reseed) {
      b.a.copy(c.from).add(_v.set(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).normalize().multiplyScalar(0.28));
      b.b.copy(c.from).add(_v.set(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).normalize().multiplyScalar(0.28 + 0.5 * k * fx.rand()));
      b.seed = fx.seedInt();
    }
    b.intensity = 25 * l.intensity * (0.4 + 0.6 * k) * (fx.rand() < 0.75 ? 1 : 0);
  }
  if (reseed) d.reseed = 0.05;
  kit.mote.pos.copy(c.from);
  kit.mote.vel.set(0, 0, 0);
  fx.pool.rate(kit.mote, 2400 * l.sparks * k, dt);
  if (l.cloud > 0) {
    kit.cloud.pos.set(c.to.x, 15, c.to.z);
    kit.cloud.radius = 5;
    fx.pool.rate(kit.cloud, 110 * l.cloud, dt);
  }
  const L = fx.lights.get(d.light);
  if (L) {
    L.pos.copy(c.from);
    L.end = null;
    L.intensity = 10 * l.intensity * k * (0.6 + 0.4 * fx.rand());
  }
}

function startStrike(fx: Fx, c: CastCtx, l: Look, d: Cast): void {
  d.g.copy(c.to);
  if (c.target !== null) d.g.y = fx.targets[c.target].top + 0.02;
  else d.g.y = Math.max(d.g.y, 0);
  d.f.set(d.g.x, 0, d.g.z);
  d.main = bolt(fx, l, d.sky, d.g, l.branches, Math.round(l.branches * 1.5), l.jag, 0.028, 9, 0, false, seeded(c, 1), seeded(c, 2), 0.8);
  let s = 0;
  for (let i = 0; i < LEADER_STEPS; i++) {
    s += 0.35 + 1.3 * fx.rand();
    d.rev[i] = s;
  }
  for (let i = 0; i < LEADER_STEPS; i++) d.rev[i] *= 0.9 / s;
  d.n = Math.min(l.restrikes, PEAK.length);
  let t = LEADER;
  for (let i = 0; i < d.n; i++) {
    d.at[i] = t;
    t += (i === 0 ? 0.12 : 0.09) + 0.05 * fx.rand();
  }
  const L = fx.lights.get(d.light);
  if (L) {
    L.range = 28;
    L.shadows = true;
  }
  hangLight(fx, d);
  const away = _v.subVectors(d.sky, d.f).setY(0);
  if (away.lengthSq() < 1e-6) away.set(1, 0, 0);
  d.hp.copy(d.f).addScaledVector(away.normalize(), 0.7).setY(0.5);
  const H = fx.lights.get(d.hot);
  if (H) {
    H.end = null;
    H.shadows = true;
  }
  d.thunderAt = LEADER + c.to.distanceTo(fx.camera) / SOUND_SPEED;
  d.ns = 0;
  if (d.main !== null) {
    fx.bolts.point(d.main, 0.86, d.tips[0]);
    d.streamers[d.ns++] = bolt(fx, l, d.g, d.tips[0], 1, 1, 0.13, 0.012, 7, 0, false, seeded(c, 3), seeded(c, 4), 0.6);
    fx.targets.forEach((other, j) => {
      if (d.ns >= MAX_STREAMERS || j === c.target || Math.hypot(other.pos.x - d.g.x, other.pos.z - d.g.z) > 9) return;
      const base = new THREE.Vector3(other.pos.x, other.top, other.pos.z);
      d.tips[d.ns].copy(base).add(_v.set((fx.rand() - 0.5) * 0.8, 1.1 + 0.9 * fx.rand(), (fx.rand() - 0.5) * 0.8));
      d.streamers[d.ns] = bolt(fx, l, base, d.tips[d.ns], 0, 0, 0.14, 0.009, 7, 0, false, seeded(c, 5 + j), seeded(c, 8 + j), 0);
      d.ns++;
    });
  }
}

function updateStrike(fx: Fx, c: CastCtx, l: Look, d: Cast, kit: Kit, dt: number): void {
  const m = fx.bolts.get(d.main);
  if (!m) return;
  const T = c.phase === "impact" ? c.t : c.durations.impact + c.t;
  const dim = fx.reduced ? 0.35 : 1;
  const L = fx.lights.get(d.light), H = fx.lights.get(d.hot);
  if (T < LEADER) {
    const x = (T / LEADER) * LEADER_STEPS, k = Math.min(Math.floor(x), LEADER_STEPS - 1);
    const len = d.rev[k] - (k ? d.rev[k - 1] : 0), pulse = Math.exp(-(x - k) * 2.2);
    m.reveal = d.rev[k];
    m.intensity = (2.5 + 130 * len * pulse) * l.intensity;
    m.color.copy(l.leader);
    if (L) {
      L.end = fx.bolts.point(d.main, m.reveal, new THREE.Vector3())!;
      L.end.y = Math.max(L.end.y, 2.8);
      L.color.copy(l.leader);
      L.intensity = m.intensity * 7 * dim;
    }
    const u = clamp01((T - (LEADER - 0.075)) / 0.075);
    for (let i = 0; i < d.ns; i++) {
      const h = fx.bolts.get(d.streamers[i]);
      if (!h) continue;
      h.reveal = u * (i ? 0.75 : 1);
      h.intensity = 5 * l.intensity * (0.6 + 0.4 * pulse);
      h.color.copy(l.leader);
    }
    return;
  }
  d.streamers.forEach((h, i) => {
    fx.bolts.release(h);
    d.streamers[i] = null;
  });
  d.ns = 0;
  while (d.strikes < d.n && T >= d.at[d.strikes]) {
    d.strikes++;
    strikeBurst(fx, c, l, d, kit);
  }
  m.reveal = 1;
  const i = Math.max(d.strikes - 1, 0), since = T - d.at[i], next = d.strikes < d.n ? d.at[d.strikes] - T : 1e9, last = d.strikes === d.n;
  const peak = PEAK[i], env = 0.75 * Math.exp(-since / 0.028) + 0.25 * Math.exp(-since / 0.1);
  const glowing = 8 * Math.exp(-since / (last ? 0.5 : 0.3));
  const cool = last ? clamp01((since - 0.08) / 0.55) : 0;
  m.color.copy(l.core).lerp(WARM, cool);
  m.glowColor.copy(l.glowDim).lerp(l.warmGlow, cool);
  m.residual = last ? clamp01((since - 0.12) / 1.25) : 0;
  if (next < DART) {
    m.dart = 1 - next / DART;
    m.stroke = 1;
    m.branchLevel = 0;
    m.intensity = (glowing + 4) * l.intensity;
    m.width = 0.04;
    m.glowWidth = 9;
  } else {
    m.dart = -1;
    m.stroke = Math.min(1, since / RISE);
    m.branchLevel = i === 0 ? 0.05 + 0.5 * Math.exp(-since / 0.07) : 0.1 * Math.exp(-since / 0.03);
    m.intensity = (BOLT_INTENSITY * peak * env + glowing) * l.intensity;
    m.width = 0.04 + (CORE_WIDTH[i] - 0.04) * env + 0.035 * cool;
    m.glowWidth = 9 + (i === 0 ? 18 : 11) * env;
  }
  if (m.intensity < 0.03) m.intensity = 0;
  if (!d.punched && since >= RISE) {
    d.punched = true;
    if (!fx.reduced) {
      fx.kick.addPunch(2, 0.06);
      fx.hitstop(0.03);
    }
  }
  if (L) {
    L.color.copy(l.light).lerp(WARM, cool);
    L.intensity = (m.dart >= 0 ? m.intensity * 3 : m.intensity * LIGHT_GAIN * Math.min(1, m.stroke + 0.25)) * dim;
  }
  if (H) {
    const ember = 5 * Math.exp(-since / 0.25);
    H.pos.copy(d.hp);
    H.color.copy(l.light).lerp(EMBER, clamp01(since / 0.12));
    H.intensity = (BOLT_INTENSITY * peak * env * 1.5 + ember) * l.intensity * dim;
  }
  if (!d.thunder && T >= d.thunderAt) {
    d.thunder = true;
    fx.shake += 0.55;
  }
  const fade = Math.max(0, 1 - (T - LEADER) / (c.durations.impact + c.durations.linger - LEADER));
  for (let j = 0; j < d.nc; j++) {
    const h = fx.bolts.get(d.crawl[j]);
    if (!h) continue;
    h.intensity = T - LEADER < 0.1 || fx.rand() < 0.35 * fade + 0.1 ? 11 * l.intensity * fade : 0;
    if (fx.rand() < 0.2) {
      h.branchSeed = fx.seedInt();
      h.seed = fx.seedInt();
    }
  }
  if (c.phase === "linger") {
    kit.ozone.pos.set(d.f.x, 0.6, d.f.z);
    fx.pool.rate(kit.ozone, 60 * fade, dt);
    kit.smoke.pos.set(d.f.x, 0.15, d.f.z);
    kit.smoke.radius = 0.5;
    fx.pool.rate(kit.smoke, 26 * fade * fade, dt);
  }
}

function strikeBurst(fx: Fx, c: CastCtx, l: Look, d: Cast, kit: Kit): void {
  const g = d.g, f = d.f, first = d.strikes === 1, floor = g.y > 0.5;
  if (d.strikes <= 3) d.flash += (first ? 1.1 : d.strikes === 2 ? 0.6 : 0.35) * l.intensity;
  kit.spark.pos.set(g.x, Math.max(g.y, 0.05), g.z);
  fx.pool.burst(kit.spark, (first ? 130 : 40) * l.sparks);
  kit.ember.pos.set(g.x, Math.max(g.y, 0.05), g.z);
  fx.pool.burst(kit.ember, (first ? 90 : 16) * l.sparks);
  if (floor) {
    kit.spark.pos.set(f.x, 0.05, f.z);
    fx.pool.burst(kit.spark, (first ? 90 : 20) * l.sparks);
    kit.ember.pos.set(f.x, 0.05, f.z);
    fx.pool.burst(kit.ember, (first ? 60 : 10) * l.sparks);
  }
  kit.ion.pos.set(g.x, Math.max(g.y, 0.3), g.z);
  fx.pool.burst(kit.ion, first ? 18 : 7);
  for (let k = 0; k < 6; k++) {
    if (fx.bolts.point(d.main, 0.62 + 0.06 * k, kit.ion.pos)) fx.pool.burst(kit.ion, first ? 3 : 1);
  }
  if (floor) {
    kit.ion.pos.set(f.x, 0.35, f.z);
    fx.pool.burst(kit.ion, first ? 18 : 7);
  }
  if (!first) return;
  kit.smoke.pos.set(f.x, 0.25, f.z);
  kit.smoke.radius = 0.4;
  kit.smoke.vel.set(0, 2.2, 0);
  fx.pool.burst(kit.smoke, 55);
  kit.smoke.radius = 0.9;
  kit.smoke.vel.set(0, 0.6, 0);
  fx.pool.burst(kit.smoke, 25);
  kit.smoke.vel.set(0, 0, 0);
  const n = Math.min(MAX_CRAWL, Math.round(6 * l.crawl));
  d.nc = 0;
  for (let i = 0; d.nc < n; i++) {
    const ang = (i / Math.max(n, 1)) * Math.PI * 2 + fx.rand();
    const len = (1 + 1.6 * fx.rand()) * l.crawl;
    const h = bolt(fx, l, new THREE.Vector3(f.x, 0.05, f.z), new THREE.Vector3(f.x + Math.cos(ang) * len, 0.02, f.z + Math.sin(ang) * len), 2, 2, 0.16, 0.01, 7, 1, true, seeded(c, 40 + i), seeded(c, 60 + i), 0.7);
    if (h === null) break;
    d.crawl[d.nc++] = h;
  }
  for (const t of fx.targets) {
    if (Math.hypot(t.pos.x - f.x, t.pos.z - f.z) < 2.5) {
      fx.mark(t.object, (st) => {
        st.shock = SHOCK;
        st.burn = Math.max(st.burn, 0.4);
      });
    }
  }
}

function startChain(fx: Fx, c: CastCtx, l: Look, d: Cast): void {
  let cur = c.to.clone(), used = 0;
  d.hops = 0;
  if (c.target !== null) {
    d.order[d.hops++] = c.target;
    used = 1 << c.target;
    cur = fx.targets[c.target].pos.clone();
  }
  while (d.hops < MAX_CHAIN) {
    let best = -1, bd = 9;
    fx.targets.forEach((t, j) => {
      if (used & (1 << j)) return;
      const dd = t.pos.distanceTo(cur);
      if (dd < bd) {
        bd = dd;
        best = j;
      }
    });
    if (best < 0) break;
    used |= 1 << best;
    d.order[d.hops++] = best;
    cur = fx.targets[best].pos.clone();
  }
  d.nc = 0;
  let a = c.from.clone();
  for (let i = 0; i < d.hops; i++) {
    const t = fx.targets[d.order[i]];
    const b = new THREE.Vector3(t.pos.x, t.pos.y + 1.1, t.pos.z);
    const h = bolt(fx, l, a, b, 3, 4, l.jag * 1.25, 0.03, 8, 0, false, seeded(c, 10 + i), seeded(c, 20 + i), 0.5);
    if (h !== null) d.crawl[d.nc++] = h;
    a = b;
  }
  if (!d.nc) return;
  const first = fx.bolts.get(d.crawl[0])!, lastBolt = fx.bolts.get(d.crawl[d.nc - 1])!;
  const L = fx.lights.get(d.light);
  if (L) {
    L.range = 20;
    L.shadows = true;
    L.pos.copy(first.a);
    L.end = first.a.clone().lerp(first.b, 0.86).setY(Math.max(first.a.y, 2.2));
  }
  const H = fx.lights.get(d.hot);
  if (H) {
    H.range = 14;
    H.shadows = false;
    H.pos.set(first.b.x, 2.2, first.b.z);
    H.end = new THREE.Vector3(lastBolt.b.x, 2.2, lastBolt.b.z);
  }
}

function updateChain(fx: Fx, c: CastCtx, l: Look, d: Cast, kit: Kit, dt: number): void {
  const on = c.phase === "impact", dim = fx.reduced ? 0.35 : 1;
  if (!d.nc) return;
  d.reseed -= dt;
  const reseed = d.reseed <= 0;
  if (reseed) d.reseed = 0.06;
  const flick = on ? 0.6 + 0.4 * fx.rand() : 0;
  const decay = on ? 0 : clamp01(c.t / 0.45);
  for (let i = 0; i < d.nc; i++) {
    const h = fx.bolts.get(d.crawl[i]);
    if (!h) continue;
    h.reveal = on ? clamp01((c.t - i * 0.07) / 0.034) : 1;
    if (reseed && on) {
      h.seed = fx.seedInt();
      h.branchSeed = fx.seedInt();
    }
    h.width = on ? 0.026 + 0.018 * flick : 0.026;
    h.residual = decay;
    h.color.copy(l.core).lerp(WARM, decay);
    h.glowColor.copy(l.glowDim).lerp(l.warmGlow, decay);
    h.intensity = on ? 30 * flick * l.intensity : Math.max(0, h.intensity * Math.exp(-dt * 9));
    if (reseed && on && h.reveal >= 1 && i < d.hops) {
      const t = fx.targets[d.order[i]];
      const at = new THREE.Vector3(t.pos.x, t.pos.y + 1.1, t.pos.z);
      kit.spark.pos.copy(at);
      fx.pool.burst(kit.spark, 26 * l.sparks);
      kit.ember.pos.copy(at);
      fx.pool.burst(kit.ember, 6 * l.sparks);
      kit.ion.pos.copy(at);
      fx.pool.burst(kit.ion, 3);
      fx.mark(t.object, (st) => (st.shock = SHOCK));
    }
  }
  const I = fx.bolts.get(d.crawl[0])?.intensity ?? 0;
  const L = fx.lights.get(d.light), H = fx.lights.get(d.hot);
  if (L) L.intensity = I * 15 * dim;
  if (H) {
    H.color.copy(l.light);
    H.intensity = I * 8 * dim;
  }
}
