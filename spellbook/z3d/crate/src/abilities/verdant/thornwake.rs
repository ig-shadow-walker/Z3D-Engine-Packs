//! Thornwake: a bramble erupts along the aimed line (the reference's `ThornwakeAbility`). A
//! growth front runs the cast; curved, barbed thorns punch up out of the floor behind it on
//! staggered clocks, throwing soil and leaf; a knot of them closes over the impact point; the bed
//! stands, then withers back into the ground.
//!
//! Vines thread the thorns into one mass: each picks two standing thorns near each other (a
//! deterministic walk from two dice of its own) and hangs a sagging strand from low on one to
//! high on the other, worked out again every frame from where the thorns are now. They hang
//! slack while the field comes up and pull taut when the front lands. Twelve vines are three
//! `FilamentPaths` of four LINK roles each (a role carries one pair of anchors).

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::fx_uniforms;
use crate::math::{ease, hash11, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Thornwake as Settings};
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::filament_paths::{FilamentLook, FilamentOptions, FilamentPaths, MAX_FILAMENT_ROLES};
use crate::vfx::growth_field::{Breach, GrowthEmerge, GrowthField, GrowthGeometry, GrowthLayout, GrowthOptions, GrowthParams, growth_disrupt_uniforms};

/// The most thorns a cast.
const MAX_THORNS: usize = 96;
/// Distinct thorn silhouettes.
const VARIANTS: usize = 3;
/// Filament strips; each holds four vines.
const WEAVES: usize = 3;
const MAX_VINES: usize = WEAVES * MAX_FILAMENT_ROLES;
/// Parallel filaments one vine may carry.
const MAX_VINE_STRANDS: usize = 4;

/// The reference's first thorn: sides, taper, curve, barbs, barb length, barb tilt, barb spread,
/// roughness.
const THORN_SHAPE: [f32; 8] = [5.0, 2.3, 0.48, 3.0, 0.19, -0.5, 0.62, 0.34];

fx_uniforms! {
    pub struct BarkU {
        color_bark: Vec3,
        color_heart: Vec3,
        color_moss: Vec3,
        color_tip: Vec3,
        color_sap: Vec3,
        grain: f32,
        grain_scale: f32,
        moss: f32,
        moss_scale: f32,
        tip_start: f32,
        tip_sharp: f32,
        tip_glow: f32,
        taper: f32,
        barb_edge: f32,
        barb_span: f32,
        sap_glow: f32,
        glow: f32,
        opacity: f32,
        roughness: f32,
        disrupt_region: Vec4,
        disrupt_power: Vec4,
        disrupt_shard: Vec4,
    }
}

/// The reference's `hash11`, in double precision so the shapes match the reference's.
fn hash(n: f64) -> f64 {
    let s = (n * 127.1).sin() * 43758.5453123;
    s - s.floor()
}

/// Ring heights up the shaft, crowded low where the taper works.
const RING_T: [f64; 6] = [0.0, 0.1, 0.24, 0.42, 0.62, 0.82];

