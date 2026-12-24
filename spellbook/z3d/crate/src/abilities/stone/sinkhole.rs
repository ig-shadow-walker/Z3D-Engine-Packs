//! Sinkhole: the ground cracks in a ring, drops out into a funnel with a black throat, swallows
//! the rock that falls into it and closes again (the reference's `SinkholeAbility`).
//!
//! The hole is real geometry: a disc of rings and spokes that a vertex shader sinks into a bowl.
//! A ground field draws the cracked apron round it, and a Projectile drops rock into the throat.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeId};

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::fx_uniforms;
use crate::geometry::{AsteroidOptions, create_asteroid_geometry};
use crate::math::ease;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Sinkhole as Settings, SpellbookSettings};
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::projectile::{FlightMode, Projectile, ProjectileOptions, ProjectileParams, Stagger};

use std::f32::consts::TAU;

/// The most rocks that fall in.
const MAX_CHUNKS: usize = 48;

/// A disc as a grid: `position.x` is the angle as a fraction of a turn, `position.y` runs from 0
/// at the centre to 1 at the edge.
fn funnel_mesh(spokes: usize, rings: usize) -> Mesh {
    let cols = spokes + 1;
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity((rings + 1) * cols);
    for r in 0..=rings {
        let u = r as f32 / rings as f32;
        for s in 0..=spokes {
            positions.push([s as f32 / spokes as f32, u, 0.0]);
        }
    }
    let mut indices: Vec<u32> = Vec::with_capacity(rings * spokes * 6);
    for r in 0..rings {
        for s in 0..spokes {
            let inner0 = (r * cols + s) as u32;
            let inner1 = inner0 + 1;
            let outer0 = inner0 + cols as u32;
            let outer1 = outer0 + 1;
            indices.extend_from_slice(&[inner0, outer0, outer1, inner0, outer1, inner1]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fx_uniforms! {
    /// The funnel's numbers (the reference's `funnelUniforms`).
    pub struct FunnelU {
        centre: Vec3,
        radius: f32,
        apron: f32,
        apron_fade: f32,
        depth: f32,
        drop: f32,
        wall_curve: f32,
        lip: f32,
        rough: f32,
        rough_scale: f32,
        calve: f32,
        calve_cells: f32,
        calve_drop: f32,
        spokes: f32,
        rings: f32,
        seed: f32,
        color_ground: Vec3,
        color_wall: Vec3,
        color_deep: Vec3,
        color_void: Vec3,
        color_lip: Vec3,
        ambient: f32,
        wrap: f32,
        specular: f32,
        gloss: f32,
        depth_tint: f32,
        strata: f32,
        strata_scale: f32,
        grit: f32,
        grit_scale: f32,
        throat: f32,
        rim_light: f32,
        opacity: f32,
        fade: f32,
    }
}

fx_uniforms! {
    /// The falling rock's numbers.
    pub struct ChunkU {
        color: Vec3,
        roughness: f32,
    }
}

pub struct Sinkhole {
    funnel: ShapeId,
    spokes: usize,
    rings: usize,
    /// The cracked ground round the hole.
    apron: GroundField,
    /// The rock that falls in.
    chunks: Projectile,
    dust: ParticleId,
    pebbles: ParticleId,
    dust_emitter: RateEmitter,
    pebble_emitter: RateEmitter,
    /// Rolled per cast.
    seed: f32,
    /// Has the floor gone?
    blown: bool,
}

impl Sinkhole {
    /// The middle of the hole, on the floor.
    fn centre_point(c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(0.0)
    }

    /// Rebuilds the disc when its resolution moves.
    fn sync_mesh(&mut self, s: &Settings, fx: &mut Fx) {
        let spokes = s.spokes.round().clamp(12.0, 96.0) as usize;
        let rings = s.rings.round().clamp(8.0, 64.0) as usize;
        if spokes == self.spokes && rings == self.rings {
            return;
        }
        fx.shapes.get_mut(self.funnel).set_mesh(funnel_mesh(spokes, rings));
        self.spokes = spokes;
        self.rings = rings;
    }

    fn sync_uniforms(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, drop: f32, calve: f32, fade: f32) {
        let g = fx.g;
        self.sync_mesh(s, fx);

        let shape = fx.shapes.get_mut(self.funnel);
        FunnelU {
            centre: Self::centre_point(c),
            radius: s.zone_radius.max(0.2),
            apron: s.apron,
            apron_fade: s.apron_fade,
            depth: s.depth,
            drop,
            wall_curve: s.wall_curve,
            lip: s.lip,
            rough: s.rough * g.shader_intensity,
            rough_scale: s.rough_scale * g.noise_frequency,
            calve,
            calve_cells: s.calve_cells.round().max(3.0),
            calve_drop: s.calve_drop,
            spokes: self.spokes as f32,
            rings: self.rings as f32,
            seed: self.seed,
            color_ground: s.color_ground,
            color_wall: s.color_wall,
            color_deep: s.color_deep,
            color_void: s.color_void,
            color_lip: s.color_lip,
            ambient: s.ambient,
            wrap: s.wrap,
            specular: s.specular,
            gloss: s.gloss,
            depth_tint: s.depth_tint,
            strata: s.strata * g.shader_intensity,
            strata_scale: s.strata_scale * g.noise_frequency,
            grit: s.grit * g.shader_intensity,
            grit_scale: s.grit_scale * g.noise_frequency,
            throat: s.throat,
            rim_light: s.rim_light * g.glow,
            opacity: s.opacity * g.opacity,
            fade,
        }
        .set(shape);
        shape.visible = fade > 0.003;
        // The shader places the funnel itself; this only says where it is for the draw order.
        shape.transform.translation = Self::centre_point(c);

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = s.dust_speed * g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = s.dust_turbulence * g.turbulence;

        let pebbles = fx.particles.sys(self.pebbles);
        pebbles.set_gradient(s.color_pebble_a, s.color_pebble_b, s.color_pebble_c, Some(s.color_pebble_d));
        pebbles.u.gravity = Vec3::new(0.0, s.pebble_gravity, 0.0);
        pebbles.u.size_scale = s.pebble_size * g.particle_size * 7.0;
        pebbles.u.life_scale = s.pebble_lifetime * 0.5 * g.particle_lifetime;
        pebbles.u.speed_scale = s.pebble_speed * g.particle_speed;
        pebbles.u.opacity = g.opacity;

        ChunkU { color: s.color_debris, roughness: s.debris_roughness }.set(fx.shapes.get_mut(self.chunks.body()));
    }

    fn sync_apron(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, grow: f32, fade: f32) {
        let g = fx.g;
        let params = GroundParams {
            centre: Some(Self::centre_point(c)),
            yaw: c.direction.x.atan2(c.direction.z),
            height: 0.02,
            radius: s.zone_radius.max(0.2),
            grow,
            fade,
            seed: self.seed,

            edge: s.field_edge,
            ragged: s.field_ragged,
            ragged_scale: s.field_ragged_scale,
            warp: s.field_warp,
            relief: s.field_relief,
            cell: s.field_cell,
            cell_jitter: s.field_cell_jitter,
            seam: s.field_seam,
            thickness: s.field_thickness,
            lift: s.field_lift,
            depth: s.field_depth,
            sharp: s.field_sharp,
            detail: s.field_detail,
            parallax: s.field_parallax,
            opacity: s.field_opacity,

            color_base: s.color_field_base,
            color_edge: s.color_field_edge,
            color_glow: s.color_field_glow,
            color_deep: s.color_field_deep,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.apron.update(fx, &params);
    }

    fn sync_chunks(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.chunks.set_basis(c.origin, c.direction, c.side, c.length);
        let params = ProjectileParams {
            mode: FlightMode::Fall,
            stagger: Stagger::Hash,
            count: (s.debris_count * g.particle_count).round().min(MAX_CHUNKS as f32),
            radius: s.debris_radius,
            size_jitter: s.debris_size_jitter,
            spin: s.debris_spin,
            align: 0.0,
            stretch: 1.0,
            flash: s.debris_flash,

            // From a ring above the rim...
            sky_back: s.debris_back - c.length,
            sky_height: s.debris_launch_height,
            sky_scatter: s.debris_spread * s.zone_radius,
            // ...into the throat, below the floor.
            zone_radius: s.debris_sink_spread * s.zone_radius,
            zone_bias: 0.5,
            land_height: -s.debris_sink_depth,
            land_in_zone: true,

            path_curve: s.debris_path_curve,
            apex: 0.0,
            weave_side: 0.0,
            weave_up: 0.0,

            flight_time: s.debris_flight_time,
            speed_jitter: s.debris_speed_jitter,
            lead: s.debris_lead,
            window: s.debris_window,
            fill_bias: s.debris_fill_bias,
            fill_scatter: s.debris_fill_scatter,
            hash_cell: s.debris_hash_cell,
            linger: 0.0,
            sink: 0.0,
            ..default()
        };
        self.chunks.update(fx, c.age, &params);
    }

    /// The floor goes.
    fn blast(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let centre = Self::centre_point(c);

        fx.burst(BurstMode::Earth, centre.with_y(0.35), BurstOptions { radius: s.burst_size * 0.3, end_radius: s.burst_size * g.explosion_intensity, life: 1.2, intensity: s.burst_intensity, opacity: 0.85, fresnel: 1.0, displace: 0.75, squash: 0.45, color_a: Some(s.color_burst_a), color_b: Some(s.color_burst_b), color_c: Some(s.color_burst_c), ..default() });

        fx.decal(DecalType::Shockwave, centre, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.8, width: 0.06, intensity: 0.8, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        fx.emit(self.dust, (s.blast_dust * g.particle_count).round() as usize, Emit { position: centre.with_y(0.25), radius: s.zone_radius * 0.95, direction: Some(Vec3::new(0.0, saturate(s.blast_lift), 0.0)), speed: s.blast_speed, speed_variance: 0.7, spread: 1.0, size: 1.5, size_variance: 0.6, life: s.dust_lifetime * 1.4, life_variance: 0.45, spin: 0.5, ..default() });

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.6 * g.explosion_intensity;
    }

    /// Dust off the hole and pebbles running down its wall while it is open.
    fn settle_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32, drop: f32) {
        let g = fx.g;
        if drop < 0.05 {
            return;
        }
        let centre = Self::centre_point(c);

        let dust_count = (self.dust_emitter.tick(dt, s.dust_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if dust_count > 0 {
            fx.emit(self.dust, dust_count, Emit { position: centre.with_y(0.2), radius: s.zone_radius * 0.8, direction: Some(Vec3::Y), speed: s.dust_speed, speed_variance: 0.75, spread: 0.9, size: 1.1, size_variance: 0.5, life: s.dust_lifetime, life_variance: 0.4, spin: 0.35, ..default() });
        }

        let pebble_count = (self.pebble_emitter.tick(dt, s.pebble_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if pebble_count > 0 {
            // From a band of the wall near the rim, down and in.
            let band = 1.0 - saturate(s.pebble_band) * fx.rand();
            let angle = fx.rand() * TAU;
            let r = s.zone_radius * band;
            let mut pos = Vec3::new(centre.x + angle.cos() * r, 0.0, centre.z + angle.sin() * r);
            pos.y = -s.depth * (1.0 - band).max(0.0).powf(s.wall_curve.max(0.05)) * drop;
            let inward = Vec3::new(centre.x - pos.x, 0.0, centre.z - pos.z).normalize_or_zero() * 0.45;
            let direction = inward.with_y(-1.0).normalize();
            fx.emit(self.pebbles, pebble_count, Emit { position: pos, radius: s.zone_radius * 0.06, direction: Some(direction), speed: s.pebble_speed, speed_variance: 0.7, spread: 0.4, size: 0.09, size_variance: 0.7, life: s.pebble_lifetime, life_variance: 0.5, spin: 9.0, ..default() });
        }
    }
}

impl Ability for Sinkhole {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // Drawn whatever is in front of it, and writing its own depth (the reference's
        // `depthFunc: AlwaysDepth` with depth write): the hole is below the floor it is cut into,
        // and what falls in has to be hidden by its walls, not by the floor.
        let mut funnel = shape_desc::<FunnelU>("sinkhole.funnel", funnel_mesh(56, 36), "abilities/stone/sinkhole.wesl", include_str!("sinkhole.wesl"), FxBlend::Blend, true);
        funnel.depth_always = true;
        funnel.depth_write = true;
        // After the apron (or the apron would pass the depth test over the hole) and before the
        // rock, the burst and the dust, which are then tested against the bowl.
        funnel.depth_bias = 3.0;
        let funnel = fx.shapes.add(funnel);
        fx.shapes.get_mut(funnel).visible = false;

        let apron = GroundField::new(fx, GroundOptions { mode: GroundMode::Funnel, additive: false, render_order: Some(2.0), name: Some("sinkhole.apron".into()), ..default() });

        let rock = create_asteroid_geometry(&AsteroidOptions { seed: 12.7, detail: 1.0, lumpiness: 0.34, noise_scale: 1.8, roughness: 0.22, cuts: 8.0, cut_depth: 0.3, craters: 3.0, crater_depth: 0.14, crater_size: 0.45 });
        let mut body = shape_desc::<ChunkU>("sinkhole.chunks", rock, "abilities/stone/sinkhole_chunk.wesl", include_str!("sinkhole_chunk.wesl"), FxBlend::Blend, true);
        body.double_sided = false;
        body.depth_write = true;
        // After the dust, wherever the camera stands: the engine adds the order to how far a
        // shape's middle is from the camera, and the dust's middle is not the rock's. The
        // reference's 12 (over the dust's 10) plus the spell's reach.
        let chunks = Projectile::new(fx, body, ProjectileOptions { capacity: MAX_CHUNKS, trail: false, render_order: 12.0 + 30.0, cast_shadow: false, ..default() });

        let dust = fx.particles.get("sinkhole.dust", ParticleOptions { capacity: 3000, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.3, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.0;
        u.end_size = 4.0;
        u.size_in = 0.1;
        u.fade_in = 0.12;
        u.fade_out = 0.34;

        let pebbles = fx.particles.get("sinkhole.pebbles", ParticleOptions { capacity: 1400, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.2, ..default() });
        let u = &mut fx.particles.sys(pebbles).u;
        u.drag = 0.2;
        u.end_size = 0.7;
        u.fade_out = 0.55;

        Sinkhole { funnel, spokes: 56, rings: 36, apron, chunks, dust, pebbles, dust_emitter: RateEmitter::default(), pebble_emitter: RateEmitter::default(), seed: 0.0, blown: false }
    }

    fn instance_count(&self) -> usize {
        self.chunks.count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.crack_time + s.drop_time + s.lifetime) * g.lifetime).max(0.2)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.sink_time.max(0.2)
    }

    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.9 + 0.1 * (c.age * 2.7).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.pebble_emitter.reset();
        self.blown = false;
        self.seed = fx.rand() * 100.0;
        self.chunks.roll(fx, Some(self.seed));
        self.chunks.reset(fx);

        self.apron.set_visible(fx, true);
        self.sync_uniforms(s, c, fx, 0.0, 0.0, 0.0);
        self.sync_apron(s, c, fx, 0.0, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync_uniforms(s, c, fx, 0.0, 0.0, 0.0);
        // The cracks run out across the zone as the cast travels.
        self.sync_apron(s, c, fx, c.u * 0.75, 1.0);
        self.sync_chunks(s, c, fx);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
        c.position = Self::centre_point(c);
    }

    fn on_impact(&mut self, _s: &Settings, c: &mut CastCtx, _fx: &mut Fx) {
        c.position = Self::centre_point(c);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let crack_time = s.crack_time.max(0.02);
        let drop_time = s.drop_time.max(0.02);
        let held = if c.phase == CastPhase::Impact { c.impact_time } else { self.impact_duration(s, fx.g) };

        let crack = saturate(held / crack_time);
        let drop = ease::in_out_cubic(saturate((held - crack_time) / drop_time));
        let calve = saturate(s.calve) * saturate((held - crack_time * 0.55) / (drop_time * 1.5));

        // Closing: the bowl rises back first, then the whole thing fades.
        let mut fade = 1.0;
        let mut open = drop;
        if c.phase == CastPhase::Fade {
            let shut = saturate(c.fade_time / s.sink_time.max(0.05));
            open = drop * (1.0 - ease::in_cubic(shut));
            fade = 1.0 - ease::in_quad(saturate((shut - 0.55) / 0.45));
        }

        self.sync_uniforms(s, c, fx, open, calve, fade);
        self.sync_apron(s, c, fx, 1.0, fade);
        self.sync_chunks(s, c, fx);

        if !self.blown && drop > 0.06 {
            self.blown = true;
            self.blast(s, c, fx);
        }

        let shake = if c.phase == CastPhase::Impact { s.settle_shake } else { s.settle_shake * (2.0 - t) };
        fx.rumble(shake * (0.4 + 0.6 * crack) * open * fx.g.camera_shake, dt);

        self.settle_fx(s, c, fx, dt, fade * if t <= 1.0 { 1.0 } else { 0.35 }, open);
        c.position = Self::centre_point(c);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.chunks.reset(fx);
        self.apron.set_visible(fx, false);
        fx.shapes.get_mut(self.funnel).visible = false;
        self.blown = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Sinkhole>("sinkhole");
}
