//! Casting: a [`Cast`] travels a line on the floor from the caster towards where it's aimed
//! (travel), strikes at the far end (impact) and fades. This is the reference's `Ability` base
//! class and `AbilityManager`: the travelling front, the phases, the cast's light, and pooled
//! spell instances that are built once and reused.
//!
//! **Cast space.** A spell's code and shaders work with the floor at height 0, as the reference
//! does. The runner gives each of the cast's shapes the real floor's height (`FxShape::floor`, the
//! height of [`Cast::from`]), and the shared systems (particles, decals, bursts, lights) add it
//! when a spell hands them a position.

use std::collections::BTreeMap;
use std::ops::Range;

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext};
use bevy::platform::collections::HashSet;
use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxShapes, ShapeId};

use crate::effects::bursts::Bursts;
use crate::effects::decals::Decals;
use crate::effects::fissures::Fissures;
use crate::list::SPELLS;
use crate::particles::{Emit, ParticleId, Particles};
use crate::settings::{SpellSettings, SpellbookSettings};
use crate::systems::{Flash, Lights, Shaker};
use crate::vfx::scene_hooks::SceneHooks;
use crate::vfx::time_control::TimeField;

/// Casts a spell along the floor.
///
/// In a scene file: `Cast { spell: "ice", from: Vec3 { x: 0.0, y: 0.0, z: 0.0 }, to: Vec3 { x: 0.0, y: 0.0, z: -8.0 } }`.
#[derive(Component, Reflect, Debug, Clone, PartialEq)]
#[reflect(Component, Default)]
#[require(CastState)]
pub struct Cast {
    /// The spell's id (its file's name): `ice`.
    pub spell: String,
    /// Where the caster stands, on the floor: the cast's floor is at this height.
    pub from: Vec3,
    /// Where it's aimed. A line cast runs from `from` to here; an area cast lands here.
    pub to: Vec3,
    /// Its randomness (0: from the game's random numbers). The same seed gives the same cast.
    pub seed: u32,
}

impl Default for Cast {
    fn default() -> Self {
        Cast { spell: "ice".into(), from: Vec3::ZERO, to: Vec3::new(0.0, 0.0, -8.0), seed: 0 }
    }
}

#[derive(Reflect, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CastPhase {
    /// Waiting for the spell's file.
    #[default]
    Loading,
    /// Its front is on the way.
    Travel,
    Impact,
    Fade,
    Done,
}

/// Where a cast is (it sets this). The cast's entity is removed when it's done.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct CastState {
    pub phase: CastPhase,
    /// Seconds since it started.
    pub age: f32,
    /// How far its front has come, 0 to 1.
    pub u: f32,
    /// Where its front is, in the world.
    pub pos: Vec3,
    pub seed: u32,
    /// What it's drawing now (crystals, feathers, filaments), for tools.
    pub instances: usize,
    pub error: Option<String>,
}

/// A spell's file: `<id>.spell.toml`.
#[derive(Asset, TypePath, Debug, Clone, Default)]
pub struct SpellFile {
    pub id: String,
    pub name: String,
    pub school: String,
    /// `line` or `zone`.
    pub cast: String,
    pub accent: String,
    pub blurb: String,
    pub settings: toml::Table,
}

#[derive(Default, TypePath)]
pub struct SpellLoader;

impl AssetLoader for SpellLoader {
    type Asset = SpellFile;
    type Settings = ();
    type Error = BevyError;

    async fn load(&self, reader: &mut dyn Reader, _: &(), _: &mut LoadContext<'_>) -> Result<SpellFile, BevyError> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let table: toml::Table = std::str::from_utf8(&bytes)?.parse()?;
        let text = |k: &str| table.get(k).and_then(|v| v.as_str()).unwrap_or_default().to_string();
        Ok(SpellFile { id: text("id"), name: text("name"), school: text("school"), cast: text("cast"), accent: text("accent"), blurb: text("blurb"), settings: table.get("settings").and_then(|v| v.as_table()).cloned().unwrap_or_default() })
    }

