// Sigils for three.js games (the engine's vfx::sigils; ported from Ultra Elements' Sigils.js):
// procedural magic circles from signed distances - concentric rings, a rotating band of runes,
// a star polygon drawn one pen stroke per closed path, ticks / sunbursts / spiral arms per style,
// a halo from the union distance, grinder sparks off the outer ring. Reveal is arc length: rings
// sweep in clockwise, runes flash on as the pen passes, then the star, then the core. 8 at a time.
// Each visible sigil borrows an effect light (once `useLights` has the pool).
//
//   const s = fx.sigils.acquire({ style: "holy" });   // null when all 8 are live
//   if (s) { s.pos.copy(at); s.normal.set(0, 1, 0); s.radius = 1.5; }
//   // every frame: s.reveal (0..1), s.intensity, s.rotation; then s.release()

import * as THREE from "three/webgpu";
import {
  abs, atan, cos, Discard, dot, exp, float, floor, Fn, fract, fwidth, If, length, log, max, min, mix, pow, sin, smoothstep, step, uniform, uv, vec2, vec3,
  vec4,
} from "three/tsl";
import { shapeMaterial, type Expr, type FxShared } from "./fx";
import type { EffectLights } from "./lights";

export const MAX_SIGILS = 8;
/** A visible sigil's light: this times its intensity times its radius. */
export const LIGHT_GAIN = 1.6;

export type SigilStyle = "holy" | "arcane" | "void";
const STYLES: Record<SigilStyle, number> = { holy: 0, arcane: 1, void: 2 };
const STYLE_COLORS: Record<SigilStyle, [number, number, number]> = { holy: [1.0, 0.72, 0.3], arcane: [0.55, 0.32, 1.0], void: [0.62, 0.12, 1.0] };

export interface Sigil {
  readonly pos: THREE.Vector3;
  readonly normal: THREE.Vector3;
  radius: number;
  readonly color: THREE.Color;
  intensity: number;
  reveal: number;
  rotation: number;
  style: SigilStyle;
  seed: number;
  active: boolean;
  release(): void;
}

export interface SigilOptions {
  pos?: THREE.Vector3;
  normal?: THREE.Vector3;
  radius?: number;
  color?: THREE.Color;
  intensity?: number;
  reveal?: number;
  rotation?: number;
  style?: SigilStyle;
  seed?: number;
}

const PI = Math.PI;

// --- the drawing (TSL, inlined into one function) ----------------------------------------------

const gmod = (x: Expr, y: Expr | number): Expr => x.sub(floor(x.div(y)).mul(y));
const sat = (x: Expr): Expr => x.clamp(0, 1);
const hash11 = (q: Expr): Expr => {
  const p = fract(q.mul(0.1031)).toVar();
  p.mulAssign(p.add(33.33));
  p.mulAssign(p.add(p));
  return fract(p);
};
const hash41 = (q: Expr): Expr => {
  const p4 = fract(vec4(q).mul(vec4(0.1031, 0.103, 0.0973, 0.1099))).toVar();
  p4.addAssign(dot(p4, p4.wzxy.add(33.33)));
  return fract(p4.xxyz.add(p4.yzzw).mul(p4.zywx));
};
const seg = (p: Expr, a: [number, number] | Expr, b: [number, number] | Expr): Expr => {
  const A = Array.isArray(a) ? vec2(...a) : a;
  const B = Array.isArray(b) ? vec2(...b) : b;
  const pa = p.sub(A);
  const ba = B.sub(A);
  return length(pa.sub(ba.mul(dot(pa, ba).div(dot(ba, ba)).clamp(0, 1))));
};
const circle = (p: Expr, c: [number, number], r: number): Expr => abs(length(p.sub(vec2(...c))).sub(r));
const arc = (p: Expr, c: [number, number], r: number, a0: number, da: number): Expr => {
  const q = p.sub(vec2(...c));
  const ends = min(length(q.sub(vec2(r * Math.cos(a0), r * Math.sin(a0)))), length(q.sub(vec2(r * Math.cos(a0 + da), r * Math.sin(a0 + da)))));
  return gmod(atan(q.y, q.x).sub(a0), 2 * PI).lessThan(da).select(abs(length(q).sub(r)), ends);
};

