//! Sawline: a machined circular saw drops into the floor at the caster's feet and runs down the
//! aimed line, cutting a kerf and throwing a sheaf of sparks off the contact tangent; it grinds
//! at the far end, hurls glowing offcuts on its last bite, then dives into its own cut (the
//! reference's `SawlineAbility`).
//!
//! The sparks leave along the rim's velocity `ω × r` at the contact, which walks along the chord
//! where the circle crosses the floor (`contactPhase`). The blade spins far faster than it moves,
//! so it's a body of its own rather than a rolling projectile; the offcuts are a projectile.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Sawline as Settings, SpellbookSettings};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::hard_surface::{BrushMode, GrindContact, GrindParams, HardAxis, HardMesh, HardMeshOptions, HardShape, HardSurfaceMaterial, HardSurfaceParams, PlateShape, SawbladeShape, ShapeCache, blackbody_color, create_plate_geometry, hard_surface_shape, heat_to_kelvin};
use crate::vfx::projectile::{FlightMode, Projectile, ProjectileOptions, ProjectileParams, Stagger};

/// The most slugs the last bite throws (`offcutCount` is clamped to it).
const MAX_OFFCUTS: usize = 24;
/// The blade's tessellation, fixed (the reference's constants).
const FLANK_STEPS: f32 = 3.0;
const GULLET_STEPS: f32 = 3.0;
const SLOT_STEPS: f32 = 3.0;
const ARBOR_SEGMENTS: f32 = 20.0;

/// The cast's beats, all 0..1: how far the rim has sunk, how far through the exit it is, and the
/// kerf's opacity.
#[derive(Clone, Copy)]
struct Beats {
    cut: f32,
    dive: f32,
    fade: f32,
}

pub struct Sawline {
    cache: ShapeCache,
    saw: SawbladeShape,
    metal: HardSurfaceMaterial,
    slag: HardSurfaceMaterial,
    /// The blade, without and with a cast shadow (`bladeShadow` picks one).
    blades: [HardMesh; 2],
    kerf: GroundField,
    offcuts: Projectile,
    grind: GrindContact,
    sparks: ParticleId,
    grit: ParticleId,
    smoke: ParticleId,
    spark_emitter: RateEmitter,
    grit_emitter: RateEmitter,
    smoke_emitter: RateEmitter,
    /// True on the frames the rim is in the floor.
    cutting: bool,
    /// Rolled per cast.
    seed: f32,
    /// Metres of travel already posted to the kerf as contact samples.
    mark_distance: f32,
    b: Beats,
    hub: Vec3,
    contact: Vec3,
    /// `lightFlicker` and `lightFlickerSpeed`, kept for `light_shimmer`.
    flicker: f32,
    flicker_speed: f32,
}

impl Sawline {
    fn slug_shape(s: &Settings) -> PlateShape {
        PlateShape { width: s.slug_width, depth: s.slug_depth, thickness: s.slug_thickness, corner: s.slug_corner, bevel: s.slug_bevel, bolts: 0.0, axis: HardAxis::Y, ..default() }
    }

    /// The slug's rebuild key (the reference's `_slugKey`).
    fn slug_key(s: &Settings) -> String {
        (s.slug_width as f64 + s.slug_depth as f64 * 1e3 + s.slug_thickness as f64 * 1e6 + s.slug_corner as f64 * 1e9 + s.slug_bevel as f64 * 1e12).to_string()
    }

    fn blade_shape(&mut self, s: &Settings) -> SawbladeShape {
        let saw = &mut self.saw;
        saw.teeth = s.teeth.round().max(6.0);
        saw.rake = s.tooth_rake;
        saw.clearance = s.tooth_clearance;
        saw.gullet = s.tooth_gullet;
        saw.tip_land = s.tooth_land;
        saw.thickness = s.blade_thickness;
        saw.chamfer = s.blade_chamfer;
        saw.arbor = s.blade_arbor;
        saw.slots = s.blade_slots.round().max(0.0);
        saw.slot_depth = s.slot_depth;
        saw.slot_width = s.slot_width;
        saw.crease_angle = s.blade_crease;
        *saw
    }

    /// Half the blade's diameter, metres.
    fn radius(s: &Settings) -> f32 {
        (s.blade_diameter * 0.5).max(0.05)
    }

