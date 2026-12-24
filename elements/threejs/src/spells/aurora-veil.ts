// Aurora Veil for three.js games (the Z3D engine's spells/aurora_veil.rs; after Ultra Elements'
// aurora-veil.js, MIT). A holy circle draws under the target and motes rise from it; high above,
// a quiet arc of aurora forms. Then the substorm breaks: the curtains brighten, fold and unroll,
// rays race along them and a fringe flares at their razor-sharp lower border. Line lights along
// every border light the ground; precipitation drifts down; the ground is cleansed.

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import type { Expr } from "../fx";
import type { Force } from "../pool";
import { Emitter } from "../pool";
import { premultipliedBlend, softFade } from "../scene";
import type { Sigil } from "../sigils";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";

const { abs, clamp, cos, dot, exp, float, floor, fract, max, min, mix, normalize, cameraPosition, positionGeometry, pow, select, sin, sqrt, uniform, varying, vec3, vec4 } = TSL as Expr;

const MAX_CURTAINS = 4, MAX_INST = 16, COLS = 112, ROWS = 9;
const V0 = -0.15, V1 = 1.2;
const LAYOUT = [
  [0, 0, 0, 1, 1, 1],
  [-2.8, 0.12, 0.6, 0.85, 0.8, 0.7],
  [2.6, -0.14, 1.2, 0.9, 0.72, 0.8],
  [-5.4, 0.05, 2.3, 0.8, 0.9, 0.55],
];

const sstep = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
const ss = (e0: Expr | number, e1: Expr | number, x: Expr): Expr => {
  const t = clamp(x.sub(e0).div(float(e1).sub(e0)), 0, 1);
  return t.mul(t).mul(float(3).sub(t.mul(2)));
};
const hash11 = (q: Expr): Expr => {
  const p0 = fract(q.mul(0.1031));
  const p1 = p0.mul(p0.add(33.33));
  return fract(p1.mul(p1.add(p1)));
};
const vnoise = (x: Expr): Expr => {
  const i = floor(x), f0 = fract(x);
  const f = f0.mul(f0).mul(float(3).sub(f0.mul(2)));
  return mix(hash11(i), hash11(i.add(1)), f);
};

function curtainGeometry(): THREE.BufferGeometry {
  const pos: number[] = [], idx: number[] = [];
  for (let j = 0; j <= ROWS; j++) for (let i = 0; i <= COLS; i++) pos.push(i / COLS, V0 + ((V1 - V0) * j) / ROWS, 0);
  for (let j = 0; j < ROWS; j++)
    for (let i = 0; i < COLS; i++) {
      const a = j * (COLS + 1) + i, b = a + 1, c = a + COLS + 1, d = c + 1;
      idx.push(a, b, d, a, d, c);
    }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setIndex(idx);
  return g;
}

interface Looks {
  body: Expr;
  top: Expr;
  fringe: Expr;
  scale: Expr;
  veil: Expr;
}

interface CurtainMesh {
  mesh: THREE.Mesh;
  p: Expr[];
}

