//! Splatterbrand: a lump of ink is thrown on an arc and bursts on the floor into a mark with
//! droplets flung on past it (the reference's `SplatterbrandAbility`). The mark is an
//! `InkDiffusion` in splatter mode; the lump and the droplets are one `Projectile`.
//!
//! The mark decides everything: where each droplet lies, how big it is and when it appears. The
//! flight is read back out of it every frame (each body's landing point, radius and lateness are
//! put on the Projectile's dice), so a droplet lands on its own mark at the moment it shows.
//!
//! A cast keeps one seed and the moment the lump landed.

use z3d_engine::prelude::*;
use z3d_engine::vfx::FxBlend;

use crate::fx_uniforms;
use crate::geometry::{AsteroidOptions, create_asteroid_geometry};
use crate::math::ease;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellSettings, SpellbookSettings, Splatterbrand as Settings};
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::ink_diffusion::{InkDiffusion, InkDiffusionParams, InkMode, InkOptions};
use crate::vfx::projectile::{FlightMode, Projectile, ProjectileOptions, ProjectileParams, Stagger};

/// The most droplets flung past the mark.
const MAX_SATELLITES: usize = 16;
/// The lump and its droplets.
const MAX_BODIES: usize = MAX_SATELLITES + 1;
/// The most nuclei the mark spreads from.
const MAX_SOURCES: usize = 3;

fx_uniforms! {
    /// The lump's numbers (the reference's `blobMaterial`).
    pub struct BlobU {
        color: Vec3,
        roughness: f32,
        metalness: f32,
    }
}

/// One lump in unit space (the Projectile scales it): an icosphere, lumped, with no cuts.
fn blob_mesh(c: &Settings) -> Mesh {
    create_asteroid_geometry(&AsteroidOptions {
        seed: 4.1,
        detail: c.blob_facets.round().clamp(0.0, 2.0),
        lumpiness: c.blob_lumps,
        noise_scale: c.blob_lump_scale,
        roughness: c.blob_rough,
        cuts: 0.0,
        cut_depth: 0.0,
        craters: 0.0,
        crater_depth: 0.0,
        crater_size: 0.4,
    })
}

/// Everything `blob_mesh` reads: a change rebuilds the lump.
fn shape_key(c: &Settings) -> String {
    format!("{}|{}|{}|{}", c.blob_facets.round(), c.blob_lumps, c.blob_lump_scale, c.blob_rough)
}

/// The spell's settings as its own file has them: the lump made before any cast reads these.
fn file_settings() -> Settings {
    let mut s = Settings::default();
    if let Ok(table) = include_str!("../../../../assets/spells/splatterbrand.spell.toml").parse::<toml::Table>() {
        if let Some(t) = table.get("settings").and_then(|t| t.as_table()) {
            s.apply(t);
        }
    }
    s
}

/// A beat's length in seconds, under the global lifetime.
fn span(seconds: f32, g: &SpellbookSettings) -> f32 {
    (seconds * g.lifetime).max(0.005)
}

pub struct Splatterbrand {
    /// The mark on the floor.
    mark: InkDiffusion,
    /// The lump (body 0) and the droplets.
    body: Projectile,
    /// Ink thrown up where a body lands.
    spatter: ParticleId,
    /// The damp haze over the wet mark.
    mist: ParticleId,
    mist_emitter: RateEmitter,
    seed: f32,
    landed: bool,
    /// The moment the lump landed (the cast's age then).
    land_at: f32,
    light_pulse: f32,
    light_pulse_speed: f32,
}

impl Splatterbrand {
    /// Seconds the lump is in the air: the aimed length at the spell's speed.
    fn throw_time(c: &Settings, cast: &CastCtx, g: &SpellbookSettings) -> f32 {
        (cast.length / (c.speed * g.speed).max(0.2)).max(0.05)
    }

    /// Seconds since the lump landed.
    fn soak(&self, cast: &CastCtx) -> f32 {
        if self.landed { (cast.age - self.land_at).max(0.0) } else { 0.0 }
    }

