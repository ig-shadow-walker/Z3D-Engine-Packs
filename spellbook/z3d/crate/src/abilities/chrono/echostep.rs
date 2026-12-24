//! Echo Step: the caster's own recorded motion, run down the line by three copies of them, each
//! further behind the present and each fainter; their footfalls cut a rut in the floor (the
//! reference's `EchostepAbility`). Every delay, stride and step is re-read from the settings each
//! frame: the cast keeps one dice roll and the recorder's timestamps.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::math::ease;
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Echostep as Settings, SpellbookSettings};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::time_control::{GhostLook, GhostRig, RecorderParams, TimeRecorder};

/// The most echoes a cast draws. The `ghosts` setting clamps here.
const MAX_GHOSTS: usize = 4;

/// Events the rut carries. Each footfall posts one; past this the oldest are replaced, so the
/// floor forgets the far end of the line first.
const TRACK_MARKS: usize = 12;

pub struct Echostep {
    /// The caster's track through the cast.
    recorder: TimeRecorder,
    /// The echoes: the stand-in figure (the reference clones its character; a cast here has no
    /// caster to copy).
    ghosts: Vec<GhostRig>,
    /// The floor's memory of the run: a strip, as long as the cast.
    track: GroundField,
    /// The amber that comes off an echo.
    motes: ParticleId,
    /// Floor dust kicked by a footfall: not added light, so it sits in front of the rut.
    dust: ParticleId,
    mote_emitter: RateEmitter,
    /// Which step slot each echo last printed. `-1`: it hasn't stepped yet.
    step_index: [i32; MAX_GHOSTS],
    /// Where each echo is along the line, 0..1.
    ghost_s: [f32; MAX_GHOSTS],
    shown: [bool; MAX_GHOSTS],
    seed: f32,
    /// Echoes drawn now.
    live: usize,
    /// The light's swell (the spell's `lightPulse` and `lightPulseSpeed`).
    light_pulse: f32,
    light_pulse_speed: f32,
}

impl Echostep {
    /// How far behind the front echo `i` runs, in metres, before the catch-up.
    fn stride_of(s: &Settings, i: usize) -> f32 {
        s.ghost_stride * (i as f32 + 1.0) * s.stride_growth.powf(i as f32)
    }

    /// Which instant echo `i` is replaying, on the recorder's own clock.
    fn instant_of(s: &Settings, i: usize, now: f32) -> f32 {
        now - s.ghost_delay * (i as f32 + 1.0) * s.delay_growth.powf(i as f32)
    }

    /// Places and dresses every echo. `dt` is 0 on a paused frame; `fade` is 1 while the run
    /// holds, falling to 0 as it's let go; `catch_up` is how far the echoes have closed on the
    /// far end.
    fn sync_ghosts(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, fade: f32, catch_up: f32) {
        let g = fx.g;
        let now = fx.time;
        let count = (s.ghosts.round() as usize).clamp(1, MAX_GHOSTS);
        self.live = 0;
        self.light_pulse = s.light_pulse;
        self.light_pulse_speed = s.light_pulse_speed;

        // The figure faces its own +z, so the cast's heading is the turn that takes +z onto
        // `direction`.
        let yaw = c.direction.x.atan2(c.direction.z);

        // The recording: where the caster stands and faces. A frame that hasn't moved on far
        // enough for the rate writes nothing, so the track stops growing on a paused frame while
        // the ghosts keep reading it.
        let rec = RecorderParams { rate: s.sample_rate, window: s.memory };
        self.recorder.sample(now, &rec, c.origin, Quat::from_rotation_y(yaw));
        self.recorder.trim(now, &rec);

        let lead = c.u * c.length;
        let mut look = GhostLook { tint: s.color_ghost, deep: s.color_ghost_deep, rim_color: s.color_rim, bleach: s.bleach, facing: s.facing, rim_power: s.rim_power, band_scale: s.band_scale, band_speed: s.band_speed, erode_scale: s.erode_scale, edge: s.erode_edge, edge_glow: s.edge_glow, ..default() };

        for i in 0..MAX_GHOSTS {
            if i >= count {
                self.ghosts[i].set_visible(fx, false);
                self.shown[i] = false;
                continue;
            }
            let fi = i as f32;

            // Where.
            let stride = Self::stride_of(s, i) * (1.0 - catch_up);
            let along = saturate((lead - stride) / c.length);
            self.ghost_s[i] = along;

            let mut pos = c.point_at(along);
            // A weave on where along the line it is (not on the clock): the train slides along a
            // fixed serpentine instead of shimmying on the spot.
            let wob = ((along * s.weave_waves + self.seed + fi * 0.37) * TAU).sin();
            pos += c.side * (wob * s.weave * (fi + 1.0));
            pos.y = s.ghost_lift - s.ghost_sink * fi;

            // Older echoes are turned a little further off the line of travel, about the middle.
            self.ghosts[i].place(fx, pos, yaw + s.ghost_yaw * (fi - (count as f32 - 1.0) * 0.5));
            self.ghosts[i].set_scale(fx, (s.ghost_scale * (1.0 - s.scale_decay * fi)).max(0.02));

            // When.
            let in_track = self.recorder.inside(Self::instant_of(s, i, now));

            // How it looks.
            let dim = s.opacity_decay.powf(fi);
            look.fade = saturate(s.ghost_opacity * dim * fade * g.opacity);
            look.rim = s.rim * dim;
            look.glow = s.band_glow * dim;
            look.erode = saturate(s.erode + s.erode_step * fi + (1.0 - fade) * s.erode_out);
            look.seed = self.seed + fi * 3.7;
            self.ghosts[i].sync(fx, &look);

            // An echo with no recording behind it waits, rather than standing as a duplicate.
            let visible = in_track && look.fade > 0.002;
            self.ghosts[i].set_visible(fx, visible);
            self.shown[i] = visible;
            if visible {
                self.live += 1;
            }

            // The footfall: an event, so only on a real frame.
            if dt > 0.0 {
                self.footfall(s, c, fx, i, along, now);
            }
        }
    }

