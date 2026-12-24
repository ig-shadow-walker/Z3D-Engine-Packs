//! Wyrm's Breath: a cone of flame out of the caster's hand (the reference's
//! `DragonbreathAbility`). One raymarched cone is the breath, a fan of filaments are the tongues
//! licking out past its mouth, and a rut burnt into the floor follows the front.

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::hull_block;
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Dragonbreath as Settings, SpellbookSettings};
use crate::vfx::filament_paths::{FilamentLook, FilamentOptions, FilamentPaths};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::volume_hull::{HullShape, Medium, VolumeHull, VolumeHullOptions};

const TAU: f32 = std::f32::consts::TAU;

/// Force samples the burn keeps along its track.
const CONTACTS: usize = 20;

pub struct Dragonbreath {
    hull: VolumeHull,
    scorch: GroundField,
    tongues: FilamentPaths,
    embers: ParticleId,
    drips: ParticleId,
    smoke: ParticleId,
    ember_emitter: RateEmitter,
    drip_emitter: RateEmitter,
    smoke_emitter: RateEmitter,
    shell_emitter: RateEmitter,
    seed: f32,
    contact_distance: f32,
}

impl Dragonbreath {
    /// 0 to 1 through the fade: the breath guttering out.
    fn gutter(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate(c.fade_time / s.fade_time.max(0.05))
    }

    fn fade_amount(s: &Settings, c: &CastCtx) -> f32 {
        1.0 - ease::in_quad(Self::gutter(s, c))
    }

    /// How far down the cast's line the mouth of the cone is, as a share of its length.
    fn reach_fraction(s: &Settings, c: &CastCtx) -> f32 {
        match c.phase {
            CastPhase::Travel => c.u * s.reach,
            CastPhase::Fade => s.reach * lerp(1.0, s.dieback, ease::in_quad(Self::gutter(s, c))),
            _ => s.reach,
        }
    }

