//! Godspear: a colonnade of lit air walked down the aimed line (the reference's
//! `GodspearAbility`). A rank of volumetric light shafts stands along the cast, leaning with the
//! sun by `shaft_tilt`; each shaft is a real in-scattering integral, brightest seen along its own
//! axis, and lands in a bright band on the floor that comes from the same integral. A caustic net
//! (the canopy's light, folded) runs in a lane down the line, its front locked to the sweep.
//!
//! Four beats. Sweep: a lit window `sweep_width` wide runs from the caster's feet to the far end.
//! Flood: on landing the window opens to the whole rank over `flood_time`. Retract: over the fade
//! it closes back down by `retract` while it dims. Out.
//!
//! A cast keeps one seed; every metre is worked out from the settings each frame. The only
//! particles are ash off the floor under the band, tinted by how lit the shafts are where it's
//! born.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Godspear as Settings, SpellbookSettings};
use crate::vfx::caustics::{CausticShape, CausticSource, Caustics, CausticsOptions, CausticsParams};
use crate::vfx::light_shaft::{LightShaft, LightShaftOptions, LightShaftParams, ShaftLayout};

/// The most shafts in the colonnade.
const MAX_SHAFTS: usize = 8;

pub struct Godspear {
    shafts: LightShaft,
    net: Caustics,
    ash: ParticleId,
    ash_emitter: RateEmitter,
    /// The one roll a cast makes.
    seed: f32,
    /// Shafts drawn this frame.
    live: usize,
    /// The shafts' numbers this frame (the ash reads its light from them).
    shaft: LightShaftParams,
    /// The light's breath, kept for `light_shimmer` (which has no settings).
    light_flicker: f32,
    light_flicker_speed: f32,
}

/// The shafts' own up: from straight up towards the sun by `shaft_tilt` (the light then travels
/// away from the sun and down onto the floor).
fn shaft_up(s: &Settings, fx: &Fx) -> Vec3 {
    let sun = -fx.hooks.sun_direction();
    let sun = if sun.length_squared() < 1e-8 { Vec3::Y } else { sun.normalize() };
    let out = Vec3::Y.lerp(sun, saturate(s.shaft_tilt));
    if out.length_squared() < 1e-8 { Vec3::Y } else { out.normalize() }
}

/// Where along the line the lit window is, 0..1.
fn sweep(c: &CastCtx) -> f32 {
    if c.phase == CastPhase::Travel { saturate(c.u) } else { 1.0 }
}

/// Where the band stands on the floor.
fn band_point(c: &CastCtx) -> Vec3 {
    c.point_at(sweep(c)).with_y(0.0)
}

/// The light rides the band, lifted off the floor.
fn place_light(s: &Settings, c: &mut CastCtx) {
    c.position = band_point(c).with_y(s.light_height);
}

impl Godspear {
    /// `fade`: 1 while the colonnade is lit, down to 0 on the way out; `width`: 0..1 of the rank
    /// lit at once.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, width: f32) {
        let g = fx.g;
        let sweep = sweep(c);
        self.light_flicker = s.light_flicker;
        self.light_flicker_speed = s.light_flicker_speed;

        // The rank, centred on the middle of the cast: shaft 0 at the caster's feet, the last on
        // the target.
        let up = shaft_up(s, fx);
        let axis = -up;
        self.shafts.set_placement(c.point_at(0.5), c.direction, up);

