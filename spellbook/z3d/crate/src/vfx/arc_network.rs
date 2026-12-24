//! A discharge that hops instead of travelling: a handful of points scattered between two
//! anchors, and a clock that lights the hops between them one after another (the reference's
//! `ArcNetwork`).
//!
//! It holds three things. The scatter: where each node sits between the anchors, as shares
//! (`along`, `lateral`, `lift`) rolled once per cast from one seed; the metres come from the live
//! `scatter` and `lift`, so changing either re-routes a chain already in the air. The clock: a
//! cursor counted in hops (`dt / hop_time`), so changing the hop time changes what happens next
//! and not what already happened; a hop is dark until the cursor reaches it, holds for `hold`
//! hops, then decays over `overlap` hops. And the nodes that have fired: `update` returns the
//! ones the cursor reached this frame, each exactly once, for the burst, the light and the mark.
//!
//! It draws through `FilamentPaths` in chain mode, on one role; the other three roles stay free
//! for the spell (`net.paths.role(1)`).
//!
//! ```ignore
//! // new
//! let net = ArcNetwork::new(fx, ArcNetworkOptions { capacity: 24, ..default() });
//! // on_spawn
//! self.net.reset(fx.rand() * 100.0);
//! // every frame
//! self.net.from = hand;
//! self.net.to = target;
//! for i in self.net.update(fx, dt, &params, fade) {
//!     let at = self.net.node_point(i);
//!     // the burst, the light, the mark
//! }
//! // on_destroy
//! self.net.clear(fx);
//! ```

use z3d_engine::prelude::*;

use crate::math::hash11;
use crate::runtime::{Fx, saturate};
use crate::vfx::filament_paths::{FilamentLook, FilamentOptions, FilamentPaths, MAX_CHAIN_NODES};

/// What `update` reads, every frame. `look` is handed on to the filaments.
#[derive(Clone, Copy, Debug)]
pub struct ArcNetworkParams {
    // The graph.
    /// Points including both ends, 2..MAX_CHAIN_NODES.
    pub nodes: f32,
    /// Whole polylines drawn over the same nodes.
    pub filaments: f32,
    /// Metres the nodes' sideways shares are scaled by.
    pub scatter: f32,
    /// Metres the nodes' upward shares are scaled by.
    pub lift: f32,
    /// 0..1 of a hop that a node may slide down the line.
    pub along_jitter: f32,

    // Each hop.
    /// Metres a hop bows downward at its middle.
    pub sag: f32,
    /// Metres a hop bows sideways, alternating hop by hop.
    pub bow: f32,
    /// Metres: a filament is kept above this.
    pub floor_y: f32,

    // The clock.
    /// Seconds per hop.
    pub hop_time: f32,
    /// Hops a lit segment stays at full.
    pub hold: f32,
    /// Hops it then decays over.
    pub overlap: f32,
    /// How much of a hop the front is smeared over.
    pub tip: f32,

    // The chain's share of the look.
    /// Multiplies the look's `jitter`.
    pub kink: f32,
    /// Multiplies the look's `width`.
    pub chain_width: f32,
    /// 0..1 alpha.
    pub dim: f32,
    /// 0..1 on the kink's height: a chain skimming the floor wants under 1.
    pub ground_damp: f32,

    /// The filaments' look, shared by every role on the strip.
    pub look: FilamentLook,
}

impl Default for ArcNetworkParams {
    fn default() -> Self {
        ArcNetworkParams {
            nodes: 6.0,
            filaments: 3.0,
            scatter: 1.6,
            lift: 0.5,
            along_jitter: 0.5,
            sag: 0.12,
            bow: 0.3,
            floor_y: 0.06,
            hop_time: 0.045,
            hold: 1.4,
            overlap: 2.6,
            tip: 0.3,
            kink: 1.0,
            chain_width: 1.0,
            dim: 1.0,
            ground_damp: 0.55,
            look: FilamentLook::default(),
        }
    }
}

/// The reference's `arcNetworkParams()`.
pub fn arc_network_params() -> ArcNetworkParams {
    ArcNetworkParams::default()
}

pub struct ArcNetworkOptions {
    /// Filaments to draw through instead of making its own: the spell then clears them itself.
    pub paths: Option<FilamentPaths>,
    /// Which of their role slots the chain takes.
    pub role: usize,
    /// Nodes along one filament (its own filaments only). More than a bolt's: a polyline has
    /// corners, and a corner between two samples rounds itself off.
    pub samples: usize,
    /// The most filaments (its own only).
    pub capacity: usize,
    pub render_order: f32,
}

impl Default for ArcNetworkOptions {
    fn default() -> Self {
        ArcNetworkOptions { paths: None, role: 0, samples: 96, capacity: 24, render_order: 11.0 }
    }
}

pub struct ArcNetwork {
    /// The filaments it draws through. Its other roles are the spell's to use.
    pub paths: FilamentPaths,
    /// True when it made the filaments, so `clear` clears them too.
    owns_paths: bool,
    role: usize,
    /// The anchors: write them every frame.
    pub from: Vec3,
    pub to: Vec3,
    // The dice.
    lateral: [f32; MAX_CHAIN_NODES],
    lift: [f32; MAX_CHAIN_NODES],
    slide: [f32; MAX_CHAIN_NODES],
    pub seed: f32,
    /// The lit front, in hops.
    pub cursor: f32,
    fired: usize,
    nodes: usize,
}

