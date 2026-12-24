//! Hailwrath: a column of freezing air stands over a far circle, and then it comes down (the
//! reference's `HailAbility`). Irregular stones stretched along their fall punch white pocks into
//! the floor, throw chips, bounce once and are gone; the pocks rime over during the hold and thaw
//! back from the rim.
//!
//! A stone's launch delay is a hash of where it lands (the Projectile's `Stagger::Hash`), so the
//! circle fills in patches. The storm gathers, hammers and tails off: that envelope isn't put on
//! the stones but on the clock they are read against (`storm_clock`), the integral of the rate
//! curve `stormRamp` / `stormPeak` / `stormTail` / `stormFloor`.
//!
//! A cast keeps one seed and the moment the storm started. The craters are posted as fractions
//! of the radius, so the pattern grows with `zoneRadius`.

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::geometry::{AsteroidOptions, create_asteroid_geometry};
use crate::materials::hail::{hail_shape, hail_uniforms};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Hail as Settings, SpellSettings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::projectile::{FlightMode, Projectile, ProjectileOptions, ProjectileParams, Stagger};

/// How many craters the floor carries: one stone posts one, so this is also the most stones.
const POCK_SLOTS: usize = 32;
/// The most stones in the air.
const MAX_STONES: usize = POCK_SLOTS;

/// The reference's `hash11`, in its own precision.
fn hash11(n: f64) -> f32 {
    let s = (n * 127.1).sin() * 43_758.545_312_3;
    (s - s.floor()) as f32
}

/// One stone in unit space (the Projectile scales it by the body radius): an icosphere at one
/// subdivision, lumped, chipped and cut. The cut faces are what make it read as hail.
fn stone_mesh(c: &Settings) -> Mesh {
    create_asteroid_geometry(&AsteroidOptions {
        seed: 7.3,
        detail: c.stone_facets.round().clamp(0.0, 2.0),
        lumpiness: c.stone_lumps,
        noise_scale: c.stone_lump_scale,
        roughness: c.stone_chip,
        cuts: c.stone_cuts.round().max(0.0),
        cut_depth: c.stone_cut_depth,
        craters: 0.0,
        crater_depth: 0.0,
        crater_size: 0.4,
    })
}

/// Everything `stone_mesh` reads: a change rebuilds the stone.
fn shape_key(c: &Settings) -> String {
    format!("{}|{}|{}|{}|{}|{}", c.stone_facets.round(), c.stone_lumps, c.stone_lump_scale, c.stone_chip, c.stone_cuts.round(), c.stone_cut_depth)
}

/// The spell's settings as its own file has them: the stone made before any cast reads these.
fn file_settings() -> Settings {
    let mut s = Settings::default();
    if let Ok(table) = include_str!("../../../../assets/spells/hail.spell.toml").parse::<toml::Table>() {
        if let Some(t) = table.get("settings").and_then(|t| t.as_table()) {
            s.apply(t);
        }
    }
    s
}

pub struct Hail {
    stones: Projectile,
    /// The pocked floor: craters from a list of hits.
    pocks: GroundField,
    /// The freezing column, and the fog that pools in the crater field.
    mist: ParticleId,
    /// Ice knocked off a stone, and the stone's own single bounce.
    chips: ParticleId,
    /// The bright shatter at the moment of contact.
    spray: ParticleId,
    /// What lifts off the rime while it closes over.
    glitter: ParticleId,
    mist_emitter: RateEmitter,
    glitter_emitter: RateEmitter,
    /// Rolled per cast, so no two storms fill the circle in the same order.
    seed: f32,
    /// The moment the storm was let go (the cast's age then).
    storm_at: f32,
}

impl Hail {
    /// The live footprint, metres.
    fn radius(c: &Settings) -> f32 {
        c.zone_radius.max(0.2)
    }

    /// The middle of the storm: the far end of the aimed line, on the floor.
    fn centre_point(c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(0.0)
    }

