//! Glyphstorm: a blizzard of written cards thrown down the line (the reference's
//! `GlyphstormAbility`).
//!
//! The cards keep their own facing: `billboard` blends a card between its own frame and the
//! camera's, and at 0.22 the formation's churn rolls every card through its own edge-on angle
//! at its own moment, so the storm flickers. `edge_stretch` and `edge_gain` keep an edge-on card
//! a bright line and not a gap.
//!
//! Three beats: the cards gather at the hand and are written in (`gather`, `reveal`); the lead
//! runs down the line with the formation strung out behind it; through the impact the cards come
//! down, flatten and go out in a wave while a hex lattice charges across the floor under them.

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Glyphstorm as Settings, SpellbookSettings};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::swarm::{LeadPath, Silhouette, Swarm, SwarmOptions, SwarmParams};

/// The most cards: a little over the 13 x 8 x 4 lattice the spell ships with, so dragging
/// `cards` up finds the lattice's limit before this one.
const MAX_CARDS: usize = 384;

pub struct Glyphstorm {
    swarm: Swarm,
    burn: GroundField,
    ink: ParticleId,
    sparks: ParticleId,
    ink_emitter: RateEmitter,
    spark_emitter: RateEmitter,
    /// The cast's age when the lattice took (below 0: not yet).
    took_at: f32,
    /// The one thing a cast keeps.
    seed: f32,
    /// The light's factor this frame.
    shimmer: f32,
}

