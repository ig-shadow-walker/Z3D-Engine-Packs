//! Carapace: a dome of chitin plates that closes over the aimed spot (the reference's
//! `CarapaceAbility`).
//!
//! The dome is a `PlateShell`: the Voronoi cells of a half sphere, each a solid plate that flies
//! in and locks against its neighbours from the ground up. Its footprint is the aim circle. The
//! floor under it is a `GroundField` in plate mode that spreads with the dome, so the floor and
//! the shell are one event.
//!
//! Three beats: motes run ahead of the front while it travels; at the impact the plates close
//! (the impact phase is as long as the build, then the hold); through the fade the seams come
//! apart along the tessellation and the dome is withdrawn. No shatter: the plates stop touching.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::ease;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Carapace as Settings, SpellbookSettings};
use crate::vfx::colony::{PlateShell, PlateShellOptions, PlateShellParams};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};

/// The most plates: `sites` is held to it.
const MAX_PLATES: usize = 96;

/// The most plates that may shed chips in one frame, so a dropped frame doesn't land thirty at
/// once.
const CHIP_BATCH: usize = 4;

pub struct Carapace {
    shell: PlateShell,
    /// The floor the dome grows out of, in the same interlocking plates.
    apron: GroundField,
    chips: ParticleId,
    dust: ParticleId,
    motes: ParticleId,
    dust_emitter: RateEmitter,
    mote_emitter: RateEmitter,
    /// The one thing a cast keeps: it seeds the sites' spiral and the plates' dice.
    seed: f32,
    /// The seams have started to open.
    opened: bool,
    /// Plates that have shed their chips.
    landed: usize,
    live: usize,
    /// What the dome was last given, for `progress` and `plate_centre`.
    params: PlateShellParams,
    /// The light's factor this frame.
    shimmer: f32,
}

/// A beat's length in seconds, under the global lifetime.
fn span(seconds: f32, g: &SpellbookSettings) -> f32 {
    (seconds * g.lifetime).max(0.01)
}

/// The footprint, in metres: what the aim circle measured out.
fn radius(s: &Settings) -> f32 {
    s.zone_radius.max(0.2)
}

/// The dome's crown height, in metres.
fn dome_rise(s: &Settings) -> f32 {
    radius(s) * s.dome_height.max(0.05)
}

/// Where the dome stands: the far end of the aimed line, on the floor.
fn centre_point(c: &CastCtx) -> Vec3 {
    c.point_at(1.0).with_y(0.0)
}

/// Seconds since the front arrived: zero while it is still on its way.
fn since_land(c: &CastCtx) -> f32 {
    if c.phase == CastPhase::Travel { 0.0 } else { c.impact_time + c.fade_time }
}

impl Carapace {
    /// Seconds the dome takes to close, from the live plate count: worked out from `stagger`
    /// and `lock_time`, so the phase and the build can't disagree.
    fn build_span(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        let plates = self.shell.plates().max(1);
        span((plates - 1) as f32 * s.stagger + s.lock_time, g)
    }

    /// The dome, the apron and the three particle systems from the settings. The dome is synced
    /// whether or not it has started to close, so the one that arrives is the one the settings
    /// ask for now. `fade`: 1 while the dome stands, down to 0 as it goes; `open`: 0..1 how far
    /// the seams have come apart.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, open: f32) {
        let g = fx.g;
        let now = since_land(c);
        let radius = radius(s);
        let centre = centre_point(c);

        let p = PlateShellParams {
            // Only these three cut the dome again.
            sites: s.sites.round().clamp(12.0, MAX_PLATES as f32),
            seed: self.seed,
            jitter: (s.jitter * g.randomness).max(0.0),

            // The footprint is the aim circle, in both lateral axes.
            radius_x: radius,
            radius_z: radius,
            radius_y: dome_rise(s),
            thickness: s.thickness,
            // The seams open along the tessellation as the dome lets go: the whole exit.
            seam: s.seam + s.open_seam * open,
            fly_out: s.fly_out,
            tumble_spin: s.tumble_spin,
            tumble_swing: s.tumble_swing,

            // Scaled by the global lifetime here and in `build_span`, from the same two
            // settings.
            stagger: s.stagger * g.lifetime,
            lock_time: s.lock_time * g.lifetime,
            order_scatter: s.order_scatter,
            // Held at full size and withdrawn late: `open_retract` above 1 keeps the dome its
            // own size while the seams are opening.
            retract: 1.0 - saturate(open).powf(s.open_retract.max(0.2)),

            tint_height: s.tint_height,
            tint_jitter: s.tint_jitter * g.randomness,
            wrap: s.wrap,
            rim_pow: s.rim_pow,
            rim_gain: s.rim_gain,
            sheen_pow: s.sheen_pow,
            sheen_gain: s.sheen_gain,
            // The gaps are lit from inside, and get brighter as they widen.
            seam_glow: s.seam_glow * (1.0 + s.open_spill * open) * g.shader_intensity,
            arrive_gain: s.arrive_gain,
            glow: s.glow * fade * g.glow,

            plate_a: s.color_plate_a,
            plate_b: s.color_plate_b,
            plate_c: s.color_plate_c,
            plate_d: s.color_plate_d,
            rim_color: s.color_rim,
            sheen_color: s.color_sheen,
            seam_color: s.color_seam,
            arrive_color: s.color_arrive,
        };
        self.shell.set_placement(centre, Some(c.direction));
        self.shell.update(fx, now, &p);
        self.params = p;

