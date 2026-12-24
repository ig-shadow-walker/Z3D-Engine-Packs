//! Tiderush: a breaking wave that lights the floor through itself (the reference's
//! `TiderushAbility`). A heightfield wave surges down the aimed line, curls, dumps past the end
//! and runs off; the caustic net on the floor is bound to the same height field, so the light on
//! the ground is the wave seen a second time.
//!
//! The sheet is a fixed-length window of water (`sheetSpan`) with the crest seated at
//! `crestSeat` along it, so there is always water ahead of the lip for the net to play in. The
//! swell is written in mirror pairs because the net's frame is the sheet's mirror image across
//! the lane: a wave set symmetric about the lane maps onto itself.

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Tiderush as Settings};
use crate::vfx::caustics::{CausticShape, CausticSource, Caustics, CausticsOptions, CausticsParams};
use crate::vfx::liquid_surface::{LiquidMode, LiquidOptions, LiquidParams, LiquidSurface};

/// How many points along the lip one frame's droplets are split between: a breaking wave sheds
/// along its whole lip.
const SPRAY_BATCHES: usize = 5;

pub struct Tiderush {
    surface: LiquidSurface,
    net: Caustics,
    spray: ParticleId,
    mist: ParticleId,
    glints: ParticleId,
    spray_emitter: RateEmitter,
    mist_emitter: RateEmitter,
    glint_emitter: RateEmitter,
    ripple_emitter: RateEmitter,
    /// Rolled for each cast so no two waves break the same way.
    seed: f32,
    /// Metres of front travel already paid out in floor marks.
    wet_distance: f32,
    /// Ripple packets this cast has posted (at most the sheet's eight slots).
    packets: usize,
    /// What the sheet was last given (the lip is read from it).
    liquid: LiquidParams,
}

impl Tiderush {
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

    /// 0..1 through the run-off.
    fn drain_amount(s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate(c.fade_time / Self::fade_len(s))
    }

    /// The crest's height in metres now: it grows over the first `crestRise` of the run,
    /// swells to `crestPeak` and dumps at the break, and is a dying swell through the run-off.
    fn crest_height_now(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        let brk = Self::break_amount(s, c, g);
        let drain = Self::drain_amount(s, c);
        if drain > 0.0 {
            return s.crest_height * 0.24 * (1.0 - ease::out_quad(drain));
        }
        if brk > 0.0 {
            // Fast rise, slow dump: the lip is highest just as it pitches forward.
            let bump = (std::f32::consts::PI * brk.powf(0.8)).sin();
            return s.crest_height * lerp(1.0, s.crest_peak, bump) * (1.0 - ease::in_quad(brk) * 0.7);
        }
        let rise = saturate(Self::surge(c) / s.crest_rise.max(0.02));
        s.crest_height * ease::out_cubic(rise)
    }

    /// Metres of forward throw per metre of height: the overhang.
    fn crest_curl_now(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        s.crest_curl * lerp(1.0, s.crest_curl_peak, ease::out_cubic(Self::break_amount(s, c, g)))
    }

    /// 0..1 how ragged the lip is: it tears itself apart as it goes over.
    fn crest_break_now(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        (s.crest_break * lerp(1.0, s.crest_break_peak, ease::out_cubic(Self::break_amount(s, c, g)))).min(1.0)
    }

    /// Metres down the line the crest stands, with its throw past the end.
    fn crest_distance(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        Self::surge(c) * c.length + s.crest_overshoot * ease::out_cubic(Self::break_amount(s, c, g))
    }

    /// Reads the window, the sheet and the net from the settings and gives them to their
    /// modules. The sheet is updated before the net, which reads the sheet's numbers. `fade` is
    /// 1 while the wave stands, going to 0 as it runs off.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let brk = Self::break_amount(s, c, g);
        let drain = Self::drain_amount(s, c);

        // The travelling window: `tail` is pinned behind the caster until the window has run
        // far enough for its own length to take over.
        let crest = Self::crest_distance(s, c, g);
        let head = crest + s.sheet_span * (1.0 - s.crest_seat);
        let tail = (crest - s.sheet_span * s.crest_seat).max(-s.sheet_tail);
        let span = (head - tail).max(0.2);

        let anchor = (c.origin + c.direction * ((head + tail) * 0.5)).with_y(s.sheet_height);
        self.surface.set_placement(anchor, c.direction, Vec3::Y);

