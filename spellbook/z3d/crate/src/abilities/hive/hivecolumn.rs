//! Hive Column: a tower of comb that is built in front of you (the reference's
//! `HivecolumnAbility`).
//!
//! Four beats: a scent runner races out along the aimed line, dragging dust off the floor; at
//! the impact one seed cell is laid and the colony works outward from it on a stagger, cell by
//! cell, climbing into layers, while a mat of wax charges across the floor underneath; the tower
//! stands, its recesses lit; through the fade it withdraws into the floor in the order it was
//! built, throwing the chips it was made of.
//!
//! The comb is a `LatticeGrowth`; this file owns the beats, the palette and the feedback. Each
//! frame it works out which cells have landed, and every newly landed cell throws its own puff
//! of wax and, sometimes, a chip. The wax mat's front is the largest lattice radius a landed
//! cell has reached, so the charge on the floor stops where the comb above it stops.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, hash11};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Hivecolumn as Settings, SpellbookSettings};
use crate::vfx::colony::{LatticeGrowth, LatticeGrowthOptions, LatticeGrowthParams};
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};

/// The most comb cells: `cells` is held to it.
const MAX_CELLS: usize = 240;

/// The most freshly landed cells that may each throw a puff of wax in one frame: a cap for when
/// the clock jumps, not a rate.
const MAX_LANDINGS_PER_FRAME: usize = 6;

pub struct Hivecolumn {
    comb: LatticeGrowth,
    /// What the comb was last given, for `cell_point`.
    lattice: LatticeGrowthParams,
    /// The wax the tower is seated on: its front crosses the lattice, cell by cell.
    mat: GroundField,
    motes: ParticleId,
    dust: ParticleId,
    chips: ParticleId,
    mote_emitter: RateEmitter,
    dust_emitter: RateEmitter,
    /// Casts so far (wrapped): only used to roll a seed.
    casts: u32,
    /// The growth's dice, rolled again every cast.
    seed: f32,
    /// How many landings have already been given feedback.
    landed: usize,
    /// The largest lattice radius a landed cell has reached, in lattice units.
    reach_units: f32,
    /// The collapse has fired.
    collapsed: bool,
    /// The light's factor this frame.
    shimmer: f32,
}

/// Cells the colony may try for this frame.
fn cell_count(s: &Settings) -> f32 {
    s.cells.round().clamp(1.0, MAX_CELLS as f32)
}

/// Seconds from the seed cell being laid to the last cell settling: more cells buy a longer
/// build, not a faster one.
fn build_time(s: &Settings) -> f32 {
    cell_count(s) * s.stagger.max(0.001) + s.grow_time.max(0.03) + s.build_pad
}

/// Build, then stand.
fn impact_span(s: &Settings, g: &SpellbookSettings) -> f32 {
    ((build_time(s) + s.hold_time) * g.lifetime).max(0.2)
}

/// The footprint, in metres: what the aim circle measured out.
fn radius(s: &Settings) -> f32 {
    s.zone_radius.max(0.05)
}

/// Seconds since the seed cell was laid.
fn comb_age(s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
    match c.phase {
        CastPhase::Travel => 0.0,
        CastPhase::Impact => c.impact_time,
        _ => impact_span(s, g) + c.fade_time,
    }
}

/// 1 while the tower stands, easing to 0 as it withdraws.
fn retract(s: &Settings, c: &CastCtx) -> f32 {
    match c.phase {
        CastPhase::Travel => 0.0,
        CastPhase::Fade => 1.0 - ease::in_cubic(saturate(c.fade_time / s.collapse_time.max(0.05))),
        _ => 1.0,
    }
}

/// The middle of the circle: the far end of the aimed line.
fn centre_point(c: &CastCtx) -> Vec3 {
    c.point_at(1.0).with_y(0.0)
}

/// Where the cast leaves the caster.
fn hand_point(s: &Settings, c: &CastCtx) -> Vec3 {
    (c.origin + c.direction * s.hand_forward + c.side * s.hand_side).with_y(s.hand_height)
}

/// Metres from the floor to the crown of the tower.
fn tower_height(s: &Settings) -> f32 {
    s.base_y + s.height_peak + (s.layers.round() - 1.0).max(0.0) * s.layer_height
}

