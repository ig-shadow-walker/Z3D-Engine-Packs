//! Things that come out of the ground (the reference's `vfx/GrowthField`): instances of a unit
//! shape erupting along the cast's line or across a zone: spikes, spears, ribs, thorns, slabs.
//!
//! A record of the field is dice and one timestamp. Every metre, radian and second is worked out
//! from the [`GrowthParams`] handed to [`GrowthField::update`], so a spell fills them from its
//! settings every frame and a standing field follows its settings.
//!
//! The field owns placement and timing; the look is the spell's: it gives the geometry (a
//! factory called with the variant's number and the spell's shape numbers, giving a unit shape:
//! footprint within 0.5 of the axis on `y = 0`, tip at `y = 1`) and the material (a shape whose
//! shader takes the inputs listed in `growth_field.wesl`).
//!
//! ```ignore
//! // In the spell's `new`:
//! let field = GrowthField::new(fx, GrowthOptions { variants: 3, capacity: 240, ..GrowthOptions::new(Box::new(spear_geometry), umbral_shape(), &shape_numbers(s)) });
//! // on_spawn:
//! field.plant(fx, count, cluster_share);
//! // every frame:
//! MyU { .. }.set(fx.shapes.get_mut(field.shape()));
//! field.sync_geometry(&shape_numbers(s));
//! field.trigger_up_to(c.age, c.u, s.rise_stagger, s.front_bias, false);
//! field.update(fx, c.age, &GrowthParams { origin: c.origin, direction: c.direction, side: c.side, length: c.length, height: s.height, .. }, retract);
//! for breach in field.take_breaches() { /* chips, a puff, a mark */ }
//! // on_destroy:
//! field.clear(fx);
//! ```
//!
//! The reference draws each variant as its own instanced mesh; here the standing instances are
//! one mesh, rebuilt as they move. Each vertex carries its instance's place, turn and size for
//! the material's shader (as an instance does in three.js), and the mesh's own positions are the
//! same vertices already placed in cast space, which is what the engine's shadow and depth
//! passes draw.

use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{ShapeDesc, ShapeId};

use crate::geometry::Solid;
use crate::math::{ease, lerp, saturate, smoothstep};
use crate::runtime::Fx;
use crate::vfx::hook_fields::DisruptBlock;

/// Where the field is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GrowthLayout {
    /// A band down the cast's line, widening with `width_curve`.
    #[default]
    Line = 0,
    /// A ring about a centre, `inner_radius` to `radius`.
    Zone = 1,
}

/// How an instance arrives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GrowthEmerge {
    /// Punches up out of the floor: buried, then slid into place.
    #[default]
    Push = 0,
    /// Grows where it stands, from nothing.
    Scale = 1,
}

/// Every measurement `update` reads. `Default` is what the reference falls back to for a number
/// a spell leaves out; [`growth_params`] is the reference's own starting set.
#[derive(Clone, Copy, Debug)]
pub struct GrowthParams {
    pub layout: GrowthLayout,
    pub emerge: GrowthEmerge,
    /// On the floor, in cast space.
    pub origin: Vec3,
    /// Flat, length 1.
    pub direction: Vec3,
    /// To the side, length 1.
    pub side: Vec3,
    /// Metres down the line.
    pub length: f32,
    /// A zone's middle (`None`: the far end of the line).
    pub centre: Option<Vec3>,
    /// A zone's outer and inner radius in metres (an inner of 0 fills the disc).
    pub radius: f32,
    pub inner_radius: f32,

    // The line's footprint. Half-widths in metres at the caster and at the far end.
    pub width_near: f32,
    pub width: f32,
    /// Under 1 flares early, over 1 stays narrow then opens out.
    pub width_curve: f32,
    /// Under 1 crowds instances toward the far end.
    pub front_bias: f32,
    /// Over 1 pulls them toward the centre line.
    pub clumping: f32,
    /// More sideways jitter, as a share of the half-width there.
    pub scatter: f32,

    // The zone's footprint.
    /// Under 1 pushes the band toward the rim.
    pub radial_curve: f32,
    /// Metres of wander along the radius.
    pub radial_jitter: f32,
    /// Radians of wander in bearing.
    pub angle_jitter: f32,

    /// The group held back by `plant`: metres (under 0: 1.25 of the far half-width).
    pub cluster_radius: f32,

    // The silhouette. Heights in metres at the near end (or the centre) and the far end (rim).
    pub height_near: f32,
    pub height: f32,
    pub height_curve: f32,
    /// Plus or minus this share.
    pub height_jitter: f32,
    /// 0..1: how much shorter the flanks are than the spine, and how sharply that falls off.
    pub crown: f32,
    pub crown_power: f32,
    /// A swell at the far end, and the share of the cast it covers.
    pub peak: f32,
    pub peak_width: f32,
    /// 0..1: the chance an instance is wreckage, its height's and its radius's factor then.
    pub rubble: f32,
    pub rubble_scale: f32,
    pub rubble_spread: f32,
    pub min_height: f32,

