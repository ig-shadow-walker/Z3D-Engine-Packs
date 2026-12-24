//! Abyssal Cage: a far cast whose colour is a measurement (the reference's `BubblecageAbility`).
//!
//! A bell of black water heaves out of the circle, and what it leaves standing is a cage of soap
//! film: thirty-odd bubbles on a squashed sphere round the footprint, draining, marbling and
//! bursting one at a time from their own crowns. The film's hue is thin-film interference worked
//! out in its shader (`materials/thin_film.wesl`), not a picked colour.
//!
//! The bell is a Shell (DOME, prefix `bell`), the cage one shape, the standing water a
//! GroundField (POOL). A cast keeps one seed and four unitless dice a bubble. A bubble's pop is
//! a latch tested against a deadline read from the settings every frame, so it re-arms.

use std::f32::consts::{PI, TAU};

use z3d_engine::prelude::*;
use z3d_engine::vfx::ShapeId;

use crate::effects::bursts::{BurstMode, BurstOptions};
use crate::effects::decals::{DecalOptions, DecalType};
use crate::materials::thin_film::{BubbleDice, ThinFilmU, bubble_mesh, thin_film_shape};
use crate::particles::{Emit, ParticleId, ParticleOptions, ParticleShape, RateEmitter};
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Bubblecage as Settings, SpellbookSettings};
use crate::shell_block;
use crate::uniforms::Uniforms;
use crate::vfx::ground_field::{GroundField, GroundMode, GroundOptions, GroundParams};
use crate::vfx::shell::{Shell, ShellMode, ShellOptions, ShellState};

/// The most bubbles (the `bubbles` setting clamps here).
const MAX_BUBBLES: usize = 64;
/// One bubble's facets round and down.
const SEGMENTS: usize = 26;
const RINGS: usize = 18;

pub struct Bubblecage {
    /// Beat 1: the water bell.
    bell: Shell,
    /// The cage: every bubble in one shape.
    film: ShapeId,
    film_shown: bool,
    /// The standing water underneath.
    pool: GroundField,
    drops: ParticleId,
    mist: ParticleId,
    fizz: ParticleId,
    drop_emitter: RateEmitter,
    mist_emitter: RateEmitter,
    fizz_emitter: RateEmitter,
    seed: f32,
    /// How many bubbles this cast planted.
    count: usize,
    bubbles: [BubbleDice; MAX_BUBBLES],
    /// Has each one burst, as of this frame.
    burst: [bool; MAX_BUBBLES],
    /// The light's settings, as last read.
    cage_breathe: f32,
    cage_breathe_speed: f32,
}

/// Beat 1, seconds: the water bell heaving up and going again.
fn bell_span(s: &Settings, g: &SpellbookSettings) -> f32 {
    (s.bell_time * g.lifetime).max(0.02)
}

/// Beat 2, seconds: the cage standing.
fn hold_span(s: &Settings, g: &SpellbookSettings) -> f32 {
    (s.hold_time * g.lifetime).max(0.05)
}

fn fade_span(s: &Settings) -> f32 {
    s.fade_time.max(0.05)
}

/// Where the cage hangs: seated so the bottom of the squashed sphere just touches the stone.
fn cage_centre(s: &Settings, c: &CastCtx) -> Vec3 {
    c.point_at(1.0).with_y(s.zone_radius * s.cage_radius * s.cage_squash + s.cage_lift)
}

impl Bubblecage {
    /// Seconds since the bell landed, rebuilt from the live spans.
    fn clock(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        match c.phase {
            CastPhase::Fade => bell_span(s, g) + hold_span(s, g) + c.fade_time,
            CastPhase::Travel => 0.0,
            _ => c.impact_time,
        }
    }

    /// 0 while the cage stands, to 1 as the fade hauls the deadlines in.
    fn collapse(&self, s: &Settings, c: &CastCtx) -> f32 {
        if c.phase != CastPhase::Fade {
            return 0.0;
        }
        saturate(c.fade_time / fade_span(s))
    }