/** One curtain (CURTAIN_VERT / CURTAIN_FRAG): a folded sheet, vertical rays, a razor border. */
function curtain(fx: Fx, geo: THREE.BufferGeometry, look: Looks): CurtainMesh {
  const p = [0, 1, 2, 3].map(() => uniform(new THREE.Vector4()));
  const [p0, p1, p2, p3] = p;
  const u = positionGeometry.x, v = positionGeometry.y, L = p0.w;
  const s = u.sub(0.5).mul(L);
  const ax = vec3(p1.x, 0, p1.y), pp = vec3(p1.y.negate(), 0, p1.x);
  const A = p2.y.mul(v.mul(0.3).add(1));
  const tau = p2.z.sub(v.mul(0.8)), ph = p2.x;
  const k0 = 0.17, k1 = 0.43, k2 = 1.05;
  const x0 = s.mul(k0).add(tau.mul(0.31)).add(ph), x1 = s.mul(k1).sub(tau.mul(0.83)).add(ph.mul(2.3)), x2 = s.mul(k2).add(tau.mul(1.7)).add(ph.mul(4.1));
  const fold = sin(x0).mul(1.6).add(sin(x1).mul(1.25)).add(sin(x2).mul(0.45)).mul(A);
  const dfold = cos(x0).mul(1.6 * k0).add(cos(x1).mul(1.25 * k1)).add(cos(x2).mul(0.45 * k2)).mul(A);
  const du = u.sub(0.5);
  const b = du.mul(du).mul(L).mul(0.24), db = du.mul(0.48);
  const wxz = p0.xyz.add(ax.mul(s)).add(pp.mul(fold.add(b)));
  const wy = p1.z.add(sin(s.mul(0.9).sub(p2.z.mul(1.7)).add(p2.x)).mul(0.22).add(sin(s.mul(2.7).add(p2.z.mul(3.1))).mul(0.1)).mul(float(1).sub(v))).add(v.mul(p1.w));
  const w = vec3(wxz.x, wy, wxz.z);
  const on = p3.x.greaterThan(0).and(p3.y.greaterThan(0));
  const vW = varying(w, "vAvW");
  const vN = varying(normalize(pp.sub(ax.mul(dfold.add(db)))), "vAvN");
  const vS = varying(s, "vAvS");
  const vUV = varying(positionGeometry.xy, "vAvUV");

  const E = p3.x, reveal = p3.y, fringe = p3.z, rays = p3.w, drift = p2.w;
  const uu = vUV.x, vv = vUV.y;
  const dd = abs(uu.sub(0.5)).mul(2);
  const ends = ss(1, 0.6, dd).mul(ss(reveal.mul(1.2), reveal.mul(1.2).sub(0.3), dd));
  const x = vS.add(p2.x.mul(17));
  const r0 = vnoise(x.mul(1.7).add(drift)).mul(0.5).add(vnoise(x.mul(4.3).sub(drift.mul(1.7)).add(7)).mul(0.33)).add(vnoise(x.mul(11).add(drift.mul(2.9)).add(3)).mul(0.17));
  const r = ss(0.18, 0.82, r0).mul(vnoise(x.mul(27).add(drift.mul(4))).mul(0.36).add(0.82));
  const sharp = rays.mul(2).add(1.5);
  const ray = mix(float(0.8), pow(max(r, 0), sharp).mul(sharp.add(0.6)), min(rays, 1));
  const top = vnoise(x.mul(0.8).add(drift.mul(0.4)).add(11)).mul(0.6).add(0.4);
  const border = ss(0, 0.025, vv);
  const body = exp(vv.mul(-1.5).div(top)).mul(exp(vv.mul(-5)).mul(0.55).add(0.45));
  const upper = ss(0.4, 0.75, vv).mul(ss(top.add(0.3), top.sub(0.1), vv));
  const fray = vnoise(x.mul(6).add(vv.mul(9)).sub(drift.mul(3))).mul(0.45).add(0.55);
  const col0 = look.body.mul(body).mul(ray.mul(0.8).add(0.2)).add(look.top.mul(upper).mul(ray.mul(0.85).add(0.15)).mul(fray).mul(0.07));
  const col = col0.mul(border).add(look.fringe.mul(exp(vv.mul(vv).mul(-1800))).mul(fringe).mul(ray.add(0.5)).mul(0.6));
  const cell = floor(x.mul(0.55));
  const puls = sin(fx.shared.time.mul(hash11(cell).mul(2.2).add(1.2)).add(hash11(cell.add(5)).mul(6.283))).mul(0.22).add(0.78);
  const nv = abs(dot(vN, normalize(cameraPosition.sub(vW))));
  const edge = clamp(float(0.32).div(sqrt(nv.mul(nv).add(0.03))), 0.35, 1.8);
  const soft = softFade(0.6);
  const e = col.mul(E.mul(ends).mul(puls).mul(edge).mul(look.scale)).mul(soft);
  const a = clamp(look.veil.mul(min(E, 1)).mul(ends).mul(ss(-0.15, 0.06, vv)).mul(ss(0.95, 0.3, vv)).mul(soft).mul(min(body.mul(ray.add(0.4)), 1).mul(0.7).add(0.3)), 0, 0.999);
  const m = new THREE.MeshBasicNodeMaterial();
  m.side = THREE.DoubleSide;
  m.fog = false;
  m.lights = false;
  premultipliedBlend(m);
  m.positionNode = select(on, w, vec3(0, -1e4, 0));
  m.colorNode = vec4(fx.shared.emit(vec3(0.006, 0.01, 0.03).mul(a).add(e)), a);
  const mesh = new THREE.Mesh(geo, m);
  mesh.frustumCulled = false;
  mesh.visible = false;
  mesh.renderOrder = 4;
  mesh.name = "Aurora curtain";
  fx.scene.add(mesh);
  return { mesh, p };
}

