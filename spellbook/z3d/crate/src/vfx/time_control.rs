//! What a chrono spell does to the clock (the reference's `TimeControl` and the time regions of
//! its frame uniforms). Three things, and two of them draw nothing:
//!
//! - **Regions of bent time** ([`TimeField`], reached as `fx.time_field`): up to four spheres
//!   every particle system and time-aware shader reads. Inside one the clock is
//!   `hold + (clock - hold) * rate`: rate 0 holds everything at the moment the region locked,
//!   -1 runs it backwards, 0.2 is slow motion. A spell opens one with [`TimeRegion::acquire`],
//!   places and syncs it every frame, and it's given back when the cast ends.
//! - **A recording of the caster** ([`TimeRecorder`]) and ghosts replaying it ([`GhostRig`]).
//!   The reference records its character's skeleton and replays copies of the character. Here a
//!   cast has no character to copy, so the recorder keeps the track a spell gives it (where the
//!   caster stood and which way it faced) and a ghost is a figure of human size drawn with the
//!   reference's ghost material (`vfx/ghost.wesl`).
//! - **A clock that turns round** ([`reverse_time`], [`reverse_rate`], [`TimeWarpClock`],
//!   [`RewindGate`]): hand its time to anything that is worked out from a clock and it runs
//!   backwards.
//!
//! A shape of a spell's own follows the regions when its uniforms have `time_region_count: f32`,
//! `time_region: [Vec4; 4]` and `time_region_warp: [Vec4; 4]` (filled each frame from
//! [`TimeField::uniforms`]) and its shader bends its clock with the reference's `warpedTime` loop
//! over `time_region_falloff` and `time_region_clock` (shaders/common.wesl). The regions are kept
//! in the world: a shader comparing them with a cast-space position adds `floor_height()` first.
//!
//! ```ignore
//! // A stasis field, whole:
//! fn on_spawn(&mut self, _s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
//!     self.region = TimeRegion::acquire(c, fx); // None when all four are taken
//! }
//! fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, _dt: f32) {
//!     if let Some(region) = &mut self.region {
//!         region.place(c.origin.with_y(s.dome_height));
//!         region.sync(fx, &TimeRegionParams { radius: s.zone_radius, core: s.hold_core, strength: s.hold_strength, rate: 0.0 });
//!     }
//! }
//! fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, _fx: &mut Fx) {
//!     self.region = None; // the cast gives the slot back itself
//! }
//! ```

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc, ShapeId};

use crate::fx_uniforms;
use crate::runtime::{CastCtx, Fx};
use crate::settings::hex;
use crate::uniforms::{Uniforms, shape_desc};

pub const MAX_TIME_REGIONS: usize = 4;

fn saturate(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

// ---------------------------------------------------------------------------------------------
// 1. The time field
// ---------------------------------------------------------------------------------------------

/// One region's numbers (the reference's `timeRegionParams`, with its defaults): read every
/// frame by [`TimeRegion::sync`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeRegionParams {
    /// Metres: the outer edge, past which the clock is untouched.
    pub radius: f32,
    /// 0..1 of the radius held at full strength.
    pub core: f32,
    /// 0..1 master weight; 0 is a region that does nothing.
    pub strength: f32,
    /// The clock's rate inside: 0 stasis, -1 rewind, 0.2 slow, 1 as outside.
    pub rate: f32,
}

impl Default for TimeRegionParams {
    fn default() -> Self {
        TimeRegionParams { radius: 6.0, core: 0.65, strength: 1.0, rate: 0.0 }
    }
}

/// How strongly a region holds a world point, 0..1 (`time_region_falloff` in the shaders).
fn falloff(world: Vec3, region: Vec4, warp: Vec4) -> f32 {
    let outer = region.w.max(1e-4);
    let inner = (saturate(warp.y) * outer).min(outer - 1e-3);
    let d = world.distance(region.truncate());
    let s = saturate((d - inner) / (outer - inner));
    saturate(warp.x) * (1.0 - s * s * (3.0 - 2.0 * s))
}

/// The regions standing now. Kept in the world (particles are): spells give cast-space places
/// and the real floor's height is added on the way in.
pub struct TimeField {
    /// xyz: the centre (world), w: the outer radius.
    pub regions: [Vec4; MAX_TIME_REGIONS],
    /// x: strength, y: inner/outer radius, z: the moment it locked, w: the rate inside.
    pub warps: [Vec4; MAX_TIME_REGIONS],
    /// The highest slot in use, plus one (a free slot below it is walked past: it bends nothing).
    pub count: usize,
    live: [bool; MAX_TIME_REGIONS],
    /// Counts each slot's owners, so a handle kept past its cast can't steer the next owner's region.
    turn: [u32; MAX_TIME_REGIONS],
}

impl Default for TimeField {
    fn default() -> Self {
        TimeField { regions: [Vec4::ZERO; MAX_TIME_REGIONS], warps: [Vec4::new(0.0, 0.0, 0.0, 1.0); MAX_TIME_REGIONS], count: 0, live: [false; MAX_TIME_REGIONS], turn: [0; MAX_TIME_REGIONS] }
    }
}

