// Impacts: what effects do to the surfaces round where they strike (soot and heat, hoarfrost, a wet
// film, magma glowing through cracks, acid stains and foam, holy light, corruption's dead cracks,
// electric crackle); the engine's vfx::impacts, after Ultra Elements' impact list and arena
// material. Each impact is a spherical volume decal: a sphere that finds the surface under each
// pixel from the scene's depth and paints it, weighted `amount * smoothstep(1, 0.55, d / radius)`
// and fading as `(1 - age / life)^2`. 16 at a time; a new one replaces the furthest through its life.

import * as THREE from "three/webgpu";
import { abs, cameraPosition, clamp, cross, Discard, dFdx, dFdy, dot, float, floor, Fn, fract, fwidth, If, length, max, mix, normalize, positionWorld, pow, select, sin, smoothstep, step, uniform, vec3, vec4 } from "three/tsl";
import type { Expr, FxShared } from "./fx";
import { premultipliedBlend, sceneViewZ } from "./scene";

export const MAX = 16;

/** The original's impact types, in its order. */
export const IMPACT_TYPES = { scorch: 0, frost: 1, wet: 2, magma: 3, acid: 4, holy: 5, corruption: 6, electric: 7 } as const;
export type ImpactKind = keyof typeof IMPACT_TYPES;

export interface Impact {
  pos: THREE.Vector3;
  radius: number;
  type: number;
  age: number;
  life: number;
  amount: number;
  color: THREE.Color;
}

const DEFAULT_COLOR = new THREE.Color(1, 0.4, 0.1);

/** Its strength now: amount × (1 - age / life)². */
export function impactStrength(it: Impact): number {
  if (it.age >= it.life) return 0;
  const fade = 1 - it.age / it.life;
  return it.amount * fade * fade;
}

interface Drawn {
  mesh: THREE.Mesh;
  s0: THREE.UniformNode<"vec4", THREE.Vector4>;
  s1: THREE.UniformNode<"vec4", THREE.Vector4>;
  s2: THREE.UniformNode<"vec4", THREE.Vector4>;
}

const cracks = (w: Expr, width: Expr) => float(1).sub(smoothstep(float(width).mul(0.3), width, w));

export class Impacts {
  readonly types = IMPACT_TYPES;
  readonly list: Impact[] = Array.from({ length: MAX }, () => ({ pos: new THREE.Vector3(), radius: 1, type: 0, age: 1e9, life: 1, amount: 0, color: new THREE.Color() }));
  private drawn: Drawn[] = [];
  private readonly sunDir = uniform(new THREE.Vector3(0.3, 0.9, 0.2));
  private readonly sunColor = uniform(new THREE.Vector3(1, 1, 1));
  private readonly ambient = uniform(new THREE.Vector3(0.25, 0.27, 0.32));
  private readonly forward = uniform(new THREE.Vector3(0, 0, -1));

  constructor(
    readonly scene: THREE.Scene,
    readonly shared: FxShared,
  ) {}

  /** Leaves an impact (the original's `impacts.add(type, pos, radius, amount = 1, life = 6, color)`). */
  add(type: ImpactKind | number, pos: THREE.Vector3, radius: number, amount = 1, life = 6, color: THREE.Color | null = null): Impact {
    let it = this.list[0];
    for (const x of this.list) if (x.age / x.life > it.age / it.life) it = x;
    it.pos.copy(pos);
    it.radius = radius;
    it.type = typeof type === "string" ? IMPACT_TYPES[type] : type;
    it.amount = amount;
    it.life = Math.max(life, 1e-3);
    it.age = 0;
    it.color.copy(color ?? DEFAULT_COLOR);
    if (!this.drawn.length) this.build();
    return it;
  }

  clear(): void {
    for (const x of this.list) x.age = 1e9;
  }

