//! Seal Script: a column of characters written top to bottom in the air over a wash of ink (the
//! reference's `SealscriptAbility`).
//!
//! Ten seal-script skeletons are unitless cubics in an em box; every control point becomes metres
//! each frame, and every stroke is written in turn with an entry, a body and an exit. The strokes
//! are solid (a round brush swept along each spine), each character is barrelled towards the
//! reader and turned a little further than the one above it, so the column is an object hanging
//! in the world rather than a pane facing the camera.

use z3d_engine::prelude::*;

use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, Fx, Registry, saturate};
use crate::settings::{Sealscript as Settings, SpellbookSettings};
use crate::vfx::brush_stroke::{BrushStroke, BrushStrokeOptions, BrushStrokeParams, BrushTip};
use crate::vfx::ink_diffusion::{InkDiffusion, InkDiffusionParams, InkMode, InkOptions};

/// One stroke: a cubic's four control points in the em box (-0.5..0.5 on both axes), then a
/// weight on the pressure curve.
type Glyph = &'static [[f32; 9]];

/// Ten seal-script characters, strokes in the order they're written.
const GLYPHS: [Glyph; 10] = [
    // 日 sun: the two verticals bow outward at the waist.
    &[
        [-0.26, 0.44, -0.29, 0.26, -0.29, -0.26, -0.26, -0.44, 1.0],
        [-0.26, 0.44, -0.09, 0.475, 0.09, 0.475, 0.26, 0.44, 0.92],
        [0.26, 0.44, 0.29, 0.26, 0.29, -0.26, 0.26, -0.44, 1.0],
        [-0.27, 0.01, -0.09, 0.035, 0.09, 0.035, 0.27, 0.01, 0.84],
        [-0.26, -0.44, -0.09, -0.475, 0.09, -0.475, 0.26, -0.44, 0.92],
    ],
    // 月 moon: tall, and the left wall falls further.
    &[
        [-0.2, 0.46, -0.25, 0.2, -0.25, -0.2, -0.19, -0.5, 1.0],
        [-0.2, 0.46, -0.06, 0.49, 0.08, 0.49, 0.22, 0.45, 0.9],
        [0.22, 0.45, 0.27, 0.2, 0.27, -0.16, 0.22, -0.44, 1.0],
        [-0.23, 0.12, -0.08, 0.15, 0.09, 0.15, 0.25, 0.12, 0.8],
        [-0.24, -0.18, -0.08, -0.15, 0.09, -0.15, 0.25, -0.18, 0.8],
    ],
    // 山 mountain: the base is written last.
    &[
        [0.0, 0.46, 0.005, 0.2, -0.005, -0.1, 0.0, -0.4, 1.0],
        [-0.3, 0.18, -0.325, 0.03, -0.325, -0.2, -0.3, -0.4, 0.9],
        [0.3, 0.18, 0.325, 0.03, 0.325, -0.2, 0.3, -0.4, 0.9],
        [-0.36, -0.4, -0.12, -0.445, 0.12, -0.445, 0.36, -0.4, 1.0],
    ],
    // 川 river: three strokes.
    &[
        [-0.28, 0.44, -0.33, 0.18, -0.31, -0.18, -0.26, -0.44, 0.95],
        [0.0, 0.42, -0.025, 0.14, 0.005, -0.16, 0.025, -0.44, 0.95],
        [0.28, 0.44, 0.33, 0.18, 0.31, -0.18, 0.26, -0.44, 0.95],
    ],
    // 王 king: three bars of different widths through one stem.
    &[
        [-0.3, 0.44, -0.1, 0.465, 0.1, 0.465, 0.3, 0.44, 0.9],
        [-0.22, 0.02, -0.07, 0.04, 0.07, 0.04, 0.22, 0.02, 0.8],
        [0.0, 0.46, 0.008, 0.16, -0.008, -0.14, 0.0, -0.44, 1.0],
        [-0.35, -0.44, -0.11, -0.468, 0.11, -0.468, 0.35, -0.44, 0.95],
    ],
    // 中 centre: the through-stroke overruns the box at both ends and is written last.
    &[
        [-0.24, 0.3, -0.27, 0.18, -0.27, -0.04, -0.24, -0.17, 0.9],
        [-0.24, 0.3, -0.08, 0.335, 0.08, 0.335, 0.24, 0.3, 0.85],
        [0.24, 0.3, 0.27, 0.18, 0.27, -0.04, 0.24, -0.17, 0.9],
        [-0.24, -0.17, -0.08, -0.2, 0.08, -0.2, 0.24, -0.17, 0.85],
        [0.0, 0.5, 0.008, 0.18, -0.008, -0.16, 0.0, -0.5, 1.05],
    ],
    // 木 tree: two splayed legs leave the stem.
    &[
        [-0.34, 0.2, -0.11, 0.235, 0.11, 0.235, 0.34, 0.2, 0.9],
        [0.0, 0.46, 0.006, 0.18, -0.006, -0.12, 0.0, -0.46, 1.0],
        [-0.02, 0.13, -0.11, 0.02, -0.21, -0.18, -0.32, -0.42, 0.78],
        [0.02, 0.13, 0.11, 0.02, 0.21, -0.18, 0.32, -0.42, 0.78],
    ],
    // 水 water: five strokes, all curved.
    &[
        [0.0, 0.46, 0.01, 0.16, -0.01, -0.14, 0.0, -0.46, 1.0],
        [-0.03, 0.22, -0.16, 0.1, -0.25, -0.08, -0.28, -0.34, 0.78],
        [0.03, 0.22, 0.16, 0.1, 0.25, -0.08, 0.28, -0.34, 0.78],
        [-0.29, 0.3, -0.37, 0.16, -0.39, 0.0, -0.33, -0.13, 0.68],
        [0.29, 0.3, 0.37, 0.16, 0.39, 0.0, 0.33, -0.13, 0.68],
    ],
    // 石 stone: six strokes, the widest silhouette.
    &[
        [-0.38, 0.32, -0.2, 0.42, 0.06, 0.46, 0.36, 0.45, 0.9],
        [-0.08, 0.44, -0.2, 0.24, -0.32, 0.02, -0.4, -0.34, 0.9],
        [-0.06, 0.0, -0.075, -0.14, -0.075, -0.3, -0.06, -0.44, 0.88],
        [-0.06, 0.0, 0.06, 0.03, 0.19, 0.03, 0.31, 0.0, 0.84],
        [0.31, 0.0, 0.325, -0.14, 0.325, -0.3, 0.31, -0.44, 0.88],
        [-0.06, -0.44, 0.06, -0.472, 0.19, -0.472, 0.31, -0.44, 0.84],
    ],
    // 田 field: the box, then the cross inside it.
    &[
        [-0.28, 0.42, -0.31, 0.2, -0.31, -0.2, -0.28, -0.42, 1.0],
        [-0.28, 0.42, -0.09, 0.455, 0.09, 0.455, 0.28, 0.42, 0.9],
        [0.28, 0.42, 0.31, 0.2, 0.31, -0.2, 0.28, -0.42, 1.0],
        [0.0, 0.42, 0.008, 0.14, -0.008, -0.14, 0.0, -0.42, 0.85],
        [-0.3, 0.0, -0.1, 0.025, 0.1, 0.025, 0.3, 0.0, 0.85],
        [-0.28, -0.42, -0.09, -0.455, 0.09, -0.455, 0.28, -0.42, 0.9],
    ],
];

