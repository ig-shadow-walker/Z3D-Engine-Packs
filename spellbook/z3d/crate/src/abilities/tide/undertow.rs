//! Undertow: a whirlpool opens on the floor and drags everything into its eye (the reference's
//! `UndertowAbility`). A pool of water spins up into a vortex: a free vortex with a sink, whose
//! flow is `drain / r` inward and `swirl / r` around, and every moving part reads that one field.
//! The pool's foam is advected by it, the caustic net on the floor is bound to the pool's height
//! field, and a flock of debris rides the spiral the field draws, sinking as it nears the eye.

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Undertow as Settings};
use crate::vfx::caustics::{CausticShape, CausticSource, Caustics, CausticsOptions, CausticsParams};
use crate::vfx::liquid_surface::{LiquidMode, LiquidOptions, LiquidParams, LiquidSurface};
use crate::vfx::swarm::{LeadPath, Silhouette, Swarm, SwarmOptions, SwarmParams};

const TAU: f32 = std::f32::consts::TAU;

/// The most bits of debris in the flock (`debrisCount` is held to it).
const MAX_DEBRIS: usize = 320;

/// The vortex's velocity at a radius: inward (negative) and around, metres a second.
struct Flow {
    radial: f32,
    tangential: f32,
    speed: f32,
}

pub struct Undertow {
    debris: Swarm,
    net: Caustics,
    surface: LiquidSurface,
    spume: ParticleId,
    mist: ParticleId,
    grit: ParticleId,
    spume_emitter: RateEmitter,
    mist_emitter: RateEmitter,
    grit_emitter: RateEmitter,
    ripple_emitter: RateEmitter,
    rim_emitter: RateEmitter,
    /// Rolled for each cast so no two pools open the same way.
    seed: f32,
    /// Debris drawn last frame.
    live: usize,
}

