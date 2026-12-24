//! Crimson Tide: a wave of blood surges down the aimed line, curls, breaks and soaks away (the
//! reference's `CrimsonTideAbility`). The sheet is re-cut every frame to the run the surge has
//! covered, so the crest is always at its own leading edge; a flock of droplets rides the lip,
//! and a wet patch is left where the tide stood.

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Crimsontide as Settings, SpellbookSettings};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::liquid_surface::{LiquidMode, LiquidOptions, LiquidParams, LiquidSurface};
use crate::vfx::swarm::{LeadPath, Silhouette, Swarm, SwarmOptions, SwarmParams};

/// How many points along the lip one frame's spray is split between: a breaking wave sheds
/// along its whole lip.
const SPRAY_BATCHES: usize = 5;

/// The most droplets in the flock (`dropCount` is held to it).
const MAX_DROPLETS: usize = 256;

pub struct Crimsontide {
    surface: LiquidSurface,
    wet: GroundField,
    droplets: Swarm,
    spray: ParticleId,
    mist: ParticleId,
    clots: ParticleId,
    spray_emitter: RateEmitter,
    mist_emitter: RateEmitter,
    clot_emitter: RateEmitter,
    /// Rolled for each cast so no two tides break the same way.
    seed: f32,
    /// Metres of front travel already paid out in floor marks.
    slick_distance: f32,
    /// Droplets drawn last frame.
    live: usize,
    /// What the sheet was last given (the lip is read from it).
    liquid: LiquidParams,
}

