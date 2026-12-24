// Debris: the pool's `debris` particles (rock chunks, ice shards, leaves) drawn as small lit
// meshes that tumble as they fly and lie still once they come to rest (the engine's
// vfx::debris; after Ultra Elements' debris pass). A kind picks its mesh (`mesh`); color[0] is
// its albedo, color[1] times `emissive` its glow when fresh, cooling as (1 - t)²; alpha[1] its
// roughness; `spin` how fast it tumbles; `fade_out` how it shrinks away. One instanced draw per mesh.

import * as THREE from "three/webgpu";
import { attribute } from "three/tsl";
import type { ParticlePool } from "./pool";

const MAX = 4096;

/** Hash without Sine (Dave Hoskins), vec3 from a float, as the original's debris shader. */
export function hash31(p: number, out = new THREE.Vector3()): THREE.Vector3 {
  const fr = (x: number) => x - Math.floor(x);
  let x = fr(p * 0.1031), y = fr(p * 0.103), z = fr(p * 0.0973);
  const d = x * (y + 33.33) + y * (z + 33.33) + z * (x + 33.33);
  x += d;
  y += d;
  z += d;
  return out.set(fr((x + y) * z), fr((x + z) * y), fr((y + z) * x));
}

function rockGeometry(): THREE.BufferGeometry {
  const g = new THREE.IcosahedronGeometry(0.5, 1);
  const p = g.attributes.position;
  for (let i = 0; i < p.count; i++) {
    const x = p.getX(i), y = p.getY(i), z = p.getZ(i);
    const n = 0.75 + 0.35 * Math.abs(Math.sin(x * 9.1 + y * 4.3) * Math.cos(z * 7.7 - x * 2.1));
    p.setXYZ(i, x * n, y * n * 0.8, z * n);
  }
  g.computeVertexNormals();
  return g;
}

function shardGeometry(): THREE.BufferGeometry {
  const a = new THREE.CylinderGeometry(0.0, 0.22, 1, 6, 1, false).translate(0, 0.25, 0).toNonIndexed();
  const b = new THREE.CylinderGeometry(0.22, 0.12, 0.3, 6, 1, false).translate(0, -0.4, 0).toNonIndexed();
  const out = new THREE.BufferGeometry();
  const A = a.attributes.position.array as Float32Array, B = b.attributes.position.array as Float32Array;
  const arr = new Float32Array(A.length + B.length);
  arr.set(A);
  arr.set(B, A.length);
  out.setAttribute("position", new THREE.BufferAttribute(arr, 3));
  out.computeVertexNormals();
  return out;
}

function leafGeometry(): THREE.BufferGeometry {
  const g = new THREE.PlaneGeometry(1, 0.6, 2, 1);
  const p = g.attributes.position;
  for (let i = 0; i < p.count; i++) p.setZ(i, Math.abs(p.getX(i)) * 0.25);
  const n = g.toNonIndexed();
  n.computeVertexNormals();
  return n;
}

const smooth = (e0: number, e1: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - e0) / (e1 - e0)));
  return t * t * (3 - 2 * t);
};

type Variant = "rock" | "shard" | "leaf";

interface Batch {
  mesh: THREE.InstancedMesh;
  emit: THREE.InstancedBufferAttribute;
  rough: THREE.InstancedBufferAttribute;
  n: number;
}

export class Debris {
  private readonly batches = new Map<Variant, Batch>();
  private readonly rest = new Map<number, number>();
  private readonly seen = new Set<number>();
  private readonly _h = new THREE.Vector3();
  private readonly _ax = new THREE.Vector3();
  private readonly _q = new THREE.Quaternion();
  private readonly _p = new THREE.Vector3();
  private readonly _s = new THREE.Vector3();
  private readonly _m = new THREE.Matrix4();
  private readonly _c = new THREE.Color();