    /// How far off the cast line the blade has drifted `distance` metres out: two octaves, so it
    /// drifts rather than slaloms.
    fn wander_at(&self, s: &Settings, distance: f32) -> f32 {
        let a = distance * s.blade_wander_scale * TAU + self.seed;
        (a.sin() * 0.65 + (a * 2.3 + 1.7).sin() * 0.35) * s.blade_wander
    }

    /// How far down the line the blade is, 0..1.
    fn reach(c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel { c.u } else { 1.0 }
    }

    /// The hub: a rim `bite` under the floor puts it at `R − bite`, and the exit keeps sinking it.
    fn hub_point(&self, s: &Settings, c: &CastCtx) -> Vec3 {
        let reach = Self::reach(c);
        let mut out = c.point_at(reach) + c.side * self.wander_at(s, reach * c.length);
        out.y = Self::radius(s) - s.blade_bite * self.b.cut - s.blade_exit * self.b.dive;
        out
    }

    /// Works out the contact and hands it to the grind solver; false when the rim isn't in the
    /// floor at all.
    fn solve_grind(&mut self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> bool {
        let r = Self::radius(s);
        self.hub = self.hub_point(s, c);
        let hub_y = self.hub.y;
        if hub_y.abs() >= r {
            return false;
        }

        // The engagement chord: half of it is √(R² − hubY²).
        let half = (r * r - hub_y * hub_y).max(0.0).sqrt();
        let dx = half * s.contact_phase.clamp(-1.0, 1.0);

        // The true point on the arc, where ω × r is taken.
        let mut arc = self.hub + c.direction * dx;
        arc.y = hub_y - (r * r - dx * dx).max(0.0).sqrt();

        let spin_axis = (Quat::from_axis_angle(c.direction, s.blade_lean) * c.side).normalize();
        let rim = GrindContact::rim_velocity(spin_axis, s.blade_spin, arc, self.hub);

        // Sparks start at the mouth of the kerf, not its bottom.
        self.contact = arc;
        self.contact.y = self.contact.y.max(0.0);

        let p = Self::grind_params(s, g);
        self.grind.solve(self.contact, Vec3::Y, rim, &p);
        true
    }

    fn grind_params(s: &Settings, g: &SpellbookSettings) -> GrindParams {
        GrindParams {
            lift: s.grind_lift,
            bounce: s.grind_bounce,
            rise: s.grind_rise,
            speed_gain: s.grind_gain,
            // Not scaled by the global particle speed: the particles do that once already.
            speed_floor: s.grind_floor,
            speed_ceiling: s.grind_ceiling,
            fan: s.grind_fan,
            swing: s.grind_swing,
            graze: s.grind_graze,
            jets: s.grind_jets.round().max(1.0),
            spread: s.grind_spread,
            speed_variance: s.grind_variance * g.randomness,
            drift: s.grind_drift,
        }
    }

    /// The beats from the phase clock: `t` 0..1 through the impact phase, then 1..2 through the fade.
    fn resolve_beats(&mut self, s: &Settings, c: &CastCtx, t: f32) {
        let b = &mut self.b;
        if c.phase == CastPhase::Travel {
            b.cut = saturate(c.u / s.blade_bite_in.max(1e-3));
            b.dive = 0.0;
            b.fade = 1.0;
            return;
        }
        if t <= 1.0 {
            b.cut = 1.0;
            b.dive = 0.0;
            b.fade = 1.0;
            return;
        }
        let k = saturate(t - 1.0);
        b.cut = 1.0;
        // The blade hangs in the cut for a beat, then goes.
        b.dive = ease::in_quad(k);
        b.fade = 1.0 - ease::in_quad(k);
    }

    /// Everything that draws, from the live settings; the grind is solved first so the blade,
    /// sparks, kerf and light agree on where the cut is.
    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.flicker = s.light_flicker;
        self.flicker_speed = s.light_flicker_speed;
        self.cutting = self.solve_grind(s, c, g);
        self.sync_blade(s, c, fx);
        self.sync_kerf(s, c, fx);
        self.sync_offcuts(s, c, fx);
        self.sync_particles(s, fx);
        // The light rides the contact while there is one, and the hub after.
        c.position = if self.cutting { self.contact } else { self.hub };
    }

