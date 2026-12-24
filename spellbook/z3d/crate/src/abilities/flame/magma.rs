//! Magma Fount: a molten pool torn open in the floor with a fount playing out of the middle of it
//! (the reference's `MagmaAbility`). The floor swells and splits, the fount runs for a long hold,
//! then it cools: the crust closes over, the seams dim, and the last thing left is the heat
//! coming off a black slab.
//!
//! The pool is a live `LiquidSurface` whose crust is a function of how fast its skin moves: a
//! blob landing puts a ripple in it, the ripple steepens the slope, the slope feeds the flow,
//! and the skin tears open along the ripple front. The cool takes the flow away and the crust
//! closes on its own. The fount is one `Projectile`, the shimmer one HEAT `DistortionField`.
//!
//! A cast keeps a seed and the moment the floor split.

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::geometry::{AsteroidOptions, create_asteroid_geometry};
use crate::materials::magma_blob::{magma_blob_shape, magma_blob_uniforms};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Magma as Settings, SpellSettings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::distortion::{DistortionField, DistortionMode, DistortionOptions, DistortionParams};
use crate::vfx::liquid_surface::{LiquidMode, LiquidOptions, LiquidParams, LiquidSurface};
use crate::vfx::projectile::{FlightMode, Projectile, ProjectileOptions, ProjectileParams, Stagger};

const TAU: f32 = std::f32::consts::TAU;

/// The most blobs (`blobs` is held to it).
const MAX_BLOBS: usize = 48;
/// The pool's grid resolution.
const POOL_SEGMENTS: usize = 108;

/// One blob in unit space: an icosphere, lumped, with no cuts and no craters.
fn blob_mesh(c: &Settings) -> Mesh {
    create_asteroid_geometry(&AsteroidOptions { seed: 7.0, detail: c.blob_detail, lumpiness: c.blob_lumpiness, noise_scale: c.blob_noise_scale, roughness: c.blob_roughness, cuts: 0.0, craters: 0.0, ..AsteroidOptions::default() })
}

/// Everything `blob_mesh` reads: a change rebuilds the blob.
fn shape_key(c: &Settings) -> String {
    format!("{}|{}|{}|{}", c.blob_detail.round(), c.blob_lumpiness, c.blob_noise_scale, c.blob_roughness)
}

/// The spell's settings as its own file has them: the blob made before any cast reads these.
fn file_settings() -> Settings {
    let mut s = Settings::default();
    if let Ok(table) = include_str!("../../../../assets/spells/magma.spell.toml").parse::<toml::Table>()
        && let Some(t) = table.get("settings").and_then(|t| t.as_table())
    {
        s.apply(t);
    }
    s
}

pub struct Magma {
    pool: LiquidSurface,
    blobs: Projectile,
    haze: DistortionField,
    spatter: ParticleId,
    cinders: ParticleId,
    smoke: ParticleId,
    spatter_emitter: RateEmitter,
    cinder_emitter: RateEmitter,
    smoke_emitter: RateEmitter,
    /// Rolled for each cast: the pool's noise and the fount's dice.
    seed: f32,
    /// The cast's age when the floor split.
    found_at: f32,
    /// Blobs drawn last frame.
    live: usize,
    /// 0..1 how hard the fount plays, worked out once a frame in `sync`.
    fount_gate: f32,
    /// The light's gutter, from the settings.
    flicker: f32,
    flicker_speed: f32,
}

impl Magma {
    /// The centre of the footprint, the far end of the aimed line.
    fn centre(c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(0.0)
    }

    /// 0..1 how far the pool has opened: only the swelling while the cast travels.
    fn fill(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel {
            return saturate(s.pre_fill) * c.u;
        }
        let open = ease::out_cubic(saturate(c.impact_time / s.swell_time.max(0.02)));
        lerp(saturate(s.pre_fill), 1.0, open)
    }

    /// 0..1 how far the flow has died: zero until the fade.
    fn cool(s: &Settings, c: &CastCtx) -> f32 {
        ease::in_out_cubic(saturate(c.fade_time / s.cool_time.max(0.05)))
    }

