// Thunderstorm for three.js games (the Z3D engine's spells/thunderstorm.rs; after Ultra Elements'
// thunderstorm.js, MIT). A dark deck spreads overhead and turns, flickering inside; the first
// strike and the gust front land together and the rain comes in sheets round the cell; strikes,
// restrikes and spider lightning keep coming; the floor soaks; the rain thins and the deck erodes.
// Nothing glows but the bolts: rain and cloud are lit by the sky and the flashes, and while the
// deck is overhead the scene's sun and sky light dim (restored exactly afterwards).

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import type { Expr } from "../fx";
import { Emitter } from "../pool";
import { fragmentViewZ, premultipliedBlend, sceneColor, sceneViewZ } from "../scene";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";

// TSL taken untyped here: its types fight the original's mixed float/vector maths.
const {
  abs, atan, attribute, Break, cameraPosition, cameraProjectionMatrix, cameraViewMatrix, clamp, cross, Discard, dot, exp, float, floor, Fn, fract, If, instanceIndex, int, length, Loop, max, min, mix, normalize, positionGeometry, positionWorld, pow, reflect, screenCoordinate, screenSize, screenUV, select, sin, cos, sqrt, step, texture, uniform, uniformArray, varying, vec2, vec3, vec4,
} = TSL as Expr;

