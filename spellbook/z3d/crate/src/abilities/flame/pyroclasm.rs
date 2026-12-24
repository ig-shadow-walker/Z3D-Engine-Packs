//! Pyroclasm: a dome of hot ash that forms over the circle, contracts and stands up, holds, then
//! lets go as a low surge that scours the floor (the reference's `PyroclasmAbility`). One
//! raymarched dome is the ash, a heat column shimmers over it, and the burn on the floor is drawn
//! by the surge's own front.

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::hull_block;
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Pyroclasm as Settings, SpellbookSettings};
use crate::vfx::distortion::{DistortionFacing, DistortionField, DistortionMode, DistortionOptions, DistortionParams};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::volume_hull::{HullShape, Medium, VolumeHull, VolumeHullOptions};

const TAU: f32 = std::f32::consts::TAU;

pub struct Pyroclasm {
    hull: VolumeHull,
    haze: DistortionField,
    scour: GroundField,
    embers: ParticleId,
    pall: ParticleId,
    grit: ParticleId,
    ember_emitter: RateEmitter,
    pall_emitter: RateEmitter,
    grit_emitter: RateEmitter,
    seed: f32,
    collapsed: bool,
    blasted: bool,
}

impl Pyroclasm {
    /// 0 to 1 through the contraction.
    fn collapse_beat(s: &Settings, c: &CastCtx) -> f32 {
        match c.phase {
            CastPhase::Travel => 0.0,
            CastPhase::Impact => saturate(c.impact_time / s.collapse_time.max(0.02)),
            _ => 1.0,
        }
    }

    /// 0 to 1 through the blast front's run outward.
    fn blast_beat(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate(c.fade_time / s.blast_time.max(0.02))
    }

    /// 0 to 1 through the settle after it.
    fn settle_beat(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate((c.fade_time - s.blast_time) / s.settle_time.max(0.05))
    }

    /// How far the density has turned inside out, 0 to 1.
    fn invert(s: &Settings, c: &CastCtx) -> f32 {
        ease::out_cubic(Self::blast_beat(s, c))
    }