impl Glyphstorm {
    /// Where the cards are written out of.
    fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
    }

    /// Seconds the cards take to come down, on the phase's clock.
    fn settle_span(s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.settle_time * g.lifetime).max(0.02)
    }

    /// The flock. `lead`: 0..1 down the cast's line the lead has reached; `settle`: 0..1 through
    /// the landing.
    fn sync_swarm(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, lead: f32, settle: f32) {
        let g = fx.g;
        self.swarm.set_basis(c.origin, c.direction, c.side, c.length);
        self.swarm.set_colors(s.color_card_a, s.color_card_b, s.color_card_c, Some(s.color_card_d));

        let ease = ease::out_cubic(settle);
        let travelling = c.phase == CastPhase::Travel;
        let p = SwarmParams {
            count: s.cards.round().clamp(0.0, MAX_CARDS as f32),

            lead_mode: LeadPath::Line,
            lead_s: lead,
            // So the shader can rewind the lead by each rank's lag. Zero once the storm has
            // arrived: a standing lead with a live rate would keep stringing the formation out.
            lead_rate: if travelling { (s.speed * g.speed) / c.length.max(0.01) } else { 0.0 },
            lead_rise: s.lead_rise * (1.0 - ease),
            hand_forward: s.hand_forward,
            hand_side: s.hand_side,
            hand_height: s.hand_height,
            end_height: lerp(s.flight_height, s.settle_height, ease),

            lattice_x: s.lattice_x,
            lattice_y: s.lattice_y,
            lattice_z: s.lattice_z,
            spacing_side: s.spacing_side,
            // The formation flattens as it lands: the cards spread out across the floor.
            spacing_up: s.spacing_up * lerp(1.0, s.settle_spacing, ease),
            lag: s.lag,
            jitter: s.form_jitter * g.randomness,
            churn: s.churn * lerp(1.0, s.settle_churn, ease),
            breathe: s.breathe,
            breathe_rate: s.breathe_rate,
            wander: s.wander,
            wander_scale: s.wander_scale * g.noise_frequency,
            wander_speed: s.wander_speed * g.noise_speed,
            gather: lerp(lerp(s.gather_tight, s.gather_storm, saturate(lead / s.gather_ramp.max(1e-3))), s.settle_gather, ease),

            size: s.card_size,
            aspect: s.card_aspect,
            size_jitter: s.card_size_jitter * g.randomness,
            billboard: s.billboard,
            bank: s.bank,
            bank_max: s.bank_max,
            dihedral: s.dihedral,
            flap_rate: s.flap_rate,
            curl: s.curl,
            edge_stretch: s.edge_stretch,
            edge_gain: s.edge_gain,
            // Forward on the way out, backward on the way down: the wave that wrote the cards in
            // takes them away.
            reveal: if travelling { saturate(lead / s.reveal_ramp.max(1e-3)) } else { 1.0 - saturate((settle - 0.45) / 0.55) },
            reveal_spread: s.reveal_spread,

            silhouette: Silhouette::Card,
            glyph_weight: s.glyph_weight,
            glyph_strokes: s.glyph_strokes.round(),
            card_frame: s.card_frame,
            lit: s.card_lit,

            tint: s.tint,
            tint_jitter: s.tint_jitter,
            tint_along: s.tint_along,
            opacity: s.card_opacity * g.opacity * (1.0 - s.settle_dim * ease),
            glow: s.card_glow * g.glow,
            soft_fade: s.card_soft,
            ..default()
        };
        self.swarm.update(fx, c.age, &p);
    }

    /// The lattice. `grow`: 0..1 the charge crossing the footprint; `recede`: 0..1 the outside
    /// eaten back; `fade`: 0..1 over everything.
    fn sync_burn(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, grow: f32, recede: f32, fade: f32) {
        let g = fx.g;
        let p = GroundParams {
            centre: Some(c.point_at(1.0)),
            yaw: c.direction.x.atan2(c.direction.z),
            height: s.burn_height,
            radius: s.burn_radius.max(0.1),
            grow,
            recede,
            fade,
            seed: self.seed,
            edge: s.burn_edge,
            ragged: s.burn_ragged,
            ragged_scale: s.burn_ragged_scale,
            warp: s.burn_warp,
            relief: s.burn_relief,
            normal_step: s.burn_normal_step,
            ambient: s.burn_ambient,
            wrap: s.burn_wrap,
            specular: s.burn_specular,
            gloss: s.burn_gloss,
            parallax: s.burn_parallax,
            cell: s.burn_cell,
            cell_jitter: s.burn_cell_jitter,
            seam: s.burn_seam,
            thickness: s.burn_thickness,
            lift: s.burn_lift,
            depth: s.burn_depth,
            speed: s.burn_speed,
            additive: false,
            emissive: s.burn_emissive,
            opacity: s.burn_opacity,
            depth_fade: s.burn_depth_fade,
            color_base: s.color_burn_base,
            color_edge: s.color_burn_edge,
            color_glow: s.color_burn_glow,
            color_deep: s.color_burn_deep,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.burn.set_visible(fx, grow > 0.001 && fade > 0.001);
        self.burn.update(fx, &p);
    }

    /// The particles' colours and scales, every frame.
    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;
        let ink = fx.particles.sys(self.ink);
        ink.set_gradient(s.color_ink_a, s.color_ink_b, s.color_ink_c, Some(s.color_ink_d));
        ink.u.gravity = Vec3::new(0.0, s.ink_rise, 0.0);
        ink.u.size_scale = s.ink_size * g.particle_size * 7.0;
        ink.u.life_scale = s.ink_lifetime * 0.5 * g.particle_lifetime;
        ink.u.speed_scale = g.particle_speed;
        ink.u.opacity = g.opacity;
        ink.u.glow = 1.0 * g.glow;
        ink.u.turbulence = s.ink_turbulence * g.turbulence;

        let sparks = fx.particles.sys(self.sparks);
        sparks.set_gradient(s.color_spark_a, s.color_spark_b, s.color_spark_c, Some(s.color_spark_d));
        sparks.u.gravity = Vec3::new(0.0, s.spark_gravity, 0.0);
        sparks.u.size_scale = s.spark_size * g.particle_size * 7.0;
        sparks.u.life_scale = s.spark_lifetime * 0.5 * g.particle_lifetime;
        sparks.u.speed_scale = g.particle_speed;
        sparks.u.opacity = g.opacity;
        sparks.u.glow = 1.2 * g.glow;
        sparks.u.stretch = s.spark_stretch;
    }

    /// The knot of light the cards are written out of.
    fn muzzle_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = Self::hand_point(s, c);
        fx.burst(
            BurstMode::Air,
            position,
            BurstOptions {
                radius: s.muzzle_size * 0.25,
                end_radius: s.muzzle_size * g.explosion_intensity,
                life: 0.35,
                intensity: s.muzzle_intensity,
                opacity: 0.85,
                fresnel: 1.4,
                displace: 0.45,
                color_a: Some(s.color_muzzle_a),
                color_b: Some(s.color_muzzle_b),
                color_c: Some(s.color_muzzle_c),
                ..default()
            },
        );
        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.35 * g.explosion_intensity;
    }

    /// Ink shed by the storm, and sparks struck off the landing: each rate times its scale.
    fn storm_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, ink_scale: f32, spark_scale: f32) {
        let g = fx.g;
        let ink_count = (self.ink_emitter.tick(dt, s.ink_rate * ink_scale, g) as f32 * g.particle_count).round() as usize;
        if ink_count > 0 {
            // Off the lead, not the cast's line: the storm is strung out behind a point ahead of
            // most of it.
            let position = self.swarm.lead_point();
            let direction = (c.direction * -0.4).with_y(0.4).normalize();
            fx.emit(self.ink, ink_count, Emit { position, radius: s.spacing_side * s.lattice_x * 0.5, direction: Some(direction), speed: s.ink_speed, speed_variance: 0.85, spread: 1.0, size: 0.12, size_variance: 0.7, life: s.ink_lifetime, life_variance: 0.5, ..default() });
        }

        let spark_count = (self.spark_emitter.tick(dt, s.spark_rate * spark_scale, g) as f32 * g.particle_count).round() as usize;
        if spark_count > 0 {
            let position = c.point_at(1.0).with_y(s.settle_height);
            fx.emit(self.sparks, spark_count, Emit { position, radius: s.burn_radius * 0.7, direction: Some(Vec3::Y), speed: s.spark_speed, speed_variance: 0.8, spread: 0.9, size: 0.16, size_variance: 0.7, life: s.spark_lifetime, life_variance: 0.5, ..default() });
        }
    }

    /// The moment the charge finds the floor.
    fn land_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = c.point_at(1.0).with_y(s.settle_height);
        let count = (s.spark_burst * g.particle_count).round() as usize;
        fx.emit(self.sparks, count, Emit { position, radius: s.burn_radius * 0.5, direction: Some(Vec3::Y), speed: s.spark_speed * 2.1, speed_variance: 0.9, spread: 0.95, size: 0.22, size_variance: 0.8, life: s.spark_lifetime * 1.5, life_variance: 0.6, ..default() });
        fx.shake(s.settle_shake * g.explosion_intensity * g.camera_shake);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }
}

