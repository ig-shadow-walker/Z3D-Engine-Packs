//! Mycelial Web's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `mycelium.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Mycelium {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub creep_time: f32,
    pub hold_time: f32,
    pub rot_time: f32,
    pub lane_half_width: f32,
    pub lane_taper: f32,
    pub lane_back: f32,
    pub lane_edge: f32,
    pub lane_ragged: f32,
    pub lane_ragged_scale: f32,
    pub lane_warp: f32,
    pub creep_reach: f32,
    pub die_back: f32,
    pub seep_height: f32,
    pub web_cell: f32,
    pub web_stretch: f32,
    pub web_jitter: f32,
    pub web_core: f32,
    pub web_spread: f32,
    pub web_depth_min: f32,
    pub web_depth_max: f32,
    pub web_depth_pitch: f32,
    pub web_absorb: f32,
    pub web_parallax: f32,
    pub web_branch: f32,
    pub web_branch_scale: f32,
    pub pulse_spacing: f32,
    pub pulse_speed: f32,
    pub pulse_sharp: f32,
    pub pulse_gain: f32,
    pub stone_step: f32,
    pub seam_level: f32,
    pub seam_width: f32,
    pub seam_weight: f32,
    pub seam_relief: f32,
    pub seam_glow: f32,
    pub pore_pitch: f32,
    pub pore_cut: f32,
    pub pore_weight: f32,
    pub polish_seal: f32,
    pub stone_bleed: f32,
    pub seep_emissive: f32,
    pub seep_opacity: f32,
    pub seep_depth_fade: f32,
    pub color_seep_deep: Vec3,
    pub color_seep_shallow: Vec3,
    pub color_seep_pulse: Vec3,
    pub color_seep_seam: Vec3,
    pub damp_radius: f32,
    pub damp_height: f32,
    pub damp_edge: f32,
    pub damp_ragged: f32,
    pub damp_ragged_scale: f32,
    pub damp_warp: f32,
    pub damp_relief: f32,
    pub damp_ambient: f32,
    pub damp_specular: f32,
    pub damp_gloss: f32,
    pub damp_cell: f32,
    pub damp_lift: f32,
    pub damp_depth: f32,
    pub damp_flow: f32,
    pub damp_detail: f32,
    pub damp_speed: f32,
    pub damp_wind_angle: f32,
    pub damp_emissive: f32,
    pub damp_opacity: f32,
    pub damp_depth_fade: f32,
    pub color_damp_base: Vec3,
    pub color_damp_edge: Vec3,
    pub color_damp_glow: Vec3,
    pub color_damp_deep: Vec3,
    pub spore_rate: f32,
    pub spore_birth_height: f32,
    pub spore_rise: f32,
    pub spore_drag: f32,
    pub spore_sag: f32,
    pub spore_size: f32,
    pub spore_lifetime: f32,
    pub spore_spread: f32,
    pub spore_speed_variance: f32,
    pub spore_turbulence: f32,
    pub spore_glow: f32,
    pub puff_rate: f32,
    pub puff_spores: f32,
    pub color_spore_a: Vec3,
    pub color_spore_b: Vec3,
    pub color_spore_c: Vec3,
    pub color_spore_d: Vec3,
    pub vapour_rate: f32,
    pub vapour_birth_height: f32,
    pub vapour_size: f32,
    pub vapour_speed: f32,
    pub vapour_lifetime: f32,
    pub vapour_rise: f32,
    pub vapour_opacity: f32,
    pub color_vapour_a: Vec3,
    pub color_vapour_b: Vec3,
    pub color_vapour_c: Vec3,
    pub color_vapour_d: Vec3,
    pub hand_height: f32,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_spores: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_flash: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_height: f32,
    pub light_breathe: f32,
    pub light_breathe_rate: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Mycelium {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.creep_time.read(t, "creepTime");
        self.hold_time.read(t, "holdTime");
        self.rot_time.read(t, "rotTime");
        self.lane_half_width.read(t, "laneHalfWidth");
        self.lane_taper.read(t, "laneTaper");
        self.lane_back.read(t, "laneBack");
        self.lane_edge.read(t, "laneEdge");
        self.lane_ragged.read(t, "laneRagged");
        self.lane_ragged_scale.read(t, "laneRaggedScale");
        self.lane_warp.read(t, "laneWarp");
        self.creep_reach.read(t, "creepReach");
        self.die_back.read(t, "dieBack");
        self.seep_height.read(t, "seepHeight");
        self.web_cell.read(t, "webCell");
        self.web_stretch.read(t, "webStretch");
        self.web_jitter.read(t, "webJitter");
        self.web_core.read(t, "webCore");
        self.web_spread.read(t, "webSpread");
        self.web_depth_min.read(t, "webDepthMin");
        self.web_depth_max.read(t, "webDepthMax");
        self.web_depth_pitch.read(t, "webDepthPitch");
        self.web_absorb.read(t, "webAbsorb");
        self.web_parallax.read(t, "webParallax");
        self.web_branch.read(t, "webBranch");
        self.web_branch_scale.read(t, "webBranchScale");
        self.pulse_spacing.read(t, "pulseSpacing");
        self.pulse_speed.read(t, "pulseSpeed");
        self.pulse_sharp.read(t, "pulseSharp");
        self.pulse_gain.read(t, "pulseGain");
        self.stone_step.read(t, "stoneStep");
        self.seam_level.read(t, "seamLevel");
        self.seam_width.read(t, "seamWidth");
        self.seam_weight.read(t, "seamWeight");
        self.seam_relief.read(t, "seamRelief");
        self.seam_glow.read(t, "seamGlow");
        self.pore_pitch.read(t, "porePitch");
        self.pore_cut.read(t, "poreCut");
        self.pore_weight.read(t, "poreWeight");
        self.polish_seal.read(t, "polishSeal");
        self.stone_bleed.read(t, "stoneBleed");
        self.seep_emissive.read(t, "seepEmissive");
        self.seep_opacity.read(t, "seepOpacity");
        self.seep_depth_fade.read(t, "seepDepthFade");
        self.color_seep_deep.read(t, "colorSeepDeep");
        self.color_seep_shallow.read(t, "colorSeepShallow");
        self.color_seep_pulse.read(t, "colorSeepPulse");
        self.color_seep_seam.read(t, "colorSeepSeam");
        self.damp_radius.read(t, "dampRadius");
        self.damp_height.read(t, "dampHeight");
        self.damp_edge.read(t, "dampEdge");
        self.damp_ragged.read(t, "dampRagged");
        self.damp_ragged_scale.read(t, "dampRaggedScale");
        self.damp_warp.read(t, "dampWarp");
        self.damp_relief.read(t, "dampRelief");
        self.damp_ambient.read(t, "dampAmbient");
        self.damp_specular.read(t, "dampSpecular");
        self.damp_gloss.read(t, "dampGloss");
        self.damp_cell.read(t, "dampCell");
        self.damp_lift.read(t, "dampLift");
        self.damp_depth.read(t, "dampDepth");
        self.damp_flow.read(t, "dampFlow");
        self.damp_detail.read(t, "dampDetail");
        self.damp_speed.read(t, "dampSpeed");
        self.damp_wind_angle.read(t, "dampWindAngle");
        self.damp_emissive.read(t, "dampEmissive");
        self.damp_opacity.read(t, "dampOpacity");
        self.damp_depth_fade.read(t, "dampDepthFade");
        self.color_damp_base.read(t, "colorDampBase");
        self.color_damp_edge.read(t, "colorDampEdge");
        self.color_damp_glow.read(t, "colorDampGlow");
        self.color_damp_deep.read(t, "colorDampDeep");
        self.spore_rate.read(t, "sporeRate");
        self.spore_birth_height.read(t, "sporeBirthHeight");
        self.spore_rise.read(t, "sporeRise");
        self.spore_drag.read(t, "sporeDrag");
        self.spore_sag.read(t, "sporeSag");
        self.spore_size.read(t, "sporeSize");
        self.spore_lifetime.read(t, "sporeLifetime");
        self.spore_spread.read(t, "sporeSpread");
        self.spore_speed_variance.read(t, "sporeSpeedVariance");
        self.spore_turbulence.read(t, "sporeTurbulence");
        self.spore_glow.read(t, "sporeGlow");
        self.puff_rate.read(t, "puffRate");
        self.puff_spores.read(t, "puffSpores");
        self.color_spore_a.read(t, "colorSporeA");
        self.color_spore_b.read(t, "colorSporeB");
        self.color_spore_c.read(t, "colorSporeC");
        self.color_spore_d.read(t, "colorSporeD");
        self.vapour_rate.read(t, "vapourRate");
        self.vapour_birth_height.read(t, "vapourBirthHeight");
        self.vapour_size.read(t, "vapourSize");
        self.vapour_speed.read(t, "vapourSpeed");
        self.vapour_lifetime.read(t, "vapourLifetime");
        self.vapour_rise.read(t, "vapourRise");
        self.vapour_opacity.read(t, "vapourOpacity");
        self.color_vapour_a.read(t, "colorVapourA");
        self.color_vapour_b.read(t, "colorVapourB");
        self.color_vapour_c.read(t, "colorVapourC");
        self.color_vapour_d.read(t, "colorVapourD");
        self.hand_height.read(t, "handHeight");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_spores.read(t, "burstSpores");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_flash.read(t, "colorFlash");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_height.read(t, "lightHeight");
        self.light_breathe.read(t, "lightBreathe");
        self.light_breathe_rate.read(t, "lightBreatheRate");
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
