//! The elements pack: spells from Ultra Elements (MIT, see the pack's LICENSE-ultra-elements),
//! on the engine's effect systems (`z3d_engine::vfx`).
//!
//! A game that takes the pack gets [`Pack`] added (z3d writes its src/packs.rs). Cast a spell by
//! spawning a [`Cast`]; mark what spells strike with [`SpellTarget`].

pub mod bolts;
pub mod spell;
pub mod spells;

use bevy::asset::embedded_asset;
use z3d_engine::prelude::*;
use z3d_engine::vfx::VfxSystems;

pub use spell::{Cast, CastPhase, CastState, SpellFile, SpellStatus, SpellTarget};

/// The pack's plugin. Every pack's crate has one named `Pack`.
pub struct Pack;

impl Plugin for Pack {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "bolts.wesl");
        spells::water::plugin(app);
        spells::tsunami::plugin(app);
        spells::earth::plugin(app);
        spells::fissure::plugin(app);
        spells::lava_geyser::plugin(app);
        spells::acid::plugin(app);
        spells::fire_tornado::plugin(app);
        spells::frozen_lightning::plugin(app);
        spells::void::plugin(app);
        spells::portal::plugin(app);
        spells::fire::plugin(app);
        spells::phoenix::plugin(app);
        spells::wind::plugin(app);
        spells::dust_devils::plugin(app);
        spells::arcane::plugin(app);
        spells::starfall::plugin(app);
        spells::ball_lightning::plugin(app);
        spells::thunderstorm::plugin(app);
        spells::ice::plugin(app);
        spells::absolute_zero::plugin(app);
        spells::blizzard::plugin(app);
        spells::star::plugin(app);
        spells::solar_flare::plugin(app);
        spells::supernova::plugin(app);
        spells::light::plugin(app);
        spells::aurora_veil::plugin(app);
        app.add_plugins(MaterialPlugin::<bolts::BoltMaterial>::default())
            .init_asset::<SpellFile>()
            .init_asset_loader::<spell::SpellLoader>()
            .init_resource::<bolts::Bolts>()
            .init_resource::<spell::Spells>()
            .register_type::<Cast>()
            .register_type::<CastState>()
            .register_type::<SpellTarget>()
            .register_type::<SpellStatus>()
            .add_systems(Startup, (spell::load_spells, bolts::spawn_bolts))
            .add_systems(Update, (spell::spell_files_changed, spell::run_casts).chain().in_set(VfxSystems::Effects))
            .add_systems(Update, bolts::draw_bolts.in_set(VfxSystems::Draw));
    }
}