impl TimeField {
    /// What a shape's uniforms take: `time_region_count`, `time_region`, `time_region_warp`.
    pub fn uniforms(&self) -> (f32, [Vec4; 4], [Vec4; 4]) {
        (self.count as f32, self.regions, self.warps)
    }

    /// How many regions are standing.
    pub fn live_count(&self) -> usize {
        self.live.iter().filter(|l| **l).count()
    }

    /// Claims a slot, locked at `now` (seconds on the effects' clock, `fx.time`). `None` when all
    /// four are taken: a spell must read well without its region. Spells use
    /// [`TimeRegion::acquire`], which also gives the slot back when the cast ends.
    pub fn acquire(&mut self, now: f32) -> Option<TimeRegion> {
        let index = self.live.iter().position(|l| !*l)?;
        self.live[index] = true;
        self.turn[index] = self.turn[index].wrapping_add(1);
        self.regions[index] = Vec4::ZERO;
        self.warps[index] = Vec4::new(0.0, 0.0, now, 1.0);
        self.repack();
        Some(TimeRegion { index, turn: self.turn[index], centre: Vec3::ZERO, hold: now })
    }

    /// Gives a slot back and leaves it bending nothing. A handle that's already been given back
    /// does nothing.
    pub fn release(&mut self, region: &TimeRegion) {
        if !self.owns(region) {
            return;
        }
        self.retire(region.index);
        self.repack();
    }

    /// The clock a point lives on (`warpedTime` in the reference's shaders), for placing something
    /// on a held effect. `p` is in cast space, on a floor at `floor` (`fx.floor`).
    pub fn clock_at(&self, clock: f32, p: Vec3, floor: f32) -> f32 {
        let world = p + Vec3::Y * floor;
        let mut bent = clock;
        for i in 0..self.count.min(MAX_TIME_REGIONS) {
            let warp = self.warps[i];
            let w = falloff(world, self.regions[i], warp);
            bent += (warp.z + (bent - warp.z) * warp.w - bent) * w;
        }
        bent
    }

    /// How held a point is, 0..1: the strongest region wins. `p` is in cast space, on a floor at
    /// `floor` (`fx.floor`).
    pub fn weight_at(&self, p: Vec3, floor: f32) -> f32 {
        let world = p + Vec3::Y * floor;
        (0..self.count.min(MAX_TIME_REGIONS)).map(|i| falloff(world, self.regions[i], self.warps[i])).fold(0.0, f32::max)
    }

    /// Retires every region (a scene being cleared).
    pub fn reset(&mut self) {
        for i in 0..MAX_TIME_REGIONS {
            self.retire(i);
        }
        self.count = 0;
    }

    fn owns(&self, region: &TimeRegion) -> bool {
        region.index < MAX_TIME_REGIONS && self.live[region.index] && self.turn[region.index] == region.turn
    }

    /// Strength 0 and rate 1 both bend nothing: both are written.
    fn retire(&mut self, index: usize) {
        self.live[index] = false;
        self.regions[index] = Vec4::ZERO;
        self.warps[index] = Vec4::new(0.0, 0.0, 0.0, 1.0);
    }

    fn repack(&mut self) {
        self.count = (0..MAX_TIME_REGIONS).rev().find(|i| self.live[*i]).map_or(0, |i| i + 1);
    }
}

/// One region of the field, as the spell that opened it holds it (the reference's `TimeRegion`).
/// It keeps its slot and the moment it locked; every metre and rate arrives through `sync`, from
/// the spell's settings, each frame.
#[derive(Clone, Copy, Debug)]
pub struct TimeRegion {
    index: usize,
    turn: u32,
    /// Its centre, in cast space. The spell writes it each frame.
    pub centre: Vec3,
    hold: f32,
}

impl TimeRegion {
    /// Opens a region locked now, and has the cast give it back when it ends however it ends.
    /// `None` when all four are taken.
    pub fn acquire(c: &mut CastCtx, fx: &mut Fx) -> Option<TimeRegion> {
        let now = fx.time;
        Self::acquire_at(c, fx, now)
    }

    /// The same, locked at `now` (a rewind that reaches back to before it was cast).
    pub fn acquire_at(c: &mut CastCtx, fx: &mut Fx, now: f32) -> Option<TimeRegion> {
        let region = fx.time_field.acquire(now)?;
        c.borrow(move |fx| fx.time_field.release(&region));
        Some(region)
    }

    /// Which of the field's slots it has.
    pub fn index(&self) -> usize {
        self.index
    }

    /// True until it's given back.
    pub fn is_live(&self, fx: &Fx) -> bool {
        fx.time_field.owns(self)
    }

    /// The moment it locked, on the clock `lock` was given.
    pub fn hold(&self) -> f32 {
        self.hold
    }

