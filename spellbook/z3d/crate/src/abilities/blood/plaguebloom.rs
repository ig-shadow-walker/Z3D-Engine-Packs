//! Plague Bloom: a patch of ground that seeps, blisters and boils, under a dome of gas. The
//! pustules are one ground field, the stain under them another, the gas one volume; each
//! pustule that bursts vents a puff and a spatter exactly where the shader pops it.

use z3d_engine::prelude::*;

use crate::hull_block;
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Plaguebloom as Settings, SpellbookSettings};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::volume_hull::{HullShape, Medium, VolumeHull, VolumeHullOptions};

const TAU: f32 = std::f32::consts::TAU;

/// Where in a pustule's cycle it bursts: the ground field's own number.
const BURST_PHASE: f32 = 0.8;
/// The most cells looked at each way from the centre.
const MAX_CELL_SPAN: i32 = 14;
const MAX_VENTS_PER_FRAME: usize = 3;

// The ground field's cell hashes, in the shader's own single precision, so a vent lands on the
// pustule that bursts.
fn hash11(p: f32) -> f32 {
    let mut p = (p * 0.1031).fract_floor();
    p *= p + 33.33;
    p *= p + p;
    p.fract_floor()
}

fn hash21(p: f32) -> (f32, f32) {
    let mut x = (p * 0.1031).fract_floor();
    let mut y = (p * 0.103).fract_floor();
    let mut z = (p * 0.0973).fract_floor();
    let d = (x * (y + 33.33) + y * (z + 33.33)) + z * (x + 33.33);
    x += d;
    y += d;
    z += d;
    (((x + y) * z).fract_floor(), ((x + z) * y).fract_floor())
}

fn dot2(x: f32, y: f32, ax: f32, ay: f32) -> f32 {
    x * ax + y * ay
}

trait FractFloor {
    fn fract_floor(self) -> Self;
}

impl FractFloor for f32 {
    /// The shader's `fract`: never negative.
    fn fract_floor(self) -> f32 {
        self - self.floor()
    }
}

pub struct Plaguebloom {
    stain: GroundField,
    pustules: GroundField,
    cloud: VolumeHull,
    puffs: ParticleId,
    spatter: ParticleId,
    spores: ParticleId,
    spore_emitter: RateEmitter,
    seed: f32,
    boil_clock: f32,
    cells: usize,
    vents: usize,
    light_breath: f32,
    light_breath_speed: f32,
}

impl Plaguebloom {
    fn footprint(c: &CastCtx) -> Vec3 {
        c.point_at(1.0)
    }

    fn cell_pitch(s: &Settings) -> f32 {
        1.0 / s.gas_boil_scale.max(0.05)
    }

    fn boil_rate(s: &Settings, g: &SpellbookSettings) -> f32 {
        s.gas_boil_rate * g.noise_speed
    }