    fn extensions(&self) -> &[&str] {
        &["spell.toml"]
    }
}

/// What a game needs to aim a spell and pace it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpellInfo {
    pub id: String,
    pub name: String,
    pub school: String,
    /// An area cast (aimed with a circle) or a line cast (aimed with an arrow).
    pub zone: bool,
    /// The furthest and nearest it's meant to be aimed, in metres.
    pub range: f32,
    pub min_range: f32,
    /// An area cast's radius.
    pub zone_radius: f32,
    /// Seconds between casts.
    pub cooldown: f32,
    pub blurb: String,
}

/// One cast as its spell sees it, in cast space (the reference's `Ability` fields).
pub struct CastCtx {
    /// Where the cast came from, on the floor (height 0).
    pub origin: Vec3,
    /// Its heading, flat and of length 1.
    pub direction: Vec3,
    /// To its side: `direction × up`.
    pub side: Vec3,
    /// How far it reaches, in metres.
    pub length: f32,
    /// Metres its front has travelled.
    pub front: f32,
    /// The front as a share of `length`, 0 to 1.
    pub u: f32,
    /// Where the front is (and where the cast's light is put: spells move it).
    pub position: Vec3,
    pub age: f32,
    pub impact_time: f32,
    pub fade_time: f32,
    pub phase: CastPhase,
    /// A burst of light on top of the cast's own (impacts add to it); it decays by itself.
    pub light_boost: f32,
    pub seed: u32,
    /// The real floor's height (cast space has it at 0).
    pub floor: f32,
    pub(crate) light: Option<usize>,
    pub(crate) rng: u32,
    /// Things to give back when the cast ends however it ends (`borrow`).
    pub(crate) borrowed: Vec<Box<dyn FnOnce(&mut Fx) + Send + Sync>>,
}

impl CastCtx {
    /// A point on the cast's line: `s` is 0 to 1 along it.
    pub fn point_at(&self, s: f32) -> Vec3 {
        self.origin + self.direction * (s * self.length)
    }

    pub fn is_active(&self) -> bool {
        !matches!(self.phase, CastPhase::Loading | CastPhase::Done)
    }

    /// Moves the front on at `speed` metres a second, eased off a standstill; true on the frame it
    /// reaches the end.
    pub fn advance(&mut self, speed: f32, dt: f32) -> bool {
        let ease = out_quad(saturate(self.age / 0.08));
        self.front += speed * ease * dt;
        let before = self.u;
        self.u = saturate(self.front / self.length);
        self.position = self.point_at(self.u);
        self.u >= 1.0 && before < 1.0
    }

    /// Something to do when the cast ends, however it ends (finishing, being cleared, being
    /// retired for a newer cast): give back a scene hook or a time region here.
    pub fn borrow(&mut self, give_back: impl FnOnce(&mut Fx) + Send + Sync + 'static) {
        self.borrowed.push(Box::new(give_back));
    }
}