  private build(): void {
    const geometry = new THREE.SphereGeometry(1, 24, 16);
    const sh = this.shared;
    const { sunDir, sunColor, ambient, forward } = this;
    const lit = (albedo: Expr, n: Expr) => albedo.mul(ambient.add(sunColor.mul(max(dot(n, sunDir), 0))));
    for (let i = 0; i < MAX; i++) {
      const s0 = uniform(new THREE.Vector4());
      const s1 = uniform(new THREE.Vector4());
      const s2 = uniform(new THREE.Vector4());
      const color = Fn(() => {
        // The surface under this pixel, from the scene's depth along the view ray.
        const rd = normalize(positionWorld.sub(cameraPosition));
        const p = cameraPosition.add(rd.mul(sceneViewZ().div(max(dot(rd, forward), 1e-3)))).toVar();
        const w = s1.z.mul(smoothstep(1, 0.55, length(p.sub(s0.xyz)).div(s0.w))).toVar();
        If(w.lessThanEqual(0.003), () => {
          Discard();
        });
        const kind = s1.x;
        const t = sh.time;
        const n0 = normalize(cross(dFdx(p), dFdy(p)));
        const n = select(dot(n0, cameraPosition.sub(p)).lessThan(0), n0.negate(), n0).toVar();
        const seed = s1.w;
        const nS = sh.noise3v(p.mul(0.11).add(vec3(seed.mul(0.173), 0.31, seed.mul(0.07))));
        const cover = float(0).toVar();
        const coat = vec3(0).toVar();
        const glow = vec3(0).toVar();
        const glowColor = s2.xyz;

        If(kind.lessThan(0.5).or(kind.greaterThan(2.5).and(kind.lessThan(3.5))), () => {
          // Scorch: soot and heat while fresh. Magma: a dark crust, heat in its cracks.
          const scorch: Expr = kind.lessThan(0.5);
          const ch: Expr = clamp(scorch.select(w.mul(nS.r.mul(0.5).add(0.75)), w.mul(0.6)), 0, 1);
          const ht = clamp(scorch.select(w.mul(w).mul(0.3), w), 0, 1);
          const crust = smoothstep(0.04, 0.45, ht);
          const nH = sh.noise3v(p.mul(0.55).add(vec3(0.71, 0.23, seed)));
          const hl = clamp(ht.mul(nH.r.mul(0.55).add(0.6)).mul(nS.g.mul(0.3).add(0.85)), 0, 1);
          const big = cracks(sh.worley3(p.mul(0.35).add(0.13)), hl.mul(0.08).add(0.04)).mul(smoothstep(0.25, 0.55, hl));
          const fine = cracks(nH.b, hl.mul(0.06).add(0.05)).mul(smoothstep(0.72, 0.95, hl));
          const tc = max(big, fine.mul(0.7));
          const tCore = hl.mul(1250).add(620);
          const tSurf = tCore.sub(200);
          const rc = pow(tCore.div(1500), 4).mul(smoothstep(760, 1050, tCore));
          const rs = pow(tSurf.div(1500), 4).mul(smoothstep(760, 1100, tSurf));
          const pore = smoothstep(0.8, 0.86, nH.w).mul(smoothstep(0.55, 0.9, hl));
          const hot = ht.greaterThan(0.01).select(float(1), float(0));
          glow.assign(sh.blackbody(tCore).mul(rc.mul(3.2).mul(tc)).add(sh.blackbody(tSurf).mul(rs.mul(pore.mul(0.35).add(smoothstep(0.75, 1, hl).mul(0.08)).add(tc.mul(tc).mul(0.12))))).mul(hot));
          cover.assign(max(max(ch.mul(0.85), crust.mul(0.8)), tc.mul(0.7).mul(hot)));
        })
          .ElseIf(kind.lessThan(1.5), () => {
            // Frost: a hoarfrost carpet with a feathery, broken front; thicker drifts in patches.
            const nF = sh.noise3v(p.mul(2.3).add(vec3(0.17, 0.61, seed)));
            const nG = sh.noise3v(p.mul(0.6).add(vec3(0.43, 0.09, seed)));
            const fr = clamp(w, 0, 1);
            const g = fr.sub(0.45).add(nS.r.sub(0.5).mul(0.34)).add(nG.r.sub(0.5).mul(0.36)).add(nF.r.sub(0.5).mul(0.2));
            const lace = max(float(1).sub(smoothstep(0, 0.16, nF.b)), float(0.8).sub(smoothstep(0, 0.09, nG.b).mul(0.8)));
            const needle = pow(float(1).sub(abs(nF.g.mul(2).sub(1))), 6);
            const gf = max(lace, needle).mul(nF.w.mul(0.6).add(0.7)).sub(1).add(smoothstep(-0.34, 0.04, g).mul(1.25));
            const aw = fwidth(g).mul(0.7).add(0.004);
            const af = fwidth(gf).mul(0.7).add(0.01);
            const rime = max(smoothstep(aw.negate(), aw, g), smoothstep(af.negate(), af, gf).mul(smoothstep(-0.36, -0.24, g)));
            const thick = smoothstep(0, 0.45, g).mul(smoothstep(0.3, 0.75, nS.g.mul(0.4).add(nG.w.mul(0.6)).add(fr.sub(0.6).mul(0.2))).mul(0.7).add(0.3));
            const rimeCol = mix(vec3(0.3, 0.34, 0.4), vec3(0.68, 0.74, 0.82), thick).mul(nF.w.mul(0.4).add(0.8));
            cover.assign(rime.mul(mix(0.5, 0.9, thick)));
            coat.assign(lit(rimeCol, n).mul(cover));
          })
          .ElseIf(kind.lessThan(2.5), () => {
            // Wet: darker, with a glossy film.
            cover.assign(clamp(w, 0, 1).mul(0.4));
          })
          .ElseIf(kind.lessThan(4.5), () => {
            // Acid: stains in blotches, a wet film, a chalky bloom at the edge, fizzing foam.
            const ac = clamp(w, 0, 1);
            const nF = sh.noise3v(p.mul(0.9).add(vec3(0, 0, seed)));
            const mott = nS.w.mul(0.6).add(nS.r.mul(0.4)).sub(0.5);
            const stain = smoothstep(0.02, 0.45, ac.add(mott.mul(0.35)));
            const wetA = smoothstep(0.35, 0.9, ac.add(mott.mul(0.5)));
            const bloom = stain.mul(float(1).sub(smoothstep(0.08, 0.35, ac.add(mott.mul(0.4))))).mul(nF.w.sub(0.5).mul(0.8).add(0.6));
            const ph = fract(t.mul(0.7).add(nF.r.mul(3)));
            const foam = smoothstep(ph.mul(0.2).add(0.1), ph.mul(0.16).add(0.04), float(1).sub(nF.b)).mul(float(1).sub(smoothstep(0.8, 1, ph))).mul(step(nF.g, ac.mul(1.1).sub(0.3)));
            const aStain = stain.mul(0.55);
            const aWet = wetA.mul(0.45);
            cover.assign(clamp(aStain.add(aWet).add(bloom.mul(0.45)).add(foam.mul(ac).mul(0.8)), 0, 1));
            const col = vec3(0.42, 0.33, 0.18).mul(aStain).add(vec3(0.58, 0.57, 0.5).mul(bloom.mul(0.45))).add(vec3(0.4, 0.46, 0.3).mul(foam.mul(ac).mul(0.8))).add(vec3(0.1, 0.13, 0.05).mul(aWet));
            coat.assign(lit(col, n));
            glow.assign(vec3(0.25, 1, 0.08).mul(ac.mul(foam.mul(0.1).add(0.004))));
          })
          .ElseIf(kind.lessThan(5.5), () => {
            // Holy: gold-white light pouring off the surface, brighter in its joints.
            const gc = mix(vec3(1, 0.8, 0.48), glowColor, step(1e-3, dot(glowColor, glowColor)).mul(0.5));
            const crevice = cracks(sh.worley3(p.mul(0.3).add(0.41)), 0.05);
            glow.assign(gc.mul(clamp(w, 0, 1)).mul(crevice.mul(3).add(0.35)).mul(2.5));
          })
          .ElseIf(kind.lessThan(6.5), () => {
            // Corruption: a blackened stain, dead cracks glowing violet near the source.
            const co = clamp(w, 0, 1);
            const nC = sh.noise3v(p.mul(0.23).add(vec3(0.29, 0.83, seed)));
            const warp = nC.xyz.sub(0.5).mul(0.6);
            const primary = cracks(sh.worley3(p.mul(0.22).add(warp.mul(0.3))), co.mul(0.07).add(0.03));
            const secondary = cracks(sh.noise3v(p.mul(0.6).add(warp)).b, co.mul(0.04).add(0.03)).mul(smoothstep(0.1, 0.4, co));
            const crack = max(primary, secondary);
            const liveP = smoothstep(0.45, 1, w);
            const liveS = smoothstep(0.75, 1.3, w);
            const pulse = sin(t.mul(2.3).sub(length(p.xz).mul(1.5)).add(nC.b.mul(6))).mul(0.25).add(0.75);
            cover.assign(clamp(co.mul(0.5).add(crack.mul(0.9).mul(float(1).sub(co.mul(0.5)))), 0, 1));
            coat.assign(lit(vec3(0.02, 0, 0.03), n).mul(co.mul(0.5)));
            glow.assign(vec3(0.3, 0.04, 0.8).mul(primary.mul(0.3).mul(liveP)).add(vec3(0.7, 0.22, 1).mul(primary.mul(primary).mul(liveP).add(secondary.mul(secondary).mul(liveS).mul(0.6)).mul(3))).mul(co.mul(pulse)));
          })
          .Else(() => {
            // Electric: thin wandering lines, reseeded at 20 Hz.
            const tj = floor(t.mul(20));
            const nF = sh.noise3v(p.mul(0.21).add(vec3(tj.mul(0.137), tj.mul(0.291), seed)));
            const line = smoothstep(0.03, 0, abs(nF.r.sub(0.5))).add(smoothstep(0.02, 0, abs(nF.g.sub(0.5))).mul(0.6));
            const ec = mix(vec3(0.45, 0.65, 1), glowColor, step(1e-3, dot(glowColor, glowColor)).mul(0.6));
            glow.assign(ec.mul(line).mul(w.min(1)).mul(10));
          });
        return vec4(coat.add(sh.emit(glow)), cover);
      })();
      const material = new THREE.MeshBasicNodeMaterial();
      material.colorNode = color;
      material.side = THREE.FrontSide;
      material.fog = false;
      material.lights = false;
      premultipliedBlend(material);
      const mesh = new THREE.Mesh(geometry, material);
      mesh.name = `Impact ${i}`;
      mesh.frustumCulled = false;
      mesh.renderOrder = 800;
      mesh.visible = false;
      this.scene.add(mesh);
      this.drawn.push({ mesh, s0, s1, s2 });
    }
  }

