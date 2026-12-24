//! Filaments on parametric paths (the reference's `vfx/FilamentPaths`): one strip of ribbons
//! drawn twice, a wide halo under a hot core, whose every path the vertex shader makes. A
//! filament's role is found from its index and the live counts of four role slots, and the role
//! picks the path it's threaded along: nine modes ([`PathMode`]).
//!
//! Fill the roles from the spell's settings every frame, in metres and radians, then `sync`:
//!
//! ```ignore
//! // In a spell's `new`:
//! let paths = FilamentPaths::new(fx, FilamentOptions { samples: 72, capacity: 48, render_order: 11.0 });
//! // In `on_spawn`:
//! paths.set_visible(fx, true);
//! // Each frame:
//! paths.role(0).line(hand, target, s.sag, s.spread_near, s.spread, s.spread_curve, s.twist, s.twist_speed, s.converge).ends(0.0, 1.0, 0.0, 1.0).draw(c.u, s.tip_length, -1e4, s.tip_glow).set_count(s.strands);
//! paths.sync(fx, &look, fade, seed);
//! // In `on_destroy`:
//! paths.clear(fx);
//! paths.set_visible(fx, false);
//! ```
//!
//! A ground-hugging role (`Meander`, `Rim`, a `Chain` that skims the floor) wants `style`'s
//! ground damp near 0.3 and `draw`'s floor height at the floor, or its kinks bury half of it.

use z3d_engine::prelude::*;
use z3d_engine::vfx::{FxBlend, ShapeId};

use crate::fx_uniforms;
use crate::geometry::create_bolt_ribbon_geometry;
use crate::runtime::Fx;
use crate::settings::hex;
use crate::uniforms::{Uniforms, shape_desc};

/// Which parametric path a role is threaded along.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PathMode {
    /// The bolt: a straight axis, a fan opening downrange, and the kinks.
    #[default]
    Line = 0,
    /// A coil round the axis between two points.
    Helix = 1,
    /// Great slow loops round a point, each on its own inclined plane.
    Orbit = 2,
    /// A committed veer running outward from a centre.
    Meander = 3,
    /// An arc travelling round a boundary, lifting over it at mid-span.
    Rim = 4,
    /// A polyline through the scattered nodes, with a clock that lights it hop by hop.
    Chain = 5,
    /// A sagging catenary between two points, slack to taut.
    Link = 6,
    /// A spiral collapsing from one radius to another as it travels.
    SpiralIn = 7,
    /// A branching fracture: trunk, branches, twigs.
    Crack = 8,
}

/// The two passes: the same ribbons, a different width and profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilamentPass {
    /// The hot filament.
    Core = 0,
    /// The wide halo it sits in.
    Glow = 1,
}

/// Role slots a strip has.
pub const MAX_FILAMENT_ROLES: usize = 4;

/// Nodes a `Chain` may thread.
pub const MAX_CHAIN_NODES: usize = 12;

/// The look every role shares, read fresh on every `sync` (the reference's `filamentLook()`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilamentLook {
    /// Half-width of the core ribbon, metres.
    pub width: f32,
    /// The halo's half-width as a multiple of `width`.
    pub glow_width: f32,
    /// The halo's alpha against the core's.
    pub glow_opacity: f32,

    /// Metres of sideways kink, before a role's own multiplier.
    pub jitter: f32,
    /// Kinks a metre of path.
    pub jitter_scale: f32,
    /// 1..5 octaves of value noise.
    pub octaves: f32,
    /// Amplitude multiplier an octave.
    pub jitter_falloff: f32,
    /// How fast the kinks slide along, a second.
    pub crawl: f32,
    /// 0..1 of the path the kink is eased in over at each end.
    pub pinch: f32,
    /// Whole re-shapes a second.
    pub restrike: f32,

    /// 0..1 depth of the whole bundle's brightness stutter.
    pub flicker: f32,
    /// Steps a second the stutter is quantised to.
    pub flicker_speed: f32,
    /// 0..1 depth of each filament's own blink.
    pub strand_flash: f32,

    /// Exponent on the core's edge falloff: higher is thinner.
    pub core_sharp: f32,
    /// The same for the halo.
    pub glow_falloff: f32,
    /// Metres of depth fade against the scene.
    pub soft_fade: f32,

    pub opacity: f32,
    pub glow: f32,
    pub color_core: Vec3,
    pub color_inner: Vec3,
    pub color_outer: Vec3,
    pub color_halo: Vec3,

    // The global multipliers, for a spell that wants them to bite.
    /// Multiplies `jitter`.
    pub randomness: f32,
    /// Multiplies `jitter`.
    pub noise_strength: f32,
    /// Multiplies `jitter_scale`.
    pub noise_frequency: f32,
    /// Multiplies `crawl`.
    pub noise_speed: f32,
    /// Multiplies `opacity`.
    pub opacity_scale: f32,
    /// Multiplies `glow`.
    pub glow_scale: f32,
}

