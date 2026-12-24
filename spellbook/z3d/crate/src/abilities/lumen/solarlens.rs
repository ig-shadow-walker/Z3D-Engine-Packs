//! Solar Lens: a burning glass hung over the aimed circle (the reference's `SolarLensAbility`).
//!
//! Three beats. The element climbs out to the zone as the front runs down the line; on arrival it
//! pulls focus, the cone under it collapsing from a soft wash into a coin-sized spot; then the
//! spot walks a rosette across the floor for `lifetime` seconds, charring a trail of pits.
//!
//! Four shapes: the element (a sundisc `Shell`), the light arriving on the floor (`Caustics`,
//! SCROLL source, CONE envelope: the apex is the element, the axis the element-to-spot line), the
//! char (`GroundField` POCK, its pits stored as fractions of the zone radius) and a `LensFlare` on
//! the burn, occlusion-tested against the scene. Pulling focus is one number, the cone angle,
//! ramped from `focusWide` to `focusTight`; the flare, the light, the embers and the pits all read
//! the same 0..1. A cast keeps a seed, the moment focus was pulled and how many pits it has laid.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Solarlens as Settings, SpellbookSettings};
use crate::shell_block;
use crate::vfx::caustics::{CausticShape, CausticSource, Caustics, CausticsOptions, CausticsParams};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::lens_flare::{LensFlare, LensFlareOptions, LensFlareParams};
use crate::vfx::shell::{Shell, ShellMode, ShellOptions, ShellState};

/// Pits the char field carries at once (the oldest is recycled).
const CHAR_MARKS: usize = 64;
/// Ghosts built into the flare.
const FLARE_GHOSTS: usize = 8;
/// Pits laid in one frame, at most.
const MAX_MARKS_PER_FRAME: usize = 6;

pub struct Solarlens {
    disc: Shell,
    net: Caustics,
    char_field: GroundField,
    flare: LensFlare,
    embers: ParticleId,
    smoke: ParticleId,
    motes: ParticleId,
    ember_emitter: RateEmitter,
    smoke_emitter: RateEmitter,
    mote_emitter: RateEmitter,
    /// The one dice roll a cast makes.
    seed: f32,
    /// When focus was pulled, on the cast's clock; -1 before.
    ignite_at: f32,
    /// Pits laid so far.
    marks_laid: i64,
    /// The light's breathing, kept for `light_shimmer`.
    light_pulse: f32,
    light_pulse_speed: f32,
}

impl Solarlens {
    /// How far focus has been pulled, 0..1.
    fn focus(&self, s: &Settings, c: &CastCtx) -> f32 {
        if self.ignite_at < 0.0 {
            return 0.0;
        }
        let t = saturate((c.age - self.ignite_at) / s.focus_time.max(0.01));
        t.powf(s.focus_curve.max(0.05))
    }

    /// Turns of the walk's carrier angle.
    fn walk_phase(&self, s: &Settings, c: &CastCtx) -> f32 {
        if self.ignite_at < 0.0 {
            return 0.0;
        }
        (c.age - self.ignite_at).max(0.0) * s.walk_speed
    }

    /// The rosette, in fractions of the zone radius: x along `side`, y along `direction`.
    fn walk_offset(&self, s: &Settings, phase: f32) -> Vec2 {
        let theta = phase * TAU + s.walk_phase;
        let lobe = 0.5 - 0.5 * (s.walk_petals * theta).cos();
        let mut r = lerp(s.walk_inner, s.walk_outer, lobe);
        // Jitter on the radius, not the position, so the spot doesn't judder sideways.
        r += s.walk_wobble * (theta * s.walk_wobble_rate + self.seed).sin();
        Vec2::new(theta.cos() * r, theta.sin() * r)
    }

    /// The middle of the aimed circle, on the floor.
    fn zone_centre(c: &CastCtx) -> Vec3 {
        c.point_at(1.0)
    }

    /// Where the burning point is: straight under the element before ignition, then on the walk.
    fn focus_point(&self, s: &Settings, c: &CastCtx) -> Vec3 {
        let mut out = Self::zone_centre(c);
        if self.ignite_at < 0.0 {
            out += c.direction * s.lens_lead;
            out.y = 0.0;
            return out;
        }
        let walk = self.walk_offset(s, self.walk_phase(s, c));
        let radius = s.zone_radius;
        out += c.side * (walk.x * radius) + c.direction * (walk.y * radius);
        out.y = 0.0;
        out
    }