    /// The rate envelope's integral, 0..1 over the storm. The rate is a floor plus two power
    /// arms meeting at the peak; both integrate in closed form.
    fn envelope_cdf(c: &Settings, x: f32) -> f32 {
        let p = c.storm_peak.clamp(0.02, 0.98);
        let ramp = c.storm_ramp.max(0.05);
        let tail = c.storm_tail.max(0.05);
        let floor = saturate(c.storm_floor);
        let gain = 1.0 - floor;

        // The area under the rising arm, and the falling one.
        let rise = (gain * p) / (ramp + 1.0);
        let fall = (gain * (1.0 - p)) / (tail + 1.0);
        let total = floor + rise + fall;

        let t = saturate(x);
        let area = if t <= p { floor * t + rise * (t / p).powf(ramp + 1.0) } else { floor * t + rise + fall * (1.0 - ((1.0 - t) / (1.0 - p)).powf(tail + 1.0)) };

        area / total.max(1e-4)
    }

    /// Seconds on the storm's own clock. Only the launch window is warped: a stone still in the
    /// air when the storm ends finishes its fall in real time.
    fn storm_clock(&self, c: &Settings, cast: &CastCtx) -> f32 {
        if cast.phase == CastPhase::Travel {
            return 0.0;
        }

        let lead = c.storm_lead.max(0.0);
        let span = c.storm_time.max(0.05);
        let since = cast.age - self.storm_at - lead;

        if since <= 0.0 {
            return (cast.age - self.storm_at).max(0.0);
        }
        if since >= span {
            return lead + since;
        }
        lead + span * Self::envelope_cdf(c, since / span)
    }

    /// The envelope's rate now, 0..1 of its own peak: the mist and the rumble follow the stones.
    fn envelope_rate(&self, c: &Settings, cast: &CastCtx) -> f32 {
        let span = c.storm_time.max(0.05);
        let x = saturate((cast.age - self.storm_at - c.storm_lead.max(0.0)) / span);
        let p = c.storm_peak.clamp(0.02, 0.98);
        let floor = saturate(c.storm_floor);
        let shape = if x <= p { (x / p).powf(c.storm_ramp.max(0.05)) } else { ((1.0 - x) / (1.0 - p)).powf(c.storm_tail.max(0.05)) };
        floor + (1.0 - floor) * saturate(shape)
    }

    /// Flies every stone again against the live settings. `clock`: seconds on the storm's clock.
    fn sync_stones(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, clock: f32) {
        let g = fx.g;
        let p = ProjectileParams {
            mode: FlightMode::Fall,
            stagger: Stagger::Hash,
            count: c.stones.round().min(MAX_STONES as f32),
            radius: c.stone_radius,
            size_jitter: c.stone_jitter,
            stretch: c.stone_stretch,
            align: c.stone_align,
            spin: c.stone_spin * g.randomness,
            flash: c.stone_flash,

            // One point, high and behind: the trails converge in the sky and spread on the ground.
            sky_back: c.sky_back,
            sky_height: c.sky_height,
            sky_scatter: c.sky_spread,

            // On the far disc.
            land_in_zone: true,
            zone_radius: Self::radius(c),
            zone_bias: c.rim_crowd,
            land_height: 0.0,

            path_curve: c.fall_curve,
            // A fall has no loft.
            apex: 0.0,
            apex_curve: 1.0,
            weave_side: c.drift_side,
            weave_up: 0.0,
            weave_turns: c.drift_turns,
            weave_turns_up: 1.0,
            weave_decay: c.drift_decay,

            flight_time: c.fall_time,
            speed_jitter: c.speed_jitter,
            lead: c.storm_lead,
            window: c.storm_time.max(0.05),
            fill_bias: c.fill_bias,
            fill_scatter: c.fill_scatter,
            hash_cell: c.hash_cell,
            // A hailstone doesn't lie about on the floor: it shatters.
            linger: 0.0,
            sink: 0.0,

            trail_span: c.trail_span,
            trail_burn: c.trail_burn,
            trail_width: c.trail_width,
            trail_taper: c.trail_taper,
            trail_lift: c.trail_lift,
            trail_opacity: c.trail_opacity * g.opacity,
            trail_glow: c.trail_glow * g.glow,
            trail_core: c.trail_core,
            trail_head_bias: c.trail_head_bias,
            trail_noise: c.trail_noise * g.noise_strength,
            trail_noise_scale: c.trail_noise_scale * g.noise_frequency,
            trail_noise_speed: c.trail_noise_speed * g.noise_speed,
            trail_soft_fade: c.trail_soft_fade,
            ..default()
        };

        self.stones.set_basis(cast.origin, cast.direction, cast.side, cast.length);
        self.stones.set_trail_colors(c.color_trail_a, c.color_trail_b, c.color_trail_c, Some(c.color_trail_d));
        self.stones.sync_geometry(&shape_key(c), || stone_mesh(c));
        self.stones.update(fx, clock, &p);

        // The mean heading of the fall, for the light on the stones' leading faces: the cloud
        // point to the middle of the circle.
        let mut heading = Self::centre_point(cast) - cast.origin + cast.direction * c.sky_back;
        heading.y = -c.sky_height.max(0.1);
        hail_uniforms(c, g, heading.normalize()).set(fx.shapes.get_mut(self.stones.body()));
    }

