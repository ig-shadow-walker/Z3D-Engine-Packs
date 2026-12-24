//! Sheet Lightning: a far cast that strobes the scene's key light. The stage dims while it
//! charges, then a train of flashes fires inside a slab of mist, each with its own strength and
//! width, and one afterglow lets go (the reference's `SheetLightningAbility`).

use z3d_engine::prelude::*;

use crate::hull_block;
use crate::math::lerp;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Sheetlightning as Settings, SpellbookSettings};
use crate::vfx::filament_paths::{FilamentLook, FilamentOptions, FilamentPaths};
use crate::vfx::scene_hooks::{Hook, HookOwner, HookToken};
use crate::vfx::volume_hull::{HullShape, Medium, VolumeHull, VolumeHullOptions};

/// Filaments it may draw at once, across its three roles: they're filled in order and the last
/// takes what's left.
const CAPACITY: usize = 48;

/// Nodes along one filament.
const SAMPLES: usize = 72;

/// Points across the zone one frame's motes are split between.
const MOTE_BATCHES: usize = 4;

/// 0..1 from a number, the same every time: a pulse must look the same whenever it's drawn.
fn hash1(n: f32) -> f32 {
    let s = (n * 127.1).sin() * 43758.5453;
    s - s.floor()
}

pub struct Sheetlightning {
    paths: FilamentPaths,
    cloud: VolumeHull,
    motes: ParticleId,
    haze: ParticleId,
    mote_emitter: RateEmitter,
    haze_emitter: RateEmitter,
    owner: HookOwner,
    /// The scene's key light while a cast has it.
    sun: Option<HookToken>,
    seed: f32,
    /// So the opening jolt fires on the frame the sheet does.
    opened: bool,
    /// The cast's light this frame: it rides the same envelope as the sun.
    shimmer: f32,
}

impl Sheetlightning {
    /// Seconds between pulses.
    fn period(s: &Settings) -> f32 {
        1.0 / s.strobe_rate.max(0.5)
    }

    /// Pulses in the train.
    fn flash_count(s: &Settings) -> f32 {
        s.flashes.round().max(1.0)
    }

    /// The strobe train and its tail.
    fn impact_length(s: &Settings, g: &SpellbookSettings) -> f32 {
        let train = Self::flash_count(s) * Self::period(s);
        ((train + s.afterglow.max(0.01)) * g.lifetime).max(0.05)
    }

    /// Seconds since the sheet fired; negative while it charges.
    fn clock(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        match c.phase {
            CastPhase::Fade => Self::impact_length(s, g) + c.fade_time,
            CastPhase::Impact => c.impact_time,
            _ => -1.0,
        }
    }

    /// One pulse of the train, 0..1: a hard attack and a fall, its strength and width from its
    /// index and the cast's seed, and now and then a second stroke.
    fn pulse_at(&self, s: &Settings, index: f32, local: f32) -> f32 {
        let decay = s.flash_decay.max(0.2);
        let amp = 1.0 - saturate(s.flash_vary) * hash1(index * 3.7 + self.seed);
        let width = s.flash_width.max(0.005) * (0.55 + 0.9 * hash1(index * 7.1 + self.seed + 4.3));

        let mut env = if local >= 0.0 && local < width { (1.0 - local / width).powf(decay) } else { 0.0 };

        if hash1(index * 11.9 + self.seed + 9.7) < saturate(s.double_chance) {
            let at = local - width * s.double_gap.max(0.2);
            if at >= 0.0 && at < width {
                env = env.max((1.0 - at / width).powf(decay) * s.double_level.max(0.0));
            }
        }
        env * amp
    }

    /// How lit the world is, 0..1, `t` seconds after the sheet fired.
    fn pulse(&self, s: &Settings, t: f32) -> f32 {
        if t < 0.0 {
            return 0.0;
        }
        let period = Self::period(s);
        let flashes = Self::flash_count(s);
        let index = (t / period).floor();

        if index >= flashes {
            // The tail: one decay, no more snaps.
            let over = t - flashes * period;
            let tail = s.afterglow.max(0.01);
            let k = saturate(1.0 - over / tail);
            return k * k * s.afterglow_level.max(0.0);
        }
        self.pulse_at(s, index, t - index * period)
    }

