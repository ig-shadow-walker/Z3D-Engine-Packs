//! Bloomburst: the meadow that is forced open and then thrown away (the reference's
//! `BloomburstAbility`). A growth front runs out across the floor to the target circle; stalks
//! push up out of the footprint each carrying a closed bud, and the buds unfurl in a wave from
//! the middle of the circle out to its rim. The field stands open, breathing pollen; then every
//! petal lets go on the same frame, tumbling outward, the pollen swells into a volume that drifts
//! and settles, and the bare stalks fold back into the floor.
//!
//! The unfurl is in the flowers' shader (materials/petal), clocked off the growth field's birth
//! flash, whose fade the spell sets to the rise plus the unfurl.

use std::f32::consts::{PI, TAU};

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::hull_block;
use crate::materials::petal::{petal_shape, petal_uniforms};
use crate::math::{ease, hash11};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Bloomburst as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::growth_field::{Breach, GrowthEmerge, GrowthField, GrowthGeometry, GrowthLayout, GrowthOptions, GrowthParams, growth_params};
use crate::vfx::volume_hull::{HullShape, Medium, VolumeHull, VolumeHullOptions};

/// The most flowers a cast.
const MAX_FLOWERS: usize = 96;
/// Distinct flower silhouettes (they differ in petal count and in whether the ring of blades is
/// turned half a slot).
const VARIANTS: usize = 3;

/// The reference's first flower: petals, petal segments, stalk sides.
const FLOWER_SHAPE: [f32; 3] = [6.0, 8.0, 6.0];

/// The pose baked into the vertex buffer: the closed bud. The shader rewrites every corner from
/// live uniforms; these only give the mesh a shape of its own.
mod nominal {
    pub const STEM_TOP: f32 = 0.44;
    pub const STEM_RADIUS: f32 = 0.05;
    pub const HEART_RADIUS: f32 = 0.09;
    pub const WIDTH: f32 = 0.3;
    pub const WIDTH_BIAS: f32 = 0.78;
    pub const TAPER: f32 = 0.7;
    pub const BUD_MID_OUT: f32 = 0.02;
    pub const BUD_MID_UP: f32 = 0.34;
    pub const BUD_TIP_OUT: f32 = 0.05;
    pub const BUD_TIP_UP: f32 = 0.7;
}

fn flower_shape(s: &Settings) -> [f32; 3] {
    [s.petals, s.petal_segments, s.stalk_sides]
}

