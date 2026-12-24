//! Spells' settings. Each spell's numbers and colours live in its `<id>.spell.toml` (the same
//! file the three.js half reads); here each has a struct with a field per setting, so a spell's
//! code reads `s.zone_radius`, not a table. A file that changes while the game runs reaches
//! casts that are already standing.

use bevy::math::Vec3;
use bevy::prelude::*;

// The spells' structs, one module each (`pub mod ice; … pub use self::{ice::Ice, …};`).
include!("generated.rs");

/// One spell's settings: a struct with a field per setting of its file.
pub trait SpellSettings: Default + Clone + Send + Sync + 'static {
    /// Takes every setting the table has (a missing one keeps its value).
    fn apply(&mut self, t: &toml::Table);
    /// Metres a second the cast's front travels.
    fn speed(&self) -> f32 {
        20.0
    }
    /// The furthest it reaches, and the nearest, in metres.
    fn range(&self) -> f32 {
        14.0
    }
    fn min_range(&self) -> f32 {
        0.0
    }
    /// Seconds between casts.
    fn cooldown(&self) -> f32 {
        1.0
    }
    /// An area cast's radius in metres (0 for a line cast).
    fn zone_radius(&self) -> f32 {
        0.0
    }
    fn light_color(&self) -> Vec3 {
        Vec3::ONE
    }
    fn light_intensity(&self) -> f32 {
        0.0
    }
    fn light_radius(&self) -> f32 {
        8.0
    }
}

/// A setting's type: a number, a colour (`"#rrggbb"`, kept as linear RGB), a switch or a word.
pub trait Read {
    fn read(&mut self, t: &toml::Table, key: &str);
}

impl Read for f32 {
    fn read(&mut self, t: &toml::Table, key: &str) {
        match t.get(key) {
            Some(toml::Value::Float(f)) => *self = *f as f32,
            Some(toml::Value::Integer(i)) => *self = *i as f32,
            _ => {}
        }
    }
}

impl Read for bool {
    fn read(&mut self, t: &toml::Table, key: &str) {
        if let Some(toml::Value::Boolean(b)) = t.get(key) {
            *self = *b;
        }
    }
}

impl Read for String {
    fn read(&mut self, t: &toml::Table, key: &str) {
        if let Some(toml::Value::String(s)) = t.get(key) {
            *self = s.clone();
        }
    }
}

impl Read for Vec3 {
    fn read(&mut self, t: &toml::Table, key: &str) {
        if let Some(c) = t.get(key).and_then(|v| v.as_str()).and_then(hex) {
            *self = c;
        }
    }
}

/// `#rrggbb` as linear RGB (what three.js's `new Color("#rrggbb")` holds).
pub fn hex(text: &str) -> Option<Vec3> {
    let h = text.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(h, 16).ok()?;
    let c = Color::srgb_u8((n >> 16) as u8, (n >> 8) as u8, n as u8).to_linear();
    Some(Vec3::new(c.red, c.green, c.blue))
}

/// Multipliers over every spell at once (the reference's global settings): 1 is as each spell's
/// file says. A game sets them to taste, or for players' comfort settings.
#[derive(Resource, Reflect, Debug, Clone)]
#[reflect(Resource)]
pub struct SpellbookSettings {
    /// How fast casts' fronts travel.
    pub speed: f32,
    /// How long spells stand.
    pub lifetime: f32,
    /// How bright glowing parts are.
    pub glow: f32,
    pub shader_intensity: f32,
    pub noise_strength: f32,
    pub noise_frequency: f32,
    pub noise_speed: f32,
    pub turbulence: f32,
    pub randomness: f32,
    pub particle_count: f32,
    pub particle_lifetime: f32,
    pub particle_speed: f32,
    pub particle_size: f32,
    pub emission_rate: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub distortion: f32,
    pub fresnel: f32,
    pub opacity: f32,
    pub animation_speed: f32,
    /// How much spells shake the camera (0: none).
    pub camera_shake: f32,
    pub explosion_intensity: f32,
    /// How strong spells' screen flashes are (0: none).
    pub flash: f32,
    /// The most casts at once: one more retires the oldest.
    pub max_casts: usize,
}

impl Default for SpellbookSettings {
    fn default() -> Self {
        SpellbookSettings {
            speed: 1.0,
            lifetime: 1.0,
            glow: 1.0,
            shader_intensity: 1.0,
            noise_strength: 1.0,
            noise_frequency: 1.0,
            noise_speed: 1.0,
            turbulence: 1.0,
            randomness: 1.0,
            particle_count: 1.0,
            particle_lifetime: 1.0,
            particle_speed: 1.0,
            particle_size: 1.0,
            emission_rate: 1.0,
            light_intensity: 1.0,
            light_radius: 1.0,
            distortion: 1.0,
            fresnel: 1.0,
            opacity: 1.0,
            animation_speed: 1.0,
            camera_shake: 1.0,
            explosion_intensity: 1.0,
            flash: 1.0,
            max_casts: 8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spell_file_fills_its_struct() {
        let text = include_str!("../../../assets/spells/featherfall.spell.toml");
        let table: toml::Table = text.parse().unwrap();
        let mut s = Featherfall::default();
        s.apply(table["settings"].as_table().unwrap());
        assert_eq!(s.count, 190.0);
        assert_eq!(s.zone_radius(), 5.2);
        assert_eq!(s.cast_anim, "cast3");
        // #ffffff is white and #000000 black; a mid grey is darker in linear light.
        assert_eq!(hex("#ffffff"), Some(Vec3::ONE));
        let grey = hex("#808080").unwrap();
        assert!((grey.x - 0.2159).abs() < 1e-3, "{grey}");
        assert!(s.light_color().max_element() > 0.0);
    }
}
