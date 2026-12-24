//! Brinelock: a lane of brine thrown up in splash crowns, and stopped (the reference's
//! `BrinelockAbility`).
//!
//! Four beats. A splash front runs down the aimed line, punching a crown into the brine every
//! `crown_spacing` metres. It lands, throws the big one, and the lane rings for `lock_delay`
//! seconds. Then the water goes glassy still and locks: a glaze front sweeps the lane over
//! `glaze_time` and every crown in it stops mid-air as clear ice. It stands for the rest of
//! `lifetime` and melts back over `fade_time`.
//!
//! The ice is the water evaluated at the frame it stopped. A crown is one analytic ripple
//! packet in the `LiquidSurface`, a closed-form function of its own age, so `surface_at` (a
//! line-for-line mirror of the sheet shader's `lq_ripples_at`) can ask the water's height at any
//! finger's footprint on the frozen frame. Every frame each finger's height roll is rewritten so
//! the `GrowthField`'s own resolver hands back exactly the sampled metres (height, near height
//! and height jitter are pinned to 1). `randomness` is pinned to 1 in the growth params and the
//! jitters carry the global multiplier themselves, so it can't change what the water did.
//!
//! The lane is drawn at full length from the first frame and this spell owns the crowns: eight
//! records as fractions of the cast (down the line, across the lane), a timestamp and a strength,
//! converted against this frame's sheet and handed to the pool every frame, so a crown stays
//! where it was punched.
//!
//! The swell and chop ride the effects' clock and are ramped to zero over `still_time` before
//! the lock, so nothing pops when the water's clock stops.
//!
//! A cast keeps a seed, the crowns, and the moment of the lock.

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::materials::brine_ice::{brine_ice_shape, brine_ice_uniforms};
use crate::math::lerp;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Brinelock as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::growth_field::{GrowthEmerge, GrowthField, GrowthGeometry, GrowthLayout, GrowthOptions, GrowthParams, growth_disrupt_uniforms};
use crate::vfx::liquid_surface::{LiquidMode, LiquidOptions, LiquidParams, LiquidSurface};

const TAU: f32 = std::f32::consts::TAU;

/// Crowns held at once: the sheet's ripple slots (`RIPPLE_SLOTS` in vfx/liquid_surface).
const CROWN_SLOTS: usize = 8;
/// The most fingers of ice (`blades` is held to it).
const MAX_BLADES: usize = 216;
/// Distinct finger silhouettes.
const BLADE_VARIANTS: usize = 3;
/// The lane's grid resolution.
const LANE_SEGMENTS: usize = 128;

/// The reference's `hash11`, in double precision as JavaScript has it.
fn hash11(n: f64) -> f64 {
    let s = (n * 127.1).sin() * 43_758.545_312_3;
    s - s.floor()
}

/// A compact-support lobe: 1 at `at`, 0 outside `at ± w`, smooth at the join (so a bead near the
/// tip still closes to a point).
fn lobe(v: f32, at: f32, w: f32) -> f32 {
    let x = (v - at) / w.max(1e-3);
    let k = 1.0 - x * x;
    if k <= 0.0 { 0.0 } else { k * k.sqrt() }
}

/// The shape numbers the finger factory reads, in order.
fn crown_shape(s: &Settings) -> [f32; 9] {
    [s.facets, s.rings, s.taper, s.waist, s.bead, s.bead_at, s.bead_width, s.shape_twist, s.facet_jitter]
}

