// A flock (the reference's vfx/Swarm.js): up to a few hundred instanced agents on a flock worked
// out in the vertex shader: ember birds, falling leaves, a blizzard of glyph cards, blood
// droplets, drifting motes. One draw call however many agents, as long as they share a
// silhouette.
//
// The agents carry a seed and a slot and nothing else: the flock is a closed-form function of
// time (see swarm.wesl), so every setting can change while it is in the air.
//
// `latticeX * latticeY * latticeZ` is the number of distinct cells. Ask for more agents than that
// and they double up. `latticeZ` is the number of ranks strung out behind the lead, and `lag` how
// far back the last of them is in seconds: a long thin skein is 4 x 2 x 16, a wall of glyphs
// coming at you 14 x 10 x 2.
//
//   this.swarm = new Swarm(this, { capacity: 384, silhouette: Silhouette.CARD });   // in createShaders
//   this.swarm.roll(seed);                                                          // in onSpawn
//   this.swarm.setBasis(this.origin, this.direction, this.side, this.length);       // every frame
//   this.swarm.setColors(c.colorA, c.colorB, c.colorC, c.colorD);
//   this.swarm.update(this.age, params);
//   this.swarm.leadPoint(out);
//   this.swarm.reset();                                                             // in onDestroy

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { rand } from "../random";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import { disruptUniforms, hookFieldsWesl } from "./hook_fields";
import swarmWesl from "./swarm.wesl?raw";

/** What an agent looks like: a silhouette drawn in the fragment shader. */
export const Silhouette = Object.freeze({
  /** Swept wings with a real fold, the body along the heading. */
  BIRD: 0,
  /** A tapered lens with a midrib and a curl across the chord. */
  LEAF: 1,
  /** A rounded plate carrying a glyph. */
  CARD: 2,
  /** A bulb and a tail, the tail towards the back. */
  DROPLET: 3,
  /** A soft round. */
  MOTE: 4,
});

/** Where the flock's lead point is, and how it moves. */
export const LeadPath = Object.freeze({
  /** A fixed point: a flock milling around a target. */
  POINT: 0,
  /** Down the cast's line, with a loft. */
  LINE: 1,
  /** A circle about the far point: a cyclone's debris, a summoning ring. */
  ORBIT: 2,
});

/** What makes the flock's shape: a spell (`Ability.shape`). */
export interface ShapeHost {
  shape(options: ShapeOptions): Shape;
}

export interface SwarmOptions {
  /** The most agents it will ever draw. */
  capacity?: number;
  /** The silhouette it starts with (`params.silhouette` can change it any frame). */
  silhouette?: number;
  /** Added light (embers) or ordinary blending (leaves). */
  additive?: boolean;
  renderOrder?: number;
  name?: string | null;
}

export type SwarmParams = ReturnType<typeof swarmParams>;

const _leadA = new THREE.Vector3();
const _leadB = new THREE.Vector3();

export class Swarm {
  readonly capacity: number;
  readonly geometry: THREE.InstancedBufferGeometry;
  readonly material: THREE.Material;
  readonly mesh: THREE.Mesh;
  readonly shape: Shape;
  /** The cast's number: it shifts the whole lattice. */
  seed = 0;
  liveAgents = 0;

  // Per agent: its seed (0..1, the only thing it carries) and its slot.
  private readonly seeds: THREE.InstancedBufferAttribute;
  protected readonly _origin = new THREE.Vector3();
  protected readonly _direction = new THREE.Vector3(0, 0, 1);
  protected readonly _side = new THREE.Vector3(1, 0, 0);
  protected _length = 1;
  /** What `update()` was last given, defaults filled in. */
  private readonly _p = swarmParams();

