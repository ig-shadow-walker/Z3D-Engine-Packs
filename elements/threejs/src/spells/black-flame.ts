// Black Flame for three.js games (hybrid, void + fire): fire that drinks light instead of giving
// it, with a violet corona and embers. See the Z3D engine's black_flame.rs for the description;
// the two are kept alike. Ported from Ultra Elements' black-flame.js (MIT, see the pack's
// LICENSE-ultra-elements). Settings, presets, timings and kinds are in black-flame.spell.toml.

import * as THREE from "three/webgpu";
import { abs, cameraPosition, cos, dot, exp, float, length, max, mix, normalize, select, sin, smoothstep, uniform, vec2, vec3 } from "three/tsl";
import type { Expr } from "../fx";
import { Emitter, type Force, type ParticlePool } from "../pool";
import type { Sigil } from "../sigils";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import type { Volume } from "../volumes";

const MAX = 2;
const clamp01 = (x: number) => Math.min(1, Math.max(0, x));
const smooth = (a: number, b: number, x: number) => {
  const t = clamp01((x - a) / (b - a));
  return t * t * (3 - 2 * t);
};

interface Mass {
  volume: Volume;
  bf: THREE.UniformNode<"vec4", THREE.Vector4>;
  bf2: THREE.UniformNode<"vec4", THREE.Vector4>;
  base: THREE.UniformNode<"vec3", THREE.Vector3>;
  rim: THREE.UniformNode<"color", THREE.Color>;
  core: THREE.UniformNode<"color", THREE.Color>;
  busy: boolean;
}

/** The flame mass: a raymarched capsule (the original's MASS_GLSL). */
function makeMass(fx: Fx, i: number): Mass {
  const bf = uniform(new THREE.Vector4(1, 1, 0, 0)), bf2 = uniform(new THREE.Vector4()), base = uniform(new THREE.Vector3());
  const rim = uniform(new THREE.Color()), core = uniform(new THREE.Color());
  const volume = fx.volumes.add({
    name: `Black flame ${i}`,
    shape: "capsule",
    maxSteps: 28,
    sample: (pw: Expr, _pl: Expr, ctx: { dt: Expr; time: Expr }) => {
      const BF: Expr = bf, BF2: Expr = bf2, BASE: Expr = base, RIM: Expr = rim, CORE: Expr = core;
      const R = BF.x, H = BF.y, tm = BF.z, die = BF2.z;
      const q = pw.sub(BASE);
      const h = q.y.div(H);
      const rad = R.mul(float(0.62).sub(h.mul(0.42)).add(exp(h.mul(-6)).mul(0.3)));
      const amp = R.mul(h.mul(0.55).add(0.28));
      const d0 = rad.sub(length(q.xz));
      const ang = BF2.y.mul(tm).mul(float(1.5).sub(h.mul(0.8)));
      const c: Expr = cos(ang), s: Expr = sin(ang);
      const xz = vec2(c.mul(q.x).sub(s.mul(q.z)), s.mul(q.x).add(c.mul(q.z)));
      const f: Expr = float(0.36).div(R);
      const np0 = vec3(xz.x, q.y.mul(0.4).sub(tm.mul(2.2)), xz.y).mul(f).add(BF.w);
      const np = np0.add(fx.shared.curl3(np0.mul(0.45).add(vec3(0, tm.mul(-0.3), BF.w))).mul(0.35));
      const n1 = fx.shared.noise3(np);
      const n2 = fx.shared.noise3(np.mul(vec3(2.2, 1.6, 2.2)).add(vec3(0.31, f.mul(tm).mul(-0.7), 0.17)));
      const detail = float(1).sub(smoothstep(0.35, 0.9, ctx.dt.div(R)));
      const d = d0.add(n1.sub(0.5).mul(2.2).mul(amp)).add(n2.sub(0.5).mul(0.7).mul(amp).mul(detail)).sub(die.mul(R).mul(0.9));
      const top = float(1).sub(smoothstep(0.55, 1.0, h.add(n1.sub(0.5).mul(1.1)).add(n2.sub(0.5).mul(0.35)).add(die.mul(0.6))));
      const body = smoothstep(0, R.mul(0.3), d).mul(top);
      const skin = select(d.lessThan(0), exp(d.div(R.mul(0.1))), exp(d.negate().div(R.mul(0.02)))).mul(top);
      const vd = normalize(cameraPosition.xz.sub(pw.xz).add(1e-4));
      const rd = q.xz.div(max(length(q.xz), 1e-3));
      const sil = float(1).sub(abs(dot(rd, vd)));
      const root = exp(max(q.y, 0).negate().div(0.22));
      const sil2 = sil.mul(sil);
      const burn = sil2.mul(sil2).mul(2.4).add(sil2.mul(0.6).mul(smoothstep(0.6, 1.0, h))).add(root.mul(1.6));
      // Outside the column (or empty): nothing.
      const inside = h.greaterThanEqual(-0.05).and(h.lessThanEqual(1.35)).and(d0.greaterThanEqual(amp.negate())).and(body.add(skin).greaterThanEqual(2e-3));
      const sb = body.mul(11).mul(BF2.w), ss = skin.mul(0.5);
      const L = mix(RIM, CORE, root.mul(0.6)).mul(n2.mul(n2).mul(1.4).add(0.3)).mul(burn);
      return {
        sigma: select(inside, sb.add(ss).div(R), float(0)),
        albedo: vec3(0),
        emission: select(inside, L.mul(ss).mul(BF2.x).div(R), vec3(0)),
      };
    },
  });
  volume.g = 0.2;
  volume.ambient = 1;
  volume.sun = 1;
  volume.visible = false;
  return { volume, bf, bf2, base, rim, core, busy: false };
}