/// A tapered, swept, barbed spike on the unit shape (footprint within 0.5 of the axis, point at
/// 1). The axis drifts sideways by `curve` t^1.7 so the thorn hooks over; the radius is
/// 0.5 (1 - t)^taper, a needle with a thick heel; the barbs point back down the stem.
fn thorn_geometry(variant: usize, shape: &[f32]) -> GrowthGeometry {
    let tau = std::f64::consts::TAU;
    let seed = 3.7 + variant as f64 * 19.3;
    let n = |i: usize| shape[i] as f64;
    let (curve, barb_length, barb_tilt, barb_spread, rough) = (n(2), n(4), n(5), n(6), n(7));
    let faces = (n(0).round() as usize).clamp(3, 8);
    let barb_count = (n(3).round().max(0.0) as usize).min(5);
    let power = n(1).max(0.2);

    let bend = hash(seed * 1.77) * tau;
    let (bend_x, bend_z) = (bend.cos(), bend.sin());
    let shaft_radius = |t: f64| 0.5 * (1.0 - t).max(1e-4).powf(power);
    let drift = |t: f64| curve * 0.5 * t.powf(1.7);

    // Jittered once and shared by every ring, so the facets stay straight edges up the shaft.
    let angles: Vec<f64> = (0..faces)
        .map(|i| {
            let jitter = (hash(seed * 3.13 + i as f64 * 7.7) - 0.5) * (tau / faces as f64) * 0.5 * rough;
            (i as f64 / faces as f64) * tau + jitter
        })
        .collect();
    let rings: Vec<Vec<[f64; 3]>> = RING_T
        .iter()
        .enumerate()
        .map(|(ring_index, &t)| {
            let base_r = shaft_radius(t);
            let (dx, dz) = (bend_x * drift(t), bend_z * drift(t));
            let y = t + (hash(seed * 5.9 + ring_index as f64 * 2.3) - 0.5) * 0.05 * rough * if t > 0.0 { 1.0 } else { 0.0 };
            angles
                .iter()
                .enumerate()
                .map(|(i, &angle)| {
                    let wobble = 1.0 + (hash(seed * 11.1 + ring_index as f64 * 13.7 + i as f64 * 3.9) - 0.5) * rough * 1.2;
                    let r = (base_r * wobble).max(0.002);
                    [angle.cos() * r + dx, y, angle.sin() * r + dz]
                })
                .collect()
        })
        .collect();

    let apex = [bend_x * drift(1.0) + (hash(seed * 17.3) - 0.5) * 0.05 * rough, 1.0, bend_z * drift(1.0) + (hash(seed * 19.7) - 0.5) * 0.05 * rough];

    let mut positions: Vec<Vec3> = Vec::new();
    let mut push = |p: [f64; 3]| positions.push(Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32));

    for ring in 0..rings.len() - 1 {
        let (lower, upper) = (&rings[ring], &rings[ring + 1]);
        for i in 0..faces {
            let j = (i + 1) % faces;
            for p in [lower[i], lower[j], upper[i], lower[j], upper[j], upper[i]] {
                push(p);
            }
        }
    }
    let top = &rings[rings.len() - 1];
    let base = &rings[0];
    for i in 0..faces {
        let j = (i + 1) % faces;
        // The point, then the underside.
        for p in [top[i], top[j], apex, [0.0; 3], base[j], base[i]] {
            push(p);
        }
    }

    // The barbs, on golden-ratio bearings with a scatter (even spacing stacks into a helix).
    for k in 0..barb_count {
        let kf = k as f64;
        let roll = hash(seed * 23.7 + kf * 5.13);
        let t = 0.16 + 0.64 * ((kf + 0.3 + 0.4 * roll) / (barb_count.max(1) as f64));
        let bearing = (kf * 0.61803 + barb_spread * hash(seed * 31.1 + kf * 9.7)) * tau;
        let (cos, sin) = (bearing.cos(), bearing.sin());

        let shaft = shaft_radius(t);
        let cx = bend_x * drift(t) + cos * shaft * 0.75;
        let cy = t;
        let cz = bend_z * drift(t) + sin * shaft * 0.75;

        // Outward, then tipped towards the floor by the tilt.
        let dl = (cos * cos + barb_tilt * barb_tilt + sin * sin).sqrt();
        let dl = if dl == 0.0 { 1.0 } else { dl };
        let (dxx, dyy, dzz) = (cos / dl, barb_tilt / dl, sin / dl);

        let length = barb_length * (0.75 + 0.5 * hash(seed * 41.3 + kf * 3.7));
        let tip = [cx + dxx * length, cy + dyy * length, cz + dzz * length];

        let ul = (dzz * dzz + dxx * dxx).sqrt();
        let ul = if ul == 0.0 { 1.0 } else { ul };
        let (ux, uy, uz) = (-dzz / ul, 0.0, dxx / ul);
        let (vx, vy, vz) = (dyy * uz - dzz * uy, dzz * ux - dxx * uz, dxx * uy - dyy * ux);

        let root = (shaft * 0.55).max(0.012);
        let ring: Vec<[f64; 3]> = (0..3)
            .map(|i| {
                let a = (i as f64 / 3.0) * tau + roll * tau;
                let (ca, sa) = (a.cos() * root, a.sin() * root);
                [cx + ux * ca + vx * sa, cy + uy * ca + vy * sa, cz + uz * ca + vz * sa]
            })
            .collect();
        for i in 0..3 {
            let j = (i + 1) % 3;
            for p in [ring[i], ring[j], tip] {
                push(p);
            }
        }
    }

    GrowthGeometry::from_triangles(positions)
}

