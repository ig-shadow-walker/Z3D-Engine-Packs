//! Stasis Field: a sphere of stopped time dropped over the aimed circle (the reference's
//! `StasisfieldAbility`). The spell is the region it opens in the shared time field: everything
//! that follows the field (every particle system) is held at the instant the sphere shut for as
//! long as it's inside. What the spell itself draws is two things that say where the boundary
//! is: a refracting hull and a hex lattice on the floor.
//!
//! While the seed flies the region's hold instant trails the clock by a growing lag, so the
//! inside falls further behind and then stops. A cast keeps a seed, the instant it started and
//! the instant it shut; every metre, second and rate is read from the settings each frame.
//!
//! With all four regions taken the hull and the lattice still draw and nothing stops.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Stasisfield as Settings};
use crate::vfx::distortion::{DistortionField, DistortionMode, DistortionOptions, DistortionParams};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::time_control::{TimeRegion, TimeRegionParams};

/// Segments on the refraction hull: enough that its edge is a circle at five metres and the
/// refraction isn't faceted.
const HULL_SEGMENTS: u32 = 30;
const HULL_RINGS: u32 = 20;

/// The cast's beats, all fractions, worked out again every frame.
#[derive(Clone, Copy)]
struct Beats {
    /// 0..1: how far the field is from closed.
    arm: f32,
    /// 0..1: the clock's rate inside it.
    rate: f32,
    /// 0..1: how far through the catch-up it is.
    release: f32,
    /// 1..0: how much of it is there.
    fade: f32,
}

pub struct Stasisfield {
    /// The glass: the only thing standing in the air. It bends what's behind it and gives no
    /// light.
    glass: DistortionField,
    /// The floor mark, on the field's own stopped clock.
    lattice: GroundField,
    /// The motes the field catches.
    motes: ParticleId,
    /// A thin haze off the floor.
    haze: ParticleId,
    mote_emitter: RateEmitter,
    haze_emitter: RateEmitter,
    /// The slot in the shared field, when it had room.
    region: Option<TimeRegion>,
    /// Rolled per cast, so two fields don't crawl alike.
    seed: f32,
    /// The instant the cast started, on the effects' clock.
    spawn_clock: f32,
    /// The instant the field shut (-1 before it has).
    hold_clock: f32,
    /// Whether the catch-up has gone off.
    released: bool,
    b: Beats,
}

/// How far along its line the sphere is: it rides the seed out, then sits over the circle.
fn along(c: &CastCtx) -> f32 {
    if c.phase == CastPhase::Travel { c.u } else { 1.0 }
}

/// Where the sphere hangs.
fn centre_point(s: &Settings, c: &CastCtx) -> Vec3 {
    let t = along(c);
    // Off the hand at the start, at its standing height once it has landed.
    let mut out = c.point_at(t).with_y(lerp(s.hand_height, s.field_height, ease::out_quad(t)));
    if c.phase == CastPhase::Travel {
        out += c.direction * (s.hand_forward * (1.0 - t));
    }
    out
}

/// The floor under the sphere.
fn floor_point(c: &CastCtx) -> Vec3 {
    c.point_at(along(c))
}

/// The held sphere's outer radius, metres.
fn field_radius(s: &Settings) -> f32 {
    (s.zone_radius * s.field_scale).max(0.05)
}

impl Stasisfield {
    /// The beats from the phase clock. `t`: 0..1 through the impact phase, then 1..2 through
    /// the fade.
    fn resolve_beats(&mut self, s: &Settings, c: &CastCtx, t: f32) {
        let b = &mut self.b;
        if c.phase == CastPhase::Travel {
            b.arm = saturate(c.u).powf(s.arm_curve.max(0.05));
            b.rate = lerp(1.0, saturate(s.hold_rate), b.arm);
            b.release = 0.0;
            b.fade = b.arm;
            return;
        }
        if t <= 1.0 {
            b.arm = 1.0;
            b.rate = saturate(s.hold_rate);
            b.release = 0.0;
            b.fade = 1.0;
            return;
        }
        // The catch-up. `release_frac` is where in the fade the inside has finished rejoining
        // the world; after it the hull fades out over a scene that's running again.
        let release_frac = saturate(s.release_time / (s.release_time + s.settle_time).max(1e-3));
        let k = saturate(t - 1.0);
        b.arm = 1.0;
        b.release = saturate(k / release_frac.max(1e-3));
        // The rate comes back, not the strength: easing the weight to zero would let go from
        // the rim inward and leave the middle the last thing to move.
        b.rate = lerp(saturate(s.hold_rate), 1.0, ease::in_out_cubic(b.release));
        b.fade = 1.0 - ease::in_cubic(saturate((k - release_frac) / (1.0 - release_frac).max(1e-3)));
    }