/// A spell: what it builds once, and what it does through a cast. One value is one pooled
/// instance (the reference's `Ability` subclass); it's reused by later casts, so `on_spawn`
/// resets everything a cast changes.
pub trait Ability: Send + Sync + Sized + 'static {
    type Settings: SpellSettings;

    /// Builds its shapes and particle systems (the reference's `createShaders` and
    /// `createParticles`). Nothing is built during a cast.
    fn new(fx: &mut Fx) -> Self;

    /// At the start of every cast.
    fn on_spawn(&mut self, _s: &Self::Settings, _c: &mut CastCtx, _fx: &mut Fx) {}

    /// Every frame while the front travels.
    fn on_travel(&mut self, _s: &Self::Settings, _c: &mut CastCtx, _fx: &mut Fx, _dt: f32) {}

    /// Once, when the front reaches the end.
    fn on_impact(&mut self, _s: &Self::Settings, _c: &mut CastCtx, _fx: &mut Fx) {}

    /// Every frame after the impact: `t` runs 0 to 1 through the impact phase, then 1 to 2
    /// through the fade.
    fn on_fade(&mut self, _s: &Self::Settings, _c: &mut CastCtx, _fx: &mut Fx, _dt: f32, _t: f32) {}

    /// When the cast ends, however it ends: hide everything.
    fn on_destroy(&mut self, _s: &Self::Settings, _c: &mut CastCtx, _fx: &mut Fx) {}

    fn impact_duration(&self, _s: &Self::Settings, _g: &SpellbookSettings) -> f32 {
        1.1
    }

    fn fade_duration(&self, _s: &Self::Settings, _g: &SpellbookSettings) -> f32 {
        1.2
    }

    /// The cast's light this frame, as a factor (a slow shimmer unless the spell gutters).
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        0.9 + 0.1 * (c.age * 9.3).sin() * (c.age * 3.7).sin()
    }

    /// Moves the front; true on the frame it arrives. A spell with a wind-up holds it here.
    fn advance(&mut self, s: &Self::Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) -> bool {
        c.advance(s.speed() * fx.g.speed, dt)
    }

    /// What it's drawing now, for tools.
    fn instance_count(&self) -> usize {
        0
    }
}

/// Everything a spell can use in a frame.
pub struct Fx<'a> {
    /// Meshes drawn with the spell's own shaders.
    pub shapes: &'a mut FxShapes,
    pub particles: &'a mut Particles,
    pub lights: &'a mut Lights,
    pub decals: &'a mut Decals,
    pub bursts: &'a mut Bursts,
    pub fissures: &'a mut Fissures,
    pub shake: &'a mut Shaker,
    pub flash: &'a mut Flash,
    pub hooks: &'a mut SceneHooks,
    pub time_field: &'a mut TimeField,
    /// The multipliers over every spell.
    pub g: &'a SpellbookSettings,
    /// Seconds on the game's clock, as shaders' `time()` reads it.
    pub time: f32,
    /// The camera, in cast space.
    pub camera: Vec3,
    pub camera_forward: Vec3,
    /// The real floor's height for this cast (the shared systems add it).
    pub floor: f32,
    pub(crate) rng: u32,
}

impl Fx<'_> {
    /// 0 to 1 (never 1), from the cast's own random numbers: the reference's `Math.random()`.
    pub fn rand(&mut self) -> f32 {
        self.rng = pcg(self.rng);
        (self.rng >> 8) as f32 * (1.0 / 16_777_216.0)
    }

    /// From `a` to `b`.
    pub fn rand_range(&mut self, a: f32, b: f32) -> f32 {
        a + self.rand() * (b - a)
    }

    /// -1 or 1.
    pub fn rand_sign(&mut self) -> f32 {
        if self.rand() < 0.5 { -1.0 } else { 1.0 }
    }

    /// Emits `count` particles into a system, at a place in cast space, now.
    pub fn emit(&mut self, system: ParticleId, count: usize, mut p: Emit) {
        p.position.y += self.floor;
        if let Some(anchor) = &mut p.anchor {
            anchor.y += self.floor;
        }
        self.particles.sys(system).emit(count, &p, self.time, &mut self.rng);
    }

    /// The camera shakes from a blow (about 0.2 small, 0.5 big).
    pub fn shake(&mut self, amount: f32) {
        self.shake.add(amount, self.g);
    }

    /// The camera shakes while something goes on: every frame, with the frame's seconds.
    pub fn rumble(&mut self, amount: f32, dt: f32) {
        self.shake.rumble(amount, dt, self.g);
    }

    /// The screen flashes `color` at `strength` (0 to 1), fading at the reference's usual rate.
    pub fn flash(&mut self, color: Vec3, strength: f32) {
        self.flash.trigger(color, strength, 0.0004, self.g);
    }
}

