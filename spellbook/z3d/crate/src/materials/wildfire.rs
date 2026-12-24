//! Wildfire's two shapes (the reference's `WildfireMaterial`): the burnt floor
//! (`wildfire_cells.wesl`) and the flames standing on it (`wildfire_flames.wesl`). Both place
//! every cell of the automaton from the same lattice numbers ([`Lattice`]), so a flame can never
//! part company with the scar under it.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeDesc};

use crate::fx_uniforms;
use crate::settings::{SpellbookSettings, Wildfire};
use crate::uniforms::shape_desc;

/// Where the lattice is (the reference's `createWildfirePlacement`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Lattice {
    /// The middle of the zone, on the floor; downrange (lattice +y); across (lattice +x).
    pub centre: Vec3,
    pub forward: Vec3,
    pub side_axis: Vec3,
    /// Cells across: a count.
    pub grid: f32,
    /// Metres between cell centres, of per-cell slop, above the floor.
    pub pitch: f32,
    pub jitter: f32,
    pub lift: f32,
    /// The cast's age.
    pub now: f32,
}

fx_uniforms! {
    pub struct WildfireCellsU {
        centre: Vec3,
        forward: Vec3,
        side_axis: Vec3,
        grid: f32,
        pitch: f32,
        jitter: f32,
        lift: f32,
        now: f32,
        cell_size: f32,
        block: f32,
        rough: f32,
        rough_scale: f32,
        catch_time: f32,
        burn_time: f32,
        char_time: f32,
        ash_time: f32,
        vein: f32,
        opacity: f32,
        glow: f32,
        fade: f32,
        soft_fade: f32,
        color_flash: Vec3,
        color_ember: Vec3,
        color_char: Vec3,
        color_ash: Vec3,
        global_glow: f32,
    }
}

fx_uniforms! {
    pub struct WildfireFlamesU {
        centre: Vec3,
        forward: Vec3,
        side_axis: Vec3,
        grid: f32,
        pitch: f32,
        jitter: f32,
        lift: f32,
        now: f32,
        height: f32,
        width: f32,
        catch_time: f32,
        burn_time: f32,
        lean: f32,
        wind: Vec2,
        waver: f32,
        waver_rate: f32,
        taper: f32,
        bulge: f32,
        noise_scale: f32,
        noise_speed: f32,
        erosion: f32,
        opacity: f32,
        glow: f32,
        fade: f32,
        soft_fade: f32,
        color_a: Vec3,
        color_b: Vec3,
        color_c: Vec3,
        color_d: Vec3,
        global_glow: f32,
    }
}

/// The burnt floor's numbers (the reference's `_syncCells`). `pitch` is the lattice's, now.
pub fn cells_uniforms(l: &Lattice, c: &Wildfire, g: &SpellbookSettings, fade: f32) -> WildfireCellsU {
    WildfireCellsU {
        centre: l.centre,
        forward: l.forward,
        side_axis: l.side_axis,
        grid: l.grid,
        pitch: l.pitch,
        jitter: l.jitter,
        lift: l.lift,
        now: l.now,
        cell_size: l.pitch * c.cell_fill,
        block: c.blockiness.clamp(0.0, 1.0),
        rough: c.cell_rough * g.noise_strength,
        rough_scale: c.cell_rough_scale * g.noise_frequency,
        catch_time: c.catch_time,
        burn_time: c.burn_time * g.lifetime,
        char_time: c.char_time,
        ash_time: c.ash_time,
        vein: c.cell_vein,
        opacity: c.cell_opacity * g.opacity,
        glow: c.cell_glow * g.glow,
        fade,
        soft_fade: c.cell_soft_fade,
        color_flash: c.color_flash,
        color_ember: c.color_ember,
        color_char: c.color_char,
        color_ash: c.color_ash,
        global_glow: g.glow,
    }
}

