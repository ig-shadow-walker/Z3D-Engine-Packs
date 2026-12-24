//! Nightfall: a dome of dark closes over the circle from the rim inward like a lid, holds, then
//! opens from the top and thins, over a floor gone wet and black (the reference's
//! `NightfallAbility`).

use z3d_engine::prelude::*;

use crate::hull_block;
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Nightfall as Settings, SpellbookSettings};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::volume_hull::{HullShape, Medium, VolumeHull, VolumeHullOptions};

const TAU: f32 = std::f32::consts::TAU;

pub struct Nightfall {
    dome: VolumeHull,
    floor: GroundField,
    veil: ParticleId,
    stars: ParticleId,
    veil_emitter: RateEmitter,
    star_emitter: RateEmitter,
    seed: f32,
    /// For the light: how sealed the dome is, and the settings its gutter reads.
    seal: f32,
    light_struggle: f32,
    light_smother: f32,
}

impl Nightfall {
    fn radius(s: &Settings) -> f32 {
        s.zone_radius.max(0.1)
    }

    /// The middle of the circle, on the floor.
    fn hub(c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(0.0)
    }

    /// 0 open, 1 sealed: closing over the impact, opening at the start of the fade.
    fn seal(s: &Settings, c: &CastCtx) -> f32 {
        match c.phase {
            CastPhase::Travel => 0.0,
            CastPhase::Fade => 1.0 - ease::in_out_cubic(saturate(c.fade_time / s.open_time.max(0.05))),
            _ => ease::in_out_cubic(saturate(c.impact_time / s.close_time.max(0.05))),
        }
    }

    /// 0..1 through the fade's last stretch, after the dome has opened.
    fn settle(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate((c.fade_time - s.open_time) / s.settle_time.max(0.05))
    }

    /// The lid, as an offset on the dome's height bias: the rim closes first (an aperture
    /// narrowing towards the zenith), then the crown fills in.
    fn lid_bias(s: &Settings, seal: f32) -> f32 {
        let share = s.lid_rim_share.clamp(0.01, 0.99);
        let rim_phase = saturate(seal / share);
        let fill_phase = saturate((seal - share) / (1.0 - share));
        let rho = saturate(s.lid_open_rim) * (1.0 - rim_phase.powf(s.lid_curve.max(0.05)));
        let aperture = 1.0 / (1.0 - rho * rho).max(0.004).sqrt();
        lerp(aperture, s.lid_seal, ease::in_out_cubic(fill_phase))
    }

    fn dome_fade(s: &Settings, c: &CastCtx) -> f32 {
        match c.phase {
            CastPhase::Travel => 0.0,
            CastPhase::Fade => 1.0 - ease::in_quad(Self::settle(s, c)),
            _ => ease::out_quad(saturate(c.impact_time / s.form_time.max(0.02))),
        }
    }

    fn sync_night(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let r = Self::radius(s);
        let seal = Self::seal(s, c);
        let fade = Self::dome_fade(s, c);
        self.seal = seal;
        self.light_struggle = s.light_struggle;
        self.light_smother = s.light_smother;

        // The dome.
        let hub = Self::hub(c);
        self.dome.place(hub, Some(c.direction)).set_size(r * s.dome_spread, r * s.dome_height, r * s.dome_spread).set_fade(fx, fade).sync(fx, &hull_block!(s, night));
        self.dome.u.height_bias = s.night_height_bias + Self::lid_bias(s, seal);
        self.dome.write(fx);

        // The floor.
        let opening = if c.phase == CastPhase::Fade { ease::in_quad(saturate(c.fade_time / s.open_time.max(0.05))) } else { 0.0 };
        self.floor.update(
            fx,
            &GroundParams {
                centre: Some(hub),
                yaw: c.direction.x.atan2(c.direction.z),
                height: s.floor_height,
                radius: r * s.floor_spread,
                grow: if c.phase == CastPhase::Impact { ease::out_cubic(saturate(c.impact_time / s.floor_grow.max(0.02))) } else { 1.0 },
                recede: opening,
                fade,
                seed: self.seed,
                edge: s.floor_edge,
                ragged: s.floor_ragged,
                ragged_scale: s.floor_ragged_scale,
                warp: s.floor_warp,
                relief: s.floor_relief,
                normal_step: s.floor_normal_step,
                ambient: s.floor_ambient,
                wrap: s.floor_wrap,
                specular: s.floor_specular,
                gloss: s.floor_gloss,
                parallax: s.floor_parallax,
                cell: s.floor_cell,
                depth: s.floor_depth,
                lift: s.floor_lift,
                detail: s.floor_detail,
                speed: s.floor_speed,
                flow: s.floor_flow,
                wind_angle: s.floor_wind,
                additive: false,
                emissive: s.floor_emissive * g.glow,
                opacity: s.floor_opacity * lerp(saturate(s.floor_shallow), 1.0, seal),
                opacity_scale: g.opacity,
                depth_fade: s.floor_depth_fade,
                color_base: s.color_floor,
                color_edge: s.color_floor_edge,
                color_glow: s.color_floor_glow,
                color_deep: s.color_floor_deep,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                ..default()
            },
        );

        // The two particle systems.
        let veil = fx.particles.sys(self.veil);
        veil.set_gradient(s.color_veil_a, s.color_veil_b, s.color_veil_c, Some(s.color_veil_d));
        veil.u.gravity = Vec3::new(0.0, s.veil_rise, 0.0);
        veil.u.size_scale = s.veil_size * g.particle_size;
        veil.u.life_scale = s.veil_lifetime * 0.5 * g.particle_lifetime;
        veil.u.speed_scale = s.veil_speed * g.particle_speed;
        veil.u.opacity = s.veil_opacity * g.opacity;
        veil.u.turbulence = s.veil_turbulence * g.turbulence;

        let stars = fx.particles.sys(self.stars);
        stars.set_gradient(s.color_star_a, s.color_star_b, s.color_star_c, Some(s.color_star_d));
        stars.u.gravity = Vec3::new(0.0, s.star_rise, 0.0);
        stars.u.size_scale = s.star_size * g.particle_size * 7.0;
        stars.u.life_scale = s.star_lifetime * 0.5 * g.particle_lifetime;
        stars.u.speed_scale = s.star_speed * g.particle_speed;
        stars.u.opacity = g.opacity;
        stars.u.glow = 1.6 * g.glow;
        stars.u.turbulence = s.star_turbulence * g.turbulence;
    }