    /// The flight's clock: the cast's own front while the lump is in the air, so it lands on
    /// the beat, then the soak on top.
    fn flight_clock(&self, c: &Settings, cast: &CastCtx, g: &SpellbookSettings) -> f32 {
        let throw_time = Self::throw_time(c, cast, g);
        if cast.phase == CastPhase::Travel {
            return cast.u * throw_time;
        }
        throw_time + self.soak(cast)
    }

    /// Where the lump lands.
    fn impact_point(cast: &CastCtx) -> Vec3 {
        cast.point_at(1.0).with_y(0.0)
    }

    fn satellite_count(c: &Settings) -> usize {
        c.satellites.round().clamp(0.0, MAX_SATELLITES as f32) as usize
    }

    /// The mark, the flight read out of it, and the particles, from the live settings.
    fn sync(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        self.light_pulse = c.light_pulse;
        self.light_pulse_speed = c.light_pulse_speed;

        let hit = Self::impact_point(cast);
        let satellites = Self::satellite_count(c);

        let m = InkDiffusionParams {
            radius: c.mark_radius.max(0.2),
            height: c.mark_height,

            spread: c.spread,
            spread_power: c.spread_power,
            edge: c.edge,
            clip_soft: c.clip_soft,
            sources: c.sources,
            source_scatter: c.source_scatter,
            source_delay: c.source_delay,

            finger: c.finger,
            finger_max: c.finger_max,
            coarse: c.coarse,
            onset: c.onset,
            growth: c.growth,
            growth_max: c.growth_max,

            core: c.core,
            falloff: c.falloff,
            film: c.film,
            granulation: c.granulation,
            gran_scale: c.gran_scale,
            ring: c.ring,
            ring_width: c.ring_width,

            dry_time: c.dry_time,
            wet_darken: c.wet_darken,
            gloss: c.gloss,
            gloss_power: c.gloss_power,
            meniscus: c.meniscus,

            mass_along: c.mass_along,
            mass_across: c.mass_across,
            mass_lead: c.mass_lead,
            mass_rear: c.mass_rear,
            crown: c.crown,
            crown_spacing: c.crown_spacing,
            crown_sharp: c.crown_sharp,
            crown_gate: c.crown_gate,

            satellites: satellites as f32,
            sat_min: c.sat_min,
            sat_max: c.sat_max,
            sat_alpha: c.sat_alpha,
            throw_near: c.throw_near,
            throw_far: c.throw_far,
            throw_curve: c.throw_curve,
            throw_spread: c.throw_spread,
            sat_tail: c.sat_tail,
            sat_delay: c.sat_delay,
            sat_jitter: c.sat_jitter,
            sat_pop: c.sat_pop,

            opacity: c.mark_opacity * g.opacity,
            fade,
            ceiling: c.mark_ceiling,
            soft_fade: c.mark_soft_fade,
            tint: c.mark_tint,
            tint_density: c.mark_tint_density,
            color_wash: c.color_mark_thin,
            color_body: c.color_mark_body,
            color_deep: c.color_mark_deep,
            color_pool: c.color_mark_pool,
            color_ring: c.color_mark_ring,
            color_wet: c.color_mark_wet,
            color_gloss: c.color_mark_gloss,
        };

        // The field's own +z is the way of travel: the axis the mass stretches down, the arc the
        // crown is kept to, and the way the droplets fly.
        self.mark.set_placement(hit, cast.direction);
        let soak = self.soak(cast);
        self.mark.update(fx, soak, &m);

        self.sync_flight(c, cast, fx, satellites);

        let spatter = fx.particles.sys(self.spatter);
        spatter.set_gradient(c.color_spatter_a, c.color_spatter_b, c.color_spatter_c, Some(c.color_spatter_d));
        spatter.u.gravity = Vec3::new(0.0, c.spatter_gravity, 0.0);
        spatter.u.size_scale = c.spatter_size * g.particle_size * 7.0;
        spatter.u.life_scale = c.spatter_lifetime * 0.5 * g.particle_lifetime;
        spatter.u.speed_scale = g.particle_speed;
        spatter.u.opacity = g.opacity;

        let mist = fx.particles.sys(self.mist);
        mist.set_gradient(c.color_mist_a, c.color_mist_b, c.color_mist_c, Some(c.color_mist_d));
        mist.u.gravity = Vec3::new(0.0, c.mist_rise, 0.0);
        mist.u.size_scale = c.mist_size * g.particle_size;
        mist.u.life_scale = c.mist_lifetime * 0.5 * g.particle_lifetime;
        mist.u.speed_scale = c.mist_speed * g.particle_speed;
        mist.u.opacity = c.mist_opacity * g.opacity;
        mist.u.turbulence = 0.45 * g.turbulence;
    }

