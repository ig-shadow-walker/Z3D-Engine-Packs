//! Dawnbreak (the reference's abilities/lumen/DawnbreakAbility.js): the sun is borrowed and swept
//! across the sky over the zone, low and red at each end and white overhead. The key light hook
//! carries the light; a daystar is drawn where that light comes from, and motes lift off the
//! floor in it.

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::materials::daystar::{DaystarU, daystar_shape};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Dawnbreak as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::scene_hooks::{Hook, HookOwner, HookToken, light_direction};

const DUST_BATCHES: usize = 3;

pub struct Dawnbreak {
    disc: ShapeId,
    motes: ParticleId,
    mote_emitter: RateEmitter,
    owner: HookOwner,
    sun: Option<HookToken>,
    seed: f32,
    warm: f32,
    // The light's factor at this point of the arc (the reference's `lightShimmer`).
    shimmer: f32,
    centre: Vec3,
}

impl Dawnbreak {
    fn centre_point(c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(0.0)
    }

    // The direction the light travels under the hook: the game's own sun blended towards the
    // borrowed one, as the hook blends it.
    fn sun_direction(fx: &Fx, azimuth: f32, elevation: f32, weight: f32) -> Vec3 {
        let base = fx.hooks.sun_direction();
        let want = light_direction(azimuth, elevation);
        let mut out = base.lerp(want, saturate(weight));
        if out.length_squared() < 1e-8 {
            out = want;
        }
        out.normalize()
    }

    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, d: f32, weight: f32, fade: f32) {
        let g = fx.g;

        // The arc.
        let along = saturate(d);
        // (In f32 the sine of pi is just below 0, and a power of that is no number.)
        let climb = (std::f32::consts::PI * along).sin().max(0.0).powf(s.elev_curve.max(0.05));
        let elevation = lerp(s.elev_low, s.elev_high, climb);
        let azimuth = s.az_start + s.az_sweep * along;
        let w = saturate(weight * s.sun_weight);
        self.warm = saturate(climb);
        self.shimmer = lerp(1.0, s.light_noon.max(0.01), self.warm);
        let tint = s.color_horizon.lerp(s.color_zenith, self.warm);

        if let Some(sun) = self.sun {
            fx.hooks.key_light(sun).aim(azimuth, elevation).tint(tint).brightness(lerp(s.intensity_low, s.intensity_high, self.warm)).blend(w);
        }

        // The daystar.
        self.centre = Self::centre_point(c);
        let dir = Self::sun_direction(fx, azimuth, elevation, w);
        let shape = fx.shapes.get_mut(self.disc);
        shape.visible = fade * w > 0.0;
        DaystarU {
            centre: self.centre - dir * s.disc_distance,
            size: s.disc_size.max(0.01),
            span: s.disc_reach.max(s.halo_size * (1.0 + s.flare_length)),
            seed: self.seed,
            fade: fade * w,
            warm: self.warm,
            soft: s.disc_soft,
            limb: s.disc_limb,
            halo: s.halo_size,
            halo_falloff: s.halo_falloff,
            flare: s.flare,
            flare_length: s.flare_length,
            flare_width: s.flare_width,
            granule: s.granule,
            granule_scale: s.granule_scale * g.noise_frequency,
            granule_speed: s.granule_speed * g.noise_speed,
            glow: s.disc_glow * g.glow,
            shader_intensity: g.shader_intensity,
            opacity: s.disc_opacity * g.opacity,
            color_core: s.color_disc,
            color_low: s.color_disc_low,
            color_halo: s.color_halo,
        }
        .set(shape);

        // The dust.
        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = s.mote_speed * g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = s.disc_glow * 0.35 * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        // The local light.
        c.position = Self::centre_point(c).with_y(s.light_height);
    }

    fn dust_fx(&mut self, s: &Settings, fx: &mut Fx, dt: f32, scale: f32) {
        let graze = lerp(s.mote_graze.max(0.01), 1.0, self.warm);
        let mut count = (self.mote_emitter.tick(dt, s.mote_rate * graze * scale, fx.g) as f32 * fx.g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let spread = (s.zone_radius * s.mote_spread).max(0.1);
        let batches = count.min(DUST_BATCHES);
        let per = count.div_ceil(batches);
        while count > 0 {
            let angle = fx.rand_range(0.0, std::f32::consts::TAU);
            let radius = spread * fx.rand().sqrt();
            let mut position = self.centre;
            position.x += angle.cos() * radius;
            position.z += angle.sin() * radius;
            position.y = fx.rand_range(0.05, s.mote_height.max(0.06));
            fx.emit(self.motes, per.min(count), Emit { position, radius: s.mote_jitter, direction: Some(Vec3::Y), speed: s.mote_speed, speed_variance: 0.85, spread: 1.0, size: 0.09, size_variance: 0.7, life: s.mote_lifetime, life_variance: 0.5, spin: 0.0, ..default() });
            count = count.saturating_sub(per);
        }
    }
}

impl Ability for Dawnbreak {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let disc = fx.shapes.add(daystar_shape());
        let motes = fx.particles.get("dawnbreak.motes", ParticleOptions { capacity: 1400, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.8;
        u.end_size = 0.5;
        u.size_in = 0.1;
        u.fade_in = 0.18;
        u.fade_out = 0.45;
        Dawnbreak { disc, motes, mote_emitter: RateEmitter::default(), owner: fx.hooks.owner(), sun: None, seed: 0.0, warm: 0.0, shimmer: 1.0, centre: Vec3::ZERO }
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.sweep_time * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.settle_time.max(0.05)
    }

    fn instance_count(&self) -> usize {
        1
    }

    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        self.shimmer
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.seed = fx.rand() * 100.0;
        self.warm = 0.0;
        self.sun = Some(fx.hooks.acquire(Hook::KeyLight, self.owner, fx.floor));
        let owner = self.owner;
        c.borrow(move |fx| {
            fx.hooks.reclaim(owner);
        });
        self.sync(s, c, fx, 0.0, 0.0, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        let reach = saturate(c.u).powf(s.reach_curve.max(0.05));
        self.sync(s, c, fx, 0.0, reach, 1.0);
        self.dust_fx(s, fx, dt, 0.6);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.sync(s, c, fx, 0.0, 1.0, 1.0);
        fx.flash(s.color_flash, s.crest_flash * fx.g.explosion_intensity);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let along = saturate(t);
        let let_go = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_out_quad(saturate(t - 1.0)) };
        self.sync(s, c, fx, along, let_go, let_go);
        self.dust_fx(s, fx, dt, let_go);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        if let Some(sun) = self.sun.take() {
            fx.hooks.release(sun);
        }
        self.warm = 0.0;
        let shape = fx.shapes.get_mut(self.disc);
        shape.visible = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Dawnbreak>("dawnbreak");
}
