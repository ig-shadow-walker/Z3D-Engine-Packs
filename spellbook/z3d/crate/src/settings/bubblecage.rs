//! Abyssal Cage's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `bubblecage.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Bubblecage {
    pub range: f32,
    pub min_range: f32,
    pub zone_radius: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub bell_time: f32,
    pub hold_time: f32,
    pub fade_time: f32,
    pub bubbles: f32,
    pub cage_radius: f32,
    pub bubble_radius: f32,
    pub bubble_scatter: f32,
    pub cage_breathe: f32,
    pub cage_breathe_speed: f32,
    pub cage_jostle: f32,
    pub cage_jostle_speed: f32,
    pub cage_squash: f32,
    pub cage_lift: f32,
    pub bubble_stagger: f32,
    pub bubble_inflate: f32,
    pub bubble_overshoot: f32,
    pub bubble_swell: f32,
    pub film_thickness: f32,
    pub film_ior: f32,
    pub film_drain: f32,
    pub film_drain_seed: f32,
    pub film_thin_rate: f32,
    pub film_marble: f32,
    pub film_marble_scale: f32,
    pub film_flow: f32,
    pub film_reflect: f32,
    pub film_fresnel: f32,
    pub film_gain: f32,
    pub film_saturation: f32,
    pub film_rim: f32,
    pub film_rim_power: f32,
    pub film_sheen: f32,
    pub film_sheen_sharp: f32,
    pub film_opacity: f32,
    pub film_glow: f32,
    pub film_soft_fade: f32,
    pub color_film_body: Vec3,
    pub color_film_black: Vec3,
    pub color_film_sheen: Vec3,
    pub color_film_rim: Vec3,
    pub pop_time: f32,
    pub pop_spread: f32,
    pub pop_collapse: f32,
    pub pop_burst_time: f32,
    pub pop_jitter: f32,
    pub pop_rim_width: f32,
    pub pop_flash: f32,
    pub pop_droplets: f32,
    pub pop_mist: f32,
    pub pop_foam_life: f32,
    pub pop_foam_radius: f32,
    pub pop_foam_intensity: f32,
    pub color_foam_a: Vec3,
    pub color_foam_b: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub color_flash: Vec3,
    pub ripple_radius: f32,
    pub ripple_life: f32,
    pub ripple_intensity: f32,
    pub color_ripple_a: Vec3,
    pub color_ripple_b: Vec3,
    pub pool_radius: f32,
    pub pool_height: f32,
    pub pool_edge: f32,
    pub pool_ragged: f32,
    pub pool_ragged_scale: f32,
    pub pool_warp: f32,
    pub pool_depth: f32,
    pub pool_lift: f32,
    pub pool_thickness: f32,
    pub pool_flow: f32,
    pub pool_wind: f32,
    pub pool_cell: f32,
    pub pool_speed: f32,
    pub pool_detail: f32,
    pub pool_normal_step: f32,
    pub pool_wrap: f32,
    pub pool_specular: f32,
    pub pool_gloss: f32,
    pub pool_relief: f32,
    pub pool_ambient: f32,
    pub pool_opacity: f32,
    pub pool_emissive: f32,
    pub pool_grow: f32,
    pub pool_dry: f32,
    pub color_pool_base: Vec3,
    pub color_pool_edge: Vec3,
    pub color_pool_glow: Vec3,
    pub color_pool_deep: Vec3,
    pub drop_rate: f32,
    pub drop_size: f32,
    pub drop_speed: f32,
    pub drop_lifetime: f32,
    pub drop_gravity: f32,
    pub color_drop_a: Vec3,
    pub color_drop_b: Vec3,
    pub color_drop_c: Vec3,
    pub color_drop_d: Vec3,
    pub mist_rate: f32,
    pub mist_size: f32,
    pub mist_speed: f32,
    pub mist_lifetime: f32,
    pub mist_rise: f32,
    pub mist_opacity: f32,
    pub color_mist_a: Vec3,
    pub color_mist_b: Vec3,
    pub color_mist_c: Vec3,
    pub color_mist_d: Vec3,
    pub fizz_rate: f32,
    pub fizz_size: f32,
    pub fizz_speed: f32,
    pub fizz_lifetime: f32,
    pub fizz_rise: f32,
    pub fizz_turbulence: f32,
    pub color_fizz_a: Vec3,
    pub color_fizz_b: Vec3,
    pub color_fizz_c: Vec3,
    pub color_fizz_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
    pub bell_radius: f32,
    pub bell_radius_end: f32,
    pub bell_expand: f32,
    pub bell_height: f32,
    pub bell_span: f32,
    pub bell_lift: f32,
    pub bell_displace: f32,
    pub bell_noise_scale: f32,
    pub bell_noise_speed: f32,
    pub bell_turbulence: f32,
    pub bell_fill: f32,
    pub bell_rim: f32,
    pub bell_rim_power: f32,
    pub bell_seal: f32,
    pub bell_seal_width: f32,
    pub bell_edge: f32,
    pub bell_edge_width: f32,
    pub bell_cone_curve: f32,
    pub bell_dissolve: f32,
    pub bell_rings: f32,
    pub bell_spacing: f32,
    pub bell_ring_speed: f32,
    pub bell_ring_thickness: f32,
    pub bell_ring_sharp: f32,
    pub bell_reflect: f32,
    pub bell_standing: f32,
    pub bell_swell: f32,
    pub bell_corona_reach: f32,
    pub bell_corona: f32,
    pub bell_corona_length: f32,
    pub bell_corona_scale: f32,
    pub bell_corona_warp: f32,
    pub bell_corona_speed: f32,
    pub bell_corona_sharp: f32,
    pub bell_granule: f32,
    pub bell_granule_scale: f32,
    pub bell_rim_width: f32,
    pub bell_opacity: f32,
    pub bell_glow: f32,
    pub bell_soft_fade: f32,
    pub bell_color_body: Vec3,
    pub bell_color_rim: Vec3,
    pub bell_color_edge: Vec3,
    pub bell_color_corona: Vec3,
}