    fn sync_blade(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let shape = self.blade_shape(s);
        let geometry = self.cache.get(0, &HardShape::Sawblade(shape));

        // The unit blade sits on y = 0 with its hub half a diameter up.
        let diameter = s.blade_diameter.max(0.1);
        let mut position = self.hub;
        position.y -= diameter * 0.5;

        // lean · spin · base: base takes the blade's own +X (its arbor) onto the cast's side.
        let x = c.side;
        let y = Vec3::Y;
        let z = x.cross(y);
        let base = Quat::from_mat3(&Mat3::from_cols(x, y, z));
        let spin = Quat::from_axis_angle(c.side, s.blade_spin * c.age);
        let lean = Quat::from_axis_angle(c.direction, s.blade_lean);
        let transform = Transform { translation: position, rotation: lean * spin * base, scale: Vec3::splat(diameter) };

        // Heat follows engagement: a blade that isn't touching anything makes none.
        let heat = lerp(s.blade_heat_idle, s.blade_heat, saturate(self.b.cut) * if self.cutting { 1.0 } else { 0.0 });
        let mut p = HardSurfaceParams {
            color_metal: s.color_metal,
            color_deep: s.color_deep,
            color_scale: s.color_scale,
            color_polish: s.color_polish,
            color_spec: s.color_spec,
            roughness: s.steel_rough,
            metalness: s.steel_metalness,
            env_intensity: s.steel_env,
            // The grain runs round the blade (a surface-ground plate), about its own +X.
            brush: BrushMode::Circumferential,
            brush_axis_x: 1.0,
            brush_axis_y: 0.0,
            brush_axis_z: 0.0,
            anisotropy: s.brush_aniso,
            specular: s.brush_specular,
            grain: s.brush_grain,
            grain_scale: s.brush_grain_scale,
            grain_stretch: s.brush_grain_stretch,
            scale: s.mill_scale,
            scale_scale: s.mill_scale_patch,
            scale_sharp: s.mill_scale_sharp,
            pit: s.steel_pit,
            pit_scale: s.steel_pit_scale,
            wear: s.steel_wear,
            wear_grain: s.steel_wear_grain,
            heat,
            heat_cold: s.heat_cold,
            heat_hot: s.heat_hot,
            heat_ref: s.heat_ref,
            heat_exponent: s.heat_exponent,
            heat_glow: s.heat_glow,
            heat_tint: s.heat_tint,
            heat_edge: s.heat_edge,
            glow: g.glow,
            shader_intensity: g.shader_intensity,
            noise_frequency: g.noise_frequency,
        };
        self.metal.sync(&p);

        // The slugs: the same bag with their own colours, heat and a linear (rolled) grain.
        p.color_metal = s.color_slag_metal;
        p.color_deep = s.color_slag_deep;
        p.color_scale = s.color_slag_scale;
        p.color_polish = s.color_slag_polish;
        p.color_spec = s.color_slag_spec;
        p.roughness = s.slag_rough;
        p.metalness = s.slag_metalness;
        p.scale = s.slag_scale;
        p.pit = s.slag_pit;
        p.brush = BrushMode::Linear;
        p.brush_axis_x = 0.0;
        p.brush_axis_y = 1.0;
        p.brush_axis_z = 0.0;
        p.heat = s.slag_heat;
        p.heat_glow = s.slag_heat_glow;
        p.heat_tint = s.slag_heat_tint;
        self.slag.sync(&p);

        let shadowed = s.blade_shadow as usize;
        for (which, blade) in self.blades.iter_mut().enumerate() {
            blade.set_geometry(&geometry);
            blade.set_transform(transform);
            blade.count = if which == shadowed { 1 } else { 0 };
            blade.update(fx, &self.metal);
        }
    }

