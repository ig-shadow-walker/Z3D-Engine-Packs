//! Skyfracture: the effect arrives before the cause (the reference's `SkyfractureAbility`).
//!
//! A white fracture pattern inks itself across the floor along the cast line with nothing above
//! it: no shake, no dust, no light in the sky. `sky_gap` later the sky splits along the same
//! shape, and `pressure_gap` after that the pressure arrives.
//!
//! The floor pattern and the sky pattern are the same pattern in plan view. A crack is a pure
//! function of the seed and the trunk's ends, so two strips given the same seed, the same branch
//! settings and two parallel trunks of the same length make the same geometry, one moved in y.
//! The floor copy is placed far enough below the floor that no branch can reach back up, and the
//! strip's floor clamp then lands every vertex on `ground_height` without touching x or z: an
//! exact projection from above.
//!
//! They are two strips, not two roles of one: the per-filament roll reads the filament's index
//! across the whole strip, so a second role would roll a different fracture.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Skyfracture as Settings, SpellbookSettings};
use crate::shell_block;
use crate::vfx::filament_paths::{FilamentLook, FilamentOptions, FilamentPaths};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::shell::{Shell, ShellMode, ShellOptions, ShellState};

pub struct Skyfracture {
    /// Beat one: built first and drawn first.
    floor_paths: FilamentPaths,
    sky_paths: FilamentPaths,
    /// The wet stone. Laid over the floor, not added to it: the floor under the fracture has to
    /// go darker and glossier for the white filaments to read as a reflection lying in something.
    wet: GroundField,
    /// Beat three: a nearly invisible shell, centred on the line.
    wave: Shell,
    /// Beat three only.
    dust: ParticleId,
    /// Beat two: what falls out of a hole in the sky.
    glint: ParticleId,
    dust_emitter: RateEmitter,
    glint_emitter: RateEmitter,
    /// Both copies read the same one.
    seed: f32,
    /// The cast's age when the front landed.
    landed_at: f32,
    /// Latched so the sky's one-shot goes on one frame, and the pressure's.
    tore: bool,
    burst: bool,
    /// Filaments drawn now.
    live: usize,
}

/// What differs between the two copies' looks.
struct Own {
    width: f32,
    glow_width: f32,
    glow_opacity: f32,
    flicker: f32,
    flicker_speed: f32,
    strand_flash: f32,
    core_sharp: f32,
    glow_falloff: f32,
    soft_fade: f32,
    opacity: f32,
    glow: f32,
    color_core: Vec3,
    color_inner: Vec3,
    color_outer: Vec3,
    color_halo: Vec3,
}

impl Skyfracture {
    /// The trunk's start in plan, on the floor.
    fn plan_from(s: &Settings, c: &CastCtx) -> Vec3 {
        c.origin + c.direction * s.crack_lead
    }

    /// The trunk's end in plan, on the floor.
    fn plan_to(c: &CastCtx) -> Vec3 {
        c.point_at(1.0)
    }

    /// How far below the floor the flattened copy has to sit for the floor clamp to be an exact
    /// projection. A crack walks two generations: a first branch's tip is `len * length_frac`
    /// from its root and a second's `len * length_frac^2 * depth_falloff` further, so the worst
    /// case in y is the sum, with the sag's bow on top. The kink can't add to it: the floor copy
    /// runs with no ground damping, so its kink has no y at all.
    fn sink_depth(s: &Settings, c: &CastCtx) -> f32 {
        let span = c.length.max(0.1);
        let f = s.crack_length_frac.max(0.0);
        let reach = span * (f + f * f * s.crack_depth_falloff.max(0.0));
        reach + s.sky_sag.abs() + s.ground_clearance.max(0.0)
    }

    /// One copy's look. The kink group and the restrike clock come from the shared settings for
    /// both copies: with no ground damping the floor copy drops the vertical half of the kink
    /// and keeps the plan half identical to the sky's.
    fn look(s: &Settings, g: &SpellbookSettings, own: Own) -> FilamentLook {
        FilamentLook {
            jitter: s.crack_jitter,
            jitter_scale: s.crack_jitter_scale,
            octaves: s.crack_octaves,
            jitter_falloff: s.crack_jitter_falloff,
            crawl: s.crack_crawl,
            pinch: s.crack_pinch,
            restrike: s.crack_restrike,
            width: own.width,
            glow_width: own.glow_width,
            glow_opacity: own.glow_opacity,
            flicker: own.flicker,
            flicker_speed: own.flicker_speed,
            strand_flash: own.strand_flash,
            core_sharp: own.core_sharp,
            glow_falloff: own.glow_falloff,
            soft_fade: own.soft_fade,
            opacity: own.opacity,
            glow: own.glow,
            color_core: own.color_core,
            color_inner: own.color_inner,
            color_outer: own.color_outer,
            color_halo: own.color_halo,
            randomness: g.randomness,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            glow_scale: g.glow,
        }
    }

