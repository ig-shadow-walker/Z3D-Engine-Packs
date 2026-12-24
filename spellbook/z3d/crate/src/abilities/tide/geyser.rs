//! Geyser: a vent opens, a column stands out of it, and the column comes back down as rain (the
//! reference's `GeyserAbility`).
//!
//! Four beats. The cast reaches the circle and a pool wells up. The vent blows: a column of water
//! stands to `jet_height` over `charge_time` and holds at full pressure for `hold_time`,
//! breathing. Then the pressure fails: the column collapses over `collapse_time` and, on that
//! frame, the water in the air is handed to a hundred drops. They arc over, come down, and each
//! one puts its own ripple into the pool it came out of.
//!
//! The rain is the column: every number it flies on is asked of the FUNNEL tube (`point_at`,
//! `radius_at`) at the moment of the pressure loss, and the ballistics follow from the inherited
//! velocity against `gravity`. There is no rain radius and no flight time setting.
//!
//! The order matters: column, then pool, then drops, then arrivals. A ripple is measured against
//! this frame's pool, and the drops read their launch off the column.
//!
//! A cast keeps a seed and two timestamps: the vent opening and the pressure failing.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::materials::geyser_drop::{geyser_drop_shape, geyser_drop_uniforms};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Geyser as Settings, SpellSettings, SpellbookSettings};
use crate::tube_block;
use crate::uniforms::Uniforms;
use crate::vfx::liquid_surface::{LiquidMode, LiquidOptions, LiquidParams, LiquidSurface};
use crate::vfx::projectile::{FlightMode, Projectile, ProjectileOptions, ProjectileParams, Stagger};
use crate::vfx::tube::{Tube, TubeOptions, TubePath, TubeState};

const TAU: f32 = std::f32::consts::TAU;

/// The most drops (`droplets` is held to it).
const MAX_DROPS: usize = 128;
/// Samples along the column: FUNNEL wants enough to keep the flare smooth.
const COLUMN_NODES: usize = 80;
/// Facets round the column's barrel.
const COLUMN_SIDES: usize = 26;
/// The vent pool's grid resolution.
const POOL_SEGMENTS: usize = 96;

