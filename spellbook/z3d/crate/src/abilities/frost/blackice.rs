//! Black Ice: a sheet of meltwater that freezes into a mirror (the reference's
//! `BlackIceAbility`). Three layers off the floor: a pool of meltwater with a meniscus rim, the
//! mirror, and a crust of ice plates at a third of an alpha. The freeze is one number going from
//! 0 to 1: the mirror's blur sharpens, its ripple stops and its reflectivity rises; the thaw runs
//! the same states backwards (`sharp = freeze × (1 − thaw)`), opening with the sheet cracking.
//!
//! Every beat is measured from the moment the front landed, and every metre is read from the
//! live settings each frame.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{lerp, saturate};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry};
use crate::settings::{Blackice as Settings, SpellbookSettings};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::mirror::{Mirror, MirrorOptions, MirrorParams, mirror_budget};

pub struct BlackIce {
    pool: GroundField,
    sheet: Mirror,
    crust: GroundField,
    mist: ParticleId,
    glints: ParticleId,
    spray: ParticleId,
    mist_emitter: RateEmitter,
    glint_emitter: RateEmitter,
    /// Re-rolled each cast so two sheets don't freeze in the same pattern.
    seed: f32,
    /// The age the front landed, or -1. Every beat is measured from it.
    landed_at: f32,
    /// The crack the thaw opens with, once.
    cracked: bool,
    /// The zone centre, refreshed every frame.
    centre: Vec3,
    light_pulse: f32,
    light_pulse_speed: f32,
}

impl BlackIce {
    /// Seconds since the front landed, or -1 while it is still travelling.
    fn since(&self, c: &CastCtx) -> f32 {
        if self.landed_at < 0.0 { -1.0 } else { c.age - self.landed_at }
    }

    /// 0..1: the meltwater spreading to the full circle.
    fn flood(&self, s: &Settings, c: &CastCtx) -> f32 {
        let since = self.since(c);
        if since < 0.0 {
            return 0.0;
        }
        saturate(since / s.flood_time.max(0.02))
    }

    /// 0..1: the freeze, from open water to a mirror finish.
    fn freeze(&self, s: &Settings, c: &CastCtx) -> f32 {
        let since = self.since(c);
        if since < 0.0 {
            return 0.0;
        }
        saturate((since - s.freeze_delay) / s.freeze_time.max(0.02))
    }

    /// 0..1: the sheet going back to water and away.
    fn thaw(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate(c.fade_time / s.thaw_time.max(0.05))
    }

    /// 0..1: how sharp the reflection is. The thaw runs the freeze backwards through the same
    /// states.
    fn sharpness(&self, s: &Settings, c: &CastCtx) -> f32 {
        self.freeze(s, c) * (1.0 - Self::thaw(s, c))
    }

    fn fill_mirror(&self, s: &Settings, g: &SpellbookSettings, c: &CastCtx) -> MirrorParams {
        let sharp = self.sharpness(s, c);
        let thaw = Self::thaw(s, c);
        let span = s.zone_radius * s.sheet_span * 2.0;
        MirrorParams {
            width: span,
            height: span,
            // A disc, not a rectangle.
            corner: 1.0,
            edge_fade: s.sheet_edge_fade,
            seed: self.seed,
            roughness: lerp(s.rough_wet, s.rough_ice, sharp),
            blur_radius: s.blur_radius,
            blur_taps: s.blur_taps,
            rough_stretch: s.rough_stretch,
            reflectivity: lerp(s.reflect_wet, s.reflect_ice, sharp),
            fresnel: s.fresnel,
            fresnel_power: s.fresnel_power,
            // Ice doesn't ripple: this is what makes the freeze read as a phase change.
            ripple: s.ripple * (1.0 - sharp),
            ripple_scale: s.ripple_scale * g.noise_frequency,
            ripple_speed: s.ripple_speed * g.noise_speed,
            opacity: s.sheet_opacity * g.opacity * self.flood(s, c) * (1.0 - thaw * thaw),
            resolution: s.resolution,
            priority: s.mirror_priority,
            color_tint: s.color_tint,
            color_base: s.color_sheet,
        }
    }

