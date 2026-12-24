//! Wildfire: spread as a cellular automaton (the reference's `WildfireAbility`). A dart of fire
//! lands in the aimed circle, a handful of cells catch, and from there the fire spreads generation
//! by generation across a lattice: skewed by a wind, refusing ground with no fuel, throwing the
//! occasional ember over the top, and sometimes catching again behind its own front. The scar,
//! the flames, the pall and the light are all reports of the automaton's state.

use std::f32::consts::PI;

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::hull_block;
use crate::materials::wildfire::{Lattice, cell_mesh, cells_shape, cells_uniforms, flames_shape, flames_uniforms};
use crate::math::{ease, hash11, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{SpellbookSettings, Wildfire as Settings};
use crate::uniforms::Uniforms;
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::volume_hull::{HullShape, Medium, VolumeHull, VolumeHullOptions};

/// The largest lattice the buffers are built for: 30 by 30 cells.
const MAX_GRID: usize = 30;
const MAX_CELLS: usize = MAX_GRID * MAX_GRID;

/// Cell states.
const UNBURNT: u8 = 0;
const BURNING: u8 = 1;
const SPENT: u8 = 2;

/// The eight neighbours as (dx, dy), orthogonals first.
const NEIGHBOURS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];
/// 1 / |offset|, so a diagonal's wind term is not √2 times an orthogonal's.
const NEIGHBOUR_NORM: [f32; 8] = [1.0, 1.0, 1.0, 1.0, 0.7071, 0.7071, 0.7071, 0.7071];

/// One lattice tap of value noise: a hash, so the map is reproducible per seed.
fn lattice_value(x: f32, y: f32, seed: f32) -> f32 {
    hash11(x * 157.31 + y * 311.7 + seed * 13.7)
}

/// Value noise on the fuel lattice (CPU state: the automaton reads it).
fn fuel_noise(x: f32, y: f32, seed: f32) -> f32 {
    let x0 = x.floor();
    let y0 = y.floor();
    let fx = x - x0;
    let fy = y - y0;
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);
    let n00 = lattice_value(x0, y0, seed);
    let n10 = lattice_value(x0 + 1.0, y0, seed);
    let n01 = lattice_value(x0, y0 + 1.0, seed);
    let n11 = lattice_value(x0 + 1.0, y0 + 1.0, seed);
    lerp(lerp(n00, n10, sx), lerp(n01, n11, sx), sy)
}

pub struct Wildfire {
    cells: ShapeId,
    flames: ShapeId,
    pall: VolumeHull,
    scorch: GroundField,
    motes: ParticleId,
    smoke: ParticleId,
    mote_emitter: RateEmitter,
    smoke_emitter: RateEmitter,
    /// Per cell, as the shaders read it: lattice coordinate and jitter rolls; dice roll, the fuel
    /// it caught with, when it caught (negative: not yet).
    lattice: Vec<[f32; 4]>,
    shown: Vec<[f32; 4]>,
    /// The automaton: each cell's state and the fuel left in it.
    state: Vec<u8>,
    fuel: Vec<f32>,
    /// Lattice width for this cast (a count, fixed at spawn), cells in play.
    grid: usize,
    cell_count: usize,
    /// Seconds of unspent simulation time.
    clock: f32,
    /// Cells burning now and where they are, in lattice coordinates.
    burning: usize,
    centroid_x: f32,
    centroid_y: f32,
    extent: f32,
    seed: f32,
    /// The meshes' copy of the cells is stale.
    dirty: bool,
    flicker: f32,
    flicker_speed: f32,
}

impl Wildfire {
    /// Metres between cell centres, now.
    fn pitch(&self, s: &Settings) -> f32 {
        2.0 * s.zone_radius.max(0.2) / self.grid as f32
    }

    /// The middle of the zone: the far end of the aimed line.
    fn centre_point(c: &CastCtx) -> Vec3 {
        (c.origin + c.direction * c.length).with_y(0.0)
    }

    /// Where cell `index` is, as the shaders place it.
    fn cell_point(&self, s: &Settings, c: &CastCtx, index: usize) -> Vec3 {
        let pitch = self.pitch(s);
        let l = self.lattice[index];
        let half = (self.grid as f32 - 1.0) * 0.5;
        let x = (l[0] - half) * pitch + l[2] * pitch * s.cell_jitter;
        let y = (l[1] - half) * pitch + l[3] * pitch * s.cell_jitter;
        (Self::centre_point(c) + c.side * x + c.direction * y).with_y(s.cell_lift)
    }

