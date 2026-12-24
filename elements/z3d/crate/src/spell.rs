//! Spells: their files (`assets/packs/elements/spells/<id>.spell.toml`: settings, presets,
//! timings and particle kinds), and casting them.
//!
//! A cast is an entity with a [`Cast`] (spawned from code, a scene file or `z3d spawn`). It
//! goes through phases like the original's (charge, release, travel, impact, linger, done), shown
//! in its [`CastState`], and is despawned when done. Things spells strike and chain between carry
//! a [`SpellTarget`]; spells mark their [`SpellStatus`].

use std::collections::BTreeMap;

use bevy::asset::{AssetLoader, LoadContext, io::Reader};
use bevy::camera::primitives::Aabb;
use serde::Deserialize;
use z3d_engine::prelude::*;
use std::any::Any;
use std::sync::Arc;

use bevy::ecs::system::SystemParam;
use z3d_engine::vfx::noise::pcg;
use z3d_engine::vfx::{EffectLights, FluidVolumes, Metaballs, FovPunch, FxShapes, GroundField, Impacts, Lens, ParticlePool, ScreenFlash, Shockwaves, Sigils, Spikes, Trails, Volumes};

use crate::bolts::Bolts;
pub use crate::spells::SPELLS;

/// A spell's file, as written.
#[derive(Asset, TypePath, Deserialize, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct SpellFile {
    pub id: String,
    pub name: String,
    /// The original's element (lightning, fire, water, ...).
    #[serde(default)]
    pub element: String,
    #[serde(default)]
    pub forms: Vec<String>,
    /// strike, projectile, beam, area or self.
    pub shape: String,
    #[serde(default)]
    pub timing: Timing,
    #[serde(default)]
    pub params: toml::Table,
    /// For each setting: [min, max, step].
    #[serde(default)]
    pub ranges: toml::Table,
    #[serde(default)]
    pub presets: BTreeMap<String, toml::Table>,
    #[serde(default)]
    pub kinds: BTreeMap<String, toml::Table>,
    /// Projectiles: metres a second (a `speed` setting wins).
    #[serde(default)]
    pub speed: Option<f32>,
    /// Projectiles: how close to the floor or a target counts as a hit.
    #[serde(default)]
    pub radius: Option<f32>,
    /// Lobbed projectiles: their first upward speed (gravity brings them down).
    #[serde(default)]
    pub lob: Option<f32>,
    /// Forms with a shape of their own (`{ "Judgment" = "strike" }`).
    #[serde(default)]
    pub form_shapes: BTreeMap<String, String>,
    /// Where the original sorts it among its element's spells.
    #[serde(default)]
    pub order: Option<f32>,
}

#[derive(Deserialize, Debug, Clone, Copy)]
#[serde(default, deny_unknown_fields)]
pub struct Timing {
    pub charge: f32,
    pub impact: f32,
    pub linger: f32,
    pub sustain: f32,
}

impl Default for Timing {
    fn default() -> Self {
        Timing { charge: 0.5, impact: 0.2, linger: 2.0, sustain: 4.0 }
    }
}

impl SpellFile {
    /// Its settings with `preset` laid over them.
    pub fn settings(&self, preset: &str) -> toml::Table {
        let mut table = self.params.clone();
        if let Some(p) = self.presets.get(preset) {
            for (k, v) in p {
                table.insert(k.clone(), v.clone());
            }
        }
        table
    }
}

#[derive(Default, TypePath)]
pub struct SpellLoader;

impl AssetLoader for SpellLoader {
    type Asset = SpellFile;
    type Settings = ();
    type Error = std::io::Error;

    async fn load(&self, reader: &mut dyn Reader, _: &(), _: &mut LoadContext<'_>) -> Result<SpellFile, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let text = String::from_utf8(bytes).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        toml::from_str(&text).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))
    }

    fn extensions(&self) -> &[&str] {
        &["spell.toml"]
    }
}

