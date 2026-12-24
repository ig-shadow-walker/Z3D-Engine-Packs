//! Spellbreak: a bell of arcane glass closes over the zone, stands for a beat and breaks (the
//! reference's `SpellbreakAbility`). It is the one spell that reaches outside its own shapes: it
//! holds the disruption hook and publishes a sphere (a centre, a radius and three powers) that
//! other spells' shaders read, so whatever stands inside is drained, dimmed and eroded.
//!
//! Three beats run on their own clock from the moment the front lands: the bell closing
//! (`sealTime`), the bell standing (`holdTime`) and a pressure ring crossing the zone after it
//! breaks (`ringTime`). While the front is still in the air the field is already open at
//! `warnSpan` of its radius.
//!
//! A cast keeps a seed, one flag and two clocks.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use z3d_engine::prelude::*;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::math::{ease, lerp};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Spellbreak as Settings, SpellSettings, SpellbookSettings};
use crate::shell_block;
use crate::vfx::distortion::{DistortionFacing, DistortionField, DistortionMode, DistortionOptions, DistortionParams};
use crate::vfx::scene_hooks::{Hook, HookOwner, HookToken};
use crate::vfx::shatter_field::{ShatterField, ShatterLayout, ShatterLook, ShatterOptions, ShatterParams};
use crate::vfx::shell::{Shell, ShellMode, ShellOptions, ShellState};

/// Two silhouettes, so the field doesn't read as one pane copied.
const PANE_VARIANTS: usize = 2;
/// The most panes in the air: `paneCount` is clamped into this.
const MAX_PANES: usize = 180;
/// The most places round the bell a frame's glints start from.
const GLINT_ARCS: usize = 5;

