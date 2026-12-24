//! Aurora Veil: a ring of light sheets comes up round the cast's point, ripples there, then
//! climbs away (the reference's `AuroraAbility`). The one spell with no impact: nothing bursts,
//! flashes or shakes.

use z3d_engine::prelude::*;

use crate::math::ease;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Aurora as Settings, SpellbookSettings};
use crate::vfx::curtain::{Curtain, CurtainLayout, CurtainMode, CurtainOptions, CurtainParams};

const MAX_SHEETS: usize = 12;
/// Quads along a sheet (the ripple needs them) and up it.
const SEGMENTS_X: usize = 48;
const SEGMENTS_Y: usize = 20;

pub struct Aurora {
    veil: Curtain,
    drift: ParticleId,
    drift_emitter: RateEmitter,
    /// The one number a cast rolls for the layout as a whole.
    seed: f32,
    /// The light's swell, as the settings last gave it.
    light_sway: f32,
    light_sway_speed: f32,
}

impl Aurora {
    /// Works every metre of the curtain out from the settings as they are now. `rise`: 0..1 how
    /// far the sheets have come up; `gone`: 0..1 how far through the climb away they are.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, rise: f32, gone: f32) {
        let g = fx.g;
        self.light_sway = s.light_sway;
        self.light_sway_speed = s.light_sway_speed;

        // `along` only decides where the ring's first sheet stands; the cast's heading is stable.
        self.veil.set_placement(c.point_at(1.0), c.direction, Vec3::Y);
        self.veil.set_layout(CurtainLayout::from_number(s.veil_layout));

        let speed = g.noise_speed;
        let veil = CurtainParams {
            count: s.veil_count.round().min(MAX_SHEETS as f32),
            spacing: s.veil_spacing,
            radius: s.zone_radius * s.veil_spread,
            scatter: s.veil_scatter,
            seed: self.seed,

            width: s.veil_width,
            width_jitter: s.veil_width_jitter,
            height: s.veil_height,
            height_jitter: s.veil_height_jitter,
            // The way out: the feet climb.
            base: s.veil_base + s.fade_lift * gone,
            taper: s.veil_taper,
            lean: s.veil_lean,
            lean_jitter: s.veil_lean_jitter,
            rise,
            rise_spread: s.veil_rise_spread,

            ripple_amp: s.ripple_amp * g.turbulence,
            ripple_length: s.ripple_length,
            ripple_speed: s.ripple_speed * speed,
            ripple_curve: s.ripple_curve,
            fold_amp: s.fold_amp * g.turbulence,
            fold_length: s.fold_length,
            fold_speed: s.fold_speed * speed,
            ripple_noise: s.ripple_noise * g.noise_strength,
            ripple_noise_scale: s.ripple_noise_scale * g.noise_frequency,
            ripple_noise_speed: s.ripple_noise_speed * speed,
            phase_spread: s.phase_spread,

            alpha_base: s.alpha_base,
            alpha_top: s.alpha_top,
            alpha_curve: s.alpha_curve,
            emission_base: s.emission_base,
            emission_top: s.emission_top,
            emission_curve: s.emission_curve,

            // The substance drains before the light does.
            body: s.veil_body * (1.0 - ease::in_quad(gone)),
            foot_fade: s.veil_foot_fade,
            head_fade: s.veil_head_fade,
            edge_fade: s.veil_edge_fade,
            graze: s.veil_graze,
            graze_floor: s.veil_graze_floor,
            soft_fade: s.veil_soft_fade,
            opacity: s.veil_opacity * g.opacity * (1.0 - gone),
            glow: s.veil_glow * g.glow,
            tint_spread: s.veil_tint_spread,

            ray_scale: s.ray_scale * g.noise_frequency,
            ray_speed: s.ray_speed * speed,
            ray_sharp: s.ray_sharp,
            band_scale: s.band_scale * g.noise_frequency,
            band_speed: s.band_speed * speed,
            hem: s.hem,
            color_a: s.color_a,
            color_b: s.color_b,
            color_c: s.color_c,
            color_hem: s.color_hem,
            color_body: s.color_body,

            // The wash on the floor.
            floor_size: s.zone_radius * s.wash_spread,
            floor_fade: s.wash_fade,
            wet: s.wash_wet,
            wet_dark: s.wash_dark,
            sheen: s.wash_sheen,
            sheen_rough: s.wash_sheen_rough * g.noise_frequency,
            sheen_speed: s.wash_sheen_speed * speed,
            floor_fresnel: s.wash_fresnel * g.fresnel,
            pool: s.wash_pool * rise,
            pool_width: s.wash_pool_width,
            pool_length: s.wash_pool_length,
            pool_soft: s.wash_pool_soft,
            // The floor's rings are an impact, and this spell has none.
            rings: 0.0,
            floor_opacity: s.wash_opacity * g.opacity * (1.0 - gone),
            color_wet: s.color_wash,
            color_pool: s.color_pool,
            color_ring: s.color_ring,
            ..default()
        };
        self.veil.update(fx, c.age, &veil);

