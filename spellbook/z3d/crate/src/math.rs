//! The reference's small maths (utils/math.js), as the spells use them.

use std::f32::consts::PI;

pub fn saturate(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn inv_lerp(a: f32, b: f32, v: f32) -> f32 {
    if b - a == 0.0 { 0.0 } else { (v - a) / (b - a) }
}

/// `v` from the range a..b to the range c..d, held at the ends.
pub fn remap(v: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    lerp(c, d, saturate(inv_lerp(a, b, v)))
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let span = if e1 - e0 == 0.0 { 1e-6 } else { e1 - e0 };
    let t = saturate((x - e0) / span);
    t * t * (3.0 - 2.0 * t)
}

/// `current` towards `target`, leaving `rate` of the gap after a second.
pub fn damp(current: f32, target: f32, rate: f32, dt: f32) -> f32 {
    lerp(target, current, rate.powf(dt))
}

pub fn hash11(n: f32) -> f32 {
    let s = (n * 127.1).sin() * 43_758.547;
    s - s.floor()
}

/// The reference's `Easing`.
pub mod ease {
    use super::PI;

    pub fn linear(t: f32) -> f32 {
        t
    }
    pub fn in_quad(t: f32) -> f32 {
        t * t
    }
    pub fn out_quad(t: f32) -> f32 {
        t * (2.0 - t)
    }
    pub fn in_out_quad(t: f32) -> f32 {
        if t < 0.5 { 2.0 * t * t } else { -1.0 + (4.0 - 2.0 * t) * t }
    }
    pub fn in_cubic(t: f32) -> f32 {
        t * t * t
    }
    pub fn out_cubic(t: f32) -> f32 {
        1.0 - (1.0 - t).powi(3)
    }
    pub fn in_out_cubic(t: f32) -> f32 {
        if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
    }
    pub fn out_quint(t: f32) -> f32 {
        1.0 - (1.0 - t).powi(5)
    }
    pub fn out_expo(t: f32) -> f32 {
        if t >= 1.0 { 1.0 } else { 1.0 - 2f32.powf(-10.0 * t) }
    }
    pub fn out_back(t: f32) -> f32 {
        let c1 = 1.70158;
        let c3 = c1 + 1.0;
        1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
    }
    pub fn out_elastic(t: f32) -> f32 {
        if t == 0.0 || t == 1.0 {
            return t;
        }
        let c4 = (2.0 * PI) / 3.0;
        2f32.powf(-10.0 * t) * ((t * 10.0 - 0.75) * c4).sin() + 1.0
    }
    pub fn pop(t: f32) -> f32 {
        (t.min(1.0) * PI).sin().max(0.0).powf(0.6)
    }
}

/// 0 at both ends, rising over `attack` and falling away after it.
pub fn envelope(t: f32, attack: f32) -> f32 {
    if t <= 0.0 || t >= 1.0 {
        0.0
    } else if t < attack {
        ease::out_cubic(t / attack)
    } else {
        ease::in_out_cubic(1.0 - (t - attack) / (1.0 - attack))
    }
}