    /// Stamps the moment the region snapped shut (`fx.time` for a stasis field; earlier for a
    /// rewind that reaches further back). Everything inside is held at it, mirrored about it or
    /// slowed around it.
    pub fn lock(&mut self, now: f32) -> &mut Self {
        self.hold = now;
        self
    }

    /// Puts its centre somewhere, in cast space.
    pub fn place(&mut self, position: Vec3) -> &mut Self {
        self.centre = position;
        self
    }

    /// Gives the field this frame's centre and numbers.
    pub fn sync(&self, fx: &mut Fx, p: &TimeRegionParams) {
        if !fx.time_field.owns(self) {
            return;
        }
        let floor = fx.floor;
        fx.time_field.regions[self.index] = Vec4::new(self.centre.x, self.centre.y + floor, self.centre.z, p.radius.max(0.0));
        fx.time_field.warps[self.index] = Vec4::new(saturate(p.strength), saturate(p.core), self.hold, p.rate);
    }

    /// How strongly this region holds a point in cast space, 0..1 (as of its last `sync`).
    pub fn weight_at(&self, fx: &Fx, p: Vec3) -> f32 {
        if !fx.time_field.owns(self) {
            return 0.0;
        }
        falloff(p + Vec3::Y * fx.floor, fx.time_field.regions[self.index], fx.time_field.warps[self.index])
    }

    /// Gives the slot back before the cast ends.
    pub fn release(self, fx: &mut Fx) {
        fx.time_field.release(&self);
    }
}

// ---------------------------------------------------------------------------------------------
// 2. The recorder
// ---------------------------------------------------------------------------------------------

/// The most samples a track keeps.
pub const MAX_TRACK_SAMPLES: usize = 240;

/// The recorder's numbers (the reference's `recorderParams`, with its defaults): read on every
/// `sample` and `trim`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecorderParams {
    /// Samples a second.
    pub rate: f32,
    /// Seconds of history kept.
    pub window: f32,
}

impl Default for RecorderParams {
    fn default() -> Self {
        RecorderParams { rate: 30.0, window: 2.5 }
    }
}

/// Where a moment falls on a track: two samples and the blend between them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Cursor {
    index: usize,
    next: usize,
    blend: f32,
    inside: bool,
}

/// A ring of where the caster stood and faced, by time (the reference's `TimeRecorder`, without
/// its bones: a cast here has no skeleton to record, so a spell gives each sample its place and
/// heading). Playback is by the delay asked for, so changing a delay while the game is paused
/// walks the ghosts through the recording.
pub struct TimeRecorder {
    capacity: usize,
    time: Vec<f32>,
    root: Vec<(Vec3, Quat)>,
    count: usize,
    cursor: usize,
    last: f32,
}

impl Default for TimeRecorder {
    fn default() -> Self {
        Self::new(120)
    }
}

impl TimeRecorder {
    /// A track of `capacity` samples (2 to [`MAX_TRACK_SAMPLES`]).
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.clamp(2, MAX_TRACK_SAMPLES);
        TimeRecorder { capacity, time: vec![0.0; capacity], root: vec![(Vec3::ZERO, Quat::IDENTITY); capacity], count: 0, cursor: 0, last: -1e9 }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Samples held now.
    pub fn sample_count(&self) -> usize {
        self.count
    }

    /// The newest sample's time (-infinity on an empty track).
    pub fn newest(&self) -> f32 {
        if self.count > 0 { self.time[self.slot(self.count - 1)] } else { f32::NEG_INFINITY }
    }

    /// The oldest sample's time (infinity on an empty track).
    pub fn oldest(&self) -> f32 {
        if self.count > 0 { self.time[self.slot(0)] } else { f32::INFINITY }
    }

    /// Seconds between the oldest and newest sample.
    pub fn span(&self) -> f32 {
        if self.count > 1 { self.newest() - self.oldest() } else { 0.0 }
    }

    /// Empties the track.
    pub fn clear(&mut self) {
        self.count = 0;
        self.cursor = 0;
        self.last = -1e9;
    }

    /// Writes a sample if one is due: not when `now` hasn't moved on far enough for `p.rate`
    /// (so a paused frame writes nothing), and not when `now` is earlier than the newest sample
    /// (a reversed clock pointed at its own recorder). True if it wrote one.
    pub fn sample(&mut self, now: f32, p: &RecorderParams, position: Vec3, rotation: Quat) -> bool {
        if self.count > 0 {
            if now < self.last {
                return false;
            }
            let rate = p.rate.clamp(1.0, 240.0);
            if now - self.last < 1.0 / rate {
                return false;
            }
        }
        let slot = self.cursor;
        self.cursor = (self.cursor + 1) % self.capacity;
        if self.count < self.capacity {
            self.count += 1;
        }
        self.time[slot] = now;
        self.last = now;
        self.root[slot] = (position, rotation);
        true
    }

    /// Drops samples older than `now - p.window`.
    pub fn trim(&mut self, now: f32, p: &RecorderParams) {
        let window = p.window.max(0.0);
        while self.count > 1 && now - self.time[self.slot(0)] > window {
            self.count -= 1;
        }
    }