    /// The live settings and the three beats, into everything. `floor_t`: how much of the floor
    /// pattern has inked. `sky_t`: how much of the sky has torn open. `wave_t`: the pressure
    /// front's own life. `heal`: the way back to an undisturbed room. All 0..1.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, floor_t: f32, sky_t: f32, wave_t: f32, heal: f32) {
        let g = fx.g;

        let count = s.crack_count.round().max(1.0);
        self.live = count as usize;
        let master = 1.0 - ease::in_cubic(heal);

        let mut from = Self::plan_from(s, c);
        let mut to = Self::plan_to(c);
        let mut mid = (from + to) * 0.5;

        // Beat one: the floor copy, sunk and then clamped.
        let sink = s.ground_height - Self::sink_depth(s, c);
        from.y = sink;
        to.y = sink;

        self.floor_paths
            .role(0)
            .set_count(count)
            // No bow on the floor copy: the sag only moves y, which the clamp flattens.
            .crack(from, to, s.crack_angle, s.crack_length_frac, s.crack_depth_falloff, s.crack_spread, s.crack_start, 0.0, s.crack_fork_bias)
            // No ground damping: the kink keeps its plan offset and loses its y.
            .style(1.0, 1.0, 0.0, 0.0)
            .ends(0.0, 1.0, 0.0, 1.0)
            .draw(floor_t * (1.0 + s.floor_tip_length * 2.0), s.floor_tip_length, s.ground_height, s.floor_tip_glow);

        let floor_look = Self::look(
            s,
            g,
            Own {
                width: s.floor_width,
                glow_width: s.floor_glow_width,
                glow_opacity: s.floor_glow_opacity,
                flicker: s.floor_flicker,
                flicker_speed: s.floor_flicker_speed,
                strand_flash: s.floor_strand_flash,
                core_sharp: s.floor_core_sharp,
                glow_falloff: s.floor_glow_falloff,
                soft_fade: s.floor_soft_fade,
                opacity: s.floor_opacity,
                // The reflection brightens when there is something to reflect.
                glow: s.floor_glow + s.floor_sky_boost * sky_t,
                color_core: s.color_floor_core,
                color_inner: s.color_floor_inner,
                color_outer: s.color_floor_outer,
                color_halo: s.color_floor_halo,
            },
        );
        self.floor_paths.sync(fx, &floor_look, master, self.seed);

        // Beat two: the same crack, lifted. One height at both ends: a tilted trunk would give
        // the crack a different frame to branch off.
        from.y = s.sky_height;
        to.y = s.sky_height;

        self.sky_paths
            .role(0)
            .set_count(count)
            .crack(from, to, s.crack_angle, s.crack_length_frac, s.crack_depth_falloff, s.crack_spread, s.crack_start, s.sky_sag, s.crack_fork_bias)
            .style(1.0, 1.0, 0.0, 1.0)
            .ends(0.0, 1.0, 0.0, 1.0)
            .draw(sky_t * (1.0 + s.sky_tip_length * 2.0), s.sky_tip_length, -1e4, s.sky_tip_glow);

        let sky_look = Self::look(
            s,
            g,
            Own {
                width: s.sky_width,
                glow_width: s.sky_glow_width,
                glow_opacity: s.sky_glow_opacity,
                flicker: s.sky_flicker,
                flicker_speed: s.sky_flicker_speed,
                strand_flash: s.sky_strand_flash,
                core_sharp: s.sky_core_sharp,
                glow_falloff: s.sky_glow_falloff,
                soft_fade: s.sky_soft_fade,
                opacity: s.sky_opacity,
                glow: s.sky_glow,
                color_core: s.color_sky_core,
                color_inner: s.color_sky_inner,
                color_outer: s.color_sky_outer,
                color_halo: s.color_sky_halo,
            },
        );
        // `sky_t` gates the draw; this gates the whole strip, so its halo isn't sitting in the
        // sky at no length before the gap has run out.
        self.sky_paths.sync(fx, &sky_look, master * if sky_t > 0.0 { 1.0 } else { 0.0 }, self.seed);

