// A discharge that hops instead of travelling (the reference's vfx/ArcNetwork.js): a handful of
// points scattered between two anchors, and a clock that lights the hops between them one after
// another.
//
// It holds three things. The scatter: where each node sits between the anchors, as shares
// (along, lateral, lift) rolled once per cast from one seed; the metres come from the live
// `scatter` and `lift`, so changing either re-routes a chain already in the air. The clock: a
// cursor counted in hops (dt / hopTime), so changing the hop time changes what happens next and
// not what already happened; a hop is dark until the cursor reaches it, holds for `hold` hops,
// then decays over `overlap` hops. And the hook: onNode(index, position, count) fires exactly
// once per node, on the frame the cursor reaches it: the burst, the light and the mark go there.
//
// It draws through FilamentPaths in CHAIN mode, on one role; the other three roles stay free
// for the spell (net.paths.role(1)).
//
//   this.net = new ArcNetwork(this.group, { capacity: 24 });
//   this.net.onNode = this.nodeBurst.bind(this);   // once, never per frame
//   // onSpawn
//   this.net.reset(rand() * 100);
//   // every frame
//   this.net.from.copy(_hand);
//   this.net.to.copy(_target);
//   this.net.update(dt, this.params, fade);        // params: arcNetworkParams() + filamentLook()

import * as THREE from "three/webgpu";
import { clamp, hash11, saturate } from "../math";
import { type FilamentLook, FilamentPaths, type FilamentRole, MAX_CHAIN_NODES } from "./filament_paths";

const _node = new THREE.Vector3();

/** What update() reads, with the defaults a missing field falls back to. The params also carry
 * every field of filamentLook(): they're handed on to the filaments, so a spell keeps one
 * object. */
export function arcNetworkParams() {
  return {
    // The graph.
    nodes: 6, // points including both ends, 2..MAX_CHAIN_NODES
    filaments: 3, // whole polylines drawn over the same nodes
    scatter: 1.6, // metres the nodes' sideways shares are scaled by
    lift: 0.5, // metres the nodes' upward shares are scaled by
    alongJitter: 0.5, // 0..1 of a hop that a node may slide down the line

    // Each hop.
    sag: 0.12, // metres a hop bows downward at its middle
    bow: 0.3, // metres a hop bows sideways, alternating hop by hop
    floorY: 0.06, // metres: a filament is kept above this

    // The clock.
    hopTime: 0.045, // seconds per hop
    hold: 1.4, // hops a lit segment stays at full
    overlap: 2.6, // hops it then decays over
    tip: 0.3, // how much of a hop the front is smeared over

    // The chain's share of the look.
    kink: 1, // multiplies the look's `jitter`
    chainWidth: 1, // multiplies the look's `width`
    dim: 1, // 0..1 alpha
    groundDamp: 0.55, // 0..1 on the kink's height: a chain skimming the floor wants under 1
  };
}

export type ArcNetworkParams = Partial<ReturnType<typeof arcNetworkParams>> & FilamentLook;

export interface ArcNetworkOptions {
  /** Filaments to draw through instead of making its own: the network then doesn't free them. */
  paths?: FilamentPaths;
  /** Which of their role slots the chain takes. */
  role?: number;
  /** Nodes along one filament (its own filaments only). More than a bolt's: a polyline has
   * corners, and a corner between two samples rounds itself off. */
  samples?: number;
  /** The most filaments (its own only). */
  capacity?: number;
  renderOrder?: number;
}

export class ArcNetwork {
  /** The filaments it draws through. Its other roles are the spell's to use. */
  readonly paths: FilamentPaths;
  /** True when it made the filaments, so it may free them. */
  private readonly _ownsPaths: boolean;
  private readonly _role: FilamentRole;
  /** The anchors: write them every frame. */
  readonly from = new THREE.Vector3();
  readonly to = new THREE.Vector3(0, 0, 1);
  /** Fired once per node, on the frame the cursor reaches it. `position` is scratch: read it,
   * don't keep it. Set it once. */
  onNode: ((index: number, position: THREE.Vector3, count: number) => void) | null = null;
  // The dice.
  private readonly _lateral = new Float32Array(MAX_CHAIN_NODES);
  private readonly _lift = new Float32Array(MAX_CHAIN_NODES);
  private readonly _slide = new Float32Array(MAX_CHAIN_NODES);
  seed = 0;
  /** The lit front, in hops. */
  cursor = 0;
  private _fired = 0;
  private _nodes = 2;

  constructor(parent: THREE.Object3D | null, options: ArcNetworkOptions = {}) {
    this.paths = options.paths ?? new FilamentPaths(parent, { samples: options.samples ?? 96, capacity: options.capacity ?? 24, renderOrder: options.renderOrder });
    this._ownsPaths = !options.paths;
    this._role = this.paths.role(options.role ?? 0);
    this.reseed(0);
  }

