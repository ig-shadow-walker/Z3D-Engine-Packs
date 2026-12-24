//! Starfall, arcane's hero spell (after Ultra Elements' arcane/starfall.js).
//!
//! A pocket of night opens over the target: a raymarched lens of dark nebula (absorbing, albedo 0)
//! whose log-spiral arms unfurl from the centre and turn with differential rotation, sprinkled
//! with twinkling stars. An arcane circle draws itself on the floor and motes rise from its rim.
//! Then stars ignite inside the canopy and streak down in parallel (one radiant per cast, like a
//! meteor shower): each a 4-point diffraction-spike head, a white-hot train with glitter cells
//! and a soft glow train, shedding sparkles, carrying a shadowed light. Each lands in a starburst
//! flare with sparks, stardust that settles and paints glow, a ground shock ring and a glow and
//! corruption ring. The last and largest star hits the target: a nova, a push shell on loose
//! particles, flash, punch and hitstop. Stars stop on anything solid (the floor, targets).

use std::sync::Mutex;

use bevy::asset::embedded_asset;
use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::sigils::{SigilId, SigilStyle};
use z3d_engine::vfx::trails::{RibbonSetId, RibbonsDesc};
use z3d_engine::vfx::volumes::{VolumeDesc, VolumeId, VolumeShape};
use z3d_engine::vfx::{Emitter, Force, Shape};

use super::arcane::{Pops, Sprite, SpriteSlots, scene_dist};
use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

const TAU: f32 = std::f32::consts::TAU;
const MAX_STARS: usize = 25;
const MAX_SKY: usize = 150;
const MAX_TRAILS: usize = 32;
/// Shadowed lights per cast, handed from star to star.
const SLOTS: usize = 3;

pub const SPRITE_SHADER: &str = "embedded://z3d_pack_elements/spells/starfall_sprite.wesl";
pub const TRAIN_PATH: &str = "embedded://z3d_pack_elements/spells/starfall_train.wesl";
pub const TRAIN_CORE: &str = "embedded://z3d_pack_elements/spells/starfall_train_core.wesl";
pub const TRAIN_GLOW: &str = "embedded://z3d_pack_elements/spells/starfall_train_glow.wesl";

/// Its shaders, embedded in the pack.
pub fn plugin(app: &mut App) {
    embedded_asset!(app, "starfall_sprite.wesl");
    embedded_asset!(app, "starfall_train.wesl");
    embedded_asset!(app, "starfall_train_core.wesl");
    embedded_asset!(app, "starfall_train_glow.wesl");
}

/// The canopy: a lens of night sky. params: 0 grow, dissolve, emission, spin; 1 arms, twist,
/// night density (1/m), seed; 2 impact pulse; 3 core; 4 colour; 5 glow; 6 half extents.
const CANOPY: &str = r#"
fn sky_sstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
    return t * t * (3.0 - 2.0 * t);
}

fn volume_sample(pw: vec3<f32>, pl: vec3<f32>) -> VolumeSample {
    var out = VolumeSample(0.0, vec3<f32>(0.0), vec3<f32>(0.0));
    let sky = param(0u);
    let sky2 = param(1u);
    let sky3 = param(2u);
    let core_c = param(3u).rgb;
    let colour = param(4u).rgb;
    let glow = param(5u).rgb;
    let scale = param(6u).xyz;
    let e2 = dot(pl, pl);
    if (e2 >= 1.0) {
        return out;
    }
    let r = length(pl.xz);
    let y = pl.y;
    let reveal = 1.0 - sky_sstep(sky.x * 1.25 - 0.35, sky.x * 1.25, r);
    if (reveal <= 0.0) {
        return out;
    }
    // differential rotation: the core turns faster than the rim (a whirlpool of night)
    let spin = sky.w * (0.45 + 0.75 / (0.35 + r));
    let c = cos(spin);
    let s = sin(spin);
    let q = mat2x2<f32>(c, -s, s, c) * pl.xz;
    let arms = 0.5 + 0.5 * cos(atan2(q.y, q.x) * sky2.x + log(max(r, 0.03)) * sky2.y);
    let np = vec3<f32>(q * scale.x * 0.085, y * scale.y * 0.08) + sky2.w;
    let n1 = noise3(np);
    let n2 = noise3(np * 2.7 + 0.31);
    let n = n1 * 0.65 + n2 * 0.35;
    // a lens, thickest in the middle, its rim frayed by the noise; dissolve eats the thin parts first
    let body = 1.0 - sky_sstep(0.78, 1.0, sqrt(e2) + (n - 0.5) * 0.45);
    let keep = sky_sstep(sky.y * 1.3 - 0.25, sky.y * 1.3, n + 0.3 * (1.0 - r));
    let d = body * reveal * keep;
    if (d <= 0.0) {
        return out;
    }
    out.sigma = sky2.z * d * (0.6 + 0.6 * n);
    // a real night: near-black airglow, the arms a faint Milky-Way band cut by dark dust lanes
    let lane = arms * (0.25 + 1.2 * n);
    let grain = noise3(np * 7.3 + 1.7);
    let wisp = (sky_sstep(0.55, 1.0, lane) + sky_sstep(0.3, 0.9, lane) * 0.15) * (0.35 + 1.1 * grain * grain);
    let core = exp(-r * r * 22.0) * exp(-y * y * 4.0);
    let col = mix(vec3<f32>(0.62, 0.68, 0.95), mix(glow, colour, sky_sstep(0.6, 1.2, lane)), 0.4);
    let rim = body * (1.0 - body) * 4.0 * reveal;
    out.emission = ((vec3<f32>(0.004, 0.006, 0.02) + col * wisp * 0.42 * (0.3 + 0.7 * (1.0 - sky_sstep(0.1, 1.0, r))) + mix(core_c, vec3<f32>(1.0, 0.9, 0.75), 0.5) * core * 0.7) * d
        + mix(glow, colour, 0.5) * rim * 0.1) * sky.z * (1.0 + 1.2 * sky3.x);
    return out;
}
"#;