const TAU = Math.PI * 2;
const MAX_STRIKES = 4, MAX_CRAWL = 3, N_ARCS = 3, FADE = 3.2, RCYL = 75, NF = 4;
const RAIN_MAX = 26000, RAIN_BASE = 13000, SOUND_SPEED = 343;
const smooth = (a: number, b: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
/** smoothstep that also takes reversed edges (as GLSL's, which WGSL leaves undefined). */
const ss = (a: Expr | number, b: Expr | number, x: Expr): Expr => {
  const t = clamp(x.sub(a).div(float(b).sub(a)), 0, 1);
  return t.mul(t).mul(float(3).sub(t.mul(2)));
};

interface Look {
  radius: number; duration: number; height: number; strikes: number; intensity: number; branches: number; jag: number; spin: number;
  rain: number; sheets: number; wind: number; angle: number; gust: number; darkness: number; wetness: number;
  core: THREE.Color; glow: THREE.Color; glowDim: THREE.Color; flashCol: THREE.Color; cloud: THREE.Color;
}

function look(s: Table): Look {
  const core = colour(s, "core", "#dfe9ff"), glow = colour(s, "glow", "#6f80ff");
  return {
    radius: number(s, "radius", 9), duration: number(s, "duration", 8), height: number(s, "height", 9.5), strikes: number(s, "strikes", 1),
    intensity: number(s, "intensity", 1), branches: Math.max(0, Math.round(number(s, "branches", 7))), jag: number(s, "jag", 0.12),
    spin: number(s, "spin", 1), rain: number(s, "rain", 1), sheets: number(s, "sheets", 1), wind: number(s, "wind", 1), angle: number(s, "angle", 195),
    gust: number(s, "gust", 1), darkness: number(s, "darkness", 1), wetness: number(s, "wetness", 1),
    core, glow, glowDim: glow.clone().multiplyScalar(0.08), flashCol: glow.clone().lerp(core, 0.86), cloud: colour(s, "cloud", "#8b8e92"),
  };
}

interface Flash { x: number; y: number; z: number; I: number; tau: number }

class Kit {
  constructor(
    public gather: Emitter, public mote: Emitter, public spark: Emitter, public smoke: Emitter, public spray: Emitter,
    public steam: Emitter, public drop: Emitter, public scud: Emitter, public gust: Emitter, public leaf: Emitter,
  ) {}
  clone(): Kit {
    return new Kit(this.gather.clone(), this.mote.clone(), this.spark.clone(), this.smoke.clone(), this.spray.clone(), this.steam.clone(), this.drop.clone(), this.scud.clone(), this.gust.clone(), this.leaf.clone());
  }
}

interface Strike {
  live: boolean; hit: boolean; t: number; leader: number; left: number; nextR: number; bolt: number | null; light: number | null;
  crawl: (number | null)[]; nc: number; a: THREE.Vector3; g: THREE.Vector3; dist: number; power: number;
}
const newStrike = (): Strike => ({ live: false, hit: false, t: 0, leader: 0.08, left: 0, nextR: 0, bolt: null, light: null, crawl: new Array(MAX_CRAWL).fill(null), nc: 0, a: new THREE.Vector3(), g: new THREE.Vector3(), dist: 0, power: 1 });

export class Cast {
  kit: Kit | null = null;
  strikes: Strike[] = Array.from({ length: MAX_STRIKES }, newStrike);
  arcs: (number | null)[] = new Array(N_ARCS).fill(null);
  spider: number | null = null; spiderT = 0; spiderLen = 0.5;
  g = new THREE.Vector3();
  glow: number | null = null; wind: number | null = null; vortex: number | null = null; shock: number | null = null;
  age = 0; next = 0; count = 0; lastTarget: number | null = null; reseed = 0; icT = 0; icLeft = 0; icx = 0; icz = 0;
  gustR = 0; gustOn = false; wetT = 0; lastFlash = -1; seedF = 0; flash = 0;
  thunder: [number, number][] = Array.from({ length: 6 }, () => [0, 0]);
  counted = false;
}

/** A light the storm dims, and what it was. */
interface Dimmed { light: THREE.Light; base: number; last: number }

export function spell(_file: SpellFile, fx0: Fx): Spell<Cast> {
  const { shared } = fx0;
  const kind = (name: string) => fx0.pool.kind(`thunderstorm.${name}`) ?? 0;
  const kit = new Kit(
    new Emitter(kind("streak"), "shell", 1.7, 0.4, -3.5),
    new Emitter(kind("mote"), "shell", 2.2, 0.2, 0),
    new Emitter(kind("spark"), "sphere", 0.15, 6, 3),
    new Emitter(kind("smoke"), "disk", 0.8, 0.4, 0),
    new Emitter(kind("spray"), "sphere", 0.3, 2.2, 0),
    new Emitter(kind("mist"), "disk", 1.2, 0.4, 0),
    new Emitter(kind("drop"), "sphere", 0.25, 4, 2.5),
    new Emitter(kind("scud"), "ring", 2, 0.5, 0),
    new Emitter(kind("gust"), "ring", 1, 1.2, 8),
    new Emitter(kind("leaf"), "ring", 2, 1.4, 5),
  );

  // --- the sky's uniforms, shared by every draw ---
  const U = {
    cell: uniform(new THREE.Vector4()), deck: uniform(new THREE.Vector4()), rain: uniform(new THREE.Vector4()),
    flash: uniformArray([0, 1, 2, 3].map(() => new THREE.Vector4())),
    flashCol: uniform(new THREE.Vector3()), amb0: uniform(new THREE.Vector3()), sun0: uniform(new THREE.Vector3()), sunDir: uniform(new THREE.Vector3(0, 1, 0)), cloudCol: uniform(new THREE.Vector3()),
    shape: uniform(new THREE.Vector4(1.6, 3, 1.7, 1.2)), look: uniform(new THREE.Vector4(0.5, 0.11, 0.13, RCYL)), fog: uniform(new THREE.Vector4()), march: uniform(new THREE.Vector4(8, 4, 26, 1)),
    rainShape: uniform(new THREE.Vector4(0.042, 0.005, 1.8, 0.65)), burst: uniform(new THREE.Vector4()), count: uniform(0),
    film: uniform(new THREE.Vector4()), rect: uniform(new THREE.Vector4()), n: uniform(512), dome: uniform(new THREE.Vector4()),
  };
  const time = shared.time;
  const flashAt = (p: Expr): Expr => {
    let s: Expr = float(0);
    for (let i = 0; i < NF; i++) {
      const f: Expr = U.flash.element(i);
      const d = f.xyz.sub(p);
      const x = float(1).add(dot(d, d).mul(0.035));
      s = s.add(f.w.div(x.mul(sqrt(x))));
    }
    return U.flashCol.mul(s);
  };
  const curtain = (p: Expr): Expr => {
    const k = float(1).sub(clamp(p.y.div(U.deck.x), 0, 1));
    const q = p.xz.sub(U.cell.xy).sub(U.rain.yz.mul(k));
    const r = length(q).add(1e-3), rn = r.div(U.cell.z);
    const turn = atan(q.y, q.x).div(6.2831853).add(U.cell.w.div(float(1).add(rn.mul(rn)))).add(k.mul(0.3));
    return shared.noise3(vec3(turn.mul(3), r.mul(0.075).sub(turn), p.y.mul(0.028).add(time.mul(0.28))));
  };

  // --- the storm: rain and cloud deck, marched from inside a cylinder ---
  const storm = new THREE.MeshBasicNodeMaterial();
  storm.colorNode = Fn(() => {
    const scat = vec3(0).toVar(), T = float(1).toVar();
    const plate = float(0).toVar();
    const deckSigma = (p: Expr) => {
      const q = p.xz.sub(U.cell.xy);
      const r = length(q).add(1e-3), rn = r.div(U.cell.z);
      const a = U.cell.w.div(float(1).add(rn.mul(rn))).mul(6.2831853), ca = cos(a), sa = sin(a);
      const qr = vec2(ca.mul(q.x).sub(sa.mul(q.y)), sa.mul(q.x).add(ca.mul(q.y)));
      const n: Expr = shared.noise3v(vec3(qr.x, p.y.sub(U.deck.x).mul(1.4), qr.y).mul(0.047).add(U.look.z));
      const base = U.deck.x.sub(U.shape.x.mul(exp(rn.mul(rn).mul(-1.3)))).add(U.shape.y.mul(ss(1.2, 3.4, rn))).add(n.r.sub(0.5).mul(U.shape.z)).add(plate);
      const top = U.deck.y.add(n.g.sub(0.5).mul(5));
      let d: Expr = ss(base.sub(0.3), base.add(2.2), p.y).mul(float(1).sub(ss(top.sub(3), top, p.y)));
      d = d.mul(ss(-6, 6, U.deck.z.sub(r).add(n.r.sub(0.5).mul(18))));
      d = d.mul(ss(U.deck.w.sub(0.1), U.deck.w.add(0.3), n.r.mul(0.75).add(0.25).add(float(1).sub(U.deck.w).mul(0.35)))).mul(float(1).sub(U.deck.w.mul(U.deck.w)));
      const h = p.y.sub(base).div(max(top.sub(base), 1));
      return { s: max(d, 0).mul(U.look.x).mul(n.b.mul(0.5).add(0.75)).mul(U.march.w), n: n.b, h };
    };
    const cloudLight = (p: Expr, s: Expr, n: Expr, hh: Expr): Expr => {
      const h = clamp(hh, 0, 1);
      let L: Expr = U.amb0.mul(mix(U.look.y.mul(n.mul(n).mul(1.8).add(0.3)), 1.05, h.mul(h)));
      L = L.add(U.sun0.mul(exp(float(1).sub(h).mul(-1.8).div(max(U.sunDir.y, 0.15)))).mul(0.7).mul(step(0, U.sunDir.y)));
      const f0: Expr = U.flash.element(0);
      const d = f0.xyz.sub(p), dl = length(d).add(1e-3), st = min(2.6, dl.mul(0.5));
      const s2 = deckSigma(p.add(d.div(dl).mul(st))).s;
      const od = s.add(s2).mul(st).mul(0.5);
      const fl = flashAt(p).mul(exp(od.negate()).add(exp(od.mul(-0.2)).mul(0.4)));
      return U.cloudCol.mul(L.add(fl));
    };
    const addSlab = (p: Expr, od: Expr, lightK: number) => {
      const A = T.mul(float(1).sub(exp(od.negate())));
      scat.addAssign(A.mul(U.cloudCol).mul(mix(U.amb0, vec3(dot(U.amb0, vec3(0.3, 0.6, 0.1))), 0.6).mul(lightK).add(flashAt(p).mul(0.5))));
      T.subAssign(A);
    };
    const marchRain = (o: Expr, rd: Expr, a: Expr, b: Expr) => {
      const L = max(b.sub(a), 0), n = 4;
      for (let i = 0; i < n; i++) {
        const s0 = i / n, s1 = (i + 1) / n;
        const ta = a.add(L.mul(s0 * s0)), tb = a.add(L.mul(s1 * s1)), tm = ta.add(tb).mul(0.5);
        const p = o.add(rd.mul(tm));
        const under = ss(U.deck.z, U.deck.z.sub(8), length(p.xz.sub(U.cell.xy)));
        const sheet = mix(0.3, ss(0.47, 0.7, curtain(p)), exp(tb.sub(ta).mul(-0.035)));
        addSlab(p, U.fog.y.add(U.fog.x.mul(sheet)).mul(U.rain.x).mul(under).mul(tb.sub(ta)), 0.2);
      }
      addSlab(o.add(rd.mul(b)), max(b.sub(max(a, U.march.z)), 0).mul(U.fog.z), 0.1);
      const ya = max(o.y.add(rd.y.mul(a)), 0), yb = max(o.y.add(rd.y.mul(b)), 0), Hs = 0.55;
      const od = select(abs(ya.sub(yb)).greaterThan(1e-3), abs(exp(ya.negate().div(Hs)).sub(exp(yb.negate().div(Hs)))).mul(Hs).mul(L).div(max(abs(ya.sub(yb)), 1e-3)), exp(ya.negate().div(Hs)).mul(L));
      const pe = o.add(rd.mul(mix(a, b, 0.85)));
      const nm = shared.noise3(vec3(pe.x.mul(0.11).sub(U.rain.y.mul(time).mul(0.09)), time.mul(0.06), pe.z.mul(0.11).sub(U.rain.z.mul(time).mul(0.09))));
      addSlab(pe, od.mul(U.fog.w).mul(U.rain.x).mul(ss(0.3, 0.75, nm)), 0.28);
    };
    const marchCloud = (o: Expr, rd: Expr, a0: Expr, b: Expr) => {
      const a = a0.toVar();
      If(b.greaterThan(a), () => {
        const dyr = select(abs(rd.y).lessThan(1e-3), float(1e-3), rd.y);
        const q = o.xz.add(rd.xz.mul(clamp(U.deck.x.sub(o.y).div(dyr), a, b))).sub(U.cell.xy);
        const r = length(q).add(1e-3), rn = r.div(U.cell.z);
        const turn = atan(q.y, q.x).div(6.2831853).add(U.cell.w.mul(0.75).div(float(1).add(rn.mul(rn))));
        plate.assign(shared.noise3(vec3(turn.mul(2), r.mul(0.11).sub(turn), 0.37)).sub(0.5).mul(U.shape.w).mul(ss(1, 5, r)));
        const yStart = U.deck.x.sub(U.shape.x.mul(exp(rn.mul(rn).mul(-1.3)))).add(U.shape.y.mul(ss(1.2, 3.4, rn))).add(plate).sub(U.shape.z.mul(0.6)).sub(0.5);
        If(o.y.lessThan(yStart).and(dyr.greaterThan(0)), () => {
          a.assign(max(a, yStart.sub(o.y).div(dyr)));
        });
        const L = min(b.sub(a), 22).toVar();
        If(L.greaterThan(0), () => {
          const N = U.march.x;
          const dt = L.div(N);
          const t = a.add(dt.mul(fract(fract(dot(screenCoordinate.xy, vec2(0.06711056, 0.00583715))).mul(52.9829189)))).toVar();
          const len = dt.mul(0.5).toVar(), sP = float(0).toVar();
          const lin = U.cloudCol.mul(U.amb0.mul(U.look.y).add(flashAt(o.add(rd.mul(a.add(L)))))).toVar();
          Loop({ start: int(0), end: int(17), type: "int", condition: "<" }, ({ i }: { i: Expr }) => {
            If(float(i).greaterThan(N).or(T.lessThan(0.015)), () => {
              Break();
            });
            const s = sP.toVar();
            If(float(i).lessThan(N), () => {
              const p = o.add(rd.mul(t));
              const ds = deckSigma(p);
              s.assign(ds.s);
              If(s.greaterThan(1e-3), () => {
                lin.assign(cloudLight(p, ds.s, ds.n, ds.h));
              });
            }).Else(() => {
              len.assign(dt.mul(0.5));
            });
            const sg = select(i.equal(0), s, s.add(sP).mul(0.5));
            sP.assign(s);
            If(sg.greaterThan(1e-4), () => {
              const A = T.mul(float(1).sub(exp(sg.negate().mul(len))));
              scat.addAssign(A.mul(lin));
              T.subAssign(A);
            });
            t.addAssign(dt);
            len.assign(dt);
          });
          If(b.sub(a).greaterThan(L), () => {
            const A = T.mul(float(1).sub(exp(b.sub(a).sub(L).mul(-0.25).mul(U.look.x).mul(ss(0, 8, U.deck.z.sub(length(o.xz.add(rd.xz.mul(b)).sub(U.cell.xy))))))));
            scat.addAssign(A.mul(lin));
            T.subAssign(A);
          });
        });
      });
    };
    const o = cameraPosition, rd = normalize(positionWorld.sub(o));
    const fwd = normalize(vec4(0, 0, -1, 0).mul(cameraViewMatrix).xyz);
    const cosV = max(dot(rd, fwd), 1e-3);
    const t0 = float(0).toVar(), t1 = sceneViewZ().div(cosV).toVar();
    const oc = o.xz.sub(U.cell.xy);
    const qa = dot(rd.xz, rd.xz), qb = dot(oc, rd.xz), qc = dot(oc, oc).sub(U.look.w.mul(U.look.w));
    const disc = qb.mul(qb).sub(qa.mul(qc));
    If(disc.lessThanEqual(0), () => {
      Discard();
    });
    const sq = sqrt(max(disc, 0));
    t0.assign(max(qb.negate().sub(sq).div(max(qa, 1e-6)), 0));
    t1.assign(min(t1, qb.negate().add(sq).div(max(qa, 1e-6))));
    If(rd.y.lessThan(-1e-4), () => {
      t1.assign(min(t1, o.y.negate().div(rd.y)));
    });
    If(t1.lessThanEqual(t0), () => {
      Discard();
    });
    const dy = select(abs(rd.y).lessThan(1e-4), float(1e-4), rd.y);
    const yBase = U.deck.x, yLow = yBase.sub(U.shape.x).sub(U.shape.z.mul(0.5)).sub(U.shape.w.mul(0.5)).sub(0.3), yTop = U.deck.y.add(3);
    const ty0 = yLow.sub(o.y).div(dy), ty1 = yTop.sub(o.y).div(dy), tb = yBase.sub(o.y).div(dy);
    const c0 = max(t0, min(ty0, ty1)), c1 = min(t1, max(ty0, ty1));
    If(o.y.lessThan(yBase), () => {
      marchRain(o, rd, t0, select(dy.greaterThan(0), min(t1, tb), t1));
      If(dy.greaterThan(0), () => {
        marchCloud(o, rd, c0, c1);
      });
    }).Else(() => {
      marchCloud(o, rd, c0, c1);
      If(dy.lessThan(0), () => {
        marchRain(o, rd, max(t0, tb), t1);
      });
    });
    const alpha = float(1).sub(T);
    If(alpha.lessThan(0.002), () => {
      Discard();
    });
    return vec4(scat, alpha);
  })();
  premultipliedBlend(storm);
  storm.side = THREE.BackSide;
  storm.depthTest = false;
  storm.fog = false;
  const stormMesh = new THREE.Mesh(new THREE.CylinderGeometry(RCYL, RCYL, 62, 32, 1, false).translate(0, 30, 0), storm);
  stormMesh.renderOrder = -5;

  // --- rain: one quad per drop ---
  const rainGeo = new THREE.InstancedBufferGeometry();
  rainGeo.setAttribute("position", new THREE.Float32BufferAttribute([-1, 0, 0, 1, 0, 0, 1, 1, 0, -1, 1, 0], 3));
  rainGeo.setIndex([0, 1, 2, 0, 2, 3]);
  const seeds = new Float32Array(RAIN_MAX * 4);
  {
    let s = 12345;
    for (let i = 0; i < seeds.length; i++) {
      s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
      seeds[i] = s / 4294967296;
    }
  }
  rainGeo.setAttribute("aSeed", new THREE.InstancedBufferAttribute(seeds, 4));
  rainGeo.instanceCount = 0;
  const rain = new THREE.MeshBasicNodeMaterial();
  {
    const hash33 = (q: Expr): Expr => {
      // Pure expressions (no assign): this runs outside a Fn for the vertex nodes.
      const p0: Expr = fract(q.mul(vec3(0.1031, 0.103, 0.0973)));
      const p3: Expr = p0.add(dot(p0, p0.yxz.add(33.33)));
      return fract(p3.xxy.add(p3.yxx).mul(p3.zyx));
    };
    const wmod = (x: Expr, y: number): Expr => x.sub(floor(x.div(y)).mul(y));
    const viewZ = (p: Expr): Expr => cameraViewMatrix.mul(vec4(p, 1)).z.negate();
    const dropAt = (xz: Expr, k: Expr): Expr => {
      const fall = float(1).sub(k);
      const q = xz.sub(U.cell.xy);
      const rn = length(q).div(U.cell.z);
      const a = U.burst.x.negate().mul(fall).div(float(1).add(rn.mul(rn))), ca = cos(a), sa = sin(a);
      const qq = vec2(ca.mul(q.x).sub(sa.mul(q.y)), sa.mul(q.x).add(ca.mul(q.y))).mul(float(1).add(U.burst.y.mul(fall).mul(fall).mul(fall)));
      const w = qq.add(U.cell.xy).add(U.rain.yz.mul(fall));
      return vec3(w.x, k.mul(U.deck.x), w.y);
    };
    const seed: Expr = attribute("aSeed", "vec4");
    const corner: Expr = positionGeometry;
    const ki = instanceIndex.mod(16);
    const cas = select(ki.lessThan(5), float(0), select(ki.lessThan(10), float(1), select(ki.lessThan(14), float(2), float(3))));
    const fw = normalize(vec4(0, 0, -1, 0).mul(cameraViewMatrix).xyz);
    const fh = normalize(fw.xz.add(vec2(1e-4, 0)));
    const side0 = normalize(vec4(1, 0, 0, 0).mul(cameraViewMatrix).xyz);
    // Splash crowns.
    const phS = seed.y.add(time.mul(seed.w.mul(0.5).add(1))), cycS = floor(phS), kS = phS.sub(cycS).div(0.16);
    const ctrS = cameraPosition.xz.add(fh.mul(min(cameraPosition.y.div(max(fw.y.negate(), 0.06)), 20)));
    const hS = hash33(vec3(seed.xz.mul(57), cycS)).xy;
    const cS = ctrS.sub(13).add(wmod(hS.mul(26).sub(ctrS.sub(13)), 26));
    const fadeS = ss(U.deck.z, U.deck.z.sub(8), length(cS.sub(U.cell.xy))).mul(ss(1, 0.8, length(cS.sub(ctrS)).div(13))).mul(U.rain.x).mul(float(1).sub(kS.mul(kS)));
    const pS = vec3(cS.x, 0, cS.y);
    const sS = kS.mul(0.075).add(0.025).mul(seed.w.mul(0.6).add(0.7));
    const posS = pS.add(side0.mul(corner.x).mul(sS)).add(vec3(0, corner.y.mul(sS).mul(0.9).add(0.01), 0));
    const colS = U.amb0.mul(0.8).add(flashAt(pS.add(vec3(0, 0.5, 0)))).mul(fadeS).mul(U.rainShape.w);
    const okS = kS.lessThanEqual(1).and(fadeS.greaterThanEqual(0.01));
    // Streaks.
    const D = float(12).mul(pow(2, cas));
    const ctr = cameraPosition.xz.add(fh.mul(D).mul(0.4));
    const v = U.rain.w.mul(seed.w.mul(0.3).add(0.85)), H = U.deck.x;
    const ph = seed.y.sub(time.mul(v).div(H)), cyc = floor(ph), k = ph.sub(cyc);
    const h = hash33(vec3(seed.xz.mul(91), cyc)).xy;
    const c = ctr.sub(D.mul(0.5)).add(h.mul(D).sub(ctr.sub(D.mul(0.5))).sub(floor(h.mul(D).sub(ctr.sub(D.mul(0.5))).div(D)).mul(D)));
    const p0 = dropAt(c, k), p1 = dropAt(c, k.add(U.rainShape.x.mul(v).div(H)));
    const de = abs(c.sub(ctr)).div(D.mul(0.5));
    const fade = ss(1, 0.8, max(de.x, de.y)).mul(ss(U.deck.z, U.deck.z.sub(8), length(p0.xz.sub(U.cell.xy)))).mul(U.rain.x)
      .mul(mix(U.burst.z, 1, ss(0.42, 0.66, curtain(p0)))).mul(ss(0.8, 5, viewZ(p0.add(p1).mul(0.5))));
    const p = select(corner.y.greaterThan(0.5), p1, p0);
    const vz = max(viewZ(p), 0.05);
    const width = U.rainShape.y.mul(cas.mul(1.1).add(1));
    const pxPerM = cameraProjectionMatrix.mul(vec4(0, 1, 0, 0)).y.mul(0.5).mul(screenSize.y);
    const px = width.mul(pxPerM).div(vz), clamped = max(px, 1.5), aa = px.div(clamped);
    const hw = width.mul(0.5).mul(clamped).div(max(px, 1e-6));
    const sd = cross(p1.sub(p0), p.sub(cameraPosition));
    const side = select(length(sd).greaterThan(1e-7), normalize(sd), vec3(1, 0, 0));
    const posR = p.add(side.mul(corner.x).mul(hw));
    const colR = U.amb0.mul(0.24).add(flashAt(p0).mul(0.3)).mul(fade).mul(aa).mul(U.rainShape.z);
    const okR = fade.greaterThanEqual(0.012);
    const splash = cas.greaterThan(2.5);
    const live = float(instanceIndex).lessThan(U.count).and(select(splash, okS, okR));
    const world = select(splash, posS, posR);
    rain.vertexNode = select(live, cameraProjectionMatrix.mul(cameraViewMatrix).mul(vec4(world, 1)), vec4(2, 2, 2, 1));
    const vCol = varying(select(splash, colS, colR));
    const vKind = varying(select(splash, float(1), float(0)));
    const vUv = varying(corner.xy);
    const x = float(1).sub(vUv.x.mul(vUv.x));
    const streakA = x.mul(x).mul(sin(vUv.y.mul(Math.PI)));
    const rim = float(1).sub(ss(0, 0.22, abs(length(vec2(vUv.x, vUv.y.sub(0.1).mul(4))).sub(0.7))));
    const jet = float(1).sub(ss(0, 0.2, abs(vUv.x))).mul(float(1).sub(vUv.y));
    rain.colorNode = vec4(vCol.mul(select(vKind.lessThan(0.5), streakA, rim.mul(0.7).add(jet))), 1);
  }
  rain.transparent = true;
  rain.depthWrite = false;
  rain.blending = THREE.AdditiveBlending;
  rain.side = THREE.DoubleSide;
  const rainMesh = new THREE.Mesh(rainGeo, rain);

  // --- the wet floor film ---
  const fieldNode: Expr = texture(fx0.ground.texture);
  const film = new THREE.MeshBasicNodeMaterial();
  film.colorNode = Fn(() => {
    const mask = U.film.x;
    const hash33 = (q: Expr): Expr => {
      // Pure expressions (no assign): this runs outside a Fn for the vertex nodes.
      const p0: Expr = fract(q.mul(vec3(0.1031, 0.103, 0.0973)));
      const p3: Expr = p0.add(dot(p0, p0.yxz.add(33.33)));
      return fract(p3.xxy.add(p3.yxx).mul(p3.zyx));
    };
    const rippleLayer = (p: Expr, cell: number, sd: number): Expr => {
      const g = p.div(cell), id = floor(g), q = g.sub(id).sub(0.5);
      const h = hash33(vec3(id, sd));
      const ph = fract(time.mul(h.z.mul(0.8).add(0.8)).add(h.x.mul(7))), size = h.y.mul(h.y).mul(0.55).add(0.45);
      const d = q.sub(h.xy.sub(0.5).mul(0.36));
      const r = length(d), e = r.sub(ph.mul(0.44).mul(size)).mul(30).div(size);
      return d.div(max(r, 1e-3)).mul(sin(e)).mul(exp(e.mul(e).mul(-0.13))).mul(float(1).sub(ph)).mul(float(1).sub(ph)).mul(step(0.3, h.z)).mul(size);
    };
    const w = positionWorld, p = w.xz;
    const uv = p.sub(U.rect.xy).mul(U.rect.w);
    const cl = clamp(uv, vec2(float(0.5).div(U.n)), vec2(float(1).sub(float(0.5).div(U.n))));
    const wet = fieldNode.sample(vec2(cl.x, cl.y.mul(0.5))).level(float(0)).z;
    const soak = ss(0.02, 0.25, wet);
    const vz = fragmentViewZ();
    const px = vz.mul(2).div(cameraProjectionMatrix.mul(vec4(0, 1, 0, 0)).y.mul(screenSize.y));
    const nl = shared.noise3(vec3(p.x, 0.17, p.y).mul(0.05));
    const puddle = ss(0.34, 0.62, wet.mul(0.55).add(nl.mul(0.75)).sub(0.05));
    const sl = rippleLayer(p, 0.46, 3).mul(float(1).sub(ss(0.01, 0.024, px)))
      .add(rippleLayer(p.add(0.31), 0.29, 11).mul(float(1).sub(ss(0.006, 0.014, px))))
      .mul(U.film.y).mul(U.rain.x).mul(mix(0.35, 1, puddle)).mul(soak);
    const n = normalize(vec3(sl.x.negate(), 1, sl.y.negate()));
    const v = normalize(cameraPosition.sub(w));
    const uv1 = screenUV.add(sl.mul(0.012));
    const z1 = sceneViewZ(uv1);
    const uvs = mix(screenUV, uv1, ss(vz.sub(0.3), vz.add(0.3), z1));
    const col = sceneColor(uvs).toVar();
    const rough = mix(0.22, mix(0.2, 0.05, puddle), soak);
    const fres = (cosT: Expr, f0: number): Expr => {
      const m = float(1).sub(clamp(cosT, 0, 1));
      return float(f0).add(max(float(1).sub(rough), f0).sub(f0).mul(m.mul(m).mul(m).mul(m).mul(m)));
    };
    const F0 = fres(max(v.y, 1e-3), 0.04);
    // The open sky the floor mirrored, gone grey under the deck.
    const sky = U.amb0.mul(0.5).mul(F0);
    col.assign(max(col.sub(sky.mul(1.5)), col.mul(0.05)));
    col.assign(mix(col, vec3(dot(col, vec3(0.3, 0.6, 0.1))).mul(vec3(0.92, 0.98, 1.1)), 0.75));
    const R = reflect(v.negate(), n);
    const F = fres(max(dot(n, v), 0), 0.03).mul(mix(0.25, mix(0.55, 1, puddle), soak));
    const hp = w.add(R.mul(U.deck.x.sub(w.y).div(max(R.y, 0.05))));
    const nn = shared.noise3(vec3(hp.x.sub(U.cell.x), 0.3, hp.z.sub(U.cell.y)).mul(0.03));
    const all = U.flash.element(0).w.add(U.flash.element(1).w).add(U.flash.element(2).w).add(U.flash.element(3).w);
    const mirror = U.cloudCol.mul(U.amb0.mul(mix(0.03, 0.16, nn)).add(flashAt(hp).add(U.flashCol.mul(all).mul(0.05)).mul(nn.mul(1.4).add(0.3))));
    col.addAssign(mirror.mul(F).mul(U.film.z));
    return vec4(col.mul(mask), mask);
  })();
  premultipliedBlend(film);
  const filmMesh = new THREE.Mesh(new THREE.CircleGeometry(1, 72).rotateX(-Math.PI / 2), film);
  filmMesh.renderOrder = -3;

  // --- the sky behind everything ---
  const dome = new THREE.MeshBasicNodeMaterial();
  {
    const up = normalize(positionWorld.sub(cameraPosition)).y;
    const horizon = U.amb0.mul(mix(0.05, 0.02, ss(-0.05, 0.4, abs(up))));
    dome.colorNode = vec4(U.cloudCol.mul(horizon.add(U.flashCol.mul(U.dome.x))), U.dome.y);
  }
  dome.transparent = true;
  dome.depthWrite = false;
  dome.side = THREE.BackSide;
  const domeMesh = new THREE.Mesh(new THREE.SphereGeometry(340, 16, 10), dome);
  domeMesh.renderOrder = -6;

  const meshes = [stormMesh, rainMesh, filmMesh, domeMesh];
  for (const m of meshes) {
    m.frustumCulled = false;
    m.visible = false;
    fx0.scene.add(m);
  }

  // --- the one sky every cast feeds ---
  const flashes: Flash[] = Array.from({ length: NF }, () => ({ x: 0, y: 0, z: 0, I: 0, tau: 0.1 }));
  const sky = { cover: 0, rain: 0, erode: 0, dim: 0, spin: 0, wet: 0, x: 0, z: 0, burst: 0, wCover: 0, wRain: 0, wErode: 1, wDim: 0, wx: 0, wz: 0, live: 0, casts: 0, time: 0, last: -1 };
  const dimmed = new Map<THREE.Light, Dimmed>();
  const baseSun = new THREE.Vector3(), baseAmb = new THREE.Vector3(), sunDir = new THREE.Vector3(0, 1, 0);

  function flashAdd(fx: Fx, x: number, y: number, z: number, I: number, tau: number) {
    let best = flashes[0];
    for (let i = 1; i < NF; i++) if (flashes[i].I < best.I) best = flashes[i];
    best.x = x; best.y = y; best.z = z; best.I = I * (fx.reduced ? 0.45 : 1); best.tau = tau;
  }
  const brightest = () => flashes.reduce((a, b) => (b.I > a.I ? b : a));

  /** The storm's shadow on the scene: the sun goes out, the sky light turns grey and dim; the
   * lights get back exactly what they had (a game that changes them meanwhile keeps its change). */
  function shade(fx: Fx, dm: number) {
    let sun: THREE.DirectionalLight | null = null;
    const amb = new THREE.Vector3();
    fx.scene.traverse((o) => {
      const light = o as THREE.Light;
      if (!light.isLight || (o as THREE.PointLight).isPointLight) return;
      const held = dimmed.get(light);
      const base = held && light.intensity === held.last ? held.base : light.intensity;
      if ((o as THREE.DirectionalLight).isDirectionalLight) {
        sun ??= o as THREE.DirectionalLight;
        if (sun === o) {
          sunDir.copy(sun.position).sub(sun.target.position).normalize();
          const k = Math.min(base / 3, 3) * 9.7;
          baseSun.set(sun.color.r * k, sun.color.g * k, sun.color.b * k);
        }
      } else if ((o as THREE.HemisphereLight).isHemisphereLight) {
        const h = o as THREE.HemisphereLight;
        amb.x += ((h.color.r + h.groundColor.r) / 2) * base; amb.y += ((h.color.g + h.groundColor.g) / 2) * base; amb.z += ((h.color.b + h.groundColor.b) / 2) * base;
      } else if ((o as THREE.AmbientLight).isAmbientLight) {
        amb.x += light.color.r * base; amb.y += light.color.g * base; amb.z += light.color.b * base;
      }
      if (dm > 0.003) {
        const k = (o as THREE.DirectionalLight).isDirectionalLight ? 1 - 0.985 * dm : 1 - 0.62 * dm;
        light.intensity = base * k;
        dimmed.set(light, { light, base, last: light.intensity });
      } else if (held) {
        light.intensity = base;
        dimmed.delete(light);
      }
    });
    baseAmb.copy(amb);
    // The exposure comes up part of the way, as an eye adapts.
    if (dm > 0.003) fx.kick.level += 1.1 * dm;
  }

  function tick(fx: Fx, l: Look, dt: number) {
    const k = 1 - Math.exp(-dt * 5);
    sky.cover += (sky.wCover - sky.cover) * k;
    sky.rain += (sky.wRain - sky.rain) * k;
    sky.erode += (sky.wErode - sky.erode) * k;
    sky.dim += (sky.wDim - sky.dim) * k;
    sky.burst *= Math.exp(-dt * 0.9);
    sky.wCover = 0; sky.wRain = 0; sky.wDim = 0;
    const alive = sky.cover > 0.002 || sky.live > 0;
    if (sky.live > 0) {
      if (sky.cover < 0.02) { sky.x = sky.wx; sky.z = sky.wz; }
      else { sky.x += (sky.wx - sky.x) * k; sky.z += (sky.wz - sky.z) * k; }
    }
    sky.live = 0; sky.wErode = 1;
    sky.wet = Math.min(1, sky.wet + dt * 0.3 * (sky.rain > 0.1 ? sky.rain : 0));
    if (!alive) sky.wet = Math.max(0, sky.wet - dt * 0.2);
    for (const m of meshes) m.visible = alive;
    for (const f of flashes) { f.I *= Math.exp(-dt / f.tau); if (f.I < 0.01) f.I = 0; }
    shade(fx, Math.min(1, sky.dim));
    if (!alive) return;
    sky.time += dt;
    sky.spin += dt * 0.075 * l.spin * Math.min(1, sky.cover * 1.5);
    const H = l.height, fall = 12.5, drift = ((7 * l.wind * H) / fall) * (1 + 0.4 * Math.sin(sky.time * 0.9) * Math.sin(sky.time * 0.37 + 1));
    const an = (l.angle * Math.PI) / 180;
    U.cell.value.set(sky.x, sky.z, l.radius, sky.spin);
    U.deck.value.set(H, H + 8.5, 3 + (RCYL - 12) * Math.pow(sky.cover, 1.6), sky.erode);
    U.rain.value.set(sky.rain, Math.cos(an) * drift, Math.sin(an) * drift, fall);
    const lum = 0.3 * baseAmb.x + 0.6 * baseAmb.y + 0.1 * baseAmb.z;
    U.amb0.value.set(lum * 0.92, lum * 0.97, lum * 1.05);
    U.sun0.value.copy(baseSun);
    U.sunDir.value.copy(sunDir);
    U.flashCol.value.set(l.flashCol.r, l.flashCol.g, l.flashCol.b);
    U.cloudCol.value.set(l.cloud.r, l.cloud.g, l.cloud.b);
    let top = 0;
    for (let i = 1; i < NF; i++) if (flashes[i].I > flashes[top].I) top = i;
    const arr = U.flash.array as THREE.Vector4[];
    for (let i = 0; i < NF; i++) { const f = flashes[i === 0 ? top : i === top ? 0 : i]; arr[i].set(f.x, f.y, f.z, f.I); }
    stormMesh.position.set(sky.x, 0, sky.z);
    domeMesh.position.copy(fx.camera);
    U.dome.value.set(brightest().I * 0.012, smooth(0.15, 0.85, sky.cover) * (1 - smooth(0.15, 0.8, sky.erode)), 0, 0);
    const camFade = 1 - 0.88 * smooth(H + 6, H + 18, fx.camera.y);
    U.march.value.set(8, 4, 26, camFade);
    U.fog.value.set(0.042 * l.sheets, 0.001, 0.035 * Math.max(sky.rain, 0.85 * smooth(0.5, 1, sky.cover) * (1 - sky.erode)) * Math.min(1.3, 0.25 + 0.75 * l.rain + 0.3 * l.sheets), 0.012).multiplyScalar(camFade);
    U.burst.value.set(0.45 * l.spin, 0.02 + 0.14 * sky.burst * l.gust, Math.max(0.06, 0.55 - 0.4 * l.sheets), 0);
    U.film.value.set(smooth(0.35, 1, sky.cover) * (1 - sky.erode * sky.erode), 0.55 * l.rain, 1, 0);
    U.rect.value.copy(fx.ground.rect());
    U.n.value = fx.ground.resolution;
    fieldNode.value = fx.ground.texture;
    const reach = Math.max(14, l.radius + 12);
    filmMesh.position.set(sky.x, 0.006, sky.z);
    filmMesh.scale.set(reach, 1, reach);
    const count = sky.rain > 0.01 ? Math.min(RAIN_MAX, Math.round(RAIN_BASE * l.rain)) : 0;
    rainGeo.instanceCount = count;
    U.count.value = count;
    rainMesh.visible = count > 0;
  }

  const _a = new THREE.Vector3(), _b = new THREE.Vector3();
  function bolt(fx: Fx, l: Look, a: THREE.Vector3, b: THREE.Vector3, branches: number, sub: number, jag: number, width: number, glowWidth: number, reveal: number, snap: boolean): number | null {
    return fx.bolts.acquire({ a: a.clone(), b: b.clone(), branches, subBranches: sub, jag, width, glowWidth, reveal, snapToFloor: snap, seed: fx.seedInt(), branchSeed: fx.seedInt(), color: l.core, glowColor: l.glowDim, intensity: 0 });
  }
  const splat = (fx: Fx, x: number, z: number, radius: number, pattern: "lichtenberg" | "noise" | "radial", seed: number, wet: number, heat: number, char: number, glow: number) =>
    fx.ground.splat({ x, z, radius, pattern, seed: seed % 1000, wet, heat, char, glow });
  const shock = (fx: Fx, x: number, z: number, r0: number, r1: number, dur: number, thick: number, dist: number) =>
    fx.shocks.spawn({ pos: new THREE.Vector3(x, 0.04, z), radius0: r0, radius1: r1, duration: dur, thickness: thick, distortion: dist, ground: true, intensity: 0 });

  function endStrike(fx: Fx, s: Strike) {
    s.live = false;
    fx.bolts.release(s.bolt); s.bolt = null;
    fx.lights.release(s.light); s.light = null;
    for (let i = 0; i < s.nc; i++) fx.bolts.release(s.crawl[i]);
    s.crawl.fill(null); s.nc = 0;
  }
  function releaseAll(fx: Fx, d: Cast) {
    for (const s of d.strikes) endStrike(fx, s);
    for (let i = 0; i < N_ARCS; i++) { fx.bolts.release(d.arcs[i]); d.arcs[i] = null; }
    fx.bolts.release(d.spider); d.spider = null;
    fx.lights.release(d.glow); d.glow = null;
    for (const f of [d.wind, d.vortex, d.shock]) if (f !== null) fx.pool.removeForce(f);
    d.wind = d.vortex = d.shock = null;
  }
  function setForce(fx: Fx, slot: number | null, force: Parameters<Fx["pool"]["addForce"]>[0]): number {
    if (slot !== null) fx.pool.removeForce(slot);
    return fx.pool.addForce(force);
  }

  function pickTarget(fx: Fx, c: CastCtx, d: Cast, l: Look, out: THREE.Vector3) {
    const g = d.g;
    if (d.count === 0) { out.copy(c.to); out.y = Math.max(out.y, 0.02); return; }
    if (fx.rand() < 0.38) {
      const n = fx.targets.length, start = d.lastTarget === null ? 0 : d.lastTarget + 1;
      for (let k = 0; k < n; k++) {
        const i = (start + k) % n, t = fx.targets[i];
        if (i !== d.lastTarget && Math.hypot(t.pos.x - g.x, t.pos.z - g.z) < l.radius + 3) { d.lastTarget = i; out.set(t.pos.x, Math.min(t.pos.y + 1.2, t.top), t.pos.z); return; }
      }
    }
    const a = fx.rand() * TAU, r = l.radius * (0.25 + 0.85 * Math.sqrt(fx.rand()));
    out.set(g.x + Math.cos(a) * r, 0.02, g.z + Math.sin(a) * r);
  }

  function startStrike(fx: Fx, c: CastCtx, d: Cast, l: Look) {
    const s = d.strikes.find((x) => !x.live);
    if (!s) return;
    pickTarget(fx, c, d, l, s.g);
    s.a.set(s.g.x + (fx.rand() - 0.5) * 5, l.height + 2.5, s.g.z + (fx.rand() - 0.5) * 5);
    s.bolt = bolt(fx, l, s.a, s.g, l.branches, Math.round(l.branches * 1.5), l.jag, 0.042, 10, 0, false);
    if (s.bolt === null) return;
    s.live = true; s.hit = false; s.t = 0; s.leader = 0.06 + 0.05 * fx.rand();
    s.left = 1 + ((fx.rand() * 3) | 0); s.nextR = 0; s.power = (0.75 + 0.5 * fx.rand()) * l.intensity;
    s.dist = s.g.distanceTo(fx.camera);
    const shadowTaken = d.strikes.some((o) => o !== s && o.live && o.light !== null);
    s.light = fx.lights.acquire();
    const L = fx.lights.get(s.light);
    if (L) { L.pos.lerpVectors(s.g, s.a, 0.3); L.range = 38; L.intensity = 0; L.color.copy(l.core).lerp(l.glow, 0.25); L.shadows = !shadowTaken; }
    d.count++;
    flashAdd(fx, s.a.x, l.height + 1, s.a.z, 7 * s.power, 0.1);
  }

  function returnStroke(fx: Fx, c: CastCtx, d: Cast, l: Look, k: Kit, s: Strike) {
    const g = s.g, x = g.x, z = g.z, first = d.count === 1, pw = s.power;
    s.hit = true;
    if (d.age - d.lastFlash > 0.36) {
      const amount = (first ? 0.5 : 0.32) * Math.min(pw, 1.4);
      d.flash += fx.reduced ? Math.min(amount, 0.15) : amount;
      d.lastFlash = d.age;
    }
    flashAdd(fx, s.a.x, l.height + 0.4, s.a.z, 24 * pw, 0.11);
    flashAdd(fx, x, 3.2, z, 12 * pw, 0.09);
    k.spark.pos.set(x, Math.max(g.y, 0.05), z); k.spark.vel.set(0, 1, 0); fx.pool.burst(k.spark, first ? 700 : 300);
    if (g.y < 2) {
      k.smoke.pos.set(x, 0.2, z); fx.pool.burst(k.smoke, 70);
      const wet = sky.wet * l.wetness;
      if (wet > 0.05) {
        k.spray.pos.set(x, 0.25, z); k.spray.vel.set(0, 3.2, 0); k.spray.sizeScale = 1.1; fx.pool.burst(k.spray, 36 * Math.min(1, wet + 0.3));
        k.steam.pos.set(x, 0.15, z); k.steam.vel.set(0, 0.6, 0); k.steam.sizeScale = 1.2; fx.pool.burst(k.steam, 14);
        k.drop.pos.set(x, 0.1, z); k.drop.vel.set(0, 3.4, 0); fx.pool.burst(k.drop, 240 * Math.min(1, wet + 0.3));
      }
      splat(fx, x, z, 2.4, "lichtenberg", c.seed + d.count * 7, 0, 0.75, 0.8, 0.8);
      fx.impacts.add("electric", _a.set(x, 0.3, z), 2.8, 1, 1.4, l.core);
      fx.impacts.add("scorch", _a.set(x, 0.1, z), 1.6, 0.6, 8);
      shock(fx, x, z, 0.2, 4.2, 0.36, 0.5, 0.045);
      const nCrawl = Math.min(MAX_CRAWL, 1 + ((sky.wet * 3) | 0)), len0 = 1.6 + 3.2 * Math.min(1, sky.wet);
      for (let i = 0; i < nCrawl; i++) {
        const an = fx.rand() * TAU, len = len0 * (0.5 + 0.7 * fx.rand());
        const h = bolt(fx, l, _a.set(x, 0.05, z), _b.set(x + Math.cos(an) * len, 0.02, z + Math.sin(an) * len), 2, 2, 0.18, 0.012, 7, 1, true);
        if (h !== null) s.crawl[s.nc++] = h;
      }
    } else fx.impacts.add("electric", g, 2.2, 1, 1.2, l.core);
    const reach = 2.6 + 3.4 * Math.min(1, sky.wet);
    for (const t of fx.targets) {
      const dist = Math.hypot(t.pos.x - x, t.pos.z - z);
      if (dist < reach) fx.mark(t.object, (st) => { st.shock = 1; st.burn = Math.max(st.burn, 0.35 * (1 - dist / reach)); });
    }
    fx.shake += 0.08 + 0.08 * pw;
    const slot = d.thunder.find((t) => t[0] <= 0);
    if (slot) { slot[0] = Math.max(1e-3, Math.min(s.dist / SOUND_SPEED, 0.2)); slot[1] = 0.12 + 0.1 * pw; }
    if (first && !fx.reduced) { fx.kick.addPunch(1.6, 0.06); fx.hitstop(0.04); }
  }

  function updateStrike(fx: Fx, c: CastCtx, d: Cast, l: Look, k: Kit, s: Strike, dt: number) {
    s.t += dt;
    const m = fx.bolts.get(s.bolt);
    if (!m) return;
    if (s.t < s.leader) { m.reveal = s.t / s.leader; m.intensity = 5 * s.power; }
    else {
      m.reveal = 1;
      if (!s.hit) { returnStroke(fx, c, d, l, k, s); m.intensity = 80 * s.power; s.nextR = 0.035 + 0.04 * fx.rand(); }
      else {
        s.nextR -= dt;
        if (s.left > 0 && s.nextR <= 0) {
          s.left--; s.nextR = 0.05 + 0.07 * fx.rand();
          m.branchSeed = fx.seedInt();
          m.intensity = (34 + 26 * fx.rand()) * s.power;
          flashAdd(fx, s.a.x, l.height + 0.6, s.a.z, 16 * s.power, 0.08);
          k.spark.pos.set(s.g.x, Math.max(s.g.y, 0.05), s.g.z); fx.pool.burst(k.spark, 70);
        } else {
          m.intensity *= Math.exp(-dt * (s.left > 0 ? 26 : 13));
          if (s.left === 0 && m.intensity < 0.5) { endStrike(fx, s); return; }
        }
      }
    }
    const L = fx.lights.get(s.light);
    if (L) L.intensity = m.intensity * 2.4;
    const fade = Math.min(1, m.intensity / 40);
    for (let i = 0; i < s.nc; i++) {
      const h = fx.bolts.get(s.crawl[i]);
      if (!h) continue;
      h.intensity = fx.rand() < 0.55 ? 30 * s.power * fade : 0;
      if (fx.rand() < 0.2) h.branchSeed = fx.seedInt();
    }
  }

  function startSpider(fx: Fx, d: Cast, l: Look) {
    const a0 = fx.rand() * TAU, r0 = 3 + 8 * fx.rand(), a1 = a0 + 1 + 1.8 * fx.rand(), r1 = 6 + 12 * fx.rand(), y = l.height - 0.4;
    _a.set(d.g.x + Math.cos(a0) * r0, y, d.g.z + Math.sin(a0) * r0);
    _b.set(d.g.x + Math.cos(a1) * r1, y + 0.8 * fx.rand(), d.g.z + Math.sin(a1) * r1);
    d.spider = bolt(fx, l, _a, _b, 8, 10, 0.1, 0.018, 8, 0, false);
    d.spiderT = 0; d.spiderLen = 0.28 + 0.3 * fx.rand();
    flashAdd(fx, _b.x, y + 1, _b.z, 15 * l.intensity, 0.2);
  }
  function updateSpider(fx: Fx, d: Cast, l: Look, dt: number) {
    const h = fx.bolts.get(d.spider);
    if (!h) return;
    d.spiderT += dt;
    const k = d.spiderT / d.spiderLen;
    if (k >= 1.5) { fx.bolts.release(d.spider); d.spider = null; return; }
    h.reveal = Math.min(1, k * 1.15);
    h.intensity = 26 * l.intensity * (k < 1 ? 0.6 + 0.4 * fx.rand() : Math.pow(1.5 - k, 2) * 4);
    const G = fx.lights.get(d.glow);
    if (G && k < 1) G.pos.copy(h.b);
  }
  function cloudFlicker(fx: Fx, d: Cast, l: Look, dt: number, rate: number, scale: number) {
    d.icT -= dt;
    if (d.icT > 0) return;
    if (d.icLeft > 0) {
      d.icLeft--;
      flashAdd(fx, d.icx, l.height + 1.4, d.icz, (9 + 16 * fx.rand()) * l.intensity * scale, 0.05 + 0.08 * fx.rand());
      d.icT = 0.03 + 0.09 * fx.rand();
    } else {
      const a = fx.rand() * TAU, r = l.radius * 1.7 * Math.sqrt(fx.rand());
      d.icx = d.g.x + Math.cos(a) * r; d.icz = d.g.z + Math.sin(a) * r;
      d.icLeft = 2 + ((fx.rand() * 3) | 0);
      d.icT = (0.35 + 1.0 * fx.rand()) / Math.max(rate, 0.05);
    }
  }
  function worldRain(fx: Fx, c: CastCtx, d: Cast, l: Look, dt: number, T: number, rain: number) {
    const g = d.g;
    d.wetT -= dt;
    if (d.wetT <= 0 && l.wetness > 0 && rain > 0.1) {
      d.wetT = 0.22;
      const a = fx.rand() * TAU, r = 16 * Math.sqrt(fx.rand());
      splat(fx, g.x + Math.cos(a) * r, g.z + Math.sin(a) * r, 4 + 3 * fx.rand(), "noise", c.seed + ((T * 40) | 0), 0.3 * l.wetness * rain, 0, 0, 0);
      splat(fx, g.x, g.z, 22, "radial", c.seed + 1, 0.075 * l.wetness * rain, 0, 0, 0);
    }
    const wet = Math.min(1, T * 0.33 * l.rain * l.wetness) * rain;
    for (const t of fx.targets) fx.mark(t.object, (st) => { st.wet = Math.max(st.wet, wet); });
  }
  function updateGust(fx: Fx, d: Cast, l: Look, k: Kit, dt: number) {
    if (!d.gustOn) return;
    const g = d.g, v = 17 * Math.pow(Math.max(0.25, 1 - d.gustR / 28), 0.7), die = 1 - smooth(14, 22, d.gustR);
    d.gustR += v * dt;
    if (d.shock !== null) d.shock = setForce(fx, d.shock, { type: "shell", pos: new THREE.Vector3(g.x, 0.5, g.z), radius: d.gustR, width: 1.8, strength: 26 * l.gust });
    k.scud.pos.set(g.x, 0.25, g.z); k.scud.radius = d.gustR; k.scud.radial = v * 0.6; k.scud.vel.set(0, 0.5, 0); k.scud.sizeScale = 1; fx.pool.rate(k.scud, 190 * l.gust * die, dt);
    k.gust.pos.set(g.x, 0.5, g.z); k.gust.radius = d.gustR; k.gust.radial = v; k.gust.vel.set(0, 0.2, 0); fx.pool.rate(k.gust, 320 * l.gust * die, dt);
    if (d.gustR > 22) { d.gustOn = false; if (d.shock !== null) fx.pool.removeForce(d.shock); d.shock = null; }
  }

  return {
    newCast: () => new Cast(),

    phase(s, fx, c, d, p: Phase) {
      const l = look(s);
      if (p === "charge") {
        releaseAll(fx, d);
        if (!d.counted) { sky.casts++; d.counted = true; }
        d.kit = kit.clone();
        c.durations.linger = l.duration + FADE;
        d.g.set(c.to.x, 0, c.to.z);
        d.age = 0; d.next = 0; d.count = 0; d.lastTarget = c.target; d.reseed = 0;
        d.icT = 0.3; d.icLeft = 0; d.gustR = 0; d.gustOn = false; d.wetT = 0; d.lastFlash = -1;
        d.seedF = (c.seed % 997) / 997;
        U.look.value.z = 0.13 + d.seedF * 0.5;
        for (let i = 0; i < N_ARCS; i++) d.arcs[i] = bolt(fx, l, c.from, c.from, 0, 0, 0.25, 0.012, 8, 1, false);
        d.glow = fx.lights.acquire();
        const G = fx.lights.get(d.glow);
        if (G) { G.range = 34; G.intensity = 0; G.color.copy(l.flashCol); G.pos.set(d.g.x, l.height - 1, d.g.z); }
        d.vortex = fx.pool.addForce({ type: "vortex", pos: d.g.clone(), axis: new THREE.Vector3(0, 1, 0), radius: 0.4 * l.radius, circulation: 0, lift: 0, inflow: 0, height: 6 });
        d.wind = fx.pool.addForce({ type: "wind", velocity: new THREE.Vector3(), gust: 0.9, grip: 0.5 });
      } else if (p === "release") fx.shake += 0.12;
      else if (p === "impact") {
        for (let i = 0; i < N_ARCS; i++) { fx.bolts.release(d.arcs[i]); d.arcs[i] = null; }
        d.age = 0;
        const g = d.g;
        d.gustOn = l.gust > 0; d.gustR = 1;
        if (d.gustOn) {
          sky.burst = 1;
          d.shock = fx.pool.addForce({ type: "shell", pos: new THREE.Vector3(g.x, 0.5, g.z), radius: 1, width: 1.8, strength: 0 });
          shock(fx, g.x, g.z, 0.5, 15 * Math.max(l.gust, 0.4), 1, 1, 0.05 * l.gust);
          if (d.kit) { d.kit.leaf.pos.set(g.x, 0.25, g.z); d.kit.leaf.radius = 2; d.kit.leaf.vel.set(0, 2, 0); fx.pool.burst(d.kit.leaf, 26 * l.gust); }
          fx.shake += 0.22 * l.gust;
        }
        startStrike(fx, c, d, l);
        d.next = 0.5 + 0.35 * fx.rand();
      } else if (p === "done") {
        releaseAll(fx, d);
        if (d.counted) { d.counted = false; sky.casts = Math.max(0, sky.casts - 1); }
        if (sky.casts === 0) {
          for (const m of meshes) m.visible = false;
          shade(fx, 0);
          Object.assign(sky, { cover: 0, rain: 0, erode: 0, dim: 0, spin: 0, burst: 0, wCover: 0, wRain: 0, wErode: 1, wDim: 0, live: 0, time: 0, last: -1 });
          for (const f of flashes) f.I = 0;
        }
      }
    },

    update(s, fx, c, d, dt) {
      const l = look(s), k = d.kit;
      if (!k) return;
      const now = fx.shared.time.value as number;
      if (sky.last !== now) { sky.last = now; tick(fx, l, dt); }
      d.age += dt;
      for (const t of d.thunder) if (t[0] > 0) { t[0] -= dt; if (t[0] <= 0) fx.shake += t[1]; }
      let cover: number, rainK: number, erode: number;
      if (c.phase === "charge") {
        const kk = Math.min(1, c.t / c.durations.charge), f = c.from;
        cover = smooth(0, 1, kk); erode = 0; rainK = 0.1 * smooth(0.7, 1, kk);
        k.gather.pos.copy(f); fx.pool.rate(k.gather, 420 * (0.3 + 0.7 * kk), dt);
        k.mote.pos.copy(f); k.mote.vel.set(0, 0, 0); fx.pool.rate(k.mote, 1500 * kk, dt);
        d.reseed -= dt;
        for (let i = 0; i < N_ARCS; i++) {
          const h = fx.bolts.get(d.arcs[i]);
          if (!h) continue;
          if (d.reseed <= 0) {
            h.a.copy(f).add(_a.set(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).normalize().multiplyScalar(0.28));
            h.b.copy(f).add(_a.set(fx.rand() - 0.5, fx.rand() - 0.5, fx.rand() - 0.5).normalize().multiplyScalar(0.28 + 0.5 * kk * fx.rand()));
            h.seed = fx.seedInt();
          }
          h.intensity = 24 * l.intensity * (0.4 + 0.6 * kk) * (fx.rand() < 0.75 ? 1 : 0);
        }
        if (d.reseed <= 0) d.reseed = 0.05;
        d.vortex = setForce(fx, d.vortex, { type: "vortex", pos: d.g.clone(), axis: new THREE.Vector3(0, 1, 0), radius: 0.4 * l.radius, circulation: 16 * l.radius * l.spin * kk, lift: 0.5 * kk, inflow: 1.2 * kk, height: 6 });
        if (kk > 0.35) cloudFlicker(fx, d, l, dt, 1.6, 0.45 + 0.55 * kk);
        const G = fx.lights.get(d.glow);
        if (G) G.intensity = brightest().I * 3.2;
      } else {
        const total = c.durations.impact + c.durations.linger, T = c.phase === "linger" ? c.durations.impact + c.t : c.t;
        const out = smooth(total - FADE, total - 0.1, T);
        cover = 1; erode = out; rainK = smooth(0, 0.9, T) * (1 - smooth(total - FADE, total - FADE + 1.8, T));
        d.vortex = setForce(fx, d.vortex, { type: "vortex", pos: d.g.clone(), axis: new THREE.Vector3(0, 1, 0), radius: 0.4 * l.radius, circulation: 30 * l.radius * l.spin * (1 - out), lift: 0.6 * (1 - out), inflow: 2 * (1 - out), height: 6 });
        const an = (l.angle * Math.PI) / 180;
        d.wind = setForce(fx, d.wind, { type: "wind", velocity: new THREE.Vector3(Math.cos(an), 0, Math.sin(an)).multiplyScalar(8 * l.wind * (1 - out)), gust: 0.9, grip: 0.5 * (1 - out) });
        updateGust(fx, d, l, k, dt);
        if (T < total - FADE - 0.3 && l.strikes > 0) {
          d.next -= dt;
          if (d.next <= 0) {
            const build = 0.65 + 0.6 * Math.sin(Math.min(1, T / Math.max(total - FADE, 1)) * Math.PI);
            startStrike(fx, c, d, l);
            if (fx.rand() < 0.22) startStrike(fx, c, d, l);
            d.next = Math.max(0.38, (0.5 + fx.rand()) / (l.strikes * build));
          }
          if (d.spider === null && fx.rand() < dt * 0.7 * l.strikes) startSpider(fx, d, l);
        }
        updateSpider(fx, d, l, dt);
        for (const st of d.strikes) if (st.live) updateStrike(fx, c, d, l, k, st, dt);
        cloudFlicker(fx, d, l, dt, 1.6 * l.strikes * (1 - 0.7 * out), 1 - 0.6 * out);
        worldRain(fx, c, d, l, dt, T, rainK * l.rain);
        const G = fx.lights.get(d.glow), top = brightest();
        if (G) { G.intensity = top.I * 2.6; if (d.spider === null) G.pos.set(top.x, Math.min(top.y, l.height - 1), top.z); }
      }
      d.flash *= Math.exp(-dt * 7);
      fx.kick.level += d.flash;
      sky.wCover = Math.max(sky.wCover, cover);
      sky.wRain = Math.max(sky.wRain, rainK * Math.min(l.rain, 1.2));
      sky.wErode = Math.min(sky.wErode, erode);
      sky.wDim = Math.max(sky.wDim, cover * (1 - erode) * Math.min(l.darkness, 1.2));
      sky.wx = d.g.x; sky.wz = d.g.z; sky.live++;
    },
  };
}
