//! Rolling Ruin: a boulder rolls down the cast line gouging a rut, and breaks apart on arrival
//! (the reference's `BoulderAbility`).
//!
//! The rock is one rolling Projectile body with no trail: what it leaves behind is the rut, a
//! ground field fed a force sample every step of the cast. Where it is pressing and how hard
//! come off the projectile each frame and drive the dust, the chips and the rumble. At the end
//! of the line it is swapped for a ShatterField burst of cut rock that carries on down the line.

use z3d_engine::prelude::*;
use z3d_engine::vfx::FxBlend;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::fx_uniforms;
use crate::geometry::{AsteroidOptions, create_asteroid_geometry};
use crate::math::ease;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Boulder as Settings, SpellSettings, SpellbookSettings};
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::projectile::{FlightMode, Projectile, ProjectileOptions, ProjectileParams, Stagger};
use crate::vfx::shatter_field::{ShatterField, ShatterLayout, ShatterLook, ShatterOptions, ShatterParams};

use std::f32::consts::TAU;

/// Contact samples the rut can hold.
const RUT_MARKS: usize = 16;
/// Shapes of broken rock.
const CHUNK_VARIANTS: usize = 2;

fx_uniforms! {
    /// The rock's numbers.
    pub struct RockU {
        color: Vec3,
    }
}

/// The rock, from the shape settings.
fn rock_mesh(s: &Settings) -> Mesh {
    create_asteroid_geometry(&AsteroidOptions {
        seed: 6.1,
        detail: s.rock_detail.round().clamp(0.0, 3.0),
        lumpiness: s.rock_lumps,
        noise_scale: s.rock_lump_scale,
        roughness: s.rock_rough,
        cuts: s.rock_cuts.round(),
        cut_depth: s.rock_cut_depth,
        craters: s.rock_craters.round(),
        crater_depth: s.rock_crater_depth,
        ..default()
    })
}

/// The same rock, cut: enough deep planar slices off a lumpy sphere leave a wedge with flat
/// fracture faces, which is what a boulder breaks into.
fn chunk_mesh(s: &Settings, variant: usize) -> Mesh {
    create_asteroid_geometry(&AsteroidOptions {
        seed: 21.7 + variant as f32 * 13.3,
        // Low subdivision on purpose: a heavily sliced rock at detail 2 rounds itself back off
        // into a pebble, and these have to keep their corners.
        detail: 1.0,
        lumpiness: s.rock_lumps * 0.8,
        noise_scale: s.rock_lump_scale * 1.6,
        roughness: s.rock_rough,
        cuts: 9.0 + variant as f32 * 2.0,
        cut_depth: 0.55,
        craters: 1.0,
        ..default()
    })
}

/// Names the settings the rock's shape is made from.
fn shape_key(s: &Settings) -> String {
    format!("{}|{:.3}|{:.3}|{:.3}|{}|{:.3}|{}|{:.3}", s.rock_detail.round(), s.rock_lumps, s.rock_lump_scale, s.rock_rough, s.rock_cuts.round(), s.rock_cut_depth, s.rock_craters.round(), s.rock_crater_depth)
}

/// The spell's settings as its own file has them: the shapes made before any cast read these.
fn file_settings() -> Settings {
    let mut s = Settings::default();
    if let Ok(table) = include_str!("../../../../assets/spells/boulder.spell.toml").parse::<toml::Table>() {
        if let Some(t) = table.get("settings").and_then(|t| t.as_table()) {
            s.apply(t);
        }
    }
    s
}

pub struct Boulder {
    body: Projectile,
    /// The rut it gouges.
    rut: GroundField,
    /// What it breaks into.
    chunks: ShatterField,
    /// The plume off the contact patch.
    dust: ParticleId,
    /// Chips of floor spat backwards out from under it.
    chips: ParticleId,
    dust_emitter: RateEmitter,
    chip_emitter: RateEmitter,
    shattered: bool,
    /// Rolled per cast.
    seed: f32,
    /// The fraction of the cast each sample was taken at, and when.
    mark_u: [f32; RUT_MARKS],
    mark_time: [f32; RUT_MARKS],
    mark_count: usize,
    marked_u: f32,
    /// Where the rock is pressing.
    contact: Vec3,
}

impl Boulder {
    fn rock_radius(s: &Settings) -> f32 {
        s.radius.max(0.05)
    }

