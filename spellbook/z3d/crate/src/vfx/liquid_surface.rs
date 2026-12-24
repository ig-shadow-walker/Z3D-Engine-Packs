//! A live liquid heightfield (the reference's `vfx/LiquidSurface`): lava, blood, water. One
//! subdivided sheet whose shader displaces it by four directional waves, chop, ripple packets
//! and, in [`LiquidMode::Wave`], one travelling crest that curls over; the shading knows how
//! fast the skin is moving, and from that draws a crust that cracks along the flow, and foam.
//!
//! A spell owns its sheets: it makes each in `new`, places it and fills a [`LiquidParams`] every
//! frame (every metre and second is read then), and resets it in `on_destroy`.
//!
//! ```ignore
//! // In a spell's `new`:
//! let pool = LiquidSurface::new(fx, LiquidOptions { mode: LiquidMode::Pool, segments: 96, ..default() });
//! // Each frame:
//! pool.set_placement(centre, c.direction, Vec3::Y);
//! pool.set_visible(fx, true);
//! pool.update(fx, c.age, &LiquidParams { size_x: 8.0, size_z: 8.0, fill: c.u, crust: s.crust, ..default() });
//! // When something lands in it (after `update`, so it's measured against this frame's size):
//! pool.ripple_at_world(hit, 1.0, None);
//! // In `on_destroy`:
//! pool.reset(fx);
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

/// What a sheet is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LiquidMode {
    /// A standing pool: swell, chop and ripples only.
    #[default]
    Pool = 0,
    /// A pool plus one travelling crest that curls, thins and breaks.
    Wave = 1,
}

/// Ripple packets a sheet carries at once (the oldest is replaced).
pub const RIPPLE_SLOTS: usize = 8;

fx_uniforms! {
    /// The sheet's numbers, as its shader reads them.
    pub struct LiquidU {
        anchor: Vec3,
        axis_x: Vec3,
        axis_y: Vec3,
        axis_z: Vec3,
        color_deep: Vec3,
        color_shallow: Vec3,
        color_crust: Vec3,
        color_seam: Vec3,
        color_hot: Vec3,
        color_foam: Vec3,
        color_spec: Vec3,
        color_sky: Vec3,
        wave_amp: Vec4,
        wave_length: Vec4,
        wave_speed: Vec4,
        wave_angle: Vec4,
        ripples: [Vec4; RIPPLE_SLOTS],
        half: Vec2,
        now: f32,
        seed: f32,
        mode: f32,
        steepness: f32,
        chop: f32,
        chop_scale: f32,
        chop_speed: f32,
        detail: f32,
        detail_scale: f32,
        detail_speed: f32,
        ripple_amp: f32,
        ripple_speed: f32,
        ripple_length: f32,
        ripple_width: f32,
        ripple_decay: f32,
        ripple_spread: f32,
        wave_front: f32,
        crest_height: f32,
        crest_back: f32,
        crest_face: f32,
        crest_curl: f32,
        crest_width: f32,
        crest_feather: f32,
        crest_break: f32,
        crest_break_scale: f32,
        fill: f32,
        round: f32,
        edge_soft: f32,
        edge_noise: f32,
        edge_scale: f32,
        flow_angle: f32,
        flow_speed: f32,
        flow_radial: f32,
        flow_radial_fall: f32,
        flow_eddy: f32,
        flow_eddy_scale: f32,
        flow_eddy_speed: f32,
        flow_gravity: f32,
        crust: f32,
        crust_form: f32,
        crust_break: f32,
        crust_form_time: f32,
        crack_scale: f32,
        crack_stretch: f32,
        crack_width: f32,
        crust_advect: f32,
        crust_period: f32,
        crust_bump: f32,
        seam_glow: f32,
        melt_glow: f32,
        foam: f32,
        foam_scale: f32,
        foam_sharp: f32,
        foam_crest: f32,
        foam_speed: f32,
        pool_depth: f32,
        depth_tint: f32,
        translucency: f32,
        ambient: f32,
        specular: f32,
        shininess: f32,
        fresnel: f32,
        env_intensity: f32,
        sky_intensity: f32,
        emissive: f32,
        glow: f32,
        opacity: f32,
        normal_eps: f32,
        contact_fade: f32,
        global_glow: f32,
        shader_intensity: f32,
    }
}