type Seg = [number, number, number, number];
const GLYPHS: Seg[][] = [
  [[-0.25, -0.9, -0.25, 0.9], [-0.25, 0.15, 0.35, 0.6], [-0.25, -0.35, 0.35, 0.1]],
  [[0.0, -0.9, 0.0, 0.9], [0.0, 0.9, -0.38, 0.45], [0.0, 0.9, 0.38, 0.45]],
  [[0.0, 0.85, 0.4, 0.0], [0.4, 0.0, 0.0, -0.85], [0.0, -0.85, -0.4, 0.0], [-0.4, 0.0, 0.0, 0.85]],
  [[0.0, -0.9, 0.0, 0.9]],
  [[-0.3, 0.85, 0.3, 0.3], [0.3, 0.3, -0.3, -0.3], [-0.3, -0.3, 0.3, -0.85]],
  [[0.0, -0.9, 0.0, 0.9], [0.0, 0.2, -0.4, 0.8], [0.0, 0.2, 0.4, 0.8]],
  [],
  [[-0.35, -0.9, -0.35, 0.9], [0.35, -0.9, 0.35, 0.9], [-0.35, 0.3, 0.35, -0.3]],
  [[-0.4, -0.8, -0.4, 0.8], [0.4, -0.8, 0.4, 0.8], [-0.4, 0.8, 0.4, -0.8], [-0.4, -0.8, 0.4, 0.8]],
  [[0.0, -0.8, 0.0, 0.8], [-0.42, 0.0, 0.42, 0.0]],
  [[0.0, 0.85, 0.38, 0.35], [0.38, 0.35, 0.0, -0.15], [0.0, -0.15, -0.38, 0.35], [-0.38, 0.35, 0.0, 0.85], [-0.25, 0.18, 0.35, -0.9], [0.25, 0.18, -0.35, -0.9]],
  [[0.35, 0.8, -0.3, 0.0], [-0.3, 0.0, 0.35, -0.8], [0.05, 0.0, 0.42, 0.0]],
];

/** 12 runes; the distance from p (x -0.5..0.5, y -1..1) to the strokes of rune `id`. */
function glyph(id: Expr, p: Expr): Expr {
  const d = float(1e3).toVar();
  GLYPHS.forEach((segs, i) => {
    If(id.equal(i), () => {
      let e: Expr = float(1e3);
      for (const s of segs) e = min(e, seg(p, [s[0], s[1]], [s[2], s[3]]));
      if (i === 3) e = min(e, circle(p, [0, 0.3], 0.28));
      if (i === 6) e = min(arc(p, [0.12, 0], 0.55, 0.5 * PI, PI), circle(p, [0.12, 0], 0.08));
      if (i === 9) e = min(e, circle(p, [0, 0], 0.42));
      d.assign(e);
    });
  });
  return d;
}

