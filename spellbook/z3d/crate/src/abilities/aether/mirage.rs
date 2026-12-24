//! Mirage: a double of the caster runs the aimed line, drawn only by how it bends the scene, and
//! is lost as it slows: it never arrives (the reference's `MirageAbility`).

use z3d_engine::prelude::*;

use crate::materials::mirage_skin::{mirage_skin_shape, mirage_skin_uniforms};
use crate::math::ease;
use crate::runtime::{Ability, CastCtx, CastPhase, Fx, Registry, saturate};
use crate::settings::{Mirage as Settings, SpellbookSettings};
use crate::uniforms::Uniforms;
use crate::vfx::time_control::{GhostRig, RecorderParams, TimeRecorder, stand_in_mesh};

pub struct Mirage {
    /// The double: the stand-in figure wearing the mirage's skin (the reference clones its
    /// character; a cast here has no caster to copy).
    rig: GhostRig,
    /// The caster's track through the cast.
    recorder: TimeRecorder,
}

impl Mirage {
    /// Seconds since the double drew level with the target.
    fn since_arrival(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        match c.phase {
            CastPhase::Impact => c.impact_time,
            CastPhase::Fade => self.impact_duration(s, g) + c.fade_time,
            _ => 0.0,
        }
    }

    /// Metres of ground the double has covered: the cast's front while it runs, then the halt
    /// carries it exactly `halt_coast` metres further (its speed falls as (1 - x)², whose distance
    /// is 1 - (1 - x)³).
    fn travelled(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        if c.phase == CastPhase::Travel {
            return c.front;
        }
        let x = saturate(self.since_arrival(s, c, g) / s.halt_time.max(0.02));
        c.length + s.halt_coast * ease::out_cubic(x)
    }

    /// 0..1 of running speed: how visible the double is hangs off it.
    fn motion(&self, s: &Settings, c: &CastCtx, g: &SpellbookSettings) -> f32 {
        if c.phase == CastPhase::Travel {
            return 1.0;
        }
        let x = saturate(self.since_arrival(s, c, g) / s.halt_time.max(0.02));
        let remaining = 1.0 - x;
        remaining * remaining
    }

    /// Records the caster, places the double and gives its skin this frame's settings.
    fn sync(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        let g = fx.g;
        let now = c.age;
        let heading = c.direction.x.atan2(c.direction.z);

        // The track: where the caster stands and faces. (The reference replays its character's
        // pose from `pose_delay` seconds back; the figure here has one pose.)
        if dt > 0.0 {
            let p = RecorderParams { rate: s.rate, window: s.window };
            self.recorder.sample(now, &p, c.origin, Quat::from_rotation_y(heading));
            self.recorder.trim(now, &p);
        }

        // Where it is: on the line it was aimed down.
        let along = self.travelled(s, c, g);
        let place = (c.origin + c.direction * (s.figure_lead + along) + c.side * s.figure_side).with_y(0.0);
        self.rig.place(fx, place, heading);
        self.rig.set_scale(fx, s.figure_scale.max(0.05));

        // How much of it you get: at a dead stop there's nothing there at all.
        let motion = self.motion(s, c, g);
        let seen = s.stillness + (1.0 - s.stillness) * motion.powf(s.stop_power.max(0.05));

        let mut skin = mirage_skin_uniforms(s, g, seen);
        skin.ripple_scale = s.refract_ripple_scale * g.noise_frequency;
        skin.ripple_speed = s.refract_ripple_speed * g.noise_speed;
        skin.set(fx.shapes.get_mut(self.rig.shape()));

        // The light, such as it is, rides the double's chest.
        c.position = place.with_y(s.figure_scale * 1.35);
    }
}

impl Ability for Mirage {
    type Settings = Settings;

    fn new(fx: &mut Fx) -> Self {
        Mirage { rig: GhostRig::with_shape(fx, mirage_skin_shape(stand_in_mesh())), recorder: TimeRecorder::default() }
    }

    /// The halt: long enough to watch the double fail to arrive.
    fn impact_duration(&self, s: &Settings, g: &SpellbookSettings) -> f32 {
        (s.lifetime * g.lifetime).max(0.05)
    }

    fn fade_duration(&self, s: &Settings, _g: &SpellbookSettings) -> f32 {
        s.fade_time.max(0.05)
    }

    fn on_spawn(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx) {
        // A cast starts with an empty track.
        self.recorder.clear();
        self.rig.set_visible(fx, true);
        self.sync(s, c, fx, 0.0);
    }

    fn on_travel(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32) {
        self.sync(s, c, fx, dt);
        fx.rumble(s.rumble * fx.g.camera_shake, dt);
    }

    // No impact: the double doesn't arrive. It stops being visible while it's still moving, and
    // then stops.

    fn on_fade(&mut self, s: &Settings, c: &mut CastCtx, fx: &mut Fx, dt: f32, _t: f32) {
        self.sync(s, c, fx, dt);
        // The rumble dies on the curve the silhouette does.
        fx.rumble(s.rumble * self.motion(s, c, fx.g) * fx.g.camera_shake, dt);
    }

    fn on_destroy(&mut self, _s: &Settings, _c: &mut CastCtx, fx: &mut Fx) {
        self.rig.set_visible(fx, false);
        self.recorder.clear();
    }
}

pub fn register(r: &mut Registry) {
    r.add::<Mirage>("mirage");
}