    /// The wind in the lattice's frame: x across, y downrange.
    fn wind_x(s: &Settings) -> f32 {
        s.wind_angle.sin() * s.wind_bias
    }

    fn wind_y(s: &Settings) -> f32 {
        s.wind_angle.cos() * s.wind_bias
    }

    /// Rolls the terrain: two octaves of value noise, clipped to the disc.
    fn roll_fuel(&mut self, s: &Settings) {
        let g = self.grid;
        let scale = s.fuel_scale.max(0.2) / g as f32;
        for y in 0..g {
            for x in 0..g {
                let i = y * g + x;
                let u = (x as f32 / (g - 1) as f32) * 2.0 - 1.0;
                let v = (y as f32 / (g - 1) as f32) * 2.0 - 1.0;
                if u * u + v * v > 1.0 {
                    // Nothing to burn outside the circle.
                    self.fuel[i] = 0.0;
                    continue;
                }
                let coarse = fuel_noise(x as f32 * scale, y as f32 * scale, self.seed);
                let fine = fuel_noise(x as f32 * scale * 2.7 + 11.3, y as f32 * scale * 2.7 - 7.1, self.seed + 3.0);
                self.fuel[i] = saturate(coarse * 0.68 + fine * 0.32 + s.fuel_bias);
            }
        }
    }

    /// Lights a cell, now.
    fn catch(&mut self, index: usize, now: f32) {
        self.state[index] = BURNING;
        self.shown[index][1] = self.fuel[index];
        self.shown[index][2] = now;
        self.dirty = true;
    }

    /// One generation. `gate` (0..1) closes the spread down without stopping the burn.
    fn generation(&mut self, s: &Settings, fx: &mut Fx, now: f32, gate: f32) {
        let g = self.grid;
        let burn_time = (s.burn_time * fx.g.lifetime).max(0.05);
        let spread = saturate(s.spread) * saturate(gate);
        let wind_x = Self::wind_x(s);
        let wind_y = Self::wind_y(s);
        let floor = s.fuel_floor;

        for y in 0..g {
            for x in 0..g {
                let i = y * g + x;
                if self.state[i] != BURNING {
                    continue;
                }
                // The generation boundary: a cell lit this generation waits for the next.
                if self.shown[i][2] == now {
                    continue;
                }

                for (n, &(dx, dy)) in NEIGHBOURS.iter().enumerate() {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= g as i32 || ny >= g as i32 {
                        continue;
                    }
                    let j = ny as usize * g + nx as usize;
                    if self.state[j] == BURNING {
                        continue;
                    }
                    let fuel = self.fuel[j];
                    if fuel < floor {
                        continue;
                    }
                    let mut p = spread * fuel;
                    if n >= 4 {
                        p *= s.diagonal_bias;
                    }
                    // Downwind gets a bonus and upwind pays for it.
                    p *= 1.0 + (dx as f32 * wind_x + dy as f32 * wind_y) * NEIGHBOUR_NORM[n];
                    if self.state[j] == SPENT {
                        if fuel < s.reburn_floor {
                            continue;
                        }
                        p *= s.reburn_chance;
                    }
                    if fx.rand() < p {
                        self.catch(j, now);
                    }
                }

                // An ember over the top.
                if fx.rand() < s.spot_chance * saturate(gate) {
                    self.spot_fire(s, fx, x, y, now);
                }

                // Burnt out: what the burn didn't eat stays, to come back over later.
                let burn = self.shown[i][1].max(0.05) * burn_time;
                if now - self.shown[i][2] >= burn {
                    self.state[i] = SPENT;
                    self.fuel[i] *= 1.0 - saturate(s.consume);
                }
            }
        }
    }

    /// An ember carried downwind, landing two to `spotRange` cells away.
    fn spot_fire(&mut self, s: &Settings, fx: &mut Fx, x: usize, y: usize, now: f32) {
        let g = self.grid as i32;
        let wind_x = Self::wind_x(s);
        let wind_y = Self::wind_y(s);

        let bearing = if wind_x.abs() + wind_y.abs() < 1e-3 { fx.rand() * PI * 2.0 } else { wind_y.atan2(wind_x) + (fx.rand() - 0.5) * 1.7 };
        let reach = 2.0 + (fx.rand() * s.spot_range.round().max(1.0)).floor();
        let nx = (x as f32 + bearing.cos() * reach).round() as i32;
        let ny = (y as f32 + bearing.sin() * reach).round() as i32;
        if nx < 0 || ny < 0 || nx >= g || ny >= g {
            return;
        }
        let j = (ny * g + nx) as usize;
        if self.state[j] == BURNING || self.fuel[j] < s.fuel_floor {
            return;
        }
        self.catch(j, now);

        // A scorch where it landed, in fractions of the radius.
        let half = (g as f32 - 1.0) * 0.5;
        let time = fx.time;
        self.scorch.mark(((nx as f32 - half) / half).clamp(-1.0, 1.0), ((ny as f32 - half) / half).clamp(-1.0, 1.0), time, 1.0);
    }

