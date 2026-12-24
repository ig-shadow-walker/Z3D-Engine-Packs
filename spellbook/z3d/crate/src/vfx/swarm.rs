//! A flock (the reference's `vfx/Swarm`): up to a few hundred agents on a flock worked out in the
//! vertex shader: ember birds, falling leaves, a blizzard of glyph cards, blood droplets,
//! drifting motes. One draw call however many agents, as long as they share a silhouette.
//!
//! The agents carry a seed and a slot and nothing else: the flock is a closed-form function of
//! time (see `swarm.wesl`), so every setting can change while it is in the air.
//!
//! `lattice_x * lattice_y * lattice_z` is the number of distinct cells. Ask for more agents than
//! that and they double up. `lattice_z` is the number of ranks strung out behind the lead, and
//! `lag` how far back the last of them is in seconds: a long thin skein is 4 x 2 x 16, a wall of
//! glyphs coming at you 14 x 10 x 2.
//!
//! ```ignore
//! // In a spell's `new`:
//! let swarm = Swarm::new(fx, SwarmOptions { capacity: 384, silhouette: Silhouette::Card, ..default() });
//! // In `on_spawn`:
//! swarm.roll(fx, Some(seed));
//! // Each frame:
//! swarm.set_basis(c.origin, c.direction, c.side, c.length);
//! swarm.set_colors(a, b, c3, Some(d));
//! swarm.update(fx, c.age, &SwarmParams { count: 200.0, lead_s: c.u, ..default() });
//! let front = swarm.lead_point();
//! // In `on_destroy`:
//! swarm.reset(fx);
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

/// What an agent looks like: a silhouette drawn in the fragment shader.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Silhouette {
    /// Swept wings with a real fold, the body along the heading.
    #[default]
    Bird = 0,
    /// A tapered lens with a midrib and a curl across the chord.
    Leaf = 1,
    /// A rounded plate carrying a glyph.
    Card = 2,
    /// A bulb and a tail, the tail towards the back.
    Droplet = 3,
    /// A soft round.
    Mote = 4,
}

/// Where the flock's lead point is, and how it moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LeadPath {
    /// A fixed point: a flock milling around a target.
    Point = 0,
    /// Down the cast's line, with a loft.
    #[default]
    Line = 1,
    /// A circle about the far point: a cyclone's debris, a summoning ring.
    Orbit = 2,
}

/// What a flock is made with.
#[derive(Clone, Debug)]
pub struct SwarmOptions {
    /// The most agents it will ever draw.
    pub capacity: usize,
    /// The silhouette it starts with (`SwarmParams::silhouette` can change it any frame).
    pub silhouette: Silhouette,
    /// Added light (embers) or ordinary blending (leaves).
    pub additive: bool,
    /// Where it's drawn among other transparent things at the same depth.
    pub render_order: f32,
    pub name: Option<String>,
}

impl Default for SwarmOptions {
    fn default() -> Self {
        SwarmOptions { capacity: 256, silhouette: Silhouette::Bird, additive: true, render_order: 12.0, name: None }
    }
}

