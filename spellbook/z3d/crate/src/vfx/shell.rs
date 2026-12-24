//! Standing shells (the reference's `vfx/Shell`): a dome, a blast cone, a train of rings, a sun
//! disc or a pressure ball that a spell owns and holds, drawn once. The impact bursts
//! (`fx.burst`) are the ones that are fired and forgotten; a shell stands while its spell tunes
//! it.
//!
//! A shell reads one block of a spell's settings, named with a prefix (`domeRadius`,
//! `domeGlow`, ...: here `dome_radius`, ...). [`shell_block!`](crate::shell_block) gathers a
//! spell's block. It is driven with a life of 0..1, never with a radius: the shell goes from
//! `radius` to `radius_end` itself, on the block's `expand` curve.
//!
//! ```ignore
//! // In a spell's `new`:
//! let dome = Shell::new(fx, ShellOptions { mode: ShellMode::Dome, prefix: "dome".into(), nodes: 40, sides: 56, ..default() });
//! // In `on_spawn`:
//! dome.set_visible(fx, true);
//! // Each frame:
//! dome.sync(fx, &shell_block!(s, dome), &ShellState { origin: Some(at), t: age / duration, fade, seed, ..default() });
//! // In `on_destroy`:
//! dome.set_visible(fx, false);
//! ```
//!
//! The ring train (`ShellMode::RingTrain`) is a standing wave: rings leave the origin a
//! `spacing` apart at `ring_speed`, fold off the far end and cross the ones still going out.
//! Each ring reads the wave's envelope where it is: at a node it pinches to the axis and goes
//! dark, at an antinode it blooms. `resonant_spacing(n)` is the spacing that fits `n` half-waves
//! on the run (the nodes then stand still), `node_position(i)` is where they are and
//! `standing_at(s)` the envelope, for particles and bursts put on them.

use std::f32::consts::TAU;

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeId};

use crate::fx_uniforms;
use crate::geometry::{create_beam_ring_geometry, create_beam_tube_geometry};
use crate::math::saturate;
use crate::runtime::Fx;
use crate::settings::hex;
use crate::settings_block;
use crate::uniforms::{Uniforms, shape_desc};

/// What a shell is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ShellMode {
    /// A hemisphere on the floor.
    #[default]
    Dome = 0,
    /// An open blast cone along an axis.
    Cone = 1,
    /// A reflecting train of rings: standing waves.
    RingTrain = 2,
    /// A ground disc with a corona.
    Sundisc = 3,
    /// A near-invisible ball that is all rim.
    Pressure = 4,
}

pub const SHELL_MODE_NAMES: [&str; 5] = ["DOME", "CONE", "RING_TRAIN", "SUNDISC", "PRESSURE"];

settings_block! {
    /// One shell's settings (the reference's `SHELL_FIELDS`, without the prefix).
    pub struct ShellBlock {
        // The expansion.
        /// The radius at t = 0, metres.
        radius: f32,
        /// The radius at t = 1, metres.
        radius_end: f32,
        /// The curve between them: 1 - (1 - t)^expand; over 1 is fast then easing out.
        expand: f32,
        /// How tall it is along its axis, times the radius.
        height: f32,
        /// The cone's length or the ring train's run, metres (the state's `span` overrides it).
        span: f32,
        /// How far it hovers above its anchor along the axis, metres.
        lift: f32,

        // The surface.
        /// The billow along the normal, times the radius.
        displace: f32,
        /// Billow features per unit of radius.
        noise_scale: f32,
        /// How fast the billow crawls, Hz.
        noise_speed: f32,
        /// A master on the billow.
        turbulence: f32,

        // Shading.
        /// How much body the shell keeps (0: rim only).
        fill: f32,
        /// The rim's strength.
        rim: f32,
        /// How tight the rim is.
        rim_power: f32,
        /// Dome: the brightness where it meets the floor.
        seal: f32,
        /// How wide that band is, as a share of the sweep.
        seal_width: f32,
        /// Cone: the brightness of the leading lip.
        edge: f32,
        /// How wide the lip is, as a share of the length.
        edge_width: f32,
        /// Cone: under 1 bells out early, over 1 stays needle-thin.
        cone_curve: f32,
        /// How hard the dissolve over its life bites (0: it fades evenly).
        dissolve: f32,

        // The ring train.
        /// How many rings are live.
        rings: f32,
        /// Metres between launched rings: the wavelength.
        spacing: f32,
        /// Metres a second they travel at.
        ring_speed: f32,
        /// One ring's thickness, metres.
        ring_thickness: f32,
        /// How hard its profile falls off.
        ring_sharp: f32,
        /// 0: rings die at the far end, 1: they come back whole.
        reflect: f32,
        /// How much of the standing envelope shapes them.
        standing: f32,
        /// Extra radius at an antinode, times the radius.
        swell: f32,

        // The sun disc.
        /// How far past the rim the disc is drawn, times the radius.
        corona_reach: f32,
        /// The brightness of the filaments licking off the rim.
        corona: f32,
        /// How far they reach, times the radius.
        corona_length: f32,
        /// Filament features per radius.
        corona_scale: f32,
        /// How far the filaments are bent out of straight spokes.
        corona_warp: f32,
        /// How fast they crawl, Hz.
        corona_speed: f32,
        /// Their threshold: low fills the corona in.
        corona_sharp: f32,
        /// Convection cells across the disc's face.
        granule: f32,
        /// Cells per radius.
        granule_scale: f32,
        /// The hot band inside the rim, times the radius.
        rim_width: f32,

        // Drawing.
        opacity: f32,
        glow: f32,
        /// Metres over which it fades into what it touches.
        soft_fade: f32,

        // Colour.
        color_body: Vec3,
        /// The rim, the seal and the leading lip.
        color_rim: Vec3,
        /// The hottest mark it has.
        color_edge: Vec3,
        /// The sun disc's filaments.
        color_corona: Vec3,
    }
}

