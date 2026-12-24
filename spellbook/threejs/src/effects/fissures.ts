// Molten fissures: the ground tearing open under an impact (the reference's GroundFissures.js).
// A network of cracks races outward (main arms that meander, each shedding side branches), drawn
// as ribbons hugging the floor, twice: a narrow white-hot core over a wide underglow. Blocks of
// basalt are heaved up along the lips. The network is baked in a disc of radius 1 and scaled in
// the shader, so the settings (the meteor's `fissure*`) stay live.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { frame, fx } from "../frame";
import { createAsteroidGeometry } from "../geometry";
import { clamp, Easing, lerp, saturate } from "../math";
import { rand, randRange } from "../random";
import { settings } from "../settings";
import { makeShape, type Shape } from "../wesl";
import lipsWesl from "./fissure_lips.wesl?raw";
import fissuresWesl from "./fissures.wesl?raw";

/** Ribbon nodes across the whole network: the generator stops when it runs out. */
const MAX_NODES = 900;
/** Basalt chunks heaved up along the lips. */
const MAX_LIPS = 44;
/** Branches are generated at this count; the density setting culls them. */
const MAX_BRANCHES = 8;
const TAU = Math.PI * 2;
/** The centreline's step, in the unit disc. */
const STEP = 0.045;

const _dummy = new THREE.Object3D();

/** Which of the two passes over the same ribbons a shape draws. */
const FissurePass = Object.freeze({ CORE: 0, GLOW: 1 });

export interface FissureOptions {
  radius?: number;
  life?: number;
  height?: number;
}

interface Laid {
  x: number;
  z: number;
  angle: number;
  dist: number;
}

/** One crater's worth of cracks. */
class Fissure {
  readonly group = new THREE.Group();
  /** The basalt: placed where the network lies (the ribbons place themselves). */
  readonly lipGroup = new THREE.Group();
  readonly geometry = new THREE.BufferGeometry();
  private readonly positions: Float32Array;
  /** (side.x, side.z, across, dist) a vertex. */
  private readonly a: Float32Array;
  /** (width jitter, metres walked, the branch's length, rank) a vertex. */
  private readonly b: Float32Array;
  private readonly indices: Uint16Array;
  readonly shapes: Shape[] = [];
  private readonly passes: number[] = [];
  readonly lipGeometry: THREE.BufferGeometry;
  readonly lipShape: Shape;
  readonly lips: THREE.InstancedMesh;
  private readonly lipRecords: { x: number; z: number; sideX: number; sideZ: number; yaw: number; dist: number; size: number; flat: number; offset: number; rank: number }[] = [];
  age = 0;
  life = 1;
  radius = 3;
  nodeCount = 0;
  lipCount = 0;

  constructor() {
    this.group.name = "Fissure";

    const vertices = MAX_NODES * 2;
    this.positions = new Float32Array(vertices * 3);
    this.a = new Float32Array(vertices * 4);
    this.b = new Float32Array(vertices * 4);
    // Two triangles a node pair; the draw range is what limits it.
    this.indices = new Uint16Array(MAX_NODES * 6);
    for (let i = 0; i < vertices; i++) this.a[i * 4 + 2] = i % 2 === 0 ? -1 : 1;

    const attribute = (array: Float32Array, size: number) => new THREE.BufferAttribute(array, size).setUsage(THREE.DynamicDrawUsage);
    this.geometry.setAttribute("position", attribute(this.positions, 3));
    this.geometry.setAttribute("fx0", attribute(this.a, 4));
    this.geometry.setAttribute("fx1", attribute(this.b, 4));
    this.geometry.setIndex(new THREE.BufferAttribute(this.indices, 1));
    this.geometry.setDrawRange(0, 0);
    this.geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);

    // The underglow first, so the core adds on top of it.
    for (const pass of [FissurePass.GLOW, FissurePass.CORE]) {
      const shape = makeShape(fx, {
        name: pass === FissurePass.GLOW ? "Fissure glow" : "Fissure core",
        source: fissuresWesl,
        geometry: this.geometry,
        blend: "add",
        uniforms: {
          uPass: pass, uRadius: 3, uWidth: 0.12, uBranchFrac: 0.7, uLenFrac: 0.8, uGrown: 0, uHeat: 1.4, uPulse: 1, uFade: 1, uYaw: 0,
          uCentre: new THREE.Vector3(),
          uColorSeam: new THREE.Color(0.02, 0.004, 0.002), uColorRed: new THREE.Color(1.1, 0.1, 0.01), uColorOrange: new THREE.Color(2.6, 0.85, 0.1), uColorWhite: new THREE.Color(4.6, 3.6, 2.4),
          uGlobalGlow: 1,
        },
      });
      shape.mesh.renderOrder = pass === FissurePass.GLOW ? 7 : 9;
      this.group.add(shape.mesh);
      this.shapes.push(shape);
      this.passes.push(pass);
    }