impl Default for FilamentLook {
    fn default() -> Self {
        FilamentLook {
            width: 0.032,
            glow_width: 6.2,
            glow_opacity: 0.44,
            jitter: 1.0,
            jitter_scale: 1.4,
            octaves: 4.0,
            jitter_falloff: 0.55,
            crawl: 2.4,
            pinch: 0.16,
            restrike: 21.0,
            flicker: 0.26,
            flicker_speed: 30.0,
            strand_flash: 0.45,
            core_sharp: 4.4,
            glow_falloff: 2.3,
            soft_fade: 0.7,
            opacity: 1.0,
            glow: 2.2,
            color_core: hex("#ffffff").unwrap_or(Vec3::ONE),
            color_inner: hex("#dcd2ff").unwrap_or(Vec3::ONE),
            color_outer: hex("#8f6bff").unwrap_or(Vec3::ONE),
            color_halo: hex("#290d8c").unwrap_or(Vec3::ONE),
            randomness: 1.0,
            noise_strength: 1.0,
            noise_frequency: 1.0,
            noise_speed: 1.0,
            opacity_scale: 1.0,
            glow_scale: 1.0,
        }
    }
}

/// The canonical look with its defaults.
pub fn filament_look() -> FilamentLook {
    FilamentLook::default()
}

fx_uniforms! {
    pub struct FilamentU {
        mode: Vec4,
        count: Vec4,
        from: [Vec4; 4],
        to: [Vec4; 4],
        shape: [Vec4; 4],
        shape2: [Vec4; 4],
        style: [Vec4; 4],
        ends: [Vec4; 4],
        draw: [Vec4; 4],
        nodes: [Vec4; 12],
        node_count: f32,
        pass: f32,
        seed: f32,
        restrike: f32,
        fade: f32,
        jitter: f32,
        jitter_scale: f32,
        octaves: f32,
        jitter_falloff: f32,
        crawl: f32,
        pinch: f32,
        width: f32,
        width_scale: f32,
        strand_flash: f32,
        flicker_speed: f32,
        flicker: f32,
        core_sharp: f32,
        glow_falloff: f32,
        pass_opacity: f32,
        soft_fade: f32,
        opacity: f32,
        glow: f32,
        global_glow: f32,
        color_core: Vec3,
        color_inner: Vec3,
        color_outer: Vec3,
        color_halo: Vec3,
        disrupt_region: Vec4,
        disrupt_power: Vec4,
        disrupt_shard: Vec4,
    }
}

/// One of the four role slots. Every setter takes resolved metres and radians, in the order of
/// the two vectors it fills, and returns the role so calls chain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilamentRole {
    pub index: usize,
    mode: PathMode,
    count: f32,
    from: Vec3,
    to: Vec3,
    shape: Vec4,
    shape2: Vec4,
    style: Vec4,
    ends: Vec4,
    draw: Vec4,
}

impl FilamentRole {
    fn new(index: usize) -> Self {
        FilamentRole { index, mode: PathMode::Line, count: 0.0, from: Vec3::ZERO, to: Vec3::Y, shape: Vec4::ZERO, shape2: Vec4::ZERO, style: Vec4::ONE, ends: Vec4::ONE, draw: Vec4::new(2.0, 0.08, -1e4, 0.0) }
    }

    /// Live filaments in this role.
    pub fn count(&self) -> usize {
        self.count as usize
    }

    /// Sets the live filaments in this role (rounded). 0 retires it.
    pub fn set_count(&mut self, n: f32) -> &mut Self {
        self.count = n.round().max(0.0);
        self
    }