impl Hivecolumn {
    /// How many cells have landed, 0..count, from the clock alone. The `grow_time * 0.55` bias
    /// is where a cell reads as having arrived: a puff fired on the first frame of its ramp
    /// would come off a cell still buried in the floor.
    fn landed_count(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> usize {
        let t = comb_age(s, c, g) - s.grow_time.max(0.03) * 0.55;
        if t < 0.0 {
            return 0;
        }
        (((t / s.stagger.max(0.001)).floor() + 1.0).max(0.0) as usize).min(self.comb.count())
    }

    /// The lattice's params from the settings.
    fn fill_lattice(&mut self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) {
        self.lattice = LatticeGrowthParams {
            // The structure: changing any of these grows the colony again.
            cells: cell_count(s),
            seed: self.seed,
            drift: s.drift,
            refuse: s.refuse,
            climb: s.climb,
            outward: s.outward,
            layers: s.layers,

            // The metres.
            pitch: s.pitch,
            cell_radius: s.cell_radius,
            size_jitter: s.size_jitter * g.randomness,
            height_base: s.height_base,
            height_peak: s.height_peak,
            height_falloff: s.height_falloff,
            layer_height: s.layer_height,
            base_y: s.base_y,
            rise: s.rise,

            // The clock.
            stagger: s.stagger,
            grow_time: s.grow_time,
            overshoot: s.overshoot,
            retract: retract(s, c),

            // The surface.
            tint_radius: s.tint_radius,
            tint_jitter: s.tint_jitter * g.randomness,
            wrap: s.comb_wrap,
            rim_pow: s.rim_pow,
            rim_gain: s.rim_gain * g.shader_intensity,
            sheen_pow: s.sheen_pow,
            sheen_gain: s.sheen_gain * g.shader_intensity,
            core_glow: s.core_glow * g.shader_intensity,
            flash_gain: s.flash_gain,
            glow: s.comb_glow * g.glow,

            comb_a: s.color_comb_a,
            comb_b: s.color_comb_b,
            comb_c: s.color_comb_c,
            comb_d: s.color_comb_d,
            core_color: s.color_comb_core,
            rim_color: s.color_comb_rim,
            sheen_color: s.color_comb_sheen,
            flash_color: s.color_comb_flash,
        };
    }

    /// The wax mat's params. `grow` is not a clock: it is the colony's own reach in metres over
    /// the mat's radius, so the charge on the floor stops where the comb above it stops.
    fn mat_params(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> GroundParams {
        let r = radius(s) * s.floor_radius;
        GroundParams {
            centre: Some(centre_point(c)),
            radius: r,
            height: s.floor_height,
            seed: self.seed,
            grow: saturate((self.reach_units * s.pitch) / r.max(0.05)),
            recede: 0.0,
            fade: retract(s, c),

            edge: s.floor_edge,
            ragged: s.floor_ragged,
            ragged_scale: s.floor_ragged_scale,
            warp: s.floor_warp,

            relief: s.floor_relief,
            ambient: s.floor_ambient,
            wrap: s.floor_wrap,
            specular: s.floor_specular,
            gloss: s.floor_gloss,
            parallax: s.floor_parallax,

            cell: s.floor_cell,
            seam: s.floor_seam,
            thickness: s.floor_thickness,
            lift: s.floor_lift,
            depth: s.floor_depth,
            detail: s.floor_detail,
            sharp: s.floor_sharp,
            speed: s.floor_speed,

            additive: false,
            emissive: s.floor_emissive * g.shader_intensity,
            opacity: s.floor_opacity,
            depth_fade: s.floor_depth_fade,
            color_base: s.color_floor_base,
            color_edge: s.color_floor_edge,
            color_glow: s.color_floor_glow,
            color_deep: s.color_floor_deep,

            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            opacity_scale: g.opacity,
            ..default()
        }
    }

    /// The comb, the mat and the three particle systems from the settings. The order matters:
    /// the comb is grown before the ledger walks it (the landed count is held to the comb's
    /// count), and the ledger runs before the mat is filled (the mat's front is the reach the
    /// ledger just recorded).
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let centre = centre_point(c);

        self.fill_lattice(s, c, g);
        self.comb.set_placement(centre, Some(c.direction));
        self.comb.update(fx, comb_age(s, c, g), &self.lattice);

        self.walk_landings(s, c, fx);

        let mat = self.mat_params(s, c, g);
        self.mat.set_visible(fx, mat.fade > 0.0 && mat.grow > 0.0);
        self.mat.update(fx, &mat);

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = s.mote_glow * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = s.dust_speed * g.particle_speed;
        dust.u.opacity = s.dust_opacity * g.opacity;
        dust.u.turbulence = 0.35 * g.turbulence;

        let chips = fx.particles.sys(self.chips);
        chips.set_gradient(s.color_chip_a, s.color_chip_b, s.color_chip_c, Some(s.color_chip_d));
        chips.u.gravity = Vec3::new(0.0, s.chip_gravity, 0.0);
        chips.u.size_scale = s.chip_size * g.particle_size * 7.0;
        chips.u.life_scale = s.chip_lifetime * 0.5 * g.particle_lifetime;
        chips.u.speed_scale = g.particle_speed;
        chips.u.opacity = g.opacity;

        // The comb gutters like something alive.
        self.shimmer = 1.0 - saturate(s.light_pulse) * 0.5 * (1.0 - (c.age * s.light_pulse_rate).cos());
    }

    /// The puff at the caster's hand as the runner leaves it.
    fn muzzle_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let hand = hand_point(s, c);

        fx.burst(
            BurstMode::Earth,
            hand,
            BurstOptions {
                radius: s.muzzle_size * 0.25,
                end_radius: s.muzzle_size * g.explosion_intensity,
                life: 0.4,
                intensity: s.muzzle_intensity,
                opacity: 0.6,
                fresnel: 1.3,
                displace: 0.5,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        let direction = (c.direction * 0.65).with_y(0.45).normalize();
        fx.emit(self.motes, (24.0 * g.particle_count).round() as usize, Emit { position: hand, radius: 0.16, direction: Some(direction), speed: s.mote_speed * 3.0, speed_variance: 0.8, spread: 0.9, size: 0.08, size_variance: 0.7, life: s.mote_lifetime * 0.6, life_variance: 0.5, spin: 0.0, ..default() });

        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.4 * g.explosion_intensity;
    }

    /// Dust kicked up under the scent runner while it crosses the floor.
    fn runner_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let count = (self.dust_emitter.tick(dt, s.dust_rate * 0.6, g) as f32 * g.particle_count).round() as usize;
        if count == 0 {
            return;
        }
        fx.emit(self.dust, count, Emit { position: c.position.with_y(0.1), radius: 0.5, direction: Some(Vec3::Y), speed: s.dust_speed, speed_variance: 0.7, spread: 1.0, size: 0.6, size_variance: 0.5, life: s.dust_lifetime * 0.7, life_variance: 0.4, spin: 0.4, ..default() });
    }

    /// Walks the ledger of landed cells forward: the lattice reach the wax mat's front reads
    /// (every landed cell), and the puff of wax each landing throws (capped).
    fn walk_landings(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let landed = self.landed_count(s, c, fx.g);

        if landed < self.landed {
            // The build ran backwards: drop the ledger and fill it again, the reach with it.
            self.landed = landed;
            self.reach_units = 0.0;
            for i in 0..landed {
                self.record_reach(i, s, c);
            }
            return;
        }

        let mut puffs = 0;
        for i in self.landed..landed {
            self.record_reach(i, s, c);
            if puffs < MAX_LANDINGS_PER_FRAME {
                self.landing_fx(i, s, fx);
                puffs += 1;
            }
        }
        self.landed = landed;
    }

    /// Folds cell `index` into the lattice reach: metres over the pitch, so it means "this many
    /// cells out from the seed".
    fn record_reach(&mut self, index: usize, s: &Settings, c: &CastCtx) {
        let centre = centre_point(c);
        let p = self.comb.cell_point(index, &self.lattice, 0.0);
        let units = (p.x - centre.x).hypot(p.z - centre.z) / s.pitch.max(0.01);
        if units > self.reach_units {
            self.reach_units = units;
        }
    }

    /// The wax a single cell throws as it snaps into place, off the cell's own rim.
    fn landing_fx(&mut self, index: usize, s: &Settings, fx: &mut Fx) {
        let g = fx.g;
        let position = self.comb.cell_point(index, &self.lattice, 1.0);

        let motes = (s.cell_motes * g.particle_count).round();
        if motes > 0.0 {
            fx.emit(self.motes, motes as usize, Emit { position, radius: s.cell_radius * 0.9, direction: Some(Vec3::Y), speed: s.mote_speed, speed_variance: 0.85, spread: 1.0, size: 0.07, size_variance: 0.7, life: s.mote_lifetime * 0.8, life_variance: 0.5, spin: 0.0, ..default() });
        }

        // Only some cells shed: the tower is occasionally breaking something on its way up.
        if hash11(index as f32 * 7.31 + self.seed) < s.cell_chip_chance {
            fx.emit(self.chips, (g.particle_count.round() as usize).max(1), Emit { position, radius: s.cell_radius, direction: Some(Vec3::Y), speed: s.chip_speed * 0.5, speed_variance: 0.8, spread: 0.9, size: 0.09, size_variance: 0.7, life: s.chip_lifetime * 0.7, life_variance: 0.5, spin: s.chip_spin, ..default() });
        }
    }

    /// Wax motes off the standing tower and dust off the floor around it. `scale`: 0..1,
    /// thinned out as the tower dies.
    fn tower_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        if self.comb.count() == 0 {
            return;
        }
        let centre = centre_point(c);
        let radius = radius(s);

        let motes = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if motes > 0 {
            // From a cell that has landed, so the motes climb the tower as it builds.
            let live = self.landed.max(1);
            let index = ((fx.rand() * live as f32) as usize).min(live - 1);
            let position = self.comb.cell_point(index, &self.lattice, 1.0);
            fx.emit(self.motes, motes, Emit { position, radius: s.cell_radius * 1.6, direction: Some(Vec3::Y), speed: s.mote_speed, speed_variance: 0.85, spread: 1.0, size: 0.07, size_variance: 0.7, life: s.mote_lifetime, life_variance: 0.5, spin: 0.0, ..default() });
        }

        let dust_count = (self.dust_emitter.tick(dt, s.dust_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if dust_count > 0 {
            let bearing = fx.rand() * TAU;
            let r = radius * fx.rand().sqrt();
            let position = Vec3::new(centre.x + bearing.cos() * r, 0.12, centre.z + bearing.sin() * r);
            fx.emit(self.dust, dust_count, Emit { position, radius: radius * 0.14, direction: Some(Vec3::Y), speed: s.dust_speed, speed_variance: 0.7, spread: 0.95, size: 0.7, size_variance: 0.5, life: s.dust_lifetime, life_variance: 0.4, spin: 0.35, ..default() });
        }
    }

    /// The one-shot as the tower lets go of the floor.
    fn collapse_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let radius = radius(s);
        let centre = centre_point(c);
        let position = centre.with_y(tower_height(s) * 0.4);

        fx.burst(
            BurstMode::Earth,
            position,
            BurstOptions {
                radius: s.burst_size * 0.3,
                end_radius: s.burst_size * 0.9 * g.explosion_intensity,
                life: 0.8,
                intensity: s.burst_intensity * 0.8,
                opacity: 0.5,
                fresnel: 1.4,
                displace: 0.55,
                squash: 0.7,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        let chips = Emit { position, radius: radius * 0.7, direction: Some(Vec3::Y), speed: s.chip_speed, speed_variance: 0.9, spread: 1.0, size: 0.12, size_variance: 0.8, life: s.chip_lifetime, life_variance: 0.5, spin: s.chip_spin, ..default() };
        fx.emit(self.chips, (s.collapse_chips * g.particle_count).round() as usize, chips.clone());
        fx.emit(self.dust, (40.0 * g.particle_count).round() as usize, Emit { radius: radius * 0.8, speed: s.dust_speed * 2.0, speed_variance: 0.8, size: 1.3, life: s.dust_lifetime * 1.2, spin: 0.5, ..chips });

        fx.decal(DecalType::DustRing, centre, DecalOptions { radius: s.shock_radius * 0.9 * g.explosion_intensity, life: 0.9, width: 0.06, intensity: 0.6, color_a: Some(s.color_seat_edge), color_b: Some(s.color_seat), ..default() });

        fx.shake(s.impact_shake * 0.6 * g.explosion_intensity * g.camera_shake);
        c.light_boost = s.light_intensity * 0.6 * g.explosion_intensity;
    }
}

impl Ability for Hivecolumn {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        // The recess is deeper than the module's default: what says hive is the rim being dark
        // against a hole with something glowing at the bottom of it.
        let comb = LatticeGrowth::new(fx, LatticeGrowthOptions { capacity: MAX_CELLS, sides: 6, wall: 0.24, recess: 0.66, render_order: 2.0, ..default() });
        let mat = GroundField::new(fx, GroundOptions { mode: GroundMode::Lattice, additive: false, render_order: Some(6.0), name: Some("HiveWaxMat".into()), ..default() });

        // Wax motes: warm air with flecks in it.
        let motes = fx.particles.get("hivecolumn.motes", ParticleOptions { capacity: 2200, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.4, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.8;
        u.end_size = 0.4;
        u.size_in = 0.08;
        u.fade_in = 0.1;
        u.fade_out = 0.42;

        // Dry dust off the floor the tower is pushing through: it covers the comb behind it.
        let dust = fx.particles.get("hivecolumn.dust", ParticleOptions { capacity: 1500, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 2.1;
        u.end_size = 2.5;
        u.size_in = 0.13;
        u.fade_in = 0.18;
        u.fade_out = 0.32;

        // Chips of comb, lit: the only solid matter in the cast.
        let chips = fx.particles.get("hivecolumn.chips", ParticleOptions { capacity: 1200, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(chips).u;
        u.drag = 0.3;
        u.end_size = 0.7;
        u.fade_out = 0.65;

        Hivecolumn {
            comb,
            lattice: LatticeGrowthParams::default(),
            mat,
            motes,
            dust,
            chips,
            mote_emitter: RateEmitter::default(),
            dust_emitter: RateEmitter::default(),
            casts: 0,
            seed: 0.0,
            landed: 0,
            reach_units: 0.0,
            collapsed: false,
            shimmer: 1.0,
        }
    }

    fn instance_count(&self) -> usize {
        self.comb.count()
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        impact_span(s, g)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.collapse_time.max(0.2)
    }

    fn light_shimmer(&self, _c: &CastCtx) -> f32 {
        self.shimmer
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.dust_emitter.reset();
        self.landed = 0;
        self.reach_units = 0.0;
        self.collapsed = false;

        // The seed has to change every cast: the comb only grows again when its structure
        // changes. A counter times the golden ratio keeps consecutive casts apart; the random
        // term keeps two casts from laying out the same tower.
        self.casts = (self.casts + 1) & 4095;
        self.seed = self.casts as f32 * 0.618_034 + fx.rand() * 0.5;

        self.sync(s, c, fx);
        self.muzzle_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx);

        // The light rides the runner, just off the floor.
        c.position.y = 0.28;

        self.runner_fx(s, c, fx, dt);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let radius = radius(s);
        let centre = centre_point(c);

        // The shell as the seed cell is laid.
        let position = centre.with_y(s.height_peak * 0.4);
        fx.burst(
            BurstMode::Earth,
            position,
            BurstOptions {
                radius: s.burst_size * 0.25,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.7,
                intensity: s.burst_intensity,
                opacity: 0.55,
                fresnel: 1.4,
                displace: 0.5,
                squash: 0.65,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        // The mat of wax the whole tower is seated on.
        fx.decal(DecalType::Foam, centre, DecalOptions { radius: radius * s.seat_radius, life: s.seat_life, intensity: s.seat_intensity, color_a: Some(s.color_seat), color_b: Some(s.color_seat_edge), ..default() });
        // And the ring of dust pushed out as it takes hold.
        fx.decal(DecalType::DustRing, centre, DecalOptions { radius: s.shock_radius * g.explosion_intensity, life: 0.8, width: 0.05, intensity: 0.65, color_a: Some(s.color_seat_edge), color_b: Some(s.color_seat), ..default() });

        fx.emit(self.motes, (s.burst_motes * g.particle_count).round() as usize, Emit { position, radius: radius * 0.35, direction: Some(Vec3::Y), speed: s.mote_speed * 2.2, speed_variance: 0.85, spread: 1.0, size: 0.08, size_variance: 0.8, life: s.mote_lifetime * 1.2, life_variance: 0.55, spin: 0.0, ..default() });

        fx.shake(s.impact_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.9 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.sync(s, c, fx);

        if !self.collapsed && c.phase == CastPhase::Fade {
            self.collapsed = true;
            self.collapse_fx(s, c, fx);
        }

        // The light climbs with the tower and rides it back down.
        let retract = retract(s, c);
        c.position = centre_point(c).with_y(tower_height(s) * saturate(s.light_height) * retract);

        self.tower_fx(s, c, fx, dt, if t <= 1.0 { 1.0 } else { retract * 0.5 });
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.comb.reset(fx);
        self.mat.set_visible(fx, false);
        self.landed = 0;
        self.reach_units = 0.0;
        self.collapsed = false;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Hivecolumn>("hivecolumn");
}