class Emitters {
  lick!: Emitter; corona!: Emitter; ember!: Emitter; cinder!: Emitter; ground!: Emitter; moteIn!: Emitter; ash!: Emitter; smoke!: Emitter;
  constructor(pool: ParticlePool | null, from?: Emitters) {
    if (from) {
      this.lick = from.lick.clone(); this.corona = from.corona.clone(); this.ember = from.ember.clone(); this.cinder = from.cinder.clone();
      this.ground = from.ground.clone(); this.moteIn = from.moteIn.clone(); this.ash = from.ash.clone(); this.smoke = from.smoke.clone();
      return;
    }
    const k = (n: string) => pool!.kind(`black-flame.${n}`) ?? 0;
    this.lick = new Emitter(k("lick"), "shell", 0.45, 0.5, 0.7);
    this.corona = new Emitter(k("corona"), "shell", 0.5, 0.5, 0.8);
    this.ember = new Emitter(k("ember"), "shell", 0.6, 0.8, 1.1);
    this.cinder = new Emitter(k("cinder"), "sphere", 0.4, 1.6, 3.2);
    this.ground = new Emitter(k("lick"), "disk", 1.1, 0.3, 0);
    this.moteIn = new Emitter(k("void_mote"), "shell", 2.6, 0.3, -2.2);
    this.ash = new Emitter(k("void_ash"), "sphere", 0.6, 0.6, 0);
    this.smoke = new Emitter(k("void_smoke"), "sphere", 0.6, 0.5, 0);
  }
}

interface Look {
  size: number; height: number; intensity: number; absorb: number; embers: number; swirl: number; smoke: number; corruption: number;
  rim: THREE.Color; core: THREE.Color;
}

function look(s: Table): Look {
  return {
    size: number(s, "size", 1), height: number(s, "height", 1), intensity: number(s, "intensity", 1), absorb: number(s, "absorb", 1),
    embers: number(s, "embers", 1), swirl: number(s, "swirl", 1), smoke: number(s, "smoke", 1), corruption: number(s, "corruption", 1),
    rim: colour(s, "rim", "#8a3dff"), core: colour(s, "core", "#efdcff"),
  };
}