    /// Shorthand for a count of 0.
    pub fn retire(&mut self) -> &mut Self {
        self.count = 0.0;
        self
    }

    pub fn mode(&self) -> PathMode {
        self.mode
    }

    /// The role's own modifiers on the shared look: a multiplier on the jitter, a multiplier on
    /// the width, 0..1 alpha (how secondary the role is), and 0..1 on the kink's height (0.3 for
    /// anything flat).
    pub fn style(&mut self, kink: f32, width: f32, dim: f32, ground_damp: f32) -> &mut Self {
        self.style = Vec4::new(kink, width, dim, ground_damp);
        self
    }

    /// How each end finishes, 0 (square) to 1 (tapered to nothing). A bolt leaving a hand wants
    /// `ends(0, 1, 0, 1)`; an arc with two loose ends the default `ends(1, 1, 1, 1)`.
    pub fn ends(&mut self, fade_start: f32, fade_end: f32, taper_start: f32, taper_end: f32) -> &mut Self {
        self.ends = Vec4::new(fade_start, fade_end, taper_start, taper_end);
        self
    }

    /// The travelling front and the floor: 0..1 of the path that exists (2 draws it whole), 0..1
    /// of the path the front is smeared over, the height the result is kept above (-1e4 for
    /// none), and the core colour added at the front.
    pub fn draw(&mut self, progress: f32, tip_length: f32, floor_y: f32, tip_glow: f32) -> &mut Self {
        self.draw = Vec4::new(progress, tip_length, floor_y, tip_glow);
        self
    }

    /// `Line`: the bolt. A straight axis bowed by `sag` (metres at mid-span; negative droops), a
    /// fan `spread_near` metres wide at `from` opening to `spread` at `to` (`spread_curve` above
    /// 1 stays tight then flares), rolling `twist` turns end to end and `twist_speed` turns a
    /// second; `converge` 0..1 is how hard the far end is pinned to `to`.
    #[allow(clippy::too_many_arguments)]
    pub fn line(&mut self, from: Vec3, to: Vec3, sag: f32, spread_near: f32, spread: f32, spread_curve: f32, twist: f32, twist_speed: f32, converge: f32) -> &mut Self {
        self.set(PathMode::Line, from, to, [sag, spread_near, spread, spread_curve], [twist, twist_speed, converge, 0.0])
    }

    /// `Helix`: a coil wound round the axis, `radius` metres at `from` and `radius_end` at `to`,
    /// `turns` full turns, turning `spin` turns a second, bowed by `sag`; `phase_spread` 1
    /// spreads the filaments evenly round the coil; `taper_curve` is how late the radius changes.
    #[allow(clippy::too_many_arguments)]
    pub fn helix(&mut self, from: Vec3, to: Vec3, radius: f32, radius_end: f32, turns: f32, spin: f32, sag: f32, phase_spread: f32, taper_curve: f32) -> &mut Self {
        self.set(PathMode::Helix, from, to, [radius, radius_end, turns, spin], [sag, phase_spread, taper_curve, 0.0])
    }

    /// `Orbit`: loops round `centre`, about the axis towards `pole`. `arc` is the turns one
    /// filament covers, `spin` turns a second, `wobble` 0..1 off a clean circle, `tilt` radians
    /// the plane is tipped with `tilt_spread` radians of variation, `radius_jitter` a fraction.
    #[allow(clippy::too_many_arguments)]
    pub fn orbit(&mut self, centre: Vec3, pole: Vec3, radius: f32, arc: f32, spin: f32, wobble: f32, tilt: f32, tilt_spread: f32, radius_jitter: f32) -> &mut Self {
        self.set(PathMode::Orbit, centre, pole, [radius, arc, spin, wobble], [tilt, tilt_spread, radius_jitter, 0.0])
    }

    /// `Meander`: a veer running out from `centre` in the plane whose normal points at `up`,
    /// from `inner` metres to `reach` (`curve` below 1 sprints out), veering `wander` radians,
    /// lifting `arch` metres at mid-span, floating `hug` metres over the plane, the whole crawl
    /// turning `spin` turns a second.
    #[allow(clippy::too_many_arguments)]
    pub fn meander(&mut self, centre: Vec3, up: Vec3, inner: f32, reach: f32, curve: f32, wander: f32, arch: f32, hug: f32, spin: f32) -> &mut Self {
        self.set(PathMode::Meander, centre, up, [inner, reach, curve, wander], [arch, hug, spin, 0.0])
    }