    /// Metres a second down the line at `u` of the cast.
    fn speed_at(s: &Settings, g: &SpellbookSettings, u: f32) -> f32 {
        let curve = s.path_curve.max(0.05);
        let base = s.speed * g.speed;
        base * curve * u.max(1e-4).powf(curve - 1.0)
    }

    /// How hard it is pressing at `u`, 0 to 1.
    fn load_at(s: &Settings, g: &SpellbookSettings, u: f32) -> f32 {
        let ratio = Self::speed_at(s, g, u) / s.load_speed.max(0.1);
        saturate(saturate(ratio).powf(s.load_curve.max(0.05)) * s.load_peak)
    }

    /// How far down the track it is at `u`, 0 to 1.
    fn track_at(s: &Settings, u: f32) -> f32 {
        saturate(saturate(u).powf(s.path_curve.max(0.05)))
    }

    /// One frame of the whole spell.
    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;

        // The flight. No `align` and no `spin`: either would put a second rotation on top of
        // the rolling one and the contact point would stop being at rest.
        let flight_time = (c.length / (s.speed * g.speed).max(0.2)).max(0.05);
        let flight = ProjectileParams {
            mode: FlightMode::Roll,
            stagger: Stagger::None,
            count: if self.shattered { 0.0 } else { 1.0 },
            radius: Self::rock_radius(s),
            size_jitter: 0.0,
            stretch: 1.0,
            flash: s.flash,
            hand_forward: s.hand_forward,
            hand_side: s.hand_side,
            spread_side: 0.0,
            spread_forward: 0.0,
            path_curve: s.path_curve,
            // It is on the floor: a rolling body that lofts is a bounce.
            apex: 0.0,
            load: Self::load_at(s, g, c.u),
            linger: 0.0,
            sink: 0.0,
            flight_time,
            speed_jitter: 0.0,
            lead: 0.0,
            window: 0.0,
            ..default()
        };

        // The shape settings move real vertices (the silhouette and the shadow have to see
        // them), so a change rebuilds the rock.
        self.body.sync_geometry(&shape_key(s), || rock_mesh(s));
        self.body.set_basis(c.origin, c.direction, c.side, c.length);
        // The clock is the cast's own front, not the wall clock.
        self.body.update(fx, c.u * flight_time, &flight);
        RockU { color: s.color_rock }.set(fx.shapes.get_mut(self.body.body()));

        // Where it is pressing.
        if !self.shattered && self.body.count() > 0 {
            self.contact = self.body.contact;
        }

        self.sync_rut(s, c, fx, fade);
        self.sync_chunks(s, c, fx, fade);

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = s.dust_speed * g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = s.dust_turbulence * g.turbulence;