pub fn pcg(v: u32) -> u32 {
    let state = v.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}

pub fn saturate(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

fn out_quad(t: f32) -> f32 {
    t * (2.0 - t)
}

fn in_quad(t: f32) -> f32 {
    t * t
}

/// One spell with its settings and its pooled instances, behind one type.
pub(crate) trait Slot: Send + Sync {
    fn apply(&mut self, t: &toml::Table);
    fn numbers(&self) -> (f32, f32, f32, f32);
    /// A free instance, built if there's none.
    fn acquire(&mut self, fx: &mut Fx) -> usize;
    fn spawn(&mut self, i: usize, c: &mut CastCtx, fx: &mut Fx);
    fn update(&mut self, i: usize, c: &mut CastCtx, fx: &mut Fx, dt: f32);
    fn destroy(&mut self, i: usize, c: &mut CastCtx, fx: &mut Fx);
    fn instance_count(&self, i: usize) -> usize;
    fn built(&self) -> usize;
}

struct Instance<A> {
    ability: A,
    busy: bool,
    /// The shapes it has added.
    shapes: Vec<Range<usize>>,
}

struct Kit<A: Ability> {
    settings: A::Settings,
    instances: Vec<Instance<A>>,
}

impl<A: Ability> Kit<A> {
    /// Runs one of the spell's steps, with the cast's random numbers and floor, and notes any
    /// shapes it added.
    fn step<R>(&mut self, i: usize, c: &mut CastCtx, fx: &mut Fx, f: impl FnOnce(&mut A, &A::Settings, &mut CastCtx, &mut Fx) -> R) -> R {
        let before = fx.shapes.len();
        fx.rng = c.rng;
        fx.floor = c.floor;
        let inst = &mut self.instances[i];
        let r = f(&mut inst.ability, &self.settings, c, fx);
        c.rng = fx.rng;
        let after = fx.shapes.len();
        if after > before {
            inst.shapes.push(before..after);
        }
        for range in &inst.shapes {
            for s in range.clone() {
                fx.shapes.get_mut(ShapeId(s)).floor = c.floor;
            }
        }
        r
    }

    fn light(&mut self, i: usize, c: &mut CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let s = &self.settings;
        let shimmer = self.instances[i].ability.light_shimmer(c);
        fx.lights.set(c.light, c.position + Vec3::Y * c.floor, s.light_color(), s.light_intensity() * scale * shimmer + c.light_boost, s.light_radius() * (1.0 + c.light_boost * 0.02), dt, fx.g);
        c.light_boost = (c.light_boost - c.light_boost * 4.5 * dt - 0.5 * dt).max(0.0);
    }
}

impl<A: Ability> Slot for Kit<A> {
    fn apply(&mut self, t: &toml::Table) {
        self.settings.apply(t);
    }

    fn numbers(&self) -> (f32, f32, f32, f32) {
        (self.settings.range(), self.settings.min_range(), self.settings.zone_radius(), self.settings.cooldown())
    }

    fn acquire(&mut self, fx: &mut Fx) -> usize {
        if let Some(i) = self.instances.iter().position(|i| !i.busy) {
            self.instances[i].busy = true;
            return i;
        }
        let before = fx.shapes.len();
        let ability = A::new(fx);
        let after = fx.shapes.len();
        self.instances.push(Instance { ability, busy: true, shapes: if after > before { vec![before..after] } else { Vec::new() } });
        self.instances.len() - 1
    }

    fn spawn(&mut self, i: usize, c: &mut CastCtx, fx: &mut Fx) {
        c.light = fx.lights.acquire();
        self.step(i, c, fx, |a, s, c, fx| a.on_spawn(s, c, fx));
    }

    fn update(&mut self, i: usize, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        if !c.is_active() {
            return;
        }
        c.age += dt;
        match c.phase {
            CastPhase::Travel => {
                let reached = self.step(i, c, fx, |a, s, c, fx| a.advance(s, c, fx, dt));
                self.step(i, c, fx, |a, s, c, fx| a.on_travel(s, c, fx, dt));
                self.light(i, c, fx, dt, 1.0);
                if reached {
                    c.phase = CastPhase::Impact;
                    c.impact_time = 0.0;
                    self.step(i, c, fx, |a, s, c, fx| a.on_impact(s, c, fx));
                }
            }
            CastPhase::Impact => {
                c.impact_time += dt;
                let length = self.instances[i].ability.impact_duration(&self.settings, fx.g);
                let t = saturate(c.impact_time / length);
                self.step(i, c, fx, |a, s, c, fx| a.on_fade(s, c, fx, dt, t));
                self.light(i, c, fx, dt, 1.0 - in_quad(t) * 0.45);
                if t >= 1.0 {
                    c.phase = CastPhase::Fade;
                    c.fade_time = 0.0;
                }
            }
            CastPhase::Fade => {
                c.fade_time += dt;
                let length = self.instances[i].ability.fade_duration(&self.settings, fx.g);
                let t = saturate(c.fade_time / length);
                self.step(i, c, fx, |a, s, c, fx| a.on_fade(s, c, fx, dt, 1.0 + t));
                self.light(i, c, fx, dt, (1.0 - t) * 0.35);
                if t >= 1.0 {
                    c.phase = CastPhase::Done;
                }
            }
            CastPhase::Loading | CastPhase::Done => {}
        }
    }

    fn destroy(&mut self, i: usize, c: &mut CastCtx, fx: &mut Fx) {
        self.step(i, c, fx, |a, s, c, fx| a.on_destroy(s, c, fx));
        fx.lights.release(c.light.take());
        while let Some(give_back) = c.borrowed.pop() {
            give_back(fx);
        }
        let inst = &mut self.instances[i];
        inst.busy = false;
        // Whatever the spell left showing goes with the cast.
        for range in &inst.shapes {
            for s in range.clone() {
                fx.shapes.get_mut(ShapeId(s)).visible = false;
            }
        }
        c.phase = CastPhase::Done;
    }

    fn instance_count(&self, i: usize) -> usize {
        self.instances[i].ability.instance_count()
    }

    fn built(&self) -> usize {
        self.instances.len()
    }
}

/// Where spells are added (each spell's module adds its own in `register`).
#[derive(Default)]
pub struct Registry {
    pub(crate) slots: BTreeMap<&'static str, Box<dyn Slot>>,
}

impl Registry {
    pub fn add<A: Ability>(&mut self, id: &'static str) {
        self.slots.insert(id, Box::new(Kit::<A> { settings: A::Settings::default(), instances: Vec::new() }));
    }
}

struct Active {
    entity: Entity,
    spell: &'static str,
    instance: usize,
    ctx: CastCtx,
}

/// The pack's state: the spells and their files, the casts in the air, and the shared systems
/// spells draw with.
#[derive(Resource, Default)]
pub struct Spellbook {
    registry: Registry,
    handles: BTreeMap<String, Handle<SpellFile>>,
    /// Spells whose files are in, with what games need to aim them.
    infos: BTreeMap<String, SpellInfo>,
    active: Vec<Active>,
    warm: Vec<String>,
    pub particles: Particles,
    pub lights: Lights,
    pub decals: Decals,
    pub bursts: Bursts,
    pub fissures: Fissures,
    pub shake: Shaker,
    pub flash: Flash,
    pub hooks: SceneHooks,
    pub time_field: TimeField,
}

impl Spellbook {
    pub(crate) fn with(registry: Registry) -> Self {
        Spellbook { registry, ..Default::default() }
    }

    /// The spells that can be cast (the ported ones), in the spellbook's order.
    pub fn spells(&self) -> Vec<&'static str> {
        SPELLS.iter().copied().filter(|id| self.registry.slots.contains_key(id)).collect()
    }

    /// A spell's range, radius and cooldown, once its file is in.
    pub fn info(&self, spell: &str) -> Option<&SpellInfo> {
        self.infos.get(spell)
    }

    /// Builds a spell's first instance ahead of its first cast (when it's selected, say), so the
    /// first cast doesn't pause to build it.
    pub fn warm(&mut self, spell: &str) {
        self.warm.push(spell.to_string());
    }

    /// How many casts are in the air.
    pub fn casts(&self) -> usize {
        self.active.len()
    }
}