    /// `Rim`: an arc travelling round a boundary of `radius` metres: `span` turns long, `speed`
    /// turns a second, hopping `lift` metres at mid-span, `jitter` 0..1 radial wobble, `hug`
    /// metres over the plane, `phase` turns of offset (for a second ring).
    #[allow(clippy::too_many_arguments)]
    pub fn rim(&mut self, centre: Vec3, up: Vec3, radius: f32, span: f32, speed: f32, lift: f32, jitter: f32, hug: f32, phase: f32) -> &mut Self {
        self.set(PathMode::Rim, centre, up, [radius, span, speed, lift], [jitter, hug, phase, 0.0])
    }

    /// `Chain`: a polyline through the nodes set with [`FilamentPaths::set_node`], from node 0
    /// at `from` to the last at `to`. `scatter` and `lift` scale the nodes' fractions (metres),
    /// each hop bows `sag` metres and `bow` metres sideways, alternating. `lit` is the front in
    /// hops (far past the node count lights it all), `hold` the hops a lit hop stays full,
    /// `overlap` the hops it then decays over, `tip` how much of a hop the front is smeared over.
    #[allow(clippy::too_many_arguments)]
    pub fn chain(&mut self, from: Vec3, to: Vec3, scatter: f32, lift: f32, sag: f32, bow: f32, lit: f32, hold: f32, overlap: f32, tip: f32) -> &mut Self {
        self.set(PathMode::Chain, from, to, [scatter, lift, sag, bow], [lit, hold, overlap, tip])
    }

    /// `Link`: a catenary drooping `slack` metres (`curve`: 1 rope, 3 heavy chain, 0.01 a
    /// parabola), swaying `swing` metres at `swing_speed` radians a second; `taut` 1 pulls the
    /// sag out; `spread` metres between parallel filaments.
    #[allow(clippy::too_many_arguments)]
    pub fn link(&mut self, from: Vec3, to: Vec3, slack: f32, curve: f32, swing: f32, swing_speed: f32, taut: f32, spread: f32) -> &mut Self {
        self.set(PathMode::Link, from, to, [slack, curve, swing, swing_speed], [taut, spread, 0.0, 0.0])
    }

    /// `SpiralIn`: a spiral from `radius` at `from` collapsing to `radius_end` at `to`, `turns`
    /// turns on the way, `spin` turns a second; `curve` above 1 lingers wide; `phase_spread` 1
    /// spreads the filaments evenly; `wobble` 0..1 radial.
    #[allow(clippy::too_many_arguments)]
    pub fn spiral_in(&mut self, from: Vec3, to: Vec3, radius: f32, radius_end: f32, turns: f32, spin: f32, curve: f32, phase_spread: f32, wobble: f32) -> &mut Self {
        self.set(PathMode::SpiralIn, from, to, [radius, radius_end, turns, spin], [curve, phase_spread, wobble, 0.0])
    }

    /// `Crack`: a fracture three generations deep. Filament 0 is the trunk from `from` to `to`;
    /// the rest fork off it and off each other at `angle` radians (`spread` a fraction of
    /// variation), each `length_frac` of its parent's length and `depth_falloff` shorter again a
    /// generation, no earlier than `start` 0..1 along the parent, bowed `sag` metres;
    /// `fork_bias` 0..1 slides the split between branches and twigs.
    #[allow(clippy::too_many_arguments)]
    pub fn crack(&mut self, from: Vec3, to: Vec3, angle: f32, length_frac: f32, depth_falloff: f32, spread: f32, start: f32, sag: f32, fork_bias: f32) -> &mut Self {
        self.set(PathMode::Crack, from, to, [angle, length_frac, depth_falloff, spread], [start, sag, fork_bias, 0.0])
    }