    /// The zone's centre, on the floor.
    fn centre(c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(0.0)
    }

    fn radius(s: &Settings) -> f32 {
        s.zone_radius.max(0.1)
    }

    /// Gives everything the settings and the beat. `env`: 0..1 how lit this frame is; `master`:
    /// 0..1 the cast's own life.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, env: f32, master: f32) {
        let g = fx.g;
        let centre = Self::centre(c);
        let r = Self::radius(s);
        let span = r * s.sheet_span.max(0.05);

        self.sync_key(s, c, fx, env, master);

        // The discharge. Every role is drawn whole: a sheet is already everywhere when it's seen.
        let main = s.strands.round().clamp(0.0, 20.0);
        let cross = s.cross_strands.round().max(0.0).min(CAPACITY as f32 - main);
        let feelers = s.feeler_count.round().max(0.0).min(CAPACITY as f32 - main - cross);

        // The main fracture, running downrange through the cloud.
        let from = (centre - c.direction * span).with_y(s.sheet_height);
        let to = (centre + c.direction * span).with_y(s.sheet_height);
        self.paths
            .role(0)
            .crack(from, to, s.crack_angle, s.crack_length, s.crack_falloff, s.crack_spread, s.crack_start, s.sheet_sag, s.crack_fork_bias)
            .style(1.0, 1.0, 1.0, 1.0)
            .ends(0.0, 1.0, 0.35, 0.35)
            .draw(2.0, 0.08, -1e4, 0.0)
            .set_count(main);

        // The same fracture across it, lower down: two cuts at right angles make a sheet.
        let from = (centre - c.side * span).with_y(s.sheet_height - s.sheet_drop);
        let to = (centre + c.side * span).with_y(s.sheet_height - s.sheet_drop);
        self.paths
            .role(1)
            .crack(from, to, s.crack_angle, s.crack_length, s.crack_falloff, s.crack_spread, s.crack_start, s.sheet_sag * 0.6, s.crack_fork_bias)
            .style(1.0, 0.85, 1.0, 1.0)
            .ends(0.0, 1.0, 0.35, 0.35)
            .draw(2.0, 0.08, -1e4, 0.0)
            .set_count(cross);

        // The feelers hanging out of the belly, stopped well above the floor so they read as
        // reaching into the haze.
        let from = centre.with_y(s.sheet_height - s.sheet_drop * 0.5);
        let to = centre.with_y(s.feeler_floor.max(s.sheet_height - s.feeler_drop));
        self.paths
            .role(2)
            .crack(from, to, s.crack_angle * 1.35, s.crack_length, s.crack_falloff, s.crack_spread * 1.4, s.crack_start, s.feeler_sag, s.crack_fork_bias)
            .style(1.0, 0.7, 0.55, 1.0)
            .ends(0.1, 1.0, 0.2, 0.9)
            .draw(2.0, 0.1, s.feeler_floor, 0.0)
            .set_count(feelers);

        self.paths.role(3).set_count(0.0);

        let look = Self::look(s, g, env);
        self.paths.sync(fx, &look, master, self.seed);

        // The cloud it's buried in. Its emission is the sheet: it rests at `cloud_idle` between
        // pulses, as ionised air keeps glowing a moment.
        let thickness = s.cloud_thickness.max(0.1);
        let idle = saturate(s.cloud_idle);
        let mut block = hull_block!(s, cloud);
        block.emission = s.cloud_emission * (idle + (1.0 - idle) * env);

        let seat = centre.with_y(s.cloud_lift.max(0.2) - thickness * 0.5);
        let across = r * s.cloud_span.max(0.1);
        self.cloud.place(seat, Some(c.direction)).set_size(across, thickness, across).set_fade(fx, master).sync(fx, &block);