    /// Steps the simulation by real time, only while the clock runs.
    fn advance(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, gate: f32) {
        if dt <= 0.0 {
            return;
        }
        let step = 1.0 / s.tick_rate.max(1.0);
        self.clock += dt;
        // Bounded: a huge dt mustn't spend a second catching up.
        let mut budget = 6;
        while self.clock >= step && budget > 0 {
            budget -= 1;
            self.clock -= step;
            self.generation(s, fx, c.age, gate);
        }
        if self.clock > step {
            self.clock = 0.0;
        }
    }

    /// Where the fire is, as counts and lattice coordinates.
    fn measure_front(&mut self) {
        let g = self.grid;
        let mut count = 0;
        let mut sx = 0.0;
        let mut sy = 0.0;
        for i in 0..self.cell_count {
            if self.state[i] != BURNING {
                continue;
            }
            count += 1;
            sx += (i % g) as f32;
            sy += (i / g) as f32;
        }
        self.burning = count;
        if count == 0 {
            self.extent = 0.0;
            return;
        }
        self.centroid_x = sx / count as f32;
        self.centroid_y = sy / count as f32;

        let mut extent: f32 = 0.0;
        for i in 0..self.cell_count {
            if self.state[i] != BURNING {
                continue;
            }
            let dx = (i % g) as f32 - self.centroid_x;
            let dy = (i / g) as f32 - self.centroid_y;
            extent = extent.max((dx * dx + dy * dy).sqrt());
        }
        self.extent = extent;
    }

    /// A burning cell picked at random.
    fn random_burning(&self, fx: &mut Fx) -> Option<usize> {
        if self.burning == 0 {
            return None;
        }
        let mut pick = (fx.rand() * self.burning as f32).floor() as i32;
        for i in 0..self.cell_count {
            if self.state[i] != BURNING {
                continue;
            }
            if pick <= 0 {
                return Some(i);
            }
            pick -= 1;
        }
        None
    }

    /// The centroid of the burning cells, on the floor.
    fn front_point(&self, s: &Settings, c: &CastCtx) -> Vec3 {
        let pitch = self.pitch(s);
        let half = (self.grid as f32 - 1.0) * 0.5;
        Self::centre_point(c) + c.side * ((self.centroid_x - half) * pitch) + c.direction * ((self.centroid_y - half) * pitch)
    }

    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        self.flicker = s.light_flicker;
        self.flicker_speed = s.light_flicker_speed;
        self.measure_front();

        if self.dirty {
            let n = self.cell_count;
            fx.shapes.get_mut(self.cells).set_mesh(cell_mesh(true, &self.lattice[..n], &self.shown[..n]));
            fx.shapes.get_mut(self.flames).set_mesh(cell_mesh(false, &self.lattice[..n], &self.shown[..n]));
            self.dirty = false;
        }

        let pitch = self.pitch(s);
        let lattice = Lattice {
            centre: Self::centre_point(c),
            forward: c.direction,
            side_axis: c.side,
            grid: self.grid as f32,
            pitch,
            jitter: pitch * s.cell_jitter,
            lift: s.cell_lift,
            now: c.age,
        };
        let visible = self.cell_count > 0;
        // Both shaders ignore the mesh's transform: it's only where the renderer sorts them from,
        // put at the zone's middle (where the scorch and the pall sort from) so the reference's
        // render order (scorch 6, cells 7, flames 12, pall 13) holds rather than the caster's
        // distance.
        let cells = fx.shapes.get_mut(self.cells);
        cells.transform.translation = lattice.centre;
        cells.visible = visible;
        cells_uniforms(&lattice, s, &g, fade).set(cells);
        let flames = fx.shapes.get_mut(self.flames);
        flames.transform.translation = lattice.centre;
        flames.visible = visible;
        flames_uniforms(&lattice, s, &g, Vec2::new(Self::wind_x(s), Self::wind_y(s)), fade).set(flames);