    /// The meltwater underneath. Its motion stops on the same term the reflection does.
    fn fill_pool(&self, s: &Settings, g: &SpellbookSettings, c: &CastCtx) -> GroundParams {
        let wet = 1.0 - self.sharpness(s, c);
        let flood = self.flood(s, c);
        GroundParams {
            centre: Some(self.centre),
            yaw: c.direction.x.atan2(c.direction.z),
            height: s.pool_height,
            radius: s.zone_radius * s.pool_span,
            seed: self.seed,
            grow: flood,
            recede: Self::thaw(s, c),
            fade: saturate(flood * 4.0),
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
            thickness: s.pool_thickness,
            lift: s.pool_lift * (0.25 + 0.75 * wet),
            depth: s.pool_depth,
            detail: s.pool_detail,
            speed: s.pool_speed * wet,
            flow: s.pool_flow * wet,
            wind_angle: s.pool_wind,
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

    /// The plate crust over the top. Its growth front is the freeze.
    fn fill_crust(&self, s: &Settings, g: &SpellbookSettings, c: &CastCtx) -> GroundParams {
        let freeze = self.freeze(s, c);
        GroundParams {
            centre: Some(self.centre),
            yaw: c.direction.x.atan2(c.direction.z),
            height: s.crust_height,
            radius: s.zone_radius * s.crust_span,
            seed: self.seed,
            grow: freeze,
            recede: Self::thaw(s, c),
            fade: saturate(freeze * 3.0),
            edge: s.crust_edge,
            ragged: s.crust_ragged,
            ragged_scale: s.crust_ragged_scale,
            warp: s.crust_warp,
            relief: s.crust_relief,
            normal_step: s.crust_normal_step,
            ambient: s.crust_ambient,
            wrap: s.crust_wrap,
            specular: s.crust_specular,
            gloss: s.crust_gloss,
            parallax: s.crust_parallax,
            cell: s.crust_cell,
            cell_jitter: s.crust_cell_jitter,
            seam: s.crust_seam,
            thickness: s.crust_thickness,
            lift: s.crust_lift,
            detail: s.crust_detail,
            // The quad is yawed onto the cast: in its frame downrange is +Z.
            wind_angle: 0.0,
            additive: false,
            emissive: s.crust_emissive,
            opacity: s.crust_opacity,
            depth_fade: s.crust_depth_fade,
            color_base: s.color_crust_base,
            color_edge: s.color_crust_edge,
            color_glow: s.color_crust_glow,
            color_deep: s.color_crust_deep,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        }
    }

    /// The live settings into the three particle systems.
    fn sync_uniforms(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;
        self.light_pulse = s.light_pulse;
        self.light_pulse_speed = s.light_pulse_speed;

        let mist = fx.particles.sys(self.mist);
        mist.set_gradient(s.color_mist_a, s.color_mist_b, s.color_mist_c, Some(s.color_mist_d));
        mist.u.gravity = Vec3::new(0.0, s.mist_rise, 0.0);
        mist.u.size_scale = s.mist_size * g.particle_size;
        mist.u.life_scale = s.mist_lifetime * 0.5 * g.particle_lifetime;
        mist.u.speed_scale = s.mist_speed * g.particle_speed;
        mist.u.opacity = s.mist_opacity * g.opacity;
        mist.u.turbulence = 0.3 * g.turbulence;

        let glints = fx.particles.sys(self.glints);
        glints.set_gradient(s.color_glint_a, s.color_glint_b, s.color_glint_c, Some(s.color_glint_d));
        glints.u.gravity = Vec3::new(0.0, s.glint_rise, 0.0);
        glints.u.size_scale = s.glint_size * g.particle_size * 7.0;
        glints.u.life_scale = s.glint_lifetime * 0.5 * g.particle_lifetime;
        glints.u.speed_scale = s.glint_speed * g.particle_speed;
        glints.u.opacity = g.opacity;
        glints.u.glow = 0.85 * g.glow;
        glints.u.turbulence = s.glint_turbulence * g.turbulence;

        let spray = fx.particles.sys(self.spray);
        spray.set_gradient(s.color_spray_a, s.color_spray_b, s.color_spray_c, Some(s.color_spray_d));
        spray.u.gravity = Vec3::new(0.0, s.spray_gravity, 0.0);
        spray.u.size_scale = s.spray_size * g.particle_size * 7.0;
        spray.u.life_scale = s.spray_lifetime * 0.5 * g.particle_lifetime;
        spray.u.speed_scale = g.particle_speed;
        spray.u.opacity = g.opacity;
    }

    /// Re-places and re-reads all three layers. The mirror shows only while its opacity does.
    fn sync_fields(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.centre = c.point_at(1.0);

        let pool = self.fill_pool(s, g, c);
        self.pool.update(fx, &pool);
        let crust = self.fill_crust(s, g, c);
        self.crust.update(fx, &crust);

        let mirror = self.fill_mirror(s, g, c);
        // `along` is the cast heading, made square to the floor's normal.
        self.sheet.set_placement(self.centre.with_y(s.sheet_height), Vec3::Y, c.direction);
        self.sheet.update(fx, &mirror);
        self.sheet.set_visible(fx, mirror.opacity > 0.02);
    }

    /// Fog crawling over the sheet and crystals on the freeze front. `scale` thins it once the
    /// sheet is only holding.
    fn sheet_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let radius = s.zone_radius * s.pool_span;

        let mist_count = (self.mist_emitter.tick(dt, s.mist_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mist_count > 0 {
            fx.emit(
                self.mist,
                mist_count,
                Emit {
                    position: self.centre.with_y(0.1),
                    radius: radius * self.flood(s, c),
                    direction: Some(Vec3::Y),
                    speed: s.mist_speed,
                    speed_variance: 0.8,
                    // Nearly flat: cold fog lies down and creeps.
                    spread: 1.0,
                    size: 0.9,
                    size_variance: 0.5,
                    life: s.mist_lifetime,
                    life_variance: 0.4,
                    spin: 0.25,
                    ..default()
                },
            );
        }

        let glint_count = (self.glint_emitter.tick(dt, s.glint_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if glint_count > 0 {
            // On the front itself, not anywhere in the circle.
            let front = radius * self.freeze(s, c);
            let angle = fx.rand() * TAU;
            let at = (front + fx.rand_range(-s.crust_edge, s.crust_edge)).max(0.0);
            let pos = Vec3::new(self.centre.x + angle.cos() * at, 0.08, self.centre.z + angle.sin() * at);
            fx.emit(
                self.glints,
                glint_count,
                Emit {
                    position: pos,
                    radius: s.crust_edge * 0.6,
                    direction: Some(Vec3::Y),
                    speed: s.glint_speed,
                    speed_variance: 0.85,
                    spread: 0.9,
                    size: 0.06,
                    size_variance: 0.6,
                    life: s.glint_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }
    }

    /// The sheet letting go: ice flecks off the whole disc.
    fn crack_fx(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;
        fx.emit(
            self.spray,
            (s.thaw_spray * g.particle_count).round() as usize,
            Emit {
                position: self.centre.with_y(0.1),
                radius: s.zone_radius * s.crust_span * 0.8,
                direction: Some(Vec3::Y),
                speed: s.spray_speed * 0.7,
                speed_variance: 0.85,
                spread: 0.75,
                size: 0.12,
                size_variance: 0.8,
                life: s.spray_lifetime * 1.3,
                life_variance: 0.55,
                spin: 8.0,
                ..default()
            },
        );
        fx.shake(s.impact_shake * 0.5 * g.explosion_intensity * g.camera_shake);
    }
}

impl Ability for BlackIce {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // Bottom of the sandwich: the meltwater.
        let pool = GroundField::new(fx, GroundOptions { mode: GroundMode::Pool, additive: false, render_order: Some(2.0), name: Some("BlackIce:pool".into()), ..default() });
        // A floor sheet is never seen from underneath.
        let sheet = Mirror::new(fx, MirrorOptions { resolution: 384.0, render_order: 4.0, double_sided: false, depth_write: false, name: "BlackIce:sheet".into() });
        // Top of the sandwich: the plate crust, at a third of an alpha.
        let crust = GroundField::new(fx, GroundOptions { mode: GroundMode::Plate, additive: false, render_order: Some(6.0), name: Some("BlackIce:crust".into()), ..default() });

        // Cold fog over the sheet: not additive, so it occludes.
        let mist = fx.particles.get("blackice.mist", ParticleOptions { capacity: 2200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.2, ..default() });
        let u = &mut fx.particles.sys(mist).u;
        u.drag = 2.4;
        u.end_size = 3.2;
        u.size_in = 0.12;
        u.fade_in = 0.2;
        u.fade_out = 0.34;

        // Crystals lighting up along the freeze front.
        let glints = fx.particles.get("blackice.glints", ParticleOptions { capacity: 1800, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(glints).u;
        u.drag = 1.6;
        u.end_size = 0.16;
        u.size_in = 0.05;
        u.fade_in = 0.07;
        u.fade_out = 0.36;

        // Water flecks on the landing, ice flecks on the thaw.
        let spray = fx.particles.get("blackice.spray", ParticleOptions { capacity: 1200, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(spray).u;
        u.drag = 0.35;
        u.end_size = 0.6;
        u.fade_out = 0.7;

        BlackIce {
            pool,
            sheet,
            crust,
            mist,
            glints,
            spray,
            mist_emitter: RateEmitter::default(),
            glint_emitter: RateEmitter::default(),
            seed: 0.0,
            landed_at: -1.0,
            cracked: false,
            centre: Vec3::ZERO,
            light_pulse: 0.0,
            light_pulse_speed: 0.0,
        }
    }

    /// The reference publishes the reflections rendered this frame here.
    fn instance_count(&self) -> usize {
        if self.sheet.visible() { mirror_budget().rendered } else { 0 }
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.1)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.thaw_time.max(0.1)
    }

    /// Ice breathes: a slow cosine, never a stutter.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - self.light_pulse * (0.5 - 0.5 * (c.age * self.light_pulse_speed * TAU).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mist_emitter.reset();
        self.glint_emitter.reset();
        self.landed_at = -1.0;
        self.cracked = false;
        self.seed = fx.rand() * 100.0;

        self.pool.set_visible(fx, true);
        self.crust.set_visible(fx, true);
        self.sheet.set_visible(fx, false);
        self.sync_uniforms(s, fx);
        self.sync_fields(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync_uniforms(s, fx);
        self.sync_fields(s, c, fx);
        // The light rides the front on its way out, then sits on the sheet.
        c.position.y = 0.35;
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.landed_at = c.age;
        self.centre = c.point_at(1.0);
        let pos = self.centre.with_y(0.3);

        // The shell of freezing air over the landing.
        fx.burst(
            BurstMode::Frost,
            pos,
            BurstOptions { radius: s.burst_size * 0.25, end_radius: s.burst_size * g.explosion_intensity, life: 0.8, intensity: s.burst_intensity, opacity: 0.7, fresnel: 1.5, displace: 0.4, squash: 0.45, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );

        // The ring that runs out across the stone.
        fx.decal(DecalType::Shockwave, self.centre, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.7, width: 0.05, intensity: 0.75, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        // Water thrown off the landing, and fog.
        fx.emit(
            self.spray,
            (s.impact_spray * g.particle_count).round() as usize,
            Emit { position: pos, radius: s.zone_radius * 0.4, direction: Some(Vec3::Y), speed: s.spray_speed, speed_variance: 0.8, spread: 0.95, size: 0.11, size_variance: 0.7, life: s.spray_lifetime, life_variance: 0.5, spin: 6.0, ..default() },
        );
        fx.emit(
            self.mist,
            (s.impact_mist * g.particle_count).round() as usize,
            Emit { position: pos, radius: s.zone_radius * 0.6, direction: Some(Vec3::Y), speed: s.mist_speed * 2.4, speed_variance: 0.8, spread: 1.0, size: 1.3, size_variance: 0.7, life: s.mist_lifetime * 1.2, life_variance: 0.5, spin: 0.4, ..default() },
        );

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.6 * g.explosion_intensity;

        self.sync_uniforms(s, fx);
        self.sync_fields(s, c, fx);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // The thaw opens with the sheet cracking, once.
        if c.phase == CastPhase::Fade && !self.cracked {
            self.cracked = true;
            self.crack_fx(s, fx);
        }

        self.sync_uniforms(s, fx);
        self.sync_fields(s, c, fx);
        c.position = self.centre.with_y(0.25);

        // The fog thickens as the ice gives its cold up, and thins out with it.
        let boil = if t <= 1.0 { 0.75 } else { 1.1 * (1.0 - Self::thaw(s, c)) };
        self.sheet_fx(s, c, fx, dt, boil);
    }

    fn on_destroy(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.sheet.set_visible(fx, false);
        self.landed_at = -1.0;
        self.cracked = false;
        let g = fx.g;
        let pool = self.fill_pool(s, g, c);
        self.pool.update(fx, &pool);
        let crust = self.fill_crust(s, g, c);
        self.crust.update(fx, &crust);
        self.pool.set_visible(fx, false);
        self.crust.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<BlackIce>("blackice");
}
