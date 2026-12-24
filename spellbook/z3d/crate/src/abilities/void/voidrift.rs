//! Void Rift: a slit torn along the aimed line, lying in the floor plane so the camera looks down
//! into it (the reference's `VoidriftAbility`). A black interior with three star shells moving at
//! the wrong rate, a white-hot fracture rim with a crown of cracks, and a lens at the same anchor
//! bending the floor round the lip. Motes near it spiral in and are eaten at the rim; closing runs
//! the tear backwards and leaves a hairline.
//!
//! It opens on two fronts: the portal's own threshold unzips the wound across its width, and the
//! spell marches the ends outward from a small nick at `tearSpeed` while the width never changes.
//! Both are worked out from the cast's age every frame.

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Voidrift as Settings};
use crate::vfx::distortion::{DistortionField, DistortionMode, DistortionOptions, DistortionParams};
use crate::vfx::portal::{Portal, PortalOptions, PortalParams};

pub struct Voidrift {
    rift: Portal,
    lens: DistortionField,
    motes: ParticleId,
    embers: ParticleId,
    mote_emitter: RateEmitter,
    ember_emitter: RateEmitter,
    /// Rolled per cast: the tear grain and the starfield.
    seed: f32,
    /// How many floor stains the racing ends have laid.
    stains: usize,
}

/// The aperture's centre, on the cast line and off the floor.
fn rift_centre(s: &Settings, c: &CastCtx) -> Vec3 {
    c.point_at(saturate(s.centre_bias)).with_y(s.rift_height)
}

/// The aperture's local +Y. At `tilt` 0 it is `-side`, which puts the plane's normal straight up:
/// the rift lies in the floor plane. `tilt` rolls it about the cast line.
fn rift_axis(s: &Settings, c: &CastCtx) -> Vec3 {
    let mut out = c.side * -s.tilt.cos();
    out.y += s.tilt.sin();
    out.normalize_or_zero()
}

/// The full half-length the tear may reach, metres.
fn full_half(s: &Settings, c: &CastCtx) -> f32 {
    (c.length * 0.5 * s.rift_span).max(0.05)
}

/// The slit's half-length now: the ends race at `tearSpeed` off the cast's clock. `retract` 0..1
/// through the close.
fn half_length(s: &Settings, c: &CastCtx, retract: f32) -> f32 {
    let full = full_half(s, c);
    let seed = full.min(s.tear_seed.max(0.01));
    let open = full.min(seed + s.tear_speed * c.age);
    lerp(open, seed, saturate(s.close_draw) * ease::in_cubic(retract))
}

/// How much of the full length the ends have paid out, 0..1.
fn tear_reach(s: &Settings, c: &CastCtx) -> f32 {
    saturate(half_length(s, c, 0.0) / full_half(s, c).max(1e-3))
}

/// The threshold handed to the portal: rising unzips the wound, falling un-tears it in the same
/// places; `afterOpen` leaves a hairline.
fn open_amount(s: &Settings, c: &CastCtx, retract: f32, after: f32) -> f32 {
    let born = saturate(c.age / s.open_time.max(0.02));
    let shut = 1.0 - ease::in_cubic(retract);
    (s.after_open * (1.0 - after)).max(born.min(shut))
}

/// A point on the aperture's plane, `u` along it (-1..1) and `v` across: the shader's
/// `anchor + ax * x + ay * y`, so a mote born at the rim is born at the drawn rim.
fn rift_point(s: &Settings, c: &CastCtx, u: f32, v: f32, retract: f32) -> Vec3 {
    rift_centre(s, c) + c.direction * (u * half_length(s, c, retract)) + rift_axis(s, c) * (v * s.rift_width)
}

