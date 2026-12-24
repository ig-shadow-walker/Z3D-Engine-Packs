//! Ink spreading on the floor (the reference's `vfx/InkDiffusion`): one ground quad of ink that
//! spreads through a fingering front, glossy at the wet leading edge and matte behind it, as a
//! bloom, a clean wash, or a splatter (a mass thrown along the cast with a crown of teeth on its
//! rim and droplets flung ahead).
//!
//! Nothing is simulated: the front's radius is worked out from the cast's age, so a standing
//! pattern follows its settings. `coarse` (the widest finger) is the one setting that changes
//! what the pattern is; set it against the field's radius first.
//!
//! ```ignore
//! // In a spell's `new`:
//! let ink = InkDiffusion::new(fx, InkOptions { mode: InkMode::Bloom, sources: 4, ..default() });
//! // In `on_spawn`:
//! ink.roll(fx, None);
//! // Each frame:
//! ink.set_placement(centre, c.direction);
//! ink.update(fx, c.age, &InkDiffusionParams { radius: s.zone_radius, sources: 3.0, ..default() });
//! // In `on_destroy`:
//! ink.reset(fx);
//! ```

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use z3d_engine::prelude::*;
use z3d_engine::vfx::shapes::ATTRIBUTE_FX;
use z3d_engine::vfx::{FxBlend, ShapeId};

use crate::fx_uniforms;
use crate::runtime::Fx;
use crate::settings::hex;
use crate::uniforms::{Uniforms, shape_desc};

/// What the field draws: fixed when it's made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum InkMode {
    /// Fingered blooms from scattered nuclei: ink dropped into water.
    #[default]
    Bloom = 0,
    /// A mass thrown along the cast, a crown of teeth on its rim, droplets ahead of it.
    Splatter = 1,
    /// A clean disc with no fingers: a wash of water.
    Wash = 2,
}

/// The most nuclei and droplets a field can have.
pub const MAX_INK_SOURCES: usize = 4;
pub const MAX_INK_SATELLITES: usize = 16;

/// What a field is made with.
#[derive(Clone, Debug)]
pub struct InkOptions {
    pub mode: InkMode,
    /// The most nuclei (1 to 4) and droplets (1 to 16) it will ever draw.
    pub sources: usize,
    pub satellites: usize,
    /// Where it's drawn among other transparent things at the same depth.
    pub render_order: f32,
    pub name: Option<String>,
}

impl Default for InkOptions {
    fn default() -> Self {
        InkOptions { mode: InkMode::Bloom, sources: 4, satellites: 16, render_order: 6.0, name: None }
    }
}

/// Everything a field reads each frame (the reference's `inkDiffusionParams()`): metres,
/// seconds, 0..1 shares; colours are linear RGB.
#[derive(Clone, Copy, Debug)]
pub struct InkDiffusionParams {
    /// Metres: the field's extent.
    pub radius: f32,
    /// Metres above the floor.
    pub height: f32,

    // The spread.
    /// Metres of front radius one second in, and the power of time it grows by (0.5: diffusion).
    pub spread: f32,
    pub spread_power: f32,
    /// Metres: the edge's width.
    pub edge: f32,
    /// Metres the mass fades out over as it reaches `radius`.
    pub clip_soft: f32,
    /// Live nuclei.
    pub sources: f32,
    /// The share of the radius the later nuclei scatter over, and seconds each starts behind the first.
    pub source_scatter: f32,
    pub source_delay: f32,

    // The fingers.
    /// Their size overall (0: a disc), and its cap as a share of the front's radius.
    pub finger: f32,
    pub finger_max: f32,
    /// Metres: the widest lobe.
    pub coarse: f32,
    /// Front radii a wavelength before a lobe of that size appears.
    pub onset: f32,
    /// How fast a lobe grows with the front's travel, and where it levels off.
    pub growth: f32,
    pub growth_max: f32,

    // The film.
    /// The least thickness inside the blob.
    pub core: f32,
    /// Metres the thickness falls off over from a nucleus.
    pub falloff: f32,
    /// The least opacity inside the ink.
    pub film: f32,
    /// Pigment settling into the paper, and its features a metre.
    pub granulation: f32,
    pub gran_scale: f32,
    /// The line left at the edge: how strong, metres wide.
    pub ring: f32,
    pub ring_width: f32,