fn sstep(x: f32, lo: f32, hi: f32) -> f32 {
    // THREE.MathUtils.smoothstep(x, min, max)
    if x <= lo {
        return 0.0;
    }
    if x >= hi {
        return 1.0;
    }
    let t = (x - lo) / (hi - lo);
    t * t * (3.0 - 2.0 * t)
}

fn lerp(a: LinearRgba, b: LinearRgba, t: f32) -> LinearRgba {
    LinearRgba::rgb(a.red + (b.red - a.red) * t, a.green + (b.green - a.green) * t, a.blue + (b.blue - a.blue) * t)
}

fn v3(c: LinearRgba) -> Vec3 {
    Vec3::new(c.red, c.green, c.blue)
}

fn pack(c: LinearRgba) -> f32 {
    let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round();
    byte(c.red) + 256.0 * byte(c.green) + 65536.0 * byte(c.blue)
}

struct P {
    stars: usize,
    radius: f32,
    duration: f32,
    height: f32,
    angle: f32,
    speed: f32,
    trail: f32,
    size: f32,
    sparkles: f32,
    intensity: f32,
    sky: f32,
    night: f32,
    color: LinearRgba,
    core: LinearRgba,
    glow: LinearRgba,
}

impl P {
    fn read(s: &toml::Table) -> P {
        P {
            stars: number(s, "stars", 18.0).round().clamp(1.0, (MAX_STARS - 1) as f32) as usize,
            radius: number(s, "radius", 3.2),
            duration: number(s, "duration", 1.6),
            height: number(s, "height", 8.5),
            angle: number(s, "angle", 26.0),
            speed: number(s, "speed", 30.0),
            trail: number(s, "trail", 6.0),
            size: number(s, "size", 1.0),
            sparkles: number(s, "sparkles", 1.0),
            intensity: number(s, "intensity", 1.0),
            sky: number(s, "sky", 1.0),
            night: number(s, "night", 1.0),
            color: colour(s, "color", "#ff4fd8"),
            core: colour(s, "core", "#fff1fc"),
            glow: colour(s, "glow", "#7a3dff"),
        }
    }
}