    /// The base radius in metres at the near end, and at the far end (under 0: the same).
    pub radius_near: f32,
    pub radius2: f32,
    pub radius_curve: f32,
    pub radius_jitter: f32,
    pub min_radius: f32,

    // Orientation.
    /// Radians away from the caster (outward from a zone's centre).
    pub lean: f32,
    pub lean_jitter: f32,
    /// 0 leans everything equally, 1 only the far end.
    pub lean_ramp: f32,
    /// The weight of "away from the caster" in the lean (`None`: 0.75 on a line, 0 in a zone).
    pub lean_forward: Option<f32>,
    /// The weight of "out across the band".
    pub lean_outward: f32,
    /// 0..1 of a full turn of random yaw.
    pub twist: f32,
    /// Radians of extra random tip, any bearing.
    pub tilt: f32,

    /// Where the base sits: metres above the floor, plus or minus a share.
    pub base_height: f32,
    pub base_jitter: f32,

    // The eruption.
    /// Seconds from buried to full height.
    pub rise_time: f32,
    /// How far past full height the punch carries, the seconds it rings for and its rate.
    pub rise_overshoot: f32,
    pub settle: f32,
    pub spring_rate: f32,
    /// The share of its height an instance starts buried by.
    pub emerge_sink: f32,
    /// The footprint's scale as it breaks through.
    pub birth_scale: f32,
    /// Seconds the birth flash decays over.
    pub birth_fade: f32,
    /// How far out an instance is when its breach is reported.
    pub breach_at: f32,

    /// Metres a withdrawing instance drops beyond its own height.
    pub sink_depth: f32,

    /// Multiplies every jitter (the spellbook's `randomness`).
    pub randomness: f32,
}

impl Default for GrowthParams {
    fn default() -> Self {
        GrowthParams {
            layout: GrowthLayout::Line,
            emerge: GrowthEmerge::Push,
            origin: Vec3::ZERO,
            direction: Vec3::Z,
            side: Vec3::X,
            length: 0.0,
            centre: None,
            radius: 4.0,
            inner_radius: 0.0,
            width_near: 0.5,
            width: 2.5,
            width_curve: 1.0,
            front_bias: 1.0,
            clumping: 1.0,
            scatter: 0.0,
            radial_curve: 1.0,
            radial_jitter: 0.0,
            angle_jitter: 0.0,
            cluster_radius: -1.0,
            height_near: 0.5,
            height: 3.0,
            height_curve: 1.0,
            height_jitter: 0.0,
            crown: 0.0,
            crown_power: 1.4,
            peak: 1.0,
            peak_width: 0.25,
            rubble: 0.0,
            rubble_scale: 0.3,
            rubble_spread: 1.25,
            min_height: 0.02,
            radius_near: 0.3,
            radius2: -1.0,
            radius_curve: 0.6,
            radius_jitter: 0.0,
            min_radius: 0.01,
            lean: 0.0,
            lean_jitter: 0.0,
            lean_ramp: 0.65,
            lean_forward: None,
            lean_outward: 0.85,
            twist: 1.0,
            tilt: 0.0,
            base_height: 0.0,
            base_jitter: 0.0,
            rise_time: 0.18,
            rise_overshoot: 0.25,
            settle: 0.5,
            spring_rate: 14.0,
            emerge_sink: 0.85,
            birth_scale: 0.86,
            birth_fade: 0.18,
            breach_at: 0.25,
            sink_depth: 0.4,
            randomness: 1.0,
        }
    }
}

static GROWTH_DISRUPT: AtomicBool = AtomicBool::new(false);

/// Whether growth-field materials follow the scene hooks' disruption field (Spellbreak). Off by
/// default, as the reference draws it: its growth materials carry the disruption code but are
/// never handed the field's numbers, so whatever stands inside a Spellbreak stays whole there.
pub fn set_growth_disrupt(on: bool) {
    GROWTH_DISRUPT.store(on, Ordering::Relaxed);
}

pub fn growth_disrupt() -> bool {
    GROWTH_DISRUPT.load(Ordering::Relaxed)
}

/// A growth material's `disrupt_region`, `disrupt_power` and `disrupt_shard` for this frame: the
/// hooks' while [`growth_disrupt`] is on, the field switched off otherwise.
pub fn growth_disrupt_uniforms(fx: &Fx) -> (Vec4, Vec4, Vec4) {
    if growth_disrupt() {
        return fx.hooks.disrupt_uniforms();
    }
    let off = DisruptBlock::default();
    (off.region, off.power, off.shard)
}

/// The reference's `growthParams()`: its starting set.
pub fn growth_params() -> GrowthParams {
    GrowthParams { length: 10.0, scatter: 0.5, height_jitter: 0.4, radius_jitter: 0.4, lean_forward: Some(0.75), ..Default::default() }
}

