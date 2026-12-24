//! Broodburst's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `broodburst.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Broodburst {
    pub range: f32,
    pub min_range: f32,
    pub speed: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub zone_radius: f32,
    pub lay_time: f32,
    pub lay_stagger: f32,
    pub swell_time: f32,
    pub crawl_time: f32,
    pub scatter_time: f32,
    pub eggs: f32,
    pub cluster_share: f32,
    pub inner_frac: f32,
    pub radial_curve: f32,
    pub radial_jitter: f32,
    pub angle_jitter: f32,
    pub egg_height: f32,
    pub egg_height_rim: f32,
    pub height_curve: f32,
    pub height_jitter: f32,
    pub egg_radius: f32,
    pub egg_radius_rim: f32,
    pub radius_curve: f32,
    pub radius_jitter: f32,
    pub egg_tilt: f32,
    pub egg_sink: f32,
    pub rise_time: f32,
    pub rise_overshoot: f32,
    pub settle_time: f32,
    pub spring_rate: f32,
    pub birth_scale: f32,
    pub sink_depth: f32,
    pub egg_rings: f32,
    pub egg_sides: f32,
    pub seam_tear: f32,
    pub swell_at: f32,
    pub split_at: f32,
    pub split_span: f32,
    pub husk_at: f32,
    pub swell: f32,
    pub swell_curve: f32,
    pub bulge: f32,
    pub stretch: f32,
    pub throb: f32,
    pub throb_rate: f32,
    pub gape: f32,
    pub gape_slide: f32,
    pub gape_lift: f32,
    pub gape_curve: f32,
    pub veins: f32,
    pub vein_scale: f32,
    pub vein_bands: f32,
    pub vein_sharp: f32,
    pub mottle: f32,
    pub mottle_scale: f32,
    pub rim_width: f32,
    pub rim_dark: f32,
    pub rim_glow: f32,
    pub shell_fresnel: f32,
    pub shell_fresnel_power: f32,
    pub thin: f32,
    pub thin_power: f32,
    pub brood_glow: f32,
    pub brood_rise: f32,
    pub interior_glow: f32,
    pub shell_glow: f32,
    pub shell_roughness: f32,
    pub shell_env: f32,
    pub color_shell: Vec3,
    pub color_belly: Vec3,
    pub color_vein: Vec3,
    pub color_brood: Vec3,
    pub color_rim: Vec3,
    pub color_interior: Vec3,
    pub crawlers: f32,
    pub crawl_shape: f32,
    pub crawl_height: f32,
    pub crawl_size: f32,
    pub crawl_aspect: f32,
    pub crawl_size_jitter: f32,
    pub crawl_sweep: f32,
    pub crawl_dihedral: f32,
    pub crawl_scuttle: f32,
    pub crawl_bank: f32,
    pub crawl_bank_max: f32,
    pub crawl_lit: f32,
    pub crawl_edge_gain: f32,
    pub crawl_glow: f32,
    pub crawl_opacity: f32,
    pub crawl_soft_fade: f32,
    pub crawl_spacing: f32,
    pub crawl_spacing_up: f32,
    pub crawl_lattice_x: f32,
    pub crawl_lattice_y: f32,
    pub crawl_lattice_z: f32,
    pub crawl_lag: f32,
    pub crawl_jitter: f32,
    pub crawl_churn: f32,
    pub crawl_breathe: f32,
    pub crawl_breathe_rate: f32,
    pub crawl_wander: f32,
    pub crawl_wander_scale: f32,
    pub crawl_wander_speed: f32,
    pub crawl_gather: f32,
    pub crawl_orbit_radius: f32,
    pub crawl_orbit_turns: f32,
    pub crawl_lead_rate: f32,
    pub crawl_reveal_spread: f32,
    pub crawl_condense: f32,
    pub crawl_ring: f32,
    pub crawl_ring_grow: f32,
    pub crawl_ring_thick: f32,
    pub crawl_fill: f32,
    pub crawl_steps: f32,
    pub crawl_slack: f32,
    pub crawl_rough: f32,
    pub crawl_spin: f32,
    pub crawl_tint: f32,
    pub crawl_tint_jitter: f32,
    pub crawl_tint_along: f32,
    pub color_crawl_a: Vec3,
    pub color_crawl_b: Vec3,
    pub color_crawl_c: Vec3,
    pub color_crawl_d: Vec3,
    pub slick_radius: f32,
    pub slick_height: f32,
    pub slick_edge: f32,
    pub slick_ragged: f32,
    pub slick_ragged_scale: f32,
    pub slick_warp: f32,
    pub slick_relief: f32,
    pub slick_cell: f32,
    pub slick_lift: f32,
    pub slick_depth: f32,
    pub slick_flow: f32,
    pub slick_speed: f32,
    pub slick_ambient: f32,
    pub slick_specular: f32,
    pub slick_gloss: f32,
    pub slick_detail: f32,
    pub slick_sharp: f32,
    pub slick_emissive: f32,
    pub slick_opacity: f32,
    pub slick_depth_fade: f32,
    pub slick_dry: f32,
    pub color_slick_base: Vec3,
    pub color_slick_edge: Vec3,
    pub color_slick_glow: Vec3,
    pub color_slick_deep: Vec3,
    pub goo_rate: f32,
    pub goo_burst: f32,
    pub goo_size: f32,
    pub goo_speed: f32,
    pub goo_lifetime: f32,
    pub goo_gravity: f32,
    pub goo_glow: f32,
    pub color_goo_a: Vec3,
    pub color_goo_b: Vec3,
    pub color_goo_c: Vec3,
    pub color_goo_d: Vec3,
    pub chip_burst: f32,
    pub chip_size: f32,
    pub chip_speed: f32,
    pub chip_lifetime: f32,
    pub chip_gravity: f32,
    pub chip_spin: f32,
    pub color_chip_a: Vec3,
    pub color_chip_b: Vec3,
    pub color_chip_c: Vec3,
    pub color_chip_d: Vec3,
    pub haze_rate: f32,
    pub haze_size: f32,
    pub haze_speed: f32,
    pub haze_lifetime: f32,
    pub haze_rise: f32,
    pub haze_opacity: f32,
    pub color_haze_a: Vec3,
    pub color_haze_b: Vec3,
    pub color_haze_c: Vec3,
    pub color_haze_d: Vec3,
    pub hand_forward: f32,
    pub hand_side: f32,
    pub hand_height: f32,
    pub muzzle_size: f32,
    pub muzzle_intensity: f32,
    pub cast_flash: f32,
    pub color_cast_flash: Vec3,
    pub burst_size: f32,
    pub burst_intensity: f32,
    pub burst_goo: f32,
    pub shock_radius: f32,
    pub impact_shake: f32,
    pub shake_duration: f32,
    pub impact_flash: f32,
    pub rumble: f32,
    pub color_burst_a: Vec3,
    pub color_burst_b: Vec3,
    pub color_burst_c: Vec3,
    pub color_flash: Vec3,
    pub slick_decal_radius: f32,
    pub slick_decal_life: f32,
    pub slick_decal_intensity: f32,
    pub color_mat: Vec3,
    pub color_mat_edge: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_height: f32,
    pub light_pulse: f32,
    pub light_pulse_rate: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Broodburst {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.speed.read(t, "speed");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.zone_radius.read(t, "zoneRadius");
        self.lay_time.read(t, "layTime");
        self.lay_stagger.read(t, "layStagger");
        self.swell_time.read(t, "swellTime");
        self.crawl_time.read(t, "crawlTime");
        self.scatter_time.read(t, "scatterTime");
        self.eggs.read(t, "eggs");
        self.cluster_share.read(t, "clusterShare");
        self.inner_frac.read(t, "innerFrac");
        self.radial_curve.read(t, "radialCurve");
        self.radial_jitter.read(t, "radialJitter");
        self.angle_jitter.read(t, "angleJitter");
        self.egg_height.read(t, "eggHeight");
        self.egg_height_rim.read(t, "eggHeightRim");
        self.height_curve.read(t, "heightCurve");
        self.height_jitter.read(t, "heightJitter");
        self.egg_radius.read(t, "eggRadius");
        self.egg_radius_rim.read(t, "eggRadiusRim");
        self.radius_curve.read(t, "radiusCurve");
        self.radius_jitter.read(t, "radiusJitter");
        self.egg_tilt.read(t, "eggTilt");
        self.egg_sink.read(t, "eggSink");
        self.rise_time.read(t, "riseTime");
        self.rise_overshoot.read(t, "riseOvershoot");
        self.settle_time.read(t, "settleTime");
        self.spring_rate.read(t, "springRate");
        self.birth_scale.read(t, "birthScale");
        self.sink_depth.read(t, "sinkDepth");
        self.egg_rings.read(t, "eggRings");
        self.egg_sides.read(t, "eggSides");
        self.seam_tear.read(t, "seamTear");
        self.swell_at.read(t, "swellAt");
        self.split_at.read(t, "splitAt");
        self.split_span.read(t, "splitSpan");
        self.husk_at.read(t, "huskAt");
        self.swell.read(t, "swell");
        self.swell_curve.read(t, "swellCurve");
        self.bulge.read(t, "bulge");
        self.stretch.read(t, "stretch");
        self.throb.read(t, "throb");
        self.throb_rate.read(t, "throbRate");
        self.gape.read(t, "gape");
        self.gape_slide.read(t, "gapeSlide");
        self.gape_lift.read(t, "gapeLift");
        self.gape_curve.read(t, "gapeCurve");
        self.veins.read(t, "veins");
        self.vein_scale.read(t, "veinScale");
        self.vein_bands.read(t, "veinBands");
        self.vein_sharp.read(t, "veinSharp");
        self.mottle.read(t, "mottle");
        self.mottle_scale.read(t, "mottleScale");
        self.rim_width.read(t, "rimWidth");
        self.rim_dark.read(t, "rimDark");
        self.rim_glow.read(t, "rimGlow");
        self.shell_fresnel.read(t, "shellFresnel");
        self.shell_fresnel_power.read(t, "shellFresnelPower");
        self.thin.read(t, "thin");
        self.thin_power.read(t, "thinPower");
        self.brood_glow.read(t, "broodGlow");
        self.brood_rise.read(t, "broodRise");
        self.interior_glow.read(t, "interiorGlow");
        self.shell_glow.read(t, "shellGlow");
        self.shell_roughness.read(t, "shellRoughness");
        self.shell_env.read(t, "shellEnv");
        self.color_shell.read(t, "colorShell");
        self.color_belly.read(t, "colorBelly");
        self.color_vein.read(t, "colorVein");
        self.color_brood.read(t, "colorBrood");
        self.color_rim.read(t, "colorRim");
        self.color_interior.read(t, "colorInterior");
        self.crawlers.read(t, "crawlers");
        self.crawl_shape.read(t, "crawlShape");
        self.crawl_height.read(t, "crawlHeight");
        self.crawl_size.read(t, "crawlSize");
        self.crawl_aspect.read(t, "crawlAspect");
        self.crawl_size_jitter.read(t, "crawlSizeJitter");
        self.crawl_sweep.read(t, "crawlSweep");
        self.crawl_dihedral.read(t, "crawlDihedral");
        self.crawl_scuttle.read(t, "crawlScuttle");
        self.crawl_bank.read(t, "crawlBank");
        self.crawl_bank_max.read(t, "crawlBankMax");
        self.crawl_lit.read(t, "crawlLit");
        self.crawl_edge_gain.read(t, "crawlEdgeGain");
        self.crawl_glow.read(t, "crawlGlow");
        self.crawl_opacity.read(t, "crawlOpacity");
        self.crawl_soft_fade.read(t, "crawlSoftFade");
        self.crawl_spacing.read(t, "crawlSpacing");
        self.crawl_spacing_up.read(t, "crawlSpacingUp");
        self.crawl_lattice_x.read(t, "crawlLatticeX");
        self.crawl_lattice_y.read(t, "crawlLatticeY");
        self.crawl_lattice_z.read(t, "crawlLatticeZ");
        self.crawl_lag.read(t, "crawlLag");
        self.crawl_jitter.read(t, "crawlJitter");
        self.crawl_churn.read(t, "crawlChurn");
        self.crawl_breathe.read(t, "crawlBreathe");
        self.crawl_breathe_rate.read(t, "crawlBreatheRate");
        self.crawl_wander.read(t, "crawlWander");
        self.crawl_wander_scale.read(t, "crawlWanderScale");
        self.crawl_wander_speed.read(t, "crawlWanderSpeed");
        self.crawl_gather.read(t, "crawlGather");
        self.crawl_orbit_radius.read(t, "crawlOrbitRadius");
        self.crawl_orbit_turns.read(t, "crawlOrbitTurns");
        self.crawl_lead_rate.read(t, "crawlLeadRate");
        self.crawl_reveal_spread.read(t, "crawlRevealSpread");
        self.crawl_condense.read(t, "crawlCondense");
        self.crawl_ring.read(t, "crawlRing");
        self.crawl_ring_grow.read(t, "crawlRingGrow");
        self.crawl_ring_thick.read(t, "crawlRingThick");
        self.crawl_fill.read(t, "crawlFill");
        self.crawl_steps.read(t, "crawlSteps");
        self.crawl_slack.read(t, "crawlSlack");
        self.crawl_rough.read(t, "crawlRough");
        self.crawl_spin.read(t, "crawlSpin");
        self.crawl_tint.read(t, "crawlTint");
        self.crawl_tint_jitter.read(t, "crawlTintJitter");
        self.crawl_tint_along.read(t, "crawlTintAlong");
        self.color_crawl_a.read(t, "colorCrawlA");
        self.color_crawl_b.read(t, "colorCrawlB");
        self.color_crawl_c.read(t, "colorCrawlC");
        self.color_crawl_d.read(t, "colorCrawlD");
        self.slick_radius.read(t, "slickRadius");
        self.slick_height.read(t, "slickHeight");
        self.slick_edge.read(t, "slickEdge");
        self.slick_ragged.read(t, "slickRagged");
        self.slick_ragged_scale.read(t, "slickRaggedScale");
        self.slick_warp.read(t, "slickWarp");
        self.slick_relief.read(t, "slickRelief");
        self.slick_cell.read(t, "slickCell");
        self.slick_lift.read(t, "slickLift");
        self.slick_depth.read(t, "slickDepth");
        self.slick_flow.read(t, "slickFlow");
        self.slick_speed.read(t, "slickSpeed");
        self.slick_ambient.read(t, "slickAmbient");
        self.slick_specular.read(t, "slickSpecular");
        self.slick_gloss.read(t, "slickGloss");
        self.slick_detail.read(t, "slickDetail");
        self.slick_sharp.read(t, "slickSharp");
        self.slick_emissive.read(t, "slickEmissive");
        self.slick_opacity.read(t, "slickOpacity");
        self.slick_depth_fade.read(t, "slickDepthFade");
        self.slick_dry.read(t, "slickDry");
        self.color_slick_base.read(t, "colorSlickBase");
        self.color_slick_edge.read(t, "colorSlickEdge");
        self.color_slick_glow.read(t, "colorSlickGlow");
        self.color_slick_deep.read(t, "colorSlickDeep");
        self.goo_rate.read(t, "gooRate");
        self.goo_burst.read(t, "gooBurst");
        self.goo_size.read(t, "gooSize");
        self.goo_speed.read(t, "gooSpeed");
        self.goo_lifetime.read(t, "gooLifetime");
        self.goo_gravity.read(t, "gooGravity");
        self.goo_glow.read(t, "gooGlow");
        self.color_goo_a.read(t, "colorGooA");
        self.color_goo_b.read(t, "colorGooB");
        self.color_goo_c.read(t, "colorGooC");
        self.color_goo_d.read(t, "colorGooD");
        self.chip_burst.read(t, "chipBurst");
        self.chip_size.read(t, "chipSize");
        self.chip_speed.read(t, "chipSpeed");
        self.chip_lifetime.read(t, "chipLifetime");
        self.chip_gravity.read(t, "chipGravity");
        self.chip_spin.read(t, "chipSpin");
        self.color_chip_a.read(t, "colorChipA");
        self.color_chip_b.read(t, "colorChipB");
        self.color_chip_c.read(t, "colorChipC");
        self.color_chip_d.read(t, "colorChipD");
        self.haze_rate.read(t, "hazeRate");
        self.haze_size.read(t, "hazeSize");
        self.haze_speed.read(t, "hazeSpeed");
        self.haze_lifetime.read(t, "hazeLifetime");
        self.haze_rise.read(t, "hazeRise");
        self.haze_opacity.read(t, "hazeOpacity");
        self.color_haze_a.read(t, "colorHazeA");
        self.color_haze_b.read(t, "colorHazeB");
        self.color_haze_c.read(t, "colorHazeC");
        self.color_haze_d.read(t, "colorHazeD");
        self.hand_forward.read(t, "handForward");
        self.hand_side.read(t, "handSide");
        self.hand_height.read(t, "handHeight");
        self.muzzle_size.read(t, "muzzleSize");
        self.muzzle_intensity.read(t, "muzzleIntensity");
        self.cast_flash.read(t, "castFlash");
        self.color_cast_flash.read(t, "colorCastFlash");
        self.burst_size.read(t, "burstSize");
        self.burst_intensity.read(t, "burstIntensity");
        self.burst_goo.read(t, "burstGoo");
        self.shock_radius.read(t, "shockRadius");
        self.impact_shake.read(t, "impactShake");
        self.shake_duration.read(t, "shakeDuration");
        self.impact_flash.read(t, "impactFlash");
        self.rumble.read(t, "rumble");
        self.color_burst_a.read(t, "colorBurstA");
        self.color_burst_b.read(t, "colorBurstB");
        self.color_burst_c.read(t, "colorBurstC");
        self.color_flash.read(t, "colorFlash");
        self.slick_decal_radius.read(t, "slickDecalRadius");
        self.slick_decal_life.read(t, "slickDecalLife");
        self.slick_decal_intensity.read(t, "slickDecalIntensity");
        self.color_mat.read(t, "colorMat");
        self.color_mat_edge.read(t, "colorMatEdge");
        self.light_intensity.read(t, "lightIntensity");
        self.light_radius.read(t, "lightRadius");
        self.light_height.read(t, "lightHeight");
        self.light_pulse.read(t, "lightPulse");
        self.light_pulse_rate.read(t, "lightPulseRate");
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