impl ShellBlock {
    /// The reference's defaults for a mode (`shellDefaults`).
    pub fn defaults(mode: ShellMode) -> ShellBlock {
        let color = |text| hex(text).unwrap_or(Vec3::ONE);
        let base = ShellBlock {
            radius: 0.6,
            radius_end: 4.0,
            expand: 5.0,
            height: 1.0,
            span: 6.0,
            lift: 0.04,
            displace: 0.22,
            noise_scale: 1.8,
            noise_speed: 0.6,
            turbulence: 1.0,
            fill: 0.25,
            rim: 1.0,
            rim_power: 2.2,
            seal: 1.4,
            seal_width: 0.12,
            edge: 1.2,
            edge_width: 0.16,
            cone_curve: 1.0,
            dissolve: 0.9,
            rings: 10.0,
            spacing: 1.6,
            ring_speed: 7.0,
            ring_thickness: 0.16,
            ring_sharp: 1.6,
            reflect: 1.0,
            standing: 1.0,
            swell: 0.45,
            corona_reach: 1.8,
            corona: 1.3,
            corona_length: 0.55,
            corona_scale: 5.0,
            corona_warp: 0.45,
            corona_speed: 0.7,
            corona_sharp: 0.72,
            granule: 0.45,
            granule_scale: 6.0,
            rim_width: 0.18,
            opacity: 1.0,
            glow: 1.8,
            soft_fade: 0.6,
            color_body: color("#2f6f9a"),
            color_rim: color("#d0f0ff"),
            color_edge: color("#ffffff"),
            color_corona: color("#ffb44a"),
        };
        match mode {
            ShellMode::Dome => base,
            ShellMode::Cone => ShellBlock { fill: 0.14, rim: 1.2, rim_power: 1.6, displace: 0.12, radius: 0.05, radius_end: 2.4, ..base },
            ShellMode::RingTrain => ShellBlock { radius: 0.5, radius_end: 1.4, expand: 2.0, fill: 0.0, displace: 0.0, glow: 2.4, ..base },
            ShellMode::Sundisc => ShellBlock {
                radius: 0.4,
                radius_end: 3.2,
                height: 0.02,
                fill: 0.7,
                rim: 0.4,
                displace: 0.0,
                dissolve: 0.4,
                glow: 2.6,
                lift: 0.03,
                color_body: color("#ff9a1f"),
                color_rim: color("#ffe07a"),
                color_edge: color("#ffffff"),
                color_corona: color("#ffd27a"),
                ..base
            },
            ShellMode::Pressure => ShellBlock { fill: 0.02, rim: 1.6, rim_power: 3.4, displace: 0.06, dissolve: 1.2, glow: 1.2, ..base },
        }
    }
}

