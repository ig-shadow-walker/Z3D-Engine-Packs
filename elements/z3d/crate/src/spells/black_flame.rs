//! Black Flame (hybrid, void + fire), from Ultra Elements' black-flame.js: fire that drinks light
//! instead of giving it, like a sodium flame under sodium light, with a violet corona and embers.
//!
//! Charge: violet motes converge on the target, black licks smoulder at its feet and a void sigil
//! draws itself. Release: the flame erupts into an overshooting column, cinders burst out. Impact:
//! the column burns: a cold, opaque black body (a raymarched volume) whose thin outer skin burns
//! violet, so it reads black face-on and glows at the silhouette, the tongue tips and the roots;
//! licks tear off it, embers spiral up a vortex, a violet line light burns inside, an attractor
//! swallows loose particles, the target burns and corrupts. Aftermath: it gutters from the top
//! into low black flames on a scar of char and corruption.

use std::sync::Mutex;

use z3d_engine::prelude::*;
use z3d_engine::vfx::ground::{Pattern, Splat};
use z3d_engine::vfx::impacts::ImpactKind;
use z3d_engine::vfx::shocks::Shock;
use z3d_engine::vfx::sigils::{SigilId, SigilStyle};
use z3d_engine::vfx::volumes::{VolumeDesc, VolumeId, VolumeShape};
use z3d_engine::vfx::{Emitter, Force, Shape};

use super::hybrid::{emitter, lerp, punch, scale, smooth, vec};
use crate::spell::{CastCtx, CastPhase, Fx, Spell, SpellFile, colour, number};

const MAX: usize = 2;

/// The flame mass's medium: a raymarched capsule (the original's MASS_GLSL).
const MASS: &str = r#"
// param(0): radius m, height m, time s, seed. param(1): skin gain, swirl, die (0..1), body density.
// param(2): the floor centre. param(3): corona colour. param(4): root colour.
fn volume_sample(pw: vec3<f32>, pl: vec3<f32>) -> VolumeSample {
    var out = VolumeSample(0.0, vec3<f32>(0.0), vec3<f32>(0.0));
    let bf = param(0);
    let bf2 = param(1);
    let R = bf.x;
    let H = bf.y;
    let tm = bf.z;
    let die = bf2.z;
    let q = pw - param(2).xyz;
    let h = q.y / H;
    if (h < -0.05 || h > 1.35) {
        return out;
    }
    // A wide root hugging the target, necking in, tongues tearing off above.
    let rad = R * (0.62 - 0.42 * h + 0.3 * exp(-h * 6.0));
    let amp = R * (0.28 + 0.55 * h);
    let d0 = rad - length(q.xz);
    if (d0 < -amp) {
        return out;
    }
    // A frame turning with the vortex, faster low down; band-limited rising noise.
    let ang = bf2.y * tm * (1.5 - 0.8 * h);
    let c = cos(ang);
    let s = sin(ang);
    let xz = vec2<f32>(c * q.x - s * q.z, s * q.x + c * q.z);
    let f = 0.36 / R;
    var np = vec3<f32>(xz.x, q.y * 0.4 - tm * 2.2, xz.y) * f + bf.w;
    np += curl3(np * 0.45 + vec3<f32>(0.0, -0.3 * tm, bf.w)) * 0.35;
    let n1 = noise3(np);
    let n2 = noise3(np * vec3<f32>(2.2, 1.6, 2.2) + vec3<f32>(0.31, -0.7 * f * tm, 0.17));
    let detail = 1.0 - smoothstep(0.35, 0.9, vol_dt / R);
    let d = d0 + (n1 - 0.5) * 2.2 * amp + (n2 - 0.5) * 0.7 * amp * detail - die * R * 0.9;
    // The top tears into separate tongues: the cut-off height itself is noise.
    let top = 1.0 - smoothstep(0.55, 1.0, h + (n1 - 0.5) * 1.1 + (n2 - 0.5) * 0.35 + die * 0.6);
    let body = smoothstep(0.0, 0.3 * R, d) * top;
    // The burning skin: a thin glow just outside the black surface.
    var skin = exp(-d / (0.02 * R)) * top;
    if (d < 0.0) {
        skin = exp(d / (0.1 * R)) * top;
    }
    if (body + skin < 2e-3) {
        return out;
    }
    // It burns at the outline, the tongue tips and the roots, hardly where the camera looks
    // straight into the black.
    let vd = normalize(view.world_position.xz - pw.xz + 1e-4);
    let rd = q.xz / max(length(q.xz), 1e-3);
    let sil = 1.0 - abs(dot(rd, vd));
    let root = exp(-max(q.y, 0.0) / 0.22);
    let sil2 = sil * sil;
    let burn = 2.4 * sil2 * sil2 + 0.6 * sil2 * smoothstep(0.6, 1.0, h) + 1.6 * root;
    let sb = body * 11.0 * bf2.w;
    let ss = skin * 0.5;
    out.sigma = (sb + ss) / R;
    let L = mix(param(3).rgb, param(4).rgb, 0.6 * root) * (0.3 + 1.4 * n2 * n2) * burn;
    out.emission = ss * L * bf2.x / R;
    // albedo stays 0: a pure absorber.
    return out;
}
"#;

