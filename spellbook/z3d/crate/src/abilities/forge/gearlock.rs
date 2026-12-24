//! Gearlock: a train of meshing gears rises out of the floor at the far end of the cast line,
//! spins up grinding sparks and swarf where the teeth meet, then seizes (the reference's
//! `GearlockAbility`).
//!
//! The gears are hard-surface bodies in three tooth counts, one mesh a count. The train's clock
//! is worked out in closed form from the cast's age, so the gears turn the same whatever the
//! frame rate: spinning up after they land, and ringing to a stop once they lock.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Gearlock as Settings, SpellbookSettings};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::hard_surface::{BrushMode, GearShape, GearTrain, GearTrainParams, GrindContact, GrindParams, HardAxis, HardMesh, HardMeshOptions, HardShape, HardSurfaceMaterial, HardSurfaceParams, ShapeCache, gear_pitch_fraction, gear_train_params};

const MAX_GEARS: usize = 12;
/// One mesh for each tooth count.
const SLOTS: usize = 3;

pub struct Gearlock {
    metal: HardSurfaceMaterial,
    cache: ShapeCache,
    shape: GearShape,
    pitch_fraction: [f32; SLOTS],
    slot_teeth: [i32; SLOTS],
    teeth: [f32; SLOTS],
    train: GearTrain,
    train_params: GearTrainParams,
    grind: GrindContact,
    meshes: Vec<HardMesh>,
    /// The plate the gears stand in.
    bed: GroundField,
    sparks: ParticleId,
    swarf: ParticleId,
    dust: ParticleId,
    spark_emitter: RateEmitter,
    swarf_emitter: RateEmitter,
    dust_emitter: RateEmitter,
    /// Rolled per cast.
    seed: f32,
    landed: bool,
    land_age: f32,
    locked: bool,
    lock_age: f32,
    live: usize,
    /// How much of its full rate the train turns at, 0..1.
    rate_scale: f32,
    handed: f32,
    /// Moves the train so its middle is the zone's.
    off_x: f32,
    off_z: f32,
    fade: f32,
}

impl Gearlock {
    /// The train's clock, in seconds of full-rate turning: it spins up after landing, and once
    /// locked it runs down and rings.
    fn resolve_clock(&mut self, s: &Settings, c: &CastCtx) -> f32 {
        if !self.landed {
            self.rate_scale = 0.0;
            return 0.0;
        }
        let up = s.spin_up.max(0.01);
        let t = (c.age - self.land_age).max(0.0);
        if !self.locked {
            let ramp = (-t / up).exp();
            self.rate_scale = 1.0 - ramp;
            return t - up * (1.0 - ramp);
        }
        let run_for = (self.lock_age - self.land_age).max(0.0);
        let since = (c.age - self.lock_age).max(0.0);
        let seize = s.seize_time.max(0.01);
        let rate_at_lock = 1.0 - (-run_for / up).exp();
        let decay = (-since / seize).exp();
        let ring = (-since / s.shudder_decay.max(0.01)).exp();
        let omega = TAU * s.shudder_rate.max(0.01);
        self.rate_scale = rate_at_lock * decay;
        run_for - up * (1.0 - (-run_for / up).exp()) + rate_at_lock * seize * (1.0 - decay) + s.shudder * ring * (omega * since).sin()
    }

    /// How far gear `index` has risen out of the floor, 0..1.
    fn emergence_of(&self, s: &Settings, c: &CastCtx, index: usize) -> f32 {
        if !self.landed {
            return 0.0;
        }
        let t = c.age - self.land_age - index as f32 * s.rise_stagger;
        ease::out_cubic(saturate(t / s.rise_time.max(0.01)))
    }

    /// How far the seized train has sunk back, 0..1.
    fn sink(&self, s: &Settings, c: &CastCtx) -> f32 {
        if !self.locked {
            return 0.0;
        }
        let after = c.age - self.lock_age - s.seize_time;
        let span = (s.fade_time - s.seize_time).max(0.05);
        ease::in_cubic(saturate(after / span))
    }

    fn centre_point(c: &CastCtx) -> Vec3 {
        c.point_at(1.0)
    }

