// Arcane for three.js games: Arcane Barrage and Aegis (after Ultra Elements' arcane.js; the Z3D
// engine's version is the pack's spells/arcane.rs).
//
// Arcane Barrage: a runic launch circle opens in front of the caster's focus and fires its missiles
// from the rim 60 ms apart, each steered by proportional navigation with a corkscrew weave: a
// white-hot plasma knot streaked along its screen velocity, a ribbon trail with heat shimmer,
// streaking sparkles; the swarm is one line light. Each impact: a plasma burst, sparks and
// white-hot grit, a distortion shock, a scorch, a ring in the ground field.
// Aegis: a dome of energy membrane (soap-film colours, plasma filaments, refraction where it bends)
// rises from a floor circle round the target (or the caster), rings like a struck drum, ripples
// where missiles hit it and burns away crown first at the end.

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import { shapeMaterial, type Expr } from "../fx";
import type { Emitter } from "../pool";
import { Emitter as EmitterClass } from "../pool";
import { premultipliedBlend, sceneViewZ, fresnel } from "../scene";
import type { Sigil } from "../sigils";
import type { CastCtx, Fx, Spell, SpellFile, TargetInfo } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import type { Trail } from "../trails";

const {
  abs, acos, atan, attribute, cameraPosition, cameraProjectionMatrix, cameraViewMatrix, clamp, cos, cross, Discard, dot, exp, float, floor, fract, frontFacing,
  If, inverseSqrt, length, Loop, Break, max, min, mix, normalize, positionLocal, positionView, positionWorld, reflect, screenSize, screenUV, select,
  sin, smoothstep, sqrt, step, uniform, uniformArray, varying, vec2, vec3, vec4, viewportSharedTexture, int,
} = TSL as Expr;

const TAU = Math.PI * 2;
const MAX_MISSILES = 12, LAUNCH_GAP = 0.06, MAX_SHIELDS = 3, MAX_HITS = 8, MAX_POPS = 48;
const SPRITE_SLOTS = 6;
const FORM_TIME = 0.45, DISSOLVE_TIME = 0.8;
const UP = new THREE.Vector3(0, 1, 0);

// --- sprites (shared with Starfall) ---------------------------------------------------------------

/** One sprite: three vec4s its material reads (aA, aB, aV). */
export type Sprite = [number, number, number, number, number, number, number, number, number, number, number, number];

const sstepNode = (e0: number, e1: number, x: Expr): Expr => smoothstep(e0, e1, x);
export const hash11 = (q: Expr): Expr => {
  let p = fract(q.mul(0.1031));
  p = p.mul(p.add(33.33));
  p = p.mul(p.add(p));
  return fract(p);
};

/** Camera-facing quads, one per sprite, rebuilt every frame (4 corners each). */
export class SpriteMesh {
  readonly mesh: THREE.Mesh;
  private readonly geo = new THREE.BufferGeometry();
  private readonly attrs: THREE.BufferAttribute[];

  constructor(scene: THREE.Scene, name: string, readonly capacity: number, material: (a: Expr, b: Expr, v: Expr, corner: Expr) => THREE.Material) {
    const corners = new Float32Array(capacity * 12);
    const index = new Uint32Array(capacity * 6);
    for (let i = 0; i < capacity; i++) {
      corners.set([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0], i * 12);
      const o = i * 4;
      index.set([o, o + 1, o + 2, o, o + 2, o + 3], i * 6);
    }
    this.geo.setAttribute("position", new THREE.BufferAttribute(corners, 3));
    this.geo.setIndex(new THREE.BufferAttribute(index, 1));
    this.attrs = ["aA", "aB", "aV"].map((n) => {
      const a = new THREE.BufferAttribute(new Float32Array(capacity * 16), 4);
      a.setUsage(THREE.DynamicDrawUsage);
      this.geo.setAttribute(n, a);
      return a;
    });
    this.geo.setDrawRange(0, 0);
    this.mesh = new THREE.Mesh(this.geo, material(attribute("aA", "vec4"), attribute("aB", "vec4"), attribute("aV", "vec4"), attribute("position", "vec3")));
    this.mesh.name = name;
    this.mesh.frustumCulled = false;
    this.mesh.visible = false;
    scene.add(this.mesh);
  }

  draw(sprites: Sprite[]): void {
    const n = Math.min(sprites.length, this.capacity);
    const [a, b, v] = this.attrs.map((x) => x.array as Float32Array);
    for (let i = 0; i < n; i++) {
      const s = sprites[i];
      for (let k = 0; k < 4; k++) {
        const o = (i * 4 + k) * 4;
        a.set([s[0], s[1], s[2], s[3]], o);
        b.set([s[4], s[5], s[6], s[7]], o);
        v.set([s[8], s[9], s[10], s[11]], o);
      }
    }
    for (const x of this.attrs) {
      x.needsUpdate = true;
      x.clearUpdateRanges();
      x.addUpdateRange(0, n * 16);
    }
    this.geo.setDrawRange(0, n * 6);
    this.mesh.visible = n > 0;
  }
}

/** Sprite meshes handed out to casts. */
export class SpriteSlots {
  private readonly meshes: SpriteMesh[];
  private readonly busy: boolean[];
  constructor(scene: THREE.Scene, name: string, capacity: number, material: (a: Expr, b: Expr, v: Expr, corner: Expr) => THREE.Material) {
    this.meshes = Array.from({ length: SPRITE_SLOTS }, (_, i) => new SpriteMesh(scene, `${name} ${i}`, capacity, material));
    this.busy = this.meshes.map(() => false);
  }
  acquire(): number | null {
    const i = this.busy.indexOf(false);
    if (i < 0) return null;
    this.busy[i] = true;
    return i;
  }
  release(i: number | null): void {
    if (i === null) return;
    this.busy[i] = false;
    this.meshes[i].draw([]);
  }
  draw(i: number | null, sprites: Sprite[]): void {
    if (i !== null) this.meshes[i].draw(sprites);
  }
}

/** Burst sprites playing out over their life; the oldest replaced. */
export class Pops {
  private readonly list: { pos: THREE.Vector3; age: number; life: number; size: number; r: number; g: number; b: number; seed: number }[] = [];
  private head = 0;
  add(pos: THREE.Vector3, size: number, c: THREE.Color, k: number, life: number, seed: number): void {
    const p = { pos: pos.clone(), age: 0, life, size, r: c.r * k, g: c.g * k, b: c.b * k, seed };
    if (this.list.length < MAX_POPS) this.list.push(p);
    else {
      this.list[this.head] = p;
      this.head = (this.head + 1) % MAX_POPS;
    }
  }
  draw(dt: number, out: Sprite[]): void {
    for (const q of this.list) {
      if (q.age >= q.life) continue;
      q.age += dt;
      if (q.age >= q.life) continue;
      out.push([q.pos.x, q.pos.y, q.pos.z, q.size, q.r, q.g, q.b, 1 + q.age / q.life, 0, 0, 0, q.seed]);
    }
  }
  clear(): void {
    this.list.length = 0;
    this.head = 0;
  }
}