    /// Everything a stone does the instant it arrives (read straight after `update`).
    fn strikes(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let count = self.stones.arrival_count();
        if count == 0 {
            return;
        }

        let centre = Self::centre_point(cast);
        let radius = Self::radius(c);

        for k in 0..count {
            let index = self.stones.arrivals[k];
            let mut land = self.stones.land_point(index);

            // The pock, in fractions of the radius. The field's own +Z is downrange and its +X
            // is `-side`, so the pattern turns with a re-aimed cast.
            let offset = land - centre;
            let strength = 0.55 + 0.45 * hash11(index as f64 * 3.7 + self.seed as f64);
            self.pocks.mark(-offset.dot(cast.side) / radius, offset.dot(cast.direction) / radius, fx.time, strength);

            // Chips off the floor.
            land.y = 0.04;
            let emit = Emit { position: land, radius: c.stone_radius * 1.4, direction: Some(Vec3::Y), speed: c.chip_speed * strength, speed_variance: 0.8, spread: c.chip_spread, size: c.chip_size, size_variance: 0.7, life: c.chip_lifetime, life_variance: 0.5, spin: c.chip_spin, ..default() };
            fx.emit(self.chips, (c.chip_count * g.particle_count).round() as usize, emit);

            // The bounce: one chip the size of the stone, thrown back up.
            let emit = Emit { radius: 0.02, speed: c.bounce_speed * strength, speed_variance: 0.3, spread: c.bounce_spread, size: c.bounce_size, size_variance: 0.35, life: c.bounce_lifetime, life_variance: 0.3, spin: c.bounce_spin, ..emit };
            fx.emit(self.chips, 1, emit);

            // The shatter.
            let x = fx.rand_range(-1.0, 1.0);
            let z = fx.rand_range(-1.0, 1.0);
            let direction = Vec3::new(x, c.spray_rise * 2.2, z).normalize();
            let emit = Emit { radius: c.stone_radius, direction: Some(direction), speed: c.spray_speed * strength, speed_variance: 0.85, spread: 1.0, size: c.spray_size, size_variance: 0.7, life: c.spray_lifetime, life_variance: 0.55, spin: 0.0, ..emit };
            fx.emit(self.spray, (c.spray_count * g.particle_count).round() as usize, emit);

            // (The reference also passes the shake's decay, 1 / strikeShakeDecay, and frequency 24; the
            // pack's shake has one of each.)
            fx.shake(c.strike_shake * strength * g.explosion_intensity * g.camera_shake);
            cast.light_boost += c.strike_light * strength * g.explosion_intensity;
            // The light rides the freshest crater.
            cast.position = land.with_y(0.4);
        }
    }