impl Ability for Glyphstorm {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // Added light: a mark is ink on fire, and two cards over each other should get brighter.
        let swarm = Swarm::new(fx, SwarmOptions { capacity: MAX_CARDS, silhouette: Silhouette::Card, additive: true, render_order: 12.0, name: Some("Glyphstorm:cards".into()) });
        // Shaded, not added: the etch between the traces has to come out darker than the floor.
        let burn = GroundField::new(fx, GroundOptions { mode: GroundMode::Lattice, additive: false, render_order: Some(7.0), name: Some("Glyphstorm:lattice".into()), ..default() });

        // Ink: the loose marks that never made it onto a card.
        let ink = fx.particles.get("glyphstorm.ink", ParticleOptions { capacity: 1200, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(ink).u;
        u.drag = 1.5;
        u.end_size = 0.3;
        u.size_in = 0.08;
        u.fade_in = 0.1;
        u.fade_out = 0.45;

        // Sparks struck off a card as it touches the floor.
        let sparks = fx.particles.get("glyphstorm.sparks", ParticleOptions { capacity: 1600, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.5;
        u.end_size = 0.22;
        u.size_in = 0.03;
        u.fade_in = 0.04;
        u.fade_out = 0.5;

        Glyphstorm { swarm, burn, ink, sparks, ink_emitter: RateEmitter::default(), spark_emitter: RateEmitter::default(), took_at: -1.0, seed: 0.0, shimmer: 1.0 }
    }

    fn instance_count(&self) -> usize {
        self.swarm.count()
    }

    /// The settle, then the lattice holding.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.settle_time + s.lifetime) * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// A step down to `light_settle` once the storm is on the floor, and no shimmer: the cards
    /// blink enough.
    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        self.shimmer
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.ink_emitter.reset();
        self.spark_emitter.reset();

        // The seed shifts the whole lattice, so two casts don't deal the same cards to the same
        // cells.
        self.seed = fx.rand() * 100.0;
        self.swarm.roll(fx, Some(self.seed));
        self.took_at = -1.0;
        self.shimmer = 1.0;

        self.sync_particles(s, fx);
        self.sync_swarm(s, c, fx, 0.0, 0.0);
        self.sync_burn(s, c, fx, 0.0, 0.0, 1.0);
        self.muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.shimmer = 1.0;
        self.sync_particles(s, fx);
        self.sync_swarm(s, c, fx, c.u, 0.0);
        self.sync_burn(s, c, fx, 0.0, 0.0, 1.0);
        self.storm_fx(s, c, fx, dt, saturate(c.u / s.reveal_ramp.max(1e-3)), 0.0);

        // The light rides the lead, not the point on the floor under it.
        c.position = self.swarm.lead_point();
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.sync_particles(s, fx);

        if t <= 1.0 {
            // The cards come down, the lattice takes.
            let span = Self::settle_span(s, fx.g);
            let settle = saturate(c.impact_time / span);
            let started = c.impact_time - span * saturate(s.burn_lead);
            let grow = saturate(started / s.burn_grow.max(0.02));

            self.sync_swarm(s, c, fx, 1.0, settle);
            self.sync_burn(s, c, fx, grow, 0.0, 1.0);
            self.storm_fx(s, c, fx, dt, 1.0 - settle * 0.8, if settle < 1.0 { 1.0 } else { 0.25 });

            if grow > 0.0 && self.took_at < 0.0 {
                self.took_at = c.age;
                fx.flash(s.color_settle_flash, s.settle_flash * fx.g.explosion_intensity);
                self.land_fx(s, c, fx);
            }

            c.position = c.point_at(1.0).with_y(lerp(s.flight_height, s.settle_height, ease::out_cubic(settle)));
        } else {
            // The lattice burns out: eaten back from the rim, a charge running out.
            let out = saturate(t - 1.0);
            self.sync_swarm(s, c, fx, 1.0, 1.0);
            self.sync_burn(s, c, fx, 1.0, ease::in_quad(out), 1.0 - ease::in_cubic(out));
            self.storm_fx(s, c, fx, dt, 0.0, 0.2 * (1.0 - out));

            c.position = c.point_at(1.0).with_y(s.settle_height);
        }
        self.shimmer = if self.took_at >= 0.0 { s.light_settle } else { 1.0 };
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.swarm.reset(fx);
        self.burn.set_visible(fx, false);
        self.took_at = -1.0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Glyphstorm>("glyphstorm");
}