    // Few cuts: these want to read as blocks of crust shouldered out of the ground.
    this.lipGeometry = createAsteroidGeometry({ seed: 4.2, detail: 1, lumpiness: 0.34, cuts: 3, cutDepth: 0.16, craters: 2 });
    this.lipShape = makeShape(fx, { name: "Fissure basalt", source: lipsWesl, geometry: this.lipGeometry, blend: "opaque", lit: true, doubleSided: false, uniforms: { uColor: new THREE.Color(0x565056) } });
    this.lips = new THREE.InstancedMesh(this.lipGeometry, this.lipShape.material, MAX_LIPS);
    this.lips.name = "Fissure basalt";
    this.lips.castShadow = true;
    this.lips.receiveShadow = true;
    this.lips.frustumCulled = false;
    this.lips.count = 0;
    this.lipGroup.add(this.lips);
    this.group.add(this.lipGroup);

    // Dice only: where on the network, which lip, and a few jitters. Their metres come from
    // the settings every frame.
    for (let i = 0; i < MAX_LIPS; i++) this.lipRecords.push({ x: 0, z: 0, sideX: 0, sideZ: 0, yaw: 0, dist: 0, size: 0, flat: 0, offset: 0, rank: 0 });
  }

  /**
   * A fresh network in the unit disc. The walk is deliberately not radial: an arm veers as it
   * advances and its branches veer harder, which is the difference between a crack and a star
   * of spokes.
   *
   * @param arms   main cracks radiating from the impact
   * @param wander how hard an arm veers, radians a unit walked
   */
  private generate(arms: number, wander: number): void {
    let node = 0;
    let quad = 0;

    const pushNode = (x: number, z: number, sx: number, sz: number, dist: number, jitter: number, walked: number, maxWalk: number, rank: number): boolean => {
      if (node >= MAX_NODES) return false;
      const v = node * 2;
      for (let k = 0; k < 2; k++) {
        const i = v + k;
        this.positions[i * 3 + 0] = x;
        this.positions[i * 3 + 1] = 0;
        this.positions[i * 3 + 2] = z;
        this.a[i * 4 + 0] = sx;
        this.a[i * 4 + 1] = sz;
        this.a[i * 4 + 3] = dist;
        this.b[i * 4 + 0] = jitter;
        this.b[i * 4 + 1] = walked;
        this.b[i * 4 + 2] = maxWalk;
        this.b[i * 4 + 3] = rank;
      }
      node++;
      return true;
    };

    // Walks one crack across the floor; gives the nodes it laid, for branches to hang off.
    const walk = (startX: number, startZ: number, heading: number, length: number, rank: number, originDist: number, widthScale: number): Laid[] => {
      const laid: Laid[] = [];
      let x = startX;
      let z = startZ;
      let angle = heading;
      let jitter = 1;
      const curvature = randRange(-wander, wander);
      const first = node;

      for (let travelled = 0; travelled <= length; travelled += STEP) {
        // A smoothed random walk: the width varies organically from node to node.
        jitter = clamp(jitter + randRange(-0.18, 0.18), 0.6, 1.45);
        const dist = saturate(originDist + travelled);
        // A crack ends in a needle, not a rounded cap.
        const tip = Math.pow(saturate((length - travelled) / 0.22), 0.65);
        const width = jitter * widthScale * (rank > 0 ? 0.62 : tip);

        // Across the crack: at right angles to its heading, in the floor.
        if (!pushNode(x, z, Math.cos(angle + Math.PI / 2), Math.sin(angle + Math.PI / 2), dist, width, rank > 0 ? travelled : 0, rank > 0 ? length : 1, rank)) break;
        laid.push({ x, z, angle, dist });

        x += Math.cos(angle) * STEP;
        z += Math.sin(angle) * STEP;
        // It veers, with a little stagger so the line is never smooth...
        angle += curvature * STEP + randRange(-0.35, 0.35) * STEP;
        // ... but is pulled back toward its launch bearing, or a steady veer curls an arm into
        // a circle instead of driving it away from the impact.
        angle = lerp(angle, heading, 0.06);
      }

      // Each run is stitched by itself: separate runs are never joined.
      for (let i = first; i < node - 1; i++) {
        const v = i * 2;
        this.indices.set([v, v + 1, v + 2, v + 1, v + 3, v + 2], quad * 6);
        quad++;
      }
      return laid;
    };

    const spin = rand() * TAU;
    const mains: Laid[][] = [];
    for (let i = 0; i < arms; i++) {
      // Uneven spacing: equal angles read as a star however much they meander.
      const heading = spin + (i / arms) * TAU + randRange(-0.45, 0.45);
      const length = randRange(0.6, 1.0);
      // Just outside the crater's mouth rather than at a single point.
      const r0 = randRange(0.04, 0.12);
      mains.push(walk(Math.cos(heading) * r0, Math.sin(heading) * r0, heading, length, 0, r0, 1));
    }

    // Branches, hung off the arms.
    for (let b = 0; b < MAX_BRANCHES; b++) {
      const arm = mains[Math.floor(rand() * mains.length)];
      if (!arm || arm.length < 4) continue;
      const at = arm[Math.floor(randRange(1, arm.length - 1))];
      const side = rand() < 0.5 ? 1 : -1;
      // 32 to 72 degrees off the parent, like a lightning fork.
      const heading = at.angle + side * randRange(0.55, 1.25);
      const length = randRange(0.18, 0.42);
      walk(at.x, at.z, heading, length, (b + 1) / MAX_BRANCHES, at.dist, 0.8);
    }

    this.nodeCount = node;
    this.geometry.setDrawRange(0, quad * 6);
    for (const name of ["position", "fx0", "fx1"]) (this.geometry.attributes[name] as THREE.BufferAttribute).needsUpdate = true;
    this.geometry.index!.needsUpdate = true;

    // Basalt along the lips.
    let lip = 0;
    for (const arm of mains) {
      for (let i = 2; i < arm.length && lip < MAX_LIPS; i += 3) {
        const point = arm[i];
        const record = this.lipRecords[lip++];
        record.x = point.x;
        record.z = point.z;
        record.sideX = Math.cos(point.angle + Math.PI / 2) * (i % 6 === 2 ? 1 : -1);
        record.sideZ = Math.sin(point.angle + Math.PI / 2) * (i % 6 === 2 ? 1 : -1);
        record.yaw = point.angle + randRange(-0.5, 0.5);
        record.dist = point.dist;
        record.size = rand();
        record.flat = rand();
        record.offset = rand();
        record.rank = 0;
      }
    }
    this.lipCount = lip;
  }

  /** Places the chunks from the live settings. */
  private poseLips(grown: number, sink: number): void {
    const c = settings.meteor;
    let used = 0;

    for (let i = 0; i < this.lipCount; i++) {
      const record = this.lipRecords[i];
      // Chunks are heaved up as the crack's front passes them.
      const emerge = saturate((grown - record.dist) / 0.18);
      const size = c.fissureRockSize * lerp(0.55, 1.35, record.size);

      if (emerge <= 0) {
        _dummy.position.set(0, -999, 0);
        _dummy.scale.setScalar(0.0001);
        _dummy.quaternion.identity();
      } else {
        const out = c.fissureWidth * 0.55 + record.offset * c.fissureWidth * 0.6 + size * 0.15;
        // Sunk well in, so only the top ridge breaks through: broken crust, not pebbles.
        _dummy.position.set(record.x * this.radius + record.sideX * out, -size * lerp(0.3, 0.6, record.flat) - sink * (size * 2 + 0.4), record.z * this.radius + record.sideZ * out);
        _dummy.rotation.set(0, record.yaw, 0);
        const grow = Easing.outBack(emerge);
        _dummy.scale.set(size * grow, size * lerp(0.45, 0.85, record.flat) * grow, size * 0.8 * grow);
      }

      _dummy.updateMatrix();
      this.lips.setMatrixAt(i, _dummy.matrix);
      used = i + 1;
    }

    this.lips.count = used;
    this.lips.instanceMatrix.needsUpdate = true;
  }

  spawn(position: THREE.Vector3, options: FissureOptions): void {
    const c = settings.meteor;
    this.age = 0;
    this.life = Math.max(0.2, options.life ?? c.fissureLife);
    this.radius = options.radius ?? c.fissureRadius;

    const height = options.height ?? 0.02;
    const yaw = rand() * TAU;
    for (const shape of this.shapes) {
      shape.u.uCentre.value.set(position.x, height, position.z);
      shape.u.uYaw.value = yaw;
      shape.floor.value = frame.castFloor;
    }
    this.lipGroup.position.set(position.x, height + frame.castFloor, position.z);
    this.lipGroup.rotation.y = yaw;

    this.generate(Math.max(2, Math.round(c.fissureArms)), c.fissureWander);
    this.poseLips(0, 0);
    this.sync(0);
  }

  /** Writes the live settings into both passes. */
  sync(grown: number): void {
    const c = settings.meteor;
    const g = settings.global;
    const t = saturate(this.age / this.life);

    // The melt cools long before the crack closes, then the whole thing fades.
    const heat = c.fissureHeat * (1 - Easing.inQuad(saturate((t - 0.25) / 0.75))) * g.shaderIntensity;
    const fade = 1 - Easing.inQuad(saturate((t - 0.7) / 0.3));

    this.shapes.forEach((shape, i) => {
      const u = shape.u;
      u.uRadius.value = this.radius;
      u.uWidth.value = this.passes[i] === FissurePass.CORE ? c.fissureWidth : c.fissureWidth * 3.4 + 0.16;
      u.uBranchFrac.value = saturate(c.fissureBranches);
      u.uLenFrac.value = saturate(c.fissureBranchLength);
      u.uGrown.value = grown;
      u.uHeat.value = heat;
      u.uPulse.value = c.fissurePulse;
      u.uFade.value = fade;
      u.uColorSeam.value.copy(getColor(c.colorScorch));
      u.uColorRed.value.copy(getColor(c.colorFlameEdge));
      u.uColorOrange.value.copy(getColor(c.colorCrack));
      u.uColorWhite.value.copy(getColor(c.colorHot));
      u.uGlobalGlow.value = g.glow;
    });

    // Charred, not grey: these sit in the melt.
    this.lipShape.u.uColor.value.copy(getColor(c.colorChar));
  }

  update(dt: number): boolean {
    const c = settings.meteor;
    this.age += dt;
    const t = saturate(this.age / this.life);

    // The front races out from the impact, then the lips sink back as it dies.
    const grown = saturate((this.age * c.fissureGrowth) / Math.max(0.05, this.radius));
    const sink = Easing.inCubic(saturate((t - 0.82) / 0.18));

    this.sync(grown);
    this.poseLips(grown, sink);
    return t < 1;
  }

  dispose(): void {
    this.geometry.dispose();
    this.lipGeometry.dispose();
    this.lipShape.material.dispose();
    this.lips.dispose();
    for (const shape of this.shapes) shape.material.dispose();
  }
}