    /// The live settings and the beats, into the region and the two things that draw. The
    /// region goes first: the lattice's clock is read back from the field.
    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let centre = centre_point(s, c);
        self.sync_region(s, fx, centre);
        self.sync_glass(s, fx, centre);
        // The clock the inside of the sphere lives on, as an age since the cast.
        let interior = fx.time_field.clock_at(fx.time, centre, fx.floor) - self.spawn_clock;
        self.sync_lattice(s, c, fx, interior);
        self.sync_particles(s, fx);

        // The light is at the sphere's centre, not on the floor line.
        c.position = centre;
    }

    /// The region: nothing drawn, and the whole spell.
    fn sync_region(&mut self, s: &Settings, fx: &mut Fx, centre: Vec3) {
        let b = self.b;
        let hold_clock = self.hold_clock;
        let Some(region) = &mut self.region else { return };

        // Until the field shuts, its hold instant follows the clock at a lag that grows on
        // the same curve as the grip.
        if hold_clock < 0.0 {
            region.lock(fx.time - s.arm_lag.max(0.0) * b.arm);
        }
        region.place(centre);
        region.sync(fx, &TimeRegionParams { radius: field_radius(s), core: saturate(s.field_core), strength: saturate(s.field_strength) * b.arm, rate: b.rate });
    }

    /// The hull: its radius is its scale, read again every frame.
    fn sync_glass(&mut self, s: &Settings, fx: &mut Fx, centre: Vec3) {
        let b = self.b;
        let radius = field_radius(s) * s.glass_scale.max(0.01);
        let position = centre + Vec3::Y * s.glass_lift;
        self.glass.set_transform(Transform::from_translation(position).with_scale(Vec3::new(radius, radius * s.glass_squash.max(0.05), radius)));
        // The anchor is still read by the falloff with distance.
        self.glass.set_anchor(position);
        self.glass.update(
            fx,
            &DistortionParams {
                strength: s.glass_strength * b.fade,
                power: s.glass_power,
                ripple: s.glass_ripple,
                ripple_scale: s.glass_ripple_scale * fx.g.noise_frequency,
                ripple_speed: s.glass_ripple_speed * fx.g.noise_speed,
                opacity: s.glass_opacity * b.fade,
                depth_reject: s.glass_depth_reject,
                depth_fade: s.glass_depth_fade,
                perspective: s.glass_perspective,
                perspective_ref: s.glass_perspective_ref,
                seed: self.seed,
                ..default()
            },
        );
    }

    /// The lattice, on the field's clock instead of the cast's age: its front spreads, stops
    /// where it had got to when the field shut, and finishes in a rush during the catch-up.
    fn sync_lattice(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, interior: f32) {
        let g = fx.g;
        let b = self.b;
        let radius = field_radius(s) * s.lattice_scale.max(0.05);
        let p = GroundParams {
            centre: Some(floor_point(c)),
            yaw: 0.0,
            height: s.lattice_height,
            radius,
            length: radius * 2.0,

            grow: saturate(interior / s.lattice_time.max(0.02)),
            recede: 0.0,
            progress: 1.0,
            inscribe: 1.0,
            ignite: 0.0,
            fade: b.fade,
            seed: self.seed,

            edge: s.lattice_edge,
            ragged: s.lattice_ragged,
            ragged_scale: s.lattice_ragged_scale,
            warp: s.lattice_warp,

            relief: s.lattice_relief,
            normal_step: s.lattice_normal_step,
            ambient: s.lattice_ambient,
            wrap: s.lattice_wrap,
            specular: s.lattice_specular,
            gloss: s.lattice_gloss,
            parallax: s.lattice_parallax,

            cell: s.lattice_cell,
            seam: s.lattice_seam,
            thickness: s.lattice_thickness,
            lift: s.lattice_lift,
            depth: s.lattice_depth,
            sharp: s.lattice_sharp,
            detail: s.lattice_detail,
            // The cells' own crawl, held to the rate the field holds everything else to.
            speed: s.lattice_speed * b.rate,

            additive: false,
            emissive: s.lattice_emissive,
            opacity: s.lattice_opacity,
            depth_fade: s.lattice_depth_fade,
            color_base: s.color_lattice_base,
            color_edge: s.color_lattice_edge,
            color_glow: s.color_lattice_glow,
            color_deep: s.color_lattice_deep,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.lattice.update(fx, &p);
    }

    /// Both particle systems, coloured and scaled again every frame.
    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = s.mote_opacity * g.opacity;
        motes.u.glow = s.mote_glow * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let haze = fx.particles.sys(self.haze);
        haze.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        haze.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        haze.u.size_scale = s.dust_size * g.particle_size;
        haze.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        haze.u.speed_scale = s.dust_speed * g.particle_speed;
        haze.u.opacity = s.dust_opacity * g.opacity;
        haze.u.turbulence = 0.3 * g.turbulence;
    }

    /// The seed leaving the caster's hand: almost nothing.
    fn cast_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.25 * g.explosion_intensity;
    }

    /// The trickle of dust into the field, and the haze under it. Motes start in a shell at
    /// the rim, the one part of the field where things still crawl. `scale`: 0..1.
    fn field_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let radius = field_radius(s);

        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            let bearing = fx.rand() * TAU;
            let pitch = fx.rand_range(-1.0, 1.0).acos();
            let r = radius * fx.rand_range(1.0 - saturate(s.rim_band), 1.0);
            let mut position = centre_point(s, c);
            position.x += pitch.sin() * bearing.cos() * r;
            position.y += pitch.cos() * r;
            position.z += pitch.sin() * bearing.sin() * r;
            // Never under the floor.
            position.y = position.y.max(0.05);

            fx.emit(self.motes, mote_count, Emit { position, radius: radius * saturate(s.rim_band) * 0.35, direction: Some(Vec3::Y), speed: s.mote_speed, speed_variance: 0.9, spread: 1.0, size: 0.09, size_variance: 0.65, life: s.mote_lifetime, life_variance: 0.4, ..default() });
        }

        let haze_count = (self.haze_emitter.tick(dt, s.dust_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if haze_count > 0 {
            let bearing = fx.rand() * TAU;
            let r = radius * fx.rand().sqrt();
            let mut position = floor_point(c);
            position.x += bearing.cos() * r;
            position.z += bearing.sin() * r;
            position.y = 0.12;

            fx.emit(self.haze, haze_count, Emit { position, radius: radius * 0.15, direction: Some(Vec3::Y), speed: s.dust_speed, speed_variance: 0.7, spread: 0.9, size: 0.8, size_variance: 0.5, life: s.dust_lifetime, life_variance: 0.4, spin: 0.25, ..default() });
        }
    }

    /// The field lets go, and the held seconds arrive at once.
    fn release_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        fx.burst(BurstMode::Air, centre_point(s, c), BurstOptions { radius: s.release_burst_size * 0.3, end_radius: s.release_burst_size * g.explosion_intensity, life: 0.6, intensity: s.release_burst_intensity, opacity: 0.6, fresnel: 2.2, displace: 0.35, color_a: Some(s.color_release_a), color_b: Some(s.color_release_b), color_c: Some(s.color_release_c), ..default() });

        fx.shake(s.release_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_release_flash, s.release_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }
}

