//! Star impostors, shared by Solar Flare (its sun) and Supernova (its giant and its remnant), after
//! Ultra Elements' `createStars` in solar-flare.glsl.js: a ray-traced photosphere (`star_core.wesl`,
//! blended by its limb's coverage) and a corona (`star_corona.wesl`, added light), each on a
//! camera-facing quad sized to the sphere's silhouette.

use std::sync::Mutex;

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, FxShapes, ShapeDesc, ShapeId};

const CORE: &str = "embedded://z3d_pack_elements/spells/star_core.wesl";
const CORONA: &str = "embedded://z3d_pack_elements/spells/star_corona.wesl";

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "star_core.wesl");
    embedded_asset!(app, "star_corona.wesl");
}

/// What a star looks like this frame (the original's uStarA..D and colours).
#[derive(Clone, Copy, Debug, Default)]
pub struct StarLook {
    /// Centre xyz, photosphere radius (0: hidden).
    pub a: Vec4,
    /// Granule cells per radius, spin rad/s, pulse 0..1, intensity.
    pub b: Vec4,
    /// Corona gain, corona extent (radii), streamer contrast, heat haze (m).
    pub c: Vec4,
    /// Seed, limb darkening 0..1, spots 0..1, pulse ring radius (radii, 0: none).
    pub d: Vec4,
    pub core: LinearRgba,
    pub limb: LinearRgba,
}

/// A camera-facing unit quad (corners at ±1 in x and y): the vertex shaders place it. It carries an
/// (unused) effect attribute so the shapes take the layout for vertex shaders of their own.
pub fn quad() -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[-1.0f32, -1.0, 0.0], [1.0, -1.0, 0.0], [1.0, 1.0, 0.0], [-1.0, 1.0, 0.0]]);
    mesh.insert_attribute(ATTRIBUTE_FX[0], vec![[0.0f32; 4]; 4]);
    mesh.insert_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));
    mesh
}

struct Star {
    core: ShapeId,
    corona: ShapeId,
}

/// A pool of star impostors.
pub struct Stars {
    list: Vec<Star>,
    busy: Mutex<Vec<bool>>,
}

impl Stars {
    pub fn new(shapes: &mut FxShapes, name: &str, n: usize) -> Stars {
        let list = (0..n)
            .map(|i| {
                let mut core = ShapeDesc::new(format!("{name} star {i}"), quad(), CORE, FxBlend::Blend);
                core.vertex = Some(CORE.into());
                let mut corona = ShapeDesc::new(format!("{name} corona {i}"), quad(), CORONA, FxBlend::Add);
                corona.vertex = Some(CORONA.into());
                Star { core: shapes.add(core), corona: shapes.add(corona) }
            })
            .collect();
        Stars { list, busy: Mutex::new(vec![false; n]) }
    }

    /// A free star, hidden until placed; `None` when all are taken.
    pub fn acquire(&self) -> Option<usize> {
        let mut busy = self.busy.lock().unwrap();
        let i = busy.iter().position(|b| !b)?;
        busy[i] = true;
        Some(i)
    }

    /// Hides a star and gives it back.
    pub fn release(&self, shapes: &mut FxShapes, i: usize) {
        if let Some(b) = self.busy.lock().unwrap().get_mut(i) {
            *b = false;
        }
        if let Some(s) = self.list.get(i) {
            shapes.get_mut(s.core).visible = false;
            shapes.get_mut(s.corona).visible = false;
        }
    }

    /// Shows a star as `look` says (hidden while its radius is 0).
    pub fn place(&self, shapes: &mut FxShapes, i: usize, look: &StarLook) {
        let Some(s) = self.list.get(i) else { return };
        let show = look.a.w > 1e-3;
        for id in [s.core, s.corona] {
            let shape = shapes.get_mut(id);
            shape.visible = show;
            shape.params[0] = look.a;
            shape.params[1] = look.b;
            shape.params[2] = look.c;
            shape.params[3] = look.d;
            shape.params[4] = look.core.to_vec4();
            shape.params[5] = look.limb.to_vec4();
        }
    }
}
