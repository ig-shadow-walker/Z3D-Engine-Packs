//! Paper Storm's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `origami.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Origami {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub open_time: f32,
    pub hold_time: f32,
    pub sink_time: f32,
    pub sheets: f32,
    pub spread: f32,
    pub stretch: f32,
    pub lift: f32,
    pub lift_jitter: f32,
    pub bob: f32,
    pub bob_rate: f32,
    pub overrun: f32,
    pub sink: f32,
    pub fly_pitch: f32,
    pub open_pitch: f32,
    pub yaw_jitter: f32,
    pub roll_jitter: f32,
    pub open_roll: f32,
    pub tumble: f32,
    pub reveal_spread: f32,
    pub fold_stagger: f32,
    pub fold_gain: f32,
    pub hinge: f32,
    pub stage_ease: f32,
    pub open_lift: f32,
    pub sheet_width: f32,
    pub sheet_length: f32,
    pub aspect: f32,
    pub size_jitter: f32,
    pub thickness: f32,
    pub ambient: f32,
    pub tint_spread: f32,
    pub paper_opacity: f32,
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
    pub scraps: f32,
    pub scrap_size: f32,
    pub scrap_aspect: f32,
    pub scrap_size_jitter: f32,
    pub scrap_curl: f32,
    pub scrap_lattice_x: f32,
    pub scrap_lattice_y: f32,
    pub scrap_lattice_z: f32,
    pub scrap_spacing: f32,
    pub scrap_spacing_up: f32,
    pub scrap_jitter: f32,
    pub scrap_lag: f32,
    pub scrap_churn: f32,
    pub scrap_breathe: f32,
    pub scrap_breathe_rate: f32,
    pub scrap_wander: f32,
    pub scrap_wander_scale: f32,
    pub scrap_wander_speed: f32,
    pub scrap_gather: f32,
    pub scrap_rise: f32,
    pub scrap_end: f32,
    pub scrap_bank: f32,
    pub scrap_bank_max: f32,
    pub scrap_edge_stretch: f32,
    pub scrap_reveal_spread: f32,
    pub scrap_tint: f32,
    pub scrap_tint_jitter: f32,
    pub scrap_tint_along: f32,
    pub scrap_opacity: f32,
    pub scrap_glow: f32,
    pub scrap_soft_fade: f32,
    pub color_scrap_a: Vec3,
    pub color_scrap_b: Vec3,
    pub color_scrap_c: Vec3,
    pub color_scrap_d: Vec3,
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
    pub chaff_rate: f32,
    pub chaff_burst: f32,
    pub chaff_size: f32,
    pub chaff_lifetime: f32,
    pub chaff_speed: f32,
    pub chaff_gravity: f32,
    pub chaff_spin: f32,
    pub chaff_spread: f32,
    pub color_chaff_a: Vec3,
    pub color_chaff_b: Vec3,
    pub color_chaff_c: Vec3,
    pub color_chaff_d: Vec3,
    pub ring_radius: f32,
    pub ring_life: f32,
    pub ring_intensity: f32,
    pub color_ring_a: Vec3,
    pub color_ring_b: Vec3,
    pub rumble: f32,
    pub open_shake: f32,
    pub shake_duration: f32,
    pub light_color: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
}

