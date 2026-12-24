//! Umbral Spears: a line of near-black blades comes up out of the caster's shadow behind a
//! travelling front, a ring of them thrown up around the far end; they stand, then withdraw (the
//! reference's `UmbralSpearsAbility`). Darker than the floor: the blades have no shading but a
//! rim, the haze and chips are not additive, and the band pooled under them shades the floor.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::math::{ease, hash11, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Umbralspears as Settings};
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::growth_field::{Breach, GrowthEmerge, GrowthField, GrowthGeometry, GrowthLayout, GrowthOptions, GrowthParams, growth_disrupt_uniforms};

/// The most spears a cast.
const MAX_SPEARS: usize = 240;

fx_uniforms! {
    pub struct UmbralU {
        color_body: Vec3,
        color_rim: Vec3,
        color_birth: Vec3,
        rim_power: f32,
        rim_inner: f32,
        rim_gain: f32,
        rim_ceiling: f32,
        rim_shadow_bias: f32,
        rim_tip: f32,
        rim_grain: f32,
        rim_grain_scale: f32,
        birth_rim: f32,
        impact_rim: f32,
        disrupt_region: Vec4,
        disrupt_power: Vec4,
        disrupt_shard: Vec4,
    }
}

/// A barbed blade on the unit shape: five rings and an apex, the third ring pushed back out past
/// the shoulder so the outline isn't a cone. `shape`: sides, taper, barb, barb_at, rough, twist.
fn spear_geometry(variant: usize, shape: &[f32]) -> GrowthGeometry {
    let seed = 3.1 + variant as f32 * 27.7;
    let sides = (shape[0].round() as usize).clamp(4, 8);
    let taper = shape[1].clamp(0.02, 0.8);
    let barb = shape[2].clamp(0.2, 2.0);
    let barb_at = shape[3].clamp(0.05, 0.8);
    let rough = shape[4].clamp(0.0, 1.0);
    let twist = shape[5];

    // Rings: floor, shoulder, barb, waist, neck; then the apex.
    let ring_y = [0.0, barb_at * 0.35, barb_at, lerp(barb_at, 1.0, 0.45), lerp(barb_at, 1.0, 0.8)];
    let ring_r = [0.5 * 0.72, 0.5, 0.5 * barb, 0.5 * taper.max(0.03) * 1.6, 0.5 * taper.max(0.03) * 0.55];

    let rings: Vec<Vec<Vec3>> = (0..5)
        .map(|ring| {
            let y = ring_y[ring];
            // Each ring is turned a little further than the last, so the facets run up as flutes.
            let spin = twist * TAU * y;
            (0..sides)
                .map(|i| {
                    let wobble = (hash11(seed * 3.13 + i as f32 * 7.7) - 0.5) * (TAU / sides as f32) * 0.5 * rough * 2.0;
                    let angle = (i as f32 / sides as f32) * TAU + wobble + spin;
                    let chip = 1.0 + (hash11(seed * 11.1 + ring as f32 * 13.7 + i as f32 * 3.9) - 0.5) * rough * 1.2 * (0.3 + 0.7 * y);
                    let r = (ring_r[ring] * chip).max(0.003);
                    Vec3::new(angle.cos() * r, y, angle.sin() * r)
                })
                .collect()
        })
        .collect();

    let mut positions = Vec::with_capacity(sides * 30);
    for ring in 0..rings.len() - 1 {
        let (lower, upper) = (&rings[ring], &rings[ring + 1]);
        for i in 0..sides {
            let j = (i + 1) % sides;
            positions.extend_from_slice(&[lower[i], lower[j], upper[i], lower[j], upper[j], upper[i]]);
        }
    }
    let apex = Vec3::new((hash11(seed * 17.3) - 0.5) * 0.06 * rough, 1.0, (hash11(seed * 19.7) - 0.5) * 0.06 * rough);
    let (neck, base) = (&rings[4], &rings[0]);
    for i in 0..sides {
        let j = (i + 1) % sides;
        positions.extend_from_slice(&[neck[i], neck[j], apex, Vec3::ZERO, base[j], base[i]]);
    }
    GrowthGeometry::from_triangles(positions)
}

/// The blades' material (the reference's `createUmbralMaterial`): solid, one face of each wall.
fn umbral_shape() -> ShapeDesc {
    let mut desc = shape_desc::<UmbralU>("Umbral spears", Mesh::from(Triangle3d::default()), "abilities/void/umbralspears.wesl", include_str!("umbralspears.wesl"), FxBlend::Opaque, true);
    desc.double_sided = false;
    desc
}

fn shape_numbers(s: &Settings) -> [f32; 6] {
    [s.spear_sides, s.spear_taper, s.spear_barb, s.spear_barb_at, s.spear_rough, s.spear_twist]
}