    // Wet and dry.
    /// Seconds for the gloss to fall to 1/e.
    pub dry_time: f32,
    /// How far the wet film is pulled towards `color_wet`.
    pub wet_darken: f32,
    /// The shine on the wet film, its tightness, and how far the film tips at its edge.
    pub gloss: f32,
    pub gloss_power: f32,
    pub meniscus: f32,

    // Splatter: the mass.
    /// Its stretch along the cast and across it.
    pub mass_along: f32,
    pub mass_across: f32,
    /// The share of the front the mass sits forward by.
    pub mass_lead: f32,
    /// Over 1 blunts the trailing edge.
    pub mass_rear: f32,
    /// The share of the front the teeth add, metres of rim a tooth, how narrow a tooth is and how
    /// tightly they keep to the leading arc.
    pub crown: f32,
    pub crown_spacing: f32,
    pub crown_sharp: f32,
    pub crown_gate: f32,

    // Splatter: the droplets.
    /// Live droplets.
    pub satellites: f32,
    /// Metres: the smallest and largest droplet, and the power law between.
    pub sat_min: f32,
    pub sat_max: f32,
    pub sat_alpha: f32,
    /// Metres to the nearest and furthest droplet (the furthest sizes the quad too), and the
    /// distances' bias.
    pub throw_near: f32,
    pub throw_far: f32,
    pub throw_curve: f32,
    /// How wide they scatter, as a share of the distance.
    pub throw_spread: f32,
    /// A droplet's tail, in its own radii.
    pub sat_tail: f32,
    /// Seconds the furthest lands behind the mass, seconds of slop on that, seconds to appear.
    pub sat_delay: f32,
    pub sat_jitter: f32,
    pub sat_pop: f32,

    // The mark.
    pub opacity: f32,
    /// The spell's own fade, 0..1.
    pub fade: f32,
    /// The brightest the ink may be.
    pub ceiling: f32,
    /// Metres of fade against what it touches.
    pub soft_fade: f32,
    /// Where in the colours a film of no thickness sits, and how far thickness walks it.
    pub tint: f32,
    pub tint_density: f32,

    /// From the thinnest film to the thickest.
    pub color_wash: Vec3,
    pub color_body: Vec3,
    pub color_deep: Vec3,
    pub color_pool: Vec3,
    /// The line at the edge, what the wet film is pulled towards, and the shine on it.
    pub color_ring: Vec3,
    pub color_wet: Vec3,
    pub color_gloss: Vec3,
}

impl Default for InkDiffusionParams {
    fn default() -> Self {
        let color = |text: &str| hex(text).unwrap_or(Vec3::ONE);
        InkDiffusionParams {
            radius: 6.0,
            height: 0.02,

            spread: 2.6,
            spread_power: 0.5,
            edge: 0.09,
            clip_soft: 0.8,
            sources: 1.0,
            source_scatter: 0.35,
            source_delay: 0.18,

            finger: 0.5,
            finger_max: 0.75,
            coarse: 2.4,
            onset: 0.55,
            growth: 0.9,
            growth_max: 1.5,

            core: 0.5,
            falloff: 5.5,
            film: 0.6,
            granulation: 0.22,
            gran_scale: 1.6,
            ring: 0.55,
            ring_width: 0.12,

            dry_time: 1.6,
            wet_darken: 0.35,
            gloss: 0.22,
            gloss_power: 44.0,
            meniscus: 0.55,

            mass_along: 1.35,
            mass_across: 0.8,
            mass_lead: 0.22,
            mass_rear: 1.45,
            crown: 0.35,
            crown_spacing: 0.55,
            crown_sharp: 7.0,
            crown_gate: 2.2,

            satellites: 12.0,
            sat_min: 0.055,
            sat_max: 0.42,
            sat_alpha: 2.3,
            throw_near: 1.6,
            throw_far: 9.0,
            throw_curve: 1.7,
            throw_spread: 0.22,
            sat_tail: 2.4,
            sat_delay: 0.42,
            sat_jitter: 0.12,
            sat_pop: 0.06,

            opacity: 1.0,
            fade: 1.0,
            ceiling: 0.62,
            soft_fade: 0.25,
            tint: 0.05,
            tint_density: 1.05,

            color_wash: color("#a89a88"),
            color_body: color("#4c433b"),
            color_deep: color("#1a1613"),
            color_pool: color("#080706"),
            color_ring: color("#2e2019"),
            color_wet: color("#100c09"),
            color_gloss: color("#c8ced2"),
        }
    }
}