impl Voidrift {
    /// The live settings and the beat into both draw calls and both particle systems.
    /// `retract`: 0..1 the ends pulling back; `after`: 0..1 the hairline burning off.
    fn sync_rift(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, retract: f32, after: f32) {
        let g = fx.g;
        let half = half_length(s, c, retract);
        let open = open_amount(s, c, retract, after);
        // The portal's glow isn't scaled by its opacity, so the afterimage fades the four glows.
        let glow = lerp(1.0, s.after_glow, after) * (1.0 - ease::in_quad(after));

        let centre = rift_centre(s, c);
        self.rift.set_placement(centre, c.direction, rift_axis(s, c));
        self.rift.update(
            fx,
            &PortalParams {
                radius_x: half,
                radius_y: s.rift_width.max(0.02),
                margin: s.margin,
                open,
                seam: s.seam,
                tear_jag: s.tear_jag,
                tear_scale: s.tear_scale * g.noise_frequency,
                tear_crawl: s.tear_crawl * g.noise_speed,
                edge_soft: s.edge_soft,
                seed: self.seed,
                opacity: s.opacity * g.opacity * (1.0 - after),
                rim: s.rim,
                rim_glow: s.rim_glow * glow * g.glow,
                core: s.core,
                core_glow: s.core_glow * glow * g.glow,
                throat: s.throat,
                throat_glow: s.throat_glow * glow * g.glow,
                crack_count: s.crack_count,
                crack_width: s.crack_width,
                crack_length: s.crack_length,
                crack_glow: s.crack_glow * glow * g.glow,
                parallax: s.parallax,
                swirl: s.swirl * g.noise_speed,
                interior_fade: s.interior_fade,
                star_size: s.star_size,
                star_twinkle: s.star_twinkle,
                star_gain: s.star_gain * g.glow,
                star_scale_a: s.star_scale_a,
                star_scale_b: s.star_scale_b,
                star_scale_c: s.star_scale_c,
                star_depth_a: s.star_depth_a,
                star_depth_b: s.star_depth_b,
                star_depth_c: s.star_depth_c,
                star_drift_a: s.star_drift_a * g.noise_speed,
                star_drift_b: s.star_drift_b * g.noise_speed,
                star_drift_c: s.star_drift_c * g.noise_speed,
                nebula_scale: s.nebula_scale * g.noise_frequency,
                nebula_speed: s.nebula_speed * g.noise_speed,
                nebula_gain: s.nebula_gain,
                nebula_depth: s.nebula_depth,
                color_void: s.color_void,
                color_rim: s.color_rim,
                color_core: s.color_core,
                color_crack: s.color_crack,
                color_throat: s.color_throat,
                color_star_a: s.color_star_a,
                color_star_b: s.color_star_b,
                color_star_c: s.color_star_c,
                color_nebula_a: s.color_nebula_a,
                color_nebula_b: s.color_nebula_b,
            },
        );

        // The lens, at the same anchor, a little wider than the hole.
        let lens_r = (half * s.lens_radius).max(0.05);
        self.lens.set_anchor_xyz(centre.x, s.lens_lift, centre.z);
        self.lens.update(
            fx,
            &DistortionParams {
                radius: lens_r,
                width: lens_r * s.lens_quad,
                height: lens_r * s.lens_quad,
                // The global distortion gain is applied once, by the emitter.
                strength: s.lens_strength * (1.0 - after) * ease::out_quad(saturate(c.age / 0.18)),
                window: s.lens_window,
                core: s.lens_core,
                swirl: s.lens_swirl,
                max_offset: s.lens_max,
                opacity: 1.0 - after,
                seed: self.seed,
                depth_reject: s.lens_depth_reject,
                depth_fade: s.lens_depth_fade,
                perspective: s.lens_perspective,
                perspective_ref: s.lens_perspective_ref,
                ..default()
            },
        );

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_sink, 0.0);
        motes.u.swirl = s.mote_spin;
        motes.u.swirl_expand = s.mote_pull;
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = 1.1 * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let embers = fx.particles.sys(self.embers);
        embers.set_gradient(s.color_ember_a, s.color_ember_b, s.color_ember_c, Some(s.color_ember_d));
        embers.u.gravity = Vec3::new(0.0, s.ember_gravity, 0.0);
        embers.u.size_scale = s.ember_size * g.particle_size * 7.0;
        embers.u.life_scale = s.ember_lifetime * 0.5 * g.particle_lifetime;
        embers.u.speed_scale = g.particle_speed;
        embers.u.opacity = g.opacity;
        embers.u.glow = 1.4 * g.glow;
        embers.u.stretch = s.ember_stretch;
        embers.u.turbulence = 0.2 * g.turbulence;
    }

    /// Motes drawn in and embers shed. `scale` 0..1 thins them once the rift only holds.
    fn rift_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32, retract: f32) {
        let g = fx.g;

        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            // Born in a ball round a point on the rift, which the swirl also turns about.
            let u = fx.rand_range(-1.0, 1.0);
            let position = rift_point(s, c, u, 0.0, retract);
            fx.emit(self.motes, mote_count, Emit { position, radius: s.mote_spread, direction: Some(Vec3::NEG_Y), speed: s.mote_drift, speed_variance: 0.5, spread: 0.4, size: 0.1, size_variance: 0.6, life: s.mote_lifetime, life_variance: 0.45, ..default() });
        }

        let ember_count = (self.ember_emitter.tick(dt, s.ember_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if ember_count > 0 {
            let v = fx.rand_range(-1.0, 1.0);
            let u = fx.rand_range(-1.0, 1.0);
            let position = rift_point(s, c, u, v, retract);
            // Off the lip, away from the plane on the side it was born.
            let direction = (rift_axis(s, c) * if v >= 0.0 { 0.35 } else { -0.35 }).with_y(0.9).normalize();
            fx.emit(self.embers, ember_count, Emit { position, radius: 0.06, direction: Some(direction), speed: s.ember_speed, speed_variance: 0.8, spread: 0.75, size: 0.14, size_variance: 0.7, life: s.ember_lifetime, life_variance: 0.5, ..default() });
        }
    }

    /// Stains laid on the floor as the ends race past (a count of events, not a distance).
    fn stain_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let full = full_half(s, c);
        let half = half_length(s, c, 0.0);
        let step = 1.0 / s.scorch_rate.max(0.05);
        let wanted = 64.min(((half * 2.0) / step).floor() as usize);

        while self.stains < wanted {
            // Alternate ends, so each front lays its own marks.
            let side = if self.stains % 2 == 0 { 1.0 } else { -1.0 };
            let u = ((self.stains + 1) as f32 / wanted.max(1) as f32) * side;
            let v = fx.rand_range(-0.9, 0.9);
            let position = rift_point(s, c, u, v, 0.0).with_y(0.0);
            self.stains += 1;

            let radius = s.scorch_radius * fx.rand_range(0.75, 1.3);
            fx.decal(DecalType::Scorch, position, DecalOptions { radius, life: s.scorch_life, intensity: s.scorch_intensity * saturate(half / full.max(0.05)), color_a: Some(s.color_scorch), color_b: Some(s.color_scorch_edge), height: 0.012, ..default() });
        }
    }
}

