//! Astral Gate: a ring gate tears open in the air over the zone and obelisks of astral stone
//! climb out of it (the reference's `AstralgateAbility`).
//!
//! The gate is a flat Portal disc at `gateHeight`, its plane's normal straight up. The obelisks
//! are a growth field whose bases sit on that plane; every fragment of every body is tested
//! against the plane in `materials/astral_stone.wesl` and what is still on the far side is
//! discarded, with a hot lip where a body crosses it. A lens at the same anchor bends the air
//! round the rim.
//!
//! The beats: the summoning front runs out; the aperture tears open over `openTime`; a front
//! walks outward from the middle and the bodies come through in order over `pourTime`, each
//! throwing grit and star-stuff as it breaks the plane; they hold, then sink back on
//! `retractCurve` while the hole shuts on the slower `shutCurve`. A cast keeps one seed and one
//! clock; every metre is worked out from the settings each frame.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::geometry::{CrystalOptions, crystal};
use crate::materials::astral_stone::{astral_stone_shape, sync_astral_stone};
use crate::math::lerp;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Astralgate as Settings, SpellbookSettings};
use crate::vfx::distortion::{DistortionFacing, DistortionField, DistortionMode, DistortionOptions, DistortionParams};
use crate::vfx::growth_field::{Breach, GrowthEmerge, GrowthField, GrowthGeometry, GrowthLayout, GrowthOptions, GrowthParams, growth_params};
use crate::vfx::portal::{Portal, PortalOptions, PortalParams};

/// Distinct obelisk silhouettes.
const BODY_VARIANTS: usize = 3;

/// The most bodies a cast. `bodyCount` clamps here.
const MAX_BODIES: usize = 96;

/// The obelisk silhouette the field is first made with (the reference's starting `_shape`).
const FIRST_SHAPE: [f32; 4] = [5.0, 0.16, 0.34, 0.14];

/// A beat's length in seconds, under the global lifetime knob.
fn span(seconds: f32, g: &SpellbookSettings) -> f32 {
    (seconds * g.lifetime).max(0.01)
}

/// The zone's footprint, metres.
fn zone_radius(s: &Settings) -> f32 {
    s.zone_radius.max(0.2)
}

/// The aperture's radius, metres. The growth field reads this too: nothing may come out of a hole
/// it doesn't fit through.
fn aperture_radius(s: &Settings) -> f32 {
    (zone_radius(s) * s.gate_span).max(0.1)
}

/// Where the gate hangs: over the far end of the aimed line.
fn anchor_point(s: &Settings, c: &CastCtx) -> Vec3 {
    c.point_at(1.0).with_y(s.gate_height)
}

/// The obelisk silhouette: sides, taper, roughness, bend.
fn read_shape(s: &Settings) -> [f32; 4] {
    [s.body_sides.round().clamp(3.0, 8.0), s.body_taper, s.body_rough, s.body_bend]
}

/// One obelisk shape: the variant only moves the seed.
fn body_geometry(variant: usize, shape: &[f32]) -> GrowthGeometry {
    GrowthGeometry::from(crystal(&CrystalOptions { seed: 8.1 + variant as f32 * 27.3, sides: shape[0], taper: shape[1], roughness: shape[2], bend: shape[3] }))
}

pub struct Astralgate {
    gate: Portal,
    bodies: GrowthField,
    lens: DistortionField,
    motes: ParticleId,
    grit: ParticleId,
    haze: ParticleId,
    mote_emitter: RateEmitter,
    grit_emitter: RateEmitter,
    haze_emitter: RateEmitter,
    /// Rolled per cast: the tear, the starfield and the lens.
    seed: f32,
    /// Seconds since the summoning front landed.
    land: f32,
    /// One-way: the tear completes once.
    opened: bool,
    live: usize,
    /// The gate's anchor and normal, rewritten every frame.
    anchor: Vec3,
    plane_normal: Vec3,
    /// The field's measurements last frame (for grit shaken off a standing body).
    growth: GrowthParams,
    /// The light's breathing, copied from the settings.
    light_pulse: f32,
    light_pulse_speed: f32,
}

