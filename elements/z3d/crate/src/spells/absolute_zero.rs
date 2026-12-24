//! Absolute Zero (after Ultra Elements' absolute-zero.js). Cold motes pour into the caster's orb
//! while a bell of freezing fog condenses high over the target, hangs, then drops onto the floor.
//! Inside, the scene drains to a cold monochrome, time thickens (a damping force on every spell's
//! particles), diamond dust twinkles, frost crawls in from the rim and targets ice over. Then the
//! fog churns, flips briefly to a photo-negative and bursts: fog and ice panes, glints, a nova
//! shock, frost thrown outward, hitstop.

use bevy::asset::embedded_asset;
use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::{Emitter, Force, FxBlend, Shape, ShapeDesc, ShapeId};

use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

pub const DOME_SHADER: &str = "embedded://z3d_pack_elements/spells/absolute_zero.wesl";

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "absolute_zero.wesl");
}

const MAX_DOMES: usize = 2;
/// The proxy's extent in bell radii (the shader's BOX).
const BOX: Vec3 = Vec3::new(1.75, 1.2, 1.75);
/// Shatter rings: elevation (radians) on the dome.
const RINGS: [f32; 6] = [0.1, 0.36, 0.62, 0.88, 1.14, 1.4];

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone)]
pub struct Emitters {
    mote: Emitter,
    rim_mist: Emitter,
    blast_mist: Emitter,
    floor_mist: Emitter,
    dust: Emitter,
    glint: Emitter,
    pane: Emitter,
    chip: Emitter,
}

/// A bell's two passes: the grade (refracting: it reads the scene) and the fog (drawn last).
#[derive(Clone, Copy)]
struct Dome {
    grade: ShapeId,
    fog: ShapeId,
}

pub struct Kit {
    emitters: Emitters,
    domes: [Dome; MAX_DOMES],
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Kit {
    let pool = &*fx.pool;
    let kind = |name: &str| pool.kind(&format!("absolute-zero.{name}")).unwrap_or(0);
    let emitters = Emitters {
        mote: Emitter::new(kind("mote"), Shape::Shell, 1.3, 0.1, -2.2),
        rim_mist: Emitter::new(kind("chill"), Shape::Ring, 3.0, 0.3, 0.0),
        blast_mist: Emitter::new(kind("chill"), Shape::Ring, 3.0, 0.4, 2.8),
        floor_mist: Emitter::new(kind("chill"), Shape::Disk, 3.0, 0.15, 0.0),
        dust: Emitter::new(kind("dust"), Shape::Sphere, 2.0, 0.12, 0.0),
        glint: Emitter::new(kind("glint"), Shape::Ring, 3.0, 2.5, 0.0),
        pane: Emitter::new(kind("pane"), Shape::Ring, 3.0, 2.5, 0.0),
        chip: Emitter::new(kind("chip"), Shape::Ring, 3.0, 2.0, 0.0),
    };
    let mesh: Mesh = Sphere::new(1.0).mesh().uv(40, 20);
    let domes = std::array::from_fn(|i| {
        let mut grade = ShapeDesc::new(format!("Absolute Zero grade {i}"), mesh.clone(), DOME_SHADER, FxBlend::Refract);
        grade.vertex = Some(DOME_SHADER.into());
        grade.inside = true;
        let mut fog = ShapeDesc::new(format!("Absolute Zero fog {i}"), mesh.clone(), DOME_SHADER, FxBlend::Premultiplied);
        fog.vertex = Some(DOME_SHADER.into());
        fog.inside = true;
        // after every other transparent effect, as the original draws it last
        fog.depth_bias = 1e6;
        Dome { grade: fx.shapes.add(grade), fog: fx.shapes.add(fog) }
    });
    Kit { emitters, domes }
}

struct Look {
    radius: f32,
    drop: f32,
    hold: f32,
    desaturate: f32,
    negative: f32,
    haze: f32,
    lens: f32,
    frost: f32,
    cracks: f32,
    shards: f32,
    dust: f32,
    mist: f32,
    glints: f32,
    tint: Vec3,
    glow: LinearRgba,
    glow_v: Vec3,
    light: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        let tint = colour(s, "tint", "#a9d8ff");
        let glow = colour(s, "glow", "#62d4ff");
        let k = 0.4;
        Look {
            radius: number(s, "radius", 3.6),
            drop: number(s, "drop", 2.6),
            hold: number(s, "hold", 2.6),
            desaturate: number(s, "desaturate", 0.85),
            negative: number(s, "negative", 1.0),
            haze: number(s, "haze", 1.0),
            lens: number(s, "lens", 1.0),
            frost: number(s, "frost", 1.0),
            cracks: number(s, "cracks", 1.0),
            shards: number(s, "shards", 1.0),
            dust: number(s, "dust", 1.0),
            mist: number(s, "mist", 1.0),
            glints: number(s, "glints", 1.0),
            tint: Vec3::new(tint.red, tint.green, tint.blue),
            glow,
            glow_v: Vec3::new(glow.red, glow.green, glow.blue) * 2.2,
            light: LinearRgba::rgb(glow.red + (1.0 - glow.red) * k, glow.green + (1.0 - glow.green) * k, glow.blue + (1.0 - glow.blue) * k),
        }
    }
}

