// Star impostors for three.js games, shared by Solar Flare (its sun) and Supernova (its giant and
// its remnant): the Z3D engine's star.rs, star_core.wesl and star_corona.wesl in TSL, after Ultra
// Elements' createStars (solar-flare.glsl.js, MIT). A ray-traced photosphere (blended by its limb's
// coverage) and a corona (added light), each on a camera-facing quad sized to the sphere's
// silhouette.

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import { shapeMaterial, type Expr } from "../fx";
import type { Fx } from "../spell";

// TSL's own types fight mixed float/vector maths (see fx.ts `Expr`).
const { abs, cameraPosition, cameraProjectionMatrix, cameraViewMatrix, clamp, cross, dot, exp, float, floor, fract, fwidth, length, max, mix, normalize, positionGeometry, select, smoothstep, sqrt, uniform, varying, vec2, vec3, vec4 } = TSL as Expr;

/** What a star looks like this frame (the original's uStarA..D and colours). */
export interface StarLook {
  /** Centre xyz, photosphere radius (0: hidden). */
  a: THREE.Vector4;
  /** Granule cells per radius, spin rad/s, pulse 0..1, intensity. */
  b: THREE.Vector4;
  /** Corona gain, corona extent (radii), streamer contrast, heat haze (m). */
  c: THREE.Vector4;
  /** Seed, limb darkening 0..1, spots 0..1, pulse ring radius (radii, 0: none). */
  d: THREE.Vector4;
  core: THREE.Color;
  limb: THREE.Color;
}

export function newLook(): StarLook {
  return { a: new THREE.Vector4(), b: new THREE.Vector4(6, 0.3, 0, 1), c: new THREE.Vector4(1, 3, 0.8, 0.05), d: new THREE.Vector4(0, 0.6, 0.4, 0), core: new THREE.Color(1, 0.95, 0.85), limb: new THREE.Color(1, 0.5, 0.1) };
}

/** smoothstep that also takes falling edges (the original relies on them). */
const ss = (e0: Expr, e1: Expr, x: Expr): Expr => {
  const t = clamp(x.sub(e0).div(e1.sub(e0)), 0, 1);
  return t.mul(t).mul(float(3).sub(t.mul(2)));
};

interface StarUniforms {
  a: Expr;
  b: Expr;
  c: Expr;
  d: Expr;
  core: Expr;
  limb: Expr;
}

/** The quad at the centre plane, sized to the silhouette cone of a sphere `ext` times the
 * photosphere: [clip position, world position]. */
function quad(u: StarUniforms, ext: Expr): [Expr, Expr] {
  const r = u.a.w.mul(ext);
  const c = u.a.xyz;
  const toC = c.sub(cameraPosition);
  const d = length(toC);
  const f = toC.div(d);
  const up = select(abs(f.y).lessThan(0.99), vec3(0, 1, 0), vec3(1, 0, 0));
  const side = normalize(cross(f, up));
  const v = cross(side, f);
  const k = r.div(sqrt(max(float(1).sub(r.div(d).mul(r.div(d))), 1e-6)));
  const p = c.add(side.mul(positionGeometry.x).add(v.mul(positionGeometry.y)).mul(k));
  const hidden = u.a.w.lessThanEqual(0).or(d.lessThan(r.mul(1.05)));
  return [select(hidden, vec4(2, 2, 2, 1), cameraProjectionMatrix.mul(cameraViewMatrix).mul(vec4(p, 1))), p];
}

class Star {
  readonly u: StarUniforms;
  readonly core: THREE.Mesh;
  readonly corona: THREE.Mesh;
  busy = false;