/// Every setting with its default (the reference's `inkDiffusionParams()`).
pub fn ink_diffusion_params() -> InkDiffusionParams {
    InkDiffusionParams::default()
}

fx_uniforms! {
    /// The ink shader's numbers (vfx/ink_diffusion.wesl).
    pub struct InkU {
        /// The quad's middle (its height is the field's height above the floor).
        anchor: Vec3,
        /// The way the field's +z and +x point.
        axis_along: Vec3,
        axis_across: Vec3,
        /// Metres: the quad's whole width and depth.
        quad_size: Vec2,
        age: f32,
        seed: f32,
        radius: f32,
        spread: f32,
        spread_power: f32,
        edge: f32,
        clip_soft: f32,
        sources: f32,
        source_scatter: f32,
        source_delay: f32,
        finger: f32,
        finger_max: f32,
        coarse: f32,
        onset: f32,
        growth: f32,
        growth_max: f32,
        core: f32,
        falloff: f32,
        film: f32,
        granulation: f32,
        gran_scale: f32,
        ring: f32,
        ring_width: f32,
        dry_time: f32,
        wet_darken: f32,
        gloss: f32,
        gloss_power: f32,
        meniscus: f32,
        mass_along: f32,
        mass_across: f32,
        mass_lead: f32,
        mass_rear: f32,
        crown: f32,
        crown_spacing: f32,
        crown_sharp: f32,
        crown_gate: f32,
        satellites: f32,
        sat_min: f32,
        sat_max: f32,
        sat_alpha: f32,
        throw_near: f32,
        throw_far: f32,
        throw_curve: f32,
        throw_spread: f32,
        sat_tail: f32,
        sat_delay: f32,
        sat_jitter: f32,
        sat_pop: f32,
        opacity: f32,
        fade: f32,
        ceiling: f32,
        soft_fade: f32,
        tint: f32,
        tint_density: f32,
        color_wash: Vec3,
        color_body: Vec3,
        color_deep: Vec3,
        color_pool: Vec3,
        color_ring: Vec3,
        color_wet: Vec3,
        color_gloss: Vec3,
        /// Each nucleus: x, y its scatter (-1..1), z its noise phase, w its crown's phase.
        source_dice: [Vec4; 4],
        /// Each droplet: x its size roll, y its sideways roll, z its delay roll, w spare.
        sat_dice: [Vec4; 16],
    }
}

/// The ground quad: -0.5..0.5 in x and z.
fn ground_quad() -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[-0.5, 0.0, -0.5], [0.5, 0.0, -0.5], [-0.5, 0.0, 0.5], [0.5, 0.0, 0.5]]);
    // (Unread: a mesh with an effect attribute gets the layout shaders with their own vertex stage need.)
    mesh.insert_attribute(ATTRIBUTE_FX[0], vec![[0.0f32; 4]; 4]);
    mesh.insert_indices(Indices::U32(vec![0, 2, 1, 2, 3, 1]));
    mesh
}

/// A field of ink: a spell makes one in its `new`, rolls it at each cast and drives it every frame.
pub struct InkDiffusion {
    mode: InkMode,
    sources: usize,
    satellites: usize,
    shape: ShapeId,
    source_dice: [Vec4; MAX_INK_SOURCES],
    sat_dice: [Vec4; MAX_INK_SATELLITES],
    anchor: Vec3,
    yaw: f32,
    age: f32,
    /// The cast's number for the paper's grain.
    pub seed: f32,
    /// What `update` was last given.
    p: InkDiffusionParams,
}

impl InkDiffusion {
    pub fn new(fx: &mut Fx, options: InkOptions) -> Self {
        let mode = options.mode;
        let sources = options.sources.clamp(1, MAX_INK_SOURCES);
        let satellites = options.satellites.clamp(1, MAX_INK_SATELLITES);
        let mode_name = match mode {
            InkMode::Bloom => "bloom",
            InkMode::Splatter => "splatter",
            InkMode::Wash => "wash",
        };
        let source = include_str!("ink_diffusion.wesl")
            .replace("const INK_MODE: i32 = 0;", &format!("const INK_MODE: i32 = {};", mode as i32))
            .replace("const INK_SOURCES: i32 = 4;", &format!("const INK_SOURCES: i32 = {sources};"))
            .replace("const INK_SATELLITES: i32 = 16;", &format!("const INK_SATELLITES: i32 = {satellites};"));
        // Fields with the same options share a pipeline.
        let file = format!("vfx/ink_diffusion-{mode_name}-{sources}-{satellites}.wesl");
        let label = options.name.unwrap_or_else(|| format!("InkDiffusion:{mode_name}"));
        let mut desc = shape_desc::<InkU>(label, ground_quad(), &file, &source, FxBlend::Blend, true);
        desc.reads_depth = true;
        desc.depth_bias = options.render_order;
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;

        let mut ink = InkDiffusion {
            mode,
            sources,
            satellites,
            shape,
            source_dice: [Vec4::ZERO; MAX_INK_SOURCES],
            sat_dice: [Vec4::ZERO; MAX_INK_SATELLITES],
            anchor: Vec3::ZERO,
            yaw: 0.0,
            age: 0.0,
            seed: 0.0,
            p: InkDiffusionParams::default(),
        };
        ink.roll(fx, Some(0.0));
        ink
    }

