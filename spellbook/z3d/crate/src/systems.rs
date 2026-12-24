//! The spells' lights, camera shake and screen flash (the reference's `LightPool`,
//! `CameraShake` and `ScreenFlash`), on the engine's effect lights and the camera's `Shake`.

use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{EffectLights, FxBlend, FxShapes, ScreenFlash, ShapeId};

use crate::fx_uniforms;
use crate::runtime::Spellbook;
use crate::settings::SpellbookSettings;
use crate::uniforms::{Uniforms, shape_desc};

/// The reference's `damp`: `a` towards `b`, leaving `smoothing` of the gap after a second.
pub fn damp(a: f32, b: f32, smoothing: f32, dt: f32) -> f32 {
    a + (b - a) * (1.0 - smoothing.powf(dt))
}

const POOL: usize = 8;

/// Engine light units per unit of the reference's light. The engine's unit is set against a sun
/// of about 10 (and that sun is the game's, about 6000 lux); the reference's lights are set
/// against its sun of 2.6 (`sunIntensity`), so each of its units is 10 / 2.6 of the engine's.
const LIGHT_UNIT: f32 = 10.0 / 2.6;

#[derive(Clone, Copy, Default)]
struct PoolLight {
    in_use: bool,
    pos: Vec3,
    color: Vec3,
    intensity: f32,
    range: f32,
    /// The engine's light it's drawn with, while it's lit.
    engine: Option<usize>,
}

/// The casts' lights: each cast borrows one, and it eases to what the cast asks for (and out,
/// once it's given back).
#[derive(Default)]
pub struct Lights {
    lights: [PoolLight; POOL],
}

impl Lights {
    /// Borrows a light (dark until set); `None` when all are in use.
    pub fn acquire(&mut self) -> Option<usize> {
        let i = self.lights.iter().position(|l| !l.in_use)?;
        self.lights[i].in_use = true;
        self.lights[i].intensity = 0.0;
        Some(i)
    }

    /// Where the light is (in the world), its colour, and the brightness and reach to ease to.
    #[allow(clippy::too_many_arguments)]
    pub fn set(&mut self, light: Option<usize>, pos: Vec3, color: Vec3, intensity: f32, range: f32, dt: f32, g: &SpellbookSettings) {
        let Some(l) = light.and_then(|i| self.lights.get_mut(i)) else { return };
        l.pos = pos;
        l.color = color;
        l.intensity = damp(l.intensity, intensity * g.light_intensity, 0.0005, dt);
        l.range = range * g.light_radius;
    }

    pub fn release(&mut self, light: Option<usize>) {
        if let Some(l) = light.and_then(|i| self.lights.get_mut(i)) {
            l.in_use = false;
        }
    }
}

/// Lights given back fade out; lit ones are drawn with the engine's effect lights.
pub fn sync_lights(time: Res<Time>, mut book: ResMut<Spellbook>, mut engine: ResMut<EffectLights>) {
    let dt = time.delta_secs();
    for l in &mut book.lights.lights {
        if !l.in_use && l.intensity > 0.001 {
            l.intensity = damp(l.intensity, 0.0, 0.0001, dt);
        }
        let lit = l.intensity > 0.001;
        if lit && l.engine.is_none() {
            l.engine = engine.acquire();
        }
        if !lit && let Some(i) = l.engine.take() {
            engine.release(i);
        }
        if let Some(e) = l.engine.and_then(|i| engine.get_mut(i)) {
            e.pos = l.pos;
            e.end = None;
            e.color = LinearRgba::rgb(l.color.x, l.color.y, l.color.z);
            e.intensity = l.intensity * LIGHT_UNIT;
            e.range = l.range;
        }
    }
}

/// The camera's shake from spells: `add` for a blow, `rumble` every frame for something that
/// goes on.
#[derive(Default)]
pub struct Shaker {
    pending: f32,
}

impl Shaker {
    /// A blow: about 0.2 small, 0.5 big. (The reference's decay and frequency arguments belong to
    /// the camera's own `Shake` here.)
    pub fn add(&mut self, amount: f32, g: &SpellbookSettings) {
        self.pending += amount * g.camera_shake;
    }

    /// Something that goes on: call every frame.
    pub fn rumble(&mut self, amount: f32, dt: f32, g: &SpellbookSettings) {
        self.pending += amount * g.camera_shake * dt * 3.0;
    }
}

pub fn apply_shake(mut book: ResMut<Spellbook>, mut shakes: Query<&mut Shake, With<Camera3d>>) {
    let amount = std::mem::take(&mut book.shake.pending);
    if amount <= 0.0 {
        return;
    }
    for mut shake in &mut shakes {
        shake.add(amount);
    }
}

/// A flash of colour over the whole screen (impacts): the strongest wins, and it fades by itself.
pub struct Flash {
    pub color: Vec3,
    pub strength: f32,
    decay: f32,
    shape: Option<ShapeId>,
}

impl Default for Flash {
    fn default() -> Self {
        Flash { color: Vec3::ONE, strength: 0.0, decay: 0.0004, shape: None }
    }
}

impl Flash {
    /// Flashes `color` at `strength` (0 to 1); `decay` is the share left after a second (the
    /// reference's default is 0.0004). A weaker flash than the one showing is ignored.
    pub fn trigger(&mut self, color: Vec3, strength: f32, decay: f32, g: &SpellbookSettings) {
        let scaled = strength * g.flash;
        if scaled <= self.strength {
            return;
        }
        self.color = color;
        self.strength = scaled.min(1.0);
        self.decay = decay;
    }
}

fx_uniforms! {
    struct FlashU {
        color: Vec3,
        strength: f32,
    }
}

pub fn draw_flash(time: Res<Time>, screen: Res<ScreenFlash>, mut book: ResMut<Spellbook>, mut shapes: ResMut<FxShapes>) {
    let flash = &mut book.flash;
    if flash.strength <= 0.0005 {
        flash.strength = 0.0;
        if let Some(id) = flash.shape {
            shapes.get_mut(id).visible = false;
        }
        return;
    }
    let id = *flash.shape.get_or_insert_with(|| {
        // One triangle over the whole screen.
        let mut mesh = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default());
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[-1.0, -1.0, 0.0], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0]]);
        mesh.insert_attribute(ATTRIBUTE_FX[0], vec![[0.0f32; 4]; 3]);
        let mut desc = shape_desc::<FlashU>("Spell flash", mesh, "shaders/flash.wesl", include_str!("shaders/flash.wesl"), FxBlend::Blend, true);
        desc.depth_bias = 100.0;
        shapes.add(desc)
    });
    let shape = shapes.get_mut(id);
    shape.visible = true;
    // Players' "less flashing" setting reaches these too.
    FlashU { color: flash.color, strength: flash.strength * screen.strength.clamp(0.0, 1.0) }.set(shape);
    flash.strength = damp(flash.strength, 0.0, flash.decay, time.delta_secs());
}