/// A unit shape for a field: triangles over shared or separate corners.
#[derive(Clone, Debug, Default)]
pub struct GrowthGeometry {
    pub positions: Vec<Vec3>,
    /// For shapes shaded smooth (the shader's `n`).
    pub normals: Option<Vec<Vec3>>,
    /// The shape's own numbers a corner (the shader's `e`).
    pub extra: Option<Vec<[f32; 4]>>,
    pub indices: Vec<u32>,
}

impl GrowthGeometry {
    /// Triangles one after another (three corners each), as the reference's flat-shaded shapes.
    pub fn from_triangles(positions: Vec<Vec3>) -> Self {
        let indices = (0..positions.len() as u32).collect();
        GrowthGeometry { positions, normals: None, extra: None, indices }
    }

    /// Gives every corner the average normal of the triangles that meet at it (three.js's
    /// `computeVertexNormals`).
    pub fn with_smooth_normals(mut self) -> Self {
        let mut normals = vec![Vec3::ZERO; self.positions.len()];
        for t in self.indices.chunks_exact(3) {
            let (a, b, c) = (self.positions[t[0] as usize], self.positions[t[1] as usize], self.positions[t[2] as usize]);
            let n = (c - b).cross(a - b);
            for &i in t {
                normals[i as usize] += n;
            }
        }
        self.normals = Some(normals.into_iter().map(|n| n.normalize_or(Vec3::Y)).collect());
        self
    }
}

impl From<Solid> for GrowthGeometry {
    fn from(s: Solid) -> Self {
        GrowthGeometry { positions: s.positions, normals: None, extra: None, indices: s.indices }
    }
}

/// Makes variant `v`'s unit shape from the spell's shape numbers.
pub type GrowthFactory = Box<dyn Fn(usize, &[f32]) -> GrowthGeometry + Send + Sync>;

pub struct GrowthOptions {
    pub geometry: GrowthFactory,
    /// The spell's material: a shape whose shader takes a field's vertex inputs.
    pub material: ShapeDesc,
    /// The shape numbers the first geometry is made with (what `sync_geometry` is given later).
    pub shape: Vec<f32>,
    /// Distinct silhouettes (their facets differ, not just their proportions).
    pub variants: usize,
    /// The most instances a cast.
    pub capacity: usize,
    pub render_order: f32,
    pub cast_shadow: bool,
    pub receive_shadow: bool,
}

impl GrowthOptions {
    /// The reference's defaults: 3 variants, 288 instances, shadows cast and received.
    pub fn new(geometry: GrowthFactory, material: ShapeDesc, shape: &[f32]) -> Self {
        GrowthOptions { geometry, material, shape: shape.to_vec(), variants: 3, capacity: 288, render_order: 2.0, cast_shadow: true, receive_shadow: true }
    }
}

/// Dice and one timestamp.
#[derive(Clone, Copy, Debug, Default)]
struct Record {
    /// 0..1 down the line, before `front_bias`.
    along: f32,
    /// -1..1 across the band, before `clumping`.
    lateral: f32,
    /// -1..1 more sideways (or bearing) jitter.
    scatter: f32,
    /// 0..1 of a turn: its bearing in the cluster, or in a zone.
    angle: f32,
    /// 0..1, even over a disc.
    radial: f32,
    /// Held back for the group at the far end (the centre).
    cluster: bool,
    rubble_roll: f32,
    height_roll: f32,
    radius_roll: f32,
    lean_roll: f32,
    tilt_roll: f32,
    tilt_bearing: f32,
    base_roll: f32,
    yaw: f32,
    /// 0..1 of the caller's stagger.
    stagger: f32,
    /// The age it was set off at, or -1 while buried.
    erupt_time: f32,
    breached: bool,
    /// 0..10, for the material (it belongs to the slot, not the cast).
    seed: f32,
}

/// The dice of an instance a spell places itself (`GrowthField::dice_of`).
#[derive(Clone, Copy, Debug)]
pub struct GrowthDice {
    /// 0..1.
    pub yaw: f32,
    /// -1..1.
    pub radius_roll: f32,
    pub lean_roll: f32,
    /// The age it was set off at, or -1 while buried.
    pub erupt_time: f32,
}

/// One instance as a spell placed it (`GrowthField::place`): the unit shape scaled, turned, moved.
#[derive(Clone, Copy, Debug)]
pub struct GrowthPlaced {
    pub index: usize,
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
    /// Its birth flash, 1..0.
    pub birth: f32,
}

/// An instance breaking the surface this frame.
#[derive(Clone, Copy, Debug)]
pub struct Breach {
    pub index: usize,
    /// Where it stands, in cast space.
    pub position: Vec3,
    pub radius: f32,
    pub height: f32,
}

