//! Inkbloom: a bead of ink is carried out to the cast's point, a wash of water soaks the floor
//! there, and pigment blooms through it in fingers (the reference's `InkbloomAbility`).

use z3d_engine::prelude::*;

use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Inkbloom as Settings, SpellbookSettings};
use crate::vfx::ink_diffusion::{InkDiffusion, InkDiffusionParams, InkMode, InkOptions};

const TAU: f32 = std::f32::consts::TAU;

pub struct Inkbloom {
    /// The water under the pigment, and the pigment.
    wash: InkDiffusion,
    pigment: InkDiffusion,
    grains: ParticleId,
    veil: ParticleId,
    grain_emitter: RateEmitter,
    veil_emitter: RateEmitter,
    seed: f32,
    landed: bool,
    land_at: f32,
    bead_distance: f32,
    live: usize,
    /// The light's pulse, as the settings last gave it.
    light_pulse: f32,
    light_pulse_speed: f32,
}

/// Seconds of the spell's own, stretched by the lifetime setting over every spell.
fn span(seconds: f32, g: &SpellbookSettings) -> f32 {
    (seconds * g.lifetime).max(0.005)
}

fn radius(s: &Settings) -> f32 {
    s.zone_radius.max(0.2)
}

/// The middle of the pool, on the floor.
fn centre_point(c: &CastCtx) -> Vec3 {
    c.point_at(1.0).with_y(0.0)
}

/// Where the bead is, `t` of the way from the hand to the pool.
fn bead_point(s: &Settings, c: &CastCtx, along: f32) -> Vec3 {
    let t = saturate(along);
    let p = c.origin + c.direction * lerp(s.hand_forward, c.length, t) + c.side * (s.hand_side * (1.0 - t));
    p.with_y(lerp(s.hand_height, s.drop_lift, t))
}

impl Inkbloom {
    /// Seconds since the bead landed.
    fn soak(&self, c: &CastCtx) -> f32 {
        if self.landed { (c.age - self.land_at).max(0.0) } else { 0.0 }
    }

    /// Seconds since the pigment began to bloom (negative: the wash is still alone).
    fn pigment_age(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        self.soak(c) - span(s.pigment_delay, g)
    }

    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        self.light_pulse = s.light_pulse;
        self.light_pulse_speed = s.light_pulse_speed;
        let centre = centre_point(c);
        let radius = radius(s);
        let soak = self.soak(c);

        let wash = InkDiffusionParams {
            radius,
            height: s.wash_height,
            spread: s.wash_spread,
            spread_power: s.wash_spread_power,
            edge: s.wash_edge,
            clip_soft: s.wash_clip_soft,
            sources: 1.0,
            source_scatter: 0.0,
            source_delay: 0.0,
            finger: 0.0,
            finger_max: 0.0,
            core: s.wash_core,
            falloff: s.wash_falloff,
            film: s.wash_film,
            granulation: s.wash_granulation,
            gran_scale: s.wash_gran_scale,
            ring: s.wash_ring,
            ring_width: s.wash_ring_width,
            dry_time: s.wash_dry_time,
            wet_darken: s.wash_wet_darken,
            gloss: s.wash_gloss,
            gloss_power: s.wash_gloss_power,
            meniscus: s.wash_meniscus,
            opacity: s.wash_opacity * g.opacity,
            fade,
            ceiling: s.wash_ceiling,
            soft_fade: s.wash_soft_fade,
            tint: s.wash_tint,
            tint_density: s.wash_tint_density,
            color_wash: s.wash_color_thin,
            color_body: s.wash_color_body,
            color_deep: s.wash_color_deep,
            color_pool: s.wash_color_pool,
            color_ring: s.wash_color_ring,
            color_wet: s.wash_color_wet,
            color_gloss: s.wash_color_gloss,
            ..default()
        };
        self.wash.set_placement(centre, c.direction);
        self.wash.update(fx, soak, &wash);