    /// The flight, read out of the mark: body 0 is the lump, the rest land on the droplets.
    fn sync_flight(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, satellites: usize) {
        let g = fx.g;
        let throw_time = Self::throw_time(c, cast, g);
        let throw_far = c.throw_far.max(0.05);
        // Half the width of the throw at the furthest droplet; never 0 (a `throwSpread` of 0 is
        // a straight throw).
        let spread_side = (throw_far * c.throw_spread).max(1e-3);

        let p = ProjectileParams {
            mode: FlightMode::Arc,
            // The order of arrival is the mark's: it comes through each body's flight time.
            stagger: Stagger::None,
            count: (1 + satellites) as f32,

            // The size law is switched off, so a body's `size` dice carries its metres.
            radius: 1.0,
            size_jitter: 1.0,
            stretch: c.drop_stretch,
            // The long axis along the heading.
            align: 1.0,
            spin: c.drop_spin * g.randomness,
            flash: c.drop_flash,

            hand_forward: c.hand_forward,
            hand_side: c.hand_side,
            hand_height: c.hand_height,

            land_in_zone: false,
            land_height: c.mark_height,
            spread_forward: throw_far,
            spread_side,

            path_curve: c.path_curve,
            apex: c.apex,
            apex_curve: c.apex_curve,
            weave_side: 0.0,
            weave_up: 0.0,
            weave_decay: 1.0,

            // The flight-time law is switched off the same way: a body's `speed` dice carries
            // how many throw-times late it is.
            flight_time: throw_time,
            speed_jitter: 1.0,
            lead: 0.0,
            window: 0.0,
            linger: c.drop_linger,
            sink: c.drop_sink,

            trail_span: c.trail_span,
            trail_burn: c.trail_burn,
            trail_width: c.trail_width,
            trail_taper: c.trail_taper,
            trail_lift: c.trail_lift,
            trail_opacity: c.trail_opacity * g.opacity,
            // Not a glow: the trail is not additive here, so this only scales the pigment.
            trail_glow: c.trail_glow * g.glow,
            trail_core: c.trail_core,
            trail_head_bias: c.trail_head_bias,
            trail_noise: c.trail_noise * g.noise_strength,
            trail_noise_scale: c.trail_noise_scale * g.noise_frequency,
            trail_noise_speed: c.trail_noise_speed * g.noise_speed,
            trail_soft_fade: c.trail_soft_fade,
            ..default()
        };

        // The lump: on the aim point, on time, at its own radius.
        let mass = &mut self.body.dice[0];
        mass.depth = 0.0;
        mass.lateral = 0.0;
        mass.size = c.mass_radius.max(0.005) - 1.0;
        mass.speed = 0.0;

        let hit = Self::impact_point(cast);
        let soak = self.soak(cast);
        for i in 0..satellites {
            let offset = self.mark.satellite_point(i) - hit;
            let size = (self.mark.satellite_size(i) * c.drop_scale).max(0.005) - 1.0;
            // How late the droplet is, in throw-times: its mark appears that long after the
            // lump lands.
            let speed = (soak - self.mark.satellite_age(i)) / throw_time;

            let d = &mut self.body.dice[i + 1];
            d.depth = offset.dot(cast.direction) / throw_far;
            d.lateral = offset.dot(cast.side) / spread_side;
            d.size = size;
            d.speed = speed;
        }

        self.body.sync_geometry(&shape_key(c), || blob_mesh(c));
        self.body.set_basis(cast.origin, cast.direction, cast.side, cast.length);
        self.body.set_trail_colors(c.color_trail_a, c.color_trail_b, c.color_trail_c, Some(c.color_trail_d));
        let clock = self.flight_clock(c, cast, g);
        self.body.update(fx, clock, &p);

        BlobU { color: c.color_blob, roughness: c.blob_roughness, metalness: c.blob_metalness }.set(fx.shapes.get_mut(self.body.body()));
    }