/// One shell's block out of a spell's settings: `shell_block!(s, dome)` reads `s.dome_radius`,
/// `s.dome_glow`, ... `s.dome_color_corona`. The prefixes are the spells' own: chord, dome,
/// disc, bell, wave, crack, orb, shock, glass, ring. A field a spell's block lacks reads as the
/// mode's default.
#[macro_export]
macro_rules! shell_block {
    (@make $s:expr, $($field:ident = $key:ident),* $(,)?) => {
        $crate::vfx::shell::ShellBlock { $($field: $s.$key,)* ..$crate::vfx::shell::ShellBlock::missing() }
    };
    ($s:expr, chord) => {
        $crate::shell_block!(@make $s,
            radius = chord_radius, radius_end = chord_radius_end, expand = chord_expand, height = chord_height, span = chord_span, lift = chord_lift,
            displace = chord_displace, noise_scale = chord_noise_scale, noise_speed = chord_noise_speed, turbulence = chord_turbulence, fill =
            chord_fill, rim = chord_rim, rim_power = chord_rim_power, seal = chord_seal, seal_width = chord_seal_width, edge = chord_edge, edge_width
            = chord_edge_width, cone_curve = chord_cone_curve, dissolve = chord_dissolve, rings = chord_rings, spacing = chord_spacing, ring_speed =
            chord_ring_speed, ring_thickness = chord_ring_thickness, ring_sharp = chord_ring_sharp, reflect = chord_reflect, standing =
            chord_standing, swell = chord_swell, corona_reach = chord_corona_reach, corona = chord_corona, corona_length = chord_corona_length,
            corona_scale = chord_corona_scale, corona_warp = chord_corona_warp, corona_speed = chord_corona_speed, corona_sharp = chord_corona_sharp,
            granule = chord_granule, granule_scale = chord_granule_scale, rim_width = chord_rim_width, opacity = chord_opacity, glow = chord_glow,
            soft_fade = chord_soft_fade, color_body = chord_color_body, color_rim = chord_color_rim, color_edge = chord_color_edge, color_corona =
            chord_color_corona)
    };
    ($s:expr, dome) => {
        $crate::shell_block!(@make $s,
            radius = dome_radius, radius_end = dome_radius_end, expand = dome_expand, height = dome_height, span = dome_span, lift = dome_lift,
            displace = dome_displace, noise_scale = dome_noise_scale, noise_speed = dome_noise_speed, turbulence = dome_turbulence, fill = dome_fill,
            rim = dome_rim, rim_power = dome_rim_power, seal = dome_seal, seal_width = dome_seal_width, edge = dome_edge, edge_width =
            dome_edge_width, cone_curve = dome_cone_curve, dissolve = dome_dissolve, rings = dome_rings, spacing = dome_spacing, ring_speed =
            dome_ring_speed, ring_thickness = dome_ring_thickness, ring_sharp = dome_ring_sharp, reflect = dome_reflect, standing = dome_standing,
            swell = dome_swell, corona_reach = dome_corona_reach, corona = dome_corona, corona_length = dome_corona_length, corona_scale =
            dome_corona_scale, corona_warp = dome_corona_warp, corona_speed = dome_corona_speed, corona_sharp = dome_corona_sharp, granule =
            dome_granule, granule_scale = dome_granule_scale, rim_width = dome_rim_width, opacity = dome_opacity, glow = dome_glow, soft_fade =
            dome_soft_fade, color_body = dome_color_body, color_rim = dome_color_rim, color_edge = dome_color_edge, color_corona = dome_color_corona)
    };
    ($s:expr, disc) => {
        $crate::shell_block!(@make $s,
            radius = disc_radius, radius_end = disc_radius_end, expand = disc_expand, height = disc_height, span = disc_span, lift = disc_lift,
            displace = disc_displace, noise_scale = disc_noise_scale, noise_speed = disc_noise_speed, turbulence = disc_turbulence, fill = disc_fill,
            rim = disc_rim, rim_power = disc_rim_power, seal = disc_seal, seal_width = disc_seal_width, edge = disc_edge, edge_width =
            disc_edge_width, cone_curve = disc_cone_curve, dissolve = disc_dissolve, rings = disc_rings, spacing = disc_spacing, ring_speed =
            disc_ring_speed, ring_thickness = disc_ring_thickness, ring_sharp = disc_ring_sharp, reflect = disc_reflect, standing = disc_standing,
            swell = disc_swell, corona_reach = disc_corona_reach, corona = disc_corona, corona_length = disc_corona_length, corona_scale =
            disc_corona_scale, corona_warp = disc_corona_warp, corona_speed = disc_corona_speed, corona_sharp = disc_corona_sharp, granule =
            disc_granule, granule_scale = disc_granule_scale, rim_width = disc_rim_width, opacity = disc_opacity, glow = disc_glow, soft_fade =
            disc_soft_fade, color_body = disc_color_body, color_rim = disc_color_rim, color_edge = disc_color_edge, color_corona = disc_color_corona)
    };
    ($s:expr, bell) => {
        $crate::shell_block!(@make $s,
            radius = bell_radius, radius_end = bell_radius_end, expand = bell_expand, height = bell_height, span = bell_span, lift = bell_lift,
            displace = bell_displace, noise_scale = bell_noise_scale, noise_speed = bell_noise_speed, turbulence = bell_turbulence, fill = bell_fill,
            rim = bell_rim, rim_power = bell_rim_power, seal = bell_seal, seal_width = bell_seal_width, edge = bell_edge, edge_width =
            bell_edge_width, cone_curve = bell_cone_curve, dissolve = bell_dissolve, rings = bell_rings, spacing = bell_spacing, ring_speed =
            bell_ring_speed, ring_thickness = bell_ring_thickness, ring_sharp = bell_ring_sharp, reflect = bell_reflect, standing = bell_standing,
            swell = bell_swell, corona_reach = bell_corona_reach, corona = bell_corona, corona_length = bell_corona_length, corona_scale =
            bell_corona_scale, corona_warp = bell_corona_warp, corona_speed = bell_corona_speed, corona_sharp = bell_corona_sharp, granule =
            bell_granule, granule_scale = bell_granule_scale, rim_width = bell_rim_width, opacity = bell_opacity, glow = bell_glow, soft_fade =
            bell_soft_fade, color_body = bell_color_body, color_rim = bell_color_rim, color_edge = bell_color_edge, color_corona = bell_color_corona)
    };
    ($s:expr, wave) => {
        $crate::shell_block!(@make $s,
            radius = wave_radius, radius_end = wave_radius_end, expand = wave_expand, height = wave_height, span = wave_span, lift = wave_lift,
            displace = wave_displace, noise_scale = wave_noise_scale, noise_speed = wave_noise_speed, turbulence = wave_turbulence, fill = wave_fill,
            rim = wave_rim, rim_power = wave_rim_power, seal = wave_seal, seal_width = wave_seal_width, edge = wave_edge, edge_width =
            wave_edge_width, cone_curve = wave_cone_curve, dissolve = wave_dissolve, rings = wave_rings, spacing = wave_spacing, ring_speed =
            wave_ring_speed, ring_thickness = wave_ring_thickness, ring_sharp = wave_ring_sharp, reflect = wave_reflect, standing = wave_standing,
            swell = wave_swell, corona_reach = wave_corona_reach, corona = wave_corona, corona_length = wave_corona_length, corona_scale =
            wave_corona_scale, corona_warp = wave_corona_warp, corona_speed = wave_corona_speed, corona_sharp = wave_corona_sharp, granule =
            wave_granule, granule_scale = wave_granule_scale, rim_width = wave_rim_width, opacity = wave_opacity, glow = wave_glow, soft_fade =
            wave_soft_fade, color_body = wave_color_body, color_rim = wave_color_rim, color_edge = wave_color_edge, color_corona = wave_color_corona)
    };
    ($s:expr, crack) => {
        $crate::shell_block!(@make $s,
            radius = crack_radius, radius_end = crack_radius_end, expand = crack_expand, height = crack_height, span = crack_span, lift = crack_lift,
            displace = crack_displace, noise_scale = crack_noise_scale, noise_speed = crack_noise_speed, turbulence = crack_turbulence, fill =
            crack_fill, rim = crack_rim, rim_power = crack_rim_power, seal = crack_seal, seal_width = crack_seal_width, edge = crack_edge, edge_width
            = crack_edge_width, cone_curve = crack_cone_curve, dissolve = crack_dissolve, rings = crack_rings, spacing = crack_spacing, ring_speed =
            crack_ring_speed, ring_thickness = crack_ring_thickness, ring_sharp = crack_ring_sharp, reflect = crack_reflect, standing =
            crack_standing, swell = crack_swell, corona_reach = crack_corona_reach, corona = crack_corona, corona_length = crack_corona_length,
            corona_scale = crack_corona_scale, corona_warp = crack_corona_warp, corona_speed = crack_corona_speed, corona_sharp = crack_corona_sharp,
            granule = crack_granule, granule_scale = crack_granule_scale, rim_width = crack_rim_width, opacity = crack_opacity, glow = crack_glow,
            soft_fade = crack_soft_fade, color_body = crack_color_body, color_rim = crack_color_rim, color_edge = crack_color_edge, color_corona =
            crack_color_corona)
    };
    ($s:expr, orb) => {
        $crate::shell_block!(@make $s,
            radius = orb_radius, radius_end = orb_radius_end, expand = orb_expand, height = orb_height, span = orb_span, lift = orb_lift, displace =
            orb_displace, noise_scale = orb_noise_scale, noise_speed = orb_noise_speed, turbulence = orb_turbulence, fill = orb_fill, rim = orb_rim,
            rim_power = orb_rim_power, seal = orb_seal, seal_width = orb_seal_width, edge = orb_edge, edge_width = orb_edge_width, cone_curve =
            orb_cone_curve, dissolve = orb_dissolve, rings = orb_rings, spacing = orb_spacing, ring_speed = orb_ring_speed, ring_thickness =
            orb_ring_thickness, ring_sharp = orb_ring_sharp, reflect = orb_reflect, standing = orb_standing, swell = orb_swell, corona_reach =
            orb_corona_reach, corona = orb_corona, corona_length = orb_corona_length, corona_scale = orb_corona_scale, corona_warp = orb_corona_warp,
            corona_speed = orb_corona_speed, corona_sharp = orb_corona_sharp, granule = orb_granule, granule_scale = orb_granule_scale, rim_width =
            orb_rim_width, opacity = orb_opacity, glow = orb_glow, soft_fade = orb_soft_fade, color_body = orb_color_body, color_rim = orb_color_rim,
            color_edge = orb_color_edge, color_corona = orb_color_corona)
    };
    ($s:expr, shock) => {
        $crate::shell_block!(@make $s,
            radius = shock_radius, radius_end = shock_radius_end, expand = shock_expand, height = shock_height, span = shock_span, lift = shock_lift,
            displace = shock_displace, noise_scale = shock_noise_scale, noise_speed = shock_noise_speed, turbulence = shock_turbulence, fill =
            shock_fill, rim = shock_rim, rim_power = shock_rim_power, seal = shock_seal, seal_width = shock_seal_width, edge = shock_edge, edge_width
            = shock_edge_width, cone_curve = shock_cone_curve, dissolve = shock_dissolve, rings = shock_rings, spacing = shock_spacing, ring_speed =
            shock_ring_speed, ring_thickness = shock_ring_thickness, ring_sharp = shock_ring_sharp, reflect = shock_reflect, standing =
            shock_standing, swell = shock_swell, corona_reach = shock_corona_reach, corona = shock_corona, corona_length = shock_corona_length,
            corona_scale = shock_corona_scale, corona_warp = shock_corona_warp, corona_speed = shock_corona_speed, corona_sharp = shock_corona_sharp,
            granule = shock_granule, granule_scale = shock_granule_scale, rim_width = shock_rim_width, opacity = shock_opacity, glow = shock_glow,
            soft_fade = shock_soft_fade, color_body = shock_color_body, color_rim = shock_color_rim, color_edge = shock_color_edge, color_corona =
            shock_color_corona)
    };
    ($s:expr, glass) => {
        $crate::shell_block!(@make $s,
            expand = glass_expand, height = glass_height, span = glass_span, lift = glass_lift, displace = glass_displace, noise_scale =
            glass_noise_scale, noise_speed = glass_noise_speed, turbulence = glass_turbulence, fill = glass_fill, rim = glass_rim, rim_power =
            glass_rim_power, seal = glass_seal, seal_width = glass_seal_width, edge = glass_edge, edge_width = glass_edge_width, cone_curve =
            glass_cone_curve, dissolve = glass_dissolve, rings = glass_rings, spacing = glass_spacing, ring_speed = glass_ring_speed, ring_thickness =
            glass_ring_thickness, ring_sharp = glass_ring_sharp, reflect = glass_reflect, standing = glass_standing, swell = glass_swell, corona_reach
            = glass_corona_reach, corona = glass_corona, corona_length = glass_corona_length, corona_scale = glass_corona_scale, corona_warp =
            glass_corona_warp, corona_speed = glass_corona_speed, corona_sharp = glass_corona_sharp, granule = glass_granule, granule_scale =
            glass_granule_scale, rim_width = glass_rim_width, opacity = glass_opacity, glow = glass_glow, soft_fade = glass_soft_fade, color_body =
            glass_color_body, color_rim = glass_color_rim, color_edge = glass_color_edge, color_corona = glass_color_corona)
    };
    ($s:expr, ring) => {
        $crate::shell_block!(@make $s,
            radius = ring_radius, expand = ring_expand, height = ring_height, lift = ring_lift, displace = ring_displace, noise_scale =
            ring_noise_scale, noise_speed = ring_noise_speed, turbulence = ring_turbulence, fill = ring_fill, rim = ring_rim, rim_power =
            ring_rim_power, seal = ring_seal, seal_width = ring_seal_width, dissolve = ring_dissolve, opacity = ring_opacity, glow = ring_glow,
            soft_fade = ring_soft_fade, color_body = ring_color_body, color_rim = ring_color_rim, color_edge = ring_color_edge)
    };
}

