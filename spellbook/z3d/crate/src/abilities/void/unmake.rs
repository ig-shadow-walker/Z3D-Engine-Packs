//! Unmake: a wall of dark stone blocks heaves up out of the floor behind a travelling front,
//! stands, and then comes apart into cubes that drift up and wink out, bigger cubes as it goes
//! (the reference's `UnmakeAbility`). The blocks are a growth field, their going is the cube
//! dissolve, and the trench they leave is a ground field.

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::math::lerp;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Unmake as Settings};
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::dissolve::{DISSOLVE_SLOTS, DissolveMode, DissolveParams, DissolveSpace, MAX_RUNGS, dissolve_uniforms};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::growth_field::{Breach, GrowthEmerge, GrowthField, GrowthGeometry, GrowthLayout, GrowthOptions, GrowthParams, growth_disrupt_uniforms};

/// The most blocks a cast.
const MAX_BLOCKS: usize = 160;

fx_uniforms! {
    pub struct MatterU {
        color_stone: Vec3,
        color_seam: Vec3,
        color_birth: Vec3,
        seam_cell: f32,
        seam_width: f32,
        seam_glow: f32,
        seam_ceiling: f32,
        seam_fade: f32,
        seam_grain: f32,
        grain_scale: f32,
        birth_flash: f32,
        stone_roughness: f32,
        stone_metalness: f32,
        disrupt_region: Vec4,
        disrupt_power: Vec4,
        disrupt_shard: Vec4,
        dis: [Vec4; DISSOLVE_SLOTS],
    }
}