        let count = (s.shaft_count.round().max(1.0) as usize).min(MAX_SHAFTS);
        self.shaft = LightShaftParams {
            layout: ShaftLayout::Line,
            count: count as f32,
            // From the cast's own length, so a short cast gets a short colonnade.
            spacing: (c.length * s.shaft_span) / (count as f32 - 1.0).max(1.0),
            ring: 0.0,
            scatter: s.shaft_scatter,
            seed: self.seed,

            length: s.shaft_length,
            radius_mouth: s.shaft_radius_mouth,
            radius_foot: s.shaft_radius_foot,
            length_jitter: s.shaft_length_jitter,
            radius_jitter: s.shaft_radius_jitter,
            hull_pad: s.shaft_pad,

            steps: s.steps,
            jitter: s.jitter,
            density: s.density,
            extinct: s.extinct,
            soft: s.soft,
            axial_curve: s.axial_curve,
            axial_mouth: s.axial_mouth,
            anisotropy: s.anisotropy,
            contact: s.contact,

            gobo: s.gobo,
            gobo_scale: s.gobo_scale,
            gobo_bias: s.gobo_bias,
            gobo_drift: s.gobo_drift,

            mote: s.shaft_mote,

            bounce: s.bounce,
            pool_soft: s.pool_soft,
            land_band: s.land_band,

            fade,
            sweep,
            sweep_width: width,
            intensity: s.intensity,

            color_mouth: s.color_mouth,
            color_foot: s.color_foot,
            color_mote: s.color_mote,
            color_pool: s.color_pool,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.shafts.update(fx, &self.shaft);
        self.live = self.shafts.instance_count();

        self.sync_net(s, c, fx, fade, sweep, axis);
    }

