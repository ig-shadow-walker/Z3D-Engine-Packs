// Lava Geyser for three.js games: a Hawaiian lava fountain bursts from a vent that opens over
// rising magma (an interior-mapped throat), bombs arc out trailing light and land as cinders, a
// gas plume builds, then it dies back, drains and crusts over. See the Z3D engine's lava_geyser.rs
// for the full description; the two are kept alike. Ported from Ultra Elements'
// earth/lava-geyser.js (MIT, see the pack's LICENSE-ultra-elements).

import * as THREE from "three/webgpu";
import * as TSL from "three/tsl";
import { blackbodyRGB, shapeMaterial, type Expr } from "../fx";
import type { Emitter, ParticlePool } from "../pool";
import type { CastCtx, Fx, Phase, Spell, SpellFile } from "../spell";
import { colour, number } from "../spell";
import type { Table } from "../toml";
import type { Trail } from "../trails";
import { cone, em, Flash, shock, smooth, splat } from "./earth";
import { magmaL, sceneLightUniforms, type SceneLight } from "./fissure";

const { abs, atan, Break, clamp, Discard, dot, exp, float, Fn, fwidth, If, length, Loop, max, mix, normalize, positionWorld, cameraPosition, pow, select, sin, smoothstep, texture3D, uniform, vec2, vec3, vec4 } = TSL as Expr;

const MAX_VENTS = 3, MAX_RIM = 10, BOMBS = 6, SUBSIDE = 1.6, COOL = 2.4;
const UP = new THREE.Vector3(0, 1, 0);

interface VentU { vent: Expr; a: Expr; b: Expr; c: Expr; tint: Expr }