    /// Ink thrown up by each body that landed this frame (read straight after `update`).
    fn landings(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let count = self.body.arrival_count();
        if count == 0 {
            return;
        }

        for k in 0..count {
            let index = self.body.arrivals[k];
            let position = self.body.land_point(index).with_y(c.mark_height + 0.03);

            // The lump throws a lot, a small droplet almost nothing: by the body's radius
            // against the largest a droplet can be.
            let scale = if index == 0 { 1.0 } else { saturate(self.mark.satellite_size(index - 1) / c.sat_max.max(0.02)) };
            let number = if index == 0 { c.spatter_mass_count } else { c.spatter_count * (0.35 + 0.65 * scale) };

            fx.emit(
                self.spatter,
                (number * g.particle_count).round() as usize,
                Emit {
                    position,
                    radius: 0.04 + 0.12 * scale,
                    // Up and forward: a drop that lands moving forward throws its spatter forward.
                    direction: Some((cast.direction * 0.45).with_y(1.0).normalize()),
                    speed: c.spatter_speed * (0.5 + 0.5 * scale),
                    speed_variance: 0.8,
                    spread: 0.85,
                    size: 0.4 + 0.6 * scale,
                    size_variance: 0.7,
                    life: c.spatter_lifetime,
                    life_variance: 0.5,
                    spin: 0.0,
                    ..default()
                },
            );
        }
    }

    /// The haze over the mark, thinning as it dries.
    fn mist_fx(&mut self, c: &Settings, cast: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let wet = (-self.soak(cast) / c.dry_time.max(0.05)).exp();
        let count = (self.mist_emitter.tick(dt, c.mist_rate * scale * wet, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }

        let mut position = Self::impact_point(cast);
        let reach = self.mark.front_radius(0).max(0.3);
        position.x += fx.rand_range(-reach, reach) * 0.7;
        position.z += fx.rand_range(-reach, reach) * 0.7;
        position.y = fx.rand_range(0.08, 0.45);

        fx.emit(self.mist, count, Emit { position, radius: reach * 0.25, direction: Some(Vec3::Y), speed: c.mist_speed, speed_variance: 0.7, spread: 0.9, size: 1.0, size_variance: 0.5, life: c.mist_lifetime, life_variance: 0.45, spin: 0.25, ..default() });
    }
}

impl Ability for Splatterbrand {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let file = file_settings();

        let mark = InkDiffusion::new(fx, InkOptions { mode: InkMode::Splatter, sources: MAX_SOURCES, satellites: MAX_SATELLITES, render_order: 6.0, name: Some("splatterbrand.mark".into()) });

        let mut blob = shape_desc::<BlobU>("splatterbrand.blob", blob_mesh(&file), "abilities/ink/splatterbrand.wesl", include_str!("splatterbrand.wesl"), FxBlend::Opaque, true);
        blob.double_sided = false;
        // The trail is not additive: ink is darker than what it crosses.
        let body = Projectile::new(fx, blob, ProjectileOptions { capacity: MAX_BODIES, trail: true, trail_nodes: 20, trail_additive: false, render_order: 3.0, cast_shadow: true, ..default() });

