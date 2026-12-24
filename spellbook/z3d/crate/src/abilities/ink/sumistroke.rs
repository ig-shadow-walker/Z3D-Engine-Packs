//! Sumi Stroke: one enormous brushstroke dragged down the aimed line, which runs out of ink
//! before it gets to the end (the reference's `SumistrokeAbility`).
//!
//! Three marks from one brush: the tuck (the brush set down and pushed back against its heading,
//! which gives the stroke a blunt, pooled head), the stroke itself, and a thin shoulder streak
//! beside it that dies a third of the way down. Nothing says where the tail frays: it frays where
//! the ink ran out, which follows from the load, how long the brush dwells at the start and how
//! hard the body presses.

use z3d_engine::prelude::*;

use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Sumistroke as Settings};
use crate::vfx::brush_stroke::{BrushStroke, BrushStrokeOptions, BrushStrokeParams, BrushTip, Stroke};

// The three marks, in the order the brush holds them (a bristle's dice live in its slot).
const TUCK: usize = 0;
const MAIN: usize = 1;
const SHOULDER: usize = 2;

/// Bristles in the ferrule: how finely the tail frays.
const BRISTLES: usize = 24;
/// Samples down one spine: set by how smooth the swelling has to be.
const SAMPLES: usize = 56;
/// Steps in the runout integral below.
const RUNOUT_STEPS: usize = 28;

pub struct Sumistroke {
    brush: BrushStroke,
    mist: ParticleId,
    flakes: ParticleId,
    spatter: ParticleId,
    mist_emitter: RateEmitter,
    flake_emitter: RateEmitter,
    /// The one thing a cast keeps: everything else comes from the settings each frame.
    seed: f32,
    /// Where the median bristle starts letting go, and where it's spent, along the main spine:
    /// worked out every frame.
    fray_t: f32,
    dry_t: f32,
    /// The brush has come off the paper.
    lifted: bool,
}

impl Sumistroke {
    /// How much of the whole set of marks has been written, 0 to 1: pinned to the front while it
    /// travels, then the overshoot past the target is paid out over `liftTime`.
    fn progress(s: &Settings, c: &CastCtx) -> f32 {
        let span = (c.length + s.end_overshoot - s.start_inset).max(0.1);
        if c.phase == CastPhase::Travel {
            return saturate((c.front - s.start_inset) / span);
        }
        let landed = saturate((c.length - s.start_inset) / span);
        let lift = ease::out_cubic(saturate(c.impact_time / s.lift_time.max(0.01)));
        lerp(landed, 1.0, lift)
    }

    /// Lays out the three spines and their pressure curves.
    fn layout(&mut self, s: &Settings, c: &CastCtx) {
        let lift = s.paper_lift;

        // The span the stroke covers.
        let from = (c.origin + c.direction * s.start_inset).with_y(lift);
        let to = (c.origin + c.direction * (c.length + s.end_overshoot)).with_y(lift);

        // The stroke. Where the two inner control points sit is the brush's speed: bunched at
        // the entry it dwells and pools, spread at the exit it rushes and frays.
        let leg = to - from;
        let skew = saturate(s.bow_skew);
        let mut c1 = from + leg * s.entry_dwell;
        let mut c2 = to - leg * s.exit_rush;
        // Only the inner points bow, so the set-down point stays on the aimed line.
        c1 += c.side * (s.bow * (1.0 - (skew - 0.33).abs() * 1.5));
        c2 += c.side * (s.bow * (1.0 - (skew - 0.67).abs() * 1.5));
        self.brush.stroke(MAIN).curve(from, c1, c2, to).pressure(s.main_entry, s.main_swell, s.main_hold, s.main_exit).ink(s.main_load).timing(s.main_start, s.main_span);

        // The tuck: a short mark that starts behind the set-down point and travels forward into
        // it, slowing into the join, where its ink pools.
        let ta = s.press_angle;
        let dir = c.direction * ta.cos() + c.side * ta.sin();
        let start = (from + dir * s.press_length).with_y(lift);
        self.brush.stroke(TUCK).curve(start, start.lerp(from, 0.45), start.lerp(from, 0.88), from).pressure(s.press_entry, s.press_swell, s.press_hold, s.press_exit).ink(s.press_load).timing(s.press_start, s.press_span);

        // The shoulder streak: laid along the main stroke, to its side, so it stays parallel
        // through the bow.
        let end = saturate(s.shoulder_scale);
        let offset = c.side * s.shoulder_offset;
        let p0 = self.brush.point_at(MAIN, 0.0) + offset;
        let p1 = self.brush.point_at(MAIN, end * 0.34) + offset;
        let p2 = self.brush.point_at(MAIN, end * 0.67) + offset;
        let p3 = self.brush.point_at(MAIN, end) + offset;
        self.brush.stroke(SHOULDER).curve(p0, p1, p2, p3).pressure(s.shoulder_entry, s.shoulder_swell, s.shoulder_hold, s.shoulder_exit).ink(s.shoulder_load).timing(s.shoulder_start, s.shoulder_span);
    }

