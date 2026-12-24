//! Rolling Ruin's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `boulder.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Boulder {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub hold_time: f32,
    pub rut_fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub radius: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub path_curve: f32,
    pub flash: f32,
    pub rock_detail: f32,
    pub rock_lumps: f32,
    pub rock_lump_scale: f32,
    pub rock_rough: f32,
    pub rock_cuts: f32,
    pub rock_cut_depth: f32,
    pub rock_craters: f32,
    pub rock_crater_depth: f32,
    pub color_rock: Vec3,
    pub load_speed: f32,
    pub load_curve: f32,
    pub load_peak: f32,
    pub rut_width: f32,
    pub rut_depth: f32,
    pub rut_sharp: f32,
    pub rut_chatter: f32,
    pub rut_chatter_depth: f32,
    pub rut_spoil: f32,
    pub rut_spoil_width: f32,
    pub rut_sample_blend: f32,
    pub rut_samples: f32,
    pub rut_drift: f32,
    pub rut_edge: f32,
    pub rut_ragged: f32,
    pub rut_ragged_scale: f32,
    pub rut_warp: f32,
    pub rut_relief: f32,
    pub rut_normal_step: f32,
    pub rut_ambient: f32,
    pub rut_wrap: f32,
    pub rut_specular: f32,
    pub rut_gloss: f32,
    pub rut_parallax: f32,
    pub rut_emissive: f32,
    pub rut_opacity: f32,
    pub rut_depth_fade: f32,
    pub rut_height: f32,
    pub color_rut_base: Vec3,
    pub color_rut_edge: Vec3,
    pub color_rut_churn: Vec3,
    pub color_rut_deep: Vec3,
    pub debris_count: f32,
    pub debris_size: f32,
    pub debris_size_jitter: f32,
    pub debris_speed: f32,
    pub debris_speed_jitter: f32,
    pub debris_spread: f32,
    pub debris_up: f32,
    pub debris_inherit: f32,
    pub debris_scatter: f32,
    pub debris_height: f32,
    pub debris_gravity: f32,
    pub debris_drag: f32,
    pub debris_shrink: f32,
    pub debris_shrink_power: f32,
    pub debris_spin: f32,
    pub debris_spin_jitter: f32,
    pub debris_floor_spin: f32,
    pub debris_lifetime: f32,
    pub chunk_glow: f32,
    pub chunk_rim: f32,
    pub chunk_rim_power: f32,
    pub chunk_shade: f32,
    pub chunk_ambient: f32,
    pub chunk_fade_start: f32,
    pub chunk_soft: f32,
    pub color_chunk_a: Vec3,
    pub color_chunk_b: Vec3,
    pub color_chunk_edge: Vec3,
    pub color_chunk_tint: Vec3,
    pub dust_rate: f32,
    pub dust_size: f32,
    pub dust_speed: f32,
    pub dust_lifetime: f32,
    pub dust_opacity: f32,
    pub dust_rise: f32,
    pub dust_turbulence: f32,
    pub dust_height: f32,
    pub dust_back: f32,
    pub color_dust_a: Vec3,
    pub color_dust_b: Vec3,
    pub color_dust_c: Vec3,
    pub color_dust_d: Vec3,
    pub chip_rate: f32,
    pub chip_size: f32,
    pub chip_speed: f32,
    pub chip_lifetime: f32,
    pub chip_gravity: f32,
    pub chip_spray: f32,
    pub chip_back: f32,
    pub color_chip_a: Vec3,
    pub color_chip_b: Vec3,
    pub color_chip_c: Vec3,
    pub color_chip_d: Vec3,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_chips: f32,
    pub burst_dust: f32,
    pub crack_radius: f32,
    pub crack_width: f32,
    pub crack_life: f32,
    pub crack_intensity: f32,
    pub impact_dust: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub color_flash: Vec3,
    pub rumble: f32,
    pub settle_rumble: f32,
    pub settle_dust: f32,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub light_height: f32,
}