    /// Where the element hangs: it rides the front and climbs as it goes, then bobs and sways.
    fn lens_point(&self, s: &Settings, c: &CastCtx) -> Vec3 {
        let u = if c.phase == CastPhase::Travel { c.u } else { 1.0 };
        let climb = u.powf(s.lens_climb.max(0.05));
        let mut out = c.point_at(u);
        out += c.direction * (s.lens_lead * u);
        out += c.side * (s.lens_sway * (c.age * s.lens_sway_speed * TAU + self.seed).sin() * u);
        out.y = s.lens_altitude * climb + s.lens_bob * (c.age * s.lens_bob_speed * TAU + self.seed * 0.7).sin() * u;
        out
    }

    /// The lit patch's radius on the floor, metres.
    fn spot_radius(&self, s: &Settings, c: &CastCtx) -> f32 {
        let lens = self.lens_point(s, c);
        let focus = self.focus_point(s, c);
        let drop = lens.distance(focus).max(0.2);
        drop * lerp(s.focus_wide, s.focus_tight, self.focus(s, c)).tan()
    }

    /// Pushes the settings and the cast's state into all four systems. `fade` is 1 while the lens
    /// burns, going to 0 as it lets go.
    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let focus = self.focus(s, c);
        self.light_pulse = s.light_pulse;
        self.light_pulse_speed = s.light_pulse_speed;

        let lens = self.lens_point(s, c);
        let spot = self.focus_point(s, c);
        let centre = Self::zone_centre(c);
        let mut axis = spot - lens;
        let drop = axis.length().max(0.2);
        axis *= 1.0 / drop;

        // The element: Shell eases its radius on `t` itself.
        let state = ShellState { origin: Some(lens), axis: Some(axis), side: Some(c.side), span: drop.max(0.05), t: focus, fade, seed: self.seed };
        self.disc.sync(fx, &shell_block!(s, disc), &state);

        // The light on the floor. The cone angle is the whole of pulling focus.
        self.net.update(
            fx,
            &CausticsParams {
                centre: Some(spot),
                light_axis: Some(axis),
                yaw: 0.0,
                height: 0.016,
                radius: s.net_radius.max(0.1),
                length: (s.net_radius * 2.0).max(0.2),
                fade: fade * lerp(0.35, 1.0, focus),
                front: 0.5,
                now: if self.ignite_at < 0.0 { 0.0 } else { self.ignite_at },
                seed: self.seed,
                depth: s.net_depth,
                ior: s.net_ior,
                dispersion: s.net_dispersion,
                sample_step: s.net_sample_step,
                absorb: s.net_absorb,
                fold_floor: s.net_fold_floor,
                threshold: s.net_threshold,
                gain: s.net_gain,
                sharpness: s.net_sharpness,
                rolloff: s.net_rolloff,
                source_amp: s.net_amp,
                cell_scale: s.net_cell_scale,
                cell_ratio: s.net_cell_ratio,
                cell_jitter: s.net_cell_jitter,
                drift_angle: s.net_drift_angle,
                drift_speed: s.net_drift_speed,
                boil: s.net_boil,
                ridge_mix: s.net_ridge_mix,
                ridge_scale: s.net_ridge_scale,
                ridge_power: s.net_ridge_power,
                penumbra: s.net_penumbra,
                cone_angle: lerp(s.focus_wide, s.focus_tight, focus).clamp(0.01, 1.5),
                projector_height: drop,
                additive: true,
                emissive: s.net_emissive * g.glow,
                opacity: s.net_opacity * g.opacity,
                wash: s.net_wash,
                fringe_at: s.net_fringe_at,
                depth_fade: s.net_depth_fade,
                color_net: s.color_net,
                color_fringe: s.color_fringe,
                color_wash: s.color_wash,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: 1.0,
                ..default()
            },
        );

        // The char.
        self.char_field.update(
            fx,
            &GroundParams {
                centre: Some(centre),
                yaw: 0.0,
                height: 0.012,
                radius: s.zone_radius.max(0.2),
                length: (s.zone_radius * 2.0).max(0.2),
                grow: 1.0,
                recede: 0.0,
                fade,
                seed: self.seed,
                edge: s.char_edge,
                ragged: s.char_ragged,
                ragged_scale: s.char_ragged_scale,
                warp: s.char_warp,
                relief: s.char_relief,
                normal_step: s.char_normal_step,
                ambient: s.char_ambient,
                wrap: s.char_wrap,
                specular: s.char_specular,
                gloss: s.char_gloss,
                parallax: s.char_parallax,
                depth: s.char_depth,
                lift: s.char_lift,
                sharp: s.char_sharp,
                detail: s.char_detail,
                mark_life: s.char_mark_life,
                mark_radius: s.char_mark_radius,
                additive: false,
                emissive: s.char_emissive * g.glow,
                opacity: s.char_opacity * g.opacity,
                depth_fade: s.char_depth_fade,
                color_base: s.color_char_base,
                color_edge: s.color_char_edge,
                color_glow: s.color_char_glow,
                color_deep: s.color_char_deep,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: 1.0,
                ..default()
            },
        );

