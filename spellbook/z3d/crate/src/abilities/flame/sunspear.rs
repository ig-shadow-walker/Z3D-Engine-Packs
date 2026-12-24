//! Sunspear: a white-fire javelin is thrown on an arc and the air behind it bends (the
//! reference's `SunspearAbility`): a heat `DistortionField` rides the spear, so the floor and
//! whatever stands behind the flight path warp as it goes past. On landing the spear is gone and
//! a sun disc opens flat on the floor with corona filaments licking off its rim: a hard flash,
//! then a long slow bloom-out over `discFade`.
//!
//! The wake is one emitter with two jobs: in flight it rides the spear, on landing it walks
//! (over `discWakeSettle`) out to the disc's width and stays, so the floor keeps boiling round
//! the sun. The javelin's clock is the cast's own front, so it lands on the frame the impact
//! fires. The corona is placed against the radius the disc worked out this frame.
//!
//! A cast keeps one seed and the moment of landing.

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::geometry::{CrystalOptions, create_crystal_geometry};
use crate::materials::sunspear::{sunspear_shape, sunspear_uniforms};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellSettings, SpellbookSettings, Sunspear as Settings};
use crate::shell_block;
use crate::uniforms::Uniforms;
use crate::vfx::distortion::{DistortionFacing, DistortionField, DistortionMode, DistortionOptions, DistortionParams};
use crate::vfx::filament_paths::{FilamentLook, FilamentOptions, FilamentPaths};
use crate::vfx::projectile::{FlightMode, Projectile, ProjectileOptions, ProjectileParams, Stagger};
use crate::vfx::shell::{Shell, ShellMode, ShellOptions, ShellState};

/// Samples along one corona filament.
const CORONA_SAMPLES: usize = 48;
/// The most corona filaments across both roles.
const CORONA_CAPACITY: usize = 48;

/// The crowd of short arcs travelling round the rim.
const ROLE_FLARE: usize = 0;
/// The handful of long ones going the other way.
const ROLE_LICK: usize = 1;

/// The javelin in unit space: a tapered faceted prism slid down half a unit and doubled in
/// height, so the butt is at y = -1 and the point at +1, about the middle the Projectile scales
/// and aligns from.
fn spear_mesh(c: &Settings) -> Mesh {
    create_crystal_geometry(&CrystalOptions { seed: 3.1, sides: c.spear_sides.round().clamp(3.0, 9.0), taper: c.spear_taper, roughness: c.spear_rough, bend: c.spear_bend })
        .translated_by(Vec3::new(0.0, -0.5, 0.0))
        .scaled_by(Vec3::new(1.0, 2.0, 1.0))
}

/// Everything `spear_mesh` reads: a change rebuilds the spear.
fn shape_key(c: &Settings) -> String {
    format!("{}|{}|{}|{}", c.spear_sides.round(), c.spear_taper, c.spear_rough, c.spear_bend)
}

/// The spell's settings as its own file has them: the spear made before any cast reads these.
fn file_settings() -> Settings {
    let mut s = Settings::default();
    if let Ok(table) = include_str!("../../../../assets/spells/sunspear.spell.toml").parse::<toml::Table>() {
        if let Some(t) = table.get("settings").and_then(|t| t.as_table()) {
            s.apply(t);
        }
    }
    s
}

pub struct Sunspear {
    /// The javelin: one body, one trail.
    spear: Projectile,
    /// The bent air: it rides the spear, then stands over the disc.
    wake: DistortionField,
    /// The sun on the floor.
    disc: Shell,
    /// The corona: two roles.
    corona: FilamentPaths,
    /// White fire shed off the shaft, and thrown out of the landing.
    embers: ParticleId,
    /// Haze off the scorched disc.
    smoke: ParticleId,
    /// What drifts up out of the disc while it blooms out.
    motes: ParticleId,
    ember_emitter: RateEmitter,
    smoke_emitter: RateEmitter,
    mote_emitter: RateEmitter,
    /// Rolled per cast, so two throws don't draw the same corona.
    seed: f32,
    /// The moment the spear landed (the cast's age then).
    impact_at: f32,
}

