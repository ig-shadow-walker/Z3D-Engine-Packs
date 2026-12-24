//! Chain Arc: a discharge that hops down a scatter of nodes between the hand and the target. Each
//! node bursts, burns the floor under it and may earth through a spike as the front reaches it;
//! the last one grounds out in a shell, a ring and a crawl of current over the floor (the
//! reference's `ChainArcAbility`).

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, hash11, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Chainarc as Settings, SpellbookSettings};
use crate::vfx::arc_network::{ArcNetwork, ArcNetworkOptions, ArcNetworkParams};
use crate::vfx::filament_paths::{FilamentLook, FilamentOptions, FilamentPaths, MAX_CHAIN_NODES};

/// Nodes along one filament: a polyline has corners to resolve.
const SAMPLES: usize = 96;

/// Filaments across all three roles.
const CAPACITY: usize = 40;

/// Role slots on the shared strip. The chain first: the capacity is handed out in role order, so
/// it can't be starved by the crawl.
const ROLE_CHAIN: usize = 0;
const ROLE_SPIKE: usize = 1;
const ROLE_CRAWL: usize = 2;

pub struct Chainarc {
    /// The chain, and through `net.paths` the strip the spike and the crawl share with it.
    net: ArcNetwork,
    sparks: ParticleId,
    motes: ParticleId,
    smoke: ParticleId,
    debris: ParticleId,
    spark_emitter: RateEmitter,
    mote_emitter: RateEmitter,
    smoke_emitter: RateEmitter,
    seed: f32,
    /// The route the scatter was last rolled for.
    applied_route: f32,
    /// The node that last fired, and when: the spike hangs off it.
    earth_node: i32,
    earth_at: f32,
    /// When the chain grounded out; negative until it has.
    impact_at: f32,
    /// The settings' light flicker, for the light.
    light_flicker: f32,
    light_flicker_speed: f32,
}