        let drift = fx.particles.sys(self.drift);
        drift.set_gradient(s.color_drift_a, s.color_drift_b, s.color_drift_c, Some(s.color_drift_d));
        drift.u.gravity = Vec3::new(0.0, s.drift_rise, 0.0);
        drift.u.size_scale = s.drift_size * g.particle_size * 7.0;
        drift.u.life_scale = s.drift_lifetime * 0.5 * g.particle_lifetime;
        // Metres a second are here, not on each mote, so the setting reaches motes already out.
        drift.u.speed_scale = s.drift_speed * g.particle_speed;
        drift.u.opacity = g.opacity;
        drift.u.glow = s.veil_glow * g.glow;
        drift.u.turbulence = s.drift_turbulence * g.turbulence;
    }

    /// Motes through the space the ring encloses.
    fn drift_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, rise: f32) {
        let count = (self.drift_emitter.tick(dt, s.drift_rate * rise, fx.g) as f32 * fx.g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let centre = c.point_at(1.0);
        let position = Vec3::new(centre.x, s.veil_height * s.drift_ceiling * 0.5, centre.z);
        fx.emit(
            self.drift,
            count,
            Emit {
                position,
                radius: s.zone_radius * s.veil_spread * s.drift_spread,
                direction: Some(Vec3::Y),
                speed: 1.0,
                speed_variance: 0.85,
                spread: 1.0,
                size: 0.1,
                size_variance: 0.75,
                life: s.drift_lifetime,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            },
        );
    }

    /// The light hangs over the ring.
    fn place_light(s: &Settings, c: &mut CastCtx) {
        c.position = c.point_at(1.0).with_y(s.light_height);
    }
}

impl Ability for Aurora {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let veil = Curtain::new(
            fx,
            CurtainOptions { capacity: MAX_SHEETS, segments_x: SEGMENTS_X, segments_y: SEGMENTS_Y, mode: CurtainMode::Aurora, layout: CurtainLayout::Ring, floor: true, render_order: 9.0, name: "Aurora:Veil".into() },
        );
        let drift = fx.particles.get("aurora.drift", ParticleOptions { capacity: 260, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.7, ..default() });
        let u = &mut fx.particles.sys(drift).u;
        u.drag = 1.2;
        u.end_size = 0.5;
        u.size_in = 0.22;
        u.fade_in = 0.28;
        u.fade_out = 0.4;
        Aurora { veil, drift, drift_emitter: RateEmitter::default(), seed: 0.0, light_sway: 0.0, light_sway_speed: 0.0 }
    }

    /// Sheets drawn this frame.
    fn instance_count(&self) -> usize {
        self.veil.instance_count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// One very slow swell.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 + self.light_sway * (c.age * self.light_sway_speed * std::f32::consts::TAU).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.drift_emitter.reset();
        self.seed = fx.rand() * 100.0;
        self.veil.reset(fx);
        self.veil.roll(fx, Some(self.seed));
        self.veil.set_visible(true);
        self.sync(s, c, fx, 0.0, 0.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        // The sheets come up further the closer the cast gets to its point.
        let rise = saturate(c.u);
        self.sync(s, c, fx, rise, 0.0);
        self.drift_fx(s, c, fx, dt, rise * 0.4);
        Self::place_light(s, c);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // Held, then away: it hangs on almost to the end and lets go quickly.
        let gone = if t <= 1.0 { 0.0 } else { ease::in_cubic(saturate(t - 1.0)) };
        self.sync(s, c, fx, 1.0, gone);
        self.drift_fx(s, c, fx, dt, 1.0 - gone);
        Self::place_light(s, c);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.veil.reset(fx);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Aurora>("aurora");
}