    /// 0..1 how hard the fount plays.
    fn fount(&self, s: &Settings, c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel {
            return 0.0;
        }
        let ramp = saturate((c.age - self.found_at) / s.fount_ramp.max(0.02));
        ramp * (1.0 - Self::cool(s, c))
    }

    /// The pool, the fount and the shimmer from the live settings. The order (pool, then blobs,
    /// then the ripples the landings raise) matters: a ripple is measured against this frame's
    /// pool.
    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let cool = Self::cool(s, c);
        let fount = self.fount(s, c);
        let flowing = 1.0 - cool;
        let fill = Self::fill(s, c);
        let centre = Self::centre(c);

        // The pool.
        self.pool.set_placement(centre.with_y(s.pool_height), c.direction, Vec3::Y);
        // The swell dies with the flow but never entirely.
        let swell = lerp(1.0, 0.35, cool);
        let liquid = LiquidParams {
            size_x: s.zone_radius * 2.0,
            size_z: s.zone_radius * 2.0,
            fill,
            round: s.round,
            edge_soft: s.edge_soft,
            edge_noise: s.edge_noise,
            edge_scale: s.edge_scale,
            seed: self.seed,
            opacity: s.pool_opacity * g.opacity,
            contact_fade: s.contact_fade,

            wave_amp_a: s.wave_amp_a * swell,
            wave_amp_b: s.wave_amp_b * swell,
            wave_amp_c: s.wave_amp_c * swell,
            wave_amp_d: s.wave_amp_d * swell,
            wave_length_a: s.wave_length_a,
            wave_length_b: s.wave_length_b,
            wave_length_c: s.wave_length_c,
            wave_length_d: s.wave_length_d,
            wave_speed_a: s.wave_speed_a * flowing,
            wave_speed_b: s.wave_speed_b * flowing,
            wave_speed_c: s.wave_speed_c * flowing,
            wave_speed_d: s.wave_speed_d * flowing,
            wave_angle_a: s.wave_angle_a,
            wave_angle_b: s.wave_angle_b,
            wave_angle_c: s.wave_angle_c,
            wave_angle_d: s.wave_angle_d,
            steepness: s.steepness,

            chop: s.chop * swell,
            chop_scale: s.chop_scale * g.noise_frequency,
            chop_speed: s.chop_speed * g.noise_speed * flowing,
            detail: s.detail,
            detail_scale: s.detail_scale * g.noise_frequency,
            detail_speed: s.detail_speed * g.noise_speed,

            ripple_amp: s.ripple_amp,
            ripple_speed: s.ripple_speed,
            ripple_length: s.ripple_length,
            ripple_width: s.ripple_width,
            ripple_decay: s.ripple_decay,
            ripple_spread: s.ripple_spread,

            flow_angle: s.flow_angle,
            flow_speed: s.flow_speed * flowing,
            flow_radial: s.flow_radial * flowing,
            flow_radial_fall: s.flow_radial_fall,
            flow_eddy: s.flow_eddy * flowing,
            flow_eddy_scale: s.flow_eddy_scale * g.noise_frequency,
            flow_eddy_speed: s.flow_eddy_speed * g.noise_speed,
            // Left alone by the cool: a landing blob's ripple tears the skin until the surface
            // stops moving.
            flow_gravity: s.flow_gravity,

            crust: s.crust,
            crust_form: s.crust_form,
            crust_break: s.crust_break,
            crust_form_time: s.crust_form_time,
            crack_scale: s.crack_scale * g.noise_frequency,
            crack_stretch: s.crack_stretch,
            crack_width: s.crack_width,
            crust_advect: s.crust_advect,
            crust_period: s.crust_period,
            crust_bump: s.crust_bump,
            seam_glow: s.seam_glow * flowing * g.glow,
            melt_glow: s.melt_glow * flowing * g.glow,

            pool_depth: s.pool_depth,
            depth_tint: s.depth_tint,
            translucency: s.translucency,
            ambient: s.ambient,
            specular: s.specular,
            shininess: s.shininess,
            fresnel: s.fresnel * g.fresnel,
            env_intensity: s.env_intensity,
            sky_intensity: s.sky_intensity,
            emissive: s.emissive * flowing,
            glow: s.pool_glow * g.glow,
            normal_eps: s.normal_eps,

            color_deep: s.color_deep,
            color_shallow: s.color_shallow,
            color_crust: s.color_crust,
            color_seam: s.color_seam,
            color_hot: s.color_hot,
            color_spec: s.color_spec,
            color_sky: s.color_sky,
            ..default()
        };
        // Kept in step with the swell, so a pool that hasn't opened isn't drawn.
        self.pool.set_visible(fx, liquid.fill > 0.001 && liquid.opacity > 0.001);
        self.pool.update(fx, c.age, &liquid);

