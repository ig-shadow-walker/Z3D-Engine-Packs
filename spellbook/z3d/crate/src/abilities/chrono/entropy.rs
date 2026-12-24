//! Entropy Wave: a ring of decay crosses the floor, the whole circle stands rusted, mossed,
//! pitted and bleached for a beat, and then the decay goes back to the point it came from (the
//! reference's `EntropyAbility`).
//!
//! The spell holds the age hook and writes one field into it every frame: a radius, a strength,
//! five wear terms each with its own onset. `lead` is the leading edge as a share of the field's
//! radius; the aged disc, the refraction ring on the floor and the annulus the particles start
//! in all read it. On the way back the disc's inner cut rises too, so it shrinks as a ring.
//!
//! The particles read the field back: dust, flakes and spores only lift where the ground has
//! aged (`age_at`), flakes only once it has rusted and spores once it has mossed. Nothing here
//! puts the floor back: giving the hook back does. A cast keeps a seed and two flags.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Entropy as Settings, SpellbookSettings};
use crate::vfx::distortion::{DistortionFacing, DistortionField, DistortionMode, DistortionOptions, DistortionParams};
use crate::vfx::scene_hooks::{Hook, HookOwner, HookToken};

/// The cast's beats, all fractions, worked out again every frame.
#[derive(Clone, Copy)]
struct Beats {
    /// 0..1: the leading edge, as a share of the field's radius.
    lead: f32,
    /// 0..1: the field's inner cut, the trailing edge of the way back.
    inner: f32,
    /// 0..1: the whole field's strength.
    amount: f32,
    /// 0..1: how old the zone is, which is what the five onsets read.
    age: f32,
    /// 1 while the front travels, 0 while it's parked.
    moving: f32,
}

pub struct Entropy {
    /// The front: a shock ring lying on the floor it bends.
    ring: DistortionField,
    /// Fine dust lifting out of the pitting.
    motes: ParticleId,
    /// Rust flakes peeling off.
    flakes: ParticleId,
    /// Moss spores, once there is moss.
    spores: ParticleId,
    mote_emitter: RateEmitter,
    flake_emitter: RateEmitter,
    spore_emitter: RateEmitter,
    owner: HookOwner,
    /// The age hook, while a cast holds it.
    age: Option<HookToken>,
    seed: f32,
    peaked: bool,
    restored: bool,
    b: Beats,
    /// `lightDrain`, as last read (for the light).
    light_drain: f32,
}

/// The circle's centre: it rides the front while the cast travels.
fn zone_centre(c: &CastCtx) -> Vec3 {
    c.point_at(if c.phase == CastPhase::Travel { c.u } else { 1.0 })
}

/// The field's outer radius at full spread, metres.
fn field_radius(s: &Settings) -> f32 {
    (s.field_spread * s.zone_radius).max(0.05)
}

impl Entropy {
    /// How far through its own onset a wear term is, 0..1. The rest of the age is rescaled, so
    /// a late term still reaches full strength when the zone is fully aged.
    fn onset(&self, delay: f32) -> f32 {
        let d = saturate(delay);
        saturate((self.b.age - d) / (1.0 - d).max(1e-3))
    }

    /// The beats. `t`: 0..1 through the impact phase, then 1..2 through the fade.
    fn resolve_beats(&mut self, s: &Settings, c: &CastCtx, t: f32) {
        self.light_drain = s.light_drain;
        let b = &mut self.b;

        if c.phase == CastPhase::Travel {
            let reach = saturate(s.seed_reach) * ease::out_quad(c.u);
            *b = Beats { lead: reach, inner: 0.0, amount: reach, age: 0.0, moving: 1.0 };
            return;
        }

        if t <= 1.0 {
            let total = (s.spread_time + s.hold_time).max(1e-3);
            let spread = saturate(s.spread_time / total);
            if t < spread {
                let k = saturate(t / spread.max(1e-3));
                // A power: under 1 the front leaves hard and arrives slowly.
                b.lead = lerp(saturate(s.seed_reach), 1.0, k.powf(s.spread_curve.max(0.05)));
                b.amount = ease::out_cubic(k);
                b.moving = 1.0;
            } else {
                b.lead = 1.0;
                b.amount = 1.0;
                b.moving = 0.0;
            }
            b.inner = 0.0;
            b.age = saturate(t);
            return;
        }

        let k = saturate(t - 1.0);
        b.lead = 1.0 - k.powf(s.retreat_curve.max(0.05));
        // The trailing edge: without it the disc shrinks as a blob, which reads as a fade.
        b.inner = (s.retreat_trail * k).clamp(0.0, 0.98);
        let hold = saturate(s.restore_hold);
        b.amount = 1.0 - ease::in_quad(saturate((k - hold) / (1.0 - hold).max(1e-3)));
        b.age = 1.0;
        b.moving = 1.0;
    }