/// Characters the column can hold.
const MAX_CHARS: usize = 6;
/// Stroke slots: six for each character, as 石 and 田 have six.
const MAX_STROKES: usize = MAX_CHARS * 6;
/// Bristles a stroke.
const BRISTLES: usize = 10;
/// Samples down one spine: a character stroke turns once.
const SAMPLES: usize = 20;

/// The reference's `hash11`, in doubles as JavaScript works it (in f32 the large arguments
/// here would pick other characters).
fn hash11(n: f64) -> f64 {
    let s = (n * 127.1).sin() * 43_758.545_312_3;
    s - s.floor()
}

pub struct Sealscript {
    brush: BrushStroke,
    wash: InkDiffusion,
    motes: ParticleId,
    drips: ParticleId,
    mote_emitter: RateEmitter,
    drip_emitter: RateEmitter,
    /// The one thing a cast keeps: the characters, their drift and the bristles' dice come from it.
    seed: f64,
    /// Strokes laid out this frame.
    stroke_total: usize,
    /// The last stroke has landed.
    finished: bool,
}

/// A beat's length in seconds under the global lifetime setting.
fn span(seconds: f32, g: &SpellbookSettings) -> f32 {
    (seconds * g.lifetime).max(0.01)
}

/// Where the writing stands: the far end of the aimed line, on the floor.
fn anchor_point(c: &CastCtx) -> Vec3 {
    c.point_at(1.0).with_y(0.0)
}

