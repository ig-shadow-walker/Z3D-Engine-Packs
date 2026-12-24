//! The spellbook pack: 100 spell effects in 15 schools, rebuilt from threejs-vfx (MIT, see the
//! pack's LICENSE-threejs-vfx) on the engine's effect shapes (`z3d_engine::vfx`).
//!
//! A game that takes the pack gets [`Pack`] added (z3d writes its src/packs.rs). Cast a spell by
//! spawning a [`Cast`]; [`Spellbook`] lists the spells and says how each is aimed;
//! [`SpellbookSettings`] scales all of them at once.

pub mod abilities;
pub mod effects;
pub mod geometry;
pub mod list;
pub mod materials;
pub mod math;
pub mod particles;
pub mod runtime;
pub mod settings;
pub mod systems;
pub mod uniforms;
pub mod vfx;

use z3d_engine::prelude::*;
use z3d_engine::vfx::VfxSystems;

pub use list::{SCHOOLS, SPELLS};
pub use runtime::{Ability, Cast, CastCtx, CastPhase, CastState, Fx, Registry, SpellFile, SpellInfo, Spellbook};
pub use settings::SpellbookSettings;

/// The pack's plugin. Every pack's crate has one named `Pack`.
pub struct Pack;

impl Plugin for Pack {
    fn build(&self, app: &mut App) {
        bevy::shader::load_shader_library!(app, "shaders/noise.wesl");
        bevy::shader::load_shader_library!(app, "shaders/common.wesl");
        bevy::shader::load_shader_library!(app, "vfx/curtain_layout.wesl");
        bevy::shader::load_shader_library!(app, "vfx/hook_fields.wesl");
        bevy::shader::load_shader_library!(app, "vfx/colony.wesl");
        bevy::shader::load_shader_library!(app, "vfx/growth_field.wesl");
        bevy::shader::load_shader_library!(app, "vfx/dissolve.wesl");
        let mut registry = Registry::default();
        abilities::register(&mut registry);
        app.insert_resource(Spellbook::with(registry))
            .init_resource::<SpellbookSettings>()
            .init_asset::<SpellFile>()
            .init_asset_loader::<runtime::SpellLoader>()
            .register_type::<Cast>()
            .register_type::<CastState>()
            .register_type::<SpellbookSettings>()
            .add_systems(Startup, runtime::load_spells)
            .add_systems(Update, (runtime::spell_files_changed, runtime::run_casts).chain().in_set(VfxSystems::Effects))
            .add_systems(Update, (particles::draw_particles.after(vfx::scene_hooks::draw_hooks), systems::sync_lights, systems::apply_shake, systems::draw_flash).in_set(VfxSystems::Simulate));
        effects::bursts::plugin(app);
        effects::decals::plugin(app);
        effects::fissures::plugin(app);
        vfx::scene_hooks::plugin(app);
        vfx::time_control::plugin(app);
    }
}