    /// Metre-pigment spent per unit of the spine's parameter at `t`: the brush shader's
    /// `pigment_at(t) * |B'(t)|`.
    fn deposition_at(stroke: &Stroke, t: f32, s: &Settings) -> f32 {
        let sp = stroke.derivative_at(t).length().max(1e-3);
        let pr = stroke.pressure_at(t).max(0.0);
        let pig = pr * (s.flow_length + s.flow_dwell * (s.speed_ref / sp)) * s.pigment;
        pig * sp
    }

    /// Marches the brush shader's ink integral forward along the main stroke and notes where
    /// the median bristle (no edge starvation, no jitter) frays and where it's spent, so the
    /// particles come off the right parts of the mark.
    fn measure_runout(&mut self, s: &Settings) {
        let stroke = self.brush.stroke_at(MAIN);
        let load = (stroke.load * s.ink_load).max(0.0);
        let fray_spend = (load - s.dry_band.max(1e-3)).max(0.0);

        let h = 1.0 / RUNOUT_STEPS as f32;
        let mut acc = 0.0;
        let mut prev = Self::deposition_at(stroke, 0.0, s);
        let mut fray_t = 1.0;
        let mut dry_t = 1.0;
        let mut found_fray = fray_spend <= 0.0;
        if found_fray {
            fray_t = 0.0;
        }
        for i in 1..=RUNOUT_STEPS {
            let t = i as f32 * h;
            let rate = Self::deposition_at(stroke, t, s);
            let before = acc;
            acc += 0.5 * (prev + rate) * h;
            prev = rate;
            let step = acc - before;
            if !found_fray && acc >= fray_spend {
                found_fray = true;
                fray_t = (t - h) + h * if step > 1e-9 { (fray_spend - before) / step } else { 0.0 };
            }
            if acc >= load {
                dry_t = (t - h) + h * if step > 1e-9 { (load - before) / step } else { 0.0 };
                break;
            }
        }
        self.fray_t = fray_t.min(dry_t);
        self.dry_t = dry_t;
    }

    /// The settings into the brush and the three particle systems. `fade`: 1 while the mark
    /// stands, to 0 as it goes; `soak`: 0 to 1, how far the ink has wicked into the paper.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, soak: f32) {
        let g = fx.g;
        self.layout(s, c);
        self.measure_runout(s);