/// One em-box control point into the world. The bow is a function of the point's own x: the
/// middle of the box comes towards the reader and the edges fall away.
fn place(g: &[f32; 9], ix: usize, iy: usize, centre: Vec3, right: Vec3, normal: Vec3, em: f32, s: &Settings) -> Vec3 {
    let x = g[ix];
    let y = g[iy];
    let bow = s.column_bow * (1.0 - 4.0 * x * x);
    let mut out = centre + right * (x * em);
    out.y += y * em;
    out + normal * bow
}

impl Sealscript {
    fn char_count(s: &Settings) -> usize {
        (s.chars.round() as i64).clamp(1, MAX_CHARS as i64) as usize
    }

    /// The glyph in slot `k`, from the seed.
    fn glyph_of(&self, k: usize) -> Glyph {
        let n = GLYPHS.len();
        let h = hash11(self.seed * 3.7 + k as f64 * 17.31);
        GLYPHS[((h * n as f64).floor() as usize) % n]
    }

    /// How much of the whole column has been written, 0 to 1.
    fn progress(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        saturate((c.age - span(s.lead_time, g)) / span(s.write_time, g))
    }

    /// Lays every stroke of every character out in drawing order.
    fn layout(&mut self, s: &Settings, c: &CastCtx) {
        let chars = Self::char_count(s);
        let em = s.em_size.max(0.02);
        let pitch = em * s.char_pitch;

        // The paper faces back at the caster, fixed in the world; the caster's right is the
        // characters' +x, so the writing isn't mirrored.
        let anchor = anchor_point(c);
        let normal = -c.direction;
        let right = c.side;

        // The timeline, in stroke units: one a stroke, `charPause` between characters.
        let mut total = 0.0;
        for k in 0..chars {
            total += self.glyph_of(k).len() as f32;
        }
        total += chars.saturating_sub(1) as f32 * s.char_pause.max(0.0);
        let inv_total = 1.0 / total.max(1e-4);
        let stroke_span = (1.0 + s.stroke_overlap.max(0.0)) * inv_total;

        let mut slot = 0;
        let mut units = 0.0;
        for k in 0..chars {
            let glyph = self.glyph_of(k);

            // Each character turned about world up, symmetrically about the column's middle.
            let twist = s.char_twist * (k as f32 - (chars - 1) as f32 * 0.5);
            let (st, ct) = twist.sin_cos();
            let char_right = Vec3::new(right.x * ct + right.z * st, 0.0, -right.x * st + right.z * ct);
            let char_normal = Vec3::new(normal.x * ct + normal.z * st, 0.0, -normal.x * st + normal.z * ct);

            // Character 0 is written first, at the top; heights are measured up from `baseHeight`.
            let drift = ((hash11(self.seed * 1.13 + k as f64 * 5.77) - 0.5) * 2.0) as f32 * s.column_drift;
            let char_centre = (anchor + char_right * drift).with_y(s.base_height + (chars - 1 - k) as f32 * pitch);

            // The brush is drier at the bottom of the column than at the top.
            let fall = if chars > 1 { k as f32 / (chars - 1) as f32 } else { 0.0 };
            let load = s.stroke_ink * (1.0 - saturate(s.ink_falloff) * fall);

            for g in glyph.iter() {
                if slot >= MAX_STROKES {
                    break;
                }
                let p0 = place(g, 0, 1, char_centre, char_right, char_normal, em, s);
                let p1 = place(g, 2, 3, char_centre, char_right, char_normal, em, s);
                let p2 = place(g, 4, 5, char_centre, char_right, char_normal, em, s);
                let p3 = place(g, 6, 7, char_centre, char_right, char_normal, em, s);
                // Even weight: the four pressure points come off the settings, the glyph only
                // scales them.
                let w = g[8];
                let stroke = self.brush.stroke(slot);
                stroke.curve(p0, p1, p2, p3).pressure(s.press_entry * w, s.press_swell * w, s.press_hold * w, s.press_exit * w).ink(load).timing(units * inv_total, stroke_span);
                stroke.active = true;
                units += 1.0;
                slot += 1;
            }
            units += s.char_pause.max(0.0);
        }

        self.stroke_total = slot;
        self.brush.set_stroke_count(slot);
    }