pub struct GrowthField {
    shape: ShapeId,
    factory: GrowthFactory,
    variants: Vec<GrowthGeometry>,
    records: Vec<Record>,
    count: usize,
    cluster_start: usize,
    shape_values: Vec<f32>,
    breaches: Vec<Breach>,
    shadow_scale: f32,
}

impl GrowthField {
    pub fn new(fx: &mut Fx, options: GrowthOptions) -> Self {
        let GrowthOptions { geometry: factory, material: mut desc, shape, variants, capacity, render_order, cast_shadow, receive_shadow } = options;
        let variants = variants.max(1);
        let capacity = capacity.max(1);
        let made: Vec<GrowthGeometry> = (0..variants).map(|v| factory(v, &shape)).collect();
        desc.mesh = build_mesh(&made, &[], 1.0);
        desc.shadows = cast_shadow || receive_shadow;
        desc.depth_bias = render_order;
        let id = fx.shapes.add(desc);
        fx.shapes.get_mut(id).visible = false;
        let records = (0..capacity).map(|_| Record { erupt_time: -1.0, seed: fx.rand() * 10.0, ..default() }).collect();
        GrowthField { shape: id, factory, variants: made, records, count: 0, cluster_start: capacity, shape_values: shape, breaches: Vec::new(), shadow_scale: 1.0 }
    }

    /// The field's shape: set the material's numbers on it.
    pub fn shape(&self) -> ShapeId {
        self.shape
    }

    /// Instances planted now.
    pub fn count(&self) -> usize {
        self.count
    }

    /// How much of its shadow an instance casts, 1..0: the shadow's shape is the instance shrunk
    /// toward its middle by this. For a material whose shader takes its instances apart (a
    /// dissolve), so their shadows go with them; leave it at 1 for an opaque material, whose
    /// depth is drawn from the same shape. Used by the next `update`.
    pub fn set_shadow_scale(&mut self, scale: f32) {
        self.shadow_scale = saturate(scale);
    }

    pub fn capacity(&self) -> usize {
        self.records.len()
    }

    pub fn variants(&self) -> usize {
        self.variants.len()
    }

    /// What the field costs to draw (the reference: one a variant).
    pub fn draw_calls(&self) -> usize {
        1
    }

    /// Remakes the unit shapes when a shape number moved (facets, taper and bend are in the
    /// geometry). True if it did.
    pub fn sync_geometry(&mut self, shape: &[f32]) -> bool {
        if shape == self.shape_values.as_slice() {
            return false;
        }
        self.shape_values = shape.to_vec();
        for v in 0..self.variants.len() {
            self.variants[v] = (self.factory)(v, shape);
        }
        true
    }

    /// Rolls a fresh field (in `on_spawn`). `cluster_share`, 0..1, holds the last of the count
    /// back from the travelling front: on a line they land in a ring about the far end, in a
    /// zone inside `inner_radius`. Returns how many were planted.
    pub fn plant(&mut self, fx: &mut Fx, count: usize, cluster_share: f32) -> usize {
        let wanted = count.min(self.records.len());
        let clustered = (wanted as f32 * saturate(cluster_share)).round() as usize;
        self.count = wanted;
        self.cluster_start = wanted - clustered;
        let spine = self.cluster_start.max(1) as f32;
        for i in 0..wanted {
            let cluster = i >= self.cluster_start;
            let r = &mut self.records[i];
            r.cluster = cluster;
            r.erupt_time = -1.0;
            r.breached = false;
            r.yaw = fx.rand();
            r.stagger = fx.rand();
            r.height_roll = fx.rand() * 2.0 - 1.0;
            r.radius_roll = fx.rand() * 2.0 - 1.0;
            r.lean_roll = fx.rand() * 2.0 - 1.0;
            r.tilt_roll = fx.rand() * 2.0 - 1.0;
            r.tilt_bearing = fx.rand();
            r.base_roll = fx.rand() * 2.0 - 1.0;
            r.scatter = fx.rand() * 2.0 - 1.0;
            r.rubble_roll = fx.rand();
            r.lateral = fx.rand() * 2.0 - 1.0;
            r.angle = fx.rand();
            // The root keeps a disc evenly filled.
            r.radial = fx.rand().sqrt();
            // One instance a slot down the line with a jitter inside it, so a sparse field
            // still covers the whole cast.
            r.along = if cluster { 1.0 } else { (i as f32 + fx.rand()) / spine };
        }
        for r in &mut self.records[wanted..] {
            r.erupt_time = -1.0;
        }
        self.breaches.clear();
        self.show(fx, &[]);
        wanted
    }

    /// Takes everything away (in `on_destroy`).
    pub fn clear(&mut self, fx: &mut Fx) {
        self.count = 0;
        self.cluster_start = self.records.len();
        self.breaches.clear();
        self.show(fx, &[]);
    }