pub struct Kit {
    masses: [VolumeId; MAX],
    busy: Mutex<[bool; MAX]>,
    corona: u16,
    ember: u16,
    cinder: u16,
    emitters: Emitters,
}

#[derive(Clone)]
struct Emitters {
    lick: Emitter,
    corona: Emitter,
    ember: Emitter,
    cinder: Emitter,
    ground: Emitter,
    mote_in: Emitter,
    ash: Emitter,
    smoke: Emitter,
}

pub fn kit(_file: &SpellFile, fx: &mut Fx) -> Kit {
    let masses = [0, 1].map(|i| {
        let mut desc = VolumeDesc::new(format!("Black flame {i}"), VolumeShape::Capsule, MASS);
        desc.max_steps = 28;
        let id = fx.volumes.add(desc);
        let v = fx.volumes.get_mut(id);
        v.g = 0.2;
        v.ambient = 1.0;
        v.sun = 1.0;
        v.visible = false;
        id
    });
    let p = &*fx.pool;
    let k = |n: &str| p.kind(&format!("black-flame.{n}")).unwrap_or(0);
    Kit {
        masses,
        busy: Mutex::new([false; MAX]),
        corona: k("corona"),
        ember: k("ember"),
        cinder: k("cinder"),
        emitters: Emitters {
            lick: emitter(p, "black-flame.lick", Shape::Shell, 0.45, 0.5, 0.7),
            corona: emitter(p, "black-flame.corona", Shape::Shell, 0.5, 0.5, 0.8),
            ember: emitter(p, "black-flame.ember", Shape::Shell, 0.6, 0.8, 1.1),
            cinder: emitter(p, "black-flame.cinder", Shape::Sphere, 0.4, 1.6, 3.2),
            ground: emitter(p, "black-flame.lick", Shape::Disk, 1.1, 0.3, 0.0),
            mote_in: emitter(p, "black-flame.void_mote", Shape::Shell, 2.6, 0.3, -2.2),
            ash: emitter(p, "black-flame.void_ash", Shape::Sphere, 0.6, 0.6, 0.0),
            smoke: emitter(p, "black-flame.void_smoke", Shape::Sphere, 0.6, 0.5, 0.0),
        },
    }
}

struct Look {
    size: f32,
    height: f32,
    intensity: f32,
    absorb: f32,
    embers: f32,
    swirl: f32,
    smoke: f32,
    corruption: f32,
    rim: LinearRgba,
    core: LinearRgba,
}

impl Look {
    fn read(s: &toml::Table) -> Look {
        Look {
            size: number(s, "size", 1.0),
            height: number(s, "height", 1.0),
            intensity: number(s, "intensity", 1.0),
            absorb: number(s, "absorb", 1.0),
            embers: number(s, "embers", 1.0),
            swirl: number(s, "swirl", 1.0),
            smoke: number(s, "smoke", 1.0),
            corruption: number(s, "corruption", 1.0),
            rim: colour(s, "rim", "#8a3dff"),
            core: colour(s, "core", "#efdcff"),
        }
    }
}

#[derive(Default)]
pub struct Cast {
    slot: Option<usize>,
    base: Vec3,
    em: Option<Emitters>,
    light: Option<usize>,
    vortex: Option<usize>,
    attract: Option<usize>,
    sigil: Option<SigilId>,
    hit_t: f32,
    ring: bool,
    flick: f32,
}