/** The sigil's colour (before `emit`) at plane point q (|q| = 1 on the outer ring). */
function sigilColor(q: Expr, look: Expr, sty: Expr, time: Expr): Expr {
  const px = max(length(fwidth(q)).mul(0.7071), 1e-4);
  const reveal = look.w;
  const rot = sty.z;
  const seed = sty.y;
  const r = length(q);
  const cw = fract(atan(q.x, q.y.negate()).div(6.2832));
  const pO = sat(reveal.div(0.35)), pR = sat(reveal.sub(0.12).div(0.45)), pI = sat(reveal.sub(0.3).div(0.35));
  const pS = sat(reveal.sub(0.42).div(0.4)), pC = sat(reveal.sub(0.7).div(0.3));
  const ax = float(0).toVar();
  const ay = float(1e3).toVar();
  const az = float(0).toVar();
  const front = float(0).toVar();

  const line = (d: Expr, w: Expr | number, k: Expr | number) => {
    const W = float(w);
    const K = float(k);
    If(K.greaterThan(0), () => {
      const we = max(W, px.mul(0.6));
      ax.assign(max(ax, sat(we.sub(d).div(px).add(0.5)).mul(W.div(we)).mul(K)));
      ay.assign(min(ay, d));
      const wc = W.mul(0.35);
      const wce = max(wc, px.mul(0.5));
      az.assign(max(az, sat(wce.sub(d).div(px).add(0.5)).mul(wc.div(wce)).mul(K)));
    });
  };
  const sweep = (p: Expr, rr: number) => p.greaterThanEqual(1).select(float(1), sat(p.sub(cw).mul(6.2832 * rr).div(px).add(0.5)));
  const polar = (rr: number, c: Expr) => vec2(sin(c.mul(6.2832)), cos(c.mul(6.2832)).negate()).mul(rr);
  const pen = (rr: number, p: Expr) => {
    const e = q.sub(polar(rr, p));
    return p.greaterThan(0).and(p.lessThan(1)).select(exp(dot(e, e).mul(-2500)), float(0));
  };
  const ring = (rr: number, w: number, p: Expr, k: Expr | number) => {
    If(p.greaterThan(0), () => {
      const whole = p.greaterThanEqual(1).or(cw.lessThanEqual(p));
      const d = whole.select(abs(r.sub(rr)), min(length(q.sub(vec2(0, -rr))), length(q.sub(polar(rr, p)))));
      line(d, w, k);
      front.addAssign(pen(rr, p));
    });
  };
  const runes = (rotation: Expr, n: number, rc: number, hh: number, sd: Expr, p: Expr, glitch: boolean) => {
    If(abs(r.sub(rc)).lessThanEqual(hh * 1.3), () => {
      const a = fract(cw.add(rotation.div(6.2832))).mul(n);
      const cell = floor(a);
      const g = vec2(fract(a).sub(0.5).mul((6.2832 * rc) / n / hh), r.sub(rc).div(hh));
      const id = hash11(cell.mul(7.31).add(sd.mul(13.7))).mul(12).floor();
      const at = cell.add(0.5).div(n);
      const on = sat(p.sub(at).mul(n * 2).add(0.5));
      const flash = float(1).add(exp(max(p.sub(at), 0).mul(-n * 1.2)).mul(on).mul(1.5));
      let pulse: Expr = pow(max(sin(time.mul(2.2).sub(cell.mul(0.9))).mul(0.5).add(0.5), 0), 6).mul(0.5).add(0.75);
      if (glitch) pulse = pulse.mul(step(0.12, hash11(cell.add(floor(time.mul(9)).mul(3.1)))));
      line(glyph(id, g).mul(hh), 0.07 * hh, on.mul(flash).mul(pulse));
    });
  };
  const star = (rr: number, n: number, k: number, g: number, rotation: Expr, p: Expr, w: number) => {
    If(p.greaterThan(0).and(dot(q, q).lessThanEqual((rr + 0.03) * (rr + 0.03))), () => {
      const per = Math.floor(n / g);
      const st = (6.2832 * k) / n;
      for (let s = 0; s < g; s++) {
        const a0 = rotation.add((6.2832 * s) / n);
        // Corners in turn: corner m is a0 turned by m chords.
        for (let m = 0; m < per; m++) {
          const A = vec2(sin(a0.add(st * m)), cos(a0.add(st * m)).negate()).mul(rr);
          const B = vec2(sin(a0.add(st * (m + 1))), cos(a0.add(st * (m + 1))).negate()).mul(rr);
          const cp = sat(p.mul(per).sub(m));
          const E = mix(A, B, cp);
          line(seg(q, A, E), w, cp.greaterThan(0).select(float(1), float(0)));
          front.addAssign(cp.greaterThan(0).and(cp.lessThan(1)).select(exp(dot(q.sub(E), q.sub(E)).mul(-2500)), float(0)));
        }
      }
    });
  };
  const spokes = (rotation: Expr, n: number, r0: number, r1: number, major: number, ext: number, w: number, k: Expr) => {
    const a = fract(cw.add(rotation.div(6.2832))).mul(n);
    const i = floor(a.add(0.5));
    const lo = gmod(i, major).lessThan(0.5).select(float(r0 - ext), float(r0));
    const t = a.sub(i).mul(6.2832).mul(r).div(n);
    line(length(vec2(t, max(max(lo.sub(r), r.sub(r1)), 0))), w, k);
  };
  const sparks = (dir: number) => {
    const n = 96;
    const a = cw.mul(n);
    const cell = floor(a);
    const h = hash41(cell.mul(1.618).add(seed.mul(7.31)));
    const t = time.div(h.x.mul(0.45).add(0.3)).add(h.y.mul(17));
    const ph = fract(t);
    const fire = hash11(floor(t).mul(3.17).add(cell.mul(0.71)).add(seed)).lessThanEqual(0.3);
    const v: Expr = r.sub(1).mul(dir).sub(0.004).sub(ph.mul(h.z.mul(0.07).add(0.03)));
    const u: Expr = fract(a).sub(0.5).sub(h.w.sub(0.5).mul(0.5)).mul(6.2832).mul(r).div(n).add(v.mul(0.6));
    const len = ph.mul(0.03).add(0.012);
    const d = length(vec2(u, max(v, 0).add(max(v.negate().sub(len), 0))));
    const w = 0.0022;
    const we = max(float(w), px.mul(0.6));
    const k = float(1).sub(ph);
    return fire.select(sat(we.sub(d).div(px).add(0.5)).mul(we.reciprocal().mul(w)).mul(k).mul(k).mul(2.5), float(0));
  };

  const shimmer = sin(cw.mul(56.5).add(r.mul(30)).sub(time.mul(3))).mul(sin(cw.mul(31.4).sub(time.mul(1.7)))).mul(0.3).add(0.85);
  const s = sty.x;
  If(s.lessThan(0.5), () => {
    // Holy: double ring, runes, ticks, hexagram, sunburst.
    If(r.greaterThan(0.99), () => {
      front.addAssign(sparks(1).mul(pO));
    });
    ring(1.0, 0.01, pO, shimmer);
    ring(0.965, 0.0035, pO, 1);
    ring(0.82, 0.004, pR, 1);
    runes(rot, 16, 0.89, 0.042, seed, pR, false);
    If(r.greaterThan(0.77).and(r.lessThan(0.815)), () => {
      spokes(rot, 72, 0.79, 0.81, 6, 0.012, 0.0022, sweep(pR, 0.8));
    });
    ring(0.76, 0.003, pI, 1);
    star(0.76, 6, 2, 2, rot.mul(-0.6), pS, 0.0045);
    ring(0.38, 0.004, pI, 1);
    If(r.lessThan(0.36), () => {
      spokes(rot.mul(-0.6), 24, 0.17, 0.33, 2, -0.06, 0.003, pC);
    });
    ring(0.12, 0.006, pC, 1);
    line(max(r.sub(0.03), 0), 0.006, pC);
  })
    .ElseIf(s.lessThan(1.5), () => {
      // Arcane: dashed counter ring, two rune bands, heptagram.
      If(r.greaterThan(0.99), () => {
      front.addAssign(sparks(1).mul(pO));
    });
      ring(1.0, 0.009, pO, shimmer);
      const dash = step(fract(cw.mul(48).sub(time.mul(0.12))), 0.6);
      line(abs(r.sub(0.972)), 0.0035, sweep(pO, 0.972).mul(dash));
      ring(0.94, 0.003, pR, 1);
      ring(0.83, 0.004, pR, 1);
      runes(rot, 20, 0.885, 0.038, seed, pR, false);
      ring(0.8, 0.003, pI, 1);
      star(0.8, 7, 2, 1, rot.mul(-0.5), pS, 0.004);
      ring(0.5, 0.004, pI, 1);
      ring(0.42, 0.0025, pC, 1);
      runes(rot.mul(-1.4), 8, 0.36, 0.05, seed.add(3), pC, false);
      ring(0.3, 0.0025, pC, 1);
      star(0.2, 4, 1, 1, rot, pC, 0.004);
      line(max(r.sub(0.025), 0), 0.006, pC);
    })
    .Else(() => {
      // Void: broken ring, glitching runes, octagram, inward spiral arms.
      If(r.greaterThan(0.86).and(r.lessThan(1.01)), () => {
      front.addAssign(sparks(-1).mul(pO));
    });
      const gap = step(sin(cw.mul(31.4159).add(rot.mul(3))), 0.82);
      line(abs(r.sub(1)), 0.011, sweep(pO, 1).mul(gap).mul(shimmer));
      front.addAssign(pen(1, pO));
      ring(0.95, 0.003, pO, 1);
      ring(0.81, 0.004, pR, 1);
      runes(rot, 12, 0.88, 0.046, seed, pR, true);
      star(0.78, 8, 3, 1, rot.mul(-0.4), pS, 0.004);
      If(r.greaterThan(0.1).and(r.lessThan(0.66)), () => {
        const arms = 5, kk = 2.2;
        const ph = fract(cw.sub(log(r).mul(kk / 6.2832)).add(time.mul(0.08)).add(rot.div(6.2832))).mul(arms);
        const d = abs(fract(ph).sub(0.5)).mul(6.2832).mul(r).div(arms * Math.sqrt(1 + kk * kk));
        line(d, smoothstep(0.1, 0.25, r).mul(float(1).sub(smoothstep(0.45, 0.66, r))).mul(0.0035), pI);
      });
      ring(0.3, 0.003, pI, 1);
      ring(0.1, 0.008, pC, 1.4);
    });

  // Hot knots streaming round the circle and a slow flicker: the strokes burn unevenly.
  const noise = (x: Expr, period: number) => {
    const i = floor(x);
    const f0 = fract(x);
    const f = f0.mul(f0).mul(f0.mul(-2).add(3));
    return mix(hash11(gmod(i, period).add(0.37)), hash11(gmod(i.add(1), period).add(0.37)), f);
  };
  const flow = noise(cw.mul(24).sub(time.mul(1.7)).add(seed), 24).mul(0.65).add(noise(cw.mul(80).add(time.mul(4.1)).add(r.mul(13)).add(seed), 80).mul(0.35));
  const energy = flow.mul(flow).mul(1.15).add(0.45).mul(noise(time.mul(7).add(seed.mul(3)), 4096).mul(0.2).add(0.9));
  const core = az.mul(energy);
  const halo = exp(ay.div(-0.012)).mul(0.3).add(exp(ay.div(-0.05)).mul(0.07)).mul(step(ay, 1e2)).add(exp(abs(r.sub(1)).div(-0.04)).mul(0.12).mul(pO));
  const sx = ax.mul(mix(1, energy, 0.75));
  const sy = halo.mul(mix(1, energy, 0.5));
  If(sx.add(sy).add(front).lessThan(0.003), () => {
    Discard();
  });
  const c = look.xyz;
  const peak = max(c.x, max(c.y, c.z));
  // Plasma layering: a white-hot core, a saturated sheath, a deeper halo whose red spreads wider
  // than its blue; the pen front and sparks burn white.
  const deep = c.mul(c).div(max(peak, 1e-4));
  const disp = exp(vec3(0.3, 0, -0.3).mul(min(ay, 0.15).div(0.04)));
  return vec3(peak)
    .mul(core)
    .mul(2.2)
    .add(mix(c, vec3(peak), 0.12).mul(sx).mul(1.1))
    .add(mix(c, deep, 0.45).mul(sy).mul(disp))
    .add(vec3(peak).mul(front).mul(1.5));
}