    /// The centre of bubble `i`: the mean position, without the jostle.
    fn bubble_point(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings, i: usize) -> Vec3 {
        let radius = s.zone_radius * s.cage_radius;
        let b = &self.bubbles[i];
        let breathe = 1.0 + s.cage_breathe * (self.clock(s, c, g) * TAU * s.cage_breathe_speed + b.seed * TAU + self.seed).sin();
        let k = radius * breathe;
        cage_centre(s, c) + Vec3::new(b.dir.x * k, b.dir.y * k * s.cage_squash, b.dir.z * k)
    }

    /// Seconds after the cage was raised at which bubble `i` gives way.
    fn pop_deadline(&self, s: &Settings, c: &CastCtx, i: usize) -> f32 {
        let b = &self.bubbles[i];
        let born = b.seed * s.bubble_stagger.max(0.0);
        let collapse = self.collapse(s, c);
        let life = (s.pop_time * (1.0 - s.pop_collapse * collapse)).max(0.05);
        born + life + b.pop * s.pop_spread * (1.0 - collapse)
    }

    /// Rolls the cage: a direction, a seed, a size fraction and a pop roll a bubble.
    fn plant(&mut self, s: &Settings, fx: &mut Fx) {
        let count = (s.bubbles.round() as i64).clamp(1, MAX_BUBBLES as i64) as usize;
        let scatter = saturate(s.bubble_scatter) * fx.g.randomness;
        // One turn for the whole lattice, so two casts don't weave alike.
        let phase = fx.rand() * TAU;
        // The golden angle: a Fibonacci lattice spaces the bubbles with no seam, pole or rows.
        let golden = PI * (3.0 - 5f32.sqrt());
        for i in 0..count {
            let y = 1.0 - ((i as f32 + 0.5) * 2.0) / count as f32;
            let ring = (1.0 - y * y).max(0.0).sqrt();
            let theta = i as f32 * golden + phase;
            let seed = fx.rand();
            let scale = 1.0 + fx.rand_range(-scatter, scatter);
            let pop = fx.rand();
            self.bubbles[i] = BubbleDice { dir: Vec3::new(theta.cos() * ring, y, theta.sin() * ring), seed, scale, pop };
            self.burst[i] = false;
        }
        self.count = count;
        fx.shapes.get_mut(self.film).set_mesh(bubble_mesh(&self.bubbles[..count], SEGMENTS, RINGS));
        // Nothing is drawn until the bell lands.
        self.show_film(fx, false);
    }

    fn show_film(&mut self, fx: &mut Fx, on: bool) {
        self.film_shown = on;
        fx.shapes.get_mut(self.film).visible = on;
    }