    fn fade_amount(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 1.0;
        }
        1.0 - ease::in_quad(Self::settle_beat(s, c))
    }

    /// The middle of the footprint.
    fn centre_point(c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(0.0)
    }

    fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward).with_y(s.hand_height)
    }

    /// The ash's radius on the floor now, in metres.
    fn ash_radius(s: &Settings, c: &CastCtx) -> f32 {
        let r = s.zone_radius.max(0.05);
        if c.phase == CastPhase::Fade {
            return r * lerp(s.collapse_radius, s.blast_spread, ease::out_cubic(Self::blast_beat(s, c)));
        }
        r * lerp(s.form_spread, s.collapse_radius, ease::in_out_cubic(Self::collapse_beat(s, c)))
    }

    /// Its height: it stands up as it narrows and runs low once it lets go.
    fn ash_height(s: &Settings, c: &CastCtx) -> f32 {
        let r = s.zone_radius.max(0.05);
        if c.phase == CastPhase::Fade {
            return r * lerp(s.compress_height, s.blast_height, ease::out_cubic(Self::blast_beat(s, c)));
        }
        r * lerp(s.form_height, s.compress_height, ease::in_out_cubic(Self::collapse_beat(s, c)))
    }

    /// How far the char reaches: a seat under the dome, then the surge's own skirt.
    fn char_front(s: &Settings, c: &CastCtx) -> f32 {
        let seat = s.zone_radius.max(0.05) * s.char_seat;
        if c.phase == CastPhase::Fade { seat.max(Self::ash_radius(s, c)) } else { seat }
    }

    fn yaw(c: &CastCtx) -> f32 {
        c.direction.x.atan2(c.direction.z)
    }

    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let centre = Self::centre_point(c);
        self.sync_volume(s, c, fx, fade, centre);
        self.sync_haze(s, c, fx, fade, centre);
        self.sync_scour(s, c, fx, fade, centre);
        self.sync_particles(s, fx);
    }

    /// The dome, and what the inversion changes over its block's values.
    fn sync_volume(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, centre: Vec3) {
        let g = fx.g;
        let travelling = c.phase == CastPhase::Travel;

        let radius = Self::ash_radius(s, c);
        let height = Self::ash_height(s, c);
        let invert = Self::invert(s, c);
        let margin = lerp(s.ash_margin, s.blast_margin, invert);

        // The medium's surface sits its margin inside the hull, so the hull is sized for the ash
        // to come out at the radius asked for, with a little slack for the erosion.
        let k = s.hull_slack.max(1.0) / (1.0 - margin).max(0.2);

        self.hull.place(centre, None).set_size(radius * k, height * k, radius * k).set_fade(fx, if travelling { 0.0 } else { fade }).sync(fx, &hull_block!(s, ash));

        let u = &mut self.hull.u;
        u.height_bias = lerp(s.ash_height_bias, s.blast_height_bias, invert);
        u.density_curve = lerp(s.ash_density_curve, s.blast_density_curve, invert);
        u.margin = margin;
        u.noise_strength *= lerp(1.0, s.blast_erosion, invert);
        u.density *= lerp(1.0, s.blast_density, invert);
        u.rise = lerp(s.ash_rise, s.blast_rise, invert) * g.noise_speed;
        self.hull.write(fx);
    }

    /// The heat standing over it: on the front while it travels, on the dome after.
    fn sync_haze(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, centre: Vec3) {
        let g = fx.g;
        let travelling = c.phase == CastPhase::Travel;

        let radius = if travelling { s.zone_radius.max(0.05) * s.collapse_radius } else { Self::ash_radius(s, c) };
        let anchor = if travelling { c.position } else { centre };
        self.haze.set_anchor_xyz(anchor.x, s.haze_lift, anchor.z);

        self.haze.update(
            fx,
            &DistortionParams {
                width: radius * s.haze_width * if travelling { s.haze_travel } else { 1.0 },
                height: radius * s.haze_height,
                strength: s.haze_strength,
                opacity: fade,
                seed: self.seed,
                frequency: s.haze_frequency * g.noise_frequency,
                speed: s.haze_speed * g.noise_speed,
                source_bias: s.haze_source_bias,
                spread: s.haze_spread,
                vertical: s.haze_vertical,
                flicker: s.haze_flicker,
                perspective: s.haze_perspective,
                perspective_ref: s.haze_perspective_ref,
                depth_reject: s.haze_depth_reject,
                depth_fade: s.haze_depth_fade,
                ..default()
            },
        );
        self.haze.set_visible(fx, fade > 0.01);
    }

    /// The floor, drawn by the front passing over it.
    fn sync_scour(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, centre: Vec3) {
        let g = fx.g;
        let radius = (s.zone_radius.max(0.05) * s.scorch_spread).max(0.1);

        self.scour.update(
            fx,
            &GroundParams {
                centre: Some(centre),
                yaw: Self::yaw(c),
                height: s.scorch_height,
                radius,
                // How far out of its own radius the burn has been drawn.
                grow: saturate(Self::char_front(s, c) / radius),
                recede: 0.0,
                fade,
                seed: self.seed,
                edge: s.scorch_edge,
                ragged: s.scorch_ragged,
                ragged_scale: s.scorch_ragged_scale,
                warp: s.scorch_warp,
                relief: s.scorch_relief,
                normal_step: s.scorch_normal_step,
                ambient: s.scorch_ambient,
                wrap: s.scorch_wrap,
                specular: s.scorch_specular,
                gloss: s.scorch_gloss,
                parallax: s.scorch_parallax,
                depth: s.scorch_depth,
                lift: s.scorch_lift,
                arms: s.scorch_arms,
                swirl: s.scorch_swirl,
                sharp: s.scorch_sharp,
                detail: s.scorch_detail,
                speed: s.scorch_turn,
                additive: false,
                emissive: s.scorch_emissive,
                opacity: s.scorch_opacity,
                depth_fade: s.scorch_depth_fade,
                color_base: s.color_scorch_base,
                color_edge: s.color_scorch_edge,
                color_glow: s.color_scorch_glow,
                color_deep: s.color_scorch_deep,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: g.opacity,
                ..default()
            },
        );
        self.scour.set_visible(fx, c.phase != CastPhase::Travel && fade > 0.004);
    }

    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let embers = fx.particles.sys(self.embers);
        embers.set_gradient(s.color_ember_a, s.color_ember_b, s.color_ember_c, Some(s.color_ember_d));
        embers.u.gravity = Vec3::new(0.0, s.ember_fall, 0.0);
        embers.u.size_scale = s.ember_size * g.particle_size * 7.0;
        embers.u.life_scale = s.ember_lifetime * 0.5 * g.particle_lifetime;
        embers.u.speed_scale = g.particle_speed;
        embers.u.opacity = g.opacity;
        embers.u.glow = s.ember_glow * g.glow;
        embers.u.turbulence = s.ember_turbulence * g.turbulence;

        let pall = fx.particles.sys(self.pall);
        pall.set_gradient(s.color_pall_a, s.color_pall_b, s.color_pall_c, Some(s.color_pall_d));
        pall.u.gravity = Vec3::new(0.0, s.pall_rise, 0.0);
        pall.u.size_scale = s.pall_size * g.particle_size;
        pall.u.life_scale = s.pall_lifetime * 0.5 * g.particle_lifetime;
        pall.u.speed_scale = s.pall_speed * g.particle_speed;
        pall.u.opacity = s.pall_opacity * g.opacity;
        pall.u.turbulence = 0.4 * g.turbulence;

        let grit = fx.particles.sys(self.grit);
        grit.set_gradient(s.color_grit_a, s.color_grit_b, s.color_grit_c, Some(s.color_grit_d));
        grit.u.gravity = Vec3::new(0.0, s.grit_gravity, 0.0);
        grit.u.size_scale = s.grit_size * g.particle_size * 7.0;
        grit.u.life_scale = g.particle_lifetime;
        grit.u.speed_scale = g.particle_speed;
        grit.u.opacity = g.opacity;
    }

    /// The cough of hot ash at the caster's hand as the front leaves it.
    fn muzzle_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        fx.emit(
            self.pall,
            (14.0 * g.particle_count).round() as usize,
            Emit {
                position: Self::hand_point(s, c),
                radius: 0.24,
                direction: Some((c.direction * 0.7).with_y(0.5).normalize()),
                speed: s.pall_speed * 2.4,
                speed_variance: 0.8,
                spread: 0.9,
                size: 0.7,
                size_variance: 0.6,
                life: s.pall_lifetime * 0.6,
                life_variance: 0.4,
                spin: 0.5,
                ..default()
            },
        );

        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.35 * g.explosion_intensity;
    }

    /// Grit and ash thrown up under the front while it runs out.
    fn front_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;

        let grit_count = (self.grit_emitter.tick(dt, s.grit_rate, g) as f32 * g.particle_count).round() as usize;
        if grit_count > 0 {
            fx.emit(
                self.grit,
                grit_count,
                Emit {
                    position: c.position.with_y(0.06),
                    radius: s.zone_radius.max(0.05) * 0.12,
                    direction: Some((c.direction * 0.45).with_y(1.0).normalize()),
                    speed: s.grit_speed,
                    speed_variance: 0.8,
                    spread: 0.8,
                    size: 0.1,
                    size_variance: 0.7,
                    life: s.grit_lifetime,
                    life_variance: 0.5,
                    spin: 9.0,
                    ..default()
                },
            );
        }

        let pall_count = (self.pall_emitter.tick(dt, s.pall_rate * 0.35, g) as f32 * g.particle_count).round() as usize;
        if pall_count > 0 {
            fx.emit(
                self.pall,
                pall_count,
                Emit {
                    position: c.position.with_y(0.2),
                    radius: s.zone_radius.max(0.05) * 0.2,
                    direction: Some(Vec3::Y),
                    speed: s.pall_speed,
                    speed_variance: 0.7,
                    spread: 0.95,
                    size: 0.6,
                    size_variance: 0.5,
                    life: s.pall_lifetime * 0.7,
                    life_variance: 0.4,
                    spin: 0.4,
                    ..default()
                },
            );
        }
    }

    /// What the standing dome sheds: embers raining down inside it, pall leaking off its skirt,
    /// grit skittering at its foot. `scale` thins them as the surge dies.
    fn dome_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let centre = Self::centre_point(c);
        let radius = Self::ash_radius(s, c);
        let height = Self::ash_height(s, c);

        let ember_count = (self.ember_emitter.tick(dt, s.ember_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if ember_count > 0 {
            let a = fx.rand() * TAU;
            let r = radius * s.ember_inset * fx.rand().sqrt();
            let y = height * s.ember_ceiling * fx.rand();
            fx.emit(
                self.embers,
                ember_count,
                Emit {
                    position: Vec3::new(centre.x + a.cos() * r, y, centre.z + a.sin() * r),
                    radius: radius * 0.1,
                    direction: Some(Vec3::NEG_Y),
                    speed: s.ember_speed,
                    speed_variance: 0.8,
                    spread: 0.9,
                    size: 0.09,
                    size_variance: 0.7,
                    life: s.ember_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }

        let pall_count = (self.pall_emitter.tick(dt, s.pall_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if pall_count > 0 {
            let a = fx.rand() * TAU;
            let r = radius * fx.rand_range(0.78, 1.04);
            let y = fx.rand_range(0.05, 0.45) * height;
            fx.emit(
                self.pall,
                pall_count,
                Emit {
                    position: Vec3::new(centre.x + a.cos() * r, y, centre.z + a.sin() * r),
                    radius: radius * 0.16,
                    direction: Some(Vec3::new(a.cos(), 0.32, a.sin()).normalize()),
                    speed: s.pall_speed,
                    speed_variance: 0.7,
                    spread: 0.75,
                    size: 0.95,
                    size_variance: 0.5,
                    life: s.pall_lifetime,
                    life_variance: 0.4,
                    spin: 0.4,
                    ..default()
                },
            );
        }

        let grit_count = (self.grit_emitter.tick(dt, s.grit_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if grit_count > 0 {
            let a = fx.rand() * TAU;
            let r = radius * fx.rand_range(0.6, 1.02);
            fx.emit(
                self.grit,
                grit_count,
                Emit {
                    position: Vec3::new(centre.x + a.cos() * r, 0.05, centre.z + a.sin() * r),
                    radius: radius * 0.1,
                    direction: Some(Vec3::new(a.cos() * 0.7, 1.0, a.sin() * 0.7).normalize()),
                    speed: s.grit_speed,
                    speed_variance: 0.8,
                    spread: 0.7,
                    size: 0.1,
                    size_variance: 0.7,
                    life: s.grit_lifetime,
                    life_variance: 0.5,
                    spin: 9.0,
                    ..default()
                },
            );
        }
    }

    /// The contraction bottoms out: a compressed thump, no spread.
    fn collapse_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        fx.burst(
            BurstMode::Earth,
            Self::centre_point(c).with_y(Self::ash_height(s, c) * 0.4),
            BurstOptions {
                radius: s.burst_size * 0.15,
                end_radius: s.burst_size * 0.55 * g.explosion_intensity,
                life: 0.5,
                intensity: s.burst_intensity,
                opacity: 0.6,
                fresnel: 1.7,
                displace: 0.7,
                squash: 0.7,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        fx.flash(s.color_cast_flash, s.collapse_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.7 * g.explosion_intensity;
    }

    /// The moment it lets go.
    fn blast_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let centre = Self::centre_point(c);
        let radius = s.zone_radius.max(0.05);

        fx.burst(
            BurstMode::Fire,
            centre.with_y(radius * s.blast_height * 0.5),
            BurstOptions {
                radius: s.blast_burst_size * 0.2,
                end_radius: s.blast_burst_size * g.explosion_intensity,
                life: 0.9,
                intensity: s.blast_burst_intensity,
                opacity: 0.85,
                fresnel: 1.4,
                displace: 0.75,
                squash: 0.55,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        fx.decal(
            DecalType::Shockwave,
            centre,
            DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.75, width: 0.05, intensity: 1.0, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() },
        );

        // Embers, pall and grit all thrown outward at once.
        let thrown = Emit {
            position: centre.with_y(radius * s.blast_height * 0.45),
            radius: radius * s.collapse_radius,
            direction: Some(Vec3::new(0.0, 0.55, 0.0)),
            speed: s.ember_speed * 5.5,
            speed_variance: 0.9,
            spread: 1.0,
            size: 0.11,
            size_variance: 0.8,
            life: s.ember_lifetime * 1.3,
            life_variance: 0.55,
            spin: 0.0,
            ..default()
        };
        fx.emit(self.embers, (s.ember_burst * g.particle_count).round() as usize, thrown);
        fx.emit(self.pall, (s.pall_burst * g.particle_count).round() as usize, Emit { speed: s.pall_speed * 4.5, spread: 1.0, size: 1.4, life: s.pall_lifetime * 1.25, spin: 0.6, ..thrown });
        fx.emit(
            self.grit,
            (s.grit_burst * g.particle_count).round() as usize,
            Emit {
                position: centre.with_y(0.1),
                radius: radius * s.collapse_radius * 1.2,
                direction: Some(Vec3::new(0.0, 0.75, 0.0)),
                speed: s.grit_speed * 2.4,
                spread: 1.0,
                size: 0.13,
                life: s.grit_lifetime * 1.3,
                spin: 11.0,
                ..thrown
            },
        );

        fx.shake(s.blast_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.blast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.8 * g.explosion_intensity;
    }
}

impl Ability for Pyroclasm {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let hull = VolumeHull::new(fx, VolumeHullOptions { hull: HullShape::Dome, medium: Medium::Ash, max_steps: 56, render_order: 12.0, ..default() });
        let haze = DistortionField::new(fx, DistortionOptions { mode: DistortionMode::Heat, facing: Some(DistortionFacing::Upright), name: "pyroclasm.heat".into(), ..default() });
        let scour = GroundField::new(fx, GroundOptions { mode: GroundMode::Scour, additive: false, name: Some("pyroclasm.scour".into()), ..default() });

        // Embers raining inside the dome.
        let embers = fx.particles.get("pyroclasm.embers", ParticleOptions { capacity: 2400, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(embers).u;
        u.drag = 1.1;
        u.end_size = 0.2;
        u.size_in = 0.05;
        u.fade_in = 0.06;
        u.fade_out = 0.42;

        // The ash that gets out of the dome.
        let pall = fx.particles.get("pyroclasm.pall", ParticleOptions { capacity: 2000, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.2, ..default() });
        let u = &mut fx.particles.sys(pall).u;
        u.drag = 1.9;
        u.end_size = 3.4;
        u.size_in = 0.12;
        u.fade_in = 0.18;
        u.fade_out = 0.32;

        // Chips off the floor: under the front while it runs, thrown wide by the blast.
        let grit = fx.particles.get("pyroclasm.grit", ParticleOptions { capacity: 1600, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(grit).u;
        u.drag = 0.28;
        u.end_size = 0.75;
        u.fade_out = 0.72;

        Pyroclasm {
            hull,
            haze,
            scour,
            embers,
            pall,
            grit,
            ember_emitter: RateEmitter::default(),
            pall_emitter: RateEmitter::default(),
            grit_emitter: RateEmitter::default(),
            seed: 0.0,
            collapsed: false,
            blasted: false,
        }
    }

    fn instance_count(&self) -> usize {
        3
    }

    /// The contraction, then the compressed hold.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.collapse_time + s.hold_time) * g.lifetime).max(0.1)
    }

    /// The blast, then the settle.
    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        (s.blast_time + s.settle_time).max(0.1)
    }

    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.82 + 0.18 * (c.age * 4.1).sin() * (c.age * 1.7).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.ember_emitter.reset();
        self.pall_emitter.reset();
        self.grit_emitter.reset();

        self.collapsed = false;
        self.blasted = false;
        self.seed = fx.rand() * 100.0;

        self.scour.set_visible(fx, false);
        self.sync(s, c, fx, 1.0);
        self.muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);

        c.position.y = 0.4;

        self.front_fx(s, c, fx, dt);
        fx.rumble(s.rumble * 0.5 * fx.g.camera_shake, dt);
    }

    /// The front arrives: the dome snaps into being at the full footprint.
    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        fx.burst(
            BurstMode::Earth,
            Self::centre_point(c).with_y(s.zone_radius.max(0.05) * s.form_height * 0.35),
            BurstOptions {
                radius: s.burst_size * 0.25,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.8,
                intensity: s.burst_intensity,
                opacity: 0.7,
                fresnel: 1.5,
                displace: 0.65,
                squash: 0.6,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        c.light_boost = s.light_intensity * 0.9 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, _t: f32) {
        if !self.collapsed && Self::collapse_beat(s, c) >= 1.0 {
            self.collapsed = true;
            self.collapse_fx(s, c, fx);
        }
        if !self.blasted && c.phase == CastPhase::Fade {
            self.blasted = true;
            self.blast_fx(s, c, fx);
        }

        let fade = Self::fade_amount(s, c);
        self.sync(s, c, fx, fade);

        c.position = Self::centre_point(c).with_y(Self::ash_height(s, c) * saturate(s.light_height));

        self.dome_fx(s, c, fx, dt, fade * if c.phase == CastPhase::Fade { 0.55 } else { 1.0 });
        fx.rumble(s.rumble * fade * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.collapsed = false;
        self.blasted = false;
        self.haze.set_visible(fx, false);
        self.hull.set_fade(fx, 0.0);
        self.scour.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Pyroclasm>("pyroclasm");
}