/// How a sheet is made (the reference's constructor options).
#[derive(Clone, Debug)]
pub struct LiquidOptions {
    /// Grid resolution per side: 96 is a good default (below about 48 the cusps facet).
    pub segments: usize,
    pub mode: LiquidMode,
    /// A heightfield is a solid: its own crests hide its far side.
    pub depth_write: bool,
    /// Needed once `crest_curl` folds the sheet.
    pub double_side: bool,
    pub render_order: f32,
    pub name: String,
}

impl Default for LiquidOptions {
    fn default() -> Self {
        LiquidOptions { segments: 96, mode: LiquidMode::Pool, depth_write: true, double_side: true, render_order: 3.0, name: "LiquidSurface".into() }
    }
}

/// A sheet's measurements for a frame: metres, seconds, radians, linear colours. `..default()`
/// gives the reference's defaults (a pool that shows on the first frame).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiquidParams {
    // The sheet.
    /// Metres along the surface's +X, and across.
    pub size_x: f32,
    pub size_z: f32,
    /// 0..1 of the half-extent the liquid reaches.
    pub fill: f32,
    /// 0 a rectangular footprint, 1 elliptical.
    pub round: f32,
    /// 0..1 of the field over which the waterline fades.
    pub edge_soft: f32,
    /// 0..1 how ragged that line is, and its cycles per metre.
    pub edge_noise: f32,
    pub edge_scale: f32,
    pub seed: f32,
    pub opacity: f32,
    /// Metres of soft fade against opaque geometry.
    pub contact_fade: f32,

    // The swell: four directional waves (metres, metres crest to crest, metres a second, radians).
    pub wave_amp_a: f32,
    pub wave_amp_b: f32,
    pub wave_amp_c: f32,
    pub wave_amp_d: f32,
    pub wave_length_a: f32,
    pub wave_length_b: f32,
    pub wave_length_c: f32,
    pub wave_length_d: f32,
    pub wave_speed_a: f32,
    pub wave_speed_b: f32,
    pub wave_speed_c: f32,
    pub wave_speed_d: f32,
    pub wave_angle_a: f32,
    pub wave_angle_b: f32,
    pub wave_angle_c: f32,
    pub wave_angle_d: f32,
    /// 0 sine, 1 Gerstner cusps (capped at 1.2: above about 1 the mesh folds through itself).
    pub steepness: f32,

    // Chop (metres, cycles per metre, metres a second); `detail` lives in the normal only.
    pub chop: f32,
    pub chop_scale: f32,
    pub chop_speed: f32,
    pub detail: f32,
    pub detail_scale: f32,
    pub detail_speed: f32,

    // Ripples.
    /// Metres at strength 1.
    pub ripple_amp: f32,
    /// Metres a second the front travels.
    pub ripple_speed: f32,
    /// Metres crest to crest inside the packet, and of its gaussian envelope.
    pub ripple_length: f32,
    pub ripple_width: f32,
    /// Seconds to 1/e.
    pub ripple_decay: f32,
    /// Metres over which it also thins with radius.
    pub ripple_spread: f32,

    // The flow field, metres a second.
    pub flow_angle: f32,
    pub flow_speed: f32,
    pub flow_radial: f32,
    pub flow_radial_fall: f32,
    pub flow_eddy: f32,
    pub flow_eddy_scale: f32,
    pub flow_eddy_speed: f32,
    /// Metres a second per unit of surface slope.
    pub flow_gravity: f32,

    // The crust (0 for water and blood).
    /// 0..1 master; 0 skips the whole block.
    pub crust: f32,
    /// The surface speeds between which the skin dies.
    pub crust_form: f32,
    pub crust_break: f32,
    /// Seconds for the first skin to chill.
    pub crust_form_time: f32,
    pub crack_scale: f32,
    pub crack_stretch: f32,
    pub crack_width: f32,
    pub crust_advect: f32,
    pub crust_period: f32,
    pub crust_bump: f32,
    pub seam_glow: f32,
    pub melt_glow: f32,

    // Foam.
    pub foam: f32,
    pub foam_scale: f32,
    pub foam_sharp: f32,
    pub foam_crest: f32,
    pub foam_speed: f32,

    // The travelling wave (WAVE mode).
    /// 0..1 along +X: the spell drives this.
    pub wave_front: f32,
    pub crest_height: f32,
    /// The back slope's and the front face's 1/e lengths, metres.
    pub crest_back: f32,
    pub crest_face: f32,
    /// Metres of forward throw per metre of height.
    pub crest_curl: f32,
    /// 0..1 of the half-extent across the wave, and of that over which the ends die.
    pub crest_width: f32,
    pub crest_feather: f32,
    /// 0..1 how ragged the lip is, and its cycles per metre.
    pub crest_break: f32,
    pub crest_break_scale: f32,

    // Shading.
    pub pool_depth: f32,
    pub depth_tint: f32,
    pub translucency: f32,
    pub ambient: f32,
    pub specular: f32,
    pub shininess: f32,
    pub fresnel: f32,
    pub env_intensity: f32,
    pub sky_intensity: f32,
    /// A self-lit body: lava needs it, water must not have it.
    pub emissive: f32,
    pub glow: f32,
    /// Metres: the normal's finite-difference step.
    pub normal_eps: f32,

    pub color_deep: Vec3,
    pub color_shallow: Vec3,
    pub color_crust: Vec3,
    pub color_seam: Vec3,
    pub color_hot: Vec3,
    pub color_foam: Vec3,
    pub color_spec: Vec3,
    pub color_sky: Vec3,
}