        let chips = fx.particles.sys(self.chips);
        chips.set_gradient(s.color_chip_a, s.color_chip_b, s.color_chip_c, Some(s.color_chip_d));
        chips.u.gravity = Vec3::new(0.0, s.chip_gravity, 0.0);
        chips.u.size_scale = s.chip_size * g.particle_size * 7.0;
        chips.u.life_scale = g.particle_lifetime;
        chips.u.speed_scale = g.particle_speed;
        chips.u.opacity = g.opacity;
    }

    fn sync_rut(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;

        // Every sample already on the floor is worked out again: the fraction of the cast it
        // was taken at is the event, and where that is along the track and how hard the body
        // was pressing there follow the live settings.
        self.rut.clear_marks();
        for i in 0..self.mark_count {
            let u = self.mark_u[i];
            self.rut.mark(0.0, Self::track_at(s, u), self.mark_time[i], Self::load_at(s, g, u));
        }

        let progress = Self::track_at(s, c.u);
        let params = GroundParams {
            centre: Some(c.origin + c.direction * s.hand_forward),
            yaw: c.direction.x.atan2(c.direction.z),
            height: s.rut_height,
            // (Only sizes the quad in a rut.)
            radius: (s.rut_width * 3.0).max(0.2),
            length: (c.length - s.hand_forward).max(0.5),
            progress,
            grow: 1.0,
            recede: 0.0,
            fade,
            seed: self.seed,

            edge: s.rut_edge,
            ragged: s.rut_ragged,
            ragged_scale: s.rut_ragged_scale,
            warp: s.rut_warp,

            relief: s.rut_relief,
            normal_step: s.rut_normal_step,
            ambient: s.rut_ambient,
            wrap: s.rut_wrap,
            specular: s.rut_specular,
            gloss: s.rut_gloss,
            parallax: s.rut_parallax,

            width: s.rut_width,
            depth: s.rut_depth,
            sharp: s.rut_sharp,
            detail: s.rut_chatter_depth,
            // The pitch of the chatter is the body's own circumference: grow the boulder and
            // the marks it prints get further apart.
            cell: (TAU * Self::rock_radius(s) * s.rut_chatter).max(0.05),
            lift: s.rut_spoil,
            thickness: s.rut_spoil_width,
            seam: s.rut_sample_blend,
            // The track's own lateral drift.
            swirl: s.rut_drift,
            speed: 1.0,
            flow: 0.0,
            wind_angle: 0.0,

            additive: false,
            emissive: s.rut_emissive,
            opacity: s.rut_opacity,
            depth_fade: s.rut_depth_fade,
            color_base: s.color_rut_base,
            color_edge: s.color_rut_edge,
            color_glow: s.color_rut_churn,
            color_deep: s.color_rut_deep,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        };
        self.rut.update(fx, &params);
        self.rut.set_visible(fx, fade > 0.004 && progress > 0.001);
    }

    fn sync_chunks(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let radius = Self::rock_radius(s);
        let debris = ShatterParams {
            layout: ShatterLayout::Line,
            origin: Some(c.origin),
            direction: Some(c.direction),
            side: Some(c.side),
            length: c.length,
            width: radius,
            spawn_radius: radius * s.debris_scatter,
            spawn_height: radius * s.debris_height,

            speed: s.debris_speed,
            speed_jitter: s.debris_speed_jitter,
            spread: s.debris_spread,
            up_bias: s.debris_up,
            // What it was doing when it stopped: a burst with an inherited velocity and a low
            // spread is a thing that shattered.
            inherit: Some(c.direction * Self::speed_at(s, g, c.u)),
            inherit_scale: s.debris_inherit,

            gravity: s.debris_gravity,
            drag: s.debris_drag,

            size: s.debris_size,
            size_jitter: s.debris_size_jitter,
            shrink: s.debris_shrink,
            shrink_power: s.debris_shrink_power,
            spin: s.debris_spin,
            spin_jitter: s.debris_spin_jitter,

            lifetime: s.debris_lifetime * g.lifetime,

            floor: 0.0,
            floor_spin: s.debris_floor_spin,
            randomness: g.randomness,
            ..default()
        };

        self.chunks.sync(&ShatterLook {
            color_a: Some(s.color_chunk_a),
            color_b: Some(s.color_chunk_b),
            color_edge: Some(s.color_chunk_edge),
            color_scene: Some(s.color_chunk_tint),
            opacity: fade * g.opacity,
            glow: s.chunk_glow * g.glow,
            rim: s.chunk_rim * g.fresnel,
            rim_power: s.chunk_rim_power,
            shade: s.chunk_shade,
            ambient: s.chunk_ambient,
            fade_start: s.chunk_fade_start,
            soft: s.chunk_soft,
            scene_mix: 0.0,
            refract: 0.0,
            saturation: 0.0,
        });
        self.chunks.update(fx, c.age, &debris);
    }

    /// Posts a contact sample at `u` of the cast.
    fn post_sample(&mut self, s: &Settings, c: &CastCtx, g: &SpellbookSettings, u: f32) {
        if self.mark_count >= RUT_MARKS {
            return;
        }
        let index = self.mark_count;
        self.mark_count += 1;
        self.mark_u[index] = saturate(u);
        self.mark_time[index] = c.age;
        self.rut.mark(0.0, Self::track_at(s, u), c.age, Self::load_at(s, g, u));
    }

    /// The burst where the rock is thrown down.
    fn muzzle_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let radius = Self::rock_radius(s);
        let pos = (c.origin + c.direction * s.hand_forward).with_y(radius * 0.4);

        fx.burst(BurstMode::Earth, pos, BurstOptions { radius: s.muzzle_size * 0.3, end_radius: s.muzzle_size * g.explosion_intensity, life: 0.5, intensity: s.muzzle_intensity, opacity: 0.7, fresnel: 1.1, displace: 0.6, squash: 0.5, color_a: Some(s.color_dust_b), color_b: Some(s.color_dust_a), color_c: Some(s.color_rock), ..default() });

        let direction = (c.direction * -0.4).with_y(1.0).normalize();
        fx.emit(self.chips, (12.0 * g.particle_count).round() as usize, Emit { position: pos, radius: radius * 0.8, direction: Some(direction), speed: s.chip_speed * 0.7, speed_variance: 0.8, spread: 0.9, size: 0.1, size_variance: 0.7, life: s.chip_lifetime * 0.7, life_variance: 0.5, spin: 8.0, ..default() });

        c.light_boost = s.light_intensity * 0.4 * g.explosion_intensity;
    }

    /// Dust and chips off the contact patch, as hard as it is pressing.
    fn contact_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, load: f32) {
        let g = fx.g;
        let radius = Self::rock_radius(s);

        let dust_count = (self.dust_emitter.tick(dt, s.dust_rate * load, g) as f32 * g.particle_count).round() as usize;
        if dust_count > 0 {
            // Behind and up: the plume is what the rock has already run over.
            let direction = (c.direction * -s.dust_back).with_y(1.0).normalize();
            fx.emit(self.dust, dust_count, Emit { position: self.contact.with_y(s.dust_height), radius: radius * 0.9, direction: Some(direction), speed: s.dust_speed, speed_variance: 0.75, spread: 0.9, size: 0.75, size_variance: 0.5, life: s.dust_lifetime, life_variance: 0.4, spin: 0.5, ..default() });
        }

        let chip_count = (self.chip_emitter.tick(dt, s.chip_rate * load, g) as f32 * g.particle_count).round() as usize;
        if chip_count > 0 {
            // Spat out sideways off the contact patch, alternating sides, with a little
            // backspin: the spray a wheel throws.
            let sign = if fx.rand() < 0.5 { 1.0 } else { -1.0 };
            let direction = (c.side * (sign * s.chip_spray) + c.direction * -s.chip_back).with_y(1.0).normalize();
            fx.emit(self.chips, chip_count, Emit { position: self.contact.with_y(0.04), radius: radius * 0.7, direction: Some(direction), speed: s.chip_speed, speed_variance: 0.85, spread: 0.6, size: 0.1, size_variance: 0.75, life: s.chip_lifetime, life_variance: 0.5, spin: 10.0, ..default() });
        }
    }
}