    /// The kerf: a rut the length of the cast.
    fn sync_kerf(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let params = GroundParams {
            centre: Some(c.origin),
            yaw: c.direction.x.atan2(c.direction.z),
            height: s.kerf_height,
            // A rut's radius only sizes the quad across the track.
            radius: s.kerf_width + s.kerf_thickness * 3.0 + s.kerf_wander,
            length: c.length,

            grow: 1.0,
            recede: 0.0,
            progress: Self::reach(c),
            fade: self.b.fade,
            seed: self.seed,

            edge: s.kerf_edge,
            ragged: 0.0,
            ragged_scale: s.kerf_wander_scale * g.noise_frequency,
            warp: 0.0,
            swirl: s.kerf_wander,

            relief: s.kerf_relief,
            normal_step: s.kerf_normal_step,
            ambient: s.kerf_ambient,
            wrap: s.kerf_wrap,
            specular: s.kerf_specular,
            gloss: s.kerf_gloss,
            parallax: s.kerf_parallax,

            width: s.kerf_width,
            depth: s.kerf_depth,
            lift: s.kerf_lift,
            sharp: s.kerf_sharp,
            thickness: s.kerf_thickness,
            seam: s.kerf_seam,
            detail: s.kerf_detail,

            mark_life: s.kerf_mark_life,
            mark_radius: s.kerf_mark_radius,

            additive: false,
            emissive: s.kerf_emissive * g.glow,
            opacity: s.kerf_opacity,
            depth_fade: s.kerf_depth_fade,
            color_base: s.color_kerf_base,
            color_edge: s.color_kerf_edge,
            color_glow: s.color_kerf_glow,
            color_deep: s.color_kerf_deep,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.kerf.update(fx, &params);
    }

    /// The offcuts. The basis is pinned to the cast line (launching from its far end), so slugs
    /// already in the air don't slide with the blade.
    fn sync_offcuts(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let p = ProjectileParams {
            mode: FlightMode::Arc,
            stagger: Stagger::Ripple,
            count: if c.phase == CastPhase::Travel { 0.0 } else { s.offcut_count.round().min(MAX_OFFCUTS as f32) },
            radius: s.offcut_radius,
            size_jitter: s.offcut_jitter * g.randomness,
            stretch: s.offcut_stretch,
            align: s.offcut_align,
            spin: s.offcut_spin * g.randomness,
            flash: s.offcut_flash,

            hand_forward: c.length,
            hand_side: self.wander_at(s, c.length),
            hand_height: (Self::radius(s) - s.blade_bite).max(0.06),
            land_height: s.offcut_radius * 0.5,
            land_in_zone: false,
            spread_side: s.offcut_spread_side,
            spread_forward: s.offcut_spread_forward,

            path_curve: s.offcut_curve,
            apex: s.offcut_apex,
            apex_curve: s.offcut_apex_curve,
            weave_side: 0.0,
            weave_up: 0.0,

            flight_time: s.offcut_flight,
            speed_jitter: s.offcut_flight_jitter * g.randomness,
            lead: s.offcut_lead,
            window: s.offcut_window,
            linger: s.offcut_linger,
            sink: s.offcut_sink,

            trail_span: s.trail_span,
            trail_burn: s.trail_burn,
            trail_width: s.trail_width,
            trail_taper: s.trail_taper,
            trail_lift: s.trail_lift,
            trail_opacity: s.trail_opacity * g.opacity,
            trail_glow: s.trail_glow * g.glow,
            trail_core: s.trail_core,
            trail_head_bias: s.trail_head_bias,
            trail_noise: s.trail_noise * g.noise_strength,
            trail_noise_scale: s.trail_noise_scale * g.noise_frequency,
            trail_noise_speed: s.trail_noise_speed * g.noise_speed,
            trail_soft_fade: s.trail_soft_fade,
            ..default()
        };

        let shape = Self::slug_shape(s);
        self.offcuts.sync_geometry(&Self::slug_key(s), || create_plate_geometry(&shape).mesh());
        self.offcuts.set_basis(c.origin, c.direction, c.side, c.length + s.offcut_throw);
        self.offcuts.set_trail_colors(s.color_trail_a, s.color_trail_b, s.color_trail_c, Some(s.color_trail_d));
        // Seconds since the last bite.
        self.offcuts.update(fx, c.impact_time + c.fade_time, &p);
        self.slag.set(fx.shapes.get_mut(self.offcuts.body()));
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
        sparks.u.glow = s.spark_glow * g.glow;
        sparks.u.stretch = s.spark_stretch;
        sparks.u.turbulence = 0.18 * g.turbulence;

        let grit = fx.particles.sys(self.grit);
        grit.set_gradient(s.color_grit_a, s.color_grit_b, s.color_grit_c, Some(s.color_grit_d));
        grit.u.gravity = Vec3::new(0.0, s.grit_gravity, 0.0);
        grit.u.size_scale = s.grit_size * g.particle_size * 7.0;
        grit.u.life_scale = s.grit_lifetime * 0.5 * g.particle_lifetime;
        grit.u.speed_scale = g.particle_speed;
        grit.u.opacity = g.opacity;

        let smoke = fx.particles.sys(self.smoke);
        smoke.set_gradient(s.color_smoke_a, s.color_smoke_b, s.color_smoke_c, Some(s.color_smoke_d));
        smoke.u.gravity = Vec3::new(0.0, s.smoke_rise, 0.0);
        smoke.u.size_scale = s.smoke_size * g.particle_size;
        smoke.u.life_scale = s.smoke_lifetime * 0.5 * g.particle_lifetime;
        smoke.u.speed_scale = s.smoke_speed * g.particle_speed;
        smoke.u.opacity = s.smoke_opacity * g.opacity;
        smoke.u.turbulence = 0.3 * g.turbulence;
    }

    /// The spark tint: steel's black-body colour at `sparkHeat`, let over white by `sparkTemper`.
    fn spark_tint(s: &Settings) -> Vec3 {
        let kelvin = heat_to_kelvin(s.spark_heat, s.heat_cold, s.heat_hot);
        Vec3::ONE.lerp(blackbody_color(kelvin), saturate(s.spark_temper))
    }

    /// The sheaf: one emit a jet, along the directions the grind solver worked out.
    fn grind_fx(&mut self, s: &Settings, fx: &mut Fx, dt: f32, scale: f32) {
        if !self.cutting {
            return;
        }
        let g = fx.g;
        let total = (self.spark_emitter.tick(dt, s.spark_rate * scale, g) as f32 * g.particle_count).round();
        if total <= 0.0 {
            return;
        }
        let jets = self.grind.jets;
        let per = (total / jets as f32).round().max(1.0) as usize;
        let tint = Self::spark_tint(s);
        for j in 0..jets {
            let mut emit = Emit { radius: s.grind_lift, size: 0.14, size_variance: 0.7, life: s.spark_lifetime, life_variance: 0.5, spin: 0.0, tint: Some(tint), ..default() };
            self.grind.jet(j, &mut emit);
            fx.emit(self.sparks, per, emit);
        }
    }

    /// Chips back along the reversed tangent, and dust straight up out of the kerf.
    fn spoil_fx(&mut self, s: &Settings, fx: &mut Fx, dt: f32, scale: f32) {
        if !self.cutting {
            return;
        }
        let g = fx.g;
        let grit_count = (self.grit_emitter.tick(dt, s.grit_rate * scale, g) as f32 * g.particle_count).round();
        if grit_count > 0.0 {
            let direction = (self.grind.direction * -0.45).with_y(0.85).normalize();
            fx.emit(
                self.grit,
                grit_count as usize,
                Emit { position: self.contact, radius: s.kerf_width * 1.6, direction: Some(direction), speed: s.grit_speed, speed_variance: 0.7, spread: 0.85, size: 0.12, size_variance: 0.7, life: s.grit_lifetime, life_variance: 0.45, spin: s.grit_spin, ..default() },
            );
        }

        let smoke_count = (self.smoke_emitter.tick(dt, s.smoke_rate * scale, g) as f32 * g.particle_count).round();
        if smoke_count > 0.0 {
            fx.emit(
                self.smoke,
                smoke_count as usize,
                Emit { position: self.contact.with_y(0.1), radius: s.kerf_width * 2.5, direction: Some(Vec3::Y), speed: s.smoke_speed, speed_variance: 0.65, spread: 0.9, size: 0.8, size_variance: 0.5, life: s.smoke_lifetime, life_variance: 0.4, spin: 0.35, ..default() },
            );
        }
    }

    /// Contact samples posted into the kerf as the blade advances.
    fn kerf_fx(&mut self, s: &Settings, c: &CastCtx) {
        let step = 1.0 / s.bite_rate.max(0.05);
        while c.front - self.mark_distance >= step {
            self.mark_distance += step;
            let along = saturate(self.mark_distance / c.length);
            // (The reference stamps these with the cast's age.)
            self.kerf.mark(0.0, along, c.age, saturate(self.b.cut));
        }
    }

    /// The blade landing and taking its first bite.
    fn drop_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = self.hub_point(s, c).with_y(0.05);

        fx.burst(
            BurstMode::Earth,
            position,
            BurstOptions { radius: s.drop_size * 0.25, end_radius: s.drop_size * g.explosion_intensity, life: 0.35, intensity: s.drop_intensity, opacity: 0.8, fresnel: 1.8, displace: 0.45, squash: 0.6, color_a: Some(s.color_drop_a), color_b: Some(s.color_drop_b), color_c: Some(s.color_drop_c), ..default() },
        );

        let direction = (c.direction * -0.5).with_y(0.6).normalize();
        fx.emit(
            self.sparks,
            (s.drop_sparks * g.particle_count).round() as usize,
            Emit {
                position,
                radius: 0.14,
                direction: Some(direction),
                speed: s.grind_floor.max(s.blade_spin.abs() * Self::radius(s) * s.grind_gain),
                speed_variance: 0.8,
                spread: 0.7,
                size: 0.16,
                size_variance: 0.7,
                life: s.spark_lifetime,
                life_variance: 0.5,
                spin: 0.0,
                tint: Some(Self::spark_tint(s)),
                ..default()
            },
        );

        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    /// Slugs that touched down this frame: a scorch and a spray each.
    fn land_offcuts(&mut self, s: &Settings, fx: &mut Fx) {
        let count = self.offcuts.arrival_count();
        if count == 0 {
            return;
        }
        let g = fx.g;
        let tint = Self::spark_tint(s);
        for k in 0..count {
            let position = self.offcuts.land_point(self.offcuts.arrivals[k]);
            let radius = s.scorch_radius * fx.rand_range(0.7, 1.3);
            fx.decal(DecalType::Scorch, position, DecalOptions { radius, life: s.scorch_life, intensity: s.scorch_intensity, color_a: Some(s.color_scorch), color_b: Some(s.color_ember), height: 0.015, ..default() });
            fx.emit(
                self.sparks,
                (s.offcut_land_sparks * g.particle_count).round() as usize,
                Emit { position, radius: s.offcut_radius, direction: Some(Vec3::Y), speed: s.grit_speed, speed_variance: 0.8, spread: 1.0, size: 0.12, size_variance: 0.7, life: s.spark_lifetime * 0.8, life_variance: 0.5, spin: 0.0, tint: Some(tint), ..default() },
            );
        }
    }
}

impl Ability for Sawline {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let mut cache = ShapeCache::new(2);
        let saw = SawbladeShape { axis: HardAxis::X, flank_steps: FLANK_STEPS, gullet_steps: GULLET_STEPS, slot_steps: SLOT_STEPS, arbor_segments: ARBOR_SEGMENTS, ..default() };
        let geometry = cache.get(0, &HardShape::Sawblade(saw));
        let blade = |fx: &mut Fx, name: &str, cast_shadow: bool| {
            let mut mesh = HardMesh::new(fx, HardMeshOptions { name: name.into(), capacity: 1, cast_shadow });
            mesh.set_geometry(&geometry);
            mesh.count = 0;
            mesh
        };
        let blades = [blade(fx, "Sawline:blade", false), blade(fx, "Sawline:blade (shadow)", true)];