    /// Writes the field, publishes it, then draws what reads it (the particles read the
    /// published field through `age_at`).
    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let centre = zone_centre(c);
        self.sync_age(s, fx, centre);
        fx.hooks.apply();
        self.sync_front(s, fx, centre);
        self.sync_particles(s, fx);

        // The light is at the circle's centre, a little off the floor.
        c.position = centre.with_y(s.front_lift);
    }

    /// The one field: five weights, five onsets, one radius.
    fn sync_age(&mut self, s: &Settings, fx: &mut Fx, centre: Vec3) {
        let Some(age) = self.age else { return };
        let b = self.b;
        let radius = (field_radius(s) * b.lead.max(1e-3)).max(0.05);

        fx.hooks
            .age(age)
            .at_point(centre)
            .field(radius, s.field_edge.clamp(0.01, 1.0), saturate(s.field_amount) * saturate(b.amount), b.inner.clamp(0.0, 0.98))
            .wear(s.wear_rust * self.onset(s.rust_onset), s.wear_dust * self.onset(s.dust_onset), s.wear_moss * self.onset(s.moss_onset), s.wear_pit * self.onset(s.pit_onset), s.wear_bleach * self.onset(s.bleach_onset))
            .scale(s.field_grain.max(0.05))
            .colours(s.color_rust, s.color_dust, s.color_moss)
            .blend(1.0);
    }

    /// The refraction ring riding the leading edge.
    fn sync_front(&mut self, s: &Settings, fx: &mut Fx, centre: Vec3) {
        let b = self.b;
        let extent = field_radius(s);

        self.ring.set_anchor_xyz(centre.x, s.front_lift, centre.z);
        self.ring.update(
            fx,
            &DistortionParams {
                // Exactly twice the falloff's radius, or the window is cut square at the corners.
                width: extent * 2.0,
                height: extent * 2.0,
                radius: extent,
                wave: extent * saturate(b.lead),
                thickness: s.front_thickness,
                compression: s.front_compression,
                rarefaction: s.front_rarefaction,
                rings: s.front_rings,
                ring_gap: s.front_ring_gap,
                ring_decay: s.front_ring_decay,
                window: s.front_window,
                max_offset: s.front_max_offset,
                // A parked front still shimmers, but only a little.
                strength: s.front_strength * saturate(b.amount) * lerp(saturate(s.front_falloff), 1.0, saturate(b.moving)),
                opacity: s.front_opacity * saturate(b.amount),
                depth_reject: s.front_depth_reject,
                depth_fade: s.front_depth_fade,
                perspective: s.front_perspective,
                perspective_ref: s.front_perspective_ref,
                seed: self.seed,
                ..default()
            },
        );
    }

    /// The three particle systems, coloured and scaled again every frame.
    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = s.mote_opacity * g.opacity;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let flakes = fx.particles.sys(self.flakes);
        flakes.set_gradient(s.color_flake_a, s.color_flake_b, s.color_flake_c, Some(s.color_flake_d));
        flakes.u.gravity = Vec3::new(0.0, s.flake_gravity, 0.0);
        flakes.u.size_scale = s.flake_size * g.particle_size * 7.0;
        flakes.u.life_scale = s.flake_lifetime * 0.5 * g.particle_lifetime;
        flakes.u.speed_scale = g.particle_speed;
        flakes.u.opacity = g.opacity;

        let spores = fx.particles.sys(self.spores);
        spores.set_gradient(s.color_spore_a, s.color_spore_b, s.color_spore_c, Some(s.color_spore_d));
        spores.u.gravity = Vec3::new(0.0, s.spore_rise, 0.0);
        spores.u.size_scale = s.spore_size * g.particle_size * 7.0;
        spores.u.life_scale = s.spore_lifetime * 0.5 * g.particle_lifetime;
        spores.u.speed_scale = g.particle_speed;
        spores.u.opacity = g.opacity;
        spores.u.glow = s.spore_glow * g.glow;
        spores.u.turbulence = s.spore_turbulence * g.turbulence;
    }

    /// A random point in the live annulus, on the floor: even over its area (the square root).
    fn annulus_point(&self, s: &Settings, fx: &mut Fx, centre: Vec3) -> Vec3 {
        let b = self.b;
        let outer = (field_radius(s) * saturate(b.lead)).max(0.05);
        let inner = outer * b.inner.clamp(0.0, 0.98);
        let bearing = fx.rand() * TAU;
        let u = fx.rand();
        let r = (inner * inner + u * (outer * outer - inner * inner)).sqrt();
        Vec3::new(centre.x + bearing.cos() * r, 0.0, centre.z + bearing.sin() * r)
    }

    /// What comes off the floor. Each system takes one point in the annulus and asks the
    /// published field how aged the ground is there; the answer scales its rate. `scale`: 0..1.
    fn shed_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let bias = saturate(s.age_bias);
        let centre = zone_centre(c);
        let gate = |bite: f32| if bite > bias { bite } else { 0.0 };

        // Dust out of the pitting.
        let mut position = self.annulus_point(s, fx, centre);
        let bite = fx.hooks.age_at(position.x, position.z);
        let count = (self.mote_emitter.tick(dt, s.mote_rate * scale * gate(bite), g) as f32 * g.particle_count).round() as usize;
        if count > 0 {
            position.y = fx.rand_range(0.02, 0.22);
            fx.emit(self.motes, count, Emit { position, radius: 0.35, direction: Some(Vec3::Y), speed: s.mote_speed, speed_variance: 0.75, spread: 0.95, size: 0.5, size_variance: 0.6, life: s.mote_lifetime, life_variance: 0.4, spin: 0.2, ..default() });
        }

        // Rust flakes, once the rust has started.
        let mut position = self.annulus_point(s, fx, centre);
        let bite = fx.hooks.age_at(position.x, position.z) * self.onset(s.rust_onset);
        let count = (self.flake_emitter.tick(dt, s.flake_rate * scale * gate(bite), g) as f32 * g.particle_count).round() as usize;
        if count > 0 {
            position.y = fx.rand_range(0.02, 0.14);
            // They lift and blow out from the centre, the way the front that loosened them went.
            let mut out = Vec3::new(position.x - centre.x, 0.0, position.z - centre.z);
            if out.length_squared() < 1e-6 {
                out = Vec3::Z;
            }
            let direction = out.normalize().with_y(0.85).normalize();
            fx.emit(self.flakes, count, Emit { position, radius: 0.25, direction: Some(direction), speed: s.flake_speed, speed_variance: 0.8, spread: 0.6, size: 0.12, size_variance: 0.7, life: s.flake_lifetime, life_variance: 0.45, spin: s.flake_spin, ..default() });
        }

        // Moss spores, once there is moss: the last to come.
        let mut position = self.annulus_point(s, fx, centre);
        let bite = fx.hooks.age_at(position.x, position.z) * self.onset(s.moss_onset);
        let count = (self.spore_emitter.tick(dt, s.spore_rate * scale * gate(bite), g) as f32 * g.particle_count).round() as usize;
        if count > 0 {
            position.y = fx.rand_range(0.02, 0.3);
            fx.emit(self.spores, count, Emit { position, radius: 0.4, direction: Some(Vec3::Y), speed: s.spore_speed, speed_variance: 0.85, spread: 1.0, size: 0.1, size_variance: 0.75, life: s.spore_lifetime, life_variance: 0.5, spin: 2.5, ..default() });
        }
    }

    /// The seed leaving the caster's hand.
    fn cast_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = (c.origin + c.direction * s.hand_forward).with_y(s.hand_height);
        fx.burst(BurstMode::Earth, position, BurstOptions { radius: s.cast_burst_size * 0.3, end_radius: s.cast_burst_size * g.explosion_intensity, life: 0.4, intensity: s.cast_burst_intensity, opacity: 0.7, fresnel: 2.0, displace: 0.35, color_a: Some(s.color_cast_a), color_b: Some(s.color_cast_b), color_c: Some(s.color_cast_c), ..default() });
        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
    }

    /// The front arriving at the rim.
    fn peak_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        fx.decal(DecalType::Shockwave, zone_centre(c), DecalOptions { radius: s.peak_ring_radius * g.explosion_intensity, life: 1.1, width: 0.06, intensity: s.peak_ring_intensity, color_a: Some(s.color_ring_a), color_b: Some(s.color_ring_b), ..default() });
    }

    /// The stone coming back: the quietest beat.
    fn restore_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        fx.flash(s.color_restore_flash, s.restore_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.3 * g.explosion_intensity;
    }
}