/// One drop in unit space. The Projectile lays its +Y along the heading, so +Y is the blunt
/// leading end and -Y the point it is drawn out to behind.
fn drop_mesh(c: &Settings) -> Mesh {
    let facets = (c.drop_facets.round() as i32).clamp(4, 24) as usize;
    let rings = (c.drop_rings.round() as i32).clamp(3, 24) as usize;
    let taper = c.drop_taper.max(0.0);
    let pinch = c.drop_pinch.clamp(0.0, 0.9);

    let levels = rings + 1;
    let mut radii = vec![0.0f32; levels];
    let mut widest = 1e-4f32;
    for (i, radius) in radii.iter_mut().enumerate() {
        // 0 at the trailing point, 1 at the leading end.
        let u = i as f32 / rings as f32;
        let y = -1.0 + 2.0 * u;
        // An ellipsoid of revolution, dragged to a point behind and necked aft of the shoulder.
        let mut r = (1.0 - y * y).max(0.0).sqrt();
        r *= u.powf(taper);
        r *= 1.0 - pinch * (-((u - 0.34) / 0.22).powi(2)).exp();
        *radius = r.max(0.004);
        widest = widest.max(*radius);
    }
    // `drop_radius` is then the drop's real half-width.
    let scale = 1.0 / widest;

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(levels * facets);
    for (i, radius) in radii.iter().enumerate() {
        let y = -1.0 + (2.0 * i as f32) / rings as f32;
        let r = radius * scale;
        for f in 0..facets {
            let theta = (f as f32 / facets as f32) * TAU;
            positions.push([theta.cos() * r, y, theta.sin() * r]);
        }
    }
    let mut indices: Vec<u32> = Vec::with_capacity(rings * facets * 6);
    for i in 0..rings {
        for f in 0..facets {
            let next = (f + 1) % facets;
            let low_near = (i * facets + f) as u32;
            let low_far = (i * facets + next) as u32;
            let high_near = ((i + 1) * facets + f) as u32;
            let high_far = ((i + 1) * facets + next) as u32;
            indices.extend_from_slice(&[low_near, high_near, low_far, low_far, high_near, high_far]);
        }
    }

    // No normals: the Projectile works them out as three.js's computeVertexNormals does.
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// Everything `drop_mesh` reads: a change rebuilds the drop.
fn shape_key(c: &Settings) -> String {
    format!("{}|{}|{}|{}", c.drop_facets.round(), c.drop_rings.round(), c.drop_taper, c.drop_pinch)
}

/// The spell's settings as its own file has them: the drop made before any cast reads these.
fn file_settings() -> Settings {
    let mut s = Settings::default();
    if let Ok(table) = include_str!("../../../../assets/spells/geyser.spell.toml").parse::<toml::Table>()
        && let Some(t) = table.get("settings").and_then(|t| t.as_table())
    {
        s.apply(t);
    }
    s
}

pub struct Geyser {
    pool: LiquidSurface,
    column: Tube,
    drops: Projectile,
    spray: ParticleId,
    steam: ParticleId,
    grit: ParticleId,
    spray_emitter: RateEmitter,
    steam_emitter: RateEmitter,
    grit_emitter: RateEmitter,
    /// Rolled for each cast so two vents don't spit the same pattern.
    seed: f32,
    /// The cast's age when the vent opened, or -1.
    vent_at: f32,
    /// The cast's age when the pressure failed, or -1.
    blow_at: f32,
    /// The pressure loss, once.
    blown: bool,
    /// Drops drawn last frame.
    live: usize,
    /// 0..1 the column's pressure, worked out once a frame in `sync`.
    gate: f32,
    /// The column's collapse taper this frame (the state's `width_fade`).
    width_fade: f32,
}

impl Geyser {
    /// The centre of the footprint, the far end of the aimed line.
    fn vent_point(c: &CastCtx) -> Vec3 {
        c.point_at(1.0).with_y(0.0)
    }

    /// Seconds since the vent opened (-1 before). Measured across the phase boundary, because
    /// `charge_time + hold_time` can be dragged past `lifetime`.
    fn run_elapsed(&self, c: &CastCtx) -> f32 {
        if self.vent_at < 0.0 {
            return -1.0;
        }
        c.age - self.vent_at
    }

    /// 0..1 how far the column has stood up.
    fn rise(&self, s: &Settings, c: &CastCtx) -> f32 {
        let elapsed = self.run_elapsed(c);
        if elapsed < 0.0 {
            return 0.0;
        }
        ease::out_cubic(saturate(elapsed / s.charge_time.max(0.02)))
    }

    /// 0..1 how far the column has fallen back in since it lost pressure.
    fn collapse(&self, s: &Settings, c: &CastCtx) -> f32 {
        if !self.blown {
            return 0.0;
        }
        saturate((c.age - self.blow_at) / s.collapse_time.max(0.05))
    }

    /// 0..1 the pressure in the column now: the surge breathes the height, the width and every
    /// rate the vent throws at.
    fn pressure(&self, s: &Settings, c: &CastCtx) -> f32 {
        let elapsed = self.run_elapsed(c);
        if elapsed < 0.0 {
            return 0.0;
        }
        let breathe = 1.0 + s.surge * (elapsed * TAU * s.surge_rate).sin();
        saturate(self.rise(s, c) * (1.0 - ease::in_cubic(self.collapse(s, c))) * breathe)
    }

    /// 0..1 the pressure the column had on the frame it failed, from the two timestamps and the
    /// live `charge_time` (dragging the charge re-throws the rain in the air).
    fn blow_pressure(&self, s: &Settings) -> f32 {
        if !self.blown {
            return 0.0;
        }
        let elapsed = (self.blow_at - self.vent_at).max(0.0);
        ease::out_cubic(saturate(elapsed / s.charge_time.max(0.02)))
    }

    /// 0..1 how far the pool has welled up.
    fn fill(&self, s: &Settings, c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel {
            return saturate(s.pre_fill) * c.u;
        }
        let open = ease::out_cubic(saturate(self.run_elapsed(c) / s.vent_rise.max(0.02)));
        lerp(saturate(s.pre_fill), 1.0, open)
    }

    /// The column, the pool and the rain from the live settings, in that order.
    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let pressure = self.pressure(s, c);
        self.gate = pressure;
        let centre = Self::vent_point(c);

        // The column: from the vent up to whatever it has reached, retracting from the head
        // down as it falls in.
        let origin = centre.with_y(s.pool_height + s.jet_base);
        let collapse = self.collapse(s, c);
        let state = TubeState {
            origin: Some(origin),
            target: Some(origin.with_y(origin.y + s.jet_height.max(0.1))),
            side: Some(c.side),
            progress: self.rise(s, c) * (1.0 - ease::in_cubic(collapse)),
            fade: if c.phase == CastPhase::Travel { 0.0 } else { saturate(pressure * 1.4) },
            width_fade: lerp(1.0, s.jet_taper.max(0.01), collapse),
            seed: self.seed,
            time: self.run_elapsed(c).max(0.0),
            ..default()
        };
        self.width_fade = state.width_fade;
        self.column.sync(fx, &tube_block!(s, jet), &state);
        self.column.set_visible(fx, state.fade > 0.002 && state.progress > 0.002);

        // The pool.
        self.pool.set_placement(centre.with_y(s.pool_height), c.direction, Vec3::Y);
        let liquid = LiquidParams {
            size_x: s.zone_radius * 2.0,
            size_z: s.zone_radius * 2.0,
            fill: self.fill(s, c),
            round: s.round,
            edge_soft: s.edge_soft,
            edge_noise: s.edge_noise,
            edge_scale: s.edge_scale,
            seed: self.seed,
            opacity: s.pool_opacity * g.opacity,
            contact_fade: s.contact_fade,

            wave_amp_a: s.wave_amp_a,
            wave_amp_b: s.wave_amp_b,
            wave_amp_c: s.wave_amp_c,
            wave_amp_d: s.wave_amp_d,
            wave_length_a: s.wave_length_a,
            wave_length_b: s.wave_length_b,
            wave_length_c: s.wave_length_c,
            wave_length_d: s.wave_length_d,
            wave_speed_a: s.wave_speed_a,
            wave_speed_b: s.wave_speed_b,
            wave_speed_c: s.wave_speed_c,
            wave_speed_d: s.wave_speed_d,
            wave_angle_a: s.wave_angle_a,
            wave_angle_b: s.wave_angle_b,
            wave_angle_c: s.wave_angle_c,
            wave_angle_d: s.wave_angle_d,
            steepness: s.steepness,

            chop: s.chop,
            chop_scale: s.chop_scale * g.noise_frequency,
            chop_speed: s.chop_speed * g.noise_speed,
            detail: s.detail,
            detail_scale: s.detail_scale * g.noise_frequency,
            detail_speed: s.detail_speed * g.noise_speed,

            ripple_amp: s.ripple_amp,
            ripple_speed: s.ripple_speed,
            ripple_length: s.ripple_length,
            ripple_width: s.ripple_width,
            ripple_decay: s.ripple_decay,
            ripple_spread: s.ripple_spread,

            flow_angle: s.flow_angle,
            flow_speed: s.flow_speed,
            // The boil is the vent's own outflow: it lives and dies with the pressure.
            flow_radial: s.flow_radial * (0.25 + 0.75 * pressure),
            flow_radial_fall: s.flow_radial_fall,
            flow_eddy: s.flow_eddy,
            flow_eddy_scale: s.flow_eddy_scale * g.noise_frequency,
            flow_eddy_speed: s.flow_eddy_speed * g.noise_speed,
            flow_gravity: s.flow_gravity,

            foam: s.foam,
            foam_scale: s.foam_scale * g.noise_frequency,
            foam_sharp: s.foam_sharp,
            foam_crest: s.foam_crest,
            foam_speed: s.foam_speed,

            // The lava terms the module ships on: spring water has no skin, isn't self-lit and
            // has no glowing seams.
            crust: 0.0,
            emissive: 0.0,
            seam_glow: 0.0,
            melt_glow: 0.0,

            pool_depth: s.pool_depth,
            depth_tint: s.depth_tint,
            translucency: s.translucency,
            ambient: s.ambient,
            specular: s.specular,
            shininess: s.shininess,
            fresnel: s.fresnel * g.fresnel,
            env_intensity: s.env_intensity,
            sky_intensity: s.sky_intensity,
            glow: s.pool_glow * g.glow,
            normal_eps: s.normal_eps,

            color_deep: s.color_deep,
            color_shallow: s.color_shallow,
            color_foam: s.color_foam,
            color_spec: s.color_spec,
            color_sky: s.color_sky,
            ..default()
        };
        self.pool.update(fx, c.age, &liquid);
        self.pool.set_visible(fx, liquid.fill > 0.001 && liquid.opacity > 0.001);

        // The rain.
        self.sync_rain(s, c, fx, centre);

        // The particle systems.
        let spray = fx.particles.sys(self.spray);
        spray.set_gradient(s.color_spray_a, s.color_spray_b, s.color_spray_c, Some(s.color_spray_d));
        spray.u.gravity = Vec3::new(0.0, s.spray_gravity, 0.0);
        spray.u.size_scale = s.spray_size * g.particle_size * 7.0;
        spray.u.life_scale = s.spray_lifetime * 0.5 * g.particle_lifetime;
        spray.u.speed_scale = g.particle_speed;
        spray.u.opacity = g.opacity;
        spray.u.glow = s.pool_glow * 0.7 * g.glow;
        spray.u.turbulence = s.spray_turbulence * g.turbulence;

        let steam = fx.particles.sys(self.steam);
        steam.set_gradient(s.color_steam_a, s.color_steam_b, s.color_steam_c, Some(s.color_steam_d));
        steam.u.gravity = Vec3::new(0.0, s.steam_rise, 0.0);
        steam.u.size_scale = s.steam_size * g.particle_size;
        steam.u.life_scale = s.steam_lifetime * 0.5 * g.particle_lifetime;
        steam.u.speed_scale = s.steam_speed * g.particle_speed;
        steam.u.opacity = s.steam_opacity * g.opacity;
        steam.u.turbulence = 0.4 * g.turbulence;

        let grit = fx.particles.sys(self.grit);
        grit.set_gradient(s.color_grit_a, s.color_grit_b, s.color_grit_c, Some(s.color_grit_d));
        grit.u.gravity = Vec3::new(0.0, s.grit_gravity, 0.0);
        grit.u.size_scale = s.grit_size * g.particle_size * 7.0;
        grit.u.life_scale = s.grit_lifetime * 0.5 * g.particle_lifetime;
        grit.u.speed_scale = g.particle_speed;
        grit.u.opacity = g.opacity;

        // The light: over the cast while it travels, then riding the column.
        if c.phase == CastPhase::Travel {
            c.position = c.point_at(c.u).with_y(s.pool_height);
        } else {
            let p = self.column.point_at(saturate(s.light_ride));
            c.position = p.with_y(p.y + s.light_height);
        }
    }

    /// The whole flight, asked of the column: the launch is `point_at` and `radius_at`, the
    /// ballistics the inherited velocity against `gravity`.
    fn sync_rain(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, centre: Vec3) {
        let g = fx.g;
        let gravity = s.gravity.max(0.05);
        let seed_at = saturate(s.seed_at);

        // Where the water tears off and how wide the column is there. The collapse taper is
        // divided back out: the rain left a column still at full width.
        let head_y = self.column.point_at(seed_at).y;
        let seed_radius = self.column.radius_at(seed_at) / self.width_fade.max(1e-3);

        // What it is doing then: up, and around.
        let rise = (s.column_speed * self.blow_pressure(s)).max(0.0);
        let apex = (rise * rise) / (2.0 * gravity);
        let drop = (head_y - s.pool_height + apex).max(0.05);
        let flight = (rise / gravity + ((2.0 * drop) / gravity).sqrt()).max(0.05);
        let swirl = TAU * s.jet_spin.abs() * seed_radius * s.swirl_carry;

        let p = ProjectileParams {
            mode: FlightMode::Fall,
            stagger: Stagger::Hash,
            count: if self.blown { (s.droplets.round()).min(MAX_DROPS as f32) } else { 0.0 },
            radius: s.drop_radius,
            size_jitter: s.drop_size_jitter * g.randomness,
            stretch: s.drop_stretch,
            align: s.drop_align,
            spin: s.drop_spin,
            flash: s.drop_flash,

            // FALL leaves from `origin - direction * sky_back ± scatter` at `sky_height`: no
            // setback, the plume stands over the vent.
            sky_back: 0.0,
            sky_height: head_y,
            sky_scatter: seed_radius,

            land_height: s.pool_height,
            land_in_zone: true,
            // The ring: water on the rim is thrown outward for the whole flight.
            zone_radius: seed_radius + (swirl + s.spread_speed) * flight,
            zone_bias: s.drop_ring_bias.max(0.05),

            path_curve: s.drop_path_curve,
            apex,
            apex_curve: s.drop_apex_curve,
            // A ballistic drop doesn't weave.
            weave_side: 0.0,
            weave_up: 0.0,

            flight_time: flight,
            speed_jitter: s.drop_speed_jitter,
            lead: s.drop_lead,
            window: s.drop_window,
            fill_bias: s.drop_fill_bias,
            fill_scatter: s.drop_fill_scatter,
            hash_cell: s.drop_hash_cell,
            linger: s.drop_linger,
            sink: s.drop_sink,

            trail_span: s.trail_span,
            trail_burn: s.trail_burn,
            trail_width: s.trail_width,
            trail_taper: s.trail_taper,
            trail_lift: s.trail_lift,
            trail_opacity: s.trail_opacity * g.opacity,
            trail_glow: s.trail_glow * g.glow,
            trail_core: s.trail_core,
            trail_head_bias: s.trail_head_bias,
            trail_noise: s.trail_noise * g.turbulence,
            trail_noise_scale: s.trail_noise_scale * g.noise_frequency,
            trail_noise_speed: s.trail_noise_speed * g.noise_speed,
            trail_soft_fade: s.trail_soft_fade,
            ..default()
        };
        geyser_drop_uniforms(s, g).set(fx.shapes.get_mut(self.drops.body()));
        self.drops.set_trail_colors(s.color_trail_a, s.color_trail_b, s.color_trail_c, Some(s.color_trail_d));
        self.drops.sync_geometry(&shape_key(s), || drop_mesh(s));

        // A centimetre of line keeps the landing disc on the water it came out of.
        self.drops.set_basis(centre.with_y(s.pool_height), c.direction, c.side, 0.01);
        // Drop time starts when the pressure fails.
        let now = if self.blown { (c.age - self.blow_at).max(0.0) } else { 0.0 };
        self.drops.update(fx, now, &p);
        self.live = self.drops.count();

        // The arrivals, straight after the update.
        for k in 0..self.drops.arrival_count() {
            let index = self.drops.arrivals[k];
            let hit = self.drops.land_point(index);
            self.pool.ripple_at_world(hit, s.ripple_strength, Some(c.age));
            self.splash_fx(s, fx, hit);
        }
    }

    /// A point on the column's surface at height fraction `t`.
    fn column_point(&self, fx: &mut Fx, t: f32) -> Vec3 {
        let radius = self.column.radius_at(t);
        let bearing = fx.rand() * TAU;
        let p = self.column.point_at(t);
        Vec3::new(p.x + bearing.cos() * radius, p.y, p.z + bearing.sin() * radius)
    }

    /// Spray, steam and grit while the vent runs.
    fn vent_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let gate = self.gate;
        let centre = Self::vent_point(c);

        let spray_count = (self.spray_emitter.tick(dt, s.spray_rate * gate, g) as f32 * g.particle_count).round() as usize;
        if spray_count > 0 {
            // Off the barrel, crowded towards the head where the column is widest.
            let t = fx.rand().sqrt();
            let position = self.column_point(fx, t);
            fx.emit(self.spray, spray_count, Emit { position, radius: self.column.radius_at(t) * 0.35, direction: Some(Vec3::Y), speed: s.spray_speed * lerp(1.2, 0.45, t), speed_variance: 0.8, spread: lerp(0.25, 0.9, t), size: s.spray_size, size_variance: 0.7, life: s.spray_lifetime, life_variance: 0.5, spin: 0.0, ..default() });
        }

        // Steam keeps coming off the pool after the column has gone: gated on the pool.
        let steam_gate = self.fill(s, c);
        let steam_count = (self.steam_emitter.tick(dt, s.steam_rate * steam_gate, g) as f32 * g.particle_count).round() as usize;
        if steam_count > 0 {
            let bearing = fx.rand() * TAU;
            let radius = s.zone_radius * steam_gate * fx.rand().sqrt();
            let position = Vec3::new(centre.x + bearing.cos() * radius, s.pool_height, centre.z + bearing.sin() * radius);
            fx.emit(self.steam, steam_count, Emit { position, radius: s.zone_radius * 0.3, direction: Some(Vec3::Y), speed: s.steam_speed, speed_variance: 0.7, spread: 0.95, size: s.steam_size, size_variance: 0.5, life: s.steam_lifetime, life_variance: 0.4, spin: 0.3, ..default() });
        }

        let grit_count = (self.grit_emitter.tick(dt, s.grit_rate * gate, g) as f32 * g.particle_count).round() as usize;
        if grit_count > 0 {
            let position = self.column_point(fx, 0.04);
            fx.emit(self.grit, grit_count, Emit { position, radius: self.column.skirt_radius() * 0.6, direction: Some(Vec3::Y), speed: s.grit_speed, speed_variance: 0.85, spread: 0.35, size: s.grit_size, size_variance: 0.7, life: s.grit_lifetime, life_variance: 0.5, spin: 9.0, ..default() });
        }
    }

    /// The little crown one drop throws where it goes back in.
    fn splash_fx(&self, s: &Settings, fx: &mut Fx, point: Vec3) {
        let count = (s.splash_per_drop * fx.g.particle_count).round();
        if count <= 0.0 {
            return;
        }
        // Wide and shallow: a splash leaves sideways.
        fx.emit(
            self.spray,
            count as usize,
            Emit { position: point, radius: s.drop_radius * 1.6, direction: Some(Vec3::Y), speed: s.spray_speed * 0.5, speed_variance: 0.9, spread: 1.0, size: s.spray_size * 0.7, size_variance: 0.8, life: s.spray_lifetime * 0.6, life_variance: 0.5, spin: 0.0, ..default() },
        );
    }

    /// The pressure fails. All it keeps is a timestamp: the rain is re-derived every frame.
    fn blow(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.blown = true;
        self.blow_at = c.age;

        // The head of the column bursting as it stops being held up.
        let seed_at = saturate(s.seed_at);
        let head = self.column.point_at(seed_at);
        let head_radius = self.column.radius_at(seed_at);
        fx.burst(
            BurstMode::Water,
            head,
            BurstOptions {
                radius: head_radius,
                end_radius: s.burst_size * 1.3 * g.explosion_intensity,
                life: 0.65,
                intensity: s.burst_intensity * 0.8,
                opacity: 0.75,
                fresnel: 1.9,
                displace: 0.7,
                squash: 0.75,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        fx.emit(self.spray, (60.0 * g.particle_count).round() as usize, Emit { position: head, radius: head_radius, direction: Some(Vec3::Y), speed: s.spray_speed * 1.4, speed_variance: 0.9, spread: 1.0, size: s.spray_size, size_variance: 0.8, life: s.spray_lifetime * 1.2, life_variance: 0.6, spin: 0.0, ..default() });
    }
}

impl Ability for Geyser {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // The vent pool.
        let pool = LiquidSurface::new(fx, LiquidOptions { segments: POOL_SEGMENTS, mode: LiquidMode::Pool, depth_write: true, double_side: true, render_order: 3.0, name: "geyser.pool".into() });

        // The column.
        let column = Tube::new(fx, TubeOptions { path: TubePath::Funnel, prefix: "jet".into(), nodes: COLUMN_NODES, sides: COLUMN_SIDES, render_order: 11.0 });

        // The rain.
        let file = file_settings();
        let drops = Projectile::new(fx, geyser_drop_shape(drop_mesh(&file)), ProjectileOptions { capacity: MAX_DROPS, trail: true, trail_nodes: 22, trail_additive: true, render_order: 6.0, cast_shadow: false, ..default() });

        // The water shed off the column, and the splash under every landing.
        let spray = fx.particles.get("geyser.spray", ParticleOptions { capacity: 3200, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(spray).u;
        u.drag = 1.4;
        u.end_size = 0.28;
        u.size_in = 0.05;
        u.fade_in = 0.05;
        u.fade_out = 0.45;

        // The boil: not additive, so it hides the column behind it.
        let steam = fx.particles.get("geyser.steam", ParticleOptions { capacity: 1800, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(steam).u;
        u.drag = 1.9;
        u.end_size = 3.0;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.32;

        // What the vent tears out of the floor with the water.
        let grit = fx.particles.get("geyser.grit", ParticleOptions { capacity: 1200, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(grit).u;
        u.drag = 0.35;
        u.end_size = 0.6;
        u.fade_out = 0.65;

        Geyser {
            pool,
            column,
            drops,
            spray,
            steam,
            grit,
            spray_emitter: RateEmitter::default(),
            steam_emitter: RateEmitter::default(),
            grit_emitter: RateEmitter::default(),
            seed: 0.0,
            vent_at: -1.0,
            blow_at: -1.0,
            blown: false,
            live: 0,
            gate: 0.0,
            width_fade: 1.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    /// The vent runs for the whole of the impact.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.1)
    }

    /// The pool settling once the rain is down.
    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.1)
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.spray_emitter.reset();
        self.steam_emitter.reset();
        self.grit_emitter.reset();

        self.seed = fx.rand() * 100.0;
        self.vent_at = -1.0;
        self.blow_at = -1.0;
        self.blown = false;
        self.live = 0;
        self.gate = 0.0;

        self.pool.reset(fx);
        self.pool.set_visible(fx, true);
        self.drops.reset(fx);
        self.drops.roll(fx, Some(self.seed));
        self.column.set_visible(fx, false);

        self.sync(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx);
        self.vent_fx(s, c, fx, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        // The first of the two timestamps.
        self.vent_at = c.age;

        let centre = Self::vent_point(c);
        let surface = centre.with_y(s.pool_height);

        // The shell of spray as the vent lets go.
        fx.burst(
            BurstMode::Water,
            surface,
            BurstOptions {
                radius: s.burst_size * 0.2,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.7,
                intensity: s.burst_intensity,
                opacity: 0.85,
                fresnel: 1.7,
                displace: 0.6,
                squash: 0.6,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        // The ring across the floor.
        fx.decal(DecalType::Shockwave, centre, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.6, width: 0.06, intensity: 1.0, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        // Wet stone outside the waterline: evenly spaced with a jittered bearing.
        let marks = s.wet_marks.round().max(0.0) as usize;
        for i in 0..marks {
            let bearing = ((i as f32 + fx.rand_range(-0.35, 0.35)) / marks as f32) * TAU;
            let radius = s.zone_radius * fx.rand_range(0.9, 1.3);
            let pos = Vec3::new(centre.x + bearing.cos() * radius, 0.0, centre.z + bearing.sin() * radius);
            let size = s.wet_radius * fx.rand_range(0.7, 1.3);
            fx.decal(DecalType::Foam, pos, DecalOptions { radius: size, life: s.wet_life, intensity: s.wet_intensity, color_a: Some(s.color_wet), color_b: Some(s.color_wet_edge), height: 0.012, ..default() });
        }

        // The first throw out of the bore.
        let throw = Emit { position: surface, radius: s.zone_radius * 0.18, direction: Some(Vec3::Y), speed: s.spray_speed * 2.2, speed_variance: 0.9, spread: 0.5, size: s.spray_size * 1.2, size_variance: 0.8, life: s.spray_lifetime * 1.3, life_variance: 0.6, spin: 0.0, ..default() };
        fx.emit(self.spray, (70.0 * g.particle_count).round() as usize, throw);
        fx.emit(self.grit, (40.0 * g.particle_count).round() as usize, Emit { speed: s.grit_speed * 1.5, spread: 0.6, size: s.grit_size * 1.3, life: s.grit_lifetime, spin: 11.0, ..throw });

        fx.shake(s.vent_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.vent_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.9 * g.explosion_intensity;
    }

    /// Impact and fade are one beat: every clock here runs off the two timestamps.
    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, _t: f32) {
        if !self.blown && self.run_elapsed(c) >= s.charge_time + s.hold_time {
            self.blow(s, c, fx);
        }
        self.sync(s, c, fx);
        self.vent_fx(s, c, fx, dt);
        // The ground shakes while the column stands on it.
        fx.rumble(s.rumble * self.gate * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 0;
        self.gate = 0.0;
        self.blown = false;
        self.vent_at = -1.0;
        self.blow_at = -1.0;
        self.drops.reset(fx);
        self.pool.reset(fx);
        self.pool.set_visible(fx, false);
        self.column.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Geyser>("geyser");
}
