//! Scene hooks (the reference's vfx/SceneHooks.js): how a spell changes the world around it
//! rather than only drawing in it. There are six: the key light, the grade, the ground's age, a
//! hole in the world, gravity and disruption. A spell borrows one, writes to it every frame and
//! gives it back; the last to borrow drives, and a hook nobody wrote to for a few frames is taken
//! back.
//!
//! ```ignore
//! // new():        self.owner = fx.hooks.owner();
//! // on_spawn():   self.sun = Some(fx.hooks.acquire(Hook::KeyLight, self.owner, fx.floor));
//! //               let owner = self.owner; c.borrow(move |fx| { fx.hooks.reclaim(owner); });
//! // every frame:  fx.hooks.key_light(sun).aim(azimuth, elevation).tint(colour).brightness(4.0).blend(weight);
//! ```
//!
//! The reference's hooks reach into its own stage: its sun, its grading pass, its floor's
//! material, its draw order. A game's stage isn't the pack's to change, so each hook keeps what
//! it shows with things of the pack's own:
//!
//! - **key light, grade**: one screen-wide shape (`hook_stage.wesl`) that reads the picture of
//!   the game's stage and gives it back relit (all but the sky) and regraded. The game's sun
//!   doesn't move, so shadows keep their direction. Shapes that shade by the sun themselves can follow the
//!   borrowed one through [`SceneHooks::key_uniforms`].
//! - **age**: a lit sheet over the floor (`hook_age.wesl`) with the same wear.
//! - **hole**: a solid sphere in the background's colour (`hook_hole.wesl`).
//! - **gravity, disruption**: numbers only, as in the reference: [`SceneHooks::gravity_at`],
//!   [`SceneHooks::disrupt_at`], and `hook_fields.wesl` for shaders.
//!
//! Points given to a hook are in cast space (the floor at 0); the floor's height is the one
//! given to `acquire`.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::platform::collections::HashSet;
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, FxShapes, ShapeId, VfxSystems};

use crate::fx_uniforms;
use crate::math::{lerp, saturate};
use crate::runtime::Spellbook;
use crate::settings::hex;
use crate::uniforms::{Uniforms, shape_desc};
use crate::vfx::hook_fields::{AgeBlock, DisruptBlock, GravityBlock, KeyBlock};
use crate::vfx::quads::acquire_ground_quad;

/// The six hooks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hook {
    KeyLight,
    Grade,
    Age,
    Hole,
    Gravity,
    Disrupt,
}

impl Hook {
    pub const ALL: [Hook; 6] = [Hook::KeyLight, Hook::Grade, Hook::Age, Hook::Hole, Hook::Gravity, Hook::Disrupt];

    /// The reference's name for it.
    pub fn id(self) -> &'static str {
        match self {
            Hook::KeyLight => "keyLight",
            Hook::Grade => "grade",
            Hook::Age => "age",
            Hook::Hole => "hole",
            Hook::Gravity => "gravity",
            Hook::Disrupt => "disrupt",
        }
    }
}

/// Frames a borrowed hook may go without a write before it's taken back.
pub const LEASE_FRAMES: u32 = 8;

// The reference's own stage (its settings.environment and settings.post): what `brightness()`
// and the grade's numbers are measured against, and where the sun stands in a game without one.
const STAGE_SUN_AZIMUTH: f32 = 2.95;
const STAGE_SUN_ELEVATION: f32 = 0.6;
const STAGE_SUN_INTENSITY: f32 = 2.6;
const STAGE_SUN_COLOR: &str = "#e8f3ff";
const STAGE_SATURATION: f32 = 1.08;
const STAGE_TEMPERATURE: f32 = -0.03;
const STAGE_LIFT: f32 = -0.008;
const STAGE_VIGNETTE: f32 = 0.52;
/// How much of a lit floor's light is the sun's (the rest is the sky's, which the key light hook
/// leaves alone): set by comparing Dawnbreak with the reference.
const KEY_SHARE: f32 = 0.6;
/// Metres the aged sheet lies above the floor.
const AGE_LIFT: f32 = 0.02;

/// The direction a sun's light travels, from where the sun stands (the reference's
/// `lightDirection`): azimuth around the stage, elevation above the horizon, in radians.
pub fn light_direction(azimuth: f32, elevation: f32) -> Vec3 {
    let cos_e = elevation.cos();
    Vec3::new(-azimuth.cos() * cos_e, -elevation.sin(), -azimuth.sin() * cos_e).normalize()
}

/// Who borrowed a hook: one per spell instance (the reference passes the ability itself).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct HookOwner(u32);

/// A borrowed hook. Writing through one that was released or taken back does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HookToken {
    hook: Hook,
    slot: usize,
    serial: u32,
}