/// One frozen splash finger in unit space (footprint within 0.5 at y = 0, tip at y = 1): a
/// tapering stalk, necked under the bead of water it was about to shed. Variant 0 keeps one
/// bead, 1 has pinched once (a big bead under a small one), 2 has lost it (a waisted stub).
fn crown_finger_geometry(variant: usize, shape: &[f32]) -> GrowthGeometry {
    let at = |i: usize, d: f32| shape.get(i).copied().unwrap_or(d);
    let facets = (at(0, 9.0).round() as i32).clamp(4, 24) as usize;
    let rings = (at(1, 13.0).round() as i32).clamp(3, 32) as usize;
    let taper = at(2, 1.35).max(0.05);
    let waist = saturate(at(3, 0.34));
    let twist = at(7, 0.22);
    let jitter = at(8, 0.16).max(0.0);
    let width = at(6, 0.15).clamp(0.03, 0.45);
    let bead_at = at(5, 0.82);

    let mut bead_a = bead_at.clamp(0.2, 1.0 - width);
    let mut size_a = at(4, 0.38).max(0.0);
    let mut bead_b = 0.0;
    let mut size_b = 0.0;
    let mut stalk = taper;
    let mut neck = waist;
    if variant == 1 {
        bead_a = (bead_at * 0.74).clamp(0.2, 1.0 - width);
        size_a *= 0.82;
        bead_b = (bead_at * 1.16).clamp(bead_a + width * 0.6, 1.0 - width * 0.65);
        size_b = size_a * 0.5;
    } else if variant == 2 {
        size_a *= 0.14;
        stalk = taper * 0.72;
        neck = 0.85f32.min(waist * 1.5);
    }

    // Divided by the worst case of the facet jitter, so the footprint is exactly 0.5.
    let scale = 0.5 / (1.0 + jitter);
    let levels = rings + 1;
    let mut positions: Vec<Vec3> = Vec::with_capacity(levels * facets);
    for i in 0..levels {
        let v = i as f32 / rings as f32;
        let mut r = (1.0 - v).max(0.0).powf(stalk);
        // The neck: thinnest just under the drop it is shedding.
        let pinch = lobe(v, bead_a * 0.6, 0.34);
        r *= 1.0 - neck * pinch;
        r += size_a * lobe(v, bead_a, width);
        if size_b > 0.0 {
            r += size_b * lobe(v, bead_b, width * 0.65);
        }
        // Never exactly zero, or the tip's normals go to NaN.
        r = r.max(0.006);
        let spin = twist * v * TAU;
        for f in 0..facets {
            let theta = (f as f32 / facets as f32) * TAU + spin;
            // Per (variant, facet, level band), so the finger doesn't shimmer when rebuilt.
            let wobble = 1.0 + ((hash11(variant as f64 * 91.7 + f as f64 * 13.3 + (v * 3.0).floor() as f64 * 5.1) - 0.5) * 2.0) as f32 * jitter;
            let rr = r * wobble * scale;
            positions.push(Vec3::new(theta.cos() * rr, v, theta.sin() * rr));
        }
    }
    let mut indices: Vec<u32> = Vec::with_capacity(rings * facets * 6);
    for i in 0..rings {
        for f in 0..facets {
            let next = (f + 1) % facets;
            let low_near = (i * facets + f) as u32;
            let low_far = (i * facets + next) as u32;
            let high_near = ((i + 1) * facets + f) as u32;
            let high_far = ((i + 1) * facets + next) as u32;
            indices.extend_from_slice(&[low_near, high_near, low_far, low_far, high_near, high_far]);
        }
    }
    // Shaded flat: the material takes its normal from the screen.
    GrowthGeometry { positions, normals: None, extra: None, indices }
}

/// One crown: fractions of the cast, a timestamp and a strength.
#[derive(Clone, Copy, Default)]
struct Crown {
    /// 0..1 down the cast.
    along: f32,
    /// -1..1 across the lane.
    across: f32,
    /// The cast's age when it was punched (-1: never).
    born: f32,
    strength: f32,
}

pub struct Brinelock {
    pool: LiquidSurface,
    ice: GrowthField,
    spray: ParticleId,
    frost: ParticleId,
    shards: ParticleId,
    spray_emitter: RateEmitter,
    shard_emitter: RateEmitter,
    crowns: [Crown; CROWN_SLOTS],
    /// Each crown's centre on the sheet, metres (x along, z across).
    crown_param: [Vec2; CROWN_SLOTS],
    next_crown: usize,
    /// Rolled for each cast so two lanes don't freeze in the same pattern.
    seed: f32,
    /// The cast's age when the brine locked, or -1.
    lock_at: f32,
    locked: bool,
    /// The share of the lane already paid out in crowns.
    crown_at: f32,
    /// Fingers drawn last frame.
    live: usize,
    /// The water's clock, frozen at the lock.
    water_now: f32,
    /// The sheet's placement this frame (the same axes `set_placement` makes).
    anchor: Vec3,
    axis_x: Vec3,
    axis_z: Vec3,
}