impl Sunspear {
    /// Where the spear lands, and where the sun opens.
    fn impact_point(cast: &CastCtx) -> Vec3 {
        cast.point_at(1.0).with_y(0.0)
    }

    /// The spear's clock: the cast's own front while it is in the air, so it lands on the beat.
    /// Afterwards it runs on in units of `wakeBurn` seconds, which pulls the trail's tail up to
    /// its head.
    fn spear_clock(&self, c: &Settings, cast: &CastCtx) -> f32 {
        let flight = c.spear_flight.max(0.05);
        if cast.phase == CastPhase::Travel {
            return cast.u * flight;
        }
        let since = cast.age - self.impact_at;
        flight * (1.0 + since / c.wake_burn.max(0.05))
    }

    /// 0..1 through the disc's whole life: what the Shell expands against.
    fn disc_life(&self, c: &Settings, cast: &CastCtx, g: &SpellbookSettings) -> f32 {
        if cast.phase == CastPhase::Travel {
            return 0.0;
        }
        let total = self.impact_duration(c, g) + self.fade_duration(c, g);
        saturate((cast.age - self.impact_at) / total.max(0.05))
    }

    /// Flies the javelin again against the live settings.
    fn sync_spear(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let flight = c.spear_flight.max(0.05);
        let p = ProjectileParams {
            mode: FlightMode::Arc,
            stagger: Stagger::None,
            count: 1.0,
            radius: c.spear_radius,
            size_jitter: 0.0,
            stretch: c.spear_stretch,
            align: c.spear_align,
            spin: c.spear_spin * g.randomness,
            flash: c.spear_flash,

            hand_forward: c.hand_forward,
            hand_side: c.hand_side,
            hand_height: c.hand_height,
            // The spear is scaled about its middle, so the landing point is its centre: lifting
            // it by about its own half-length puts the point on the floor.
            land_height: c.land_height,
            land_in_zone: false,
            spread_side: 0.0,
            spread_forward: 0.0,

            path_curve: c.arc_curve,
            apex: c.arc_apex,
            apex_curve: c.arc_apex_curve,
            weave_side: 0.0,
            weave_up: 0.0,

            // Not seconds: the clock handed to `update` is the cast's own front (see
            // `spear_clock`).
            flight_time: flight,
            speed_jitter: 0.0,
            lead: 0.0,
            window: 0.0,
            linger: 0.0,
            sink: 0.0,

            trail_span: c.wake_span * flight,
            trail_burn: flight,
            trail_width: c.wake_trail_width,
            trail_taper: c.wake_trail_taper,
            trail_lift: c.wake_trail_lift,
            trail_opacity: c.wake_trail_opacity * g.opacity,
            trail_glow: c.wake_trail_glow * g.glow,
            trail_core: c.wake_trail_core,
            trail_head_bias: c.wake_trail_head_bias,
            trail_noise: c.wake_trail_noise * g.noise_strength,
            trail_noise_scale: c.wake_trail_noise_scale * g.noise_frequency,
            trail_noise_speed: c.wake_trail_noise_speed * g.noise_speed,
            trail_soft_fade: c.wake_trail_soft_fade,
            ..default()
        };

        self.spear.sync_geometry(&shape_key(c), || spear_mesh(c));
        self.spear.set_basis(cast.origin, cast.direction, cast.side, cast.length);
        self.spear.set_trail_colors(c.color_wake_a, c.color_wake_b, c.color_wake_c, Some(c.color_wake_d));
        let clock = self.spear_clock(c, cast);
        self.spear.update(fx, clock, &p);

        // The spear itself goes out the instant it lands; what is left is the disc.
        let fade = if cast.phase == CastPhase::Travel { 1.0 } else { 0.0 };
        let axis = self.body_axis(&p, clock);
        sunspear_uniforms(c, g, fade, axis).set(fx.shapes.get_mut(self.spear.body()));
    }