    /// Feeds the film, the pool and the particle systems. `fade`: a master on all of it.
    fn sync(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, fade: f32) {
        let g = fx.g;
        let local = self.clock(s, c, g);
        let collapse = self.collapse(s, c);
        self.cage_breathe = s.cage_breathe;
        self.cage_breathe_speed = s.cage_breathe_speed;

        let centre = cage_centre(s, c);
        let shape = fx.shapes.get_mut(self.film);
        ThinFilmU {
            age: local,
            centre,
            seed: self.seed,
            fade,
            cage_radius: s.zone_radius * s.cage_radius,
            cage_squash: s.cage_squash,
            breathe: s.cage_breathe,
            breathe_speed: s.cage_breathe_speed * g.noise_speed,
            jostle: s.cage_jostle * g.randomness,
            jostle_speed: s.cage_jostle_speed * g.noise_speed,
            bubble_radius: s.zone_radius * s.bubble_radius,
            stagger: s.bubble_stagger,
            inflate: s.bubble_inflate,
            overshoot: s.bubble_overshoot,
            swell: s.bubble_swell,
            // The fade pulls every remaining bubble's deadline towards now.
            pop_at: (s.pop_time * (1.0 - s.pop_collapse * collapse)).max(0.05),
            pop_spread: s.pop_spread * (1.0 - collapse),
            burst_time: s.pop_burst_time,
            rupture_jitter: s.pop_jitter,
            thickness: s.film_thickness,
            ior: s.film_ior,
            drain: s.film_drain,
            drain_seed: s.film_drain_seed,
            marble: s.film_marble * g.noise_strength,
            marble_scale: s.film_marble_scale * g.noise_frequency,
            flow: s.film_flow * g.noise_speed,
            thin_rate: s.film_thin_rate,
            reflect: s.film_reflect,
            fresnel: s.film_fresnel * g.fresnel,
            film_gain: s.film_gain * g.shader_intensity,
            film_sat: s.film_saturation,
            rim: s.film_rim,
            rim_power: s.film_rim_power,
            sheen: s.film_sheen,
            sheen_sharp: s.film_sheen_sharp,
            burst_flash: s.pop_flash,
            burst_width: s.pop_rim_width,
            opacity: s.film_opacity * g.opacity,
            glow: s.film_glow * g.glow,
            soft_fade: s.film_soft_fade,
            global_glow: g.glow,
            color_body: s.color_film_body,
            color_black: s.color_film_black,
            color_sheen: s.color_film_sheen,
            color_rim: s.color_film_rim,
        }
        .set(shape);
        // Sorted from the cage's middle.
        shape.transform.translation = centre;

        let params = GroundParams {
            centre: Some(c.point_at(1.0)),
            yaw: c.direction.x.atan2(c.direction.z),
            height: s.pool_height,
            radius: (s.zone_radius * s.pool_radius).max(0.05),
            grow: saturate(local / s.pool_grow.max(0.02)),
            recede: collapse * saturate(s.pool_dry),
            fade,
            seed: self.seed,
            edge: s.pool_edge,
            ragged: s.pool_ragged,
            ragged_scale: s.pool_ragged_scale * g.noise_frequency,
            warp: s.pool_warp * g.noise_strength,
            relief: s.pool_relief,
            normal_step: s.pool_normal_step,
            ambient: s.pool_ambient,
            wrap: s.pool_wrap,
            specular: s.pool_specular,
            gloss: s.pool_gloss,
            cell: s.pool_cell * g.noise_frequency,
            depth: s.pool_depth,
            lift: s.pool_lift,
            thickness: s.pool_thickness,
            detail: s.pool_detail,
            flow: s.pool_flow,
            speed: s.pool_speed * g.noise_speed,
            wind_angle: s.pool_wind,
            emissive: s.pool_emissive,
            opacity: s.pool_opacity,
            opacity_scale: g.opacity,
            noise_strength: g.noise_strength,
            noise_frequency: g.noise_frequency,
            noise_speed: g.noise_speed,
            color_base: s.color_pool_base,
            color_edge: s.color_pool_edge,
            color_glow: s.color_pool_glow,
            color_deep: s.color_pool_deep,
            ..default()
        };
        self.pool.update(fx, &params);

        let drops = fx.particles.sys(self.drops);
        drops.set_gradient(s.color_drop_a, s.color_drop_b, s.color_drop_c, Some(s.color_drop_d));
        drops.u.gravity = Vec3::new(0.0, s.drop_gravity, 0.0);
        drops.u.size_scale = s.drop_size * g.particle_size * 7.0;
        drops.u.life_scale = s.drop_lifetime * 0.5 * g.particle_lifetime;
        drops.u.speed_scale = g.particle_speed;
        drops.u.opacity = g.opacity;

        let mist = fx.particles.sys(self.mist);
        mist.set_gradient(s.color_mist_a, s.color_mist_b, s.color_mist_c, Some(s.color_mist_d));
        mist.u.gravity = Vec3::new(0.0, s.mist_rise, 0.0);
        mist.u.size_scale = s.mist_size * g.particle_size;
        mist.u.life_scale = s.mist_lifetime * 0.5 * g.particle_lifetime;
        mist.u.speed_scale = s.mist_speed * g.particle_speed;
        mist.u.opacity = s.mist_opacity * g.opacity;
        mist.u.turbulence = 0.3 * g.turbulence;

        let fizz = fx.particles.sys(self.fizz);
        fizz.set_gradient(s.color_fizz_a, s.color_fizz_b, s.color_fizz_c, Some(s.color_fizz_d));
        fizz.u.gravity = Vec3::new(0.0, s.fizz_rise, 0.0);
        fizz.u.size_scale = s.fizz_size * g.particle_size * 7.0;
        fizz.u.life_scale = s.fizz_lifetime * 0.5 * g.particle_lifetime;
        fizz.u.speed_scale = g.particle_speed;
        fizz.u.opacity = g.opacity;
        fizz.u.glow = 1.1 * g.glow;
        fizz.u.turbulence = s.fizz_turbulence * g.turbulence;
    }