        let b = BrushStrokeParams {
            paper: Some(Vec3::Y),
            width: s.width,
            depth: s.depth,
            ferrule_depth: s.ferrule_depth,
            bristle_width: s.bristle_width,
            splay: s.splay,
            wobble: s.wobble,
            fibre_scale: s.fibre_scale,
            ink_load: s.ink_load,
            flow_length: s.flow_length,
            flow_dwell: s.flow_dwell,
            speed_ref: s.speed_ref,
            edge_starve: s.edge_starve,
            load_jitter: s.load_jitter,
            dry_band: s.dry_band,
            dry_thin: s.dry_thin,
            skip_scale: s.skip_scale,
            skip_soft: s.skip_soft,
            skip_contrast: s.skip_contrast,
            pool_swell: s.pool_swell,
            pool_curve: s.pool_curve,
            pigment: s.pigment,
            progress: Self::progress(s, c),
            head_taper: s.head_taper,
            wet_length: s.wet_length,
            // The soak: the edge softens after the brush has come off, the body doesn't.
            bleed: s.bleed + s.bleed_soak * saturate(soak),
            fibre_edge: s.fibre_edge,
            dry_pigment: s.dry_pigment,
            wet_gain: s.wet_gain,
            opacity: s.opacity * g.opacity,
            fade,
            lit: s.lit,
            back_lit: s.back_lit,
            ceiling: s.ceiling,
            soft_fade: s.soft_fade,
            tint: s.tint,
            tint_density: s.tint_density,
            tint_jitter: s.tint_jitter,
            color_wash: s.color_wash,
            color_body: s.color_body,
            color_ink: s.color_ink,
            color_pool: s.color_pool,
        };
        self.brush.update(fx, &b);

        let mist = fx.particles.sys(self.mist);
        mist.set_gradient(s.color_mist_a, s.color_mist_b, s.color_mist_c, Some(s.color_mist_d));
        mist.u.gravity = Vec3::new(0.0, s.mist_rise, 0.0);
        mist.u.size_scale = s.mist_size * g.particle_size * 7.0;
        mist.u.life_scale = s.mist_lifetime * 0.5 * g.particle_lifetime;
        mist.u.speed_scale = g.particle_speed;
        mist.u.opacity = s.mist_opacity * g.opacity;
        // Not times the global glow: ink doesn't glow.
        mist.u.glow = s.mist_glow;
        mist.u.turbulence = s.mist_turbulence * g.turbulence;

        let flakes = fx.particles.sys(self.flakes);
        flakes.set_gradient(s.color_flake_a, s.color_flake_b, s.color_flake_c, Some(s.color_flake_d));
        flakes.u.gravity = Vec3::new(0.0, s.flake_gravity, 0.0);
        flakes.u.size_scale = s.flake_size * g.particle_size * 7.0;
        flakes.u.life_scale = s.flake_lifetime * 0.5 * g.particle_lifetime;
        flakes.u.speed_scale = g.particle_speed;
        flakes.u.opacity = s.flake_opacity * g.opacity;
        flakes.u.glow = 0.25;
        flakes.u.turbulence = 0.2 * g.turbulence;

