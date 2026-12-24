//! Firewalk: a trail of burning footprints (the reference's `FirewalkAbility`). Something unseen
//! walks the aimed line and each footfall ignites heel to toe, throwing a short pillar of flame; a
//! raymarched flame column stands on the newest print, and a scorched lane follows the walk.

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::hull_block;
use crate::materials::firewalk::{Placement, pillar_shape, pillar_uniforms, print_mesh, sole_shape, sole_uniforms};
use crate::math::ease;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Firewalk as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::volume_hull::{HullShape, Medium, VolumeHull, VolumeHullOptions};

/// The most footfalls one cast has.
const MAX_PRINTS: usize = 26;

pub struct Firewalk {
    soles: ShapeId,
    pillars: ShapeId,
    pyre: VolumeHull,
    lane: GroundField,
    motes: ParticleId,
    smoke: ParticleId,
    sparks: ParticleId,
    mote_emitter: RateEmitter,
    smoke_emitter: RateEmitter,
    /// Each print's dice roll, wander roll (-1..1) and birth time (negative: not stepped on).
    seeds: [f32; MAX_PRINTS],
    wanders: [f32; MAX_PRINTS],
    births: [f32; MAX_PRINTS],
    /// Prints on the line now; the newest lit (-1: none); the meshes' print count and whether
    /// their numbers changed.
    live: usize,
    newest: i32,
    built: usize,
    dirty: bool,
    seed: f32,
    /// The light's stutter (the reference reads it from the settings in `lightShimmer`).
    flicker: f32,
    flicker_speed: f32,
}

impl Firewalk {
    /// Metres between footfalls.
    fn step_length(s: &Settings) -> f32 {
        s.step_length.max(0.05)
    }

    /// How many prints fit on this cast now.
    fn print_count(s: &Settings, c: &CastCtx) -> usize {
        let reach = c.length - s.start_offset;
        if reach < 0.0 {
            return 0;
        }
        ((reach / Self::step_length(s)).floor() as usize + 1).min(MAX_PRINTS)
    }

    /// Metres down the line print `index` lands at.
    fn print_distance(s: &Settings, index: usize) -> f32 {
        s.start_offset + index as f32 * Self::step_length(s)
    }

    /// Where print `index` is, as the shaders place it.
    fn print_point(&self, s: &Settings, c: &CastCtx, index: usize) -> Vec3 {
        let side = if index % 2 == 0 { -1.0 } else { 1.0 };
        let wander = self.wanders.get(index).copied().unwrap_or(0.0);
        (c.origin + c.direction * Self::print_distance(s, index) + c.side * (side * s.stride + wander * s.wander)).with_y(s.print_lift)
    }

    fn yaw(c: &CastCtx) -> f32 {
        c.direction.x.atan2(c.direction.z)
    }

    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        self.live = Self::print_count(s, c);
        self.flicker = s.light_flicker;
        self.flicker_speed = s.light_flicker_speed;

        // The prints' numbers live on the meshes: rebuilt when a print lights or the count moves.
        if self.dirty || self.built != self.live {
            let prints: Vec<[f32; 4]> = (0..self.live).map(|i| [i as f32, self.seeds[i], self.wanders[i], self.births[i]]).collect();
            fx.shapes.get_mut(self.soles).set_mesh(print_mesh(true, &prints));
            fx.shapes.get_mut(self.pillars).set_mesh(print_mesh(false, &prints));
            self.built = self.live;
            self.dirty = false;
        }

        let placement = Placement {
            origin: c.origin,
            forward: c.direction,
            side: c.side,
            start: s.start_offset,
            step: Self::step_length(s),
            stride: s.stride,
            wander: s.wander,
            lift: s.print_lift,
            now: c.age,
        };
        // Both shaders ignore the mesh's transform: it's only where the renderer sorts them from,
        // put where the lane sorts from (the middle of the line), so the reference's render
        // order (lane 6, soles 7, pillars 12, pyre 13) holds rather than the caster's distance.
        let anchor = c.origin + c.direction * (c.length * 0.5);
        let soles = fx.shapes.get_mut(self.soles);
        soles.transform.translation = anchor;
        soles.visible = self.live > 0;
        sole_uniforms(&placement, s, &g, fade).set(soles);
        let pillars = fx.shapes.get_mut(self.pillars);
        pillars.transform.translation = anchor;
        pillars.visible = self.live > 0;
        pillar_uniforms(&placement, s, &g, fade).set(pillars);

