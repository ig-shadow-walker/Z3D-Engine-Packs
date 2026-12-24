//! Soul Tether's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `soulchain.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Soulchain {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub end_height: f32,
    pub chain_sag: f32,
    pub chain_sag_held: f32,
    pub chain_curve: f32,
    pub chain_swing: f32,
    pub chain_swing_speed: f32,
    pub taut_time: f32,
    pub link_length: f32,
    pub link_width: f32,
    pub link_thickness: f32,
    pub link_overlap: f32,
    pub link_twist: f32,
    pub link_opacity: f32,
    pub rattle_amp: f32,
    pub rattle_sway: f32,
    pub rattle_rate: f32,
    pub rattle_decay: f32,
    pub iron_rough: f32,
    pub iron_metal: f32,
    pub iron_pit: f32,
    pub iron_pit_scale: f32,
    pub iron_env: f32,
    pub soul_glow: f32,
    pub soul_inner: f32,
    pub soul_pulse: f32,
    pub soul_pulse_scale: f32,
    pub soul_pulse_speed: f32,
    pub ghost_rim: f32,
    pub ghost_rim_power: f32,
    pub break_glow: f32,
    pub color_iron: Vec3,
    pub color_iron_deep: Vec3,
    pub color_soul: Vec3,
    pub color_ghost: Vec3,
    pub color_break: Vec3,
    pub break_rate: f32,
    pub break_speed: f32,
    pub break_spread: f32,
    pub break_gravity: f32,
    pub break_spin: f32,
    pub break_life: f32,
    pub tether_count: f32,
    pub tether_spread: f32,
    pub tether_width: f32,
    pub tether_glow_width: f32,
    pub tether_glow_opacity: f32,
    pub tether_kink: f32,
    pub tether_jitter: f32,
    pub tether_jitter_scale: f32,
    pub tether_octaves: f32,
    pub tether_jitter_falloff: f32,
    pub tether_crawl: f32,
    pub tether_pinch: f32,
    pub tether_restrike: f32,
    pub tether_flicker: f32,
    pub tether_flicker_speed: f32,
    pub tether_strand_flash: f32,
    pub tether_core_sharp: f32,
    pub tether_glow_falloff: f32,
    pub tether_soft_fade: f32,
    pub tether_tip_length: f32,
    pub tether_tip_glow: f32,
    pub tether_opacity: f32,
    pub tether_glow: f32,
    pub color_tether_core: Vec3,
    pub color_tether_inner: Vec3,
    pub color_tether_outer: Vec3,
    pub color_tether_halo: Vec3,
    pub fray_count: f32,
    pub fray_angle: f32,
    pub fray_length: f32,
    pub fray_falloff: f32,
    pub fray_spread: f32,
    pub fray_start: f32,
    pub fray_sag: f32,
    pub fray_fork_bias: f32,
    pub fray_reach: f32,
    pub fray_kink: f32,
    pub fray_width: f32,
    pub fray_dim: f32,
    pub snap_shake: f32,
    pub shake_duration: f32,
    pub snap_flash: f32,
    pub rumble: f32,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub shock_radius: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_shock_a: Vec3,
    pub color_shock_b: Vec3,
    pub color_snap_flash: Vec3,
    pub shard_per_break: f32,
    pub shard_size: f32,
    pub shard_speed: f32,
    pub shard_lifetime: f32,
    pub shard_gravity: f32,
    pub color_shard_a: Vec3,
    pub color_shard_b: Vec3,
    pub color_shard_c: Vec3,
    pub color_shard_d: Vec3,
    pub mote_rate: f32,
    pub mote_size: f32,
    pub mote_speed: f32,
    pub mote_lifetime: f32,
    pub mote_rise: f32,
    pub mote_turbulence: f32,
    pub color_mote_a: Vec3,
    pub color_mote_b: Vec3,
    pub color_mote_c: Vec3,
    pub color_mote_d: Vec3,
    pub haze_rate: f32,
    pub haze_size: f32,
    pub haze_speed: f32,
    pub haze_lifetime: f32,
    pub haze_opacity: f32,
    pub haze_rise: f32,
    pub color_haze_a: Vec3,
    pub color_haze_b: Vec3,
    pub color_haze_c: Vec3,
    pub color_haze_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Soulchain {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.end_height.read(t, "endHeight");
        self.chain_sag.read(t, "chainSag");
        self.chain_sag_held.read(t, "chainSagHeld");
        self.chain_curve.read(t, "chainCurve");
        self.chain_swing.read(t, "chainSwing");
        self.chain_swing_speed.read(t, "chainSwingSpeed");
        self.taut_time.read(t, "tautTime");
        self.link_length.read(t, "linkLength");
        self.link_width.read(t, "linkWidth");
        self.link_thickness.read(t, "linkThickness");
        self.link_overlap.read(t, "linkOverlap");
        self.link_twist.read(t, "linkTwist");
        self.link_opacity.read(t, "linkOpacity");
        self.rattle_amp.read(t, "rattleAmp");
        self.rattle_sway.read(t, "rattleSway");
        self.rattle_rate.read(t, "rattleRate");
        self.rattle_decay.read(t, "rattleDecay");
        self.iron_rough.read(t, "ironRough");
        self.iron_metal.read(t, "ironMetal");
        self.iron_pit.read(t, "ironPit");
        self.iron_pit_scale.read(t, "ironPitScale");
        self.iron_env.read(t, "ironEnv");
        self.soul_glow.read(t, "soulGlow");
        self.soul_inner.read(t, "soulInner");
        self.soul_pulse.read(t, "soulPulse");
        self.soul_pulse_scale.read(t, "soulPulseScale");
        self.soul_pulse_speed.read(t, "soulPulseSpeed");
        self.ghost_rim.read(t, "ghostRim");
        self.ghost_rim_power.read(t, "ghostRimPower");
        self.break_glow.read(t, "breakGlow");
        self.color_iron.read(t, "colorIron");
        self.color_iron_deep.read(t, "colorIronDeep");
        self.color_soul.read(t, "colorSoul");
        self.color_ghost.read(t, "colorGhost");
        self.color_break.read(t, "colorBreak");
        self.break_rate.read(t, "breakRate");
        self.break_speed.read(t, "breakSpeed");
        self.break_spread.read(t, "breakSpread");
        self.break_gravity.read(t, "breakGravity");
        self.break_spin.read(t, "breakSpin");
        self.break_life.read(t, "breakLife");
        self.tether_count.read(t, "tetherCount");
        self.tether_spread.read(t, "tetherSpread");
        self.tether_width.read(t, "tetherWidth");
        self.tether_glow_width.read(t, "tetherGlowWidth");
        self.tether_glow_opacity.read(t, "tetherGlowOpacity");
        self.tether_kink.read(t, "tetherKink");
        self.tether_jitter.read(t, "tetherJitter");
        self.tether_jitter_scale.read(t, "tetherJitterScale");
        self.tether_octaves.read(t, "tetherOctaves");
        self.tether_jitter_falloff.read(t, "tetherJitterFalloff");
        self.tether_crawl.read(t, "tetherCrawl");
        self.tether_pinch.read(t, "tetherPinch");
        self.tether_restrike.read(t, "tetherRestrike");
        self.tether_flicker.read(t, "tetherFlicker");
        self.tether_flicker_speed.read(t, "tetherFlickerSpeed");
        self.tether_strand_flash.read(t, "tetherStrandFlash");
        self.tether_core_sharp.read(t, "tetherCoreSharp");
        self.tether_glow_falloff.read(t, "tetherGlowFalloff");
        self.tether_soft_fade.read(t, "tetherSoftFade");
        self.tether_tip_length.read(t, "tetherTipLength");
        self.tether_tip_glow.read(t, "tetherTipGlow");
        self.tether_opacity.read(t, "tetherOpacity");
        self.tether_glow.read(t, "tetherGlow");
        self.color_tether_core.read(t, "colorTetherCore");
        self.color_tether_inner.read(t, "colorTetherInner");
        self.color_tether_outer.read(t, "colorTetherOuter");
        self.color_tether_halo.read(t, "colorTetherHalo");
        self.fray_count.read(t, "frayCount");
        self.fray_angle.read(t, "frayAngle");
        self.fray_length.read(t, "frayLength");
        self.fray_falloff.read(t, "frayFalloff");
        self.fray_spread.read(t, "fraySpread");
        self.fray_start.read(t, "frayStart");
        self.fray_sag.read(t, "fraySag");
        self.fray_fork_bias.read(t, "frayForkBias");
        self.fray_reach.read(t, "frayReach");
        self.fray_kink.read(t, "frayKink");
        self.fray_width.read(t, "frayWidth");
        self.fray_dim.read(t, "frayDim");
        self.snap_shake.read(t, "snapShake");
        self.shake_duration.read(t, "shakeDuration");
        self.snap_flash.read(t, "snapFlash");
        self.rumble.read(t, "rumble");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.shock_radius.read(t, "shockRadius");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_shock_a.read(t, "colorShockA");
        self.color_shock_b.read(t, "colorShockB");
        self.color_snap_flash.read(t, "colorSnapFlash");
        self.shard_per_break.read(t, "shardPerBreak");
        self.shard_size.read(t, "shardSize");
        self.shard_speed.read(t, "shardSpeed");
        self.shard_lifetime.read(t, "shardLifetime");
        self.shard_gravity.read(t, "shardGravity");
        self.color_shard_a.read(t, "colorShardA");
        self.color_shard_b.read(t, "colorShardB");
        self.color_shard_c.read(t, "colorShardC");
        self.color_shard_d.read(t, "colorShardD");
        self.mote_rate.read(t, "moteRate");
        self.mote_size.read(t, "moteSize");
        self.mote_speed.read(t, "moteSpeed");
        self.mote_lifetime.read(t, "moteLifetime");
        self.mote_rise.read(t, "moteRise");
        self.mote_turbulence.read(t, "moteTurbulence");
        self.color_mote_a.read(t, "colorMoteA");
        self.color_mote_b.read(t, "colorMoteB");
        self.color_mote_c.read(t, "colorMoteC");
        self.color_mote_d.read(t, "colorMoteD");
        self.haze_rate.read(t, "hazeRate");
        self.haze_size.read(t, "hazeSize");
        self.haze_speed.read(t, "hazeSpeed");
        self.haze_lifetime.read(t, "hazeLifetime");
        self.haze_opacity.read(t, "hazeOpacity");
        self.haze_rise.read(t, "hazeRise");
        self.color_haze_a.read(t, "colorHazeA");
        self.color_haze_b.read(t, "colorHazeB");
        self.color_haze_c.read(t, "colorHazeC");
        self.color_haze_d.read(t, "colorHazeD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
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