    pub fn mode(&self) -> InkMode {
        self.mode
    }

    /// The most nuclei and droplets it was made for.
    pub fn sources(&self) -> usize {
        self.sources
    }

    pub fn satellites(&self) -> usize {
        self.satellites
    }

    pub fn draw_calls(&self) -> usize {
        1
    }

    /// Seconds since the cast began, as `update` last took them.
    pub fn age(&self) -> f32 {
        self.age
    }

    pub fn set_visible(&mut self, fx: &mut Fx, visible: bool) {
        fx.shapes.get_mut(self.shape).visible = visible;
    }

    /// Places the field: `anchor` its middle (cast space), `along` the way its +z points
    /// (flattened): the way droplets are thrown and the mass is stretched.
    pub fn set_placement(&mut self, anchor: Vec3, along: Vec3) {
        self.anchor = anchor;
        let mut flat = along.with_y(0.0);
        if flat.length_squared() < 1e-8 {
            flat = Vec3::Z;
        }
        let flat = flat.normalize();
        self.yaw = flat.x.atan2(flat.z);
    }

    /// Rolls the nuclei's and droplets' dice again, from the cast's random numbers: at the start
    /// of a cast. `seed` is the cast's number for the paper's grain (rolled if `None`).
    pub fn roll(&mut self, fx: &mut Fx, seed: Option<f32>) {
        self.seed = match seed {
            Some(seed) => seed,
            None => fx.rand() * 100.0,
        };
        for d in self.source_dice.iter_mut().take(self.sources) {
            // Scatter x and z (-1..1), the octaves' noise phase, the crown's phase.
            *d = Vec4::new(fx.rand() * 2.0 - 1.0, fx.rand() * 2.0 - 1.0, fx.rand() * 100.0, fx.rand());
        }
        for d in self.sat_dice.iter_mut().take(self.satellites) {
            *d = Vec4::new(fx.rand(), fx.rand(), fx.rand(), fx.rand());
        }
    }

    /// Hides it, ready for the next cast.
    pub fn reset(&mut self, fx: &mut Fx) {
        self.age = 0.0;
        fx.shapes.get_mut(self.shape).visible = false;
    }