        // The flare, a few centimetres over the burn so a body crosses it rather than only feet.
        self.flare.set_anchor_xyz(spot.x, spot.y + s.focus_lift, spot.z);
        let flare = LensFlareParams {
            intensity: s.flare_intensity * focus * fade * g.glow,
            opacity: s.flare_opacity * g.opacity,
            seed: self.seed,
            headroom: s.flare_headroom,
            occlusion: s.flare_occlusion,
            occ_radius: s.flare_occ_radius,
            occ_taps: s.flare_occ_taps,
            occ_fade: s.flare_occ_fade,
            occ_spin: s.flare_occ_spin,
            edge_start: s.flare_edge_start,
            edge_end: s.flare_edge_end,
            core_size: s.flare_core_size,
            core_glow: s.flare_core_glow,
            burst_blades: s.flare_burst_blades,
            burst_length: s.flare_burst_length,
            burst_sharp: s.flare_burst_sharp,
            burst_jitter: s.flare_burst_jitter,
            burst_spin: s.flare_burst_spin,
            halo_size: s.flare_halo_size,
            halo_width: s.flare_halo_width,
            halo_glow: s.flare_halo_glow,
            streak_length: s.flare_streak_length,
            streak_thickness: s.flare_streak_thickness,
            streak_falloff: s.flare_streak_falloff,
            streak_tight: s.flare_streak_tight,
            streak_glow: s.flare_streak_glow,
            streak_tilt: s.flare_streak_tilt,
            streak_grain: s.flare_streak_grain,
            streak_chroma: s.flare_streak_chroma,
            ghosts: s.flare_ghosts,
            ghost_spacing: s.flare_ghost_spacing,
            ghost_stride: s.flare_ghost_stride,
            ghost_scatter: s.flare_ghost_scatter,
            ghost_size: s.flare_ghost_size,
            ghost_size_step: s.flare_ghost_size_step,
            ghost_size_scatter: s.flare_ghost_size_scatter,
            ghost_blades: s.flare_ghost_blades,
            ghost_round: s.flare_ghost_round,
            ghost_round_step: s.flare_ghost_round_step,
            ghost_spin: s.flare_ghost_spin,
            ghost_fill: s.flare_ghost_fill,
            ghost_rim: s.flare_ghost_rim,
            ghost_rim_width: s.flare_ghost_rim_width,
            ghost_soft: s.flare_ghost_soft,
            ghost_chroma: s.flare_ghost_chroma,
            ghost_glow: s.flare_ghost_glow,
            ring: s.flare_ring,
            ring_spacing: s.flare_ring_spacing,
            ring_size: s.flare_ring_size,
            ring_width: s.flare_ring_width,
            ring_blades: s.flare_ring_blades,
            ring_chroma: s.flare_ring_chroma,
            ring_glow: s.flare_ring_glow,
            color_core: s.color_flare_core,
            color_halo: s.color_flare_halo,
            color_streak: s.color_flare_streak,
            color_streak_edge: s.color_flare_streak_edge,
            color_ghost_a: s.color_flare_ghost_a,
            color_ghost_b: s.color_flare_ghost_b,
            color_ghost_c: s.color_flare_ghost_c,
            color_ghost_d: s.color_flare_ghost_d,
            color_ring: s.color_flare_ring,
        };
        self.flare.update(fx, &flare);
        self.flare.set_visible(fx, flare.intensity > 0.005);

        // The three particle systems.
        let embers = fx.particles.sys(self.embers);
        embers.set_gradient(s.color_ember_a, s.color_ember_b, s.color_ember_c, Some(s.color_ember_d));
        embers.u.gravity = Vec3::new(0.0, s.ember_gravity, 0.0);
        embers.u.size_scale = s.ember_size * g.particle_size * 7.0;
        embers.u.life_scale = s.ember_lifetime * 0.5 * g.particle_lifetime;
        embers.u.speed_scale = g.particle_speed;
        embers.u.opacity = g.opacity;
        embers.u.glow = 1.2 * g.glow;
        embers.u.stretch = s.ember_stretch;
        embers.u.turbulence = 0.3 * g.turbulence;

