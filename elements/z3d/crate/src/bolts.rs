//! Lightning bolts: a pool of 32, each a main channel with branches and sub-branches, drawn
//! from a handful of numbers per bolt by `bolts.wesl`. [`Bolt::point`] is the CPU's copy of the
//! main channel (bit for bit the shader's), for sparks and lights along it.
//!
//! Ported from Ultra Elements' Bolts.js (MIT, see the pack's LICENSE-ultra-elements).

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;
use z3d_engine::prelude::*;
use z3d_engine::vfx::noise::{pcg, urand};

pub const SHADER: &str = "embedded://z3d_pack_elements/bolts.wesl";
pub const MAX: usize = 32;
const STRANDS: [(u32, u32); 3] = [(256, 1), (32, 8), (12, 12)];
const MAIN_FREQ: f32 = 2.0;
const MAIN_OCTAVES: u32 = 7;

/// One bolt. Change its fields every frame; [`Bolts::release`] gives it back.
#[derive(Clone, Debug)]
pub struct Bolt {
    pub a: Vec3,
    pub b: Vec3,
    /// The channel's shape (integers below 2^24).
    pub seed: u32,
    /// The branches' layout: a restrike keeps `seed` and changes this.
    pub branch_seed: u32,
    pub branches: u32,
    pub sub_branches: u32,
    /// How far it zigzags, as a share of its length.
    pub jag: f32,
    /// The core's width in metres.
    pub width: f32,
    pub color: LinearRgba,
    /// Multiplied by `intensity`: keep it about 0.05 to 0.2.
    pub glow_color: LinearRgba,
    pub intensity: f32,
    /// The glow's width as a multiple of the core's.
    pub glow_width: f32,
    /// How much of it is drawn, 0 to 1 (a stepped leader growing).
    pub reveal: f32,
    /// Crawl arcs: flattened onto the floor.
    pub snap_to_floor: bool,
    /// Octave gain: 0.5 smooth, about 0.65 rough (real channels).
    pub rough: f32,
    /// One more octave: a zigzag per segment.
    pub fine: bool,
    /// Width and brightness varying along it, 0 to 1.
    pub vary: f32,
    /// How far the return stroke has climbed from `b` towards `a` (1: all of it).
    pub stroke: f32,
    /// A dart leader's head running from `a` to `b` (below 0: none).
    pub dart: f32,
    /// Branches' brightness and width relative to the channel, 0 to 1.
    pub branch_level: f32,
    /// The cooling channel widening and breaking into beads, 0 to 1.
    pub residual: f32,
}

impl Default for Bolt {
    fn default() -> Self {
        Bolt {
            a: Vec3::ZERO,
            b: Vec3::Y,
            seed: 1,
            branch_seed: 1,
            branches: 8,
            sub_branches: 12,
            jag: 0.11,
            width: 0.03,
            color: LinearRgba::rgb(0.82, 0.9, 1.0),
            glow_color: LinearRgba::rgb(0.05, 0.075, 0.2),
            intensity: 60.0,
            glow_width: 12.0,
            reveal: 1.0,
            snap_to_floor: false,
            rough: 0.5,
            fine: false,
            vary: 0.0,
            stroke: 1.0,
            dart: -1.0,
            branch_level: 1.0,
            residual: 0.0,
        }
    }
}

fn lnoise(x: f32, salt: u32) -> f32 {
    let i = x.floor();
    let k = (i as i32 as u32).wrapping_add(salt);
    let (a, b) = (urand(k), urand(k.wrapping_add(1)));
    (a + (b - a) * (x - i)) * 2.0 - 1.0
}

impl Bolt {
    /// A point `t` (0..1) along the main channel, as the shader draws it.
    pub fn point(&self, t: f32, floor: f32) -> Vec3 {
        let d = self.b - self.a;
        let len = d.length();
        let dir = d / len.max(1e-6);
        let up = if dir.y.abs() < 0.99 { Vec3::Y } else { Vec3::X };
        let u = dir.cross(up).normalize();
        let v = dir.cross(u);
        let (mut n1, mut n2, mut amp, mut f) = (0.0, 0.0, 1.0, MAIN_FREQ);
        let seed = pcg(self.seed);
        for k in 0..MAIN_OCTAVES + self.fine as u32 {
            let s = pcg(seed.wrapping_add(k.wrapping_mul(0x9E37_79B9)));
            n1 += amp * lnoise(t * f, s);
            n2 += amp * lnoise(t * f, s ^ 0x5bd1_e995);
            amp *= self.rough;
            f *= 2.0;
        }
        let k = len * self.jag * (std::f32::consts::PI * t).sin().max(0.0).sqrt();
        let mut p = self.a.lerp(self.b, t) + u * n1 * k + v * n2 * k;
        if self.snap_to_floor {
            p.y = floor + 0.03;
        }
        p
    }
}

/// The bolt pool.
#[derive(Resource)]
pub struct Bolts {
    slots: Vec<Option<Bolt>>,
    rng: u32,
    /// The floor's height (crawl arcs hug it).
    pub floor: f32,
}

impl Default for Bolts {
    fn default() -> Self {
        Bolts { slots: vec![None; MAX], rng: 0x2545_f491, floor: 0.0 }
    }
}