    /// The floor, and the frost closing over it. `grow`: how far the chill has spread across the
    /// circle; `rime`: how far the frost has closed over the craters; `thaw`: how far the field
    /// is eaten back from the rim; `fade`: the whole of it. All 0..1.
    fn sync_floor(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, grow: f32, rime: f32, thaw: f32, fade: f32) {
        let g = fx.g;
        let p = GroundParams {
            centre: Some(Self::centre_point(cast)),
            // The field's own +Z downrange, so a re-aimed cast turns the whole crater field.
            yaw: cast.direction.x.atan2(cast.direction.z),
            height: c.pock_height,
            radius: Self::radius(c),
            length: cast.length,

            grow,
            recede: thaw,
            fade,
            seed: self.seed,

            edge: c.pock_edge,
            ragged: c.pock_ragged,
            ragged_scale: c.pock_ragged_scale,
            warp: c.pock_warp,

            relief: c.pock_relief,
            normal_step: c.pock_normal_step,
            ambient: c.pock_ambient,
            wrap: c.pock_wrap,
            // Frost is glossier than the bruised stone under it.
            specular: lerp(c.pock_specular, c.rime_specular, rime),
            gloss: lerp(c.pock_gloss, c.rime_gloss, rime),
            parallax: c.pock_parallax,

            // The lip's half-width and its height, walked up over the hold: the white rim
            // spreads inward until it closes over the bowl.
            thickness: lerp(c.pock_rim, c.rime_rim, rime),
            lift: lerp(c.pock_lift, c.rime_lift, rime),
            depth: c.pock_depth,
            detail: lerp(c.pock_grain, c.rime_grain, rime),
            speed: c.pock_dig,
            mark_life: c.pock_life,
            mark_radius: c.pock_radius,

            additive: false,
            emissive: c.pock_emissive * g.shader_intensity,
            opacity: c.pock_opacity,
            depth_fade: c.pock_depth_fade,
            color_base: c.color_pock,
            color_edge: c.color_pock_rim,
            color_glow: c.color_pock_glow,
            color_deep: c.color_pock_deep,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.pocks.update(fx, &p);
    }

    /// The four particle systems.
    fn sync_particles(&mut self, c: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let mist = fx.particles.sys(self.mist);
        mist.set_gradient(c.color_mist_a, c.color_mist_b, c.color_mist_c, Some(c.color_mist_d));
        mist.u.gravity = Vec3::new(0.0, c.mist_rise, 0.0);
        mist.u.size_scale = c.mist_size * g.particle_size;
        mist.u.life_scale = c.mist_lifetime * 0.5 * g.particle_lifetime;
        mist.u.speed_scale = c.mist_speed * g.particle_speed;
        mist.u.opacity = c.mist_opacity * g.opacity;
        mist.u.turbulence = c.mist_turbulence * g.turbulence;

        let chips = fx.particles.sys(self.chips);
        chips.set_gradient(c.color_chip_a, c.color_chip_b, c.color_chip_c, Some(c.color_chip_d));
        chips.u.gravity = Vec3::new(0.0, c.chip_gravity, 0.0);
        chips.u.size_scale = c.chip_size * g.particle_size * 7.0;
        chips.u.life_scale = g.particle_lifetime;
        chips.u.speed_scale = g.particle_speed;
        chips.u.opacity = g.opacity;

        let spray = fx.particles.sys(self.spray);
        spray.set_gradient(c.color_spray_a, c.color_spray_b, c.color_spray_c, Some(c.color_spray_d));
        spray.u.gravity = Vec3::new(0.0, c.spray_gravity, 0.0);
        spray.u.size_scale = c.spray_size * g.particle_size * 7.0;
        spray.u.life_scale = c.spray_lifetime * 0.5 * g.particle_lifetime;
        spray.u.speed_scale = g.particle_speed;
        spray.u.opacity = g.opacity;
        spray.u.glow = c.ice_glow * 0.9 * g.glow;
        spray.u.stretch = c.spray_stretch;

        let glitter = fx.particles.sys(self.glitter);
        glitter.set_gradient(c.color_glitter_a, c.color_glitter_b, c.color_glitter_c, Some(c.color_glitter_d));
        glitter.u.gravity = Vec3::new(0.0, c.glitter_rise, 0.0);
        glitter.u.size_scale = c.glitter_size * g.particle_size * 7.0;
        glitter.u.life_scale = c.glitter_lifetime * 0.5 * g.particle_lifetime;
        glitter.u.speed_scale = c.glitter_speed * g.particle_speed;
        glitter.u.opacity = g.opacity;
        glitter.u.glow = 1.1 * g.glow;
        glitter.u.turbulence = c.glitter_turbulence * g.turbulence;
    }

    /// The column of freezing air standing over the circle. `scale` (0..1) thins it as the storm
    /// dies.
    fn mist_fx(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let count = (self.mist_emitter.tick(dt, c.mist_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }

        // Fog pools in the middle and pours off the rim: the disc is a share of the footprint.
        let height = fx.rand_range(0.1, c.mist_height.max(0.2));
        let position = Self::centre_point(cast).with_y(height);
        fx.emit(self.mist, count, Emit { position, radius: Self::radius(c) * c.mist_spread, direction: Some(Vec3::NEG_Y), speed: c.mist_speed, speed_variance: 0.7, spread: 1.0, size: 1.0, size_variance: 0.5, life: c.mist_lifetime, life_variance: 0.4, spin: 0.25, ..default() });
    }

    /// Glitter lifting off the rime while it closes.
    fn glitter_fx(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, dt: f32, rime: f32) {
        let g = fx.g;
        let count = (self.glitter_emitter.tick(dt, c.glitter_rate * rime, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }

        let position = Self::centre_point(cast).with_y(0.08);
        fx.emit(self.glitter, count, Emit { position, radius: Self::radius(c), direction: Some(Vec3::Y), speed: c.glitter_speed, speed_variance: 0.8, spread: 0.9, size: 0.06, size_variance: 0.6, life: c.glitter_lifetime, life_variance: 0.5, spin: 0.0, ..default() });
    }
}

impl Ability for Hail {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let file = file_settings();

        let stones = Projectile::new(fx, hail_shape(stone_mesh(&file)), ProjectileOptions { capacity: MAX_STONES, trail: true, trail_nodes: 18, trail_additive: true, render_order: 2.0, cast_shadow: true, ..default() });

        // Craters from a list of hits: the bowls join and the lips add up.
        let pocks = GroundField::new(fx, GroundOptions { mode: GroundMode::Pock, marks: POCK_SLOTS, additive: false, depth_test: true, name: Some("hail.pocks".into()), ..default() });

        // Not additive: cold air that adds light is a spotlight.
        let mist = fx.particles.get("hail.mist", ParticleOptions { capacity: 900, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(mist).u;
        u.drag = 1.6;
        u.end_size = 2.6;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.35;

        let chips = fx.particles.get("hail.chips", ParticleOptions { capacity: 1200, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(chips).u;
        u.drag = 0.35;
        u.end_size = 0.7;
        u.fade_out = 0.65;

        let spray = fx.particles.get("hail.spray", ParticleOptions { capacity: 1400, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.2, ..default() });
        let u = &mut fx.particles.sys(spray).u;
        u.drag = 2.2;
        u.end_size = 0.2;
        u.size_in = 0.02;
        u.fade_in = 0.02;
        u.fade_out = 0.5;

        let glitter = fx.particles.get("hail.glitter", ParticleOptions { capacity: 700, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(glitter).u;
        u.drag = 1.8;
        u.end_size = 0.12;
        u.size_in = 0.05;
        u.fade_in = 0.1;
        u.fade_out = 0.45;

        Hail { stones, pocks, mist, chips, spray, glitter, mist_emitter: RateEmitter::default(), glitter_emitter: RateEmitter::default(), seed: 0.0, storm_at: 0.0 }
    }

    fn instance_count(&self) -> usize {
        self.stones.count()
    }

    /// The storm: the lead-in, the launches, and the last stone's fall.
    fn impact_duration(&self, c: &Settings, g: &SpellbookSettings) -> f32 {
        ((c.storm_lead + c.storm_time + c.fall_time) * g.lifetime).max(0.2)
    }

    /// The hold: the pocks rime over, then the field thaws back from the rim.
    fn fade_duration(&self, c: &Settings, _g: &SpellbookSettings) -> f32 {
        c.hold_time.max(0.2)
    }

    fn on_spawn(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        self.mist_emitter.reset();
        self.glitter_emitter.reset();
        self.pocks.clear_marks();
        self.pocks.set_visible(fx, true);
        self.stones.reset(fx);

        self.seed = fx.rand() * 100.0;
        self.storm_at = 0.0;
        self.stones.roll(fx, Some(self.seed));

        self.sync_stones(c, cast, fx, 0.0);
        self.sync_floor(c, cast, fx, 0.0, 0.0, 0.0, 1.0);
    }

    /// The chill runs out to the circle.
    fn on_travel(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync_particles(c, fx);
        let clock = self.storm_clock(c, cast);
        self.sync_stones(c, cast, fx, clock);
        self.sync_floor(c, cast, fx, ease::out_cubic(cast.u), 0.0, 0.0, 1.0);
        self.mist_fx(c, cast, fx, dt, cast.u);

        // The light waits over the circle.
        cast.position = Self::centre_point(cast).with_y(1.2);
    }

    fn on_impact(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        self.storm_at = cast.age;

        fx.burst(BurstMode::Frost, Self::centre_point(cast).with_y(0.6), BurstOptions { radius: c.chill_burst * 0.3, end_radius: c.chill_burst * g.explosion_intensity, life: 0.8, intensity: c.chill_intensity, opacity: 0.7, fresnel: 1.5, displace: 0.5, squash: 0.5, color_a: Some(c.color_chill_a), color_b: Some(c.color_chill_b), color_c: Some(c.color_chill_c), ..default() });

        fx.flash(c.color_chill_flash, c.chill_flash * g.explosion_intensity);
    }

    /// `t` runs 0..1 through the storm, then 1..2 through the hold. Both halves fly the stones:
    /// the last one of a storm lands a frame or two into the hold.
    fn on_fade(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        if t <= 1.0 {
            // The storm.
            self.sync_particles(c, fx);
            let clock = self.storm_clock(c, cast);
            self.sync_stones(c, cast, fx, clock);
            self.strikes(c, cast, fx);
            self.sync_floor(c, cast, fx, 1.0, 0.0, 0.0, 1.0);

            // The mist thins as the cloud empties, on the envelope the stones arrive on.
            let rate = self.envelope_rate(c, cast);
            self.mist_fx(c, cast, fx, dt, 0.35 + 0.65 * rate);
            fx.rumble(c.rumble * rate * fx.g.camera_shake, dt);
            return;
        }

        // The hold: the frost closes, then the field thaws back.
        let k = saturate(t - 1.0);
        let rime = ease::out_cubic(saturate(k / c.rime_share.max(0.05)));
        let thaw_start = saturate(c.thaw_start);
        let thaw = ease::in_quad(saturate((k - thaw_start) / (1.0 - thaw_start).max(0.05)));

        self.sync_particles(c, fx);
        let clock = self.storm_clock(c, cast);
        self.sync_stones(c, cast, fx, clock);
        self.strikes(c, cast, fx);
        self.sync_floor(c, cast, fx, 1.0, rime, thaw, 1.0 - ease::in_cubic(thaw));

        self.mist_fx(c, cast, fx, dt, 0.3 * (1.0 - thaw));
        self.glitter_fx(c, cast, fx, dt, rime * (1.0 - thaw));
    }

    fn on_destroy(&mut self, _c: &Settings, _cast: &mut CastCtx, fx: &mut Fx) {
        self.stones.reset(fx);
        self.pocks.clear_marks();
        self.pocks.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Hail>("hail");
}