        let bloom = InkDiffusionParams {
            radius,
            height: s.bloom_height,
            spread: s.bloom_spread,
            spread_power: s.bloom_spread_power,
            edge: s.bloom_edge,
            clip_soft: s.bloom_clip_soft,
            sources: s.bloom_sources,
            source_scatter: s.bloom_source_scatter,
            source_delay: s.bloom_source_delay,
            finger: s.bloom_finger,
            finger_max: s.bloom_finger_max,
            coarse: s.bloom_coarse,
            onset: s.bloom_onset,
            growth: s.bloom_growth,
            growth_max: s.bloom_growth_max,
            core: s.bloom_core,
            falloff: s.bloom_falloff,
            film: s.bloom_film,
            granulation: s.bloom_granulation,
            gran_scale: s.bloom_gran_scale,
            ring: s.bloom_ring,
            ring_width: s.bloom_ring_width,
            dry_time: s.bloom_dry_time,
            wet_darken: s.bloom_wet_darken,
            gloss: s.bloom_gloss,
            gloss_power: s.bloom_gloss_power,
            meniscus: s.bloom_meniscus,
            opacity: s.bloom_opacity * g.opacity,
            fade,
            ceiling: s.bloom_ceiling,
            soft_fade: s.bloom_soft_fade,
            tint: s.bloom_tint,
            tint_density: s.bloom_tint_density,
            color_wash: s.bloom_color_thin,
            color_body: s.bloom_color_body,
            color_deep: s.bloom_color_deep,
            color_pool: s.bloom_color_pool,
            color_ring: s.bloom_color_ring,
            color_wet: s.bloom_color_wet,
            color_gloss: s.bloom_color_gloss,
            ..default()
        };
        self.pigment.set_placement(centre, c.direction);
        self.pigment.update(fx, self.pigment_age(s, c, g).max(0.0), &bloom);

        self.live = 1 + (s.bloom_sources.round().max(1.0) as usize);

        let grains = fx.particles.sys(self.grains);
        grains.set_gradient(s.color_grain_a, s.color_grain_b, s.color_grain_c, Some(s.color_grain_d));
        grains.u.gravity = Vec3::new(0.0, s.grain_sink, 0.0);
        grains.u.size_scale = s.grain_size * g.particle_size * 7.0;
        grains.u.life_scale = s.grain_lifetime * 0.5 * g.particle_lifetime;
        grains.u.speed_scale = g.particle_speed;
        grains.u.opacity = g.opacity;
        grains.u.turbulence = s.grain_turbulence * g.turbulence;

