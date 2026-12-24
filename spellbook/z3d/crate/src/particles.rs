//! The spellbook's particles (the reference's `ParticleSystem` and `ParticleEngine`): named
//! systems of camera-facing quads. A particle is written once when it's born; its whole path
//! (drag, gravity, swirl, turbulence) is worked out in the shader from its age, so a standing
//! system costs the CPU nothing.
//!
//! ```ignore
//! // In a spell's `new`:
//! let sparks = fx.particles.get("ice-sparks", ParticleOptions { capacity: 900, shape: ParticleShape::Streak, stretch: true, ..default() });
//! // In a cast:
//! let p = fx.particles.sys(sparks);
//! p.u.gravity = Vec3::new(0.0, -6.0, 0.0);
//! p.set_gradient(white, s.spark_color, s.deep_color, None);
//! fx.emit(sparks, 24, Emit { position: c.position, speed: 6.0, spread: 0.8, life: 0.7, ..default() });
//! ```
//!
//! Systems are shared by name: every cast of a spell emits into the same ones, as in the
//! reference, so a system's settings (`u`) are whatever was set last.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::collections::HashMap;
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, FxShapes, ShapeId};

use crate::fx_uniforms;
use crate::runtime::{Spellbook, pcg};
use crate::settings::SpellbookSettings;
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::time_control::TimeField;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ParticleShape {
    /// Round and feathered: embers, droplets, dust.
    #[default]
    Soft,
    /// A puff eaten by noise.
    Smoke,
    /// A spark along its velocity (with `stretch`).
    Streak,
    Leaf,
    /// An angular fragment.
    Chip,
    /// A thin ring.
    Ring,
}

/// What a particle system is made with (they can't change afterwards).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleOptions {
    /// The most particles alive at once: one more replaces the oldest.
    pub capacity: usize,
    pub shape: ParticleShape,
    /// Added light (else ordinary transparency).
    pub additive: bool,
    /// Turbulence from curl noise (twelve noise samples a vertex) instead of a cheap wobble.
    pub curl: bool,
    /// Stretched along its velocity on screen.
    pub stretch: bool,
    /// Turns about its anchor.
    pub swirl: bool,
    /// Shaded as if lit from above.
    pub lit: bool,
    /// Metres over which it fades into what it touches (0: a hard edge).
    pub soft_fade: f32,
}

impl Default for ParticleOptions {
    fn default() -> Self {
        ParticleOptions { capacity: 2000, shape: ParticleShape::Soft, additive: true, curl: false, stretch: false, swirl: false, lit: false, soft_fade: 0.6 }
    }
}

fx_uniforms! {
    /// A particle system's settings (the reference's uniforms, with its defaults).
    pub struct ParticleU {
        gravity: Vec3,
        drag: f32,
        turbulence: f32,
        turb_frequency: f32,
        turb_speed: f32,
        swirl: f32,
        swirl_expand: f32,
        speed_scale: f32,
        size_scale: f32,
        life_scale: f32,
        /// Its size at the end of its life, as a share of its size.
        end_size: f32,
        /// The share of its life it grows in over.
        size_in: f32,
        fade_in: f32,
        /// The share of its life at which it starts fading out.
        fade_out: f32,
        opacity: f32,
        glow: f32,
        stretch: f32,
        soft_fade: f32,
        /// Its colour through its life.
        color0: Vec3,
        color1: Vec3,
        color2: Vec3,
        color3: Vec3,
        light_dir: Vec3,
        softness: f32,
        time_region_count: f32,
        time_region: [Vec4; 4],
        time_region_warp: [Vec4; 4],
        /// The grade hook (`SceneHooks::grade_uniforms`).
        grade_mix: Vec4,
        grade_vignette: Vec4,
    }
}

impl ParticleU {
    fn new(soft_fade: f32) -> Self {
        ParticleU {
            gravity: Vec3::new(0.0, -4.5, 0.0),
            drag: 0.9,
            turbulence: 0.6,
            turb_frequency: 0.45,
            turb_speed: 0.35,
            swirl: 0.0,
            swirl_expand: 0.4,
            speed_scale: 1.0,
            size_scale: 1.0,
            life_scale: 1.0,
            end_size: 0.4,
            size_in: 0.08,
            fade_in: 0.08,
            fade_out: 0.55,
            opacity: 1.0,
            glow: 1.0,
            stretch: 0.15,
            soft_fade,
            color0: Vec3::ONE,
            color1: Vec3::new(1.0, 0.7, 0.3),
            color2: Vec3::new(0.6, 0.15, 0.05),
            color3: Vec3::new(0.08, 0.06, 0.06),
            light_dir: Vec3::new(0.4, 0.8, 0.35).normalize(),
            softness: 1.0,
            ..Default::default()
        }
    }
}