  /** The two meshes. */
  get object3D(): THREE.Object3D {
    return this.paths.object3D;
  }

  /** Two: the chain shares the strip with whatever else is on it. */
  get drawCalls(): number {
    return this.paths.drawCalls;
  }

  /** Live nodes, including both ends. */
  get nodeCount(): number {
    return this._nodes;
  }

  /** Hops between them. */
  get segments(): number {
    return Math.max(1, this._nodes - 1);
  }

  /** 0..1 of the way down the chain the front has reached. */
  get progress(): number {
    return saturate(this.cursor / this.segments);
  }

  /** True once the last node has lit. */
  get arrived(): boolean {
    return this.cursor >= this.segments;
  }

  /** Nodes whose hook has already fired. */
  get firedCount(): number {
    return this._fired;
  }

  /** Re-rolls the scatter. The same seed gives the same route, and it can be called at any time,
   * mid-cast too: the clock is left alone, so the discharge doesn't restart, the rest of it just
   * goes somewhere else. */
  reseed(seed: number): this {
    this.seed = seed;
    for (let i = 0; i < MAX_CHAIN_NODES; i++) {
      // Alternating sides: two nodes running on the same side draw a curve, and the zig is the
      // whole point of a chain. How far still varies.
      const side = i % 2 === 0 ? 1 : -1;
      this._lateral[i] = side * (0.35 + 0.65 * hash11(seed + i * 3.71));
      this._lift[i] = hash11(seed + i * 7.13 + 11.7);
      this._slide[i] = hash11(seed + i * 5.31 + 41.3) - 0.5;
    }
    return this;
  }

  /** Starts a cast: re-rolls, rewinds the clock, un-fires every hook. */
  reset(seed: number): this {
    this.reseed(seed);
    this.cursor = 0;
    this._fired = 0;
    return this;
  }

  /** Where node `i` is, in metres: the shader's arithmetic, so a burst lands on the node. */
  nodePoint(i: number, out: THREE.Vector3): THREE.Vector3 {
    return this.paths.nodePoint(this._role.index, i, out);
  }

  /** Moves the clock on, works the graph out again and fires the hooks that came due. `fade` is
   * 1 while lit, falling to 0 as it blows out. */
  update(dt: number, p: ArcNetworkParams, fade = 1): void {
    const n = clamp(Math.round(p.nodes ?? 6), 2, MAX_CHAIN_NODES);
    this._nodes = n;
    this.paths.setNodeCount(n);

    // The scatter, against the live node count: `along` is worked out here and not kept, so
    // dropping from seven nodes to four re-spaces the ones left.
    const segs = n - 1;
    const slide = (p.alongJitter ?? 0.5) / segs;
    for (let i = 0; i < n; i++) {
      const end = i === 0 || i === n - 1;
      const along = end ? i / segs : i / segs + this._slide[i] * slide;
      // The ends are the anchors themselves: scattering those makes the cast look like it missed.
      this.paths.setNode(i, along, end ? 0 : this._lateral[i], end ? 0 : this._lift[i]);
    }

    // The clock.
    const hop = Math.max(p.hopTime ?? 0.045, 1e-4);
    const hold = Math.max(p.hold ?? 1.4, 0);
    const overlap = Math.max(p.overlap ?? 2.6, 1e-3);
    this.cursor += dt / hop;
    // Parked once the tail has passed the last node, so it keeps the precision the front's smear
    // needs.
    this.cursor = Math.min(this.cursor, segs + hold + overlap + 1);

    // The role.
    this._role.count = Math.max(1, Math.round(p.filaments ?? 3));
    this._role.chain(this.from, this.to, p.scatter ?? 1.6, p.lift ?? 0.5, p.sag ?? 0.12, p.bow ?? 0.3, this.cursor, hold, overlap, Math.max(p.tip ?? 0.3, 1e-3));
    this._role.style(p.kink ?? 1, p.chainWidth ?? 1, p.dim ?? 1, p.groundDamp ?? 0.55);
    this._role.ends(1, 1, 1, 1);
    // The chain has its own front; of `draw` it only wants the floor.
    this._role.draw(2, 0.08, p.floorY ?? 0.06, 0);

    // The hooks, after the role is set so a node can be found.
    while (this._fired < n && this.cursor >= this._fired) {
      const index = this._fired;
      this._fired++;
      if (this.onNode) this.onNode(index, this.nodePoint(index, _node), n);
    }

    this.paths.sync(p, fade, this.seed);
  }

  /** Retires the chain; it can be used again. */
  clear(): void {
    this._role.retire();
    this.cursor = 0;
    this._fired = 0;
    if (this._ownsPaths) this.paths.clear();
  }

  dispose(): void {
    if (this._ownsPaths) this.paths.dispose();
  }
}