/// One flower on a growth field's unit shape: a tapered stalk prism with a cap, and a ring of
/// blades hinged on the cap's rim. A blade is three columns wide (the middle one is the midrib
/// the crease folds about). A corner's own numbers (`extra`): (along, across, bearing, dice); a
/// stalk corner's dice is -1 and its `across` the radial scale (0 at the cap's centre).
/// `shape`: petals, segments, stalk sides.
fn flower_geometry(variant: usize, shape: &[f32]) -> GrowthGeometry {
    let shift = match variant {
        1 => 1.0,
        2 => -1.0,
        _ => 0.0,
    };
    let blades = (shape[0].round() + shift).clamp(3.0, 14.0) as usize;
    let segments = shape[1].round().clamp(2.0, 24.0) as usize;
    let sides = shape[2].round().clamp(3.0, 16.0) as usize;

    let mut positions = Vec::new();
    let mut extra = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    // The stalk: two rings and a cap fan.
    for ring in 0..2 {
        let along = ring as f32;
        let r = nominal::STEM_RADIUS + (nominal::HEART_RADIUS - nominal::STEM_RADIUS) * along;
        for s in 0..sides {
            let bearing = (s as f32 / sides as f32) * TAU;
            positions.push(Vec3::new(bearing.cos() * r, nominal::STEM_TOP * along, bearing.sin() * r));
            extra.push([along, 1.0, bearing, -1.0]);
        }
    }
    let cap_centre = positions.len() as u32;
    positions.push(Vec3::new(0.0, nominal::STEM_TOP, 0.0));
    extra.push([1.0, 0.0, 0.0, -1.0]);
    let sides32 = sides as u32;
    for s in 0..sides32 {
        let n0 = s;
        let n1 = (s + 1) % sides32;
        let n2 = sides32 + s;
        let n3 = sides32 + (s + 1) % sides32;
        indices.extend_from_slice(&[n0, n2, n3, n0, n3, n1, n2, cap_centre, n3]);
    }

    // The ring of blades.
    for k in 0..blades {
        // Variant 2 is turned half a slot, so two flowers side by side don't show their petals on
        // the same bearings.
        let bearing = ((k as f32 + if variant == 2 { 0.5 } else { 0.0 }) / blades as f32) * TAU;
        // A dice roll a blade, fixed by the geometry.
        let dice = hash11(k as f32 * 12.9898 + variant as f32 * 7.13 + blades as f32 * 3.77);
        let base = positions.len() as u32;
        for j in 0..=segments {
            let along = j as f32 / segments as f32;
            let ms = 1.0 - along;
            let cx = ms * ms * nominal::HEART_RADIUS + 2.0 * ms * along * nominal::BUD_MID_OUT + along * along * nominal::BUD_TIP_OUT;
            let cy = 2.0 * ms * along * nominal::BUD_MID_UP + along * along * nominal::BUD_TIP_UP;
            let half_width = nominal::WIDTH * (PI * along.powf(nominal::WIDTH_BIAS)).sin().max(0.0).powf(nominal::TAPER);
            for i in 0..3 {
                let across = i as f32 - 1.0;
                positions.push(Vec3::new(
                    bearing.cos() * cx - bearing.sin() * (across * half_width),
                    nominal::STEM_TOP + cy,
                    bearing.sin() * cx + bearing.cos() * (across * half_width),
                ));
                extra.push([along, across, bearing, dice]);
            }
        }
        for j in 0..segments as u32 {
            for i in 0..2 {
                let n0 = base + j * 3 + i;
                let n1 = n0 + 1;
                let n2 = n0 + 3;
                let n3 = n2 + 1;
                indices.extend_from_slice(&[n0, n2, n1, n1, n2, n3]);
            }
        }
    }

    GrowthGeometry { positions, normals: None, extra: Some(extra), indices }
}

pub struct Bloomburst {
    field: GrowthField,
    pollen: VolumeHull,
    pollen_motes: ParticleId,
    confetti: ParticleId,
    haze: ParticleId,
    pollen_emitter: RateEmitter,
    haze_emitter: RateEmitter,
    /// Re-rolled each cast so no two meadows draw the same ring.
    seed: f32,
    /// Seconds since the field took hold: drives the opening wave, nothing else.
    bloom_time: f32,
    /// The release is one event across the field.
    released: bool,
}

impl Bloomburst {
    /// The live footprint, metres.
    fn radius(s: &Settings) -> f32 {
        s.zone_radius.max(0.05)
    }

    /// The middle of the circle: the far end of the aimed line.
    fn centre_point(c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(0.0)
    }