    /// Gives the shader this frame's numbers. `now` is the cast's age in seconds: the front's
    /// radius is worked out from it.
    pub fn update(&mut self, fx: &mut Fx, now: f32, p: &InkDiffusionParams) {
        self.p = *p;
        self.age = now.max(0.0);

        // The quad covers the zone and its soft edge, and in a splatter the furthest droplet's throw.
        let mut extent = p.radius.max(0.1);
        if self.mode == InkMode::Splatter {
            extent = extent.max(p.throw_far + p.sat_max * (1.0 + p.sat_tail) + p.edge * 2.0);
        }
        extent += p.edge * 2.0 + p.clip_soft;
        let size = extent * 2.0;

        let shape = fx.shapes.get_mut(self.shape);
        shape.visible = p.opacity > 0.0 && p.fade > 0.0;
        InkU {
            anchor: Vec3::new(self.anchor.x, p.height, self.anchor.z),
            axis_along: Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos()),
            axis_across: Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin()),
            quad_size: Vec2::splat(size),
            age: self.age,
            seed: self.seed,
            radius: p.radius,
            spread: p.spread,
            spread_power: p.spread_power,
            edge: p.edge,
            clip_soft: p.clip_soft,
            sources: p.sources.round().clamp(0.0, self.sources as f32),
            source_scatter: p.source_scatter,
            source_delay: p.source_delay,
            finger: p.finger,
            finger_max: p.finger_max,
            coarse: p.coarse,
            onset: p.onset,
            growth: p.growth,
            growth_max: p.growth_max,
            core: p.core,
            falloff: p.falloff,
            film: p.film,
            granulation: p.granulation,
            gran_scale: p.gran_scale,
            ring: p.ring,
            ring_width: p.ring_width,
            dry_time: p.dry_time,
            wet_darken: p.wet_darken,
            gloss: p.gloss,
            gloss_power: p.gloss_power,
            meniscus: p.meniscus,
            mass_along: p.mass_along,
            mass_across: p.mass_across,
            mass_lead: p.mass_lead,
            mass_rear: p.mass_rear,
            crown: p.crown,
            crown_spacing: p.crown_spacing,
            crown_sharp: p.crown_sharp,
            crown_gate: p.crown_gate,
            satellites: p.satellites.round().clamp(0.0, self.satellites as f32),
            sat_min: p.sat_min,
            sat_max: p.sat_max,
            sat_alpha: p.sat_alpha,
            throw_near: p.throw_near,
            throw_far: p.throw_far,
            throw_curve: p.throw_curve,
            throw_spread: p.throw_spread,
            sat_tail: p.sat_tail,
            sat_delay: p.sat_delay,
            sat_jitter: p.sat_jitter,
            sat_pop: p.sat_pop,
            opacity: p.opacity,
            fade: p.fade,
            ceiling: p.ceiling,
            soft_fade: p.soft_fade,
            tint: p.tint,
            tint_density: p.tint_density,
            color_wash: p.color_wash,
            color_body: p.color_body,
            color_deep: p.color_deep,
            color_pool: p.color_pool,
            color_ring: p.color_ring,
            color_wet: p.color_wet,
            color_gloss: p.color_gloss,
            source_dice: self.source_dice,
            sat_dice: self.sat_dice,
        }
        .set(shape);
    }

    // What the shader works out, worked out here too (from what `update` was last given), so
    // particles and projectiles can be put exactly where the ink is.

    /// The front's radius of nucleus `i`, in metres, before the fingers.
    pub fn front_radius(&self, i: usize) -> f32 {
        let age = (self.age - self.p.source_delay * i as f32).max(0.0);
        self.p.spread * age.powf(self.p.spread_power.max(0.05))
    }

    /// Where nucleus `i` is, in cast space.
    pub fn source_point(&self, i: usize) -> Vec3 {
        if i == 0 {
            return self.anchor;
        }
        let dice = self.source_dice[i.min(self.sources - 1)];
        self.to_world(dice.x * self.p.source_scatter * self.p.radius, dice.y * self.p.source_scatter * self.p.radius)
    }

    /// Droplet `i`'s radius in metres: the same power law the shader draws.
    pub fn satellite_size(&self, i: usize) -> f32 {
        let dice = self.sat_dice[i.min(self.satellites - 1)];
        let a = self.p.sat_alpha.max(1.05);
        let lo = self.p.sat_min.max(1e-3);
        let hi = self.p.sat_max.max(lo * 1.001);
        let lo_a = lo.powf(-a);
        let hi_a = hi.powf(-a);
        (dice.x * (hi_a - lo_a) + lo_a).powf(-1.0 / a)
    }

    /// Metres along the cast droplet `i` lands at.
    pub fn satellite_reach(&self, i: usize) -> f32 {
        let dice = self.sat_dice[i.min(self.satellites - 1)];
        let t = (1.0 - dice.x).powf(self.p.throw_curve.max(0.05));
        self.p.throw_near + (self.p.throw_far - self.p.throw_near) * t
    }

    /// Where droplet `i`'s head lands, in cast space.
    pub fn satellite_point(&self, i: usize) -> Vec3 {
        let dice = self.sat_dice[i.min(self.satellites - 1)];
        let reach = self.satellite_reach(i);
        self.to_world((dice.y - 0.5) * 2.0 * self.p.throw_spread * reach, reach)
    }

    /// Seconds since droplet `i` landed (negative: it hasn't yet).
    pub fn satellite_age(&self, i: usize) -> f32 {
        let dice = self.sat_dice[i.min(self.satellites - 1)];
        self.age - self.p.sat_delay * (self.satellite_reach(i) / self.p.throw_far.max(1e-3)) - dice.z * self.p.sat_jitter
    }

    /// The field's (across, along) in cast space, at the field's height.
    fn to_world(&self, across: f32, along: f32) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        Vec3::new(self.anchor.x + across * c + along * s, self.p.height, self.anchor.z - across * s + along * c)
    }
}