        let crest_height = Self::crest_height_now(s, c, g);
        self.liquid = LiquidParams {
            size_x: span,
            size_z: s.sheet_width.max(0.2),
            // Solved, not swept: once the tail unpins this is exactly `crestSeat`.
            wave_front: saturate((crest - tail) / span),
            fill: s.sheet_fill * lerp(1.0, 0.05, ease::in_quad(drain)),
            round: s.sheet_round,
            edge_soft: s.sheet_edge,
            edge_noise: s.sheet_ragged,
            edge_scale: s.sheet_ragged_scale,
            seed: self.seed,
            opacity: s.sheet_opacity * fade * g.opacity,
            contact_fade: s.contact_fade,

            // The swell, in mirror pairs.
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

            // The flow: foam, and nothing else.
            flow_angle: s.flow_angle,
            flow_speed: s.flow_speed,
            flow_radial: s.flow_radial,
            flow_radial_fall: s.flow_radial_fall,
            flow_eddy: s.flow_eddy,
            flow_eddy_scale: s.flow_eddy_scale,
            flow_eddy_speed: s.flow_eddy_speed,
            flow_gravity: s.flow_gravity,

            foam: s.foam,
            foam_scale: s.foam_scale * g.noise_frequency,
            foam_sharp: s.foam_sharp,
            foam_crest: s.foam_crest,
            foam_speed: s.foam_speed,
            // The froth's speed gate (these are the crust's numbers too; the crust is off).
            crust_form: s.foam_gate_low,
            crust_break: s.foam_gate_high.max(s.foam_gate_low + 0.01),
            // Neither is gated by `crust`: left at their defaults they light the whole sheet
            // with `colorHot` once foam asks for a surface speed. Water is not lit from inside.
            melt_glow: 0.0,
            seam_glow: 0.0,

            crest_height,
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
            glow: s.glow * g.glow,
            normal_eps: s.normal_eps,
            color_deep: s.color_deep,
            color_shallow: s.color_shallow,
            color_foam: s.color_foam,
            color_spec: s.color_spec,
            color_sky: s.color_sky,
            ..default()
        };
        self.surface.set_visible(fx, self.liquid.opacity > 0.002);
        self.surface.update(fx, c.age, &self.liquid);

        // The net, centred on the window in the window's own frame: the yaw lays the quad's
        // local +X along the sheet's axis, since the bound height field is sampled in the
        // sheet's metres. It reads the sheet's numbers, copied after the sheet's update.
        self.net.bind_source(self.surface.uniforms(), None);
        self.net.set_visible(fx, fade > 0.002);
        self.net.update(
            fx,
            &CausticsParams {
                centre: Some(anchor.with_y(0.0)),
                yaw: (-c.direction.z).atan2(c.direction.x),
                height: s.net_height,
                // A disc sized off the water's half-width, so the light stops where the water does.
                radius: (s.sheet_width * 0.5 * s.net_reach).max(0.2),
                fade,
                // The lever arm of the fold: the net sharpens as the wave stands up.
                depth: s.net_depth + s.net_depth_crest * crest_height,
                ior: s.net_ior,
                dispersion: s.net_dispersion,
                sample_step: s.net_step,
                absorb: s.net_absorb,
                fold_floor: s.net_fold_floor,
                threshold: s.net_threshold,
                // The collapse folds the surface hardest, so the floor flares with it.
                gain: s.net_gain * lerp(1.0, s.net_break_gain, ease::out_quad(brk) * (1.0 - drain)),
                sharpness: s.net_sharp,
                rolloff: s.net_rolloff,
                penumbra: s.net_penumbra,
                wash: s.net_wash,
                fringe_at: s.net_fringe_at,
                emissive: s.net_emissive,
                opacity: s.net_opacity,
                depth_fade: s.net_depth_fade,
                additive: true,
                color_net: s.color_net,
                color_fringe: s.color_fringe,
                color_wash: s.color_wash,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: g.opacity,
                ..default()
            },
        );

        let spray = fx.particles.sys(self.spray);
        spray.set_gradient(s.color_spray_a, s.color_spray_b, s.color_spray_c, Some(s.color_spray_d));
        spray.u.gravity = Vec3::new(0.0, s.spray_gravity, 0.0);
        spray.u.size_scale = s.spray_size * g.particle_size * 7.0;
        spray.u.life_scale = s.spray_lifetime * 0.5 * g.particle_lifetime;
        spray.u.speed_scale = g.particle_speed;
        spray.u.opacity = g.opacity;
        spray.u.glow = 0.4 * g.glow;
        spray.u.turbulence = 0.2 * g.turbulence;

        let mist = fx.particles.sys(self.mist);
        mist.set_gradient(s.color_mist_a, s.color_mist_b, s.color_mist_c, Some(s.color_mist_d));
        mist.u.gravity = Vec3::new(0.0, s.mist_rise, 0.0);
        mist.u.size_scale = s.mist_size * g.particle_size;
        mist.u.life_scale = s.mist_lifetime * 0.5 * g.particle_lifetime;
        mist.u.speed_scale = s.mist_speed * g.particle_speed;
        mist.u.opacity = s.mist_opacity * g.opacity;
        mist.u.turbulence = s.mist_turbulence * g.turbulence;