impl Astralgate {
    /// 0..1: how far the aperture has torn open.
    fn open_amount(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        saturate(self.land / span(s.open_time, g))
    }

    /// 0..1: how far the pour front has crossed the aperture.
    fn pour_amount(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        saturate((self.land - span(s.open_time, g)) / span(s.pour_time, g))
    }

    /// The live settings and the cast's state into the gate, the bodies, the lens and the three
    /// particle systems. `fade`: 1 while the gate stands, down to 0 as it shuts; `retract`: 0..1,
    /// how far the bodies have sunk back through.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, retract: f32) {
        let g = fx.g;
        let travelling = c.phase == CastPhase::Travel;
        let aperture = aperture_radius(s);
        self.anchor = anchor_point(s, c);
        let open = if travelling { 0.0 } else { self.open_amount(s, g) };
        let pour = if travelling { 0.0 } else { self.pour_amount(s, g) };

        // The plane: the portal's placement and the stone's clip take it from here. The portal
        // builds its normal as along × up, so with the side as along, up is normal × side.
        self.plane_normal = Vec3::Y;
        let mut axis_y = self.plane_normal.cross(c.side).normalize_or_zero();
        if axis_y.length_squared() < 1e-8 {
            axis_y = c.direction;
        }
        self.gate.set_placement(self.anchor, c.side, axis_y);
        sync_astral_stone(fx, self.bodies.shape(), s, self.anchor, self.plane_normal);

        // The aperture. It shuts on `shutCurve`, slower than the withdrawal, so the hole doesn't
        // close on something still half in it.
        let gate_open = if fade >= 1.0 { open } else { open * (1.0 - (1.0 - fade).powf(s.shut_curve.max(0.05))) };
        self.gate.update(
            fx,
            &PortalParams {
                radius_x: aperture,
                radius_y: aperture,
                margin: s.gate_margin,
                open: gate_open,
                seam: s.tear_seam,
                tear_jag: s.tear_jag,
                tear_scale: s.tear_scale,
                tear_crawl: s.tear_crawl,
                edge_soft: s.edge_soft,
                seed: self.seed,
                opacity: s.gate_opacity * g.opacity,
                rim: s.rim,
                rim_glow: s.rim_glow * g.glow,
                core: s.core,
                core_glow: s.core_glow * g.glow,
                throat: s.throat,
                throat_glow: s.throat_glow * g.glow,
                crack_count: s.crack_count,
                crack_width: s.crack_width,
                crack_length: s.crack_length,
                crack_glow: s.crack_glow * g.glow,
                parallax: s.parallax,
                swirl: s.swirl,
                interior_fade: s.interior_fade,
                star_size: s.star_size,
                star_twinkle: s.star_twinkle,
                star_gain: s.star_gain,
                star_scale_a: s.star_scale_a,
                star_scale_b: s.star_scale_b,
                star_scale_c: s.star_scale_c,
                star_depth_a: s.star_depth_a,
                star_depth_b: s.star_depth_b,
                star_depth_c: s.star_depth_c,
                star_drift_a: s.star_drift_a,
                star_drift_b: s.star_drift_b,
                star_drift_c: s.star_drift_c,
                nebula_scale: s.nebula_scale,
                nebula_speed: s.nebula_speed,
                nebula_gain: s.nebula_gain,
                nebula_depth: s.nebula_depth,
                color_void: s.color_void,
                color_rim: s.color_gate_rim,
                color_core: s.color_gate_core,
                color_crack: s.color_gate_crack,
                color_throat: s.color_gate_throat,
                color_star_a: s.color_star_a,
                color_star_b: s.color_star_b,
                color_star_c: s.color_star_c,
                color_nebula_a: s.color_nebula_a,
                color_nebula_b: s.color_nebula_b,
            },
        );
        self.gate.set_visible(fx, gate_open > 0.002);