    /// Sets off everything the travelling front has reached (a line). `limit`: how far down the
    /// line the front is, 0..1; `stagger`: seconds of random delay between neighbours;
    /// `front_bias`: the same number `update` is given; `include_cluster`: the far group too.
    pub fn trigger_up_to(&mut self, now: f32, limit: f32, stagger: f32, front_bias: f32, include_cluster: bool) {
        for r in &mut self.records[..self.count] {
            if r.erupt_time >= 0.0 {
                continue;
            }
            if r.cluster {
                if !include_cluster {
                    continue;
                }
            } else if r.along.powf(front_bias) > limit {
                continue;
            }
            r.erupt_time = now + r.stagger * stagger;
        }
    }

    /// Sets off everything the front has reached along the radius (a zone). `invert` fills from
    /// the rim inward.
    pub fn trigger_radial(&mut self, now: f32, limit: f32, stagger: f32, invert: bool, include_cluster: bool) {
        for r in &mut self.records[..self.count] {
            if r.erupt_time >= 0.0 {
                continue;
            }
            if r.cluster && !include_cluster {
                continue;
            }
            let reach = if invert { 1.0 - r.radial } else { r.radial };
            if !r.cluster && reach > limit {
                continue;
            }
            r.erupt_time = now + r.stagger * stagger;
        }
    }

    /// Sets off the lot.
    pub fn trigger_all(&mut self, now: f32, stagger: f32) {
        for r in &mut self.records[..self.count] {
            if r.erupt_time < 0.0 {
                r.erupt_time = now + r.stagger * stagger;
            }
        }
    }

    /// Sets off one instance, `delay` seconds from now.
    pub fn trigger_index(&mut self, now: f32, index: usize, delay: f32) {
        if index >= self.count {
            return;
        }
        let r = &mut self.records[index];
        if r.erupt_time < 0.0 {
            r.erupt_time = now + delay;
        }
    }

    /// Whether every planted instance has been set off.
    pub fn is_fully_triggered(&self) -> bool {
        self.records[..self.count].iter().all(|r| r.erupt_time >= 0.0)
    }

    /// Where instance `index` stands at these measurements, in cast space.
    pub fn position_of(&self, index: usize, p: &GrowthParams) -> Vec3 {
        position(&self.records[index], p)
    }

    /// Metres.
    pub fn height_of(&self, index: usize, p: &GrowthParams) -> f32 {
        height(&self.records[index], p)
    }

    /// Metres.
    pub fn radius_of(&self, index: usize, p: &GrowthParams) -> f32 {
        radius(&self.records[index], p)
    }

    /// 0..1 (and a little past) out of the ground, or negative while buried.
    pub fn emergence_of(&self, index: usize, now: f32, p: &GrowthParams) -> f32 {
        emergence(&self.records[index], now, p)
    }

    /// Where instance `index`'s tip is, leaving its lean out.
    pub fn tip_of(&self, index: usize, p: &GrowthParams) -> Vec3 {
        let r = &self.records[index];
        position(r, p) + Vec3::Y * height(r, p)
    }

    /// The instances that broke the surface in the last `update` (the reference's `onBreach`).
    pub fn take_breaches(&mut self) -> Vec<Breach> {
        std::mem::take(&mut self.breaches)
    }