impl HookToken {
    pub fn hook(&self) -> Hook {
        self.hook
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HookStats {
    pub acquired: u32,
    pub released: u32,
    pub reclaimed: u32,
    pub applies: u32,
}

struct Slot<T> {
    serial: u32,
    owner: HookOwner,
    active: bool,
    driving: bool,
    seen: u32,
    weight: f32,
    floor: f32,
    data: T,
}

impl<T: Default> Default for Slot<T> {
    fn default() -> Self {
        Slot { serial: 0, owner: HookOwner(0), active: false, driving: false, seen: 0, weight: 1.0, floor: 0.0, data: T::default() }
    }
}

/// One hook's borrowers: the last in `stack` drives.
struct Store<T> {
    slots: Vec<Slot<T>>,
    stack: Vec<usize>,
    /// What a stale token writes to.
    spare: Slot<T>,
}

impl<T: Default> Default for Store<T> {
    fn default() -> Self {
        Store { slots: Vec::new(), stack: Vec::new(), spare: Slot::default() }
    }
}

impl<T: Default> Store<T> {
    /// The slot and its serial, and whether it's newly borrowed.
    fn acquire(&mut self, owner: HookOwner, floor: f32, frame: u32) -> (usize, u32, bool) {
        if owner.0 != 0
            && let Some(i) = self.slots.iter().position(|s| s.active && s.owner == owner)
        {
            self.slots[i].seen = frame;
            return (i, self.slots[i].serial, false);
        }
        let i = self.slots.iter().position(|s| !s.active).unwrap_or_else(|| {
            self.slots.push(Slot::default());
            self.slots.len() - 1
        });
        for &other in &self.stack {
            self.slots[other].driving = false;
        }
        let slot = &mut self.slots[i];
        slot.data = T::default();
        slot.weight = 1.0;
        slot.floor = floor;
        slot.owner = owner;
        slot.active = true;
        slot.serial += 1;
        slot.seen = frame;
        slot.driving = true;
        self.stack.push(i);
        (i, slot.serial, true)
    }

    /// Whether it was released.
    fn release(&mut self, i: usize, serial: u32) -> bool {
        let Some(slot) = self.slots.get_mut(i) else { return false };
        if !slot.active || slot.serial != serial {
            return false;
        }
        slot.active = false;
        slot.driving = false;
        slot.owner = HookOwner(0);
        self.stack.retain(|&s| s != i);
        if let Some(&top) = self.stack.last() {
            self.slots[top].driving = true;
        }
        true
    }

    fn slot(&mut self, token: HookToken) -> &mut Slot<T> {
        match self.slots.get_mut(token.slot) {
            Some(slot) if slot.active && slot.serial == token.serial => slot,
            _ => &mut self.spare,
        }
    }

    fn driver(&self) -> Option<&Slot<T>> {
        self.stack.last().map(|&i| &self.slots[i])
    }

    /// The borrowers (slot, serial) from the newest down that match.
    fn matching(&self, keep: impl Fn(&Slot<T>) -> bool) -> Vec<(usize, u32, HookOwner)> {
        self.stack.iter().rev().map(|&i| (i, &self.slots[i])).filter(|(_, s)| keep(s)).map(|(i, s)| (i, s.serial, s.owner)).collect()
    }
}

/// A borrowed hook being written to. Every write also keeps the hook (`hold`).
pub struct Held<'a, T> {
    slot: &'a mut Slot<T>,
    frame: u32,
}

impl<T> Held<'_, T> {
    /// How much of the hook's effect shows, 0 to 1.
    pub fn blend(&mut self, weight: f32) -> &mut Self {
        self.slot.weight = weight;
        self.hold()
    }

    /// Keeps the hook on a frame with nothing to say.
    pub fn hold(&mut self) -> &mut Self {
        if self.slot.active {
            self.slot.seen = self.frame;
        }
        self
    }

    /// Whether the hook is still borrowed.
    pub fn active(&self) -> bool {
        self.slot.active
    }

    /// Whether this borrower is the one the world follows.
    pub fn driving(&self) -> bool {
        self.slot.driving
    }

    pub fn weight(&self) -> f32 {
        self.slot.weight
    }
}

#[derive(Clone, Copy, Debug)]
pub struct KeyLightData {
    pub azimuth: f32,
    pub elevation: f32,
    pub aimed: bool,
    pub color: Vec3,
    pub tinted: bool,
    pub intensity: f32,
    pub lit: bool,
}

impl Default for KeyLightData {
    fn default() -> Self {
        KeyLightData { azimuth: 0.0, elevation: 0.0, aimed: false, color: Vec3::ONE, tinted: false, intensity: 1.0, lit: false }
    }
}