impl Chainarc {
    /// Where the chain leaves the caster.
    fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
    }

    /// Where it grounds out.
    fn impact_point(s: &Settings, c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(s.end_height)
    }

    /// The node the front is at.
    fn front_point(&self) -> Vec3 {
        let i = (self.net.cursor.floor().max(0.0) as usize).min(self.net.node_count() - 1);
        self.net.node_point(i)
    }

    /// Seconds per hop: the cast's speed over the chain's hops, so a longer cast takes longer.
    fn hop_time(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        let segments = ((s.nodes.round().max(0.0) as usize).clamp(2, MAX_CHAIN_NODES) - 1).max(1) as f32;
        let speed = (s.speed * g.speed).max(0.01);
        ((c.length / segments / speed) * s.hop_stretch.max(0.05)).max(1e-4)
    }

    /// Whether node `i` earths, from the cast's seed: the same answer every frame.
    fn earths(&self, i: i32, s: &Settings) -> bool {
        if i < 0 {
            return false;
        }
        hash11(self.seed * 7.31 + i as f32 * 13.71) < saturate(s.earth_chance)
    }

    fn params(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> ArcNetworkParams {
        ArcNetworkParams {
            // The graph.
            nodes: s.nodes,
            filaments: s.filaments,
            scatter: s.scatter,
            lift: s.lift,
            along_jitter: s.along_jitter,
            sag: s.hop_sag,
            bow: s.hop_bow,
            floor_y: s.floor_y,

            // The clock.
            hop_time: Self::hop_time(s, c, g),
            hold: s.hold,
            overlap: s.overlap,
            tip: s.tip,

            // The chain's share of the look.
            kink: s.kink,
            chain_width: s.chain_width,
            dim: s.dim,
            ground_damp: s.ground_damp,

            // The ribbon, shared by all three roles.
            look: FilamentLook {
                width: s.width,
                glow_width: s.glow_width,
                glow_opacity: s.glow_opacity,
                jitter: s.jitter,
                jitter_scale: s.jitter_scale,
                octaves: s.octaves,
                jitter_falloff: s.jitter_falloff,
                crawl: s.crawl,
                pinch: s.pinch,
                restrike: s.restrike,
                flicker: s.flicker,
                flicker_speed: s.flicker_speed,
                strand_flash: s.strand_flash,
                core_sharp: s.core_sharp,
                glow_falloff: s.glow_falloff,
                soft_fade: s.soft_fade,
                opacity: s.opacity,
                glow: s.glow,
                color_core: s.color_core,
                color_inner: s.color_inner,
                color_outer: s.color_outer,
                color_halo: s.color_halo,
                randomness: g.randomness,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: g.opacity,
                glow_scale: g.glow,
            },
        }
    }

    /// One frame of the chain: the clock, the three roles and the look.
    fn step(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, fade: f32) {
        let g = fx.g;
        let p = Self::params(s, c, g);
        self.reroute(s);

        self.net.from = Self::hand_point(s, c);
        self.net.to = Self::impact_point(s, c);
        let count = (s.nodes.round().max(0.0) as usize).clamp(2, MAX_CHAIN_NODES);
        for index in self.net.update(fx, dt, &p, fade) {
            self.node_fired(s, c, fx, index, count);
        }

        self.sync_spike(s, c, fade);
        self.sync_crawl(s, c, fade);
        self.net.paths.sync(fx, &p.look, fade, self.seed);
    }

    /// Re-rolls the scatter when the route setting moves, mid-cast too.
    fn reroute(&mut self, s: &Settings) {
        let wanted = self.seed + s.route;
        if wanted == self.applied_route {
            return;
        }
        self.net.reseed(wanted);
        self.applied_route = wanted;
    }

    /// The spike earthing the node that last fired, if that node earths.
    fn sync_spike(&mut self, s: &Settings, c: &CastCtx, fade: f32) {
        if self.earth_node < 0 || !self.earths(self.earth_node, s) {
            self.net.paths.role(ROLE_SPIKE).retire();
            return;
        }

        let k = 1.0 - saturate((c.age - self.earth_at) / s.spike_life.max(0.02));
        if k <= 0.0 {
            self.net.paths.role(ROLE_SPIKE).retire();
            return;
        }

        let from = self.net.node_point((self.earth_node as usize).min(self.net.node_count() - 1));
        let to = Vec3::new(from.x, s.spike_floor.min(from.y - 0.05), from.z);

        self.net
            .paths
            .role(ROLE_SPIKE)
            .set_count(s.spike_strands.round().max(1.0))
            .line(from, to, s.spike_sag, s.spike_near, s.spike_spread, s.spike_curve, s.spike_twist, s.spike_twist_speed, s.spike_converge)
            .style(s.spike_kink, s.spike_width, s.spike_dim * k * fade, s.spike_ground_damp)
            .ends(0.0, 1.0, 0.0, 1.0)
            .draw(2.0, 0.12, s.spike_floor, s.spike_tip_glow);
    }

    /// The current crawling out over the floor from where the chain grounded.
    fn sync_crawl(&mut self, s: &Settings, c: &CastCtx, fade: f32) {
        if self.impact_at < 0.0 {
            self.net.paths.role(ROLE_CRAWL).retire();
            return;
        }

        let since = c.age - self.impact_at;
        let k = 1.0 - saturate(since / s.crawl_life.max(0.05));
        if k <= 0.0 || s.crawl_strands < 1.0 {
            self.net.paths.role(ROLE_CRAWL).retire();
            return;
        }

        let from = c.point_at(1.0).with_y(s.crawl_floor);
        let pole = from + Vec3::Y;
        let grow = saturate(since / s.crawl_grow.max(0.02));

        self.net
            .paths
            .role(ROLE_CRAWL)
            .set_count(s.crawl_strands.round())
            .meander(from, pole, s.crawl_inner, s.crawl_reach, s.crawl_curve, s.crawl_wander, s.crawl_arch, s.crawl_hug, s.crawl_spin)
            .style(s.crawl_kink, s.crawl_width, s.crawl_dim * k * fade, s.crawl_ground_damp)
            .ends(0.0, 1.0, 0.0, 1.0)
            .draw(grow + s.crawl_tip, s.crawl_tip, s.crawl_floor, s.crawl_tip_glow);
    }

    /// A node the front has just reached: the shell, the sparks, the burn under it and the light.
    fn node_fired(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, index: usize, count: usize) {
        let g = fx.g;
        let position = self.net.node_point(index);

        self.earth_node = index as i32;
        self.earth_at = c.age;

        // The shell of ionised air.
        fx.burst(
            BurstMode::Storm,
            position,
            BurstOptions {
                radius: s.node_burst_size * 0.2,
                end_radius: s.node_burst_size * g.explosion_intensity,
                life: 0.28,
                intensity: s.node_burst_intensity,
                opacity: 0.9,
                fresnel: 1.5,
                displace: 0.5,
                color_a: Some(s.color_node_a),
                color_b: Some(s.color_node_b),
                color_c: Some(s.color_node_c),
                ..default()
            },
        );

        // The spark spray, thrown along the heading of the next hop.
        fx.emit(
            self.sparks,
            (s.node_sparks * g.particle_count).round() as usize,
            Emit {
                position,
                radius: 0.14,
                direction: Some((c.direction * 0.4).with_y(0.6).normalize()),
                speed: s.spark_speed * 1.4,
                speed_variance: 0.85,
                spread: 0.95,
                size: 0.18,
                size_variance: 0.7,
                life: s.spark_lifetime,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            },
        );

        // The burn under this node, and only under this node.
        let under = Vec3::new(position.x, 0.0, position.z);

        let radius = s.node_arc_radius * fx.rand_range(0.7, 1.2);
        fx.decal(DecalType::Arc, under, DecalOptions { radius, life: s.node_arc_life, width: s.node_arc_branches, intensity: s.node_arc_intensity, color_a: Some(s.color_ember), color_b: Some(s.color_arc), ..default() });
        let radius = s.node_scorch_radius * fx.rand_range(0.7, 1.3);
        fx.decal(DecalType::Scorch, under, DecalOptions { radius, life: s.node_scorch_life, intensity: s.node_scorch_intensity, color_a: Some(s.color_scorch), color_b: Some(s.color_ember), height: 0.015, ..default() });

        // Chips off the floor beneath it.
        fx.emit(
            self.debris,
            (s.node_debris * g.particle_count).round() as usize,
            Emit { position: under, radius: s.node_scorch_radius * 1.6, direction: Some(Vec3::Y), speed: s.debris_speed, speed_variance: 0.75, spread: 0.8, size: 0.1, size_variance: 0.7, life: s.debris_lifetime, life_variance: 0.5, spin: 8.0, ..default() },
        );

        // The last node punches harder.
        let last = index + 1 >= count;
        c.light_boost = s.node_light_punch * if last { 1.6 } else { 1.0 } * g.explosion_intensity;
    }

    /// Sparks, motes and smoke shed along the part of the chain that's lit.
    fn chain_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let lit = (self.net.cursor.floor().max(0.0) as usize).min(self.net.node_count() - 1);

        let mut spark_count = (self.spark_emitter.tick(dt, s.spark_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if spark_count > 0 {
            let direction = (c.direction * 0.4).with_y(0.55).normalize();
            // Spread over the lit nodes, a few emits a frame.
            let batches = spark_count.min(lit + 1);
            let per = spark_count.div_ceil(batches.max(1));
            while spark_count > 0 {
                let node = (fx.rand() * (lit + 1) as f32).floor() as usize;
                let position = self.net.node_point(node);
                fx.emit(
                    self.sparks,
                    per.min(spark_count),
                    Emit { position, radius: s.scatter * 0.22 + 0.05, direction: Some(direction), speed: s.spark_speed, speed_variance: 0.85, spread: 1.0, size: 0.15, size_variance: 0.7, life: s.spark_lifetime, life_variance: 0.55, spin: 0.0, ..default() },
                );
                spark_count = spark_count.saturating_sub(per);
            }
        }

        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            let position = self.net.node_point((fx.rand() * (lit + 1) as f32).floor() as usize);
            fx.emit(
                self.motes,
                mote_count,
                Emit { position, radius: s.scatter * 0.35 + 0.2, direction: Some(Vec3::Y), speed: s.mote_speed, speed_variance: 0.8, spread: 1.0, size: 0.08, size_variance: 0.6, life: s.mote_lifetime, life_variance: 0.5, spin: 0.0, ..default() },
            );
        }

        let smoke_count = (self.smoke_emitter.tick(dt, s.smoke_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if smoke_count > 0 {
            let position = self.net.node_point((fx.rand() * (lit + 1) as f32).floor() as usize).with_y(0.15);
            fx.emit(
                self.smoke,
                smoke_count,
                Emit { position, radius: s.node_scorch_radius * 2.2, direction: Some(Vec3::Y), speed: s.smoke_speed, speed_variance: 0.7, spread: 0.9, size: 0.8, size_variance: 0.5, life: s.smoke_lifetime, life_variance: 0.4, spin: 0.4, ..default() },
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
        sparks.u.glow = s.glow * 0.6 * g.glow;
        sparks.u.stretch = s.spark_stretch;
        sparks.u.turbulence = 0.25 * g.turbulence;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = 0.9 * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let smoke = fx.particles.sys(self.smoke);
        smoke.set_gradient(s.color_smoke_a, s.color_smoke_b, s.color_smoke_c, Some(s.color_smoke_d));
        smoke.u.gravity = Vec3::new(0.0, s.smoke_rise, 0.0);
        smoke.u.size_scale = s.smoke_size * g.particle_size;
        smoke.u.life_scale = s.smoke_lifetime * 0.5 * g.particle_lifetime;
        smoke.u.speed_scale = s.smoke_speed * g.particle_speed;
        smoke.u.opacity = s.smoke_opacity * g.opacity;
        smoke.u.turbulence = 0.35 * g.turbulence;

        let debris = fx.particles.sys(self.debris);
        debris.set_gradient(s.color_debris_a, s.color_debris_b, s.color_debris_c, Some(s.color_debris_d));
        debris.u.gravity = Vec3::new(0.0, s.debris_gravity, 0.0);
        debris.u.size_scale = s.debris_size * g.particle_size * 7.0;
        debris.u.life_scale = s.debris_lifetime * 0.5 * g.particle_lifetime;
        debris.u.speed_scale = g.particle_speed;
        debris.u.opacity = g.opacity;
    }
}

impl Ability for Chainarc {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // One strip, three roles: the chain, the earthing spike and the floor crawl.
        let paths = FilamentPaths::new(fx, FilamentOptions { samples: SAMPLES, capacity: CAPACITY, render_order: 11.0 });
        let net = ArcNetwork::new(fx, ArcNetworkOptions { paths: Some(paths), role: ROLE_CHAIN, ..default() });

        // Sparks off the nodes and the lit chain.
        let sparks = fx.particles.get("chainarc.sparks", ParticleOptions { capacity: 3200, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.4;
        u.end_size = 0.25;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.45;

        // Charged motes hanging in the air it passed through.
        let motes = fx.particles.get("chainarc.motes", ParticleOptions { capacity: 2000, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.6;
        u.end_size = 0.15;
        u.size_in = 0.06;
        u.fade_in = 0.08;
        u.fade_out = 0.4;

        // Smoke off the burns.
        let smoke = fx.particles.get("chainarc.smoke", ParticleOptions { capacity: 1200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 1.8;
        u.end_size = 3.0;
        u.size_in = 0.12;
        u.fade_in = 0.16;
        u.fade_out = 0.3;

        // Chips off the floor.
        let debris = fx.particles.get("chainarc.debris", ParticleOptions { capacity: 1200, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(debris).u;
        u.drag = 0.25;
        u.end_size = 0.8;
        u.fade_out = 0.7;

        Chainarc {
            net,
            sparks,
            motes,
            smoke,
            debris,
            spark_emitter: RateEmitter::default(),
            mote_emitter: RateEmitter::default(),
            smoke_emitter: RateEmitter::default(),
            seed: 0.0,
            applied_route: f32::NAN,
            earth_node: -1,
            earth_at: -1.0,
            impact_at: -1.0,
            light_flicker: 0.0,
            light_flicker_speed: 1.0,
        }
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    fn instance_count(&self) -> usize {
        self.net.paths.live_count()
    }

    /// A stepped flicker: the light snaps between levels as the chain restrikes.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        let step = (c.age * self.light_flicker_speed.max(1.0)).floor();
        let noise = ((step * 127.1).sin() * 43758.5453).abs() % 1.0;
        1.0 - saturate(self.light_flicker) * noise
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.spark_emitter.reset();
        self.mote_emitter.reset();
        self.smoke_emitter.reset();

        self.seed = fx.rand() * 100.0;
        self.applied_route = f32::NAN;
        self.earth_node = -1;
        self.earth_at = -1.0;
        self.impact_at = -1.0;
        self.light_flicker = s.light_flicker;
        self.light_flicker_speed = s.light_flicker_speed;

        self.net.reset(self.seed);
        self.sync_particles(s, fx);
        self.step(s, c, fx, 0.0, 1.0);
        c.position = self.front_point();

        fx.flash(s.color_cast_flash, s.cast_flash * fx.g.explosion_intensity);
    }

    /// The front is the chain's clock, not metres a second: the cast arrives when the last node
    /// lights.
    fn advance(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) -> bool {
        self.step(s, c, fx, dt, 1.0);
        let previous = c.u;
        c.u = self.net.progress();
        c.front = c.u * c.length;
        c.position = self.front_point();
        c.u >= 1.0 && previous < 1.0
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.light_flicker = s.light_flicker;
        self.light_flicker_speed = s.light_flicker_speed;
        self.sync_particles(s, fx);
        self.chain_fx(s, c, fx, dt, 1.0);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        self.impact_at = c.age;
        let target = Self::impact_point(s, c);
        let ground = c.point_at(1.0);

        // The shell at the last node.
        fx.burst(
            BurstMode::Storm,
            target,
            BurstOptions {
                radius: s.burst_size * 0.2,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.7,
                intensity: s.burst_intensity,
                opacity: 0.9,
                fresnel: 1.6,
                displace: 0.6,
                squash: 0.8,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        // The ring that snaps outward across the floor.
        fx.decal(DecalType::Shockwave, ground, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.6, width: 0.05, intensity: 1.0, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        // A wide burn where it grounded out: the node burn, scaled up.
        fx.decal(DecalType::Arc, ground, DecalOptions { radius: s.node_arc_radius * 2.4, life: s.node_arc_life * 1.6, width: s.node_arc_branches, intensity: s.node_arc_intensity, color_a: Some(s.color_ember), color_b: Some(s.color_arc), ..default() });
        fx.decal(
            DecalType::Scorch,
            ground,
            DecalOptions { radius: s.node_scorch_radius * 2.6, life: s.node_scorch_life * 1.4, intensity: s.node_scorch_intensity * 1.3, color_a: Some(s.color_scorch), color_b: Some(s.color_ember), height: 0.015, ..default() },
        );

        // Sparks and chips blown out of the strike.
        fx.emit(
            self.sparks,
            (s.burst_sparks * g.particle_count).round() as usize,
            Emit {
                position: target,
                radius: 0.3,
                direction: Some((c.direction * 0.5).with_y(0.7).normalize()),
                speed: s.spark_speed * 2.2,
                speed_variance: 0.85,
                spread: 1.0,
                size: 0.22,
                size_variance: 0.8,
                life: s.spark_lifetime * 1.5,
                life_variance: 0.6,
                spin: 0.0,
                ..default()
            },
        );

        let chips = Emit {
            position: ground,
            radius: s.node_scorch_radius * 2.0,
            direction: Some(Vec3::Y),
            speed: s.debris_speed * 1.8,
            speed_variance: 0.85,
            spread: 0.85,
            size: 0.14,
            size_variance: 0.8,
            life: s.debris_lifetime * 1.3,
            life_variance: 0.6,
            spin: 10.0,
            ..default()
        };
        fx.emit(self.debris, (s.burst_debris * g.particle_count).round() as usize, chips);

        fx.emit(self.smoke, (40.0 * g.particle_count).round() as usize, Emit { speed: s.smoke_speed * 2.2, spread: 1.0, size: 1.5, life: s.smoke_lifetime * 1.3, spin: 0.5, ..chips });

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.light_flicker = s.light_flicker;
        self.light_flicker_speed = s.light_flicker_speed;

        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };
        self.step(s, c, fx, dt, fade);
        self.sync_particles(s, fx);
        c.position = self.front_point();
        self.chain_fx(s, c, fx, dt, fade * lerp(0.5, 0.25, saturate(t - 1.0)));
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.net.clear(fx);
        self.net.paths.role(ROLE_SPIKE).retire();
        self.net.paths.role(ROLE_CRAWL).retire();
        self.net.paths.clear(fx);
        self.earth_node = -1;
        self.impact_at = -1.0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Chainarc>("chainarc");
}