impl Crimsontide {
    fn impact_len(s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.break_time * g.lifetime).max(0.05)
    }

    fn fade_len(s: &Settings) -> f32 {
        s.drain_time.max(0.05)
    }

    /// 0..1 how far the crest has run down the line.
    fn surge(c: &CastCtx) -> f32 {
        if c.phase == CastPhase::Travel { c.u } else { 1.0 }
    }

    /// 0..1 through the break.
    fn break_amount(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        match c.phase {
            CastPhase::Travel => 0.0,
            CastPhase::Impact => saturate(c.impact_time / Self::impact_len(s, g)),
            _ => 1.0,
        }
    }

    /// 0..1 through the drain.
    fn drain_amount(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate(c.fade_time / Self::fade_len(s))
    }

    /// The crest's height in metres now: it grows over the first of the run, swells as it
    /// breaks and falls away as it dumps, and is a low dying swell through the drain.
    fn crest_height_now(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        let brk = Self::break_amount(s, c, g);
        let drain = Self::drain_amount(s, c);
        if drain > 0.0 {
            return s.crest_height * 0.28 * (1.0 - ease::out_quad(drain));
        }
        if brk > 0.0 {
            // Fast rise, slow dump: the lip is highest just as it pitches forward.
            let bump = (std::f32::consts::PI * brk.powf(0.8)).sin();
            return s.crest_height * lerp(1.0, s.crest_peak, bump) * (1.0 - ease::in_quad(brk) * 0.72);
        }
        let rise = saturate(Self::surge(c) / s.crest_rise.max(0.02));
        s.crest_height * ease::out_cubic(rise)
    }

    /// Metres of forward throw per metre of height: the overhang.
    fn crest_curl_now(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        s.crest_curl * lerp(1.0, s.crest_curl_peak, ease::out_cubic(Self::break_amount(s, c, g)))
    }

    /// 0..1 how ragged the lip is: it tears itself apart as it breaks.
    fn crest_break_now(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        (s.crest_break * lerp(1.0, s.crest_break_peak, ease::out_cubic(Self::break_amount(s, c, g)))).min(1.0)
    }

    /// Metres down the line the crest stands, with its throw past the end.
    fn crest_distance(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        Self::surge(c) * c.length + s.crest_overshoot * ease::out_cubic(Self::break_amount(s, c, g))
    }

    /// Reads the sheet, the puddle and the flock from the settings and gives them to their
    /// modules. `fade` is 1 while the tide stands, going to 0 as it drains.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let brk = Self::break_amount(s, c, g);
        let drain = Self::drain_amount(s, c);

        // The sheet, re-cut around the crest. `tail` is negative: it starts behind the caster.
        let crest = Self::crest_distance(s, c, g);
        let tail = -s.sheet_tail;
        let head = crest + s.sheet_lead;
        let span = (head - tail).max(0.2);

        let anchor = (c.origin + c.direction * ((head + tail) * 0.5)).with_y(s.sheet_height);
        self.surface.set_placement(anchor, c.direction, Vec3::Y);

        self.liquid = LiquidParams {
            size_x: span,
            size_z: s.sheet_width.max(0.2),
            // Solved, not swept: the crest lands on the distance the surge has covered.
            wave_front: saturate((crest - tail) / span),
            fill: s.sheet_fill * lerp(1.0, 0.04, ease::in_quad(drain)),
            round: s.sheet_round,
            edge_soft: s.sheet_edge,
            edge_noise: s.sheet_ragged,
            edge_scale: s.sheet_ragged_scale,
            seed: self.seed,
            opacity: s.sheet_opacity * fade * g.opacity,
            contact_fade: s.contact_fade,

            wave_amp_a: s.swell_amp_a,
            wave_amp_b: s.swell_amp_b,
            wave_amp_c: s.swell_amp_c,
            wave_amp_d: s.swell_amp_d,
            wave_length_a: s.swell_length_a,
            wave_length_b: s.swell_length_b,
            wave_length_c: s.swell_length_c,
            wave_length_d: s.swell_length_d,
            wave_speed_a: s.swell_speed_a,
            wave_speed_b: s.swell_speed_b,
            wave_speed_c: s.swell_speed_c,
            wave_speed_d: s.swell_speed_d,
            wave_angle_a: s.swell_angle_a,
            wave_angle_b: s.swell_angle_b,
            wave_angle_c: s.swell_angle_c,
            wave_angle_d: s.swell_angle_d,
            steepness: s.steepness,

            chop: s.chop * g.noise_strength,
            chop_scale: s.chop_scale * g.noise_frequency,
            chop_speed: s.chop_speed * g.noise_speed,
            detail: s.detail * g.noise_strength,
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
            flow_radial: s.flow_radial,
            flow_radial_fall: s.flow_radial_fall,
            flow_eddy: s.flow_eddy,
            flow_eddy_scale: s.flow_eddy_scale,
            flow_eddy_speed: s.flow_eddy_speed,
            flow_gravity: s.flow_gravity,

            // The skin only matters once the sheet slows down: it comes in with the break.
            crust: s.crust * ease::out_quad(brk),
            crust_form: s.crust_form,
            crust_break: s.crust_break,
            crust_form_time: s.crust_form_time,
            crack_scale: s.crack_scale * g.noise_frequency,
            crack_stretch: s.crack_stretch,
            crack_width: s.crack_width,
            crust_advect: s.crust_advect,
            crust_period: s.crust_period,
            crust_bump: s.crust_bump,
            seam_glow: s.seam_glow,
            melt_glow: s.melt_glow,

            foam: s.foam,
            foam_scale: s.foam_scale * g.noise_frequency,
            foam_sharp: s.foam_sharp,
            foam_crest: s.foam_crest,
            foam_speed: s.foam_speed,

            crest_height: Self::crest_height_now(s, c, g),
            crest_back: s.crest_back,
            crest_face: s.crest_face,
            crest_curl: Self::crest_curl_now(s, c, g),
            crest_width: s.crest_width,
            crest_feather: s.crest_feather,
            crest_break: Self::crest_break_now(s, c, g),
            crest_break_scale: s.crest_break_scale * g.noise_frequency,

            pool_depth: s.pool_depth,
            depth_tint: s.depth_tint,
            translucency: s.translucency,
            ambient: s.ambient,
            specular: s.specular,
            shininess: s.shininess,
            fresnel: s.fresnel * g.fresnel,
            env_intensity: s.env_intensity,
            sky_intensity: s.sky_intensity,
            emissive: s.emissive,
            glow: s.glow * g.glow,
            normal_eps: s.normal_eps,

            color_deep: s.color_deep,
            color_shallow: s.color_shallow,
            color_crust: s.color_crust,
            color_seam: s.color_seam,
            color_hot: s.color_hot,
            color_foam: s.color_foam,
            color_spec: s.color_spec,
            color_sky: s.color_sky,
        };
        self.surface.set_visible(fx, self.liquid.opacity > 0.002);
        self.surface.update(fx, c.age, &self.liquid);

        // The puddle: it fills as the surge reaches its middle, then holds; drying eats it back
        // from the outside once the sheet is draining.
        let grow = saturate(Self::surge(c) / s.wet_along.max(0.05));
        let dry = saturate((drain - s.wet_dry_delay) / s.wet_dry_time.max(0.02));
        let recede = ease::in_quad(dry);
        self.wet.set_visible(fx, grow > 0.002 && recede < 0.999);
        self.wet.update(
            fx,
            &GroundParams {
                centre: Some(c.origin + c.direction * (s.wet_along * c.length)),
                yaw: c.direction.x.atan2(c.direction.z),
                height: s.wet_height,
                radius: s.wet_radius,
                grow,
                recede,
                fade: 1.0,
                seed: self.seed,
                edge: s.wet_edge,
                ragged: s.wet_ragged,
                ragged_scale: s.wet_ragged_scale,
                warp: s.wet_warp,
                relief: s.wet_relief,
                normal_step: s.wet_normal_step,
                ambient: s.wet_ambient,
                wrap: s.wet_wrap,
                specular: s.wet_specular,
                gloss: s.wet_gloss,
                parallax: s.wet_parallax,
                cell: s.wet_cell,
                lift: s.wet_lift,
                depth: s.wet_depth,
                detail: s.wet_detail,
                speed: s.wet_speed,
                flow: s.wet_flow,
                wind_angle: s.wet_wind_angle,
                additive: false,
                emissive: s.wet_emissive,
                opacity: s.wet_opacity,
                depth_fade: s.wet_depth_fade,
                color_base: s.color_wet_base,
                color_edge: s.color_wet_edge,
                color_glow: s.color_wet_glow,
                color_deep: s.color_wet_deep,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: g.opacity,
                ..default()
            },
        );

        // The droplet flock: its lead is the lip (the crest's profile only, a clean line).
        let lip = self.surface.lip_position(&self.liquid, 0.0);
        self.droplets.set_basis(c.origin, c.direction, c.side, c.length.max(0.2));
        self.droplets.set_colors(s.color_drop_a, s.color_drop_b, s.color_drop_c, Some(s.color_drop_d));
        self.droplets.update(
            fx,
            c.age,
            &SwarmParams {
                count: (s.drop_count * g.particle_count).round().min(MAX_DROPLETS as f32),
                lead_mode: LeadPath::Line,
                lead_s: saturate(Self::crest_distance(s, c, g) / c.length.max(0.2)),
                lead_rate: 0.0,
                lead_rise: s.drop_rise,
                hand_forward: 0.0,
                hand_side: 0.0,
                hand_height: lip.y + s.drop_lift,
                end_height: lip.y + s.drop_lift,
                lattice_x: s.drop_lattice_x,
                lattice_y: s.drop_lattice_y,
                lattice_z: s.drop_lattice_z,
                spacing_side: s.drop_spacing_side,
                spacing_up: s.drop_spacing_up,
                lag: s.drop_lag,
                jitter: s.drop_jitter * g.randomness,
                churn: s.drop_churn,
                breathe: s.drop_breathe,
                breathe_rate: s.drop_breathe_rate,
                wander: s.drop_wander * g.noise_strength,
                wander_scale: s.drop_wander_scale * g.noise_frequency,
                wander_speed: s.drop_wander_speed * g.noise_speed,
                gather: s.drop_gather,
                size: s.drop_size * g.particle_size,
                aspect: s.drop_aspect,
                size_jitter: s.drop_size_jitter * g.randomness,
                billboard: s.drop_billboard,
                bank: s.drop_bank,
                bank_max: s.drop_bank_max,
                dihedral: 0.0,
                flap_rate: 0.0,
                curl: s.drop_curl,
                edge_stretch: s.drop_edge_stretch,
                edge_gain: s.drop_edge_gain,
                // The reveal takes the droplets out from the back of the flock forward as the
                // sheet drains: spray falling out of the air.
                reveal: fade,
                reveal_spread: s.drop_reveal_spread,
                silhouette: Silhouette::Droplet,
                lit: s.drop_lit,
                tint: s.drop_tint,
                tint_jitter: s.drop_tint_jitter,
                tint_along: s.drop_tint_along,
                opacity: s.drop_opacity * g.opacity,
                glow: s.drop_glow * g.glow,
                soft_fade: s.drop_soft_fade,
                ..default()
            },
        );
        self.live = self.droplets.count();

        let spray = fx.particles.sys(self.spray);
        spray.set_gradient(s.color_spray_a, s.color_spray_b, s.color_spray_c, Some(s.color_spray_d));
        spray.u.gravity = Vec3::new(0.0, s.spray_gravity, 0.0);
        spray.u.size_scale = s.spray_size * g.particle_size * 7.0;
        spray.u.life_scale = s.spray_lifetime * 0.5 * g.particle_lifetime;
        spray.u.speed_scale = g.particle_speed;
        spray.u.opacity = g.opacity;
        spray.u.glow = 0.5 * g.glow;
        spray.u.turbulence = 0.2 * g.turbulence;

        let mist = fx.particles.sys(self.mist);
        mist.set_gradient(s.color_mist_a, s.color_mist_b, s.color_mist_c, Some(s.color_mist_d));
        mist.u.gravity = Vec3::new(0.0, s.mist_rise, 0.0);
        mist.u.size_scale = s.mist_size * g.particle_size;
        mist.u.life_scale = s.mist_lifetime * 0.5 * g.particle_lifetime;
        mist.u.speed_scale = s.mist_speed * g.particle_speed;
        mist.u.opacity = s.mist_opacity * g.opacity;
        mist.u.turbulence = s.mist_turbulence * g.turbulence;

        let clots = fx.particles.sys(self.clots);
        clots.set_gradient(s.color_clot_a, s.color_clot_b, s.color_clot_c, Some(s.color_clot_d));
        clots.u.gravity = Vec3::new(0.0, s.clot_gravity, 0.0);
        clots.u.size_scale = s.clot_size * g.particle_size * 7.0;
        clots.u.life_scale = s.clot_lifetime * 0.5 * g.particle_lifetime;
        clots.u.speed_scale = g.particle_speed;
        clots.u.opacity = g.opacity;
    }

    /// Spray, mist and clots shed off the breaking lip. `scale` thins them out once the wave
    /// is only draining.
    fn tide_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;

        let mut spray_count = (self.spray_emitter.tick(dt, s.spray_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if spray_count > 0 {
            let direction = (c.direction * 0.7).with_y(0.7).normalize();
            // Split across the lip, never all from one point.
            let batches = spray_count.min(SPRAY_BATCHES);
            let per = spray_count.div_ceil(batches);
            while spray_count > 0 {
                let across = fx.rand_range(-1.0, 1.0);
                let position = self.surface.lip_position(&self.liquid, across);
                fx.emit(
                    self.spray,
                    per.min(spray_count),
                    Emit { position, radius: s.spray_size * 2.5 + 0.08, direction: Some(direction), speed: s.spray_speed, speed_variance: 0.8, spread: 0.7, size: 0.1, size_variance: 0.75, life: s.spray_lifetime, life_variance: 0.5, spin: 0.0, ..default() },
                );
                spray_count = spray_count.saturating_sub(per);
            }
        }

        let mist_count = (self.mist_emitter.tick(dt, s.mist_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mist_count > 0 {
            let across = fx.rand_range(-0.8, 0.8);
            let position = self.surface.lip_position(&self.liquid, across);
            fx.emit(
                self.mist,
                mist_count,
                Emit { position, radius: s.sheet_width * 0.22, direction: Some(Vec3::Y), speed: s.mist_speed, speed_variance: 0.7, spread: 1.0, size: 0.7, size_variance: 0.5, life: s.mist_lifetime, life_variance: 0.4, spin: 0.3, ..default() },
            );
        }

        let clot_count = (self.clot_emitter.tick(dt, s.clot_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if clot_count > 0 {
            // Clots come off the back of the crest, where the sheet is slowest.
            let position = c.point_at(saturate(Self::surge(c) - 0.12)).with_y(s.sheet_height + 0.1);
            fx.emit(
                self.clots,
                clot_count,
                Emit {
                    position,
                    radius: s.sheet_width * 0.3,
                    direction: Some((c.direction * 0.4).with_y(1.0).normalize()),
                    speed: s.clot_speed,
                    speed_variance: 0.8,
                    spread: 0.85,
                    size: 0.1,
                    size_variance: 0.7,
                    life: s.clot_lifetime,
                    life_variance: 0.5,
                    spin: 6.0,
                    ..default()
                },
            );
        }
    }

    /// The wet strip under the crest, laid per metre of front travel so its spacing doesn't
    /// depend on the speed.
    fn slick_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let step = 1.0 / s.slick_rate.max(0.05);
        while c.front - self.slick_distance >= step {
            self.slick_distance += step;
            let mut pos = c.point_at(saturate(self.slick_distance / c.length));
            // Jittered across the line so the marks don't read as a row of coins.
            let wander = s.sheet_width * 0.22;
            pos.x += c.side.x * fx.rand_range(-wander, wander);
            pos.z += c.side.z * fx.rand_range(-wander, wander);
            let radius = s.slick_radius * fx.rand_range(0.75, 1.25);
            fx.decal(DecalType::Foam, pos, DecalOptions { radius, life: s.slick_life, intensity: s.slick_intensity, color_a: Some(s.color_slick_a), color_b: Some(s.color_slick_b), height: 0.014, ..default() });
        }
    }
}

impl Ability for Crimsontide {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // 96 segments a side: below about 48 the cusps facet and the curl turns into a chamfer.
        let surface = LiquidSurface::new(fx, LiquidOptions { segments: 96, mode: LiquidMode::Wave, depth_write: true, double_side: true, render_order: 8.0, name: "CrimsonTide:sheet".into() });
        // The puddle is laid over the floor: soaked stone is darker than dry stone.
        let wet = GroundField::new(fx, GroundOptions { mode: GroundMode::Wet, additive: false, depth_test: true, render_order: Some(5.0), name: Some("CrimsonTide:wet".into()), ..default() });
        // The spray flock: dark wet bodies, not lights.
        let droplets = Swarm::new(fx, SwarmOptions { capacity: MAX_DROPLETS, silhouette: Silhouette::Droplet, additive: false, render_order: 12.0, name: None });

        // Spray: the droplets that leave the lip and fall. Beads, not sparks.
        let spray = fx.particles.get("crimsontide.spray", ParticleOptions { capacity: 2400, shape: ParticleShape::Soft, additive: false, lit: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(spray).u;
        u.drag = 0.6;
        u.end_size = 0.55;
        u.size_in = 0.03;
        u.fade_in = 0.04;
        u.fade_out = 0.5;

        // The fine red haze standing over the wave.
        let mist = fx.particles.get("crimsontide.mist", ParticleOptions { capacity: 1200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(mist).u;
        u.drag = 1.9;
        u.end_size = 2.6;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.35;

        // Clots: the heavy gobbets that roll off the back of the wave and land.
        let clots = fx.particles.get("crimsontide.clots", ParticleOptions { capacity: 900, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(clots).u;
        u.drag = 0.2;
        u.end_size = 0.7;
        u.fade_out = 0.65;

        Crimsontide {
            surface,
            wet,
            droplets,
            spray,
            mist,
            clots,
            spray_emitter: RateEmitter::default(),
            mist_emitter: RateEmitter::default(),
            clot_emitter: RateEmitter::default(),
            seed: 0.0,
            slick_distance: 0.0,
            live: 0,
            liquid: LiquidParams::default(),
        }
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    /// The crest curls over and collapses.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        Self::impact_len(s, g)
    }

    /// Then it soaks away.
    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        Self::fade_len(s)
    }

    /// A slow swell on the light, so the wet floor breathes.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.88 + 0.12 * (c.age * 2.6).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.spray_emitter.reset();
        self.mist_emitter.reset();
        self.clot_emitter.reset();
        self.slick_distance = 0.0;

        self.surface.clear_ripples();

        self.seed = fx.rand() * 100.0;
        self.droplets.roll(fx, Some(self.seed));

        self.sync(s, c, fx, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);

        // The light rides the lip, not the floor under it.
        c.position = self.surface.lip_position(&self.liquid, 0.0);

        self.tide_fx(s, c, fx, dt, 1.0);
        self.slick_fx(s, c, fx);

        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let lip = self.surface.lip_position(&self.liquid, 0.0);
        let pos = c.point_at(1.0);

        // The sheet of blood thrown up where it dumps: a splash dome with almost no body.
        fx.burst(
            BurstMode::Water,
            lip,
            BurstOptions {
                radius: s.burst_size * 0.25,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.6,
                intensity: s.burst_intensity,
                opacity: 0.85,
                fresnel: 1.4,
                displace: 0.7,
                squash: 0.55,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        // The ring that runs out across the floor.
        fx.decal(DecalType::Shockwave, pos, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.55, width: 0.07, intensity: 0.8, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        // A wide slick where the tide dumped.
        fx.decal(DecalType::Foam, pos, DecalOptions { radius: s.slick_radius * 2.1, life: s.slick_life * 1.5, intensity: s.slick_intensity * 1.2, color_a: Some(s.color_slick_a), color_b: Some(s.color_slick_b), height: 0.015, ..default() });

        // Ring the sheet (the packets are fractions of the half-extents and a timestamp).
        let packets = s.burst_ripples.round().max(0.0) as usize;
        let front_u = self.liquid.wave_front * 2.0 - 1.0;
        for _ in 0..packets {
            let v = fx.rand_range(-0.8, 0.8);
            let strength = fx.rand_range(0.6, 1.2);
            self.surface.ripple(front_u, v, strength, Some(c.age));
        }

        // Spray and clots thrown out of the break.
        let thrown = Emit { speed_variance: 0.85, spread: 0.95, size_variance: 0.8, life_variance: 0.6, ..default() };
        fx.emit(
            self.spray,
            (s.burst_spray * g.particle_count).round() as usize,
            Emit { position: lip, radius: s.sheet_width * 0.3, direction: Some((c.direction * 0.6).with_y(0.8).normalize()), speed: s.spray_speed * 2.1, size: 0.13, life: s.spray_lifetime * 1.4, spin: 0.0, ..thrown },
        );

        let up = (c.direction * 0.35).with_y(1.0).normalize();
        fx.emit(self.clots, (s.burst_clots * g.particle_count).round() as usize, Emit { position: pos, radius: s.sheet_width * 0.35, direction: Some(up), speed: s.clot_speed * 1.7, size: 0.12, life: s.clot_lifetime * 1.3, spin: 9.0, ..thrown });

        fx.emit(self.mist, (34.0 * g.particle_count).round() as usize, Emit { position: pos, radius: s.sheet_width * 0.35, direction: Some(up), speed: s.mist_speed * 2.4, spread: 1.0, size: 1.2, life: s.mist_lifetime * 1.2, spin: 0.4, ..thrown });

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // `t` runs 0..1 while the crest breaks, then 1..2 while the sheet drains: the water
        // hangs and then goes.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_quad(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade);

        c.position = self.surface.lip_position(&self.liquid, 0.0);

        // The break is the loudest beat; the drain is nearly silent.
        self.tide_fx(s, c, fx, dt, if t <= 1.0 { 1.35 * (1.0 - 0.4 * t) } else { fade * 0.22 });
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 0;
        self.surface.reset(fx);
        self.droplets.reset(fx);
        self.wet.set_visible(fx, false);
        self.wet.clear_marks();
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Crimsontide>("crimsontide");
}