impl Default for LiquidParams {
    fn default() -> Self {
        let color = |text: &str| hex(text).unwrap_or(Vec3::ONE);
        LiquidParams {
            size_x: 8.0,
            size_z: 8.0,
            fill: 1.0,
            round: 1.0,
            edge_soft: 0.14,
            edge_noise: 0.35,
            edge_scale: 0.9,
            seed: 0.0,
            opacity: 1.0,
            contact_fade: 0.25,

            wave_amp_a: 0.09,
            wave_amp_b: 0.05,
            wave_amp_c: 0.03,
            wave_amp_d: 0.02,
            wave_length_a: 5.5,
            wave_length_b: 3.1,
            wave_length_c: 1.7,
            wave_length_d: 0.9,
            wave_speed_a: 1.1,
            wave_speed_b: 0.8,
            wave_speed_c: 0.55,
            wave_speed_d: 0.4,
            wave_angle_a: 0.0,
            wave_angle_b: 1.05,
            wave_angle_c: 2.4,
            wave_angle_d: 3.9,
            steepness: 0.45,

            chop: 0.035,
            chop_scale: 1.6,
            chop_speed: 0.35,
            detail: 0.012,
            detail_scale: 7.5,
            detail_speed: 0.9,

            ripple_amp: 0.18,
            ripple_speed: 3.2,
            ripple_length: 1.0,
            ripple_width: 0.75,
            ripple_decay: 1.3,
            ripple_spread: 2.6,

            flow_angle: 0.0,
            flow_speed: 0.25,
            flow_radial: 0.6,
            flow_radial_fall: 3.2,
            flow_eddy: 0.5,
            flow_eddy_scale: 0.28,
            flow_eddy_speed: 0.12,
            flow_gravity: 2.2,

            crust: 0.0,
            crust_form: 0.35,
            crust_break: 1.5,
            crust_form_time: 0.7,
            crack_scale: 1.15,
            crack_stretch: 4.5,
            crack_width: 0.18,
            crust_advect: 1.0,
            crust_period: 2.4,
            crust_bump: 0.4,
            seam_glow: 2.6,
            melt_glow: 1.2,

            foam: 0.0,
            foam_scale: 5.5,
            foam_sharp: 1.4,
            foam_crest: 1.1,
            foam_speed: 0.5,

            wave_front: 0.5,
            crest_height: 1.1,
            crest_back: 2.2,
            crest_face: 0.3,
            crest_curl: 0.55,
            crest_width: 0.8,
            crest_feather: 0.3,
            crest_break: 0.35,
            crest_break_scale: 1.3,

            pool_depth: 0.4,
            depth_tint: 1.5,
            translucency: 1.0,
            ambient: 0.28,
            specular: 1.3,
            shininess: 64.0,
            fresnel: 1.1,
            env_intensity: 0.7,
            sky_intensity: 0.45,
            emissive: 0.0,
            glow: 1.0,
            normal_eps: 0.045,

            color_deep: color("#0a2230"),
            color_shallow: color("#2c7f92"),
            color_crust: color("#120806"),
            color_seam: color("#ff5a12"),
            color_hot: color("#ffe08a"),
            color_foam: color("#eef6f8"),
            color_spec: color("#ffffff"),
            color_sky: color("#3a5570"),
        }
    }
}

/// The reference's defaults (the same as `LiquidParams::default()`).
pub fn liquid_params() -> LiquidParams {
    LiquidParams::default()
}