        // The fount: launched from the middle of the pool (a centimetre of line, the least the
        // module takes).
        self.blobs.set_basis(centre, c.direction, c.side, 0.01);
        let p = ProjectileParams {
            mode: FlightMode::Arc,
            stagger: Stagger::Hash,
            count: if c.phase == CastPhase::Travel { 0.0 } else { (s.blobs.round()).min(MAX_BLOBS as f32) },
            radius: s.blob_radius,
            size_jitter: s.blob_size_jitter * g.randomness,
            stretch: s.blob_stretch,
            align: s.blob_align,
            spin: s.blob_spin,
            flash: s.blob_flash,

            hand_forward: s.fount_forward,
            hand_side: s.fount_side,
            hand_height: s.fount_height,

            land_height: s.pool_height,
            land_in_zone: true,
            zone_radius: s.zone_radius * s.blob_reach,
            zone_bias: s.blob_bias,

            path_curve: s.blob_path_curve,
            apex: s.blob_apex,
            apex_curve: s.blob_apex_curve,
            weave_side: s.blob_weave_side,
            weave_up: s.blob_weave_up,
            weave_turns: s.blob_weave_turns,
            weave_turns_up: s.blob_weave_turns,
            weave_decay: s.blob_weave_decay,

            flight_time: s.blob_flight,
            speed_jitter: s.blob_speed_jitter,
            lead: s.blob_lead,
            window: s.blob_window,
            fill_bias: s.blob_fill_bias,
            fill_scatter: s.blob_fill_scatter,
            hash_cell: s.blob_hash_cell,
            linger: s.blob_linger,
            sink: s.blob_sink,

            trail_span: s.blob_trail_span,
            trail_burn: s.blob_trail_burn,
            trail_width: s.blob_trail_width,
            trail_taper: s.blob_trail_taper,
            trail_lift: s.blob_trail_lift,
            trail_opacity: s.blob_trail_opacity * g.opacity * flowing,
            trail_glow: s.blob_trail_glow * g.glow,
            trail_core: s.blob_trail_core,
            trail_head_bias: s.blob_trail_head_bias,
            trail_noise: s.blob_trail_noise * g.turbulence,
            trail_noise_scale: s.blob_trail_noise_scale * g.noise_frequency,
            trail_noise_speed: s.blob_trail_noise_speed * g.noise_speed,
            trail_soft_fade: s.blob_trail_soft_fade,
            ..default()
        };
        magma_blob_uniforms(s, g).set(fx.shapes.get_mut(self.blobs.body()));
        self.blobs.set_trail_colors(s.color_blob_trail_a, s.color_blob_trail_b, s.color_blob_trail_c, Some(s.color_blob_trail_d));
        self.blobs.sync_geometry(&shape_key(s), || blob_mesh(s));
        // Blob time starts when the floor splits.
        self.blobs.update(fx, (c.age - self.found_at).max(0.0), &p);
        self.live = self.blobs.count();

        // The ripples the fount punches, straight after both updates.
        for k in 0..self.blobs.arrival_count() {
            let index = self.blobs.arrivals[k];
            let hit = self.blobs.land_point(index);
            self.pool.ripple_at_world(hit, s.ripple_strength, Some(c.age));
            self.splash_fx(s, fx, hit);
        }