impl Brinelock {
    /// Seconds since the lock beat should have started (-1 while travelling). Measured across
    /// the phase boundary, because `lock_delay` can be dragged past `lifetime`.
    fn lock_elapsed(s: &Settings, g: &SpellbookSettings, c: &CastCtx) -> f32 {
        match c.phase {
            CastPhase::Travel => -1.0,
            CastPhase::Impact => c.impact_time,
            _ => (s.lifetime * g.lifetime).max(0.1) + c.fade_time,
        }
    }

    /// 0..1 how far the swell has died on its way to the lock.
    fn still(&self, s: &Settings, g: &SpellbookSettings, c: &CastCtx) -> f32 {
        if self.locked {
            return 1.0;
        }
        let window = s.still_time.max(0.02);
        saturate((Self::lock_elapsed(s, g, c) - (s.lock_delay - window)) / window)
    }

    /// 0..1 how far the water has handed over to the ice.
    fn handover(&self, s: &Settings, c: &CastCtx) -> f32 {
        if !self.locked {
            return 0.0;
        }
        saturate((c.age - self.lock_at) / s.water_fade.max(0.02))
    }

    /// 0..1 the glaze front, sweeping the lane from the caster outward.
    fn glaze(&self, s: &Settings, c: &CastCtx) -> f32 {
        if !self.locked {
            return 0.0;
        }
        saturate((c.age - self.lock_at) / s.glaze_time.max(0.02))
    }

    /// 0..1 how far the ice has melted back into the lane.
    fn melt(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate(c.fade_time / s.fade_time.max(0.1))
    }

    /// A slot for a new crown: a free one, else the oldest (never the newest).
    fn take_slot(&mut self, c: &CastCtx) -> usize {
        let mut best = 0;
        let mut best_age = -1.0;
        for (i, record) in self.crowns.iter().enumerate() {
            if record.strength <= 0.0 {
                return i;
            }
            let age = c.age - record.born;
            if age > best_age {
                best_age = age;
                best = i;
            }
        }
        let slot = self.next_crown;
        self.next_crown = (self.next_crown + 1) % CROWN_SLOTS;
        if best_age > 0.0 { best } else { slot }
    }

    fn push_crown(&mut self, c: &CastCtx, along: f32, across: f32, strength: f32) -> Crown {
        let slot = self.take_slot(c);
        self.crowns[slot] = Crown { along, across, born: c.age, strength: strength.max(0.0) };
        self.crowns[slot]
    }

    /// Where a crown was punched, cast space. Worked out live: nothing is stored.
    fn crown_world(s: &Settings, c: &CastCtx, record: &Crown) -> Vec3 {
        (c.origin + c.direction * (record.along * c.length) + c.side * (record.across * s.lane_width)).with_y(s.pool_height)
    }

    /// A point in the sheet's own frame: (x along, z across), metres.
    fn param_of(&self, point: Vec3) -> Vec2 {
        let rel = point - self.anchor;
        Vec2::new(rel.dot(self.axis_x), rel.dot(self.axis_z))
    }

    /// Converts every crown into this frame's sheet fractions and hands them to the pool (the
    /// reference writes its uniform array; here the slots are refilled before `update`, which
    /// uploads them). Keeps the sheet-space centres for `surface_at`.
    fn write_crowns(&mut self, s: &Settings, c: &CastCtx, half_x: f32, half_z: f32) {
        self.pool.clear_ripples();
        for i in 0..CROWN_SLOTS {
            let record = self.crowns[i];
            if record.strength <= 0.0 {
                self.crown_param[i] = Vec2::ZERO;
                continue;
            }
            let par = self.param_of(Self::crown_world(s, c, &record));
            self.crown_param[i] = par;
            self.pool.ripple(par.x / half_x, par.y / half_z, record.strength, Some(record.born));
        }
    }

    /// The brine's height above its mean plane at a point, metres: a line-for-line mirror of the
    /// sheet shader's ripples at the frozen clock. The swell, chop and detail aren't mirrored: by
    /// the lock they are zero.
    fn surface_at(&self, s: &Settings, point: Vec3) -> f32 {
        let par = self.param_of(point);
        let speed = s.ripple_speed;
        let width = (s.ripple_width * s.ripple_width).max(1e-4);
        let decay_time = s.ripple_decay.max(0.02);
        let spread = s.ripple_spread.max(0.05);
        let wavelength = TAU / s.ripple_length.max(0.05);
        let mut sum = 0.0;
        for (i, record) in self.crowns.iter().enumerate() {
            if record.strength <= 0.0 {
                continue;
            }
            let age = self.water_now - record.born;
            if age < 0.0 {
                continue;
            }
            let d = (par - self.crown_param[i]).length();
            let x = d - age * speed;
            let env = (-(x * x) / width).exp();
            let decay = (-age / decay_time).exp() / (1.0 + d / spread);
            sum += record.strength * s.ripple_amp * env * decay * (x * wavelength).cos();
        }
        sum
    }

