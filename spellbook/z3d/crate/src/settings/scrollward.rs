//! Scrollward's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `scrollward.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Scrollward {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub zone_radius: f32,
    pub unroll_time: f32,
    pub hold_time: f32,
    pub wind_time: f32,
    pub payout_seed: f32,
    pub payout_end: f32,
    pub rewind: f32,
    pub wind_hold: f32,
    pub scrolls: f32,
    pub ring_radius: f32,
    pub radius_jitter: f32,
    pub arc: f32,
    pub arc_phase: f32,
    pub lift: f32,
    pub lift_jitter: f32,
    pub bob: f32,
    pub bob_rate: f32,
    pub yaw_jitter: f32,
    pub roll_jitter: f32,
    pub pitch: f32,
    pub size_jitter: f32,
    pub reveal_spread: f32,
    pub tumble: f32,
    pub core: f32,
    pub paper: f32,
    pub curl_roll: f32,
    pub curl_flat: f32,
    pub spool_climb: f32,
    pub spin: f32,
    pub sheet_width: f32,
    pub sheet_length: f32,
    pub aspect: f32,
    pub thickness: f32,
    pub ambient: f32,
    pub tint_spread: f32,
    pub paper_opacity: f32,
    pub wound_shade: f32,
    pub grain: f32,
    pub grain_scale: f32,
    pub grain_angle: f32,
    pub grain_aniso: f32,
    pub fleck: f32,
    pub laid: f32,
    pub laid_pitch: f32,
    pub chain_pitch: f32,
    pub crease_glow: f32,
    pub crease_dark: f32,
    pub crease_sharp: f32,
    pub transmit: f32,
    pub transmit_power: f32,
    pub wrap: f32,
    pub sheen: f32,
    pub gloss: f32,
    pub edge: f32,
    pub color_paper: Vec3,
    pub color_shade: Vec3,
    pub color_transmit: Vec3,
    pub color_crease: Vec3,
    pub ink: f32,
    pub ink_rows: f32,
    pub ink_cols: f32,
    pub ink_fill: f32,
    pub ink_weight: f32,
    pub ink_margin: f32,
    pub ink_seed: f32,
    pub ink_ghost: f32,
    pub color_ink: Vec3,
    pub dust_rate: f32,
    pub dust_burst: f32,
    pub dust_size: f32,
    pub dust_lifetime: f32,
    pub dust_speed: f32,
    pub dust_rise: f32,
    pub dust_spread: f32,
    pub dust_opacity: f32,
    pub dust_turbulence: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub flake_rate: f32,
    pub flake_burst: f32,
    pub flake_size: f32,
    pub flake_lifetime: f32,
    pub flake_speed: f32,
    pub flake_gravity: f32,
    pub flake_spin: f32,
    pub flake_spread: f32,
    pub color_flake_a: Vec3,
    pub color_flake_b: Vec3,
    pub color_flake_c: Vec3,
    pub color_flake_d: Vec3,
    pub mark_count: f32,
    pub mark_radius: f32,
    pub mark_life: f32,
    pub mark_intensity: f32,
    pub color_mark_a: Vec3,
    pub color_mark_b: Vec3,
    pub rumble: f32,
    pub stand_shake: f32,
    pub shake_duration: f32,
    pub light_color: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_height: f32,
}