        // The shimmer: held through the first part of the cool, then let go.
        self.haze.set_anchor(centre.with_y(s.pool_height));
        let haze_out = saturate((c.fade_time - s.haze_hold) / s.haze_fade.max(0.02));
        self.haze.update(
            fx,
            &DistortionParams {
                width: s.zone_radius * 2.0 * s.haze_width,
                height: s.haze_height,
                strength: s.haze_strength * (1.0 - haze_out) * fill,
                opacity: s.haze_opacity,
                frequency: s.haze_frequency * g.noise_frequency,
                speed: s.haze_speed * g.noise_speed,
                source_bias: s.haze_source_bias,
                spread: s.haze_spread,
                vertical: s.haze_vertical,
                flicker: s.haze_flicker,
                depth_reject: s.haze_depth_reject,
                depth_fade: s.haze_depth_fade,
                perspective: s.haze_perspective,
                perspective_ref: s.haze_perspective_ref,
                seed: self.seed,
                ..default()
            },
        );

        // The particle systems.
        let spatter = fx.particles.sys(self.spatter);
        spatter.set_gradient(s.color_spatter_a, s.color_spatter_b, s.color_spatter_c, Some(s.color_spatter_d));
        spatter.u.gravity = Vec3::new(0.0, s.spatter_gravity, 0.0);
        spatter.u.size_scale = s.spatter_size * g.particle_size * 7.0;
        spatter.u.life_scale = s.spatter_lifetime * 0.5 * g.particle_lifetime;
        spatter.u.speed_scale = g.particle_speed;
        spatter.u.opacity = g.opacity;
        spatter.u.glow = s.melt_glow * 0.8 * g.glow;
        spatter.u.turbulence = s.spatter_turbulence * g.turbulence;

        let cinders = fx.particles.sys(self.cinders);
        cinders.set_gradient(s.color_cinder_a, s.color_cinder_b, s.color_cinder_c, Some(s.color_cinder_d));
        cinders.u.gravity = Vec3::new(0.0, s.cinder_gravity, 0.0);
        cinders.u.size_scale = s.cinder_size * g.particle_size * 7.0;
        cinders.u.life_scale = s.cinder_lifetime * 0.5 * g.particle_lifetime;
        cinders.u.speed_scale = g.particle_speed;
        cinders.u.opacity = g.opacity;

        let smoke = fx.particles.sys(self.smoke);
        smoke.set_gradient(s.color_smoke_a, s.color_smoke_b, s.color_smoke_c, Some(s.color_smoke_d));
        smoke.u.gravity = Vec3::new(0.0, s.smoke_rise, 0.0);
        smoke.u.size_scale = s.smoke_size * g.particle_size;
        smoke.u.life_scale = s.smoke_lifetime * 0.5 * g.particle_lifetime;
        smoke.u.speed_scale = s.smoke_speed * g.particle_speed;
        smoke.u.opacity = s.smoke_opacity * g.opacity;
        smoke.u.turbulence = 0.45 * g.turbulence;

        // The light, sitting on the surface.
        c.position = centre.with_y(s.pool_height + s.light_height);
        self.flicker = s.light_flicker;
        self.flicker_speed = s.light_flicker_speed;