    /// The stroke the brush is on now, or None before it starts.
    fn active_stroke(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> Option<usize> {
        let u = Self::progress(s, c, g);
        if u <= 0.0 || self.stroke_total == 0 {
            return None;
        }
        (0..self.stroke_total).filter(|&i| self.brush.head_of(i) > 0.001).last()
    }

    /// The settings into the brush, the wash and the two particle systems. `fade`: 1 while the
    /// column stands, to 0 as it goes.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        self.layout(s, c);

        let b = BrushStrokeParams {
            paper: Some(-c.direction),
            width: s.stroke_width,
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
            progress: Self::progress(s, c, &g),
            head_taper: s.head_taper,
            wet_length: s.wet_length,
            bleed: s.bleed,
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

        // The wash the column stands on.
        self.wash.set_placement(anchor_point(c), c.direction);
        let w = InkDiffusionParams {
            radius: s.zone_radius.max(0.2),
            height: s.wash_height,
            spread: s.wash_spread,
            spread_power: s.wash_power,
            edge: s.wash_edge,
            clip_soft: s.wash_clip,
            sources: s.wash_sources,
            source_scatter: s.wash_scatter,
            source_delay: s.wash_delay,
            core: s.wash_core,
            falloff: s.wash_falloff,
            film: s.wash_film,
            granulation: s.wash_granulation,
            gran_scale: s.wash_gran_scale,
            ring: s.wash_ring,
            ring_width: s.wash_ring_width,
            dry_time: s.wash_dry_time,
            wet_darken: s.wash_wet_darken,
            gloss: s.wash_gloss,
            gloss_power: s.wash_gloss_power,
            meniscus: s.wash_meniscus,
            opacity: s.wash_opacity * g.opacity,
            fade,
            ceiling: s.wash_ceiling,
            soft_fade: s.wash_soft_fade,
            tint: s.wash_tint,
            tint_density: s.wash_tint_density,
            color_wash: s.color_film_a,
            color_body: s.color_film_b,
            color_deep: s.color_film_c,
            color_pool: s.color_film_d,
            color_ring: s.color_film_ring,
            color_wet: s.color_film_wet,
            color_gloss: s.color_film_gloss,
            ..default()
        };
        self.wash.update(fx, c.age, &w);

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = s.mote_opacity * g.opacity;
        // Not times the global glow: ink doesn't glow.
        motes.u.glow = s.mote_glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let drips = fx.particles.sys(self.drips);
        drips.set_gradient(s.color_drip_a, s.color_drip_b, s.color_drip_c, Some(s.color_drip_d));
        drips.u.gravity = Vec3::new(0.0, s.drip_gravity, 0.0);
        drips.u.size_scale = s.drip_size * g.particle_size * 7.0;
        drips.u.life_scale = s.drip_lifetime * 0.5 * g.particle_lifetime;
        drips.u.speed_scale = g.particle_speed;
        drips.u.opacity = s.drip_opacity * g.opacity;
        drips.u.glow = 0.2;
    }

    /// Motes off the brush, and drips off the strokes it has already written. `scale`: thinned
    /// once the brush has stopped.
    fn write_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let active = self.active_stroke(s, c, &g);

        // Motes off the tip of the brush.
        if let Some(active) = active {
            let count = (self.mote_emitter.tick(dt, s.mote_rate * scale, &g) as f32 * g.particle_count).round() as usize;
            if count > 0 {
                let position = self.brush.tip_point(active);
                fx.emit(self.motes, count, Emit { position, radius: (s.stroke_width * 2.5).max(0.02), direction: Some(Vec3::Y), speed: s.mote_speed, speed_variance: 0.8, spread: 1.0, size: 0.07, size_variance: 0.7, life: s.mote_lifetime, life_variance: 0.55, ..default() });
            }
        }

        // Drips off the bottom of a stroke already laid down, where ink goes.
        let written = active.map_or(self.stroke_total, |a| a + 1);
        if written > 0 {
            let count = (self.drip_emitter.tick(dt, s.drip_rate * scale, &g) as f32 * g.particle_count).round() as usize;
            if count > 0 {
                let i = ((fx.rand() * written as f32).floor() as usize) % self.stroke_total.max(1);
                let t = 0.35 + fx.rand() * 0.6;
                let position = self.brush.point_at(i, t.min(self.brush.head_of(i)));
                fx.emit(self.drips, count, Emit { position, radius: (s.stroke_width * 1.5).max(0.015), direction: Some(Vec3::NEG_Y), speed: s.drip_speed, speed_variance: 0.6, spread: 0.25, size: 0.09, size_variance: 0.7, life: s.drip_lifetime, life_variance: 0.4, ..default() });
            }
        }
    }