        // What comes through. PUSH, not SCALE: the clip only has something to say about a body
        // moving through the plane. The field's footprint is the aperture's.
        self.bodies.sync_geometry(&read_shape(s));
        self.growth = GrowthParams {
            layout: GrowthLayout::Zone,
            emerge: GrowthEmerge::Push,
            origin: c.origin,
            direction: c.direction,
            side: c.side,
            length: c.length,
            centre: Some(self.anchor),
            radius: aperture,
            inner_radius: aperture * saturate(s.body_inner),
            radial_curve: s.body_radial_curve,
            radial_jitter: s.body_radial_jitter,
            angle_jitter: s.body_angle_jitter,
            cluster_radius: -1.0,
            height_near: s.body_height_near,
            height: s.body_height,
            height_curve: s.body_height_curve,
            height_jitter: s.body_height_jitter,
            crown: s.body_crown,
            crown_power: s.body_crown_power,
            peak: s.body_peak,
            peak_width: s.body_peak_width,
            rubble: s.body_rubble,
            rubble_scale: s.body_rubble_scale,
            rubble_spread: s.body_rubble_spread,
            radius_near: s.body_radius_near,
            radius2: s.body_radius,
            radius_curve: s.body_radius_curve,
            radius_jitter: s.body_radius_jitter,
            lean: s.body_lean,
            lean_jitter: s.body_lean_jitter,
            lean_ramp: s.body_lean_ramp,
            lean_forward: Some(s.body_lean_forward),
            lean_outward: s.body_lean_outward,
            twist: s.body_twist,
            tilt: s.body_tilt,
            // The field in the air: a body's base is on the clip plane.
            base_height: s.gate_height,
            base_jitter: 0.0,
            rise_time: s.rise_time,
            rise_overshoot: s.rise_overshoot,
            settle: s.settle,
            spring_rate: s.spring_rate,
            emerge_sink: s.emerge_sink,
            birth_scale: s.birth_scale,
            birth_fade: s.birth_fade,
            breach_at: s.breach_at,
            sink_depth: s.sink_depth,
            randomness: g.randomness,
            ..growth_params()
        };
        if !travelling {
            // A front walking outward from the middle; the group under the centre goes first.
            self.bodies.trigger_radial(c.age, pour, s.rise_stagger * span(s.pour_time, g), false, true);
        }
        let growth = self.growth;
        self.bodies.update(fx, c.age, &growth, retract);
        for breach in self.bodies.take_breaches() {
            self.breach_fx(s, fx, &breach);
        }
        self.live = self.bodies.count();

        // The bent air at the rim. (The global distortion gain is applied once, by the emitter.)
        let lens_radius = (aperture * s.lens_span).max(0.05);
        self.lens.set_anchor_xyz(self.anchor.x, self.anchor.y, self.anchor.z);
        self.lens.update(
            fx,
            &DistortionParams {
                width: lens_radius * 2.0,
                height: lens_radius * 2.0,
                radius: lens_radius,
                core: s.lens_core,
                window: s.lens_window,
                max_offset: s.lens_max_offset,
                fold: s.lens_fold,
                swirl: s.lens_swirl,
                depth_fade: s.lens_depth_fade,
                seed: self.seed,
                strength: s.lens_strength * gate_open * fade,
                opacity: s.lens_opacity,
                ..default()
            },
        );
        self.lens.set_visible(fx, gate_open > 0.01 && fade > 0.01);

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let grit = fx.particles.sys(self.grit);
        grit.set_gradient(s.color_grit_a, s.color_grit_b, s.color_grit_c, Some(s.color_grit_d));
        grit.u.gravity = Vec3::new(0.0, s.grit_gravity, 0.0);
        grit.u.size_scale = s.grit_size * g.particle_size * 7.0;
        grit.u.life_scale = g.particle_lifetime;
        grit.u.speed_scale = g.particle_speed;
        grit.u.opacity = g.opacity;

