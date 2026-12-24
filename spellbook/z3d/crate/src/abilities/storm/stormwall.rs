//! Stormwall: a rain curtain stands across the heading at the target point. It comes up out of
//! the floor, stands while lightning restrikes inside its own plane and current crawls along its
//! soaked foot, then drains back into the floor (the reference's `StormwallAbility`).

use z3d_engine::prelude::*;

use crate::math::ease;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Stormwall as Settings};
use crate::vfx::curtain::{Curtain, CurtainLayout, CurtainMode, CurtainOptions, CurtainParams};
use crate::vfx::filament_paths::{FilamentLook, FilamentOptions, FilamentPaths};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};

/// Role slots on the one filament strip.
const ROLE_BOLT: usize = 0;
const ROLE_FOOT: usize = 1;

/// The most filaments of each; their sum is the strip's capacity.
const MAX_BOLT: usize = 20;
const MAX_FOOT: usize = 12;

/// Nodes along one filament.
const NODES: usize = 64;

pub struct Stormwall {
    cloth: Curtain,
    paths: FilamentPaths,
    wet: GroundField,
    spray: ParticleId,
    mist: ParticleId,
    sparks: ParticleId,
    spray_emitter: RateEmitter,
    mist_emitter: RateEmitter,
    /// What the curtain was last given: droplets are placed on the same sheets.
    cloth_params: CurtainParams,
    seed: f32,
    /// When the last strike fired, seconds into the cast.
    strike_at: f32,
    /// Where the strike's two ends sit across the wall, -1..1.
    strike_x0: f32,
    strike_x1: f32,
    /// Sets the strike's kinks apart from the last one's.
    strike_seed: f32,
    bolt_count: f32,
    /// The settings' `strike_hold`, for the light.
    strike_hold: f32,
}