    /// Places every instance from the measurements. `now`: the cast's age; `retract`: 0..1, the
    /// whole field withdrawing into the floor.
    pub fn update(&mut self, fx: &mut Fx, now: f32, p: &GrowthParams, retract: f32) {
        self.breaches.clear();
        let birth_fade = p.birth_fade.max(0.02);
        let jitter = p.randomness;
        let sink = if retract > 0.0 { ease::in_cubic(saturate(retract)) } else { 0.0 };

        let mut standing: Vec<Standing> = Vec::with_capacity(self.count);
        for i in 0..self.count {
            let r = self.records[i];
            let emerge = emergence(&r, now, p);
            // Still buried: not drawn.
            if emerge < 0.0 {
                continue;
            }
            let height = height(&r, p);
            let radius = radius(&r, p);

            if !r.breached && emerge > p.breach_at {
                self.records[i].breached = true;
                self.breaches.push(Breach { index: i, position: position(&r, p), radius, height });
            }

            // The lean: away from the caster, and outward across the band.
            let outward = if p.layout == GrowthLayout::Zone || r.cluster { r.radial } else { lateral_norm(&r, p) };
            let mut lean = if p.layout == GrowthLayout::Zone {
                // Outward is away from the centre here, not sideways.
                let angle = r.angle * TAU;
                Vec3::new(angle.cos(), 0.0, angle.sin()) * (p.lean_outward * r.radial) + p.direction * p.lean_forward.unwrap_or(0.0)
            } else {
                p.direction * p.lean_forward.unwrap_or(0.75) + p.side * (outward * p.lean_outward)
            };
            if lean.length_squared() < 1e-6 {
                lean = p.direction;
            }
            let lean = lean.normalize();

            let t = curve_t(&r, p);
            let lean_angle = p.lean * lerp(1.0 - p.lean_ramp, 1.0, t) * (1.0 + r.lean_roll * p.lean_jitter * jitter);

            // Turning about (up × lean) tips the instance's own +Y toward `lean`.
            let mut axis = Vec3::Y.cross(lean);
            if axis.length_squared() < 1e-8 {
                axis = Vec3::X;
            }
            let mut rotation = Quat::from_axis_angle(axis.normalize(), lean_angle);
            if p.tilt != 0.0 {
                // A second tip on a random bearing, so a field never looks combed.
                let bearing = r.tilt_bearing * TAU;
                rotation *= Quat::from_axis_angle(Vec3::new(bearing.cos(), 0.0, bearing.sin()), p.tilt * r.tilt_roll * jitter);
            }
            rotation *= Quat::from_axis_angle(Vec3::Y, r.yaw * TAU * p.twist);

            // Slid up out of the floor, or grown where it stands.
            let settled = emerge.min(1.0);
            let mut place = position(&r, p);
            place.y += p.base_height * (1.0 + r.base_roll * p.base_jitter * jitter);
            let mut scale = lerp(p.birth_scale, 1.0, settled);
            if p.emerge == GrowthEmerge::Push {
                place.y += (emerge - 1.0) * height * p.emerge_sink;
            } else {
                scale *= emerge.max(0.0001);
            }
            if sink > 0.0 {
                place.y -= sink * (height + radius + p.sink_depth);
            }

            standing.push(Standing { variant: i % self.variants.len(), position: place, rotation, scale: Vec3::new(radius, height, radius) * scale, seed: r.seed, depth: 0.0, birth: saturate(1.0 - (now - r.erupt_time) / birth_fade) });
        }
        // A variant at a time, as the reference's instanced meshes draw.
        standing.sort_by_key(|s| s.variant);
        self.show(fx, &standing);
    }

    /// An instance's dice, for a spell that places its instances itself.
    pub fn dice_of(&self, index: usize) -> GrowthDice {
        let r = &self.records[index];
        GrowthDice { yaw: r.yaw, radius_roll: r.radius_roll, lean_roll: r.lean_roll, erupt_time: r.erupt_time }
    }

    /// Notes that instance `index` has broken the surface: true the first time in a cast.
    pub fn breach(&mut self, index: usize) -> bool {
        !std::mem::replace(&mut self.records[index].breached, true)
    }

    /// Draws instances the spell placed itself, in place of `update` (the reference's subclass
    /// that overrides it). A placed instance has a size on each axis: its shader reads the third
    /// from `b.w`, and places a vertex with `a.xyz + grow_turn(q, l.xyz * vec3(b.x, b.y, b.w))`.
    pub fn place(&mut self, fx: &mut Fx, placed: &[GrowthPlaced]) {
        let mut standing: Vec<Standing> = placed.iter().map(|s| Standing { variant: s.index % self.variants.len(), position: s.position, rotation: s.rotation, scale: s.scale, seed: self.records[s.index].seed, birth: s.birth, depth: s.scale.z }).collect();
        standing.sort_by_key(|s| s.variant);
        self.show(fx, &standing);
    }

    fn show(&mut self, fx: &mut Fx, standing: &[Standing]) {
        let shape = fx.shapes.get_mut(self.shape);
        // (An empty field keeps the mesh it has: it isn't drawn.)
        if !standing.is_empty() || shape.visible {
            shape.set_mesh(build_mesh(&self.variants, standing, self.shadow_scale));
        }
        shape.visible = !standing.is_empty();
    }

    /// Rewrites instance `index`'s height roll (the reference's `records[i].heightRoll`): a spell
    /// that drives the heights itself (brinelock) writes it every frame before `update`.
    pub fn set_height_roll(&mut self, index: usize, roll: f32) {
        self.records[index].height_roll = roll;
    }
}

/// One instance as it stands this frame.
struct Standing {
    variant: usize,
    position: Vec3,
    rotation: Quat,
    scale: Vec3,
    seed: f32,
    birth: f32,
    /// Its size along z when a spell placed it itself (`place`), else 0: the shader's `b.w`.
    depth: f32,
}

/// The middle of the unit shape: what a shrinking shadow shrinks toward.
const SHADOW_CENTRE: Vec3 = Vec3::new(0.0, 0.5, 0.0);