    /// `seep` is the travel, `boil` the rise after the impact, `disperse` the fade.
    fn sync_bloom(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, seep: f32, boil: f32, disperse: f32) {
        let g = fx.g;
        let centre = Self::footprint(c);
        self.light_breath = s.light_breath;
        self.light_breath_speed = s.light_breath_speed;

        let open = (seep * 0.5).max(boil);
        let gone = ease::in_quad(saturate(disperse));
        let density = (s.seep_density * seep * (1.0 - boil) + boil) * (1.0 - gone);
        let spread = s.cloud_spread * (0.5 + 0.5 * open) + s.disperse_spread * gone;
        let wide = (s.zone_radius * spread).max(0.05);
        let tall = (s.cloud_height * (0.28 + 0.72 * open)).max(0.05);

        self.cloud
            .place(Vec3::new(centre.x, s.cloud_lift + s.disperse_lift * gone, centre.z), None)
            .set_size(wide, tall, wide)
            .set_fade(fx, density)
            .sync(fx, &hull_block!(s, gas));

        let stain_grow = seep.max(boil);
        self.stain.update(
            fx,
            &GroundParams {
                centre: Some(centre),
                yaw: 0.0,
                height: s.stain_height,
                radius: (s.zone_radius * s.stain_spread).max(0.05),
                grow: stain_grow,
                recede: gone * s.stain_recede,
                seed: self.seed,
                edge: s.stain_edge,
                ragged: s.stain_ragged,
                ragged_scale: s.stain_ragged_scale,
                warp: s.stain_warp,
                relief: s.stain_relief,
                normal_step: s.stain_normal_step,
                ambient: s.stain_ambient,
                wrap: s.stain_wrap,
                specular: s.stain_specular,
                gloss: s.stain_gloss,
                parallax: s.stain_parallax,
                cell: s.stain_cell,
                thickness: s.stain_thickness,
                lift: s.stain_lift,
                depth: s.stain_depth,
                sharp: s.stain_sharp,
                detail: s.stain_detail,
                speed: s.stain_speed,
                flow: s.stain_flow,
                wind_angle: s.stain_wind_angle,
                additive: false,
                emissive: s.stain_emissive,
                opacity: s.stain_opacity,
                depth_fade: s.stain_depth_fade,
                fade: 1.0,
                color_base: s.stain_color_base,
                color_edge: s.stain_color_edge,
                color_glow: s.stain_color_glow,
                color_deep: s.stain_color_deep,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: g.opacity,
                ..default()
            },
        );
        self.stain.set_visible(fx, stain_grow > 0.004);

        self.pustules.update(
            fx,
            &GroundParams {
                centre: Some(centre),
                yaw: 0.0,
                height: s.pustule_height,
                radius: s.zone_radius.max(0.05),
                grow: boil,
                recede: gone,
                seed: self.seed,
                edge: s.pustule_edge,
                ragged: s.pustule_ragged,
                ragged_scale: s.pustule_ragged_scale,
                warp: s.pustule_warp,
                relief: s.pustule_relief,
                normal_step: s.pustule_normal_step,
                ambient: s.pustule_ambient,
                wrap: s.pustule_wrap,
                specular: s.pustule_specular,
                gloss: s.pustule_gloss,
                parallax: s.pustule_parallax,
                // The gas boils on the same cells at the same rate, so a blister of gas stands
                // over each pustule.
                cell: Self::cell_pitch(s),
                speed: s.gas_boil_rate,
                cell_jitter: s.pustule_jitter,
                seam: s.pustule_seam,
                thickness: s.pustule_seam,
                lift: s.pustule_lift,
                depth: s.pustule_depth,
                sharp: s.pustule_sharp,
                detail: s.pustule_detail,
                additive: false,
                emissive: s.pustule_emissive,
                opacity: s.pustule_opacity,
                depth_fade: s.pustule_depth_fade,
                fade: 1.0,
                color_base: s.pustule_color_base,
                color_edge: s.pustule_color_edge,
                color_glow: s.pustule_color_glow,
                color_deep: s.pustule_color_deep,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: g.opacity,
                ..default()
            },
        );
        self.pustules.set_visible(fx, boil > 0.004);

        let puffs = fx.particles.sys(self.puffs);
        puffs.set_gradient(s.color_puff_a, s.color_puff_b, s.color_puff_c, Some(s.color_puff_d));
        puffs.u.gravity = Vec3::new(0.0, s.puff_rise, 0.0);
        puffs.u.size_scale = s.puff_size * g.particle_size;
        puffs.u.life_scale = s.puff_lifetime * 0.5 * g.particle_lifetime;
        puffs.u.speed_scale = s.puff_speed * g.particle_speed;
        puffs.u.opacity = s.puff_opacity * g.opacity;
        puffs.u.turbulence = s.puff_turbulence * g.turbulence;

        let spatter = fx.particles.sys(self.spatter);
        spatter.set_gradient(s.color_spatter_a, s.color_spatter_b, s.color_spatter_c, Some(s.color_spatter_d));
        spatter.u.gravity = Vec3::new(0.0, s.spatter_gravity, 0.0);
        spatter.u.size_scale = s.spatter_size * g.particle_size * 7.0;
        spatter.u.life_scale = s.spatter_lifetime * 0.5 * g.particle_lifetime;
        spatter.u.speed_scale = s.spatter_speed * g.particle_speed;
        spatter.u.opacity = g.opacity;

        let spores = fx.particles.sys(self.spores);
        spores.set_gradient(s.color_spore_a, s.color_spore_b, s.color_spore_c, Some(s.color_spore_d));
        spores.u.gravity = Vec3::new(0.0, s.spore_rise, 0.0);
        spores.u.size_scale = s.spore_size * g.particle_size * 7.0;
        spores.u.life_scale = s.spore_lifetime * 0.5 * g.particle_lifetime;
        spores.u.speed_scale = s.spore_speed * g.particle_speed;
        spores.u.opacity = g.opacity;
        spores.u.glow = s.pustule_emissive * g.glow;
        spores.u.turbulence = s.spore_turbulence * g.turbulence;
    }