/** The vent: a flat disc showing the throat below it (lava_vent.wesl's twin). */
function ventMaterial(fx: Fx, u: VentU, light: SceneLight): THREE.MeshBasicNodeMaterial {
  const noise = (p: Expr) => texture3D(fx.shared.noiseTexture, p, float(0));
  const jagA = (a: Expr) => {
    const s = u.c.y;
    return sin(a.mul(3).add(s.mul(6.1))).mul(0.5).add(sin(a.mul(7).add(s.mul(11.3))).mul(0.3)).add(sin(a.mul(13).add(s.mul(3.7))).mul(0.2));
  };
  const radAt = Fn(([a, z]: [Expr, Expr]) => {
    const R = u.a.x.mul(u.a.w.mul(jagA(a)).add(1));
    const s = clamp(z.div(u.a.y), 0, 1);
    const l = sin(z.mul(19).add(a.mul(3)).add(u.c.y.mul(5))).mul(0.09).add(sin(z.mul(47).sub(a.mul(5))).mul(0.05)).mul(smoothstep(0, 0.06, z));
    return R.mul(float(1).sub(pow(s, 0.8).mul(0.6))).mul(l.add(1));
  });
  const inside = Fn(([q]: [Expr]) => radAt(atan(q.z, q.x), q.y).sub(length(q.xz)));
  const color = Fn(() => {
    const w = positionWorld;
    const q0 = vec3(w.x.sub(u.vent.x), 0, w.z.sub(u.vent.y));
    const r0 = length(q0.xz);
    const edge = radAt(atan(q0.z, q0.x), float(0)).sub(r0);
    const cov = clamp(edge.div(max(fwidth(r0), 1e-4)).add(0.5), 0, 1);
    If(cov.lessThanEqual(0), () => {
      Discard();
    });
    const rd = normalize(w.sub(cameraPosition));
    const dq = vec3(rd.x, max(rd.y.negate(), 0.02), rd.z);
    const Dm = u.a.z;
    const tEnd = Dm.div(dq.y);
    const tPrev = float(0).toVar(), tHit = tEnd.toVar(), wall = float(0).toVar();
    Loop({ start: 1, end: 13 }, ({ i }: { i: Expr }) => {
      const t = tEnd.mul(pow(float(i).div(12), 1.5));
      If(inside(q0.add(dq.mul(t))).lessThan(0), () => {
        const lo = tPrev.toVar(), hi = t.toVar();
        Loop(5, () => {
          const m = lo.add(hi).mul(0.5);
          If(inside(q0.add(dq.mul(m))).lessThan(0), () => {
            hi.assign(m);
          }).Else(() => {
            lo.assign(m);
          });
        });
        tHit.assign(hi);
        wall.assign(1);
        Break();
      });
      tPrev.assign(t);
    });
    const q = q0.add(dq.mul(tHit));
    const heat = u.b.x, I = u.b.z, time = u.b.w, tint = u.tint;
    const Tm = mix(560, u.b.y, heat);
    const s = clamp(q.y.div(Dm), 0, 1);
    // wall
    const a = atan(q.z, q.x), r = length(q.xz), e = 0.02;
    const ga = radAt(a.add(e), q.y).sub(radAt(a.sub(e), q.y)).div(max(r, 0.05).mul(2 * e));
    const gz = radAt(a, q.y.add(e)).sub(radAt(a, q.y.sub(e))).div(2 * e);
    const rad = q.xz.div(max(r, 1e-4)), tan2 = vec2(rad.y.negate(), rad.x);
    const nW = normalize(vec3(rad.x.negate().add(tan2.x.mul(ga)), gz.negate(), rad.y.negate().add(tan2.y.mul(ga))));
    const nz = noise(vec3(a.mul(1.3), q.y.mul(1.4), u.c.y));
    const nf = noise(vec3(a.mul(4.1), q.y.mul(4), u.c.y.add(0.5)));
    const strata = nz.r.mul(0.9).mul(sin(q.y.mul(45).add(nz.g.mul(9))).mul(0.5).add(0.75)).add(0.55);
    const albedo = vec3(0.05, 0.043, 0.038).mul(strata);
    const Lm = magmaL(fx, Tm).mul(tint).mul(I).mul(pow(s, 1.3).mul(0.75).add(0.25)).mul(max(nW.y.negate(), 0).mul(0.3).add(0.7));
    const vein = float(1).sub(smoothstep(0, 0.035, abs(nf.r.sub(0.5)))).mul(smoothstep(0.15, 0.6, nz.g));
    const Tr = mix(450, Tm.mul(0.95), pow(s, 1.3).mul(nf.g.mul(0.3).add(0.85))).add(vein.mul(380).mul(heat).mul(s.mul(0.7).add(0.3)));
    const wallGlow = albedo.mul(Lm).mul(5).add(magmaL(fx, Tr).mul(tint).mul(I).mul(0.6));
    const wallLit = albedo.mul(light.ambient.mul(float(1).sub(s)).mul(1.4).add(light.sunColor.mul(max(dot(nW, light.sunDir), 0)).mul(float(1).sub(smoothstep(0, 0.3, s)))));
    // magma: plates carried outward from the upwelling, bright seams, churning
    const mq = vec3(q.xz.mul(2.4).sub(q.xz.div(max(r, 1e-3)).mul(time.mul(0.22))), time.mul(0.05).add(u.c.y));
    const n1 = noise(mq), n2 = noise(mq.mul(2.3).add(0.41));
    const seam = float(1).sub(smoothstep(0.08, 0.3, n1.g.mul(0.75).add(n2.g.mul(0.25))));
    const crust = smoothstep(0.45, 0.62, n1.r.add(n2.r.sub(0.5).mul(0.2))).mul(u.c.z.mul(0.4).add(0.6));
    const up = u.c.x.mul(exp(r.mul(r).negate().div(max(u.a.x.mul(u.a.x).mul(0.18), 1e-4))));
    const T = Tm.mul(mix(1, 0.7, crust.mul(float(1).sub(seam)).mul(float(1).sub(up)))).mul(seam.mul(0.12).add(up.mul(0.1)).add(1)).mul(mix(1, 0.78, u.c.z.mul(float(1).sub(seam))));
    const magGlow = magmaL(fx, T).mul(tint).mul(I).mul(sin(time.mul(3).add(n1.b.mul(12))).mul(0.4).mul(seam).add(1.1));
    const isWall = wall.greaterThan(0.5);
    const path = float(1).sub(exp(tHit.mul(-1.6)));
    const haze = magmaL(fx, Tm).mul(tint).mul(I).mul(u.c.w).mul(0.7).mul(path).mul(s.mul(0.5).add(0.5));
    const glow = select(isWall, wallGlow, magGlow).add(haze);
    const rgb = select(isWall, wallLit, vec3(0)).add(fx.shared.emit(glow));
    return vec4(rgb.mul(cov), cov);
  });
  const m = shapeMaterial("premultiplied", color());
  m.depthWrite = false;
  return m;
}