        let spatter = fx.particles.sys(self.spatter);
        spatter.set_gradient(s.color_spatter_a, s.color_spatter_b, s.color_spatter_c, Some(s.color_spatter_d));
        spatter.u.gravity = Vec3::new(0.0, s.spatter_gravity, 0.0);
        spatter.u.size_scale = s.spatter_size * g.particle_size * 7.0;
        spatter.u.life_scale = s.spatter_lifetime * 0.5 * g.particle_lifetime;
        spatter.u.speed_scale = g.particle_speed;
        spatter.u.opacity = s.spatter_opacity * g.opacity;
        spatter.u.glow = 0.2;
    }

    /// Droplets thrown as the loaded brush is set down: backward and up.
    fn tuck_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = self.brush.point_at(TUCK, 1.0);
        let direction = (c.direction * -0.5).with_y(0.85).normalize();
        let count = (s.spatter_tuck * g.particle_count).round() as usize;
        fx.emit(self.spatter, count, Emit { position, radius: (s.width * 0.8).max(0.05), direction: Some(direction), speed: s.spatter_speed, speed_variance: 0.8, spread: 0.9, size: 0.14, size_variance: 0.85, life: s.spatter_lifetime, life_variance: 0.55, ..default() });
        c.light_boost = s.light_intensity * 0.3 * g.explosion_intensity;
    }

    /// What the moving brush sheds, split where the ink runs out. `scale`: 0 once the brush has
    /// come off the paper.
    fn brush_fx(&mut self, s: &Settings, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let head = saturate(self.brush.head_of(MAIN));
        if head <= 0.001 {
            return;
        }

        // Pigment mist, off the wet part only.
        let wet = head.min(self.fray_t);
        let mist_count = (self.mist_emitter.tick(dt, s.mist_rate * scale * if wet > 0.01 { 1.0 } else { 0.0 }, g) as f32 * g.particle_count).round() as usize;
        if mist_count > 0 {
            // Towards the head: a brush throws mist where it's moving.
            let t = wet * (1.0 - fx.rand() * fx.rand());
            let position = self.brush.point_at(MAIN, t) + Vec3::Y * s.paper_lift;
            // Sideways off the stroke, with a little rise.
            let direction = self.brush.tangent_at(MAIN, t).cross(Vec3::Y).with_y(0.5).normalize();
            fx.emit(self.mist, mist_count, Emit { position, radius: (self.brush.width_at(MAIN, t) * 1.2).max(0.04), direction: Some(direction), speed: s.mist_speed, speed_variance: 0.85, spread: 1.0, size: 0.09, size_variance: 0.7, life: s.mist_lifetime, life_variance: 0.5, ..default() });
        }

        // Flying white: paper fibre torn up past the runout only.
        let dry_run = (head - self.fray_t).max(0.0);
        let flake_count = (self.flake_emitter.tick(dt, s.flake_rate * scale * if dry_run > 0.005 { 1.0 } else { 0.0 }, g) as f32 * g.particle_count).round() as usize;
        if flake_count > 0 {
            // Towards the far end of the dry run, where the bristles are scraping.
            let t = self.fray_t + fx.rand().max(fx.rand()) * dry_run;
            let position = self.brush.point_at(MAIN, t) + Vec3::Y * s.paper_lift;
            // Dragged forward along the stroke, and up.
            let direction = (self.brush.tangent_at(MAIN, t) * 0.7).with_y(0.7).normalize();
            // Past where the median bristle is spent the fibre is coarser.
            let size = if t > self.dry_t { 0.15 } else { 0.1 };
            fx.emit(self.flakes, flake_count, Emit { position, radius: (self.brush.width_at(MAIN, t) * 1.4).max(0.04), direction: Some(direction), speed: s.flake_speed, speed_variance: 0.8, spread: 0.75, size, size_variance: 0.9, life: s.flake_lifetime, life_variance: 0.6, spin: s.flake_spin, ..default() });
        }
    }

    /// The brush comes off the paper: once, `liftTime` after the front lands.
    fn check_lift(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        if self.lifted || c.phase == CastPhase::Travel || c.impact_time < s.lift_time {
            return;
        }
        self.lifted = true;
        let g = fx.g;
        let position = self.brush.point_at(MAIN, 1.0) + Vec3::Y * s.paper_lift;
        // Forward and up: the brush is still moving as it leaves the paper.
        let direction = (c.direction * 0.7).with_y(0.7).normalize();
        let count = (s.spatter_lift * g.particle_count).round() as usize;
        fx.emit(self.spatter, count, Emit { position, radius: (s.width * 1.2).max(0.05), direction: Some(direction), speed: s.spatter_speed * 1.3, speed_variance: 0.85, spread: 0.7, size: 0.11, size_variance: 0.9, life: s.spatter_lifetime * 1.2, life_variance: 0.6, ..default() });
        fx.shake(s.lift_shake * g.explosion_intensity * g.camera_shake);
    }

    /// The lamp on the wet head, or on the last wet place once it has gone.
    fn place_light(&self, s: &Settings, c: &mut CastCtx) {
        let t = saturate(self.brush.head_of(MAIN)).min(self.fray_t.max(0.02));
        c.position = self.brush.point_at(MAIN, t).with_y(s.paper_lift + s.light_height);
    }
}