        let glints = fx.particles.sys(self.glints);
        glints.set_gradient(s.color_glint_a, s.color_glint_b, s.color_glint_c, Some(s.color_glint_d));
        glints.u.gravity = Vec3::new(0.0, s.glint_gravity, 0.0);
        glints.u.size_scale = s.glint_size * g.particle_size * 7.0;
        glints.u.life_scale = s.glint_lifetime * 0.5 * g.particle_lifetime;
        glints.u.speed_scale = g.particle_speed;
        glints.u.opacity = g.opacity;
        glints.u.glow = s.glint_glow * g.glow;
    }

    /// Droplets, mist and glints off the lip, and the ripple packets the lip leaves in the
    /// water behind it (the net has bound the same packets, so they ring the floor too).
    /// `scale` thins them out once the wave is only running off.
    fn tide_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;

        let mut spray_count = (self.spray_emitter.tick(dt, s.spray_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if spray_count > 0 {
            let direction = (c.direction * 0.75).with_y(0.65).normalize();
            // Split along the lip, never all from one point.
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

        let glint_count = (self.glint_emitter.tick(dt, s.glint_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if glint_count > 0 {
            let across = fx.rand_range(-1.0, 1.0);
            let position = self.surface.lip_position(&self.liquid, across);
            fx.emit(
                self.glints,
                glint_count,
                Emit {
                    position,
                    radius: s.sheet_width * 0.12,
                    direction: Some((c.direction * 0.5).with_y(0.85).normalize()),
                    speed: s.glint_speed,
                    speed_variance: 0.85,
                    spread: 0.9,
                    size: 0.07,
                    size_variance: 0.8,
                    life: s.glint_lifetime,
                    life_variance: 0.6,
                    spin: 0.0,
                    ..default()
                },
            );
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

        // The lip smacking the water behind it: `waveFront` is already a fraction of the sheet.
        let packets = self.ripple_emitter.tick(dt, s.ripple_rate * scale, g);
        for _ in 0..packets {
            let u = self.liquid.wave_front * 2.0 - 1.0;
            let v = fx.rand_range(-s.ripple_span, s.ripple_span);
            let strength = fx.rand_range(0.5, 1.1);
            self.surface.ripple(u, v, strength, Some(c.age));
        }
        if packets > 0 {
            self.packets = (self.packets + packets).min(8);
        }
    }

    /// The wet strip the wave leaves, laid per metre of front travel so its spacing doesn't
    /// depend on the speed.
    fn wet_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let step = 1.0 / s.wet_rate.max(0.05);
        while c.front - self.wet_distance >= step {
            self.wet_distance += step;
            let mut pos = c.point_at(saturate(self.wet_distance / c.length));
            // Jittered across the line so the marks don't read as a row of coins.
            let wander = s.sheet_width * 0.2;
            pos.x += c.side.x * fx.rand_range(-wander, wander);
            pos.z += c.side.z * fx.rand_range(-wander, wander);
            let radius = s.wet_radius * fx.rand_range(0.75, 1.25);
            fx.decal(DecalType::Foam, pos, DecalOptions { radius, life: s.wet_life, intensity: s.wet_intensity, color_a: Some(s.color_wet_a), color_b: Some(s.color_wet_b), height: 0.013, ..default() });
        }
    }
}

impl Ability for Tiderush {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // 96 segments a side: below about 48 the cusps facet and the curl turns into a chamfer.
        let surface = LiquidSurface::new(fx, LiquidOptions { segments: 96, mode: LiquidMode::Wave, depth_write: true, double_side: true, render_order: 8.0, name: "Tiderush:sheet".into() });
        // The net: a DISC, which doesn't care which way the quad is turned, sized and centred on
        // the travelling window every frame.
        let net = Caustics::new(fx, CausticsOptions { source: CausticSource::Wave, shape: CausticShape::Disc, additive: true, depth_test: true, render_order: 7.0, name: Some("Tiderush:net".into()), ..default() });

        // The droplets thrown off the lip: soft rounds, not streaks.
        let spray = fx.particles.get("tiderush.spray", ParticleOptions { capacity: 2400, shape: ParticleShape::Soft, additive: false, lit: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(spray).u;
        u.drag = 0.6;
        u.end_size = 0.5;
        u.size_in = 0.03;
        u.fade_in = 0.04;
        u.fade_out = 0.5;

        // The haze standing over the break, non-additive so it hides the sheet behind it.
        let mist = fx.particles.get("tiderush.mist", ParticleOptions { capacity: 1200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(mist).u;
        u.drag = 1.9;
        u.end_size = 2.4;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.35;

        // Glints: airborne droplets catching the light the floor catches. The only light here.
        let glints = fx.particles.get("tiderush.glints", ParticleOptions { capacity: 1400, shape: ParticleShape::Soft, additive: true, soft_fade: 0.2, ..default() });
        let u = &mut fx.particles.sys(glints).u;
        u.drag = 0.9;
        u.end_size = 0.3;
        u.size_in = 0.02;
        u.fade_in = 0.03;
        u.fade_out = 0.55;

        Tiderush {
            surface,
            net,
            spray,
            mist,
            glints,
            spray_emitter: RateEmitter::default(),
            mist_emitter: RateEmitter::default(),
            glint_emitter: RateEmitter::default(),
            ripple_emitter: RateEmitter::default(),
            seed: 0.0,
            wet_distance: 0.0,
            packets: 0,
            liquid: LiquidParams::default(),
        }
    }

    /// How many of the sheet's eight ripple slots this cast has posted into.
    fn instance_count(&self) -> usize {
        self.packets
    }

    /// The crest pitches over and collapses.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        Self::impact_len(s, g)
    }

    /// Then it runs off the floor.
    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        Self::fade_len(s)
    }

    /// A slow swell on the light, so the wet floor breathes.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.87 + 0.13 * (c.age * 2.3).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.spray_emitter.reset();
        self.mist_emitter.reset();
        self.glint_emitter.reset();
        self.ripple_emitter.reset();
        self.wet_distance = 0.0;
        self.packets = 0;

        self.surface.clear_ripples();
        self.net.reset(fx);

        self.seed = fx.rand() * 100.0;

        self.sync(s, c, fx, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);

        // The light rides the lip, not the floor under it.
        c.position = self.surface.lip_position(&self.liquid, 0.0);

        self.tide_fx(s, c, fx, dt, 1.0);
        self.wet_fx(s, c, fx);

        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let lip = self.surface.lip_position(&self.liquid, 0.0);
        let pos = c.point_at(1.0);

        // The sheet of water thrown up where it dumps: a splash dome with almost no body.
        fx.burst(
            BurstMode::Water,
            lip,
            BurstOptions {
                radius: s.burst_size * 0.25,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.6,
                intensity: s.burst_intensity,
                opacity: 0.85,
                fresnel: 1.5,
                displace: 0.7,
                squash: 0.55,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        // The ring that runs out across the floor.
        fx.decal(DecalType::Shockwave, pos, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.55, width: 0.06, intensity: 0.9, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        // The tide line where it dumped.
        fx.decal(DecalType::Foam, pos, DecalOptions { radius: s.wet_radius * 2.1, life: s.wet_life * 1.5, intensity: s.wet_intensity * 1.2, color_a: Some(s.color_wet_a), color_b: Some(s.color_wet_b), height: 0.014, ..default() });

        // Ring the sheet hard: the net has bound the same packets, so the floor rings too.
        let packets = s.burst_ripples.round().max(0.0) as usize;
        let front_u = self.liquid.wave_front * 2.0 - 1.0;
        for _ in 0..packets {
            let v = fx.rand_range(-s.ripple_span, s.ripple_span);
            let strength = fx.rand_range(0.7, 1.3);
            self.surface.ripple(front_u, v, strength, Some(c.age));
        }
        self.packets = (self.packets + packets).min(8);

        // Droplets and glints thrown out of the collapse.
        let thrown = Emit {
            position: lip,
            radius: s.sheet_width * 0.28,
            direction: Some((c.direction * 0.6).with_y(0.8).normalize()),
            speed_variance: 0.85,
            spread: 0.95,
            size_variance: 0.8,
            life_variance: 0.6,
            spin: 0.0,
            ..default()
        };
        fx.emit(self.spray, (s.burst_spray * g.particle_count).round() as usize, Emit { speed: s.spray_speed * 2.1, size: 0.12, life: s.spray_lifetime * 1.4, ..thrown });
        fx.emit(self.glints, (s.burst_glints * g.particle_count).round() as usize, Emit { speed: s.glint_speed * 2.4, size: 0.08, life: s.glint_lifetime * 1.3, ..thrown });
        fx.emit(
            self.mist,
            (36.0 * g.particle_count).round() as usize,
            Emit { position: pos, radius: s.sheet_width * 0.32, direction: Some(Vec3::Y), speed: s.mist_speed * 2.4, spread: 1.0, size: 1.1, life: s.mist_lifetime * 1.2, spin: 0.4, ..thrown },
        );

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.5 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // `t` runs 0..1 while the crest breaks, then 1..2 while the sheet runs off: the water
        // hangs and then goes.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_quad(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade);

        c.position = self.surface.lip_position(&self.liquid, 0.0);

        // The break is the loudest beat; the run-off is nearly silent.
        self.tide_fx(s, c, fx, dt, if t <= 1.0 { 1.3 - 0.4 * t } else { fade * 0.2 });
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.packets = 0;
        self.surface.reset(fx);
        self.net.clear_ripples();
        self.net.set_visible(fx, false);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Tiderush>("tiderush");
}