interface Slot extends Sigil {
  mesh: THREE.Mesh;
  look: Expr;
  sty: Expr;
  light: number | null;
}

export class Sigils {
  private readonly slots: Slot[] = [];
  private seedState = 12345;
  private lights: EffectLights | null = null;

  constructor(
    readonly scene: THREE.Scene,
    readonly shared: FxShared,
  ) {
    const geo = new THREE.BufferGeometry();
    const corners = [-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0];
    geo.setAttribute("position", new THREE.Float32BufferAttribute(corners, 3));
    geo.setAttribute("uv", new THREE.Float32BufferAttribute([-1, -1, 1, -1, 1, 1, -1, 1], 2));
    geo.setIndex([0, 1, 2, 0, 2, 3]);
    for (let i = 0; i < MAX_SIGILS; i++) {
      const look = uniform(new THREE.Vector4());
      const sty = uniform(new THREE.Vector4());
      const color = Fn(() => {
        const q = uv().mul(1.1);
        If(length(q).greaterThan(1.1), () => {
          Discard();
        });
        return vec4(shared.emit(sigilColor(q, look, sty, shared.time)), 1);
      })();
      const mesh = new THREE.Mesh(geo, shapeMaterial("add", color));
      mesh.name = `Sigil ${i}`;
      mesh.frustumCulled = false;
      mesh.visible = false;
      scene.add(mesh);
      this.slots.push({
        pos: new THREE.Vector3(), normal: new THREE.Vector3(0, 1, 0), radius: 1.5, color: new THREE.Color(), intensity: 4, reveal: 1, rotation: 0,
        style: "holy", seed: 0, active: false, mesh, look, sty, light: null,
        release() { this.active = false; },
      });
    }
  }