impl ArcNetwork {
    pub fn new(fx: &mut Fx, options: ArcNetworkOptions) -> Self {
        let owns_paths = options.paths.is_none();
        let paths = match options.paths {
            Some(paths) => paths,
            None => FilamentPaths::new(fx, FilamentOptions { samples: options.samples, capacity: options.capacity, render_order: options.render_order }),
        };
        let mut net = ArcNetwork {
            paths,
            owns_paths,
            role: options.role,
            from: Vec3::ZERO,
            to: Vec3::Z,
            lateral: [0.0; MAX_CHAIN_NODES],
            lift: [0.0; MAX_CHAIN_NODES],
            slide: [0.0; MAX_CHAIN_NODES],
            seed: 0.0,
            cursor: 0.0,
            fired: 0,
            nodes: 2,
        };
        net.reseed(0.0);
        net
    }

    /// Two: the chain shares the strip with whatever else is on it.
    pub fn draw_calls(&self) -> usize {
        self.paths.draw_calls()
    }

    /// Live nodes, including both ends.
    pub fn node_count(&self) -> usize {
        self.nodes
    }

    /// Hops between them.
    pub fn segments(&self) -> usize {
        self.nodes.saturating_sub(1).max(1)
    }

    /// 0..1 of the way down the chain the front has reached.
    pub fn progress(&self) -> f32 {
        saturate(self.cursor / self.segments() as f32)
    }

    /// True once the last node has lit.
    pub fn arrived(&self) -> bool {
        self.cursor >= self.segments() as f32
    }

    /// Nodes that have already fired.
    pub fn fired_count(&self) -> usize {
        self.fired
    }

    /// Re-rolls the scatter. The same seed gives the same route, and it can be called at any
    /// time, mid-cast too: the clock is left alone, so the discharge doesn't restart, the rest of
    /// it just goes somewhere else.
    pub fn reseed(&mut self, seed: f32) -> &mut Self {
        self.seed = seed;
        for i in 0..MAX_CHAIN_NODES {
            let n = i as f32;
            // Alternating sides: two nodes running on the same side draw a curve, and the zig
            // is the whole point of a chain. How far still varies.
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            self.lateral[i] = side * (0.35 + 0.65 * hash11(seed + n * 3.71));
            self.lift[i] = hash11(seed + n * 7.13 + 11.7);
            self.slide[i] = hash11(seed + n * 5.31 + 41.3) - 0.5;
        }
        self
    }

    /// Starts a cast: re-rolls, rewinds the clock, un-fires every node.
    pub fn reset(&mut self, seed: f32) -> &mut Self {
        self.reseed(seed);
        self.cursor = 0.0;
        self.fired = 0;
        self
    }

    /// Where node `i` is, in metres: the shader's arithmetic, so a burst lands on the node.
    pub fn node_point(&self, i: usize) -> Vec3 {
        self.paths.node_point(self.role, i)
    }

    /// Moves the clock on, works the graph out again and gives the filaments their look. Returns
    /// the nodes the cursor reached this frame, each exactly once (`node_point(i)` is where).
    /// `fade` is 1 while lit, falling to 0 as it blows out.
    pub fn update(&mut self, fx: &mut Fx, dt: f32, p: &ArcNetworkParams, fade: f32) -> std::ops::Range<usize> {
        let n = (p.nodes.round().max(0.0) as usize).clamp(2, MAX_CHAIN_NODES);
        self.nodes = n;
        self.paths.set_node_count(n as f32);

        // The scatter, against the live node count: `along` is worked out here and not kept, so
        // dropping from seven nodes to four re-spaces the ones left.
        let segs = (n - 1) as f32;
        let slide = p.along_jitter / segs;
        for i in 0..n {
            let end = i == 0 || i == n - 1;
            let along = if end { i as f32 / segs } else { i as f32 / segs + self.slide[i] * slide };
            // The ends are the anchors themselves: scattering those makes the cast look like it
            // missed.
            self.paths.set_node(i, along, if end { 0.0 } else { self.lateral[i] }, if end { 0.0 } else { self.lift[i] });
        }

        // The clock.
        let hop = p.hop_time.max(1e-4);
        let hold = p.hold.max(0.0);
        let overlap = p.overlap.max(1e-3);
        self.cursor += dt / hop;
        // Parked once the tail has passed the last node, so it keeps the precision the front's
        // smear needs.
        self.cursor = self.cursor.min(segs + hold + overlap + 1.0);

        // The role.
        let (from, to, cursor) = (self.from, self.to, self.cursor);
        self.paths
            .role(self.role)
            .set_count(p.filaments.round().max(1.0))
            .chain(from, to, p.scatter, p.lift, p.sag, p.bow, cursor, hold, overlap, p.tip.max(1e-3))
            .style(p.kink, p.chain_width, p.dim, p.ground_damp)
            .ends(1.0, 1.0, 1.0, 1.0)
            // The chain has its own front; of `draw` it only wants the floor.
            .draw(2.0, 0.08, p.floor_y, 0.0);

        // The nodes that came due, after the role is set so each one can be found.
        let first = self.fired;
        while self.fired < n && self.cursor >= self.fired as f32 {
            self.fired += 1;
        }

        self.paths.sync(fx, &p.look, fade, self.seed);
        first..self.fired
    }

    /// Retires the chain; it can be used again.
    pub fn clear(&mut self, fx: &mut Fx) {
        self.paths.role(self.role).retire();
        self.cursor = 0.0;
        self.fired = 0;
        if self.owns_paths {
            self.paths.clear(fx);
        }
    }
}