/// The thorns' material (the reference's `createBarkMaterial`): lit, see-through, front faces
/// only, writing depth.
fn bark_shape() -> ShapeDesc {
    let mut desc = shape_desc::<BarkU>("Thornwake thorns", Mesh::from(Triangle3d::default()), "abilities/verdant/thornwake.wesl", include_str!("thornwake.wesl"), FxBlend::Blend, true);
    desc.double_sided = false;
    desc.depth_write = true;
    desc
}

fn shape_numbers(s: &Settings) -> [f32; 8] {
    [s.thorn_sides, s.thorn_taper, s.thorn_curve, s.thorn_barbs, s.thorn_barb_length, s.thorn_barb_tilt, s.thorn_barb_spread, s.thorn_rough]
}

pub struct Thornwake {
    field: GrowthField,
    weaves: Vec<FilamentPaths>,
    chaff: ParticleId,
    motes: ParticleId,
    soil: ParticleId,
    chaff_emitter: RateEmitter,
    mote_emitter: RateEmitter,
    seed: f32,
    /// Which thorn each vine starts from, 0..1.
    vine_start: [f32; MAX_VINES],
    /// How far ahead each vine begins looking for a partner, 0..1.
    vine_step: [f32; MAX_VINES],
    /// The age each vine first had both ends clear, or -1.
    vine_time: [f32; MAX_VINES],
    live_strands: usize,
    /// The age the cinch is measured from: the impact.
    cinch_from: f32,
}

