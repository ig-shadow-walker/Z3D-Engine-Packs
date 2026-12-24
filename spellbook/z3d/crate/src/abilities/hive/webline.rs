//! Web Line: a drag-line thrown down the lane, and an orb web spun across it (the reference's
//! `WeblineAbility`).
//!
//! Four beats: a drag-line of silk motes pays out from the caster's hand to the hub point; the
//! line bites, guy-lines snap out to floor anchors as catenaries and the disc spins (radials
//! from the hub outward, then the spiral from the rim inward, film filling in behind the
//! threads); the web shivers from the catch and then breathes; and it tears: the film goes
//! first and from the rim inward, the threads go slack, the guys let go and the disc sinks.
//!
//! The web is a `WebGraph`: strands plus the thin film between them. The film's alpha is a pure
//! grazing term, so panels appear and vanish as the view turns round them. A cast keeps one
//! number, `seed`, and which beats it has fired; every metre is read from the settings each
//! frame. The guys are one `FilamentPaths` role each (a role carries one pair of anchors), from
//! a real rim node of the web to the floor.

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Webline as Settings};
use crate::vfx::colony::{WebGraph, WebGraphOptions, WebGraphParams};
use crate::vfx::filament_paths::{FilamentLook, FilamentOptions, FilamentPaths, MAX_FILAMENT_ROLES};

/// Guy-lines the web can hang from: one role each, and four is the ceiling on roles.
const MAX_GUYS: usize = MAX_FILAMENT_ROLES;

/// The most rings and spokes the web is built for.
const MAX_RINGS: usize = 8;
const MAX_SPOKES: usize = 16;

pub struct Webline {
    /// The web: the strands and the membrane.
    web: WebGraph,
    /// What the web was last given, for reading its nodes back.
    web_params: WebGraphParams,
    /// The guy-lines.
    anchors: FilamentPaths,
    silk: ParticleId,
    dust: ParticleId,
    chaff: ParticleId,
    silk_emitter: RateEmitter,
    dust_emitter: RateEmitter,
    chaff_emitter: RateEmitter,
    /// Rolled every cast: two webs are not the same web.
    seed: f32,
    /// One-way: a beat can't fire twice.
    caught: bool,
    torn: bool,
    /// Metres of drag-line already paid out in motes.
    drag_distance: f32,
    live: usize,
    /// The light's breathing, from the settings.
    light_pulse: f32,
    light_pulse_speed: f32,
}

/// A beat's length in seconds, under the global lifetime.
fn span(seconds: f32, g: &SpellbookSettings) -> f32 {
    (seconds * g.lifetime).max(0.01)
}

/// Where the drag-line leaves the caster.
fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
    (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
}

/// The hub: held `hub_short` metres this side of the aim point, so the web stands in the lane.
fn hub_point(s: &Settings, c: &CastCtx) -> Vec3 {
    (c.point_at(1.0) + c.direction * -s.hub_short).with_y(s.hub_height)
}

/// A point on the drag-line at `t` along it, 0..1.
fn drag_point(s: &Settings, c: &CastCtx, t: f32) -> Vec3 {
    let t = saturate(t);
    (c.origin + c.direction * lerp(s.hand_forward, c.length - s.hub_short, t) + c.side * (s.hand_side * (1.0 - t))).with_y(lerp(s.hand_height, s.hub_height, t))
}

/// The web's plane normal: the cast direction, tipped back by `lean`, so a band of panels
/// flares from the first frame.
fn web_normal(s: &Settings, c: &CastCtx) -> Vec3 {
    (c.direction * s.lean.cos()).with_y(s.lean.sin())
}

/// Seconds since the drag-line bit: zero while it is still in the air.
fn since_catch(c: &CastCtx) -> f32 {
    if c.phase == CastPhase::Travel { 0.0 } else { c.impact_time + c.fade_time }
}

/// 0..1: how much of the web has been spun.
fn grow(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
    saturate(since_catch(c) / span(s.spin_time, g))
}

/// Live rings and spokes, held as `WebGraph` holds them.
fn ring_count(s: &Settings) -> usize {
    (s.rings.round().max(1.0) as usize).clamp(1, MAX_RINGS)
}

fn spoke_count(s: &Settings) -> usize {
    (s.spokes.round().max(3.0) as usize).clamp(3, MAX_SPOKES)
}