pub struct Umbralspears {
    field: GrowthField,
    /// The shadow pooled at the bases: a track with a mark under each spear.
    shadow: GroundField,
    gloom: ParticleId,
    grit: ParticleId,
    gloom_emitter: RateEmitter,
    grit_emitter: RateEmitter,
    /// The age the front landed at, or -1.
    impact_at: f32,
    seed: f32,
}

impl Umbralspears {
    /// Where the caster's shadow points, flat: away from the sun (the cast's heading under a
    /// sun straight overhead).
    fn shadow_direction(c: &CastCtx, fx: &Fx) -> Vec3 {
        let flat = (-fx.hooks.sun_direction()).with_y(0.0);
        if flat.length_squared() < 1e-6 { c.direction } else { flat.normalize() }
    }

    fn growth(s: &Settings, c: &CastCtx, fx: &Fx) -> GrowthParams {
        // How much of the shadow's bearing lies along the cast decides how far downrange the
        // blades tip.
        let along = Self::shadow_direction(c, fx).dot(c.direction);
        GrowthParams {
            layout: GrowthLayout::Line,
            emerge: GrowthEmerge::Push,
            origin: c.origin,
            direction: c.direction,
            side: c.side,
            length: c.length,
            width_near: s.width_near,
            width: s.width,
            width_curve: s.width_curve,
            front_bias: s.front_bias,
            clumping: s.clumping,
            scatter: s.scatter,
            cluster_radius: s.cluster_radius,
            height_near: s.height_near,
            height: s.height,
            height_curve: s.height_curve,
            height_jitter: s.height_jitter,
            crown: s.crown,
            crown_power: s.crown_power,
            peak: s.peak,
            peak_width: s.peak_width,
            rubble: s.rubble,
            rubble_scale: s.rubble_scale,
            rubble_spread: s.rubble_spread,
            min_height: s.min_height,
            radius_near: s.radius_near,
            radius2: s.radius2,
            radius_curve: s.radius_curve,
            radius_jitter: s.radius_jitter,
            min_radius: s.min_radius,
            lean: s.lean,
            lean_jitter: s.lean_jitter,
            lean_ramp: s.lean_ramp,
            lean_forward: Some(s.lean_forward + along * s.shadow_lean),
            lean_outward: s.lean_outward,
            twist: s.twist,
            tilt: s.tilt,
            base_height: 0.0,
            base_jitter: 0.0,
            rise_time: s.rise_time,
            rise_overshoot: s.rise_overshoot,
            settle: s.settle,
            spring_rate: s.spring_rate,
            emerge_sink: s.emerge_sink,
            birth_scale: s.birth_scale,
            birth_fade: s.birth_fade,
            breach_at: s.breach_at,
            sink_depth: s.sink_depth,
            randomness: fx.g.randomness,
            ..default()
        }
    }

    /// The shadow band: offset along the shadow's bearing, following the front, and fading as
    /// the field withdraws.
    fn shadow(&self, s: &Settings, c: &CastCtx, fx: &Fx, front: f32, fade: f32) -> GroundParams {
        let g = fx.g;
        GroundParams {
            centre: Some(c.origin + Self::shadow_direction(c, fx) * s.shadow_offset),
            yaw: c.direction.x.atan2(c.direction.z),
            height: s.shadow_height,
            length: c.length,
            // (A rut pads its quad by the radius: the band's, not the cast's.)
            radius: s.shadow_width * 2.2,
            width: s.shadow_width,
            progress: front,
            grow: 1.0,
            recede: 0.0,
            fade,
            seed: self.seed,
            edge: s.shadow_edge,
            ragged: s.shadow_ragged,
            ragged_scale: s.shadow_ragged_scale,
            warp: s.shadow_warp,
            // A shadow is flat: just enough relief for the pooled patches to have an edge.
            relief: s.shadow_relief,
            normal_step: 0.08,
            ambient: s.shadow_ambient,
            wrap: 0.6,
            specular: 0.0,
            gloss: 24.0,
            parallax: 0.0,
            depth: s.shadow_depth,
            // No spoil ridges: a shadow has no lip.
            lift: 0.0,
            thickness: 0.02,
            seam: s.shadow_pool,
            cell: 1.0,
            sharp: s.shadow_sharp,
            detail: 0.0,
            swirl: s.shadow_wander,
            speed: 1.0,
            flow: 0.0,
            wind_angle: 0.0,
            mark_life: s.shadow_mark_life,
            mark_radius: s.shadow_width,
            additive: false,
            emissive: s.shadow_emissive * g.glow,
            opacity: s.shadow_opacity,
            depth_fade: 0.4,
            color_base: s.color_shadow,
            color_deep: s.color_shadow_deep,
            color_edge: s.color_shadow_edge,
            color_glow: s.color_shadow_front,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        }
    }