/** World size of a pixel at view depth z (projection [1][1] from the camera). */
export function pixelWorld(viewZ: Expr): Expr {
  return viewZ.mul(2).div(cameraProjectionMatrix.element(1).y.mul(screenSize.y));
}

// Arcane's sprites: missile knots (motion-streaked) and impact bursts.
function arcaneSpriteMaterial(gain: Expr): (a: Expr, b: Expr, v: Expr, corner: Expr) => THREE.Material {
  return (a, b, v, corner) => {
    const vp = cameraViewMatrix.mul(vec4(a.xyz, 1));
    const viewZ = max(vp.z.negate(), 0.05);
    const s = max(a.w, pixelWorld(viewZ).mul(4));
    const aa = a.w.div(s);
    const vel = cameraViewMatrix.mul(vec4(v.xyz, 0)).xy;
    const sp = length(vel);
    const missile = b.w.lessThan(1);
    const dir0 = select(sp.greaterThan(1e-3), vel.div(max(sp, 1e-6)), vec2(1, 0));
    const L = select(missile, min(sp.mul(0.016).div(s), 2), float(0));
    const dir = select(missile, dir0, vec2(cos(v.w), sin(v.w)));
    const x = select(corner.x.lessThan(0), float(-1).sub(L), float(1));
    const off = dir.mul(x).add(vec2(dir.y.negate(), dir.x).mul(corner.y)).mul(s);
    const clip = cameraProjectionMatrix.mul(vec4(vp.xy.add(off), vp.z, 1));
    const m = shapeMaterial("add", vec4(0));
    m.vertexNode = select(a.w.greaterThan(0), clip, vec4(2, 2, 2, 1));
    const q = varying(vec2(x, corner.y));
    const l = varying(L);
    const col = varying(b.rgb.mul(aa).mul(aa).mul(sstepNode(0.15, 0.6, viewZ)).div(L.mul(0.6).add(1)));
    const t = varying(vec2(b.w, v.w));
    const time = gain.time;
    const pnoise = (xx: Expr, period: number): Expr => {
      const i = floor(xx);
      let f = fract(xx);
      f = f.mul(f).mul(float(3).sub(f.mul(2)));
      const m0 = i.sub(floor(i.div(period)).mul(period));
      const i1 = i.add(1);
      const m1 = i1.sub(floor(i1.div(period)).mul(period));
      return mix(hash11(m0.add(0.37)), hash11(m1.add(0.37)), f);
    };
    const peak = max(col.r, max(col.g, col.b));
    const ang = atan(q.y, q.x).div(6.2832).add(0.5);
    // plasma knot
    const tf = clamp(q.x.negate().div(max(l, 1e-3)), 0, 1);
    const pk = vec2(q.x.sub(clamp(q.x, l.negate(), 0)), q.y);
    const r2k = dot(pk, pk);
    const rk = sqrt(r2k);
    const sd = t.y.mul(37);
    const tail = mix(1, 0.3, tf);
    const flick = pnoise(time.mul(31).add(sd), 4096).mul(0.4).add(0.8);
    const core = exp(r2k.mul(-110)).mul(tail).mul(flick);
    const sheath = exp(r2k.mul(-22)).mul(tail);
    let fil = pnoise(ang.mul(9).add(time.mul(2.3)).add(sd), 9).mul(0.6).add(pnoise(ang.mul(17).sub(time.mul(3.9)).add(sd.mul(2)), 17).mul(0.4));
    fil = fil.mul(fil);
    fil = fil.mul(fil).mul(fil);
    const tend = fil.mul(exp(rk.mul(-6))).mul(smoothstep(0.03, 0.14, rk)).mul(mix(1, 0.4, tf));
    const halo = float(0.012).div(vec3(r2k).mul(vec3(0.8, 1.0, 1.3)).add(0.012)).sub(0.012).mul(0.45).mul(mix(1, 0.4, tf));
    const ek = float(1).sub(r2k).pow(2);
    const knot = vec3(peak).mul(core.mul(2.6).add(sheath.mul(0.25))).add(col.mul(core.mul(0.6).add(sheath.mul(0.6)).add(tend.mul(2)).add(halo))).mul(ek);
    // plasma burst
    const r2b = dot(q, q);
    const rb = sqrt(r2b);
    const xb = clamp(t.x.sub(1), 0, 1);
    const kb = float(1).sub(xb);
    const y = vec3(rb).sub(vec3(1.035, 1.0, 0.965).mul(sqrt(xb).mul(0.8).add(0.06))).div(xb.mul(0.22).add(0.14));
    const ring = exp(y.mul(y).negate()).mul(kb).mul(kb).mul(smoothstep(0.0, 0.5, rb));
    const fl = exp(r2b.mul(-30)).mul(kb).mul(kb).mul(kb);
    const slot = floor(ang.mul(32));
    const h = hash11(slot.mul(1.31).add(t.y));
    const head = float(0.12).add(h.mul(0.5).add(0.5).mul(0.9).mul(xb));
    const u = fract(ang.mul(32)).sub(0.5).mul(6.2832).mul(rb).div(32);
    const along = clamp(rb.sub(head), -0.22, 0);
    const ray = step(0.45, h).mul(exp(u.mul(u).div(-0.0001))).mul(exp(along.mul(12))).mul(step(rb, head)).mul(kb).mul(kb);
    const eb = float(1).sub(r2b).pow(2);
    const burst = vec3(peak).mul(fl.mul(2.4).add(ray.mul(1.2))).add(col.mul(ring.mul(0.45).add(fl.mul(1.5)).add(ray.mul(0.7)))).mul(eb);
    const isKnot = t.x.lessThan(1);
    const r = select(isKnot, rk, rb);
    m.colorNode = TSL.Fn(() => {
      If(r.greaterThanEqual(1), () => {
        Discard();
      });
      return vec4(gain.emit(select(isKnot, knot, burst)), 1);
    })();
    return m;
  };
}

// --- helpers --------------------------------------------------------------------------------------

function capsuleDist(p: THREE.Vector3, a: THREE.Vector3, b: THREE.Vector3, r: number): number {
  const pa = _pa.subVectors(p, a), ba = _ba.subVectors(b, a);
  const h = Math.min(1, Math.max(0, pa.dot(ba) / Math.max(ba.dot(ba), 1e-6)));
  return pa.addScaledVector(ba, -h).length() - r;
}
const _pa = new THREE.Vector3(), _ba = new THREE.Vector3(), _ca = new THREE.Vector3(), _cb = new THREE.Vector3();

/** Distance to anything solid: the floor and the targets (capsules from base to crown). */
export function sceneDist(p: THREE.Vector3, targets: TargetInfo[]): number {
  let d = p.y;
  for (const t of targets) {
    const r = 0.35;
    _ca.copy(t.pos).y += r;
    _cb.set(t.pos.x, Math.max(t.top - r, _ca.y), t.pos.z);
    d = Math.min(d, capsuleDist(p, _ca, _cb, r));
  }
  return d;
}

