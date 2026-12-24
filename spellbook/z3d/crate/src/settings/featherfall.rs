//! Featherfall's settings (written from its .spell.toml by the test `write_the_settings`; change the file, not this).

use bevy::math::Vec3;

use super::{Read, SpellSettings};

/// `featherfall.spell.toml`'s [settings]: colours are linear RGB.
#[derive(Clone, Debug, Default)]
pub struct Featherfall {
    pub range: f32,
    pub min_range: f32,
    pub zone_radius: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub fade_time: f32,
    pub cooldown: f32,
    pub cast_anim: String,
    pub count: f32,
    pub ceiling: f32,
    pub ceiling_vary: f32,
    pub stagger: f32,
    pub floor_height: f32,
    pub wind_x: f32,
    pub wind_z: f32,
    pub feather_size: f32,
    pub feather_size_vary: f32,
    pub vane_width: f32,
    pub width_bias: f32,
    pub taper: f32,
    pub lead_frac: f32,
    pub quill: f32,
    pub cup: f32,
    pub arch: f32,
    pub barb: f32,
    pub barb_freq: f32,
    pub pivot: f32,
    pub sink: f32,
    pub lift: f32,
    pub swing: f32,
    pub flutter_rate: f32,
    pub flutter_vary: f32,
    pub pitch: f32,
    pub spin: f32,
    pub tumble_share: f32,
    pub tumble_rate: f32,
    pub tumble_drift: f32,
    pub tumble_sink: f32,
    pub tumble_bob: f32,
    pub catch_gain: f32,
    pub catch_width: f32,
    pub catch_window: f32,
    pub birth_fade: f32,
    pub settle_time: f32,
    pub rachis: f32,
    pub barb_lines: f32,
    pub barb_count: f32,
    pub grain: f32,
    pub grain_scale: f32,
    pub fresnel: f32,
    pub fresnel_power: f32,
    pub translucency: f32,
    pub translucency_power: f32,
    pub glow: f32,
    pub opacity: f32,
    pub color_quill: Vec3,
    pub color_vane: Vec3,
    pub color_tip: Vec3,
    pub color_glow: Vec3,
    pub down_rate: f32,
    pub down_size: f32,
    pub down_speed: f32,
    pub down_lifetime: f32,
    pub down_rise: f32,
    pub down_turbulence: f32,
    pub color_down_a: Vec3,
    pub color_down_b: Vec3,
    pub color_down_c: Vec3,
    pub color_down_d: Vec3,
    pub light_intensity: f32,
    pub light_radius: f32,
    pub light_color: Vec3,
}

impl SpellSettings for Featherfall {
    fn apply(&mut self, t: &toml::Table) {
        self.range.read(t, "range");
        self.min_range.read(t, "minRange");
        self.zone_radius.read(t, "zoneRadius");
        self.speed.read(t, "speed");
        self.lifetime.read(t, "lifetime");
        self.fade_time.read(t, "fadeTime");
        self.cooldown.read(t, "cooldown");
        self.cast_anim.read(t, "castAnim");
        self.count.read(t, "count");
        self.ceiling.read(t, "ceiling");
        self.ceiling_vary.read(t, "ceilingVary");
        self.stagger.read(t, "stagger");
        self.floor_height.read(t, "floorHeight");
        self.wind_x.read(t, "windX");
        self.wind_z.read(t, "windZ");
        self.feather_size.read(t, "featherSize");
        self.feather_size_vary.read(t, "featherSizeVary");
        self.vane_width.read(t, "vaneWidth");
        self.width_bias.read(t, "widthBias");
        self.taper.read(t, "taper");
        self.lead_frac.read(t, "leadFrac");
        self.quill.read(t, "quill");
        self.cup.read(t, "cup");
        self.arch.read(t, "arch");
        self.barb.read(t, "barb");
        self.barb_freq.read(t, "barbFreq");
        self.pivot.read(t, "pivot");
        self.sink.read(t, "sink");
        self.lift.read(t, "lift");
        self.swing.read(t, "swing");
        self.flutter_rate.read(t, "flutterRate");
        self.flutter_vary.read(t, "flutterVary");
        self.pitch.read(t, "pitch");
        self.spin.read(t, "spin");
        self.tumble_share.read(t, "tumbleShare");
        self.tumble_rate.read(t, "tumbleRate");
        self.tumble_drift.read(t, "tumbleDrift");
        self.tumble_sink.read(t, "tumbleSink");
        self.tumble_bob.read(t, "tumbleBob");
        self.catch_gain.read(t, "catchGain");
        self.catch_width.read(t, "catchWidth");
        self.catch_window.read(t, "catchWindow");
        self.birth_fade.read(t, "birthFade");
        self.settle_time.read(t, "settleTime");
        self.rachis.read(t, "rachis");
        self.barb_lines.read(t, "barbLines");
        self.barb_count.read(t, "barbCount");
        self.grain.read(t, "grain");
        self.grain_scale.read(t, "grainScale");
        self.fresnel.read(t, "fresnel");
        self.fresnel_power.read(t, "fresnelPower");
        self.translucency.read(t, "translucency");
        self.translucency_power.read(t, "translucencyPower");
        self.glow.read(t, "glow");
        self.opacity.read(t, "opacity");
        self.color_quill.read(t, "colorQuill");
        self.color_vane.read(t, "colorVane");
        self.color_tip.read(t, "colorTip");
        self.color_glow.read(t, "colorGlow");
        self.down_rate.read(t, "downRate");
        self.down_size.read(t, "downSize");
        self.down_speed.read(t, "downSpeed");
        self.down_lifetime.read(t, "downLifetime");
        self.down_rise.read(t, "downRise");
        self.down_turbulence.read(t, "downTurbulence");
        self.color_down_a.read(t, "colorDownA");
        self.color_down_b.read(t, "colorDownB");
        self.color_down_c.read(t, "colorDownC");
        self.color_down_d.read(t, "colorDownD");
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