    /// The last stroke lands: once.
    fn check_finish(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        if self.finished || Self::progress(s, c, &g) < 0.999 {
            return;
        }
        self.finished = true;

        let position = anchor_point(c).with_y(s.base_height);
        let count = (s.drip_burst * g.particle_count).round() as usize;
        fx.emit(self.drips, count, Emit { position, radius: (s.em_size * 0.5).max(0.05), direction: Some(Vec3::NEG_Y), speed: s.drip_speed * 1.4, speed_variance: 0.8, spread: 0.6, size: 0.11, size_variance: 0.85, life: s.drip_lifetime * 1.2, life_variance: 0.5, ..default() });

        fx.shake(s.finish_shake * g.explosion_intensity * g.camera_shake);
        c.light_boost = s.light_intensity * 0.4 * g.explosion_intensity;
    }

    /// The lamp rides the brush, and settles at the foot of the column after.
    fn place_light(&self, s: &Settings, c: &mut CastCtx, g: &SpellbookSettings) {
        c.position = match self.active_stroke(s, c, g) {
            Some(active) => self.brush.tip_point(active),
            None => anchor_point(c).with_y(s.base_height),
        };
    }
}

impl Ability for Sealscript {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // Thirty-six stroke slots in one draw. A round brush: the bristles sit on a disc, so the
        // mark has grain through its depth as well as across it.
        let brush = BrushStroke::new(fx, BrushStrokeOptions { strokes: MAX_STROKES, bristles: BRISTLES, samples: SAMPLES, sides: 6, tip: BrushTip::Round, name: "SealScript" });

        // The wash the column is written over: a flat pool with a line at its rim.
        let wash = InkDiffusion::new(fx, InkOptions { mode: InkMode::Wash, sources: 4, satellites: 1, render_order: 5.0, name: Some("SealWash".into()) });

        // Pigment lifting off the wet strokes. Not added light: ink isn't one.
        let motes = fx.particles.get("sealscript.motes", ParticleOptions { capacity: 800, shape: ParticleShape::Soft, additive: false, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 2.1;
        u.end_size = 1.4;
        u.size_in = 0.1;
        u.fade_in = 0.14;
        u.fade_out = 0.42;

        // Ink run off the bottom of a stroke, falling into the wash.
        let drips = fx.particles.get("sealscript.drips", ParticleOptions { capacity: 400, shape: ParticleShape::Soft, additive: false, soft_fade: 0.2, ..default() });
        let u = &mut fx.particles.sys(drips).u;
        u.drag = 0.35;
        u.end_size = 0.5;
        u.size_in = 0.04;
        u.fade_in = 0.03;
        u.fade_out = 0.65;

        Sealscript { brush, wash, motes, drips, mote_emitter: RateEmitter::default(), drip_emitter: RateEmitter::default(), seed: 0.0, stroke_total: 0, finished: false }
    }

    fn instance_count(&self) -> usize {
        self.brush.count()
    }

    /// The lead, the writing and the hold.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        span(s.lead_time, g) + span(s.write_time, g) + span(s.hold_time, g)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// Ink doesn't gutter: a slow breath.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.93 + 0.07 * (c.age * 1.9).sin()
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.drip_emitter.reset();
        self.finished = false;

        self.seed = fx.rand() as f64 * 100.0;
        self.brush.roll(fx, self.seed as f32);
        self.wash.reset(fx);
        self.wash.roll(fx, Some(self.seed as f32));
        self.wash.set_visible(fx, true);

        self.sync(s, c, fx, 1.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        // The beats run off the cast's age, not the phases.
        self.sync(s, c, fx, 1.0);
        self.check_finish(s, c, fx);
        let g = fx.g;
        self.place_light(s, c, &g);
        self.write_fx(s, c, fx, dt, 1.0);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        // Nothing fires here: the brush arriving isn't one of the column's beats.
        self.sync(s, c, fx, 1.0);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.check_finish(s, c, fx);

        // Hangs on, then lets go.
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0)) };
        self.sync(s, c, fx, fade);

        let g = fx.g;
        self.place_light(s, c, &g);
        // The brush sheds until the writing is done, and then only drips.
        let scale = if self.finished { lerp(0.25, 0.0, saturate(t - 1.0)) } else { 1.0 };
        self.write_fx(s, c, fx, dt, scale);
        if !self.finished {
            fx.rumble(s.rumble * g.camera_shake, dt);
        }
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.finished = false;
        self.stroke_total = 0;
        self.brush.reset(fx);
        self.wash.reset(fx);
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Sealscript>("sealscript");
}