  constructor(parent: ShapeHost, { capacity = 256, silhouette = Silhouette.BIRD as number, additive = true, renderOrder = 12, name = null }: SwarmOptions = {}) {
    this.capacity = Math.max(1, Math.round(capacity));

    // Three columns, two rows: the middle column is what lets the wings fold.
    const columns = [-1, 0, 1];
    const positions = new Float32Array(6 * 3);
    const uvs = new Float32Array(6 * 2);
    for (let c = 0; c < 3; c++) {
      for (let r = 0; r < 2; r++) {
        const v = (c * 2 + r) * 3;
        const t = (c * 2 + r) * 2;
        positions[v + 0] = columns[c];
        positions[v + 1] = r === 0 ? -1 : 1;
        positions[v + 2] = 0;
        uvs[t + 0] = (columns[c] + 1) * 0.5;
        uvs[t + 1] = r;
      }
    }
    const indices = new Uint16Array(12);
    for (let c = 0; c < 2; c++) {
      const a = c * 2;
      const o = c * 6;
      indices[o + 0] = a;
      indices[o + 1] = a + 2;
      indices[o + 2] = a + 1;
      indices[o + 3] = a + 1;
      indices[o + 4] = a + 2;
      indices[o + 5] = a + 3;
    }

    this.seeds = new THREE.InstancedBufferAttribute(new Float32Array(this.capacity * 4), 4).setUsage(THREE.DynamicDrawUsage);
    for (let i = 0; i < this.capacity; i++) {
      this.seeds.array[i * 4] = rand();
      this.seeds.array[i * 4 + 1] = i;
    }

    const geometry = new THREE.InstancedBufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
    geometry.setAttribute("uv", new THREE.BufferAttribute(uvs, 2));
    geometry.setAttribute("fx0", this.seeds);
    geometry.setIndex(new THREE.BufferAttribute(indices, 1));
    geometry.instanceCount = 0;
    // Placed by the shader: its own bounds mean nothing.
    geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
    this.geometry = geometry;

    this.shape = parent.shape({
      name: name ?? "Swarm",
      source: swarmWesl,
      includes: [hookFieldsWesl],
      geometry,
      blend: additive ? "add" : "blend",
      readsDepth: true,
      doubleSided: true,
      depthWrite: false,
      uniforms: {
        uSeed: 0,

        uLeadMode: LeadPath.LINE, uLeadA: new THREE.Vector3(), uLeadB: new THREE.Vector3(0, 0, 1), uForward: new THREE.Vector3(0, 0, 1), uSideAxis: new THREE.Vector3(1, 0, 0),
        uLeadRise: 0, uLeadS: 0, uLeadRate: 1, uOrbitRadius: 3, uOrbitHeight: 1.5, uOrbitTurns: 1,

        uLattice: new THREE.Vector3(6, 3, 8), uSpacingSide: 0.5, uSpacingUp: 0.35, uLag: 0.5, uJitter: 0.12, uChurn: 0.7, uBreathe: 0.18, uBreatheRate: 1.6,
        uWander: 0.14, uWanderScale: 0.5, uWanderSpeed: 0.5, uGather: 1,

        uSize: 0.32, uAspect: 1.5, uSizeJitter: 0.3, uBillboard: 0, uBank: 0.06, uBankMax: 1.2, uDihedral: 0.3, uFlapRate: 5, uCurl: 0, uEdgeStretch: 1.6, uReveal: 1, uRevealSpread: 0.35,

        uShape: silhouette, uSweep: 0.85, uGlyphWeight: 0.07, uGlyphStrokes: 4, uCardFrame: 0.35, uEdgeGain: 2.4, uLit: 0,

        uColorA: new THREE.Color("#ffe6b0"), uColorB: new THREE.Color("#ff8a3c"), uColorC: new THREE.Color("#8a2a0c"), uColorD: new THREE.Color("#1a0a06"),
        uTint: 0.2, uTintJitter: 0.25, uTintAlong: 0.35, uOpacity: 1, uGlow: 1.3, uGlobalGlow: 1, uSoftFade: 0.35, uAdditive: additive ? 1 : 0,

        // The colony part of the shader (a shape to settle onto, a density wave, crawling):
        // idle here, driven by `ColonySwarm` in colony.ts.
        uShapeA: 0, uShapeB: 0, uShapeBlend: 0, uCondense: 0, uShapeSize: new THREE.Vector3(1.4, 1.4, 1.4), uShapeOffset: new THREE.Vector3(), uShapeSpin: 0, uShapeFill: 0.6, uShapeSteps: 3, uShapeSlack: 0.85, uShapeRough: 0.06,
        uWaveAmp: 0, uWaveLength: 2.5, uWaveSpeed: 3, uWaveAxis: new THREE.Vector3(0, 1, 0), uCling: 0, uFloorY: 0, uCrawlHeight: 0.12,

        // The scene hooks' disruption field: the hooks' own vectors, so it follows them.
        ...disruptUniforms(),
      },
    });
    this.material = this.shape.material;
    this.mesh = this.shape.mesh;
    this.mesh.renderOrder = renderOrder;
    this.mesh.visible = false;

    this._p.silhouette = silhouette;
  }

  get uniforms(): Shape["u"] {
    return this.shape.u;
  }

  /** Agents drawn on the last update (a spell's `instanceCount`). */
  get count(): number {
    return this.liveAgents;
  }

  /** One, however many agents. */
  get drawCalls(): number {
    return 1;
  }

  /** The gradient's four colours, none worked out from another: colours or "#rrggbb" strings
   * straight from a spell's settings. Without `d`, `c` is repeated. */
  setColors(a: THREE.Color | string, b: THREE.Color | string, c: THREE.Color | string, d?: THREE.Color | string | null): this {
    const u = this.shape.u;
    u.uColorA.value.copy(typeof a === "string" ? getColor(a) : a);
    u.uColorB.value.copy(typeof b === "string" ? getColor(b) : b);
    u.uColorC.value.copy(typeof c === "string" ? getColor(c) : c);
    const tail = d ?? c;
    u.uColorD.value.copy(typeof tail === "string" ? getColor(tail) : tail);
    return this;
  }