        let spatter = fx.particles.get("splatterbrand.spatter", ParticleOptions { capacity: 1200, shape: ParticleShape::Soft, additive: false, soft_fade: 0.2, ..default() });
        let u = &mut fx.particles.sys(spatter).u;
        u.drag = 1.1;
        u.end_size = 0.4;
        u.size_in = 0.03;
        u.fade_in = 0.04;
        u.fade_out = 0.55;

        let mist = fx.particles.get("splatterbrand.mist", ParticleOptions { capacity: 700, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(mist).u;
        u.drag = 2.0;
        u.end_size = 2.6;
        u.size_in = 0.18;
        u.fade_in = 0.22;
        u.fade_out = 0.38;

        Splatterbrand { mark, body, spatter, mist, mist_emitter: RateEmitter::default(), seed: 0.0, landed: false, land_at: 0.0, light_pulse: 0.0, light_pulse_speed: 0.0 }
    }

    fn instance_count(&self) -> usize {
        self.body.count()
    }

    /// Long enough for the last droplet to land, then the hold.
    fn impact_duration(&self, c: &Settings, g: &SpellbookSettings) -> f32 {
        span(c.sat_delay + c.sat_jitter + c.hold_time, g)
    }

    fn fade_duration(&self, c: &Settings, _g: &SpellbookSettings) -> f32 {
        c.fade_time.max(0.05)
    }

    fn light_shimmer(&self, cast: &CastCtx) -> f32 {
        1.0 - saturate(self.light_pulse) * 0.5 * (1.0 - (cast.age * self.light_pulse_speed).cos())
    }

    fn on_spawn(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        self.mist_emitter.reset();

        self.landed = false;
        self.land_at = 0.0;

        self.seed = fx.rand() * 100.0;
        self.mark.roll(fx, Some(self.seed));
        self.body.roll(fx, Some(self.seed));

        self.sync(c, cast, fx, 1.0);
    }

    fn on_travel(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(c, cast, fx, 1.0);
        // Nothing has landed yet, but the list is read anyway: a very short cast can land the
        // lump on a frame that is still travel.
        self.landings(c, cast, fx);

        // The light rides the lump: body 0's flight is the cast's own front.
        cast.position = self.body.point_at(0, cast.u);

        fx.rumble(c.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;

        self.landed = true;
        self.land_at = cast.age;

        let hit = Self::impact_point(cast);
        cast.position = hit.with_y(0.2);

        // No flash and no burst: a wet slap and a kick.
        fx.shake(c.impact_shake * g.explosion_intensity * g.camera_shake);

        fx.emit(
            self.mist,
            (c.mist_count * g.particle_count).round() as usize,
            Emit { position: hit.with_y(c.mark_height + 0.1), radius: 0.3, direction: Some(Vec3::Y), speed: c.mist_speed * 2.4, speed_variance: 0.75, spread: 1.0, size: 1.3, size_variance: 0.5, life: c.mist_lifetime * 1.2, life_variance: 0.45, spin: 0.35, ..default() },
        );

        self.sync(c, cast, fx, 1.0);
        self.landings(c, cast, fx);
    }

    /// `t` runs 0..1 through the hold, then 1..2 through the fade.
    fn on_fade(&mut self, c: &Settings, cast: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_quad(saturate(t - 1.0)) };
        self.sync(c, cast, fx, fade);
        self.landings(c, cast, fx);

        cast.position = Self::impact_point(cast).with_y(0.2);

        self.mist_fx(c, cast, fx, dt, fade);
        fx.rumble(c.rumble * fade * 0.5 * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _c: &Settings, _cast: &mut CastCtx, fx: &mut Fx) {
        self.landed = false;
        self.land_at = 0.0;
        self.mark.reset(fx);
        self.body.reset(fx);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Splatterbrand>("splatterbrand");
}