impl Kit {
    /// Kind colours follow the rim and core settings.
    fn retint(&self, fx: &mut Fx, l: &Look) {
        let (rim, core) = (l.rim, l.core);
        fx.pool.set_colors(self.corona, lerp(core, rim, 0.5), scale(rim, 0.7));
        // Embers and cinders burn in the rim's own hue and cool to a dark ember of it.
        fx.pool.set_colors(self.ember, lerp(rim, core, 0.3), scale(rim, 0.18));
        fx.pool.set_colors(self.cinder, lerp(rim, core, 0.1), scale(rim, 0.15));
    }

    #[allow(clippy::too_many_arguments)]
    fn splat(fx: &mut Fx, x: f32, z: f32, radius: f32, char: f32, corruption: f32, pattern: Pattern, seed: f32, width: f32) {
        fx.ground.splat(Splat { x, z, radius, char, corruption, pattern, seed: seed % 100.0, width, ..default() });
    }
}

/// The column's height over the cast's clock: a low smoulder late in the charge, an overshooting
/// eruption, a roar.
fn height_at(c: &CastCtx, l: &Look) -> f32 {
    let t = c.age;
    let tc = c.durations.charge;
    let hm = 4.4 * l.height * l.size;
    if t < tc {
        return 0.45 * l.size * smooth(0.45, 1.0, t);
    }
    let r = t - tc;
    hm * (1.0 - (-r * 7.0).exp()) * (1.0 + 0.18 * (-r * 2.5).exp() * (r * 8.0).sin())
}

impl Spell for Kit {
    type Cast = Cast;

    fn phase(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, phase: CastPhase) {
        let l = Look::read(s);
        self.retint(fx, &l);
        match phase {
            CastPhase::Charge => {
                let mut busy = self.busy.lock().unwrap();
                d.slot = busy.iter().position(|b| !b);
                let Some(slot) = d.slot else { return };
                busy[slot] = true;
                drop(busy);
                d.base = Vec3::new(c.to.x, 0.0, c.to.z);
                d.em = Some(self.emitters.clone());
                fx.volumes.get_mut(self.masses[slot]).visible = false;
                d.light = fx.lights.acquire();
                if let Some(li) = d.light.and_then(|i| fx.lights.get_mut(i)) {
                    li.pos = d.base;
                    li.end = Some(d.base + Vec3::Y * 0.2);
                    li.range = 8.0 * l.size;
                    li.intensity = 0.0;
                    li.shadows = true;
                    li.color = l.rim;
                }
                d.vortex = Some(fx.pool.add_force(Force::Vortex { pos: d.base, axis: Vec3::Y, radius: 0.6 * l.size, circulation: 0.0, lift: 0.0, inflow: 0.0, height: 5.0 }));
                d.attract = Some(fx.pool.add_force(Force::Attract { pos: d.base, strength: 0.0, softening: 0.5, swallow: 0.35, reach: 4.5 * l.size }));
                d.sigil = fx.sigils.acquire(SigilStyle::Void);
                if let Some(sg) = d.sigil.and_then(|i| fx.sigils.get_mut(i)) {
                    sg.pos = Vec3::new(d.base.x, 0.03, d.base.z);
                    sg.normal = Vec3::Y;
                    sg.radius = 1.9 * l.size;
                    sg.seed = (c.seed % 997) as f32;
                    sg.color = l.rim;
                    sg.intensity = 0.0;
                    sg.reveal = 0.0;
                }
                d.hit_t = 0.1;
                d.ring = false;
                d.flick = 0.0;
            }
            CastPhase::Release => {
                let (Some(_), Some(mut em)) = (d.slot, d.em.take()) else { return };
                let b = d.base;
                fx.shake += 0.3;
                punch(fx, 1.2, 0.08);
                fx.shocks.spawn(Shock { pos: b, radius0: 0.3, radius1: 4.5 * l.size, duration: 0.5, thickness: 0.7, distortion: 0.05, intensity: 0.0, ground: true, ..default() });
                em.cinder.pos = Vec3::new(b.x, 0.4, b.z);
                em.cinder.vel = Vec3::new(0.0, 3.5, 0.0);
                fx.pool.burst(&em.cinder, 90.0 * l.embers);
                em.ember.pos = Vec3::new(b.x, 0.5, b.z);
                em.ember.vel = Vec3::new(0.0, 2.6, 0.0);
                em.ember.radius = 0.6 * l.size;
                fx.pool.burst(&em.ember, 260.0 * l.embers);
                em.lick.pos = Vec3::new(b.x, 0.5, b.z);
                em.lick.vel = Vec3::new(0.0, 3.5, 0.0);
                em.lick.radius = 0.5 * l.size;
                em.lick.size_scale = l.size;
                fx.pool.burst(&em.lick, 60.0);
                Self::splat(fx, b.x, b.z, 2.2 * l.size, 0.6, 1.4 * l.corruption, Pattern::Radial, c.seed as f32, 0.0);
                fx.impacts.add(ImpactKind::Corruption, Vec3::new(b.x, 0.4, b.z), 2.4 * l.size, 1.0, 8.0, Some(l.rim));
                d.em = Some(em);
            }
            CastPhase::Done => {
                if let Some(slot) = d.slot.take() {
                    fx.volumes.get_mut(self.masses[slot]).visible = false;
                    self.busy.lock().unwrap()[slot] = false;
                }
                if let Some(i) = d.light.take() {
                    fx.lights.release(i);
                }
                if let Some(i) = d.vortex.take() {
                    fx.pool.remove_force(i);
                }
                if let Some(i) = d.attract.take() {
                    fx.pool.remove_force(i);
                }
                if let Some(i) = d.sigil.take() {
                    fx.sigils.release(i);
                }
            }
            _ => {}
        }
    }