    /// How much more rim the impact is still worth.
    fn impact_rim(&self, s: &Settings, c: &CastCtx) -> f32 {
        if self.impact_at < 0.0 {
            return 0.0;
        }
        let k = saturate((c.age - self.impact_at) / s.impact_rim_time.max(0.05));
        s.impact_rim * (1.0 - ease::out_quad(k))
    }

    /// Chips, and a pool of darkness under a spear as it breaks the surface.
    fn on_breach(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, breach: &Breach) {
        let along = saturate((breach.position - c.origin).dot(c.direction) / c.length);
        self.shadow.mark(0.0, along, c.age, saturate(0.35 + breach.height / s.height.max(0.1)));

        let count = (s.breach_grit * fx.g.particle_count).round() as usize;
        fx.emit(
            self.grit,
            count,
            Emit {
                position: breach.position.with_y(0.05),
                radius: breach.radius * 1.4,
                direction: Some((c.direction * 0.25).with_y(1.0).normalize()),
                speed: s.grit_speed,
                speed_variance: 0.75,
                spread: 0.8,
                size: 0.09,
                size_variance: 0.7,
                life: s.grit_lifetime,
                life_variance: 0.5,
                spin: 7.0,
                ..default()
            },
        );
    }

    /// Reads everything again and rebuilds the field. `front`: 0..1, how far the front has
    /// come; `retract`: 0..1, the field withdrawing; `fade`: 0..1 on the shadow band.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, front: f32, retract: f32, fade: f32) {
        let g = fx.g;
        let (disrupt_region, disrupt_power, disrupt_shard) = growth_disrupt_uniforms(fx);
        UmbralU {
            color_body: s.color_body,
            color_rim: s.color_rim,
            color_birth: s.color_birth,
            rim_power: s.rim_power,
            rim_inner: s.rim_inner,
            rim_gain: s.rim_gain * g.glow,
            rim_ceiling: s.rim_ceiling,
            rim_shadow_bias: s.rim_shadow_bias * g.fresnel,
            rim_tip: s.rim_tip,
            rim_grain: s.rim_grain * g.shader_intensity,
            rim_grain_scale: s.rim_grain_scale * g.noise_frequency,
            birth_rim: s.birth_rim,
            impact_rim: self.impact_rim(s, c),
            disrupt_region,
            disrupt_power,
            disrupt_shard,
        }
        .set(fx.shapes.get_mut(self.field.shape()));

        self.field.sync_geometry(&shape_numbers(s));
        let growth = Self::growth(s, c, fx);
        self.field.update(fx, c.age, &growth, retract);
        for breach in self.field.take_breaches() {
            self.on_breach(s, c, fx, &breach);
        }
        let shadow = self.shadow(s, c, fx, front, fade);
        self.shadow.update(fx, &shadow);

        let gloom = fx.particles.sys(self.gloom);
        gloom.set_gradient(s.color_gloom_a, s.color_gloom_b, s.color_gloom_c, Some(s.color_gloom_d));
        gloom.u.gravity = Vec3::new(0.0, s.gloom_rise, 0.0);
        gloom.u.size_scale = s.gloom_size * g.particle_size;
        gloom.u.life_scale = s.gloom_lifetime * 0.5 * g.particle_lifetime;
        gloom.u.speed_scale = s.gloom_speed * g.particle_speed;
        gloom.u.opacity = s.gloom_opacity * g.opacity;
        gloom.u.turbulence = 0.35 * g.turbulence;

        let grit = fx.particles.sys(self.grit);
        grit.set_gradient(s.color_grit_a, s.color_grit_b, s.color_grit_c, Some(s.color_grit_d));
        grit.u.gravity = Vec3::new(0.0, s.grit_gravity, 0.0);
        grit.u.size_scale = s.grit_size * g.particle_size * 7.0;
        grit.u.life_scale = g.particle_lifetime;
        grit.u.speed_scale = g.particle_speed;
        grit.u.opacity = g.opacity;
    }

    /// Haze rolling off whatever part of the field stands, pushed toward the shadow's side.
    fn gloom_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, reach: f32, scale: f32) {
        let count = (self.gloom_emitter.tick(dt, s.gloom_rate * scale, fx.g) as f32 * fx.g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let along = fx.rand() * reach.max(0.02);
        let position = c.point_at(along).with_y(0.16) + Self::shadow_direction(c, fx) * (s.shadow_offset * 0.5);
        fx.emit(
            self.gloom,
            count,
            Emit {
                position,
                radius: lerp(s.width_near, s.width, along),
                direction: Some(Vec3::Y),
                speed: s.gloom_speed,
                speed_variance: 0.7,
                spread: 1.0,
                size: 0.9,
                size_variance: 0.5,
                life: s.gloom_lifetime,
                life_variance: 0.4,
                spin: 0.4,
                ..default()
            },
        );
    }

    /// The trickle of grit still coming off the blades after they've arrived.
    fn grit_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, reach: f32, scale: f32) {
        let count = (self.grit_emitter.tick(dt, s.grit_rate * scale, fx.g) as f32 * fx.g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let along = fx.rand() * reach.max(0.02);
        fx.emit(
            self.grit,
            count,
            Emit {
                position: c.point_at(along).with_y(0.05),
                radius: lerp(s.width_near, s.width, along),
                direction: Some(Vec3::Y),
                speed: s.grit_speed * 0.4,
                speed_variance: 0.8,
                spread: 0.7,
                size: 0.07,
                size_variance: 0.7,
                life: s.grit_lifetime,
                life_variance: 0.5,
                spin: 6.0,
                ..default()
            },
        );
    }
}