/// A block on the unit shape: a cube with its corners rounded toward a sphere and chips knocked
/// out of it on a coarse lattice, dense enough for the dissolve to cut cubes out of.
/// `shape`: segments, round, chip, chip_scale.
fn block_geometry(variant: usize, shape: &[f32]) -> GrowthGeometry {
    let n = (shape[0].round() as usize).clamp(3, 18);
    let roundness = shape[1].clamp(0.0, 1.0);
    let chip = shape[2].clamp(0.0, 1.0);
    let chip_scale = shape[3].max(0.2);
    let seed = 5.7 + variant as f32 * 31.3;
    let hash3 = |x: f32, y: f32, z: f32| {
        let s = (x * 127.1 + y * 311.7 + z * 74.7 + seed).sin() * 43758.5453;
        s - s.floor()
    };

    // Each face: its normal, then the two directions across it.
    const FACES: [[f32; 9]; 6] = [
        [1.0, 0.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0],
        [0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0],
        [0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, -1.0, -1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
    ];
    let side = n + 1;
    let per_face = side * side;
    let mut positions: Vec<Vec3> = Vec::with_capacity(per_face * FACES.len());
    let mut indices: Vec<u32> = Vec::with_capacity(n * n * 6 * FACES.len());

    for (f, face) in FACES.iter().enumerate() {
        let normal = Vec3::new(face[0], face[1], face[2]);
        let across = Vec3::new(face[3], face[4], face[5]);
        let up = Vec3::new(face[6], face[7], face[8]);
        let base = (f * per_face) as u32;
        for j in 0..=n {
            let v = j as f32 / n as f32 - 0.5;
            for i in 0..=n {
                let u = i as f32 / n as f32 - 0.5;
                let mut p = normal * 0.5 + across * u + up * v;
                // Toward the sphere the cube sits in.
                p = p.lerp(p / p.length().max(1e-5) * 0.5, roundness);
                // Chips: whole lattice cells pushed in or out along the normal.
                let cell = (p * chip_scale).floor();
                let knock = (hash3(cell.x, cell.y, cell.z) - 0.62) * chip * 0.16;
                p += p / p.length().max(1e-5) * knock;
                positions.push(p + Vec3::new(0.0, 0.5, 0.0));
            }
        }
        for j in 0..n {
            for i in 0..n {
                let k = base + (j * side + i) as u32;
                let s = side as u32;
                indices.extend_from_slice(&[k, k + 1, k + s + 1, k, k + s + 1, k + s]);
            }
        }
    }
    GrowthGeometry { positions, normals: None, extra: None, indices }
}

/// The blocks' material (the reference's `createMatterMaterial`). Solid; drawn with the
/// see-through shapes so the engine's depth prepass (which draws a mesh as it stands) doesn't
/// hold the place of cubes that have drifted off.
fn matter_shape() -> ShapeDesc {
    let mut desc = shape_desc::<MatterU>("Unmake matter", Mesh::from(Triangle3d::default()), "abilities/void/unmake.wesl", include_str!("unmake.wesl"), FxBlend::Blend, true);
    desc.double_sided = false;
    desc.depth_write = true;
    desc
}

fn shape_numbers(s: &Settings) -> [f32; 4] {
    [s.block_segments, s.block_round, s.block_chip, s.block_chip_scale]
}

pub struct Unmake {
    field: GrowthField,
    /// The trench the wall came out of: a track with a mark under each block.
    trench: GroundField,
    chips: ParticleId,
    gloom: ParticleId,
    motes: ParticleId,
    chip_emitter: RateEmitter,
    gloom_emitter: RateEmitter,
    mote_emitter: RateEmitter,
    seed: f32,
}

impl Unmake {
    /// 0 while the wall stands, then 0..1 over `unmake_time`.
    fn progress(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate(c.fade_time / s.unmake_time.max(0.05))
    }

    /// Which rung of the ladder is letting go now.
    fn rung(s: &Settings, c: &CastCtx) -> f32 {
        let rungs = s.rungs.round().clamp(1.0, MAX_RUNGS as f32);
        (rungs - 1.0).min((Self::progress(s, c) * rungs).floor())
    }

    /// The chips grow with the cubes.
    fn chip_size(s: &Settings, c: &CastCtx) -> f32 {
        s.chip_size * 2f32.powf(Self::rung(s, c) * saturate(s.chip_rung_gain))
    }

    fn growth(s: &Settings, c: &CastCtx, fx: &Fx) -> GrowthParams {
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
            // A block is as wide as it is tall: one set of numbers sizes both.
            height_near: s.block_near,
            height: s.block_far,
            height_curve: s.block_curve,
            height_jitter: s.block_jitter,
            crown: s.crown,
            crown_power: s.crown_power,
            peak: s.peak,
            peak_width: s.peak_width,
            rubble: s.rubble,
            rubble_scale: s.rubble_scale,
            rubble_spread: s.rubble_spread,
            min_height: s.min_block,
            radius_near: s.block_near,
            radius2: s.block_far,
            radius_curve: s.block_curve,
            radius_jitter: s.block_jitter,
            min_radius: s.min_block,
            lean: s.lean,
            lean_jitter: s.lean_jitter,
            lean_ramp: s.lean_ramp,
            lean_forward: Some(s.lean_forward),
            lean_outward: s.lean_outward,
            twist: s.twist,
            tilt: s.tilt,
            base_height: 0.0,
            base_jitter: 0.0,
            rise_time: s.rise_time,
            rise_overshoot: s.rise_overshoot,
            settle: s.settle,
            spring_rate: s.spring_rate,
            emerge_sink: s.emerge_sink,
            birth_scale: s.birth_scale,
            birth_fade: s.birth_fade,
            breach_at: s.breach_at,
            sink_depth: 0.0,
            randomness: fx.g.randomness,
            ..default()
        }
    }

    fn dissolve(&self, s: &Settings, c: &CastCtx, fx: &Fx) -> DissolveParams {
        DissolveParams {
            progress: Self::progress(s, c),
            seed: self.seed,
            voxel: 1.0,
            cell: s.cell_size,
            rungs: s.rungs,
            take: s.take,
            span: s.span,
            block: s.blockiness,
            facet: s.facet,
            hold: s.hold,
            drift: s.drift,
            drift_bias: Vec3::new(0.0, s.drift_up, 0.0),
            lift: s.lift,
            gravity: s.gravity,
            tumble: s.tumble,
            wobble: s.wobble,
            wobble_rate: s.wobble_rate,
            erode: s.erode,
            noise_scale: s.noise_scale,
            warp: s.warp,
            edge: s.edge_width,
            bias: Vec3::ZERO,
            bias_amount: 0.0,
            color_edge: s.color_edge,
            color_ember: s.color_ember,
            glow: s.unmake_glow * fx.g.glow,
            ..DissolveParams::for_mode(DissolveMode::Voxel, DissolveSpace::Local)
        }
    }

    fn trench(&self, s: &Settings, c: &CastCtx, fx: &Fx, front: f32, fade: f32) -> GroundParams {
        let g = fx.g;
        GroundParams {
            centre: Some(c.origin),
            yaw: c.direction.x.atan2(c.direction.z),
            height: s.trench_height,
            length: c.length,
            // (A rut pads its quad by the radius: the trench's, not the cast's.)
            radius: s.trench_width * 2.2,
            width: s.trench_width,
            progress: front,
            grow: 1.0,
            recede: 0.0,
            fade,
            seed: self.seed,
            edge: s.trench_edge,
            ragged: s.trench_ragged,
            ragged_scale: s.trench_ragged_scale,
            warp: s.trench_warp,
            relief: s.trench_relief,
            normal_step: 0.07,
            ambient: s.trench_ambient,
            wrap: 0.5,
            specular: 0.2,
            gloss: 20.0,
            parallax: 0.25,
            depth: s.trench_depth,
            lift: s.trench_lift,
            thickness: s.trench_thickness,
            seam: 1.2,
            cell: 1.0,
            sharp: s.trench_sharp,
            detail: s.trench_detail,
            swirl: 0.2,
            speed: 1.0,
            flow: 0.0,
            wind_angle: 0.0,
            mark_life: s.trench_mark_life,
            mark_radius: s.trench_width,
            additive: false,
            emissive: s.trench_emissive * g.glow,
            opacity: s.trench_opacity,
            depth_fade: 0.4,
            color_base: s.color_trench,
            color_deep: s.color_trench_deep,
            color_edge: s.color_trench_edge,
            color_glow: s.color_trench_glow,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        }
    }

    /// Chips, and a gouge in the trench under a block as it breaks the surface.
    fn on_breach(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, breach: &Breach) {
        let along = saturate((breach.position - c.origin).dot(c.direction) / c.length);
        self.trench.mark(0.0, along, c.age, saturate(0.35 + breach.height / s.block_far.max(0.1)));

        fx.emit(
            self.chips,
            (s.breach_chips * fx.g.particle_count).round() as usize,
            Emit {
                position: breach.position.with_y(0.05),
                radius: breach.radius * 1.3,
                direction: Some((c.direction * 0.25).with_y(1.0).normalize()),
                speed: s.chip_speed,
                speed_variance: 0.75,
                spread: 0.8,
                size: s.chip_size,
                size_variance: 0.7,
                life: s.chip_lifetime,
                life_variance: 0.5,
                spin: 8.0,
                ..default()
            },
        );
    }

    /// Reads everything again. `front`: 0..1, how far the front has come; `fade`: 0..1 on the
    /// trench.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, front: f32, fade: f32) {
        let g = fx.g;
        let (disrupt_region, disrupt_power, disrupt_shard) = growth_disrupt_uniforms(fx);
        let dissolve = self.dissolve(s, c, fx);
        MatterU {
            color_stone: s.color_stone,
            color_seam: s.color_seam,
            color_birth: s.color_birth,
            // The seams are the lattice the dissolve cuts along.
            seam_cell: s.cell_size.max(0.01),
            seam_width: s.seam_width,
            seam_glow: s.seam_glow * g.glow,
            seam_ceiling: s.seam_ceiling,
            seam_fade: s.seam_fade,
            seam_grain: s.grain * g.shader_intensity,
            grain_scale: s.grain_scale * g.noise_frequency,
            birth_flash: s.birth_flash,
            stone_roughness: s.stone_roughness,
            stone_metalness: s.stone_metalness,
            disrupt_region,
            disrupt_power,
            disrupt_shard,
            dis: dissolve_uniforms(&dissolve),
        }
        .set(fx.shapes.get_mut(self.field.shape()));

        self.field.sync_geometry(&shape_numbers(s));
        // The shadows go with the matter: the blocks' shrink away as the dissolve runs.
        self.field.set_shadow_scale(1.0 - dissolve.progress * dissolve.progress);
        let growth = Self::growth(s, c, fx);
        self.field.update(fx, c.age, &growth, 0.0);
        for breach in self.field.take_breaches() {
            self.on_breach(s, c, fx, &breach);
        }
        let trench = self.trench(s, c, fx, front, fade);
        self.trench.update(fx, &trench);

        let chips = fx.particles.sys(self.chips);
        chips.set_gradient(s.color_chip_a, s.color_chip_b, s.color_chip_c, Some(s.color_chip_d));
        chips.u.gravity = Vec3::new(0.0, s.chip_gravity, 0.0);
        chips.u.size_scale = g.particle_size * 7.0;
        chips.u.life_scale = g.particle_lifetime;
        chips.u.speed_scale = g.particle_speed;
        chips.u.opacity = g.opacity;

        let gloom = fx.particles.sys(self.gloom);
        gloom.set_gradient(s.color_gloom_a, s.color_gloom_b, s.color_gloom_c, Some(s.color_gloom_d));
        gloom.u.gravity = Vec3::new(0.0, s.gloom_rise, 0.0);
        gloom.u.size_scale = s.gloom_size * g.particle_size;
        gloom.u.life_scale = s.gloom_lifetime * 0.5 * g.particle_lifetime;
        gloom.u.speed_scale = s.gloom_speed * g.particle_speed;
        gloom.u.opacity = s.gloom_opacity * g.opacity;
        gloom.u.turbulence = 0.4 * g.turbulence;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = s.unmake_glow * 0.7 * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;
    }

    /// Dark haze rolling off whatever part of the wall stands.
    fn gloom_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, reach: f32, scale: f32) {
        let count = (self.gloom_emitter.tick(dt, s.gloom_rate * scale, fx.g) as f32 * fx.g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let along = fx.rand() * reach.max(0.02);
        fx.emit(
            self.gloom,
            count,
            Emit {
                position: c.point_at(along).with_y(lerp(s.block_near, s.block_far, along) * 0.5),
                radius: lerp(s.width_near, s.width, along),
                direction: Some(Vec3::Y),
                speed: s.gloom_speed,
                speed_variance: 0.7,
                spread: 1.0,
                size: 0.85,
                size_variance: 0.5,
                life: s.gloom_lifetime,
                life_variance: 0.4,
                spin: 0.35,
                ..default()
            },
        );
    }

    /// What comes off the wall as it is unmade: chips the size of the cubes going, and motes.
    fn unmake_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let chip_count = (self.chip_emitter.tick(dt, s.chip_rate * scale, fx.g) as f32 * fx.g.particle_count).round() as usize;
        if chip_count > 0 {
            let along = fx.rand();
            let size = lerp(s.block_near, s.block_far, along);
            fx.emit(
                self.chips,
                chip_count,
                Emit {
                    position: c.point_at(along).with_y(size * 0.55),
                    radius: lerp(s.width_near, s.width, along),
                    direction: Some(Vec3::Y),
                    speed: s.chip_speed,
                    speed_variance: 0.85,
                    spread: 1.0,
                    size: Self::chip_size(s, c),
                    size_variance: 0.5,
                    life: s.chip_lifetime,
                    life_variance: 0.5,
                    spin: 9.0,
                    ..default()
                },
            );
        }

        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * scale, fx.g) as f32 * fx.g.particle_count).round() as usize;
        if mote_count > 0 {
            let along = fx.rand();
            fx.emit(
                self.motes,
                mote_count,
                Emit {
                    position: c.point_at(along).with_y(lerp(s.block_near, s.block_far, along) * 0.6),
                    radius: lerp(s.width_near, s.width, along) * 1.1,
                    direction: Some(Vec3::Y),
                    speed: s.mote_speed,
                    speed_variance: 0.8,
                    spread: 1.0,
                    size: s.mote_size,
                    size_variance: 0.6,
                    life: s.mote_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }
    }
}