  constructor(fx: Fx, name: string) {
    const sh = fx.shared;
    const u: StarUniforms = {
      a: uniform(new THREE.Vector4()),
      b: uniform(new THREE.Vector4(6, 0.3, 0, 1)),
      c: uniform(new THREE.Vector4(1, 3, 0.8, 0.05)),
      d: uniform(new THREE.Vector4(0, 0.6, 0.4, 0)),
      core: uniform(new THREE.Color(1, 0.95, 0.85)),
      limb: uniform(new THREE.Color(1, 0.5, 0.1)),
    };
    this.u = u;
    const geo = new THREE.PlaneGeometry(2, 2);
    const t = sh.time;

    // --- the photosphere ---
    const [clipCore, pCore] = quad(u, float(1.04));
    const wCore = varying(pCore);
    const rd = normalize(wCore.sub(cameraPosition));
    const oc = cameraPosition.sub(u.a.xyz);
    const bb = dot(oc, rd);
    const rho = sqrt(max(dot(oc, oc).sub(bb.mul(bb)), 0));
    const R = u.a.w;
    const cover = clamp(R.sub(rho).div(max(fwidth(rho), 1e-5)).add(0.5), 0, 1);
    const h = sqrt(max(R.mul(R).sub(rho.mul(rho)), 0));
    const mu = h.div(R);
    const p = cameraPosition.add(rd.mul(bb.negate().sub(h)));
    const n = p.sub(u.a.xyz).div(R);
    const ang = u.b.y.mul(t);
    const ca = TSL.cos(ang), sa = TSL.sin(ang);
    const q = vec3(ca.mul(n.x).sub(sa.mul(n.z)), n.y, sa.mul(n.x).add(ca.mul(n.z)));
    const wq = q.mul(0.8).add(vec3(u.d.x, t.mul(0.02), 0));
    const warp = vec2(sh.noise3v(wq).r, sh.noise3v(wq.add(vec3(0.37, 0.19, 0.53))).r).sub(0.5);
    const gp = q.add(vec3(warp.x, warp.y, warp.x.negate()).mul(0.3)).mul(u.b.x.mul(1.6 / 8)).add(vec3(u.d.x, 0, u.d.x.mul(0.7)));
    const gen = t.mul(0.6);
    const gf = smoothstep(0, 1, fract(gen));
    const g1 = sh.noise3v(gp.add(vec3(0, floor(gen).mul(0.413), 0))).a;
    const g2 = sh.noise3v(gp.add(vec3(0, floor(gen.add(1)).mul(0.413), 0))).a;
    const g3 = sh.noise3v(gp.mul(2.2).add(vec3(0.31, t.mul(-0.03), 0.17))).a;
    const gran = mix(g1, g2, gf).mul(0.78).add(g3.mul(0.22));
    const sup = sh.noise3v(q.mul(0.32).add(vec3(u.d.x.mul(0.37), t.mul(0.006), 0))).r;
    const fil = sh.noise3v(q.mul(0.5).add(vec3(0.71, u.d.x.mul(0.53), t.mul(0.004)))).r;
    const plage = smoothstep(0.56, 0.7, sup);
    const filament = float(1).sub(smoothstep(0.012, 0.04, abs(fil.sub(0.5)))).mul(smoothstep(0.42, 0.58, sup)).mul(float(1).sub(plage.mul(0.6)));
    const pen = smoothstep(0.69, 0.73, sup).mul(u.d.z);
    const umb = smoothstep(0.735, 0.76, sup).mul(u.d.z);
    const heat = gran.mul(gran).mul(1.05).add(0.3)
      .mul(plage.mul(float(0.18).add(float(1).sub(mu).mul(0.55))).add(1))
      .mul(float(1).sub(filament.mul(0.5)))
      .mul(float(1).sub(pen.mul(0.45)).sub(umb.mul(0.4)));
    const limb = float(1).sub(u.d.y.mul(float(1).sub(sqrt(mu))));
    const col = mix(u.limb, u.core, clamp(mu.mul(0.75).add(0.25).add(heat.sub(0.6).mul(0.25)), 0, 1)).mul(heat).mul(limb)
      .mul(u.b.w).mul(u.b.z.mul(mu.add(0.5)).add(1));
    const coreMat = shapeMaterial("blend", vec4(sh.emit(col), cover));
    coreMat.vertexNode = clipCore;
    this.core = new THREE.Mesh(geo, coreMat);
    this.core.name = `${name} star`;

    // --- the corona ---
    const E = u.c.y;
    const [clipCorona, pCorona] = quad(u, E);
    const w2 = varying(pCorona);
    const rd2 = normalize(w2.sub(cameraPosition));
    const qp = cameraPosition.add(rd2.mul(dot(u.a.xyz.sub(cameraPosition), rd2)));
    const dv = qp.sub(u.a.xyz);
    const rho2 = length(dv);
    const x = rho2.div(R);
    const dir = dv.div(max(rho2, 1e-5));
    const xo = max(x.sub(1), 0);
    const n1 = sh.noise3(dir.mul(1.4).add(u.d.x));
    const n2 = sh.noise3(dir.mul(3.7).add(vec3(0, xo.mul(0.1).sub(t.mul(0.05)), u.d.x)));
    const spic = sh.noise3(dir.mul(11).add(vec3(u.d.x, t.mul(0.15), 0)));
    const rim = exp(max(xo.sub(smoothstep(0.25, 0.85, spic).mul(0.07)), 0).div(-0.014)).mul(smoothstep(0.35, 0.75, n2).mul(1.1).add(0.15));
    const prof = rim.mul(0.5).add(exp(xo.div(-0.2)).mul(0.4)).add(exp(xo.div(-0.8)).mul(0.1));
    const st = mix(1, n1.mul(n1).mul(1.7).add(0.2).add(n2.sub(0.5).mul(0.8)), u.c.z.mul(smoothstep(0, 0.3, xo)));
    const kk = x.sub(u.d.w).add(n2.sub(0.5).mul(0.25)).div(u.d.w.mul(0.08).add(0.1));
    const ring = select(u.d.w.greaterThan(0), exp(kk.mul(kk).negate()).mul(ss(E.mul(0.8), float(1.2), u.d.w)).mul(n1.mul(1.2).add(0.3)), 0);
    const edge = ss(E, E.mul(0.55), x).mul(smoothstep(0.9, 1, x));
    const ccol = mix(u.limb.mul(vec3(1, 0.8, 0.7)), u.core, exp(xo.div(-0.06)).mul(0.5).mul(float(1).sub(rim.mul(0.5))));
    const em = ccol.mul(prof.mul(st).add(ring.mul(0.5))).mul(edge).mul(u.c.x).mul(u.b.w).mul(u.b.z.mul(0.6).add(1));
    const inside = x.lessThanEqual(E);
    const coronaMat = shapeMaterial("add", vec4(sh.emit(select(inside, em, vec3(0))), 1));
    coronaMat.vertexNode = clipCorona;
    this.corona = new THREE.Mesh(geo, coronaMat);
    this.corona.name = `${name} corona`;
    for (const m of [this.core, this.corona]) {
      m.frustumCulled = false;
      m.visible = false;
      fx.scene.add(m);
    }
  }
}