interface P {
  missiles: number; speed: number; homing: number; spread: number; weave: number; sparkles: number; intensity: number; shield: number; duration: number;
  hex: number; distortion: number; pulse: number; caster: boolean; color: THREE.Color; core: THREE.Color; glow: THREE.Color;
}

function read(s: Table): P {
  return {
    missiles: Math.max(1, Math.min(MAX_MISSILES, Math.round(number(s, "missiles", 8)))),
    speed: number(s, "speed", 24), homing: number(s, "homing", 4), spread: number(s, "spread", 1), weave: number(s, "weave", 0.6),
    sparkles: number(s, "sparkles", 1), intensity: number(s, "intensity", 1), shield: number(s, "shield", 1.45), duration: number(s, "duration", 6),
    hex: number(s, "hex", 1), distortion: number(s, "distortion", 1), pulse: number(s, "pulse", 0.6), caster: s.anchor === "caster",
    color: colour(s, "color", "#ff4fd8"), core: colour(s, "core", "#ffe3fb"), glow: colour(s, "glow", "#b347ff"),
  };
}

// --- the shield (TSL) -----------------------------------------------------------------------------

interface ShieldUniforms {
  sphere: Expr; form: Expr; look: Expr; color: Expr; core: Expr; glow: Expr; wobble: Expr; inside: Expr; hitN: Expr; hits: Expr; hitC: Expr;
}

