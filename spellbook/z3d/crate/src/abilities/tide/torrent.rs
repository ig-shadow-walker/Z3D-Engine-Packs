//! Torrent: a cutting jet walks down the line, and the sheet it throws fans out along the surface
//! it hits (the reference's `TorrentAbility`).
//!
//! The spray knows which way the surface faces. Reflect the jet about the surface normal,
//! `r = d - 2(d·n)n`: the in-plane part of `r` is the axis the sheet runs down, and the reversed
//! normal part is all that can lift a crown. The flux spreads round the azimuth by the Poisson
//! kernel (`materials/deflection_sheet.wesl`); the droplets are drawn from the same density by
//! its exact inverse CDF (the wrapped Cauchy), so the sheet, the crown and the spray agree.
//!
//! The contact point walks down the line, so the incidence goes from steep to grazing and the
//! fan narrows and lies down over one cast.
//!
//! Drawn: a STRAIGHT tube for the column (3 draws), one grid for the sheet, a GroundField WET for
//! the soak. A cast keeps a seed and its timestamps; the whole surface frame is rebuilt from the
//! settings every frame.

use std::f32::consts::{PI, TAU};

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::materials::deflection_sheet::{SheetState, deflection_sheet_shape, deflection_sheet_uniforms};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Torrent as Settings};
use crate::tube_block;
use crate::uniforms::Uniforms;
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::tube::{Tube, TubeOptions, TubePath, TubeState};

/// The sheet's grid: rings out from the contact point, and bearings round it (the outline is a
/// function of the bearing, and 72 is where its polygon stops showing on a wide fan).
const SHEET_RINGS: usize = 22;
const SHEET_BEARINGS: usize = 72;

/// How many bearings one frame's spray is split between, so the rim sheds along its whole edge.
const SPRAY_BATCHES: usize = 5;

/// The deflection frame of one frame.
#[derive(Clone, Copy)]
struct Frame {
    mouth: Vec3,
    contact: Vec3,
    normal: Vec3,
    axis: Vec3,
    binormal: Vec3,
    /// The in-plane momentum fraction, 0..0.985.
    k: f32,
    /// The reversed normal momentum, 0..1.
    crown: f32,
}

impl Default for Frame {
    fn default() -> Self {
        Frame { mouth: Vec3::ZERO, contact: Vec3::ZERO, normal: Vec3::Y, axis: Vec3::Z, binormal: Vec3::X, k: 0.0, crown: 0.0 }
    }
}

pub struct Torrent {
    jet: Tube,
    sheet: ShapeId,
    wet: GroundField,
    spray: ParticleId,
    drops: ParticleId,
    mist: ParticleId,
    spray_emitter: RateEmitter,
    drop_emitter: RateEmitter,
    mist_emitter: RateEmitter,
    /// Rolled for each cast.
    seed: f32,
    /// Metres of contact-point travel already paid out in foam marks.
    mark_distance: f32,
    /// Seconds since the jet first touched down.
    contact_age: f32,
    f: Frame,
    /// The column's throb rate, for the light's hum.
    jet_throb_speed: f32,
}