  /** Gives sigils the effect-light pool, so visible ones light what's near. */
  useLights(lights: EffectLights): void {
    this.lights = lights;
  }

  /** A sigil with its style's colour and the defaults (radius 1.5, intensity 4, revealed);
   * null when all 8 are live. */
  acquire(options: SigilOptions = {}): Sigil | null {
    const h = this.slots.find((s) => !s.active);
    if (!h) return null;
    Object.assign(h, { radius: 1.5, intensity: 4, reveal: 1, rotation: 0, style: "holy" });
    h.normal.set(0, 1, 0);
    this.seedState = (Math.imul(this.seedState, 1664525) + 1013904223) >>> 0;
    h.seed = this.seedState % 1000;
    const style = options.style ?? "holy";
    h.color.setRGB(...STYLE_COLORS[style]);
    for (const [k, v] of Object.entries(options)) {
      const target = (h as unknown as Record<string, unknown>)[k];
      if (v && typeof v === "object" && "copy" in (target as object)) (target as { copy(x: unknown): void }).copy(v);
      else (h as unknown as Record<string, unknown>)[k] = v;
    }
    h.active = true;
    return h;
  }

  private readonly _t = new THREE.Vector3();
  private readonly _b = new THREE.Vector3();
  private readonly _m = new THREE.Matrix4();