/// Casts a spell. `to` is where it lands; `target`, the thing it strikes (with a [`SpellTarget`]).
///
/// In a scene file: `Cast { spell: "lightning", form: "Thunderstrike", from: Vec3 { x: 0.0, y: 1.2, z: 0.0 }, to: Vec3 { x: 3.0, y: 0.0, z: -2.0 } }`.
#[derive(Component, Reflect, Debug, Clone, PartialEq)]
#[reflect(Component, Default)]
#[require(CastState)]
pub struct Cast {
    /// The spell's file name: `lightning`.
    pub spell: String,
    /// One of its forms (empty: the first).
    pub form: String,
    /// Where the caster's focus is.
    pub from: Vec3,
    /// Where it lands.
    pub to: Vec3,
    pub target: Option<Entity>,
    /// One of its presets (empty: none).
    pub preset: String,
    /// Its randomness (0: from the game's random numbers). The same seed gives the same cast.
    pub seed: u32,
}

impl Default for Cast {
    fn default() -> Self {
        Cast { spell: "lightning".into(), form: String::new(), from: Vec3::new(0.0, 1.2, 0.0), to: Vec3::new(3.0, 0.0, -2.0), target: None, preset: String::new(), seed: 0 }
    }
}

#[derive(Reflect, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CastPhase {
    /// Waiting for the spell's file.
    #[default]
    Loading,
    Charge,
    Release,
    Travel,
    Impact,
    Linger,
    Done,
}

/// Where a cast is (it sets this).
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct CastState {
    pub phase: CastPhase,
    /// Seconds into this phase.
    pub t: f32,
    /// Seconds since it started.
    pub age: f32,
    pub seed: u32,
    pub form: String,
    /// How it travels (strike, projectile, beam, area, self).
    pub shape: String,
    /// Where it is: the focus while charging, the projectile in flight, where it struck.
    pub pos: Vec3,
    /// A projectile's velocity.
    pub vel: Vec3,
    /// Metres a projectile has flown.
    pub travelled: f32,
    /// Its phases' lengths: the file's, as the spell may have changed them (`c.durations`).
    #[reflect(ignore)]
    pub durations: Option<Timing>,
    pub error: Option<String>,
}

/// Something spells strike and chain between (training dummies, enemies).
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct SpellTarget;

/// What spells have done to a target, easing back to 0 over time.
#[derive(Component, Reflect, Debug, Clone, Default)]
#[reflect(Component, Default)]
pub struct SpellStatus {
    pub shock: f32,
    pub burn: f32,
    pub freeze: f32,
    pub wet: f32,
    pub corrupt: f32,
    pub dissolve: f32,
}

/// One target as spells see it.
#[derive(Clone, Copy, Debug)]
pub struct TargetInfo {
    pub entity: Entity,
    /// Its base on the floor.
    pub pos: Vec3,
    /// The height of its crown (its top), in the world.
    pub top: f32,
}

/// The loaded spells.
#[derive(Resource, Default)]
pub struct Spells {
    pub handles: BTreeMap<String, Handle<SpellFile>>,
    pub kits: BTreeMap<String, Arc<dyn SpellKit>>,
}

/// A spell, as its module writes it: what it does as a cast enters each phase, and every frame.
/// `Cast` is what one cast keeps between frames (made fresh for each).
pub trait Spell: Send + Sync + 'static {
    type Cast: Default + Send + Sync + 'static;
    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Self::Cast, phase: CastPhase);
    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Self::Cast, dt: f32);
    /// A projectile's own flight (homing, arcs, bounces): moves `c.pos` and returns true when it
    /// hits. `None` (the default): it flies straight at its speed and hits the floor, a target or
    /// where it was aimed.
    fn travel(&self, _s: &toml::Table, _fx: &mut Fx, _c: &mut CastCtx, _d: &mut Self::Cast, _dt: f32) -> Option<bool> {
        None
    }
    /// Every frame, once, whether or not it has casts running (shared shapes, scene-wide state);
    /// after the casts' updates. Kits keep what changes here behind a Mutex.
    fn tick(&self, _fx: &mut Fx, _dt: f32) {}
}

/// A spell with its cast state hidden, as the runner holds it.
pub trait SpellKit: Send + Sync + 'static {
    fn new_cast(&self) -> Box<dyn Any + Send + Sync>;
    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut (dyn Any + Send + Sync), phase: CastPhase);
    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut (dyn Any + Send + Sync), dt: f32);
    fn travel(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut (dyn Any + Send + Sync), dt: f32) -> Option<bool>;
    fn tick(&self, fx: &mut Fx, dt: f32);
}