impl Held<'_, KeyLightData> {
    /// Where the sun stands, in radians. Without it the direction is left alone.
    pub fn aim(&mut self, azimuth: f32, elevation: f32) -> &mut Self {
        self.slot.data.azimuth = azimuth;
        self.slot.data.elevation = elevation;
        self.slot.data.aimed = true;
        self.hold()
    }

    /// The sun's colour (linear).
    pub fn tint(&mut self, color: Vec3) -> &mut Self {
        self.slot.data.color = color;
        self.slot.data.tinted = true;
        self.hold()
    }

    /// The sun's strength, where the reference's stage sun is 2.6.
    pub fn brightness(&mut self, intensity: f32) -> &mut Self {
        self.slot.data.intensity = intensity;
        self.slot.data.lit = true;
        self.hold()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GradeData {
    pub saturation: f32,
    pub has_saturation: bool,
    pub temperature: f32,
    pub has_temperature: bool,
    pub lift: f32,
    pub has_lift: bool,
    pub vignette: f32,
    pub has_vignette: bool,
}

impl Default for GradeData {
    fn default() -> Self {
        GradeData { saturation: 1.0, has_saturation: false, temperature: 0.0, has_temperature: false, lift: 0.0, has_lift: false, vignette: 0.0, has_vignette: false }
    }
}

impl Held<'_, GradeData> {
    /// 0 is monochrome; the reference's stage stands at 1.08.
    pub fn saturate(&mut self, value: f32) -> &mut Self {
        self.slot.data.saturation = value;
        self.slot.data.has_saturation = true;
        self.hold()
    }

    /// Above 0 warm, below cool.
    pub fn temper(&mut self, value: f32) -> &mut Self {
        self.slot.data.temperature = value;
        self.slot.data.has_temperature = true;
        self.hold()
    }

    /// The black level: below 0 crushes.
    pub fn raise(&mut self, value: f32) -> &mut Self {
        self.slot.data.lift = value;
        self.slot.data.has_lift = true;
        self.hold()
    }

    /// How much darker the corners are, 0 to 1.
    pub fn darken(&mut self, value: f32) -> &mut Self {
        self.slot.data.vignette = value;
        self.slot.data.has_vignette = true;
        self.hold()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AgeData {
    pub centre: Vec3,
    pub radius: f32,
    pub edge: f32,
    pub amount: f32,
    pub inner: f32,
    pub rust: f32,
    pub dust: f32,
    pub moss: f32,
    pub pit: f32,
    pub bleach: f32,
    pub grain: f32,
    pub rust_color: Vec3,
    pub dust_color: Vec3,
    pub moss_color: Vec3,
}

impl Default for AgeData {
    fn default() -> Self {
        let colors = AgeBlock::default();
        AgeData { centre: Vec3::ZERO, radius: 0.0, edge: 0.35, amount: 0.0, inner: 0.0, rust: 0.0, dust: 0.0, moss: 0.0, pit: 0.0, bleach: 0.0, grain: 1.4, rust_color: colors.rust_color, dust_color: colors.dust_color, moss_color: colors.moss_color }
    }
}

impl Held<'_, AgeData> {
    pub fn at(&mut self, x: f32, y: f32, z: f32) -> &mut Self {
        self.at_point(Vec3::new(x, y, z))
    }

    pub fn at_point(&mut self, point: Vec3) -> &mut Self {
        self.slot.data.centre = point;
        self.hold()
    }

    /// The disc: its radius, its edge's softness (a share of the radius), its strength and the
    /// share of the radius left untouched in the middle.
    pub fn field(&mut self, radius: f32, edge: f32, amount: f32, inner: f32) -> &mut Self {
        self.slot.data.radius = radius;
        self.slot.data.edge = edge;
        self.slot.data.amount = amount;
        self.slot.data.inner = inner;
        self.hold()
    }

    pub fn wear(&mut self, rust: f32, dust: f32, moss: f32, pit: f32, bleach: f32) -> &mut Self {
        self.slot.data.rust = rust;
        self.slot.data.dust = dust;
        self.slot.data.moss = moss;
        self.slot.data.pit = pit;
        self.slot.data.bleach = bleach;
        self.hold()
    }

    /// The patches' size in metres.
    pub fn scale(&mut self, metres: f32) -> &mut Self {
        self.slot.data.grain = metres;
        self.hold()
    }

    pub fn colours(&mut self, rust: Vec3, dust: Vec3, moss: Vec3) -> &mut Self {
        self.slot.data.rust_color = rust;
        self.slot.data.dust_color = dust;
        self.slot.data.moss_color = moss;
        self.hold()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct HoleData {
    pub centre: Vec3,
    pub radius: f32,
    pub squash: f32,
}

impl Default for HoleData {
    fn default() -> Self {
        HoleData { centre: Vec3::ZERO, radius: 0.0, squash: 1.0 }
    }
}

impl Held<'_, HoleData> {
    pub fn at(&mut self, x: f32, y: f32, z: f32) -> &mut Self {
        self.at_point(Vec3::new(x, y, z))
    }

    pub fn at_point(&mut self, point: Vec3) -> &mut Self {
        self.slot.data.centre = point;
        self.hold()
    }

    /// The sphere's radius, and its height as a share of its width.
    pub fn size(&mut self, radius: f32, squash: f32) -> &mut Self {
        self.slot.data.radius = radius;
        self.slot.data.squash = squash;
        self.hold()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GravityData {
    pub centre: Vec3,
    pub radius: f32,
    pub edge: f32,
    pub inside: f32,
    pub outside: f32,
}

impl Default for GravityData {
    fn default() -> Self {
        GravityData { centre: Vec3::ZERO, radius: 0.0, edge: 0.25, inside: 1.0, outside: 1.0 }
    }
}

impl Held<'_, GravityData> {
    pub fn at(&mut self, x: f32, y: f32, z: f32) -> &mut Self {
        self.at_point(Vec3::new(x, y, z))
    }

    pub fn at_point(&mut self, point: Vec3) -> &mut Self {
        self.slot.data.centre = point;
        self.hold()
    }

    /// The well's radius and its edge's softness (the reference's default edge is 0.25).
    pub fn well(&mut self, radius: f32, edge: f32) -> &mut Self {
        self.slot.data.radius = radius;
        self.slot.data.edge = edge;
        self.hold()
    }

    /// Gravity's scale inside the well and outside it (the reference's default outside is 1).
    pub fn scale(&mut self, inside: f32, outside: f32) -> &mut Self {
        self.slot.data.inside = inside;
        self.slot.data.outside = outside;
        self.hold()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DisruptData {
    pub centre: Vec3,
    pub radius: f32,
    pub edge: f32,
    pub drain: f32,
    pub fracture: f32,
    pub dim: f32,
    pub grain: f32,
}

impl Default for DisruptData {
    fn default() -> Self {
        DisruptData { centre: Vec3::ZERO, radius: 0.0, edge: 0.35, drain: 0.0, fracture: 0.0, dim: 0.0, grain: 6.0 }
    }
}

impl Held<'_, DisruptData> {
    pub fn at(&mut self, x: f32, y: f32, z: f32) -> &mut Self {
        self.at_point(Vec3::new(x, y, z))
    }

    pub fn at_point(&mut self, point: Vec3) -> &mut Self {
        self.slot.data.centre = point;
        self.hold()
    }

    /// The region's radius and its edge's softness (the reference's default edge is 0.35).
    pub fn region(&mut self, radius: f32, edge: f32) -> &mut Self {
        self.slot.data.radius = radius;
        self.slot.data.edge = edge;
        self.hold()
    }

    /// How much colour is drained, how much breaks into shards and how much is dimmed, 0 to 1.
    pub fn power(&mut self, drain: f32, fracture: f32, dim: f32) -> &mut Self {
        self.slot.data.drain = drain;
        self.slot.data.fracture = fracture;
        self.slot.data.dim = dim;
        self.hold()
    }

    /// A shard's size in pixels.
    pub fn shard_size(&mut self, pixels: f32) -> &mut Self {
        self.slot.data.grain = pixels;
        self.hold()
    }
}

/// What the screen-wide stage shape does to the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stage {
    key_gain: Vec3,
    /// What saturation is multiplied by, what's added to temperature and to lift.
    grade: Vec3,
    /// The vignette before and now.
    vignette: Vec2,
}

impl Stage {
    const KEY: Vec3 = Vec3::ONE;
    const GRADE: Vec3 = Vec3::new(1.0, 0.0, 0.0);
    const VIGNETTE: Vec2 = Vec2::new(STAGE_VIGNETTE, STAGE_VIGNETTE);

    fn untouched(&self) -> bool {
        self.key_gain.abs_diff_eq(Stage::KEY, 1e-4) && self.grade.abs_diff_eq(Stage::GRADE, 1e-4) && (self.vignette.x - self.vignette.y).abs() < 1e-4
    }
}

fx_uniforms! {
    struct StageU {
        key_gain: Vec3,
        grade: Vec4,
        vignette: Vec2,
        sky: f32,
    }
}

fx_uniforms! {
    struct HoleU {
        color: Vec3,
    }
}

fx_uniforms! {
    struct AgeU {
        field: Vec4,
        form: Vec4,
        wear: Vec4,
        bleach: f32,
        grain: f32,
        lift: f32,
        rust_color: Vec3,
        dust_color: Vec3,
        moss_color: Vec3,
    }
}

/// The ledger of borrowed hooks, and what they publish. One per spellbook: `fx.hooks`.
pub struct SceneHooks {
    key: Store<KeyLightData>,
    grade: Store<GradeData>,
    age: Store<AgeData>,
    hole: Store<HoleData>,
    gravity: Store<GravityData>,
    disrupt: Store<DisruptData>,
    held: u32,
    frame: u32,
    owners: u32,
    warned: HashSet<(Hook, HookOwner)>,
    pub stats: HookStats,
    key_block: KeyBlock,
    age_block: AgeBlock,
    gravity_block: GravityBlock,
    disrupt_block: DisruptBlock,
    stage: Stage,
    /// The hole's centre in the world and its radii, while there is one.
    hole_ball: Option<(Vec3, Vec3)>,
    /// The direction the game's own sun's light travels.
    sun_travel: Vec3,
    /// What shows through a hole: the game's background colour.
    pub hole_color: Vec3,
    /// Metres from the camera at which a pixel is the sky (which the key light doesn't light).
    sky_z: f32,
    stage_shape: Option<ShapeId>,
    hole_shape: Option<ShapeId>,
    age_shape: Option<ShapeId>,
}

impl Default for SceneHooks {
    fn default() -> Self {
        SceneHooks {
            key: Store::default(),
            grade: Store::default(),
            age: Store::default(),
            hole: Store::default(),
            gravity: Store::default(),
            disrupt: Store::default(),
            held: 0,
            frame: 0,
            owners: 0,
            warned: HashSet::default(),
            stats: HookStats::default(),
            key_block: KeyBlock::default(),
            age_block: AgeBlock::default(),
            gravity_block: GravityBlock::default(),
            disrupt_block: DisruptBlock::default(),
            stage: Stage { key_gain: Stage::KEY, grade: Stage::GRADE, vignette: Stage::VIGNETTE },
            hole_ball: None,
            sun_travel: light_direction(STAGE_SUN_AZIMUTH, STAGE_SUN_ELEVATION),
            hole_color: Vec3::ZERO,
            sky_z: 5.0e5,
            stage_shape: None,
            hole_shape: None,
            age_shape: None,
        }
    }
}

// Runs `$body` for each hook with its store.
macro_rules! each_store {
    ($self:ident, $hook:ident, $store:ident, $body:block) => {{
        {
            let $hook = Hook::KeyLight;
            let $store = &mut $self.key;
            $body
        }
        {
            let $hook = Hook::Grade;
            let $store = &mut $self.grade;
            $body
        }
        {
            let $hook = Hook::Age;
            let $store = &mut $self.age;
            $body
        }
        {
            let $hook = Hook::Hole;
            let $store = &mut $self.hole;
            $body
        }
        {
            let $hook = Hook::Gravity;
            let $store = &mut $self.gravity;
            $body
        }
        {
            let $hook = Hook::Disrupt;
            let $store = &mut $self.disrupt;
            $body
        }
    }};
}

impl SceneHooks {
    /// A new borrower's name: a spell takes one in `new` and borrows under it.
    pub fn owner(&mut self) -> HookOwner {
        self.owners += 1;
        HookOwner(self.owners)
    }

    /// The reference lists a material's hook numbers for its editor here; there is nothing to do.
    pub fn observe<T>(&self, material: T) -> T {
        material
    }

    /// Borrows a hook for `owner`, whose cast stands on a floor at `floor` (`fx.floor`). The
    /// newest borrower drives; borrowing again while still holding gives the same token back.
    pub fn acquire(&mut self, hook: Hook, owner: HookOwner, floor: f32) -> HookToken {
        let frame = self.frame;
        let (slot, serial, new, first) = match hook {
            Hook::KeyLight => {
                let first = self.key.stack.is_empty();
                let (i, s, n) = self.key.acquire(owner, floor, frame);
                (i, s, n, first)
            }
            Hook::Grade => {
                let first = self.grade.stack.is_empty();
                let (i, s, n) = self.grade.acquire(owner, floor, frame);
                (i, s, n, first)
            }
            Hook::Age => {
                let first = self.age.stack.is_empty();
                let (i, s, n) = self.age.acquire(owner, floor, frame);
                (i, s, n, first)
            }
            Hook::Hole => {
                let first = self.hole.stack.is_empty();
                let (i, s, n) = self.hole.acquire(owner, floor, frame);
                (i, s, n, first)
            }
            Hook::Gravity => {
                let first = self.gravity.stack.is_empty();
                let (i, s, n) = self.gravity.acquire(owner, floor, frame);
                (i, s, n, first)
            }
            Hook::Disrupt => {
                let first = self.disrupt.stack.is_empty();
                let (i, s, n) = self.disrupt.acquire(owner, floor, frame);
                (i, s, n, first)
            }
        };
        if new {
            if first {
                self.held += 1;
            }
            self.stats.acquired += 1;
        }
        HookToken { hook, slot, serial }
    }

    pub fn key_light(&mut self, token: HookToken) -> Held<'_, KeyLightData> {
        Held { slot: self.key.slot(token), frame: self.frame }
    }

    pub fn grade(&mut self, token: HookToken) -> Held<'_, GradeData> {
        Held { slot: self.grade.slot(token), frame: self.frame }
    }

    pub fn age(&mut self, token: HookToken) -> Held<'_, AgeData> {
        Held { slot: self.age.slot(token), frame: self.frame }
    }

    pub fn hole(&mut self, token: HookToken) -> Held<'_, HoleData> {
        Held { slot: self.hole.slot(token), frame: self.frame }
    }

    pub fn gravity(&mut self, token: HookToken) -> Held<'_, GravityData> {
        Held { slot: self.gravity.slot(token), frame: self.frame }
    }

    pub fn disrupt(&mut self, token: HookToken) -> Held<'_, DisruptData> {
        Held { slot: self.disrupt.slot(token), frame: self.frame }
    }

    pub fn is_held(&self, hook: Hook) -> bool {
        match hook {
            Hook::KeyLight => !self.key.stack.is_empty(),
            Hook::Grade => !self.grade.stack.is_empty(),
            Hook::Age => !self.age.stack.is_empty(),
            Hook::Hole => !self.hole.stack.is_empty(),
            Hook::Gravity => !self.gravity.stack.is_empty(),
            Hook::Disrupt => !self.disrupt.stack.is_empty(),
        }
    }

    /// How many hooks are borrowed.
    pub fn held_count(&self) -> u32 {
        self.held
    }

    /// Whether a token is still borrowed and the one the world follows.
    pub fn driving(&self, token: HookToken) -> bool {
        fn of<T>(store: &Store<T>, token: HookToken) -> bool {
            store.slots.get(token.slot).is_some_and(|s| s.active && s.serial == token.serial && s.driving)
        }
        match token.hook {
            Hook::KeyLight => of(&self.key, token),
            Hook::Grade => of(&self.grade, token),
            Hook::Age => of(&self.age, token),
            Hook::Hole => of(&self.hole, token),
            Hook::Gravity => of(&self.gravity, token),
            Hook::Disrupt => of(&self.disrupt, token),
        }
    }

    /// Gives a hook back. A token already given back does nothing.
    pub fn release(&mut self, token: HookToken) -> bool {
        let released = match token.hook {
            Hook::KeyLight => self.key.release(token.slot, token.serial),
            Hook::Grade => self.grade.release(token.slot, token.serial),
            Hook::Age => self.age.release(token.slot, token.serial),
            Hook::Hole => self.hole.release(token.slot, token.serial),
            Hook::Gravity => self.gravity.release(token.slot, token.serial),
            Hook::Disrupt => self.disrupt.release(token.slot, token.serial),
        };
        if released {
            self.released(token.hook);
        }
        released
    }

    fn released(&mut self, hook: Hook) {
        self.stats.released += 1;
        if !self.is_held(hook) {
            self.held = self.held.saturating_sub(1);
            self.restore(hook);
        }
    }

    /// Gives back everything `owner` holds; how many hooks that was.
    pub fn reclaim(&mut self, owner: HookOwner) -> usize {
        let mut gone = Vec::new();
        each_store!(self, hook, store, {
            for (i, serial, _) in store.matching(|s| s.owner == owner) {
                if store.release(i, serial) {
                    gone.push(hook);
                }
            }
        });
        for &hook in &gone {
            self.released(hook);
        }
        gone.len()
    }

    pub fn release_all(&mut self) -> &mut Self {
        let mut gone = Vec::new();
        each_store!(self, hook, store, {
            for (i, serial, _) in store.matching(|_| true) {
                if store.release(i, serial) {
                    gone.push(hook);
                }
            }
        });
        for &hook in &gone {
            self.released(hook);
        }
        self
    }

    // A hook nobody holds goes back to leaving the world alone.
    fn restore(&mut self, hook: Hook) {
        match hook {
            Hook::KeyLight => {
                self.key_block.neutralise();
                self.stage.key_gain = Stage::KEY;
            }
            Hook::Grade => {
                self.stage.grade = Stage::GRADE;
                self.stage.vignette = Stage::VIGNETTE;
            }
            Hook::Age => self.age_block.neutralise(),
            Hook::Hole => self.hole_ball = None,
            Hook::Gravity => self.gravity_block.neutralise(),
            Hook::Disrupt => self.disrupt_block.neutralise(),
        }
    }

    /// Works out what every held hook's driver asks for. The spellbook runs it once a frame,
    /// after the casts; a spell that reads `gravity_at`, `disrupt_at` or `age_at` straight after
    /// writing may run it too.
    pub fn apply(&mut self) {
        if self.held == 0 {
            return;
        }
        self.frame += 1;
        self.stats.applies += 1;
        self.sweep();
        if self.held == 0 {
            return;
        }
        self.apply_key_light();
        self.apply_grade();
        self.apply_age();
        self.apply_hole();
        self.apply_gravity();
        self.apply_disrupt();
    }

    // Takes back hooks nobody wrote to for a while.
    fn sweep(&mut self) {
        let frame = self.frame;
        let mut gone = Vec::new();
        each_store!(self, hook, store, {
            for (i, serial, owner) in store.matching(|s| frame - s.seen > LEASE_FRAMES) {
                if store.release(i, serial) {
                    gone.push((hook, owner));
                }
            }
        });
        for (hook, owner) in gone {
            if self.warned.insert((hook, owner)) {
                warn!("Scene hooks: took '{}' back from borrower {}: no write for {LEASE_FRAMES} frames. Call hold() on a frame with nothing to say, or release when done.", hook.id(), owner.0);
            }
            self.released(hook);
            self.stats.reclaimed += 1;
        }
    }

    fn apply_key_light(&mut self) {
        let Some(slot) = self.key.driver() else { return };
        let (token, w) = (slot.data, saturate(slot.weight));
        let base = self.sun_travel;
        let mut out = base;
        if token.aimed {
            let want = light_direction(token.azimuth, token.elevation);
            out = base.lerp(want, w);
            if out.length_squared() < 1e-8 {
                out = want;
            }
            out = out.normalize();
        }
        self.key_block.dir = (-out).extend(if token.aimed { 1.0 } else { 0.0 });

        let mut gain = Vec3::ONE;
        if token.tinted {
            let stage = hex(STAGE_SUN_COLOR).unwrap_or(Vec3::ONE);
            gain *= stage.lerp(token.color, w) / stage;
        }
        if token.lit {
            gain *= lerp(STAGE_SUN_INTENSITY, token.intensity, w) / STAGE_SUN_INTENSITY;
        }
        self.key_block.color = gain.extend(1.0);
        // A floor takes less light from a lower sun.
        let facing = if token.aimed { (-out.y).max(0.0) / (-base.y).max(0.05) } else { 1.0 };
        self.stage.key_gain = Vec3::ONE + KEY_SHARE * (gain * facing - Vec3::ONE);
    }

    fn apply_grade(&mut self) {
        let Some(slot) = self.grade.driver() else { return };
        let (token, w) = (slot.data, saturate(slot.weight));
        let mut grade = Stage::GRADE;
        let mut vignette = Stage::VIGNETTE;
        if token.has_saturation {
            grade.x = lerp(STAGE_SATURATION, token.saturation, w) / STAGE_SATURATION;
        }
        if token.has_temperature {
            grade.y = lerp(STAGE_TEMPERATURE, token.temperature, w) - STAGE_TEMPERATURE;
        }
        if token.has_lift {
            grade.z = lerp(STAGE_LIFT, token.lift, w) - STAGE_LIFT;
        }
        if token.has_vignette {
            vignette.y = lerp(STAGE_VIGNETTE, token.vignette, w);
        }
        self.stage.grade = grade;
        self.stage.vignette = vignette;
    }

    fn apply_age(&mut self) {
        let Some(slot) = self.age.driver() else { return };
        let (token, w, floor) = (slot.data, saturate(slot.weight), slot.floor);
        let block = &mut self.age_block;
        block.field = Vec4::new(token.centre.x, token.centre.y + floor, token.centre.z, token.radius.max(0.0));
        block.shape = Vec4::new(token.edge.clamp(0.001, 1.0), saturate(token.amount) * w, token.inner.clamp(0.0, 0.999), 0.0);
        block.mix = Vec4::new(saturate(token.rust), saturate(token.dust), saturate(token.moss), saturate(token.pit));
        block.bleach = saturate(token.bleach);
        block.grain = token.grain.max(0.05);
        block.rust_color = token.rust_color;
        block.dust_color = token.dust_color;
        block.moss_color = token.moss_color;
    }

    fn apply_hole(&mut self) {
        let Some(slot) = self.hole.driver() else { return };
        let (token, floor) = (slot.data, slot.floor);
        let r = token.radius.max(0.0) * saturate(slot.weight);
        self.hole_ball = (r > 1e-4).then(|| (token.centre + Vec3::Y * floor, Vec3::new(r, r * token.squash.max(0.01), r)));
    }

    fn apply_gravity(&mut self) {
        let Some(slot) = self.gravity.driver() else { return };
        let (token, w, floor) = (slot.data, saturate(slot.weight), slot.floor);
        self.gravity_block.well = Vec4::new(token.centre.x, token.centre.y + floor, token.centre.z, token.radius.max(0.0));
        self.gravity_block.mix = Vec4::new(lerp(token.outside, token.inside, w), token.outside, token.edge.clamp(0.001, 1.0), 0.0);
    }

    fn apply_disrupt(&mut self) {
        let Some(slot) = self.disrupt.driver() else { return };
        let (token, w, floor) = (slot.data, saturate(slot.weight), slot.floor);
        self.disrupt_block.region = Vec4::new(token.centre.x, token.centre.y + floor, token.centre.z, token.radius.max(0.0));
        self.disrupt_block.power = Vec4::new(saturate(token.drain) * w, saturate(token.fracture) * w, saturate(token.dim) * w, token.edge.clamp(0.001, 1.0));
        self.disrupt_block.shard.x = token.grain.max(1.0);
    }

    /// Gravity's scale at a point: 1 outside every well. `p` is in cast space, on a floor at
    /// `floor` (`fx.floor`).
    pub fn gravity_at(&self, p: Vec3, floor: f32) -> f32 {
        self.gravity_block.at(p + Vec3::Y * floor)
    }

    /// 0..1: how far inside the disrupted region a point is. `p` is in cast space, on a floor at
    /// `floor` (`fx.floor`).
    pub fn disrupt_at(&self, p: Vec3, floor: f32) -> f32 {
        self.disrupt_block.at(p + Vec3::Y * floor)
    }

    /// 0..1: how aged the ground is at (x, z).
    pub fn age_at(&self, x: f32, z: f32) -> f32 {
        self.age_block.at(x, z)
    }

    /// A shape's `disrupt_region`, `disrupt_power` and `disrupt_shard`.
    pub fn disrupt_uniforms(&self) -> (Vec4, Vec4, Vec4) {
        (self.disrupt_block.region, self.disrupt_block.power, self.disrupt_block.shard)
    }

    /// A shape's `gravity_well` and `gravity_mix`.
    pub fn gravity_uniforms(&self) -> (Vec4, Vec4) {
        (self.gravity_block.well, self.gravity_block.mix)
    }

    /// A shape's `key_dir` and `key_color`: the borrowed sun, for shaders that shade by the sun
    /// themselves (`key_light_dir` and `key_light_color` in hook_fields.wesl).
    pub fn key_uniforms(&self) -> (Vec4, Vec4) {
        (self.key_block.dir, self.key_block.color)
    }

    /// A shape's `grade_mix` and `grade_vignette`: the grade hook, for shapes drawn after the
    /// stage that grade their own colours (`grade_light` and `grade_picture` in
    /// hook_fields.wesl), as the reference's grading pass grades every effect.
    pub fn grade_uniforms(&self) -> (Vec4, Vec4) {
        let held = !self.stage.grade.abs_diff_eq(Stage::GRADE, 1e-4) || (self.stage.vignette.x - self.stage.vignette.y).abs() >= 1e-4;
        (self.stage.grade.extend(if held { 1.0 } else { 0.0 }), self.stage.vignette.extend(0.0).extend(0.0))
    }

    /// The direction the game's own sun's light travels (the reference's
    /// `lightDirection(sunAzimuth, sunElevation)` of its stage): where the key light blends from.
    pub fn sun_direction(&self) -> Vec3 {
        self.sun_travel
    }

    /// Who holds what, newest last.
    pub fn describe(&mut self) -> String {
        let mut parts = Vec::new();
        each_store!(self, hook, store, {
            if !store.stack.is_empty() {
                let names: Vec<String> = store.stack.iter().map(|&i| store.slots[i].owner.0.to_string()).collect();
                parts.push(format!("{}[{}]", hook.id(), names.join(" < ")));
            }
        });
        if parts.is_empty() { "nothing held".into() } else { parts.join(" ") }
    }

    // Shows what the hooks ask for with the pack's own shapes.
    fn draw(&mut self, shapes: &mut FxShapes) {
        // The stage's wash: before every other effect, over the opaque scene.
        if self.stage.untouched() {
            if let Some(id) = self.stage_shape {
                shapes.get_mut(id).visible = false;
            }
        } else {
            let id = *self.stage_shape.get_or_insert_with(|| {
                let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
                mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[-1.0, -1.0, 0.0], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0]]);
                mesh.insert_attribute(ATTRIBUTE_FX[0], vec![[0.0f32; 4]; 3]);
                let mut desc = shape_desc::<StageU>("Scene hooks stage", mesh, "vfx/hook_stage.wesl", include_str!("hook_stage.wesl"), FxBlend::Refract, true);
                desc.depth_bias = -100.0;
                desc.reads_depth = true;
                shapes.add(desc)
            });
            let shape = shapes.get_mut(id);
            shape.visible = true;
            StageU { key_gain: self.stage.key_gain.max(Vec3::ZERO), grade: self.stage.grade.extend(0.0), vignette: self.stage.vignette, sky: self.sky_z }.set(shape);
        }

        match self.hole_ball {
            None => {
                if let Some(id) = self.hole_shape {
                    shapes.get_mut(id).visible = false;
                }
            }
            Some((centre, radii)) => {
                let id = *self.hole_shape.get_or_insert_with(|| {
                    let mesh = Sphere::new(1.0).mesh().uv(32, 16);
                    shapes.add(shape_desc::<HoleU>("Scene hooks hole", mesh, "vfx/hook_hole.wesl", include_str!("hook_hole.wesl"), FxBlend::Opaque, false))
                });
                let shape = shapes.get_mut(id);
                shape.visible = true;
                shape.transform = Transform::from_translation(centre).with_scale(radii);
                HoleU { color: self.hole_color }.set(shape);
            }
        }

        let age = self.age_block;
        if age.field.w <= 0.0 || age.shape.y <= 0.0 {
            if let Some(id) = self.age_shape {
                shapes.get_mut(id).visible = false;
            }
        } else {
            let id = *self.age_shape.get_or_insert_with(|| shapes.add(shape_desc::<AgeU>("Scene hooks aged ground", acquire_ground_quad(), "vfx/hook_age.wesl", include_str!("hook_age.wesl"), FxBlend::Blend, true)));
            let shape = shapes.get_mut(id);
            shape.visible = true;
            AgeU { field: age.field, form: age.shape, wear: age.mix, bleach: age.bleach, grain: age.grain, lift: AGE_LIFT, rust_color: age.rust_color, dust_color: age.dust_color, moss_color: age.moss_color }.set(shape);
        }
    }
}