/// One burst of particles (the reference's `emit` parameters, with its defaults).
#[derive(Clone, Copy, Debug)]
pub struct Emit {
    /// Where, in cast space.
    pub position: Vec3,
    /// They start anywhere in a ball this big.
    pub radius: f32,
    /// Their heading (`None`: up).
    pub direction: Option<Vec3>,
    pub speed: f32,
    pub speed_variance: f32,
    /// How far their headings scatter: 0 none, 1 or more nearly anywhere.
    pub spread: f32,
    /// A velocity added to every one (the emitter's own).
    pub inherit: Option<Vec3>,
    /// What swirling particles turn about (`None`: `position`).
    pub anchor: Option<Vec3>,
    pub size: f32,
    pub size_variance: f32,
    pub life: f32,
    pub life_variance: f32,
    /// Radians a second, either way.
    pub spin: f32,
    pub tint: Option<Vec3>,
}

impl Default for Emit {
    fn default() -> Self {
        Emit { position: Vec3::ZERO, radius: 0.0, direction: None, speed: 1.0, speed_variance: 0.35, spread: 0.5, inherit: None, anchor: None, size: 0.2, size_variance: 0.4, life: 1.0, life_variance: 0.3, spin: 0.0, tint: None }
    }
}

/// A particle system's number in [`Particles`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ParticleId(pub usize);

pub struct ParticleSystem {
    pub name: String,
    pub options: ParticleOptions,
    /// Its settings: change them at any time.
    pub u: ParticleU,
    cursor: usize,
    // Per vertex (four a particle), as the shader reads them.
    a: Vec<[f32; 4]>,
    b: Vec<[f32; 4]>,
    c: Vec<[f32; 4]>,
    d: Vec<[f32; 4]>,
    e: Vec<[f32; 4]>,
    dirty: bool,
    /// When its last particle dies (seconds on the effects' clock).
    live_until: f32,
    shape: Option<ShapeId>,
}

impl ParticleSystem {
    fn new(name: &str, options: ParticleOptions) -> Self {
        let n = options.capacity.max(1) * 4;
        ParticleSystem { name: name.to_string(), options, u: ParticleU::new(options.soft_fade), cursor: 0, a: vec![[0.0, 0.0, 0.0, -1e4]; n], b: vec![[0.0; 4]; n], c: vec![[0.0; 4]; n], d: vec![[0.0; 4]; n], e: vec![[0.0; 4]; n], dirty: false, live_until: -1.0, shape: None }
    }

    pub fn capacity(&self) -> usize {
        self.options.capacity.max(1)
    }

    /// Its colour through a particle's life (`c3` defaults to `c2`).
    pub fn set_gradient(&mut self, c0: Vec3, c1: Vec3, c2: Vec3, c3: Option<Vec3>) {
        self.u.color0 = c0;
        self.u.color1 = c1;
        self.u.color2 = c2;
        self.u.color3 = c3.unwrap_or(c2);
    }

    /// Emits `count` particles at `time`, in world space. Spells use `Fx::emit`, which gives the
    /// cast's random numbers, clock and floor.
    pub fn emit(&mut self, count: usize, p: &Emit, time: f32, rng: &mut u32) {
        let count = count.min(self.capacity());
        let mut rand = || {
            *rng = pcg(*rng);
            (*rng >> 8) as f32 * (1.0 / 16_777_216.0)
        };
        for _ in 0..count {
            let i = self.cursor;
            self.cursor = (self.cursor + 1) % self.capacity();
            let mut offset = Vec3::ZERO;
            if p.radius > 0.0 {
                let r = p.radius * rand().cbrt();
                let theta = rand() * std::f32::consts::TAU;
                let phi = (2.0 * rand() - 1.0).acos();
                let s = phi.sin();
                offset = Vec3::new(r * s * theta.cos(), r * phi.cos(), r * s * theta.sin());
            }
            let start = p.position + offset;
            let anchor = p.anchor.unwrap_or(p.position);
            let mut v = p.direction.unwrap_or(Vec3::Y);
            if p.spread > 0.0 {
                v.x += (rand() - 0.5) * 2.0 * p.spread;
                v.y += (rand() - 0.5) * 2.0 * p.spread;
                v.z += (rand() - 0.5) * 2.0 * p.spread;
            }
            v = v.normalize_or_zero() * (p.speed * (1.0 + (rand() - 0.5) * 2.0 * p.speed_variance));
            if let Some(inherit) = p.inherit {
                v += inherit;
            }
            let life = (p.life * (1.0 + (rand() - 0.5) * 2.0 * p.life_variance)).max(0.05);
            let size = (p.size * (1.0 + (rand() - 0.5) * 2.0 * p.size_variance)).max(0.001);
            let seed = rand();
            let spin = (rand() - 0.5) * 2.0 * p.spin;
            let tint = p.tint.unwrap_or(Vec3::ONE);
            for k in 0..4 {
                let j = i * 4 + k;
                self.a[j] = [start.x, start.y, start.z, time];
                self.b[j] = [anchor.x, anchor.y, anchor.z, life];
                self.c[j] = [v.x, v.y, v.z, size];
                self.d[j] = [tint.x, tint.y, tint.z, seed];
                self.e[j] = [spin, 0.0, 0.0, 0.0];
            }
            self.live_until = self.live_until.max(time + life * self.u.life_scale.max(1.0));
        }
        if count > 0 {
            self.dirty = true;
        }
    }