        let apron = GroundParams {
            centre: Some(centre),
            // The quad carries the caster's heading, so the plates' grain runs downrange and
            // the relief is lit from the side the dome is.
            yaw: c.direction.x.atan2(c.direction.z),
            height: s.apron_height,
            radius: radius * s.apron_radius,
            // The apron spreads with the dome, not ahead of it; receding takes it back out
            // from the rim inward.
            grow: self.shell.progress(now, &p),
            recede: ease::in_quad(saturate(open)),
            fade,
            seed: self.seed,
            edge: s.apron_edge,
            ragged: s.apron_ragged,
            ragged_scale: s.apron_ragged_scale,
            warp: s.apron_warp,
            relief: s.apron_relief,
            ambient: s.apron_ambient,
            wrap: s.apron_wrap,
            specular: s.apron_specular,
            gloss: s.apron_gloss,
            cell: s.apron_cell,
            cell_jitter: s.apron_cell_jitter,
            seam: s.apron_seam,
            thickness: s.apron_thickness,
            lift: s.apron_lift,
            additive: false,
            emissive: s.apron_emissive * g.shader_intensity,
            opacity: s.apron_opacity,
            depth_fade: s.apron_depth_fade,
            color_base: s.color_apron_base,
            color_edge: s.color_apron_edge,
            color_glow: s.color_apron_glow,
            color_deep: s.color_apron_deep,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.apron.update(fx, &apron);

        self.live = self.shell.count();
        // Something in the dome breathes: a slow cosine, so the closed dome looks lived in.
        self.shimmer = 1.0 - saturate(s.light_pulse) * 0.5 * (1.0 - (c.age * s.light_pulse_speed).cos());
        self.sync_particles(s, fx);
    }