    /// The bell, seated at `at`, `t` 0..1 through its heave.
    fn sync_bell(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, at: Vec3, t: f32, fade: f32) {
        let state = ShellState { origin: Some(at.with_y(0.0)), axis: Some(Vec3::Y), side: Some(c.side), span: 0.0, t: saturate(t), fade: saturate(fade), seed: self.seed };
        self.bell.sync(fx, &shell_block!(s, bell), &state);
    }

    /// Fires every bubble past its deadline this frame; one that is back before it is re-armed.
    fn rupture(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx) {
        let g = fx.g;
        let now = self.clock(s, c, g);
        for i in 0..self.count {
            let gone = now >= self.pop_deadline(s, c, i);
            if gone == self.burst[i] {
                continue;
            }
            self.burst[i] = gone;
            if gone {
                self.burst_fx(s, c, fx, i);
            }
        }
    }

    /// One bubble giving way: droplets, a puff, and a foam mark under it.
    fn burst_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, i: usize) {
        let g = fx.g;
        let radius = s.zone_radius * s.bubble_radius * self.bubbles[i].scale;
        let pos = self.bubble_point(s, c, g, i);

        // Outward from the cage's middle, along the surface the film used to be.
        let drops = Emit {
            position: pos,
            radius: radius * 0.85,
            direction: Some((pos - cage_centre(s, c)).normalize_or_zero()),
            speed: s.drop_speed,
            speed_variance: 0.8,
            spread: 0.95,
            size: 0.12,
            size_variance: 0.7,
            life: s.drop_lifetime,
            life_variance: 0.5,
            spin: 0.0,
            ..default()
        };
        fx.emit(self.drops, (s.pop_droplets * g.particle_count).round() as usize, drops);
        fx.emit(self.mist, (s.pop_mist * g.particle_count).round() as usize, Emit { speed: s.mist_speed * 1.6, spread: 1.0, size: 0.5, life: s.mist_lifetime, spin: 0.3, ..drops });

        // The foam it leaves on the water underneath.
        let radius = s.pop_foam_radius * fx.rand_range(0.75, 1.3);
        fx.decal(DecalType::Foam, pos.with_y(0.0), DecalOptions { radius, life: s.pop_foam_life, intensity: s.pop_foam_intensity, color_a: Some(s.color_foam_a), color_b: Some(s.color_foam_b), ..default() });
    }

    /// What the standing cage sheds: drips off the films, mist inside it, fizz up its wall.
    /// `scale`: thinned as the cage gives out.
    fn cage_fx(&mut self, s: &Settings, c: &CastCtx, fx: &mut Fx, dt: f32, scale: f32) {
        let g = fx.g;
        if self.count == 0 {
            return;
        }
        let centre = cage_centre(s, c);
        let radius = s.zone_radius * s.cage_radius;

        let drop_count = (self.drop_emitter.tick(dt, s.drop_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if drop_count > 0 {
            // Off a bubble, not off the middle.
            let i = ((fx.rand() * self.count as f32).floor() as usize).min(self.count - 1);
            let pos = self.bubble_point(s, c, g, i);
            fx.emit(self.drops, drop_count, Emit {
                position: pos,
                radius: s.zone_radius * s.bubble_radius,
                direction: Some(Vec3::NEG_Y),
                speed: s.drop_speed * 0.35,
                speed_variance: 0.6,
                spread: 0.5,
                size: 0.1,
                size_variance: 0.7,
                life: s.drop_lifetime,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            });
        }

        let mist_count = (self.mist_emitter.tick(dt, s.mist_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if mist_count > 0 {
            fx.emit(self.mist, mist_count, Emit {
                position: centre,
                radius: radius * 0.8,
                direction: Some(Vec3::Y),
                speed: s.mist_speed,
                speed_variance: 0.7,
                spread: 1.0,
                size: 0.7,
                size_variance: 0.5,
                life: s.mist_lifetime,
                life_variance: 0.4,
                spin: 0.25,
                ..default()
            });
        }

        let fizz_count = (self.fizz_emitter.tick(dt, s.fizz_rate * scale, g) as f32 * g.particle_count).round() as usize;
        if fizz_count > 0 {
            fx.emit(self.fizz, fizz_count, Emit {
                position: c.point_at(1.0).with_y(0.05),
                radius: s.zone_radius * s.pool_radius * 0.7,
                direction: Some(Vec3::Y),
                speed: s.fizz_speed,
                speed_variance: 0.8,
                spread: 0.35,
                size: 0.09,
                size_variance: 0.7,
                life: s.fizz_lifetime,
                life_variance: 0.5,
                spin: 0.0,
                ..default()
            });
        }
    }
}

impl Ability for Bubblecage {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        let bell = Shell::new(fx, ShellOptions { mode: ShellMode::Dome, prefix: "bell".into(), nodes: 40, sides: 52, ..default() });

        let mut film = thin_film_shape(SEGMENTS, RINGS);
        film.depth_bias = 13.0;
        let film = fx.shapes.add(film);

        let pool = GroundField::new(fx, GroundOptions { mode: GroundMode::Pool, depth_test: true, name: Some("bubblecage.pool".into()), ..default() });

        // Droplets off a bursting film: lit, not added, as water catches the light.
        let drops = fx.particles.get("bubblecage.drops", ParticleOptions { capacity: 2400, shape: ParticleShape::Soft, additive: false, lit: true, soft_fade: 0.2, ..default() });
        let u = &mut fx.particles.sys(drops).u;
        u.drag = 0.9;
        u.end_size = 0.5;
        u.size_in = 0.04;
        u.fade_in = 0.05;
        u.fade_out = 0.5;

        // The haze the bell throws up and the bursts top up.
        let mist = fx.particles.get("bubblecage.mist", ParticleOptions { capacity: 1800, shape: ParticleShape::Smoke, additive: false, curl: true, soft_fade: 1.0, ..default() });
        let u = &mut fx.particles.sys(mist).u;
        u.drag = 2.4;
        u.end_size = 2.6;
        u.size_in = 0.12;
        u.fade_in = 0.18;
        u.fade_out = 0.35;

        // Fizz: small bubbles running up the inside of the cage.
        let fizz = fx.particles.get("bubblecage.fizz", ParticleOptions { capacity: 1600, shape: ParticleShape::Soft, additive: true, curl: true, soft_fade: 0.3, ..default() });
        let u = &mut fx.particles.sys(fizz).u;
        u.drag = 1.1;
        u.end_size = 1.4;
        u.size_in = 0.1;
        u.fade_in = 0.1;
        u.fade_out = 0.45;

        Bubblecage {
            bell,
            film,
            film_shown: false,
            pool,
            drops,
            mist,
            fizz,
            drop_emitter: RateEmitter::default(),
            mist_emitter: RateEmitter::default(),
            fizz_emitter: RateEmitter::default(),
            seed: 0.0,
            count: 0,
            bubbles: [BubbleDice::default(); MAX_BUBBLES],
            burst: [false; MAX_BUBBLES],
            cage_breathe: 0.0,
            cage_breathe_speed: 0.0,
        }
    }

    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        bell_span(s, g) + hold_span(s, g)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        fade_span(s)
    }

    /// Bubbles still standing.
    fn instance_count(&self) -> usize {
        self.burst[..self.count].iter().filter(|b| !**b).count()
    }

    /// A soft swell rather than a flicker.
    fn light_shimmer(&self, c: &CastCtx) -> f32 {
        1.0 - saturate(self.cage_breathe * 4.0) * (0.5 - 0.5 * (c.age * TAU * self.cage_breathe_speed).cos())
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        self.drop_emitter.reset();
        self.mist_emitter.reset();
        self.fizz_emitter.reset();

        self.seed = fx.rand() * 100.0;
        self.plant(s, fx);
        self.bell.set_visible(fx, true);
        self.pool.set_visible(fx, false);
        self.sync(s, c, fx, 0.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, _dt: f32) {
        // A bead of black water on its way: the bell at its start radius, dimmed.
        self.bell.set_visible(fx, true);
        let at = c.position;
        self.sync_bell(s, c, fx, at, 0.0, saturate(s.bell_opacity) * 0.5);
        self.show_film(fx, false);
        self.pool.set_visible(fx, false);
        self.sync(s, c, fx, 1.0);
    }

    fn on_impact(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        let g = fx.g;
        self.burst = [false; MAX_BUBBLES];
        self.show_film(fx, true);
        self.pool.set_visible(fx, true);

        let pos = c.point_at(1.0);
        fx.burst(BurstMode::Water, pos, BurstOptions {
            radius: s.burst_size * 0.25,
            end_radius: s.burst_size * g.explosion_intensity,
            life: 0.65,
            intensity: s.burst_intensity,
            opacity: 0.9,
            fresnel: 2.0,
            displace: 0.55,
            squash: 0.75,
            color_a: Some(s.color_burst_a),
            color_b: Some(s.color_burst_b),
            color_c: Some(s.color_burst_c),
            ..default()
        });
        fx.decal(DecalType::Ripple, pos, DecalOptions { radius: s.ripple_radius * g.explosion_intensity, life: s.ripple_life, intensity: s.ripple_intensity, color_a: Some(s.color_ripple_a), color_b: Some(s.color_ripple_b), ..default() });

        let drops = Emit {
            position: pos,
            radius: s.zone_radius * 0.3,
            direction: Some(Vec3::Y),
            speed: s.drop_speed * 2.4,
            speed_variance: 0.85,
            spread: 0.8,
            size: 0.16,
            size_variance: 0.8,
            life: s.drop_lifetime * 1.4,
            life_variance: 0.6,
            spin: 0.0,
            ..default()
        };
        fx.emit(self.drops, (s.pop_droplets * 3.0 * g.particle_count).round() as usize, drops);
        fx.emit(self.mist, (s.mist_rate * 0.8 * g.particle_count).round() as usize, Emit { speed: s.mist_speed * 3.0, spread: 1.0, size: 1.2, life: s.mist_lifetime * 1.2, spin: 0.4, ..drops });

        fx.shake(s.impact_shake * g.explosion_intensity);
        fx.flash(s.color_flash, s.impact_flash * g.explosion_intensity);
        c.light_boost = s.light_intensity * 1.2 * g.explosion_intensity;
    }

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, _t: f32) {
        let g = fx.g;
        let local = self.clock(s, c, g);
        let bell = bell_span(s, g);
        let collapse = self.collapse(s, c);

        // The light sits at the cage's own height.
        c.position = cage_centre(s, c);

        // Beat 1: the bell, which doesn't dim but goes.
        let in_bell = local <= bell;
        self.bell.set_visible(fx, in_bell);
        let t1 = saturate(local / bell);
        let at = c.position.with_y(0.0);
        self.sync_bell(s, c, fx, at, t1, if in_bell { 1.0 - t1 * t1 * t1 } else { 0.0 });

        // Beat 2: the cage.
        self.show_film(fx, true);
        self.sync(s, c, fx, 1.0 - collapse * 0.35);
        self.rupture(s, c, fx);
        self.cage_fx(s, c, fx, dt, (1.0 - collapse) * if in_bell { 0.5 } else { 1.0 });

        // A cage coming apart rumbles faintly as its pool drains.
        fx.rumble(s.impact_shake * 0.06 * (1.0 - collapse), dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.show_film(fx, false);
        self.bell.set_visible(fx, false);
        self.pool.set_visible(fx, false);
        self.count = 0;
        self.burst = [false; MAX_BUBBLES];
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Bubblecage>("bubblecage");
}