    /// Where the caster was at `t`: its place, its rotation, and whether `t` is inside the track
    /// (off either end the nearest sample is given: a ghost with no history should hide).
    /// `None` on an empty track.
    pub fn transform_at(&self, t: f32) -> Option<(Vec3, Quat, bool)> {
        if self.count == 0 {
            return None;
        }
        let at = self.locate(t);
        let (pa, qa) = self.root[at.index];
        let (pb, qb) = self.root[at.next];
        Some((pa + (pb - pa) * at.blend, qa.slerp(qb, at.blend), at.inside))
    }

    /// Whether `t` is inside the track (what the reference's `poseAt` answers).
    pub fn inside(&self, t: f32) -> bool {
        self.locate(t).inside
    }

    /// The ring slot of the `i`-th sample from the oldest.
    fn slot(&self, i: usize) -> usize {
        (self.cursor + self.capacity * 2 - self.count + i) % self.capacity
    }

    /// Brackets `t` (a binary search: every ghost asks for a different, old moment).
    fn locate(&self, t: f32) -> Cursor {
        let n = self.count;
        if n == 0 {
            return Cursor::default();
        }
        if n == 1 {
            let only = self.slot(0);
            return Cursor { index: only, next: only, blend: 0.0, inside: false };
        }
        let (mut lo, mut hi) = (0, n - 1);
        while lo < hi {
            let mid = (lo + hi + 1) >> 1;
            if self.time[self.slot(mid)] <= t {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        let a = self.slot(lo);
        let b = self.slot((lo + 1).min(n - 1));
        let (ta, tb) = (self.time[a], self.time[b]);
        Cursor { index: a, next: b, blend: if tb > ta { saturate((t - ta) / (tb - ta)) } else { 0.0 }, inside: t >= self.time[self.slot(0)] && t <= self.time[self.slot(n - 1)] }
    }
}

// ---------------------------------------------------------------------------------------------
// 3. Ghosts
// ---------------------------------------------------------------------------------------------

/// How a ghost looks (the reference's `ghostLook`, with its defaults: close to the caster, dimmer).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GhostLook {
    /// Where the skin was bright.
    pub tint: Vec3,
    /// Where the skin was dark.
    pub deep: Vec3,
    /// The fresnel edge.
    pub rim_color: Vec3,
    /// 0..1 how far the skin is washed towards tint and deep.
    pub bleach: f32,
    /// 0..1 master opacity (each ghost's dimming goes here).
    pub fade: f32,
    /// 0..1 how much thinner the ghost is head-on than edge-on.
    pub facing: f32,
    /// The edge's glow, and its tightness.
    pub rim: f32,
    pub rim_power: f32,
    /// The bands' glow, bands a metre of height, and metres a second they travel down the body.
    pub glow: f32,
    pub band_scale: f32,
    pub band_speed: f32,
    /// 0..1 dissolve (1 removes the ghost), its noise's features a metre, the burning edge's
    /// width (0..1) and glow.
    pub erode: f32,
    pub erode_scale: f32,
    pub edge: f32,
    pub edge_glow: f32,
    /// So two ghosts don't dissolve alike.
    pub seed: f32,
}

impl Default for GhostLook {
    fn default() -> Self {
        GhostLook {
            tint: hex("#d5be8c").unwrap_or(Vec3::ONE),
            deep: hex("#3b3526").unwrap_or(Vec3::ZERO),
            rim_color: hex("#f2e6c4").unwrap_or(Vec3::ONE),
            bleach: 0.7,
            fade: 1.0,
            facing: 0.35,
            rim: 1.4,
            rim_power: 2.6,
            glow: 0.35,
            band_scale: 5.5,
            band_speed: 0.9,
            erode: 0.0,
            erode_scale: 3.4,
            edge: 0.14,
            edge_glow: 2.2,
            seed: 0.0,
        }
    }
}

fx_uniforms! {
    /// The ghost material's numbers (vfx/ghost.wesl).
    pub struct GhostU {
        ghost_tint: Vec3,
        ghost_deep: Vec3,
        ghost_rim_color: Vec3,
        /// The caster's own colour, before it's washed.
        ghost_base: Vec3,
        ghost_roughness: f32,
        ghost_bleach: f32,
        ghost_fade: f32,
        ghost_facing: f32,
        ghost_rim: f32,
        ghost_rim_power: f32,
        ghost_glow: f32,
        ghost_band_scale: f32,
        ghost_band_speed: f32,
        ghost_erode: f32,
        ghost_erode_scale: f32,
        ghost_edge: f32,
        ghost_edge_glow: f32,
        ghost_seed: f32,
    }
}

/// A look as the ghost material's numbers (the reference's `applyGhostLook`). `base` and
/// `roughness` are the caster's own (white and 0.85 for the stand-in figure).
pub fn apply_ghost_look(look: &GhostLook, base: Vec3, roughness: f32) -> GhostU {
    GhostU {
        ghost_tint: look.tint,
        ghost_deep: look.deep,
        ghost_rim_color: look.rim_color,
        ghost_base: base,
        ghost_roughness: roughness,
        ghost_bleach: saturate(look.bleach),
        ghost_fade: saturate(look.fade),
        ghost_facing: saturate(look.facing),
        ghost_rim: look.rim.max(0.0),
        ghost_rim_power: look.rim_power.max(0.05),
        ghost_glow: look.glow.max(0.0),
        ghost_band_scale: look.band_scale,
        ghost_band_speed: look.band_speed,
        ghost_erode: saturate(look.erode),
        ghost_erode_scale: look.erode_scale.max(1e-3),
        ghost_edge: look.edge.max(1e-3),
        ghost_edge_glow: look.edge_glow.max(0.0),
        ghost_seed: look.seed,
    }
}

/// The stand-in figure's height in metres (the reference's character).
pub const STAND_IN_HEIGHT: f32 = 1.78;

/// The figure a ghost is drawn on when there's no caster to copy: a rounded body of human size
/// standing on its feet at the origin, facing +z. Head, shoulders, waist and legs are one turned
/// profile, flattened front to back.
pub fn stand_in_mesh() -> Mesh {
    // Height (a share of the figure's) and radius (metres) along the body.
    const PROFILE: [(f32, f32); 14] = [(0.0, 0.0), (0.0, 0.085), (0.05, 0.1), (0.28, 0.12), (0.5, 0.175), (0.62, 0.15), (0.74, 0.19), (0.815, 0.205), (0.855, 0.1), (0.875, 0.065), (0.905, 0.095), (0.945, 0.105), (0.985, 0.07), (1.0, 0.0)];
    const STEPS: usize = 4;
    const SIDES: usize = 20;
    const FLATTEN: f32 = 0.62;

    // The profile, eased between its points.
    let mut rings: Vec<(f32, f32)> = Vec::new();
    for pair in PROFILE.windows(2) {
        for k in 0..STEPS {
            let t = k as f32 / STEPS as f32;
            let e = t * t * (3.0 - 2.0 * t);
            rings.push((pair[0].0 + (pair[1].0 - pair[0].0) * t, pair[0].1 + (pair[1].1 - pair[0].1) * e));
        }
    }
    rings.push(PROFILE[PROFILE.len() - 1]);

    let n = rings.len();
    let mut positions = Vec::with_capacity(n * (SIDES + 1));
    let mut normals = Vec::with_capacity(n * (SIDES + 1));
    let mut uvs = Vec::with_capacity(n * (SIDES + 1));
    for (i, (h, r)) in rings.iter().enumerate() {
        let (h0, r0) = rings[i.saturating_sub(1)];
        let (h1, r1) = rings[(i + 1).min(n - 1)];
        let (dy, dr) = ((h1 - h0) * STAND_IN_HEIGHT, r1 - r0);
        for s in 0..=SIDES {
            let theta = s as f32 / SIDES as f32 * std::f32::consts::TAU;
            let (sin, cos) = theta.sin_cos();
            positions.push([r * cos, h * STAND_IN_HEIGHT, r * sin * FLATTEN]);
            // A turned, flattened surface's normal: (f cos dy, -f dr, sin dy).
            let normal = Vec3::new(FLATTEN * cos * dy, -FLATTEN * dr, sin * dy).normalize_or(Vec3::Y);
            normals.push(normal.to_array());
            uvs.push([s as f32 / SIDES as f32, *h]);
        }
    }
    let mut indices = Vec::with_capacity((n - 1) * SIDES * 6);
    for i in 0..n - 1 {
        for s in 0..SIDES {
            let a = (i * (SIDES + 1) + s) as u32;
            let b = a + (SIDES + 1) as u32;
            indices.extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The ghost material on the stand-in figure (the reference's `createGhostMaterial`): lit like a
/// body, washed towards a tint by its own brightness, with a fresnel edge, bands travelling down
/// it and a dissolve, all measured in the world so two ghosts a metre apart differ.
pub fn ghost_shape() -> ShapeDesc {
    let mut desc = shape_desc::<GhostU>("Ghost", stand_in_mesh(), "vfx/ghost.wesl", include_str!("ghost.wesl"), FxBlend::Blend, false);
    desc.double_sided = false;
    desc.depth_bias = 4.0;
    desc
}

/// One echo of the caster (the reference's `GhostRig`). The reference clones its character's
/// skinned meshes onto a skeleton of their own; here the echo is the stand-in figure
/// ([`stand_in_mesh`]), placed by the spell or from a [`TimeRecorder`]'s track.
pub struct GhostRig {
    shape: ShapeId,
    /// False when the shape was made with a material of the spell's own (`with_shape`): `sync`
    /// then leaves its numbers alone.
    ghost_material: bool,
    position: Vec3,
    rotation: Quat,
    scale: f32,
}

impl GhostRig {
    /// A ghost drawn with the ghost material. Hidden until shown.
    pub fn new(fx: &mut Fx) -> Self {
        let shape = fx.shapes.add(ghost_shape());
        GhostRig { shape, ghost_material: true, position: Vec3::ZERO, rotation: Quat::IDENTITY, scale: 1.0 }
    }

    /// The figure drawn with a material of the spell's own: `desc`'s mesh should be
    /// [`stand_in_mesh`] and its shader one without a `@vertex` (the rig places it by its
    /// transform).
    pub fn with_shape(fx: &mut Fx, desc: ShapeDesc) -> Self {
        let shape = fx.shapes.add(desc);
        GhostRig { shape, ghost_material: false, position: Vec3::ZERO, rotation: Quat::IDENTITY, scale: 1.0 }
    }

    /// Its shape (to set a material of the spell's own each frame).
    pub fn shape(&self) -> ShapeId {
        self.shape
    }

    pub fn visible(&self, fx: &Fx) -> bool {
        fx.shapes.get(self.shape).visible
    }

    pub fn set_visible(&self, fx: &mut Fx, visible: bool) {
        fx.shapes.get_mut(self.shape).visible = visible;
    }

    /// Stands the ghost somewhere in cast space, turned `heading` radians about +y (0 faces +z).
    pub fn place(&mut self, fx: &mut Fx, position: Vec3, heading: f32) {
        self.place_turned(fx, position, Quat::from_rotation_y(heading));
    }

    /// The same, with a rotation straight off the recorder.
    pub fn place_turned(&mut self, fx: &mut Fx, position: Vec3, rotation: Quat) {
        self.position = position;
        self.rotation = rotation;
        self.write(fx);
    }

    /// Its size against the figure's own (a shrinking echo reads as a receding one).
    pub fn set_scale(&mut self, fx: &mut Fx, scale: f32) {
        self.scale = scale;
        self.write(fx);
    }

    /// Stands the ghost where the recorder's track was at `t`. False when `t` is off the track
    /// (it then stands at the nearest sample: hide it).
    pub fn follow(&mut self, fx: &mut Fx, recorder: &TimeRecorder, t: f32) -> bool {
        let Some((position, rotation, inside)) = recorder.transform_at(t) else { return false };
        self.place_turned(fx, position, rotation);
        inside
    }

    /// Gives the ghost material this frame's look.
    pub fn sync(&self, fx: &mut Fx, look: &GhostLook) {
        if self.ghost_material {
            apply_ghost_look(look, Vec3::ONE, 0.85).set(fx.shapes.get_mut(self.shape));
        }
    }

    fn write(&self, fx: &mut Fx) {
        fx.shapes.get_mut(self.shape).transform = Transform { translation: self.position, rotation: self.rotation, scale: Vec3::splat(self.scale) };
    }
}

// ---------------------------------------------------------------------------------------------
// 4. Reverse
// ---------------------------------------------------------------------------------------------

/// The reverse beat's numbers (the reference's `reverseParams`, with its defaults).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReverseParams {
    /// Times forward speed before the turn.
    pub rate: f32,
    /// Seconds of the spell's age at which time stops going forward.
    pub turn_at: f32,
    /// Seconds held at the turn.
    pub hold: f32,
    /// Times the speed it then runs backwards at.
    pub back: f32,
    /// The earliest moment the clock may reach, in seconds.
    pub floor: f32,
}

impl Default for ReverseParams {
    fn default() -> Self {
        ReverseParams { rate: 1.0, turn_at: 0.55, hold: 0.12, back: 1.8, floor: 0.0 }
    }
}

/// The bent clock for a spell `age` seconds old: forward at `rate`, held, then backwards at
/// `back` down to `floor`. Hand it to anything worked out from a clock and it runs the beat.
pub fn reverse_time(age: f32, p: &ReverseParams) -> f32 {
    let turn = p.turn_at.max(0.0);
    let hold = p.hold.max(0.0);
    if age <= turn {
        return p.floor.max(age * p.rate);
    }
    let peak = turn * p.rate;
    if age <= turn + hold {
        return p.floor.max(peak);
    }
    p.floor.max(peak - (age - turn - hold) * p.back)
}

/// That clock's speed: `rate` on the way out, 0 at the top and at the floor, `-back` on the way
/// home. Emit while it's positive; stop while it isn't.
pub fn reverse_rate(age: f32, p: &ReverseParams) -> f32 {
    let turn = p.turn_at.max(0.0);
    let hold = p.hold.max(0.0);
    if age <= turn {
        return if age * p.rate <= p.floor { 0.0 } else { p.rate };
    }
    if age <= turn + hold {
        return 0.0;
    }
    if turn * p.rate - (age - turn - hold) * p.back <= p.floor { 0.0 } else { -p.back }
}

/// A clock moved on by a rate each frame (the reference's `TimeWarpClock`), for a rate that
/// doesn't come from settings. Prefer [`reverse_time`] where it does: a clock that's been added
/// up can't be worked out again from changed settings.
#[derive(Clone, Copy, Debug)]
pub struct TimeWarpClock {
    /// The bent clock: hand this to what should follow it.
    pub now: f32,
    /// The signed step the last `advance` took.
    pub step: f32,
    /// The rate last asked for.
    pub rate: f32,
    sign: i8,
    /// True on the frame the direction changed.
    pub turned: bool,
}

impl Default for TimeWarpClock {
    fn default() -> Self {
        Self::new(0.0)
    }
}

impl TimeWarpClock {
    pub fn new(start: f32) -> Self {
        TimeWarpClock { now: start, step: 0.0, rate: 1.0, sign: 1, turned: false }
    }

    pub fn reset(&mut self, start: f32) {
        *self = Self::new(start);
    }

    /// Moves on by `dt` seconds at `rate` (negative runs it backwards), kept between `floor` and
    /// `ceiling`. Gives the signed step it took.
    pub fn advance(&mut self, dt: f32, rate: f32, floor: f32, ceiling: f32) -> f32 {
        self.rate = rate;
        let next = (self.now + dt * rate).max(floor).min(ceiling);
        self.step = next - self.now;
        self.now = next;
        let sign = if self.step > 1e-9 {
            1
        } else if self.step < -1e-9 {
            -1
        } else {
            0
        };
        self.turned = sign != 0 && sign != self.sign;
        if sign != 0 {
            self.sign = sign;
        }
        self.step
    }

    /// 1, -1, or the last direction while it stands still.
    pub fn direction(&self) -> f32 {
        self.sign as f32
    }

    pub fn reversing(&self) -> bool {
        self.step < 0.0
    }

    pub fn stalled(&self) -> bool {
        self.step == 0.0
    }

    /// The seconds for what can't be undone (rate emitters, arcs, decals): never negative.
    pub fn emit_dt(&self) -> f32 {
        self.step.max(0.0)
    }

    /// How much clock passed, either way.
    pub fn span_dt(&self) -> f32 {
        self.step.abs()
    }
}

/// A one-shot that arms again when time runs back past it (the reference's `RewindGate`): for a
/// beat a spell fires at a moment, on a clock that can turn round.
#[derive(Clone, Copy, Debug)]
pub struct RewindGate {
    side: i8,
    /// How many times it has fired, either way.
    pub crossings: u32,
}

impl Default for RewindGate {
    fn default() -> Self {
        RewindGate { side: -1, crossings: 0 }
    }
}

impl RewindGate {
    pub fn new() -> Self {
        Self::default()
    }

    /// Arms it on the "before" side, so the first crossing forward fires even from on the mark.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// True once the clock is past the mark.
    pub fn past(&self) -> bool {
        self.side > 0
    }

    /// 1: `time` crossed `mark` forwards, -1: backwards, 0: neither. `mark` is read each call,
    /// so it can come from settings.
    pub fn poll(&mut self, time: f32, mark: f32) -> i32 {
        let side: i8 = if time >= mark { 1 } else { -1 };
        if side == self.side {
            return 0;
        }
        self.side = side;
        self.crossings += 1;
        side as i32
    }
}

pub fn plugin(_app: &mut App) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn a_region_holds_its_core_and_lets_go_past_its_edge() {
        let mut field = TimeField::default();
        assert_eq!(field.clock_at(9.0, Vec3::ZERO, 0.0), 9.0);
        let region = field.acquire(4.0).unwrap();
        assert_eq!((field.count, field.live_count()), (1, 1));
        // What `sync` writes: centre (0, 1, 0) on a floor at 2, radius 4, half of it held, stasis.
        field.regions[region.index()] = Vec4::new(0.0, 3.0, 0.0, 4.0);
        field.warps[region.index()] = Vec4::new(1.0, 0.5, 4.0, 0.0);
        assert!(close(field.clock_at(9.0, Vec3::new(0.0, 1.0, 0.0), 2.0), 4.0));
        assert!(close(field.clock_at(9.0, Vec3::new(1.9, 1.0, 0.0), 2.0), 4.0));
        assert!(close(field.clock_at(9.0, Vec3::new(4.5, 1.0, 0.0), 2.0), 9.0));
        // Half way through the shell the clock runs at half speed.
        assert!(close(field.clock_at(9.0, Vec3::new(3.0, 1.0, 0.0), 2.0), 6.5));
        assert!(close(field.weight_at(Vec3::new(3.0, 1.0, 0.0), 2.0), 0.5));
        // A rewind mirrors the clock about the moment it locked.
        field.warps[region.index()].w = -1.0;
        assert!(close(field.clock_at(9.0, Vec3::new(0.0, 1.0, 0.0), 2.0), -1.0));
        field.release(&region);
        assert_eq!((field.count, field.live_count()), (0, 0));
        assert_eq!(field.clock_at(9.0, Vec3::new(0.0, 1.0, 0.0), 2.0), 9.0);
    }

    #[test]
    fn the_field_has_four_slots_and_counts_to_the_highest_in_use() {
        let mut field = TimeField::default();
        let all: Vec<TimeRegion> = (0..4).map(|_| field.acquire(0.0).unwrap()).collect();
        assert!(field.acquire(0.0).is_none());
        field.release(&all[1]);
        assert_eq!((field.count, field.live_count()), (4, 3));
        // The freed slot is taken again, and its old handle can't give it back.
        let again = field.acquire(1.0).unwrap();
        assert_eq!(again.index(), 1);
        field.release(&all[1]);
        assert_eq!(field.live_count(), 4);
        field.release(&all[3]);
        field.release(&all[2]);
        assert_eq!(field.count, 2);
        field.reset();
        assert_eq!((field.count, field.live_count()), (0, 0));
        assert_eq!(field.warps[0], Vec4::new(0.0, 0.0, 0.0, 1.0));
    }

    #[test]
    fn a_track_plays_back_between_its_samples_and_drops_what_is_old() {
        let mut r = TimeRecorder::new(4);
        let p = RecorderParams { rate: 12.0, window: 0.25 };
        assert!(r.transform_at(0.0).is_none());
        assert!(r.sample(0.0, &p, Vec3::ZERO, Quat::IDENTITY));
        // Too soon for the rate, and a clock running backwards: neither is written.
        assert!(!r.sample(0.05, &p, Vec3::X, Quat::IDENTITY));
        assert!(r.sample(0.1, &p, Vec3::X, Quat::from_rotation_y(1.0)));
        assert!(!r.sample(0.0, &p, Vec3::X, Quat::IDENTITY));
        let (pos, rot, inside) = r.transform_at(0.05).unwrap();
        assert!(inside && close(pos.x, 0.5) && rot.angle_between(Quat::from_rotation_y(0.5)) < 1e-3);
        // Off the end: the nearest sample, and not inside.
        let (pos, _, inside) = r.transform_at(0.5).unwrap();
        assert!(!inside && close(pos.x, 1.0));
        // The ring wraps and keeps the newest four.
        for i in 2..7 {
            assert!(r.sample(i as f32 * 0.1, &p, Vec3::X * i as f32, Quat::IDENTITY));
        }
        assert_eq!(r.sample_count(), 4);
        assert!(close(r.oldest(), 0.3) && close(r.newest(), 0.6) && close(r.span(), 0.3));
        assert!(close(r.transform_at(0.45).unwrap().0.x, 4.5));
        r.trim(0.6, &p);
        assert!(close(r.oldest(), 0.4));
        assert!(!r.inside(0.35) && r.inside(0.5));
        r.clear();
        assert_eq!(r.sample_count(), 0);
    }

    #[test]
    fn the_reverse_clock_goes_out_holds_and_comes_home() {
        let p = ReverseParams::default();
        assert!(close(reverse_time(0.3, &p), 0.3) && close(reverse_rate(0.3, &p), 1.0));
        assert!(close(reverse_time(0.6, &p), 0.55) && reverse_rate(0.6, &p) == 0.0);
        assert!(close(reverse_time(0.77, &p), 0.55 - 0.1 * 1.8) && close(reverse_rate(0.77, &p), -1.8));
        assert!(reverse_time(5.0, &p) == 0.0 && reverse_rate(5.0, &p) == 0.0);
    }

    #[test]
    fn a_warp_clock_turns_and_a_gate_fires_each_way() {
        let mut clock = TimeWarpClock::new(0.0);
        let mut gate = RewindGate::new();
        clock.advance(0.5, 1.0, f32::NEG_INFINITY, f32::INFINITY);
        assert!(!clock.turned && clock.emit_dt() == 0.5);
        assert_eq!(gate.poll(clock.now, 0.4), 1);
        assert_eq!(gate.poll(clock.now, 0.4), 0);
        clock.advance(0.25, -1.0, 0.0, f32::INFINITY);
        assert!(clock.turned && clock.reversing() && clock.emit_dt() == 0.0 && clock.span_dt() == 0.25);
        assert_eq!(gate.poll(clock.now, 0.4), -1);
        clock.advance(1.0, -1.0, 0.0, f32::INFINITY);
        assert!(clock.now == 0.0 && !clock.turned && clock.direction() == -1.0);
        clock.advance(1.0, -1.0, 0.0, f32::INFINITY);
        assert!(clock.stalled() && clock.direction() == -1.0);
        assert_eq!(gate.crossings, 2);
    }

    #[test]
    fn the_stand_in_is_a_closed_figure_of_human_size() {
        let mesh = stand_in_mesh();
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("no positions") };
        let top = positions.iter().map(|p| p[1]).fold(0.0, f32::max);
        let wide = positions.iter().map(|p| p[0].abs()).fold(0.0, f32::max);
        assert!(close(top, STAND_IN_HEIGHT) && wide < 0.25);
        assert!(positions.iter().all(|p| p[1] >= 0.0));
    }
}