/// Everything `update` reads (the reference's `swarmParams()`): metres, seconds, radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwarmParams {
    /// Live agents, held to the capacity.
    pub count: f32,

    // The lead.
    pub lead_mode: LeadPath,
    /// Where the lead is now, 0..1 along its path, and how fast that advances a second (the
    /// shader rewinds the lead by each rank's lag with it).
    pub lead_s: f32,
    pub lead_rate: f32,
    /// Metres the lead lofts at mid-span.
    pub lead_rise: f32,
    /// Metres downrange of the caster, to the caster's side, and off the floor.
    pub hand_forward: f32,
    pub hand_side: f32,
    pub hand_height: f32,
    /// Metres off the floor at the target.
    pub end_height: f32,
    /// Orbit: metres, metres above the target, turns per unit of `lead_s`.
    pub orbit_radius: f32,
    pub orbit_height: f32,
    pub orbit_turns: f32,

    // The formation.
    /// Cells across, up, and ranks strung out behind the lead.
    pub lattice_x: f32,
    pub lattice_y: f32,
    pub lattice_z: f32,
    /// Metres between cells sideways and up.
    pub spacing_side: f32,
    pub spacing_up: f32,
    /// Seconds the back rank trails the lead by.
    pub lag: f32,
    /// Metres of slop off the cell.
    pub jitter: f32,
    /// Radians a second the formation rolls.
    pub churn: f32,
    /// The share it swells by, and how fast (radians a second).
    pub breathe: f32,
    pub breathe_rate: f32,
    /// Metres of curl drift (keep it under half the spacing), features a metre, and its speed.
    pub wander: f32,
    pub wander_scale: f32,
    pub wander_speed: f32,
    /// 0 collapses every agent onto the lead's own path.
    pub gather: f32,

    // The body.
    /// Metres, nose to tail; span over length; plus or minus a share.
    pub size: f32,
    pub aspect: f32,
    pub size_jitter: f32,
    /// 0: the agent's own frame, 1: facing the camera.
    pub billboard: f32,
    /// Radians of roll per m/s² of sideways acceleration, and the most.
    pub bank: f32,
    pub bank_max: f32,
    /// The wings' fold as a share of the size, and beats a second.
    pub dihedral: f32,
    pub flap_rate: f32,
    /// A leaf's curl across the chord, as a share of the size.
    pub curl: f32,
    /// How much an edge-on card grows (1 or more).
    pub edge_stretch: f32,
    /// 0..1: agents appear as this passes their dice, over a wave this wide.
    pub reveal: f32,
    pub reveal_spread: f32,

    // The silhouette.
    pub silhouette: Silhouette,
    /// Bird: how far the wings rake back.
    pub sweep: f32,
    /// Card: a stroke's half-width in card units, strokes in the walk (1..6), the border's
    /// brightness.
    pub glyph_weight: f32,
    pub glyph_strokes: f32,
    pub card_frame: f32,
    /// What the light is multiplied by edge-on.
    pub edge_gain: f32,
    /// 0: emissive, 1: wrapped diffuse.
    pub lit: f32,

    // Colour.
    /// Where in the gradient the flock sits, a walk along it per agent, and from head to tail.
    pub tint: f32,
    pub tint_jitter: f32,
    pub tint_along: f32,
    pub opacity: f32,
    pub glow: f32,
    /// Metres of depth feather against solid things.
    pub soft_fade: f32,
}

impl Default for SwarmParams {
    fn default() -> Self {
        SwarmParams {
            count: 96.0,
            lead_mode: LeadPath::Line,
            lead_s: 0.0,
            lead_rate: 1.0,
            lead_rise: 1.2,
            hand_forward: 0.6,
            hand_side: 0.35,
            hand_height: 1.4,
            end_height: 0.9,
            orbit_radius: 3.0,
            orbit_height: 1.5,
            orbit_turns: 1.0,
            lattice_x: 6.0,
            lattice_y: 3.0,
            lattice_z: 8.0,
            spacing_side: 0.5,
            spacing_up: 0.35,
            lag: 0.5,
            jitter: 0.12,
            churn: 0.7,
            breathe: 0.18,
            breathe_rate: 1.6,
            wander: 0.14,
            wander_scale: 0.5,
            wander_speed: 0.5,
            gather: 1.0,
            size: 0.32,
            aspect: 1.5,
            size_jitter: 0.3,
            billboard: 0.0,
            bank: 0.06,
            bank_max: 1.2,
            dihedral: 0.3,
            flap_rate: 5.0,
            curl: 0.0,
            edge_stretch: 1.6,
            reveal: 1.0,
            reveal_spread: 0.35,
            silhouette: Silhouette::Bird,
            sweep: 0.85,
            glyph_weight: 0.07,
            glyph_strokes: 4.0,
            card_frame: 0.35,
            edge_gain: 2.4,
            lit: 0.0,
            tint: 0.2,
            tint_jitter: 0.25,
            tint_along: 0.35,
            opacity: 1.0,
            glow: 1.3,
            soft_fade: 0.35,
        }
    }
}

/// Every setting `update` takes, with its default.
pub fn swarm_params() -> SwarmParams {
    SwarmParams::default()
}