impl Webline {
    /// 0..1: the shiver after the catch, dying away on `snap_decay`.
    fn shiver(&self, s: &Settings, c: &CastCtx) -> f32 {
        if !self.caught {
            return 0.0;
        }
        (-since_catch(c) * s.snap_decay.max(0.01)).exp()
    }

    /// A node of the web picked by dice: the silk comes off the threads and the dust falls out
    /// of the panels.
    fn random_node(&self, s: &Settings, fx: &mut Fx) -> Vec3 {
        let ring = (fx.rand() * ring_count(s) as f32).floor();
        let spoke = (fx.rand() * spoke_count(s) as f32).floor();
        self.web.node_point(ring, spoke, &self.web_params)
    }

    /// The web, its guys and the three particle systems from the settings: every frame, drawn
    /// yet or not. `fade`: 1 while the web hangs, down to 0 as it comes down. `tear`: 0..1, how
    /// far through letting go it is.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, tear: f32) {
        let g = fx.g;
        let grow = grow(s, c, &g);
        let shiver = self.shiver(s, c);
        // The film is gone by `tear_film` of the way through the tear, well before the threads
        // are: a web loses its sheets first and hangs on as a frame.
        let film_gone = saturate(tear / s.tear_film.max(0.01));

        let hub = hub_point(s, c);
        let normal = web_normal(s, c);

        self.web_params = WebGraphParams {
            // The graph.
            rings: s.rings,
            spokes: s.spokes,
            radius: s.radius,
            squash: s.squash,
            ring_curve: s.ring_curve,
            ring_jitter: s.ring_jitter * g.randomness,
            spoke_jitter: s.spoke_jitter * g.randomness,
            twist: s.twist,
            // The disc sinks as it lets go: the rim comes down and the hub doesn't.
            droop: s.droop + s.tear_droop * tear,
            depth: s.depth,

            // The strands.
            slack: s.slack + s.tear_slack * tear,
            // One number carries both the breeze and the catch: the shiver is a wider, faster
            // version of the same standing wave.
            sway: (s.sway + s.snap_sway * shiver) * g.turbulence,
            sway_rate: lerp(s.sway_rate, s.snap_rate, shiver),
            strand_width: s.strand_width,
            width_jitter: s.width_jitter * g.randomness,
            chord_width: s.chord_width,
            strand_opacity: s.strand_opacity * fade * g.opacity,
            strand_glow: s.strand_glow * g.glow,
            silk_power: s.silk_power,
            silk_gain: s.silk_gain,
            core_bias: s.core_bias,
            strand_color: s.color_strand,
            silk_color: s.color_silk,

            // The membrane.
            dish: s.dish,
            graze_power: s.graze_power,
            film_opacity: s.film_opacity * fade * g.opacity,
            film_bands: s.film_bands,
            film_shift: s.film_shift,
            film_sheen: s.film_sheen,
            film_sheen_power: s.film_sheen_power,
            film_fill: s.film_fill * (1.0 - film_gone),
            tear_bias: s.tear_bias,
            // The shiver flexes the whole sheet at once, so it flashes at once.
            film_glow: s.film_glow * g.glow * (1.0 + s.snap_flash * shiver),
            film_a: s.color_film_a,
            film_b: s.color_film_b,
            film_c: s.color_film_c,
            film_d: s.color_film_d,

            // The spinning.
            grow,
            grow_feather: s.grow_feather,
            order_scatter: s.order_scatter,
            ..default()
        };

        self.web.set_placement(hub, normal, Some(Vec3::Y));
        self.web.update(fx, c.age, &self.web_params);

        self.sync_guys(s, c, fx, hub, fade, tear, grow);
        self.sync_particles(s, fx);