#[derive(Default)]
pub struct Cast {
    emitters: Option<Emitters>,
    dome: Option<Dome>,
    light: Option<usize>,
    force: Option<usize>,
    g: Vec3,
    a: f32,
    y: f32,
    r: f32,
    seed: f32,
    next: f32,
    shattered: bool,
    sh: f32,
    fill: bool,
    /// Seconds into a shock shell (negative: none running).
    force_t: f32,
}

#[allow(clippy::too_many_arguments)]
fn set_dome(fx: &mut Fx, l: &Look, d: &Cast, y: f32, r: f32, grade: f32, rime: f32, crack: f32, shell: f32, neg: f32) {
    let Some(dome) = d.dome else { return };
    for (id, pass) in [(dome.grade, 0.0), (dome.fog, 1.0)] {
        let s = fx.shapes.get_mut(id);
        s.visible = true;
        s.transform = Transform::from_translation(Vec3::new(d.g.x, y, d.g.z)).with_scale(BOX * r);
        s.params[0] = Vec4::new(d.g.x, y, d.g.z, r);
        s.params[1] = Vec4::new(grade, rime, crack, shell);
        s.params[2] = Vec4::new(l.desaturate, neg, l.lens, d.seed);
        s.params[3] = Vec4::new(l.haze, l.glints, pass, 12.0);
        s.params[4] = l.tint.extend(0.0);
        s.params[5] = l.glow_v.extend(0.0);
    }
}

fn hide_dome(fx: &mut Fx, d: &mut Cast) {
    if let Some(dome) = d.dome.take() {
        fx.shapes.get_mut(dome.grade).visible = false;
        fx.shapes.get_mut(dome.fog).visible = false;
    }
}

#[allow(clippy::too_many_arguments)]
fn shock(fx: &mut Fx, l: &Look, pos: Vec3, r0: f32, r1: f32, duration: f32, thickness: f32, distortion: f32, intensity: f32, ground: bool) {
    fx.shocks.spawn(Shock { pos, radius0: r0, radius1: r1, duration, thickness, distortion, color: l.glow, intensity, ground });
}

#[allow(clippy::too_many_arguments)]
fn splat(fx: &mut Fx, x: f32, z: f32, radius: f32, frost: f32, pattern: Pattern, seed: u32, width: f32) {
    fx.ground.splat(Splat { x, z, radius, frost, pattern, seed: (seed % 100) as f32, width, ..default() });
}

fn light<'a>(fx: &'a mut Fx<'_>, slot: Option<usize>) -> Option<&'a mut z3d_engine::vfx::EffectLight> {
    slot.and_then(|i| fx.lights.get_mut(i))
}

