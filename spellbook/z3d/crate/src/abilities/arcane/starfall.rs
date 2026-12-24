//! Starfall: a rain of cold light called onto a far circle (the reference's `StarfallAbility`).
//! The call sweeps out to the circle and inscribes it on the floor, the rain drops stars into it
//! on staggered timers, and the fade lets the last rings weather off the stone.
//!
//! Every star leaves the same place, `skyBack` metres behind the caster and `skyHeight` up, and
//! lands somewhere on the disc: their trails fan out of one knot in the sky, which reads as depth
//! above the camera. A cast keeps a seed, whether the first star has landed, and one timestamp an
//! impact (in the floor's marks); every metre is read from the settings each frame.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use z3d_engine::prelude::*;
use z3d_engine::vfx::FxBlend;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::fx_uniforms;
use crate::math::ease;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Starfall as Settings};
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::projectile::{FlightMode, Projectile, ProjectileOptions, ProjectileParams, Stagger};

/// The most stars a call.
const MAX_STARS: usize = 40;
/// How many impacts the floor carries at once (the oldest are replaced).
const FLOOR_MARKS: usize = 16;
/// Facets around the body. Five reads as a shard; eight reads as a pill.
const STAR_SIDES: usize = 5;

/// The reference's `hash11`, in its own precision (so the stars have the reference's shape).
fn hash11(n: f64) -> f64 {
    let s = (n * 127.1).sin() * 43_758.545_312_3;
    s - s.floor()
}