impl Undertow {
    fn impact_len(s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.pull_time * g.lifetime).max(0.05)
    }

    fn fade_len(s: &Settings) -> f32 {
        s.close_time.max(0.05)
    }

    /// The free vortex at radius `r`, held flat inside the core.
    fn flow_at(s: &Settings, radius: f32) -> Flow {
        let r = radius.max(s.core_radius.max(0.01));
        let radial = -s.drain / r;
        let tangential = s.swirl / r;
        Flow { radial, tangential, speed: radial.hypot(tangential) }
    }

    /// The vortex's velocity at a world point, scaled by how far it has spun up.
    fn flow_vector_at(s: &Settings, c: &CastCtx, g: &SpellbookSettings, point: Vec3, centre: Vec3) -> Vec3 {
        let mut dx = point.x - centre.x;
        let mut dz = point.z - centre.z;
        let r = dx.hypot(dz);
        if r < 1e-4 {
            dx = 1.0;
            dz = 0.0;
        } else {
            dx /= r;
            dz /= r;
        }
        let f = Self::flow_at(s, r);
        let k = Self::spin(s, c, g);
        Vec3::new((dx * f.radial - dz * f.tangential) * k, 0.0, (dz * f.radial + dx * f.tangential) * k)
    }

    /// Seconds since the vortex began to turn (it turns from the impact on).
    fn vortex_clock(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        match c.phase {
            CastPhase::Travel => 0.0,
            CastPhase::Impact => c.impact_time,
            _ => Self::impact_len(s, g) + c.fade_time,
        }
    }

    /// 0..1 how far the vortex has spun up.
    fn spin(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        let ramp = s.spin_up.max(1e-3) * Self::impact_len(s, g);
        saturate(Self::vortex_clock(s, c, g) / ramp)
    }

    /// The integral of `spin` over the vortex clock: how far a particle carried by the field
    /// has travelled in "full-speed seconds".
    fn flow_time(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        let t = Self::vortex_clock(s, c, g);
        let big_t = s.spin_up.max(1e-3) * Self::impact_len(s, g);
        if t < big_t { (t * t) / (2.0 * big_t) } else { t - big_t * 0.5 }
    }

    /// The pool's edge in metres now.
    fn rim_now(s: &Settings, c: &CastCtx) -> f32 {
        (s.zone_radius * Self::fill_now(s, c)).max(s.core_radius.max(0.01) * 1.5)
    }

    /// Seconds for a body released at the rim to reach the core.
    fn fall_time(s: &Settings, c: &CastCtx) -> f32 {
        let r0 = Self::rim_now(s, c);
        ((r0 * r0) / (2.0 * s.drain.max(1e-3))).max(0.05)
    }

    /// The radius of a body released at the rim `t` seconds ago (`r dr/dt = -drain`).
    fn radius_at(s: &Settings, c: &CastCtx, t: f32) -> f32 {
        let r0 = Self::rim_now(s, c);
        let core = s.core_radius.max(0.01);
        (r0 * r0 - 2.0 * s.drain.max(1e-3) * t).max(core * core).sqrt()
    }

    /// The angle it has turned through by then (a logarithmic spiral).
    fn angle_at(s: &Settings, c: &CastCtx, t: f32) -> f32 {
        let b = s.swirl / s.drain.max(1e-3);
        b * (Self::rim_now(s, c) / Self::radius_at(s, c, t)).ln()
    }

    /// 0..1 how far the pool has opened.
    fn open_now(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel {
            return saturate(c.u).powf(s.open_curve.max(0.05));
        }
        1.0
    }

    /// 0..1 through the closing.
    fn close_now(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate(c.fade_time / Self::fade_len(s))
    }

    fn fill_now(s: &Settings, c: &CastCtx) -> f32 {
        saturate(s.pool_fill * Self::open_now(s, c) * (1.0 - ease::in_quad(Self::close_now(s, c))))
    }

    /// The eye: it runs out to the target with the cast, then stays.
    fn eye_point(c: &CastCtx) -> Vec3 {
        c.point_at(if c.phase == CastPhase::Travel { c.u } else { 1.0 })
    }

    /// Reads the pool, the net and the debris from the settings and gives them to their
    /// modules. The pool is updated before the net, which reads the pool's numbers. `fade` is 1
    /// while the vortex turns, going to 0 as it closes.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let fill = Self::fill_now(s, c);
        let rim = Self::rim_now(s, c);
        let gate = Self::spin(s, c, g);

        let anchor = Self::eye_point(c).with_y(s.pool_height);
        self.surface.set_placement(anchor, c.direction, Vec3::Y);

        // The flow the foam is advected by, sampled at a fraction of the rim.
        let f = Self::flow_at(s, rim * s.flow_sample_at);
        let size = (s.zone_radius * 2.0).max(0.4);
        let liquid = LiquidParams {
            size_x: size,
            size_z: size,
            fill,
            round: s.pool_round,
            edge_soft: s.pool_edge,
            edge_noise: s.pool_ragged,
            edge_scale: s.pool_ragged_scale,
            seed: self.seed,
            opacity: s.pool_opacity * fade * g.opacity,
            contact_fade: s.contact_fade,
            crest_height: 0.0,

            wave_amp_a: s.swell_amp_a,
            wave_amp_b: s.swell_amp_b,
            wave_amp_c: s.swell_amp_c,
            wave_amp_d: s.swell_amp_d,
            wave_length_a: s.swell_length_a,
            wave_length_b: s.swell_length_b,
            wave_length_c: s.swell_length_c,
            wave_length_d: s.swell_length_d,
            wave_speed_a: s.swell_speed_a,
            wave_speed_b: s.swell_speed_b,
            wave_speed_c: s.swell_speed_c,
            wave_speed_d: s.swell_speed_d,
            wave_angle_a: s.swell_angle_a,
            wave_angle_b: s.swell_angle_b,
            wave_angle_c: s.swell_angle_c,
            wave_angle_d: s.swell_angle_d,
            steepness: s.steepness,

            chop: s.chop * g.noise_strength,
            chop_scale: s.chop_scale * g.noise_frequency,
            chop_speed: s.chop_speed * g.noise_speed,
            detail: s.detail * g.noise_strength,
            detail_scale: s.detail_scale * g.noise_frequency,
            detail_speed: s.detail_speed * g.noise_speed,

            ripple_amp: s.ripple_amp,
            ripple_speed: s.ripple_speed,
            ripple_length: s.ripple_length,
            ripple_width: s.ripple_width,
            ripple_decay: s.ripple_decay,
            ripple_spread: s.ripple_spread,

            flow_angle: (-f.tangential).atan2(f.radial),
            flow_speed: f.speed * gate,
            flow_radial: f.radial * gate,
            flow_radial_fall: s.radial_fall,
            flow_eddy: f.tangential.abs() * s.eddy_share * gate,
            flow_eddy_scale: g.noise_frequency / rim.max(0.2),
            flow_eddy_speed: (f.tangential.abs() / (rim * s.flow_sample_at).max(0.05) / TAU) * gate * g.noise_speed,
            // A pool has no slope to run down; the vortex is the flow.
            flow_gravity: 0.0,

            foam: s.foam * gate,
            foam_scale: s.foam_scale * g.noise_frequency,
            foam_sharp: s.foam_sharp,
            foam_crest: s.foam_crest,
            foam_speed: s.foam_speed,
            // The froth's speed gate (these are the crust's numbers too; the crust is off).
            crust_form: s.foam_gate_low,
            crust_break: s.foam_gate_high.max(s.foam_gate_low + 0.01),
            // Not gated by `crust`: water is not lit from inside.
            melt_glow: 0.0,
            seam_glow: 0.0,

            pool_depth: s.pool_depth,
            depth_tint: s.depth_tint,
            translucency: s.translucency,
            ambient: s.ambient,
            specular: s.specular,
            shininess: s.shininess,
            fresnel: s.fresnel * g.fresnel,
            env_intensity: s.env_intensity,
            sky_intensity: s.sky_intensity,
            glow: s.glow * g.glow,
            normal_eps: s.normal_eps,
            color_deep: s.color_deep,
            color_shallow: s.color_shallow,
            color_foam: s.color_foam,
            color_spec: s.color_spec,
            color_sky: s.color_sky,
            ..default()
        };
        self.surface.set_visible(fx, liquid.opacity > 0.002 && fill > 0.002);
        self.surface.update(fx, c.age, &liquid);

        // The net, centred on the pool in the pool's own frame.
        self.net.bind_source(self.surface.uniforms(), None);
        self.net.set_visible(fx, fade > 0.002 && fill > 0.002);
        self.net.update(
            fx,
            &CausticsParams {
                centre: Some(anchor.with_y(0.0)),
                yaw: (-c.direction.z).atan2(c.direction.x),
                height: s.net_height,
                radius: (rim * s.net_reach).max(0.2),
                fade,
                depth: (s.pool_height + s.net_depth_bias).max(0.0),
                ior: s.net_ior,
                dispersion: s.net_dispersion,
                sample_step: s.net_step,
                absorb: s.net_absorb,
                fold_floor: s.net_fold_floor,
                threshold: s.net_threshold,
                gain: s.net_gain,
                sharpness: s.net_sharp,
                rolloff: s.net_rolloff,
                penumbra: s.net_penumbra,
                wash: s.net_wash,
                fringe_at: s.net_fringe_at,
                emissive: s.net_emissive,
                opacity: s.net_opacity,
                depth_fade: s.net_depth_fade,
                additive: true,
                color_net: s.color_net,
                color_fringe: s.color_fringe,
                color_wash: s.color_wash,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: g.opacity,
                ..default()
            },
        );

        // The debris: one body's trip from the rim to the core, looped every `fall_time`; the
        // flock's lattice spreads it along the spiral.
        let fall = Self::fall_time(s, c);
        let phase = Self::flow_time(s, c, g) % fall;
        let along = saturate(phase / fall);
        let radius = Self::radius_at(s, c, phase);
        let angle = Self::angle_at(s, c, phase);
        let omega = Self::flow_at(s, radius).tangential / radius.max(0.01);
        self.debris.set_basis(c.origin, c.direction, c.side, c.length.max(0.2));
        self.debris.set_colors(s.color_debris_a, s.color_debris_b, s.color_debris_c, Some(s.color_debris_d));
        self.debris.update(
            fx,
            c.age,
            &SwarmParams {
                count: (s.debris_count * g.particle_count).round().min(MAX_DEBRIS as f32),
                lead_mode: LeadPath::Orbit,
                // One turn per unit of `lead_s`, so `lead_s` is the angle in turns.
                orbit_turns: 1.0,
                lead_s: angle / TAU,
                lead_rate: (omega / TAU) * gate,
                orbit_radius: radius,
                end_height: s.pool_height,
                orbit_height: -lerp(s.debris_sink_rim, s.debris_sink_core, saturate(1.0 - radius / rim.max(0.05))),
                hand_forward: 0.0,
                hand_side: 0.0,
                hand_height: s.pool_height,
                lead_rise: 0.0,
                lattice_x: s.debris_lattice_x,
                lattice_y: s.debris_lattice_y,
                lattice_z: s.debris_lattice_z,
                spacing_side: s.debris_spacing_side,
                spacing_up: s.debris_spacing_up,
                lag: s.debris_lag,
                jitter: s.debris_jitter * g.randomness,
                churn: s.debris_churn,
                breathe: s.debris_breathe,
                breathe_rate: s.debris_breathe_rate,
                wander: s.debris_wander * g.noise_strength,
                wander_scale: s.debris_wander_scale * g.noise_frequency,
                wander_speed: s.debris_wander_speed * g.noise_speed,
                gather: s.debris_gather,
                size: s.debris_size * g.particle_size,
                aspect: s.debris_aspect,
                size_jitter: s.debris_size_jitter * g.randomness,
                billboard: s.debris_billboard,
                bank: s.debris_bank,
                bank_max: s.debris_bank_max,
                dihedral: 0.0,
                flap_rate: 0.0,
                curl: s.debris_curl,
                edge_stretch: s.debris_edge_stretch,
                edge_gain: s.debris_edge_gain,
                reveal: saturate(along / s.debris_fade_in.max(0.01)) * (1.0 - saturate((along - (1.0 - s.debris_fade_out)) / s.debris_fade_out.max(0.01))) * fade * gate,
                reveal_spread: s.debris_reveal_spread,
                silhouette: Silhouette::Droplet,
                lit: s.debris_lit,
                tint: s.debris_tint,
                tint_jitter: s.debris_tint_jitter,
                tint_along: s.debris_tint_along,
                opacity: s.debris_opacity * g.opacity,
                glow: s.debris_glow * g.glow,
                soft_fade: s.debris_soft_fade,
                ..default()
            },
        );
        self.live = self.debris.count();

        let spume = fx.particles.sys(self.spume);
        spume.set_gradient(s.color_spume_a, s.color_spume_b, s.color_spume_c, Some(s.color_spume_d));
        spume.u.gravity = Vec3::new(0.0, s.spume_gravity, 0.0);
        spume.u.size_scale = s.spume_size * g.particle_size * 7.0;
        spume.u.life_scale = s.spume_lifetime * 0.5 * g.particle_lifetime;
        spume.u.speed_scale = g.particle_speed;
        spume.u.opacity = g.opacity;
        spume.u.glow = 0.45 * g.glow;
        spume.u.turbulence = 0.25 * g.turbulence;

        let mist = fx.particles.sys(self.mist);
        mist.set_gradient(s.color_mist_a, s.color_mist_b, s.color_mist_c, Some(s.color_mist_d));
        mist.u.gravity = Vec3::new(0.0, s.mist_rise, 0.0);
        mist.u.size_scale = s.mist_size * g.particle_size;
        mist.u.life_scale = s.mist_lifetime * 0.5 * g.particle_lifetime;
        mist.u.speed_scale = s.mist_speed * g.particle_speed;
        mist.u.opacity = s.mist_opacity * g.opacity;
        mist.u.turbulence = s.mist_turbulence * g.turbulence;

        let grit = fx.particles.sys(self.grit);
        grit.set_gradient(s.color_grit_a, s.color_grit_b, s.color_grit_c, Some(s.color_grit_d));
        grit.u.gravity = Vec3::new(0.0, s.grit_gravity, 0.0);
        grit.u.size_scale = s.grit_size * g.particle_size * 7.0;
        grit.u.life_scale = s.grit_lifetime * 0.5 * g.particle_lifetime;
        grit.u.speed_scale = g.particle_speed;
        grit.u.opacity = g.opacity;
    }

    /// Spume thrown off the rim and carried by the flow, grit dragged along the bottom, mist
    /// over the eye, ripples where the debris is and foam marks round the rim. `scale` thins
    /// them out while the pool opens and closes.
    fn vortex_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let rim = Self::rim_now(s, c);
        let centre = Self::eye_point(c).with_y(s.pool_height);

        let mut spume_count = (self.spume_emitter.tick(dt, s.spume_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if spume_count > 0 {
            let batches = spume_count.min(4);
            let per = spume_count.div_ceil(batches);
            while spume_count > 0 {
                let a = fx.rand() * TAU;
                let r = rim * s.spume_at * fx.rand_range(0.85, 1.05);
                let position = Vec3::new(centre.x + a.cos() * r, s.pool_height + 0.05, centre.z + a.sin() * r);
                let vel = Self::flow_vector_at(s, c, g, position, centre);
                let carried = vel.length();
                fx.emit(
                    self.spume,
                    per.min(spume_count),
                    Emit {
                        position,
                        radius: 0.25,
                        direction: Some(vel.with_y(carried * 0.25 + 0.4).normalize()),
                        speed: carried + s.spume_speed,
                        speed_variance: 0.6,
                        spread: 0.35,
                        size: 0.1,
                        size_variance: 0.7,
                        life: s.spume_lifetime,
                        life_variance: 0.5,
                        spin: 0.0,
                        ..default()
                    },
                );
                spume_count = spume_count.saturating_sub(per);
            }
        }

        let grit_count = (self.grit_emitter.tick(dt, s.grit_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if grit_count > 0 {
            let a = fx.rand() * TAU;
            let r = lerp(s.core_radius, rim, fx.rand());
            let position = Vec3::new(centre.x + a.cos() * r, s.pool_height - s.debris_sink_rim, centre.z + a.sin() * r);
            let vel = Self::flow_vector_at(s, c, g, position, centre);
            let carried = vel.length();
            fx.emit(
                self.grit,
                grit_count,
                Emit {
                    position,
                    radius: 0.3,
                    direction: Some(vel.with_y(-0.15).normalize()),
                    speed: carried + s.grit_speed,
                    speed_variance: 0.5,
                    spread: 0.3,
                    size: 0.08,
                    size_variance: 0.7,
                    life: s.grit_lifetime,
                    life_variance: 0.5,
                    spin: 5.0,
                    ..default()
                },
            );
        }

        let mist_count = (self.mist_emitter.tick(dt, s.mist_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mist_count > 0 {
            let position = Self::eye_point(c).with_y(s.pool_height + 0.1);
            fx.emit(
                self.mist,
                mist_count,
                Emit { position, radius: rim * 0.45, direction: Some(Vec3::Y), speed: s.mist_speed, speed_variance: 0.7, spread: 1.0, size: 0.7, size_variance: 0.5, life: s.mist_lifetime, life_variance: 0.4, spin: 0.3, ..default() },
            );
        }

        // The water rings where the debris is: the net has bound the same packets.
        let packets = self.ripple_emitter.tick(dt, s.ripple_rate * scale, g);
        if packets > 0 {
            let lead = self.debris.lead_point();
            for _ in 0..packets {
                let strength = fx.rand_range(0.5, 1.1);
                self.surface.ripple_at_world(lead, strength, Some(c.age));
            }
        }

        // Foam left round the rim.
        let marks = self.rim_emitter.tick(dt, s.rim_rate * scale, g);
        for _ in 0..marks {
            let a = fx.rand() * TAU;
            let r = rim * fx.rand_range(0.9, 1.12);
            let pos = Vec3::new(centre.x + a.cos() * r, 0.0, centre.z + a.sin() * r);
            let radius = s.rim_radius * fx.rand_range(0.7, 1.3);
            fx.decal(DecalType::Foam, pos, DecalOptions { radius, life: s.rim_life, intensity: s.rim_intensity, color_a: Some(s.color_rim_a), color_b: Some(s.color_rim_b), height: 0.012, ..default() });
        }
    }
}

impl Ability for Undertow {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // The debris: a wet chip is a dark body, not a spark.
        let debris = Swarm::new(fx, SwarmOptions { capacity: MAX_DEBRIS, silhouette: Silhouette::Droplet, additive: false, render_order: 7.0, name: None });
        // The net: a DISC, sized off the rim.
        let net = Caustics::new(fx, CausticsOptions { source: CausticSource::Wave, shape: CausticShape::Disc, additive: true, depth_test: true, render_order: 6.0, name: Some("Undertow:net".into()), ..default() });
        let surface = LiquidSurface::new(fx, LiquidOptions { segments: 96, mode: LiquidMode::Pool, depth_write: true, double_side: true, render_order: 9.0, name: "Undertow:pool".into() });

        // Spume: the froth thrown off the rim.
        let spume = fx.particles.get("undertow.spume", ParticleOptions { capacity: 1600, shape: ParticleShape::Soft, additive: false, lit: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(spume).u;
        u.drag = 1.1;
        u.end_size = 0.55;
        u.size_in = 0.03;
        u.fade_in = 0.05;
        u.fade_out = 0.5;

        // The haze over the eye.
        let mist = fx.particles.get("undertow.mist", ParticleOptions { capacity: 1100, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(mist).u;
        u.drag = 1.9;
        u.end_size = 2.5;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.35;

        // Grit: what the flow drags along the bottom.
        let grit = fx.particles.get("undertow.grit", ParticleOptions { capacity: 1200, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(grit).u;
        u.drag = 0.9;
        u.end_size = 0.7;
        u.fade_out = 0.6;

        Undertow {
            debris,
            net,
            surface,
            spume,
            mist,
            grit,
            spume_emitter: RateEmitter::default(),
            mist_emitter: RateEmitter::default(),
            grit_emitter: RateEmitter::default(),
            ripple_emitter: RateEmitter::default(),
            rim_emitter: RateEmitter::default(),
            seed: 0.0,
            live: 0,
        }
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    /// The vortex turns.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        Self::impact_len(s, g)
    }

    /// Then the pool closes.
    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        Self::fade_len(s)
    }

    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.86 + 0.14 * (c.age * 2.1).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.spume_emitter.reset();
        self.mist_emitter.reset();
        self.grit_emitter.reset();
        self.ripple_emitter.reset();
        self.rim_emitter.reset();
        self.live = 0;

        self.surface.clear_ripples();
        self.net.reset(fx);

        self.seed = fx.rand() * 100.0;
        self.debris.roll(fx, Some(self.seed));

        self.sync(s, c, fx, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);
        c.position = Self::eye_point(c).with_y(s.pool_height + s.light_height);
        let scale = Self::open_now(s, c);
        self.vortex_fx(s, c, fx, dt, scale);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        // The water heaving up as the eye opens.
        fx.burst(
            BurstMode::Water,
            Self::eye_point(c).with_y(s.pool_height),
            BurstOptions {
                radius: s.burst_size * 0.25,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.6,
                intensity: s.burst_intensity,
                opacity: 0.85,
                fresnel: 1.5,
                displace: 0.7,
                squash: 0.5,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        let pos = Self::eye_point(c);
        fx.decal(DecalType::Shockwave, pos, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.55, width: 0.06, intensity: 0.9, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        fx.shake(s.open_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.open_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.4 * g.explosion_intensity;

        // Spume up out of the eye, grit down into it.
        let thrown = Emit { position: pos, radius: Self::rim_now(s, c) * 0.5, speed_variance: 0.8, size_variance: 0.8, life_variance: 0.6, ..default() };
        fx.emit(self.spume, (s.burst_spume * g.particle_count).round() as usize, Emit { direction: Some(Vec3::Y), speed: s.spume_speed * 3.5, spread: 0.9, size: 0.12, life: s.spume_lifetime * 1.4, spin: 0.0, ..thrown });
        fx.emit(self.grit, (s.burst_grit * g.particle_count).round() as usize, Emit { direction: Some(Vec3::NEG_Y), speed: s.grit_speed * 3.0, spread: 1.0, size: 0.09, life: s.grit_lifetime * 1.2, spin: 6.0, ..thrown });

        // A ring of packets round the eye.
        let packets = s.burst_ripples.round().max(0.0) as usize;
        for i in 0..packets {
            let a = (i as f32 / packets.max(1) as f32) * TAU;
            let r = fx.rand_range(0.25, 0.7);
            let strength = fx.rand_range(0.7, 1.2);
            self.surface.ripple(a.cos() * r, a.sin() * r, strength, Some(c.age));
        }
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // `t` runs 0..1 while the vortex turns, then 1..2 while the pool closes.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade);
        c.position = Self::eye_point(c).with_y(s.pool_height + s.light_height);
        self.vortex_fx(s, c, fx, dt, if t <= 1.0 { 1.0 } else { fade * 0.5 });
        if t <= 1.0 {
            fx.rumble(s.rumble * fx.g.camera_shake, dt);
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 0;
        self.surface.reset(fx);
        self.debris.reset(fx);
        self.net.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Undertow>("undertow");
}