impl Ability for Umbralspears {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // (The first shapes are the reference's defaults; `sync_geometry` remakes them from the
        // spell's settings on the first frame.)
        let field = GrowthField::new(fx, GrowthOptions { variants: 3, capacity: MAX_SPEARS, render_order: 2.0, cast_shadow: true, receive_shadow: false, ..GrowthOptions::new(Box::new(spear_geometry), umbral_shape(), &[5.0, 0.16, 1.25, 0.3, 0.34, 0.35]) });
        let shadow = GroundField::new(fx, GroundOptions { mode: GroundMode::Rut, marks: 16, additive: false, depth_test: true, name: Some("UmbralShadow".into()), ..default() });

        // Dark haze pooling around the bases.
        let gloom = fx.particles.get("umbralspears.gloom", ParticleOptions { capacity: 2400, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.2, ..default() });
        let u = &mut fx.particles.sys(gloom).u;
        u.drag = 2.0;
        u.end_size = 2.8;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.35;

        // Chips kicked off the floor as a spear breaks through, lit by the scene.
        let grit = fx.particles.get("umbralspears.grit", ParticleOptions { capacity: 1800, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(grit).u;
        u.drag = 0.28;
        u.end_size = 0.8;
        u.fade_out = 0.7;

        Umbralspears { field, shadow, gloom, grit, gloom_emitter: RateEmitter::default(), grit_emitter: RateEmitter::default(), impact_at: -1.0, seed: 0.0 }
    }

    fn instance_count(&self) -> usize {
        self.field.count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.1)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        (s.sink_delay + s.sink_time).max(0.1)
    }

    /// Darkness is steady.
    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        1.0
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.gloom_emitter.reset();
        self.grit_emitter.reset();
        self.impact_at = -1.0;
        self.seed = fx.rand() * 100.0;

        self.shadow.clear_marks();
        self.shadow.set_visible(fx, true);
        self.field.plant(fx, (s.spear_count.round() as usize).clamp(1, MAX_SPEARS), s.cluster_share);

        self.sync(s, c, fx, 0.0, 0.0, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.field.trigger_up_to(c.age, c.u, s.rise_stagger, s.front_bias, false);
        self.sync(s, c, fx, c.u, 0.0, 1.0);
        self.gloom_fx(s, c, fx, dt, c.u, 1.0);
        self.grit_fx(s, c, fx, dt, c.u, 1.0);

        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        // Everything still buried goes up now, the ring at the far end included.
        self.field.trigger_up_to(c.age, 1.0, s.rise_stagger, s.front_bias, true);
        self.impact_at = c.age;

        // No burst and no flash: the impact is a punch of rim, chips and a knock.
        fx.emit(
            self.grit,
            (s.impact_grit * g.particle_count).round() as usize,
            Emit {
                position: c.point_at(1.0).with_y(0.08),
                radius: s.width * 0.8,
                direction: Some((c.direction * 0.35).with_y(1.0).normalize()),
                speed: s.grit_speed * 1.7,
                speed_variance: 0.8,
                spread: 0.9,
                size: 0.12,
                size_variance: 0.75,
                life: s.grit_lifetime * 1.3,
                life_variance: 0.5,
                spin: 9.0,
                ..default()
            },
        );

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        c.light_boost = s.light_intensity * 0.7 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let retract = if c.phase == CastPhase::Fade { saturate((c.fade_time - s.sink_delay) / s.sink_time.max(0.05)) } else { 0.0 };
        // The band goes with the spears, not before them.
        self.sync(s, c, fx, 1.0, retract, 1.0 - ease::in_quad(retract));

        c.position = c.point_at(1.0);
        if retract < 0.7 {
            self.gloom_fx(s, c, fx, dt, 1.0, if t <= 1.0 { 0.7 } else { 0.35 });
            self.grit_fx(s, c, fx, dt, 1.0, if t <= 1.0 { 0.4 } else { 0.15 });
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.field.clear(fx);
        self.shadow.clear_marks();
        self.shadow.set_visible(fx, false);
        self.impact_at = -1.0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Umbralspears>("umbralspears");
}