    fn solve_train(&mut self, s: &Settings, c: &CastCtx) {
        self.teeth = [s.teeth_a.round().max(4.0), s.teeth_b.round().max(4.0), s.teeth_c.round().max(4.0)];
        let centre = Self::centre_point(c);
        let time = self.resolve_clock(s, c);
        let p = &mut self.train_params;
        p.origin = Some(centre);
        p.direction = Some(c.direction);
        p.side = Some(c.side);
        p.module = (s.module_frac * s.zone_radius.max(0.2)).max(1e-3);
        p.addendum = s.addendum;
        p.teeth = self.teeth.to_vec();
        p.spin = s.spin;
        p.time = time;
        p.phase = s.phase;
        p.bearing_spread = s.bearing_spread;
        p.bearing_bias = s.bearing_bias;
        p.lift = s.lift;
        p.reverse = false;

        self.train.plant(s.gear_count, self.seed as f64);
        self.train.solve(&self.train_params);

        // The train is laid out from its first gear: move it so its middle is the zone's.
        let count = self.train.count();
        let mut sum_x = 0.0;
        let mut sum_z = 0.0;
        for i in 0..count {
            let at = self.train.position_of(i, &self.train_params);
            sum_x += at.x;
            sum_z += at.z;
        }
        if count > 0 {
            self.off_x = centre.x - sum_x / count as f32;
            self.off_z = centre.z - sum_z / count as f32;
        } else {
            self.off_x = 0.0;
            self.off_z = 0.0;
        }
        let cross = c.direction.z * c.side.x - c.direction.x * c.side.z;
        self.handed = if cross > 0.0 { 1.0 } else { -1.0 };
    }

    fn hub_of(&self, index: usize) -> Vec3 {
        let mut at = self.train.position_of(index, &self.train_params);
        at.x += self.off_x;
        at.z += self.off_z;
        at
    }

    fn sync_gears(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        self.shape.pressure_angle = s.pressure_angle;
        self.shape.addendum = s.addendum;
        self.shape.dedendum = s.dedendum;
        self.shape.backlash = s.backlash;
        self.shape.root_fillet = s.root_fillet;
        self.shape.flank_steps = s.flank_steps.round();
        self.shape.tip_steps = s.tip_steps.round();
        self.shape.root_steps = s.root_steps.round();
        self.shape.thickness = s.thickness;
        self.shape.chamfer = s.chamfer;
        self.shape.bore = s.bore;
        self.shape.bore_segments = s.bore_segments.round();
        self.shape.bore_chamfer = s.bore_chamfer;
        self.shape.lighten_holes = s.lighten_holes.round();
        self.shape.lighten_radius = s.lighten_radius;
        self.shape.lighten_ring = s.lighten_ring;
        self.shape.lighten_segments = s.lighten_segments.round();
        self.shape.crease_angle = s.crease_angle;
        self.shape.axis = HardAxis::Y;

        // A slot's body is cut again only when a number it is made from changes.
        for slot in 0..SLOTS {
            self.shape.teeth = self.teeth[slot];
            let geometry = self.cache.get(slot, &HardShape::Gear(self.shape));
            if self.cache.changed || !self.meshes[slot].geometry().is_some_and(|kept| std::sync::Arc::ptr_eq(kept, &geometry)) {
                self.meshes[slot].set_geometry(&geometry);
                self.pitch_fraction[slot] = gear_pitch_fraction(&self.shape);
                self.slot_teeth[slot] = self.shape.teeth as i32;
            }
        }

        let count = self.train.count();
        let sink = self.sink(s, c);
        let since = if self.locked { c.age - self.lock_age } else { 0.0 };
        let seize_heat = if self.locked { s.seize_heat * (-since / s.seize_heat_decay.max(0.01)).exp() } else { 0.0 };

        let mut slot_count = [0usize; SLOTS];
        for i in 0..count {
            let teeth = self.train.teeth_of(i);
            let slot = (0..SLOTS).find(|&k| self.slot_teeth[k] == teeth).unwrap_or(0);
            let at = slot_count[slot];
            if at >= MAX_GEARS {
                continue;
            }

            let diameter = self.train.scale_of(i, self.pitch_fraction[slot]);
            let emerge = self.emergence_of(s, c, i);
            // Buried by its own thickness, then lifted clear; sunk again as it goes.
            let buried = diameter * s.thickness + s.rise_depth;
            let mut position = self.hub_of(i);
            position.y = s.lift + lerp(-buried, 0.0, emerge) - sink * (buried + s.lift);
            self.meshes[slot].set_matrix_at(at, Transform { translation: position, rotation: Quat::from_rotation_y(self.train.yaw_of(i)), scale: Vec3::splat(diameter) });

            // Its rim speed heats it, and the seizure flashes every gear at once.
            let rim = (self.train.rate_of(i) * self.rate_scale).abs() * diameter * 0.5;
            let heat = (s.heat_gain * saturate(rim / s.heat_speed.max(0.05)) + seize_heat) * emerge;
            self.meshes[slot].set_heat_at(at, saturate(heat));
            slot_count[slot] += 1;
        }

        self.live = 0;
        for slot in 0..SLOTS {
            let mesh = &mut self.meshes[slot];
            mesh.count = slot_count[slot];
            mesh.visible = slot_count[slot] > 0;
            mesh.update(fx, &self.metal);
            self.live += slot_count[slot];
        }
    }