    /// Walks the pustule cells the shader draws and vents the ones that burst this frame.
    fn vent(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, boil: f32) {
        self.vents = 0;
        self.cells = 0;
        let g = fx.g;
        let now = fx.time;
        let prev = self.boil_clock;
        self.boil_clock = now;
        if boil <= 0.02 {
            return;
        }
        if !(now > prev) {
            return;
        }

        let cell = Self::cell_pitch(s);
        let rate_base = Self::boil_rate(s, g);
        let jitter = s.pustule_jitter;
        let share = s.vent_share;
        let radius = s.zone_radius.max(0.05) * boil;
        let radius_sq = (radius + cell) * (radius + cell);
        let span = MAX_CELL_SPAN.min((radius / cell).ceil() as i32 + 1);
        let centre = Self::footprint(c);

        let puff_count = (s.vent_puffs * g.particle_count).round().max(0.0) as usize;
        let spatter_count = (s.vent_spatter * g.particle_count).round().max(0.0) as usize;

        for j in -span..=span {
            for i in -span..=span {
                let cx = i as f32 * cell;
                let cz = j as f32 * cell;
                if cx * cx + cz * cz > radius_sq {
                    continue;
                }
                self.cells += 1;

                let id = hash11(dot2(i as f32, j as f32, 31.7, 57.1));
                if id > share {
                    continue;
                }

                // The cell's clock, as the shader counts it, shifted so a whole number passes at
                // the burst.
                let rate = rate_base * (0.55 + 0.9 * id);
                let bias = id * 7.13 + self.seed - BURST_PHASE;
                if (now * rate + bias).floor() <= (prev * rate + bias).floor() {
                    continue;
                }
                if self.vents >= MAX_VENTS_PER_FRAME {
                    continue;
                }

                let (hx, hy) = hash21(dot2(i as f32, j as f32, 7.13, 113.17));
                let sx = (i as f32 + lerp(0.5, hx, jitter)) * cell;
                let sz = (j as f32 + lerp(0.5, hy, jitter)) * cell;
                if sx * sx + sz * sz > radius * radius {
                    continue;
                }
                let position = Vec3::new(centre.x + sx, s.pustule_lift * 0.5, centre.z + sz);

                if puff_count > 0 {
                    fx.emit(
                        self.puffs,
                        puff_count,
                        Emit {
                            position,
                            radius: s.vent_radius,
                            direction: Some(Vec3::Y),
                            speed: 1.0,
                            speed_variance: 0.6,
                            spread: 0.75,
                            size: 0.6,
                            size_variance: 0.5,
                            life: s.puff_lifetime,
                            life_variance: 0.45,
                            spin: 0.25,
                            ..default()
                        },
                    );
                }
                if spatter_count > 0 {
                    fx.emit(
                        self.spatter,
                        spatter_count,
                        Emit {
                            position,
                            radius: s.vent_radius * 0.4,
                            direction: Some(Vec3::Y),
                            speed: 1.0,
                            speed_variance: 0.8,
                            spread: 0.85,
                            size: 0.12,
                            size_variance: 0.7,
                            life: s.spatter_lifetime,
                            life_variance: 0.5,
                            spin: 9.0,
                            ..default()
                        },
                    );
                }
                self.vents += 1;
            }
        }

        // Each burst flickers the light.
        c.light_boost = (c.light_boost + self.vents as f32 * s.vent_light).min(s.light_intensity);
    }