impl Ability for Sumistroke {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // One flat brush, three marks: a single rank of bristles gives a dry tail clean,
        // parallel streaks.
        let mut brush = BrushStroke::new(fx, BrushStrokeOptions { strokes: 3, bristles: BRISTLES, samples: SAMPLES, sides: 6, tip: BrushTip::Flat, name: "SumiStroke" });
        brush.set_paper(Vec3::Y);

        // None of the particles are added light: ink sits on the world, it doesn't shine.
        // Pigment mist off the wet part of the mark.
        let mist = fx.particles.get("sumistroke.mist", ParticleOptions { capacity: 900, shape: ParticleShape::Soft, additive: false, curl: true, soft_fade: 0.5, ..default() });
        let u = &mut fx.particles.sys(mist).u;
        u.drag = 2.4;
        u.end_size = 1.5;
        u.size_in = 0.1;
        u.fade_in = 0.12;
        u.fade_out = 0.4;

        // Flying white: paper fibre lifted by a brush with nothing left to lay down.
        let flakes = fx.particles.get("sumistroke.flakes", ParticleOptions { capacity: 700, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.2, ..default() });
        let u = &mut fx.particles.sys(flakes).u;
        u.drag = 1.1;
        u.end_size = 0.7;
        u.size_in = 0.05;
        u.fade_in = 0.04;
        u.fade_out = 0.55;

        // Droplets flung at the set-down and at the lift.
        let spatter = fx.particles.get("sumistroke.spatter", ParticleOptions { capacity: 400, shape: ParticleShape::Soft, additive: false, soft_fade: 0.15, ..default() });
        let u = &mut fx.particles.sys(spatter).u;
        u.drag = 0.5;
        u.end_size = 0.35;
        u.size_in = 0.03;
        u.fade_in = 0.02;
        u.fade_out = 0.6;

        Sumistroke { brush, mist, flakes, spatter, mist_emitter: RateEmitter::default(), flake_emitter: RateEmitter::default(), seed: 0.0, fray_t: 1.0, dry_t: 1.0, lifted: false }
    }

    fn instance_count(&self) -> usize {
        self.brush.count()
    }

    /// The lift, then the soak, then the stand.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        ((s.lift_time + s.hold_time) * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// Ink doesn't gutter: the lamp on the wet head only breathes.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.92 + 0.08 * (c.age * 2.1).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mist_emitter.reset();
        self.flake_emitter.reset();
        self.lifted = false;
        self.seed = fx.rand() * 100.0;
        self.brush.roll(fx, self.seed);
        self.sync(s, c, fx, 1.0, 0.0);
        self.tuck_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0, 0.0);
        self.place_light(s, c);
        self.brush_fx(s, fx, dt, 1.0);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        // Nothing fires here: the brush is still being dragged through the overshoot.
        self.sync(s, c, fx, 1.0, 0.0);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.check_lift(s, c, fx);

        // The soak runs on its own clock from the lift: it's the paper's, not the phase's.
        let soaked = saturate((c.impact_time - s.lift_time) / s.soak_time.max(0.05));
        // The mark hangs on and then goes.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade, soaked);

        self.place_light(s, c);
        // The brush sheds until it's off the paper, and then stops.
        self.brush_fx(s, fx, dt, if self.lifted { 0.0 } else { 1.0 });
        if !self.lifted {
            fx.rumble(s.rumble * fx.g.camera_shake, dt);
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.lifted = false;
        self.fray_t = 1.0;
        self.dry_t = 1.0;
        self.brush.reset(fx);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Sumistroke>("sumistroke");
}
