//! Photon Lattice: a grid of thin beams hanging over the circle (the reference's
//! `PhotonLatticeAbility`). Three families of beams (across, up and downrange) cross at the grid's
//! nodes, and every node is bright only because two beams add there: nothing is drawn at the
//! nodes. The beams grow from their own midpoints while the cast travels, lock with a ring on the
//! floor, stand, and draw back into their midpoints as they fade.
//!
//! A cast keeps one seed; the grid is worked out from the settings each frame.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::decals::{DecalOptions, DecalType};
use crate::materials::photon_beam::{MAX_PHOTON_BEAMS, PhotonBeamU, photon_beam_count, photon_beam_shape};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Photonlattice as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;

/// The most nodes on an axis.
const MAX_NODES: f32 = 5.0;

pub struct Photonlattice {
    beams: ShapeId,
    motes: ParticleId,
    mote_emitter: RateEmitter,
    /// The one roll a cast makes.
    seed: f32,
    /// Beams drawn this frame.
    live: usize,
    /// The light's swell, kept for `light_shimmer` (which has no settings).
    light_sway: f32,
    light_sway_speed: f32,
}

/// Where the grid hangs: over the middle of the circle.
fn centre_point(c: &CastCtx) -> Vec3 {
    c.point_at(1.0).with_y(0.0)
}

/// The light hangs in the middle of the grid.
fn place_light(s: &Settings, c: &mut CastCtx) {
    c.position = centre_point(c).with_y(s.lattice_lift);
}

impl Photonlattice {
    /// `fade`: 0..1 master; `assemble`: 0..1 of each beam drawn; `locked`: 0..1 of the standing
    /// grid's behaviour.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, assemble: f32, locked: f32) {
        let g = fx.g;
        self.light_sway = s.light_sway;
        self.light_sway_speed = s.light_sway_speed;

        let gx = s.grid_x.round().clamp(1.0, MAX_NODES);
        let gy = s.grid_y.round().clamp(1.0, MAX_NODES);
        let gz = s.grid_z.round().clamp(1.0, MAX_NODES);
        // Across and downrange come off the circle; height is its own metre.
        let reach = (s.zone_radius * s.lattice_spread).max(0.05);
        let walk = c.age * s.pulse_speed;
        let u = PhotonBeamU {
            anchor: centre_point(c),
            along: c.direction,
            side: c.side,
            up: Vec3::Y,
            grid: Vec3::new(gx, gy, gz),
            span: Vec3::new(reach, s.lattice_height.max(0.05), reach),
            lift: s.lattice_lift,
            overhang: s.lattice_overhang.max(0.0),
            spin: s.lattice_spin + c.age * s.lattice_spin_speed,
            seed: self.seed,
            radius: s.beam_radius.max(0.001),
            halo_scale: s.halo_scale.max(1.0),
            hull_pad: s.hull_pad.max(1.2),
            assemble: saturate(assemble),
            stagger: s.stagger.clamp(0.0, 0.95),
            flicker: saturate(s.flicker) * g.turbulence,
            flicker_speed: s.flicker_speed * g.noise_speed,
            fade: saturate(fade) * g.opacity,
            density: s.density.max(0.0) * g.glow,
            core_gain: s.core_gain.max(0.0),
            halo_gain: s.halo_gain.max(0.0),
            end_taper: s.end_taper.max(0.001),
            end_tint: saturate(s.end_tint),
            // The travelling band, held down while the beams are still drawing in.
            pulse: s.pulse.max(0.0) * lerp(0.33, 1.0, saturate(locked)),
            pulse_at: walk - walk.floor(),
            pulse_width: s.pulse_width.max(0.005),
            intensity: s.intensity.max(0.0),
            color_core: s.color_core,
            color_halo: s.color_halo,
            color_end: s.color_end,
            global_glow: g.glow,
            shader_intensity: g.shader_intensity,
        };
        self.live = photon_beam_count(gx, gy, gz).min(MAX_PHOTON_BEAMS);
        let shape = fx.shapes.get_mut(self.beams);
        shape.visible = self.live > 0 && u.fade > 0.0005;
        u.set(shape);

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        // Metres a second live on the uniform, so the motes already out speed up too.
        motes.u.speed_scale = s.mote_speed * g.particle_speed;
        motes.u.opacity = g.opacity * fade;
        motes.u.glow = s.intensity * 1.1 * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;
    }

    /// Motes seeded through a ball the size of the lattice.
    fn mote_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let count = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let position = centre_point(c).with_y(s.lattice_lift);
        let radius = (s.zone_radius * s.lattice_spread).max(s.lattice_height) * s.mote_spread;
        fx.emit(
            self.motes,
            count,
            Emit { position, radius, anchor: None, direction: Some(Vec3::Y), speed: 1.0, speed_variance: 0.9, spread: 1.0, inherit: None, size: 0.1, size_variance: 0.7, life: s.mote_lifetime, life_variance: 0.5, spin: 0.0, tint: None },
        );
    }
}

impl Ability for Photonlattice {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let beams = fx.shapes.add(photon_beam_shape());
        fx.shapes.get_mut(beams).visible = false;

        // Small motes hanging in the box: not node markers.
        let motes = fx.particles.get("photonlattice.mote", ParticleOptions { capacity: 640, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.5;
        u.end_size = 0.3;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.4;

        Photonlattice { beams, motes, mote_emitter: RateEmitter::new(0.0), seed: 0.0, live: 0, light_sway: 0.0, light_sway_speed: 1.0 }
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// One slow swell.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 + self.light_sway * (c.age * self.light_sway_speed * TAU).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.mote_emitter.reset();
        self.seed = fx.rand() * 100.0;
        self.sync(s, c, fx, 1.0, 0.0, 0.0);
        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        place_light(s, c);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        // The assemble front is the cast's progress.
        let assemble = ease::out_quad(saturate(c.u));
        self.sync(s, c, fx, 1.0, assemble, 0.0);
        self.mote_fx(s, c, fx, dt, assemble * 0.5);
        place_light(s, c);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        // A thin ring on the floor and a flash; no burst shell.
        fx.decal(DecalType::Shockwave, centre_point(c), DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: s.shock_life, width: 0.04, intensity: 1.0, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });
        fx.shake(s.lock_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.lock_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let held = t <= 1.0;
        let (assemble, fade) = if held {
            (1.0, 1.0)
        } else {
            // The beams draw back into their midpoints; the brightness comes off on a cubic, so
            // the last thing left is a short bright stub at each beam's middle.
            let gone = saturate(t - 1.0);
            (lerp(1.0, 1.0 - saturate(s.retract), ease::in_out_quad(gone)), 1.0 - ease::in_cubic(gone))
        };
        self.sync(s, c, fx, fade, assemble, 1.0);
        self.mote_fx(s, c, fx, dt, fade * if held { 1.0 } else { 0.35 });
        place_light(s, c);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 0;
        fx.shapes.get_mut(self.beams).visible = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Photonlattice>("photonlattice");
}