    fn sync_metal(&mut self, s: &Settings, g: &SpellbookSettings) {
        self.metal.sync(&HardSurfaceParams {
            color_metal: s.color_metal,
            color_deep: s.color_deep,
            color_scale: s.color_scale,
            color_polish: s.color_polish,
            color_spec: s.color_spec,
            roughness: s.roughness,
            metalness: s.metalness,
            env_intensity: s.env_intensity,
            brush: BrushMode::from_index(s.brush.clamp(0.0, 2.0).round()),
            brush_axis_x: 0.0,
            brush_axis_y: 1.0,
            brush_axis_z: 0.0,
            anisotropy: s.anisotropy,
            specular: s.specular,
            grain: s.grain,
            grain_scale: s.grain_scale,
            grain_stretch: s.grain_stretch,
            scale: s.scale,
            scale_scale: s.scale_scale,
            scale_sharp: s.scale_sharp,
            pit: s.pit,
            pit_scale: s.pit_scale,
            wear: s.wear,
            wear_grain: s.wear_grain,
            // Each gear carries its own heat.
            heat: 0.0,
            heat_cold: s.heat_cold,
            heat_hot: s.heat_hot,
            heat_ref: s.heat_ref,
            heat_exponent: s.heat_exponent,
            heat_glow: s.heat_glow,
            heat_tint: s.heat_tint,
            heat_edge: s.heat_edge,
            glow: g.glow,
            shader_intensity: g.shader_intensity,
            noise_frequency: g.noise_frequency,
        });
    }