/// One pane of glass, inside a unit sphere centred on its own origin (the tumble turns about
/// that point). An irregular convex outline, two faces and a band of side quads, flat shaded so
/// the edge catches the light apart from the faces.
fn pane_mesh(variant: usize, sides: f32, thickness: f32, ragged: f32) -> Mesh {
    let sides = (sides.round() as usize).clamp(3, 8);
    let half = thickness.max(0.004) * 0.5;
    let ragged = saturate(ragged) as f64;
    let count = sides as f64;

    // The same two panes every time, whatever else has been cast.
    let hash = |n: f64| {
        let s = ((n + variant as f64 * 37.13) * 12.9898).sin() * 43758.5453;
        s - s.floor()
    };

    let mut rim: Vec<[f32; 2]> = Vec::with_capacity(sides);
    for i in 0..sides {
        let f = i as f64;
        let bearing = (f / count + (hash(f * 1.7) - 0.5) * (ragged * 0.7 / count)) * std::f64::consts::TAU;
        let reach = 0.5 * (1.0 - ragged * 0.55 * hash(f * 3.9 + 11.0));
        rim.push([(bearing.cos() * reach) as f32, (bearing.sin() * reach) as f32]);
    }

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(sides * 12);
    for i in 0..sides {
        let a = rim[i];
        let b = rim[(i + 1) % sides];
        positions.extend_from_slice(&[[0.0, half, 0.0], [a[0], half, a[1]], [b[0], half, b[1]]]);
        positions.extend_from_slice(&[[0.0, -half, 0.0], [b[0], -half, b[1]], [a[0], -half, a[1]]]);
        positions.extend_from_slice(&[[a[0], half, a[1]], [a[0], -half, a[1]], [b[0], half, b[1]]]);
        positions.extend_from_slice(&[[b[0], half, b[1]], [a[0], -half, a[1]], [b[0], -half, b[1]]]);
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh
}

/// The spell's settings as its own file has them: the panes are cut before any cast.
fn file_settings() -> Settings {
    let mut s = Settings::default();
    if let Ok(table) = include_str!("../../../../assets/spells/spellbreak.spell.toml").parse::<toml::Table>() {
        if let Some(t) = table.get("settings").and_then(|t| t.as_table()) {
            s.apply(t);
        }
    }
    s
}

/// A beat's length in seconds, under the global lifetime.
fn span(seconds: f32, g: &SpellbookSettings) -> f32 {
    (seconds * g.lifetime).max(0.01)
}

/// The footprint, metres.
fn zone_radius(s: &Settings) -> f32 {
    s.zone_radius.max(0.2)
}

/// Where the zone is: the far end of the aimed line, on the floor.
fn zone_centre(c: &CastCtx) -> Vec3 {
    c.point_at(1.0).with_y(0.0)
}

pub struct Spellbreak {
    /// The bell.
    bell: Shell,
    /// What is left of it.
    panes: ShatterField,
    /// The pressure ring after the break.
    push: DistortionField,
    glints: ParticleId,
    dust: ParticleId,
    grit: ParticleId,
    glint_emitter: RateEmitter,
    dust_emitter: RateEmitter,
    grit_emitter: RateEmitter,
    owner: HookOwner,
    /// The borrowed disruption hook. None between casts.
    field: Option<HookToken>,
    /// Decorrelates the bell's billow and the panes' seed.
    seed: f32,
    /// One way: the bell breaks once.
    broken: bool,
    /// Seconds since the front landed.
    land: f32,
    /// Seconds since the bell broke.
    since: f32,
    live: usize,
    light_pulse: f32,
    light_pulse_speed: f32,
}

impl Spellbreak {
    /// 0..1: how far the bell has closed.
    fn seal_amount(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        saturate(self.land / span(s.seal_time, g))
    }

    /// 0..1: how far the pressure ring has crossed the zone.
    fn ring_amount(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        if !self.broken {
            return 0.0;
        }
        saturate(self.since / span(s.ring_time, g))
    }

    /// The hook, the bell, the panes, the pressure ring and the particles from the settings and
    /// the cast as they are now. `fade` is 1 while the cast stands and falls to 0 as it lets go.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        self.light_pulse = s.light_pulse;
        self.light_pulse_speed = s.light_pulse_speed;

        let centre = zone_centre(c);
        let radius = zone_radius(s);
        let travelling = c.phase == CastPhase::Travel;
        let seal = if travelling { 0.0 } else { self.seal_amount(s, g) };
        let ring = self.ring_amount(s, g);

        // The field, which is the spell.
        self.sync_field(s, c, fx, fade, travelling, seal);

        // The bell. Its two radii follow the aim circle.
        let mut glass = shell_block!(s, glass);
        glass.radius = (radius * s.dome_start).max(0.01);
        glass.radius_end = (radius * s.dome_span).max(0.02);

        // The bell doesn't dim when it breaks, it stops existing: a cubic drop over the first
        // fifth of the ring beat hands over to the panes.
        let gone = if self.broken { ease::in_cubic(saturate(self.since / (span(s.ring_time, g) * 0.2))) } else { 0.0 };
        // Another Spellbreak has the room: say so on the rim.
        let owned = if self.field.is_some_and(|token| !fx.hooks.driving(token)) { 0.45 } else { 1.0 };
        let bell_fade = if travelling { 0.0 } else { fade * (1.0 - gone) * owned };
        let state = ShellState { origin: Some(centre), axis: Some(Vec3::Y), side: Some(c.side), span: radius * 2.0, t: seal, fade: bell_fade, seed: self.seed };
        self.bell.sync(fx, &glass, &state);
        self.bell.set_visible(fx, bell_fade > 0.002);

        // The panes.
        let p = ShatterParams {
            layout: ShatterLayout::Zone,
            origin: Some(c.origin),
            direction: Some(c.direction),
            side: Some(c.side),
            length: c.length,
            centre: Some(centre),
            radius: radius * s.pane_spawn_span,
            width: radius,
            spawn_radius: s.pane_spawn_radius,
            spawn_height: s.pane_spawn_height,
            speed: s.pane_speed,
            speed_jitter: s.pane_speed_jitter,
            spread: s.pane_spread,
            up_bias: s.pane_up,
            inherit: None,
            inherit_scale: 1.0,
            gravity: s.pane_gravity,
            drag: s.pane_drag,
            size: s.pane_size,
            size_jitter: s.pane_size_jitter,
            shrink: s.pane_shrink,
            shrink_power: s.pane_shrink_power,
            spin: s.pane_spin,
            spin_jitter: s.pane_spin_jitter,
            lifetime: s.pane_lifetime,
            floor: 0.0,
            floor_spin: s.pane_floor_spin,
            randomness: g.randomness,
        };
        self.panes.sync(&ShatterLook {
            color_a: Some(s.color_pane_a),
            color_b: Some(s.color_pane_b),
            color_edge: Some(s.color_pane_edge),
            color_scene: Some(s.color_pane_scene),
            opacity: s.pane_opacity * g.opacity,
            glow: s.pane_glow * g.glow,
            rim: s.pane_rim * g.fresnel,
            rim_power: s.pane_rim_power,
            shade: s.pane_shade,
            ambient: s.pane_ambient,
            fade_start: s.pane_fade_start,
            soft: s.pane_soft,
            scene_mix: s.pane_scene_mix,
            refract: s.pane_refract,
            saturation: s.pane_saturation,
        });
        self.live = 1 + self.panes.update(fx, c.age, &p);

        // The push. `wave` is where the front is, metres from the anchor, read off the beat.
        let push_radius = (radius * s.push_span).max(0.05);
        self.push.set_anchor_xyz(centre.x, s.push_lift, centre.z);
        self.push.update(
            fx,
            &DistortionParams {
                width: push_radius * 2.0,
                height: push_radius * 2.0,
                radius: push_radius,
                wave: push_radius * ring,
                thickness: s.push_thickness,
                compression: s.push_compression,
                rarefaction: s.push_rarefaction,
                rings: s.push_rings,
                ring_gap: s.push_ring_gap,
                ring_decay: s.push_ring_decay,
                window: s.push_window,
                max_offset: s.push_max_offset,
                depth_fade: s.push_depth_fade,
                seed: self.seed,
                strength: s.push_strength * fade,
                opacity: s.push_opacity,
                ..default()
            },
        );
        self.push.set_visible(fx, self.broken && ring < 0.999 && fade > 0.01);

        // The three particle systems.
        let glints = fx.particles.sys(self.glints);
        glints.set_gradient(s.color_glint_a, s.color_glint_b, s.color_glint_c, Some(s.color_glint_d));
        glints.u.gravity = Vec3::new(0.0, s.glint_gravity, 0.0);
        glints.u.size_scale = s.glint_size * g.particle_size * 7.0;
        glints.u.life_scale = s.glint_lifetime * 0.5 * g.particle_lifetime;
        glints.u.speed_scale = g.particle_speed;
        glints.u.opacity = g.opacity;
        glints.u.glow = 1.1 * g.glow;
        glints.u.stretch = s.glint_stretch;
        glints.u.turbulence = 0.22 * g.turbulence;

        let dust = fx.particles.sys(self.dust);
        dust.set_gradient(s.color_dust_a, s.color_dust_b, s.color_dust_c, Some(s.color_dust_d));
        dust.u.gravity = Vec3::new(0.0, s.dust_rise, 0.0);
        dust.u.size_scale = s.dust_size * g.particle_size * 7.0;
        dust.u.life_scale = s.dust_lifetime * 0.5 * g.particle_lifetime;
        dust.u.speed_scale = g.particle_speed;
        dust.u.opacity = g.opacity;
        dust.u.turbulence = s.dust_turbulence * g.turbulence;

        let grit = fx.particles.sys(self.grit);
        grit.set_gradient(s.color_grit_a, s.color_grit_b, s.color_grit_c, Some(s.color_grit_d));
        grit.u.gravity = Vec3::new(0.0, s.grit_gravity, 0.0);
        grit.u.size_scale = s.grit_size * g.particle_size * 7.0;
        grit.u.life_scale = g.particle_lifetime;
        grit.u.speed_scale = g.particle_speed;
        grit.u.opacity = g.opacity;
    }

    /// The published region. While the front is in the air the field is already open at
    /// `warnSpan` of its radius, ramped by how far the front has travelled; once it lands it
    /// grows to full with the seal, and the erosion spikes on the frame the bell breaks.
    fn sync_field(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32, travelling: bool, seal: f32) {
        let Some(token) = self.field else { return };

        let full = (zone_radius(s) * s.field_span).max(0.05);
        let warn = full * saturate(s.warn_span);
        let centre = zone_centre(c);

        let (radius, drain, fracture, dim) = if travelling {
            let reach = saturate(c.u);
            (lerp(full * 0.15, warn, reach), s.warn_drain * reach, 0.0, s.warn_dim * reach)
        } else {
            // The bite: read off a timestamp, so it can be re-shaped while it is half over.
            let mut fracture = s.fracture * seal;
            if self.broken {
                let bite = 1.0 - saturate(self.since / s.fracture_fall.max(0.02));
                fracture = lerp(s.fracture, s.fracture_bite, ease::out_cubic(bite));
            }
            (lerp(warn, full, seal), s.drain * seal, fracture, s.dim * seal)
        };

        // A sphere, so the lift matters: at 0 a bolt at chest height is half outside it.
        fx.hooks.disrupt(token).at(centre.x, centre.y + s.field_lift, centre.z).region(radius, s.field_edge).power(drain, fracture, dim).shard_size(s.shard_pixels).blend(fade);
    }

    /// A small null flare at the hand as the front leaves it.
    fn cast_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let position = (c.origin + c.direction * 0.6).with_y(1.25);
        fx.emit(
            self.glints,
            (22.0 * g.particle_count).round() as usize,
            Emit { position, radius: 0.16, direction: Some(c.direction), speed: s.glint_speed * 1.4, speed_variance: 0.7, spread: 0.6, size: 0.14, size_variance: 0.6, life: s.glint_lifetime * 0.7, life_variance: 0.5, spin: 0.0, ..default() },
        );
        c.light_boost = s.light_intensity * 0.3 * g.explosion_intensity;
    }

    /// Everything the standing cast sheds. `scale` thins it as the cast lets go.
    fn zone_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        let radius = zone_radius(s);
        let centre = zone_centre(c);

        // Glints, on the bell's own surface.
        let mut glint_count = (self.glint_emitter.tick(dt, s.glint_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if glint_count > 0 {
            let shell = radius * s.dome_span.max(0.02);
            let per = (glint_count as f32 / glint_count.min(GLINT_ARCS) as f32).ceil() as usize;
            while glint_count > 0 {
                let a = fx.rand() * TAU;
                let e = fx.rand() * PI * 0.5;
                let ring = e.cos() * shell;
                let position = Vec3::new(centre.x + a.cos() * ring, e.sin() * shell * s.glass_height.max(0.02), centre.z + a.sin() * ring);
                let direction = Vec3::new(a.cos() * 0.5, 0.7, a.sin() * 0.5).normalize();
                fx.emit(
                    self.glints,
                    per.min(glint_count),
                    Emit { position, radius: radius * 0.05 + 0.04, direction: Some(direction), speed: s.glint_speed, speed_variance: 0.8, spread: 0.7, size: 0.11, size_variance: 0.7, life: s.glint_lifetime, life_variance: 0.55, spin: 0.0, ..default() },
                );
                glint_count = glint_count.saturating_sub(per);
            }
        }

        // The drained colour, coming out of the whole volume.
        let dust_count = (self.dust_emitter.tick(dt, s.dust_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if dust_count > 0 {
            let a = fx.rand() * TAU;
            let r = radius * fx.rand().sqrt();
            let position = Vec3::new(centre.x + a.cos() * r, fx.rand_range(0.1, s.field_lift * 1.6), centre.z + a.sin() * r);
            fx.emit(
                self.dust,
                dust_count,
                Emit { position, radius: radius * 0.16, direction: Some(Vec3::Y), speed: s.dust_speed, speed_variance: 0.75, spread: 1.0, size: 0.5, size_variance: 0.55, life: s.dust_lifetime, life_variance: 0.5, spin: 0.25, ..default() },
            );
        }

        // Grit, only once there is broken glass to make it.
        if !self.broken {
            return;
        }
        let grit_count = (self.grit_emitter.tick(dt, s.grit_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if grit_count > 0 {
            let a = fx.rand() * TAU;
            let r = radius * fx.rand().sqrt();
            let position = Vec3::new(centre.x + a.cos() * r, 0.08, centre.z + a.sin() * r);
            fx.emit(
                self.grit,
                grit_count,
                Emit { position, radius: radius * 0.12, direction: Some(Vec3::Y), speed: s.grit_speed, speed_variance: 0.7, spread: 0.85, size: 0.09, size_variance: 0.7, life: s.grit_lifetime, life_variance: 0.5, spin: 9.0, ..default() },
            );
        }
    }

    /// The one-shot, tested against the beat lengths as they are now.
    fn check_beats(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        if self.broken {
            return;
        }
        if self.land < span(s.seal_time, fx.g) + span(s.hold_time, fx.g) {
            return;
        }
        self.broken = true;
        self.since = 0.0;
        self.break_fx(s, c, fx);
    }

    /// The bell goes: the panes, the shell of dead air, the ring, the flash.
    fn break_fx(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let radius = zone_radius(s);
        let hit = zone_centre(c);

        self.panes.burst(fx, c.age, ((s.pane_count * g.particle_count).round() as usize).min(MAX_PANES), 1.0, 0.0);

        // The shell of dead air over the zone.
        fx.burst(
            BurstMode::Air,
            hit.with_y(s.field_lift * 0.7),
            BurstOptions {
                radius: s.burst_size * 0.2,
                end_radius: s.burst_size * g.explosion_intensity,
                life: 0.55,
                intensity: s.burst_intensity,
                opacity: 0.7,
                fresnel: 1.8,
                displace: 0.35,
                squash: 0.8,
                color_a: Some(s.color_burst_a),
                color_b: Some(s.color_burst_b),
                color_c: Some(s.color_burst_c),
                ..default()
            },
        );

        // The ring on the floor, under the pressure front.
        fx.decal(DecalType::Shockwave, hit, DecalOptions { radius: radius * s.shock_span * g.explosion_intensity, life: 0.7, width: 0.05, intensity: 1.0, color_a: Some(s.color_shock_a), color_b: Some(s.color_shock_b), ..default() });

        // Glints, grit and a hard slug of drained colour, all at once.
        let slug = Emit { position: hit, radius: radius * 0.7, direction: Some(Vec3::Y), speed: s.glint_speed * 2.1, speed_variance: 0.85, spread: 0.95, size: 0.16, size_variance: 0.8, life: s.glint_lifetime * 1.5, life_variance: 0.6, spin: 0.0, ..default() };
        fx.emit(self.glints, (s.glint_break * g.particle_count).round() as usize, Emit { ..slug });
        let slug = Emit { radius: radius * 0.55, speed: s.dust_speed * 2.6, spread: 1.0, size: 0.9, life: s.dust_lifetime * 1.2, spin: 0.4, ..slug };
        fx.emit(self.dust, (s.dust_break * g.particle_count).round() as usize, Emit { ..slug });
        let slug = Emit { radius: radius * 0.6, speed: s.grit_speed * 1.8, spread: 0.85, size: 0.11, life: s.grit_lifetime * 1.3, spin: 11.0, ..slug };
        fx.emit(self.grit, (s.grit_break * g.particle_count).round() as usize, slug);

        fx.shake(s.break_shake * g.explosion_intensity * g.camera_shake);
        fx.flash(s.color_flash, s.break_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.4 * g.explosion_intensity;
    }
}

impl Ability for Spellbreak {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let file = file_settings();

        // A dome, for the seal band where it meets the floor: the brightest line on the shape.
        let bell = Shell::new(fx, ShellOptions { mode: ShellMode::Dome, prefix: "glass".into(), nodes: 44, sides: 52, render_order: 13.0, ..default() });

        let panes = ShatterField::new(
            fx,
            |variant| pane_mesh(variant, file.pane_sides, file.pane_thickness, file.pane_ragged),
            ShatterOptions { variants: PANE_VARIANTS, capacity: MAX_PANES, render_order: 7.0, name: Some("spellbreak.panes".into()), ..default() },
        );

        // Billboarded, so the front reads as a sphere of pressure rather than a ring on the floor.
        let push = DistortionField::new(fx, DistortionOptions { mode: DistortionMode::Shock, facing: Some(DistortionFacing::Billboard), name: "Spellbreak:push".into(), ..default() });

        // Glints off the glass: a chip catching the light is a streak, not a dot.
        let glints = fx.particles.get("spellbreak.glints", ParticleOptions { capacity: 2600, shape: ParticleShape::Streak, additive: true, stretch: true, soft_fade: 0.28, ..default() });
        let u = &mut fx.particles.sys(glints).u;
        u.drag = 1.3;
        u.end_size = 0.2;
        u.size_in = 0.03;
        u.fade_in = 0.04;
        u.fade_out = 0.45;

        // The drained colour, leaving. Not additive: pigment coming out of the air must not
        // make the room brighter.
        let dust = fx.particles.get("spellbreak.dust", ParticleOptions { capacity: 2200, shape: ParticleShape::Soft, additive: false, curl: true, soft_fade: 0.6, ..default() });
        let u = &mut fx.particles.sys(dust).u;
        u.drag = 1.7;
        u.end_size = 2.2;
        u.size_in = 0.1;
        u.fade_in = 0.15;
        u.fade_out = 0.35;

        // Glass powder off the floor under the break.
        let grit = fx.particles.get("spellbreak.grit", ParticleOptions { capacity: 1400, shape: ParticleShape::Chip, additive: false, lit: true, soft_fade: 0.25, ..default() });
        let u = &mut fx.particles.sys(grit).u;
        u.drag = 0.3;
        u.end_size = 0.7;
        u.fade_out = 0.65;

        Spellbreak {
            bell,
            panes,
            push,
            glints,
            dust,
            grit,
            glint_emitter: RateEmitter::default(),
            dust_emitter: RateEmitter::default(),
            grit_emitter: RateEmitter::default(),
            owner: fx.hooks.owner(),
            field: None,
            seed: 0.0,
            broken: false,
            land: 0.0,
            since: 0.0,
            live: 1,
            light_pulse: file.light_pulse,
            light_pulse_speed: file.light_pulse_speed,
        }
    }

    fn instance_count(&self) -> usize {
        self.live
    }

    /// All three beats: the bell closing, the bell standing and the ring crossing the zone.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        span(s.seal_time, g) + span(s.hold_time, g) + span(s.ring_time, g)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    /// Glass swells, it doesn't gutter: something held shut under pressure.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - saturate(self.light_pulse) * 0.5 * (1.0 - (c.age * self.light_pulse_speed).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.glint_emitter.reset();
        self.dust_emitter.reset();
        self.grit_emitter.reset();

        self.broken = false;
        self.land = 0.0;
        self.since = 0.0;
        self.panes.clear(fx);

        self.seed = fx.rand() * 100.0;

        // Given back however the cast ends.
        self.field = Some(fx.hooks.acquire(Hook::Disrupt, self.owner, fx.floor));
        let owner = self.owner;
        c.borrow(move |fx| {
            fx.hooks.reclaim(owner);
        });

        self.sync(s, c, fx, 1.0);
        self.cast_fx(s, c, fx);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, 1.0);

        // The light rides the null front out and then sits over the zone.
        c.position = c.point_at(c.u).with_y(s.field_lift * 0.6);

        self.zone_fx(s, c, fx, dt, 0.35);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    /// Nothing fires here: the bell's beats run on their own clock from the landing.
    fn on_impact(&mut self, _s: &Settings, c: &mut CastCtx, _fx: &mut Fx) {
        self.land = 0.0;
        c.position = zone_centre(c);
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, t: f32) {
        self.land += dt;
        if self.broken {
            self.since += dt;
        }
        self.check_beats(s, c, fx);

        // `t` runs 0..1 while the cast stands, then 1..2 while it lets go. The let-go holds near
        // full strength for most of the fade and then drops, so colour returns to the room
        // after the last pane has landed.
        let out = saturate(t - 1.0);
        let fade = if t <= 1.0 { 1.0 } else { 1.0 - out.powf(s.release_curve.max(0.05)) };

        self.sync(s, c, fx, fade);

        c.position = zone_centre(c).with_y(s.field_lift * if self.broken { 0.45 } else { 0.9 });

        self.zone_fx(s, c, fx, dt, fade * if self.broken { 0.55 } else { 1.0 });
        fx.rumble(s.rumble * fade * 0.5 * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.live = 1;
        self.broken = false;
        self.land = 0.0;
        self.since = 0.0;
        self.panes.clear(fx);
        self.bell.set_visible(fx, false);
        self.push.set_visible(fx, false);
        fx.hooks.reclaim(self.owner);
        self.field = None;
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Spellbreak>("spellbreak");
}