    /// The caster's hand: the cone's apex.
    fn apex_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
    }

    /// The middle of the cone's far end.
    fn mouth_point(s: &Settings, c: &CastCtx) -> Vec3 {
        c.point_at(Self::reach_fraction(s, c)).with_y(s.end_height)
    }

    fn axis_point(s: &Settings, c: &CastCtx, f: f32) -> Vec3 {
        Self::apex_point(s, c).lerp(Self::mouth_point(s, c), f)
    }

    fn span(s: &Settings, c: &CastCtx) -> f32 {
        Self::apex_point(s, c).distance(Self::mouth_point(s, c)).max(0.05)
    }

    fn mouth_radius(s: &Settings, c: &CastCtx) -> f32 {
        Self::span(s, c) * s.cone_flare
    }

    /// Turns the cone so its +z runs from the hand to the mouth.
    fn place_cone(&mut self, c: &CastCtx, apex: Vec3, mouth: Vec3) {
        let mut fwd = mouth - apex;
        let span = fwd.length();
        if span < 1e-4 {
            fwd = c.direction;
        } else {
            fwd /= span;
        }
        let mut right = Vec3::Y.cross(fwd);
        if right.length_squared() < 1e-8 {
            right = c.side;
        }
        right = right.normalize();
        let local_up = fwd.cross(right).normalize();
        self.hull.place(apex, None);
        self.hull.rotation = Quat::from_mat3(&Mat3::from_cols(right, local_up, fwd));
    }

    fn yaw(c: &CastCtx) -> f32 {
        c.direction.x.atan2(c.direction.z)
    }

    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let apex = Self::apex_point(s, c);
        let mouth = Self::mouth_point(s, c);
        self.sync_volume(s, c, fx, fade, apex, mouth);
        self.sync_tongues(s, c, fx, fade, apex, mouth);
        self.sync_burn(s, c, fx, fade, apex);
        self.sync_particles(s, fx);
    }

    fn sync_volume(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, apex: Vec3, mouth: Vec3) {
        let span = apex.distance(mouth).max(0.05);

        // The hull is drawn slack around the flame, which is cut back inside it by its margin.
        let k = s.cone_slack.max(1.0) / (1.0 - s.flame_margin).max(0.2);
        let half = span * s.cone_flare;

        self.place_cone(c, apex, mouth);
        self.hull.set_size(half * k, half * s.cone_squash * k, span * k).set_fade(fx, fade).sync(fx, &hull_block!(s, flame));
    }

    fn sync_tongues(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, apex: Vec3, mouth: Vec3) {
        let g = fx.g;
        let span = apex.distance(mouth).max(0.05);

        let from = apex.lerp(mouth, s.tongue_start);
        let to = apex.lerp(mouth, s.tongue_overshoot);

        let lick = s.tongue_lick_base + s.tongue_lick_depth * (c.age * s.tongue_lick_speed * TAU).sin();
        let drawn = if c.phase == CastPhase::Travel { c.u.min(lick) } else { lick };

        let role = self.tongues.role(0);
        role.set_count(s.tongue_count.round().max(0.0))
            .line(from, to, s.tongue_sag, s.tongue_near, span * s.cone_flare * s.tongue_fan, s.tongue_spread_curve, s.tongue_twist, s.tongue_twist_speed, s.tongue_converge)
            .style(s.tongue_kink, s.tongue_width_scale, s.tongue_dim, s.tongue_ground_damp)
            .ends(s.tongue_fade_start, s.tongue_fade_end, s.tongue_taper_start, s.tongue_taper_end)
            .draw(drawn, s.tongue_tip_length, s.tongue_floor, s.tongue_tip_glow);
        let count = role.count();

        let look = FilamentLook {
            width: s.tongue_width,
            glow_width: s.tongue_glow_width,
            glow_opacity: s.tongue_glow_opacity,
            jitter: s.tongue_jitter,
            jitter_scale: s.tongue_jitter_scale,
            octaves: s.tongue_octaves,
            jitter_falloff: s.tongue_jitter_falloff,
            crawl: s.tongue_crawl,
            pinch: s.tongue_pinch,
            restrike: s.tongue_restrike,
            flicker: s.tongue_flicker,
            flicker_speed: s.tongue_flicker_speed,
            strand_flash: s.tongue_strand_flash,
            core_sharp: s.tongue_core_sharp,
            glow_falloff: s.tongue_glow_falloff,
            soft_fade: s.tongue_soft_fade,
            opacity: s.tongue_opacity,
            glow: s.tongue_glow,
            color_core: s.color_tongue_core,
            color_inner: s.color_tongue_inner,
            color_outer: s.color_tongue_outer,
            color_halo: s.color_tongue_halo,
            randomness: g.randomness,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            glow_scale: g.glow,
        };
        self.tongues.sync(fx, &look, fade, self.seed);
        self.tongues.set_visible(fx, fade > 0.01 && count > 0);
    }

    fn sync_burn(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, apex: Vec3) {
        let g = fx.g;

        // The track runs from under the hand to where the breath reaches at full stretch.
        let full = (c.length * s.reach - s.hand_forward).max(0.3);
        let now = (c.length * Self::reach_fraction(s, c) - s.hand_forward).max(0.0);
        let progress = saturate(now / full);

        self.scorch.update(
            fx,
            &GroundParams {
                centre: Some(Vec3::new(apex.x, 0.0, apex.z)),
                yaw: Self::yaw(c),
                height: s.scorch_height,
                length: full,
                progress,
                fade,
                seed: self.seed,
                edge: s.scorch_edge,
                ragged_scale: s.scorch_ragged_scale,
                relief: s.scorch_relief,
                normal_step: s.scorch_normal_step,
                ambient: s.scorch_ambient,
                wrap: s.scorch_wrap,
                specular: s.scorch_specular,
                gloss: s.scorch_gloss,
                parallax: s.scorch_parallax,
                width: (Self::mouth_radius(s, c) * s.scorch_width).max(0.05),
                depth: s.scorch_depth,
                lift: s.scorch_lift,
                thickness: s.scorch_thickness,
                seam: s.scorch_seam,
                cell: s.scorch_cell,
                swirl: s.scorch_wander,
                sharp: s.scorch_sharp,
                detail: s.scorch_detail,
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
        self.scorch.set_visible(fx, fade > 0.004 && progress > 0.002);
    }

    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let embers = fx.particles.sys(self.embers);
        embers.set_gradient(s.color_ember_a, s.color_ember_b, s.color_ember_c, Some(s.color_ember_d));
        embers.u.gravity = Vec3::new(0.0, s.ember_gravity, 0.0);
        embers.u.size_scale = s.ember_size * g.particle_size * 7.0;
        embers.u.life_scale = s.ember_lifetime * 0.5 * g.particle_lifetime;
        embers.u.speed_scale = g.particle_speed;
        embers.u.opacity = g.opacity;
        embers.u.glow = s.ember_glow * g.glow;
        embers.u.stretch = s.ember_stretch;
        embers.u.turbulence = 0.3 * g.turbulence;

        let drips = fx.particles.sys(self.drips);
        drips.set_gradient(s.color_drip_a, s.color_drip_b, s.color_drip_c, Some(s.color_drip_d));
        drips.u.gravity = Vec3::new(0.0, s.drip_gravity, 0.0);
        drips.u.size_scale = s.drip_size * g.particle_size * 7.0;
        drips.u.life_scale = s.drip_lifetime * 0.5 * g.particle_lifetime;
        drips.u.speed_scale = g.particle_speed;
        drips.u.opacity = g.opacity;
        drips.u.glow = s.drip_glow * g.glow;
        drips.u.turbulence = s.drip_turbulence * g.turbulence;

        let smoke = fx.particles.sys(self.smoke);
        smoke.set_gradient(s.color_smoke_a, s.color_smoke_b, s.color_smoke_c, Some(s.color_smoke_d));
        smoke.u.gravity = Vec3::new(0.0, s.smoke_rise, 0.0);
        smoke.u.size_scale = s.smoke_size * g.particle_size;
        smoke.u.life_scale = s.smoke_lifetime * 0.5 * g.particle_lifetime;
        smoke.u.speed_scale = s.smoke_speed * g.particle_speed;
        smoke.u.opacity = s.smoke_opacity * g.opacity;
        smoke.u.turbulence = 0.35 * g.turbulence;
    }

    /// Posts the force samples the burn is drawn from, one each step the front covers.
    fn post_contacts(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let full = (c.length * s.reach - s.hand_forward).max(0.3);
        let step = (1.0 / s.mark_rate.max(0.05)).max(full / (CONTACTS - 1) as f32);
        let time = fx.time;

        while c.front - self.contact_distance >= step {
            self.contact_distance += step;
            let along = saturate((self.contact_distance - s.hand_forward) / full);
            self.scorch.mark(0.0, along, time, lerp(s.mark_near, 1.0, along));
        }
    }

    /// The flash at the hand as the breath starts.
    fn muzzle_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let pos = Self::apex_point(s, c);

        fx.burst(
            BurstMode::Fire,
            pos,
            BurstOptions {
                radius: s.muzzle_size * 0.25,
                end_radius: s.muzzle_size * g.explosion_intensity,
                life: 0.4,
                intensity: s.muzzle_intensity,
                opacity: 0.8,
                fresnel: 1.4,
                displace: 0.6,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        fx.emit(
            self.embers,
            (30.0 * g.particle_count).round() as usize,
            Emit {
                position: pos,
                radius: 0.16,
                direction: Some(c.direction),
                speed: s.ember_speed * 1.2,
                speed_variance: 0.8,
                spread: 0.7,
                size: 0.18,
                size_variance: 0.7,
                life: s.ember_lifetime,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            },
        );

        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    /// What the breath throws off while it burns: embers out of the mouth, drips of fire off its
    /// underside, smoke off the burn, and fireballs rolling at the mouth.
    fn breath_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let apex = Self::apex_point(s, c);
        let mouth = Self::mouth_point(s, c);
        let span = Self::span(s, c);
        let mouth_radius = Self::mouth_radius(s, c);

        let ember_count = (self.ember_emitter.tick(dt, s.ember_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if ember_count > 0 {
            let position = Self::axis_point(s, c, fx.rand_range(0.6, 1.0));
            fx.emit(
                self.embers,
                ember_count,
                Emit {
                    position,
                    radius: mouth_radius * 0.65,
                    direction: Some((mouth - apex).normalize_or_zero()),
                    speed: s.ember_speed,
                    speed_variance: 0.85,
                    spread: s.ember_spread,
                    size: 0.16,
                    size_variance: 0.7,
                    life: s.ember_lifetime,
                    life_variance: 0.55,
                    spin: 0.0,
                    ..default()
                },
            );
        }

        let drip_count = (self.drip_emitter.tick(dt, s.drip_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if drip_count > 0 {
            let f = fx.rand_range(s.drip_seat * 0.6, s.drip_seat * 1.25);
            let mut position = Self::axis_point(s, c, f);
            position.y -= span * s.cone_flare * f * s.cone_squash * 0.7;
            fx.emit(
                self.drips,
                drip_count,
                Emit {
                    position,
                    radius: mouth_radius * f * 0.5,
                    direction: Some(Vec3::NEG_Y),
                    speed: s.drip_speed,
                    speed_variance: 0.8,
                    spread: 0.85,
                    size: 0.12,
                    size_variance: 0.7,
                    life: s.drip_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }

        let smoke_count = (self.smoke_emitter.tick(dt, s.smoke_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if smoke_count > 0 {
            let position = c.point_at(fx.rand_range(0.05, 1.0) * Self::reach_fraction(s, c)).with_y(0.18);
            fx.emit(
                self.smoke,
                smoke_count,
                Emit {
                    position,
                    radius: mouth_radius * s.scorch_width,
                    direction: Some(Vec3::Y),
                    speed: s.smoke_speed,
                    speed_variance: 0.7,
                    spread: 0.9,
                    size: 0.85,
                    size_variance: 0.5,
                    life: s.smoke_lifetime,
                    life_variance: 0.4,
                    spin: 0.4,
                    ..default()
                },
            );
        }

        let shells = self.shell_emitter.tick(dt, s.mouth_burst_rate * scale, g);
        for _ in 0..shells {
            let position = Self::axis_point(s, c, fx.rand_range(0.8, 1.05));
            fx.burst(
                BurstMode::Fire,
                position,
                BurstOptions {
                    radius: s.mouth_burst_size * 0.2,
                    end_radius: s.mouth_burst_size * g.explosion_intensity,
                    life: 0.55,
                    intensity: s.mouth_burst_intensity,
                    opacity: 0.45,
                    fresnel: 1.5,
                    displace: 0.7,
                    squash: 0.75,
                    color_a: Some(s.color_burst_a),
                    color_b: Some(s.color_burst_b),
                    color_c: Some(s.color_burst_c),
                    ..default()
                },
            );
        }
    }
}

impl Ability for Dragonbreath {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let hull = VolumeHull::new(fx, VolumeHullOptions { hull: HullShape::Cone, medium: Medium::Flame, max_steps: 56, render_order: 12.0, ..default() });
        let scorch = GroundField::new(fx, GroundOptions { mode: GroundMode::Rut, marks: CONTACTS, additive: false, name: Some("dragonbreath.burn".into()), ..default() });
        let tongues = FilamentPaths::new(fx, FilamentOptions { samples: 56, capacity: 24, render_order: 13.0 });

        // Sparks blown out of the mouth.
        let embers = fx.particles.get("dragonbreath.embers", ParticleOptions { capacity: 3000, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(embers).u;
        u.drag = 1.5;
        u.end_size = 0.22;
        u.size_in = 0.03;
        u.fade_in = 0.04;
        u.fade_out = 0.45;

        // Burning drops falling off the underside.
        let drips = fx.particles.get("dragonbreath.drips", ParticleOptions { capacity: 1200, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.35, ..default() });
        let u = &mut fx.particles.sys(drips).u;
        u.drag = 0.9;
        u.end_size = 0.28;
        u.size_in = 0.06;
        u.fade_in = 0.07;
        u.fade_out = 0.5;

        // Smoke off the burnt floor.
        let smoke = fx.particles.get("dragonbreath.smoke", ParticleOptions { capacity: 2000, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 1.8;
        u.end_size = 3.1;
        u.size_in = 0.12;
        u.fade_in = 0.16;
        u.fade_out = 0.3;

        Dragonbreath {
            hull,
            scorch,
            tongues,
            embers,
            drips,
            smoke,
            ember_emitter: RateEmitter::default(),
            drip_emitter: RateEmitter::default(),
            smoke_emitter: RateEmitter::default(),
            shell_emitter: RateEmitter::default(),
            seed: 0.0,
            contact_distance: 0.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.tongues.live_count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.sustain_time * g.lifetime).max(0.1)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.88 + 0.12 * (c.age * 17.3).sin() * (c.age * 6.1).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.ember_emitter.reset();
        self.drip_emitter.reset();
        self.smoke_emitter.reset();
        self.shell_emitter.reset();
        self.contact_distance = 0.0;
        self.scorch.clear_marks();

        self.seed = fx.rand() * 100.0;

        self.scorch.set_visible(fx, false);
        self.sync(s, c, fx, 1.0);
        self.muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);
        self.post_contacts(s, c, fx);

        // The light rides inside the flame.
        c.position = Self::axis_point(s, c, saturate(s.light_span));

        self.breath_fx(s, c, fx, dt, c.u);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        self.post_contacts(s, c, fx);

        fx.burst(
            BurstMode::Fire,
            Self::mouth_point(s, c),
            BurstOptions {
                radius: s.mouth_burst_size * 0.25,
                end_radius: s.mouth_burst_size * 1.6 * g.explosion_intensity,
                life: 0.8,
                intensity: s.mouth_burst_intensity * 1.4,
                opacity: 0.8,
                fresnel: 1.4,
                displace: 0.75,
                squash: 0.7,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.8 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, _t: f32) {
        let fade = Self::fade_amount(s, c);

        self.sync(s, c, fx, fade);
        c.position = Self::axis_point(s, c, saturate(s.light_span));

        self.breath_fx(s, c, fx, dt, fade);
        fx.rumble(s.rumble * fade * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.contact_distance = 0.0;
        self.hull.set_fade(fx, 0.0);
        self.tongues.clear(fx);
        self.tongues.set_visible(fx, false);
        self.scorch.clear_marks();
        self.scorch.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Dragonbreath>("dragonbreath");
}