export class Cast {
  mass: Mass | null = null;
  base = new THREE.Vector3();
  em: Emitters | null = null;
  light: number | null = null;
  vortex: Extract<Force, { type: "vortex" }> | null = null;
  vortexSlot = -1;
  attract: Extract<Force, { type: "attract" }> | null = null;
  attractSlot = -1;
  sigil: Sigil | null = null;
  hitT = 0;
  ring = false;
  flick = 0;
}

function heightAt(c: CastCtx, l: Look): number {
  const T = c.age, Tc = c.durations.charge, Hm = 4.4 * l.height * l.size;
  if (T < Tc) return 0.45 * l.size * smooth(0.45, 1.0, T);
  const r = T - Tc;
  return Hm * (1 - Math.exp(-r * 7)) * (1 + 0.18 * Math.exp(-r * 2.5) * Math.sin(r * 8));
}

export function spell(_file: SpellFile, fx0: Fx): Spell<Cast> {
  const masses = Array.from({ length: MAX }, (_, i) => makeMass(fx0, i));
  const emitters = new Emitters(fx0.pool);
  const pool = fx0.pool;
  const ids = { corona: pool.kind("black-flame.corona") ?? 0, ember: pool.kind("black-flame.ember") ?? 0, cinder: pool.kind("black-flame.cinder") ?? 0 };
  const _a = new THREE.Vector3();

  function retint(fx: Fx, l: Look): void {
    const { rim, core } = l;
    fx.pool.setColors(ids.corona, core.clone().lerp(rim, 0.5), rim.clone().multiplyScalar(0.7));
    fx.pool.setColors(ids.ember, rim.clone().lerp(core, 0.3), rim.clone().multiplyScalar(0.18));
    fx.pool.setColors(ids.cinder, rim.clone().lerp(core, 0.1), rim.clone().multiplyScalar(0.15));
  }

  function splat(fx: Fx, x: number, z: number, radius: number, char: number, corruption: number, pattern: string, seed: number, width = 0): void {
    fx.ground.splat({ x, z, radius, char, corruption, glow: 0, pattern, seed: seed % 100, width });
  }

  return {
    newCast: () => new Cast(),

    phase(s: Table, fx: Fx, c: CastCtx, d: Cast, p: Phase): void {
      const l = look(s);
      retint(fx, l);
      if (p === "charge") {
        d.mass = masses.find((m) => !m.busy) ?? null;
        if (!d.mass) return;
        d.mass.busy = true;
        d.mass.volume.visible = false;
        d.base.set(c.to.x, 0, c.to.z);
        d.em = new Emitters(null, emitters);
        d.light = fx.lights.acquire();
        const L = fx.lights.get(d.light);
        if (L) {
          L.pos.copy(d.base);
          L.end = d.base.clone().setY(0.2);
          L.range = 8 * l.size;
          L.intensity = 0;
          L.shadows = true;
          L.color.copy(l.rim);
        }
        d.vortex = { type: "vortex", pos: d.base.clone(), axis: new THREE.Vector3(0, 1, 0), radius: 0.6 * l.size, circulation: 0, lift: 0, inflow: 0, height: 5 };
        d.vortexSlot = fx.pool.addForce(d.vortex);
        d.attract = { type: "attract", pos: d.base.clone(), strength: 0, softening: 0.5, swallow: 0.35, reach: 4.5 * l.size };
        d.attractSlot = fx.pool.addForce(d.attract);
        d.sigil = fx.sigils.acquire({ style: "void", pos: new THREE.Vector3(d.base.x, 0.03, d.base.z), radius: 1.9 * l.size, seed: c.seed % 997, color: l.rim, intensity: 0, reveal: 0 });
        d.hitT = 0.1;
        d.ring = false;
        d.flick = 0;
      } else if (p === "release") {
        const em = d.em;
        if (!d.mass || !em) return;
        const b = d.base;
        fx.shake += 0.3;
        if (!fx.reduced) fx.kick.addPunch(1.2, 0.08);
        fx.shocks.spawn({ pos: b.clone(), radius0: 0.3, radius1: 4.5 * l.size, duration: 0.5, thickness: 0.7, distortion: 0.05, intensity: 0, ground: true });
        em.cinder.pos.set(b.x, 0.4, b.z); em.cinder.vel.set(0, 3.5, 0); fx.pool.burst(em.cinder, 90 * l.embers);
        em.ember.pos.set(b.x, 0.5, b.z); em.ember.vel.set(0, 2.6, 0); em.ember.radius = 0.6 * l.size; fx.pool.burst(em.ember, 260 * l.embers);
        em.lick.pos.set(b.x, 0.5, b.z); em.lick.vel.set(0, 3.5, 0); em.lick.radius = 0.5 * l.size; em.lick.sizeScale = l.size; fx.pool.burst(em.lick, 60);
        splat(fx, b.x, b.z, 2.2 * l.size, 0.6, 1.4 * l.corruption, "radial", c.seed);
        fx.impacts.add("corruption", _a.set(b.x, 0.4, b.z), 2.4 * l.size, 1, 8, l.rim);
      } else if (p === "done") {
        if (d.mass) {
          d.mass.volume.visible = false;
          d.mass.busy = false;
        }
        fx.lights.release(d.light);
        if (d.vortexSlot >= 0) fx.pool.removeForce(d.vortexSlot);
        if (d.attractSlot >= 0) fx.pool.removeForce(d.attractSlot);
        d.sigil?.release();
        d.mass = null; d.light = null; d.vortex = null; d.attract = null; d.sigil = null; d.vortexSlot = d.attractSlot = -1;
      }
    },

    update(s: Table, fx: Fx, c: CastCtx, d: Cast, dt: number): void {
      const m = d.mass, em = d.em;
      if (!m || !em) return;
      const l = look(s), b = d.base;
      const T = c.age, Tc = c.durations.charge, Ti = c.durations.impact, R = 0.8 * l.size;
      const rel = T - Tc, tl = T - Tc - Ti;
      const die = smooth(0, 1.5, tl), on = 1 - die;
      const H = heightAt(c, l) * (1 - 0.55 * die);
      d.flick = 0.85 + 0.15 * Math.sin(T * 31 + Math.sin(T * 13) * 2) * Math.sin(T * 7.3);

      // The flame mass.
      const hh = Math.max(H, 0.06), v = m.volume;
      v.visible = hh > 0.05 && die < 1;
      if (v.visible) {
        const ra = R * 1.6, hy = Math.max((1.3 * hh + ra) * 0.5, ra);
        v.position.set(b.x, 1.3 * hh - hy, b.z);
        v.scale.set(ra, hy, ra);
        m.bf.value.set(R, hh, T, (c.seed % 83) * 0.41);
        m.bf2.value.set(4 * l.intensity * d.flick, 1.3 * l.swirl, die, l.absorb);
        m.base.value.set(b.x, 0, b.z);
        m.rim.value.copy(l.rim);
        m.core.value.copy(l.core);
      }

      if (d.sigil) {
        d.sigil.reveal = smooth(0, 0.85, T);
        d.sigil.intensity = 1.6 * smooth(0, 0.3, T) * (1 - smooth(0.2, 1.6, tl));
        d.sigil.rotation += dt * 0.35;
      }
      const L = fx.lights.get(d.light);
      if (L) {
        L.pos.set(b.x, 0.25, b.z);
        L.end = (L.end ?? new THREE.Vector3()).set(b.x, 0.25 + Math.max(0.2, H * 0.55), b.z);
        L.color.copy(l.rim);
        L.intensity = (T < Tc ? 4 * smooth(0.4, 1, T) : 16 * l.intensity * smooth(0, 0.12, rel) * on) * d.flick;
      }
      const k = smooth(0, 0.3, rel);
      if (d.vortex) {
        d.vortex.pos.copy(b);
        d.vortex.circulation = 7 * l.swirl * on * k;
        d.vortex.lift = 3.5 * on * k;
        d.vortex.inflow = 1.4 * on;
        d.vortex.height = H + 1;
      }
      if (d.attract) {
        d.attract.pos.set(b.x, 0.9, b.z);
        d.attract.strength = 4 * on * smooth(0.3, 1.0, T);
      }

      if (T < Tc) {
        const k = smooth(0.15, 1, T / Tc);
        em.moteIn.pos.set(b.x, 0.5, b.z); em.moteIn.radius = 2.6 * l.size; fx.pool.rate(em.moteIn, 700 * k, dt);
        em.ground.pos.set(b.x, 0.05, b.z); em.ground.radius = 0.9 * l.size; em.ground.vel.set(0, 0.8, 0); em.ground.sizeScale = 0.6 * l.size; fx.pool.rate(em.ground, 40 * k, dt);
        if (!d.ring && T > 0.25) {
          d.ring = true;
          splat(fx, b.x, b.z, 1.9 * l.size, 0, 0.9 * l.corruption, "ring", c.seed + 7, 0.3);
        }
        return;
      }

      const burn = on * smooth(0, 0.1, rel);
      if (burn > 0.01) {
        const y = H * (0.6 + 0.4 * fx.rand()), w = Math.max(0.15, 1 - y / Math.max(H, 0.1));
        em.lick.pos.set(b.x, y, b.z); em.lick.radius = R * (0.3 + 0.4 * w); em.lick.vel.set(0, 2.4, 0); em.lick.sizeScale = l.size; fx.pool.rate(em.lick, 40 * burn, dt);
        em.corona.pos.set(b.x, H * (0.75 + 0.3 * fx.rand()), b.z); em.corona.radius = 0.35 * R; em.corona.vel.set(0, 2.2, 0); em.corona.sizeScale = 0.7 * l.size;
        fx.pool.rate(em.corona, 30 * burn * l.intensity, dt);
        em.ember.pos.set(b.x, 0.3 + fx.rand() * H * 0.5, b.z); em.ember.radius = 0.7 * R; em.ember.vel.set(0, 1.4, 0); fx.pool.rate(em.ember, 150 * l.embers * burn, dt);
        em.ash.pos.set(b.x, H * 0.75, b.z); em.ash.vel.set(0, 1.6, 0); fx.pool.rate(em.ash, 30 * l.smoke * burn, dt);
      }
      if (tl > 0) {
        const k = 1 - smooth(0.3, 2.0, tl);
        em.ground.pos.set(b.x, 0.05, b.z); em.ground.radius = l.size; em.ground.vel.set(0, 0.9, 0); em.ground.sizeScale = 0.7 * l.size; fx.pool.rate(em.ground, 55 * k, dt);
        em.ember.pos.set(b.x, 0.2, b.z); em.ember.radius = 0.9 * R; em.ember.vel.set(0, 0.8, 0); fx.pool.rate(em.ember, 80 * l.embers * k, dt);
        em.smoke.pos.set(b.x, Math.max(0.6, H * 0.8), b.z); em.smoke.vel.set(0, 1.1, 0); em.smoke.sizeScale = 0.35 * l.size;
        fx.pool.rate(em.smoke, 4 * l.smoke * (1 - smooth(0.4, 1.6, tl)), dt);
      }

      d.hitT -= dt;
      if (d.hitT <= 0 && burn > 0.2) {
        d.hitT = 0.3;
        const t = c.target !== null ? fx.targets[c.target] : undefined;
        if (t && Math.hypot(t.pos.x - b.x, t.pos.z - b.z) < 1.6 * l.size) {
          fx.mark(t.object, (st) => {
            st.corrupt = Math.max(st.corrupt, 1);
            st.burn = Math.max(st.burn, 0.3);
          });
        }
        const ox = fx.rand() - 0.5, oz = fx.rand() - 0.5;
        splat(fx, b.x + ox * 1.6 * R, b.z + oz * 1.6 * R, 0.9 * l.size, 0.35, 0.5 * l.corruption, "noise", c.seed + T * 37);
      }
    },
  };
}