/// One star: a faceted spindle in unit space, nose at y = 1 and tail at y = -1, a unit across.
/// The widest ring sits just behind the nose, so the body itself has a direction. Separate
/// triangles (the projectile gives each face its own normal).
fn star_mesh() -> Mesh {
    use std::f64::consts::TAU;
    let sides = STAR_SIDES;
    // Heights and radii.
    let rings: [[f64; 2]; 5] = [[-1.0, 0.0], [-0.55, 0.42], [0.1, 1.0], [0.45, 0.78], [1.0, 0.0]];

    // Jittered once and shared by every ring, so the facets stay straight edges down the body.
    let angles: Vec<f64> = (0..sides)
        .map(|i| {
            let jitter = (hash11(i as f64 * 7.31 + 3.7) - 0.5) * (TAU / sides as f64) * 0.4;
            (i as f64 / sides as f64) * TAU + jitter
        })
        .collect();

    let ring_points: Vec<Vec<[f32; 3]>> = rings
        .iter()
        .enumerate()
        .map(|(ring, [y, r])| {
            angles
                .iter()
                .enumerate()
                .map(|(i, angle)| {
                    let wobble = 1.0 + (hash11(ring as f64 * 13.9 + i as f64 * 5.1) - 0.5) * 0.22;
                    let rr = r * wobble;
                    [(angle.cos() * rr) as f32, *y as f32, (angle.sin() * rr) as f32]
                })
                .collect()
        })
        .collect();

    let mut positions: Vec<[f32; 3]> = Vec::new();
    for ring in 0..ring_points.len() - 1 {
        let lower = &ring_points[ring];
        let upper = &ring_points[ring + 1];
        for i in 0..sides {
            let j = (i + 1) % sides;
            positions.extend_from_slice(&[lower[i], lower[j], upper[i], lower[j], upper[j], upper[i]]);
        }
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh
}

fx_uniforms! {
    /// The stars' numbers (the reference's `createStarMaterial`).
    pub struct StarU {
        color_core: Vec3,
        color_edge: Vec3,
        color_deep: Vec3,
        glow: f32,
        opacity: f32,
        rim: f32,
        heat: f32,
        facet: f32,
        facet_scale: f32,
        global_glow: f32,
        shader_intensity: f32,
    }
}

pub struct Starfall {
    stars: Projectile,
    /// Every impact ring, in one quad.
    floor: GroundField,
    /// Chips of light thrown out of an impact.
    sparks: ParticleId,
    /// Slow cold motes: released by an impact, and shed by every star still in the air.
    motes: ParticleId,
    /// Floor dust: the one grey thing, so the impacts read as hitting stone.
    dust: ParticleId,
    sparkle_emitter: RateEmitter,
    /// Rolled per cast, so two calls never fill the circle in one order.
    seed: f32,
    /// Has any star landed yet? The screen flash fires once, on the first.
    struck: bool,
    /// Stars drawn on the last sync.
    live: usize,
    /// The middle of the circle, as of the last sync.
    centre: Vec3,
    /// The light's twinkle, as of the last sync.
    twinkle: f32,
    twinkle_speed: f32,
}

impl Starfall {
    /// Where the call leaves the caster.
    fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.call_forward).with_y(s.call_height)
    }

    /// The floor quad's yaw: its +Z runs downrange, the frame `mark` takes its hits in.
    fn yaw(c: &CastCtx) -> f32 {
        c.direction.x.atan2(c.direction.z)
    }

    /// The flight, from the live settings.
    fn fill_flight(s: &Settings, g: &SpellbookSettings, fade: f32) -> ProjectileParams {
        let clock = g.speed.max(0.05);
        ProjectileParams {
            mode: FlightMode::Fall,
            stagger: Stagger::Hash,
            count: s.stars.round().clamp(0.0, MAX_STARS as f32),
            radius: s.star_size,
            size_jitter: s.star_size_jitter,
            stretch: s.star_stretch,
            align: s.star_align,
            spin: s.star_spin,
            flash: s.star_flash,

            hand_forward: s.call_forward,
            hand_side: 0.0,
            hand_height: s.call_height,
            fan_width: 0.0,
            sky_back: s.sky_back,
            sky_height: s.sky_height,
            sky_scatter: s.sky_scatter,

            land_height: s.spread_height,
            spread_side: 0.0,
            spread_forward: 0.0,
            land_in_zone: true,
            zone_radius: s.zone_radius,
            zone_bias: s.zone_bias,

            // A star falls: it doesn't arc or weave.
            path_curve: s.fall_curve,
            apex: 0.0,
            apex_curve: 1.0,
            weave_side: 0.0,
            weave_up: 0.0,
            weave_turns: 1.0,
            weave_turns_up: 1.0,
            weave_phase: 0.0,
            weave_decay: 1.0,

            // Divided by the global speed so the rain keeps pace with the front.
            flight_time: (s.fall_time / clock).max(0.02),
            speed_jitter: s.fall_jitter,
            lead: (s.star_lead / clock).max(0.0),
            window: (s.star_window / clock).max(0.01),
            fill_bias: s.fill_bias,
            fill_scatter: s.fill_scatter,
            hash_cell: s.hash_cell,
            linger: 0.0,
            sink: 0.0,
            load: 0.0,

            trail_span: s.trail_span,
            trail_burn: s.trail_burn,
            trail_width: s.trail_width,
            trail_taper: s.trail_taper,
            trail_lift: s.trail_lift,
            trail_opacity: s.trail_opacity * fade * g.opacity,
            trail_glow: s.trail_glow * g.glow,
            trail_core: s.trail_core,
            trail_head_bias: s.trail_head_bias,
            trail_noise: s.trail_noise * g.noise_strength,
            trail_noise_scale: s.trail_noise_scale * g.noise_frequency,
            trail_noise_speed: s.trail_noise_speed * g.noise_speed,
            trail_soft_fade: s.trail_soft_fade,
        }
    }

    /// The floor quad, from the live settings.
    fn fill_ground(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings, fade: f32) -> GroundParams {
        GroundParams {
            centre: Some(self.centre),
            yaw: Self::yaw(c),
            height: s.field_height,
            radius: s.zone_radius,
            length: s.zone_radius * 2.0,
            // The circle inscribes itself as the call sweeps out to it, then holds.
            grow: if c.phase == CastPhase::Travel { saturate(c.u) } else { 1.0 },
            recede: 0.0,
            progress: 1.0,
            inscribe: 1.0,
            ignite: 0.0,
            fade,
            seed: self.seed,

            edge: s.field_edge,
            ragged: s.field_ragged,
            ragged_scale: s.field_ragged_scale,
            warp: s.field_warp,

            relief: s.field_relief,
            normal_step: 0.05,
            ambient: 0.3,
            wrap: 0.45,
            specular: s.field_specular,
            gloss: s.field_gloss,
            parallax: 0.2,

            cell: 0.5,
            cell_jitter: 0.8,
            seam: 0.05,
            thickness: s.ring_thickness,
            lift: s.ring_rim,
            depth: s.ring_depth,
            width: 0.5,
            sharp: 0.5,
            detail: s.ring_detail,
            swirl: 0.0,
            arms: 5.0,
            // How fast a crater digs itself in: run slow, a rim travelling outward. The ring.
            speed: s.ring_dig,
            flow: 0.0,
            wind_angle: 0.0,

            mark_life: s.ring_life,
            mark_radius: s.ring_radius,

            additive: true,
            emissive: s.field_emissive * g.glow,
            opacity: s.field_opacity,
            depth_fade: 0.4,
            color_base: s.color_field_base,
            color_edge: s.color_field_edge,
            color_glow: s.color_field_glow,
            color_deep: s.color_field_deep,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        }
    }

    /// The live settings into the star material and the three particle systems.
    fn sync_look(&mut self, s: &Settings, fx: &mut Fx, fade: f32) {
        let g = fx.g;

        StarU {
            color_core: s.color_star_core,
            color_edge: s.color_star_edge,
            color_deep: s.color_star_deep,
            glow: s.star_glow * g.glow,
            opacity: s.star_opacity * fade * g.opacity,
            rim: s.star_rim.max(0.05),
            heat: s.star_heat,
            facet: s.star_facet,
            facet_scale: s.star_facets,
            global_glow: g.glow,
            shader_intensity: g.shader_intensity,
        }
        .set(fx.shapes.get_mut(self.stars.body()));

        self.stars.set_trail_colors(s.color_trail_a, s.color_trail_b, s.color_trail_c, Some(s.color_trail_d));

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = s.star_glow * 0.5 * g.glow;
        sparks.u.stretch = s.spark_stretch;
        sparks.u.turbulence = 0.2 * g.turbulence;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = 0.9 * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = s.dust_speed * g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = 0.3 * g.turbulence;
    }

    /// One frame of the whole spell. `fade` is 1 while the rain is lit, falling to 0 as it lets go.
    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, fade: f32) {
        self.centre = c.point_at(1.0);
        self.twinkle = s.light_twinkle;
        self.twinkle_speed = s.light_twinkle_speed;
        self.sync_look(s, fx, fade);

        self.stars.set_basis(c.origin, c.direction, c.side, c.length);
        let flight = Self::fill_flight(s, fx.g, fade);
        self.stars.update(fx, c.age, &flight);
        self.live = self.stars.count();

        // (Arrivals are raised by `update` and not again, so they're used straight away.)
        for k in 0..self.stars.arrival_count() {
            let index = self.stars.arrivals[k];
            self.star_impact(s, c, fx, index);
        }

        let ground = self.fill_ground(s, c, fx.g, fade);
        self.floor.update(fx, &ground);

        // The light sits over the circle until the first star lands, and then rides whichever
        // one landed last.
        if !self.struck {
            c.position = self.centre.with_y((s.zone_radius * 0.35).min(2.0));
        }
    }

    /// The flash at the caster's hand as the call goes up.
    fn call_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let hand = Self::hand_point(s, c);

        fx.burst(BurstMode::Air, hand, BurstOptions { radius: s.call_size * 0.25, end_radius: s.call_size * g.explosion_intensity, life: 0.4, intensity: s.call_intensity, opacity: 0.85, fresnel: 1.7, displace: 0.4, color_a: Some(s.color_call_a), color_b: Some(s.color_call_b), color_c: Some(s.color_call_c), ..default() });

        fx.emit(self.motes, (26.0 * g.particle_count).round() as usize, Emit { position: hand, radius: 0.16, direction: Some(Vec3::Y), speed: s.mote_speed * 2.2, speed_variance: 0.8, spread: 0.9, size: 0.09, size_variance: 0.6, life: s.mote_lifetime, life_variance: 0.5, spin: 0.0, ..default() });

        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
    }

    /// One star has landed.
    fn star_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, index: usize) {
        let g = fx.g;
        let pos = self.stars.land_point(index);

        // The ring on the floor: the offset from the middle, turned into the quad's own frame
        // and divided by the radius, so the rings move out with the circle.
        let yaw = Self::yaw(c);
        let (sin, cos) = yaw.sin_cos();
        let ox = pos.x - self.centre.x;
        let oz = pos.z - self.centre.z;
        let radius = s.zone_radius.max(0.05);
        let strength = 0.7 + 0.3 * hash11(self.seed as f64 + index as f64 * 3.77) as f32;
        self.floor.mark((cos * ox - sin * oz) / radius, (sin * ox + cos * oz) / radius, fx.time, strength);

        // The shell.
        fx.burst(BurstMode::Air, pos, BurstOptions { radius: s.shell_size * 0.2, end_radius: s.shell_size * g.explosion_intensity, life: s.shell_life.max(0.05), intensity: s.shell_intensity, opacity: 0.8, fresnel: 1.8, displace: 0.35, squash: 0.72, color_a: Some(s.color_shell_a), color_b: Some(s.color_shell_b), color_c: Some(s.color_shell_c), ..default() });

        // Sparks, motes and dust.
        let emit = Emit { position: pos, radius: 0.1, direction: Some(Vec3::Y), speed: s.spark_speed, speed_variance: 0.85, spread: 0.95, size: 0.16, size_variance: 0.7, life: s.spark_lifetime, life_variance: 0.5, spin: 0.0, ..default() };
        fx.emit(self.sparks, (s.spark_burst * g.particle_count).round() as usize, emit);
        let emit = Emit { radius: 0.24, speed: s.mote_speed, spread: 1.0, size: 0.09, life: s.mote_lifetime, ..emit };
        fx.emit(self.motes, (s.mote_burst * g.particle_count).round() as usize, emit);
        let emit = Emit { radius: s.ring_radius * 0.8, speed: s.dust_speed, spread: 0.85, size: 0.7, life: s.dust_lifetime, spin: 0.35, ..emit };
        fx.emit(self.dust, (s.dust_burst * g.particle_count).round() as usize, emit);

        // The room.
        c.position = pos;
        c.light_boost = (c.light_boost + s.light_punch * g.explosion_intensity).min(60.0);
        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);

        // The screen flash fires once, for the first star: twenty-two of them is a strobe.
        if !self.struck {
            self.struck = true;
            fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        }
    }

    /// Glitter shed by the stars that are still falling.
    fn sparkle_fx(&mut self, s: &Settings, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        if self.live == 0 {
            return;
        }

        // A rate a star in the air, so the glitter follows the arrivals.
        let rate = s.sparkle_rate * self.live as f32;
        let count = (self.sparkle_emitter.tick(dt, rate, g) as f32 * g.particle_count).round() as usize;

        for _ in 0..count {
            let slot = (fx.rand() * self.live as f32).floor() as usize;
            let position = self.stars.slot_position(slot);
            fx.emit(self.motes, 1, Emit { position, radius: s.star_size * 1.4, direction: Some(Vec3::Y), speed: s.mote_speed * 0.4, speed_variance: 0.9, spread: 1.0, size: 0.06, size_variance: 0.7, life: s.mote_lifetime * 0.7, life_variance: 0.6, spin: 0.0, ..default() });
        }
    }
}