    fn sync_bed(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, grow: f32, fade: f32) {
        let g = fx.g;
        let params = GroundParams {
            centre: Some(Self::centre_point(c)),
            yaw: c.direction.x.atan2(c.direction.z),
            height: 0.015,
            radius: s.zone_radius.max(0.2),
            grow,
            fade,
            seed: self.seed,

            edge: s.field_edge,
            ragged: s.field_ragged,
            ragged_scale: s.field_ragged_scale,
            warp: s.field_warp,
            relief: s.field_relief,

            cell: s.field_cell,
            cell_jitter: s.field_cell_jitter,
            seam: s.field_seam,
            thickness: s.field_thickness,
            lift: s.field_lift,
            depth: s.field_depth,
            sharp: s.field_sharp,
            detail: s.field_detail,
            speed: s.field_speed,
            parallax: s.field_parallax,

            opacity: s.field_opacity,
            emissive: s.field_emissive,
            color_base: s.color_field_base,
            color_edge: s.color_field_edge,
            color_glow: s.color_field_glow,
            color_deep: s.color_field_deep,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.bed.set_visible(fx, fade > 0.001);
        self.bed.update(fx, &params);
    }

    /// Where gears `index - 1` and `index` mesh, and how fast their rims slide past each other
    /// there: the contact, the sliding velocity and its speed.
    fn contact_solve(&self, s: &Settings, c: &CastCtx, index: usize) -> (Vec3, Vec3, f32) {
        let hub_a = self.hub_of(index - 1);
        let hub_b = self.hub_of(index);
        let mut contact = self.train.contact_of(index, &self.train_params);
        contact.x += self.off_x;
        contact.z += self.off_z;

        let mut along = (hub_b - hub_a).with_y(0.0);
        if along.length_squared() < 1e-10 {
            along = c.direction;
        }
        let along = along.normalize();
        let tangent = Vec3::new(along.z, 0.0, -along.x);
        // The teeth meet a little off the line of centres.
        contact += tangent * s.slide_offset;

        let rate_a = self.handed * self.train.rate_of(index - 1) * self.rate_scale;
        let rate_b = self.handed * self.train.rate_of(index) * self.rate_scale;
        let vel_a = GrindContact::rim_velocity(Vec3::Y, rate_a, contact, hub_a);
        let vel_b = GrindContact::rim_velocity(Vec3::Y, rate_b, contact, hub_b);
        let slide = vel_a - vel_b;
        (contact, slide, slide.length())
    }

    fn grind_params(s: &Settings, jets: f32) -> GrindParams {
        GrindParams {
            lift: s.grind_lift,
            bounce: s.grind_bounce,
            rise: s.grind_rise,
            speed_gain: s.grind_speed_gain,
            speed_floor: s.grind_speed_floor,
            speed_ceiling: s.grind_speed_ceiling,
            fan: s.grind_fan,
            swing: s.grind_swing,
            graze: s.grind_graze,
            jets,
            spread: s.grind_spread,
            speed_variance: s.grind_variance,
            drift: s.grind_drift,
        }
    }

    /// Sparks and swarf off every meshing pair, by how fast it slides.
    fn grind_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let count = self.train.count();
        if count < 2 {
            return;
        }
        let reference = s.slide_ref.max(0.05);
        let mut slide_speed = [0.0f32; MAX_GEARS];
        let mut duty = 0.0;
        for i in 1..count {
            slide_speed[i] = self.contact_solve(s, c, i).2 * self.emergence_of(s, c, i - 1).min(self.emergence_of(s, c, i));
            duty += saturate(slide_speed[i] / reference);
        }
        let contacts = (count - 1) as f32;
        duty /= contacts;
        if duty <= 1e-4 {
            return;
        }

        let jets = s.grind_jets.round().max(1.0);
        let spark_total = (self.spark_emitter.tick(dt, s.spark_rate * duty * scale, g) as f32 * g.particle_count).round();
        let swarf_total = (self.swarf_emitter.tick(dt, s.swarf_rate * duty * scale, g) as f32 * g.particle_count).round();
        let gp = Self::grind_params(s, jets);

        for i in 1..count {
            let share = saturate(slide_speed[i] / reference);
            if share <= 1e-4 {
                continue;
            }
            let per_contact = ((spark_total * share) / (duty * contacts).max(1e-4)).round();
            if per_contact <= 0.0 && swarf_total <= 0.0 {
                continue;
            }

            let (contact, slide, _) = self.contact_solve(s, c, i);
            self.grind.solve(contact, Vec3::Y, slide, &gp);

            if per_contact > 0.0 {
                let per_jet = (per_contact / jets).round().max(1.0) as usize;
                for j in 0..jets as usize {
                    let mut emit = Emit { radius: 0.05, size: 0.16, size_variance: 0.7, life: s.spark_lifetime, life_variance: 0.5, spin: 0.0, ..default() };
                    self.grind.jet(j, &mut emit);
                    fx.emit(self.sparks, per_jet, emit);
                }
            }

            let swarf_here = ((swarf_total * share) / (duty * contacts).max(1e-4)).round();
            if swarf_here > 0.0 {
                let direction = (slide.normalize_or_zero() * 0.6).with_y(0.5).normalize();
                fx.emit(
                    self.swarf,
                    swarf_here as usize,
                    Emit { position: contact, radius: 0.09, direction: Some(direction), speed: s.swarf_speed, speed_variance: 0.7, spread: 0.7, size: 0.1, size_variance: 0.7, life: s.swarf_lifetime, life_variance: 0.5, spin: 9.0, ..default() },
                );
            }
        }
    }