interface P {
  height: number; width: number; duration: number; temperature: number; intensity: number; surge: number; bombs: number; spatter: number;
  plume: number; haze: number; rim: number; rimHeight: number; shake: number; tint: THREE.Color;
}
function read(s: Table): P {
  return {
    height: number(s, "height", 6), width: number(s, "width", 0.4), duration: number(s, "duration", 4), temperature: number(s, "temperature", 1400),
    intensity: number(s, "intensity", 1), surge: number(s, "surge", 1), bombs: number(s, "bombs", 1), spatter: number(s, "spatter", 1),
    plume: number(s, "plume", 1), haze: number(s, "haze", 1), rim: number(s, "rim", 7), rimHeight: number(s, "rimHeight", 0.55), shake: number(s, "shake", 1),
    tint: colour(s, "tint", "#ffffff"),
  };
}

function emitters(pool: ParticlePool) {
  return {
    jet: cone(pool, "lava-geyser.jet", 0.2, 0.5, 10, 0.13), fan: cone(pool, "lava-geyser.jet", 0.2, 0.7, 9, 0.24), core: cone(pool, "lava-geyser.core", 0.16, 0.4, 3, 0.15),
    mass: cone(pool, "lava-geyser.mass", 0.14, 0.4, 6, 0.08), spray: cone(pool, "lava-geyser.spray", 0.15, 1.2, 4, 0.75), clot: cone(pool, "lava-geyser.clot", 0.15, 0.8, 8, 0.38),
    rock: cone(pool, "earth.rock", 0.3, 1.4, 6, 0.6), chunk: cone(pool, "earth.chunk", 0.3, 1, 5, 0.5),
    ember: em(pool, "lava-geyser.ember", "disk", 0.5, 1.2), pebble: em(pool, "earth.pebble", "disk", 1.4, 0.8), seep: em(pool, "lava-geyser.steam", "ring", 1, 0.3),
    dust: em(pool, "lava-geyser.dust", "ring", 0.7, 0.6, 4.5), bomb: em(pool, "lava-geyser.clot", "sphere", 0, 0), smoke: em(pool, "lava-geyser.ash", "sphere", 0.05, 0.25),
    puff: em(pool, "lava-geyser.dust", "sphere", 0.1, 0.8, 1), gas: em(pool, "lava-geyser.gas", "disk", 0.35, 0.7), ash: em(pool, "lava-geyser.ash", "sphere", 0.35, 1.4, 1.8),
    haze: em(pool, "lava-geyser.haze", "disk", 0.35, 0.3),
  };
}

interface Rim { h: number | null; seed: number; pos: THREE.Vector3; dir: THREE.Vector3; height: number; radius: number; delay: number }
interface Bomb { trail: Trail | null; alive: boolean; pos: THREE.Vector3; vel: THREE.Vector3; t: number }
interface Vent { mesh: THREE.Mesh; u: VentU }

export class Cast {
  em: ReturnType<typeof emitters> | null = null;
  vent: Vent | null = null;
  pos = new THREE.Vector3();
  R = 0.02; seedF = 0; erupted = false; te = 0; spurt = false;
  heat = 0.2; level = 1; up = 0; crust = 0.6; h = 0; env = 0; surgeV = 0; surgeT = 0; bombT = 0.4; splatT = 0;
  rim: Rim[] = [];
  bombs: Bomb[] = Array.from({ length: BOMBS }, () => ({ trail: null, alive: false, pos: new THREE.Vector3(), vel: new THREE.Vector3(), t: 0 }));
  light: number | null = null;
  shock: number | null = null;
  draft: number | null = null;
  shockT = 0;
  flash = new Flash();
}

const v0For = (h: number) => Math.sqrt(2 * 9.8 * Math.max(h, 0.1)) * (1 + 0.02 * h);