        self.live = self.web.count() + self.anchors.live_count();
        self.light_pulse = s.light_pulse;
        self.light_pulse_speed = s.light_pulse_speed;
    }

    /// The guy-lines. The near end is a real rim node read back out of the web, so a guy stays
    /// attached through every setting that moves the rim. The far end is that node's own
    /// horizontal offset from the hub, pushed `guy_reach` further out and dropped to the floor,
    /// with alternate guys splayed fore and aft.
    #[allow(clippy::too_many_arguments)]
    fn sync_guys(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, hub: Vec3, fade: f32, tear: f32, grow: f32) {
        let g = fx.g;
        let count = (s.guys.round().max(0.0) as usize).min(MAX_GUYS);
        let threads = s.guy_threads.round().max(1.0);
        let rim = ring_count(s) - 1;
        let spokes = spoke_count(s);

        // The guys are the frame threads and a frame goes up first: drawn over the leading
        // `guy_lead` of the spin.
        let drawn = saturate(grow / s.guy_lead.max(0.05));

        for i in 0..MAX_GUYS {
            if i >= count {
                self.anchors.role(i).retire();
                continue;
            }

            let spoke = ((spokes as f32 * (i as f32 + 0.5)) / count as f32).round() as usize % spokes;
            let node = self.web.node_point(rim as f32, spoke as f32, &self.web_params);

            // Where it is pinned: the node's own horizontal reach from the hub decides how far
            // out, so a squashed web pins its anchors closer in.
            let mut anchor = Vec3::new(node.x - hub.x, 0.0, node.z - hub.z) * (1.0 + s.guy_reach) + node;
            // Alternate guys go fore and aft.
            let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
            anchor += c.direction * (s.guy_splay * sign);
            anchor.y = s.guy_floor;

            self.anchors
                .role(i)
                // Taut once the web is up, slack again as it lets go.
                .link(node, anchor, s.guy_slack, s.guy_curve, s.guy_swing * g.turbulence, s.guy_swing_speed, s.guy_taut * grow * (1.0 - tear), s.guy_spread)
                // Tapered at the rim end and square at the floor: a thread arriving at an anchor
                // doesn't fade out, it stops.
                .style(1.0, 1.0, s.guy_dim, 1.0)
                .ends(1.0, 0.0, 1.0, 0.0)
                .draw(drawn, 0.1, s.guy_floor, 0.0)
                .set_count(threads);
        }

        let look = FilamentLook {
            width: s.guy_width,
            glow_width: s.guy_glow_width,
            glow_opacity: s.guy_glow_opacity,
            jitter: s.guy_jitter,
            jitter_scale: s.guy_jitter_scale,
            octaves: s.guy_octaves,
            jitter_falloff: s.guy_jitter_falloff,
            crawl: s.guy_crawl,
            pinch: s.guy_pinch,
            restrike: s.guy_restrike,
            flicker: s.guy_flicker,
            flicker_speed: s.guy_flicker_speed,
            strand_flash: s.guy_strand_flash,
            core_sharp: s.guy_core_sharp,
            glow_falloff: s.guy_glow_falloff,
            soft_fade: s.guy_soft_fade,
            opacity: s.guy_opacity,
            glow: s.guy_glow,
            color_core: s.color_guy_core,
            color_inner: s.color_guy_inner,
            color_outer: s.color_guy_outer,
            color_halo: s.color_guy_halo,

            randomness: g.randomness,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            glow_scale: g.glow,
        };

        self.anchors.sync(fx, &look, fade, self.seed);
        self.anchors.set_visible(fx, count > 0 && drawn > 0.002 && fade > 0.002);
    }

    /// The three particle systems' colours and scales, every frame.
    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;
        let silk = fx.particles.sys(self.silk);
        silk.set_gradient(s.color_silk_a, s.color_silk_b, s.color_silk_c, Some(s.color_silk_d));
        silk.u.gravity = Vec3::new(0.0, s.silk_rise, 0.0);
        silk.u.size_scale = s.silk_size * g.particle_size * 7.0;
        silk.u.life_scale = s.silk_lifetime * 0.5 * g.particle_lifetime;
        silk.u.speed_scale = g.particle_speed;
        silk.u.opacity = g.opacity;
        silk.u.glow = 0.85 * g.glow;
        silk.u.turbulence = s.silk_turbulence * g.turbulence;

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = s.dust_speed * g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = 0.35 * g.turbulence;

        let chaff = fx.particles.sys(self.chaff);
        chaff.set_gradient(s.color_chaff_a, s.color_chaff_b, s.color_chaff_c, Some(s.color_chaff_d));
        chaff.u.gravity = Vec3::new(0.0, s.chaff_gravity, 0.0);
        chaff.u.size_scale = s.chaff_size * g.particle_size * 7.0;
        chaff.u.life_scale = s.chaff_lifetime * 0.5 * g.particle_lifetime;
        chaff.u.speed_scale = g.particle_speed;
        chaff.u.opacity = g.opacity;
    }

    /// A small puff of silk at the hand as the line leaves it.
    fn cast_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        fx.emit(self.silk, (18.0 * g.particle_count).round() as usize, Emit { position: hand_point(s, c), radius: 0.12, direction: Some(c.direction), speed: s.silk_speed * 4.0, speed_variance: 0.7, spread: 0.5, size: 0.1, size_variance: 0.6, life: s.silk_lifetime * 0.6, life_variance: 0.5, spin: 0.0, ..default() });
        c.light_boost = s.light_intensity * 0.25 * g.explosion_intensity;
    }

    /// Motes paid out per metre of drag-line travel, so the line arrives at the same density
    /// at five metres or at twenty.
    fn drag_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let step = 1.0 / s.drag_rate.max(0.05);
        while c.front - self.drag_distance >= step {
            self.drag_distance += step;
            let position = drag_point(s, c, saturate(self.drag_distance / c.length));
            fx.emit(self.silk, 2, Emit { position, radius: 0.06, direction: Some(Vec3::Y), speed: s.silk_speed * 0.4, speed_variance: 0.6, spread: 1.0, size: 0.05, size_variance: 0.6, life: s.silk_lifetime * 0.7, life_variance: 0.5, spin: 0.0, ..default() });
        }
    }

    /// What the standing web sheds, each from a real node of the graph. `scale`: 0..1, thinned
    /// as the web comes down. `tear`: 0..1, no fibre comes off a web that isn't tearing.
    fn web_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32, tear: f32) {
        let g = fx.g;

        let silk_count = (self.silk_emitter.tick(dt, s.silk_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if silk_count > 0 {
            let position = self.random_node(s, fx);
            fx.emit(self.silk, silk_count, Emit { position, radius: s.radius * 0.12, direction: Some(Vec3::Y), speed: s.silk_speed, speed_variance: 0.7, spread: 1.0, size: 0.05, size_variance: 0.6, life: s.silk_lifetime, life_variance: 0.5, spin: 0.0, ..default() });
        }

        let dust_count = (self.dust_emitter.tick(dt, s.dust_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if dust_count > 0 {
            let position = self.random_node(s, fx);
            // Down and slightly downrange: dirt letting go of a thread, not smoke.
            let direction = (c.direction * 0.2).with_y(-1.0).normalize();
            fx.emit(self.dust, dust_count, Emit { position, radius: s.radius * 0.25, direction: Some(direction), speed: s.dust_speed, speed_variance: 0.7, spread: 0.8, size: 0.7, size_variance: 0.5, life: s.dust_lifetime, life_variance: 0.4, spin: 0.25, ..default() });
        }

        let chaff_count = (self.chaff_emitter.tick(dt, s.chaff_rate * tear, g) as f32 * g.particle_count).round() as usize;
        if chaff_count > 0 {
            let position = self.random_node(s, fx);
            fx.emit(self.chaff, chaff_count, Emit { position, radius: s.radius * 0.3, direction: Some(Vec3::Y), speed: s.chaff_speed, speed_variance: 0.8, spread: 1.0, size: 0.09, size_variance: 0.7, life: s.chaff_lifetime, life_variance: 0.5, spin: 5.0, ..default() });
        }
    }

    /// The line bites: a puff of air, dust off the floor, and the shiver.
    fn catch_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let hub = hub_point(s, c);

        fx.burst(
            BurstMode::Air,
            hub,
            BurstOptions {
                radius: s.burst_size * 0.25,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.45,
                intensity: s.burst_intensity,
                opacity: 0.55,
                fresnel: 1.8,
                displace: 0.35,
                squash: 0.85,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        // On the floor under the hub, where the guys are about to be pinned.
        fx.decal(DecalType::DustRing, Vec3::new(hub.x, 0.0, hub.z), DecalOptions { radius: s.dust_ring_radius * g.explosion_intensity, life: s.dust_ring_life, intensity: s.dust_ring_intensity, color_a: Some(s.color_dust_ring_a), color_b: Some(s.color_dust_ring_b), ..default() });

        let direction = (c.direction * -0.3).with_y(0.6).normalize();
        fx.emit(self.silk, (30.0 * g.particle_count).round() as usize, Emit { position: hub, radius: 0.25, direction: Some(direction), speed: s.silk_speed * 3.0, speed_variance: 0.8, spread: 1.0, size: 0.08, size_variance: 0.7, life: s.silk_lifetime * 1.2, life_variance: 0.5, spin: 0.0, ..default() });

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_catch_flash, s.catch_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.7 * g.explosion_intensity;
    }

    /// The web lets go: one throw of fibre off the whole disc at once.
    fn tear_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let hub = hub_point(s, c);

        let chaff = Emit { position: hub, radius: s.radius * 0.75, direction: Some(Vec3::NEG_Y), speed: s.chaff_speed * 1.4, speed_variance: 0.85, spread: 1.0, size: 0.11, size_variance: 0.8, life: s.chaff_lifetime * 1.4, life_variance: 0.6, spin: 7.0, ..default() };
        fx.emit(self.chaff, (s.chaff_tear * g.particle_count).round() as usize, chaff.clone());
        fx.emit(self.dust, (28.0 * g.particle_count).round() as usize, Emit { radius: s.radius * 0.6, direction: Some(Vec3::NEG_Y), speed: s.dust_speed * 2.2, spread: 0.9, size: 0.9, life: s.dust_lifetime, spin: 0.4, ..chaff });
    }
}

impl Ability for Webline {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // Twelve samples: the sag on an outer chord is a real curve. Two film subdivisions: a
        // patch drawn as two flat triangles cuts across its own belly.
        let web = WebGraph::new(fx, WebGraphOptions { max_rings: MAX_RINGS, max_spokes: MAX_SPOKES, samples: 12, film_subdiv: 2, render_order: 11.0, ..default() });

        // The guy-lines: catenaries, which leave their anchors steeply, as a pinned thread does.
        let anchors = FilamentPaths::new(fx, FilamentOptions { samples: 48, capacity: MAX_GUYS * 4, render_order: 12.0 });

        // Silk: the drag-line on the way out, then loose fibre lifting off the finished web.
        let silk = fx.particles.get("webline.silk", ParticleOptions { capacity: 2200, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(silk).u;
        u.drag = 1.7;
        u.end_size = 0.2;
        u.size_in = 0.07;
        u.fade_in = 0.1;
        u.fade_out = 0.42;

        // Dust the web has already caught, shaken out of it: not additive, so it covers the
        // film behind it.
        let dust = fx.particles.get("webline.dust", ParticleOptions { capacity: 1400, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.1;
        u.end_size = 2.4;
        u.size_in = 0.16;
        u.fade_in = 0.22;
        u.fade_out = 0.3;

        // Torn fibre: a broken thread curls, and it is lit, not additive.
        let chaff = fx.particles.get("webline.chaff", ParticleOptions { capacity: 1200, shape: ParticleShape::Leaf, additive: false, lit: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(chaff).u;
        u.drag = 1.3;
        u.end_size = 0.7;
        u.fade_in = 0.06;
        u.fade_out = 0.5;

        Webline {
            web,
            web_params: WebGraphParams::default(),
            anchors,
            silk,
            dust,
            chaff,
            silk_emitter: RateEmitter::default(),
            dust_emitter: RateEmitter::default(),
            chaff_emitter: RateEmitter::default(),
            seed: 0.0,
            caught: false,
            torn: false,
            drag_distance: 0.0,
            live: 0,
            light_pulse: 0.0,
            light_pulse_speed: 0.0,
        }
    }

    /// The impact phase holds the spin and the hang.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        span(s.spin_time, g) + span(s.hold_time, g)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    /// Silk breathes: a slow cosine, the light moving across a surface that is barely there.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - saturate(self.light_pulse) * 0.5 * (1.0 - (c.age * self.light_pulse_speed).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.silk_emitter.reset();
        self.dust_emitter.reset();
        self.chaff_emitter.reset();

        self.caught = false;
        self.torn = false;
        self.drag_distance = 0.0;

        self.seed = fx.rand() * 100.0;
        self.web.roll(fx, Some(self.seed));

        self.sync(s, c, fx, 1.0, 0.0);
        self.cast_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0, 0.0);

        // The light rides the drag-line out to the hub.
        c.position = drag_point(s, c, c.u);

        self.drag_fx(s, c, fx);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.caught = true;
        self.catch_fx(s, c, fx);
        c.position = hub_point(s, c);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // `t` runs 0..1 through the spin and the hang, then 1..2 as it comes down.
        let tear = saturate(t - 1.0);
        // Cubic, so the last threads hang on and then go.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(tear) };

        if !self.torn && tear > 0.0 {
            self.torn = true;
            self.tear_fx(s, c, fx);
        }

        self.sync(s, c, fx, fade, tear);

        // The light sits at the hub and comes down with the disc.
        c.position = hub_point(s, c);
        c.position.y -= s.tear_droop * tear * 0.5;

        self.web_fx(s, c, fx, dt, fade, tear);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.caught = false;
        self.torn = false;
        self.drag_distance = 0.0;
        self.live = 0;
        self.web.reset(fx);
        self.anchors.clear(fx);
        self.anchors.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Webline>("webline");
}