fx_uniforms! {
    pub struct SwarmU {
        seed: f32,
        lead_mode: f32,
        lead_a: Vec3,
        lead_b: Vec3,
        forward: Vec3,
        side_axis: Vec3,
        lead_rise: f32,
        lead_s: f32,
        lead_rate: f32,
        orbit_radius: f32,
        orbit_height: f32,
        orbit_turns: f32,
        lattice: Vec3,
        spacing_side: f32,
        spacing_up: f32,
        lag: f32,
        jitter: f32,
        churn: f32,
        breathe: f32,
        breathe_rate: f32,
        wander: f32,
        wander_scale: f32,
        wander_speed: f32,
        gather: f32,
        size: f32,
        aspect: f32,
        size_jitter: f32,
        billboard: f32,
        bank: f32,
        bank_max: f32,
        dihedral: f32,
        flap_rate: f32,
        curl: f32,
        edge_stretch: f32,
        reveal: f32,
        reveal_spread: f32,
        shape: f32,
        sweep: f32,
        glyph_weight: f32,
        glyph_strokes: f32,
        card_frame: f32,
        edge_gain: f32,
        lit: f32,
        color_a: Vec3,
        color_b: Vec3,
        color_c: Vec3,
        color_d: Vec3,
        tint: f32,
        tint_jitter: f32,
        tint_along: f32,
        opacity: f32,
        glow: f32,
        global_glow: f32,
        soft_fade: f32,
        additive: f32,
        // The colony part (see `ColonyForm`).
        shape_a: f32,
        shape_b: f32,
        shape_blend: f32,
        condense: f32,
        shape_size: Vec3,
        shape_offset: Vec3,
        shape_spin: f32,
        shape_fill: f32,
        shape_steps: f32,
        shape_slack: f32,
        shape_rough: f32,
        wave_amp: f32,
        wave_length: f32,
        wave_speed: f32,
        wave_axis: Vec3,
        cling: f32,
        floor_y: f32,
        crawl_height: f32,
        disrupt_region: Vec4,
        disrupt_power: Vec4,
        disrupt_shard: Vec4,
    }
}

/// The colony part of the flock's shader, as the shader takes it: a shape to settle onto, a
/// density wave and crawling. A plain flock leaves it idle; `vfx::colony::ColonySwarm` drives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColonyForm {
    /// The two shapes (0 ball, 1 wall, 2 spear, 3 fist, 4 ring, 5 column) and the blend of their
    /// fields.
    pub shape_a: f32,
    pub shape_b: f32,
    pub shape_blend: f32,
    /// 0 a flock, 1 the shape.
    pub condense: f32,
    /// Metres: half-width, half-height, half-depth.
    pub shape_size: Vec3,
    /// Metres from the lead: forward, side, up.
    pub shape_offset: Vec3,
    pub shape_spin: f32,
    pub shape_fill: f32,
    pub shape_steps: f32,
    pub shape_slack: f32,
    pub shape_rough: f32,
    pub wave_amp: f32,
    pub wave_length: f32,
    pub wave_speed: f32,
    /// Unit, in the world.
    pub wave_axis: Vec3,
    pub cling: f32,
    pub floor_y: f32,
    pub crawl_height: f32,
}

impl ColonyForm {
    /// Nothing settles, bunches or crawls: a plain flock.
    pub const IDLE: ColonyForm = ColonyForm {
        shape_a: 0.0,
        shape_b: 0.0,
        shape_blend: 0.0,
        condense: 0.0,
        shape_size: Vec3::splat(1.4),
        shape_offset: Vec3::ZERO,
        shape_spin: 0.0,
        shape_fill: 0.6,
        shape_steps: 3.0,
        shape_slack: 0.85,
        shape_rough: 0.06,
        wave_amp: 0.0,
        wave_length: 2.5,
        wave_speed: 3.0,
        wave_axis: Vec3::Y,
        cling: 0.0,
        floor_y: 0.0,
        crawl_height: 0.12,
    };
}