impl<T: Spell> SpellKit for T {
    fn new_cast(&self) -> Box<dyn Any + Send + Sync> {
        Box::new(T::Cast::default())
    }
    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut (dyn Any + Send + Sync), phase: CastPhase) {
        if let Some(d) = d.downcast_mut() {
            Spell::phase(self, s, fx, c, d, phase);
        }
    }
    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut (dyn Any + Send + Sync), dt: f32) {
        if let Some(d) = d.downcast_mut() {
            Spell::update(self, s, fx, c, d, dt);
        }
    }
    fn travel(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut (dyn Any + Send + Sync), dt: f32) -> Option<bool> {
        d.downcast_mut().and_then(|d| Spell::travel(self, s, fx, c, d, dt))
    }
    fn tick(&self, fx: &mut Fx, dt: f32) {
        Spell::tick(self, fx, dt);
    }
}

/// What a cast's spell keeps between frames.
#[derive(Component)]
pub struct CastData(pub Box<dyn Any + Send + Sync>);

/// Every effect system spells use, for the runner.
#[derive(SystemParam)]
pub struct FxParams<'w> {
    pub pool: ResMut<'w, ParticlePool>,
    pub bolts: ResMut<'w, Bolts>,
    pub lights: ResMut<'w, EffectLights>,
    pub flash: ResMut<'w, ScreenFlash>,
    pub punch: ResMut<'w, FovPunch>,
    pub hitstop: ResMut<'w, Hitstop>,
    pub shapes: ResMut<'w, FxShapes>,
    pub shocks: ResMut<'w, Shockwaves>,
    pub trails: ResMut<'w, Trails>,
    pub ground: ResMut<'w, GroundField>,
    pub impacts: ResMut<'w, Impacts>,
    pub sigils: ResMut<'w, Sigils>,
    pub spikes: ResMut<'w, Spikes>,
    pub volumes: ResMut<'w, Volumes>,
    pub lens: ResMut<'w, Lens>,
    pub fluid: ResMut<'w, FluidVolumes>,
    pub water: ResMut<'w, z3d_engine::vfx::ParticleFluid>,
    pub metaballs: ResMut<'w, Metaballs>,
}

impl FxParams<'_> {
    pub fn fx<'a>(&'a mut self, camera: Vec3, targets: &'a [TargetInfo], time: f32, rng: u32) -> Fx<'a> {
        let reduced = self.flash.strength < 0.5;
        Fx {
            pool: &mut self.pool,
            bolts: &mut self.bolts,
            lights: &mut self.lights,
            flash: &mut self.flash,
            punch: &mut self.punch,
            hitstop: &mut self.hitstop,
            shapes: &mut self.shapes,
            shocks: &mut self.shocks,
            trails: &mut self.trails,
            ground: &mut self.ground,
            impacts: &mut self.impacts,
            sigils: &mut self.sigils,
            spikes: &mut self.spikes,
            volumes: &mut self.volumes,
            lens: &mut self.lens,
            fluid: &mut self.fluid,
            water: &mut self.water,
            metaballs: &mut self.metaballs,
            shake: 0.0,
            camera,
            targets,
            statuses: Vec::new(),
            reduced,
            time,
            rng: pcg(rng),
        }
    }
}

/// Everything a spell can do in a frame.
pub struct Fx<'a> {
    pub pool: &'a mut ParticlePool,
    pub bolts: &'a mut Bolts,
    pub lights: &'a mut EffectLights,
    pub flash: &'a mut ScreenFlash,
    pub punch: &'a mut FovPunch,
    pub hitstop: &'a mut Hitstop,
    /// Meshes with a spell's own shaders.
    pub shapes: &'a mut FxShapes,
    pub shocks: &'a mut Shockwaves,
    pub trails: &'a mut Trails,
    pub ground: &'a mut GroundField,
    pub impacts: &'a mut Impacts,
    pub sigils: &'a mut Sigils,
    pub spikes: &'a mut Spikes,
    pub volumes: &'a mut Volumes,
    pub lens: &'a mut Lens,
    /// Gas-grid fluids (fire balls, smoke, steam, toxic clouds).
    pub fluid: &'a mut FluidVolumes,
    /// The particle fluid (water and acid that splash, sheet and flood).
    pub water: &'a mut z3d_engine::vfx::ParticleFluid,
    /// Raymarched liquid blobs (acid orbs).
    pub metaballs: &'a mut Metaballs,
    /// Trauma to add to the camera's shake this frame.
    pub shake: f32,
    pub camera: Vec3,
    pub targets: &'a [TargetInfo],
    pub statuses: Vec<(Entity, SpellStatus)>,
    /// Less motion and flashing (the players' setting).
    pub reduced: bool,
    /// Seconds of game time (wrapping at an hour), as the shapes' shaders see it.
    pub time: f32,
    rng: u32,
}