#[derive(Clone, Debug)]
pub struct ShellOptions {
    pub mode: ShellMode,
    /// The settings prefix (it names the shape; the block comes through `shell_block!`).
    pub prefix: String,
    /// Dome, cone and ball: samples along t, and facets around.
    pub nodes: usize,
    pub sides: usize,
    /// Ring train: the most rings it can draw.
    pub rings: usize,
    /// Facets around one ring or the disc.
    pub segments: usize,
    pub render_order: f32,
    /// Gives the rim of a dome, cone or ball the direction to the camera. The reference never
    /// does (its rim term reads a direction nothing sets), so its shells are drawn with the rim
    /// dark and this is off.
    pub view_rim: bool,
}

impl Default for ShellOptions {
    fn default() -> Self {
        ShellOptions { mode: ShellMode::Dome, prefix: "shell".into(), nodes: 48, sides: 48, rings: 24, segments: 96, render_order: 14.0, view_rim: false }
    }
}

/// What a spell tells a shell each frame: dice rolls and its life, never metres.
#[derive(Clone, Copy, Debug)]
pub struct ShellState {
    pub origin: Option<Vec3>,
    /// Length 1; it starts as straight up.
    pub axis: Option<Vec3>,
    /// Length 1: where the seam round the axis sits.
    pub side: Option<Vec3>,
    /// Metres; 0 reads the block's `span`.
    pub span: f32,
    /// 0..1 through the shell's life.
    pub t: f32,
    pub fade: f32,
    pub seed: f32,
}