/// One three-column card for each agent's seed, in slot order (the reference's instanced card:
/// the middle column is what lets the wings fold).
fn swarm_mesh(seeds: &[f32]) -> Mesh {
    let columns = [-1.0f32, 0.0, 1.0];
    let mut positions = Vec::with_capacity(seeds.len() * 6);
    let mut uvs = Vec::with_capacity(seeds.len() * 6);
    let mut dice = Vec::with_capacity(seeds.len() * 6);
    let mut indices = Vec::with_capacity(seeds.len() * 12);
    for (slot, seed) in seeds.iter().enumerate() {
        let base = (slot * 6) as u32;
        for column in columns {
            for row in 0..2 {
                positions.push([column, if row == 0 { -1.0 } else { 1.0 }, 0.0]);
                uvs.push([(column + 1.0) * 0.5, row as f32]);
                dice.push([*seed, slot as f32, 0.0, 0.0]);
            }
        }
        for c in 0..2u32 {
            let a = base + c * 2;
            indices.extend_from_slice(&[a, a + 2, a + 1, a + 1, a + 2, a + 3]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(ATTRIBUTE_FX[0], dice);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// A flock a spell owns: made in the spell's `new`, driven every frame, reset in `on_destroy`.
pub struct Swarm {
    shape: ShapeId,
    capacity: usize,
    additive: bool,
    /// Each agent's seed (0..1): the only thing an agent carries.
    seeds: Vec<f32>,
    /// How many agents the mesh was last built for, and whether the seeds changed since.
    built: usize,
    stale: bool,
    origin: Vec3,
    direction: Vec3,
    side: Vec3,
    length: f32,
    colors: [Vec3; 4],
    /// What `update` was last given.
    p: SwarmParams,
    /// The cast's number: it shifts the whole lattice.
    pub seed: f32,
    live: usize,
}

impl Swarm {
    pub fn new(fx: &mut Fx, options: SwarmOptions) -> Self {
        let capacity = options.capacity.max(1);
        let label = options.name.unwrap_or_else(|| "Swarm".to_string());
        let blend = if options.additive { FxBlend::Add } else { FxBlend::Blend };
        let mut desc = shape_desc::<SwarmU>(label, swarm_mesh(&[0.0]), "vfx/swarm.wesl", include_str!("swarm.wesl"), blend, true);
        desc.reads_depth = true;
        desc.depth_bias = options.render_order;
        let shape = fx.shapes.add(desc);
        fx.shapes.get_mut(shape).visible = false;
        let colour = |text: &str| hex(text).unwrap_or(Vec3::ONE);
        let seeds = (0..capacity).map(|_| fx.rand()).collect();
        Swarm {
            shape,
            capacity,
            additive: options.additive,
            seeds,
            built: 1,
            stale: true,
            origin: Vec3::ZERO,
            direction: Vec3::Z,
            side: Vec3::X,
            length: 1.0,
            colors: [colour("#ffe6b0"), colour("#ff8a3c"), colour("#8a2a0c"), colour("#1a0a06")],
            p: SwarmParams { silhouette: options.silhouette, ..default() },
            seed: 0.0,
            live: 0,
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Agents drawn on the last update (a spell's `instance_count`).
    pub fn count(&self) -> usize {
        self.live
    }

    /// One, however many agents.
    pub fn draw_calls(&self) -> usize {
        1
    }

    /// The gradient's four colours, none worked out from another. `d`: `None` repeats `c`.
    pub fn set_colors(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Option<Vec3>) -> &mut Self {
        self.colors = [a, b, c, d.unwrap_or(c)];
        self
    }

    /// The cast's frame: once a frame.
    pub fn set_basis(&mut self, origin: Vec3, direction: Vec3, side: Vec3, length: f32) -> &mut Self {
        self.origin = origin;
        self.direction = direction;
        self.side = side;
        self.length = length.max(0.01);
        self
    }

    /// Rolls every agent's seed again, from the cast's random numbers: in `on_spawn` and nowhere
    /// else. `seed` is the cast's own number, which shifts the whole lattice (rolled if `None`).
    pub fn roll(&mut self, fx: &mut Fx, seed: Option<f32>) -> &mut Self {
        self.seed = match seed {
            Some(seed) => seed,
            None => fx.rand() * 100.0,
        };
        for s in &mut self.seeds {
            *s = fx.rand();
        }
        self.stale = true;
        self
    }

    /// Hides the flock, ready for the next cast.
    pub fn reset(&mut self, fx: &mut Fx) {
        self.live = 0;
        fx.shapes.get_mut(self.shape).visible = false;
    }

    /// The lead's two ends, from the basis and the settings.
    fn ends(&self, p: &SwarmParams) -> (Vec3, Vec3) {
        let a = (self.origin + self.direction * p.hand_forward + self.side * p.hand_side).with_y(p.hand_height);
        let b = (self.origin + self.direction * self.length).with_y(p.end_height);
        (a, b)
    }

    /// Gives the shader this frame's settings. `_now` is the cast's age, taken for symmetry with
    /// the other blocks: the flock's own clock is the shaders' shared one, so its churn doesn't
    /// start again with every cast.
    pub fn update(&mut self, fx: &mut Fx, now: f32, p: &SwarmParams) {
        self.update_form(fx, now, p, &ColonyForm::IDLE);
    }

    /// `update`, with the colony part of the shader driven too.
    pub fn update_form(&mut self, fx: &mut Fx, _now: f32, p: &SwarmParams, form: &ColonyForm) {
        self.p = *p;
        let count = (p.count.round().max(0.0) as usize).min(self.capacity);
        self.live = count;

        let (disrupt_region, disrupt_power, disrupt_shard) = fx.hooks.disrupt_uniforms();
        let global_glow = fx.g.glow;
        let shape = fx.shapes.get_mut(self.shape);
        shape.visible = count > 0 && p.opacity > 0.0 && p.size > 0.0;
        if count > 0 && (self.stale || self.built != count) {
            shape.set_mesh(swarm_mesh(&self.seeds[..count]));
            self.built = count;
            self.stale = false;
        }

        let (lead_a, lead_b) = self.ends(p);
        SwarmU {
            seed: self.seed,
            lead_mode: p.lead_mode as u8 as f32,
            lead_a,
            lead_b,
            forward: self.direction,
            side_axis: self.side,
            lead_rise: p.lead_rise,
            lead_s: p.lead_s,
            lead_rate: p.lead_rate,
            orbit_radius: p.orbit_radius,
            orbit_height: p.orbit_height,
            orbit_turns: p.orbit_turns,
            lattice: Vec3::new(p.lattice_x.round().max(1.0), p.lattice_y.round().max(1.0), p.lattice_z.round().max(1.0)),
            spacing_side: p.spacing_side,
            spacing_up: p.spacing_up,
            lag: p.lag,
            jitter: p.jitter,
            churn: p.churn,
            breathe: p.breathe,
            breathe_rate: p.breathe_rate,
            wander: p.wander,
            wander_scale: p.wander_scale,
            wander_speed: p.wander_speed,
            gather: p.gather,
            size: p.size,
            aspect: p.aspect,
            size_jitter: p.size_jitter,
            billboard: p.billboard,
            bank: p.bank,
            bank_max: p.bank_max,
            dihedral: p.dihedral,
            flap_rate: p.flap_rate,
            curl: p.curl,
            edge_stretch: p.edge_stretch,
            reveal: p.reveal,
            reveal_spread: p.reveal_spread,
            shape: p.silhouette as u8 as f32,
            sweep: p.sweep,
            glyph_weight: p.glyph_weight,
            glyph_strokes: p.glyph_strokes,
            card_frame: p.card_frame,
            edge_gain: p.edge_gain,
            lit: p.lit,
            color_a: self.colors[0],
            color_b: self.colors[1],
            color_c: self.colors[2],
            color_d: self.colors[3],
            tint: p.tint,
            tint_jitter: p.tint_jitter,
            tint_along: p.tint_along,
            opacity: p.opacity,
            glow: p.glow,
            global_glow,
            soft_fade: p.soft_fade,
            additive: if self.additive { 1.0 } else { 0.0 },
            shape_a: form.shape_a,
            shape_b: form.shape_b,
            shape_blend: form.shape_blend,
            condense: form.condense,
            shape_size: form.shape_size,
            shape_offset: form.shape_offset,
            shape_spin: form.shape_spin,
            shape_fill: form.shape_fill,
            shape_steps: form.shape_steps,
            shape_slack: form.shape_slack,
            shape_rough: form.shape_rough,
            wave_amp: form.wave_amp,
            wave_length: form.wave_length,
            wave_speed: form.wave_speed,
            wave_axis: form.wave_axis,
            cling: form.cling,
            floor_y: form.floor_y,
            crawl_height: form.crawl_height,
            disrupt_region,
            disrupt_power,
            disrupt_shard,
        }
        .set(shape);
    }

    /// The cast's direction and side, as `set_basis` last gave them.
    pub fn direction(&self) -> Vec3 {
        self.direction
    }

    pub fn side(&self) -> Vec3 {
        self.side
    }

    /// Where the lead point is now (cast space), from what `update` was last given: what the
    /// shader's `lead_at` works out, for a light, a burst or an emitter on the flock's front.
    pub fn lead_point(&self) -> Vec3 {
        let p = &self.p;
        match p.lead_mode {
            LeadPath::Orbit => {
                let a = p.lead_s * std::f32::consts::TAU * p.orbit_turns;
                let mut out = self.origin + self.direction * self.length;
                out.x += a.cos() * p.orbit_radius;
                out.z += a.sin() * p.orbit_radius;
                out.with_y(p.end_height + p.orbit_height)
            }
            LeadPath::Line => {
                let t = p.lead_s.clamp(-0.5, 1.0);
                let (a, b) = self.ends(p);
                let mut out = a.lerp(b, t);
                out.y += p.lead_rise * (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin();
                out
            }
            LeadPath::Point => (self.origin + self.direction * self.length).with_y(p.end_height),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_is_three_columns_and_four_triangles() {
        let mesh = swarm_mesh(&[0.25, 0.75]);
        assert_eq!(mesh.count_vertices(), 12);
        let Some(Indices::U32(indices)) = mesh.indices() else { panic!("no indices") };
        assert_eq!(indices.len(), 24);
        assert_eq!(&indices[12..18], &[6, 8, 7, 7, 8, 9]);
    }
}

/// The flock's path numbers as `update` last set them, under the shader's own names: for a shape
/// that mirrors `agent_at` (materials/ember_trail, the reference's EmberTrailMaterial, which shares
/// the flock's uniform objects).
#[derive(Clone, Copy, Debug, Default)]
pub struct SwarmPath {
    pub seed: f32,
    pub lead_mode: f32,
    pub lead_a: Vec3,
    pub lead_b: Vec3,
    pub forward: Vec3,
    pub side_axis: Vec3,
    pub lead_rise: f32,
    pub lead_s: f32,
    pub lead_rate: f32,
    pub orbit_radius: f32,
    pub orbit_height: f32,
    pub orbit_turns: f32,
    pub lattice: Vec3,
    pub spacing_side: f32,
    pub spacing_up: f32,
    pub lag: f32,
    pub jitter: f32,
    pub churn: f32,
    pub breathe: f32,
    pub breathe_rate: f32,
    pub wander: f32,
    pub wander_scale: f32,
    pub wander_speed: f32,
    pub gather: f32,
}

impl Swarm {
    /// Each agent's seed (0..1), slot by slot (the reference's `seeds`).
    pub fn seeds(&self) -> &[f32] {
        &self.seeds
    }

    /// The path numbers `update` last gave the shader.
    pub fn path(&self) -> SwarmPath {
        let p = &self.p;
        let (lead_a, lead_b) = self.ends(p);
        SwarmPath {
            seed: self.seed,
            lead_mode: p.lead_mode as u8 as f32,
            lead_a,
            lead_b,
            forward: self.direction,
            side_axis: self.side,
            lead_rise: p.lead_rise,
            lead_s: p.lead_s,
            lead_rate: p.lead_rate,
            orbit_radius: p.orbit_radius,
            orbit_height: p.orbit_height,
            orbit_turns: p.orbit_turns,
            lattice: Vec3::new(p.lattice_x.round().max(1.0), p.lattice_y.round().max(1.0), p.lattice_z.round().max(1.0)),
            spacing_side: p.spacing_side,
            spacing_up: p.spacing_up,
            lag: p.lag,
            jitter: p.jitter,
            churn: p.churn,
            breathe: p.breathe,
            breathe_rate: p.breathe_rate,
            wander: p.wander,
            wander_scale: p.wander_scale,
            wander_speed: p.wander_speed,
            gather: p.gather,
        }
    }
}