pub fn load_spells(server: Res<AssetServer>, mut book: ResMut<Spellbook>) {
    for id in SPELLS {
        book.handles.insert((*id).to_string(), server.load(format!("packs/spellbook/spells/{id}.spell.toml")));
    }
}

/// When a spell's file loads or changes, its settings reach the spell (and casts already
/// standing, since spells read them every frame).
pub fn spell_files_changed(mut events: MessageReader<AssetEvent<SpellFile>>, files: Res<Assets<SpellFile>>, mut book: ResMut<Spellbook>) {
    for event in events.read() {
        let (AssetEvent::LoadedWithDependencies { id } | AssetEvent::Modified { id }) = event else { continue };
        let Some(file) = files.get(*id) else { continue };
        let Some(slot) = book.registry.slots.get_mut(file.id.as_str()) else { continue };
        slot.apply(&file.settings);
        let (range, min_range, zone_radius, cooldown) = slot.numbers();
        let info = SpellInfo { id: file.id.clone(), name: file.name.clone(), school: file.school.clone(), zone: file.cast == "zone", range, min_range, zone_radius, cooldown, blurb: file.blurb.clone() };
        book.infos.insert(file.id.clone(), info);
    }
}

/// Starts new casts, moves every cast through its phases and runs its spell.
#[allow(clippy::too_many_arguments)]
pub fn run_casts(
    mut commands: Commands,
    time: Res<Time>,
    settings: Res<SpellbookSettings>,
    mut book: ResMut<Spellbook>,
    mut casts: Query<(Entity, &Cast, &mut CastState)>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    mut random: ResMut<Random>,
    mut shapes: ResMut<FxShapes>,
) {
    let dt = time.delta_secs();
    let now = time.elapsed_secs_wrapped() % 3600.0;
    let (camera, forward) = cameras.iter().next().map_or((Vec3::new(0.0, 5.0, 10.0), Vec3::NEG_Z), |t| (t.translation(), t.forward().as_vec3()));
    let Spellbook { registry, infos, active, warm, particles, lights, decals, bursts, fissures, shake, flash, hooks, time_field, .. } = &mut *book;
    let mut fx = Fx { shapes: &mut shapes, particles, lights, decals, bursts, fissures, shake, flash, hooks, time_field, g: &settings, time: now, camera, camera_forward: forward, floor: 0.0, rng: 1 };

    // Spells asked for ahead of their first cast.
    for id in warm.drain(..) {
        if let Some(slot) = registry.slots.get_mut(id.as_str())
            && slot.built() == 0
        {
            let i = slot.acquire(&mut fx);
            let mut ctx = fresh_ctx(Vec3::ZERO, Vec3::NEG_Z, 1.0, 0.0, 1);
            slot.destroy(i, &mut ctx, &mut fx);
        }
    }

    // Casts whose entities are gone end here.
    let alive: HashSet<Entity> = casts.iter().map(|(e, ..)| e).collect();
    let mut i = 0;
    while i < active.len() {
        if alive.contains(&active[i].entity) {
            i += 1;
            continue;
        }
        let mut gone = active.remove(i);
        if let Some(slot) = registry.slots.get_mut(gone.spell) {
            fx.camera = camera - Vec3::Y * gone.ctx.floor;
            slot.destroy(gone.instance, &mut gone.ctx, &mut fx);
        }
    }

    // New casts.
    let waiting: Vec<(Entity, Cast)> = casts.iter().filter(|(_, _, state)| state.phase == CastPhase::Loading && state.error.is_none()).map(|(e, cast, _)| (e, cast.clone())).collect();
    for (entity, cast) in waiting {
        let Some((&id, _)) = registry.slots.get_key_value(cast.spell.as_str()) else {
            let known: Vec<&str> = SPELLS.iter().copied().filter(|id| registry.slots.contains_key(id)).collect();
            let error = if SPELLS.contains(&cast.spell.as_str()) { format!("{} isn't in this version of the pack yet (it has {}).", cast.spell, known.join(", ")) } else { format!("There's no spell called {} (the pack has {}).", cast.spell, known.join(", ")) };
            warn!("{error}");
            if let Ok((_, _, mut state)) = casts.get_mut(entity) {
                state.error = Some(error);
            }
            continue;
        };
        // Its file isn't in yet.
        if !infos.contains_key(cast.spell.as_str()) {
            continue;
        }
        // One more than the most at once retires the oldest.
        while active.len() >= settings.max_casts.max(1) {
            let mut old = active.remove(0);
            if let Some(slot) = registry.slots.get_mut(old.spell) {
                fx.camera = camera - Vec3::Y * old.ctx.floor;
                slot.destroy(old.instance, &mut old.ctx, &mut fx);
            }
            commands.entity(old.entity).try_despawn();
        }
        let seed = if cast.seed != 0 { cast.seed } else { random.next_u32() | 1 };
        let flat = Vec3::new(cast.to.x - cast.from.x, 0.0, cast.to.z - cast.from.z);
        let length = flat.length().max(0.1);
        let direction = if flat.length() > 1e-5 { flat / flat.length() } else { Vec3::NEG_Z };
        let mut ctx = fresh_ctx(Vec3::new(cast.from.x, 0.0, cast.from.z), direction, length, cast.from.y, seed);
        fx.camera = camera - Vec3::Y * ctx.floor;
        let slot = registry.slots.get_mut(id).expect("just found");
        let instance = slot.acquire(&mut fx);
        ctx.phase = CastPhase::Travel;
        slot.spawn(instance, &mut ctx, &mut fx);
        if let Ok((_, _, mut state)) = casts.get_mut(entity) {
            state.seed = seed;
            state.phase = CastPhase::Travel;
        }
        active.push(Active { entity, spell: id, instance, ctx });
    }

    // Every cast in the air.
    let mut i = 0;
    while i < active.len() {
        let a = &mut active[i];
        let Some(slot) = registry.slots.get_mut(a.spell) else {
            i += 1;
            continue;
        };
        fx.camera = camera - Vec3::Y * a.ctx.floor;
        slot.update(a.instance, &mut a.ctx, &mut fx, dt);
        let done = a.ctx.phase == CastPhase::Done;
        if let Ok((_, _, mut state)) = casts.get_mut(a.entity) {
            state.phase = a.ctx.phase;
            state.age = a.ctx.age;
            state.u = a.ctx.u;
            state.pos = a.ctx.position + Vec3::Y * a.ctx.floor;
            state.instances = slot.instance_count(a.instance);
        }
        if done {
            slot.destroy(a.instance, &mut a.ctx, &mut fx);
            commands.entity(a.entity).try_despawn();
            active.remove(i);
        } else {
            i += 1;
        }
    }
}

fn fresh_ctx(origin: Vec3, direction: Vec3, length: f32, floor: f32, seed: u32) -> CastCtx {
    CastCtx {
        origin,
        direction,
        side: direction.cross(Vec3::Y).normalize_or(Vec3::X),
        length,
        front: 0.0,
        u: 0.0,
        position: origin,
        age: 0.0,
        impact_time: 0.0,
        fade_time: 0.0,
        phase: CastPhase::Loading,
        light_boost: 0.0,
        seed,
        floor,
        light: None,
        rng: pcg(seed ^ 0x51ed_270b),
        borrowed: Vec::new(),
    }
}