    fn set(&mut self, mode: PathMode, from: Vec3, to: Vec3, shape: [f32; 4], shape2: [f32; 4]) -> &mut Self {
        self.mode = mode;
        self.from = from;
        self.to = to;
        self.shape = Vec4::from_array(shape);
        self.shape2 = Vec4::from_array(shape2);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilamentOptions {
    /// Nodes along one filament: the ceiling on how fine a kink can be.
    pub samples: usize,
    /// The most filaments across all roles.
    pub capacity: usize,
    /// The halo draws here, the core at +2.
    pub render_order: f32,
}

impl Default for FilamentOptions {
    fn default() -> Self {
        FilamentOptions { samples: 72, capacity: 48, render_order: 11.0 }
    }
}

pub struct FilamentPaths {
    capacity: usize,
    /// The halo, then the core.
    shapes: [ShapeId; 2],
    roles: [FilamentRole; MAX_FILAMENT_ROLES],
    nodes: [Vec4; MAX_CHAIN_NODES],
    node_count: f32,
    live: usize,
    visible: bool,
}

impl FilamentPaths {
    pub fn new(fx: &mut Fx, options: FilamentOptions) -> Self {
        let samples = options.samples.max(2);
        let capacity = options.capacity.max(1);
        let mesh = create_bolt_ribbon_geometry(samples, capacity);
        // The halo first, so the core adds on top of it.
        let shapes = [("halo", 0.0), ("core", 2.0)].map(|(name, order)| {
            let mut desc = shape_desc::<FilamentU>(format!("FilamentPaths:{name}"), mesh.clone(), "vfx/filament_paths.wesl", include_str!("filament_paths.wesl"), FxBlend::Add, true);
            desc.reads_depth = true;
            desc.depth_bias = options.render_order + order;
            let id = fx.shapes.add(desc);
            fx.shapes.get_mut(id).visible = false;
            id
        });
        let mut nodes = [Vec4::ZERO; MAX_CHAIN_NODES];
        // Two nodes is the least a chain has: a straight hop.
        nodes[1] = Vec4::new(1.0, 0.0, 0.0, 0.0);
        FilamentPaths { capacity, shapes, roles: std::array::from_fn(FilamentRole::new), nodes, node_count: 2.0, live: 0, visible: true }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Two: four roles or one, forty filaments or three.
    pub fn draw_calls(&self) -> usize {
        self.shapes.len()
    }

    /// Filaments drawn this frame, after the capacity clamp.
    pub fn live_count(&self) -> usize {
        self.live
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, fx: &mut Fx, on: bool) {
        self.visible = on;
        self.show(fx);
    }

    fn show(&self, fx: &mut Fx) {
        for id in self.shapes {
            fx.shapes.get_mut(id).visible = self.visible && self.live > 0;
        }
    }

    /// Role slot `i`, 0 to 3.
    pub fn role(&mut self, i: usize) -> &mut FilamentRole {
        &mut self.roles[i.min(MAX_FILAMENT_ROLES - 1)]
    }

    /// How many of the chain's nodes are live (2 to [`MAX_CHAIN_NODES`]); returns what it kept.
    pub fn set_node_count(&mut self, n: f32) -> usize {
        self.node_count = n.round().clamp(2.0, MAX_CHAIN_NODES as f32);
        self.node_count as usize
    }

    pub fn node_count(&self) -> usize {
        self.node_count as usize
    }

    /// One chain node as fractions: `along` 0..1 from the role's `from` to its `to`, `lateral`
    /// -1..1 scaled by the role's scatter, `lift` 0..1 scaled by the role's lift.
    pub fn set_node(&mut self, i: usize, along: f32, lateral: f32, lift: f32) {
        if i < MAX_CHAIN_NODES {
            self.nodes[i] = Vec4::new(along, lateral, lift, 0.0);
        }
    }

    /// Where node `i` of a `Chain` role is, in metres (the shader's own line), so what a spell
    /// fires at a node lands on it.
    pub fn node_point(&self, role_index: usize, i: usize) -> Vec3 {
        let role = &self.roles[role_index.min(MAX_FILAMENT_ROLES - 1)];
        let f = self.nodes[i.min(MAX_CHAIN_NODES - 1)];
        let flat = Vec3::new(role.to.x - role.from.x, 0.0, role.to.z - role.from.z);
        let lat = if flat.length_squared() > 1e-8 { Vec3::Y.cross(flat.normalize()).normalize() } else { Vec3::X };
        let mut out = role.from.lerp(role.to, f.x);
        out += lat * (f.y * role.shape.x);
        out.y += f.z * role.shape.y;
        out
    }

    /// Gives both passes the look and the cast's state: every frame. `fade` is 1 while lit,
    /// falling to 0 as it blows out; `seed` the cast's one dice roll.
    pub fn sync(&mut self, fx: &mut Fx, look: &FilamentLook, fade: f32, seed: f32) {
        // A role that overruns the capacity is cut short (earlier roles win), not wrapped into
        // the next role's filaments.
        let mut total = 0.0;
        for role in &mut self.roles {
            let room = (self.capacity as f32 - total).max(0.0);
            role.count = role.count.min(room);
            total += role.count;
        }
        self.live = total as usize;

        let (disrupt_region, disrupt_power, disrupt_shard) = fx.hooks.disrupt_uniforms();
        let roles = &self.roles;
        let each = |f: fn(&FilamentRole) -> Vec4| -> [Vec4; 4] { std::array::from_fn(|i| f(&roles[i])) };
        let mut u = FilamentU {
            mode: Vec4::from_array(std::array::from_fn(|i| roles[i].mode as u8 as f32)),
            count: Vec4::from_array(std::array::from_fn(|i| roles[i].count)),
            from: each(|r| r.from.extend(0.0)),
            to: each(|r| r.to.extend(0.0)),
            shape: each(|r| r.shape),
            shape2: each(|r| r.shape2),
            style: each(|r| r.style),
            ends: each(|r| r.ends),
            draw: each(|r| r.draw),
            nodes: self.nodes,
            node_count: self.node_count,
            pass: 0.0,
            seed,
            restrike: look.restrike,
            fade,
            // The kinks: the one place the global noise multipliers bite.
            jitter: look.jitter * look.randomness * look.noise_strength,
            jitter_scale: look.jitter_scale * look.noise_frequency,
            octaves: look.octaves.round(),
            jitter_falloff: look.jitter_falloff,
            crawl: look.crawl * look.noise_speed,
            pinch: look.pinch,
            width: look.width,
            width_scale: 1.0,
            strand_flash: look.strand_flash,
            flicker_speed: look.flicker_speed,
            flicker: look.flicker,
            core_sharp: look.core_sharp,
            glow_falloff: look.glow_falloff,
            pass_opacity: 1.0,
            soft_fade: look.soft_fade,
            opacity: look.opacity * look.opacity_scale,
            glow: look.glow * look.glow_scale,
            global_glow: fx.g.glow,
            color_core: look.color_core,
            color_inner: look.color_inner,
            color_outer: look.color_outer,
            color_halo: look.color_halo,
            disrupt_region,
            disrupt_power,
            disrupt_shard,
        };
        // The only numbers the passes don't share.
        let [halo, core] = self.shapes;
        u.set(fx.shapes.get_mut(core));
        u.pass = 1.0;
        u.width_scale = look.glow_width;
        u.pass_opacity = look.glow_opacity;
        u.set(fx.shapes.get_mut(halo));
        self.show(fx);
    }

    /// Retires every role and stops drawing (a spell's `on_destroy`); it can be used again.
    pub fn clear(&mut self, fx: &mut Fx) {
        for role in &mut self.roles {
            role.count = 0.0;
        }
        self.live = 0;
        self.show(fx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_role_keeps_what_its_setters_gave_it() {
        let mut role = FilamentRole::new(2);
        role.crack(Vec3::ZERO, Vec3::X, 0.5, 0.6, 0.7, 0.8, 0.1, 0.2, 0.3).style(1.0, 0.7, 0.55, 1.0).ends(0.1, 1.0, 0.2, 0.9).draw(2.0, 0.1, 5.0, 0.0).set_count(6.4);
        assert_eq!(role.mode(), PathMode::Crack);
        assert_eq!(role.count(), 6);
        assert_eq!(role.shape, Vec4::new(0.5, 0.6, 0.7, 0.8));
        assert_eq!(role.shape2, Vec4::new(0.1, 0.2, 0.3, 0.0));
        assert_eq!(role.draw, Vec4::new(2.0, 0.1, 5.0, 0.0));
        role.retire();
        assert_eq!(role.count(), 0);
    }

    #[test]
    fn the_numbers_fit_a_shape() {
        assert!(FilamentU::layout().slots <= crate::uniforms::SLOTS);
    }
}