impl Spell for Kit {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let l = Look::read(s);
        match phase {
            CastPhase::Charge => {
                d.emitters = Some(self.emitters.clone());
                d.g = Vec3::new(c.to.x, 0.0, c.to.z);
                d.r = l.radius;
                d.a = 0.0;
                d.y = l.drop;
                d.next = 0.0;
                d.shattered = false;
                d.sh = 0.0;
                d.fill = false;
                d.force_t = -1.0;
                d.seed = (c.seed % 97) as f32 * 0.37;
                c.durations.linger = l.hold + 3.4;
                d.dome = self.domes.iter().copied().find(|dm| !fx.shapes.get(dm.grade).visible);
                set_dome(fx, &l, d, d.y, d.r * 0.75, 0.0, 0.0, 0.0, 0.0, 0.0);
                d.light = fx.lights.acquire();
                if let Some(li) = light(fx, d.light) {
                    li.range = 9.0;
                    li.intensity = 0.0;
                    li.color = l.light;
                    li.shadows = true;
                }
                d.force = Some(fx.pool.add_force(Force::Push { pos: Vec3::new(d.g.x, -0.3, d.g.z), dir: Vec3::Y, speed: 0.0, radius: d.r, length: d.r + 0.6, grip: 0.0 }));
            }
            CastPhase::Release => fx.shake += 0.08,
            CastPhase::Impact => slam(fx, c, &l, d),
            CastPhase::Done => {
                hide_dome(fx, d);
                if let Some(i) = d.light.take() {
                    fx.lights.release(i);
                }
                if let Some(i) = d.force.take() {
                    fx.pool.remove_force(i);
                }
            }
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let l = Look::read(s);
        let Some(mut e) = d.emitters.take() else { return };
        let (g, r) = (d.g, d.r);
        if c.phase == CastPhase::Charge {
            let (t, tt) = (c.t, c.durations.charge);
            // the orb drinks the warmth out of the air
            if t < 0.75 {
                e.mote.pos = c.from;
                e.mote.vel = Vec3::ZERO;
                fx.pool.rate(&mut e.mote, 1100.0 * l.dust * (1.0 - t / 0.75), dt);
            }
            // the bell condenses over the target, hangs, then falls (ease-in: it slams)
            let form = smooth(0.05, 0.6, t);
            let u = ((t - 0.7) / (tt - 0.7)).clamp(0.0, 1.0);
            let sw = 1.0 - (1.0 - form).powi(3);
            d.y = l.drop * (1.0 - u.powf(2.5));
            set_dome(fx, &l, d, d.y, r * (0.25 + 0.75 * sw), 0.25 * form, 0.0, 0.0, form, 0.0);
            // cold air pours off the rim; dust glitters inside
            e.rim_mist.pos = Vec3::new(g.x, d.y + 0.1, g.z);
            e.rim_mist.radius = r * 0.95 * sw;
            e.rim_mist.vel = Vec3::new(0.0, -1.5 - 4.0 * u, 0.0);
            e.rim_mist.size_scale = 0.8;
            fx.pool.rate(&mut e.rim_mist, 120.0 * l.mist * form, dt);
            e.dust.pos = Vec3::new(g.x, d.y + 0.45 * r, g.z);
            e.dust.radius = 0.6 * r * sw;
            e.dust.vel = Vec3::new(0.0, -3.0 * u, 0.0);
            fx.pool.rate(&mut e.dust, 220.0 * l.dust * form, dt);
            // the landing zone: a ring of rime draws itself under the hanging bell
            if t > 0.2 && t < 0.75 && t >= d.next {
                d.next = t + 0.12;
                splat(fx, g.x, g.z, r, 0.55 * smooth(0.2, 0.7, t) * l.frost, Pattern::Ring, c.seed + 3, 0.1 * r);
            }
            let y = d.y;
            if let Some(li) = light(fx, d.light) {
                li.pos = Vec3::new(g.x, y + 0.3 * r, g.z);
                li.range = 12.0;
                li.intensity = 22.0 * form;
            }
            d.emitters = Some(e);
            return;
        }
        // impact + linger: a = seconds since the slam
        d.a += dt;
        let (a, hold) = (d.a, l.hold);
        if !d.shattered {
            let grade = smooth(0.0, 0.8 * hold, a) * 0.75 + 0.25;
            let rime = smooth(0.1, hold, a);
            let crack = if l.cracks > 0.0 { smooth(hold - 0.75, hold, a).powf(1.5) } else { 0.0 };
            let neg = l.negative * smooth(hold - 0.12, hold, a);
            set_dome(fx, &l, d, 0.0, r, grade, rime, crack, 1.0, neg);
            // a second wash of frost once the fronts have met: nothing inside stays bare
            if !d.fill && a > 0.5 * hold {
                d.fill = true;
                splat(fx, g.x, g.z, r * 0.95, 0.7 * l.frost, Pattern::Noise, c.seed + 11, 0.0);
            }
            // diamond dust hangs in the bell, cold mist pools on the floor
            e.dust.pos = Vec3::new(g.x, 0.45 * r, g.z);
            e.dust.radius = 0.55 * r;
            e.dust.vel = Vec3::ZERO;
            fx.pool.rate(&mut e.dust, 320.0 * l.dust, dt);
            e.floor_mist.pos = Vec3::new(g.x, 0.1, g.z);
            e.floor_mist.radius = 0.85 * r;
            e.floor_mist.vel = Vec3::new(0.0, 0.05, 0.0);
            fx.pool.rate(&mut e.floor_mist, 60.0 * l.mist, dt);
            // time thickens: a damping column (every responsive particle of every spell slows)
            if let Some(i) = d.force
                && d.force_t < 0.0
            {
                fx.pool.set_force(i, Force::Push { pos: Vec3::new(g.x, -0.3, g.z), dir: Vec3::Y, speed: 0.0, radius: r, length: r + 0.6, grip: 2.5 * smooth(0.2, 0.8, a) });
            }
            // targets ice over from the feet up while the bell holds
            for t in { let targets = fx.targets; targets.iter().copied() } {
                if Vec2::new(t.pos.x - g.x, t.pos.z - g.z).length() < r {
                    fx.mark(t.entity, |s| s.freeze = s.freeze.max((0.2 + a / hold).min(1.0)));
                }
            }
            // creaks before it goes
            if crack > 0.02 && c.t >= d.next {
                d.next = c.t + 0.22;
                fx.shake += 0.06 + 0.12 * crack;
            }
            if let Some(li) = light(fx, d.light) {
                li.pos = Vec3::new(g.x, 0.6 * r, g.z);
                li.intensity = (li.intensity * (-dt / 0.2).exp()).max(26.0 + 30.0 * crack);
                li.range = 15.0;
            }
            d.emitters = Some(e);
            if a >= hold {
                shatter(fx, c, &l, d);
            }
        } else {
            d.sh += dt;
            // the fog bursts outward and thins as the colour floods back in
            let back = 1.0 - smooth(0.02, 0.3, d.sh);
            set_dome(fx, &l, d, 0.0, r * (1.0 + 0.7 * smooth(0.0, 0.5, d.sh)), back, 1.0, 1.0 - smooth(0.0, 0.15, d.sh), 1.0 - smooth(0.05, 0.7, d.sh), l.negative * (1.0 - d.sh / 0.15).max(0.0));
            if d.sh > 0.7 {
                hide_dome(fx, d);
            }
            if let Some(li) = light(fx, d.light) {
                li.intensity *= (-dt / 0.3).exp();
            }
            if d.sh < 2.5 {
                e.floor_mist.pos = Vec3::new(g.x, 0.1, g.z);
                e.floor_mist.radius = r;
                e.floor_mist.vel = Vec3::new(0.0, 0.05, 0.0);
                fx.pool.rate(&mut e.floor_mist, 30.0 * l.mist * (1.0 - d.sh / 2.5), dt);
            }
            d.emitters = Some(e);
        }
        // the force: shock shells after the slam and the shatter, then let go
        if let Some(i) = d.force
            && d.force_t >= 0.0
        {
            d.force_t += dt;
            let k = d.force_t / 0.45;
            if k >= 1.0 {
                d.force_t = -1.0;
                if d.shattered {
                    fx.pool.remove_force(i);
                    d.force = None;
                }
            } else {
                let radius = r * if d.shattered { 0.9 + 1.6 * k.powf(0.4) } else { 1.0 + 0.8 * k };
                fx.pool.set_force(i, Force::Shell { pos: Vec3::new(g.x, 0.6, g.z), radius, width: 1.4, strength: if d.shattered { 55.0 } else { 30.0 } * (1.0 - k) });
            }
        }
    }
}