    /// Dark breath off the rim, and the stars inside.
    fn night_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let r = Self::radius(s);
        let hub = Self::hub(c);

        let veil_count = (self.veil_emitter.tick(dt, s.veil_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if veil_count > 0 {
            let a = fx.rand() * TAU;
            let seat = r * s.veil_seat;
            fx.emit(
                self.veil,
                veil_count,
                Emit {
                    position: Vec3::new(hub.x + a.cos() * seat, 0.1, hub.z + a.sin() * seat),
                    radius: r * 0.16,
                    direction: Some(Vec3::new(a.cos() * 0.25, 1.0, a.sin() * 0.25).normalize()),
                    speed: s.veil_speed,
                    speed_variance: 0.7,
                    spread: 0.75,
                    size: 1.0,
                    size_variance: 0.5,
                    life: s.veil_lifetime,
                    life_variance: 0.4,
                    spin: 0.25,
                    ..default()
                },
            );
        }

        let star_count = (self.star_emitter.tick(dt, s.star_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if star_count > 0 {
            let a = fx.rand() * TAU;
            let seat = r * s.star_seat * fx.rand().sqrt();
            let height = fx.rand_range(0.1, r * s.dome_height * 0.7);
            fx.emit(
                self.stars,
                star_count,
                Emit {
                    position: Vec3::new(hub.x + a.cos() * seat, height, hub.z + a.sin() * seat),
                    radius: r * 0.1,
                    direction: Some(Vec3::Y),
                    speed: s.star_speed,
                    speed_variance: 0.8,
                    spread: 0.9,
                    size: 0.09,
                    size_variance: 0.75,
                    life: s.star_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }
    }
}

impl Ability for Nightfall {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let dome = VolumeHull::new(fx, VolumeHullOptions { hull: HullShape::Dome, medium: Medium::Void, max_steps: 48, shadow: Some(false), render_order: 12.0, seed: Some(0.0), ..default() });
        let floor = GroundField::new(fx, GroundOptions { mode: GroundMode::Wet, additive: false, depth_test: true, name: Some("nightfall.floor".into()), ..default() });

        let veil = fx.particles.get("nightfall.veil", ParticleOptions { capacity: 900, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.2, ..default() });
        let u = &mut fx.particles.sys(veil).u;
        u.drag = 1.9;
        u.end_size = 2.4;
        u.size_in = 0.18;
        u.fade_in = 0.24;
        u.fade_out = 0.45;

        let stars = fx.particles.get("nightfall.stars", ParticleOptions { capacity: 500, shape: ParticleShape::Soft, additive: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(stars).u;
        u.drag = 1.1;
        u.end_size = 0.45;
        u.size_in = 0.16;
        u.fade_in = 0.2;
        u.fade_out = 0.5;

        Nightfall { dome, floor, veil, stars, veil_emitter: RateEmitter::default(), star_emitter: RateEmitter::default(), seed: 0.0, seal: 0.0, light_struggle: 0.0, light_smother: 0.0 }
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.close_time + s.hold_time) * g.lifetime).max(0.2)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        (s.open_time + s.settle_time).max(0.2)
    }

    fn instance_count(&self) -> usize {
        usize::from(self.dome.visible()) + usize::from(self.floor.visible())
    }

    /// The light gutters, and the closing dome smothers it.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        let w = self.light_struggle * c.age;
        let flutter = 0.84 + 0.16 * w.sin() * (w * 0.41).sin();
        flutter * (1.0 - saturate(self.light_smother) * self.seal)
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.veil_emitter.reset();
        self.star_emitter.reset();
        self.seed = fx.rand() * 100.0;
        self.floor.set_visible(fx, true);
        self.sync_night(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, _dt: f32) {
        self.sync_night(s, c, fx);
        c.position = c.point_at(c.u).with_y(s.light_height * 0.5);
    }

    fn on_impact(&mut self, s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        fx.flash(s.color_fall, s.cast_dim * g.explosion_intensity);
        fx.shake(s.seal_shake * g.explosion_intensity * g.camera_shake);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, _t: f32) {
        self.sync_night(s, c, fx);
        c.position = Self::hub(c).with_y(s.light_height);

        let seal = Self::seal(s, c);
        self.night_fx(s, c, fx, dt, Self::dome_fade(s, c) * (0.4 + 0.6 * seal));
        fx.rumble(if seal > 0.995 { s.hold_rumble } else { s.rumble } * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.dome.set_fade(fx, 0.0);
        self.floor.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Nightfall>("nightfall");
}