interface Look {
  curtains: number;
  length: number;
  height: number;
  base: number;
  fold: number;
  rays: number;
  speed: number;
  duration: number;
  intensity: number;
  light: number;
  precipitation: number;
  veil: number;
  color: THREE.Color;
  top: THREE.Color;
  fringe: THREE.Color;
}

function read(s: Table): Look {
  return {
    curtains: number(s, "curtains", 3),
    length: number(s, "length", 18),
    height: number(s, "height", 8),
    base: number(s, "base", 3.4),
    fold: number(s, "fold", 1),
    rays: number(s, "rays", 1),
    speed: number(s, "speed", 1),
    duration: number(s, "duration", 5.5),
    intensity: number(s, "intensity", 1),
    light: number(s, "light", 1),
    precipitation: number(s, "precipitation", 1),
    veil: number(s, "veil", 1),
    color: colour(s, "color", "#19ff66"),
    top: colour(s, "top", "#b23cff"),
    fringe: colour(s, "fringe", "#ff3fa8"),
  };
}

interface Curtain {
  c: THREE.Vector3;
  y0: number;
  H: number;
  L: number;
  w: number;
  seed: number;
  reveal: number;
  light: number | null;
}

export class Cast {
  on = false;
  centre = new THREE.Vector3();
  dir = new THREE.Vector3();
  axis = new THREE.Vector3();
  n = 0;
  E = 0;
  fold = 0;
  fringe = 0;
  tau = 0;
  drift = 0;
  driftV = 0;
  rise = 0;
  splatT = 0;
  sigil: Sigil | null = null;
  topLight: number | null = null;
  vortex: number | null = null;
  vortexF: (Force & { type: "vortex" }) | null = null;
  cur: Curtain[] = Array.from({ length: MAX_CURTAINS }, () => ({ c: new THREE.Vector3(), y0: 0, H: 0, L: 0, w: 1, seed: 0, reveal: 0, light: null }));
  motes: Emitter | null = null;
  sparkle: Emitter | null = null;
  rain: Emitter | null = null;
}