impl Stormwall {
    fn rise_span(s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.rise_time * g.lifetime).max(0.02)
    }

    /// How far into the drain, 0..1. Zero until the fade starts.
    fn drain(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate(c.fade_time / s.fall_time.max(0.05))
    }

    /// How far up the wall is, 0..1.
    fn rise(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        match c.phase {
            CastPhase::Travel => 0.0,
            // The drain speeds up: water lets go slowly and then all at once.
            CastPhase::Fade => 1.0 - ease::in_quad(Self::drain(s, c)),
            _ => saturate(c.impact_time / Self::rise_span(s, g)),
        }
    }

    /// Where the wall stands, on the floor.
    fn wall_point(c: &CastCtx) -> Vec3 {
        c.point_at(1.0)
    }

    /// Half the wall's length, metres, across the heading.
    fn half_width(s: &Settings) -> f32 {
        s.wall_width.max(0.05) * 0.5
    }

    /// Metres between sheets, read off the wall's width.
    fn pitch(s: &Settings) -> f32 {
        s.wall_width.max(0.05) / s.sheets.round().max(1.0)
    }

    /// 0..1 how much of the strike is left.
    fn strike_lit(&self, age: f32, hold: f32) -> f32 {
        let since = age - self.strike_at;
        if since < 0.0 {
            return 0.0;
        }
        saturate(1.0 - since / hold.max(0.02))
    }

    /// The curtain: the rank, the cloth, the two curves and the rain. `rise`: 0..1 how far up it
    /// is; `live`: 0..1 the cast's own life, on its opacity.
    fn sync_cloth(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, rise: f32, live: f32) {
        let g = fx.g;

        // Along the cast's side, not its direction: a wall across the heading.
        self.cloth.set_placement(Self::wall_point(c), c.side, Vec3::Y);

        let pitch = Self::pitch(s);
        self.cloth_params = CurtainParams {
            count: s.sheets.round(),
            spacing: pitch,
            scatter: s.sheet_scatter,
            seed: self.seed,

            width: pitch * s.sheet_overlap.max(0.05),
            width_jitter: s.sheet_width_jitter,
            height: s.wall_height.max(0.05),
            height_jitter: s.sheet_height_jitter,
            base: -s.fall_sink * Self::drain(s, c),
            taper: s.sheet_taper,
            lean: s.sheet_lean,
            lean_jitter: s.sheet_lean_jitter,
            rise,
            rise_spread: s.rise_spread,

            ripple_amp: s.ripple_amp * g.turbulence,
            ripple_length: s.ripple_length,
            ripple_speed: s.ripple_speed * g.speed,
            ripple_curve: s.ripple_curve,
            fold_amp: s.fold_amp * g.turbulence,
            fold_length: s.fold_length,
            fold_speed: s.fold_speed * g.speed,
            ripple_noise: s.ripple_noise * g.noise_strength,
            ripple_noise_scale: s.ripple_noise_scale * g.noise_frequency,
            ripple_noise_speed: s.ripple_noise_speed * g.noise_speed,
            phase_spread: s.phase_spread,

            alpha_base: s.alpha_base,
            alpha_top: s.alpha_top,
            alpha_curve: s.alpha_curve,
            emission_base: s.emission_base,
            emission_top: s.emission_top,
            emission_curve: s.emission_curve,

            body: s.body,
            foot_fade: s.foot_fade,
            head_fade: s.head_fade,
            edge_fade: s.edge_fade,
            graze: s.graze,
            graze_floor: s.graze_floor,
            soft_fade: s.curtain_soft_fade,
            opacity: s.curtain_opacity * g.opacity * live,
            glow: s.curtain_glow * g.glow,
            tint_spread: s.tint_spread,

            streak_density: s.streak_density,
            streak_repeat: s.streak_repeat,
            streak_speed: s.streak_speed * g.speed,
            streak_speed_jitter: s.streak_speed_jitter,
            streak_width: s.streak_width,
            streak_tail: s.streak_tail,
            streak_duty: s.streak_duty,
            haze: s.haze,

            color_a: s.color_rain_tail,
            color_b: s.color_rain_head,
            color_body: s.color_rain_body,
            ..default()
        };
        let params = self.cloth_params;
        self.cloth.update(fx, c.age, &params);
    }

    /// The soaked floor. `grow`: 0..1 how far the patch has spread; `recede`: 0..1 how far it has
    /// dried in from the edge; `fade`: 0..1 its opacity.
    fn sync_wet(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, grow: f32, recede: f32, fade: f32) {
        let g = fx.g;
        // Pushed downrange a little, so it reads as run-off from the face.
        let centre = Self::wall_point(c) + c.direction * s.wet_forward;

        self.wet.update(
            fx,
            &GroundParams {
                centre: Some(centre),
                yaw: c.direction.x.atan2(c.direction.z),
                height: s.wet_height,
                radius: s.wet_radius.max(0.1),

                grow,
                recede,
                fade,
                seed: self.seed,

                edge: s.wet_edge,
                ragged: s.wet_ragged,
                ragged_scale: s.wet_ragged_scale,
                warp: s.wet_warp,

                relief: s.wet_relief,
                normal_step: s.wet_normal_step,
                ambient: s.wet_ambient,
                wrap: s.wet_wrap,
                specular: s.wet_specular,
                gloss: s.wet_gloss,
                parallax: s.wet_parallax,

                cell: s.wet_cell,
                cell_jitter: s.wet_cell_jitter,
                lift: s.wet_lift,
                depth: s.wet_depth,
                sharp: s.wet_sharp,
                detail: s.wet_detail,
                speed: s.wet_speed,
                flow: s.wet_flow,
                wind_angle: s.wet_wind,

                additive: false,
                emissive: s.wet_emissive,
                opacity: s.wet_opacity,
                depth_fade: s.wet_depth_fade,
                color_base: s.color_wet_base,
                color_edge: s.color_wet_edge,
                color_glow: s.color_wet_glow,
                color_deep: s.color_wet_deep,

                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: g.opacity,
                ..default()
            },
        );
    }

    /// The lightning. `lit`: 0..1 how much of the last strike is left; `live`: 0..1 the cast's own
    /// life, on the foot crawl.
    fn sync_bolt(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, lit: f32, live: f32) {
        let g = fx.g;
        let anchor = Self::wall_point(c);
        let half = Self::half_width(s);
        let height = s.wall_height.max(0.05);

        // The strike, in the plane of the wall.
        let from = anchor + c.side * (self.strike_x0 * half) + Vec3::Y * (s.bolt_top * height);
        let to = anchor + c.side * (self.strike_x1 * half) + Vec3::Y * (s.bolt_bottom * height);

        self.bolt_count = if lit > 0.0 { s.bolt_filaments.round().min(MAX_BOLT as f32) } else { 0.0 };
        self.paths
            .role(ROLE_BOLT)
            .set_count(self.bolt_count)
            .crack(from, to, s.crack_angle, s.crack_length, s.crack_falloff, s.crack_spread, s.crack_start, s.crack_sag, s.crack_fork)
            .style(1.0, 1.0, lit.powf(0.6), 1.0)
            .ends(s.bolt_taper, s.bolt_taper, s.bolt_taper, s.bolt_taper)
            .draw(2.0, 0.08, 0.0, 1.6);

        // And the current crawling along the soaked foot.
        let from = (anchor - c.side * half).with_y(s.foot_floor);
        let to = (anchor + c.side * half).with_y(s.foot_floor);

        self.paths
            .role(ROLE_FOOT)
            .set_count((s.foot_filaments * live).round().min(MAX_FOOT as f32))
            .line(from, to, s.foot_sag, s.foot_spread * 0.35, s.foot_spread, 1.0, 0.25, 0.35, 0.85)
            .style(s.foot_kink, 0.7, s.foot_dim * live, s.foot_damp)
            .ends(1.0, 1.0, 1.0, 1.0)
            .draw(2.0, 0.06, s.foot_floor, 0.4);

        // The look they share.
        let look = FilamentLook {
            width: s.fil_width,
            glow_width: s.fil_glow_width,
            glow_opacity: s.fil_glow_opacity,
            jitter: s.fil_jitter,
            jitter_scale: s.fil_jitter_scale,
            octaves: s.fil_octaves,
            jitter_falloff: s.fil_jitter_falloff,
            crawl: s.fil_crawl,
            pinch: s.fil_pinch,
            restrike: s.fil_restrike,
            flicker: s.fil_flicker,
            flicker_speed: s.fil_flicker_speed,
            strand_flash: s.fil_strand_flash,
            core_sharp: s.fil_core_sharp,
            glow_falloff: s.fil_glow_falloff,
            soft_fade: s.fil_soft_fade,
            opacity: s.fil_opacity,
            glow: s.fil_glow,
            color_core: s.color_bolt_core,
            color_inner: s.color_bolt_inner,
            color_outer: s.color_bolt_outer,
            color_halo: s.color_bolt_halo,
            randomness: g.randomness,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            glow_scale: g.glow,
        };

        // The seed is the cast's plus the strike's, so a restrike re-kinks every filament.
        self.paths.sync(fx, &look, 1.0, self.seed + self.strike_seed);
    }

    /// Fires a strike: rolls where it stands and throws the sparks and the flash.
    fn strike(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        self.strike_at = c.age;
        self.strike_seed = fx.rand() * 40.0;
        self.strike_x0 = fx.rand_range(-0.85, 0.85);
        self.strike_x1 = (self.strike_x0 + fx.rand_range(-s.bolt_drift, s.bolt_drift)).clamp(-1.0, 1.0);

        let position = (Self::wall_point(c) + c.side * (self.strike_x1 * Self::half_width(s))).with_y(s.wall_height.max(0.05) * s.bolt_bottom + 0.1);
        fx.emit(
            self.sparks,
            (s.strike_sparks * g.particle_count).round() as usize,
            Emit { position, radius: 0.25, direction: Some(Vec3::Y), speed: s.spark_speed, speed_variance: 0.85, spread: 1.0, size: 0.18, size_variance: 0.7, life: s.spark_lifetime, life_variance: 0.55, spin: 0.0, ..default() },
        );

        fx.flash(s.color_strike_flash, s.strike_flash * g.explosion_intensity);
        c.light_boost = s.strike_light * g.explosion_intensity;
    }

    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let spray = fx.particles.sys(self.spray);
        spray.set_gradient(s.color_spray_a, s.color_spray_b, s.color_spray_c, Some(s.color_spray_d));
        spray.u.gravity = Vec3::new(0.0, s.spray_gravity, 0.0);
        spray.u.size_scale = s.spray_size * g.particle_size * 7.0;
        spray.u.life_scale = s.spray_lifetime * 0.5 * g.particle_lifetime;
        spray.u.speed_scale = g.particle_speed;
        spray.u.opacity = g.opacity;

        let mist = fx.particles.sys(self.mist);
        mist.set_gradient(s.color_mist_a, s.color_mist_b, s.color_mist_c, Some(s.color_mist_d));
        mist.u.gravity = Vec3::new(0.0, s.mist_rise, 0.0);
        mist.u.size_scale = s.mist_size * g.particle_size;
        mist.u.life_scale = s.mist_lifetime * 0.5 * g.particle_lifetime;
        mist.u.speed_scale = s.mist_speed * g.particle_speed;
        mist.u.opacity = s.mist_opacity * g.opacity;
        mist.u.turbulence = 0.4 * g.turbulence;

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = s.fil_glow * 0.5 * g.glow;
        sparks.u.stretch = s.spark_stretch;
    }

    /// Spray off the foot and mist off the face.
    fn wall_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, live: f32) {
        let g = fx.g;
        let count = s.sheets.round().max(1.0);

        let spray_count = (self.spray_emitter.tick(dt, s.spray_rate * live, g) as f32 * g.particle_count).round() as usize;
        if spray_count > 0 {
            // One sheet a frame, at random.
            let sheet = (fx.rand() * count).floor() as usize;
            let across = fx.rand_range(-0.9, 0.9);
            let position = self.cloth.sheet_point(sheet, &self.cloth_params, across, 0.0).with_y(0.04);
            let direction = (c.direction * (fx.rand_range(-1.0, 1.0) * 0.5)).with_y(1.0).normalize();
            fx.emit(
                self.spray,
                spray_count,
                Emit {
                    position,
                    radius: Self::pitch(s) * 0.5,
                    direction: Some(direction),
                    speed: s.spray_speed,
                    speed_variance: 0.8,
                    spread: saturate(s.spray_spread),
                    size: 0.1,
                    size_variance: 0.7,
                    life: s.spray_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }

        let mist_count = (self.mist_emitter.tick(dt, s.mist_rate * live, g) as f32 * g.particle_count).round() as usize;
        if mist_count > 0 {
            let sheet = (fx.rand() * count).floor() as usize;
            let across = fx.rand_range(-1.0, 1.0);
            let height = fx.rand_range(0.0, 0.35);
            let position = self.cloth.sheet_point(sheet, &self.cloth_params, across, height);
            let direction = (c.direction * 0.4).with_y(1.0).normalize();
            fx.emit(
                self.mist,
                mist_count,
                Emit { position, radius: Self::pitch(s), direction: Some(direction), speed: s.mist_speed, speed_variance: 0.7, spread: 0.9, size: 1.2, size_variance: 0.5, life: s.mist_lifetime, life_variance: 0.4, spin: 0.25, ..default() },
            );
        }
    }
}

impl Ability for Stormwall {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // The water. The floor is a wet ground field instead of the curtain's own.
        let cloth = Curtain::new(fx, CurtainOptions { capacity: 16, segments_x: 40, segments_y: 18, mode: CurtainMode::Rain, layout: CurtainLayout::Line, floor: false, render_order: 9.0, name: "stormwall.cloth".into() });

        // The lightning: two roles, one strip.
        let paths = FilamentPaths::new(fx, FilamentOptions { samples: NODES, capacity: MAX_BOLT + MAX_FOOT, render_order: 11.0 });

        // The floor: one soaked patch that spreads while the squall runs out and dries from the
        // edges in while the wall drains.
        let wet = GroundField::new(fx, GroundOptions { mode: GroundMode::Wet, additive: false, depth_test: true, name: Some("stormwall.wet".into()), ..default() });

        // Droplets bouncing off the foot of the wall.
        let spray = fx.particles.get("stormwall.spray", ParticleOptions { capacity: 1200, shape: ParticleShape::Soft, additive: false, soft_fade: 0.2, ..default() });
        let u = &mut fx.particles.sys(spray).u;
        u.drag = 1.1;
        u.end_size = 0.4;
        u.size_in = 0.05;
        u.fade_in = 0.05;
        u.fade_out = 0.5;

        // The haze rolling off the face and out along the floor.
        let mist = fx.particles.get("stormwall.mist", ParticleOptions { capacity: 1400, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.2, ..default() });
        let u = &mut fx.particles.sys(mist).u;
        u.drag = 1.7;
        u.end_size = 2.6;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.35;

        // Sparks off a strike.
        let sparks = fx.particles.get("stormwall.sparks", ParticleOptions { capacity: 1400, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.5;
        u.end_size = 0.25;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.45;

        Stormwall {
            cloth,
            paths,
            wet,
            spray,
            mist,
            sparks,
            spray_emitter: RateEmitter::default(),
            mist_emitter: RateEmitter::default(),
            cloth_params: CurtainParams::default(),
            seed: 0.0,
            strike_at: -1e4,
            strike_x0: 0.0,
            strike_x1: 0.0,
            strike_seed: 0.0,
            bolt_count: 0.0,
            strike_hold: 0.0,
        }
    }

    /// Rise plus hold: the wall stands for the whole impact.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        Self::rise_span(s, g) + (s.hold_time * g.lifetime).max(0.05)
    }

    /// The drain.
    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fall_time.max(0.05)
    }

    fn instance_count(&self) -> usize {
        self.cloth.instance_count() + self.paths.live_count()
    }

    /// A gutter with a strike punched into it.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.82 + 0.18 * (c.age * 2.7).sin() * (c.age * 1.1).sin() + self.strike_lit(c.age, self.strike_hold)
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.spray_emitter.reset();
        self.mist_emitter.reset();

        self.seed = fx.rand() * 100.0;
        self.strike_at = -1e4;
        self.strike_x0 = 0.0;
        self.strike_x1 = 0.0;
        self.strike_seed = 0.0;
        self.bolt_count = 0.0;
        self.strike_hold = s.strike_hold;

        self.cloth.reset(fx);
        self.cloth.roll(fx, Some(self.seed));
        // The wall isn't there until the squall lands.
        self.cloth.set_visible(false);
        self.wet.set_visible(fx, true);
        self.paths.clear(fx);
        self.paths.set_visible(fx, true);

        self.sync_cloth(s, c, fx, 0.0, 0.0);
        self.sync_wet(s, c, fx, 0.0, 0.0, 0.0);
        self.sync_bolt(s, c, fx, 0.0, 0.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        self.strike_hold = s.strike_hold;

        self.cloth.set_visible(false);
        self.sync_cloth(s, c, fx, 0.0, 0.0);
        // The floor is soaked by the time the squall gets there.
        self.sync_wet(s, c, fx, c.u, 0.0, c.u);
        self.sync_bolt(s, c, fx, 0.0, 0.0);
        self.sync_particles(s, fx);

        // The squall running out along the floor: a low front of mist.
        let mist_count = (self.mist_emitter.tick(dt, s.mist_rate * 0.6, g) as f32 * g.particle_count).round() as usize;
        if mist_count > 0 {
            let direction = (c.direction * 0.7).with_y(0.5).normalize();
            fx.emit(
                self.mist,
                mist_count,
                Emit {
                    position: c.position.with_y(0.2),
                    radius: 0.6,
                    direction: Some(direction),
                    speed: s.mist_speed * 1.6,
                    speed_variance: 0.7,
                    spread: 0.85,
                    size: 0.9,
                    size_variance: 0.5,
                    life: s.mist_lifetime * 0.6,
                    life_variance: 0.4,
                    spin: 0.2,
                    ..default()
                },
            );
        }
    }

    fn on_impact(&mut self, s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.cloth.set_visible(true);
        fx.shake(s.rise_shake * g.explosion_intensity);
        self.strike_at = -1e4;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, _t: f32) {
        let g = fx.g;
        self.strike_hold = s.strike_hold;

        let drain = Self::drain(s, c);
        let rise = Self::rise(s, c, g);
        let standing = if c.phase == CastPhase::Fade { 1.0 - drain } else { 1.0 };

        c.position = Self::wall_point(c).with_y((s.wall_height * 0.4).max(0.1));

        // The lightning restrikes on its own clock.
        let period = 1.0 / s.strike_rate.max(0.05);
        let alive = rise > 0.35 && standing > 0.15;
        if dt > 0.0 && alive && c.age - self.strike_at >= period {
            self.strike(s, c, fx);
        }
        let lit = if alive { self.strike_lit(c.age, s.strike_hold) } else { 0.0 };

        self.cloth.set_visible(rise > 0.001);
        self.sync_cloth(s, c, fx, rise, standing);
        // The floor stays soaked through the hold and dries in from its edge as the wall drains.
        self.sync_wet(s, c, fx, 1.0, drain * saturate(s.wet_dry), 1.0 - ease::in_quad(drain));
        self.sync_bolt(s, c, fx, lit, standing);
        self.sync_particles(s, fx);

        self.wall_fx(s, c, fx, dt, rise * standing);
        fx.rumble(s.hold_rumble * standing, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.cloth.reset(fx);
        self.paths.clear(fx);
        self.wet.set_visible(fx, false);
        self.bolt_count = 0.0;
        self.strike_at = -1e4;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Stormwall>("stormwall");
}