/// Once a frame, after the casts: reads the game's sun and background, works the hooks out and
/// draws them.
pub fn draw_hooks(mut book: ResMut<Spellbook>, mut shapes: ResMut<FxShapes>, suns: Query<&GlobalTransform, With<DirectionalLight>>, cameras: Query<&Projection, With<Camera3d>>, clear: Option<Res<ClearColor>>) {
    let hooks = &mut book.hooks;
    // Read even with no hook held: spells hang things off the sun (`sun_direction`).
    if let Some(sun) = suns.iter().next() {
        hooks.sun_travel = sun.forward().as_vec3();
    }
    if hooks.held == 0 && hooks.stage_shape.is_none() && hooks.hole_shape.is_none() && hooks.age_shape.is_none() {
        return;
    }
    // An empty pixel's depth reads as the camera's near distance times ten million.
    if let Some(Projection::Perspective(lens)) = cameras.iter().next() {
        hooks.sky_z = lens.near * 5.0e6;
    }
    if let Some(clear) = clear {
        let c = clear.0.to_linear();
        hooks.hole_color = Vec3::new(c.red, c.green, c.blue);
    }
    hooks.apply();
    hooks.draw(&mut shapes);
}

pub fn plugin(app: &mut App) {
    app.add_systems(Update, draw_hooks.in_set(VfxSystems::Simulate));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_borrower_drives_and_gives_way_when_it_leaves() {
        let mut hooks = SceneHooks::default();
        let (a, b) = (hooks.owner(), hooks.owner());
        let first = hooks.acquire(Hook::Gravity, a, 0.0);
        let second = hooks.acquire(Hook::Gravity, b, 0.0);
        assert_eq!(hooks.held_count(), 1);
        assert!(hooks.driving(second) && !hooks.driving(first));
        // Borrowing again while holding gives the same token.
        assert_eq!(hooks.acquire(Hook::Gravity, a, 0.0), first);
        assert_eq!(hooks.reclaim(b), 1);
        assert!(hooks.driving(first));
        assert!(hooks.release(first));
        assert!(!hooks.release(first));
        assert_eq!(hooks.held_count(), 0);
    }

    #[test]
    fn a_well_scales_gravity_inside_it_and_lets_go_when_released() {
        let mut hooks = SceneHooks::default();
        let owner = hooks.owner();
        let token = hooks.acquire(Hook::Gravity, owner, 2.0);
        hooks.gravity(token).at(0.0, 1.0, 0.0).well(4.0, 0.25).scale(0.2, 1.0);
        hooks.apply();
        assert!((hooks.gravity_at(Vec3::new(0.0, 1.0, 0.0), 2.0) - 0.2).abs() < 1e-5);
        assert!((hooks.gravity_at(Vec3::new(5.0, 1.0, 0.0), 2.0) - 1.0).abs() < 1e-5);
        // The well stands on its cast's floor.
        assert!((hooks.gravity_at(Vec3::new(0.0, 1.0, 0.0), 9.0) - 1.0).abs() < 1e-5);
        hooks.release(token);
        assert_eq!(hooks.gravity_at(Vec3::new(0.0, 1.0, 0.0), 2.0), 1.0);
        // Writing through a token that was given back does nothing.
        hooks.gravity(token).scale(0.0, 0.0);
        hooks.apply();
        assert_eq!(hooks.gravity_at(Vec3::new(0.0, 1.0, 0.0), 2.0), 1.0);
    }

    #[test]
    fn a_hook_nobody_writes_to_is_taken_back() {
        let mut hooks = SceneHooks::default();
        let owner = hooks.owner();
        let token = hooks.acquire(Hook::Disrupt, owner, 0.0);
        hooks.disrupt(token).region(3.0, 0.35).power(1.0, 0.5, 0.2);
        hooks.apply();
        assert!((hooks.disrupt_at(Vec3::ZERO, 0.0) - 1.0).abs() < 1e-5);
        // The write was on frame 0: it's kept through frame LEASE_FRAMES.
        for _ in 1..LEASE_FRAMES {
            hooks.apply();
        }
        assert!(hooks.is_held(Hook::Disrupt));
        hooks.apply();
        assert!(!hooks.is_held(Hook::Disrupt));
        assert_eq!(hooks.disrupt_at(Vec3::ZERO, 0.0), 0.0);
        assert_eq!(hooks.stats.reclaimed, 1);
    }

    #[test]
    fn a_key_light_at_no_weight_leaves_the_stage_alone() {
        let mut hooks = SceneHooks::default();
        let owner = hooks.owner();
        let token = hooks.acquire(Hook::KeyLight, owner, 0.0);
        hooks.key_light(token).aim(2.15, 0.09).tint(Vec3::new(1.0, 0.5, 0.2)).brightness(1.5).blend(0.0);
        hooks.apply();
        assert!(hooks.stage.untouched());
        hooks.key_light(token).blend(1.0);
        hooks.apply();
        assert!(!hooks.stage.untouched());
        assert!(hooks.key_block.dir.truncate().abs_diff_eq(-light_direction(2.15, 0.09), 1e-5));
        hooks.release(token);
        assert!(hooks.stage.untouched());
    }
}