impl Default for ShellState {
    fn default() -> Self {
        ShellState { origin: None, axis: None, side: None, span: 0.0, t: 0.0, fade: 1.0, seed: 0.0 }
    }
}

fx_uniforms! {
    pub struct ShellU {
        mode: f32,
        view_rim: f32,
        count: f32,
        origin: Vec3,
        axis: Vec3,
        side: Vec3,
        seed: f32,
        age: f32,
        fade: f32,
        radius: f32,
        height: f32,
        span: f32,
        lift: f32,
        displace: f32,
        noise_scale: f32,
        noise_speed: f32,
        fill: f32,
        rim: f32,
        rim_power: f32,
        seal: f32,
        seal_width: f32,
        edge: f32,
        edge_width: f32,
        cone_curve: f32,
        dissolve: f32,
        spacing: f32,
        ring_speed: f32,
        ring_thickness: f32,
        ring_sharp: f32,
        reflect: f32,
        standing: f32,
        swell: f32,
        corona_reach: f32,
        corona: f32,
        corona_length: f32,
        corona_scale: f32,
        corona_warp: f32,
        corona_speed: f32,
        corona_sharp: f32,
        granule: f32,
        granule_scale: f32,
        rim_width: f32,
        opacity: f32,
        glow: f32,
        soft_fade: f32,
        color_body: Vec3,
        color_rim: Vec3,
        color_edge: Vec3,
        color_corona: Vec3,
        global_glow: f32,
        shader_intensity: f32,
        /// The grade hook (`SceneHooks::grade_uniforms`).
        grade_mix: Vec4,
        grade_vignette: Vec4,
    }
}