    /// The three particle systems' colours and scales, every frame.
    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;
        let chips = fx.particles.sys(self.chips);
        chips.set_gradient(s.color_chip_a, s.color_chip_b, s.color_chip_c, Some(s.color_chip_d));
        chips.u.gravity = Vec3::new(0.0, s.chip_gravity, 0.0);
        chips.u.size_scale = s.chip_size * g.particle_size * 7.0;
        chips.u.life_scale = s.chip_lifetime * 0.5 * g.particle_lifetime;
        chips.u.speed_scale = g.particle_speed;
        chips.u.opacity = g.opacity;

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = s.dust_speed * g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = 0.35 * g.turbulence;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = 1.15 * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;
    }

    /// The cast: a puff of motes off the hand, sent down the line.
    fn cast_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = (c.origin + c.direction * 0.6).with_y(1.2);
        let count = (22.0 * g.particle_count).round() as usize;
        fx.emit(self.motes, count, Emit { position, radius: 0.16, direction: Some(c.direction), speed: s.mote_speed * 4.0, speed_variance: 0.7, spread: 0.6, size: 0.09, size_variance: 0.6, life: s.mote_lifetime * 0.7, life_variance: 0.5, spin: 0.0, ..default() });
        c.light_boost = s.light_intensity * 0.3 * g.explosion_intensity;
    }

    /// Chips off each plate as it lands: `progress` is 0..1 of the dome that has locked.
    fn landing_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, progress: f32) {
        let g = fx.g;
        let plates = self.shell.plates();
        if plates == 0 {
            return;
        }
        let centre = centre_point(c);
        let front = (saturate(progress) * plates as f32).floor() as usize;
        let per = (s.chip_land * g.particle_count).round();
        let mut budget = CHIP_BATCH;
        while self.landed < front && budget > 0 {
            budget -= 1;
            let index = self.landed;
            self.landed += 1;
            if per <= 0.0 {
                continue;
            }
            let plate = self.shell.plate_centre(index, &self.params);
            // Outward along the dome's own normal at that plate: a chip flicks off the face
            // it was struck against, not upward.
            let direction = (plate - centre).normalize_or_zero();
            fx.emit(self.chips, per as usize, Emit { position: plate, radius: 0.12, direction: Some(direction), speed: s.chip_speed, speed_variance: 0.8, spread: 0.9, size: 0.09, size_variance: 0.7, life: s.chip_lifetime, life_variance: 0.5, spin: 9.0, ..default() });
        }
    }

    /// Dust off the rim and motes out through the seams, while the dome stands.
    fn dome_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32, open: f32) {
        let g = fx.g;
        let radius = radius(s);
        let centre = centre_point(c);

        let dust_count = (self.dust_emitter.tick(dt, s.dust_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if dust_count > 0 {
            // On the rim, on the floor: the dust is the dome pushing air out from under itself.
            let a = fx.rand() * TAU;
            let position = Vec3::new(centre.x + a.cos() * radius, 0.08, centre.z + a.sin() * radius);
            let direction = Vec3::new(a.cos(), 0.35, a.sin()).normalize();
            fx.emit(self.dust, dust_count, Emit { position, radius: radius * 0.14, direction: Some(direction), speed: s.dust_speed, speed_variance: 0.7, spread: 0.7, size: 0.9, size_variance: 0.5, life: s.dust_lifetime, life_variance: 0.4, spin: 0.3, ..default() });
        }

        // The leak scales with the gaps: a sealed dome is nearly tight, an open one is pouring.
        let leak = scale * (1.0 + s.open_spill * 0.35 * open);
        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * leak, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            // On the shell itself, at a random height: the seams are everywhere on it.
            let a = fx.rand() * TAU;
            let h = fx.rand();
            let r = radius * (1.0 - h * h).max(0.0).sqrt();
            let position = Vec3::new(centre.x + a.cos() * r, dome_rise(s) * h, centre.z + a.sin() * r);
            let direction = Vec3::new(a.cos() * 0.5, 1.0, a.sin() * 0.5).normalize();
            fx.emit(self.motes, mote_count, Emit { position, radius: radius * 0.08, direction: Some(direction), speed: s.mote_speed, speed_variance: 0.7, spread: 0.9, size: 0.06, size_variance: 0.6, life: s.mote_lifetime, life_variance: 0.5, spin: 0.0, ..default() });
        }
    }

    /// The front arrives: a burst inside the footprint, a ring, cracks under the rim, dust.
    fn seal_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let radius = radius(s);
        let centre = centre_point(c);

        fx.burst(
            BurstMode::Earth,
            centre.with_y(dome_rise(s) * 0.35),
            BurstOptions {
                radius: s.burst_size * 0.25,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.7,
                intensity: s.burst_intensity,
                opacity: 0.7,
                fresnel: 1.3,
                displace: 0.55,
                squash: 0.75,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        fx.decal(DecalType::Shockwave, centre, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.6, width: 0.06, intensity: 1.0, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });
        // Fractures under the rim: the floor takes the weight of the dome, and this outlives
        // the cast.
        fx.decal(DecalType::Crack, centre, DecalOptions { radius: s.crack_radius, life: s.crack_life, intensity: s.crack_intensity, width: 0.5, color_a: Some(s.color_crack_deep), color_b: Some(s.color_crack), ..default() });

        let count = (40.0 * g.particle_count).round() as usize;
        fx.emit(self.dust, count, Emit { position: centre, radius: radius * 0.9, direction: Some(Vec3::Y), speed: s.dust_speed * 3.0, speed_variance: 0.8, spread: 1.0, size: 1.4, size_variance: 0.5, life: s.dust_lifetime * 1.3, life_variance: 0.4, spin: 0.4, ..default() });

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_seal_flash, s.seal_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.9 * g.explosion_intensity;
    }

    /// The seams let go: chips and what was inside, straight up.
    fn open_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let radius = radius(s);
        let centre = centre_point(c);

        let chips = Emit { position: centre, radius: radius * 0.8, direction: Some(Vec3::Y), speed: s.chip_speed * 1.5, speed_variance: 0.85, spread: 1.0, size: 0.11, size_variance: 0.8, life: s.chip_lifetime * 1.5, life_variance: 0.6, spin: 11.0, ..default() };
        fx.emit(self.chips, (s.open_chips * g.particle_count).round() as usize, chips.clone());
        fx.emit(self.motes, (70.0 * g.particle_count).round() as usize, Emit { radius: radius * 0.5, speed: s.mote_speed * 3.5, spread: 0.8, size: 0.08, life: s.mote_lifetime * 1.4, spin: 0.0, ..chips });

        fx.flash(s.color_open_flash, s.open_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * s.light_spill * 0.4 * g.explosion_intensity;
    }
}