    /// The javelin's long axis in the world this frame: its +Y turned the way the Projectile
    /// turned it (the tumble, laid along the heading by `align`). The shader needs it to lean the
    /// normals as the reference's instance matrix does.
    fn body_axis(&self, p: &ProjectileParams, clock: f32) -> Vec3 {
        let d = self.spear.dice[0];
        // One body, no launch delay and no speed jitter: the clock is the seconds since it left.
        let flight = p.flight_time.max(0.02);
        let mut turn = Quat::from_axis_angle(d.axis, p.spin * d.spin * clock.max(0.0));
        let align = saturate(p.align);
        if align > 0.0 {
            let held = (clock / flight).min(1.0);
            turn = turn.slerp(Quat::from_rotation_arc(Vec3::Y, self.spear.heading_at(0, held)), align);
        }
        turn * Vec3::Y
    }

    /// The wake. `settle`: 0 while it rides the spear, 1 once it stands over the disc.
    fn sync_wake(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, settle: f32) {
        let g = fx.g;
        let k = saturate(settle);
        let impact = Self::impact_point(cast);

        // On the spear: where the body was drawn this frame, which on a lofted arc is not the
        // flat cast line.
        let mut pos = if k < 1.0 { self.spear.slot_position(0) } else { impact };
        if k > 0.0 {
            pos = pos.lerp(impact, k);
        }
        // A heat column stands on its base, so the anchor goes under the spear and the column
        // stands up through it.
        self.wake.set_anchor_xyz(pos.x, (pos.y - c.wake_height * 0.5).max(0.0), pos.z);

        // The wake cools behind the spear.
        let cooled = 1.0 - c.wake_fall * if cast.phase == CastPhase::Travel { cast.u } else { 1.0 };
        let p = DistortionParams {
            width: lerp(c.wake_width, c.disc_wake_width, k),
            height: lerp(c.wake_height, c.disc_wake_height, k),
            strength: lerp(c.wake_strength * cooled, c.disc_wake_strength, k),
            opacity: c.wake_opacity,
            seed: self.seed,
            frequency: c.wake_frequency * g.noise_frequency,
            speed: c.wake_speed * g.noise_speed,
            source_bias: c.wake_source_bias,
            spread: c.wake_spread,
            vertical: c.wake_vertical,
            flicker: c.wake_flicker,
            depth_reject: c.wake_depth_reject,
            depth_fade: c.wake_depth_fade,
            perspective: c.wake_perspective,
            perspective_ref: c.wake_perspective_ref,
            ..default()
        };
        self.wake.update(fx, &p);
    }