    /// Dust where a gear is breaking through the floor.
    fn dust_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let count = self.train.count();
        let breaking_through = |e: f32| e > 0.001 && e < 0.999;
        let breaking = (0..count).filter(|&i| breaking_through(self.emergence_of(s, c, i))).count();
        if breaking == 0 {
            return;
        }
        let total = (self.dust_emitter.tick(dt, s.dust_rate * breaking as f32, g) as f32 * g.particle_count).round();
        if total <= 0.0 {
            return;
        }
        let per = (total / breaking as f32).round().max(1.0) as usize;
        for i in 0..count {
            if !breaking_through(self.emergence_of(s, c, i)) {
                continue;
            }
            fx.emit(
                self.dust,
                per,
                Emit { position: self.hub_of(i).with_y(0.08), radius: self.train.tip_radius_of(i) * 1.1, direction: Some(Vec3::Y), speed: s.dust_speed, speed_variance: 0.7, spread: 1.0, size: 0.9, size_variance: 0.5, life: s.dust_lifetime, life_variance: 0.4, spin: 0.4, ..default() },
            );
        }
    }

    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = s.heat_glow * 0.5 * g.glow;
        sparks.u.stretch = s.spark_stretch;
        sparks.u.turbulence = 0.2 * g.turbulence;

        let swarf = fx.particles.sys(self.swarf);
        swarf.set_gradient(s.color_swarf_a, s.color_swarf_b, s.color_swarf_c, Some(s.color_swarf_d));
        swarf.u.gravity = Vec3::new(0.0, s.swarf_gravity, 0.0);
        swarf.u.size_scale = s.swarf_size * g.particle_size * 7.0;
        swarf.u.life_scale = s.swarf_lifetime * 0.5 * g.particle_lifetime;
        swarf.u.speed_scale = g.particle_speed;
        swarf.u.opacity = g.opacity;

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = s.dust_speed * g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = s.dust_turbulence * g.turbulence;
    }

    /// The train seizes: every meshing pair throws its sparks at once.
    fn lock_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let count = self.train.count();
        let jets = s.grind_jets.round().max(1.0);
        let per = ((s.lock_sparks * g.particle_count) / (count.saturating_sub(1) as f32 * jets).max(1.0)).round().max(1.0) as usize;

        let mut gp = Self::grind_params(s, jets);
        gp.speed_gain = s.grind_speed_gain * 1.8;
        gp.fan = s.grind_fan * 1.4;
        gp.swing = s.grind_swing * 1.6;
        gp.spread = s.grind_spread * 1.5;

        for i in 1..count {
            let (contact, slide, _) = self.contact_solve(s, c, i);
            self.grind.solve(contact, Vec3::Y, slide, &gp);
            for j in 0..jets as usize {
                let mut emit = Emit { radius: 0.1, size: 0.2, size_variance: 0.8, life: s.spark_lifetime * 1.6, life_variance: 0.6, spin: 0.0, ..default() };
                self.grind.jet(j, &mut emit);
                fx.emit(self.sparks, per, emit);
            }
        }

        fx.burst(
            BurstMode::Air,
            Self::centre_point(c),
            BurstOptions { radius: s.burst_size * 0.3, end_radius: s.burst_size * 1.6 * g.explosion_intensity, life: 0.5, intensity: s.burst_intensity, opacity: 0.7, fresnel: 1.7, displace: 0.35, squash: 0.45, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );
        fx.shake(s.lock_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.lock_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.4 * g.explosion_intensity;
    }

    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, grow: f32, fade: f32) {
        let g = fx.g;
        self.solve_train(s, c);
        self.sync_metal(s, g);
        self.sync_particles(s, fx);
        self.sync_gears(s, c, fx);
        self.sync_bed(s, c, fx, grow, fade);
    }
}

impl Ability for Gearlock {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let mut cache = ShapeCache::new(SLOTS);
        let mut shape = GearShape::default();
        let mut pitch_fraction = [0.0; SLOTS];
        let mut slot_teeth = [0; SLOTS];
        let mut meshes = Vec::with_capacity(SLOTS);
        for slot in 0..SLOTS {
            shape.teeth = 10.0 + slot as f32 * 6.0;
            let mut mesh = HardMesh::new(fx, HardMeshOptions { name: format!("Gearlock:gears{slot}"), capacity: MAX_GEARS, cast_shadow: true });
            mesh.set_geometry(&cache.get(slot, &HardShape::Gear(shape)));
            mesh.count = 0;
            mesh.visible = false;
            meshes.push(mesh);
            pitch_fraction[slot] = gear_pitch_fraction(&shape);
            slot_teeth[slot] = shape.teeth as i32;
        }