impl Ability for Starfall {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let body = shape_desc::<StarU>("starfall.stars", star_mesh(), "abilities/arcane/starfall.wesl", include_str!("starfall.wesl"), FxBlend::Add, true);
        let stars = Projectile::new(fx, body, ProjectileOptions { capacity: MAX_STARS, trail: true, trail_nodes: 32, trail_additive: true, render_order: 12.0, ..default() });

        // Additive: a star leaves light on the floor rather than a stain.
        let floor = GroundField::new(fx, GroundOptions { mode: GroundMode::Pock, marks: FLOOR_MARKS, additive: true, depth_test: true, name: Some("starfall.floor".into()), ..default() });

        // Stretched along their velocity under gravity, so they don't read as a round pop.
        let sparks = fx.particles.get("starfall.sparks", ParticleOptions { capacity: 1400, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.3;
        u.end_size = 0.2;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.45;

        let motes = fx.particles.get("starfall.motes", ParticleOptions { capacity: 1400, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.5;
        u.end_size = 0.18;
        u.size_in = 0.05;
        u.fade_in = 0.07;
        u.fade_out = 0.42;

        // Not additive, so it really hides what's behind it.
        let dust = fx.particles.get("starfall.dust", ParticleOptions { capacity: 900, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.0;
        u.end_size = 2.6;
        u.size_in = 0.12;
        u.fade_in = 0.18;
        u.fade_out = 0.34;

        Starfall { stars, floor, sparks, motes, dust, sparkle_emitter: RateEmitter::default(), seed: 0.0, struck: false, live: 0, centre: Vec3::ZERO, twinkle: 0.0, twinkle_speed: 1.0 }
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    /// The rain holds for `lifetime`: every arrival should land inside it.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// A cold twinkle: two sines at rates that don't repeat on a beat, mostly near full with an
    /// occasional dip.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        let rate = self.twinkle_speed.max(0.05);
        let wave = (c.age * rate * 2.399).sin() * (c.age * rate * 1.111).sin();
        1.0 - saturate(self.twinkle) * 0.5 * (1.0 - wave)
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.sparkle_emitter.reset();
        self.floor.clear_marks();
        self.floor.set_visible(fx, true);
        self.struck = false;
        self.live = 0;

        self.seed = fx.rand() * 100.0;
        self.stars.roll(fx, Some(self.seed));

        self.sync(s, c, fx, 1.0);
        self.call_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);
        self.sparkle_fx(s, fx, dt);
        fx.rumble(s.rumble * fx.g.camera_shake * 0.4, dt);
    }

    // The call arriving isn't an event on the floor: the stars are already falling and each one
    // brings its own impact.
    fn on_impact(&mut self, _s: &Settings, _c: &mut CastCtx, _fx: &mut Fx) {}

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // `t` runs 0 to 1 while the rain holds, then 1 to 2 while the light lets go. Cubic, so
        // the last rings hang on and then go.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade);
        self.sparkle_fx(s, fx, dt);
        fx.rumble(s.rumble * fx.g.camera_shake * if t <= 1.0 { 1.0 } else { 0.0 }, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.stars.reset(fx);
        self.floor.clear_marks();
        self.floor.set_visible(fx, false);
        self.live = 0;
        self.struck = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Starfall>("starfall");
}