  /** Each frame, after the spells (moves and draws). */
  update(_dt: number, _camera: THREE.Camera): void {
    const time = this.shared.time.value as number;
    for (const h of this.slots) {
      const on = h.active && h.intensity > 0 && h.reveal > 0;
      h.mesh.visible = on;
      if (!on) {
        if (h.light !== null) this.lights?.release(h.light);
        h.light = null;
        continue;
      }
      // The plane: x along basisFrom(n)[0], y along its [1] (as the original's), 1.1 radii
      // across for the outer glow, lifted 1.5 cm off its surface.
      const n = h.normal.lengthSq() > 0 ? h.normal.clone().normalize() : new THREE.Vector3(0, 1, 0);
      const t = Math.abs(n.y) < 0.99 ? this._t.crossVectors(n, new THREE.Vector3(0, 1, 0)).normalize() : this._t.set(1, 0, 0);
      const b = this._b.crossVectors(t, n);
      const R = h.radius * 1.1;
      this._m.makeBasis(t.clone().multiplyScalar(R), b.clone().multiplyScalar(R), n);
      this._m.setPosition(h.pos.x + n.x * 0.015, h.pos.y + n.y * 0.015, h.pos.z + n.z * 0.015);
      h.mesh.matrixAutoUpdate = false;
      h.mesh.matrix.copy(this._m);
      h.mesh.matrixWorldNeedsUpdate = true;
      const k = h.intensity;
      h.look.value.set(h.color.r * k, h.color.g * k, h.color.b * k, h.reveal);
      h.sty.value.set(STYLES[h.style] ?? 0, h.seed, h.rotation, 0);
      if (!this.lights) continue;
      if (h.light === null) h.light = this.lights.acquire();
      const L = this.lights.get(h.light);
      if (!L) continue;
      const floor = h.normal.y > 0.7;
      const flicker = 0.9 + 0.1 * Math.sin(time * 23 + h.seed) * Math.sin(time * 7.3 + h.seed * 0.37);
      L.pos.copy(h.pos).addScaledVector(n, (floor ? 0.3 : 0.2) * h.radius);
      L.end = null;
      L.range = 2.2 * h.radius + 1.5;
      L.color.copy(h.color);
      L.intensity = LIGHT_GAIN * h.intensity * Math.min(1, h.reveal * 1.5) * h.radius * flicker;
    }
  }
}