    /// The lane, the crowns and the ice from the live settings, in that order.
    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let still = self.still(s, &g, c);
        let handover = self.handover(s, c);
        let alive = 1.0 - still;
        // The water's clock stops at the lock; the ice keeps running on the cast's age.
        self.water_now = if self.locked { self.lock_at } else { c.age };

        // The lane.
        let centre = c.point_at(0.5).with_y(s.pool_height);
        self.pool.set_placement(centre, c.direction, Vec3::Y);
        self.anchor = centre;
        self.axis_x = c.direction.normalize_or_zero();
        self.axis_z = Vec3::Y.cross(self.axis_x).normalize_or_zero();
        let half_x = (c.length * s.lane_length * 0.5).max(0.05);
        let half_z = s.lane_width.max(0.05);

        let liquid = LiquidParams {
            size_x: half_x * 2.0,
            size_z: half_z * 2.0,
            fill: 1.0,
            round: s.round,
            edge_soft: s.edge_soft,
            edge_noise: s.edge_noise,
            edge_scale: s.edge_scale,
            seed: self.seed,
            opacity: lerp(s.pool_opacity, s.locked_opacity, handover) * g.opacity,
            contact_fade: s.contact_fade,

            // The swell dies before the lock, not on it.
            wave_amp_a: s.wave_amp_a * alive,
            wave_amp_b: s.wave_amp_b * alive,
            wave_amp_c: s.wave_amp_c * alive,
            wave_amp_d: s.wave_amp_d * alive,
            wave_length_a: s.wave_length_a,
            wave_length_b: s.wave_length_b,
            wave_length_c: s.wave_length_c,
            wave_length_d: s.wave_length_d,
            wave_speed_a: s.wave_speed_a,
            wave_speed_b: s.wave_speed_b,
            wave_speed_c: s.wave_speed_c,
            wave_speed_d: s.wave_speed_d,
            wave_angle_a: s.wave_angle_a,
            wave_angle_b: s.wave_angle_b,
            wave_angle_c: s.wave_angle_c,
            wave_angle_d: s.wave_angle_d,
            steepness: s.steepness,

            chop: s.chop * alive,
            chop_scale: s.chop_scale * g.noise_frequency,
            chop_speed: s.chop_speed * g.noise_speed,
            detail: s.detail * alive,
            detail_scale: s.detail_scale * g.noise_frequency,
            detail_speed: s.detail_speed * g.noise_speed,

            // The crowns aren't faded by the lock: they are the shape the ice claims.
            ripple_amp: s.ripple_amp,
            ripple_speed: s.ripple_speed,
            ripple_length: s.ripple_length,
            ripple_width: s.ripple_width,
            ripple_decay: s.ripple_decay,
            ripple_spread: s.ripple_spread,

            flow_angle: s.flow_angle,
            flow_speed: s.flow_speed * alive,
            flow_radial: s.flow_radial * alive,
            flow_radial_fall: s.flow_radial_fall,
            flow_eddy: s.flow_eddy * alive,
            flow_eddy_scale: s.flow_eddy_scale * g.noise_frequency,
            flow_eddy_speed: s.flow_eddy_speed * g.noise_speed,
            flow_gravity: s.flow_gravity,

            foam: s.foam * (1.0 - handover),
            foam_scale: s.foam_scale * g.noise_frequency,
            foam_sharp: s.foam_sharp,
            foam_crest: s.foam_crest,
            foam_speed: s.foam_speed,

            // The lava terms the module ships on: brine has no skin, isn't self-lit and has no
            // glowing seams.
            crust: 0.0,
            emissive: 0.0,
            seam_glow: 0.0,
            melt_glow: 0.0,

            pool_depth: s.pool_depth,
            depth_tint: s.depth_tint,
            translucency: s.translucency,
            ambient: s.ambient,
            specular: s.specular,
            shininess: s.shininess,
            fresnel: s.fresnel * g.fresnel,
            env_intensity: s.env_intensity,
            sky_intensity: s.sky_intensity,
            glow: s.pool_glow * g.glow,
            normal_eps: s.normal_eps,

            color_deep: s.color_deep,
            color_shallow: s.color_shallow,
            color_foam: s.color_foam,
            color_spec: s.color_spec,
            color_sky: s.color_sky,
            ..default()
        };
        self.write_crowns(s, c, half_x, half_z);
        self.pool.update(fx, self.water_now, &liquid);
        self.pool.set_visible(fx, liquid.opacity > 0.002);

