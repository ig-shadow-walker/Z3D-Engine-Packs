//! Rimewalker: a corridor of sheet ice that peels up off the floor (the reference's
//! `RimeAbility`). Plates a few centimetres thick glaze the floor behind a freezing front, lock,
//! then lift their downwind edge and roll it back like paper curling off a hot pan, each on its
//! own clock, so the corridor peels in a wave. A pool of glaze freezes out where the front
//! grounds; after the hold the curls snap off and a sublimation front runs the corridor from the
//! caster's end, taking the ice with it.
//!
//! The roll is in the plates' shader (materials/sheet_ice), clocked off the growth field's birth
//! flash, whose fade the spell sets to the curl time.

use std::f32::consts::{PI, TAU};

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::geometry::flat_mesh;
use crate::materials::sheet_ice::{SheetIceCast, sheet_ice_shape, sheet_ice_uniforms};
use crate::math::{hash11, lerp, saturate};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry};
use crate::settings::{Rime as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::growth_field::{Breach, GrowthEmerge, GrowthField, GrowthGeometry, GrowthLayout, GrowthOptions, GrowthParams};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::shatter_field::{ShatterField, ShatterLayout, ShatterLook, ShatterOptions, ShatterParams};

/// The most plates in one corridor.
const MAX_PLATES: usize = 216;
/// Distinct plan outlines.
const PLATE_VARIANTS: usize = 3;
/// Distinct silhouettes for the snapped-off curls.
const CURL_VARIANTS: usize = 2;
/// How many points along the corridor one snap's fragments are split between (one burst puts a
/// whole batch in one place).
const SNAP_BATCHES: usize = 10;

/// The reference's first plate: facets, rings, rim jitter, buckle, thickness (a ratio).
const PLATE_SHAPE: [f32; 5] = [11.0, 8.0, 0.34, 0.055, 0.04];

/// The plate's shape numbers. The thickness goes in as a ratio of the plate's height scale, so
/// the sheet comes out `thickness` metres thick however tall the peel is set.
fn plate_shape(s: &Settings) -> [f32; 5] {
    [s.facets, s.rings, s.rim_jitter, s.buckle, s.thickness / s.plate_height.max(0.02)]
}

/// One plate of sheet ice, flat, on a growth field's unit shape: an irregular disc of `facets`
/// sides cut into `rings` bands (the resolution of the shader's roll), extruded to `thickness`
/// and gently buckled. Shaded flat. `shape`: facets, rings, rim jitter, buckle, thickness.
fn ice_plate_geometry(variant: usize, shape: &[f32]) -> GrowthGeometry {
    let seed = 3.1 + variant as f32 * 17.3;
    let sides = shape[0].round().clamp(5.0, 24.0) as usize;
    let rings = shape[1].round().clamp(2.0, 20.0) as usize;
    let rim = shape[2].clamp(0.0, 0.95);
    let buckle = shape[3];
    let thickness = shape[4].max(1e-4);

    // One radius a bearing, shared by every ring, so the edges run on from the centre out.
    let outline: Vec<f32> = (0..sides).map(|i| 0.5 * (1.0 - rim * hash11(seed * 3.1 + i as f32 * 7.7))).collect();

    // Smooth, and zero at the centre so the plate sits down.
    let lift = |x: f32, z: f32, radial: f32| buckle * (x * 6.1 + seed * 2.3).sin() * (z * 5.3 - seed * 1.7).cos() * radial;

    let mut bottom: Vec<Vec<Vec3>> = Vec::with_capacity(rings);
    let mut top: Vec<Vec<Vec3>> = Vec::with_capacity(rings);
    for r in 0..rings {
        let radial = 0.12 + 0.88 * (r as f32 / (rings - 1) as f32);
        let mut ring_bottom = Vec::with_capacity(sides);
        let mut ring_top = Vec::with_capacity(sides);
        for (i, &edge) in outline.iter().enumerate() {
            let angle = (i as f32 / sides as f32) * TAU;
            let radius = edge * radial;
            let (x, z) = (angle.cos() * radius, angle.sin() * radius);
            let y = lift(x, z, radial);
            ring_bottom.push(Vec3::new(x, y, z));
            ring_top.push(Vec3::new(x, y + thickness, z));
        }
        bottom.push(ring_bottom);
        top.push(ring_top);
    }

    let centre_bottom = Vec3::ZERO;
    let centre_top = Vec3::new(0.0, thickness, 0.0);
    // The reference's triangles, in a different order: the underside, then the cut edge, then
    // the top. three.js draws a see-through two-sided mesh in two passes (the faces turned away
    // first); one pass in this order gives the same layering where a plate lies flat, and stops
    // a rolled plate's bands from covering each other in turn (stripes).
    let mut under = Vec::new();
    let mut edge = Vec::new();
    let mut over = Vec::new();
    for i in 0..sides {
        let j = (i + 1) % sides;
        // The middle of both faces; the top face comes out +Y.
        over.extend_from_slice(&[centre_top, top[0][j], top[0][i]]);
        under.extend_from_slice(&[centre_bottom, bottom[0][i], bottom[0][j]]);
        for r in 0..rings - 1 {
            over.extend_from_slice(&[top[r][i], top[r][j], top[r + 1][i]]);
            over.extend_from_slice(&[top[r][j], top[r + 1][j], top[r + 1][i]]);
            under.extend_from_slice(&[bottom[r][j], bottom[r][i], bottom[r + 1][i]]);
            under.extend_from_slice(&[bottom[r][j], bottom[r + 1][i], bottom[r + 1][j]]);
        }
        // The cut edge: what makes the ice read as thin when it stands up on its hinge.
        let outer = rings - 1;
        edge.extend_from_slice(&[top[outer][i], top[outer][j], bottom[outer][j]]);
        edge.extend_from_slice(&[top[outer][i], bottom[outer][j], bottom[outer][i]]);
    }
    let mut positions = under;
    positions.extend(edge);
    positions.extend(over);
    GrowthGeometry::from_triangles(positions)
}

/// One curl that snapped off: a strip of ice bent through most of a half-turn, inside a unit
/// sphere and centred on its own origin (the tumble turns about it).
fn curl_fragment_mesh(variant: usize) -> Mesh {
    let seed = 5.7 + variant as f32 * 13.1;
    let segments = 6;
    let arc = 1.4 + hash11(seed) * 1.6;
    let radius = 0.42;
    let half_width = 0.11 + hash11(seed * 2.3) * 0.13;
    let y_mid = radius * ((arc * 0.5).cos() + 1.0) * 0.5;

    let point = |s: usize, side: f32| {
        let k = s as f32 / segments as f32;
        let bend = (k - 0.5) * arc;
        let w = half_width * (0.45 + 0.55 * (PI * k).sin());
        Vec3::new(radius * bend.sin(), radius * bend.cos() - y_mid, w * side)
    };

    let mut triangles = Vec::with_capacity(segments * 6);
    for s in 0..segments {
        let (q0, q1, q2, q3) = (point(s, -1.0), point(s, 1.0), point(s + 1, 1.0), point(s + 1, -1.0));
        triangles.extend_from_slice(&[q0, q1, q2, q0, q2, q3]);
    }
    flat_mesh(&triangles)
}

pub struct Rime {
    plates: GrowthField,
    glaze: GroundField,
    curls: ShatterField,
    mist: ParticleId,
    glints: ParticleId,
    chips: ParticleId,
    mist_emitter: RateEmitter,
    glint_emitter: RateEmitter,
    /// Re-rolled each cast so two corridors don't freeze in the same pattern.
    seed: f32,
    /// The age the glaze pool started freezing out, or -1.
    pool_time: f32,
    snapped: bool,
    /// The settings' light pulse and its speed, for `light_shimmer`.
    light_pulse: f32,
    light_pulse_speed: f32,
}

impl Rime {
    /// Footprint, silhouette and eruption of the plates. The reference hands the field a partial
    /// set; the rest are the field's own fallbacks.
    fn fill_growth(s: &Settings, g: &SpellbookSettings, c: &CastCtx) -> GrowthParams {
        GrowthParams {
            layout: GrowthLayout::Line,
            emerge: GrowthEmerge::Scale,
            origin: c.origin,
            direction: c.direction,
            side: c.side,
            length: c.length,
            // Sheets are all one thickness, and it rides the height scale: the variety is in the
            // footprint only.
            height_jitter: 0.0,
            lean: 0.0,
            base_height: 0.0,
            width_near: s.width_near,
            width: s.width,
            width_curve: s.width_curve,
            front_bias: s.front_bias,
            clumping: s.clumping,
            scatter: s.scatter,
            cluster_radius: s.cluster_radius,
            height_near: s.plate_height,
            height: s.plate_height_far,
            height_curve: s.height_curve,
            crown: s.crown,
            crown_power: s.crown_power,
            radius_near: s.plate_radius,
            radius2: s.plate_radius_far,
            radius_curve: s.radius_curve,
            radius_jitter: s.radius_jitter,
            tilt: s.tilt,
            twist: s.twist,
            rise_time: s.rise_time,
            rise_overshoot: s.rise_overshoot,
            settle: s.settle,
            spring_rate: s.spring_rate,
            birth_scale: s.birth_scale,
            // The birth flash is the curl clock.
            birth_fade: s.curl_time.max(0.05),
            randomness: g.randomness,
            ..GrowthParams::default()
        }
    }

    /// The glaze pool where the front grounds out. The quad is yawed onto the cast, so in its
    /// own frame downrange is +Z and its plates lift the same way the corridor's do.
    fn fill_ground(&self, s: &Settings, g: &SpellbookSettings, c: &CastCtx, grow: f32, recede: f32, fade: f32) -> GroundParams {
        GroundParams {
            centre: Some(c.point_at(1.0)),
            yaw: c.direction.x.atan2(c.direction.z),
            height: s.pool_height,
            radius: s.pool_radius,
            seed: self.seed,
            grow,
            recede,
            fade,
            edge: s.pool_edge,
            ragged: s.pool_ragged,
            ragged_scale: s.pool_ragged_scale,
            warp: s.pool_warp,
            relief: s.pool_relief,
            normal_step: s.pool_normal_step,
            ambient: s.pool_ambient,
            wrap: s.pool_wrap,
            specular: s.pool_specular,
            gloss: s.pool_gloss,
            parallax: s.pool_parallax,
            cell: s.pool_cell,
            cell_jitter: s.pool_cell_jitter,
            seam: s.pool_seam,
            thickness: s.pool_thickness,
            lift: s.pool_lift,
            detail: s.pool_detail,
            wind_angle: 0.0,
            additive: false,
            emissive: s.pool_emissive,
            opacity: s.pool_opacity,
            depth_fade: s.pool_depth_fade,
            color_base: s.color_pool_base,
            color_edge: s.color_pool_edge,
            color_glow: s.color_pool_glow,
            color_deep: s.color_pool_deep,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        }
    }

    /// The flight of one snapped-off curl.
    fn fill_shatter(s: &Settings, g: &SpellbookSettings, c: &CastCtx) -> ShatterParams {
        ShatterParams {
            layout: ShatterLayout::Line,
            origin: Some(c.origin),
            direction: Some(c.direction),
            side: Some(c.side),
            length: c.length,
            width: s.width,
            spawn_radius: s.shard_spawn_radius,
            spawn_height: s.shard_spawn_height,
            speed: s.shard_speed,
            speed_jitter: s.shard_speed_jitter,
            spread: s.shard_spread,
            up_bias: s.shard_up_bias,
            gravity: s.shard_gravity,
            drag: s.shard_drag,
            size: s.shard_size,
            size_jitter: s.shard_size_jitter,
            shrink: s.shard_shrink,
            shrink_power: s.shard_shrink_power,
            spin: s.shard_spin,
            spin_jitter: s.shard_spin_jitter,
            lifetime: s.shard_lifetime,
            floor: s.shard_floor,
            floor_spin: s.shard_floor_spin,
            randomness: g.randomness,
            ..default()
        }
    }

    /// Colours and shading of the fragments.
    fn fill_look(s: &Settings, g: &SpellbookSettings) -> ShatterLook {
        ShatterLook {
            color_a: Some(s.color_shard_a),
            color_b: Some(s.color_shard_b),
            color_edge: Some(s.color_shard_edge),
            opacity: s.shard_opacity * g.opacity,
            glow: s.shard_glow * g.glow,
            rim: s.shard_rim,
            rim_power: s.shard_rim_power,
            shade: s.shard_shade,
            ambient: s.shard_ambient,
            fade_start: s.shard_fade_start,
            soft: s.shard_soft,
            ..default()
        }
    }

    /// How far the sublimation front has run, in metres downrange of the caster: well below the
    /// corridor until the snap, then from just behind the caster to just past the target.
    fn sublime_front(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return -1e4;
        }
        let k = saturate((c.fade_time - s.snap_delay) / s.sublime_time.max(0.05));
        lerp(-s.sublime_edge, c.length + s.sublime_edge * 2.0, k)
    }

    /// 0..1: how far the glaze pool has frozen out.
    fn pool_growth(&self, s: &Settings, c: &CastCtx) -> f32 {
        if self.pool_time < 0.0 {
            return 0.0;
        }
        saturate((c.age - self.pool_time) / s.pool_grow.max(0.05))
    }

    /// 0..1: how far the pool has been eaten back. It goes last, and from its rim.
    fn pool_recede(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        let k = saturate((c.fade_time - s.snap_delay) / s.sublime_time.max(0.05));
        let hold = s.pool_hold.min(0.98);
        saturate((k - hold) / (1.0 - hold))
    }

    /// The live settings into the sheet material, the fragments and the particles.
    fn sync_uniforms(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.light_pulse = s.light_pulse;
        self.light_pulse_speed = s.light_pulse_speed;

        let cast = SheetIceCast { direction: c.direction, origin: c.origin, sublime_front: Self::sublime_front(s, c) };
        sheet_ice_uniforms(s, g, &cast).set(fx.shapes.get_mut(self.plates.shape()));

        self.curls.sync(&Self::fill_look(s, g));

        let mist = fx.particles.sys(self.mist);
        mist.set_gradient(s.color_mist_a, s.color_mist_b, s.color_mist_c, Some(s.color_mist_d));
        mist.u.gravity = Vec3::new(0.0, s.mist_rise, 0.0);
        mist.u.size_scale = s.mist_size * g.particle_size;
        mist.u.life_scale = s.mist_lifetime * 0.5 * g.particle_lifetime;
        mist.u.speed_scale = s.mist_speed * g.particle_speed;
        mist.u.opacity = s.mist_opacity * g.opacity;
        mist.u.turbulence = 0.35 * g.turbulence;

        let glints = fx.particles.sys(self.glints);
        glints.set_gradient(s.color_glint_a, s.color_glint_b, s.color_glint_c, Some(s.color_glint_d));
        glints.u.gravity = Vec3::new(0.0, s.glint_rise, 0.0);
        glints.u.size_scale = s.glint_size * g.particle_size * 7.0;
        glints.u.life_scale = s.glint_lifetime * 0.5 * g.particle_lifetime;
        glints.u.speed_scale = s.glint_speed * g.particle_speed;
        glints.u.opacity = g.opacity;
        glints.u.glow = 0.9 * g.glow;
        glints.u.turbulence = s.glint_turbulence * g.turbulence;

        let chips = fx.particles.sys(self.chips);
        chips.set_gradient(s.color_chip_a, s.color_chip_b, s.color_chip_c, Some(s.color_chip_d));
        chips.u.gravity = Vec3::new(0.0, s.chip_gravity, 0.0);
        chips.u.size_scale = s.chip_size * g.particle_size * 7.0;
        chips.u.life_scale = s.chip_lifetime * 0.5 * g.particle_lifetime;
        chips.u.speed_scale = g.particle_speed;
        chips.u.opacity = g.opacity;
    }

    /// The plates, the glaze and the fragments against the live settings.
    fn sync_fields(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, grow: f32, recede: f32, fade: f32) {
        let g = fx.g;
        self.plates.sync_geometry(&plate_shape(s));
        self.plates.update(fx, c.age, &Self::fill_growth(s, g, c), 0.0);
        for breach in self.plates.take_breaches() {
            self.lock_fx(s, c, fx, &breach);
        }
        let ground = self.fill_ground(s, g, c, grow, recede, fade);
        self.glaze.update(fx, &ground);
        self.curls.update(fx, c.age, &Self::fill_shatter(s, g, c));
    }

    /// A breath of frost at the caster's hand as the front leaves it.
    fn muzzle_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let pos = (c.origin + c.direction * 0.5).with_y(0.4);
        fx.burst(
            BurstMode::Frost,
            pos,
            BurstOptions { radius: s.burst_size * 0.15, end_radius: s.burst_size * 0.55 * g.explosion_intensity, life: 0.5, intensity: s.burst_intensity * 0.7, opacity: 0.8, fresnel: 1.4, displace: 0.4, squash: 0.7, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    /// Chips knocked loose where one plate locks onto the stone.
    fn lock_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, breach: &Breach) {
        let g = fx.g;
        fx.emit(
            self.chips,
            (s.breach_chips * g.particle_count).round() as usize,
            Emit {
                position: breach.position.with_y(0.05),
                radius: breach.radius * 0.5,
                direction: Some((c.direction * 0.45).with_y(1.0).normalize()),
                speed: s.chip_speed,
                speed_variance: 0.75,
                spread: 0.85,
                size: 0.09,
                size_variance: 0.7,
                life: s.chip_lifetime,
                life_variance: 0.5,
                spin: 8.0,
                ..default()
            },
        );
    }

    /// Vapour off the freezing front and crystals hanging over the corridor. `scale` thins it
    /// once the corridor is only standing.
    fn corridor_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let travelling = c.phase == CastPhase::Travel;
        let reach = if travelling { c.u.max(0.03) } else { 1.0 };

        let mist_count = (self.mist_emitter.tick(dt, s.mist_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mist_count > 0 {
            // Off the front while it runs, off the whole corridor once it has landed.
            let at = if travelling { reach } else { fx.rand() * reach };
            fx.emit(
                self.mist,
                mist_count,
                Emit {
                    position: c.point_at(at).with_y(0.14),
                    radius: lerp(s.width_near, s.width, at) * 1.2,
                    direction: Some(Vec3::Y),
                    speed: s.mist_speed,
                    speed_variance: 0.7,
                    spread: 1.0,
                    size: 0.8,
                    size_variance: 0.5,
                    life: s.mist_lifetime,
                    life_variance: 0.4,
                    spin: 0.4,
                    ..default()
                },
            );
        }

        let glint_count = (self.glint_emitter.tick(dt, s.glint_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if glint_count > 0 {
            let at = fx.rand() * reach;
            fx.emit(
                self.glints,
                glint_count,
                Emit {
                    position: c.point_at(at).with_y(0.35),
                    radius: lerp(s.width_near, s.width, at),
                    direction: Some(Vec3::Y),
                    speed: s.glint_speed,
                    speed_variance: 0.8,
                    spread: 0.9,
                    size: 0.07,
                    size_variance: 0.6,
                    life: s.glint_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }
    }

    /// The curls letting go all at once along the whole corridor, in batches down the line.
    fn snap_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let total = (s.shard_count * g.particle_count).round();
        let per = ((total / SNAP_BATCHES as f32).round() as usize).max(1);
        for batch in 0..SNAP_BATCHES {
            let lateral = fx.rand_range(-0.85, 0.85);
            self.curls.burst(fx, c.age, per, (batch as f32 + 0.5) / SNAP_BATCHES as f32, lateral);
        }
        fx.shake(s.snap_shake * g.explosion_intensity * g.camera_shake);
    }
}

impl Ability for Rime {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // (The first plates are the reference's defaults; `sync_geometry` remakes them from the
        // spell's settings on the first frame.) The roll is in the shader and the engine's shadow
        // pass draws the mesh's own flat vertices, so the plates neither cast nor take shadows.
        let plates = GrowthField::new(fx, GrowthOptions { variants: PLATE_VARIANTS, capacity: MAX_PLATES, render_order: 2.0, cast_shadow: false, receive_shadow: false, ..GrowthOptions::new(Box::new(ice_plate_geometry), sheet_ice_shape(), &PLATE_SHAPE) });
        let glaze = GroundField::new(fx, GroundOptions { mode: GroundMode::Plate, additive: false, name: Some("Rime:glaze".into()), ..default() });
        let curls = ShatterField::new(fx, curl_fragment_mesh, ShatterOptions { variants: CURL_VARIANTS, capacity: 192, render_order: 6.0, name: Some("rime.curls".into()), ..default() });

        // Vapour off the freezing front: not additive, so it occludes.
        let mist = fx.particles.get("rime.mist", ParticleOptions { capacity: 2400, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(mist).u;
        u.drag = 2.1;
        u.end_size = 2.8;
        u.size_in = 0.12;
        u.fade_in = 0.18;
        u.fade_out = 0.3;

        // Ice crystals hanging in the air over the corridor.
        let glints = fx.particles.get("rime.glints", ParticleOptions { capacity: 2000, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(glints).u;
        u.drag = 1.3;
        u.end_size = 0.16;
        u.size_in = 0.05;
        u.fade_in = 0.07;
        u.fade_out = 0.34;

        // Chips knocked loose as a plate locks.
        let chips = fx.particles.get("rime.chips", ParticleOptions { capacity: 1600, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(chips).u;
        u.drag = 0.3;
        u.end_size = 0.7;
        u.fade_out = 0.7;

        Rime {
            plates,
            glaze,
            curls,
            mist,
            glints,
            chips,
            mist_emitter: RateEmitter::default(),
            glint_emitter: RateEmitter::default(),
            seed: 0.0,
            pool_time: -1.0,
            snapped: false,
            light_pulse: 0.0,
            light_pulse_speed: 0.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.plates.count() + self.curls.count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.1)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        (s.snap_delay + s.sublime_time).max(0.1)
    }

    /// Ice breathes: a slow cosine, never a stutter.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - self.light_pulse * (0.5 - 0.5 * (c.age * self.light_pulse_speed * TAU).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mist_emitter.reset();
        self.glint_emitter.reset();
        self.pool_time = -1.0;
        self.snapped = false;
        self.seed = fx.rand() * 100.0;

        self.curls.clear(fx);
        self.plates.plant(fx, MAX_PLATES.min(s.plate_count.round().max(0.0) as usize), s.cluster_share);
        self.glaze.set_visible(fx, true);

        self.sync_uniforms(s, c, fx);
        self.muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync_uniforms(s, c, fx);
        self.plates.trigger_up_to(c.age, c.u, s.lock_stagger, s.front_bias, false);
        let grow = self.pool_growth(s, c);
        self.sync_fields(s, c, fx, grow, 0.0, saturate(grow * 3.0));
        self.corridor_fx(s, c, fx, dt, 1.0);

        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        // Everything still waiting locks now, the terminal ring included.
        self.plates.trigger_up_to(c.age, 1.0, s.lock_stagger, s.front_bias, true);
        self.pool_time = c.age;

        let target = c.point_at(1.0);
        let pos = target.with_y(0.35);

        // The shell of freezing vapour where the front grounded out.
        fx.burst(
            BurstMode::Frost,
            pos,
            BurstOptions { radius: s.burst_size * 0.25, end_radius: s.burst_size * g.explosion_intensity, life: 0.85, intensity: s.burst_intensity, opacity: 0.85, fresnel: 1.4, displace: 0.5, squash: 0.68, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );

        // The ring that snaps outward across the floor.
        fx.decal(DecalType::Shockwave, target, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.7, width: 0.05, intensity: 0.85, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        // Chips and vapour off the landing.
        fx.emit(
            self.chips,
            (40.0 * g.particle_count).round() as usize,
            Emit { position: pos, radius: s.pool_radius * 0.5, direction: Some(Vec3::Y), speed: s.chip_speed * 1.8, speed_variance: 0.8, spread: 0.9, size: 0.13, size_variance: 0.8, life: s.chip_lifetime * 1.3, life_variance: 0.5, spin: 9.0, ..default() },
        );
        fx.emit(
            self.mist,
            (70.0 * g.particle_count).round() as usize,
            Emit { position: pos, radius: s.pool_radius * 0.5, direction: Some(Vec3::Y), speed: s.mist_speed * 2.6, speed_variance: 0.8, spread: 1.0, size: 1.4, size_variance: 0.8, life: s.mist_lifetime * 1.3, life_variance: 0.5, spin: 0.5, ..default() },
        );

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.2 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        if c.phase == CastPhase::Fade && !self.snapped && c.fade_time >= s.snap_delay {
            self.snapped = true;
            self.snap_fx(s, c, fx);
        }

        self.sync_uniforms(s, c, fx);
        let grow = self.pool_growth(s, c);
        let recede = Self::pool_recede(s, c);
        self.sync_fields(s, c, fx, grow, recede, saturate(grow * 3.0));

        // The light rides the front out, sits on the pool through the hold, then walks back
        // down the corridor with the sublimation band.
        let front = Self::sublime_front(s, c);
        if front > 0.0 {
            c.position = c.point_at(saturate(front / c.length.max(0.1))).with_y(0.3);
        }

        // Vapour keeps coming off the standing corridor, and harder as the front eats it.
        let boil = if c.phase == CastPhase::Fade { 1.4 } else { 0.5 };
        let tail = if t <= 1.0 { 1.0 } else { 1.0 - saturate((t - 1.0) * 0.6) };
        self.corridor_fx(s, c, fx, dt, boil * tail);
    }

    fn on_destroy(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.plates.clear(fx);
        self.curls.clear(fx);
        self.pool_time = -1.0;
        self.snapped = false;
        let ground = self.fill_ground(s, fx.g, c, 0.0, 0.0, 0.0);
        self.glaze.update(fx, &ground);
        self.glaze.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Rime>("rime");
}