        self.fount_gate = fount;
    }

    /// A point on the pool's surface, `r` a 0..1 share of the radius.
    fn surface_point(s: &Settings, c: &CastCtx, fx: &mut Fx, r: f32) -> Vec3 {
        let centre = Self::centre(c);
        let angle = fx.rand() * TAU;
        let radius = s.zone_radius * Self::fill(s, c) * r;
        Vec3::new(centre.x + angle.cos() * radius, s.pool_height, centre.z + angle.sin() * radius)
    }

    /// Spatter, cinders and smoke coming off the surface while the fount runs.
    fn surface_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let gate = self.fount_gate;

        let spatter_count = (self.spatter_emitter.tick(dt, s.spatter_rate * gate, g) as f32 * g.particle_count).round() as usize;
        if spatter_count > 0 {
            // Crowded towards the middle, where the feed is.
            let r = fx.rand() * fx.rand();
            let position = Self::surface_point(s, c, fx, r);
            fx.emit(self.spatter, spatter_count, Emit { position, radius: s.zone_radius * 0.12, direction: Some(Vec3::Y), speed: s.spatter_speed, speed_variance: 0.85, spread: 0.6, size: 0.14, size_variance: 0.7, life: s.spatter_lifetime, life_variance: 0.55, spin: 0.0, ..default() });
        }

        let cinder_count = (self.cinder_emitter.tick(dt, s.cinder_rate * gate, g) as f32 * g.particle_count).round() as usize;
        if cinder_count > 0 {
            let r = fx.rand_range(0.4, 1.0);
            let position = Self::surface_point(s, c, fx, r);
            fx.emit(self.cinders, cinder_count, Emit { position, radius: s.zone_radius * 0.2, direction: Some(Vec3::Y), speed: s.cinder_speed, speed_variance: 0.8, spread: 0.85, size: 0.1, size_variance: 0.7, life: s.cinder_lifetime, life_variance: 0.5, spin: 9.0, ..default() });
        }

        // Smoke keeps coming off a cooling slab: gated on the pool being open.
        let smoke_gate = Self::fill(s, c);
        let smoke_count = (self.smoke_emitter.tick(dt, s.smoke_rate * smoke_gate, g) as f32 * g.particle_count).round() as usize;
        if smoke_count > 0 {
            let r = fx.rand().sqrt();
            let position = Self::surface_point(s, c, fx, r);
            fx.emit(self.smoke, smoke_count, Emit { position, radius: s.zone_radius * 0.35, direction: Some(Vec3::Y), speed: s.smoke_speed, speed_variance: 0.7, spread: 0.95, size: 1.0, size_variance: 0.5, life: s.smoke_lifetime, life_variance: 0.4, spin: 0.3, ..default() });
        }
    }

    /// The little crown of droplets a blob throws where it goes back in.
    fn splash_fx(&self, s: &Settings, fx: &mut Fx, point: Vec3) {
        let count = (s.spatter_on_landing * fx.g.particle_count).round();
        if count <= 0.0 {
            return;
        }
        fx.emit(
            self.spatter,
            count as usize,
            Emit { position: point, radius: s.blob_radius * 1.4, direction: Some(Vec3::Y), speed: s.spatter_speed * 0.85, speed_variance: 0.9, spread: 1.0, size: 0.1, size_variance: 0.8, life: s.spatter_lifetime * 0.7, life_variance: 0.5, spin: 0.0, ..default() },
        );
    }
}

impl Ability for Magma {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // The pool: a heightfield is a solid, so its crests hide its far side.
        let pool = LiquidSurface::new(fx, LiquidOptions { segments: POOL_SEGMENTS, mode: LiquidMode::Pool, depth_write: true, double_side: true, render_order: 3.0, name: "magma.pool".into() });

        // The fount.
        let file = file_settings();
        let blobs = Projectile::new(fx, magma_blob_shape(blob_mesh(&file)), ProjectileOptions { capacity: MAX_BLOBS, trail: true, trail_nodes: 26, trail_additive: true, render_order: 6.0, cast_shadow: false, ..default() });

        // The shimmer (HEAT stands upright).
        let haze = DistortionField::new(fx, DistortionOptions { mode: DistortionMode::Heat, name: "magma.haze".into(), ..default() });

        // Droplets thrown off the fount and every landing: the melt in the air, as light.
        let spatter = fx.particles.get("magma.spatter", ParticleOptions { capacity: 3000, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.35, ..default() });
        let u = &mut fx.particles.sys(spatter).u;
        u.drag = 1.2;
        u.end_size = 0.25;
        u.size_in = 0.05;
        u.fade_in = 0.05;
        u.fade_out = 0.5;

