//! The spells, one module each (after Ultra Elements' spell modules). A module has a type that
//! implements [`crate::spell::Spell`] and a `kit` function that sets it up once its file is in.
//! Adding one: its module here, a line in [`make`], its id in [`SPELLS`], and its
//! `<id>.spell.toml` in both the pack's z3d/assets/spells and threejs/public/spells.

use std::sync::Arc;

use crate::spell::{Fx, SpellFile, SpellKit};

pub mod absolute_zero;
pub mod earth;
pub mod fissure;
pub mod lava_geyser;
pub mod acid;
pub mod plague_swarm;
pub mod blizzard;
pub mod ice;
pub mod black_flame;
pub mod fire_tornado;
pub mod frozen_lightning;
pub mod hybrid;
pub mod ball_lightning;
pub mod arcane;
pub mod starfall;
pub mod aurora_veil;
pub mod light;
pub mod ember_swarm;
pub mod fire;
pub mod phoenix;
pub mod lightning;
pub mod thunderstorm;
pub mod water;
pub mod tsunami;
pub mod portal;
pub mod void;
pub mod wind;
pub mod dust_devils;
pub mod solar_flare;
pub mod star;
pub mod supernova;

/// The spells this pack has, by file name.
pub const SPELLS: &[&str] = &["lightning", "ball-lightning", "thunderstorm", "fire", "phoenix", "ember-swarm", "water", "tsunami", "ice", "absolute-zero", "blizzard", "earth", "fissure", "lava-geyser", "wind", "dust-devils", "void", "portal", "light", "solar-flare", "aurora-veil", "supernova", "acid", "plague-swarm", "arcane", "starfall", "frozen-lightning", "fire-tornado", "black-flame"];

/// Sets a spell up once its file is in.
pub fn make(file: &SpellFile, fx: &mut Fx) -> Option<Arc<dyn SpellKit>> {
    Some(match file.id.as_str() {
        "lightning" => Arc::new(lightning::kit(file, fx)),
        "water" => Arc::new(water::kit(file, fx)),
        "tsunami" => Arc::new(tsunami::kit(file, fx)),
        "earth" => Arc::new(earth::kit(file, fx)),
        "fissure" => Arc::new(fissure::kit(file, fx)),
        "lava-geyser" => Arc::new(lava_geyser::kit(file, fx)),
        "acid" => Arc::new(acid::kit(file, fx)),
        "plague-swarm" => Arc::new(plague_swarm::kit(file, fx)),
        "void" => Arc::new(void::kit(file, fx)),
        "portal" => Arc::new(portal::kit(file, fx)),
        "fire" => Arc::new(fire::kit(file, fx)),
        "ember-swarm" => Arc::new(ember_swarm::kit(file, fx)),
        "phoenix" => Arc::new(phoenix::kit(file, fx)),
        "ice" => Arc::new(ice::kit(file, fx)),
        "absolute-zero" => Arc::new(absolute_zero::kit(file, fx)),
        "blizzard" => Arc::new(blizzard::kit(file, fx)),
        "black-flame" => Arc::new(black_flame::kit(file, fx)),
        "ball-lightning" => Arc::new(ball_lightning::kit(file, fx)),
        "solar-flare" => Arc::new(solar_flare::kit(file, fx)),
        "supernova" => Arc::new(supernova::kit(file, fx)),
        "arcane" => Arc::new(arcane::kit(file, fx)),
        "light" => Arc::new(light::kit(file, fx)),
        "aurora-veil" => Arc::new(aurora_veil::kit(file, fx)),
        "wind" => Arc::new(wind::kit(file, fx)),
        "dust-devils" => Arc::new(dust_devils::kit(file, fx)),
        "fire-tornado" => Arc::new(fire_tornado::kit(file, fx)),
        "starfall" => Arc::new(starfall::kit(file, fx)),
        "frozen-lightning" => Arc::new(frozen_lightning::kit(file, fx)),
        "thunderstorm" => Arc::new(thunderstorm::kit(file, fx)),
        _ => return None,
    })
}