function shieldMaterial(fxs: Fx["shared"]): { material: THREE.Material; u: ShieldUniforms } {
  const u: ShieldUniforms = {
    sphere: uniform(new THREE.Vector4()), form: uniform(new THREE.Vector4()), look: uniform(new THREE.Vector4(1, 1, 2.4, 2)),
    color: uniform(new THREE.Vector3()), core: uniform(new THREE.Vector3()), glow: uniform(new THREE.Vector3()),
    wobble: uniform(0), inside: uniform(0), hitN: uniform(0),
    hits: uniformArray(Array.from({ length: MAX_HITS }, () => new THREE.Vector4()), "vec4"),
    hitC: uniformArray(Array.from({ length: MAX_HITS }, () => new THREE.Vector3()), "vec3"),
  };
  const time = fxs.time;
  const m = shapeMaterial("refract", vec4(0));
  premultipliedBlend(m);
  // the membrane, wobbling in its l = 2 mode
  const nl = normalize(positionLocal);
  m.positionNode = u.sphere.xyz.add(nl.mul(u.sphere.w).mul(u.wobble.mul(nl.y.mul(nl.y).mul(1.5).sub(0.5)).add(1)));

  const hexCell = (p: Expr): Expr => {
    const k = vec2(1.0, 1.7320508);
    const hc = floor(vec4(p, p.sub(vec2(0.5, 1.0))).div(vec4(k, k))).add(0.5);
    const h = vec4(p.sub(hc.xy.mul(k)), p.sub(hc.zw.add(0.5).mul(k)));
    return select(dot(h.xy, h.xy).lessThan(dot(h.zw, h.zw)), vec4(h.xy, hc.xy), vec4(h.zw, hc.zw.add(0.5)));
  };
  const hash12 = (p: Expr): Expr => {
    let p3 = fract(vec3(p.x, p.y, p.x).mul(0.1031));
    p3 = p3.add(dot(p3, p3.yzx.add(33.33)));
    return fract(p3.x.add(p3.y).mul(p3.z));
  };

  // emission of the membrane at unit normal n (lb = 1 - |cos|); returns [emit, alive, edge, tilt, field]
  const wall = (n: Expr, lb: Expr): Expr[] => {
    const t = time;
    const w = fxs.curl3(n.mul(0.31).add(vec3(u.form.w, t.mul(0.05), 0)));
    const p = n.mul(0.83).add(w.mul(0.12)).add(vec3(t.mul(0.025), t.mul(-0.06), u.form.w));
    const A = fxs.noise3v(p);
    const bb = fxs.noise3(p.mul(2.17).add(w.mul(0.1)).add(vec3(0.37, float(0.37).sub(t.mul(0.22)), 0.37)));
    const field = A.r;
    const ra = float(1).sub(abs(A.r.mul(2).sub(1)));
    const rb = float(1).sub(abs(bb.mul(2).sub(1)));
    const r4 = ra.mul(ra).pow(2);
    const r16 = r4.mul(r4).pow(2);
    const f4 = rb.mul(rb).pow(2);
    const f16 = f4.mul(f4).pow(2);
    const mask = smoothstep(0.3, 0.75, A.g);
    const fil = r16.mul(1.5).add(r4.mul(0.06)).add(f16.mul(0.45)).mul(mask.mul(0.85).add(0.15));
    const phi0 = acos(clamp(u.sphere.y.negate().div(u.sphere.w), -1, 1));
    const uu = clamp(float(1).sub(acos(clamp(n.y, -1, 1)).div(phi0)), 0, 1);
    const f = u.form.x.sub(uu).sub(field.sub(0.5).mul(0.2));
    const g = field.mul(0.9).add(float(1).sub(uu).mul(0.45)).add(0.05).sub(u.form.y.mul(1.45));
    const alive = step(0, f).mul(step(0, g));
    const edge = exp(f.mul(f).mul(-5000)).add(exp(f.mul(f).mul(-500)).mul(0.15))
      .add(select(u.form.y.greaterThan(0), exp(g.mul(g).mul(-6000)).add(exp(g.mul(g).mul(-600)).mul(0.15)), float(0)));
    // ripple packets
    const tilt = vec3(0).toVar();
    const crest = vec3(0).toVar();
    const spot = float(0).toVar();
    const ink = vec3(0).toVar();
    Loop(MAX_HITS, ({ i }: { i: Expr }) => {
      If(i.greaterThanEqual(int(u.hitN)), () => {
        Break();
      });
      const H = u.hits.element(i);
      const s = length(H.xyz);
      const hd = H.xyz.div(s);
      const c = clamp(dot(n, hd), -1, 1);
      const angv = acos(c);
      const fr = H.w.mul(u.look.z);
      const x = angv.sub(fr).div(0.15);
      const Am = s.mul(exp(H.w.mul(-1.4).sub(x.mul(x)))).mul(inverseSqrt(max(sin(angv), 0.15)));
      const ph = vec3(x.mul(4.2)).add(vec3(-0.22, 0.0, 0.22));
      const cr = max(cos(ph), vec3(0)).pow(4);
      crest.addAssign(cr.mul(Am));
      const away = n.mul(c).sub(hd);
      const al = length(away);
      tilt.addAssign(away.mul(Am.mul(sin(ph.y)).div(max(al, 1e-3))));
      spot.addAssign(s.mul(exp(angv.mul(angv).mul(-45).sub(H.w.mul(6)))));
      const spr = sqrt(H.w).mul(0.95).add(0.12);
      const splash = s.mul(exp(H.w.mul(-2.2))).mul(float(1).sub(smoothstep(spr.mul(0.35), spr, angv)))
        .mul(fil.mul(2.5).add(0.25).add(float(1).sub(smoothstep(0.0, 0.3, angv)).mul(0.6)));
      const upv = select(abs(hd.y).lessThan(0.9), vec3(0, 1, 0), vec3(1, 0, 0));
      const t1 = normalize(cross(hd, upv));
      const t2 = cross(hd, t1);
      const q = vec2(dot(away, t1), dot(away, t2)).mul(angv.div(max(al, 1e-4))).div(0.11);
      const hx = hexCell(q);
      const he = max(dot(abs(hx.xy), vec2(0.5, 0.8660254)), abs(hx.x));
      const ca = length(q.sub(hx.xy)).mul(0.11);
      const d = fr.sub(ca);
      const lit = smoothstep(-0.04, 0.02, d).mul(exp(max(d, 0).mul(-4.5))).mul(float(1).sub(smoothstep(0.5, 1.7, ca)));
      const hexE = s.mul(exp(H.w.mul(-1.2))).mul(lit).mul(smoothstep(0.38, 0.49, he).add(0.1)).mul(hash12(hx.zw.add(float(i).mul(7.3))).add(0.4));
      ink.addAssign(u.hitC.element(i).mul(splash.mul(2.2).add(hexE.mul(2.5).mul(u.look.x))));
    });
    const rim = lb.mul(lb).mul(lb);
    const wave = crest.g;
    const e = u.glow.mul(rim.mul(0.55).add(0.012))
      .add(mix(u.color, u.core, 0.3).mul(fil).mul(u.look.x).mul(rim.mul(1.4).add(0.3).add(wave.mul(2.5))))
      .add(u.core.mul(1.5).add(u.color).mul(crest).mul(1.1))
      .add(ink).add(u.core.mul(4).add(ink.mul(0.5)).mul(spot));
    return [e.mul(alive).add(u.core.mul(3).add(u.color.mul(2)).mul(edge)), alive, edge, tilt, field];
  };

  m.colorNode = TSL.Fn(() => {
    const inside = u.inside.greaterThan(0.5);
    If(frontFacing.equal(inside), () => {
      Discard();
    });
    const C = u.sphere.xyz;
    const R = u.sphere.w;
    const wp = positionWorld;
    const rd = normalize(wp.sub(cameraPosition));
    const n = normalize(wp.sub(C));
    const cv = dot(n, rd).negate();
    const ac = abs(cv);
    const lb = float(1).sub(ac);
    const [w0, alive, edge, tilt, field] = wall(n, lb);
    const e = w0.toVar();
    const viewZ = positionView.z.negate();
    const sceneZ = sceneViewZ(screenUV);
    const dz = max(sceneZ.sub(viewZ), 0);
    e.addAssign(u.core.mul(exp(dz.div(-0.035))).mul(2.5).add(u.color.mul(exp(dz.div(-0.18)))).mul(alive));
    If(inside.not(), () => {
      const oc = cameraPosition.sub(C);
      const b = dot(oc, rd);
      const tOut = b.negate().add(sqrt(max(b.mul(b).sub(dot(oc, oc)).add(R.mul(R)), 0)));
      const pB = cameraPosition.add(rd.mul(tOut));
      const fwd = cameraViewMatrix.transpose().mul(vec4(0, 0, -1, 0)).xyz;
      const kz = max(dot(rd, fwd), 1e-3);
      const zB = tOut.mul(kz);
      If(zB.lessThan(sceneZ).and(pB.y.greaterThan(0)), () => {
        const [wB] = wall(pB.sub(C).div(R), lb);
        e.addAssign(wB.mul(0.45));
      });
      const dzB = abs(sceneZ.sub(zB));
      e.addAssign(u.core.mul(exp(dzB.div(-0.035))).mul(1.8).add(u.color.mul(exp(dzB.div(-0.18))).mul(0.7)).mul(alive).mul(step(-0.2, pB.y)));
      const chord = clamp(min(tOut, sceneZ.div(kz)).sub(viewZ.div(kz)), 0, R.mul(2));
      e.addAssign(u.glow.mul(chord).mul(0.02).mul(alive));
    });
    // optics: thin film on the sky reflection, refraction with dispersion where it bends
    const nf = select(cv.lessThan(0), n.negate(), n);
    const F = fresnel(ac, 0.02).mul(alive);
    const y01 = clamp(wp.y.div(max(C.y.add(R), 1e-3)), 0, 1);
    const dnm = mix(120, 680, field).add(float(1).sub(y01).mul(280));
    const ct = sqrt(max(float(1).sub(float(1).sub(ac.mul(ac)).div(1.769)), 0));
    const sp = sin(vec3(dnm.mul(ct).mul(Math.PI * 2.66)).div(vec3(650, 532, 450)));
    const film = min(sp.mul(sp).mul(F).mul(4), vec3(1)).mul(u.look.w);
    const rr = reflect(rd, nf);
    const sky = vec3(0.25, 0.27, 0.32).mul(mix(0.35, 1.6, clamp(rr.y.mul(0.5).add(0.5), 0, 1)));
    const refl = sky.mul(film);
    const bend = tilt.mul(0.05).add(nf.mul(lb.mul(lb).mul(0.03).add(edge.mul(0.05)))).mul(alive.add(edge));
    const haze = fxs.curl3(wp.mul(0.45).add(vec3(0, time.mul(-0.3), u.form.w))).mul(0.006);
    const hh = cameraProjectionMatrix.element(1).y.mul(0.5).div(max(viewZ, 1e-3));
    const sc = vec2(hh.mul(screenSize.y).div(screenSize.x), hh).mul(u.look.y);
    const off0 = cameraViewMatrix.mul(vec4(bend, 0)).xy.mul(sc).negate();
    const wgt = smoothstep(0.3, 1.5, length(off0.mul(screenSize)));
    const off1 = off0.sub(cameraViewMatrix.mul(vec4(haze, 0)).xy.mul(sc).mul(wgt));
    const off = vec2(off1.x, off1.y.negate());
    const refr = vec3(
      viewportSharedTexture(screenUV.add(off.mul(0.8))).r,
      viewportSharedTexture(screenUV.add(off)).g,
      viewportSharedTexture(screenUV.add(off.mul(1.2))).b,
    );
    const col = refr.mul(float(1).sub(F)).mul(wgt).add(fxs.emit(refl.add(e.mul(u.form.z))));
    return vec4(col, float(1).sub(float(1).sub(F).mul(float(1).sub(wgt))));
  })();
  return { material: m, u };
}

// --- the spell ------------------------------------------------------------------------------------

interface Missile { pos: THREE.Vector3; vel: THREE.Vector3; off: THREE.Vector3; alive: boolean; age: number; ph: number; w: number; trail: Trail | null }
interface Hit { dir: THREE.Vector3; age: number; s: number; col: THREE.Color }
interface Shield {
  active: boolean; formed: boolean; owner: number; center: THREE.Vector3; R: number; r: number; t: number; end: number; flash: number; phase: number;
  burst: boolean; resplat: number; light: number | null; hitLight: number | null; hitK: number; sigil: Sigil | null; head: number; wob: number; wobV: number;
  hits: Hit[]; mesh: THREE.Mesh; u: ShieldUniforms;
}