        let mut kerf = GroundField::new(fx, GroundOptions { mode: GroundMode::Rut, marks: 16, additive: false, name: Some("Sawline:kerf".into()), ..default() });
        kerf.set_visible(fx, false);

        // The slugs: their own steel, made from the floor rather than the blade.
        let slug = PlateShape { bolts: 0.0, axis: HardAxis::Y, ..default() };
        let body = hard_surface_shape("Sawline:offcuts", create_plate_geometry(&slug).mesh(), false);
        let offcuts = Projectile::new(fx, body, ProjectileOptions { capacity: MAX_OFFCUTS, trail: true, trail_nodes: 24, trail_additive: true, render_order: 2.0, cast_shadow: false, name: Some("Sawline:offcuts".into()) });

        // Velocity-stretched streaks under a hard gravity: the drooping arc a grinder throws.
        let sparks = fx.particles.get("sawline.sparks", ParticleOptions { capacity: 4000, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(sparks).u;
        u.drag = 1.1;
        u.end_size = 0.2;
        u.size_in = 0.02;
        u.fade_in = 0.02;
        u.fade_out = 0.5;

        // Cold chips of floor, lit so they read as rubble against the sparks.
        let grit = fx.particles.get("sawline.grit", ParticleOptions { capacity: 1200, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(grit).u;
        u.drag = 0.35;
        u.end_size = 0.7;
        u.fade_out = 0.65;

        // Stone dust, not additive: it hides the sparks behind it.
        let smoke = fx.particles.get("sawline.smoke", ParticleOptions { capacity: 1400, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 1.8;
        u.end_size = 2.6;
        u.size_in = 0.14;
        u.fade_in = 0.18;
        u.fade_out = 0.32;

        Sawline {
            cache,
            saw,
            metal: HardSurfaceMaterial::new(false),
            slag: HardSurfaceMaterial::new(false),
            blades,
            kerf,
            offcuts,
            grind: GrindContact::new(),
            sparks,
            grit,
            smoke,
            spark_emitter: RateEmitter::default(),
            grit_emitter: RateEmitter::default(),
            smoke_emitter: RateEmitter::default(),
            cutting: false,
            seed: 0.0,
            mark_distance: 0.0,
            b: Beats { cut: 0.0, dive: 0.0, fade: 1.0 },
            hub: Vec3::ZERO,
            contact: Vec3::ZERO,
            flicker: 0.0,
            flicker_speed: 1.0,
        }
    }

    fn instance_count(&self) -> usize {
        1 + self.offcuts.count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// The light stutters at about tooth rate: a hashed step, not a wave.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        light_flicker(c.age, self.flicker, self.flicker_speed)
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.spark_emitter.reset();
        self.grit_emitter.reset();
        self.smoke_emitter.reset();
        self.mark_distance = 0.0;
        self.cutting = false;

        self.seed = fx.rand() * 100.0;

        self.offcuts.reset(fx);
        self.offcuts.roll(fx, Some(self.seed));
        self.kerf.clear_marks();
        self.kerf.set_visible(fx, true);

        self.resolve_beats(s, c, 0.0);
        self.sync(s, c, fx);
        self.drop_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.resolve_beats(s, c, 0.0);
        self.sync(s, c, fx);
        self.kerf_fx(s, c);
        self.grind_fx(s, fx, dt, 1.0);
        self.spoil_fx(s, fx, dt, 1.0);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    /// The last bite: the blade stalls at the end of the line and throws slugs.
    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.resolve_beats(s, c, 0.0);
        self.solve_grind(s, c, g);

        fx.burst(
            BurstMode::Earth,
            self.contact,
            BurstOptions { radius: s.bite_size * 0.2, end_radius: s.bite_size * g.explosion_intensity, life: 0.6, intensity: s.bite_intensity, opacity: 0.9, fresnel: 1.6, displace: 0.6, squash: 0.7, color_a: Some(s.color_bite_a), color_b: Some(s.color_bite_b), color_c: Some(s.color_bite_c), ..default() },
        );

        // The one-shot sheaf leaves along the same tangent as the stream.
        if self.cutting {
            let jets = self.grind.jets;
            let per = ((s.bite_sparks * g.particle_count) / jets as f32).round().max(1.0) as usize;
            let tint = Self::spark_tint(s);
            for j in 0..jets {
                let mut emit = Emit { radius: s.grind_lift * 2.0, size: 0.2, size_variance: 0.8, life: s.spark_lifetime * 1.5, life_variance: 0.6, spin: 0.0, tint: Some(tint), ..default() };
                self.grind.jet(j, &mut emit);
                fx.emit(self.sparks, per, emit);
            }
        }

        fx.shake(s.bite_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.bite_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.2 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.resolve_beats(s, c, t);
        self.sync(s, c, fx);

        // Thinned as the blade withdraws.
        let scale = 1.0 - ease::out_quad(self.b.dive);
        self.grind_fx(s, fx, dt, scale);
        self.spoil_fx(s, fx, dt, scale * 0.7);

        if t <= 1.0 {
            self.kerf_fx(s, c);
            fx.rumble(s.rumble * fx.g.camera_shake, dt);
        }

        self.land_offcuts(s, fx);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.offcuts.reset(fx);
        self.kerf.clear_marks();
        self.kerf.set_visible(fx, false);
        for blade in &mut self.blades {
            blade.count = 0;
            blade.update(fx, &self.metal);
        }
        self.cutting = false;
        self.mark_distance = 0.0;
    }
}

/// The reference's quantised light flicker: a hashed level per step.
fn light_flicker(age: f32, flicker: f32, speed: f32) -> f32 {
    let step = (age * speed.max(1.0)).floor() as f64;
    let noise = ((step * 91.7).sin() * 43758.5453).abs() % 1.0;
    1.0 - saturate(flicker) * noise as f32
}

pub fn register(r: &mut Registry) {
    r.add::<Sawline>("sawline");
}