impl Ability for Carapace {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let shell = PlateShell::new(fx, PlateShellOptions { capacity: MAX_PLATES, render_order: 2.0, cast_shadow: true, receive_shadow: true, name: Some("Carapace:shell".into()) });
        let apron = GroundField::new(fx, GroundOptions { mode: GroundMode::Plate, additive: false, name: Some("CarapaceApron".into()), ..default() });

        // Chips struck off a plate as it lands.
        let chips = fx.particles.get("carapace.chips", ParticleOptions { capacity: 1400, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(chips).u;
        u.drag = 0.4;
        u.end_size = 0.75;
        u.fade_out = 0.65;

        // Dust pushed out from under the rim.
        let dust = fx.particles.get("carapace.dust", ParticleOptions { capacity: 1600, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.0;
        u.end_size = 3.0;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.32;

        // Motes: what gets out through the seams.
        let motes = fx.particles.get("carapace.motes", ParticleOptions { capacity: 1800, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.6;
        u.end_size = 0.16;
        u.size_in = 0.07;
        u.fade_in = 0.09;
        u.fade_out = 0.4;

        Carapace {
            shell,
            apron,
            chips,
            dust,
            motes,
            dust_emitter: RateEmitter::default(),
            mote_emitter: RateEmitter::default(),
            seed: 0.0,
            opened: false,
            landed: 0,
            live: 0,
            params: PlateShellParams::default(),
            shimmer: 1.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    /// The build, then the hold.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        self.build_span(s, g) + span(s.hold_time, g)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        self.shimmer
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.mote_emitter.reset();
        self.opened = false;
        self.landed = 0;
        self.seed = fx.rand() * 100.0;

        self.apron.set_visible(fx, true);
        self.sync(s, c, fx, 1.0, 0.0);
        self.cast_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0, 0.0);

        // A few motes run out ahead of the front, so the footprint is announced before anything
        // lands on it. Off the line, so they don't read as a dotted trail.
        let g = fx.g;
        let count = (self.mote_emitter.tick(dt, s.mote_rate * 0.4, g) as f32 * g.particle_count).round() as usize;
        if count > 0 {
            let height = fx.rand_range(0.1, 0.7);
            let position = c.point_at(c.u.max(0.05)).with_y(height);
            fx.emit(self.motes, count, Emit { position, radius: 0.35, direction: Some(Vec3::Y), speed: s.mote_speed, speed_variance: 0.7, spread: 1.0, size: 0.05, size_variance: 0.6, life: s.mote_lifetime * 0.8, life_variance: 0.5, spin: 0.0, ..default() });
        }

        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.landed = 0;
        self.seal_fx(s, c, fx);
        c.position = centre_point(c).with_y(dome_rise(s) * s.light_height);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // `t` runs 0 to 1 through the close and the hold, then 1 to 2 as the seams open. Cubic
        // on the way out, so the dome holds together and then lets go.
        let open = saturate(t - 1.0);
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(open) * 0.85 };

        if !self.opened && open > 0.0 {
            self.opened = true;
            self.open_fx(s, c, fx);
        }

        self.sync(s, c, fx, fade, open);

        let progress = self.shell.progress(since_land(c), &self.params);
        self.landing_fx(s, c, fx, progress);
        self.dome_fx(s, c, fx, dt, fade, open);

        // The light hangs inside the dome, and brightens as the seams widen: it is getting out.
        c.position = centre_point(c).with_y(dome_rise(s) * saturate(s.light_height));
        c.light_boost = c.light_boost.max(s.light_intensity * 0.12 * s.light_spill * open);

        // Still rumbling while plates are landing, and nothing after that.
        if progress < 1.0 {
            fx.rumble(s.rumble * fx.g.camera_shake, dt);
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.opened = false;
        self.landed = 0;
        self.live = 0;
        self.shell.reset(fx);
        self.apron.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Carapace>("carapace");
}