interface Emitters { spark: Emitter; sparkle: Emitter; mote: Emitter; rise: Emitter; shellMote: Emitter; shellSpark: Emitter; ringSpark: Emitter; waveSpark: Emitter; deflect: Emitter }

export class Cast {
  token = 0;
  em: Emitters | null = null;
  sprite: number | null = null;
  ms: Missile[] = Array.from({ length: MAX_MISSILES }, () => ({ pos: new THREE.Vector3(), vel: new THREE.Vector3(), off: new THREE.Vector3(), alive: false, age: 0, ph: 0, w: 0, trail: null }));
  n = 0;
  launched = 0;
  landed = 0;
  light: number | null = null;
  sig: Sigil | null = null;
  flash = 0;
  kick = 0;
  shield: Shield | null = null;
  pops = new Pops();
  sprites: Sprite[] = [];
}

const _a = new THREE.Vector3(), _b = new THREE.Vector3(), _c = new THREE.Vector3(), _d = new THREE.Vector3(), _e1 = new THREE.Vector3(), _e2 = new THREE.Vector3();
const _om = new THREE.Vector3(), _t = new THREE.Vector3();

function launchCentre(c: CastCtx, out: THREE.Vector3): THREE.Vector3 {
  return out.copy(c.from).addScaledVector(c.dir, 0.45);
}