impl Ability for Entropy {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // Flat on the floor: the wave is a thing happening to the floor, and a ring facing the
        // camera would stand up as a bubble.
        let ring = DistortionField::new(fx, DistortionOptions { mode: DistortionMode::Shock, facing: Some(DistortionFacing::Ground), name: "Entropy:front".into(), ..default() });

        // Not additive: dust that adds light reads as embers.
        let motes = fx.particles.get("entropy.motes", ParticleOptions { capacity: 1600, shape: ParticleShape::Soft, additive: false, curl: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.7;
        u.end_size = 1.6;
        u.size_in = 0.1;
        u.fade_in = 0.15;
        u.fade_out = 0.35;

        // Lit chips: matter, seen against the floor.
        let flakes = fx.particles.get("entropy.flakes", ParticleOptions { capacity: 900, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(flakes).u;
        u.drag = 1.1;
        u.end_size = 0.6;
        u.size_in = 0.05;
        u.fade_out = 0.5;

        // Leaves, so they aren't a third cloud of round blobs.
        let spores = fx.particles.get("entropy.spores", ParticleOptions { capacity: 900, shape: ParticleShape::Leaf, additive: false, lit: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(spores).u;
        u.drag = 1.9;
        u.end_size = 0.9;
        u.size_in = 0.08;
        u.fade_in = 0.2;
        u.fade_out = 0.4;

        Entropy {
            ring,
            motes,
            flakes,
            spores,
            mote_emitter: RateEmitter::default(),
            flake_emitter: RateEmitter::default(),
            spore_emitter: RateEmitter::default(),
            owner: fx.hooks.owner(),
            age: None,
            seed: 0.0,
            peaked: false,
            restored: false,
            b: Beats { lead: 0.0, inner: 0.0, amount: 0.0, age: 0.0, moving: 1.0 },
            light_drain: 0.0,
        }
    }

    /// The spread and the hold share the impact phase.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.spread_time + s.hold_time) * g.lifetime).max(0.05)
    }

    /// The way back is the whole fade.
    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.retreat_time.max(0.05)
    }

    /// The light is taken further down as the field peaks.
    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        1.0 - saturate(self.light_drain) * self.b.amount
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.flake_emitter.reset();
        self.spore_emitter.reset();
        self.peaked = false;
        self.restored = false;
        self.seed = fx.rand() * 100.0;

        // Given back however the cast ends, which is what puts the floor back.
        self.age = Some(fx.hooks.acquire(Hook::Age, self.owner, fx.floor));
        let owner = self.owner;
        c.borrow(move |fx| {
            fx.hooks.reclaim(owner);
        });

        self.ring.set_visible(fx, true);

        self.resolve_beats(s, c, 0.0);
        self.sync(s, c, fx);
        self.cast_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.resolve_beats(s, c, 0.0);
        self.sync(s, c, fx);
        self.shed_fx(s, c, fx, dt, saturate(self.b.amount));
    }

    /// The seed lands and the wave starts across the floor.
    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.resolve_beats(s, c, 0.0);

        fx.decal(DecalType::DustRing, zone_centre(c), DecalOptions { radius: field_radius(s) * 0.4 * g.explosion_intensity, life: 1.3, intensity: 0.8, color_a: Some(s.color_cast_a), color_b: Some(s.color_cast_b), ..default() });

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        c.light_boost = s.light_intensity * 0.4 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.resolve_beats(s, c, t);
        let b = self.b;

        // The wave reaching the rim: a flag on the beat, so re-timing the spread moves it.
        if !self.peaked && b.lead >= 0.995 && t <= 1.0 {
            self.peaked = true;
            self.peak_fx(s, c, fx);
        }
        // The floor starting to come back: the first frame the wear is falling.
        if !self.restored && t > 1.0 && b.amount < 0.999 {
            self.restored = true;
            self.restore_fx(s, c, fx);
        }

        self.sync(s, c, fx);
        self.shed_fx(s, c, fx, dt, if t <= 1.0 { 1.0 } else { saturate(b.amount) });

        if t <= 1.0 {
            fx.rumble(s.rumble * fx.g.camera_shake, dt);
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        fx.hooks.reclaim(self.owner);
        self.age = None;
        self.peaked = false;
        self.restored = false;
        self.ring.set_visible(fx, false);
        self.b.amount = 0.0;
        self.b.lead = 0.0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Entropy>("entropy");
}