  constructor(
    scene: THREE.Scene,
    private readonly pool: ParticlePool,
  ) {
    const make = (variant: Variant, geometry: THREE.BufferGeometry) => {
      const material = new THREE.MeshStandardNodeMaterial({ color: 0xffffff, metalness: 0, side: variant === "leaf" ? THREE.DoubleSide : THREE.FrontSide });
      const mesh = new THREE.InstancedMesh(geometry, material, MAX);
      const emit = new THREE.InstancedBufferAttribute(new Float32Array(MAX * 3), 3).setUsage(THREE.DynamicDrawUsage);
      const rough = new THREE.InstancedBufferAttribute(new Float32Array(MAX), 1).setUsage(THREE.DynamicDrawUsage);
      geometry.setAttribute("debrisEmit", emit);
      geometry.setAttribute("debrisRough", rough);
      material.emissiveNode = attribute("debrisEmit", "vec3").mul(pool.brightness);
      material.roughnessNode = attribute("debrisRough", "float");
      mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
      mesh.setColorAt(0, new THREE.Color(1, 1, 1));
      mesh.instanceColor!.setUsage(THREE.DynamicDrawUsage);
      mesh.count = 0;
      mesh.frustumCulled = false;
      mesh.castShadow = false;
      mesh.receiveShadow = true;
      mesh.name = `Debris (${variant})`;
      scene.add(mesh);
      this.batches.set(variant, { mesh, emit, rough, n: 0 });
    };
    make("rock", rockGeometry());
    make("shard", shardGeometry());
    make("leaf", leafGeometry());
  }

  /** Each frame, after the pool moves. */
  update(): void {
    for (const b of this.batches.values()) b.n = 0;
    this.seen.clear();
    const floor = this.pool.floor;
    this.pool.eachDebris((p, k, c0, c1) => {
      const variant: Variant = k.mesh === "shard" ? "shard" : k.mesh === "leaf" ? "leaf" : "rock";
      const b = this.batches.get(variant)!;
      if (b.n >= MAX) return;
      const t = Math.min(Math.max(p.age / p.life, 0), 1);
      const key = p.seed * 7919 + p.kind;
      this.seen.add(key);
      const resting = p.y - floor <= k.size[0] * p.sizeScale * 0.6 + 0.03 && Math.hypot(p.vx, p.vy, p.vz) < 0.35;
      if (resting && !this.rest.has(key)) this.rest.set(key, p.age);
      const spinT = this.rest.get(key) ?? p.age;
      const h = hash31(p.seed, this._h);
      const axis = this._ax.set(h.x - 0.5 + 1e-4, h.y - 0.5 + 1e-4, h.z - 0.5 + 1e-4).normalize();
      this._q.setFromAxisAngle(axis, h.x * Math.PI * 2 + (k.spin ?? 0) * spinT);
      const fade = 1 - smooth(1 - Math.max(k.fade_out, 1e-3), 1, t);
      const scale = (k.size[0] + (k.size[1] - k.size[0]) * t) * p.sizeScale * (0.6 + 0.8 * h.y) * fade * smooth(0, 0.03, p.age + 0.01);
      if (scale <= 1e-4) return;
      this._m.compose(this._p.set(p.x, p.y, p.z), this._q, this._s.setScalar(scale));
      const i = b.n++;
      b.mesh.setMatrixAt(i, this._m);
      const shade = 0.75 + 0.5 * h.z;
      b.mesh.setColorAt(i, this._c.copy(c0).multiplyScalar(shade));
      const glow = k.emissive * (1 - t) * (1 - t);
      b.emit.setXYZ(i, c1.r * glow, c1.g * glow, c1.b * glow);
      b.rough.setX(i, k.alpha[1] > 0 ? k.alpha[1] : variant === "shard" ? 0.08 : 0.85);
    });
    for (const b of this.batches.values()) {
      b.mesh.count = b.n;
      if (b.n) {
        b.mesh.instanceMatrix.needsUpdate = true;
        b.mesh.instanceColor!.needsUpdate = true;
        b.emit.needsUpdate = true;
        b.rough.needsUpdate = true;
      }
    }
    for (const key of this.rest.keys()) if (!this.seen.has(key)) this.rest.delete(key);
  }
}