        // The wet stone under all of it.
        mid.y = 0.0;
        self.wet.update(
            fx,
            &GroundParams {
                centre: Some(mid),
                // The field's own +Z is downrange, so the yaw is the cast's bearing.
                yaw: c.direction.x.atan2(c.direction.z),
                height: s.ground_height * 0.5,
                radius: (c.length * 0.5 * s.wet_span + s.wet_margin).max(0.5),
                grow: floor_t,
                recede: heal,
                fade: master,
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
                lift: s.wet_lift,
                depth: s.wet_depth,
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

        // Beat three: the pressure front.
        let state = ShellState { origin: Some(mid), axis: Some(Vec3::Y), side: Some(c.side), span: c.length, t: wave_t, fade: master * if wave_t > 0.0 { 1.0 } else { 0.0 }, seed: self.seed };
        self.wave.sync(fx, &shell_block!(s, wave), &state);

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = 0.4 * g.turbulence;

        let glint = fx.particles.sys(self.glint);
        glint.set_gradient(s.color_glint_a, s.color_glint_b, s.color_glint_c, Some(s.color_glint_d));
        glint.u.gravity = Vec3::new(0.0, s.glint_fall, 0.0);
        glint.u.size_scale = s.glint_size * g.particle_size * 7.0;
        glint.u.life_scale = s.glint_lifetime * 0.5 * g.particle_lifetime;
        glint.u.speed_scale = g.particle_speed;
        glint.u.opacity = g.opacity;
        glint.u.glow = 1.4 * g.glow;
        glint.u.turbulence = s.glint_turbulence * g.turbulence;
    }

    /// Motes shaken loose along the sky fracture and falling out of it.
    fn glint_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let count = (self.glint_emitter.tick(dt, s.glint_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }

        let position = c.point_at(fx.rand_range(0.02, 1.0)).with_y(s.sky_height);
        fx.emit(
            self.glint,
            count,
            Emit { position, radius: c.length * 0.22, direction: Some(Vec3::NEG_Y), speed: s.glint_speed, speed_variance: 0.8, spread: 0.9, size: 0.1, size_variance: 0.7, life: s.glint_lifetime, life_variance: 0.55, spin: 0.0, ..default() },
        );
    }

    /// The one-shot on the frame the sky opens.
    fn glint_burst(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, count: usize) {
        if count == 0 {
            return;
        }
        let position = c.point_at(0.5).with_y(s.sky_height);
        fx.emit(
            self.glint,
            count,
            Emit { position, radius: c.length * 0.45, direction: Some(Vec3::NEG_Y), speed: s.glint_speed * 1.8, speed_variance: 0.9, spread: 1.0, size: 0.13, size_variance: 0.8, life: s.glint_lifetime * 1.4, life_variance: 0.6, spin: 0.0, ..default() },
        );
    }

    /// Dust lifted off the floor by the pressure front, at the radius the shell has reached.
    fn dust_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, wave_t: f32, scale: f32) {
        let g = fx.g;
        let count = (self.dust_emitter.tick(dt, s.dust_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }

        let radius = self.wave.radius();
        // Around the ring, not inside it.
        let theta = fx.rand_range(0.0, TAU);
        let r = radius * fx.rand_range(0.82, 1.0);
        let mut position = c.point_at(0.5);
        position.x += theta.cos() * r;
        position.z += theta.sin() * r;
        position.y = 0.1;

        fx.emit(
            self.dust,
            count,
            Emit {
                position,
                radius: (radius * 0.1).clamp(0.2, 2.5),
                direction: Some(Vec3::new(theta.cos() * 0.6, 1.0, theta.sin() * 0.6).normalize()),
                speed: s.dust_speed * (1.0 - wave_t * 0.5),
                speed_variance: 0.75,
                spread: 0.7,
                size: 1.1,
                size_variance: 0.5,
                life: s.dust_lifetime,
                life_variance: 0.45,
                spin: 0.35,
                ..default()
            },
        );
    }
}

impl Ability for Skyfracture {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // Both strips get the same samples and capacity, so a filament's index means the same
        // thing in both, which keeps the seeds lined up.
        let floor_paths = FilamentPaths::new(fx, FilamentOptions { samples: 96, capacity: 24, render_order: 8.0 });
        let sky_paths = FilamentPaths::new(fx, FilamentOptions { samples: 96, capacity: 24, render_order: 12.0 });