    fn spore_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, boil: f32) {
        let g = fx.g;
        let count = (self.spore_emitter.tick(dt, s.spore_rate * boil, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let centre = Self::footprint(c);
        fx.emit(
            self.spores,
            count,
            Emit {
                position: Vec3::new(centre.x, s.cloud_height * s.spore_ceiling * 0.5, centre.z),
                radius: s.zone_radius * s.spore_spread,
                direction: Some(Vec3::Y),
                speed: 1.0,
                speed_variance: 0.8,
                spread: 1.0,
                size: 0.1,
                size_variance: 0.7,
                life: s.spore_lifetime,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            },
        );
    }
}

impl Ability for Plaguebloom {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let stain = GroundField::new(fx, GroundOptions { mode: GroundMode::Pool, additive: false, render_order: Some(5.0), name: Some("plaguebloom.stain".into()), ..default() });
        let pustules = GroundField::new(fx, GroundOptions { mode: GroundMode::Pustule, additive: false, render_order: Some(6.0), name: Some("plaguebloom.pustules".into()), ..default() });
        let cloud = VolumeHull::new(fx, VolumeHullOptions { hull: HullShape::Dome, medium: Medium::GasBoil, max_steps: 48, render_order: 12.0, ..default() });

        // The gas a vent throws up.
        let puffs = fx.particles.get("plaguebloom.puff", ParticleOptions { capacity: 720, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 0.9, ..default() });
        let u = &mut fx.particles.sys(puffs).u;
        u.drag = 1.9;
        u.end_size = 3.4;
        u.size_in = 0.1;
        u.fade_in = 0.14;
        u.fade_out = 0.35;

        // The wet that goes with it.
        let spatter = fx.particles.get("plaguebloom.spatter", ParticleOptions { capacity: 480, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.2, ..default() });
        let u = &mut fx.particles.sys(spatter).u;
        u.drag = 0.4;
        u.end_size = 0.55;
        u.fade_out = 0.62;

        // Motes adrift in the cloud.
        let spores = fx.particles.get("plaguebloom.spore", ParticleOptions { capacity: 300, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(spores).u;
        u.drag = 1.5;
        u.end_size = 0.4;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.45;

        Plaguebloom { stain, pustules, cloud, puffs, spatter, spores, spore_emitter: RateEmitter::default(), seed: 0.0, boil_clock: 0.0, cells: 0, vents: 0, light_breath: 0.0, light_breath_speed: 0.0 }
    }

    fn instance_count(&self) -> usize {
        self.cells
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 + self.light_breath * (c.age * self.light_breath_speed * TAU).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.spore_emitter.reset();
        self.stain.clear_marks();
        self.pustules.clear_marks();
        self.seed = fx.rand() * 100.0;
        self.boil_clock = fx.time;
        self.cells = 0;
        self.vents = 0;
        self.sync_bloom(s, c, fx, 0.0, 0.0, 0.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, _dt: f32) {
        self.sync_bloom(s, c, fx, c.u, 0.0, 0.0);
        c.position = c.point_at(c.u).with_y(s.light_height);
        self.boil_clock = fx.time;
    }

    fn on_impact(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.boil_clock = fx.time;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let held = t <= 1.0;
        let boil = if held { ease::out_quad(saturate(t * self.impact_duration(s, fx.g) / s.rise_time.max(0.01))) } else { 1.0 };
        let disperse = if held { 0.0 } else { saturate(t - 1.0).powf(s.disperse_curve.max(0.05)) };

        self.sync_bloom(s, c, fx, 1.0, boil, disperse);
        self.vent(s, c, fx, boil * (1.0 - disperse));
        self.spore_fx(s, c, fx, dt, boil * (1.0 - disperse));

        c.position = Self::footprint(c).with_y(s.light_height);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.cloud.set_fade(fx, 0.0);
        self.stain.set_visible(fx, false);
        self.pustules.set_visible(fx, false);
        self.cells = 0;
        self.vents = 0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Plaguebloom>("plaguebloom");
}