impl SpellSettings for Origami {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.open_time.read(t, "openTime");
        self.hold_time.read(t, "holdTime");
        self.sink_time.read(t, "sinkTime");
        self.sheets.read(t, "sheets");
        self.spread.read(t, "spread");
        self.stretch.read(t, "stretch");
        self.lift.read(t, "lift");
        self.lift_jitter.read(t, "liftJitter");
        self.bob.read(t, "bob");
        self.bob_rate.read(t, "bobRate");
        self.overrun.read(t, "overrun");
        self.sink.read(t, "sink");
        self.fly_pitch.read(t, "flyPitch");
        self.open_pitch.read(t, "openPitch");
        self.yaw_jitter.read(t, "yawJitter");
        self.roll_jitter.read(t, "rollJitter");
        self.open_roll.read(t, "openRoll");
        self.tumble.read(t, "tumble");
        self.reveal_spread.read(t, "revealSpread");
        self.fold_stagger.read(t, "foldStagger");
        self.fold_gain.read(t, "foldGain");
        self.hinge.read(t, "hinge");
        self.stage_ease.read(t, "stageEase");
        self.open_lift.read(t, "openLift");
        self.sheet_width.read(t, "sheetWidth");
        self.sheet_length.read(t, "sheetLength");
        self.aspect.read(t, "aspect");
        self.size_jitter.read(t, "sizeJitter");
        self.thickness.read(t, "thickness");
        self.ambient.read(t, "ambient");
        self.tint_spread.read(t, "tintSpread");
        self.paper_opacity.read(t, "paperOpacity");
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
        self.scraps.read(t, "scraps");
        self.scrap_size.read(t, "scrapSize");
        self.scrap_aspect.read(t, "scrapAspect");
        self.scrap_size_jitter.read(t, "scrapSizeJitter");
        self.scrap_curl.read(t, "scrapCurl");
        self.scrap_lattice_x.read(t, "scrapLatticeX");
        self.scrap_lattice_y.read(t, "scrapLatticeY");
        self.scrap_lattice_z.read(t, "scrapLatticeZ");
        self.scrap_spacing.read(t, "scrapSpacing");
        self.scrap_spacing_up.read(t, "scrapSpacingUp");
        self.scrap_jitter.read(t, "scrapJitter");
        self.scrap_lag.read(t, "scrapLag");
        self.scrap_churn.read(t, "scrapChurn");
        self.scrap_breathe.read(t, "scrapBreathe");
        self.scrap_breathe_rate.read(t, "scrapBreatheRate");
        self.scrap_wander.read(t, "scrapWander");
        self.scrap_wander_scale.read(t, "scrapWanderScale");
        self.scrap_wander_speed.read(t, "scrapWanderSpeed");
        self.scrap_gather.read(t, "scrapGather");
        self.scrap_rise.read(t, "scrapRise");
        self.scrap_end.read(t, "scrapEnd");
        self.scrap_bank.read(t, "scrapBank");
        self.scrap_bank_max.read(t, "scrapBankMax");
        self.scrap_edge_stretch.read(t, "scrapEdgeStretch");
        self.scrap_reveal_spread.read(t, "scrapRevealSpread");
        self.scrap_tint.read(t, "scrapTint");
        self.scrap_tint_jitter.read(t, "scrapTintJitter");
        self.scrap_tint_along.read(t, "scrapTintAlong");
        self.scrap_opacity.read(t, "scrapOpacity");
        self.scrap_glow.read(t, "scrapGlow");
        self.scrap_soft_fade.read(t, "scrapSoftFade");
        self.color_scrap_a.read(t, "colorScrapA");
        self.color_scrap_b.read(t, "colorScrapB");
        self.color_scrap_c.read(t, "colorScrapC");
        self.color_scrap_d.read(t, "colorScrapD");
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
        self.chaff_rate.read(t, "chaffRate");
        self.chaff_burst.read(t, "chaffBurst");
        self.chaff_size.read(t, "chaffSize");
        self.chaff_lifetime.read(t, "chaffLifetime");
        self.chaff_speed.read(t, "chaffSpeed");
        self.chaff_gravity.read(t, "chaffGravity");
        self.chaff_spin.read(t, "chaffSpin");
        self.chaff_spread.read(t, "chaffSpread");
        self.color_chaff_a.read(t, "colorChaffA");
        self.color_chaff_b.read(t, "colorChaffB");
        self.color_chaff_c.read(t, "colorChaffC");
        self.color_chaff_d.read(t, "colorChaffD");
        self.ring_radius.read(t, "ringRadius");
        self.ring_life.read(t, "ringLife");
        self.ring_intensity.read(t, "ringIntensity");
        self.color_ring_a.read(t, "colorRingA");
        self.color_ring_b.read(t, "colorRingB");
        self.rumble.read(t, "rumble");
        self.open_shake.read(t, "openShake");
        self.shake_duration.read(t, "shakeDuration");
        self.light_color.read(t, "lightColor");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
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