impl SpellSettings for Bubblecage {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.zone_radius.read(t, "zoneRadius");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.bell_time.read(t, "bellTime");
        self.hold_time.read(t, "holdTime");
        self.fade_time.read(t, "fadeTime");
        self.bubbles.read(t, "bubbles");
        self.cage_radius.read(t, "cageRadius");
        self.bubble_radius.read(t, "bubbleRadius");
        self.bubble_scatter.read(t, "bubbleScatter");
        self.cage_breathe.read(t, "cageBreathe");
        self.cage_breathe_speed.read(t, "cageBreatheSpeed");
        self.cage_jostle.read(t, "cageJostle");
        self.cage_jostle_speed.read(t, "cageJostleSpeed");
        self.cage_squash.read(t, "cageSquash");
        self.cage_lift.read(t, "cageLift");
        self.bubble_stagger.read(t, "bubbleStagger");
        self.bubble_inflate.read(t, "bubbleInflate");
        self.bubble_overshoot.read(t, "bubbleOvershoot");
        self.bubble_swell.read(t, "bubbleSwell");
        self.film_thickness.read(t, "filmThickness");
        self.film_ior.read(t, "filmIor");
        self.film_drain.read(t, "filmDrain");
        self.film_drain_seed.read(t, "filmDrainSeed");
        self.film_thin_rate.read(t, "filmThinRate");
        self.film_marble.read(t, "filmMarble");
        self.film_marble_scale.read(t, "filmMarbleScale");
        self.film_flow.read(t, "filmFlow");
        self.film_reflect.read(t, "filmReflect");
        self.film_fresnel.read(t, "filmFresnel");
        self.film_gain.read(t, "filmGain");
        self.film_saturation.read(t, "filmSaturation");
        self.film_rim.read(t, "filmRim");
        self.film_rim_power.read(t, "filmRimPower");
        self.film_sheen.read(t, "filmSheen");
        self.film_sheen_sharp.read(t, "filmSheenSharp");
        self.film_opacity.read(t, "filmOpacity");
        self.film_glow.read(t, "filmGlow");
        self.film_soft_fade.read(t, "filmSoftFade");
        self.color_film_body.read(t, "colorFilmBody");
        self.color_film_black.read(t, "colorFilmBlack");
        self.color_film_sheen.read(t, "colorFilmSheen");
        self.color_film_rim.read(t, "colorFilmRim");
        self.pop_time.read(t, "popTime");
        self.pop_spread.read(t, "popSpread");
        self.pop_collapse.read(t, "popCollapse");
        self.pop_burst_time.read(t, "popBurstTime");
        self.pop_jitter.read(t, "popJitter");
        self.pop_rim_width.read(t, "popRimWidth");
        self.pop_flash.read(t, "popFlash");
        self.pop_droplets.read(t, "popDroplets");
        self.pop_mist.read(t, "popMist");
        self.pop_foam_life.read(t, "popFoamLife");
        self.pop_foam_radius.read(t, "popFoamRadius");
        self.pop_foam_intensity.read(t, "popFoamIntensity");
        self.color_foam_a.read(t, "colorFoamA");
        self.color_foam_b.read(t, "colorFoamB");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.color_flash.read(t, "colorFlash");
        self.ripple_radius.read(t, "rippleRadius");
        self.ripple_life.read(t, "rippleLife");
        self.ripple_intensity.read(t, "rippleIntensity");
        self.color_ripple_a.read(t, "colorRippleA");
        self.color_ripple_b.read(t, "colorRippleB");
        self.pool_radius.read(t, "poolRadius");
        self.pool_height.read(t, "poolHeight");
        self.pool_edge.read(t, "poolEdge");
        self.pool_ragged.read(t, "poolRagged");
        self.pool_ragged_scale.read(t, "poolRaggedScale");
        self.pool_warp.read(t, "poolWarp");
        self.pool_depth.read(t, "poolDepth");
        self.pool_lift.read(t, "poolLift");
        self.pool_thickness.read(t, "poolThickness");
        self.pool_flow.read(t, "poolFlow");
        self.pool_wind.read(t, "poolWind");
        self.pool_cell.read(t, "poolCell");
        self.pool_speed.read(t, "poolSpeed");
        self.pool_detail.read(t, "poolDetail");
        self.pool_normal_step.read(t, "poolNormalStep");
        self.pool_wrap.read(t, "poolWrap");
        self.pool_specular.read(t, "poolSpecular");
        self.pool_gloss.read(t, "poolGloss");
        self.pool_relief.read(t, "poolRelief");
        self.pool_ambient.read(t, "poolAmbient");
        self.pool_opacity.read(t, "poolOpacity");
        self.pool_emissive.read(t, "poolEmissive");
        self.pool_grow.read(t, "poolGrow");
        self.pool_dry.read(t, "poolDry");
        self.color_pool_base.read(t, "colorPoolBase");
        self.color_pool_edge.read(t, "colorPoolEdge");
        self.color_pool_glow.read(t, "colorPoolGlow");
        self.color_pool_deep.read(t, "colorPoolDeep");
        self.drop_rate.read(t, "dropRate");
        self.drop_size.read(t, "dropSize");
        self.drop_speed.read(t, "dropSpeed");
        self.drop_lifetime.read(t, "dropLifetime");
        self.drop_gravity.read(t, "dropGravity");
        self.color_drop_a.read(t, "colorDropA");
        self.color_drop_b.read(t, "colorDropB");
        self.color_drop_c.read(t, "colorDropC");
        self.color_drop_d.read(t, "colorDropD");
        self.mist_rate.read(t, "mistRate");
        self.mist_size.read(t, "mistSize");
        self.mist_speed.read(t, "mistSpeed");
        self.mist_lifetime.read(t, "mistLifetime");
        self.mist_rise.read(t, "mistRise");
        self.mist_opacity.read(t, "mistOpacity");
        self.color_mist_a.read(t, "colorMistA");
        self.color_mist_b.read(t, "colorMistB");
        self.color_mist_c.read(t, "colorMistC");
        self.color_mist_d.read(t, "colorMistD");
        self.fizz_rate.read(t, "fizzRate");
        self.fizz_size.read(t, "fizzSize");
        self.fizz_speed.read(t, "fizzSpeed");
        self.fizz_lifetime.read(t, "fizzLifetime");
        self.fizz_rise.read(t, "fizzRise");
        self.fizz_turbulence.read(t, "fizzTurbulence");
        self.color_fizz_a.read(t, "colorFizzA");
        self.color_fizz_b.read(t, "colorFizzB");
        self.color_fizz_c.read(t, "colorFizzC");
        self.color_fizz_d.read(t, "colorFizzD");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_color.read(t, "lightColor");
        self.bell_radius.read(t, "bellRadius");
        self.bell_radius_end.read(t, "bellRadiusEnd");
        self.bell_expand.read(t, "bellExpand");
        self.bell_height.read(t, "bellHeight");
        self.bell_span.read(t, "bellSpan");
        self.bell_lift.read(t, "bellLift");
        self.bell_displace.read(t, "bellDisplace");
        self.bell_noise_scale.read(t, "bellNoiseScale");
        self.bell_noise_speed.read(t, "bellNoiseSpeed");
        self.bell_turbulence.read(t, "bellTurbulence");
        self.bell_fill.read(t, "bellFill");
        self.bell_rim.read(t, "bellRim");
        self.bell_rim_power.read(t, "bellRimPower");
        self.bell_seal.read(t, "bellSeal");
        self.bell_seal_width.read(t, "bellSealWidth");
        self.bell_edge.read(t, "bellEdge");
        self.bell_edge_width.read(t, "bellEdgeWidth");
        self.bell_cone_curve.read(t, "bellConeCurve");
        self.bell_dissolve.read(t, "bellDissolve");
        self.bell_rings.read(t, "bellRings");
        self.bell_spacing.read(t, "bellSpacing");
        self.bell_ring_speed.read(t, "bellRingSpeed");
        self.bell_ring_thickness.read(t, "bellRingThickness");
        self.bell_ring_sharp.read(t, "bellRingSharp");
        self.bell_reflect.read(t, "bellReflect");
        self.bell_standing.read(t, "bellStanding");
        self.bell_swell.read(t, "bellSwell");
        self.bell_corona_reach.read(t, "bellCoronaReach");
        self.bell_corona.read(t, "bellCorona");
        self.bell_corona_length.read(t, "bellCoronaLength");
        self.bell_corona_scale.read(t, "bellCoronaScale");
        self.bell_corona_warp.read(t, "bellCoronaWarp");
        self.bell_corona_speed.read(t, "bellCoronaSpeed");
        self.bell_corona_sharp.read(t, "bellCoronaSharp");
        self.bell_granule.read(t, "bellGranule");
        self.bell_granule_scale.read(t, "bellGranuleScale");
        self.bell_rim_width.read(t, "bellRimWidth");
        self.bell_opacity.read(t, "bellOpacity");
        self.bell_glow.read(t, "bellGlow");
        self.bell_soft_fade.read(t, "bellSoftFade");
        self.bell_color_body.read(t, "bellColorBody");
        self.bell_color_rim.read(t, "bellColorRim");
        self.bell_color_edge.read(t, "bellColorEdge");
        self.bell_color_corona.read(t, "bellColorCorona");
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