        let smoke = fx.particles.sys(self.smoke);
        smoke.set_gradient(s.color_smoke_a, s.color_smoke_b, s.color_smoke_c, Some(s.color_smoke_d));
        smoke.u.gravity = Vec3::new(0.0, s.smoke_rise, 0.0);
        smoke.u.size_scale = s.smoke_size * g.particle_size;
        smoke.u.life_scale = s.smoke_lifetime * 0.5 * g.particle_lifetime;
        smoke.u.speed_scale = s.smoke_speed * g.particle_speed;
        smoke.u.opacity = s.smoke_opacity * g.opacity;
        smoke.u.turbulence = 0.4 * g.turbulence;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = 0.9 * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        // The light sits on the burn, where the energy ends up.
        c.position = spot.with_y(0.25);
    }

    /// Lays the pits the walk's phase says should exist by now (a count, recomputed, so dragging
    /// the walk backwards rewinds it).
    fn burn_floor(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        if self.ignite_at < 0.0 {
            return;
        }
        let per_turn = s.char_marks_per_turn.max(0.1);
        let want = (self.walk_phase(s, c).max(0.0) * per_turn).floor() as i64;
        if want < self.marks_laid {
            self.marks_laid = want;
            return;
        }
        let now = fx.time;
        let strength = saturate(self.focus(s, c));
        let mut laid = 0;
        while self.marks_laid < want && laid < MAX_MARKS_PER_FRAME {
            self.marks_laid += 1;
            laid += 1;
            // At the phase the pit belongs to, so a long frame lays a line, not a cluster.
            let at = self.walk_offset(s, self.marks_laid as f32 / per_turn);
            self.char_field.mark(at.x, at.y, now, strength);
        }
    }

    /// Embers, smoke and motes. `scale` thins them as the lens lets go.
    fn burn_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let focus = self.focus(s, c);
        let spot = self.spot_radius(s, c);
        let point = self.focus_point(s, c);

        let ember_count = (self.ember_emitter.tick(dt, s.ember_rate * focus * scale, g) as f32 * g.particle_count).round() as usize;
        if ember_count > 0 {
            fx.emit(
                self.embers,
                ember_count,
                Emit {
                    position: point,
                    radius: (spot * 0.8 + s.ember_scatter * s.zone_radius).max(0.02),
                    direction: Some(Vec3::Y),
                    speed: s.ember_speed,
                    speed_variance: 0.8,
                    spread: 0.55,
                    size: 0.12,
                    size_variance: 0.7,
                    life: s.ember_lifetime,
                    life_variance: 0.55,
                    spin: 0.0,
                    ..default()
                },
            );
        }

        let smoke_count = (self.smoke_emitter.tick(dt, s.smoke_rate * focus * scale, g) as f32 * g.particle_count).round() as usize;
        if smoke_count > 0 {
            fx.emit(
                self.smoke,
                smoke_count,
                Emit {
                    position: point.with_y(0.1),
                    radius: (spot * 1.2).max(0.05),
                    direction: Some(Vec3::Y),
                    speed: s.smoke_speed,
                    speed_variance: 0.7,
                    spread: 0.5,
                    size: 0.7,
                    size_variance: 0.5,
                    life: s.smoke_lifetime,
                    life_variance: 0.45,
                    spin: 0.35,
                    ..default()
                },
            );
        }

        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            // Seeded inside the cone: a height up the axis, spread by the cone's width there.
            let lens = self.lens_point(s, c);
            let up = fx.rand();
            fx.emit(
                self.motes,
                mote_count,
                Emit {
                    position: point.lerp(lens, up),
                    radius: (lerp(spot, spot * 6.0, up) * s.mote_spread).max(0.05),
                    direction: Some(Vec3::Y),
                    speed: s.mote_speed,
                    speed_variance: 0.85,
                    spread: 1.0,
                    size: 0.07,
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

impl Ability for Solarlens {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let disc = Shell::new(fx, ShellOptions { mode: ShellMode::Sundisc, prefix: "disc".into(), segments: 96, render_order: 12.0, ..default() });
        let net = Caustics::new(fx, CausticsOptions { source: CausticSource::Scroll, shape: CausticShape::Cone, additive: true, render_order: 7.0, name: Some("SolarLens:net".into()), ..default() });
        let char_field = GroundField::new(fx, GroundOptions { mode: GroundMode::Pock, marks: CHAR_MARKS, additive: false, render_order: Some(3.0), name: Some("SolarLens:char".into()), ..default() });
        let flare = LensFlare::new(fx, LensFlareOptions { ghosts: FLARE_GHOSTS, name: Some("SolarLens".into()), ..default() });

        // Embers off the burning point: streaks that rise up a thermal.
        let embers = fx.particles.get("solarlens.embers", ParticleOptions { capacity: 1600, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(embers).u;
        u.drag = 1.9;
        u.end_size = 0.2;
        u.size_in = 0.03;
        u.fade_in = 0.05;
        u.fade_out = 0.5;

        // Smoke off the char: not additive, so it hides the net under it.
        let smoke = fx.particles.get("solarlens.smoke", ParticleOptions { capacity: 1400, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.1, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 1.7;
        u.end_size = 3.2;
        u.size_in = 0.14;
        u.fade_in = 0.2;
        u.fade_out = 0.32;

        // Dust turning over inside the cone.
        let motes = fx.particles.get("solarlens.motes", ParticleOptions { capacity: 1200, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.5;
        u.end_size = 0.3;
        u.size_in = 0.08;
        u.fade_in = 0.12;
        u.fade_out = 0.42;

        Solarlens {
            disc,
            net,
            char_field,
            flare,
            embers,
            smoke,
            motes,
            ember_emitter: RateEmitter::default(),
            smoke_emitter: RateEmitter::default(),
            mote_emitter: RateEmitter::default(),
            seed: 0.0,
            ignite_at: -1.0,
            marks_laid: 0,
            light_pulse: 0.0,
            light_pulse_speed: 0.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.char_field.mark_count() + self.disc.instance_count()
    }

    /// The burn is the long phase; the element only travels for a moment.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// A lens breathes; it doesn't gutter.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - self.light_pulse * (0.5 - 0.5 * (c.age * self.light_pulse_speed * TAU).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.ember_emitter.reset();
        self.smoke_emitter.reset();
        self.mote_emitter.reset();
        self.char_field.clear_marks();
        self.net.reset(fx);

        self.ignite_at = -1.0;
        self.marks_laid = 0;
        self.seed = fx.rand() * 100.0;

        self.disc.set_visible(fx, true);
        self.net.set_visible(fx, true);
        self.char_field.set_visible(fx, true);
        // Nothing is burning yet.
        self.flare.set_visible(fx, false);

        self.sync(s, c, fx, 1.0);

        let g = fx.g;
        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.3 * g.explosion_intensity;
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);
        // The light rides the element while nothing is burning yet.
        c.position = self.lens_point(s, c);
        self.burn_fx(s, c, fx, dt, 0.35);
        fx.rumble(s.rumble * 0.4 * fx.g.camera_shake, dt);
    }

    /// The element arrives and tips over: focus starts being pulled.
    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.ignite_at = c.age;
        self.marks_laid = 0;

        let pos = self.focus_point(s, c).with_y(0.2);

        fx.burst(
            BurstMode::Fire,
            pos,
            BurstOptions {
                radius: s.ignite_size * 0.2,
                end_radius: s.ignite_size * g.explosion_intensity,
                life: 0.5,
                intensity: s.ignite_intensity,
                opacity: 0.75,
                fresnel: 1.4,
                displace: 0.45,
                squash: 0.6,
                color_a: Some(s.color_ignite_a),
                color_b: Some(s.color_ignite_b),
                color_c: Some(s.color_ignite_c),
                ..default()
            },
        );

        fx.emit(
            self.embers,
            (s.ignite_embers * g.particle_count).round() as usize,
            Emit {
                position: pos,
                radius: 0.18,
                direction: Some(Vec3::Y),
                speed: s.ember_speed * 2.2,
                speed_variance: 0.85,
                spread: 0.8,
                size: 0.16,
                size_variance: 0.8,
                life: s.ember_lifetime * 1.4,
                life_variance: 0.6,
                spin: 0.0,
                ..default()
            },
        );

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.ignite_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.7 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // Cubic on the way out: the spot holds and then goes.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade);
        self.burn_floor(s, c, fx);
        self.burn_fx(s, c, fx, dt, fade);
        fx.rumble(s.rumble * fade * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.flare.set_visible(fx, false);
        self.disc.set_visible(fx, false);
        self.net.set_visible(fx, false);
        self.char_field.set_visible(fx, false);
        self.char_field.clear_marks();
        self.ignite_at = -1.0;
        self.marks_laid = 0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Solarlens>("solarlens");
}