    /// Where the cast leaves the caster.
    fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
    }

    /// 0..1: how far the opening wave has crossed the circle.
    fn wave_front(&self, s: &Settings) -> f32 {
        ease::out_cubic(saturate(self.bloom_time / s.wave_time.max(0.02)))
    }

    /// 0..1: how far the petals have let go (only in the fade).
    fn release_amount(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        ease::out_cubic(saturate(c.fade_time / s.release_time.max(0.02)))
    }

    /// 0..1: how far the bare stalks have folded back into the floor.
    fn wither_amount(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate((c.fade_time - s.release_time) / s.wither_time.max(0.05))
    }

    /// The growth params from the live settings, over the reference's starting set.
    fn fill_growth(s: &Settings, g: &SpellbookSettings, c: &CastCtx) -> GrowthParams {
        let r = Self::radius(s);
        GrowthParams {
            layout: GrowthLayout::Zone,
            emerge: GrowthEmerge::Push,
            centre: Some(Self::centre_point(c)),
            origin: c.origin,
            direction: c.direction,
            side: c.side,
            length: c.length,
            radius: r,
            inner_radius: r * saturate(s.inner_frac),
            radial_curve: s.radial_curve,
            radial_jitter: s.radial_jitter,
            angle_jitter: s.angle_jitter,
            height_near: s.height_near,
            height: s.height,
            height_curve: s.height_curve,
            height_jitter: s.height_jitter,
            radius_near: s.stalk_radius,
            radius2: s.stalk_radius_top,
            radius_curve: s.radius_curve,
            radius_jitter: s.radius_jitter,
            lean: s.lean,
            lean_jitter: s.lean_jitter,
            lean_ramp: s.lean_ramp,
            lean_outward: s.lean_outward,
            lean_forward: Some(s.lean_forward),
            tilt: s.tilt,
            twist: s.twist,
            rise_time: s.rise_time,
            rise_overshoot: s.rise_overshoot,
            settle: s.settle,
            spring_rate: s.spring_rate,
            emerge_sink: s.emerge_sink,
            birth_scale: s.birth_scale,
            breach_at: s.breach_at,
            sink_depth: s.sink_depth,
            // The birth flash is the unfurl clock: it spans the rise as well as the opening.
            birth_fade: (s.rise_time + s.unfurl_time).max(0.02),
            randomness: g.randomness,
            ..growth_params()
        }
    }

    /// The live settings into the flowers, the pollen volume and the particles, and every flower
    /// re-placed.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, release: f32, wither: f32) {
        let g = fx.g;

        // The flowers.
        self.field.sync_geometry(&flower_shape(s));
        petal_uniforms(s, g, release).set(fx.shapes.get_mut(self.field.shape()));
        let growth = Self::fill_growth(s, g, c);
        self.field.update(fx, c.age, &growth, wither);
        // Sorted from the circle's centre (the shader ignores the transform), so the flowers always
        // draw before the pollen (render order 2 against 12), wherever the camera is.
        fx.shapes.get_mut(self.field.shape()).transform.translation = Self::centre_point(c);
        for breach in self.field.take_breaches() {
            self.breach_fx(s, fx, &breach);
        }

        // The pollen volume: the circle's footprint, swelling as the petals are given up; its
        // base sinks as it settles.
        let r = Self::radius(s) * s.pollen_radius * (1.0 + (s.pollen_swell - 1.0) * release);
        let lift = (s.pollen_lift * (1.0 - s.pollen_settle * wither)).max(0.05);
        let idle = saturate(s.pollen_haze);
        let fade = (idle * (1.0 - wither)).max(release * (1.0 - wither));
        let pos = Self::centre_point(c).with_y(s.pollen_base * (1.0 - s.pollen_settle * wither));
        self.pollen.place(pos, Some(c.direction)).set_size(r, lift, r).set_fade(fx, fade).sync(fx, &hull_block!(s, pollen));

        // The three particle systems.
        let motes = fx.particles.sys(self.pollen_motes);
        motes.set_gradient(s.color_pollen_a, s.color_pollen_b, s.color_pollen_c, Some(s.color_pollen_d));
        motes.u.gravity = Vec3::new(0.0, s.pollen_drift, 0.0);
        motes.u.size_scale = s.pollen_size * g.particle_size * 7.0;
        motes.u.life_scale = s.pollen_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = s.pollen_glow * g.glow;
        motes.u.turbulence = s.pollen_turbulence * g.turbulence;

        let confetti = fx.particles.sys(self.confetti);
        confetti.set_gradient(s.color_confetti_a, s.color_confetti_b, s.color_confetti_c, Some(s.color_confetti_d));
        confetti.u.gravity = Vec3::new(0.0, s.confetti_gravity, 0.0);
        confetti.u.size_scale = s.confetti_size * g.particle_size * 7.0;
        confetti.u.life_scale = s.confetti_lifetime * 0.5 * g.particle_lifetime;
        confetti.u.speed_scale = g.particle_speed;
        confetti.u.opacity = g.opacity;

        let haze = fx.particles.sys(self.haze);
        haze.set_gradient(s.color_haze_a, s.color_haze_b, s.color_haze_c, Some(s.color_haze_d));
        haze.u.gravity = Vec3::new(0.0, s.haze_rise, 0.0);
        haze.u.size_scale = s.haze_size * g.particle_size;
        haze.u.life_scale = s.haze_lifetime * 0.5 * g.particle_lifetime;
        haze.u.speed_scale = s.haze_speed * g.particle_speed;
        haze.u.opacity = s.haze_opacity * g.opacity;
        haze.u.turbulence = 0.4 * g.turbulence;
    }

    /// The puff of spores at the caster's hand as the growth front leaves it.
    fn muzzle_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let hand = Self::hand_point(s, c);
        fx.burst(
            BurstMode::Earth,
            hand,
            BurstOptions { radius: s.muzzle_size * 0.25, end_radius: s.muzzle_size * g.explosion_intensity, life: 0.45, intensity: s.muzzle_intensity, opacity: 0.6, fresnel: 1.3, displace: 0.55, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );
        fx.emit(
            self.pollen_motes,
            (28.0 * g.particle_count).round() as usize,
            Emit {
                position: hand,
                radius: 0.16,
                direction: Some((c.direction * 0.6).with_y(0.5).normalize()),
                speed: s.pollen_speed * 3.0,
                speed_variance: 0.8,
                spread: 0.9,
                size: 0.09,
                size_variance: 0.7,
                life: s.pollen_lifetime * 0.6,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            },
        );
        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    /// Haze laid under the growth front while it races out.
    fn front_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let haze_count = (self.haze_emitter.tick(dt, s.haze_rate * 0.55, g) as f32 * g.particle_count).round() as usize;
        if haze_count > 0 {
            fx.emit(
                self.haze,
                haze_count,
                Emit {
                    position: c.position.with_y(0.1),
                    radius: 0.55,
                    direction: Some(Vec3::Y),
                    speed: s.haze_speed,
                    speed_variance: 0.7,
                    spread: 1.0,
                    size: 0.7,
                    size_variance: 0.5,
                    life: s.haze_lifetime * 0.8,
                    life_variance: 0.4,
                    spin: 0.4,
                    ..default()
                },
            );
        }
    }

    /// A puff of spores, and for some stalks a mat of moss, where a stalk breaks the surface.
    fn breach_fx(&mut self, s: &Settings, fx: &mut Fx, breach: &Breach) {
        let g = fx.g;
        fx.emit(
            self.haze,
            (2.0 * g.particle_count).round() as usize,
            Emit {
                position: breach.position.with_y(0.05),
                radius: breach.radius * 0.8,
                direction: Some(Vec3::Y),
                speed: s.haze_speed * 1.4,
                speed_variance: 0.7,
                spread: 1.0,
                size: 0.45,
                size_variance: 0.5,
                life: s.haze_lifetime * 0.6,
                life_variance: 0.4,
                spin: 0.5,
                ..default()
            },
        );

        // Only some stalks get a mat: the ground is patchy under a meadow grown in half a second.
        if hash11(breach.index as f32 * 3.7 + self.seed) < 0.45 {
            let radius = s.moss_radius * fx.rand_range(0.6, 1.25);
            fx.decal(DecalType::Foam, breach.position, DecalOptions { radius, life: s.moss_life, intensity: s.moss_intensity, color_a: Some(s.color_moss), color_b: Some(s.color_moss_edge), ..default() });
        }
    }

    /// Pollen off the open hearts (at a flower that is actually there), and haze off the ground
    /// between them. `scale` thins it as the field dies.
    fn field_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let count = self.field.count();
        if count == 0 {
            return;
        }
        let growth = Self::fill_growth(s, g, c);

        let pollen_count = (self.pollen_emitter.tick(dt, s.pollen_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if pollen_count > 0 {
            let index = (count - 1).min((fx.rand() * count as f32) as usize);
            let open = self.field.emergence_of(index, c.age, &growth);
            if open > 0.2 {
                let mut pos = self.field.position_of(index, &growth);
                pos.y += self.field.height_of(index, &growth) * s.stem_frac;
                fx.emit(
                    self.pollen_motes,
                    pollen_count,
                    Emit {
                        position: pos,
                        radius: self.field.radius_of(index, &growth) * s.petal_width * 2.0,
                        direction: Some(Vec3::Y),
                        speed: s.pollen_speed,
                        speed_variance: 0.85,
                        spread: 1.0,
                        size: 0.07,
                        size_variance: 0.7,
                        life: s.pollen_lifetime,
                        life_variance: 0.5,
                        spin: 0.0,
                        ..default()
                    },
                );
            }
        }

        let haze_count = (self.haze_emitter.tick(dt, s.haze_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if haze_count > 0 {
            let bearing = fx.rand() * TAU;
            let r = Self::radius(s) * fx.rand().sqrt();
            let centre = Self::centre_point(c);
            fx.emit(
                self.haze,
                haze_count,
                Emit {
                    position: Vec3::new(centre.x + bearing.cos() * r, 0.12, centre.z + bearing.sin() * r),
                    radius: Self::radius(s) * 0.15,
                    direction: Some(Vec3::Y),
                    speed: s.haze_speed,
                    speed_variance: 0.7,
                    spread: 0.95,
                    size: 0.8,
                    size_variance: 0.5,
                    life: s.haze_lifetime,
                    life_variance: 0.4,
                    spin: 0.35,
                    ..default()
                },
            );
        }
    }

    /// The one-shot when every petal in the circle lets go at once.
    fn release_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let r = Self::radius(s);
        let centre = Self::centre_point(c);
        let pos = centre.with_y(s.height_near * 0.5);

        fx.burst(
            BurstMode::Air,
            pos,
            BurstOptions { radius: s.burst_size * 0.3, end_radius: s.burst_size * g.explosion_intensity, life: 0.9, intensity: s.burst_intensity, opacity: 0.45, fresnel: 1.5, displace: 0.5, squash: 0.55, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );

        // The pollen the field was holding, all of it at once.
        fx.emit(
            self.pollen_motes,
            (s.burst_pollen * g.particle_count).round() as usize,
            Emit { position: pos, radius: r * 0.85, direction: Some(Vec3::Y), speed: s.pollen_speed * 2.4, speed_variance: 0.9, spread: 1.0, size: 0.08, size_variance: 0.8, life: s.pollen_lifetime * 1.4, life_variance: 0.55, spin: 0.0, ..default() },
        );

        // And the petals themselves.
        fx.emit(
            self.confetti,
            (s.burst_confetti * g.particle_count).round() as usize,
            Emit { position: pos, radius: r * 0.9, direction: Some(Vec3::Y), speed: s.confetti_speed, speed_variance: 0.9, spread: 1.0, size: 0.12, size_variance: 0.7, life: s.confetti_lifetime, life_variance: 0.5, spin: s.confetti_spin, ..default() },
        );

        fx.decal(DecalType::DustRing, centre, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.9, width: 0.06, intensity: 0.7, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.2 * g.explosion_intensity;
    }
}

impl Ability for Bloomburst {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // The engine's shadow pass draws the mesh's own corners (the closed bud), not the shader's
        // pose, so the flowers neither cast nor take shadows.
        let field = GrowthField::new(fx, GrowthOptions { variants: VARIANTS, capacity: MAX_FLOWERS, render_order: 2.0, cast_shadow: false, receive_shadow: false, ..GrowthOptions::new(Box::new(flower_geometry), petal_shape(), &FLOWER_SHAPE) });

        // The pollen: a spore cylinder standing over the circle.
        let pollen = VolumeHull::new(fx, VolumeHullOptions { hull: HullShape::Cylinder, medium: Medium::Spore, max_steps: 40, render_order: 12.0, ..default() });

        // Pollen motes: slow, additive, curl-driven; they hang rather than fly.
        let pollen_motes = fx.particles.get("bloomburst.pollen", ParticleOptions { capacity: 2600, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.45, ..default() });
        let u = &mut fx.particles.sys(pollen_motes).u;
        u.drag = 1.9;
        u.end_size = 0.5;
        u.size_in = 0.1;
        u.fade_in = 0.12;
        u.fade_out = 0.45;

        // Torn petal fragments: lit, not additive.
        let confetti = fx.particles.get("bloomburst.confetti", ParticleOptions { capacity: 1600, shape: ParticleShape::Leaf, additive: false, lit: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(confetti).u;
        u.drag = 1.15;
        u.end_size = 0.9;
        u.fade_in = 0.05;
        u.fade_out = 0.55;

        // A low green haze off the ground the field grows out of.
        let haze = fx.particles.get("bloomburst.haze", ParticleOptions { capacity: 1400, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(haze).u;
        u.drag = 2.2;
        u.end_size = 2.6;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.32;

        Bloomburst {
            field,
            pollen,
            pollen_motes,
            confetti,
            haze,
            pollen_emitter: RateEmitter::default(),
            haze_emitter: RateEmitter::default(),
            seed: 0.0,
            bloom_time: 0.0,
            released: false,
        }
    }

    fn instance_count(&self) -> usize {
        self.field.count()
    }

    /// Grow, open on the wave, then stand.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.rise_time + s.wave_time + s.unfurl_time + s.hold_time) * g.lifetime).max(0.2)
    }

    /// The petals let go, then the stalks fold back in behind them.
    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        (s.release_time + s.wither_time).max(0.2)
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.pollen_emitter.reset();
        self.haze_emitter.reset();
        self.bloom_time = 0.0;
        self.released = false;
        self.seed = fx.rand() * 100.0;

        self.field.plant(fx, MAX_FLOWERS.min(s.flowers.round().max(0.0) as usize), s.core_share);
        self.pollen.set_fade(fx, 0.0);

        self.sync(s, c, fx, 0.0, 0.0);
        self.muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 0.0, 0.0);
        // The light rides the front, just off the floor.
        c.position.y = 0.3;
        self.front_fx(s, c, fx, dt);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.bloom_time = 0.0;
        let centre = Self::centre_point(c);

        // The mat of moss the whole field is seated on.
        fx.decal(DecalType::Foam, centre, DecalOptions { radius: Self::radius(s) * s.moss_spread, life: s.moss_life * 1.5, intensity: s.moss_intensity * 0.8, color_a: Some(s.color_moss), color_b: Some(s.color_moss_edge), ..default() });

        // And the ring pushed out as it takes hold.
        fx.decal(DecalType::DustRing, centre, DecalOptions { radius: s.shock_radius * 0.8 * g.explosion_intensity, life: 0.8, width: 0.05, intensity: 0.6, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        fx.shake(s.impact_shake * 0.5 * g.explosion_intensity * g.camera_shake);
        c.light_boost = s.light_intensity * 0.7 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        if t <= 1.0 {
            self.bloom_time += dt;
        }

        // The wave fills from the middle out; inverted, the core group is held until the front
        // has reached the middle.
        let invert = s.wave_invert;
        let front = if t <= 1.0 { self.wave_front(s) } else { 1.0 };
        self.field.trigger_radial(c.age, front, s.wave_stagger, invert, !invert || front >= 0.999);

        let release = Self::release_amount(s, c);
        let wither = Self::wither_amount(s, c);

        if !self.released && release > 0.0 {
            self.released = true;
            self.release_fx(s, c, fx);
        }

        self.sync(s, c, fx, release, wither);

        // The light climbs into the field and stays there.
        c.position = Self::centre_point(c).with_y(s.height_near * saturate(s.light_height) * (1.0 - wither));

        let scale = if t <= 1.0 { 1.0 } else { (1.0 - release) * 0.5 };
        self.field_fx(s, c, fx, dt, scale);
    }

    fn on_destroy(&mut self, s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.field.clear(fx);
        self.pollen.set_fade(fx, 0.0);
        petal_uniforms(s, fx.g, 0.0).set(fx.shapes.get_mut(self.field.shape()));
        self.released = false;
        self.bloom_time = 0.0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Bloomburst>("bloomburst");
}