        let mut bed = GroundField::new(fx, GroundOptions { mode: GroundMode::Lattice, name: Some("Gearlock:bed".into()), ..default() });
        bed.set_visible(fx, false);

        let sparks = fx.particles.get("gearlock.sparks", ParticleOptions { capacity: 2600, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.3;
        u.end_size = 0.22;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.5;

        let swarf = fx.particles.get("gearlock.swarf", ParticleOptions { capacity: 900, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(swarf).u;
        u.drag = 0.3;
        u.end_size = 0.75;
        u.fade_out = 0.7;

        let dust = fx.particles.get("gearlock.dust", ParticleOptions { capacity: 1100, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 1.9;
        u.end_size = 2.6;
        u.size_in = 0.12;
        u.fade_in = 0.18;
        u.fade_out = 0.32;

        Gearlock {
            metal: HardSurfaceMaterial::new(false),
            cache,
            shape,
            pitch_fraction,
            slot_teeth,
            teeth: [11.0, 17.0, 26.0],
            train: GearTrain::new(MAX_GEARS),
            train_params: gear_train_params(),
            grind: GrindContact::new(),
            meshes,
            bed,
            sparks,
            swarf,
            dust,
            spark_emitter: RateEmitter::default(),
            swarf_emitter: RateEmitter::default(),
            dust_emitter: RateEmitter::default(),
            seed: 0.0,
            landed: false,
            land_age: 0.0,
            locked: false,
            lock_age: 0.0,
            live: 0,
            rate_scale: 0.0,
            handed: -1.0,
            off_x: 0.0,
            off_z: 0.0,
            fade: 1.0,
        }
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

    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.92 + 0.08 * (c.age * 5.1).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.spark_emitter.reset();
        self.swarf_emitter.reset();
        self.dust_emitter.reset();
        self.seed = fx.rand() * 100.0;
        self.landed = false;
        self.land_age = 0.0;
        self.locked = false;
        self.lock_age = 0.0;
        self.fade = 1.0;
        self.live = 0;
        self.sync(s, c, fx, 0.0, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, _dt: f32) {
        self.fade = 1.0;
        // The bed spreads as the cast lands.
        self.sync(s, c, fx, c.u, 1.0);
        c.position = Self::centre_point(c).with_y(s.lift + 0.4);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.landed = true;
        self.land_age = c.age;

        fx.burst(
            BurstMode::Earth,
            Self::centre_point(c),
            BurstOptions { radius: s.burst_size * 0.25, end_radius: s.burst_size * g.explosion_intensity, life: 0.55, intensity: s.burst_intensity * 0.7, opacity: 0.8, fresnel: 1.2, displace: 0.5, squash: 0.5, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );
        fx.shake(s.lock_shake * 0.4 * g.explosion_intensity * g.camera_shake);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // `t` runs 0 to 1 while the train turns, then 1 to 2 once it has seized.
        if t >= 1.0 && !self.locked {
            self.locked = true;
            self.lock_age = c.age;
            self.lock_fx(s, c, fx);
        }
        self.fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_quad(saturate(t - 1.0)) };

        self.sync(s, c, fx, 1.0, self.fade);
        self.grind_fx(s, c, fx, dt, if t <= 1.0 { 1.0 } else { self.fade });
        self.dust_fx(s, c, fx, dt);

        c.position = Self::centre_point(c).with_y(s.lift + 0.4);
        if t <= 1.0 {
            fx.rumble(s.rumble * fx.g.camera_shake, dt);
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.train.clear();
        self.live = 0;
        self.landed = false;
        self.locked = false;
        for mesh in &mut self.meshes {
            mesh.count = 0;
            mesh.visible = false;
            mesh.update(fx, &self.metal);
        }
        self.bed.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Gearlock>("gearlock");
}