/// The standing instances as one mesh (see `growth_field.wesl` for the layout).
fn build_mesh(variants: &[GrowthGeometry], standing: &[Standing], shadow_scale: f32) -> Mesh {
    let with_normals = variants.iter().all(|g| g.normals.is_some());
    let with_extra = variants.iter().all(|g| g.extra.is_some());
    let corners: usize = standing.iter().map(|s| variants[s.variant].positions.len()).sum();
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(corners.max(3));
    let mut a: Vec<[f32; 4]> = Vec::with_capacity(corners.max(3));
    let mut q: Vec<[f32; 4]> = Vec::with_capacity(corners.max(3));
    let mut b: Vec<[f32; 4]> = Vec::with_capacity(corners.max(3));
    let mut l: Vec<[f32; 4]> = Vec::with_capacity(corners.max(3));
    let mut n: Vec<[f32; 4]> = Vec::new();
    let mut e: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for s in standing {
        let g = &variants[s.variant];
        let base = positions.len() as u32;
        for (i, local) in g.positions.iter().enumerate() {
            let cast = SHADOW_CENTRE + (*local - SHADOW_CENTRE) * shadow_scale;
            positions.push((s.position + s.rotation * (cast * s.scale)).to_array());
            a.push([s.position.x, s.position.y, s.position.z, s.seed]);
            q.push(s.rotation.to_array());
            b.push([s.scale.x, s.scale.y, s.birth, s.depth]);
            l.push([local.x, local.y, local.z, 0.0]);
            if with_normals && let Some(normals) = &g.normals {
                n.push([normals[i].x, normals[i].y, normals[i].z, 0.0]);
            }
            if with_extra && let Some(extra) = &g.extra {
                e.push(extra[i]);
            }
        }
        indices.extend(g.indices.iter().map(|i| base + i));
    }
    if indices.is_empty() {
        // Nothing standing (a hidden triangle keeps the mesh whole).
        positions = vec![[0.0, -999.0, 0.0]; 3];
        a = vec![[0.0, -999.0, 0.0, 0.0]; 3];
        q = vec![[0.0, 0.0, 0.0, 1.0]; 3];
        b = vec![[1.0, 1.0, 0.0, 0.0]; 3];
        l = vec![[0.0; 4]; 3];
        n = vec![[0.0, 1.0, 0.0, 0.0]; if with_normals { 3 } else { 0 }];
        e = vec![[0.0; 4]; if with_extra { 3 } else { 0 }];
        indices = vec![0, 1, 2];
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], a);
    mesh.insert_attribute(ATTRIBUTE_FX[1], q);
    mesh.insert_attribute(ATTRIBUTE_FX[2], b);
    mesh.insert_attribute(ATTRIBUTE_FX[3], l);
    if with_normals {
        mesh.insert_attribute(ATTRIBUTE_FX[4], n);
    }
    if with_extra {
        mesh.insert_attribute(ATTRIBUTE_FX[5], e);
    }
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// Where along the curves an instance is read: 0 at the caster, 1 at the far end.
fn curve_t(r: &Record, p: &GrowthParams) -> f32 {
    if p.layout == GrowthLayout::Zone {
        return r.radial;
    }
    if r.cluster {
        return 1.0;
    }
    saturate(r.along).powf(p.front_bias)
}

/// The line's half-width at `t`, in metres.
fn half_width(t: f32, p: &GrowthParams) -> f32 {
    lerp(p.width_near, p.width, saturate(t).powf(p.width_curve))
}

/// How far to the side, as a share of the half-width there (signed).
fn lateral_norm(r: &Record, p: &GrowthParams) -> f32 {
    let clumped = r.lateral.signum() * r.lateral.abs().powf(p.clumping);
    let clumped = if r.lateral == 0.0 { 0.0 } else { clumped };
    clumped + r.scatter * p.scatter
}

/// How far off the spine: 0 on the axis, 1 at the edge.
fn edge_norm(r: &Record, p: &GrowthParams) -> f32 {
    if p.layout == GrowthLayout::Zone {
        return saturate(r.lateral.abs());
    }
    if r.cluster {
        return r.radial;
    }
    saturate(lateral_norm(r, p).abs())
}

/// The middle of a zone, or of the group at the far end.
fn anchor(p: &GrowthParams) -> Vec3 {
    p.centre.unwrap_or(p.origin + p.direction * p.length)
}

fn position(r: &Record, p: &GrowthParams) -> Vec3 {
    if p.layout == GrowthLayout::Zone {
        let outer = p.radius;
        let inner = outer.min(p.inner_radius);
        let angle = (r.angle + r.scatter * (p.angle_jitter / TAU)) * TAU;
        let reach = if r.cluster {
            // The core group stands inside the ring, never on it.
            inner * r.radial
        } else {
            lerp(inner, outer, saturate(r.radial).powf(p.radial_curve)) + r.lateral * p.radial_jitter
        };
        return anchor(p) + Vec3::new(angle.cos() * reach, 0.0, angle.sin() * reach);
    }
    if r.cluster {
        let reach = (if p.cluster_radius >= 0.0 { p.cluster_radius } else { half_width(1.0, p) * 1.25 }) * r.radial;
        let angle = r.angle * TAU;
        return anchor(p) + Vec3::new(angle.cos() * reach, 0.0, angle.sin() * reach);
    }
    let t = curve_t(r, p);
    p.origin + p.direction * (t * p.length) + p.side * (lateral_norm(r, p) * half_width(t, p))
}