    /// How many particles are alive at `time`.
    pub fn count_live(&self, time: f32) -> usize {
        (0..self.capacity()).filter(|i| {
            let age = time - self.a[i * 4][3];
            age >= 0.0 && age <= self.b[i * 4][3] * self.u.life_scale
        }).count()
    }

    /// Removes every particle.
    pub fn reset(&mut self) {
        for v in &mut self.a {
            v[3] = -1e4;
        }
        for v in &mut self.b {
            v[3] = 0.0;
        }
        self.cursor = 0;
        self.dirty = true;
        self.live_until = -1.0;
    }

    fn mesh(&self) -> Mesh {
        let n = self.capacity();
        let corners = [[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]];
        let positions: Vec<[f32; 3]> = (0..n * 4).map(|i| corners[i % 4]).collect();
        let indices: Vec<u32> = (0..n as u32).flat_map(|q| [q * 4, q * 4 + 1, q * 4 + 2, q * 4, q * 4 + 2, q * 4 + 3]).collect();
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(ATTRIBUTE_FX[0], self.a.clone());
        mesh.insert_attribute(ATTRIBUTE_FX[1], self.b.clone());
        mesh.insert_attribute(ATTRIBUTE_FX[2], self.c.clone());
        mesh.insert_attribute(ATTRIBUTE_FX[3], self.d.clone());
        mesh.insert_attribute(ATTRIBUTE_FX[4], self.e.clone());
        mesh.insert_indices(Indices::U32(indices));
        mesh
    }

    /// The shader with this system's options set.
    fn source(&self) -> String {
        let o = &self.options;
        let shape = match o.shape {
            ParticleShape::Soft => 0,
            ParticleShape::Smoke => 1,
            ParticleShape::Streak => 2,
            ParticleShape::Leaf => 3,
            ParticleShape::Chip => 4,
            ParticleShape::Ring => 5,
        };
        include_str!("particles.wesl")
            .replace("const SHAPE: i32 = 0;", &format!("const SHAPE: i32 = {shape};"))
            .replace("const USE_CURL: bool = false;", &format!("const USE_CURL: bool = {};", o.curl))
            .replace("const USE_STRETCH: bool = false;", &format!("const USE_STRETCH: bool = {};", o.stretch))
            .replace("const USE_SWIRL: bool = false;", &format!("const USE_SWIRL: bool = {};", o.swirl))
            .replace("const USE_LIT: bool = false;", &format!("const USE_LIT: bool = {};", o.lit))
            .replace("const ADDITIVE: bool = true;", &format!("const ADDITIVE: bool = {};", o.additive))
    }
}

/// Every particle system, by name.
#[derive(Default)]
pub struct Particles {
    systems: Vec<ParticleSystem>,
    names: HashMap<String, usize>,
}

impl Particles {
    /// The system with this name, made with `options` if it isn't there yet.
    pub fn get(&mut self, name: &str, options: ParticleOptions) -> ParticleId {
        if let Some(i) = self.names.get(name) {
            return ParticleId(*i);
        }
        self.systems.push(ParticleSystem::new(name, options));
        self.names.insert(name.to_string(), self.systems.len() - 1);
        ParticleId(self.systems.len() - 1)
    }

    pub fn sys(&mut self, id: ParticleId) -> &mut ParticleSystem {
        &mut self.systems[id.0]
    }

    /// How many particles are alive.
    pub fn count_live(&self, time: f32) -> usize {
        self.systems.iter().map(|s| s.count_live(time)).sum()
    }

    pub fn reset(&mut self) {
        for s in &mut self.systems {
            s.reset();
        }
    }
}

/// Spreads `rate` particles a second over frames (the reference's `RateEmitter`).
#[derive(Clone, Copy, Debug, Default)]
pub struct RateEmitter {
    pub rate: f32,
    accumulator: f32,
}

impl RateEmitter {
    pub fn new(rate: f32) -> Self {
        RateEmitter { rate, accumulator: 0.0 }
    }