        // The ice.
        self.sync_ice(s, c, fx);

        // The particle systems.
        let spray = fx.particles.sys(self.spray);
        spray.set_gradient(s.color_spray_a, s.color_spray_b, s.color_spray_c, Some(s.color_spray_d));
        spray.u.gravity = Vec3::new(0.0, s.spray_gravity, 0.0);
        spray.u.size_scale = s.spray_size * g.particle_size * 7.0;
        spray.u.life_scale = s.spray_lifetime * 0.5 * g.particle_lifetime;
        spray.u.speed_scale = g.particle_speed;
        spray.u.opacity = g.opacity;
        spray.u.glow = s.pool_glow * 0.7 * g.glow;
        spray.u.turbulence = s.spray_turbulence * g.turbulence;

        let frost = fx.particles.sys(self.frost);
        frost.set_gradient(s.color_frost_a, s.color_frost_b, s.color_frost_c, Some(s.color_frost_d));
        frost.u.gravity = Vec3::new(0.0, s.frost_rise, 0.0);
        frost.u.size_scale = s.frost_size * g.particle_size * 7.0;
        frost.u.life_scale = s.frost_lifetime * 0.5 * g.particle_lifetime;
        frost.u.speed_scale = g.particle_speed;
        frost.u.opacity = g.opacity;
        frost.u.glow = s.ice_glow * 0.8 * g.glow;
        frost.u.turbulence = s.frost_turbulence * g.turbulence;

        let shards = fx.particles.sys(self.shards);
        shards.set_gradient(s.color_shard_a, s.color_shard_b, s.color_shard_c, Some(s.color_shard_d));
        shards.u.gravity = Vec3::new(0.0, s.shard_gravity, 0.0);
        shards.u.size_scale = s.shard_size * g.particle_size * 7.0;
        shards.u.life_scale = s.shard_lifetime * 0.5 * g.particle_lifetime;
        shards.u.speed_scale = g.particle_speed;
        shards.u.opacity = g.opacity;