        // Chips that have already chilled: solid rock against the glow.
        let cinders = fx.particles.get("magma.cinders", ParticleOptions { capacity: 1400, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(cinders).u;
        u.drag = 0.35;
        u.end_size = 0.7;
        u.fade_out = 0.65;

        let smoke = fx.particles.get("magma.smoke", ParticleOptions { capacity: 1800, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.2, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 2.0;
        u.end_size = 3.4;
        u.size_in = 0.16;
        u.fade_in = 0.22;
        u.fade_out = 0.3;

        Magma {
            pool,
            blobs,
            haze,
            spatter,
            cinders,
            smoke,
            spatter_emitter: RateEmitter::default(),
            cinder_emitter: RateEmitter::default(),
            smoke_emitter: RateEmitter::default(),
            seed: 0.0,
            found_at: 0.0,
            live: 0,
            fount_gate: 0.0,
            flicker: file.light_flicker,
            flicker_speed: file.light_flicker_speed,
        }
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    /// The long hold: the fount runs for the whole of it.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.1)
    }

    /// The cool.
    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.1)
    }

    /// A slow, heavy gutter.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        let step = (c.age * self.flicker_speed.max(1.0)).floor();
        let noise = ((step * 127.1).sin() * 43758.5453).abs() % 1.0;
        1.0 - saturate(self.flicker) * noise
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.spatter_emitter.reset();
        self.cinder_emitter.reset();
        self.smoke_emitter.reset();
        self.found_at = 0.0;
        self.live = 0;

        self.seed = fx.rand() * 100.0;
        self.blobs.reset(fx);
        self.blobs.roll(fx, Some(self.seed));
        self.pool.reset(fx);
        self.pool.set_visible(fx, true);
        self.haze.set_visible(fx, true);

        self.sync(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx);
        self.surface_fx(s, c, fx, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        // Everything the fount does is measured from here.
        self.found_at = c.age;

        let centre = Self::centre(c);
        let surface = centre.with_y(s.pool_height);

        // The shell of burning gas as the floor gives way.
        fx.burst(
            BurstMode::Fire,
            surface,
            BurstOptions {
                radius: s.burst_size * 0.2,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.8,
                intensity: s.burst_intensity,
                opacity: 0.9,
                fresnel: 1.3,
                displace: 0.85,
                squash: 0.65,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        // The ring across the floor.
        fx.decal(DecalType::Shockwave, centre, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.7, width: 0.07, intensity: 1.0, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        // Scorched rock outside the waterline: evenly spaced with a jittered bearing.
        let marks = s.scorch_marks.round().max(0.0) as usize;
        for i in 0..marks {
            let angle = ((i as f32 + fx.rand_range(-0.35, 0.35)) / marks as f32) * TAU;
            let radius = s.zone_radius * fx.rand_range(0.85, 1.25);
            let pos = Vec3::new(centre.x + angle.cos() * radius, 0.0, centre.z + angle.sin() * radius);
            let size = s.scorch_radius * fx.rand_range(0.7, 1.3);
            fx.decal(DecalType::Scorch, pos, DecalOptions { radius: size, life: s.scorch_life, intensity: s.scorch_intensity, color_a: Some(s.color_scorch), color_b: Some(s.color_scorch_ember), height: 0.014, ..default() });
        }

        // The first throw.
        let throw = Emit { position: centre.with_y(s.pool_height + s.fount_height), radius: s.zone_radius * 0.2, direction: Some(Vec3::Y), speed_variance: 0.9, size_variance: 0.8, life_variance: 0.6, ..default() };
        fx.emit(self.spatter, (s.burst_spatter * g.particle_count).round() as usize, Emit { speed: s.spatter_speed * 1.8, spread: 0.7, size: 0.16, life: s.spatter_lifetime * 1.3, spin: 0.0, ..throw });
        fx.emit(self.cinders, (s.burst_cinders * g.particle_count).round() as usize, Emit { speed: s.cinder_speed * 1.6, spread: 0.95, size: 0.12, life: s.cinder_lifetime, spin: 11.0, ..throw });

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.1 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, _t: f32) {
        self.sync(s, c, fx);
        self.surface_fx(s, c, fx, dt);
        // The ground shakes while the fount plays.
        fx.rumble(s.rumble * self.fount_gate * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 0;
        self.fount_gate = 0.0;
        self.blobs.reset(fx);
        self.pool.reset(fx);
        self.haze.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Magma>("magma");
}