export function spell(file: SpellFile, fx: Fx): Spell<Cast> {
  const light = sceneLightUniforms();
  const quad = new THREE.PlaneGeometry(2, 2).rotateX(-Math.PI / 2);
  const vents: Vent[] = [];
  for (let i = 0; i < MAX_VENTS; i++) {
    const u: VentU = { vent: uniform(new THREE.Vector4()), a: uniform(new THREE.Vector4()), b: uniform(new THREE.Vector4()), c: uniform(new THREE.Vector4()), tint: uniform(new THREE.Vector3(1, 1, 1)) };
    const mesh = new THREE.Mesh(quad, ventMaterial(fx, u, light));
    mesh.frustumCulled = false;
    mesh.visible = false;
    mesh.renderOrder = 5;
    mesh.name = `Lava vent ${i + 1}`;
    fx.scene.add(mesh);
    vents.push({ mesh, u });
  }
  const clotEmissive = Number((file.kinds.clot as Table | undefined)?.emissive ?? 1) || 1;
  const white = (p: P) => p.tint.r > 0.97 && p.tint.g > 0.97 && p.tint.b > 0.97;
  const lightColor = (T: number, p: P, out: THREE.Color) => {
    blackbodyRGB(T, out).multiply(p.tint);
    return out.multiplyScalar(1 / Math.max(out.r, out.g, out.b, 1e-4));
  };
  const retint = (p: P) => {
    for (const [name, a, b] of [["jet", 1.06, 0.76], ["core", 1.1, 0.93], ["spray", 1.04, 0.6], ["ember", 1.2, 0.6], ["mass", 1.07, 0.82]] as [string, number, number][]) {
      const id = fx.pool.kind(`lava-geyser.${name}`);
      if (id === undefined) continue;
      const T = p.temperature;
      if (white(p)) fx.pool.setTemp(id, [T * a, T * b]);
      else {
        fx.pool.setTemp(id, null);
        fx.pool.setColors(id, blackbodyRGB(T * a, new THREE.Color()).multiply(p.tint), blackbodyRGB(T * b, new THREE.Color()).multiply(p.tint).multiplyScalar((b / a) ** 3));
      }
    }
    const id = fx.pool.kind("lava-geyser.clot");
    if (id !== undefined) fx.pool.setColors(id, new THREE.Color("#15100c"), blackbodyRGB(p.temperature, new THREE.Color()).multiply(p.tint).multiplyScalar((1.4 * Math.pow(p.temperature / 1400, 4)) / clotEmissive));
  };
  const setVent = (fx: Fx, st: Cast, p: P) => {
    const v = st.vent;
    if (!v) return;
    const D = 0.9 + 1.6 * p.width, half = st.R * 1.35 + 0.05;
    v.mesh.position.copy(st.pos).setY(0.004);
    v.mesh.scale.set(half, 1, half);
    (v.u.vent.value as THREE.Vector4).set(st.pos.x, st.pos.z, half, 0.004);
    (v.u.a.value as THREE.Vector4).set(st.R, D, D * st.level, 0.16);
    (v.u.b.value as THREE.Vector4).set(st.heat, p.temperature, p.intensity, fx.shared.time.value as number);
    (v.u.c.value as THREE.Vector4).set(st.up, st.seedF, st.crust, p.haze);
    (v.u.tint.value as THREE.Vector3).set(p.tint.r, p.tint.g, p.tint.b);
    light.update(fx.scene);
  };
  const layout = (fx: Fx, c: CastCtx, p: P, st: Cast) => {
    const a = new THREE.Vector3(c.to.x - c.from.x, 0, c.to.z - c.from.z);
    const dist = a.length();
    st.pos.set(c.to.x, 0, c.to.z);
    if (dist > 2.5) st.pos.addScaledVector(a, -Math.min(1.1, dist * 0.2) / dist);
    st.seedF = (c.seed % 997) / 997;
    const n = Math.min(MAX_RIM, Math.round(p.rim)), R = p.width * 1.6 + 0.12;
    st.rim = [];
    for (let k = 0; k < n; k++) {
      const ang = ((k + 0.3 * fx.rand()) / Math.max(n, 1)) * Math.PI * 2;
      const radius = R * (0.55 + 0.35 * fx.rand()) + 0.1;
      const height = p.rimHeight * (0.6 + 0.6 * fx.rand());
      const pos = new THREE.Vector3(st.pos.x + Math.cos(ang) * (R + radius * 0.5), 0, st.pos.z + Math.sin(ang) * (R + radius * 0.5));
      const dir = new THREE.Vector3(Math.cos(ang), 0, Math.sin(ang)).multiplyScalar(0.9 + 0.6 * fx.rand()).add(UP).normalize();
      const delay = 0.08 + 0.25 * fx.rand();
      st.rim.push({ h: null, seed: ((c.seed * 37 + k * 7919) >>> 0) & 0xffffff || 1, pos, dir, height, radius, delay });
    }
  };
  const spawnRim = (fx: Fx, c: CastCtx, p: P, st: Cast) => {
    for (const s of st.rim) {
      const life = c.durations.charge + 0.3 + p.duration + SUBSIDE * 0.5 + COOL * 0.6 - s.delay;
      s.h = fx.spikes.spawn({ pos: s.pos.clone(), dir: s.dir.clone(), height: s.height, radius: s.radius, material: "rock", delay: s.delay, rise: 0.7, life, crumble: 1.2, heat: 0.12, seed: s.seed });
    }
  };
  const fire = (fx: Fx, e: Emitter, pos: THREE.Vector3, y: number, speed: number, n: number) => { e.pos.copy(pos).setY(y); e.axis.copy(UP); e.radial = speed; fx.pool.burst(e, n); };
  const stream = (fx: Fx, e: Emitter, pos: THREE.Vector3, y: number, speed: number, n: number, dt: number) => { e.pos.copy(pos).setY(y); e.axis.copy(UP); e.radial = speed; fx.pool.rate(e, n, dt); };
  const launchBomb = (fx: Fx, p: P, st: Cast, speed: number) => {
    const b = st.bombs.find((x) => !x.alive);
    if (!b) return;
    b.trail = fx.trails.acquire();
    if (!b.trail) return;
    const a = fx.rand() * Math.PI * 2, tilt = 0.25 + 0.4 * fx.rand();
    b.pos.copy(st.pos).setY(0.4);
    b.vel.set(Math.cos(a) * Math.sin(tilt), Math.cos(tilt), Math.sin(a) * Math.sin(tilt)).multiplyScalar(speed * (0.75 + 0.3 * fx.rand()));
    b.alive = true;
    b.t = 0;
    const t = b.trail;
    t.width = 0.09; t.intensity = 1.4 * p.intensity; t.glow = 2; t.glowIntensity = 0.15; t.fadeTime = 0.09; t.spacing = 0.08; t.distortion = 0;
    lightColor(p.temperature * 0.95, p, t.color);
    t.push(b.pos);
    const e = st.em!;
    e.bomb.pos.copy(b.pos); e.bomb.vel.copy(b.vel); e.bomb.sizeScale = 2.2; fx.pool.burst(e.bomb, 1);
  };
  const updateBombs = (fx: Fx, p: P, st: Cast, dt: number) => {
    const e = st.em!;
    st.bombs.forEach((b, i) => {
      if (!b.alive) return;
      b.t += dt;
      b.vel.y -= 9.8 * dt;
      b.vel.multiplyScalar(1 - 0.04 * dt);
      b.pos.addScaledVector(b.vel, dt);
      if (b.trail) { b.trail.push(b.pos); b.trail.intensity = 1.4 * p.intensity * Math.max(0.25, 1 - b.t * 0.3); }
      if (b.t < 1.6) { e.smoke.pos.copy(b.pos); e.smoke.vel.set(0, 0.4, 0); e.smoke.sizeScale = 0.22; fx.pool.rate(e.smoke, 26 * p.plume, dt); }
      if (b.pos.y <= 0.08 || b.t > 5) {
        if (b.pos.y <= 0.08) {
          e.puff.pos.copy(b.pos).setY(0.1); e.puff.vel.set(0, 0.6, 0); fx.pool.burst(e.puff, 5 * p.bombs);
          splat(fx, b.pos.x, b.pos.z, 0.45, "radial", 0.9, 0.35, 0.35, (i * 13 + 7) % 97);
        }
        b.trail?.release();
        b.trail = null;
        b.alive = false;
      }
    });
  };
  const erupt = (fx: Fx, c: CastCtx, p: P, st: Cast) => {
    st.erupted = true; st.te = 0; st.surgeV = 0.35 * p.surge; st.surgeT = 0.8;
    const H = p.height, v0 = v0For(H * 1.15), e = st.em!;
    fire(fx, e.jet, st.pos, 0.1, v0, 520 * p.spatter);
    fire(fx, e.core, st.pos, 0.1, v0 * 0.4, 140 * p.spatter);
    fire(fx, e.mass, st.pos, 0.1, v0 * 0.6, 40 * p.spatter);
    fire(fx, e.spray, st.pos, 0.15, 5, 220 * p.spatter);
    fire(fx, e.clot, st.pos, 0.3, v0 * 0.7, 30 * p.bombs);
    fire(fx, e.rock, st.pos, 0.3, 6.5, 40 * p.bombs);
    fire(fx, e.chunk, st.pos, 0.3, 5.5, 8 * p.bombs);
    e.dust.pos.copy(st.pos).setY(0.15); e.dust.vel.set(0, 0.3, 0); fx.pool.burst(e.dust, 60);
    e.ash.pos.copy(st.pos).setY(Math.max(H * 0.55, 0.8)); e.ash.vel.set(0, 3.2, 0); fx.pool.burst(e.ash, 40 * p.plume);
    for (let i = 0; i < 3; i++) launchBomb(fx, p, st, v0 * 0.8);
    splat(fx, st.pos.x, st.pos.z, 2.6, "radial", 2.0, 0.5, 0.45, (c.seed + 3) % 97);
    splat(fx, st.pos.x, st.pos.z, 1.2, "noise", 0.6, 0.6, 0.6, (c.seed + 11) % 97);
    fx.impacts.add("magma", st.pos.clone().setY(0.15), 1.5, 0.6, p.duration + SUBSIDE + COOL, lightColor(p.temperature, p, new THREE.Color()));
    shock(fx, st.pos, 0.3, 5.5, 0.55, 0.06);
    st.shock = fx.pool.addForce({ type: "shell", pos: st.pos.clone().setY(0.5), radius: 0.4, width: 1.4, strength: 30 });
    st.shockT = 0;
    st.draft = fx.pool.addForce({ type: "push", pos: st.pos.clone().setY(-0.2), dir: new THREE.Vector3(0, 1, 0), speed: 3.5, radius: 1.3, length: H + 3, grip: 0.9 });
    const reach = 2.4 + p.width * 2;
    for (const t of fx.targets) if (Math.hypot(t.pos.x - st.pos.x, t.pos.z - st.pos.z) < reach * 0.7) fx.mark(t.object, (s) => (s.burn = Math.max(s.burn, 0.9)));
    fx.shake += 0.85 * p.shake;
    if (!fx.reduced) { fx.kick.addPunch(2.6, 0.12); fx.hitstop(0.05); }
    st.flash.add(0.14 * p.intensity);
    const L = fx.lights.get(st.light);
    if (L) { L.range = 9 + H * 0.6; L.shadows = true; L.intensity = 20 * p.intensity; L.pos.copy(st.pos).setY(0.3); L.end = st.pos.clone().setY(0.3 + H * 0.5); }
  };

  return {
    newCast: () => new Cast(),

    phase(s, fx, c, st, name: Phase) {
      const p = read(s);
      if (name === "charge") {
        retint(p);
        Object.assign(st, new Cast());
        st.em = emitters(fx.pool);
        layout(fx, c, p, st);
        c.durations.linger = p.duration + SUBSIDE + COOL;
        st.vent = vents.find((v) => !v.mesh.visible) ?? null;
        if (st.vent) st.vent.mesh.visible = true;
        setVent(fx, st, p);
        spawnRim(fx, c, p, st);
        st.light = fx.lights.acquire();
        const L = fx.lights.get(st.light);
        if (L) { L.range = 5; L.intensity = 0; L.shadows = false; lightColor(p.temperature, p, L.color); L.pos.copy(st.pos).setY(0.35); }
      } else if (name === "impact") erupt(fx, c, p, st);
      else if (name === "done") {
        for (const s of st.rim) {
          const sp = fx.spikes.get(s.h);
          if (sp && sp.seed === s.seed) fx.spikes.release(s.h);
          s.h = null;
        }
        for (const b of st.bombs) { b.trail?.release(); b.trail = null; b.alive = false; }
        if (st.vent) st.vent.mesh.visible = false;
        st.vent = null;
        fx.lights.release(st.light);
        st.light = null;
        for (const f of [st.shock, st.draft]) if (f !== null) fx.pool.removeForce(f);
        st.shock = st.draft = null;
      }
    },

    update(s, fx, c, st, dt) {
      const p = read(s), L = fx.lights.get(st.light), e = st.em;
      if (!e) return;
      st.flash.apply(fx, dt);
      const flick = 0.84 + 0.1 * Math.sin(c.age * 23 + st.seedF * 9) * Math.sin(c.age * 9.7) + 0.06 * Math.sin(c.age * 61);
      if (!st.erupted) {
        const k = Math.min(c.t / c.durations.charge, 1);
        st.R = p.width * 1.25 * (0.15 + 0.85 * smooth(k / 0.7));
        st.level = 1 - 0.6 * smooth(k);
        st.heat = 0.35 + 0.6 * k; st.up = 0.5 * k; st.crust = 0.6 * (1 - k);
        setVent(fx, st, p);
        for (const r of st.rim) { const sp = fx.spikes.get(r.h); if (sp && sp.seed === r.seed) sp.heat = 0.12 + 0.2 * k; }
        st.splatT -= dt;
        if (st.splatT <= 0) { st.splatT = 0.12; splat(fx, st.pos.x, st.pos.z, 0.6 + 1.8 * k, "radial", 1.1 + 0.6 * k, 0.12 + 0.25 * k, 0.1, c.seed % 97); }
        e.pebble.pos.copy(st.pos).setY(0.05); e.pebble.vel.set(0, 1.6 + 1.6 * k, 0); fx.pool.rate(e.pebble, 160 * k * p.bombs, dt);
        e.seep.pos.copy(st.pos).setY(0.05); e.seep.radius = 0.6 + 1.2 * k; e.seep.vel.set(0, 1.2, 0); e.seep.sizeScale = 1; fx.pool.rate(e.seep, 30 * p.plume, dt);
        e.ember.pos.copy(st.pos).setY(0.1); e.ember.vel.set(0, 2, 0); fx.pool.rate(e.ember, 70 * k, dt);
        fx.shake += dt * 2.4 * p.shake * (0.3 + k);
        if (!st.spurt && k > 0.68) {
          st.spurt = true;
          fire(fx, e.core, st.pos, 0.1, 4.5, 50 * p.spatter); fire(fx, e.spray, st.pos, 0.1, 3.5, 70 * p.spatter); fire(fx, e.jet, st.pos, 0.1, v0For(1.2), 60 * p.spatter);
          fx.shake += 0.12 * p.shake;
        }
        if (L) L.intensity = 6 * p.intensity * k * k * flick;
        return;
      }
      st.te += dt;
      const te = st.te, dur = p.duration;
      st.env = 1 - smooth((te - dur) / SUBSIDE);
      const cool = smooth((te - dur - SUBSIDE * 0.5) / COOL);
      st.surgeT -= dt;
      if (st.surgeT <= 0 && st.env > 0.3) {
        st.surgeT = (0.9 + 0.9 * fx.rand()) / Math.max(0.35, Math.sqrt(p.surge));
        st.surgeV = Math.max(st.surgeV, (0.15 + 0.3 * fx.rand()) * p.surge);
        if (p.surge > 1.4) { e.ash.pos.copy(st.pos).setY(Math.max(st.h * 0.55, 0.8)); e.ash.vel.set(0, 3.2, 0); fx.pool.burst(e.ash, 12 * p.plume * p.surge); }
      }
      st.surgeV *= Math.exp(-dt / 0.45);
      const wob = 0.86 + 0.08 * Math.sin(c.age * 3.1 + st.seedF * 7) + 0.06 * Math.sin(c.age * 7.3);
      st.h = p.height * st.env * wob * (1 + st.surgeV);
      const env = st.env, v0 = v0For(st.h);
      if (env > 0.01) {
        e.jet.radius = e.fan.radius = p.width * 0.75; e.mass.radius = p.width * 0.5; e.core.radius = p.width * 0.55;
        stream(fx, e.jet, st.pos, 0.1, v0, 1300 * p.spatter * env * (0.7 + 0.6 * st.surgeV), dt);
        stream(fx, e.jet, st.pos, 0.1, v0 * 0.72, 300 * p.spatter * env, dt);
        stream(fx, e.fan, st.pos, 0.1, v0 * 0.88, 420 * p.spatter * env, dt);
        stream(fx, e.mass, st.pos, 0.1, v0 * (0.55 + 0.15 * fx.rand()), 70 * p.spatter * env, dt);
        stream(fx, e.core, st.pos, 0.1, v0 * 0.3 + 1, 500 * p.spatter * env, dt);
        stream(fx, e.spray, st.pos, 0.15, 3 + 2 * env, 120 * p.spatter * env, dt);
        stream(fx, e.clot, st.pos, 0.3, v0 * 0.7, 16 * p.bombs * env * (1 + 2 * st.surgeV), dt);
        e.ember.pos.copy(st.pos).setY(0.4 + st.h * 0.3); e.ember.vel.set(0, 3, 0); fx.pool.rate(e.ember, 90 * env, dt);
        st.bombT -= dt;
        if (st.bombT <= 0 && env > 0.4 && p.bombs > 0) { st.bombT = (0.35 + 0.6 * fx.rand()) / p.bombs; launchBomb(fx, p, st, v0 * 0.8); }
      } else if (cool < 0.8) {
        st.bombT -= dt;
        if (st.bombT <= 0) { st.bombT = 0.3 + 0.5 * fx.rand(); fire(fx, e.spray, st.pos, 0.1, 2.5, 18 * p.spatter * (1 - cool)); }
      }
      const strength = Math.max(env, 0.25 * (1 - cool));
      if (strength > 0.01) {
        const top = Math.max(st.h, 1.2);
        e.gas.pos.copy(st.pos).setY(top * 0.45 + 0.4); e.gas.vel.set(0, 2.4, 0); e.gas.sizeScale = 0.8 + (0.25 * top) / 6; fx.pool.rate(e.gas, 40 * p.plume * strength, dt);
        if (p.haze > 0) { e.haze.pos.copy(st.pos).setY(0.5); e.haze.vel.set(0, 1.4, 0); fx.pool.rate(e.haze, 36 * p.haze * strength, dt); }
      }
      updateBombs(fx, p, st, dt);
      st.level = 0.4 + 0.45 * (1 - env);
      st.up = env * (0.6 + 0.4 * st.surgeV);
      st.heat = (0.85 + 0.15 * env) * (1 - 0.75 * cool) * (0.95 + 0.05 * flick);
      st.crust = 0.35 * (1 - env) + 0.65 * cool;
      st.R = p.width * 1.25 * (1 - 0.25 * cool);
      setVent(fx, st, p);
      for (const r of st.rim) { const sp = fx.spikes.get(r.h); if (sp && sp.seed === r.seed) sp.heat = 0.38 * st.heat * (1 - cool); }
      st.splatT -= dt;
      if (st.splatT <= 0 && st.heat > 0.1) { st.splatT = 0.3; splat(fx, st.pos.x, st.pos.z, 1.3, "radial", 0, 0.35 * st.heat * (1 - cool), 0.04, c.seed % 97); }
      if (st.shock !== null) {
        st.shockT += dt;
        fx.pool.setForce(st.shock, { type: "shell", pos: st.pos.clone().setY(0.5), radius: 0.4 + 8 * Math.pow(Math.min(st.shockT / 0.6, 1), 0.6), width: 1.4, strength: 30 * (1 - st.shockT / 0.6) });
        if (st.shockT > 0.6) { fx.pool.removeForce(st.shock); st.shock = null; }
      }
      if (st.draft !== null) fx.pool.setForce(st.draft, { type: "push", pos: st.pos.clone().setY(-0.2), dir: new THREE.Vector3(0, 1, 0), speed: 3.5, radius: 1.3, length: st.h + 3, grip: 0.9 * env });
      if (env > 0.3) {
        const fan = 0.8 + st.h * 0.18;
        for (const t of fx.targets) if (Math.hypot(t.pos.x - st.pos.x, t.pos.z - st.pos.z) < fan) fx.mark(t.object, (ss) => (ss.burn = Math.max(ss.burn, 0.6 * env)));
      }
      fx.shake += dt * 1.2 * p.shake * env * (0.5 + st.surgeV);
      if (L) {
        L.end = st.pos.clone().setY(0.3 + Math.max(st.h, 0.3) * 0.5);
        L.intensity = Math.max(L.intensity * Math.exp(-dt / 0.25), (16 * env * (1 + 0.6 * st.surgeV) + 2.5 * st.heat * (1 - cool)) * p.intensity * flick);
      }
    },
  };
}