/** A pool of star impostors. */
export class Stars {
  private readonly list: Star[];

  constructor(fx: Fx, name: string, n: number) {
    this.list = Array.from({ length: n }, (_, i) => new Star(fx, `${name} ${i}`));
  }

  /** A free star, hidden until placed; null when all are taken. */
  acquire(): number | null {
    const i = this.list.findIndex((s) => !s.busy);
    if (i < 0) return null;
    this.list[i].busy = true;
    return i;
  }

  release(i: number | null): void {
    if (i === null) return;
    const s = this.list[i];
    s.busy = false;
    s.core.visible = s.corona.visible = false;
    (s.u.a.value as THREE.Vector4).w = 0;
  }

  /** Shows a star as `look` says (hidden while its radius is 0). */
  place(i: number | null, look: StarLook): void {
    if (i === null) return;
    const s = this.list[i];
    s.core.visible = s.corona.visible = look.a.w > 1e-3;
    (s.u.a.value as THREE.Vector4).copy(look.a);
    (s.u.b.value as THREE.Vector4).copy(look.b);
    (s.u.c.value as THREE.Vector4).copy(look.c);
    (s.u.d.value as THREE.Vector4).copy(look.d);
    (s.u.core.value as THREE.Color).copy(look.core);
    (s.u.limb.value as THREE.Color).copy(look.limb);
  }
}