/// One standing shell.
pub struct Shell {
    pub mode: ShellMode,
    pub prefix: String,
    /// The most rings it can draw (1 unless it is a ring train).
    pub capacity: usize,
    shape: ShapeId,
    visible: bool,
    view_rim: bool,
    origin: Vec3,
    axis: Vec3,
    side_ref: Vec3,
    /// What the last `sync` resolved, with the global settings in.
    r: ShellBlock,
    live_radius: f32,
    live_span: f32,
    count: usize,
    /// The shader's clock at the last `sync` (the queries read it).
    clock: f32,
    /// The mode's defaults, for the fields a spell's block lacks.
    defaults: ShellBlock,
}

impl Shell {
    pub fn new(fx: &mut Fx, options: ShellOptions) -> Self {
        let mode = options.mode;
        let mut capacity = options.rings.max(1);
        let mesh = match mode {
            ShellMode::RingTrain => create_beam_ring_geometry(capacity, options.segments),
            ShellMode::Sundisc => {
                // One ring with its inner lip at the centre is a disc.
                capacity = 1;
                create_beam_ring_geometry(1, options.segments)
            }
            _ => create_beam_tube_geometry(options.nodes, options.sides),
        };
        let mut desc = shape_desc::<ShellU>(format!("Shell:{}", options.prefix), mesh, "vfx/shell.wesl", include_str!("shell.wesl"), FxBlend::Add, true);
        desc.reads_depth = true;
        desc.double_sided = true;
        desc.depth_bias = options.render_order;
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;

        let base = ShellBlock::defaults(ShellMode::Dome);
        Shell {
            mode,
            prefix: options.prefix,
            capacity,
            shape,
            visible: false,
            view_rim: options.view_rim,
            origin: Vec3::ZERO,
            axis: Vec3::Y,
            side_ref: Vec3::X,
            r: base,
            live_radius: base.radius,
            live_span: base.span,
            count: capacity,
            clock: 0.0,
            defaults: ShellBlock::defaults(mode),
        }
    }