fn slam(fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast) {
    let (g, r) = (d.g, d.r);
    d.a = 0.0;
    d.next = 0.0;
    set_dome(fx, l, d, 0.0, r, 0.25, 0.0, 0.0, 1.0, 0.0);
    let Some(mut e) = d.emitters.take() else { return };
    // the rim bites the floor: frost in a ring (fingers crawl in and out), and from the centre
    splat(fx, g.x, g.z, r, 1.35 * l.frost, Pattern::Ring, c.seed + 5, 0.3);
    splat(fx, g.x, g.z, 1.0, (0.25 + 0.4 * (r - 0.6)) * l.frost, Pattern::Radial, c.seed + 9, 0.0);
    fx.impacts.add(ImpactKind::Frost, Vec3::new(g.x, 0.8, g.z), r * 1.15, 1.0, 8.0, Some(l.glow));
    e.blast_mist.pos = Vec3::new(g.x, 0.25, g.z);
    e.blast_mist.radius = r;
    e.blast_mist.radial = 2.8;
    e.blast_mist.size_scale = 1.1;
    e.blast_mist.vel = Vec3::new(0.0, 0.2, 0.0);
    fx.pool.burst(&e.blast_mist, 60.0 * l.mist);
    e.glint.pos = Vec3::new(g.x, 0.1, g.z);
    e.glint.radius = r;
    e.glint.radial = 1.5;
    e.glint.vel = Vec3::new(0.0, 2.2, 0.0);
    fx.pool.burst(&e.glint, 320.0 * l.glints);
    e.chip.pos = Vec3::new(g.x, 0.08, g.z);
    e.chip.radius = r;
    e.chip.radial = 1.2;
    e.chip.vel = Vec3::new(0.0, 2.5, 0.0);
    e.chip.size_scale = 1.0;
    fx.pool.burst(&e.chip, 50.0 * l.shards);
    shock(fx, l, Vec3::new(g.x, 0.03, g.z), r, r + 3.2, 0.55, 0.5, 0.05, 0.9, true);
    if let Some(li) = light(fx, d.light) {
        li.intensity = 70.0;
        li.range = 15.0;
    }
    if d.force.is_some() {
        d.force_t = 0.0;
    }
    fx.flash.add(0.08);
    fx.shake += 0.35;
    if !fx.reduced {
        fx.punch.add(1.2, 0.07);
    }
    d.emitters = Some(e);
}