  /** The cast's frame: once a frame. */
  setBasis(origin: THREE.Vector3, direction: THREE.Vector3, side: THREE.Vector3, length: number): this {
    this._origin.copy(origin);
    this._direction.copy(direction);
    this._side.copy(side);
    this._length = Math.max(0.01, length);
    return this;
  }

  /** Rolls every agent's seed again: in `onSpawn` and nowhere else. `seed` is the cast's own
   * number, which shifts the whole lattice. */
  roll(seed: number = rand() * 100): this {
    this.seed = seed;
    this.shape.u.uSeed.value = seed;
    for (let i = 0; i < this.capacity; i++) this.seeds.array[i * 4] = rand();
    this.seeds.needsUpdate = true;
    return this;
  }

  /** Hides the flock, ready for the next cast. */
  reset(): void {
    this.liveAgents = 0;
    this.geometry.instanceCount = 0;
    this.mesh.visible = false;
  }

  private _resolve(params: Partial<SwarmParams>): SwarmParams {
    const p = this._p as Record<string, number>;
    const defaults = DEFAULT_PARAMS as Record<string, number>;
    const given = params as Record<string, number | undefined>;
    for (const key in defaults) {
      const value = given[key];
      p[key] = value === undefined ? defaults[key] : value;
    }
    return this._p;
  }

  /** Gives the shader this frame's settings; every key falls back to `swarmParams()` where it's
   * absent. `_now` is the cast's age, taken for symmetry with the other blocks: the flock's own
   * clock is the shaders' shared one, so its churn doesn't start again with every cast. */
  update(_now: number, params?: Partial<SwarmParams> | null): void {
    const p = this._resolve(params ?? DEFAULT_PARAMS);
    const u = this.shape.u;

    const count = Math.max(0, Math.min(this.capacity, Math.round(p.count)));
    this.liveAgents = count;
    this.geometry.instanceCount = count;
    this.mesh.visible = count > 0 && p.opacity > 0 && p.size > 0;

    // The lead's two ends, from the basis every frame.
    _leadA.copy(this._origin).addScaledVector(this._direction, p.handForward).addScaledVector(this._side, p.handSide);
    _leadA.y = p.handHeight;
    _leadB.copy(this._origin).addScaledVector(this._direction, this._length);
    _leadB.y = p.endHeight;

    u.uLeadMode.value = p.leadMode;
    u.uLeadA.value.copy(_leadA);
    u.uLeadB.value.copy(_leadB);
    u.uForward.value.copy(this._direction);
    u.uSideAxis.value.copy(this._side);
    u.uLeadRise.value = p.leadRise;
    u.uLeadS.value = p.leadS;
    u.uLeadRate.value = p.leadRate;
    u.uOrbitRadius.value = p.orbitRadius;
    u.uOrbitHeight.value = p.orbitHeight;
    u.uOrbitTurns.value = p.orbitTurns;

    // The formation.
    u.uLattice.value.set(Math.max(1, Math.round(p.latticeX)), Math.max(1, Math.round(p.latticeY)), Math.max(1, Math.round(p.latticeZ)));
    u.uSpacingSide.value = p.spacingSide;
    u.uSpacingUp.value = p.spacingUp;
    u.uLag.value = p.lag;
    u.uJitter.value = p.jitter;
    u.uChurn.value = p.churn;
    u.uBreathe.value = p.breathe;
    u.uBreatheRate.value = p.breatheRate;
    u.uWander.value = p.wander;
    u.uWanderScale.value = p.wanderScale;
    u.uWanderSpeed.value = p.wanderSpeed;
    u.uGather.value = p.gather;

    // The body.
    u.uSize.value = p.size;
    u.uAspect.value = p.aspect;
    u.uSizeJitter.value = p.sizeJitter;
    u.uBillboard.value = p.billboard;
    u.uBank.value = p.bank;
    u.uBankMax.value = p.bankMax;
    u.uDihedral.value = p.dihedral;
    u.uFlapRate.value = p.flapRate;
    u.uCurl.value = p.curl;
    u.uEdgeStretch.value = p.edgeStretch;
    u.uReveal.value = p.reveal;
    u.uRevealSpread.value = p.revealSpread;

    // The silhouette.
    u.uShape.value = p.silhouette;
    u.uSweep.value = p.sweep;
    u.uGlyphWeight.value = p.glyphWeight;
    u.uGlyphStrokes.value = p.glyphStrokes;
    u.uCardFrame.value = p.cardFrame;
    u.uEdgeGain.value = p.edgeGain;
    u.uLit.value = p.lit;

    u.uTint.value = p.tint;
    u.uTintJitter.value = p.tintJitter;
    u.uTintAlong.value = p.tintAlong;
    u.uOpacity.value = p.opacity;
    u.uGlow.value = p.glow;
    u.uGlobalGlow.value = settings.global.glow;
    u.uSoftFade.value = p.softFade;
  }