        let wet = GroundField::new(fx, GroundOptions { mode: GroundMode::Wet, additive: false, name: Some("skyfracture.wet".into()), ..default() });

        let wave = Shell::new(fx, ShellOptions { mode: ShellMode::Pressure, prefix: "wave".into(), render_order: 14.0, ..default() });

        let dust = fx.particles.get("skyfracture.dust", ParticleOptions { capacity: 2000, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 1.7;
        u.end_size = 3.4;
        u.size_in = 0.1;
        u.fade_in = 0.14;
        u.fade_out = 0.35;

        let glint = fx.particles.get("skyfracture.glint", ParticleOptions { capacity: 1400, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(glint).u;
        u.drag = 0.9;
        u.end_size = 0.2;
        u.size_in = 0.05;
        u.fade_in = 0.05;
        u.fade_out = 0.5;

        Skyfracture {
            floor_paths,
            sky_paths,
            wet,
            wave,
            dust,
            glint,
            dust_emitter: RateEmitter::default(),
            glint_emitter: RateEmitter::default(),
            seed: 0.0,
            landed_at: 0.0,
            tore: false,
            burst: false,
            live: 0,
        }
    }

    fn instance_count(&self) -> usize {
        // Both copies, both passes.
        self.live * 4
    }

    /// The whole reversed sequence happens inside the impact phase, so the phase is at least as
    /// long as the sequence.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        let total = s.sky_gap + s.sky_draw + s.pressure_gap + s.pressure_rise + s.lifetime;
        (total * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.glint_emitter.reset();

        self.seed = fx.rand() * 100.0;
        self.landed_at = 0.0;
        self.tore = false;
        self.burst = false;
        self.live = 0;

        self.wet.set_visible(fx, true);
        self.wave.set_visible(fx, true);
        self.floor_paths.set_visible(fx, true);
        self.sky_paths.set_visible(fx, true);

        self.sync(s, c, fx, 0.0, 0.0, 0.0, 0.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        // Beat one, and nothing else.
        self.sync(s, c, fx, c.u, 0.0, 0.0, 0.0);

        c.position = c.point_at(c.u).with_y(s.ground_height);

        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    /// The only thing that happens when the front lands is that a clock starts.
    fn on_impact(&mut self, _s: &Settings, c: &mut CastCtx, _fx: &mut Fx) {
        self.landed_at = c.age;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let g = fx.g;

        let since = (c.age - self.landed_at).max(0.0);
        let heal = saturate(t - 1.0);

        let sky_t = saturate((since - s.sky_gap) / s.sky_draw.max(0.01));
        let wave_t = saturate((since - s.sky_gap - s.sky_draw - s.pressure_gap) / s.pressure_rise.max(0.01));

        self.sync(s, c, fx, 1.0, sky_t, wave_t, heal);

        // The light climbs to the fracture as it opens.
        c.position = c.point_at(0.5).with_y(lerp(s.ground_height, s.sky_height * 0.75, ease::out_quad(sky_t)));

        // Beat two's one-shot.
        if !self.tore && sky_t > 0.0 {
            self.tore = true;
            fx.flash(s.color_sky_flash, s.sky_flash * g.explosion_intensity);
            c.light_boost = s.light_intensity * 0.9 * g.explosion_intensity;
            self.glint_burst(s, c, fx, (s.glint_burst * g.particle_count).round().max(0.0) as usize);
        }

        // Beat three's one-shot.
        if !self.burst && wave_t > 0.0 {
            self.burst = true;
            fx.shake(s.pressure_shake * g.explosion_intensity * g.camera_shake);
            c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
        }

        // The two continuous emitters, each gated by its own beat.
        if sky_t > 0.0 {
            self.glint_fx(s, c, fx, dt, sky_t * (1.0 - heal));
        }
        if wave_t > 0.0 {
            self.dust_fx(s, c, fx, dt, wave_t, (1.0 - wave_t * 0.4) * (1.0 - heal));
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 0;
        self.floor_paths.clear(fx);
        self.sky_paths.clear(fx);
        self.wet.set_visible(fx, false);
        self.wave.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Skyfracture>("skyfracture");
}