impl Ability for Boulder {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let file = file_settings();

        // The rock. No trail: a rock is not on fire.
        let mut rock = shape_desc::<RockU>("boulder.rock", rock_mesh(&file), "abilities/stone/boulder.wesl", include_str!("boulder.wesl"), FxBlend::Opaque, true);
        rock.double_sided = false;
        let body = Projectile::new(fx, rock, ProjectileOptions { capacity: 1, trail: false, render_order: 2.0, cast_shadow: true, ..default() });

        // A gouge is a hole: it shades the floor, never lights it.
        let rut = GroundField::new(fx, GroundOptions { mode: GroundMode::Rut, marks: RUT_MARKS, additive: false, depth_test: true, name: Some("boulder.rut".into()), ..default() });

        let chunks = ShatterField::new(fx, |variant| chunk_mesh(&file, variant), ShatterOptions { variants: CHUNK_VARIANTS, capacity: 160, additive: false, depth_write: true, render_order: 2.0, cast_shadow: true, receive_shadow: true, name: Some("boulder.chunks".into()), ..default() });

        // Not additive: dust thrown up by something heavy has to hide what's behind it, or the
        // rock reads as travelling through a fog rather than making one.
        let dust = fx.particles.get("boulder.dust", ParticleOptions { capacity: 2600, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.0;
        u.end_size = 3.0;
        u.size_in = 0.1;
        u.fade_in = 0.12;
        u.fade_out = 0.36;

        let chips = fx.particles.get("boulder.chips", ParticleOptions { capacity: 2200, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(chips).u;
        u.drag = 0.22;
        u.end_size = 0.85;
        u.fade_out = 0.74;

        Boulder {
            body,
            rut,
            chunks,
            dust,
            chips,
            dust_emitter: RateEmitter::default(),
            chip_emitter: RateEmitter::default(),
            shattered: false,
            seed: 0.0,
            mark_u: [0.0; RUT_MARKS],
            mark_time: [0.0; RUT_MARKS],
            mark_count: 0,
            marked_u: 0.0,
            contact: Vec3::ZERO,
        }
    }

    fn instance_count(&self) -> usize {
        self.body.count() + self.chunks.count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.debris_lifetime + s.hold_time) * g.lifetime).max(0.3)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.rut_fade_time.max(0.2)
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.dust_emitter.reset();
        self.chip_emitter.reset();
        self.seed = fx.rand() * 100.0;
        self.shattered = false;
        self.marked_u = 0.0;
        self.mark_count = 0;

        self.body.reset(fx);
        self.body.roll(fx, Some(self.seed));
        self.chunks.clear(fx);
        self.rut.clear_marks();
        self.rut.set_visible(fx, false);

        self.sync(s, c, fx, 1.0);
        self.muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        self.sync(s, c, fx, 1.0);

        // Straight off the projectile on the frame it worked them out.
        let load = self.body.contact_load;

        // A contact sample every `1 / rut_samples` of the cast, not of the track: the two
        // differ by `path_curve`, and stepping in the cast fraction lets that curve stay live.
        let step = 1.0 / s.rut_samples.round().clamp(1.0, RUT_MARKS as f32);
        while c.u - self.marked_u >= step {
            self.marked_u += step;
            self.post_sample(s, c, g, self.marked_u);
        }

        // The light rides with the rock, low, so the dust it is making catches it.
        c.position.y = s.light_height;

        self.contact_fx(s, c, fx, dt, load);

        // Rumble the whole way, by how fast it is going.
        fx.rumble(s.rumble * saturate(Self::speed_at(s, g, c.u) / s.load_speed.max(0.1)) * g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let radius = Self::rock_radius(s);

        // The last sample, at the very end of the track, so the rut's head is filled in.
        self.post_sample(s, c, g, 1.0);
        self.marked_u = 1.0;

        let end = c.point_at(1.0);
        self.contact = end.with_y(0.0);
        let contact = self.contact;
        let pos = end.with_y(radius);

        // It breaks. `along = 1` puts the fragments at the far end of the line and the
        // inherited velocity carries them on down it, so the pile ends up in front of where
        // the rock stopped.
        self.chunks.burst(fx, c.age, (s.debris_count * g.particle_count).round() as usize, 1.0, 0.0);
        self.shattered = true;

        fx.burst(BurstMode::Earth, pos, BurstOptions { radius: s.burst_size * 0.3, end_radius: s.burst_size * g.explosion_intensity, life: 0.8, intensity: s.burst_intensity, opacity: 0.85, fresnel: 1.1, displace: 0.7, squash: 0.55, color_a: Some(s.color_dust_b), color_b: Some(s.color_dust_a), color_c: Some(s.color_rock), ..default() });

        fx.decal(DecalType::Crack, contact, DecalOptions { radius: s.crack_radius, life: s.crack_life, width: s.crack_width, intensity: s.crack_intensity, color_a: Some(s.color_rut_deep), color_b: Some(s.color_rut_churn), height: 0.014, ..default() });
        fx.decal(DecalType::DustRing, contact, DecalOptions { radius: s.impact_dust, life: s.crack_life * 0.5, intensity: 0.6, color_a: Some(s.color_dust_a), color_b: Some(s.color_dust_b), height: 0.01, ..default() });

        let direction = (c.direction * 0.5).with_y(1.0).normalize();
        let emit = Emit { position: pos, radius, direction: Some(direction), speed: s.chip_speed * 1.8, speed_variance: 0.85, spread: 0.9, size: 0.13, size_variance: 0.8, life: s.chip_lifetime * 1.3, life_variance: 0.5, spin: 12.0, ..default() };
        fx.emit(self.chips, (s.burst_chips * g.particle_count).round() as usize, emit);
        let emit = Emit { radius: radius * 1.6, speed: s.dust_speed * 1.9, spread: 1.0, size: 1.1, life: s.dust_lifetime * 1.2, spin: 0.6, ..emit };
        fx.emit(self.dust, (s.burst_dust * g.particle_count).round() as usize, emit);

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.4 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // `t` runs 0 to 1 while the pieces are flying, then 1 to 2 while the rut goes.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_quad(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade);
        c.position = c.point_at(1.0).with_y(s.light_height);

        // Dust keeps rolling off the pile for a moment after it lands, then stops.
        let settle = if c.phase == CastPhase::Impact { 1.0 - saturate(t / 0.6) } else { 0.0 };
        if settle > 0.001 {
            self.contact_fx(s, c, fx, dt, settle * s.settle_dust);
        }

        fx.rumble(s.settle_rumble * fade * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.shattered = false;
        self.marked_u = 0.0;
        self.mark_count = 0;
        self.body.reset(fx);
        self.chunks.clear(fx);
        self.rut.clear_marks();
        self.rut.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Boulder>("boulder");
}