impl Torrent {
    /// Where the jet leaves the caster.
    fn mouth_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
    }

    /// Where the column is landing now, on the floor.
    fn contact_point(s: &Settings, c: &CastCtx) -> Vec3 {
        let at = if c.phase == CastPhase::Travel { c.u.max(0.04) } else { 1.0 };
        c.point_at(at).with_y(s.surface_height)
    }

    /// The impact surface's normal: tilted off vertical by `surface_tilt` in the bearing
    /// `surface_roll`, in the cast's own flat frame.
    fn surface_normal(s: &Settings, c: &CastCtx) -> Vec3 {
        let lean = s.surface_tilt.sin();
        (Vec3::Y * s.surface_tilt.cos() + c.direction * (lean * s.surface_roll.cos()) + c.side * (lean * s.surface_roll.sin())).normalize()
    }

    /// The deflection frame: the reflection `r = d - 2(d·n)n`, its in-plane part (the fan's
    /// heading) and its normal part (the crown). Straight down the normal there is no heading:
    /// the cast's own is used, and k is 0 there anyway.
    fn frame(s: &Settings, c: &CastCtx) -> Frame {
        let mouth = Self::mouth_point(s, c);
        let contact = Self::contact_point(s, c);
        let normal = Self::surface_normal(s, c);

        let mut jet = contact - mouth;
        if jet.length_squared() < 1e-8 {
            jet = c.direction;
        }
        let jet = jet.normalize();

        let along = jet.dot(normal);
        let reflect = jet - normal * (2.0 * along);

        let mut axis = reflect - normal * reflect.dot(normal);
        let in_plane = axis.length();
        if in_plane < 1e-4 {
            axis = c.direction - normal * c.direction.dot(normal);
            if axis.length_squared() < 1e-8 {
                axis = c.side;
            }
        }
        let axis = axis.normalize();
        let binormal = normal.cross(axis).normalize();

        Frame { mouth, contact, normal, axis, binormal, k: (in_plane * saturate(s.fan_concentration)).clamp(0.0, 0.985), crown: along.abs() }
    }

    /// A bearing drawn from the fan, radians from the axis: the wrapped Cauchy's inverse CDF.
    fn fan_bearing(&self, u: f32) -> f32 {
        let k = self.f.k;
        if k < 1e-4 {
            return (u - 0.5) * TAU;
        }
        2.0 * (((1.0 - k) / (1.0 + k)) * (PI * (u - 0.5)).tan()).atan()
    }

    /// The fan's mean reach, metres.
    fn fan_reach(s: &Settings) -> f32 {
        s.fan_reach.max(0.05)
    }

    /// Reach along one bearing, metres: the shader's expression.
    fn reach_at(&self, s: &Settings, phi: f32) -> f32 {
        let k = self.f.k;
        let q = (1.0 - k * k) / (1.0 + k * k - 2.0 * k * phi.cos()).max(1e-4);
        Self::fan_reach(s) * q.max(1e-4).powf(s.fan_power)
    }

    /// A droplet's launch direction: in the surface plane at `phi`, plus the share of the
    /// reversed normal momentum `spray_lift` lets it keep.
    fn fan_direction(&self, s: &Settings, phi: f32) -> Vec3 {
        let f = &self.f;
        (f.axis * phi.cos() + f.binormal * phi.sin() + f.normal * (f.crown * saturate(s.spray_lift))).normalize()
    }

    /// Feeds the frame and the settings to the column, the sheet, the soak and the particles.
    /// `fade`: 0..1 alpha; `width_fade`: 0..1 the column's collapse to a thread.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, width_fade: f32) {
        let g = fx.g;
        self.f = Self::frame(s, c);
        let f = self.f;
        self.jet_throb_speed = s.jet_throb_speed;

        // The column exists whole from the first frame: what travels is where it lands.
        let state = TubeState {
            origin: Some(f.mouth),
            target: Some(f.contact),
            side: Some(c.side),
            progress: 1.0,
            fade,
            width_fade,
            seed: self.seed,
            time: c.age,
            ..default()
        };
        self.jet.sync(fx, &tube_block!(s, jet), &state);

        let sheet = SheetState {
            contact: f.contact,
            normal: f.normal,
            axis: f.axis,
            binormal: f.binormal,
            k: f.k,
            crown: f.crown,
            open: saturate(self.contact_age / s.open_time.max(0.01)) * width_fade,
            age: c.age,
            seed: self.seed,
            fade,
        };
        let shape = fx.shapes.get_mut(self.sheet);
        deflection_sheet_uniforms(s, g, &sheet).set(shape);
        shape.transform.translation = f.contact;
        shape.visible = self.jet.visible();

        // The soak: a disc centred downstream along the fan's axis, where the water went.
        let reach = Self::fan_reach(s);
        let centre = (f.contact + f.axis * (reach * s.wet_bias)).with_y(0.0);
        let recede = if c.phase == CastPhase::Fade { saturate(c.fade_time / s.fade_time.max(0.05)) * saturate(s.wet_dry) } else { 0.0 };
        let ground = GroundParams {
            centre: Some(centre),
            yaw: f.axis.x.atan2(f.axis.z),
            height: s.wet_height,
            radius: (reach * s.wet_radius).max(0.05),
            grow: saturate(self.contact_age / s.wet_grow.max(0.02)),
            recede,
            fade,
            seed: self.seed,
            edge: s.wet_edge,
            ragged: s.wet_ragged,
            ragged_scale: s.wet_ragged_scale * g.noise_frequency,
            warp: s.wet_warp * g.noise_strength,
            relief: s.wet_relief,
            normal_step: s.wet_normal_step,
            ambient: s.wet_ambient,
            wrap: s.wet_wrap,
            specular: s.wet_specular,
            gloss: s.wet_gloss,
            cell: s.wet_cell * g.noise_frequency,
            depth: s.wet_depth,
            lift: s.wet_lift,
            detail: s.wet_detail,
            flow: s.wet_flow,
            speed: s.wet_speed * g.noise_speed,
            wind_angle: 0.0,
            emissive: s.wet_emissive,
            opacity: s.wet_opacity,
            opacity_scale: g.opacity,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            color_base: s.color_wet_base,
            color_edge: s.color_wet_edge,
            color_glow: s.color_wet_glow,
            color_deep: s.color_wet_deep,
            ..default()
        };
        self.wet.update(fx, &ground);

        let spray = fx.particles.sys(self.spray);
        spray.set_gradient(s.color_spray_a, s.color_spray_b, s.color_spray_c, Some(s.color_spray_d));
        spray.u.gravity = Vec3::new(0.0, s.spray_gravity, 0.0);
        spray.u.size_scale = s.spray_size * g.particle_size * 7.0;
        spray.u.life_scale = s.spray_lifetime * 0.5 * g.particle_lifetime;
        spray.u.speed_scale = g.particle_speed;
        spray.u.opacity = g.opacity;
        spray.u.stretch = s.spray_stretch;
        spray.u.turbulence = 0.2 * g.turbulence;

        let drops = fx.particles.sys(self.drops);
        drops.set_gradient(s.color_drop_a, s.color_drop_b, s.color_drop_c, Some(s.color_drop_d));
        drops.u.gravity = Vec3::new(0.0, s.drop_gravity, 0.0);
        drops.u.size_scale = s.drop_size * g.particle_size * 7.0;
        drops.u.life_scale = s.drop_lifetime * 0.5 * g.particle_lifetime;
        drops.u.speed_scale = g.particle_speed;
        drops.u.opacity = g.opacity;

        let mist = fx.particles.sys(self.mist);
        mist.set_gradient(s.color_mist_a, s.color_mist_b, s.color_mist_c, Some(s.color_mist_d));
        mist.u.gravity = Vec3::new(0.0, s.mist_rise, 0.0);
        mist.u.size_scale = s.mist_size * g.particle_size;
        mist.u.life_scale = s.mist_lifetime * 0.5 * g.particle_lifetime;
        mist.u.speed_scale = s.mist_speed * g.particle_speed;
        mist.u.opacity = s.mist_opacity * g.opacity;
        mist.u.turbulence = 0.35 * g.turbulence;
    }

    /// Spray, drops and mist, all thrown into the fan from its rim. `scale`: thinned as the
    /// pressure drops.
    fn fan_fx(&mut self, s: &Settings, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let f = self.f;

        let mut spray_count = (self.spray_emitter.tick(dt, s.spray_rate * scale, g) as f32 * g.particle_count).round() as i32;
        if spray_count > 0 {
            let batches = spray_count.min(SPRAY_BATCHES as i32);
            let per = (spray_count as f32 / batches as f32).ceil() as i32;
            while spray_count > 0 {
                let u = fx.rand();
                let phi = self.fan_bearing(u) + fx.rand_range(-s.spray_jitter, s.spray_jitter);
                // Biased outward: the sheet comes apart near the rim.
                let along = fx.rand().sqrt();
                let direction = self.fan_direction(s, phi);
                let reach = self.reach_at(s, phi);
                let position = f.contact + f.axis * (phi.cos() * reach * along) + f.binormal * (phi.sin() * reach * along);
                let n = per.min(spray_count) as usize;
                fx.emit(
                    self.spray,
                    n,
                    Emit {
                        position,
                        radius: 0.06,
                        direction: Some(direction),
                        speed: s.spray_speed,
                        speed_variance: s.spray_speed_variance,
                        spread: 0.18,
                        size: 0.1,
                        size_variance: 0.65,
                        life: s.spray_lifetime,
                        life_variance: 0.5,
                        spin: 0.0,
                        ..default()
                    },
                );
                spray_count -= per;
            }
        }

        let drop_count = (self.drop_emitter.tick(dt, s.drop_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if drop_count > 0 {
            let u = fx.rand();
            let phi = self.fan_bearing(u);
            let reach = self.reach_at(s, phi);
            let direction = self.fan_direction(s, phi);
            let position = f.contact + f.axis * (phi.cos() * reach) + f.binormal * (phi.sin() * reach);
            fx.emit(
                self.drops,
                drop_count,
                Emit {
                    position,
                    radius: 0.12,
                    direction: Some(direction),
                    speed: s.drop_speed,
                    speed_variance: 0.7,
                    spread: 0.3,
                    size: 0.16,
                    size_variance: 0.7,
                    life: s.drop_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }

        let mist_count = (self.mist_emitter.tick(dt, s.mist_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mist_count > 0 {
            // The haze stands over the contact point and rises.
            let reach = Self::fan_reach(s);
            fx.emit(
                self.mist,
                mist_count,
                Emit {
                    position: f.contact + f.axis * (reach * 0.35),
                    radius: reach * 0.5,
                    direction: Some(f.normal),
                    speed: s.mist_speed,
                    speed_variance: 0.75,
                    spread: 0.9,
                    size: 0.6,
                    size_variance: 0.55,
                    life: s.mist_lifetime,
                    life_variance: 0.45,
                    spin: 0.25,
                    ..default()
                },
            );
        }
    }

    /// Foam left on the stone, paid out per metre of contact travel.
    fn mark_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let step = 1.0 / s.foam_rate.max(0.05);
        let reach = Self::fan_reach(s);
        let mut guard = 24;
        while c.front - self.mark_distance >= step && guard > 0 {
            guard -= 1;
            self.mark_distance += step;
            let at = saturate(self.mark_distance / c.length);
            // Downstream along the fan and jittered across it: the wash, not a dotted line.
            let mut pos = c.point_at(at);
            pos += self.f.axis * (reach * fx.rand_range(0.1, 0.6));
            pos += self.f.binormal * (fx.rand_range(-0.5, 0.5) * reach * 0.35);
            let radius = s.foam_radius * fx.rand_range(0.7, 1.35);
            fx.decal(DecalType::Foam, pos, DecalOptions { radius, life: s.foam_life, intensity: s.foam_intensity, color_a: Some(s.color_foam_a), color_b: Some(s.color_foam_b), ..default() });
        }
    }
}

impl Ability for Torrent {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let jet = Tube::new(fx, TubeOptions { path: TubePath::Straight, prefix: "jet".into(), nodes: 72, sides: 22, render_order: 11.0 });

        let mut desc = deflection_sheet_shape(SHEET_RINGS, SHEET_BEARINGS);
        desc.depth_bias = 9.0;
        let sheet = fx.shapes.add(desc);
        fx.shapes.get_mut(sheet).visible = false;

        let wet = GroundField::new(fx, GroundOptions { mode: GroundMode::Wet, depth_test: true, name: Some("torrent.wet".into()), ..default() });

        // Lit, not added: water is not a light source.
        let spray = fx.particles.get("torrent.spray", ParticleOptions { capacity: 4000, shape: ParticleShape::Streak, additive: false, lit: true, stretch: true, soft_fade: 0.2, ..default() });
        let u = &mut fx.particles.sys(spray).u;
        u.drag = 1.9;
        u.end_size = 0.4;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.45;

        // The heavy drops that survive the rim and arc away.
        let drops = fx.particles.get("torrent.drops", ParticleOptions { capacity: 1600, shape: ParticleShape::Soft, additive: false, lit: true, soft_fade: 0.2, ..default() });
        let u = &mut fx.particles.sys(drops).u;
        u.drag = 0.6;
        u.end_size = 0.7;
        u.size_in = 0.05;
        u.fade_out = 0.55;

        // The atomised haze over the contact point.
        let mist = fx.particles.get("torrent.mist", ParticleOptions { capacity: 1800, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 0.9, ..default() });
        let u = &mut fx.particles.sys(mist).u;
        u.drag = 2.6;
        u.end_size = 2.4;
        u.size_in = 0.1;
        u.fade_in = 0.14;
        u.fade_out = 0.35;

        Torrent {
            jet,
            sheet,
            wet,
            spray,
            drops,
            mist,
            spray_emitter: RateEmitter::default(),
            drop_emitter: RateEmitter::default(),
            mist_emitter: RateEmitter::default(),
            seed: 0.0,
            mark_distance: 0.0,
            contact_age: 0.0,
            f: Frame::default(),
            jet_throb_speed: 0.0,
        }
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.hold_time * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// Three tube layers, plus the sheet once it's up.
    fn instance_count(&self) -> usize {
        self.jet.draw_calls() + usize::from(self.contact_age > 0.0)
    }

    /// A pressure hum: two rates that never settle into a beat.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.88 + 0.12 * (c.age * self.jet_throb_speed * TAU).sin() * (c.age * 3.1).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.spray_emitter.reset();
        self.drop_emitter.reset();
        self.mist_emitter.reset();
        self.mark_distance = 0.0;
        self.contact_age = 0.0;

        self.seed = fx.rand() * 100.0;

        self.jet.set_visible(fx, true);
        self.wet.set_visible(fx, true);
        self.sync(s, c, fx, 1.0, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        // The jet touches down from the first frame: where it touches is what travels.
        self.contact_age = c.age;
        self.sync(s, c, fx, 1.0, 1.0);

        // The light rides the contact point: the fan is what is lit.
        c.position = self.f.contact;

        self.fan_fx(s, fx, dt, 1.0);
        self.mark_fx(s, c, fx);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.f = Self::frame(s, c);
        let contact = self.f.contact;

        fx.burst(
            BurstMode::Water,
            contact,
            BurstOptions {
                radius: s.burst_size * 0.25,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.5,
                intensity: s.burst_intensity,
                opacity: 0.85,
                fresnel: 2.2,
                displace: 0.45,
                squash: 0.6,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        // A hard slug of spray, still into the fan.
        let count = (s.spray_rate * 0.12 * g.particle_count).round() as usize;
        for _ in 0..SPRAY_BATCHES {
            let u = fx.rand();
            let phi = self.fan_bearing(u);
            let reach = self.reach_at(s, phi) * 0.6;
            let direction = self.fan_direction(s, phi);
            let position = contact + self.f.axis * (phi.cos() * reach) + self.f.binormal * (phi.sin() * reach);
            fx.emit(
                self.spray,
                count,
                Emit {
                    position,
                    radius: 0.08,
                    direction: Some(direction),
                    speed: s.spray_speed * 1.6,
                    speed_variance: 0.8,
                    spread: 0.22,
                    size: 0.13,
                    size_variance: 0.7,
                    life: s.spray_lifetime * 1.3,
                    life_variance: 0.55,
                    spin: 0.0,
                    ..default()
                },
            );
        }

        fx.shake(s.impact_shake * g.explosion_intensity);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.9 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.contact_age = c.age;

        // `t` runs 0..1 at full pressure, then 1..2 as the pump dies: the column necks to a
        // thread before it dims.
        let dying = saturate(t - 1.0);
        let width = 1.0 - dying * dying;
        let fade = 1.0 - dying * dying * dying;

        self.sync(s, c, fx, fade, width);
        c.position = self.f.contact;

        self.fan_fx(s, fx, dt, fade * width);
        fx.rumble(s.rumble * fade * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.jet.set_visible(fx, false);
        self.wet.set_visible(fx, false);
        self.contact_age = 0.0;
        self.mark_distance = 0.0;
        self.f.k = 0.0;
        self.f.crown = 0.0;
        let shape = fx.shapes.get_mut(self.sheet);
        shape.visible = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Torrent>("torrent");
}