/// Starfall, set up once its file is in.
pub struct Starfall {
    canopies: [VolumeId; 2],
    busy: Mutex<[bool; 2]>,
    cores: RibbonSetId,
    glows: RibbonSetId,
    sprites: SpriteSlots,
    sky: SpriteSlots,
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Starfall {
    let canopies = std::array::from_fn(|i| {
        let mut desc = VolumeDesc::new(format!("Starfall canopy {i}"), VolumeShape::Sphere, CANOPY);
        desc.max_steps = 12;
        fx.volumes.add(desc)
    });
    let cores = fx.trails.add_ribbons(fx.shapes, RibbonsDesc::new("Starfall trains", TRAIN_PATH).max(MAX_TRAILS).segments(16).emission(TRAIN_CORE));
    let glows = fx.trails.add_ribbons(fx.shapes, RibbonsDesc::new("Starfall train glows", TRAIN_PATH).max(MAX_TRAILS).segments(12).emission(TRAIN_GLOW));
    Starfall {
        canopies,
        busy: Mutex::new([false; 2]),
        cores,
        glows,
        sprites: SpriteSlots::new(fx, "Starfall sprites", SPRITE_SHADER, 0.0),
        sky: SpriteSlots::new(fx, "Starfall canopy stars", SPRITE_SHADER, 1.0),
    }
}

/// The emitters, made per cast (the arcane and earth kinds they borrow load with their own files).
struct Emitters {
    spark: Option<Emitter>,
    glitter: Option<Emitter>,
    gather: Option<Emitter>,
    rise: Option<Emitter>,
    dust: Option<Emitter>,
    wisp: Option<Emitter>,
    smoke: Option<Emitter>,
    ejecta: Option<Emitter>,
    puff: Option<Emitter>,
}

impl Emitters {
    fn new(fx: &Fx) -> Emitters {
        let e = |kind: &str, shape: Shape, radius: f32, spread: f32, radial: f32| fx.pool.kind(kind).map(|k| Emitter::new(k, shape, radius, spread, radial));
        Emitters {
            spark: e("arcane.spark", Shape::Sphere, 0.08, 3.2, 3.5),
            glitter: e("arcane.sparkle", Shape::Sphere, 0.06, 0.8, 0.0),
            gather: e("arcane.sparkle", Shape::Shell, 3.0, 0.2, -1.6),
            rise: e("arcane.mote", Shape::Ring, 3.0, 0.2, 0.0),
            dust: e("starfall.dust", Shape::Sphere, 0.1, 2.2, 2.4),
            wisp: e("starfall.wisp", Shape::Disk, 3.0, 0.25, 0.0),
            smoke: e("starfall.smoke", Shape::Sphere, 0.06, 0.25, 0.0),
            ejecta: e("earth.pebble", Shape::Sphere, 0.12, 2.2, 4.5),
            puff: e("earth.dust", Shape::Sphere, 0.25, 0.8, 1.6),
        }
    }
}

fn burst(fx: &mut Fx, e: &mut Option<Emitter>, pos: Vec3, vel: Vec3, count: f32) {
    if let Some(e) = e {
        e.pos = pos;
        e.vel = vel;
        fx.pool.burst(e, count);
        e.vel = Vec3::ZERO;
    }
}

fn rate(fx: &mut Fx, e: &mut Option<Emitter>, pos: Vec3, vel: Vec3, per_second: f32, dt: f32) {
    if let Some(e) = e {
        e.pos = pos;
        e.vel = vel;
        fx.pool.rate(e, per_second, dt);
        e.vel = Vec3::ZERO;
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum StarState {
    #[default]
    Waiting,
    Falling,
    Landed,
    Gone,
}

#[derive(Clone, Copy, Default)]
struct Star {
    at: f32,
    s: Vec3,
    pos: Vec3,
    dir: Vec3,
    len: f32,
    dist: f32,
    v: f32,
    size: f32,
    state: StarState,
    age: f32,
    train: f32,
    core: Option<usize>,
    glow: Option<usize>,
    finale: bool,
    ph: f32,
}

#[derive(Clone, Copy, Default)]
struct Slot {
    light: Option<usize>,
    star: Option<usize>,
    flash: f32,
    follow: f32,
}

/// What one cast keeps between frames.
#[derive(Default)]
pub struct Cast {
    on: bool,
    em: Option<Emitters>,
    centre: Vec3,
    sky: Vec3,
    fall: Vec3,
    tilt: Vec3,
    q: Quat,
    big_r: f32,
    rc: f32,
    hc: f32,
    n: usize,
    launched: usize,
    landed: usize,
    bt: f32,
    grow: f32,
    dis: f32,
    spin: f32,
    pulse: f32,
    sky01: f32,
    vol: Option<usize>,
    sigil: Option<SigilId>,
    light: Option<usize>,
    push: Option<usize>,
    push_t: f32,
    push_at: Vec3,
    sky_stars: Vec<Vec4>,
    stars: Vec<Star>,
    slots: [Slot; SLOTS],
    pops: Pops,
    sprite: Option<usize>,
    sky_sprite: Option<usize>,
    time: f32,
}

impl Spell for Starfall {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let p = P::read(s);
        match phase {
            CastPhase::Charge => self.charge(c, &p, d, fx),
            CastPhase::Impact => {
                d.bt = 0.0;
                fx.shake += 0.1;
            }
            CastPhase::Done => self.release(fx, d),
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        if !d.on {
            return;
        }
        let p = P::read(s);
        self.step(c, &p, d, fx, dt);
        self.draw(&p, d, fx, dt);
    }
}

impl Starfall {
    fn charge(&self, c: &mut CastCtx, p: &P, d: &mut Cast, fx: &mut Fx) {
        if let Some(k) = fx.pool.kind("starfall.dust") {
            fx.pool.set_colors(k, p.core, p.color);
        }
        if let Some(k) = fx.pool.kind("starfall.wisp") {
            fx.pool.set_colors(k, p.core, p.glow);
        }
        d.on = true;
        d.em = Some(Emitters::new(fx));
        d.grow = 0.0;
        d.dis = 0.0;
        d.spin = (c.seed % 628) as f32 / 100.0;
        d.pulse = 0.0;
        d.bt = 0.0;
        d.sky01 = 0.0;
        d.pops.clear();
        c.durations.charge = 1.1;
        c.durations.impact = p.duration + 0.55;
        c.durations.linger = 2.4;
        d.big_r = p.radius;
        d.rc = p.radius * 1.7 + 1.0;
        d.hc = 1.3 + 0.12 * p.radius;
        d.centre = match c.target.and_then(|t| fx.targets.get(t)) {
            Some(t) => Vec3::new(t.pos.x, 0.0, t.pos.z),
            None => Vec3::new(c.to.x, 0.0, c.to.z),
        };
        // the radiant: sideways to the cast (diagonal on screen from behind the caster), a bit towards it
        let side = if c.seed & 1 == 1 { 1.0 } else { -1.0 };
        let tan_a = p.angle.to_radians().tan();
        let mut a = Vec3::new(-c.dir.z * side, 0.0, c.dir.x * side) + Vec3::new(-c.dir.x, 0.0, -c.dir.z) * 0.35;
        if a.length_squared() < 1e-6 {
            a = Vec3::X;
        }
        let a = a.normalize();
        d.fall = (a * tan_a - Vec3::Y).normalize();
        let h = p.height.max(d.hc + 5.0);
        // the canopy sits up the radiant from the target and turns its face to the caster's side
        d.sky = d.centre + d.fall * (-h / -d.fall.y);
        let mut tilt = Vec3::new(c.dir.x, 0.0, c.dir.z);
        if tilt.length_squared() < 1e-6 {
            tilt = Vec3::NEG_Z;
        }
        d.tilt = (tilt.normalize() * 0.7 + Vec3::Y).normalize();
        d.q = Quat::from_rotation_arc(Vec3::Y, d.tilt);
        self.schedule(c, p, d, fx);
        // twinkling stars inside the canopy: angle, radius 0..1, height -1..1, phase
        d.sky_stars = (0..MAX_SKY).map(|_| Vec4::new(fx.rand() * TAU, fx.rand().sqrt() * 0.88, -0.75 + fx.rand() * 0.9, fx.rand())).collect();
        d.vol = {
            let mut busy = self.busy.lock().unwrap();
            busy.iter().position(|b| !b).inspect(|&i| busy[i] = true)
        };
        if let Some(i) = d.vol {
            let v = fx.volumes.get_mut(self.canopies[i]);
            v.visible = false;
            v.params[1] = Vec4::new(3.0, 2.4, 1.6 * p.night, (c.seed % 997) as f32 * 0.013);
        }
        d.sigil = fx.sigils.acquire(SigilStyle::Arcane);
        if let Some(sg) = d.sigil.and_then(|id| fx.sigils.get_mut(id)) {
            sg.pos = Vec3::new(d.centre.x, 0.02, d.centre.z);
            sg.normal = Vec3::Y;
            sg.radius = d.big_r;
            sg.color = p.color;
            sg.intensity = 0.0;
            sg.reveal = 0.0;
            sg.rotation = d.spin;
            sg.seed = (c.seed % 1000) as f32;
        }
        d.light = fx.lights.acquire();
        let (sky_pos, sky_col) = (d.sky + d.tilt * (-d.hc - 0.6), lerp(p.glow, p.color, 0.5));
        let range = d.rc * 2.2 + 4.0;
        if let Some(l) = d.light.and_then(|i| fx.lights.get_mut(i)) {
            l.range = range;
            l.intensity = 0.0;
            l.color = sky_col;
            l.pos = sky_pos;
            l.end = None;
        }
        let light_col = lerp(p.color, p.core, 0.35);
        for sl in &mut d.slots {
            *sl = Slot { light: fx.lights.acquire(), ..Slot::default() };
            if let Some(l) = sl.light.and_then(|i| fx.lights.get_mut(i)) {
                l.intensity = 0.0;
                l.color = light_col;
                l.shadows = true;
                l.range = 7.0;
                l.end = None;
            }
        }
        d.push = None;
        d.sprite = self.sprites.acquire();
        d.sky_sprite = self.sky.acquire();
        // night falls on the floor: a dim violet-veined disc under the canopy
        if p.night > 0.0 {
            fx.ground.splat(Splat { x: d.centre.x, z: d.centre.z, radius: d.big_r * 1.1, corruption: 0.45 * p.night, pattern: Pattern::Noise, seed: (c.seed % 100) as f32, ..default() });
        }
    }

    fn schedule(&self, c: &CastCtx, p: &P, d: &mut Cast, fx: &mut Fx) {
        let n = p.stars;
        let dd = p.duration;
        d.n = n + 1;
        d.launched = 0;
        d.landed = 0;
        // landing points: a jittered sunflower over the disc, launched in shuffled order
        let mut order: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            let j = ((fx.rand() * (i + 1) as f32) as usize).min(i);
            order.swap(i, j);
        }
        let a0 = fx.rand() * TAU;
        d.stars = vec![Star::default(); n + 1];
        let target = c.target.and_then(|t| fx.targets.get(t)).map(|t| t.pos);
        for k in 0..=n {
            let fin = k == n;
            let ph = fx.rand();
            let (l, size) = if fin {
                (target.map_or(d.centre, |t| Vec3::new(t.x, 0.0, t.z)), p.size * 1.9)
            } else {
                let i = order[k];
                let r = d.big_r * ((i as f32 + 0.5) / n as f32).sqrt() * (0.8 + 0.3 * fx.rand());
                let a = a0 + i as f32 * 2.39996 + (fx.rand() - 0.5) * 0.6;
                (Vec3::new(d.centre.x + a.cos() * r, 0.0, d.centre.z + a.sin() * r), p.size * (0.7 + 0.5 * fx.rand()))
            };
            // fall along the cast's radiant, out of the canopy's lower face (its tilted mid plane, lowered)
            let dir = d.fall;
            let plane = d.sky + d.tilt * (-d.hc * 0.3);
            let len = (l - plane).dot(d.tilt) / dir.dot(d.tilt);
            let s = l - dir * len;
            let v = p.speed * if fin { 0.75 } else { 0.85 + 0.3 * fx.rand() };
            // launch times spread over the barrage, a little denser in the middle; the finale last
            let at = if fin { dd * 0.95 } else { dd * 0.82 * sstep((k as f32 + 0.5 * fx.rand()) / n as f32, -0.15, 1.15) };
            d.stars[k] = Star { at, s, pos: s, dir, len, v, size, finale: fin, ph, ..Star::default() };
        }
    }

    fn launch(&self, p: &P, d: &mut Cast, k: usize, fx: &mut Fx) {
        let st = &mut d.stars[k];
        st.state = StarState::Falling;
        st.age = 0.0;
        st.dist = 0.0;
        st.pos = st.s;
        st.core = fx.trails.ribbons(self.cores).acquire();
        st.glow = fx.trails.ribbons(self.glows).acquire();
        let (s, size) = (st.s, st.size);
        let seed = fx.rand() * TAU;
        d.pops.add(s, 0.6 * size, p.core, 3.0 * p.intensity, 0.3, seed);
        // a light follows it: the dimmest slot
        let best = d.slots.iter().enumerate().filter(|(_, sl)| sl.light.is_some()).min_by(|a, b| a.1.flash.max(a.1.follow).total_cmp(&b.1.flash.max(b.1.follow))).map(|(i, _)| i);
        if let Some(bi) = best {
            let sl = &mut d.slots[bi];
            sl.star = Some(k);
            sl.flash = 0.0;
            if let Some(l) = sl.light.and_then(|i| fx.lights.get_mut(i)) {
                l.range = 7.0 * size;
            }
        }
        d.launched += 1;
    }

    fn land(&self, c: &CastCtx, p: &P, d: &mut Cast, k: usize, fx: &mut Fx) {
        let st = &mut d.stars[k];
        st.state = StarState::Landed;
        st.age = 0.0;
        st.train = st.dist.min(p.trail * st.size);
        let (g, fin, z, dir) = (st.pos, st.finale, st.size, st.dir);
        d.landed += 1;
        d.pulse = (d.pulse + if fin { 1.2 } else { 0.35 }).min(1.5);
        // light: the slot that followed this star flashes here
        for sl in &mut d.slots {
            if sl.star == Some(k) {
                sl.star = None;
                sl.follow = 0.0;
                sl.flash = if fin { 55.0 } else { 38.0 } * z * p.intensity;
                if let Some(l) = sl.light.and_then(|i| fx.lights.get_mut(i)) {
                    l.range = if fin { 9.0 } else { 5.5 } * z.sqrt();
                    l.pos = g + Vec3::Y * 0.45;
                }
            }
        }
        let s1 = fx.rand() * TAU;
        d.pops.add(g, if fin { 2.2 } else { 1.25 } * z, p.color, 6.0 * p.intensity, if fin { 0.6 } else { 0.35 }, s1);
        // a white sub-flash keeps the centre hot while the coloured ring expands
        let s2 = fx.rand() * TAU;
        d.pops.add(g + Vec3::Y * 0.05, 0.55 * z, p.core, if fin { 3.5 } else { 5.0 } * p.intensity, if fin { 0.3 } else { 0.18 }, s2);
        let at = g + Vec3::Y * 0.05;
        if let Some(em) = d.em.as_mut() {
            burst(fx, &mut em.spark, at, Vec3::new(0.0, if fin { 3.0 } else { 1.8 }, 0.0) + dir * -1.2, if fin { 420.0 } else { 80.0 } * p.sparkles * z.min(1.5));
            if let Some(e) = em.dust.as_mut() {
                e.radial = if fin { 3.4 } else { 2.2 };
            }
            burst(fx, &mut em.dust, at, Vec3::new(0.0, if fin { 3.5 } else { 2.0 }, 0.0), if fin { 260.0 } else { 36.0 } * p.sparkles);
            if let Some(e) = em.glitter.as_mut() {
                e.spread = if fin { 3.0 } else { 1.6 };
            }
            burst(fx, &mut em.glitter, at, Vec3::Y, if fin { 260.0 } else { 50.0 } * p.sparkles);
            if let Some(e) = em.glitter.as_mut() {
                e.spread = 0.8;
            }
        }
        // ground: shock ring, glow + corruption (violet veins outlive the glow)
        let on_floor = g.y < 2.6;
        fx.shocks.spawn(Shock {
            pos: Vec3::new(g.x, 0.03, g.z),
            radius0: 0.1,
            radius1: if fin { 6.5 } else { 1.8 } * z,
            duration: if fin { 0.7 } else { 0.38 },
            thickness: if fin { 0.8 } else { 0.3 },
            distortion: if fin { 0.05 } else { 0.02 },
            color: p.color,
            intensity: if fin { 3.0 } else { 1.4 } * p.intensity,
            ground: on_floor,
        });
        if on_floor {
            let seed = ((c.seed as usize + d.landed * 17) % 100) as f32;
            fx.ground.splat(Splat {
                x: g.x,
                z: g.z,
                seed,
                radius: if fin { 1.6 } else { 0.75 } * z,
                glow: if fin { 0.9 } else { 0.4 },
                corruption: if fin { 1.5 } else { 0.75 },
                pattern: if fin { Pattern::Radial } else { Pattern::Ring },
                heat: if fin { 0.9 } else { 0.35 },
                char: if fin { 0.7 } else { 0.3 },
                crack: if fin { 0.8 } else { 0.15 * z },
                ..default()
            });
            if fin {
                fx.ground.splat(Splat { x: g.x, z: g.z, seed, radius: d.big_r, glow: 0.6, corruption: 0.6, pattern: Pattern::Ring, ..default() });
            }
            if let Some(em) = d.em.as_mut() {
                burst(fx, &mut em.ejecta, g + Vec3::Y * 0.08, Vec3::new(0.0, if fin { 4.5 } else { 2.6 }, 0.0) + dir * -1.5, if fin { 70.0 } else { 5.0 } * z.min(1.6));
                burst(fx, &mut em.puff, g + Vec3::Y * 0.2, Vec3::new(0.0, if fin { 1.2 } else { 0.6 }, 0.0), if fin { 46.0 } else { 5.0 } * z.min(1.6));
            }
        }
        // targets in the blast
        let reach = if fin { 3.2 } else { 1.3 } * z;
        let struck: Vec<Entity> = fx.targets.iter().filter(|t| Vec2::new(t.pos.x - g.x, t.pos.z - g.z).length() <= reach).map(|t| t.entity).collect();
        for e in struck {
            fx.mark(e, |s| s.corrupt = s.corrupt.max(if fin { 0.8 } else { 0.25 }));
        }
        if fin {
            fx.impacts.add(ImpactKind::Holy, Vec3::new(g.x, g.y.max(0.0) + 0.8, g.z), 3.2 * z, 0.7, 3.5, Some(p.color));
            let a = 0.14 * p.intensity;
            fx.flash.add(if fx.reduced { a.min(0.15) } else { a });
            fx.shake += 0.5;
            if !fx.reduced {
                fx.punch.add(2.5, 0.08);
                fx.hitstop.start(0.06);
            }
            // a pressure shell pushes loose particles outward
            d.push_at = Vec3::new(g.x, g.y.max(0.0) + 0.3, g.z);
            d.push = Some(fx.pool.add_force(Force::Shell { pos: d.push_at, radius: 0.3, width: 1.2, strength: 60.0 }));
            d.push_t = 0.0;
        } else {
            fx.shake += 0.07 * z;
        }
    }

    fn release(&self, fx: &mut Fx, d: &mut Cast) {
        for st in &mut d.stars {
            if let Some(i) = st.core.take() {
                fx.trails.ribbons(self.cores).release(i);
            }
            if let Some(i) = st.glow.take() {
                fx.trails.ribbons(self.glows).release(i);
            }
            st.state = StarState::Gone;
        }
        for sl in &mut d.slots {
            if let Some(l) = sl.light.take() {
                fx.lights.release(l);
            }
            *sl = Slot::default();
        }
        if let Some(i) = d.vol.take() {
            fx.volumes.get_mut(self.canopies[i]).visible = false;
            self.busy.lock().unwrap()[i] = false;
        }
        if let Some(sg) = d.sigil.take() {
            fx.sigils.release(sg);
        }
        if let Some(l) = d.light.take() {
            fx.lights.release(l);
        }
        if let Some(f) = d.push.take() {
            fx.pool.remove_force(f);
        }
        self.sprites.release(fx, d.sprite.take());
        self.sky.release(fx, d.sky_sprite.take());
        d.on = false;
    }

    /// A train's ribbons from its star's state.
    fn place_train(&self, p: &P, st: &Star, k: f32, fx: &mut Fx) {
        let len = if st.state == StarState::Falling { st.dist.min(p.trail * st.size) } else { st.train };
        let tail = st.pos - st.dir * len.max(0.01);
        let p3 = Vec4::new(pack(p.core), pack(p.color), pack(p.glow), 0.0);
        if let Some(r) = st.core.and_then(|i| fx.trails.ribbons(self.cores).get_mut(i)) {
            r.p0 = st.pos.extend(0.11 * st.size);
            r.p1 = tail.extend(0.0);
            r.p2 = Vec4::new(st.ph * 97.0, len.max(0.01), 0.0, 0.0);
            r.p3 = p3;
            r.color = LinearRgba::WHITE;
            r.intensity = 9.0 * k;
        }
        if let Some(r) = st.glow.and_then(|i| fx.trails.ribbons(self.glows).get_mut(i)) {
            r.p0 = st.pos.extend(0.85 * st.size);
            r.p1 = tail.extend(0.0);
            r.p2 = Vec4::new(0.0, len.max(0.01), 0.0, 0.0);
            r.p3 = p3;
            r.color = LinearRgba::WHITE;
            r.intensity = 2.0 * k;
        }
    }

    fn step(&self, c: &mut CastCtx, p: &P, d: &mut Cast, fx: &mut Fx, dt: f32) {
        let i = p.intensity;
        d.time += dt;
        d.spin += dt * (0.35 + 0.5 * d.pulse);
        d.pulse = (d.pulse - dt * 3.0).max(0.0);
        let sig_i;
        let reveal;
        match c.phase {
            CastPhase::Charge => {
                let k = c.t / c.durations.charge;
                d.grow = sstep(k, 0.02, 0.95);
                d.sky01 = sstep(k, 0.15, 0.9);
                reveal = Some(sstep(k, 0.0, 0.85));
                sig_i = (1.0 + 2.5 * k) * i;
                let (centre, sky, big_r, rc, grow) = (d.centre, d.sky, d.big_r, d.rc, d.grow);
                if let Some(em) = d.em.as_mut() {
                    if let Some(e) = em.rise.as_mut() {
                        e.radius = big_r;
                    }
                    rate(fx, &mut em.rise, Vec3::new(centre.x, 0.05, centre.z), Vec3::new(0.0, 2.5 + 3.0 * k, 0.0), 700.0 * k * p.sparkles, dt);
                    if let Some(e) = em.gather.as_mut() {
                        e.radius = rc * 0.8;
                    }
                    rate(fx, &mut em.gather, sky, Vec3::ZERO, 600.0 * grow * p.sparkles, dt);
                }
            }
            CastPhase::Impact => {
                d.grow = 1.0;
                d.sky01 = 1.0;
                d.bt += dt;
                sig_i = (1.6 + 2.5 * d.pulse) * i;
                reveal = Some(1.0);
                while d.launched < d.n && d.bt >= d.stars[d.launched].at {
                    let k = d.launched;
                    self.launch(p, d, k, fx);
                }
            }
            _ => {
                // linger: the night thins away, the circle unwinds
                let t = c.t / c.durations.linger;
                d.dis = sstep(t, 0.05, 0.85);
                d.sky01 = 1.0 - sstep(t, 0.0, 0.7);
                reveal = Some(1.0 - sstep(t, 0.2, 0.9));
                sig_i = 1.6 * i * (1.0 - t);
                if t < 0.6 {
                    let (centre, big_r) = (d.centre, d.big_r);
                    if let Some(em) = d.em.as_mut() {
                        if let Some(e) = em.wisp.as_mut() {
                            e.radius = big_r;
                        }
                        rate(fx, &mut em.wisp, Vec3::new(centre.x, 0.1, centre.z), Vec3::new(0.0, 0.5, 0.0), 220.0 * p.sparkles * (1.0 - t / 0.6), dt);
                    }
                }
            }
        }
        if let Some(sg) = d.sigil.and_then(|id| fx.sigils.get_mut(id)) {
            if let Some(r) = reveal {
                sg.reveal = r;
            }
            sg.intensity = sig_i;
            sg.rotation = d.spin * 0.25;
        }

        // stars: fly, land, drain
        for k in 0..d.launched {
            match d.stars[k].state {
                StarState::Falling => {
                    let st = &mut d.stars[k];
                    st.age += dt;
                    let v = st.v + 25.0 * st.age;
                    st.dist = st.len.min(st.dist + v * dt);
                    st.pos = st.s + st.dir * st.dist;
                    let stop = st.dist >= st.len || (st.dist > 1.0 && st.pos.y < 6.5 && scene_dist(st.pos, fx.targets) < 0.04);
                    if stop {
                        self.land(c, p, d, k, fx);
                    } else {
                        let st = d.stars[k];
                        if let Some(em) = d.em.as_mut() {
                            rate(fx, &mut em.glitter, st.pos, st.dir * -1.5, 260.0 * p.sparkles * st.size.min(1.5), dt);
                            let sm = if st.finale { 1.0 } else { (st.size - 1.2).max(0.0) };
                            if sm > 0.0 {
                                rate(fx, &mut em.smoke, st.pos, st.dir * -0.6, 170.0 * sm, dt);
                            }
                        }
                    }
                }
                StarState::Landed => {
                    let st = &mut d.stars[k];
                    st.age += dt;
                    // a persistent train: lingers, shortens into the impact
                    st.train = (st.train - dt * 6.0).max(0.0);
                    if st.train <= 0.02 || st.age > 0.7 {
                        st.state = StarState::Gone;
                        if let Some(r) = st.core.take() {
                            fx.trails.ribbons(self.cores).release(r);
                        }
                        if let Some(r) = st.glow.take() {
                            fx.trails.ribbons(self.glows).release(r);
                        }
                    }
                }
                _ => {}
            }
            let st = d.stars[k];
            if matches!(st.state, StarState::Falling | StarState::Landed) {
                let f = if st.state == StarState::Falling { (st.age / 0.06).min(1.0) } else { (-st.age * 4.5).exp() * (1.0 - st.age / 0.7) };
                self.place_train(p, &st, i * f * if st.finale { 1.6 } else { 1.0 } * st.size.min(1.6), fx);
            }
        }

        // lights
        for sl in &mut d.slots {
            let Some(li) = sl.light else { continue };
            sl.flash *= (-dt / 0.11).exp();
            let followed = sl.star.map(|k| d.stars[k]).filter(|st| st.state == StarState::Falling);
            let pos = followed.map(|st| st.pos);
            sl.follow = followed.map_or(0.0, |st| 9.0 * st.size * i * (st.age / 0.08).min(1.0));
            if let Some(l) = fx.lights.get_mut(li) {
                if let Some(pos) = pos {
                    l.pos = pos;
                }
                l.intensity = sl.flash.max(sl.follow);
            }
        }
        let (sky_pos, sky_k) = (d.sky + d.tilt * (-d.hc - 0.6), (5.0 * d.sky01 + 6.0 * d.pulse) * i * p.sky);
        if let Some(l) = d.light.and_then(|li| fx.lights.get_mut(li)) {
            l.pos = sky_pos;
            l.intensity = sky_k;
        }
        if let Some(f) = d.push {
            d.push_t += dt;
            fx.pool.set_force(f, Force::Shell { pos: d.push_at, radius: 0.3 + 9.0 * d.push_t, width: 1.2, strength: 60.0 * (1.0 - d.push_t / 0.5).max(0.0) });
            if d.push_t > 0.5 {
                fx.pool.remove_force(f);
                d.push = None;
            }
        }
        // canopy
        if let Some(vi) = d.vol {
            let v = fx.volumes.get_mut(self.canopies[vi]);
            v.visible = d.grow > 0.01 && d.dis < 0.995 && p.sky + p.night > 0.0;
            if v.visible {
                v.position = d.sky;
                v.rotation = d.q;
                v.scale = Vec3::new(d.rc, d.hc, d.rc);
                // albedo 0: it only absorbs and glows
                v.floor = None;
                v.params[0] = Vec4::new(d.grow, d.dis, 1.4 * i * p.sky, d.spin);
                v.params[1].z = 1.6 * p.night;
                v.params[2].x = d.pulse;
                v.params[3] = v3(p.core).extend(0.0);
                v.params[4] = v3(p.color).extend(0.0);
                v.params[5] = v3(p.glow).extend(0.0);
                v.params[6] = v.scale.extend(0.0);
            }
        }
    }

    /// The star heads, flares and canopy stars.
    fn draw(&self, p: &P, d: &mut Cast, fx: &mut Fx, dt: f32) {
        let i = p.intensity;
        let mut sprites: Vec<Sprite> = Vec::new();
        let head = v3(p.color) * 0.6 + v3(p.core) * 0.4;
        for st in d.stars.iter().take(d.launched) {
            if st.state != StarState::Falling {
                continue;
            }
            let fl = 0.8 + 0.2 * (st.age * 41.0 + st.ph * 13.0).sin() * (st.age * 17.0 + st.ph * 7.0).sin() + 0.25 * ((st.age * 9.0 + st.ph * 31.0).sin() - 0.7).max(0.0) / 0.3;
            let f = (st.age / 0.05).min(1.0);
            let k = if st.finale { 9.0 } else { 6.0 } * i * f * fl;
            let size = if st.finale { 2.4 } else { 1.5 } * st.size * (1.0 + 0.08 * (st.age * 50.0 + st.ph * 9.0).sin());
            sprites.push([st.pos.extend(size), (head * k).extend((st.ph + st.age * 0.5) % 1.0), Vec4::ZERO]);
        }
        d.pops.draw(dt, &mut sprites);
        self.sprites.draw(fx, d.sprite, &sprites);
        // canopy stars, turning with the nebula (same differential rotation)
        let mut sky: Vec<Sprite> = Vec::new();
        let vis = d.sky01 * p.sky;
        if vis > 0.01 {
            for s in &d.sky_stars {
                let r01 = s.y;
                if r01 > d.grow * 1.2 - 0.1 {
                    continue;
                }
                let ang = s.x - d.spin * (0.45 + 0.75 / (0.35 + r01));
                let ph = s.w;
                let tw = 0.55 + 0.45 * (d.time * (3.0 + 5.0 * ph) + ph * 40.0).sin();
                let kk = 5.0 * i * vis * tw * tw * (0.3 + ph * ph);
                let at = d.q * Vec3::new(ang.cos() * r01 * d.rc, s.z * d.hc, ang.sin() * r01 * d.rc) + d.sky;
                let w = ph * 0.7;
                let c = v3(p.core) * (1.0 - w) + v3(p.color) * w;
                sky.push([at.extend(0.04 + 0.14 * ph * ph * ph), (c * kk).extend(0.0), Vec4::ZERO]);
            }
        }
        self.sky.draw(fx, d.sky_sprite, &sky);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_pack_into_one_number_and_back() {
        let c = LinearRgba::rgb(1.0, 0.5, 0.0);
        let x = pack(c);
        let b = (x / 65536.0).floor();
        let g = ((x - b * 65536.0) / 256.0).floor();
        let r = x - b * 65536.0 - g * 256.0;
        assert_eq!((r, g, b), (255.0, 128.0, 0.0));
        assert!(x < 16_777_216.0, "exact in an f32");
    }

    #[test]
    fn smoothstep_takes_its_edges_like_threes() {
        assert_eq!(sstep(-1.0, 0.0, 1.0), 0.0);
        assert_eq!(sstep(0.5, 0.0, 1.0), 0.5);
        assert!(sstep(0.0, -0.15, 1.15) > 0.0);
    }
}