impl Ability for Stasisfield {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // A hull, not a billboard: a real sphere refracts along its own normal, hardest where
        // the view runs along the skin and not at all through the middle, which is what makes
        // it a closed volume of glass.
        let glass = DistortionField::new(fx, DistortionOptions { mode: DistortionMode::Refract, geometry: Some(Sphere::new(1.0).mesh().uv(HULL_SEGMENTS, HULL_RINGS)), render_order: 1.0, name: "stasisfield.glass".into(), ..default() });

        let mut lattice = GroundField::new(fx, GroundOptions { mode: GroundMode::Lattice, additive: false, render_order: Some(4.0), name: Some("stasisfield.lattice".into()), ..default() });
        lattice.set_visible(fx, false);

        // Soft and added, with a long life: a held mote doesn't spend its life, so it comes
        // back with nearly all of it left.
        let motes = fx.particles.get("stasisfield.motes", ParticleOptions { capacity: 1400, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 2.4;
        u.end_size = 0.5;
        u.size_in = 0.14;
        u.fade_in = 0.16;
        u.fade_out = 0.5;

        // Not additive, so it really hides what's behind it.
        let haze = fx.particles.get("stasisfield.haze", ParticleOptions { capacity: 900, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(haze).u;
        u.drag = 2.6;
        u.end_size = 2.2;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.35;

        Stasisfield {
            glass,
            lattice,
            motes,
            haze,
            mote_emitter: RateEmitter::default(),
            haze_emitter: RateEmitter::default(),
            region: None,
            seed: 0.0,
            spawn_clock: 0.0,
            hold_clock: -1.0,
            released: false,
            b: Beats { arm: 0.0, rate: 1.0, release: 0.0, fade: 0.0 },
        }
    }

    fn instance_count(&self) -> usize {
        if self.glass.visible() { 2 } else { 1 }
    }

    /// The field holds through the whole impact phase.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.hold_time * g.lifetime).max(0.05)
    }

    /// The fade is the catch-up plus the settle after it.
    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        (s.release_time + s.settle_time).max(0.05)
    }

    /// Dead steady: a light flickering over a sphere where nothing may move would say time is
    /// passing.
    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        1.0
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.haze_emitter.reset();

        self.seed = fx.rand() * 100.0;
        self.spawn_clock = fx.time;
        self.hold_clock = -1.0;
        self.released = false;

        self.region = TimeRegion::acquire(c, fx);

        self.glass.set_visible(fx, true);
        self.lattice.set_visible(fx, true);

        self.resolve_beats(s, c, 0.0);
        self.sync(s, c, fx);
        self.cast_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.resolve_beats(s, c, 0.0);
        self.sync(s, c, fx);
        // Emission comes in with the grip: the seed isn't a field yet.
        self.field_fx(s, c, fx, dt, self.b.arm);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    /// The field shuts: the one frame in the cast that punches.
    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        // The hold instant stops following the clock. It's read back off the region (with
        // the lag the arming had built up): stamping it afresh would jerk the inside forward.
        self.hold_clock = self.region.as_ref().map_or(fx.time, |r| r.hold());

        self.resolve_beats(s, c, 0.0);
        let centre = centre_point(s, c);
        let floor = floor_point(c);

        // A pressure shell: the burst with the least body in it.
        fx.burst(BurstMode::Air, centre, BurstOptions { radius: s.snap_burst_size * 0.25, end_radius: s.snap_burst_size * g.explosion_intensity, life: 0.45, intensity: s.snap_burst_intensity, opacity: 0.7, fresnel: 2.6, displace: 0.25, squash: 0.9, color_a: Some(s.color_snap_a), color_b: Some(s.color_snap_b), color_c: Some(s.color_snap_c), ..default() });

        // One ring on the floor at the boundary.
        fx.decal(DecalType::Shockwave, floor, DecalOptions { radius: s.snap_ring_radius * g.explosion_intensity, life: 0.5, width: 0.04, intensity: s.snap_ring_intensity, color_a: Some(s.color_ring_a), color_b: Some(s.color_ring_b), ..default() });

        // A last gasp of dust for the field to catch.
        let radius = field_radius(s);
        let gasp = Emit { position: centre, radius: radius * 0.9, direction: Some(Vec3::Y), speed: s.mote_speed * 2.5, speed_variance: 0.8, spread: 1.0, size: 0.1, size_variance: 0.7, life: s.mote_lifetime, life_variance: 0.45, ..default() };
        fx.emit(self.motes, (s.snap_motes * g.particle_count).round() as usize, gasp);
        fx.emit(self.haze, (s.snap_dust * g.particle_count).round() as usize, Emit { position: floor, radius: radius * 0.7, speed: s.dust_speed * 1.6, spread: 0.95, size: 1.1, life: s.dust_lifetime, spin: 0.3, ..gasp });

        fx.shake(s.snap_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_snap_flash, s.snap_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.9 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // The catch-up, on the first frame of the fade: the frame the inside's clock starts
        // moving again.
        if t > 1.0 && !self.released {
            self.released = true;
            self.release_fx(s, c, fx);
        }

        self.resolve_beats(s, c, t);
        self.sync(s, c, fx);

        // While it's shut it keeps drawing dust in at the rim; once it lets go there's nothing
        // left to catch.
        self.field_fx(s, c, fx, dt, if t <= 1.0 { 1.0 } else { 1.0 - self.b.release });

        if t <= 1.0 {
            fx.rumble(s.rumble * 0.5 * fx.g.camera_shake, dt);
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        if let Some(region) = self.region.take() {
            region.release(fx);
        }
        self.hold_clock = -1.0;
        self.released = false;
        self.glass.set_visible(fx, false);
        self.lattice.set_visible(fx, false);
        self.b = Beats { arm: 0.0, rate: 1.0, release: 0.0, fade: 0.0 };
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Stasisfield>("stasisfield");
}