    /// The caustic net. Its lane is twice the cast's length from the origin with the front at half
    /// the sweep, so the front stands on the lit shaft all the way down.
    fn sync_net(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, sweep: f32, axis: Vec3) {
        let g = fx.g;
        let p = CausticsParams {
            centre: Some(c.origin),
            light_axis: Some(axis),
            // The lane's local +Z is downrange.
            yaw: c.direction.x.atan2(c.direction.z),
            height: s.net_height,
            radius: s.net_width,
            length: c.length * 2.0,
            front: saturate(sweep * 0.5),
            fade,
            now: c.age,
            seed: self.seed,

            depth: s.net_depth,
            ior: s.net_ior,
            dispersion: s.net_dispersion,
            sample_step: s.net_step,
            absorb: s.net_absorb,

            fold_floor: s.net_fold_floor,
            threshold: s.net_threshold,
            gain: s.net_gain,
            sharpness: s.net_sharp,
            rolloff: s.net_rolloff,

            source_amp: s.net_amp,
            cell_scale: s.net_cell_scale,
            cell_ratio: s.net_cell_ratio,
            cell_jitter: s.net_cell_jitter,
            drift_angle: s.net_drift_angle,
            drift_speed: s.net_drift_speed,
            boil: s.net_boil,
            ridge_mix: s.net_ridge_mix,
            ridge_scale: s.net_ridge_scale,
            ridge_power: s.net_ridge_power,

            penumbra: s.net_penumbra,
            lane_width: s.net_width,
            lane_feather: s.net_feather,
            span_back: s.net_back,
            span_front: s.net_ahead,

            additive: true,
            emissive: s.net_emissive * g.glow,
            opacity: s.net_opacity,
            wash: s.net_wash,
            fringe_at: s.net_fringe_at,
            depth_fade: s.net_depth_fade,
            color_net: s.color_net,
            color_fringe: s.color_fringe,
            color_wash: s.color_wash,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.net.update(fx, &p);
    }

    /// Ash off the floor under the band, tinted between unlit grit and grit standing in a beam
    /// by how lit the shafts are where it's born.
    fn ash_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let count = (self.ash_emitter.tick(dt, s.ash_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let position = band_point(c).with_y(s.ash_size * 4.0);
        let probe = position.with_y(position.y.max(s.shaft_radius_foot * 0.5));
        let lit = self.shafts.irradiance_at(probe, Some(&self.shaft));
        let tint = s.color_ash_d.lerp(s.color_ash_a, saturate(lit));
        let direction = (c.direction * 0.3).with_y(1.0).normalize();
        fx.emit(
            self.ash,
            count,
            Emit { position, radius: s.ash_spread, anchor: None, direction: Some(direction), speed: s.ash_speed, speed_variance: 0.8, spread: 0.95, inherit: None, size: 0.1, size_variance: 0.7, life: s.ash_lifetime, life_variance: 0.5, spin: 0.0, tint: Some(tint) },
        );
    }

    /// The ash system's own numbers (metres a second live here, not on the emit).
    fn sync_ash(&self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;
        let ash = fx.particles.sys(self.ash);
        ash.set_gradient(s.color_ash_a, s.color_ash_b, s.color_ash_c, Some(s.color_ash_d));
        ash.u.gravity = Vec3::new(0.0, s.ash_rise, 0.0);
        ash.u.size_scale = s.ash_size * g.particle_size * 7.0;
        ash.u.life_scale = s.ash_lifetime * 0.5 * g.particle_lifetime;
        ash.u.speed_scale = g.particle_speed;
        ash.u.opacity = g.opacity;
        ash.u.glow = s.intensity * 0.8 * g.glow;
        ash.u.turbulence = s.ash_turbulence * g.turbulence;
    }
}

impl Ability for Godspear {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // LINE: the cast is a line and the rank is the line.
        let shafts = LightShaft::new(fx, LightShaftOptions { capacity: MAX_SHAFTS, layout: ShaftLayout::Line, sides: 12, max_steps: 48, render_order: 10.0, name: Some("Godspear:Shafts".into()) });
        // SCROLL: no liquid to bind to. LANE: it runs down the line with a front.
        let net = Caustics::new(fx, CausticsOptions { source: CausticSource::Scroll, shape: CausticShape::Lane, additive: true, render_order: 7.0, name: Some("Godspear:Net".into()), ..default() });

        // Grit off the floor.
        let ash = fx.particles.get("godspear.ash", ParticleOptions { capacity: 700, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(ash).u;
        u.drag = 1.5;
        u.end_size = 0.55;
        u.size_in = 0.1;
        u.fade_in = 0.14;
        u.fade_out = 0.45;

        Godspear { shafts, net, ash, ash_emitter: RateEmitter::new(0.0), seed: 0.0, live: 0, shaft: LightShaftParams::default(), light_flicker: 0.0, light_flicker_speed: 0.0 }
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    /// The colonnade stands after the sweep lands.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// A slow breath, not a flicker.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - self.light_flicker * 0.5 * (1.0 - (c.age * self.light_flicker_speed * TAU).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.ash_emitter.reset();
        self.seed = fx.rand() * 100.0;

        self.shafts.reset(fx);
        self.shafts.roll(fx, Some(self.seed));
        self.net.reset(fx);
        self.net.set_visible(fx, true);

        self.sync(s, c, fx, 1.0, s.sweep_width);
        self.sync_ash(s, fx);

        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        place_light(s, c);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        self.sync(s, c, fx, 1.0, s.sweep_width);
        self.sync_ash(s, fx);
        self.ash_fx(s, c, fx, dt, 1.0);
        place_light(s, c);
        fx.rumble(s.rumble * g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = c.point_at(1.0).with_y(s.shaft_radius_foot);
        // A flare of air where the spear plants, and nothing else: the band is already there.
        fx.burst(
            BurstMode::Air,
            position,
            BurstOptions { radius: s.burst_size * 0.25, end_radius: s.burst_size * g.explosion_intensity, life: 0.55, intensity: s.burst_intensity, opacity: 0.8, fresnel: 2.1, displace: 0.3, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );
        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.6 * g.explosion_intensity;
    }

    /// `t`: 0..1 through the flood and hold, then 1..2 through the retract.
    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let held = t <= 1.0;
        let (width, fade) = if held {
            // The window opens from the travelling slit to the whole rank.
            let open = ease::out_cubic(saturate(t / s.flood_time.max(0.01)));
            (lerp(s.sweep_width, 1.0, open), 1.0)
        } else {
            // ...and closes again by `retract`, so the colonnade withdraws into where it landed.
            let gone = saturate(t - 1.0);
            (lerp(1.0, lerp(1.0, s.sweep_width, saturate(s.retract)), ease::in_out_quad(gone)), 1.0 - ease::in_cubic(gone))
        };

        self.sync(s, c, fx, fade, width);
        self.sync_ash(s, fx);
        self.ash_fx(s, c, fx, dt, fade * if held { 0.7 } else { 0.3 });
        place_light(s, c);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 0;
        self.shafts.reset(fx);
        self.net.clear_ripples();
        self.net.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Godspear>("godspear");
}