impl SpellSettings for Boulder {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.hold_time.read(t, "holdTime");
        self.rut_fade_time.read(t, "rutFadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.radius.read(t, "radius");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.path_curve.read(t, "pathCurve");
        self.flash.read(t, "flash");
        self.rock_detail.read(t, "rockDetail");
        self.rock_lumps.read(t, "rockLumps");
        self.rock_lump_scale.read(t, "rockLumpScale");
        self.rock_rough.read(t, "rockRough");
        self.rock_cuts.read(t, "rockCuts");
        self.rock_cut_depth.read(t, "rockCutDepth");
        self.rock_craters.read(t, "rockCraters");
        self.rock_crater_depth.read(t, "rockCraterDepth");
        self.color_rock.read(t, "colorRock");
        self.load_speed.read(t, "loadSpeed");
        self.load_curve.read(t, "loadCurve");
        self.load_peak.read(t, "loadPeak");
        self.rut_width.read(t, "rutWidth");
        self.rut_depth.read(t, "rutDepth");
        self.rut_sharp.read(t, "rutSharp");
        self.rut_chatter.read(t, "rutChatter");
        self.rut_chatter_depth.read(t, "rutChatterDepth");
        self.rut_spoil.read(t, "rutSpoil");
        self.rut_spoil_width.read(t, "rutSpoilWidth");
        self.rut_sample_blend.read(t, "rutSampleBlend");
        self.rut_samples.read(t, "rutSamples");
        self.rut_drift.read(t, "rutDrift");
        self.rut_edge.read(t, "rutEdge");
        self.rut_ragged.read(t, "rutRagged");
        self.rut_ragged_scale.read(t, "rutRaggedScale");
        self.rut_warp.read(t, "rutWarp");
        self.rut_relief.read(t, "rutRelief");
        self.rut_normal_step.read(t, "rutNormalStep");
        self.rut_ambient.read(t, "rutAmbient");
        self.rut_wrap.read(t, "rutWrap");
        self.rut_specular.read(t, "rutSpecular");
        self.rut_gloss.read(t, "rutGloss");
        self.rut_parallax.read(t, "rutParallax");
        self.rut_emissive.read(t, "rutEmissive");
        self.rut_opacity.read(t, "rutOpacity");
        self.rut_depth_fade.read(t, "rutDepthFade");
        self.rut_height.read(t, "rutHeight");
        self.color_rut_base.read(t, "colorRutBase");
        self.color_rut_edge.read(t, "colorRutEdge");
        self.color_rut_churn.read(t, "colorRutChurn");
        self.color_rut_deep.read(t, "colorRutDeep");
        self.debris_count.read(t, "debrisCount");
        self.debris_size.read(t, "debrisSize");
        self.debris_size_jitter.read(t, "debrisSizeJitter");
        self.debris_speed.read(t, "debrisSpeed");
        self.debris_speed_jitter.read(t, "debrisSpeedJitter");
        self.debris_spread.read(t, "debrisSpread");
        self.debris_up.read(t, "debrisUp");
        self.debris_inherit.read(t, "debrisInherit");
        self.debris_scatter.read(t, "debrisScatter");
        self.debris_height.read(t, "debrisHeight");
        self.debris_gravity.read(t, "debrisGravity");
        self.debris_drag.read(t, "debrisDrag");
        self.debris_shrink.read(t, "debrisShrink");
        self.debris_shrink_power.read(t, "debrisShrinkPower");
        self.debris_spin.read(t, "debrisSpin");
        self.debris_spin_jitter.read(t, "debrisSpinJitter");
        self.debris_floor_spin.read(t, "debrisFloorSpin");
        self.debris_lifetime.read(t, "debrisLifetime");
        self.chunk_glow.read(t, "chunkGlow");
        self.chunk_rim.read(t, "chunkRim");
        self.chunk_rim_power.read(t, "chunkRimPower");
        self.chunk_shade.read(t, "chunkShade");
        self.chunk_ambient.read(t, "chunkAmbient");
        self.chunk_fade_start.read(t, "chunkFadeStart");
        self.chunk_soft.read(t, "chunkSoft");
        self.color_chunk_a.read(t, "colorChunkA");
        self.color_chunk_b.read(t, "colorChunkB");
        self.color_chunk_edge.read(t, "colorChunkEdge");
        self.color_chunk_tint.read(t, "colorChunkTint");
        self.dust_rate.read(t, "dustRate");
        self.dust_size.read(t, "dustSize");
        self.dust_speed.read(t, "dustSpeed");
        self.dust_lifetime.read(t, "dustLifetime");
        self.dust_opacity.read(t, "dustOpacity");
        self.dust_rise.read(t, "dustRise");
        self.dust_turbulence.read(t, "dustTurbulence");
        self.dust_height.read(t, "dustHeight");
        self.dust_back.read(t, "dustBack");
        self.color_dust_a.read(t, "colorDustA");
        self.color_dust_b.read(t, "colorDustB");
        self.color_dust_c.read(t, "colorDustC");
        self.color_dust_d.read(t, "colorDustD");
        self.chip_rate.read(t, "chipRate");
        self.chip_size.read(t, "chipSize");
        self.chip_speed.read(t, "chipSpeed");
        self.chip_lifetime.read(t, "chipLifetime");
        self.chip_gravity.read(t, "chipGravity");
        self.chip_spray.read(t, "chipSpray");
        self.chip_back.read(t, "chipBack");
        self.color_chip_a.read(t, "colorChipA");
        self.color_chip_b.read(t, "colorChipB");
        self.color_chip_c.read(t, "colorChipC");
        self.color_chip_d.read(t, "colorChipD");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_chips.read(t, "burstChips");
        self.burst_dust.read(t, "burstDust");
        self.crack_radius.read(t, "crackRadius");
        self.crack_width.read(t, "crackWidth");
        self.crack_life.read(t, "crackLife");
        self.crack_intensity.read(t, "crackIntensity");
        self.impact_dust.read(t, "impactDust");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.color_flash.read(t, "colorFlash");
        self.rumble.read(t, "rumble");
        self.settle_rumble.read(t, "settleRumble");
        self.settle_dust.read(t, "settleDust");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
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