export function spell(_file: SpellFile, fx: Fx): Spell<Cast> {
  const kind = (n: string) => fx.pool.kind(`arcane.${n}`) ?? 0;
  const em0: Emitters = {
    spark: new EmitterClass(kind("spark"), "sphere", 0.05, 3.5, 3),
    sparkle: new EmitterClass(kind("sparkle"), "sphere", 0.05, 1.4, 0),
    mote: new EmitterClass(kind("mote"), "shell", 1.2, 0.1, -2.4),
    rise: new EmitterClass(kind("mote"), "ring", 1, 0.15, 0),
    shellMote: new EmitterClass(kind("mote"), "shell", 1.45, 0.05, 0.25),
    shellSpark: new EmitterClass(kind("spark"), "shell", 1.45, 0.8, 2.2),
    ringSpark: new EmitterClass(kind("spark"), "ring", 1, 1, 2.5),
    waveSpark: new EmitterClass(kind("spark"), "sphere", 0.03, 0.6, 0),
    deflect: new EmitterClass(kind("deflect"), "sphere", 0.12, 4.5, 0),
  };
  const cloneEm = (): Emitters => Object.fromEntries(Object.entries(em0).map(([k, e]) => [k, e.clone()])) as unknown as Emitters;
  const sprites = new SpriteSlots(fx.scene, "Arcane sprites", 128, arcaneSpriteMaterial(fx.shared));
  const shellGeo = new THREE.IcosahedronGeometry(1, 18);
  const shields: Shield[] = Array.from({ length: MAX_SHIELDS }, (_, i) => {
    const { material, u } = shieldMaterial(fx.shared);
    const mesh = new THREE.Mesh(shellGeo, material);
    mesh.name = `Aegis ${i}`;
    mesh.frustumCulled = false;
    mesh.visible = false;
    mesh.renderOrder = 10;
    fx.scene.add(mesh);
    return {
      active: false, formed: false, owner: 0, center: new THREE.Vector3(), R: 1, r: 1, t: 0, end: 0, flash: 0, phase: 0, burst: false, resplat: 0,
      light: null, hitLight: null, hitK: 0, sigil: null, head: 0, wob: 0, wobV: 0,
      hits: Array.from({ length: MAX_HITS }, () => ({ dir: new THREE.Vector3(), age: 0, s: 0, col: new THREE.Color() })), mesh, u,
    };
  });
  let tokens = 1;

  const shieldNear = (pos: THREE.Vector3): Shield | null => {
    let best: Shield | null = null, bd = 1e9;
    for (const sh of shields) {
      if (!sh.active || !sh.formed) continue;
      const dist = pos.distanceTo(sh.center);
      if (dist > sh.r + 0.9) continue;
      const k = Math.abs(dist - sh.r);
      if (k < bd) { bd = k; best = sh; }
    }
    return best;
  };

  const ripple = (fx: Fx, sh: Shield, pos: THREE.Vector3, s: number, tint: THREE.Color, core: THREE.Color) => {
    _d.subVectors(pos, sh.center);
    const l = _d.length();
    if (l < 1e-4) _d.set(0, 1, 0); else _d.multiplyScalar(1 / l);
    const h = sh.hits[sh.head];
    sh.head = (sh.head + 1) % MAX_HITS;
    h.dir.copy(_d); h.age = 0; h.s = s; h.col.copy(tint);
    sh.flash = Math.min(1.5, sh.flash + 0.4 * s);
    sh.wobV += 0.12 * s;
    const L = fx.lights.get(sh.hitLight);
    if (L) {
      L.pos.copy(sh.center).addScaledVector(_d, Math.max(sh.r - 0.25, 0.1));
      L.color.copy(tint).lerp(core, 0.45);
      sh.hitK = Math.min(2, sh.hitK + s);
    }
  };

  const aim = (c: CastCtx, fx: Fx, m: Missile, out: THREE.Vector3) => {
    const t = c.target !== null ? fx.targets[c.target] : null;
    if (t) out.set(t.pos.x, t.pos.y + (t.top - t.pos.y) * 0.55, t.pos.z); else out.copy(c.to);
    return out.add(m.off);
  };

  const steer = (c: CastCtx, fx: Fx, m: Missile, p: P, dt: number): boolean => {
    const tgt = aim(c, fx, m, _b);
    const r = _a.subVectors(tgt, m.pos), dist = r.length();
    const speed = m.vel.length();
    if (dist < 0.22 + speed * dt * 0.6) return true;
    const rh = r.multiplyScalar(1 / dist);
    _om.crossVectors(m.vel, rh).multiplyScalar(1 / dist);
    _d.crossVectors(_om, rh).multiplyScalar(p.homing * Math.max(speed, 4));
    _d.addScaledVector(_t.copy(rh).multiplyScalar(p.speed).sub(m.vel), 1.5 + 4 * Math.max(0, m.age - 0.5));
    const vh = _t.copy(m.vel).multiplyScalar(1 / Math.max(speed, 1e-3));
    _e1.crossVectors(vh, UP);
    if (_e1.lengthSq() < 1e-6) _e1.set(1, 0, 0);
    _e1.normalize();
    _e2.crossVectors(_e1, vh);
    const ph = m.ph + m.age * m.w, wa = p.weave * 28 * Math.min(1, dist / 4);
    _d.addScaledVector(_e1, Math.cos(ph) * wa).addScaledVector(_e2, Math.sin(ph) * wa);
    const along = _d.dot(vh);
    _d.addScaledVector(vh, -along);
    const lat = _d.length(), amax = 220;
    if (lat > amax) _d.multiplyScalar(amax / lat);
    const aimK = vh.dot(rh);
    _d.addScaledVector(vh, aimK > 0 ? (p.speed - speed) * 5 * aimK : -speed * 1.5 * -aimK);
    m.vel.addScaledVector(_d, dt);
    m.pos.addScaledVector(m.vel, dt);
    m.age += dt;
    return m.age > 0.05 && sceneDist(m.pos, fx.targets) < 0.06;
  };

  const launch = (c: CastCtx, fx: Fx, d: Cast, i: number, p: P) => {
    const m = d.ms[i];
    _e1.crossVectors(c.dir, UP);
    if (_e1.lengthSq() < 1e-6) _e1.set(1, 0, 0);
    _e1.normalize();
    _e2.crossVectors(_e1, c.dir);
    const a = (i / d.n) * TAU + (c.seed % 628) * 0.01 + (fx.rand() - 0.5) * 0.5;
    _c.copy(_e1).multiplyScalar(Math.cos(a)).addScaledVector(_e2, Math.sin(a));
    launchCentre(c, m.pos).addScaledVector(_c, 0.55);
    m.vel.copy(_c).multiplyScalar((4 + 3 * fx.rand()) * p.spread).addScaledVector(c.dir, 4)
      .addScaledVector(UP, (0.5 + 1.5 * fx.rand()) * p.spread)
      .add(_t.set(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).multiplyScalar(1.5));
    m.off.set(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).multiplyScalar(c.target !== null ? 0.45 : 0.9);
    if (c.target === null) m.off.y = 0;
    m.age = 0; m.alive = true;
    m.ph = fx.rand() * TAU;
    m.w = (7 + 5 * fx.rand()) * (fx.rand() < 0.5 ? -1 : 1);
    m.trail = fx.trails.acquire();
    const tr = m.trail;
    if (tr) {
      tr.width = 0.016; tr.intensity = 2.6 * p.intensity; tr.glow = 9; tr.glowIntensity = 0.12; tr.fadeTime = 0.13; tr.spacing = 0.08;
      tr.distortion = 0.04 * p.distortion; tr.color.copy(p.color).lerp(p.core, 0.35);
    }
    d.pops.add(m.pos, 0.45, p.color, 6 * p.intensity, 0.2, fx.rand() * TAU);
    const em = d.em!;
    em.spark.pos.copy(m.pos); em.spark.vel.copy(m.vel).multiplyScalar(0.3); fx.pool.burst(em.spark, 14 * p.sparkles);
    em.spark.vel.set(0, 0, 0);
    d.flash = Math.max(d.flash, 0.5);
  };

  const land = (c: CastCtx, fx: Fx, d: Cast, m: Missile, p: P) => {
    m.alive = false;
    d.landed++;
    m.trail?.release(); m.trail = null;
    const sh = shieldNear(m.pos);
    if (sh) ripple(fx, sh, m.pos, 0.9, p.color, p.core);
    _e1.copy(m.vel).normalize();
    const em = d.em!;
    em.spark.pos.copy(m.pos); em.spark.vel.copy(_e1).multiplyScalar(-2.2); fx.pool.burst(em.spark, 30 * p.sparkles);
    em.spark.vel.set(0, 0, 0);
    em.deflect.pos.copy(m.pos); em.deflect.vel.copy(_e1).multiplyScalar(-2.6); fx.pool.burst(em.deflect, 34 * p.sparkles);
    em.deflect.vel.set(0, 0, 0);
    d.pops.add(m.pos, 0.7, p.color, 2.2 * p.intensity, 0.28, fx.rand() * TAU);
    if (!sh) fx.impacts.add("scorch", m.pos, 0.32, 0.35, 7, new THREE.Color(1, 0.4, 0.1));
    fx.shocks.spawn({ pos: m.pos.clone(), radius0: 0.05, radius1: 1.1, duration: 0.28, thickness: 0.22, distortion: 0.03 * p.distortion, color: p.color.clone(), intensity: 1.5 * p.intensity, ground: false });
    if (m.pos.y < 2.2) fx.ground.splat({ x: m.pos.x, z: m.pos.z, radius: 0.55, glow: 0.12, corruption: 0.12, heat: 0.35, char: 0.3, pattern: "noise", seed: (c.seed + d.landed * 17) % 100 });
    if (d.landed === 1 || d.landed === d.n) fx.impacts.add("holy", m.pos, 0.8, 0.6, 1.5, p.color);
    const t = c.target !== null ? fx.targets[c.target] : null;
    if (!sh && t) fx.mark(t.object, (s) => (s.shock = Math.max(s.shock, 0.15)));
    fx.shake += 0.05;
    c.pos.copy(m.pos);
    const L = fx.lights.get(d.light);
    if (L) { L.pos.copy(m.pos); L.end = m.pos.clone(); d.flash = 1; }
  };

  const release = (fx: Fx, d: Cast) => {
    for (const m of d.ms) { m.alive = false; m.trail?.release(); m.trail = null; }
    d.n = d.launched = d.landed = 0;
    const sh = d.shield;
    if (sh && sh.owner === d.token) {
      fx.lights.release(sh.light); fx.lights.release(sh.hitLight); sh.sigil?.release();
      sh.light = sh.hitLight = null; sh.sigil = null;
      sh.active = sh.formed = false; sh.owner = 0;
      sh.mesh.visible = false;
    }
    fx.lights.release(d.light); d.sig?.release();
    d.shield = null; d.light = null; d.sig = null;
    sprites.release(d.sprite); d.sprite = null;
  };

  const aegisCharge = (c: CastCtx, fx: Fx, p: P, d: Cast) => {
    c.durations.charge = 0.4; c.durations.impact = 0.35; c.durations.linger = p.duration + 2;
    const sh = shields.find((s) => !s.active) ?? null;
    d.shield = sh;
    if (!sh) { c.durations.linger = 0; return; }
    const R = p.caster ? Math.max(p.shield, 1.4) : p.shield;
    const t = c.target !== null ? fx.targets[c.target] : null;
    if (p.caster) _a.set(c.from.x, 0, c.from.z);
    else if (t) _a.set(t.pos.x, 0, t.pos.z);
    else _a.set(c.to.x, 0, c.to.z);
    const center = _a.clone().setY(0.55 * R);
    for (const s of shields) if (s !== sh && s.active && s.formed && s.center.distanceToSquared(center) < 0.25) s.end = Math.min(s.end, s.t + 0.6);
    Object.assign(sh, { active: true, formed: false, owner: d.token, R, r: R, t: 0, end: FORM_TIME + p.duration, flash: 0, burst: false, resplat: 0, head: 0, hitK: 0, wob: 0, wobV: 0, phase: fx.rand() });
    sh.center.copy(center);
    for (const h of sh.hits) h.s = 0;
    c.pos.copy(center);
    sh.sigil = fx.sigils.acquire({ style: "arcane", pos: new THREE.Vector3(center.x, 0.02, center.z), normal: UP.clone(), radius: 0.835 * R * 1.15, color: p.color.clone(), intensity: 0, reveal: 0, rotation: 0, seed: c.seed % 1000 });
    sh.light = fx.lights.acquire();
    const L = fx.lights.get(sh.light);
    if (L) { L.range = 3.2 * R; L.intensity = 0; L.color.copy(p.color); L.pos.copy(center).addScaledVector(UP, 0.35 * R); L.end = null; }
  };

  const aegisForm = (c: CastCtx, fx: Fx, p: P, d: Cast) => {
    const sh = d.shield;
    if (!sh || sh.owner !== d.token) return;
    c.pos.copy(sh.center);
    sh.formed = true; sh.t = 0; sh.flash = 1.2; sh.wob = -0.05; sh.wobV = 0.4;
    sh.hitLight = fx.lights.acquire();
    const H = fx.lights.get(sh.hitLight);
    if (H) { H.range = 2.6 * sh.R; H.shadows = true; H.intensity = 0; H.color.copy(p.color).lerp(p.core, 0.5); H.pos.copy(sh.center); H.end = null; }
    const rf = 0.835 * sh.R;
    fx.shocks.spawn({ pos: new THREE.Vector3(sh.center.x, 0.05, sh.center.z), radius0: rf * 0.5, radius1: rf * 3, duration: 0.45, thickness: 0.5, distortion: 0.04 * p.distortion, color: p.color.clone(), intensity: 2 * p.intensity, ground: true });
    const em = d.em!;
    em.ringSpark.pos.set(sh.center.x, 0.08, sh.center.z); em.ringSpark.radius = rf; em.ringSpark.vel.set(0, 2.5, 0);
    fx.pool.burst(em.ringSpark, 160 * p.sparkles);
    fx.ground.splat({ x: sh.center.x, z: sh.center.z, radius: rf, glow: 0.7, corruption: 0.3, pattern: "ring", seed: c.seed % 100 });
    fx.shake += 0.15;
    d.kick += fx.reduced ? Math.min(0.08 * p.intensity, 0.15) : 0.08 * p.intensity;
  };

  const updateBarrage = (c: CastCtx, fx: Fx, p: P, d: Cast, dt: number) => {
    const k = c.phase === "charge" ? c.t / c.durations.charge : 1;
    const fade = c.phase === "linger" ? Math.max(0, 1 - c.t / c.durations.linger) : 1;
    d.flash = Math.max(0, d.flash - dt * 6);
    if (d.sig) {
      const close = c.phase === "charge" ? 1 : c.phase === "travel" ? Math.min(1, Math.max(0, 1 - (c.t - d.n * LAUNCH_GAP) / 0.35)) : 0;
      launchCentre(c, d.sig.pos);
      d.sig.reveal = Math.min(1, k * 1.25);
      d.sig.intensity = (2.6 + 2 * k + 4 * d.flash) * p.intensity * close;
      d.sig.rotation = c.age * 0.9;
    }
    const em = d.em!;
    const L = fx.lights.get(d.light);
    if (c.phase === "charge") {
      launchCentre(c, em.mote.pos); fx.pool.rate(em.mote, 500 * k * p.sparkles, dt);
      if (L) { launchCentre(c, L.pos); L.end = L.pos.clone(); L.intensity = 6 * k * p.intensity; }
      return;
    }
    let n = 0, first: Missile | null = null, last: Missile | null = null;
    if (c.phase === "travel") for (let i = 0; i < d.launched; i++) {
      const m = d.ms[i];
      if (!m.alive) continue;
      m.trail?.push(m.pos);
      em.sparkle.pos.copy(m.pos); em.sparkle.vel.copy(m.vel).multiplyScalar(-0.15); fx.pool.rate(em.sparkle, 90 * p.sparkles, dt);
      if (!first) first = m;
      last = m;
      n++;
      const I = 5 * p.intensity;
      d.sprites.push([m.pos.x, m.pos.y, m.pos.z, 0.42 * (1 + 0.15 * Math.sin(m.age * 40 + m.ph)), p.color.r * I, p.color.g * I, p.color.b * I, (m.ph / TAU) * 0.999, m.vel.x, m.vel.y, m.vel.z, m.ph]);
    }
    if (L) {
      if (n > 0 && d.flash < 0.3 && first && last) {
        const kk = Math.min(1, dt * 12);
        L.pos.lerp(first.pos, kk);
        L.end = (L.end ?? L.pos.clone()).lerp(last.pos, kk);
      }
      L.intensity = (n > 0 ? 8 + 2.4 * n : 2 * fade) * p.intensity + 20 * d.flash * p.intensity;
    }
  };

  const updateAegis = (c: CastCtx, fx: Fx, p: P, d: Cast, dt: number) => {
    const sh = d.shield;
    if (!sh || sh.owner !== d.token) return;
    const em = d.em!;
    const rf = 0.835 * sh.R;
    if (c.phase === "charge") {
      const k = c.t / c.durations.charge;
      if (sh.sigil) { sh.sigil.reveal = k; sh.sigil.intensity = 4 * p.intensity; sh.sigil.rotation = c.age * 0.6; }
      em.rise.pos.set(sh.center.x, 0.05, sh.center.z); em.rise.radius = rf; em.rise.vel.set(0, 1.6 + 2 * k, 0);
      fx.pool.rate(em.rise, 500 * k * p.sparkles, dt);
      const L = fx.lights.get(sh.light);
      if (L) L.intensity = 6 * k * p.intensity;
      return;
    }
    if (!sh.formed) return;
    sh.t += dt;
    sh.flash = Math.max(0, sh.flash - dt * 2.5);
    const t = sh.t;
    const om = TAU * 2.4;
    sh.wobV += (-om * om * sh.wob - 2 * 0.16 * om * sh.wobV) * dt;
    sh.wob = Math.max(-0.08, Math.min(0.08, sh.wob + sh.wobV * dt));
    const dis = Math.min(1, Math.max(0, 1 - (sh.end - t) / DISSOLVE_TIME));
    if (dis > 0 && !sh.burst) {
      sh.burst = true;
      em.shellMote.pos.copy(sh.center); em.shellMote.radius = sh.r; em.shellMote.radial = 1.2; fx.pool.burst(em.shellMote, 400 * p.sparkles);
      em.shellMote.radial = 0.25;
    }
    if (t >= sh.end) { c.durations.linger = 0; sh.formed = false; sh.mesh.visible = false; return; }
    const riseK = Math.min(1, t / FORM_TIME), uF = Math.min(1, 1.25 * (1 - (1 - riseK) ** 2));
    if (uF < 1) {
      const pol = (1 - uF) * Math.acos(Math.max(-1, Math.min(1, -sh.center.y / sh.r))), yF = sh.center.y + sh.r * Math.cos(pol);
      em.ringSpark.pos.set(sh.center.x, yF, sh.center.z); em.ringSpark.radius = sh.r * Math.sin(pol);
      em.ringSpark.vel.set(0, 1.2, 0); fx.pool.rate(em.ringSpark, 420 * p.sparkles, dt);
    }
    if (dis > 0) { em.shellSpark.pos.copy(sh.center); em.shellSpark.radius = sh.r; fx.pool.rate(em.shellSpark, 500 * p.sparkles * (1 - dis), dt); }
    let hb: Hit | null = null;
    for (const h of sh.hits) if (h.s > 0 && h.age < 0.9 && (!hb || h.age < hb.age)) hb = h;
    if (hb && dis === 0) {
      const th = hb.age * 2.4;
      if (th < 2.8) {
        _e1.crossVectors(hb.dir, Math.abs(hb.dir.y) < 0.9 ? UP : _t.set(1, 0, 0)).normalize();
        _e2.crossVectors(hb.dir, _e1);
        const az = fx.rand() * TAU, ca = Math.cos(az), sa = Math.sin(az);
        _c.copy(_e1).multiplyScalar(ca).addScaledVector(_e2, sa);
        _d.copy(hb.dir).multiplyScalar(Math.cos(th)).addScaledVector(_c, Math.sin(th));
        _a.copy(sh.center).addScaledVector(_d, sh.r);
        if (_a.y > 0.05) {
          _b.copy(hb.dir).multiplyScalar(-Math.sin(th)).addScaledVector(_c, Math.cos(th));
          em.waveSpark.pos.copy(_a); em.waveSpark.vel.copy(_b).multiplyScalar(3.5).addScaledVector(_d, 1.5);
          fx.pool.burst(em.waveSpark, 4 * hb.s * p.sparkles * Math.exp(-2 * hb.age));
        }
      }
    }
    if (dis === 0 && fx.rand() < p.pulse * dt) {
      _a.set(fx.rand() - 0.5, 0.1 + 0.8 * fx.rand(), fx.rand() - 0.5).normalize().multiplyScalar(sh.r).add(sh.center);
      ripple(fx, sh, _a, 0.45, p.color, p.core);
    }
    em.shellMote.pos.copy(sh.center); em.shellMote.radius = sh.r * 1.01; fx.pool.rate(em.shellMote, 40 * p.sparkles * (1 - dis), dt);
    sh.resplat -= dt;
    if (sh.resplat <= 0 && dis === 0) {
      sh.resplat = 1.5;
      fx.ground.splat({ x: sh.center.x, z: sh.center.z, radius: rf, glow: 0.25, pattern: "ring", seed: (c.seed + Math.floor(t)) % 100 });
    }
    if (sh.sigil) { sh.sigil.intensity = 4 * p.intensity * Math.max(0, 1 - t / 0.8); sh.sigil.rotation = c.age * 0.6; }
    const L = fx.lights.get(sh.light);
    if (L) L.intensity = ((9 + 22 * sh.flash) * riseK * (1 - dis) + 20 * dis * (1 - dis)) * p.intensity;
    sh.hitK *= Math.exp(-dt / 0.14);
    const H = fx.lights.get(sh.hitLight);
    if (H) H.intensity = 28 * sh.hitK * p.intensity;
    // the shell's uniforms
    const u = sh.u;
    const rise = 1.25 * (1 - (1 - riseK) ** 2);
    const breathe = 0.93 + 0.07 * Math.sin(t * 5.1 + sh.phase * 9) * Math.sin(t * 2.3);
    u.sphere.value.set(sh.center.x, sh.center.y, sh.center.z, sh.r);
    u.form.value.set(rise, dis, p.intensity * (1 + 0.35 * sh.flash) * breathe * (1 + 0.5 * dis), sh.phase * 7.3);
    u.look.value.set(p.hex, p.distortion, 2.4, 2);
    u.color.value.set(p.color.r, p.color.g, p.color.b);
    u.core.value.set(p.core.r, p.core.g, p.core.b);
    u.glow.value.set(p.glow.r, p.glow.g, p.glow.b);
    u.wobble.value = sh.wob;
    u.inside.value = fx.camera.distanceToSquared(sh.center) < sh.r * sh.r ? 1 : 0;
    let nh = 0;
    for (const h of sh.hits) {
      if (h.s > 0) { h.age += dt; if (h.age > 3) h.s = 0; }
      if (h.s <= 0) continue;
      (u.hitC.array[nh] as THREE.Vector3).set(h.col.r, h.col.g, h.col.b);
      (u.hits.array[nh++] as THREE.Vector4).set(h.dir.x * h.s, h.dir.y * h.s, h.dir.z * h.s, h.age);
    }
    u.hitN.value = nh;
    sh.mesh.visible = true;
  };

  return {
    newCast: () => new Cast(),

    phase(s, fx, c, d, name) {
      const p = read(s);
      if (name === "charge") {
        const k = (n: string) => fx.pool.kind(`arcane.${n}`);
        const ks = k("spark"), kl = k("sparkle"), km = k("mote");
        if (ks !== undefined) fx.pool.setColors(ks, p.core, p.color);
        if (kl !== undefined) fx.pool.setColors(kl, p.core, p.glow);
        if (km !== undefined) fx.pool.setColors(km, p.core, p.color);
        d.token = tokens++;
        d.em = cloneEm();
        d.flash = 0;
        d.kick = 0;
        d.pops.clear();
        d.sprite = sprites.acquire();
        if (c.form === "Aegis") { aegisCharge(c, fx, p, d); return; }
        d.n = p.missiles; d.launched = 0; d.landed = 0;
        for (const m of d.ms) { m.alive = false; m.trail = null; }
        d.light = fx.lights.acquire();
        const L = fx.lights.get(d.light);
        if (L) { L.range = 9; L.intensity = 0; L.color.copy(p.color); launchCentre(c, L.pos); L.end = L.pos.clone(); }
        d.sig = fx.sigils.acquire({ style: "arcane", pos: launchCentre(c, new THREE.Vector3()), normal: c.dir.clone(), radius: 0.8, color: p.color.clone(), intensity: 0, reveal: 0, rotation: 0, seed: c.seed % 1000 });
      } else if (name === "release") {
        if (c.form !== "Aegis") fx.shake += 0.08;
      } else if (name === "impact") {
        if (c.form === "Aegis") aegisForm(c, fx, p, d);
      } else if (name === "done") release(fx, d);
    },

    travel(s, fx, c, d, dt) {
      if (c.form === "Aegis") return true;
      const p = read(s);
      while (d.launched < d.n && c.t >= d.launched * LAUNCH_GAP) launch(c, fx, d, d.launched++, p);
      for (let i = 0; i < d.launched; i++) {
        const m = d.ms[i];
        if (m.alive && (steer(c, fx, m, p, dt) || c.t > 6)) land(c, fx, d, m, p);
      }
      return d.landed >= d.n;
    },

    update(s, fx, c, d, dt) {
      const p = read(s);
      d.sprites.length = 0;
      if (c.form === "Aegis") updateAegis(c, fx, p, d, dt);
      else updateBarrage(c, fx, p, d, dt);
      d.kick *= Math.exp(-dt * 7);
      fx.kick.level += d.kick;
      d.pops.draw(dt, d.sprites);
      sprites.draw(d.sprite, d.sprites);
    },
  };
}