        self.sync_pall(s, c, fx, fade);
        self.sync_scorch(s, c, fx, fade);
        self.sync_particles(s, fx);
    }

    /// The volume, on the centroid of the burning cells and sized to them.
    fn sync_pall(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        if self.burning == 0 {
            self.pall.set_fade(fx, 0.0).sync(fx, &hull_block!(s, pall));
            return;
        }
        let pitch = self.pitch(s);
        let front = self.front_point(s, c);
        // Sized out by its margin, so the flame (not the hull) is the size asked for.
        let k = s.pall_slack.max(1.0) / (1.0 - s.pall_margin).max(0.2);
        let radius = pitch.max((self.extent + 1.0) * pitch * s.pall_spread);
        let weight = saturate(self.burning as f32 / s.pall_cells.max(1.0));
        self.pall.place(front, None).set_size(radius * k, s.pall_height * k, radius * k).set_fade(fx, fade * weight).sync(fx, &hull_block!(s, pall));
    }

    /// Where the spot fires landed.
    fn sync_scorch(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        self.scorch.update(
            fx,
            &GroundParams {
                centre: Some(Self::centre_point(c)),
                yaw: c.direction.x.atan2(c.direction.z),
                height: s.spot_height,
                radius: s.zone_radius.max(0.2),
                grow: 1.0,
                recede: 0.0,
                fade,
                seed: self.seed,
                edge: s.spot_edge,
                ragged: s.spot_ragged,
                ragged_scale: s.spot_ragged_scale,
                warp: s.spot_warp,
                relief: s.spot_relief,
                normal_step: s.spot_normal_step,
                ambient: s.spot_ambient,
                wrap: s.spot_wrap,
                specular: s.spot_specular,
                gloss: s.spot_gloss,
                parallax: s.spot_parallax,
                depth: s.spot_depth,
                lift: s.spot_lift,
                mark_life: s.spot_mark_life,
                mark_radius: s.spot_mark_radius,
                additive: false,
                emissive: s.spot_emissive,
                opacity: s.spot_opacity,
                depth_fade: s.spot_depth_fade,
                color_base: s.color_spot_base,
                color_edge: s.color_spot_edge,
                color_glow: s.color_spot_glow,
                color_deep: s.color_spot_deep,
                noise_strength: g.noise_strength,
                noise_frequency: g.noise_frequency,
                noise_speed: g.noise_speed,
                opacity_scale: g.opacity,
                ..default()
            },
        );
        self.scorch.set_visible(fx, c.phase != CastPhase::Travel && fade > 0.004);
    }

    fn sync_particles(&mut self, s: &Settings, fx: &mut Fx) {
        let g = fx.g;

        let motes = fx.particles.sys(self.motes);
        motes.set_gradient(s.color_mote_a, s.color_mote_b, s.color_mote_c, Some(s.color_mote_d));
        motes.u.gravity = Vec3::new(0.0, s.mote_rise, 0.0);
        motes.u.size_scale = s.mote_size * g.particle_size * 7.0;
        motes.u.life_scale = s.mote_lifetime * 0.5 * g.particle_lifetime;
        motes.u.speed_scale = g.particle_speed;
        motes.u.opacity = g.opacity;
        motes.u.glow = s.mote_glow * g.glow;
        motes.u.turbulence = s.mote_turbulence * g.turbulence;

        let smoke = fx.particles.sys(self.smoke);
        smoke.set_gradient(s.color_smoke_a, s.color_smoke_b, s.color_smoke_c, Some(s.color_smoke_d));
        smoke.u.gravity = Vec3::new(0.0, s.smoke_rise, 0.0);
        smoke.u.size_scale = s.smoke_size * g.particle_size;
        smoke.u.life_scale = s.smoke_lifetime * 0.5 * g.particle_lifetime;
        smoke.u.speed_scale = s.smoke_speed * g.particle_speed;
        smoke.u.opacity = s.smoke_opacity * g.opacity;
        smoke.u.turbulence = 0.35 * g.turbulence;
    }

    /// The dart leaving the hand.
    fn cast_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = (c.origin + c.direction * s.hand_forward).with_y(s.hand_height);
        fx.emit(
            self.motes,
            (18.0 * g.particle_count).round() as usize,
            Emit {
                position,
                radius: 0.18,
                direction: Some((c.direction * 0.8).with_y(0.4).normalize()),
                speed: s.mote_speed * 3.0,
                speed_variance: 0.8,
                spread: 0.7,
                size: 0.09,
                size_variance: 0.7,
                life: s.mote_lifetime * 0.6,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            },
        );
        fx.flash(s.color_cast_flash, s.cast_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.3 * g.explosion_intensity;
    }

    /// Embers and smoke, born on cells the automaton says are burning.
    fn front_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        if self.burning == 0 {
            return;
        }
        let pitch = self.pitch(s);
        let (wx, wy) = (Self::wind_x(s), Self::wind_y(s));

        let mote_count = (self.mote_emitter.tick(dt, s.mote_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mote_count > 0 {
            if let Some(pick) = self.random_burning(fx) {
                let position = self.cell_point(s, c, pick);
                fx.emit(
                    self.motes,
                    mote_count,
                    Emit {
                        position,
                        radius: pitch * 0.6,
                        direction: Some(Vec3::new(wx * 0.3, 1.0, wy * 0.3).normalize()),
                        speed: s.mote_speed,
                        speed_variance: 0.85,
                        spread: 0.8,
                        size: 0.07,
                        size_variance: 0.7,
                        life: s.mote_lifetime,
                        life_variance: 0.5,
                        spin: 0.0,
                        ..default()
                    },
                );
            }
        }

        let smoke_count = (self.smoke_emitter.tick(dt, s.smoke_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if smoke_count > 0 {
            if let Some(pick) = self.random_burning(fx) {
                let position = self.cell_point(s, c, pick).with_y(0.2);
                fx.emit(
                    self.smoke,
                    smoke_count,
                    Emit {
                        position,
                        radius: pitch * 1.5,
                        direction: Some(Vec3::new(wx * 0.4, 1.0, wy * 0.4).normalize()),
                        speed: s.smoke_speed,
                        speed_variance: 0.7,
                        spread: 0.9,
                        size: 0.9,
                        size_variance: 0.5,
                        life: s.smoke_lifetime,
                        life_variance: 0.4,
                        spin: 0.4,
                        ..default()
                    },
                );
            }
        }
    }

    /// The light rides the centroid of what is burning.
    fn place_light(&self, s: &Settings, c: &mut CastCtx) {
        let at = if self.burning == 0 { Self::centre_point(c) } else { self.front_point(s, c) };
        c.position = at.with_y(s.light_height);
    }
}

impl Ability for Wildfire {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let cells = fx.shapes.add(cells_shape());
        let flames = fx.shapes.add(flames_shape());
        fx.shapes.get_mut(cells).visible = false;
        fx.shapes.get_mut(flames).visible = false;

        // The haze over the front.
        let pall = VolumeHull::new(fx, VolumeHullOptions { hull: HullShape::Cylinder, medium: Medium::Flame, max_steps: 40, render_order: 13.0, ..default() });
        // Where the spot fires landed.
        let mut scorch = GroundField::new(fx, GroundOptions { mode: GroundMode::Pock, marks: 14, additive: false, name: Some("Wildfire:scorch".into()), ..default() });
        scorch.set_visible(fx, false);

        // Embers off the front.
        let motes = fx.particles.get("wildfire.motes", ParticleOptions { capacity: 2400, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.35, ..default() });
        let u = &mut fx.particles.sys(motes).u;
        u.drag = 1.2;
        u.end_size = 0.2;
        u.size_in = 0.05;
        u.fade_in = 0.07;
        u.fade_out = 0.4;

        // The pall off the burnt ground.
        let smoke = fx.particles.get("wildfire.smoke", ParticleOptions { capacity: 2000, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.2, ..default() });
        let u = &mut fx.particles.sys(smoke).u;
        u.drag = 1.9;
        u.end_size = 3.4;
        u.size_in = 0.12;
        u.fade_in = 0.18;
        u.fade_out = 0.32;

        // The jitter and seed rolls are made once (the reference's `createCellAttributes`).
        let mut lattice = vec![[0.0; 4]; MAX_CELLS];
        let mut shown = vec![[0.0, 0.0, -1.0, 0.0]; MAX_CELLS];
        for i in 0..MAX_CELLS {
            lattice[i] = [(i % MAX_GRID) as f32, (i / MAX_GRID) as f32, fx.rand() * 2.0 - 1.0, fx.rand() * 2.0 - 1.0];
            shown[i][0] = fx.rand() * 100.0;
        }

        Wildfire {
            cells,
            flames,
            pall,
            scorch,
            motes,
            smoke,
            mote_emitter: RateEmitter::default(),
            smoke_emitter: RateEmitter::default(),
            lattice,
            shown,
            state: vec![UNBURNT; MAX_CELLS],
            fuel: vec![0.0; MAX_CELLS],
            grid: MAX_GRID,
            cell_count: 0,
            clock: 0.0,
            burning: 0,
            centroid_x: 0.0,
            centroid_y: 0.0,
            extent: 0.0,
            seed: 0.0,
            dirty: true,
            flicker: 0.0,
            flicker_speed: 1.0,
        }
    }

    /// Cells burning now.
    fn instance_count(&self) -> usize {
        self.burning
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.hold_time * g.lifetime).max(0.1)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.smoulder_time.max(0.1)
    }

    /// Fire gutters, on its own clock.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        let step = (c.age * self.flicker_speed.max(1.0)).floor();
        let noise = ((step * 78.233).sin() * 43758.5453).abs() % 1.0;
        1.0 - saturate(self.flicker) * noise
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.mote_emitter.reset();
        self.smoke_emitter.reset();
        self.scorch.clear_marks();
        self.scorch.set_visible(fx, false);

        self.seed = fx.rand() * 100.0;
        // A count, fixed for the cast.
        self.grid = (s.grid.round() as usize).clamp(8, MAX_GRID);
        self.cell_count = self.grid * self.grid;
        self.clock = 0.0;
        self.burning = 0;
        self.centroid_x = (self.grid as f32 - 1.0) * 0.5;
        self.centroid_y = self.centroid_x;
        self.extent = 0.0;

        for i in 0..MAX_CELLS {
            self.lattice[i][0] = (i % self.grid) as f32;
            self.lattice[i][1] = (i / self.grid) as f32;
            self.shown[i][1] = 0.0;
            self.shown[i][2] = -1.0;
            self.state[i] = UNBURNT;
            self.fuel[i] = 0.0;
        }
        self.dirty = true;

        self.roll_fuel(s);
        self.sync(s, c, fx, 1.0);
        self.cast_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);
        // Nothing burns yet; the light rides the dart.
        c.position.y = 0.6;
        fx.rumble(s.rumble * 0.4 * fx.g.camera_shake, dt);
    }

    /// The dart lands: a handful of cells catch, and the automaton takes over.
    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let grid = self.grid;
        let half = (grid as f32 - 1.0) * 0.5;
        let centre = Self::centre_point(c);

        let seeds = s.seeds.round().max(1.0) as usize;
        for n in 0..seeds {
            // The first lands dead centre; the rest scatter.
            let angle = fx.rand() * PI * 2.0;
            let reach = if n == 0 { 0.0 } else { fx.rand().sqrt() * saturate(s.seed_spread) * half };
            let x = ((half + angle.cos() * reach).round()).clamp(0.0, (grid - 1) as f32) as usize;
            let y = ((half + angle.sin() * reach).round()).clamp(0.0, (grid - 1) as f32) as usize;
            let i = y * grid + x;
            // A seed ignores the fuel floor: something has to start.
            if self.fuel[i] <= 0.0 {
                self.fuel[i] = s.fuel_floor;
            }
            self.catch(i, c.age);
        }

        fx.burst(
            BurstMode::Fire,
            centre.with_y(0.35),
            BurstOptions {
                radius: s.burst_size * 0.25,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.65,
                intensity: s.burst_intensity,
                opacity: 0.8,
                fresnel: 1.4,
                displace: 0.7,
                squash: 0.6,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        fx.shake(s.land_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_cast_flash, s.land_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 0.8 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        // The spread is closed down over the second half rather than switched off.
        let gate = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_quad(saturate(t - 1.0)) };
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - ease::in_cubic(saturate(t - 1.0) * 0.85) };

        self.advance(s, c, fx, dt, gate);
        self.sync(s, c, fx, fade);
        self.place_light(s, c);
        self.front_fx(s, c, fx, dt, fade);
        fx.rumble(s.rumble * fade * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.burning = 0;
        self.cell_count = 0;
        self.clock = 0.0;
        fx.shapes.get_mut(self.cells).visible = false;
        fx.shapes.get_mut(self.flames).visible = false;
        self.pall.set_fade(fx, 0.0);
        self.scorch.set_visible(fx, false);
        self.scorch.clear_marks();
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Wildfire>("wildfire");
}