    /// Always one.
    pub fn draw_calls(&self) -> usize {
        1
    }

    pub fn shape(&self) -> ShapeId {
        self.shape
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, fx: &mut Fx, on: bool) {
        self.visible = on;
        fx.shapes.get_mut(self.shape).visible = on;
    }

    /// Reads the block and the state and feeds the shader. `block`: the spell's
    /// (`shell_block!(s, prefix)`); a field it lacks reads as the mode's default.
    pub fn sync(&mut self, fx: &mut Fx, block: &ShellBlock, state: &ShellState) {
        let g = fx.g;
        let c = block.or(&self.defaults);
        self.clock = fx.time;

        if let Some(v) = state.origin {
            self.origin = v;
        }
        if let Some(v) = state.axis {
            self.axis = v;
        }
        if let Some(v) = state.side {
            self.side_ref = v;
        }
        if self.axis.length_squared() < 1e-8 {
            self.axis = Vec3::Y;
        }
        self.axis = self.axis.normalize();
        // The seam's reference has to be off the axis, or the frame collapses.
        let lateral = self.side_ref - self.axis * self.side_ref.dot(self.axis);
        if lateral.length_squared() < 1e-8 {
            self.side_ref = Vec3::Z.cross(self.axis);
            if self.side_ref.length_squared() < 1e-8 {
                self.side_ref = Vec3::X;
            }
            self.side_ref = self.side_ref.normalize();
        }

        let t = saturate(state.t);

        // The expansion: both ends are settings, t is the spell's clock.
        let mut r = c;
        let eased = 1.0 - (1.0 - t).powf(c.expand.max(0.05));
        self.live_radius = (c.radius + (c.radius_end - c.radius) * eased).max(1e-4);
        self.live_span = (if state.span != 0.0 { state.span } else { c.span }).max(0.05);

        r.displace = c.displace * g.turbulence * c.turbulence;
        r.noise_scale = c.noise_scale * g.noise_frequency;
        r.noise_speed = c.noise_speed * g.noise_speed;
        r.rim = c.rim * g.fresnel;

        self.count = (c.rings.round().max(1.0) as usize).min(self.capacity);
        r.ring_speed = c.ring_speed * g.speed;

        r.corona_scale = c.corona_scale * g.noise_frequency;
        r.corona_speed = c.corona_speed * g.noise_speed;
        r.granule_scale = c.granule_scale * g.noise_frequency;

        r.opacity = c.opacity * g.opacity;
        self.r = r;
        // Graded with the picture while a spell holds the grade hook.
        let (grade_mix, grade_vignette) = fx.hooks.grade_uniforms();

        ShellU {
            mode: self.mode as i32 as f32,
            view_rim: if self.view_rim { 1.0 } else { 0.0 },
            count: self.count as f32,
            origin: self.origin,
            axis: self.axis,
            side: self.side_ref,
            seed: state.seed,
            age: t,
            fade: state.fade,
            radius: self.live_radius,
            height: r.height,
            span: self.live_span,
            lift: r.lift,
            displace: r.displace,
            noise_scale: r.noise_scale,
            noise_speed: r.noise_speed,
            fill: r.fill,
            rim: r.rim,
            rim_power: r.rim_power,
            seal: r.seal,
            seal_width: r.seal_width,
            edge: r.edge,
            edge_width: r.edge_width,
            cone_curve: r.cone_curve,
            dissolve: r.dissolve,
            spacing: r.spacing,
            ring_speed: r.ring_speed,
            ring_thickness: r.ring_thickness,
            ring_sharp: r.ring_sharp,
            reflect: r.reflect,
            standing: r.standing,
            swell: r.swell,
            corona_reach: r.corona_reach,
            corona: r.corona,
            corona_length: r.corona_length,
            corona_scale: r.corona_scale,
            corona_warp: r.corona_warp,
            corona_speed: r.corona_speed,
            corona_sharp: r.corona_sharp,
            granule: r.granule,
            granule_scale: r.granule_scale,
            rim_width: r.rim_width,
            opacity: r.opacity,
            glow: r.glow,
            soft_fade: r.soft_fade,
            color_body: r.color_body,
            color_rim: r.color_rim,
            color_edge: r.color_edge,
            color_corona: r.color_corona,
            global_glow: g.glow,
            shader_intensity: g.shader_intensity,
            grade_mix,
            grade_vignette,
        }
        .set(fx.shapes.get_mut(self.shape));
    }