    /// The disc and the corona standing on its rim. `fade`: 1 while it holds, falling to 0
    /// through the bloom-out.
    fn sync_disc(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let centre = Self::impact_point(cast);

        let state = ShellState { origin: Some(centre), axis: Some(Vec3::Y), side: Some(cast.side), span: cast.length, t: self.disc_life(c, cast, g), fade, seed: self.seed };
        self.disc.sync(fx, &shell_block!(c, disc), &state);

        // The corona, placed against the radius the disc worked out.
        let radius = self.disc.radius().max(0.05);
        let centre = centre.with_y(c.disc_lift);
        let lit = if fade > 0.001 { 1.0 } else { 0.0 };

        self.corona
            .role(ROLE_FLARE)
            .set_count(c.flare_count.round() * lit)
            .rim(centre, Vec3::Y, radius * c.flare_radius, c.flare_span, c.flare_speed, c.flare_lift, c.flare_jitter, c.flare_hug, 0.0)
            // A kink free to go down buries half of every filament that runs flat.
            .style(1.0, 1.0, 1.0, 0.3)
            .ends(1.0, 1.0, 1.0, 1.0)
            .draw(2.0, 0.12, 0.0, 0.6);

        self.corona
            .role(ROLE_LICK)
            .set_count(c.lick_count.round() * lit)
            .rim(centre, Vec3::Y, radius * c.lick_radius, c.lick_span, c.lick_speed, c.lick_lift, c.lick_jitter, c.lick_hug, c.lick_phase)
            .style(1.4, 1.5, 0.85, 0.45)
            .ends(1.0, 1.0, 1.0, 1.0)
            .draw(2.0, 0.2, 0.0, 1.1);

        // The look both roles are drawn with. The roles above have to be filled first, every
        // frame: `sync` reads the counts from them.
        let look = FilamentLook {
            width: c.flare_width,
            glow_width: c.flare_glow_width,
            glow_opacity: c.flare_glow_opacity,
            jitter: c.flare_kink,
            jitter_scale: c.flare_kink_scale,
            octaves: c.flare_octaves,
            jitter_falloff: c.flare_kink_falloff,
            crawl: c.flare_crawl,
            pinch: c.flare_pinch,
            restrike: c.flare_restrike,
            flicker: c.flare_flicker,
            flicker_speed: c.flare_flicker_speed,
            strand_flash: c.flare_strand_flash,
            core_sharp: c.flare_core_sharp,
            glow_falloff: c.flare_falloff,
            soft_fade: c.flare_soft_fade,
            opacity: c.flare_opacity,
            glow: c.flare_glow,
            color_core: c.color_flare_core,
            color_inner: c.color_flare_inner,
            color_outer: c.color_flare_outer,
            color_halo: c.color_flare_halo,

            randomness: g.randomness,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            glow_scale: g.glow,
        };
        self.corona.sync(fx, &look, fade, self.seed);
    }