impl Thornwake {
    fn growth(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> GrowthParams {
        GrowthParams {
            layout: GrowthLayout::Line,
            emerge: GrowthEmerge::Push,
            origin: c.origin,
            direction: c.direction,
            side: c.side,
            length: c.length,
            width_near: s.width_near,
            width: s.width,
            width_curve: s.width_curve,
            front_bias: s.front_bias,
            clumping: s.clumping,
            scatter: s.scatter,
            cluster_radius: s.cluster_radius,
            height_near: s.height_near,
            height: s.height,
            height_curve: s.height_curve,
            height_jitter: s.height_jitter,
            crown: s.crown,
            crown_power: s.crown_power,
            peak: s.peak,
            peak_width: s.peak_width,
            rubble: s.rubble,
            rubble_scale: s.rubble_scale,
            rubble_spread: s.rubble_spread,
            radius_near: s.radius_near,
            radius2: s.radius2,
            radius_curve: s.radius_curve,
            radius_jitter: s.radius_jitter,
            lean: s.lean,
            lean_jitter: s.lean_jitter,
            lean_ramp: s.lean_ramp,
            lean_forward: Some(s.lean_forward),
            lean_outward: s.lean_outward,
            twist: s.twist,
            tilt: s.tilt,
            rise_time: s.rise_time,
            rise_overshoot: s.rise_overshoot,
            settle: s.settle,
            spring_rate: s.spring_rate,
            emerge_sink: s.emerge_sink,
            birth_scale: s.birth_scale,
            birth_fade: s.birth_fade,
            breach_at: s.breach_at,
            sink_depth: s.sink_depth,
            randomness: g.randomness,
            ..default()
        }
    }

    /// The shared filament look, from the `vine*` settings.
    fn look(s: &Settings, g: &SpellbookSettings) -> FilamentLook {
        FilamentLook {
            width: s.vine_width,
            glow_width: s.vine_glow_width,
            glow_opacity: s.vine_glow_opacity,
            jitter: s.vine_kink,
            jitter_scale: s.vine_kink_scale,
            octaves: s.vine_octaves,
            jitter_falloff: s.vine_kink_falloff,
            crawl: s.vine_crawl,
            pinch: s.vine_pinch,
            restrike: s.vine_restrike,
            flicker: s.vine_flicker,
            flicker_speed: s.vine_flicker_speed,
            strand_flash: s.vine_strand_flash,
            core_sharp: s.vine_core_sharp,
            glow_falloff: s.vine_glow_falloff,
            soft_fade: s.vine_soft_fade,
            opacity: s.vine_opacity,
            glow: s.vine_glow,
            color_core: s.color_vine_core,
            color_inner: s.color_vine_inner,
            color_outer: s.color_vine_outer,
            color_halo: s.color_vine_halo,
            randomness: g.randomness,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            glow_scale: g.glow,
        }
    }

    /// The palette and every shading control into the bark.
    fn sync_material(&self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;
        let (disrupt_region, disrupt_power, disrupt_shard) = growth_disrupt_uniforms(fx);
        BarkU {
            color_bark: s.color_bark,
            color_heart: s.color_heart,
            color_moss: s.color_moss,
            color_tip: s.color_tip,
            color_sap: s.color_sap,
            grain: s.bark_grain * g.shader_intensity,
            grain_scale: s.bark_grain_scale * g.noise_frequency,
            moss: s.moss_amount * g.shader_intensity,
            moss_scale: s.moss_scale * g.noise_frequency,
            tip_start: s.tip_start,
            tip_sharp: s.tip_sharp,
            tip_glow: s.tip_glow,
            // The shader rebuilds the shaft's profile from the same exponent as the geometry.
            taper: s.thorn_taper,
            barb_edge: s.barb_edge,
            barb_span: s.barb_span,
            sap_glow: s.sap_glow,
            glow: s.bark_glow * g.glow,
            opacity: s.bark_opacity * g.opacity,
            roughness: s.bark_rough,
            disrupt_region,
            disrupt_power,
            disrupt_shard,
        }
        .set(fx.shapes.get_mut(self.field.shape()));
    }

    /// Re-reads the settings and re-places every thorn, then handles the thorns that broke the
    /// surface this frame.
    fn sync_field(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, growth: &GrowthParams, retract: f32) {
        self.field.update(fx, c.age, growth, retract);
        // Sorted from the middle of the bed, so the vines and particles layer over it.
        fx.shapes.get_mut(self.field.shape()).transform.translation = c.point_at(0.5);
        for breach in self.field.take_breaches() {
            self.on_breach(s, fx, &breach);
        }
    }

    /// The height a share `grip` of the way up thorn `index` is now, riding the PUSH placement
    /// down while the thorn is still coming out of the ground.
    fn grip_height(&self, index: usize, emerge: f32, grip: f32, p: &GrowthParams) -> f32 {
        let height = self.field.height_of(index, p);
        let settled = emerge.clamp(0.0, 1.0);
        height * ((settled - 1.0) * p.emerge_sink + grip * settled)
    }

    /// Threads every vine again from where the thorns stand now. `fade`: 1 while the bramble
    /// stands, to 0 as it withers.
    fn sync_vines(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, growth: &GrowthParams, fade: f32) {
        let g = fx.g;
        let look = Self::look(s, g);

        let count = self.field.count();
        let wanted = (s.vines.round().max(0.0) as usize).min(MAX_VINES);
        let strands = s.vine_strands.round().clamp(1.0, MAX_VINE_STRANDS as f32);
        let reach = (s.vine_reach.round().max(1.0) as usize).min(MAX_THORNS - 1);
        let max_span = s.vine_max_span.max(0.05);
        let gate = s.vine_birth;
        let grow = s.vine_grow.max(0.02);

        // Slack while the field comes up; it cinches once the front has landed.
        let cinch = if c.phase == CastPhase::Travel {
            s.vine_taut
        } else {
            lerp(s.vine_taut, s.vine_cinch, ease::out_cubic(saturate((c.age - self.cinch_from) / s.cinch_time.max(0.02))))
        };

        let mut strand_total = 0;
        for v in 0..MAX_VINES {
            let (w, r) = (v / MAX_FILAMENT_ROLES, v % MAX_FILAMENT_ROLES);
            if v >= wanted || count < 2 {
                self.weaves[w].role(r).retire();
                self.vine_time[v] = -1.0;
                continue;
            }

            // Where it roots. A die on a thorn still buried walks back down the cast to the
            // nearest one standing, so the weave chases the front out.
            let mut a = (count - 1).min((self.vine_start[v] * count as f32).floor() as usize);
            let mut emerge_a = self.field.emergence_of(a, c.age, growth);
            let mut k = 1;
            while k < count && emerge_a < gate {
                a = (a + count - 1) % count;
                emerge_a = self.field.emergence_of(a, c.age, growth);
                k += 1;
            }
            if emerge_a < gate {
                self.weaves[w].role(r).retire();
                self.vine_time[v] = -1.0;
                continue;
            }

            // The partner: the first neighbour whose live span fits, starting at a die of its
            // own so vines rooted near each other don't all reach for the same one.
            let mut from = self.field.position_of(a, growth);
            from.y += self.grip_height(a, emerge_a, s.vine_grip_low, growth);

            let first = 1 + (self.vine_step[v] * reach as f32).floor() as usize;
            let mut to = None;
            for k in 0..reach {
                let offset = 1 + ((first - 1 + k) % reach);
                let candidate = (a + offset) % count;
                if candidate == a {
                    continue;
                }
                let e = self.field.emergence_of(candidate, c.age, growth);
                if e < gate {
                    continue;
                }
                let mut probe = self.field.position_of(candidate, growth);
                probe.y += self.grip_height(candidate, e, s.vine_grip_high, growth);
                if probe.distance(from) > max_span {
                    continue;
                }
                to = Some(probe);
                break;
            }
            let Some(to) = to else {
                self.weaves[w].role(r).retire();
                self.vine_time[v] = -1.0;
                continue;
            };

            // Stamped on the frame the pair first became threadable.
            if self.vine_time[v] < 0.0 {
                self.vine_time[v] = c.age;
            }
            let drawn = saturate((c.age - self.vine_time[v]) / grow);

            self.weaves[w]
                .role(r)
                .set_count(strands)
                .link(from, to, s.vine_slack, s.vine_curve, s.vine_swing, s.vine_swing_speed, saturate(cinch), s.vine_spread)
                .style(1.0, 1.0, 1.0, s.vine_ground_damp)
                .ends(s.vine_end_fade, s.vine_end_fade, s.vine_end_taper, s.vine_end_taper)
                .draw(drawn, s.vine_tip_length, s.vine_floor, s.vine_tip_glow * (1.0 - drawn));

            strand_total += strands as usize;
        }

        for (w, weave) in self.weaves.iter_mut().enumerate() {
            weave.sync(fx, &look, fade, self.seed + w as f32 * 3.1);
        }
        self.live_strands = strand_total;
    }

    /// One thorn breaking the surface: chips, litter and a split in the floor.
    fn on_breach(&mut self, s: &Settings, fx: &mut Fx, breach: &Breach) {
        let g = fx.g;
        let emit = Emit {
            position: breach.position,
            radius: breach.radius * 1.4,
            direction: Some(Vec3::Y),
            speed: s.soil_speed,
            speed_variance: 0.8,
            spread: 0.85,
            size: 0.1,
            size_variance: 0.7,
            life: s.soil_lifetime,
            life_variance: 0.5,
            spin: 9.0,
            ..default()
        };
        fx.emit(self.soil, (s.soil_breach * g.particle_count).round() as usize, emit);
        fx.emit(self.chaff, (s.chaff_breach * g.particle_count).round() as usize, Emit { speed: s.chaff_speed, spread: 1.0, size: 0.18, life: s.chaff_lifetime, spin: s.chaff_spin, ..emit });

        let radius = s.dust_radius * fx.rand_range(0.7, 1.3);
        fx.decal(DecalType::DustRing, breach.position, DecalOptions { radius, life: s.dust_life, intensity: s.dust_intensity, color_a: Some(s.color_dust_a), color_b: Some(s.color_dust_b), ..default() });

        // Only some breaches split the floor, or the corridor turns into a mat of cracks.
        if hash11(breach.index as f32 * 3.77 + self.seed) < s.crack_chance {
            let radius = s.crack_radius * fx.rand_range(0.7, 1.4);
            fx.decal(DecalType::Crack, breach.position, DecalOptions { radius, life: s.crack_life, width: s.crack_width, intensity: s.crack_intensity, color_a: Some(s.color_crack_a), color_b: Some(s.color_crack_b), ..default() });
        }
    }

    /// The steady shed off the standing bed, only from the part the front has passed.
    fn field_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let reach = if c.phase == CastPhase::Travel { c.u.max(0.03) } else { 1.0 };

        let chaff_count = (self.chaff_emitter.tick(dt, s.chaff_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if chaff_count > 0 {
            let along = fx.rand() * reach;
            let position = c.point_at(along).with_y(lerp(s.height_near, s.height, along) * 0.55);
            fx.emit(
                self.chaff,
                chaff_count,
                Emit {
                    position,
                    radius: lerp(s.width_near, s.width, along) * 1.1,
                    direction: Some(Vec3::Y),
                    speed: s.chaff_speed * 0.55,
                    speed_variance: 0.85,
                    spread: 1.0,
                    size: 0.16,
                    size_variance: 0.7,
                    life: s.chaff_lifetime,
                    life_variance: 0.5,
                    spin: s.chaff_spin,
                    ..default()
                },
            );
        }

        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            let along = fx.rand() * reach;
            let position = c.point_at(along).with_y(lerp(s.height_near, s.height, along) * 0.4);
            fx.emit(
                self.motes,
                mote_count,
                Emit {
                    position,
                    radius: lerp(s.width_near, s.width, along) * 1.3,
                    direction: Some(Vec3::Y),
                    speed: s.mote_speed,
                    speed_variance: 0.75,
                    spread: 1.0,
                    size: 0.09,
                    size_variance: 0.6,
                    life: s.mote_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }
    }

    fn sync_particles(&self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let chaff = fx.particles.sys(self.chaff);
        chaff.set_gradient(s.color_chaff_a, s.color_chaff_b, s.color_chaff_c, Some(s.color_chaff_d));
        chaff.u.gravity = Vec3::new(0.0, s.chaff_gravity, 0.0);
        chaff.u.size_scale = s.chaff_size * g.particle_size * 7.0;
        chaff.u.life_scale = s.chaff_lifetime * 0.5 * g.particle_lifetime;
        chaff.u.speed_scale = g.particle_speed;
        chaff.u.opacity = g.opacity;
        chaff.u.turbulence = 0.5 * g.turbulence;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = 0.8 * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let soil = fx.particles.sys(self.soil);
        soil.set_gradient(s.color_soil_a, s.color_soil_b, s.color_soil_c, Some(s.color_soil_d));
        soil.u.gravity = Vec3::new(0.0, s.soil_gravity, 0.0);
        soil.u.size_scale = s.soil_size * g.particle_size * 7.0;
        soil.u.life_scale = g.particle_lifetime;
        soil.u.speed_scale = g.particle_speed;
        soil.u.opacity = g.opacity;
    }
}

impl Ability for Thornwake {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // (The first shapes are the reference's defaults; `sync_geometry` remakes them from the
        // spell's settings on the first frame.)
        let field = GrowthField::new(fx, GrowthOptions { variants: VARIANTS, capacity: MAX_THORNS, render_order: 2.0, ..GrowthOptions::new(Box::new(thorn_geometry), bark_shape(), &THORN_SHAPE) });
        // Few samples: a vine is a metre or two of smooth sag.
        let weaves = (0..WEAVES).map(|_| FilamentPaths::new(fx, FilamentOptions { samples: 36, capacity: MAX_FILAMENT_ROLES * MAX_VINE_STRANDS, render_order: 10.0 })).collect();

        // Leaf and husk torn off the growth: matter, lit and not added.
        let chaff = fx.particles.get("thornwake.chaff", ParticleOptions { capacity: 2400, shape: ParticleShape::Leaf, additive: false, lit: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(chaff).u;
        u.drag = 1.9;
        u.end_size = 0.85;
        u.size_in = 0.05;
        u.fade_in = 0.06;
        u.fade_out = 0.45;

        // Spores lifting off the bed: added, curled, slow.
        let motes = fx.particles.get("thornwake.motes", ParticleOptions { capacity: 1800, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.5;
        u.end_size = 0.2;
        u.size_in = 0.08;
        u.fade_in = 0.12;
        u.fade_out = 0.5;

        // Soil kicked out of the hole a thorn came through.
        let soil = fx.particles.get("thornwake.soil", ParticleOptions { capacity: 1600, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(soil).u;
        u.drag = 0.4;
        u.end_size = 0.7;
        u.fade_out = 0.6;

        Thornwake {
            field,
            weaves,
            chaff,
            motes,
            soil,
            chaff_emitter: RateEmitter::default(),
            mote_emitter: RateEmitter::default(),
            seed: 0.0,
            vine_start: [0.0; MAX_VINES],
            vine_step: [0.0; MAX_VINES],
            vine_time: [-1.0; MAX_VINES],
            live_strands: 0,
            cinch_from: 1e9,
        }
    }

    fn instance_count(&self) -> usize {
        self.field.count() + self.live_strands
    }

    /// The bed stands after the front lands.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.1)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.1)
    }

    /// Growth doesn't gutter: a slow breath.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.88 + 0.12 * (c.age * 4.1).sin() * (c.age * 1.7).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.chaff_emitter.reset();
        self.mote_emitter.reset();
        self.seed = fx.rand() * 100.0;
        self.cinch_from = 1e9;
        for v in 0..MAX_VINES {
            self.vine_start[v] = fx.rand();
            self.vine_step[v] = fx.rand();
            self.vine_time[v] = -1.0;
        }

        self.field.plant(fx, (s.thorns.round().max(0.0) as usize).min(MAX_THORNS), s.cluster_share);

        self.field.sync_geometry(&shape_numbers(s));
        self.sync_material(s, fx);
        let growth = Self::growth(s, c, fx.g);
        self.sync_field(s, c, fx, &growth, 0.0);
        self.sync_vines(s, c, fx, &growth, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        let growth = Self::growth(s, c, fx.g);
        self.field.sync_geometry(&shape_numbers(s));
        self.sync_material(s, fx);
        self.sync_particles(s, fx);

        self.field.trigger_up_to(c.age, c.u, s.rise_stagger, s.front_bias, false);
        self.sync_field(s, c, fx, &growth, 0.0);
        self.sync_vines(s, c, fx, &growth, 1.0);

        self.field_fx(s, c, fx, dt, 1.0);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        // The knot at the end goes up now, and the weave starts pulling taut.
        self.field.trigger_up_to(c.age, 1.0, s.rise_stagger, s.front_bias, true);
        self.cinch_from = c.age;

        let target = c.point_at(1.0);
        let pos = target.with_y(s.height * 0.4);

        fx.burst(
            BurstMode::Storm,
            pos,
            BurstOptions { radius: s.burst_size * 0.25, end_radius: s.burst_size * g.explosion_intensity, life: 0.6, intensity: s.burst_intensity, opacity: 0.85, fresnel: 1.5, displace: 0.7, squash: 0.85, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() },
        );
        fx.decal(DecalType::Crack, target, DecalOptions { radius: s.crack_radius * 3.2, life: s.crack_life * 1.3, width: s.crack_width * 1.4, intensity: s.crack_intensity * 1.3, color_a: Some(s.color_crack_a), color_b: Some(s.color_crack_b), ..default() });
        fx.decal(DecalType::DustRing, target, DecalOptions { radius: s.dust_radius * 3.0, life: s.dust_life * 1.4, intensity: s.dust_intensity * 1.2, color_a: Some(s.color_dust_a), color_b: Some(s.color_dust_b), ..default() });

        let emit = Emit {
            position: pos,
            radius: s.cluster_radius,
            direction: Some(Vec3::Y),
            speed: s.chaff_speed * 1.8,
            speed_variance: 0.85,
            spread: 1.0,
            size: 0.2,
            size_variance: 0.8,
            life: s.chaff_lifetime * 1.3,
            life_variance: 0.6,
            spin: s.chaff_spin * 1.4,
            ..default()
        };
        fx.emit(self.chaff, (s.burst_chaff * g.particle_count).round() as usize, emit);
        fx.emit(self.soil, (s.burst_soil * g.particle_count).round() as usize, Emit { position: target, radius: s.cluster_radius * 0.7, speed: s.soil_speed * 1.6, size: 0.11, life: s.soil_lifetime * 1.2, spin: 11.0, ..emit });

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.6 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let growth = Self::growth(s, c, fx.g);
        self.field.sync_geometry(&shape_numbers(s));
        self.sync_material(s, fx);
        self.sync_particles(s, fx);

        // The field sinks on the second half; the vines go with it, fading out a moment ahead.
        let retract = if t <= 1.0 { 0.0 } else { saturate(t - 1.0) };
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(retract) };

        // Whatever the front never reached still comes up.
        self.field.trigger_up_to(c.age, 1.0, s.rise_stagger, s.front_bias, true);
        self.sync_field(s, c, fx, &growth, retract);
        self.sync_vines(s, c, fx, &growth, fade);

        self.field_fx(s, c, fx, dt, fade * if t <= 1.0 { 0.55 } else { 0.2 });

        // The light settles onto the knot at the far end.
        c.position = c.point_at(1.0).with_y(s.height * 0.35);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.field.clear(fx);
        for weave in &mut self.weaves {
            weave.clear(fx);
        }
        self.live_strands = 0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Thornwake>("thornwake");
}