        // Particles.
        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = s.sheet_glow * 0.5 * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let haze = fx.particles.sys(self.haze);
        haze.set_gradient(s.color_haze_a, s.color_haze_b, s.color_haze_c, Some(s.color_haze_d));
        haze.u.gravity = Vec3::new(0.0, s.haze_rise, 0.0);
        haze.u.size_scale = s.haze_size * g.particle_size;
        haze.u.life_scale = s.haze_lifetime * 0.5 * g.particle_lifetime;
        haze.u.speed_scale = s.haze_speed * g.particle_speed;
        haze.u.opacity = s.haze_opacity * g.opacity * master;
        haze.u.turbulence = 0.5 * g.turbulence;
    }

    /// Writes the sun: its brightness, its tint and how much of the scene's own sun still shows.
    /// It's never aimed: a whole cloud base lights at once, so the shadows keep their bearings.
    fn sync_key(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, env: f32, master: f32) {
        let charging = c.phase == CastPhase::Travel;

        // The charge ramps the weight in, not the brightness: the dim arrives as the world's own
        // light being taken away.
        let arm = saturate(c.age / s.arm_time.max(0.02));
        let level = if charging { s.key_charge.max(0.0) } else { lerp(s.key_dark.max(0.0), s.key_flash.max(0.0), env) };
        let weight = saturate(s.key_weight) * if charging { arm } else { master };
        let tint = s.color_key_dark.lerp(s.color_key_flash, env);

        if let Some(sun) = self.sun {
            fx.hooks.key_light(sun).brightness(level).tint(tint).blend(weight);
        }
    }

    /// The filaments' look. The pulse touches only the glow, which rests at `sheet_idle`: the
    /// fracture keeps its shape through the train, as strokes go down the same channel.
    fn look(s: &Settings, g: &SpellbookSettings, env: f32) -> FilamentLook {
        let idle = saturate(s.sheet_idle);
        FilamentLook {
            width: s.sheet_width,
            glow_width: s.sheet_glow_width,
            glow_opacity: s.sheet_glow_opacity,
            jitter: s.sheet_jitter,
            jitter_scale: s.sheet_jitter_scale,
            octaves: s.sheet_octaves,
            jitter_falloff: s.sheet_jitter_falloff,
            crawl: s.sheet_crawl,
            pinch: s.sheet_pinch,
            restrike: s.sheet_restrike,
            flicker: s.sheet_flicker,
            flicker_speed: s.sheet_flicker_speed,
            strand_flash: s.sheet_strand_flash,
            core_sharp: s.sheet_core_sharp,
            glow_falloff: s.sheet_glow_falloff,
            soft_fade: s.sheet_soft_fade,
            opacity: s.sheet_opacity,
            glow: s.sheet_glow * (idle + (1.0 - idle) * env),
            color_core: s.color_sheet_core,
            color_inner: s.color_sheet_inner,
            color_outer: s.color_sheet_outer,
            color_halo: s.color_sheet_halo,
            randomness: g.randomness,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            glow_scale: g.glow,
        }
    }

    /// Motes and haze. The motes' rate follows the pulse: the air is only seeded while there's
    /// light to find it with.
    fn air_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, env: f32, master: f32) {
        let g = fx.g;
        let r = Self::radius(s);
        let centre = Self::centre(c);

        let mut mote_count = (self.mote_emitter.tick(dt, s.mote_rate * env, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            let batches = mote_count.min(MOTE_BATCHES);
            let per = mote_count.div_ceil(batches);
            while mote_count > 0 {
                // Through the whole column of air under the cloud, not a shell at its base.
                let position = centre.with_y(s.cloud_lift.max(0.4) * (0.15 + 0.75 * fx.rand()));
                fx.emit(
                    self.motes,
                    per.min(mote_count),
                    Emit { position, radius: r * 0.9, direction: Some(Vec3::Y), speed: s.mote_speed, speed_variance: 0.85, spread: 1.0, size: 0.09, size_variance: 0.7, life: s.mote_lifetime, life_variance: 0.55, spin: 0.0, ..default() },
                );
                mote_count = mote_count.saturating_sub(per);
            }
        }

        let haze_count = (self.haze_emitter.tick(dt, s.haze_rate * master, g) as f32 * g.particle_count).round() as usize;
        if haze_count > 0 {
            let position = centre.with_y(s.cloud_lift.max(0.2) - s.cloud_thickness.max(0.1) * 0.5);
            fx.emit(
                self.haze,
                haze_count,
                Emit {
                    position,
                    radius: r * s.cloud_span.max(0.1) * 0.8,
                    direction: Some(Vec3::NEG_Y),
                    speed: s.haze_speed,
                    speed_variance: 0.7,
                    spread: 1.0,
                    size: 1.4,
                    size_variance: 0.6,
                    life: s.haze_lifetime,
                    life_variance: 0.45,
                    spin: 0.25,
                    ..default()
                },
            );
        }
    }
}

