//! Avalanche: the slope lets go down the cast's line (the reference's `AvalancheAbility`). A
//! granular heap runs out along it lobe by lobe, broken slabs of wind crust shoulder up through
//! the flow, powder boils off the crest, and the pile-up at the end throws a wall of snow. Once it
//! lands the flow runs out, slows, and the heap settles flat and sinks away.

use std::f32::consts::{FRAC_PI_2, TAU};

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::materials::snow_slab::{snow_slab_shape, snow_slab_uniforms};
use crate::math::{hash11, saturate};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry};
use crate::settings::{Avalanche as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::dissolve::{DissolveField, HeapColors, HeapOptions, HeapParams};
use crate::vfx::growth_field::{Breach, GrowthEmerge, GrowthField, GrowthGeometry, GrowthLayout, GrowthOptions, GrowthParams};

const MAX_SLABS: usize = 96;
const SLAB_VARIANTS: usize = 3;
const HEAP_ALONG: usize = 96;
const HEAP_ACROSS: usize = 44;

/// The reference's first slab: facets, shear, taper, rough, notch.
const SLAB_SHAPE: [f32; 5] = [6.0, 0.55, 0.78, 0.3, 0.22];

fn slab_shape(s: &Settings) -> [f32; 5] {
    [s.facets, s.shear, s.taper, s.rough, s.notch]
}

/// A block broken off a slab, on a growth field's unit shape: a ragged prism, narrower on top,
/// its top sheared off along one plane (the break) and notched on the high side. Shaded flat.
/// `shape`: facets, shear, taper, rough, notch.
fn snow_slab_geometry(variant: usize, shape: &[f32]) -> GrowthGeometry {
    let seed = 7.3 + variant as f32 * 21.7;
    let sides = shape[0].round().clamp(4.0, 10.0) as usize;
    let shear = shape[1].clamp(0.0, 1.0);
    let taper = shape[2].clamp(0.15, 1.2);
    let rough = shape[3].clamp(0.0, 0.95);
    let notch = shape[4].clamp(0.0, 0.7);

    let plane_angle = hash11(seed * 1.7) * TAU;
    let (nz, nx) = plane_angle.sin_cos();

    let mut bottom = Vec::with_capacity(sides);
    let mut top = Vec::with_capacity(sides);
    for i in 0..sides {
        let angle = (i as f32 / sides as f32) * TAU;
        let radius = 0.5 * (1.0 - rough * hash11(seed * 3.1 + i as f32 * 5.9));
        let (sa, ca) = angle.sin_cos();
        let (bx, bz) = (ca * radius, sa * radius);
        let (tx, tz) = (bx * taper, bz * taper);
        let mut ty = 1.0 - shear * (tx * nx + tz * nz) * 2.0;
        let high = saturate((tx * nx + tz * nz) * 2.0 + 0.5);
        ty -= notch * high * hash11(seed * 5.3 + i as f32 * 2.7);
        bottom.push(Vec3::new(bx, 0.0, bz));
        top.push(Vec3::new(tx, ty.clamp(0.18, 1.0), tz));
    }

    let cap_y = top.iter().map(|p| p.y).sum::<f32>() / sides as f32;
    let centre_top = Vec3::new(0.0, cap_y, 0.0);
    let centre_bottom = Vec3::ZERO;

    let mut positions = Vec::with_capacity(sides * 12);
    for i in 0..sides {
        let j = (i + 1) % sides;
        positions.extend_from_slice(&[centre_top, top[j], top[i]]);
        positions.extend_from_slice(&[centre_bottom, bottom[i], bottom[j]]);
        positions.extend_from_slice(&[top[i], top[j], bottom[j]]);
        positions.extend_from_slice(&[top[i], bottom[j], bottom[i]]);
    }
    // Separate corners, so each takes its own face's normal.
    GrowthGeometry::from_triangles(positions).with_smooth_normals()
}

pub struct Avalanche {
    heap: DissolveField,
    slabs: GrowthField,
    powder: ParticleId,
    drift: ParticleId,
    chunks: ParticleId,
    powder_emitter: RateEmitter,
    drift_emitter: RateEmitter,
    seed: f32,
    /// The heap's own clock: it runs slower as the flow runs out.
    heap_now: f32,
    /// The cast's age when it landed; negative before.
    landed_at: f32,
    /// The heap's numbers this frame (the crest is read off them).
    heap_par: HeapParams,
    /// The settings' light pulse and its speed, for `light_shimmer`.
    light_pulse: f32,
    light_pulse_speed: f32,
}

impl Avalanche {
    /// 1 until it lands, then down to 0 over the runout.
    fn throttle(&self, s: &Settings, c: &CastCtx) -> f32 {
        if self.landed_at < 0.0 {
            return 1.0;
        }
        let k = saturate((c.age - self.landed_at) / s.runout.max(0.05));
        (1.0 - k).powf(s.runout_curve.max(0.2))
    }

    /// 0..1 through the fade: the heap flattening and sinking.
    fn settle(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate(c.fade_time / s.settle_time.max(0.05))
    }

    fn fill_heap(s: &Settings, g: &SpellbookSettings, settle: f32) -> HeapParams {
        HeapParams {
            half_width: s.heap_width,
            floor: s.heap_floor - settle * s.settle_sink,
            height_gain: s.heap_height * (1.0 - settle * s.settle_flatten),
            lobes: s.lobes,
            rate: s.lobe_rate,
            front_speed: s.speed * g.speed * s.heap_lead,
            volume: s.lobe_volume,
            volume_jitter: s.lobe_jitter * g.randomness,
            repose: s.repose,
            excess: s.excess,
            slump: s.slump,
            creep: s.creep,
            scatter: s.lobe_scatter,
            widen: s.widen,
            bed: s.bed,
            bed_ramp: s.bed_ramp,
            bed_width: s.bed_width,
            bed_curve: s.bed_curve,
            ambient: s.snow_ambient,
            wrap: s.snow_wrap,
            fresh: s.snow_fresh,
            grain: s.snow_grain * g.randomness,
            grain_scale: s.snow_grain_scale * g.noise_frequency,
            glint: s.snow_glint * g.shader_intensity,
            glint_scale: s.snow_glint_scale * g.noise_frequency,
            toe: s.heap_toe,
            opacity: s.heap_opacity * g.opacity * (1.0 - settle * settle),
        }
    }

    /// The slabs' numbers. The reference hands the field a partial set, so the rest are the
    /// field's own fallbacks (`GrowthParams::default()`).
    fn fill_growth(s: &Settings, g: &SpellbookSettings, c: &CastCtx) -> GrowthParams {
        GrowthParams {
            layout: GrowthLayout::Line,
            emerge: GrowthEmerge::Push,
            origin: c.origin,
            direction: c.direction,
            side: c.side,
            length: c.length,
            width_near: s.slab_width_near,
            width: s.slab_width,
            width_curve: s.slab_width_curve,
            front_bias: s.slab_bias,
            clumping: s.slab_clump,
            scatter: s.slab_scatter,
            cluster_radius: s.slab_cluster_radius,
            height_near: s.slab_height_near,
            height: s.slab_height,
            height_curve: s.slab_height_curve,
            height_jitter: s.slab_height_jitter,
            crown: s.slab_crown,
            crown_power: s.slab_crown_power,
            rubble: s.slab_rubble,
            rubble_scale: s.slab_rubble_scale,
            radius_near: s.slab_radius_near,
            radius2: s.slab_radius,
            radius_curve: s.slab_radius_curve,
            radius_jitter: s.slab_radius_jitter,
            // Steeper than the snow's angle of repose: the blocks lean back up the slope.
            lean: s.slab_lean + (FRAC_PI_2 - s.repose) * s.slab_repose,
            lean_ramp: s.slab_lean_ramp,
            twist: s.slab_twist,
            tilt: s.slab_tilt,
            rise_time: s.slab_rise,
            rise_overshoot: s.slab_overshoot,
            settle: s.slab_settle,
            spring_rate: s.slab_spring,
            emerge_sink: s.slab_sink,
            birth_scale: s.slab_birth_scale,
            birth_fade: s.slab_birth_fade,
            breach_at: s.slab_breach,
            sink_depth: s.slab_retract_sink,
            randomness: g.randomness,
            ..GrowthParams::default()
        }
    }

    fn sync_uniforms(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.light_pulse = s.light_pulse;
        self.light_pulse_speed = s.light_pulse_speed;
        snow_slab_uniforms(s, g, c.direction).set(fx.shapes.get_mut(self.slabs.shape()));

        let powder = fx.particles.sys(self.powder);
        powder.set_gradient(s.color_powder_a, s.color_powder_b, s.color_powder_c, Some(s.color_powder_d));
        powder.u.gravity = Vec3::new(0.0, s.powder_rise, 0.0);
        powder.u.size_scale = s.powder_size * g.particle_size;
        powder.u.life_scale = s.powder_lifetime * 0.5 * g.particle_lifetime;
        powder.u.speed_scale = s.powder_speed * g.particle_speed;
        powder.u.opacity = s.powder_opacity * g.opacity;
        powder.u.turbulence = 0.4 * g.turbulence;

        let drift = fx.particles.sys(self.drift);
        drift.set_gradient(s.color_drift_a, s.color_drift_b, s.color_drift_c, Some(s.color_drift_d));
        drift.u.gravity = Vec3::new(0.0, s.drift_rise, 0.0);
        drift.u.size_scale = s.drift_size * g.particle_size * 7.0;
        drift.u.life_scale = s.drift_lifetime * 0.5 * g.particle_lifetime;
        drift.u.speed_scale = s.drift_speed * g.particle_speed;
        drift.u.opacity = g.opacity;
        drift.u.glow = 0.55 * g.glow;
        drift.u.turbulence = s.drift_turbulence * g.turbulence;

        let chunks = fx.particles.sys(self.chunks);
        chunks.set_gradient(s.color_chunk_a, s.color_chunk_b, s.color_chunk_c, Some(s.color_chunk_d));
        chunks.u.gravity = Vec3::new(0.0, s.chunk_gravity, 0.0);
        chunks.u.size_scale = s.chunk_size * g.particle_size * 7.0;
        chunks.u.life_scale = s.chunk_lifetime * 0.5 * g.particle_lifetime;
        chunks.u.speed_scale = g.particle_speed;
        chunks.u.opacity = g.opacity;
    }

    fn sync_fields(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let settle = Self::settle(s, c);

        self.heap.set_basis(c.origin, c.direction, c.side, c.length);
        self.heap.set_colors(HeapColors { fresh: s.color_fresh, settled: s.color_settled, face: s.color_face, deep: s.color_deep });
        self.heap_par = Self::fill_heap(s, g, settle);
        self.heap.update(fx, self.heap_now, &self.heap_par);

        self.slabs.sync_geometry(&slab_shape(s));
        self.slabs.update(fx, c.age, &Self::fill_growth(s, g, c), settle);
        for breach in self.slabs.take_breaches() {
            self.breach_fx(s, c, fx, &breach);
        }
    }

    /// The top of the youngest lobe, a little under it.
    fn crest_point(&self) -> Vec3 {
        let mut p = self.heap.front_point(self.heap_now, &self.heap_par);
        p.y += self.heap.crest_height(self.heap_now, &self.heap_par) * 0.6;
        p
    }

    /// The cast: a cold puff in front of the hand.
    fn muzzle_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let pos = (c.origin + c.direction * 0.6).with_y(0.3);
        fx.burst(
            BurstMode::Frost,
            pos,
            BurstOptions { radius: s.burst_size * 0.15, end_radius: s.burst_size * 0.5 * g.explosion_intensity, life: 0.55, intensity: s.burst_intensity * 0.6, opacity: 0.75, fresnel: 1.2, displace: 0.55, squash: 0.55, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );
        c.light_boost = s.light_intensity * 0.35 * g.explosion_intensity;
    }

    /// Chunks of crust thrown where a slab breaks the surface.
    fn breach_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, breach: &Breach) {
        let g = fx.g;
        fx.emit(
            self.chunks,
            (s.breach_chunks * g.particle_count).round() as usize,
            Emit {
                position: breach.position.with_y(0.08),
                radius: breach.radius * 0.7,
                direction: Some((c.direction * 0.6).with_y(1.0).normalize()),
                speed: s.chunk_speed,
                speed_variance: 0.8,
                spread: 0.9,
                size: 0.12,
                size_variance: 0.7,
                life: s.chunk_lifetime,
                life_variance: 0.5,
                spin: 7.0,
                ..default()
            },
        );
    }

    /// Powder boiling off the crest, and fine drift sifting up along the run behind it.
    fn flow_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;

        let powder_count = (self.powder_emitter.tick(dt, s.powder_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if powder_count > 0 {
            fx.emit(
                self.powder,
                powder_count,
                Emit {
                    position: self.crest_point(),
                    radius: s.heap_width * 0.55,
                    direction: Some((c.direction * 0.65).with_y(1.0).normalize()),
                    speed: s.powder_speed,
                    speed_variance: 0.75,
                    spread: 0.95,
                    size: 0.9,
                    size_variance: 0.5,
                    life: s.powder_lifetime,
                    life_variance: 0.45,
                    spin: 0.35,
                    ..default()
                },
            );
        }

        let drift_count = (self.drift_emitter.tick(dt, s.drift_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if drift_count > 0 {
            let k = fx.rand_range(0.15, 1.0);
            let position = self.crest_point() - c.direction * ((1.0 - k) * c.length * 0.35);
            fx.emit(
                self.drift,
                drift_count,
                Emit {
                    position,
                    radius: s.heap_width * 0.7,
                    direction: Some((c.direction * 0.35).with_y(1.0).normalize()),
                    speed: s.drift_speed,
                    speed_variance: 0.85,
                    spread: 1.0,
                    size: 0.07,
                    size_variance: 0.6,
                    life: s.drift_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }
    }
}

impl Ability for Avalanche {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let heap = DissolveField::new(fx, HeapOptions { along: HEAP_ALONG, across: HEAP_ACROSS, render_order: 3.0, name: Some("Avalanche:heap".into()) });
        // (The first slabs are the reference's defaults; `sync_geometry` remakes them from the
        // spell's settings on the first frame.)
        let slabs = GrowthField::new(fx, GrowthOptions { variants: SLAB_VARIANTS, capacity: MAX_SLABS, render_order: 2.0, cast_shadow: true, receive_shadow: true, ..GrowthOptions::new(Box::new(snow_slab_geometry), snow_slab_shape(), &SLAB_SHAPE) });

        let powder = fx.particles.get("avalanche.powder", ParticleOptions { capacity: 2600, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.2, ..default() });
        let u = &mut fx.particles.sys(powder).u;
        u.drag = 1.7;
        u.end_size = 3.4;
        u.size_in = 0.1;
        u.fade_in = 0.14;
        u.fade_out = 0.36;

        let drift = fx.particles.get("avalanche.drift", ParticleOptions { capacity: 2200, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(drift).u;
        u.drag = 1.5;
        u.end_size = 0.2;
        u.size_in = 0.05;
        u.fade_in = 0.08;
        u.fade_out = 0.36;

        let chunks = fx.particles.get("avalanche.chunks", ParticleOptions { capacity: 1400, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(chunks).u;
        u.drag = 0.28;
        u.end_size = 0.8;
        u.fade_out = 0.7;

        Avalanche {
            heap,
            slabs,
            powder,
            drift,
            chunks,
            powder_emitter: RateEmitter::default(),
            drift_emitter: RateEmitter::default(),
            seed: 0.0,
            heap_now: 0.0,
            landed_at: -1.0,
            heap_par: HeapParams::default(),
            light_pulse: 0.0,
            light_pulse_speed: 0.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.slabs.count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.1)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.settle_time.max(0.1)
    }

    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - self.light_pulse * (0.5 - 0.5 * (c.age * self.light_pulse_speed * TAU).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.powder_emitter.reset();
        self.drift_emitter.reset();
        self.heap_now = 0.0;
        self.landed_at = -1.0;
        self.seed = fx.rand() * 100.0;

        self.heap.roll(self.seed);
        self.slabs.plant(fx, MAX_SLABS.min(s.slab_count.round().max(0.0) as usize), s.slab_cluster);

        self.sync_uniforms(s, c, fx);
        self.sync_fields(s, c, fx);
        self.muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.heap_now += dt * self.throttle(s, c);

        self.sync_uniforms(s, c, fx);
        self.slabs.trigger_up_to(c.age, c.u, s.slab_stagger, s.slab_bias, false);
        self.sync_fields(s, c, fx);
        self.flow_fx(s, c, fx, dt, 1.0);

        c.position = self.crest_point();

        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.landed_at = c.age;
        self.slabs.trigger_up_to(c.age, 1.0, s.slab_stagger, s.slab_bias, true);

        let target = c.point_at(1.0);
        let pos = target.with_y(0.5);

        // The wall of thrown powder where the flow piles into itself.
        fx.burst(
            BurstMode::Frost,
            pos,
            BurstOptions { radius: s.burst_size * 0.3, end_radius: s.burst_size * g.explosion_intensity, life: 0.95, intensity: s.burst_intensity, opacity: 0.8, fresnel: 1.2, displace: 0.65, squash: 0.6, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );

        // The ring of blown snow across the floor.
        fx.decal(DecalType::Shockwave, target, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.8, width: 0.06, intensity: 0.7, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        // Powder and blocks off the pile-up.
        let direction = Some((c.direction * 0.4).with_y(1.0).normalize());
        fx.emit(
            self.powder,
            (s.impact_powder * g.particle_count).round() as usize,
            Emit { position: pos, radius: s.heap_width * 0.7, direction, speed: s.powder_speed * 2.4, speed_variance: 0.8, spread: 1.0, size: 1.5, size_variance: 0.55, life: s.powder_lifetime * 1.35, life_variance: 0.45, spin: 0.45, ..default() },
        );
        fx.emit(
            self.chunks,
            (s.impact_chunks * g.particle_count).round() as usize,
            Emit { position: pos, radius: s.heap_width * 0.45, direction, speed: s.chunk_speed * 2.1, speed_variance: 0.8, spread: 1.0, size: 0.16, size_variance: 0.55, life: s.chunk_lifetime * 1.3, life_variance: 0.45, spin: 10.0, ..default() },
        );

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.8 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.heap_now += dt * self.throttle(s, c);

        self.sync_uniforms(s, c, fx);
        self.sync_fields(s, c, fx);
        c.position = self.crest_point();

        let moving = self.throttle(s, c);
        self.flow_fx(s, c, fx, dt, moving * 0.85 + if t <= 1.0 { 0.15 } else { 0.05 });
        fx.rumble(s.rumble * moving * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.slabs.clear(fx);
        self.heap.reset(fx);
        self.heap_now = 0.0;
        self.landed_at = -1.0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Avalanche>("avalanche");
}