impl Fx<'_> {
    /// 0..1, from the cast's own random numbers.
    pub fn rand(&mut self) -> f32 {
        self.rng = pcg(self.rng);
        self.rng as f32 * (1.0 / 4_294_967_296.0)
    }

    /// A seed below 2^24.
    pub fn seed_int(&mut self) -> u32 {
        (self.rand() * 16_777_215.0) as u32
    }

    pub fn mark(&mut self, target: Entity, change: impl FnOnce(&mut SpellStatus)) {
        let mut status = self.statuses.iter().find(|(e, _)| *e == target).map(|(_, s)| s.clone()).unwrap_or_default();
        change(&mut status);
        self.statuses.retain(|(e, _)| *e != target);
        self.statuses.push((target, status));
    }
}

/// One cast as its spell sees it.
pub struct CastCtx {
    pub form: String,
    pub from: Vec3,
    pub to: Vec3,
    /// The target's number in `Fx::targets`.
    pub target: Option<usize>,
    pub seed: u32,
    pub phase: CastPhase,
    pub t: f32,
    pub durations: Timing,
    /// How it travels: strike, projectile, beam, area or self (the file's, or its form's own).
    pub shape: String,
    /// Where it is now: the focus while charging, the projectile in flight, where it struck.
    pub pos: Vec3,
    /// A projectile's velocity (spells may steer it in `update`).
    pub vel: Vec3,
    /// From `from` towards `to`, normalised.
    pub dir: Vec3,
    /// Metres a projectile has flown.
    pub travelled: f32,
    /// Seconds since the cast began.
    pub age: f32,
}

pub fn load_spells(server: Res<AssetServer>, mut spells: ResMut<Spells>) {
    for id in SPELLS {
        spells.handles.insert((*id).to_string(), server.load(format!("packs/elements/spells/{id}.spell.toml")));
    }
}

/// When a spell's file loads or changes: its particle kinds go into the pool and its kit is made
/// (spells set up their emitters and shapes then).
pub fn spell_files_changed(mut events: MessageReader<AssetEvent<SpellFile>>, files: Res<Assets<SpellFile>>, mut spells: ResMut<Spells>, mut params: FxParams) {
    for event in events.read() {
        let (AssetEvent::LoadedWithDependencies { id } | AssetEvent::Modified { id }) = event else { continue };
        let Some(file) = files.get(*id) else { continue };
        for (name, table) in &file.kinds {
            match z3d_engine::vfx::Kind::from_table(table) {
                Ok(kind) => {
                    if let Err(e) = params.pool.register(&format!("{}.{name}", file.id), kind) {
                        error!("{}.spell.toml: kind {name}: {e}", file.id);
                    }
                }
                Err(e) => error!("{}.spell.toml: kind {name}: {e}", file.id),
            }
        }
        // A changed file keeps the kit it has (its shapes are made once); new settings reach
        // casts through the file itself.
        if spells.kits.contains_key(&file.id) {
            continue;
        }
        let mut fx = params.fx(Vec3::ZERO, &[], 0.0, 1);
        if let Some(kit) = crate::spells::make(file, &mut fx) {
            spells.kits.insert(file.id.clone(), kit);
        }
    }
}