        self.sync_pyre(s, c, fx, fade);
        self.sync_lane(s, c, fx, fade);
        self.sync_particles(s, fx);
    }

    /// The volume, standing on whichever print lit most recently.
    fn sync_pyre(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        if self.newest < 0 {
            self.pyre.set_fade(fx, 0.0).sync(fx, &hull_block!(s, pyre));
            return;
        }
        let newest = self.newest as usize;
        let print = self.print_point(s, c, newest);
        let since = c.age - self.births[newest];
        // It burns down on its print and jumps to the next when that one lights.
        let heat = (-since.max(0.0) / s.pyre_linger.max(0.05)).exp();

        // Sized out by its margin, so the flame (not the hull) is the size asked for.
        let k = s.pyre_slack.max(1.0) / (1.0 - s.pyre_margin).max(0.2);
        self.pyre.place(print, None).set_size(s.pyre_width * k, s.pyre_height * k, s.pyre_width * k).set_fade(fx, heat * fade).sync(fx, &hull_block!(s, pyre));
    }

    /// The scorched lane, drawn by the walk's own progress down the line.
    fn sync_lane(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        self.lane.update(
            fx,
            &GroundParams {
                centre: Some(c.origin),
                yaw: Self::yaw(c),
                height: s.lane_height,
                radius: s.lane_reach,
                length: c.length,
                // The rut draws everything behind its progress: the walker while it travels.
                grow: 1.0,
                recede: 0.0,
                progress: if c.phase == CastPhase::Travel { saturate(c.u) } else { 1.0 },
                fade,
                seed: self.seed,
                edge: s.lane_edge,
                ragged: s.lane_ragged,
                ragged_scale: s.lane_ragged_scale,
                warp: s.lane_warp,
                relief: s.lane_relief,
                normal_step: s.lane_normal_step,
                ambient: s.lane_ambient,
                wrap: s.lane_wrap,
                specular: s.lane_specular,
                gloss: s.lane_gloss,
                parallax: s.lane_parallax,
                cell: s.lane_cell,
                seam: s.lane_seam,
                thickness: s.lane_thickness,
                width: s.lane_width,
                depth: s.lane_depth,
                lift: s.lane_lift,
                sharp: s.lane_sharp,
                detail: s.lane_detail,
                swirl: s.lane_swirl,
                mark_life: s.lane_mark_life,
                mark_radius: s.lane_mark_radius,
                additive: false,
                emissive: s.lane_emissive,
                opacity: s.lane_opacity,
                depth_fade: s.lane_depth_fade,
                color_base: s.color_lane_base,
                color_edge: s.color_lane_edge,
                color_glow: s.color_lane_glow,
                color_deep: s.color_lane_deep,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: g.opacity,
                ..default()
            },
        );
        self.lane.set_visible(fx, fade > 0.004);
    }

    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = s.mote_glow * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let smoke = fx.particles.sys(self.smoke);
        smoke.set_gradient(s.color_smoke_a, s.color_smoke_b, s.color_smoke_c, Some(s.color_smoke_d));
        smoke.u.gravity = Vec3::new(0.0, s.smoke_rise, 0.0);
        smoke.u.size_scale = s.smoke_size * g.particle_size;
        smoke.u.life_scale = s.smoke_lifetime * 0.5 * g.particle_lifetime;
        smoke.u.speed_scale = s.smoke_speed * g.particle_speed;
        smoke.u.opacity = s.smoke_opacity * g.opacity;
        smoke.u.turbulence = 0.3 * g.turbulence;

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = s.sole_glow * 0.5 * g.glow;
        sparks.u.stretch = s.spark_stretch;
    }

    /// Lights every print the walker has passed (only while it travels).
    fn ignite_reached(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let count = Self::print_count(s, c);
        for i in 0..count {
            if self.births[i] >= 0.0 {
                continue;
            }
            if Self::print_distance(s, i) > c.front {
                break;
            }
            self.births[i] = c.age;
            self.dirty = true;
            self.newest = i as i32;
            self.footfall(s, c, fx, i);
        }
    }

    /// One footfall: a contact sample on the lane, sparks kicked forward, a kick and a punch of light.
    fn footfall(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, index: usize) {
        let g = fx.g;
        let print = self.print_point(s, c, index);

        let across = (if index % 2 == 0 { -1.0 } else { 1.0 }) * s.stride / s.lane_reach.max(0.05);
        self.lane.mark(across.clamp(-1.0, 1.0), saturate(Self::print_distance(s, index) / c.length), fx.time, 1.0);

        let sparks = (s.spark_stamp * g.particle_count).round() as usize;
        if sparks > 0 {
            fx.emit(
                self.sparks,
                sparks,
                Emit {
                    position: print.with_y(s.print_lift + 0.02),
                    radius: s.foot_width * 0.5,
                    direction: Some((c.direction * 0.55).with_y(0.8).normalize()),
                    speed: s.spark_speed,
                    speed_variance: 0.85,
                    spread: 0.95,
                    size: 0.12,
                    size_variance: 0.7,
                    life: s.spark_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }

        fx.shake(s.stamp_shake * g.explosion_intensity * g.camera_shake);
        c.light_boost = s.light_intensity * 0.35 * g.explosion_intensity;
    }

    /// The flare as the first step is taken.
    fn cast_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = self.print_point(s, c, 0);
        fx.burst(
            BurstMode::Fire,
            position,
            BurstOptions {
                radius: s.foot_length * 0.4,
                end_radius: s.foot_length * 2.2 * g.explosion_intensity,
                life: 0.45,
                intensity: 1.4,
                opacity: 0.7,
                fresnel: 1.5,
                displace: 0.6,
                squash: 0.55,
                color_a: Some(s.color_pillar_c),
                color_b: Some(s.color_pillar_b),
                color_c: Some(s.color_flash),
                ..default()
            },
        );
        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    /// Embers off the lit prints (weighted to the newest) and haze off the lane.
    fn trail_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let lit = self.newest + 1;
        if lit <= 0 {
            return;
        }
        let lit = lit as usize;

        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            let roll = fx.rand() * fx.rand();
            let pick = (lit - 1).min(((1.0 - roll) * lit as f32).floor() as usize);
            let position = self.print_point(s, c, pick);
            fx.emit(
                self.motes,
                mote_count,
                Emit {
                    position,
                    radius: s.foot_length * 0.45,
                    direction: Some(Vec3::Y),
                    speed: s.mote_speed,
                    speed_variance: 0.8,
                    spread: 0.85,
                    size: 0.07,
                    size_variance: 0.7,
                    life: s.mote_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }

        let smoke_count = (self.smoke_emitter.tick(dt, s.smoke_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if smoke_count > 0 {
            let pick = (lit - 1).min((fx.rand() * lit as f32).floor() as usize);
            let position = self.print_point(s, c, pick).with_y(0.12);
            fx.emit(
                self.smoke,
                smoke_count,
                Emit {
                    position,
                    radius: s.lane_width * 1.4,
                    direction: Some(Vec3::Y),
                    speed: s.smoke_speed,
                    speed_variance: 0.7,
                    spread: 0.9,
                    size: 0.7,
                    size_variance: 0.5,
                    life: s.smoke_lifetime,
                    life_variance: 0.4,
                    spin: 0.35,
                    ..default()
                },
            );
        }
    }

    /// The light on the newest print.
    fn place_light(&self, s: &Settings, c: &mut CastCtx) {
        if self.newest < 0 {
            c.position = c.origin.with_y(s.light_height);
            return;
        }
        c.position = self.print_point(s, c, self.newest as usize).with_y(s.print_lift + s.light_height);
    }
}

impl Ability for Firewalk {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let soles = fx.shapes.add(sole_shape());
        let pillars = fx.shapes.add(pillar_shape());
        fx.shapes.get_mut(soles).visible = false;
        fx.shapes.get_mut(pillars).visible = false;

        // The volume rides the print that just lit.
        let pyre = VolumeHull::new(fx, VolumeHullOptions { hull: HullShape::Cylinder, medium: Medium::Flame, max_steps: 40, render_order: 13.0, ..default() });
        let lane = GroundField::new(fx, GroundOptions { mode: GroundMode::Rut, marks: MAX_PRINTS, additive: false, name: Some("firewalk.lane".into()), ..default() });

        // Embers lifting off a burning print.
        let motes = fx.particles.get("firewalk.motes", ParticleOptions { capacity: 2200, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.35, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.3;
        u.end_size = 0.18;
        u.size_in = 0.05;
        u.fade_in = 0.07;
        u.fade_out = 0.4;

        // Haze off the lane.
        let smoke = fx.particles.get("firewalk.smoke", ParticleOptions { capacity: 1600, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 1.8;
        u.end_size = 3.0;
        u.size_in = 0.12;
        u.fade_in = 0.18;
        u.fade_out = 0.32;

        // Sparks kicked out by each footfall.
        let sparks = fx.particles.get("firewalk.sparks", ParticleOptions { capacity: 2000, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.5;
        u.end_size = 0.25;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.45;

        Firewalk {
            soles,
            pillars,
            pyre,
            lane,
            motes,
            smoke,
            sparks,
            mote_emitter: RateEmitter::default(),
            smoke_emitter: RateEmitter::default(),
            seeds: [0.0; MAX_PRINTS],
            wanders: [0.0; MAX_PRINTS],
            births: [-1.0; MAX_PRINTS],
            live: 0,
            newest: -1,
            built: usize::MAX,
            dirty: true,
            seed: 0.0,
            flicker: 0.0,
            flicker_speed: 1.0,
        }
    }

    /// Two meshes over the same prints.
    fn instance_count(&self) -> usize {
        self.live * 2
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// Fire gutters: a hard, quantised stutter.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        let step = (c.age * self.flicker_speed.max(1.0)).floor();
        let noise = ((step * 91.7).sin() * 43758.5453).abs() % 1.0;
        1.0 - saturate(self.flicker) * noise
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.smoke_emitter.reset();
        self.lane.clear_marks();

        self.newest = -1;
        self.seed = fx.rand() * 100.0;

        for i in 0..MAX_PRINTS {
            self.seeds[i] = fx.rand() * 100.0;
            self.wanders[i] = fx.rand() * 2.0 - 1.0;
            self.births[i] = -1.0;
        }
        self.dirty = true;

        self.sync(s, c, fx, 1.0);
        self.cast_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.ignite_reached(s, c, fx);
        self.sync(s, c, fx, 1.0);
        self.place_light(s, c);
        self.trail_fx(s, c, fx, dt, 1.0);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    /// The walk reaches the end: anything the front skipped past lights now.
    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let count = Self::print_count(s, c);
        for i in 0..count {
            if self.births[i] >= 0.0 {
                continue;
            }
            self.births[i] = c.age;
            self.dirty = true;
            self.newest = i as i32;
            self.footfall(s, c, fx, i);
        }
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // Cubic on the way out: the prints hang on as scars, then let go.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade);
        self.place_light(s, c);
        self.trail_fx(s, c, fx, dt, fade * if t <= 1.0 { 0.7 } else { 0.3 });
        fx.rumble(s.rumble * 0.4 * fade * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.newest = -1;
        self.live = 0;
        fx.shapes.get_mut(self.soles).visible = false;
        fx.shapes.get_mut(self.pillars).visible = false;
        self.pyre.set_fade(fx, 0.0);
        self.lane.set_visible(fx, false);
        self.lane.clear_marks();
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Firewalk>("firewalk");
}