impl Ability for Unmake {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // (The first shapes are the reference's defaults; `sync_geometry` remakes them from the
        // spell's settings on the first frame.)
        let field = GrowthField::new(fx, GrowthOptions { variants: 3, capacity: MAX_BLOCKS, render_order: 2.0, cast_shadow: true, receive_shadow: true, ..GrowthOptions::new(Box::new(block_geometry), matter_shape(), &[12.0, 0.22, 0.3, 3.2]) });
        let trench = GroundField::new(fx, GroundOptions { mode: GroundMode::Rut, marks: 16, additive: false, depth_test: true, name: Some("UnmakeTrench".into()), ..default() });

        // Stone chips, lit by the scene.
        let chips = fx.particles.get("unmake.chips", ParticleOptions { capacity: 2200, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(chips).u;
        u.drag = 0.3;
        u.end_size = 0.7;
        u.fade_out = 0.62;

        // Dark haze around the wall.
        let gloom = fx.particles.get("unmake.gloom", ParticleOptions { capacity: 1800, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.15, ..default() });
        let u = &mut fx.particles.sys(gloom).u;
        u.drag = 2.1;
        u.end_size = 2.6;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.36;

        // Motes of the ember's light, rising as the wall goes.
        let motes = fx.particles.get("unmake.motes", ParticleOptions { capacity: 1600, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.7;
        u.end_size = 0.12;
        u.size_in = 0.05;
        u.fade_in = 0.07;
        u.fade_out = 0.45;

        Unmake { field, trench, chips, gloom, motes, chip_emitter: RateEmitter::default(), gloom_emitter: RateEmitter::default(), mote_emitter: RateEmitter::default(), seed: 0.0 }
    }

    fn instance_count(&self) -> usize {
        self.field.count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.stand_time * g.lifetime).max(0.1)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        (s.unmake_time + s.settle_time).max(0.1)
    }

    /// Stone is steady.
    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        1.0
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.chip_emitter.reset();
        self.gloom_emitter.reset();
        self.mote_emitter.reset();
        self.seed = fx.rand() * 100.0;

        self.trench.clear_marks();
        self.trench.set_visible(fx, true);
        self.field.plant(fx, (s.block_count.round() as usize).clamp(1, MAX_BLOCKS), s.cluster_share);

        self.sync(s, c, fx, 0.0, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.field.trigger_up_to(c.age, c.u, s.rise_stagger, s.front_bias, false);
        self.sync(s, c, fx, c.u, 1.0);

        c.position = c.point_at(c.u).with_y(lerp(s.block_near, s.block_far, c.u) * 0.7);
        self.gloom_fx(s, c, fx, dt, c.u, 0.7);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        // Everything still buried goes up now, the cluster at the far end included.
        self.field.trigger_up_to(c.age, 1.0, s.rise_stagger, s.front_bias, true);

        fx.emit(
            self.chips,
            (s.impact_chips * g.particle_count).round() as usize,
            Emit {
                position: c.point_at(1.0).with_y(s.block_far * 0.4),
                radius: s.width * 0.9,
                direction: Some((c.direction * 0.3).with_y(1.0).normalize()),
                speed: s.chip_speed * 1.8,
                speed_variance: 0.8,
                spread: 0.9,
                size: s.chip_size * 1.4,
                size_variance: 0.75,
                life: s.chip_lifetime * 1.3,
                life_variance: 0.5,
                spin: 11.0,
                ..default()
            },
        );

        fx.shake(s.heave_shake * g.explosion_intensity * g.camera_shake);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, _t: f32) {
        let progress = Self::progress(s, c);
        // The trench stays most of the way through the settle: what is left when the wall isn't.
        let fade = 1.0 - saturate((c.fade_time - s.unmake_time) / s.settle_time.max(0.05)) * 0.85;
        self.sync(s, c, fx, 1.0, fade);

        c.position = c.point_at(0.6).with_y(s.block_far * (0.7 - 0.5 * progress));

        let running = if c.phase == CastPhase::Fade && progress < 1.0 { 0.4 + 0.6 * progress } else { 0.0 };
        self.unmake_fx(s, c, fx, dt, running);
        self.gloom_fx(s, c, fx, dt, 1.0, 0.35 + 0.65 * running);
        fx.rumble(if running > 0.0 { s.unmake_rumble } else { s.rumble } * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.field.clear(fx);
        self.trench.clear_marks();
        self.trench.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Unmake>("unmake");
}