        // The light, riding the lane.
        c.position = c.point_at(if c.phase == CastPhase::Travel { c.u } else { 0.6 }).with_y(s.pool_height + s.light_height);
    }

    /// The field of ice, every finger taking the height the water has under it.
    fn sync_ice(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let p = GrowthParams {
            layout: GrowthLayout::Line,
            // Ice arrives where the water already was: it doesn't push out of the floor.
            emerge: GrowthEmerge::Scale,
            origin: c.origin,
            direction: c.direction,
            side: c.side,
            length: c.length,
            // Pinned: the height ramp is neutral so the height roll alone carries the water.
            height_near: 1.0,
            height: 1.0,
            height_curve: 1.0,
            height_jitter: 1.0,
            crown: 0.0,
            peak: 1.0,
            rubble: 0.0,
            randomness: 1.0,

            width_near: s.lane_width * s.blade_spread_near,
            width: s.lane_width * s.blade_spread,
            width_curve: 1.0,
            clumping: s.blade_clumping,
            front_bias: s.blade_front_bias,
            // The global randomness is folded into the jitters here (see the module comment).
            scatter: s.blade_scatter * g.randomness,
            min_height: s.ice_floor,
            radius_near: s.blade_radius,
            radius2: s.blade_radius_tip,
            radius_curve: s.blade_radius_curve,
            radius_jitter: s.blade_radius_jitter * g.randomness,
            min_radius: 0.004,
            lean: s.blade_lean,
            lean_jitter: s.blade_lean_jitter * g.randomness,
            lean_ramp: s.blade_lean_ramp,
            lean_forward: Some(s.blade_lean_forward),
            lean_outward: s.blade_lean_outward,
            twist: s.blade_twist,
            tilt: s.blade_tilt * g.randomness,
            base_height: s.pool_height,
            base_jitter: 0.0,
            rise_time: s.rise_time,
            rise_overshoot: s.rise_overshoot,
            settle: s.settle,
            spring_rate: s.spring_rate,
            birth_scale: s.birth_scale,
            birth_fade: s.birth_fade,
            emerge_sink: 0.0,
            sink_depth: s.sink_depth,
            ..GrowthParams::default()
        };

        self.ice.sync_geometry(&crown_shape(s));

        // The glaze front: nothing is set off before the lock.
        if self.locked {
            self.ice.trigger_up_to(c.age, self.glaze(s, c), s.glaze_stagger, s.blade_front_bias, false);
        }

        // The handover: every finger takes the height the water has at its footprint on the
        // frozen frame, worked out every frame from the live settings.
        for i in 0..self.ice.count() {
            let position = self.ice.position_of(i, &p);
            let roll = self.surface_at(s, position) * s.ice_gain - 1.0;
            self.ice.set_height_roll(i, roll);
        }
        brine_ice_uniforms(s, &g, growth_disrupt_uniforms(fx)).set(fx.shapes.get_mut(self.ice.shape()));
        self.ice.update(fx, c.age, &p, Self::melt(s, c));
        for breach in self.ice.take_breaches() {
            self.frost_fx(s, fx, breach.position, breach.radius, breach.height);
        }
        self.live = if self.locked { self.ice.count() } else { 0 };
    }

    /// Crowns punched into the lane as the splash front runs down it.
    fn lay_crowns(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        // A share of the cast, so nothing in metres survives between frames.
        let step = (s.crown_spacing / c.length.max(0.1)).max(0.02);
        while c.u - self.crown_at >= step {
            self.crown_at += step;
            let across = fx.rand_range(-1.0, 1.0) * s.crown_wander;
            let strength = s.crown_strength * (1.0 + fx.rand_range(-1.0, 1.0) * s.crown_jitter);
            let record = self.push_crown(c, saturate(self.crown_at), across, strength);
            let at = Self::crown_world(s, c, &record);
            self.spray_burst(s, fx, at, s.spray_per_crown, 1.0);
        }
    }

    /// A handful of droplets thrown out of one crown: wide and shallow.
    fn spray_burst(&self, s: &Settings, fx: &mut Fx, point: Vec3, count: f32, scale: f32) {
        let total = (count * fx.g.particle_count).round();
        if total <= 0.0 {
            return;
        }
        fx.emit(self.spray, total as usize, Emit { position: point, radius: s.ripple_width * 0.6, direction: Some(Vec3::Y), speed: s.spray_speed * scale, speed_variance: 0.85, spread: 0.95, size: s.spray_size, size_variance: 0.7, life: s.spray_lifetime, life_variance: 0.5, spin: 0.0, ..default() });
    }

    /// The continuous shed off the standing water.
    fn lane_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let gate = 1.0 - self.handover(s, c);
        let count = (self.spray_emitter.tick(dt, s.spray_rate * gate, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        // On the drawn part of the lane.
        let reach = if c.phase == CastPhase::Travel { c.u.max(0.05) } else { 1.0 };
        let along = fx.rand() * reach;
        let across = fx.rand_range(-1.0, 1.0) * s.lane_width * 0.85;
        let position = (c.point_at(along) + c.side * across).with_y(s.pool_height);
        fx.emit(self.spray, count, Emit { position, radius: s.lane_width * 0.3, direction: Some(Vec3::Y), speed: s.spray_speed * 0.6, speed_variance: 0.8, spread: 0.9, size: s.spray_size * 0.8, size_variance: 0.7, life: s.spray_lifetime, life_variance: 0.5, spin: 0.0, ..default() });
    }

    /// One finger has locked (the field's breach): the cold coming out of it.
    fn frost_fx(&self, s: &Settings, fx: &mut Fx, position: Vec3, radius: f32, height: f32) {
        let count = (s.frost_per_blade * fx.g.particle_count).round();
        if count <= 0.0 {
            return;
        }
        let at = position + Vec3::Y * (height * 0.6);
        fx.emit(self.frost, count as usize, Emit { position: at, radius: radius * 2.5, direction: Some(Vec3::Y), speed: s.frost_speed, speed_variance: 0.9, spread: 1.0, size: s.frost_size, size_variance: 0.6, life: s.frost_lifetime, life_variance: 0.5, spin: 0.0, ..default() });
    }

    /// Chips coming off the ice as it goes back to water.
    fn melt_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let gate = Self::melt(s, c);
        if gate <= 0.0 {
            return;
        }
        let count = (self.shard_emitter.tick(dt, s.shard_rate * gate, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let along = fx.rand();
        let across = fx.rand_range(-1.0, 1.0) * s.lane_width * s.blade_spread;
        let position = (c.point_at(along) + c.side * across).with_y(s.pool_height + s.ripple_amp * 0.5);
        fx.emit(self.shards, count, Emit { position, radius: s.lane_width * 0.4, direction: Some(Vec3::Y), speed: s.shard_speed, speed_variance: 0.8, spread: 0.85, size: s.shard_size, size_variance: 0.7, life: s.shard_lifetime, life_variance: 0.5, spin: 7.0, ..default() });
    }

    /// The lock: the frame the brine stops being water. All it keeps is a timestamp.
    fn lock(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.locked = true;
        self.lock_at = c.age;

        let centre = c.point_at(0.5).with_y(s.pool_height);
        fx.burst(
            BurstMode::Frost,
            centre,
            BurstOptions {
                radius: s.burst_size * 0.3,
                end_radius: s.burst_size * 1.6 * g.explosion_intensity,
                life: 0.75,
                intensity: s.burst_intensity * 0.8,
                opacity: 0.7,
                fresnel: 2.0,
                displace: 0.35,
                squash: 0.45,
                color_a: Some(s.color_lock_flash),
                color_b: Some(s.color_ice),
                color_c: Some(s.color_seam),
                ..default()
            },
        );

        // Rime creeping out from under the frozen lane.
        let marks = s.brine_marks.round().max(0.0) as usize;
        for i in 0..marks {
            let across = fx.rand_range(-1.0, 1.0) * s.lane_width;
            let pos = c.point_at(saturate((i as f32 + 0.5) / marks.max(1) as f32)) + c.side * across;
            let radius = s.brine_radius * fx.rand_range(1.0, 1.8);
            fx.decal(DecalType::Frost, pos, DecalOptions { radius, life: s.brine_life * 1.4, intensity: s.brine_intensity * 1.3, color_a: Some(s.color_ice), color_b: Some(s.color_seam), height: 0.014, ..default() });
        }

        fx.shake(s.lock_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_lock_flash, s.lock_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.1 * g.explosion_intensity;
    }
}

impl Ability for Brinelock {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // The brine: a heightfield is a solid, so a crown hides the lane behind it.
        let pool = LiquidSurface::new(fx, LiquidOptions { segments: LANE_SEGMENTS, mode: LiquidMode::Pool, depth_write: true, double_side: true, render_order: 3.0, name: "brinelock.lane".into() });

        // The ice: it takes the stage's shadows and throws none (natively one switch: both off).
        let mut file = Settings::default();
        if let Ok(table) = include_str!("../../../../assets/spells/brinelock.spell.toml").parse::<toml::Table>()
            && let Some(t) = table.get("settings").and_then(|t| t.as_table())
        {
            crate::settings::SpellSettings::apply(&mut file, t);
        }
        let ice = GrowthField::new(fx, GrowthOptions { variants: BLADE_VARIANTS, capacity: MAX_BLADES, render_order: 2.0, cast_shadow: false, receive_shadow: false, ..GrowthOptions::new(Box::new(crown_finger_geometry), brine_ice_shape(), &crown_shape(&file)) });

        // The brine in the air while the lane is live.
        let spray = fx.particles.get("brinelock.spray", ParticleOptions { capacity: 3000, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(spray).u;
        u.drag = 1.5;
        u.end_size = 0.3;
        u.size_in = 0.05;
        u.fade_in = 0.05;
        u.fade_out = 0.45;

        // What comes off a finger the instant it locks: slow, rising, hanging.
        let frost = fx.particles.get("brinelock.frost", ParticleOptions { capacity: 2200, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(frost).u;
        u.drag = 2.2;
        u.end_size = 0.5;
        u.size_in = 0.08;
        u.fade_in = 0.14;
        u.fade_out = 0.5;

        // Chips off the melting ice: lit and solid against the glow.
        let shards = fx.particles.get("brinelock.shards", ParticleOptions { capacity: 1400, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(shards).u;
        u.drag = 0.4;
        u.end_size = 0.55;
        u.fade_out = 0.6;

        Brinelock {
            pool,
            ice,
            spray,
            frost,
            shards,
            spray_emitter: RateEmitter::default(),
            shard_emitter: RateEmitter::default(),
            crowns: [Crown { born: -1.0, ..default() }; CROWN_SLOTS],
            crown_param: [Vec2::ZERO; CROWN_SLOTS],
            next_crown: 0,
            seed: 0.0,
            lock_at: -1.0,
            locked: false,
            crown_at: 0.0,
            live: 0,
            water_now: 0.0,
            anchor: Vec3::ZERO,
            axis_x: Vec3::X,
            axis_z: Vec3::Z,
        }
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    /// The lane rings, locks and stands, all inside the impact.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.1)
    }

    /// The melt.
    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.1)
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.spray_emitter.reset();
        self.shard_emitter.reset();

        self.seed = fx.rand() * 100.0;
        self.lock_at = -1.0;
        self.locked = false;
        self.crown_at = 0.0;
        self.live = 0;
        self.water_now = 0.0;
        self.next_crown = 0;
        self.crowns = [Crown { born: -1.0, ..default() }; CROWN_SLOTS];

        self.pool.reset(fx);
        self.pool.set_visible(fx, true);
        self.ice.clear(fx);
        // The dice are rolled once, here: the fingers stand where the cast put them and only
        // their heights answer to the water.
        self.ice.plant(fx, MAX_BLADES.min(s.blades.round().max(1.0) as usize), 0.0);
        // One crown at the caster's feet, so the first frame already has water in the air.
        self.push_crown(c, 0.0, 0.0, s.crown_strength * 0.7);
        self.sync(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.lay_crowns(s, c, fx);
        self.sync(s, c, fx);
        self.lane_fx(s, c, fx, dt);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        // The big one, at the far end, dead centre.
        let record = self.push_crown(c, 1.0, 0.0, s.crown_strength * s.impact_crown);
        let at = Self::crown_world(s, c, &record);

        // The sheet of spray thrown off it.
        fx.burst(
            BurstMode::Water,
            at,
            BurstOptions {
                radius: s.burst_size * 0.25,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.6,
                intensity: s.burst_intensity,
                opacity: 0.85,
                fresnel: 1.8,
                displace: 0.55,
                squash: 0.7,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        // The ring across the floor.
        fx.decal(DecalType::Shockwave, c.point_at(1.0), DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.55, width: 0.06, intensity: 1.0, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        // Brine thrown outside the waterline: spaced along the lane with a jittered offset,
        // alternating sides.
        let marks = s.brine_marks.round().max(0.0) as usize;
        let mut last = at;
        for i in 0..marks {
            let along = (i as f32 + fx.rand_range(-0.35, 0.35)) / marks.max(1) as f32;
            let out = fx.rand_range(1.0, 1.9) * s.lane_width * if i % 2 == 0 { 1.0 } else { -1.0 };
            let pos = c.point_at(saturate(along)) + c.side * out;
            let radius = s.brine_radius * fx.rand_range(0.7, 1.3);
            fx.decal(DecalType::Foam, pos, DecalOptions { radius, life: s.brine_life, intensity: s.brine_intensity, color_a: Some(s.color_brine), color_b: Some(s.color_brine_edge), height: 0.012, ..default() });
            last = pos;
        }
        // (The reference throws this from wherever its scratch point was left: the last stain,
        // or the big crown when there are none.)
        self.spray_burst(s, fx, last, s.spray_per_crown * 3.0, 1.6);

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.7 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        if !self.locked && Self::lock_elapsed(s, &fx.g, c) >= s.lock_delay {
            self.lock(s, c, fx);
        }
        self.sync(s, c, fx);
        self.lane_fx(s, c, fx, dt);
        self.melt_fx(s, c, fx, dt);
        // The lane rumbles while it is water and goes quiet the instant it locks.
        if !self.locked && t <= 1.0 {
            fx.rumble(s.rumble * fx.g.camera_shake, dt);
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 0;
        self.locked = false;
        self.lock_at = -1.0;
        self.crown_at = 0.0;
        self.ice.clear(fx);
        self.pool.reset(fx);
        self.pool.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Brinelock>("brinelock");
}