  /** Where the lead point is now (the spell's space): what the shader's `lead_at` works out,
   * for a light, a burst or an emitter on the flock's front. */
  leadPoint(out: THREE.Vector3): THREE.Vector3 {
    const p = this._p;
    if (p.leadMode === LeadPath.ORBIT) {
      const a = p.leadS * Math.PI * 2 * p.orbitTurns;
      out.copy(this._origin).addScaledVector(this._direction, this._length);
      out.x += Math.cos(a) * p.orbitRadius;
      out.z += Math.sin(a) * p.orbitRadius;
      out.y = p.endHeight + p.orbitHeight;
      return out;
    }
    if (p.leadMode === LeadPath.LINE) {
      const t = Math.max(-0.5, Math.min(1, p.leadS));
      _leadA.copy(this._origin).addScaledVector(this._direction, p.handForward).addScaledVector(this._side, p.handSide);
      _leadA.y = p.handHeight;
      _leadB.copy(this._origin).addScaledVector(this._direction, this._length);
      _leadB.y = p.endHeight;
      out.copy(_leadA).lerp(_leadB, t);
      out.y += p.leadRise * Math.sin(Math.PI * Math.max(0, Math.min(1, t)));
      return out;
    }
    out.copy(this._origin).addScaledVector(this._direction, this._length);
    out.y = p.endHeight;
    return out;
  }

  dispose(): void {
    this.geometry.dispose();
    this.material.dispose();
    this.mesh.parent?.remove(this.mesh);
  }
}

/** Every key `update()` takes, with its default and its unit. */
export function swarmParams() {
  return {
    // How many: live agents, held to the capacity.
    count: 96,

    // The lead.
    leadMode: LeadPath.LINE as number, // LeadPath.*
    leadS: 0, // where the lead is now, 0..1 along its path
    leadRate: 1, // how fast that advances a second
    leadRise: 1.2, // metres the lead lofts at mid-span
    handForward: 0.6, // metres downrange of the caster
    handSide: 0.35, // metres to the caster's side
    handHeight: 1.4, // metres off the floor
    endHeight: 0.9, // metres off the floor at the target
    orbitRadius: 3, // metres
    orbitHeight: 1.5, // metres above the target
    orbitTurns: 1, // turns per unit of leadS

    // The formation.
    latticeX: 6, // cells across
    latticeY: 3, // cells up
    latticeZ: 8, // ranks strung out behind the lead
    spacingSide: 0.5, // metres between cells sideways
    spacingUp: 0.35, // metres between cells up
    lag: 0.5, // seconds the back rank trails the lead by
    jitter: 0.12, // metres of slop off the cell
    churn: 0.7, // radians a second the formation rolls
    breathe: 0.18, // the share it swells by
    breatheRate: 1.6, // radians a second
    wander: 0.14, // metres of curl drift: keep it under half the spacing
    wanderScale: 0.5, // features a metre
    wanderSpeed: 0.5,
    gather: 1, // 0 collapses every agent onto the lead's own path

    // The body.
    size: 0.32, // metres, nose to tail
    aspect: 1.5, // span over length
    sizeJitter: 0.3, // plus or minus a share
    billboard: 0, // 0 the agent's own frame, 1 facing the camera
    bank: 0.06, // radians of roll per m/s² of sideways acceleration
    bankMax: 1.2, // radians
    dihedral: 0.3, // the wings' fold, a share of the size
    flapRate: 5, // beats a second
    curl: 0, // a leaf's curl across the chord, a share of the size
    edgeStretch: 1.6, // how much an edge-on card grows, 1 or more
    reveal: 1, // 0..1: agents appear as this passes their dice
    revealSpread: 0.35, // that wave's width

    // The silhouette.
    silhouette: Silhouette.BIRD as number,
    sweep: 0.85, // BIRD: how far the wings rake back
    glyphWeight: 0.07, // CARD: a stroke's half-width, card units
    glyphStrokes: 4, // CARD: strokes in the walk, 1..6
    cardFrame: 0.35, // CARD: the border's brightness
    edgeGain: 2.4, // what the light is multiplied by edge-on
    lit: 0, // 0 emissive, 1 wrapped diffuse

    // Colour.
    tint: 0.2, // where in the gradient the flock sits
    tintJitter: 0.25, // a walk along it per agent
    tintAlong: 0.35, // and from head to tail
    opacity: 1,
    glow: 1.3,
    softFade: 0.35, // metres of depth feather against solid things
  };
}

const DEFAULT_PARAMS = swarmParams();