/// An instance's full height in metres.
fn height(r: &Record, p: &GrowthParams) -> f32 {
    let t = curve_t(r, p);
    let mut h = lerp(p.height_near, p.height, saturate(t).powf(p.height_curve));
    // The swell at the far end.
    if p.peak != 1.0 {
        h *= 1.0 + (p.peak - 1.0) * smoothstep(1.0 - p.peak_width, 1.0, t);
    }
    // A domed silhouette: the flanks are shorter than the spine.
    let crown = saturate(p.crown);
    if crown > 0.0 {
        h *= lerp(1.0, 1.0 - crown, edge_norm(r, p).powf(p.crown_power));
    }
    h *= 1.0 + r.height_roll * p.height_jitter * p.randomness;
    if r.rubble_roll < p.rubble {
        h *= p.rubble_scale;
    }
    h.max(p.min_height)
}

/// An instance's base radius in metres.
fn radius(r: &Record, p: &GrowthParams) -> f32 {
    let t = curve_t(r, p);
    let near = p.radius_near;
    let far = if p.radius2 >= 0.0 { p.radius2 } else { near };
    let jitter = 1.0 + r.radius_roll * p.radius_jitter * p.randomness;
    let grow = lerp(near, far, saturate(t).powf(p.radius_curve));
    let spread = if r.rubble_roll < p.rubble { p.rubble_spread } else { 1.0 };
    (grow * jitter * spread).max(p.min_radius)
}

/// How far out of the ground: 0 to 1 with a springy overshoot past 1; negative while buried.
fn emergence(r: &Record, now: f32, p: &GrowthParams) -> f32 {
    if r.erupt_time < 0.0 {
        return -1.0;
    }
    let elapsed = now - r.erupt_time;
    if elapsed < 0.0 {
        return -1.0;
    }
    let rise_time = p.rise_time.max(0.02);
    if elapsed <= rise_time {
        return ease::out_quint(saturate(elapsed / rise_time));
    }
    // The punch carries past full height and settles back.
    let after = elapsed - rise_time;
    let spring = (after * p.spring_rate).sin() * (-after / p.settle.max(0.05)).exp();
    1.0 + p.rise_overshoot * spring
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> Record {
        Record { along: 0.5, lateral: -0.6, scatter: 0.4, angle: 0.25, radial: 0.8, height_roll: 0.5, radius_roll: -0.5, erupt_time: 1.0, ..Default::default() }
    }

    #[test]
    fn a_line_instance_stands_down_the_line_and_off_to_its_side() {
        let p = GrowthParams { length: 10.0, width_near: 1.0, width: 3.0, scatter: 0.5, clumping: 2.0, ..Default::default() };
        let at = position(&record(), &p);
        // Half way down: the band's half-width is 2; -0.6 clumped is -0.36, plus 0.4 * 0.5.
        assert!((at.z - 5.0).abs() < 1e-5, "{at}");
        assert!((at.x - (-0.36 + 0.2) * 2.0).abs() < 1e-5, "{at}");
    }

    #[test]
    fn a_zone_instance_stands_on_its_bearing_between_the_radii() {
        let p = GrowthParams { layout: GrowthLayout::Zone, centre: Some(Vec3::new(1.0, 0.0, 2.0)), radius: 5.0, inner_radius: 1.0, ..Default::default() };
        let at = position(&record(), &p);
        // A quarter turn: along +z, 1 + 0.8 * 4 metres out.
        assert!((at.x - 1.0).abs() < 1e-4 && (at.z - (2.0 + 4.2)).abs() < 1e-4, "{at}");
    }

    #[test]
    fn it_rises_overshoots_and_settles() {
        let p = GrowthParams::default();
        let r = record();
        assert_eq!(emergence(&r, 0.5, &p), -1.0);
        assert!((emergence(&r, 1.0 + p.rise_time, &p) - 1.0).abs() < 1e-5);
        let peak = emergence(&r, 1.0 + p.rise_time + 0.1, &p);
        assert!(peak > 1.05 && peak < 1.25, "{peak}");
        assert!((emergence(&r, 9.0, &p) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn heights_and_radii_follow_the_jitter_and_rubble() {
        let p = GrowthParams { height_near: 1.0, height: 3.0, height_jitter: 0.2, radius_near: 0.4, radius_jitter: 0.5, front_bias: 1.0, ..Default::default() };
        let r = record();
        assert!((height(&r, &p) - 2.0 * 1.1).abs() < 1e-5);
        assert!((radius(&r, &p) - 0.4 * 0.75).abs() < 1e-5);
        let wrecked = GrowthParams { rubble: 1.0, ..p };
        assert!((height(&r, &wrecked) - 2.0 * 1.1 * 0.3).abs() < 1e-5);
        assert!((radius(&r, &wrecked) - 0.4 * 0.75 * 1.25).abs() < 1e-5);
    }
}