    fn update(&self, s: &toml::Table, fx: &mut Fx, c: &mut CastCtx, d: &mut Cast, dt: f32) {
        let Some(slot) = d.slot else { return };
        let Some(mut em) = d.em.take() else { return };
        let l = Look::read(s);
        let b = d.base;
        let t = c.age;
        let tc = c.durations.charge;
        let ti = c.durations.impact;
        let r = 0.8 * l.size;
        let rel = t - tc;
        let tl = t - tc - ti;
        let die = smooth(0.0, 1.5, tl);
        let on = 1.0 - die;
        let h = height_at(c, &l) * (1.0 - 0.55 * die);
        d.flick = 0.85 + 0.15 * (t * 31.0 + (t * 13.0).sin() * 2.0).sin() * (t * 7.3).sin();

        // The flame mass.
        {
            let hh = h.max(0.06);
            let v = fx.volumes.get_mut(self.masses[slot]);
            v.visible = hh > 0.05 && die < 1.0;
            if v.visible {
                let ra = r * 1.6;
                let hy = ((1.3 * hh + ra) * 0.5).max(ra);
                v.position = Vec3::new(b.x, 1.3 * hh - hy, b.z);
                v.scale = Vec3::new(ra, hy, ra);
                v.params[0] = Vec4::new(r, hh, t, (c.seed % 83) as f32 * 0.41);
                v.params[1] = Vec4::new(4.0 * l.intensity * d.flick, 1.3 * l.swirl, die, l.absorb);
                v.params[2] = Vec4::new(b.x, 0.0, b.z, 0.0);
                v.params[3] = vec(l.rim);
                v.params[4] = vec(l.core);
            }
        }

        if let Some(sg) = d.sigil.and_then(|i| fx.sigils.get_mut(i)) {
            sg.reveal = smooth(0.0, 0.85, t);
            sg.intensity = 1.6 * smooth(0.0, 0.3, t) * (1.0 - smooth(0.2, 1.6, tl));
            sg.rotation += dt * 0.35;
        }
        if let Some(li) = d.light.and_then(|i| fx.lights.get_mut(i)) {
            li.pos = Vec3::new(b.x, 0.25, b.z);
            li.end = Some(Vec3::new(b.x, 0.25 + (h * 0.55).max(0.2), b.z));
            li.color = l.rim;
            li.intensity = if t < tc { 4.0 * smooth(0.4, 1.0, t) } else { 16.0 * l.intensity * smooth(0.0, 0.12, rel) * on } * d.flick;
        }
        let k = smooth(0.0, 0.3, rel);
        if let Some(i) = d.vortex {
            fx.pool.set_force(i, Force::Vortex { pos: b, axis: Vec3::Y, radius: 0.6 * l.size, circulation: 7.0 * l.swirl * on * k, lift: 3.5 * on * k, inflow: 1.4 * on, height: h + 1.0 });
        }
        if let Some(i) = d.attract {
            fx.pool.set_force(i, Force::Attract { pos: Vec3::new(b.x, 0.9, b.z), strength: 4.0 * on * smooth(0.3, 1.0, t), softening: 0.5, swallow: 0.35, reach: 4.5 * l.size });
        }

        if t < tc {
            // Anticipation: motes converge, the ground smoulders, corruption creeps in.
            let k = smooth(0.15, 1.0, t / tc);
            em.mote_in.pos = Vec3::new(b.x, 0.5, b.z);
            em.mote_in.radius = 2.6 * l.size;
            fx.pool.rate(&mut em.mote_in, 700.0 * k, dt);
            em.ground.pos = Vec3::new(b.x, 0.05, b.z);
            em.ground.radius = 0.9 * l.size;
            em.ground.vel = Vec3::new(0.0, 0.8, 0.0);
            em.ground.size_scale = 0.6 * l.size;
            fx.pool.rate(&mut em.ground, 40.0 * k, dt);
            if !d.ring && t > 0.25 {
                d.ring = true;
                Self::splat(fx, b.x, b.z, 1.9 * l.size, 0.0, 0.9 * l.corruption, Pattern::Ring, (c.seed + 7) as f32, 0.3);
            }
            d.em = Some(em);
            return;
        }

        // The burn: licks and corona tear off the column, embers spiral up, ash rises.
        let burn = on * smooth(0.0, 0.1, rel);
        if burn > 0.01 {
            let y = h * (0.6 + 0.4 * fx.rand());
            let w = (1.0 - y / h.max(0.1)).max(0.15);
            em.lick.pos = Vec3::new(b.x, y, b.z);
            em.lick.radius = r * (0.3 + 0.4 * w);
            em.lick.vel = Vec3::new(0.0, 2.4, 0.0);
            em.lick.size_scale = l.size;
            fx.pool.rate(&mut em.lick, 40.0 * burn, dt);
            em.corona.pos = Vec3::new(b.x, h * (0.75 + 0.3 * fx.rand()), b.z);
            em.corona.radius = 0.35 * r;
            em.corona.vel = Vec3::new(0.0, 2.2, 0.0);
            em.corona.size_scale = 0.7 * l.size;
            fx.pool.rate(&mut em.corona, 30.0 * burn * l.intensity, dt);
            em.ember.pos = Vec3::new(b.x, 0.3 + fx.rand() * h * 0.5, b.z);
            em.ember.radius = 0.7 * r;
            em.ember.vel = Vec3::new(0.0, 1.4, 0.0);
            fx.pool.rate(&mut em.ember, 150.0 * l.embers * burn, dt);
            em.ash.pos = Vec3::new(b.x, h * 0.75, b.z);
            em.ash.vel = Vec3::new(0.0, 1.6, 0.0);
            fx.pool.rate(&mut em.ash, 30.0 * l.smoke * burn, dt);
        }
        if tl > 0.0 {
            // Aftermath: low black flames on the scar, smoke, the last embers.
            let k = 1.0 - smooth(0.3, 2.0, tl);
            em.ground.pos = Vec3::new(b.x, 0.05, b.z);
            em.ground.radius = l.size;
            em.ground.vel = Vec3::new(0.0, 0.9, 0.0);
            em.ground.size_scale = 0.7 * l.size;
            fx.pool.rate(&mut em.ground, 55.0 * k, dt);
            em.ember.pos = Vec3::new(b.x, 0.2, b.z);
            em.ember.radius = 0.9 * r;
            em.ember.vel = Vec3::new(0.0, 0.8, 0.0);
            fx.pool.rate(&mut em.ember, 80.0 * l.embers * k, dt);
            em.smoke.pos = Vec3::new(b.x, (h * 0.8).max(0.6), b.z);
            em.smoke.vel = Vec3::new(0.0, 1.1, 0.0);
            em.smoke.size_scale = 0.35 * l.size;
            fx.pool.rate(&mut em.smoke, 4.0 * l.smoke * (1.0 - smooth(0.4, 1.6, tl)), dt);
        }

        // The target burns: corrupts and chars as the flame flares.
        d.hit_t -= dt;
        if d.hit_t <= 0.0 && burn > 0.2 {
            d.hit_t = 0.3;
            if let Some(target) = c.target.and_then(|i| fx.targets.get(i)).copied()
                && (target.pos.x - b.x).hypot(target.pos.z - b.z) < 1.6 * l.size
            {
                fx.mark(target.entity, |st| {
                    st.corrupt = st.corrupt.max(1.0);
                    st.burn = st.burn.max(0.3);
                });
            }
            let (ox, oz) = (fx.rand() - 0.5, fx.rand() - 0.5);
            Self::splat(fx, b.x + ox * 1.6 * r, b.z + oz * 1.6 * r, 0.9 * l.size, 0.35, 0.5 * l.corruption, Pattern::Noise, c.seed as f32 + t * 37.0, 0.0);
        }
        d.em = Some(em);
    }
}