impl Ability for Voidrift {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // No write_depth: the motes are drawn after it and must reach the rim before they vanish.
        let rift = Portal::new(fx, PortalOptions { render_order: 7.0, name: "voidrift.rift".into(), ..default() });

        // Facing the camera, not the floor: a lens lying on the floor it bends would be cut by
        // the floor's own depth.
        let lens = DistortionField::new(fx, DistortionOptions { mode: DistortionMode::Lens, render_order: 4.0, name: "voidrift.lens".into(), ..default() });

        // The swirl orbits each mote about where it was born and shrinks the orbit to nothing
        // (`swirl_expand` below zero): it converges on the rift and is gone.
        let motes = fx.particles.get("voidrift.motes", ParticleOptions { capacity: 1200, shape: ParticleShape::Soft, additive: true, swirl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 0.9;
        u.end_size = 0.1;
        u.size_in = 0.1;
        u.fade_in = 0.14;
        u.fade_out = 0.62;

        // Embers shed by the fracture as it opens.
        let embers = fx.particles.get("voidrift.embers", ParticleOptions { capacity: 1000, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(embers).u;
        u.drag = 1.6;
        u.end_size = 0.2;
        u.size_in = 0.03;
        u.fade_in = 0.04;
        u.fade_out = 0.42;

        Voidrift { rift, lens, motes, embers, mote_emitter: RateEmitter::default(), ember_emitter: RateEmitter::default(), seed: 0.0, stains: 0 }
    }

    fn instance_count(&self) -> usize {
        1 + usize::from(self.lens.visible())
    }

    /// The rift stands open.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.hold_time * g.lifetime).max(0.05)
    }

    /// The tear runs backwards, then the hairline burns off.
    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        (s.close_time + s.after_time).max(0.1)
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.ember_emitter.reset();
        self.stains = 0;
        self.seed = fx.rand() * 100.0;

        self.rift.set_visible(fx, true);
        self.lens.set_visible(fx, true);
        self.sync_rift(s, c, fx, 0.0, 0.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync_rift(s, c, fx, 0.0, 0.0);
        let reach = tear_reach(s, c);
        self.rift_fx(s, c, fx, dt, reach, 0.0);
        self.stain_fx(s, c, fx);

        // The light sits in the rift: the hole lights the floor, nothing travels.
        c.position = rift_centre(s, c);

        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let centre = rift_centre(s, c);

        // The shell of displaced air over the middle of the rift.
        fx.burst(BurstMode::Air, centre, BurstOptions { radius: s.burst_size * 0.2, end_radius: s.burst_size * g.explosion_intensity, life: 0.6, intensity: s.burst_intensity, opacity: 0.85, fresnel: 1.7, displace: 0.55, squash: 0.55, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() });

        // The ring that snaps out across the floor as the ends stop.
        fx.decal(DecalType::Shockwave, centre.with_y(0.0), DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.7, width: 0.05, intensity: 1.0, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        // Embers off the whole length at once.
        let radius = half_length(s, c, 0.0) * 0.8;
        fx.emit(self.embers, (s.burst_embers * g.particle_count).round() as usize, Emit { position: centre, radius, direction: Some(Vec3::Y), speed: s.ember_speed * 2.0, speed_variance: 0.85, spread: 1.0, size: 0.18, size_variance: 0.8, life: s.ember_lifetime * 1.4, life_variance: 0.6, ..default() });

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.2 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // `t` 0..1 while the rift stands, 1..2 while it shuts; the second half is split between
        // the close and the hairline by the live pair of times.
        let k = saturate(t - 1.0);
        let share = s.close_time / (s.close_time + s.after_time).max(0.05);
        let retract = saturate(k / share.max(1e-3));
        let after = saturate((k - share) / (1.0 - share).max(1e-3));

        self.sync_rift(s, c, fx, retract, after);
        c.position = rift_centre(s, c);

        // It eats while open and stops the moment it starts to shut.
        let scale = if t <= 1.0 { 1.0 } else { 1.0 - retract } * 0.8;
        self.rift_fx(s, c, fx, dt, scale, retract);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.rift.set_visible(fx, false);
        self.lens.set_visible(fx, false);
        self.stains = 0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Voidrift>("voidrift");
}