impl Ability for Sheetlightning {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // The discharge: three roles, two draws.
        let paths = FilamentPaths::new(fx, FilamentOptions { samples: SAMPLES, capacity: CAPACITY, render_order: 11.0 });

        // The slab of mist it's buried in: a round footprint, and the one medium that scatters
        // more than it absorbs, so a light inside it reads through it.
        let cloud = VolumeHull::new(fx, VolumeHullOptions { hull: HullShape::Cylinder, medium: Medium::Mist, max_steps: 32, additive: false, render_order: 12.0, ..default() });

        // What the flash catches in the air: there only while there's light.
        let motes = fx.particles.get("sheetlightning.motes", ParticleOptions { capacity: 1600, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.9;
        u.end_size = 0.2;
        u.size_in = 0.06;
        u.fade_in = 0.05;
        u.fade_out = 0.45;

        // The cloud's ragged underside, which hides what's behind it.
        let haze = fx.particles.get("sheetlightning.haze", ParticleOptions { capacity: 900, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.3, ..default() });
        let u = &mut fx.particles.sys(haze).u;
        u.drag = 1.4;
        u.end_size = 2.6;
        u.size_in = 0.16;
        u.fade_in = 0.2;
        u.fade_out = 0.4;

        Sheetlightning { paths, cloud, motes, haze, mote_emitter: RateEmitter::default(), haze_emitter: RateEmitter::default(), owner: fx.hooks.owner(), sun: None, seed: 0.0, opened: false, shimmer: 0.0 }
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        Self::impact_length(s, g)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    fn instance_count(&self) -> usize {
        self.paths.live_count()
    }

    /// The cast's light rides the same envelope as the sun.
    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        self.shimmer
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.haze_emitter.reset();
        self.opened = false;
        self.seed = fx.rand() * 100.0;

        // The scene's sun, borrowed: given back however the cast ends.
        self.sun = Some(fx.hooks.acquire(Hook::KeyLight, self.owner, fx.floor));
        let owner = self.owner;
        c.borrow(move |fx| {
            fx.hooks.reclaim(owner);
        });

        self.paths.set_visible(fx, true);
        self.cloud.set_fade(fx, 0.0);
        self.sync(s, c, fx, 0.0, 0.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        // The cloud fades in with the charge; the fracture stays dark.
        let arm = saturate(c.age / s.arm_time.max(0.02));
        self.sync(s, c, fx, 0.0, arm);

        // The cast's light sits at the sheet's height, so the train rakes down.
        c.position = Self::centre(c).with_y(s.sheet_height.max(0.2));
        self.shimmer = saturate(s.key_charge / s.key_flash.max(0.01));

        self.air_fx(s, c, fx, dt, 0.0, arm);
    }

    fn on_impact(&mut self, _s: &Settings, _c: &mut CastCtx, _fx: &mut Fx) {
        // The train is worked out from the impact's clock; only the jolt waits for it.
        self.opened = false;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, _t: f32) {
        let g = fx.g;
        let t = Self::clock(s, c, g);
        let env = self.pulse(s, t);
        // The hook and the cloud let go together over `release_time`, from the end of the impact.
        let master = if c.phase == CastPhase::Fade { 1.0 - saturate(c.fade_time / s.release_time.max(0.05)) } else { 1.0 };

        if !self.opened && t >= 0.0 {
            self.opened = true;
            fx.shake(s.open_shake * g.explosion_intensity);
        }

        self.sync(s, c, fx, env, master);

        c.position = Self::centre(c).with_y(s.sheet_height.max(0.2));
        self.shimmer = saturate(s.sheet_idle).max(env);

        self.air_fx(s, c, fx, dt, env * master, master);
        // A low roll, weighted by the pulse.
        fx.rumble(s.roll_rumble * env * master, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        fx.hooks.reclaim(self.owner);
        self.sun = None;
        self.opened = false;
        self.paths.clear(fx);
        self.paths.set_visible(fx, false);
        self.cloud.set_fade(fx, 0.0);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Sheetlightning>("sheetlightning");
}