/// The unit sheet: `n` by `n` quads, laid out as three.js's PlaneGeometry (rows from uv.y 1
/// down). The shader places it from the uv alone.
fn sheet(n: usize) -> Mesh {
    let side = n + 1;
    let mut positions = Vec::with_capacity(side * side);
    let mut uvs = Vec::with_capacity(side * side);
    let mut indices = Vec::with_capacity(n * n * 6);
    for iy in 0..side {
        for ix in 0..side {
            let (u, v) = (ix as f32 / n as f32, 1.0 - iy as f32 / n as f32);
            positions.push([u - 0.5, v - 0.5, 0.0]);
            uvs.push([u, v]);
        }
    }
    for iy in 0..n {
        for ix in 0..n {
            let a = (ix + side * iy) as u32;
            let b = (ix + side * (iy + 1)) as u32;
            let c = (ix + 1 + side * (iy + 1)) as u32;
            let d = (ix + 1 + side * iy) as u32;
            indices.extend_from_slice(&[a, b, d, b, c, d]);
        }
    }
    let count = positions.len();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    // (Marks the mesh as drawn by the shader's own vertex stage.)
    mesh.insert_attribute(ATTRIBUTE_FX[0], vec![[0.0f32; 4]; count]);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// One sheet of liquid.
pub struct LiquidSurface {
    shape: ShapeId,
    mode: LiquidMode,
    /// The packets: (u, v, born, strength). Fractions of the half-extents and a timestamp,
    /// never metres, so standing ripples move with the sheet when it's resized.
    ripples: [Vec4; RIPPLE_SLOTS],
    next_slot: usize,
    now: f32,
    half_x: f32,
    half_z: f32,
    anchor: Vec3,
    axis_x: Vec3,
    axis_y: Vec3,
    axis_z: Vec3,
    visible: bool,
    /// What `update` last gave the shader.
    u: LiquidU,
}

impl LiquidSurface {
    pub fn new(fx: &mut Fx, options: LiquidOptions) -> Self {
        let n = options.segments.max(2);
        let mut desc = shape_desc::<LiquidU>(options.name, sheet(n), "vfx/liquid_surface.wesl", include_str!("liquid_surface.wesl"), FxBlend::Blend, true);
        desc.reads_depth = true;
        desc.depth_write = options.depth_write;
        desc.double_sided = options.double_side;
        desc.depth_bias = options.render_order;
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;
        let p = LiquidParams::default();
        LiquidSurface {
            shape,
            mode: options.mode,
            ripples: [Vec4::ZERO; RIPPLE_SLOTS],
            next_slot: 0,
            now: 0.0,
            half_x: p.size_x * 0.5,
            half_z: p.size_z * 0.5,
            anchor: Vec3::ZERO,
            axis_x: Vec3::X,
            axis_y: Vec3::Y,
            axis_z: Vec3::Z,
            visible: false,
            u: LiquidU::default(),
        }
    }

    /// Its shape (for a spell that wants its draw order or opacity).
    pub fn shape(&self) -> ShapeId {
        self.shape
    }

    /// The numbers its shader was last given (what [`Caustics::bind_source`] reads).
    ///
    /// [`Caustics::bind_source`]: crate::vfx::caustics::Caustics::bind_source
    pub fn uniforms(&self) -> &LiquidU {
        &self.u
    }

    /// The live ripple packets: (u, v, born, strength).
    pub fn ripples(&self) -> &[Vec4; RIPPLE_SLOTS] {
        &self.ripples
    }

    /// Always one.
    pub fn draw_calls(&self) -> usize {
        1
    }

    pub fn visible(&self) -> bool {
        self.visible
    }

    pub fn set_visible(&mut self, fx: &mut Fx, visible: bool) {
        self.visible = visible;
        fx.shapes.get_mut(self.shape).visible = visible;
    }

    pub fn mode(&self) -> LiquidMode {
        self.mode
    }

    /// POOL or WAVE: a number the shader branches on, free to change mid-cast (the next
    /// `update` sends it).
    pub fn set_mode(&mut self, mode: LiquidMode) {
        self.mode = mode;
    }

    /// Places the sheet: `anchor` is the centre of its mean plane (cast space), `along` its
    /// local +X (a WAVE travels this way), `up` its normal at rest.
    pub fn set_placement(&mut self, anchor: Vec3, along: Vec3, up: Vec3) -> &mut Self {
        self.anchor = anchor;
        let ax = along.normalize_or_zero();
        let az = up.cross(ax).normalize_or_zero();
        let ay = ax.cross(az).normalize_or_zero();
        self.axis_x = ax;
        self.axis_y = ay;
        self.axis_z = az;
        self
    }

    /// Injects a circular wave. `u` and `v` are -1..1 across the sheet's half-extents (no
    /// metres), `strength` multiplies `ripple_amp`, `now` is the clock `update` last saw unless
    /// given. Returns the slot it took.
    pub fn ripple(&mut self, u: f32, v: f32, strength: f32, now: Option<f32>) -> usize {
        let now = now.unwrap_or(self.now);
        let slot = self.oldest_slot(now);
        self.ripples[slot] = Vec4::new(u, v, now, strength.max(0.0));
        slot
    }

    /// The same from a point in cast space, measured against the live placement: call it after
    /// `update` on the frame it should be measured against.
    pub fn ripple_at_world(&mut self, position: Vec3, strength: f32, now: Option<f32>) -> usize {
        let rel = position - self.anchor;
        let u = rel.dot(self.axis_x) / self.half_x.max(1e-4);
        let v = rel.dot(self.axis_z) / self.half_z.max(1e-4);
        self.ripple(u, v, strength, now)
    }

    /// A free slot if there is one; otherwise the oldest, never the newest.
    fn oldest_slot(&mut self, now: f32) -> usize {
        let mut best = 0;
        let mut best_age = -1.0;
        for (i, r) in self.ripples.iter().enumerate() {
            if r.w <= 0.0 {
                return i;
            }
            let age = now - r.z;
            if age > best_age {
                best_age = age;
                best = i;
            }
        }
        // Round-robin as a tie-break so a burst of same-frame impacts spreads out.
        let slot = self.next_slot;
        self.next_slot = (self.next_slot + 1) % RIPPLE_SLOTS;
        if best_age > 0.0 { best } else { slot }
    }

    pub fn clear_ripples(&mut self) -> &mut Self {
        self.ripples = [Vec4::ZERO; RIPPLE_SLOTS];
        self.next_slot = 0;
        self
    }

    /// Hides it and blanks the packets: ready for the next cast.
    pub fn reset(&mut self, fx: &mut Fx) -> &mut Self {
        self.clear_ripples();
        self.now = 0.0;
        self.u.now = 0.0;
        self.set_visible(fx, false);
        self
    }

    /// Reads every measurement: call it every frame the sheet shows. `now` is seconds since the
    /// cast began (the ripples' clock).
    pub fn update(&mut self, fx: &mut Fx, now: f32, p: &LiquidParams) -> &mut Self {
        self.now = now;
        self.half_x = p.size_x.max(0.01) * 0.5;
        self.half_z = p.size_z.max(0.01) * 0.5;

        self.u = LiquidU {
            anchor: self.anchor,
            axis_x: self.axis_x,
            axis_y: self.axis_y,
            axis_z: self.axis_z,
            color_deep: p.color_deep,
            color_shallow: p.color_shallow,
            color_crust: p.color_crust,
            color_seam: p.color_seam,
            color_hot: p.color_hot,
            color_foam: p.color_foam,
            color_spec: p.color_spec,
            color_sky: p.color_sky,
            wave_amp: Vec4::new(p.wave_amp_a, p.wave_amp_b, p.wave_amp_c, p.wave_amp_d),
            wave_length: Vec4::new(p.wave_length_a, p.wave_length_b, p.wave_length_c, p.wave_length_d),
            wave_speed: Vec4::new(p.wave_speed_a, p.wave_speed_b, p.wave_speed_c, p.wave_speed_d),
            wave_angle: Vec4::new(p.wave_angle_a, p.wave_angle_b, p.wave_angle_c, p.wave_angle_d),
            ripples: self.ripples,
            half: Vec2::new(self.half_x, self.half_z),
            now,
            seed: p.seed,
            mode: self.mode as u8 as f32,
            // Past about 1 the Gerstner term pulls vertices through one another.
            steepness: p.steepness.min(1.2),
            chop: p.chop,
            chop_scale: p.chop_scale,
            chop_speed: p.chop_speed,
            detail: p.detail,
            detail_scale: p.detail_scale,
            detail_speed: p.detail_speed,
            ripple_amp: p.ripple_amp,
            ripple_speed: p.ripple_speed,
            ripple_length: p.ripple_length,
            ripple_width: p.ripple_width,
            ripple_decay: p.ripple_decay,
            ripple_spread: p.ripple_spread,
            wave_front: p.wave_front,
            crest_height: p.crest_height,
            crest_back: p.crest_back,
            crest_face: p.crest_face,
            crest_curl: p.crest_curl,
            crest_width: p.crest_width,
            crest_feather: p.crest_feather,
            crest_break: p.crest_break,
            crest_break_scale: p.crest_break_scale,
            fill: p.fill,
            round: p.round,
            edge_soft: p.edge_soft,
            edge_noise: p.edge_noise,
            edge_scale: p.edge_scale,
            flow_angle: p.flow_angle,
            flow_speed: p.flow_speed,
            flow_radial: p.flow_radial,
            flow_radial_fall: p.flow_radial_fall,
            flow_eddy: p.flow_eddy,
            flow_eddy_scale: p.flow_eddy_scale,
            flow_eddy_speed: p.flow_eddy_speed,
            flow_gravity: p.flow_gravity,
            crust: p.crust,
            crust_form: p.crust_form,
            crust_break: p.crust_break,
            crust_form_time: p.crust_form_time,
            crack_scale: p.crack_scale,
            crack_stretch: p.crack_stretch,
            crack_width: p.crack_width,
            crust_advect: p.crust_advect,
            crust_period: p.crust_period,
            crust_bump: p.crust_bump,
            seam_glow: p.seam_glow,
            melt_glow: p.melt_glow,
            foam: p.foam,
            foam_scale: p.foam_scale,
            foam_sharp: p.foam_sharp,
            foam_crest: p.foam_crest,
            foam_speed: p.foam_speed,
            pool_depth: p.pool_depth,
            depth_tint: p.depth_tint,
            translucency: p.translucency,
            ambient: p.ambient,
            specular: p.specular,
            shininess: p.shininess,
            fresnel: p.fresnel,
            env_intensity: p.env_intensity,
            sky_intensity: p.sky_intensity,
            emissive: p.emissive,
            glow: p.glow,
            opacity: p.opacity,
            normal_eps: p.normal_eps,
            contact_fade: p.contact_fade,
            global_glow: fx.g.glow,
            shader_intensity: fx.g.shader_intensity,
        };

        let shape = fx.shapes.get_mut(self.shape);
        shape.visible = self.visible;
        // (The shader places it by `anchor`; this is where it sorts among transparent things.)
        shape.transform.translation = self.anchor;
        self.u.set(shape);
        self
    }

    /// Where the breaking lip is, in cast space: the point to emit droplets from. Only the
    /// crest's profile (no chop, no ripples), so emitters leave a clean moving line. `p` is the
    /// params `update` was given; `across` is -1..1 along the lip.
    pub fn lip_position(&self, p: &LiquidParams, across: f32) -> Vec3 {
        let half_x = p.size_x.max(0.01) * 0.5;
        let half_z = p.size_z.max(0.01) * 0.5;
        let h = self.lip_height(p, across);
        let x = (p.wave_front - 0.5) * half_x * 2.0 + h * p.crest_curl;
        let z = across * p.crest_width * half_z;
        self.anchor + self.axis_x * x + self.axis_y * h + self.axis_z * z
    }

    /// The crest's height in metres at a -1..1 position along the lip.
    pub fn lip_height(&self, p: &LiquidParams, across: f32) -> f32 {
        if self.mode == LiquidMode::Pool {
            return 0.0;
        }
        let width = p.crest_width.clamp(0.0, 1.0);
        let feather = p.crest_feather.max(1e-3);
        // `across` is a fraction of the crest's own width: the coordinate the shader thresholds.
        let a = across.abs() * width;
        let edge0 = (width - feather).max(0.0);
        let span = (width - edge0).max(1e-4);
        let t = ((a - edge0) / span).clamp(0.0, 1.0);
        let lateral = 1.0 - t * t * (3.0 - 2.0 * t);
        p.crest_height * lateral
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liquid_surface_numbers_fit_the_shape_and_match_the_shader() {
        let layout = LiquidU::layout();
        assert!(layout.slots <= crate::uniforms::SLOTS);
        let source = include_str!("liquid_surface.wesl");
        for name in &layout.names {
            assert!(source.contains(&format!("u_{name}(")), "the shader never reads u_{name}()");
        }
    }
}