impl SpellSettings for Scrollward {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.zone_radius.read(t, "zoneRadius");
        self.unroll_time.read(t, "unrollTime");
        self.hold_time.read(t, "holdTime");
        self.wind_time.read(t, "windTime");
        self.payout_seed.read(t, "payoutSeed");
        self.payout_end.read(t, "payoutEnd");
        self.rewind.read(t, "rewind");
        self.wind_hold.read(t, "windHold");
        self.scrolls.read(t, "scrolls");
        self.ring_radius.read(t, "ringRadius");
        self.radius_jitter.read(t, "radiusJitter");
        self.arc.read(t, "arc");
        self.arc_phase.read(t, "arcPhase");
        self.lift.read(t, "lift");
        self.lift_jitter.read(t, "liftJitter");
        self.bob.read(t, "bob");
        self.bob_rate.read(t, "bobRate");
        self.yaw_jitter.read(t, "yawJitter");
        self.roll_jitter.read(t, "rollJitter");
        self.pitch.read(t, "pitch");
        self.size_jitter.read(t, "sizeJitter");
        self.reveal_spread.read(t, "revealSpread");
        self.tumble.read(t, "tumble");
        self.core.read(t, "core");
        self.paper.read(t, "paper");
        self.curl_roll.read(t, "curlRoll");
        self.curl_flat.read(t, "curlFlat");
        self.spool_climb.read(t, "spoolClimb");
        self.spin.read(t, "spin");
        self.sheet_width.read(t, "sheetWidth");
        self.sheet_length.read(t, "sheetLength");
        self.aspect.read(t, "aspect");
        self.thickness.read(t, "thickness");
        self.ambient.read(t, "ambient");
        self.tint_spread.read(t, "tintSpread");
        self.paper_opacity.read(t, "paperOpacity");
        self.wound_shade.read(t, "woundShade");
        self.grain.read(t, "grain");
        self.grain_scale.read(t, "grainScale");
        self.grain_angle.read(t, "grainAngle");
        self.grain_aniso.read(t, "grainAniso");
        self.fleck.read(t, "fleck");
        self.laid.read(t, "laid");
        self.laid_pitch.read(t, "laidPitch");
        self.chain_pitch.read(t, "chainPitch");
        self.crease_glow.read(t, "creaseGlow");
        self.crease_dark.read(t, "creaseDark");
        self.crease_sharp.read(t, "creaseSharp");
        self.transmit.read(t, "transmit");
        self.transmit_power.read(t, "transmitPower");
        self.wrap.read(t, "wrap");
        self.sheen.read(t, "sheen");
        self.gloss.read(t, "gloss");
        self.edge.read(t, "edge");
        self.color_paper.read(t, "colorPaper");
        self.color_shade.read(t, "colorShade");
        self.color_transmit.read(t, "colorTransmit");
        self.color_crease.read(t, "colorCrease");
        self.ink.read(t, "ink");
        self.ink_rows.read(t, "inkRows");
        self.ink_cols.read(t, "inkCols");
        self.ink_fill.read(t, "inkFill");
        self.ink_weight.read(t, "inkWeight");
        self.ink_margin.read(t, "inkMargin");
        self.ink_seed.read(t, "inkSeed");
        self.ink_ghost.read(t, "inkGhost");
        self.color_ink.read(t, "colorInk");
        self.dust_rate.read(t, "dustRate");
        self.dust_burst.read(t, "dustBurst");
        self.dust_size.read(t, "dustSize");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_rise.read(t, "dustRise");
        self.dust_spread.read(t, "dustSpread");
        self.dust_opacity.read(t, "dustOpacity");
        self.dust_turbulence.read(t, "dustTurbulence");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.flake_rate.read(t, "flakeRate");
        self.flake_burst.read(t, "flakeBurst");
        self.flake_size.read(t, "flakeSize");
        self.flake_lifetime.read(t, "flakeLifetime");
        self.flake_speed.read(t, "flakeSpeed");
        self.flake_gravity.read(t, "flakeGravity");
        self.flake_spin.read(t, "flakeSpin");
        self.flake_spread.read(t, "flakeSpread");
        self.color_flake_a.read(t, "colorFlakeA");
        self.color_flake_b.read(t, "colorFlakeB");
        self.color_flake_c.read(t, "colorFlakeC");
        self.color_flake_d.read(t, "colorFlakeD");
        self.mark_count.read(t, "markCount");
        self.mark_radius.read(t, "markRadius");
        self.mark_life.read(t, "markLife");
        self.mark_intensity.read(t, "markIntensity");
        self.color_mark_a.read(t, "colorMarkA");
        self.color_mark_b.read(t, "colorMarkB");
        self.rumble.read(t, "rumble");
        self.stand_shake.read(t, "standShake");
        self.shake_duration.read(t, "shakeDuration");
        self.light_color.read(t, "lightColor");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_height.read(t, "lightHeight");
    }
    fn speed(&self) -> f32 {
        self.speed
    }
    fn range(&self) -> f32 {
        self.range
    }
    fn min_range(&self) -> f32 {
        self.min_range
    }
    fn cooldown(&self) -> f32 {
        self.cooldown
    }
    fn zone_radius(&self) -> f32 {
        self.zone_radius
    }
    fn light_color(&self) -> Vec3 {
        self.light_color
    }
    fn light_intensity(&self) -> f32 {
        self.light_intensity
    }
    fn light_radius(&self) -> f32 {
        self.light_radius
    }
}