fn shatter(fx: &mut Fx, c: &CastCtx, l: &Look, d: &mut Cast) {
    let (g, r) = (d.g, d.r);
    d.shattered = true;
    d.sh = 0.0;
    let Some(mut e) = d.emitters.take() else { return };
    // the bell breaks into six rings of panes flung out from its centre; chips and glints from
    // every other ring
    for (i, &ph) in RINGS.iter().enumerate() {
        let (cr, sr) = (ph.cos(), ph.sin());
        let k = 0.3 + 0.7 * cr;
        e.pane.pos = Vec3::new(g.x, r * sr, g.z);
        e.pane.radius = r * cr;
        e.pane.radial = 6.5 * cr + 1.0;
        e.pane.vel = Vec3::new(0.0, 6.0 * sr + 1.5, 0.0);
        fx.pool.burst(&e.pane, 70.0 * k * l.shards);
        if i & 1 == 1 {
            continue;
        }
        e.chip.pos = e.pane.pos;
        e.chip.radius = e.pane.radius;
        e.chip.radial = 8.0 * cr + 1.0;
        e.chip.vel = Vec3::new(0.0, 7.0 * sr + 2.0, 0.0);
        e.chip.size_scale = 1.0;
        fx.pool.burst(&e.chip, 80.0 * k * l.shards);
        e.glint.pos = e.pane.pos;
        e.glint.radius = e.pane.radius;
        e.glint.radial = 9.0 * cr + 2.0;
        e.glint.vel = Vec3::new(0.0, 8.0 * sr + 2.0, 0.0);
        fx.pool.burst(&e.glint, 420.0 * k * l.glints);
    }
    e.blast_mist.pos = Vec3::new(g.x, 0.3, g.z);
    e.blast_mist.radius = 0.8 * r;
    e.blast_mist.radial = 5.0;
    e.blast_mist.size_scale = 1.3;
    e.blast_mist.vel = Vec3::new(0.0, 0.6, 0.0);
    fx.pool.burst(&e.blast_mist, 70.0 * l.mist);
    // frost blasted outward past the old rim
    splat(fx, g.x, g.z, r + 0.4, 1.25 * l.frost, Pattern::Ring, c.seed + 17, 0.35);
    shock(fx, l, Vec3::new(g.x, 0.45 * r, g.z), 0.9 * r, 2.3 * r, 0.5, 0.7, 0.07, 1.4, false);
    shock(fx, l, Vec3::new(g.x, 0.03, g.z), 0.8 * r, 2.6 * r, 0.7, 0.6, 0.05, 0.8, true);
    fx.impacts.add(ImpactKind::Frost, Vec3::new(g.x, 0.8, g.z), r * 1.6, 1.0, 7.0, Some(l.glow));
    if let Some(li) = light(fx, d.light) {
        li.intensity = 90.0;
        li.range = 18.0;
        li.pos = Vec3::new(g.x, 0.5 * r, g.z);
    }
    if d.force.is_some() {
        d.force_t = 0.0;
    }
    fx.flash.add(0.15);
    fx.shake += 0.55;
    if !fx.reduced {
        fx.punch.add(2.5, 0.08);
        fx.hitstop.start(0.06);
    }
    for t in { let targets = fx.targets; targets.iter().copied() } {
        let dist = Vec2::new(t.pos.x - g.x, t.pos.z - g.z).length();
        if dist < 2.0 * r {
            fx.mark(t.entity, |s| s.freeze = s.freeze.max(if dist < r { 1.0 } else { 0.6 }));
        }
    }
    d.emitters = Some(e);
}