        let veil = fx.particles.sys(self.veil);
        veil.set_gradient(s.color_veil_a, s.color_veil_b, s.color_veil_c, Some(s.color_veil_d));
        veil.u.gravity = Vec3::new(0.0, s.veil_rise, 0.0);
        veil.u.size_scale = s.veil_size * g.particle_size;
        veil.u.life_scale = s.veil_lifetime * 0.5 * g.particle_lifetime;
        veil.u.speed_scale = s.veil_speed * g.particle_speed;
        veil.u.opacity = s.veil_opacity * g.opacity;
        veil.u.turbulence = 0.5 * g.turbulence;
    }

    /// Grains shed along the bead's path: so many a metre, whatever the frame rate.
    fn bead_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let step = 1.0 / s.drop_rate.max(0.05);
        while c.front - self.bead_distance >= step {
            self.bead_distance += step;
            let position = bead_point(s, c, saturate(self.bead_distance / c.length));
            fx.emit(
                self.grains,
                2,
                Emit { position, radius: 0.05, direction: Some(Vec3::NEG_Y), speed: s.grain_speed * 0.5, speed_variance: 0.6, spread: 0.7, size: 0.7, size_variance: 0.5, life: s.grain_lifetime * 0.5, life_variance: 0.5, spin: 0.0, ..default() },
            );
        }
    }

    /// Grains carried on the pigment's front, and a low veil over the pool.
    fn bloom_fx(&mut self, s: &Settings, fx: &mut Fx, dt: f32, scale: f32) {
        let sources = s.bloom_sources.round().max(1.0) as usize;

        let grain_count = (self.grain_emitter.tick(dt, s.grain_rate * scale, fx.g) as f32 * fx.g.particle_count).round() as usize;
        if grain_count > 0 {
            // On the front of one nucleus, picked afresh each time.
            let which = ((fx.rand() * sources as f32).floor() as usize).min(sources - 1);
            let nucleus = self.pigment.source_point(which);
            let front = self.pigment.front_radius(which);
            let band = front * saturate(s.grain_band);
            let angle = fx.rand() * TAU;
            let r = (front + fx.rand_range(-band, band)).max(0.0);
            let position = Vec3::new(nucleus.x + angle.cos() * r, s.bloom_height + 0.02, nucleus.z + angle.sin() * r);
            fx.emit(
                self.grains,
                grain_count,
                Emit {
                    position,
                    radius: band * 0.5 + 0.04,
                    direction: Some(Vec3::new(angle.cos(), 0.25, angle.sin()).normalize()),
                    speed: s.grain_speed,
                    speed_variance: 0.75,
                    spread: 0.55,
                    size: 1.0,
                    size_variance: 0.65,
                    life: s.grain_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }

        let veil_count = (self.veil_emitter.tick(dt, s.veil_rate * scale, fx.g) as f32 * fx.g.particle_count).round() as usize;
        if veil_count > 0 {
            let front = self.pigment.front_radius(0).max(0.05);
            let angle = fx.rand() * TAU;
            let r = front * fx.rand().sqrt() * 0.7;
            let nucleus = self.pigment.source_point(0);
            let position = Vec3::new(nucleus.x + angle.cos() * r, fx.rand_range(0.05, 0.35), nucleus.z + angle.sin() * r);
            fx.emit(
                self.veil,
                veil_count,
                Emit { position, radius: front * 0.12 + 0.05, direction: Some(Vec3::Y), speed: s.veil_speed, speed_variance: 0.7, spread: 0.85, size: 1.0, size_variance: 0.5, life: s.veil_lifetime, life_variance: 0.45, spin: 0.2, ..default() },
            );
        }
    }
}

impl Ability for Inkbloom {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let wash = InkDiffusion::new(fx, InkOptions { mode: InkMode::Wash, sources: 1, satellites: 1, render_order: 5.0, name: Some("inkbloom.wash".into()) });
        let pigment = InkDiffusion::new(fx, InkOptions { mode: InkMode::Bloom, sources: 4, satellites: 1, render_order: 6.0, name: Some("inkbloom.pigment".into()) });

        let grains = fx.particles.get("inkbloom.grains", ParticleOptions { capacity: 1400, shape: ParticleShape::Soft, additive: false, curl: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(grains).u;
        // Water, not air.
        u.drag = 2.4;
        u.end_size = 0.55;
        u.size_in = 0.08;
        u.fade_in = 0.12;
        u.fade_out = 0.5;

        let veil = fx.particles.get("inkbloom.veil", ParticleOptions { capacity: 700, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(veil).u;
        u.drag = 2.1;
        u.end_size = 2.4;
        u.size_in = 0.2;
        u.fade_in = 0.25;
        u.fade_out = 0.4;

        Inkbloom {
            wash,
            pigment,
            grains,
            veil,
            grain_emitter: RateEmitter::default(),
            veil_emitter: RateEmitter::default(),
            seed: 0.0,
            landed: false,
            land_at: 0.0,
            bead_distance: 0.0,
            live: 2,
            light_pulse: 0.0,
            light_pulse_speed: 0.0,
        }
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        span(s.hold_time, g)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// The wash, and each nucleus of pigment.
    fn instance_count(&self) -> usize {
        self.live
    }

    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - saturate(self.light_pulse) * 0.5 * (1.0 - (c.age * self.light_pulse_speed).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.grain_emitter.reset();
        self.veil_emitter.reset();
        self.landed = false;
        self.land_at = 0.0;
        self.bead_distance = 0.0;
        self.seed = fx.rand() * 100.0;
        self.wash.roll(fx, Some(self.seed));
        self.pigment.roll(fx, Some(self.seed));
        self.sync(s, c, fx, 0.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 0.0);
        c.position = bead_point(s, c, c.u);
        self.bead_fx(s, c, fx);
        fx.rumble(s.rumble * fx.g.camera_shake * 0.5, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.landed = true;
        self.land_at = c.age;
        c.position = centre_point(c).with_y(0.15);
        fx.shake(s.drop_shake * g.explosion_intensity * g.camera_shake);
        self.sync(s, c, fx, 1.0);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_quad(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade);
        c.position = centre_point(c).with_y(0.15);

        // The grains ride the front while it's still spreading, and thin out as it arrives.
        let front = self.pigment.front_radius(0);
        let spreading = 1.0 - saturate(front / radius(s).max(0.2));
        self.bloom_fx(s, fx, dt, fade * (0.25 + 0.75 * spreading));
        fx.rumble(s.rumble * fade * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 2;
        self.landed = false;
        self.land_at = 0.0;
        self.wash.reset(fx);
        self.pigment.reset(fx);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Inkbloom>("inkbloom");
}