    /// The three particle systems.
    fn sync_particles(&mut self, c: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let embers = fx.particles.sys(self.embers);
        embers.set_gradient(c.color_ember_a, c.color_ember_b, c.color_ember_c, Some(c.color_ember_d));
        embers.u.gravity = Vec3::new(0.0, c.ember_gravity, 0.0);
        embers.u.size_scale = c.ember_size * g.particle_size * 7.0;
        embers.u.life_scale = c.ember_lifetime * 0.5 * g.particle_lifetime;
        embers.u.speed_scale = g.particle_speed;
        embers.u.opacity = g.opacity;
        embers.u.glow = c.spear_glow * 0.4 * g.glow;
        embers.u.stretch = c.ember_stretch;

        let smoke = fx.particles.sys(self.smoke);
        smoke.set_gradient(c.color_smoke_a, c.color_smoke_b, c.color_smoke_c, Some(c.color_smoke_d));
        smoke.u.gravity = Vec3::new(0.0, c.smoke_rise, 0.0);
        smoke.u.size_scale = c.smoke_size * g.particle_size;
        smoke.u.life_scale = c.smoke_lifetime * 0.5 * g.particle_lifetime;
        smoke.u.speed_scale = c.smoke_speed * g.particle_speed;
        smoke.u.opacity = c.smoke_opacity * g.opacity;
        smoke.u.turbulence = 0.4 * g.turbulence;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(c.color_mote_a, c.color_mote_b, c.color_mote_c, Some(c.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, c.mote_rise, 0.0);
        motes.u.size_scale = c.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = c.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = c.mote_speed * g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = 1.2 * g.glow;
        motes.u.turbulence = c.mote_turbulence * g.turbulence;
    }

    /// The flash at the hand as the javelin leaves it.
    fn muzzle_fx(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx) {
        let g = fx.g;

        let position = (cast.origin + cast.direction * c.hand_forward + cast.side * c.hand_side).with_y(c.hand_height);
        fx.emit(
            self.embers,
            (50.0 * g.particle_count).round() as usize,
            Emit { position, radius: 0.2, direction: Some(cast.direction), speed: c.ember_speed * 1.4, speed_variance: 0.8, spread: 0.7, size: c.ember_size * 1.2, size_variance: 0.7, life: c.ember_lifetime, life_variance: 0.5, spin: 0.0, ..default() },
        );

        fx.flash(c.color_cast_flash, c.cast_flash * g.explosion_intensity);
    }

    /// White fire coming off the shaft in flight.
    fn flight_fx(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let count = (self.ember_emitter.tick(dt, c.ember_rate, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }

        fx.emit(
            self.embers,
            count,
            Emit {
                position: self.spear.slot_position(0),
                // Along the shaft's half-length, so a longer spear sheds along more of the air
                // it passes.
                radius: c.spear_radius * c.spear_stretch * 0.6,
                direction: Some((cast.direction * -0.6).with_y(0.5).normalize()),
                speed: c.ember_speed,
                speed_variance: 0.85,
                spread: 0.9,
                size: c.ember_size,
                size_variance: 0.7,
                life: c.ember_lifetime,
                life_variance: 0.6,
                spin: 0.0,
                ..default()
            },
        );
    }

    /// Smoke and motes off the standing disc.
    fn disc_fx(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let radius = self.disc.radius().max(0.05);
        let impact = Self::impact_point(cast);

        let smoke_count = (self.smoke_emitter.tick(dt, c.smoke_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if smoke_count > 0 {
            fx.emit(
                self.smoke,
                smoke_count,
                Emit { position: impact.with_y(0.2), radius: radius * 0.9, direction: Some(Vec3::Y), speed: c.smoke_speed, speed_variance: 0.7, spread: 0.9, size: 1.0, size_variance: 0.5, life: c.smoke_lifetime, life_variance: 0.4, spin: 0.35, ..default() },
            );
        }

        let mote_count = (self.mote_emitter.tick(dt, c.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            fx.emit(
                self.motes,
                mote_count,
                // Off the rim, not the face.
                Emit { position: impact.with_y(0.12), radius: radius * 0.95, direction: Some(Vec3::Y), speed: c.mote_speed, speed_variance: 0.8, spread: 0.85, size: c.mote_size, size_variance: 0.6, life: c.mote_lifetime, life_variance: 0.5, spin: 0.0, ..default() },
            );
        }
    }
}

impl Ability for Sunspear {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let file = file_settings();

        let spear = Projectile::new(fx, sunspear_shape(spear_mesh(&file)), ProjectileOptions { capacity: 1, trail: true, trail_nodes: 32, trail_additive: true, render_order: 12.0, cast_shadow: false, ..default() });

        // Upright, not a full billboard: heat rises whatever the camera does.
        let wake = DistortionField::new(fx, DistortionOptions { mode: DistortionMode::Heat, facing: Some(DistortionFacing::Upright), name: "sunspear.wake".into(), ..default() });

        let mut disc = Shell::new(fx, ShellOptions { mode: ShellMode::Sundisc, prefix: "disc".into(), segments: 128, render_order: 14.0, ..default() });
        disc.set_visible(fx, false);

        let mut corona = FilamentPaths::new(fx, FilamentOptions { samples: CORONA_SAMPLES, capacity: CORONA_CAPACITY, render_order: 13.0 });
        corona.set_visible(fx, false);

        let embers = fx.particles.get("sunspear.embers", ParticleOptions { capacity: 4000, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(embers).u;
        u.drag = 1.5;
        u.end_size = 0.2;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.4;

        // Not additive, so it hides what is behind it.
        let smoke = fx.particles.get("sunspear.smoke", ParticleOptions { capacity: 1600, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 1.7;
        u.end_size = 3.2;
        u.size_in = 0.12;
        u.fade_in = 0.18;
        u.fade_out = 0.32;

        let motes = fx.particles.get("sunspear.motes", ParticleOptions { capacity: 1800, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.5;
        u.end_size = 0.18;
        u.size_in = 0.06;
        u.fade_in = 0.09;
        u.fade_out = 0.42;

        Sunspear { spear, wake, disc, corona, embers, smoke, motes, ember_emitter: RateEmitter::default(), smoke_emitter: RateEmitter::default(), mote_emitter: RateEmitter::default(), seed: 0.0, impact_at: 0.0 }
    }

    fn instance_count(&self) -> usize {
        self.spear.count() + self.corona.live_count()
    }

    /// The disc holds at full brightness.
    fn impact_duration(&self, c: &Settings, g: &SpellbookSettings) -> f32 {
        (c.disc_hold * g.lifetime).max(0.1)
    }

    /// Then the long slow bloom-out.
    fn fade_duration(&self, c: &Settings, _g: &SpellbookSettings) -> f32 {
        c.disc_fade.max(0.1)
    }

    fn on_spawn(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        self.ember_emitter.reset();
        self.smoke_emitter.reset();
        self.mote_emitter.reset();
        self.spear.reset(fx);
        self.corona.clear(fx);

        self.seed = fx.rand() * 100.0;
        self.impact_at = 0.0;
        self.spear.roll(fx, Some(self.seed));

        self.disc.set_visible(fx, false);
        self.corona.set_visible(fx, false);
        self.wake.set_visible(fx, true);

        self.sync_spear(c, cast, fx);
        self.sync_wake(c, cast, fx, 0.0);
        self.sync_particles(c, fx);
        self.muzzle_fx(c, cast, fx);
    }

    fn on_travel(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        self.sync_particles(c, fx);
        self.sync_spear(c, cast, fx);
        self.sync_wake(c, cast, fx, 0.0);
        self.flight_fx(c, cast, fx, dt);

        // The light rides the javelin, not the floor under it.
        cast.position = self.spear.slot_position(0);

        fx.rumble(c.rumble * g.camera_shake, dt);
    }

    fn on_impact(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        self.impact_at = cast.age;
        self.disc.set_visible(fx, true);
        self.corona.set_visible(fx, true);

        let position = Self::impact_point(cast).with_y(0.45);

        // The shell of white fire.
        fx.burst(BurstMode::Fire, position, BurstOptions { radius: c.burst_size * 0.2, end_radius: c.burst_size * g.explosion_intensity, life: 0.8, intensity: c.burst_intensity, opacity: 0.9, fresnel: 1.6, displace: 0.55, squash: 0.7, color_a: Some(c.color_burst_a), color_b: Some(c.color_burst_b), color_c: Some(c.color_burst_c), ..default() });

        // Embers thrown out of it.
        let x = fx.rand_range(-0.3, 0.3);
        let z = fx.rand_range(-0.3, 0.3);
        fx.emit(
            self.embers,
            (c.ember_burst * g.particle_count).round() as usize,
            Emit { position, radius: 0.4, direction: Some(Vec3::new(x, 1.0, z).normalize()), speed: c.ember_speed * 2.4, speed_variance: 0.9, spread: 1.0, size: c.ember_size * 1.4, size_variance: 0.8, life: c.ember_lifetime * 1.6, life_variance: 0.6, spin: 0.0, ..default() },
        );

        fx.shake(c.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(c.color_flash, c.impact_flash * g.explosion_intensity);
        cast.light_boost = c.light_intensity * 1.6 * g.explosion_intensity;
    }

    /// `t` runs 0..1 while the disc holds, then 1..2 through the bloom-out, which stays bright
    /// and then is suddenly gone.
    fn on_fade(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::out_quint(saturate(t - 1.0)) };

        self.sync_particles(c, fx);
        self.sync_spear(c, cast, fx);
        self.sync_disc(c, cast, fx, fade);

        // The emitter walks off the spear and onto the disc over `discWakeSettle`.
        let settle = saturate((cast.age - self.impact_at) / c.disc_wake_settle.max(0.02));
        self.sync_wake(c, cast, fx, settle);

        self.disc_fx(c, cast, fx, dt, fade);

        cast.position = Self::impact_point(cast).with_y(0.5);
    }

    fn on_destroy(&mut self, _c: &Settings, _cast: &mut CastCtx, fx: &mut Fx) {
        self.spear.reset(fx);
        self.corona.clear(fx);
        self.corona.set_visible(fx, false);
        self.disc.set_visible(fx, false);
        self.wake.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Sunspear>("sunspear");
}