impl Bolts {
    /// Borrows a bolt set to `bolt`; `None` when all 32 are in use.
    pub fn acquire(&mut self, bolt: Bolt) -> Option<usize> {
        let i = self.slots.iter().position(Option::is_none)?;
        self.slots[i] = Some(bolt);
        Some(i)
    }

    pub fn get(&self, i: usize) -> Option<&Bolt> {
        self.slots.get(i).and_then(Option::as_ref)
    }

    pub fn get_mut(&mut self, i: usize) -> Option<&mut Bolt> {
        self.slots.get_mut(i).and_then(Option::as_mut)
    }

    pub fn release(&mut self, i: usize) {
        if let Some(slot) = self.slots.get_mut(i) {
            *slot = None;
        }
    }

    pub fn point(&self, i: usize, t: f32) -> Option<Vec3> {
        self.get(i).map(|b| b.point(t, self.floor))
    }

    pub fn in_use(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    /// A seed below 2^24.
    pub fn seed(&mut self) -> u32 {
        self.rng = pcg(self.rng);
        self.rng & 0xff_ffff
    }
}

#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub struct BoltUniform {
    pub a: Vec4,
    pub b: Vec4,
    pub shape: Vec4,
    pub core: Vec4,
    pub glow: Vec4,
    pub misc: Vec4,
    pub fx: Vec4,
    pub mode: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub struct BoltMaterial {
    #[uniform(0)]
    pub bolt: BoltUniform,
}

impl Material for BoltMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }
    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, mesh: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![mesh.0.get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?];
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The strip every bolt is drawn on: x along the strand, y across, z the strand's number.
fn strip_mesh() -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut strand = 0u32;
    for (segments, count) in STRANDS {
        for _ in 0..count {
            let base = positions.len() as u32;
            for i in 0..=segments {
                let t = i as f32 / segments as f32;
                positions.push([t, -1.0, strand as f32]);
                positions.push([t, 1.0, strand as f32]);
            }
            for i in 0..segments {
                let a = base + i * 2;
                indices.extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
            }
            strand += 1;
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// Which slot, and whether it draws the core or the glow.
#[derive(Component)]
pub struct BoltDrawing {
    slot: usize,
    glow: bool,
}

pub fn spawn_bolts(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<BoltMaterial>>) {
    let mesh = meshes.add(strip_mesh());
    for slot in 0..MAX {
        for glow in [false, true] {
            let material = materials.add(BoltMaterial { bolt: BoltUniform::default() });
            commands.spawn((
                Name::new(format!("Bolt {slot} ({})", if glow { "glow" } else { "core" })),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material),
                Transform::IDENTITY,
                Visibility::Hidden,
                NoFrustumCulling,
                NotShadowCaster,
                NotShadowReceiver,
                BoltDrawing { slot, glow },
            ));
        }
    }
}

pub fn draw_bolts(bolts: Res<Bolts>, settings: Res<z3d_engine::vfx::VfxSettings>, mut drawings: Query<(&BoltDrawing, &MeshMaterial3d<BoltMaterial>, &mut Visibility)>, mut materials: ResMut<Assets<BoltMaterial>>) {
    for (drawing, material, mut visibility) in &mut drawings {
        let on = bolts.get(drawing.slot).filter(|b| b.intensity > 0.0 && b.reveal > 0.0);
        let Some(b) = on else {
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
            continue;
        };
        *visibility = Visibility::Visible;
        let u = BoltUniform {
            a: b.a.extend(b.seed as f32),
            b: b.b.extend(b.branch_seed as f32),
            shape: Vec4::new(b.branches as f32, b.sub_branches as f32, b.jag, b.width),
            core: Vec4::new(b.color.red * b.intensity, b.color.green * b.intensity, b.color.blue * b.intensity, b.reveal),
            glow: Vec4::new(b.glow_color.red * b.intensity, b.glow_color.green * b.intensity, b.glow_color.blue * b.intensity, b.glow_width),
            misc: Vec4::new(b.snap_to_floor as u8 as f32, b.rough, b.fine as u8 as f32, b.vary),
            fx: Vec4::new(b.stroke, b.dart, b.branch_level, b.residual),
            mode: Vec4::new(drawing.glow as u8 as f32, bolts.floor, settings.brightness * z3d_engine::vfx::VfxSettings::NITS_PER_UNIT, 0.0),
        };
        if let Some(mut m) = materials.get_mut(&material.0) {
            m.bolt = u;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cpu_channel_matches_the_original() {
        let bolt = Bolt { a: Vec3::new(0.0, 18.0, 0.0), b: Vec3::new(1.0, 1.0, 2.0), seed: 123_456, jag: 0.085, rough: 0.62, fine: true, ..Bolt::default() };
        let p = bolt.point(0.5, 0.0);
        let expected = Vec3::new(EXPECTED[0], EXPECTED[1], EXPECTED[2]);
        assert!((p - expected).length() < 1e-4, "{p} vs {expected}");
        assert_eq!(bolt.point(0.0, 0.0), bolt.a);
    }

    // The original's boltPathJS([0, 18, 0], [1, 1, 2], 0.5, pcg(123456), 0.085, 2, 8, 0.62).
    const EXPECTED: [f32; 3] = [2.076251, 9.424136, -0.432970];
}