const _a = new THREE.Vector3(), _b = new THREE.Vector3();

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const rainKind = fx.pool.kind("aurora-veil.rain") ?? 0;
  const rainKit = new Emitter(rainKind, "line", 0.35, 0.35, 0);
  const look: Looks = {
    body: uniform(new THREE.Vector3(0, 1, 0.4)),
    top: uniform(new THREE.Vector3(0.6, 0.1, 1)),
    fringe: uniform(new THREE.Vector3(1, 0.1, 0.5)),
    scale: uniform(6),
    veil: uniform(0.65),
  };
  const geo = curtainGeometry();
  const meshes = Array.from({ length: MAX_INST }, () => curtain(fx, geo, look));
  const frame: number[][] = [];
  let flash = 0;

  const borderEnds = (d: Cast, k: Curtain, y: number) => {
    const h = k.L * 0.42;
    _a.copy(k.c).addScaledVector(d.axis, -h).setY(y);
    _b.copy(k.c).addScaledVector(d.axis, h).setY(y);
  };

  function release(fx: Fx, d: Cast) {
    for (const k of d.cur) {
      fx.lights.release(k.light);
      k.light = null;
      k.reveal = 0;
    }
    d.sigil?.release();
    fx.lights.release(d.topLight);
    if (d.vortex !== null) fx.pool.removeForce(d.vortex);
    d.sigil = null;
    d.topLight = d.vortex = null;
    d.on = false;
  }

  return {
    newCast: () => new Cast(),

    phase(s: Table, fx: Fx, c: CastCtx, d: Cast, name: Phase): void {
      const p = read(s);
      if (name === "charge") {
        c.durations.charge = 1.2;
        c.durations.impact = 1;
        c.durations.linger = p.duration;
        Object.assign(d, new Cast());
        d.on = true;
        const t = c.target !== null ? fx.targets[c.target] : undefined;
        if (t) d.centre.set(t.pos.x, 0, t.pos.z);
        else d.centre.set(c.to.x, 0, c.to.z);
        d.dir.set(c.dir.x, 0, c.dir.z);
        if (d.dir.lengthSq() < 1e-6) d.dir.set(0, 0, -1);
        d.dir.normalize();
        d.axis.set(-d.dir.z, 0, d.dir.x);
        d.n = Math.min(MAX_CURTAINS, Math.max(1, Math.round(p.curtains)));
        d.fold = 0.35;
        d.tau = fx.rand() * 20;
        d.drift = fx.rand() * 20;
        d.driftV = 0.3;
        for (let i = 0; i < MAX_CURTAINS; i++) {
          const k = d.cur[i], L = LAYOUT[i];
          k.L = p.length * L[4];
          k.H = p.height * L[3];
          k.y0 = p.base + L[2];
          k.w = L[5];
          k.c.copy(d.centre).addScaledVector(d.dir, L[0]).addScaledVector(d.axis, L[1] * p.length);
          k.seed = fx.rand() * 10;
          k.reveal = 0;
          k.light = null;
          if (i < d.n) {
            k.light = fx.lights.acquire();
            const l = fx.lights.get(k.light);
            if (l) {
              l.intensity = 0;
              l.color.copy(p.color);
              l.range = k.y0 + 6;
              l.shadows = i === 0;
            }
          }
        }
        d.topLight = fx.lights.acquire();
        const tl = fx.lights.get(d.topLight);
        if (tl) {
          tl.intensity = 0;
          tl.color.copy(p.top);
          tl.range = 16;
          tl.end = null;
        }
        d.sigil = fx.sigils.acquire({ style: "holy", pos: _a.set(d.centre.x, 0.02, d.centre.z), normal: new THREE.Vector3(0, 1, 0), radius: 2.4, color: p.color, intensity: 0, reveal: 0, rotation: d.tau, seed: c.seed % 1000 });
        d.motes = new Emitter(fx.pool.kind("light.mote") ?? rainKind, "ring", 2.4, 0.3, 0);
        d.sparkle = new Emitter(fx.pool.kind("arcane.sparkle") ?? rainKind, "line", 0.25, 1.2, 0);
        d.rain = rainKit.clone();
      } else if (name === "impact") {
        const I = p.intensity;
        flash = Math.max(flash, 0.1 * I);
        fx.shake += 0.16;
        if (d.sparkle) {
          for (let i = 0; i < d.n; i++) {
            const k = d.cur[i];
            borderEnds(d, k, k.y0);
            d.sparkle.pos.copy(_a);
            d.sparkle.end.copy(_b);
            d.sparkle.vel.set(0, -0.6, 0);
            fx.pool.burst(d.sparkle, 220 * p.precipitation * k.w);
          }
        }
        d.vortexF = { type: "vortex", pos: d.centre.clone(), axis: new THREE.Vector3(0, 1, 0), radius: 2, circulation: 0, lift: 0, inflow: 0.25, height: p.base + 2 };
        d.vortex = fx.pool.addForce(d.vortexF);
      } else if (name === "done") release(fx, d);
    },

    update(s: Table, fx: Fx, c: CastCtx, d: Cast, dt: number): void {
      const p = read(s), I = p.intensity;
      if (!d.on) return;
      let Et: number, foldT = 0.35, fringeT = 0, sigI: number, sigR = 1;
      if (c.phase === "charge") {
        const k = c.t / c.durations.charge;
        Et = 0.55 * sstep(0, 0.9, k);
        d.cur[0].reveal = sstep(0, 0.85, k);
        d.driftV = 0.3;
        sigR = sstep(0, 0.8, k);
        sigI = (0.5 + 1.3 * k) * I;
        if (d.motes) {
          d.motes.pos.set(d.centre.x, 0.05, d.centre.z);
          d.motes.vel.set(0, 2 + 3 * k, 0);
          fx.pool.rate(d.motes, 380 * k * p.precipitation, dt);
        }
      } else if (c.phase === "impact") {
        const t = c.t / c.durations.impact;
        Et = t < 0.3 ? 1.8 : 1.25;
        for (let i = 0; i < d.n; i++) d.cur[i].reveal = Math.max(d.cur[i].reveal, sstep(0.06 * i, 0.45 + 0.13 * i, t));
        foldT = 1.2 + 0.8 * (1 - sstep(0.2, 1, t));
        fringeT = 1 - 0.6 * t;
        d.driftV = 0.6 + 4 * (1 - sstep(0, 0.8, t));
        sigI = (1.0 + 1.0 * (1 - t)) * I;
      } else {
        const t = c.t / c.durations.linger;
        for (let i = 0; i < d.n; i++) d.cur[i].reveal = 1;
        Et = 1.15 * (1 - sstep(0.55, 1, t));
        foldT = 1.2;
        fringeT = 0.35 * (1 - t);
        d.driftV = 0.6;
        d.rise = 1.6 * sstep(0.45, 1, t);
        sigR = 1 - sstep(0.1, 0.6, t);
        sigI = I * (1 - sstep(0, 0.4, t));
      }
      d.E += (Et - d.E) * (1 - Math.exp(-dt / (Et > d.E ? 0.12 : 0.6)));
      d.fold += (foldT - d.fold) * (1 - Math.exp(-dt / 0.3));
      d.fringe += (fringeT - d.fringe) * (1 - Math.exp(-dt / 0.15));
      d.tau += dt * p.speed * (0.5 + 0.6 * d.fold);
      d.drift += dt * p.speed * d.driftV;
      if (d.sigil) {
        d.sigil.reveal = sigR;
        d.sigil.intensity = sigI;
        d.sigil.rotation = d.tau * 0.15;
        d.sigil.color.copy(p.color);
      }
      const E = d.E, live = c.phase !== "charge";
      for (let i = 0; i < d.n; i++) {
        const k = d.cur[i];
        const l = fx.lights.get(k.light);
        if (!l) continue;
        const slide = 0.22 * Math.sin(d.tau * 0.35 + i * 2.1 + k.seed), breath = 0.7 + 0.3 * Math.sin(d.tau * 0.9 + i * 1.7) * Math.sin(d.tau * 0.37 + k.seed);
        borderEnds(d, k, k.y0 + d.rise - 0.2);
        _a.lerp(_b, 0.18 + slide);
        _b.lerp(_a, (0.18 - slide) / (0.82 - slide));
        l.pos.copy(_a);
        l.end = (l.end ?? new THREE.Vector3()).copy(_b);
        l.color.copy(p.color);
        l.intensity = 4.5 * E * k.w * k.reveal * I * p.light * breath;
      }
      const tl = fx.lights.get(d.topLight);
      if (tl) {
        tl.pos.copy(d.centre).setY(p.base + d.rise + p.height * 0.55);
        tl.intensity = 2.2 * E * I * p.light;
      }
      d.splatT -= dt;
      if (live && d.splatT <= 0 && E > 0.3) {
        d.splatT = 0.35;
        for (let i = 0; i < d.n; i++) {
          const k = d.cur[i];
          borderEnds(d, k, 0);
          fx.ground.splat({ x: _a.x, z: _a.z, x2: _b.x, z2: _b.z, radius: 1.6, width: 1.6, corruption: -0.25 * E * k.reveal, pattern: "line", seed: (c.seed + i * 13) % 100 });
        }
      }
      if (live && d.rain) {
        for (let i = 0; i < d.n; i++) {
          const k = d.cur[i];
          borderEnds(d, k, k.y0 + d.rise);
          d.rain.pos.copy(_a);
          d.rain.end.copy(_b);
          d.rain.vel.set(0, -0.9, 0);
          fx.pool.rate(d.rain, 90 * p.precipitation * E * k.w * k.reveal, dt);
        }
      }
      if (d.vortexF) {
        d.vortexF.lift = 5 * E;
        d.vortexF.inflow = 1.4 * E;
      }
      if (E >= 0.002) {
        for (let i = 0; i < d.n; i++) {
          const k = d.cur[i];
          if (k.reveal < 0.002) continue;
          frame.push([k.c.x, 0, k.c.z, k.L, d.axis.x, d.axis.z, k.y0 + d.rise, k.H, k.seed, 1.1 * p.fold * d.fold, d.tau + i * 3.1, d.drift + i * 5.3, E * k.w * I, k.reveal, d.fringe, p.rays]);
        }
        (look.body.value as THREE.Vector3).set(p.color.r, p.color.g, p.color.b);
        (look.top.value as THREE.Vector3).set(p.top.r, p.top.g, p.top.b);
        (look.fringe.value as THREE.Vector3).set(p.fringe.r, p.fringe.g, p.fringe.b);
        look.veil.value = 0.65 * p.veil;
      }
    },

    tick(fx: Fx, dt: number): void {
      flash *= Math.exp(-dt * 7);
      if (flash > 1e-3) fx.kick.level += flash;
      meshes.forEach((m, i) => {
        const f = frame[i];
        m.mesh.visible = !!f;
        if (!f) return;
        for (let j = 0; j < 4; j++) (m.p[j].value as THREE.Vector4).set(f[j * 4], f[j * 4 + 1], f[j * 4 + 2], f[j * 4 + 3]);
      });
      frame.length = 0;
    },
  };
}