/** Pooled crack networks: one is reused an impact. */
export class FissureSystem {
  readonly group = new THREE.Group();
  readonly active: Fissure[] = [];
  private readonly pool: Fissure[] = [];

  constructor(readonly scene: THREE.Object3D) {
    this.group.name = "Fissures";
    scene.add(this.group);
  }

  /**
   * Tears the ground open.
   * @param position where it was hit, in the cast's space (only x and z are used)
   * @param options  { radius, life, height }
   */
  spawn(position: THREE.Vector3, options: FissureOptions = {}): Fissure {
    const fissure = this.pool.pop() ?? new Fissure();
    fissure.spawn(position, options);
    fissure.group.visible = true;
    this.group.add(fissure.group);
    this.active.push(fissure);
    return fissure;
  }

  private release(fissure: Fissure): void {
    fissure.group.visible = false;
    this.group.remove(fissure.group);
    this.pool.push(fissure);
  }

  update(dt: number): void {
    for (let i = this.active.length - 1; i >= 0; i--) {
      if (!this.active[i].update(dt)) this.release(this.active.splice(i, 1)[0]);
    }
  }

  clear(): void {
    for (const fissure of this.active) this.release(fissure);
    this.active.length = 0;
  }

  reset(): void {
    this.clear();
  }

  dispose(): void {
    this.clear();
    for (const fissure of this.pool) fissure.dispose();
    this.pool.length = 0;
    this.group.parent?.remove(this.group);
  }
}