/// Moves every cast through its phases and runs its spell.
#[allow(clippy::too_many_arguments)]
pub fn run_casts(
    mut commands: Commands,
    time: Res<Time>,
    spells: Res<Spells>,
    files: Res<Assets<SpellFile>>,
    mut casts: Query<(Entity, &Cast, &mut CastState, Option<&mut CastData>)>,
    targets: Query<(Entity, &GlobalTransform, Option<&Aabb>), With<SpellTarget>>,
    mut statuses: Query<&mut SpellStatus>,
    cameras: Query<&GlobalTransform, With<Camera3d>>,
    mut shakes: Query<&mut Shake, With<Camera3d>>,
    mut random: ResMut<Random>,
    mut params: FxParams,
) {
    let dt = time.delta_secs();
    let now = time.elapsed_secs_wrapped() % 3600.0;
    let infos: Vec<TargetInfo> = targets
        .iter()
        .map(|(entity, transform, aabb)| {
            let pos = transform.translation();
            let (bottom, top) = aabb.map_or((0.0, 2.0), |a| {
                let scale = transform.scale().y;
                (pos.y + (a.center.y - a.half_extents.y) * scale, pos.y + (a.center.y + a.half_extents.y) * scale)
            });
            TargetInfo { entity, pos: Vec3::new(pos.x, bottom.max(0.0), pos.z), top }
        })
        .collect();
    let camera = cameras.iter().next().map_or(Vec3::new(0.0, 5.0, 10.0), |t| t.translation());
    let mut shake = 0.0;
    let mut marks: Vec<(Entity, SpellStatus)> = Vec::new();
    for (entity, cast, mut state, data) in &mut casts {
        let Some(handle) = spells.handles.get(&cast.spell) else {
            if state.error.is_none() {
                state.error = Some(format!("There's no spell called {} (the pack has {}).", cast.spell, SPELLS.join(", ")));
            }
            continue;
        };
        let (Some(file), Some(kit)) = (files.get(handle), spells.kits.get(&cast.spell)) else { continue };
        let settings = file.settings(&cast.preset);
        let target = cast.target.and_then(|t| infos.iter().position(|i| i.entity == t));
        if state.phase == CastPhase::Loading {
            state.seed = if cast.seed != 0 { cast.seed } else { (random.f32() * 1e6) as u32 + 1 };
            state.form = if cast.form.is_empty() { file.forms.first().cloned().unwrap_or_default() } else { cast.form.clone() };
            if !file.forms.is_empty() && !file.forms.contains(&state.form) {
                state.error = Some(format!("{} has no form {} (it has {}).", file.name, state.form, file.forms.join(", ")));
                commands.entity(entity).despawn();
                continue;
            }
            state.shape = file.form_shapes.get(&state.form).cloned().unwrap_or_else(|| file.shape.clone());
            state.pos = cast.from;
            state.vel = Vec3::ZERO;
            state.travelled = 0.0;
        }
        let mut fx = params.fx(camera, &infos, now, state.seed ^ (state.age * 1000.0) as u32 ^ 0x51ed_270b);
        let mut ctx = CastCtx {
            form: state.form.clone(),
            from: cast.from,
            to: cast.to,
            target,
            seed: state.seed,
            phase: state.phase,
            t: state.t,
            durations: state.durations.unwrap_or(file.timing),
            shape: state.shape.clone(),
            pos: state.pos,
            vel: state.vel,
            dir: (cast.to - cast.from).normalize_or(Vec3::X),
            travelled: state.travelled,
            age: state.age,
        };
        let mut fresh = None;
        let data: &mut (dyn Any + Send + Sync) = match data {
            Some(d) => &mut *d.into_inner().0,
            None => &mut **fresh.insert(kit.new_cast()),
        };
        let enter = |ctx: &mut CastCtx, fx: &mut Fx, data: &mut (dyn Any + Send + Sync), phase: CastPhase| {
            ctx.phase = phase;
            ctx.t = 0.0;
            kit.phase(&settings, fx, ctx, data, phase);
        };
        if state.phase == CastPhase::Loading {
            enter(&mut ctx, &mut fx, data, CastPhase::Charge);
        } else {
            ctx.t += dt;
            ctx.age += dt;
            let mut hit = false;
            match ctx.phase {
                CastPhase::Charge => {
                    ctx.pos = ctx.from;
                    if ctx.t >= ctx.durations.charge {
                        enter(&mut ctx, &mut fx, data, CastPhase::Release);
                        match ctx.shape.as_str() {
                            "projectile" => {
                                let speed = number(&settings, "speed", file.speed.unwrap_or(15.0));
                                ctx.vel = ctx.dir * speed + Vec3::Y * file.lob.unwrap_or(0.0);
                                enter(&mut ctx, &mut fx, data, CastPhase::Travel);
                            }
                            "beam" => enter(&mut ctx, &mut fx, data, CastPhase::Travel),
                            shape => {
                                if shape != "self" {
                                    ctx.pos = ctx.to;
                                }
                                enter(&mut ctx, &mut fx, data, CastPhase::Impact);
                            }
                        }
                    }
                }
                CastPhase::Travel if ctx.shape == "projectile" => {
                    hit = match kit.travel(&settings, &mut fx, &mut ctx, data, dt) {
                        Some(h) => h,
                        None => fly(&mut ctx, file, &infos, dt),
                    };
                }
                CastPhase::Travel => hit = ctx.t >= ctx.durations.sustain,
                CastPhase::Impact if ctx.t >= ctx.durations.impact => enter(&mut ctx, &mut fx, data, CastPhase::Linger),
                CastPhase::Linger if ctx.t >= ctx.durations.linger => enter(&mut ctx, &mut fx, data, CastPhase::Done),
                _ => {}
            }
            if hit {
                enter(&mut ctx, &mut fx, data, CastPhase::Impact);
            } else if ctx.phase != CastPhase::Done {
                kit.update(&settings, &mut fx, &mut ctx, data, dt);
            }
        }
        shake += fx.shake;
        marks.append(&mut fx.statuses);
        state.phase = ctx.phase;
        state.t = ctx.t;
        state.age = ctx.age;
        state.pos = ctx.pos;
        state.vel = ctx.vel;
        state.travelled = ctx.travelled;
        state.durations = Some(ctx.durations);
        if ctx.phase == CastPhase::Done {
            commands.entity(entity).despawn();
        } else if let Some(d) = fresh {
            commands.entity(entity).insert(CastData(d));
        }
    }
    for kit in spells.kits.values() {
        let mut fx = params.fx(camera, &infos, now, 0x7a11_51ed);
        kit.tick(&mut fx, dt);
        shake += fx.shake;
        marks.append(&mut fx.statuses);
    }
    if shake > 0.0 {
        for mut s in &mut shakes {
            s.add(shake);
        }
    }
    for (entity, status) in marks {
        if let Ok(mut s) = statuses.get_mut(entity) {
            s.shock = s.shock.max(status.shock);
            s.burn = s.burn.max(status.burn);
            s.freeze = s.freeze.max(status.freeze);
            s.wet = s.wet.max(status.wet);
            s.corrupt = s.corrupt.max(status.corrupt);
            s.dissolve = s.dissolve.max(status.dissolve);
        } else {
            commands.entity(entity).insert(status);
        }
    }
    for mut s in &mut statuses {
        let k = (-dt * 1.5).exp();
        s.shock *= k;
        s.burn *= k;
        s.freeze *= k;
        s.wet *= k;
        s.corrupt *= k;
        s.dissolve *= k;
    }
}