    /// Posts a contact force into the rut when echo `i` crosses a step boundary. The step
    /// pattern has no units (`floor(s × steps + stagger)`), and the mark carries a fraction, a
    /// weight and a timestamp.
    fn footfall(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, i: usize, along: f32, now: f32) {
        let steps = s.steps.round().max(1.0);
        let slot = (along * steps + i as f32 * s.step_stagger).floor() as i32;
        if slot == self.step_index[i] {
            return;
        }
        let first = self.step_index[i] < 0;
        self.step_index[i] = slot;
        if first || along <= 0.0001 {
            return;
        }

        let weight = saturate(s.step_weight * s.weight_decay.powf(i as f32));
        self.track.mark(0.0, along, now, weight);

        // And the dust it lifts.
        let count = (s.dust_per_step * weight * fx.g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        let position = c.point_at(along).with_y(s.dust_height);
        let direction = (c.direction * -0.35).with_y(1.0).normalize();
        fx.emit(self.dust, count, Emit { position, radius: s.dust_spread, direction: Some(direction), speed: s.dust_speed, speed_variance: 0.7, spread: 0.9, size: 0.5, size_variance: 0.6, life: s.dust_lifetime, life_variance: 0.5, spin: 0.3, ..default() });
    }

    /// The rut, cut again from the settings every frame.
    fn sync_track(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let p = GroundParams {
            // The start of the track (a rut slides its own quad downrange by half its length).
            centre: Some(c.origin),
            yaw: c.direction.x.atan2(c.direction.z),
            height: s.track_height,
            length: c.length,
            // For a rut the radius only sets how wide the quad is: the track's own half-width is
            // `width`.
            radius: s.track_width * s.track_canvas,
            progress: if c.phase == CastPhase::Travel { c.u } else { 1.0 },
            fade,
            seed: self.seed,

            edge: s.track_edge,
            width: s.track_width,
            depth: s.track_depth,
            lift: s.track_spoil,
            thickness: s.track_spoil_width,
            sharp: s.track_sharp,
            detail: s.track_chatter_depth,
            cell: s.track_chatter,
            swirl: s.track_wander,
            ragged_scale: s.track_wander_scale,
            seam: s.step_blur,

            relief: s.track_relief,
            normal_step: s.track_normal_step,
            ambient: s.track_ambient,
            wrap: s.track_wrap,
            specular: s.track_specular,
            gloss: s.track_gloss,
            parallax: s.track_parallax,

            emissive: s.track_emissive * g.glow,
            opacity: s.track_opacity * fade * g.opacity,
            depth_fade: s.track_depth_fade,
            color_base: s.color_track,
            color_edge: s.color_track_edge,
            color_glow: s.color_track_glow,
            color_deep: s.color_track_deep,

            noise_strength: g.turbulence,
            noise_frequency: 1.0,
            noise_speed: 1.0,
            opacity_scale: 1.0,
            ..default()
        };
        self.track.update(fx, &p);
    }

    /// Amber shed by the echoes themselves.
    fn sync_motes(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, fade: f32) {
        let g = fx.g;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = s.mote_opacity * g.opacity;
        motes.u.glow = s.mote_glow * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = s.dust_turbulence * g.turbulence;

        if dt <= 0.0 || self.live == 0 {
            return;
        }
        let total = (self.mote_emitter.tick(dt, s.mote_rate * fade, g) as f32 * g.particle_count).round() as usize;
        if total == 0 {
            return;
        }

        let per = ((total as f32 / self.live as f32).round() as usize).max(1);
        for i in 0..MAX_GHOSTS {
            if !self.shown[i] {
                continue;
            }
            let position = c.point_at(self.ghost_s[i]).with_y(s.mote_height);
            fx.emit(self.motes, per, Emit { position, radius: s.mote_spread, direction: Some(Vec3::Y), speed: s.mote_speed, speed_variance: 0.85, spread: 1.0, size: 0.1, size_variance: 0.7, life: s.mote_lifetime, life_variance: 0.55, ..default() });
        }
    }
}

impl Ability for Echostep {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // 150 samples is the most the track keeps; how finely it's written (`sampleRate`) and
        // how much is kept (`memory`) are settings.
        let recorder = TimeRecorder::new(150);