    /// How many to emit this frame at `rate` a second (at most 240).
    pub fn tick(&mut self, dt: f32, rate: f32, g: &SpellbookSettings) -> usize {
        self.accumulator += rate * g.emission_rate * dt;
        let count = self.accumulator.floor();
        self.accumulator -= count;
        (count as usize).min(240)
    }

    pub fn reset(&mut self) {
        self.accumulator = 0.0;
    }
}

/// Gives each system with particles its shape, its settings and (when particles were born) its
/// mesh; hides the ones with nothing alive.
pub fn draw_particles(time: Res<Time>, settings: Res<SpellbookSettings>, mut book: ResMut<Spellbook>, mut shapes: ResMut<FxShapes>, mut last: Local<f32>) {
    let now = time.elapsed_secs_wrapped() % 3600.0;
    let Spellbook { particles, time_field, hooks, .. } = &mut *book;
    // Graded with the picture while a spell holds the grade hook, as the reference's grading
    // pass grades its particles.
    let grade = hooks.grade_uniforms();
    // The effects' clock wrapped: particles born before it would never die.
    if now < *last {
        particles.reset();
    }
    *last = now;
    for system in &mut particles.systems {
        // In a region of bent time particles outlive their lives: nothing's hidden while one stands.
        let alive = now <= system.live_until || (time_field.count > 0 && system.live_until >= 0.0);
        let Some(id) = system.shape else {
            if alive {
                let blend = if system.options.additive { FxBlend::Add } else { FxBlend::Blend };
                let o = system.options;
                // Systems with the same options share a pipeline.
                let name = format!("particles/{:?}-{}{}{}{}{}.wesl", o.shape, o.additive as u8, o.curl as u8, o.stretch as u8, o.swirl as u8, o.lit as u8).to_lowercase();
                let mut desc = shape_desc::<ParticleU>(format!("Particles: {}", system.name), system.mesh(), &name, &system.source(), blend, true);
                desc.reads_depth = true;
                // Added light after ordinary transparency at the same depth, as the reference orders them.
                desc.depth_bias = if system.options.additive { 12.0 } else { 10.0 };
                let id = shapes.add(desc);
                system.shape = Some(id);
                system.dirty = false;
                write(system, time_field, grade, &settings, shapes.get_mut(id));
            }
            continue;
        };
        let shape = shapes.get_mut(id);
        shape.visible = alive;
        if !alive {
            continue;
        }
        if system.dirty {
            system.dirty = false;
            shape.set_mesh(system.mesh());
        }
        write(system, time_field, grade, &settings, shape);
    }
}

fn write(system: &ParticleSystem, time_field: &TimeField, grade: (Vec4, Vec4), g: &SpellbookSettings, shape: &mut z3d_engine::vfx::FxShape) {
    shape.visible = true;
    let mut u = system.u;
    // (Spells scale sizes, speeds and counts by the multipliers themselves, as the reference does;
    // its global glow was a uniform every shader shared.)
    u.glow *= g.glow;
    (u.time_region_count, u.time_region, u.time_region_warp) = time_field.uniforms();
    (u.grade_mix, u.grade_vignette) = grade;
    u.set(shape);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emitting_writes_particles_round_the_ring_and_they_die() {
        let mut p = ParticleSystem::new("t", ParticleOptions { capacity: 4, ..Default::default() });
        let mut rng = 7;
        p.emit(3, &Emit { position: Vec3::new(1.0, 2.0, 3.0), life: 1.0, life_variance: 0.0, ..Default::default() }, 10.0, &mut rng);
        assert_eq!(p.count_live(10.5), 3);
        assert_eq!(p.count_live(11.5), 0);
        assert_eq!(p.a[0][..3], [1.0, 2.0, 3.0]);
        // Two more wrap round and replace the oldest.
        p.emit(2, &Emit { life: 1.0, life_variance: 0.0, ..Default::default() }, 10.6, &mut rng);
        assert_eq!(p.cursor, 1);
        assert_eq!(p.count_live(10.7), 4);
        assert!(p.live_until >= 11.6);
    }

    #[test]
    fn each_option_changes_the_shader() {
        let plain = ParticleSystem::new("t", ParticleOptions::default()).source();
        let other = ParticleSystem::new("t", ParticleOptions { shape: ParticleShape::Ring, curl: true, stretch: true, swirl: true, lit: true, additive: false, ..Default::default() }).source();
        for line in ["const SHAPE: i32 = 5;", "const USE_CURL: bool = true;", "const USE_STRETCH: bool = true;", "const USE_SWIRL: bool = true;", "const USE_LIT: bool = true;", "const ADDITIVE: bool = false;"] {
            assert!(other.contains(line) && !plain.contains(line), "{line}");
        }
    }
}