/// A projectile's straight (or lobbed) flight; true when it hits the floor, a target, or passes
/// where it was aimed.
fn fly(c: &mut CastCtx, file: &SpellFile, targets: &[TargetInfo], dt: f32) -> bool {
    let lob = file.lob.unwrap_or(0.0) != 0.0;
    if lob {
        c.vel.y -= 9.81 * dt;
    }
    c.pos += c.vel * dt;
    c.travelled += c.vel.length() * dt;
    let r = file.radius.unwrap_or(0.3);
    let struck = c.travelled > 1.0
        && (c.pos.y < r
            || targets.iter().any(|t| {
                let flat = Vec2::new(c.pos.x - t.pos.x, c.pos.z - t.pos.z).length();
                flat < 0.35 + r && c.pos.y > t.pos.y - r && c.pos.y < t.top + r
            }));
    let passed = !lob && (c.to - c.pos).dot(c.dir) <= 0.0;
    let late = c.t > c.durations.sustain;
    if passed && !late {
        c.pos = c.to;
    }
    struck || passed || late
}
/// A setting as a number.
pub fn number(settings: &toml::Table, key: &str, default: f32) -> f32 {
    match settings.get(key) {
        Some(toml::Value::Float(f)) => *f as f32,
        Some(toml::Value::Integer(i)) => *i as f32,
        _ => default,
    }
}

/// A setting as a colour.
pub fn colour(settings: &toml::Table, key: &str, default: &str) -> LinearRgba {
    let text = settings.get(key).and_then(|v| v.as_str()).unwrap_or(default);
    z3d_engine::vfx::pool::parse_color(text).unwrap_or(LinearRgba::WHITE)
}