/// The flames' numbers (the reference's `_syncFlames`). `wind` is in the lattice's frame.
pub fn flames_uniforms(l: &Lattice, c: &Wildfire, g: &SpellbookSettings, wind: Vec2, fade: f32) -> WildfireFlamesU {
    WildfireFlamesU {
        centre: l.centre,
        forward: l.forward,
        side_axis: l.side_axis,
        grid: l.grid,
        pitch: l.pitch,
        jitter: l.jitter,
        lift: l.lift,
        now: l.now,
        height: c.flame_height,
        width: c.flame_width,
        // The same two numbers the cells burn on, so a tongue can't outlive the ember under it.
        catch_time: c.catch_time,
        burn_time: c.burn_time * g.lifetime,
        lean: c.flame_lean,
        wind,
        waver: c.flame_waver,
        waver_rate: c.flame_waver_rate,
        taper: c.flame_taper,
        bulge: c.flame_bulge,
        noise_scale: c.flame_noise_scale * g.noise_frequency,
        noise_speed: c.flame_noise_speed * g.noise_speed,
        erosion: c.flame_erosion * g.noise_strength,
        opacity: c.flame_opacity * g.opacity,
        glow: c.flame_glow * g.glow,
        fade,
        soft_fade: c.flame_soft_fade,
        color_a: c.color_flame_a,
        color_b: c.color_flame_b,
        color_c: c.color_flame_c,
        color_d: c.color_flame_d,
        global_glow: g.glow,
    }
}

/// One unit quad a cell (the reference's `cellQuad`): on the floor (`ground`, the scar) or
/// standing (the flames). Each cell's numbers go on its quad's vertices: `fx0` its lattice
/// coordinate and jitter rolls, `fx1` its dice roll, fuel and ignition time.
pub fn cell_mesh(ground: bool, lattice: &[[f32; 4]], state: &[[f32; 4]]) -> Mesh {
    let corners: [[f32; 3]; 4] = if ground {
        [[-0.5, 0.0, -0.5], [0.5, 0.0, -0.5], [0.5, 0.0, 0.5], [-0.5, 0.0, 0.5]]
    } else {
        [[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]]
    };
    // A mesh needs a quad; no cells draws one that never caught.
    let none_a = [[0.0; 4]];
    let none_b = [[0.0, 0.0, -1.0, 0.0]];
    let (lattice, state) = if lattice.is_empty() { (&none_a[..], &none_b[..]) } else { (lattice, state) };
    let n = lattice.len().min(state.len());
    let mut positions = Vec::with_capacity(n * 4);
    let mut fx0 = Vec::with_capacity(n * 4);
    let mut fx1 = Vec::with_capacity(n * 4);
    let mut indices = Vec::with_capacity(n * 6);
    for i in 0..n {
        let base = (i * 4) as u32;
        for corner in corners {
            positions.push(corner);
            fx0.push(lattice[i]);
            fx1.push(state[i]);
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(ATTRIBUTE_FX[0], fx0);
    mesh.insert_attribute(ATTRIBUTE_FX[1], fx1);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// The burnt floor (the reference's `createCellMaterial`): alpha-blended (its render order 7).
pub fn cells_shape() -> ShapeDesc {
    let mut desc = shape_desc::<WildfireCellsU>("Wildfire cells", cell_mesh(true, &[], &[]), "materials/wildfire_cells.wesl", include_str!("wildfire_cells.wesl"), FxBlend::Blend, true);
    desc.reads_depth = true;
    desc.depth_bias = 7.0;
    desc
}

/// The flames (the reference's `createFlameMaterial`): added light (its render order 12).
pub fn flames_shape() -> ShapeDesc {
    let mut desc = shape_desc::<WildfireFlamesU>("Wildfire flames", cell_mesh(false, &[], &[]), "materials/wildfire_flames.wesl", include_str!("wildfire_flames.wesl"), FxBlend::Add, true);
    desc.reads_depth = true;
    desc.depth_bias = 12.0;
    desc
}