        // Each echo has its own material: its own fade and its own erosion.
        let mut ghosts = Vec::with_capacity(MAX_GHOSTS);
        for _ in 0..MAX_GHOSTS {
            let ghost = GhostRig::new(fx);
            ghost.set_visible(fx, false);
            ghosts.push(ghost);
        }

        let track = GroundField::new(fx, GroundOptions { mode: GroundMode::Rut, marks: TRACK_MARKS, additive: false, name: Some("echostep.track".into()), ..default() });

        let motes = fx.particles.get("echostep.motes", ParticleOptions { capacity: 1600, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.9;
        u.end_size = 0.18;
        u.size_in = 0.09;
        u.fade_in = 0.12;
        u.fade_out = 0.45;

        let dust = fx.particles.get("echostep.dust", ParticleOptions { capacity: 1200, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 0.9, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.4;
        u.end_size = 2.2;
        u.size_in = 0.14;
        u.fade_in = 0.18;
        u.fade_out = 0.35;

        Echostep { recorder, ghosts, track, motes, dust, mote_emitter: RateEmitter::default(), step_index: [-1; MAX_GHOSTS], ghost_s: [0.0; MAX_GHOSTS], shown: [false; MAX_GHOSTS], seed: 0.0, live: 0, light_pulse: 0.0, light_pulse_speed: 1.0 }
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    /// The echoes hold at the far end before they're let go.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// A slow swell rather than a flicker: two beats an octave apart, so the period isn't
    /// plainly one sine.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        let t = c.age * self.light_pulse_speed;
        1.0 - self.light_pulse * (0.5 - 0.5 * t.cos() * (t * 0.37).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.recorder.clear();
        self.track.clear_marks();
        self.track.set_visible(fx, true);
        self.mote_emitter.reset();
        self.step_index = [-1; MAX_GHOSTS];
        self.shown = [false; MAX_GHOSTS];
        self.live = 0;

        // The one thing the cast keeps.
        self.seed = fx.rand() * 10.0;

        self.sync_ghosts(s, c, fx, 0.0, 1.0, 0.0);
        self.sync_track(s, c, fx, 1.0);
        self.sync_motes(s, c, fx, 0.0, 1.0);

        c.light_boost = s.light_intensity * 0.4 * fx.g.explosion_intensity;
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync_ghosts(s, c, fx, dt, 1.0, 0.0);
        self.sync_track(s, c, fx, 1.0);
        self.sync_motes(s, c, fx, dt, 1.0);

        // The light rides the newest echo's chest, not the floor under the front.
        c.position = c.point_at(self.ghost_s[0]).with_y(s.light_height);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = c.point_at(1.0).with_y(s.arrival_height);

        // A thin pressure shell, not a detonation: it only says where the run ended.
        fx.burst(BurstMode::Air, position, BurstOptions { radius: s.arrival_size * 0.25, end_radius: s.arrival_size * g.explosion_intensity, life: 0.75, intensity: s.arrival_intensity, opacity: 0.55, fresnel: 2.2, displace: 0.25, squash: 0.85, color_a: Some(s.color_arrival_a), color_b: Some(s.color_arrival_b), color_c: Some(s.color_arrival_c), ..default() });

        fx.shake(s.arrival_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.arrival_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.8 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // `t` is 0..1 while the echoes hold at the far end, then 1..2 as they go.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };

        // The catch-up: once the run is over the echoes close on the arrival point.
        let closing = saturate(t * 0.5).powf(s.catch_curve.max(0.05));
        let catch_up = saturate(s.catch_up * closing);

        self.sync_ghosts(s, c, fx, dt, fade, catch_up);
        self.sync_track(s, c, fx, fade);
        self.sync_motes(s, c, fx, dt, fade * 0.55);

        c.position = c.point_at(self.ghost_s[0]).with_y(s.light_height);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        // A pooled instance comes back empty: a second cast mustn't draw a track it never walked.
        for ghost in &self.ghosts {
            ghost.set_visible(fx, false);
        }
        self.track.set_visible(fx, false);
        self.track.clear_marks();
        self.recorder.clear();
        self.step_index = [-1; MAX_GHOSTS];
        self.shown = [false; MAX_GHOSTS];
        self.live = 0;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Echostep>("echostep");
}