        let haze = fx.particles.sys(self.haze);
        haze.set_gradient(s.color_haze_a, s.color_haze_b, s.color_haze_c, Some(s.color_haze_d));
        haze.u.gravity = Vec3::new(0.0, s.haze_fall, 0.0);
        haze.u.size_scale = s.haze_size * g.particle_size;
        haze.u.life_scale = s.haze_lifetime * 0.5 * g.particle_lifetime;
        haze.u.speed_scale = s.haze_speed * g.particle_speed;
        haze.u.opacity = s.haze_opacity * g.opacity;
        haze.u.turbulence = 0.3 * g.turbulence;

        self.light_pulse = s.light_pulse;
        self.light_pulse_speed = s.light_pulse_speed;
    }

    /// A small flare at the hand as the summoning front leaves it.
    fn cast_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = (c.origin + c.direction * 0.6).with_y(1.3);
        fx.emit(
            self.motes,
            (20.0 * g.particle_count).round() as usize,
            Emit {
                position,
                radius: 0.15,
                direction: Some(c.direction),
                speed: s.mote_speed * 3.2,
                speed_variance: 0.7,
                spread: 0.6,
                size: 0.1,
                size_variance: 0.6,
                life: s.mote_lifetime * 0.6,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            },
        );
        c.light_boost = s.light_intensity * 0.3 * g.explosion_intensity;
    }

    /// One body breaks the plane: grit thrown off the plane, and a puff of star-stuff scaled by
    /// the body's height.
    fn breach_fx(&mut self, s: &Settings, fx: &mut Fx, breach: &Breach) {
        let g = fx.g;
        // On the plane, not at the body's buried base.
        let position = breach.position.with_y(s.gate_height);
        let mut direction = Vec3::new(breach.position.x - self.anchor.x, 0.0, breach.position.z - self.anchor.z);
        if direction.length_squared() < 1e-6 {
            direction = Vec3::Y;
        }
        let direction = (direction.normalize() * 0.55).with_y(1.0).normalize();
        let radius = breach.radius * 1.2 + 0.05;
        fx.emit(
            self.grit,
            (s.grit_breach * g.particle_count).round() as usize,
            Emit {
                position,
                radius,
                direction: Some(direction),
                speed: s.grit_speed,
                speed_variance: 0.75,
                spread: 0.8,
                size: 0.08,
                size_variance: 0.7,
                life: s.grit_lifetime,
                life_variance: 0.5,
                spin: 9.0,
                ..default()
            },
        );

        fx.emit(
            self.motes,
            (4.0 * breach.height * g.particle_count).round() as usize,
            Emit {
                position,
                radius,
                direction: Some(Vec3::Y),
                speed: s.mote_speed * 1.6,
                speed_variance: 0.75,
                spread: 0.8,
                size: 0.07,
                size_variance: 0.7,
                life: s.mote_lifetime * 0.8,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            },
        );
    }

    /// Everything the standing gate sheds. `open` 0..1: how far the aperture is open; `scale`
    /// 0..1: thinned as the cast withdraws.
    fn gate_fx(&mut self, s: &Settings, fx: &mut Fx, dt: f32, open: f32, scale: f32) {
        let g = fx.g;
        let aperture = aperture_radius(s);
        let anchor = self.anchor;
        if open <= 0.01 {
            return;
        }

        // Motes up out of the aperture, evenly over the opened disc.
        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * open * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            let a = fx.rand() * TAU;
            let r = aperture * open * fx.rand().sqrt();
            fx.emit(
                self.motes,
                mote_count,
                Emit {
                    position: Vec3::new(anchor.x + a.cos() * r, anchor.y + 0.05, anchor.z + a.sin() * r),
                    radius: aperture * 0.08,
                    direction: Some(Vec3::Y),
                    speed: s.mote_speed,
                    speed_variance: 0.75,
                    spread: 0.85,
                    size: 0.06,
                    size_variance: 0.6,
                    life: s.mote_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }

        // Haze down off the underside.
        let haze_count = (self.haze_emitter.tick(dt, s.haze_rate * open * scale, g) as f32 * g.particle_count).round() as usize;
        if haze_count > 0 {
            let a = fx.rand() * TAU;
            let r = aperture * (0.5 + 0.5 * fx.rand());
            fx.emit(
                self.haze,
                haze_count,
                Emit {
                    position: Vec3::new(anchor.x + a.cos() * r, anchor.y - 0.1, anchor.z + a.sin() * r),
                    radius: aperture * 0.2,
                    direction: Some(Vec3::new(a.cos() * 0.4, -1.0, a.sin() * 0.4).normalize()),
                    speed: s.haze_speed,
                    speed_variance: 0.7,
                    spread: 0.75,
                    size: 0.8,
                    size_variance: 0.5,
                    life: s.haze_lifetime,
                    life_variance: 0.4,
                    spin: 0.3,
                    ..default()
                },
            );
        }

        // Grit shaken off whatever already stands.
        let count = self.bodies.count();
        if count == 0 {
            return;
        }
        let grit_count = (self.grit_emitter.tick(dt, s.grit_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if grit_count > 0 {
            let index = ((fx.rand() * count as f32) as usize).min(count - 1);
            let mut position = self.bodies.position_of(index, &self.growth);
            position.y = position.y.max(s.gate_height);
            fx.emit(
                self.grit,
                grit_count,
                Emit {
                    position,
                    radius: 0.2,
                    direction: Some(Vec3::NEG_Y),
                    speed: s.grit_speed * 0.4,
                    speed_variance: 0.7,
                    spread: 0.6,
                    size: 0.06,
                    size_variance: 0.7,
                    life: s.grit_lifetime,
                    life_variance: 0.5,
                    spin: 7.0,
                    ..default()
                },
            );
        }
    }

    /// The tear completes once, tested against the live beat length every frame.
    fn check_beats(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        if self.opened || self.land < span(s.open_time, fx.g) {
            return;
        }
        self.opened = true;
        self.open_fx(s, c, fx);
    }

    /// The hole finishes tearing: the shell, the floor ring, the flash.
    fn open_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let hit = anchor_point(s, c);

        fx.burst(
            BurstMode::Air,
            hit,
            BurstOptions { radius: s.burst_size * 0.2, end_radius: s.burst_size * g.explosion_intensity, life: 0.6, intensity: s.burst_intensity, opacity: 0.7, fresnel: 1.7, displace: 0.4, squash: 0.55, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );

        // On the floor under the gate, not at it.
        fx.decal(DecalType::Shockwave, c.point_at(1.0).with_y(0.0), DecalOptions { radius: zone_radius(s) * s.ring_span * g.explosion_intensity, life: 0.75, width: 0.05, intensity: 1.0, color_a: Some(s.color_ring_a), color_b: Some(s.color_ring_b), ..default() });

        fx.emit(
            self.motes,
            (s.mote_open * g.particle_count).round() as usize,
            Emit {
                position: hit,
                radius: aperture_radius(s) * 0.8,
                direction: Some(Vec3::Y),
                speed: s.mote_speed * 2.4,
                speed_variance: 0.85,
                spread: 0.9,
                size: 0.09,
                size_variance: 0.75,
                life: s.mote_lifetime * 1.3,
                life_variance: 0.6,
                spin: 0.0,
                ..default()
            },
        );

        fx.shake(s.open_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.open_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.1 * g.explosion_intensity;
    }
}

impl Ability for Astralgate {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // A real plane in the world, not billboarded and not writing depth.
        let gate = Portal::new(fx, PortalOptions { render_order: 6.0, name: "AstralGate".into(), ..default() });

        let bodies = GrowthField::new(fx, GrowthOptions { variants: BODY_VARIANTS, capacity: MAX_BODIES, render_order: 2.0, ..GrowthOptions::new(Box::new(body_geometry), astral_stone_shape(), &FIRST_SHAPE) });

        // LENS rather than SHOCK: this one doesn't travel, it sits.
        let lens = DistortionField::new(fx, DistortionOptions { mode: DistortionMode::Lens, facing: Some(DistortionFacing::Billboard), name: "AstralGate:lens".into(), ..default() });

        // Star-stuff coming up out of the hole: additive and curled.
        let motes = fx.particles.get("astralgate.motes", ParticleOptions { capacity: 2600, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.5;
        u.end_size = 0.16;
        u.size_in = 0.07;
        u.fade_in = 0.1;
        u.fade_out = 0.4;

        // Chips shaken off a body as it comes through: lit rock, not additive.
        let grit = fx.particles.get("astralgate.grit", ParticleOptions { capacity: 1600, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(grit).u;
        u.drag = 0.3;
        u.end_size = 0.75;
        u.fade_out = 0.65;

        // Cold haze spilling off the underside.
        let haze = fx.particles.get("astralgate.haze", ParticleOptions { capacity: 1600, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(haze).u;
        u.drag = 2.1;
        u.end_size = 2.8;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.32;

        Astralgate {
            gate,
            bodies,
            lens,
            motes,
            grit,
            haze,
            mote_emitter: RateEmitter::default(),
            grit_emitter: RateEmitter::default(),
            haze_emitter: RateEmitter::default(),
            seed: 0.0,
            land: 0.0,
            opened: false,
            live: 1,
            anchor: Vec3::ZERO,
            plane_normal: Vec3::Y,
            growth: growth_params(),
            light_pulse: 0.0,
            light_pulse_speed: 0.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    /// The tear, the pour and the hold.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        span(s.open_time, g) + span(s.pour_time, g) + span(s.hold_time, g)
    }

    /// The withdrawal: the bodies sink back and the hole shuts.
    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// A gate breathes.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - saturate(self.light_pulse) * 0.5 * (1.0 - (c.age * self.light_pulse_speed).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.grit_emitter.reset();
        self.haze_emitter.reset();
        self.land = 0.0;
        self.opened = false;
        self.seed = fx.rand() * 100.0;

        self.bodies.clear(fx);
        self.bodies.plant(fx, MAX_BODIES.min(s.body_count.round().max(0.0) as usize), s.body_cluster);

        self.sync(s, c, fx, 1.0, 0.0);
        self.cast_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0, 0.0);
        // The light rides the summoning front out, then climbs.
        c.position = c.point_at(c.u).with_y(lerp(1.2, s.gate_height, c.u));
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, _fx: &mut Fx) {
        // Nothing fires here: the tear runs on its own clock from the landing.
        self.land = 0.0;
        c.position = anchor_point(s, c);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let g = fx.g;
        self.land += dt;
        self.check_beats(s, c, fx);

        // `t` 0..1 while the gate stands, 1..2 while it withdraws. The bodies sink on their own
        // curve, ahead of the hole shutting.
        let out = saturate(t - 1.0);
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - out };
        let retract = if t <= 1.0 { 0.0 } else { out.powf(s.retract_curve.max(0.05)) };

        self.sync(s, c, fx, fade, retract);

        // The light climbs out of the hole with the obelisks and sinks with them.
        c.position = anchor_point(s, c);
        c.position.y += s.body_height * saturate(s.light_height) * self.pour_amount(s, g) * (1.0 - retract);

        let open = self.open_amount(s, g) * if t <= 1.0 { 1.0 } else { 1.0 - out };
        self.gate_fx(s, fx, dt, open, fade);
        fx.rumble(s.rumble * fade * 0.6 * g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 1;
        self.land = 0.0;
        self.opened = false;
        self.bodies.clear(fx);
        self.gate.set_visible(fx, false);
        self.lens.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Astralgate>("astralgate");
}