    /// The shell's radius now, metres: what its rim is standing on.
    pub fn radius(&self) -> f32 {
        self.live_radius
    }

    /// The run, metres: the cone's length or the ring train's line.
    pub fn span(&self) -> f32 {
        self.live_span
    }

    /// Rings drawn now (1 unless it is a ring train).
    pub fn instance_count(&self) -> usize {
        if self.mode == ShellMode::RingTrain { self.count } else { 1 }
    }

    /// The standing wave's amplitude `s` metres along the run, 0..1: the shader's envelope, for
    /// a spell that puts dust or a burst where the air is being squeezed.
    pub fn standing_at(&self, s: f32) -> f32 {
        let r = &self.r;
        let lambda = r.spacing.max(0.05);
        let k = TAU / lambda;
        let w = k * r.ring_speed;
        let envelope = (k * (s - self.live_span)).sin().abs();
        let breath = (w * self.clock - k * self.live_span).cos().abs();
        let amount = saturate(r.reflect * r.standing);
        1.0 + (envelope * breath - 1.0) * amount
    }

    /// Metres between neighbouring nodes: half a wavelength.
    pub fn node_spacing(&self) -> f32 {
        self.r.spacing.max(0.05) * 0.5
    }

    /// How many nodes fit on the run, with the one at the far end.
    pub fn node_count(&self) -> usize {
        ((self.live_span / self.node_spacing()).floor() as usize + 1).max(1)
    }

    /// Where node `i` is, counted back from the reflecting far end: node 0 is the far end.
    pub fn node_position(&self, i: usize) -> Vec3 {
        let s = (self.live_span - i as f32 * self.node_spacing()).max(0.0);
        self.origin + self.axis * (self.r.lift + s)
    }

    /// The wavelength that fits exactly `n` half-waves on the run, metres. Fed back as the
    /// block's `spacing`, the nodes stop drifting and stand still.
    pub fn resonant_spacing(&self, n: f32) -> f32 {
        (2.0 * self.live_span) / n.round().max(1.0)
    }

    pub fn dispose(&mut self, fx: &mut Fx) {
        self.set_visible(fx, false);
    }
}