  /** Ages the impacts and places their decal spheres. */
  update(dt: number, camera: THREE.Camera): void {
    for (const x of this.list) x.age += dt;
    if (!this.drawn.length) return;
    camera.getWorldDirection(this.forward.value);
    let sun: THREE.DirectionalLight | null = null;
    this.scene.traverse((o) => {
      if (!sun && (o as THREE.DirectionalLight).isDirectionalLight) sun = o as THREE.DirectionalLight;
    });
    if (sun) {
      const s = sun as THREE.DirectionalLight;
      this.sunDir.value.copy(s.position).sub(s.target.position).normalize();
      const k = Math.min(s.intensity / 3, 3);
      this.sunColor.value.set(s.color.r * k, s.color.g * k, s.color.b * k);
    }
    this.list.forEach((x, i) => {
      const d = this.drawn[i];
      const w = impactStrength(x);
      d.mesh.visible = w > 1e-3;
      if (!d.mesh.visible) return;
      d.mesh.position.copy(x.pos);
      d.mesh.scale.setScalar(x.radius);
      d.s0.value.set(x.pos.x, x.pos.y, x.pos.z, x.radius);
      d.s1.value.set(x.type, x.age, w, i * 7.31 + (((x.pos.x * 3.7 + x.pos.z * 1.3) % 1) + 1) % 1);
      d.s2.value.set(x.color.r, x.color.g, x.color.b, 0);
    });
  }
}
