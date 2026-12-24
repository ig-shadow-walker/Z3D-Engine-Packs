// Mirage: a double of the caster runs the aimed line, drawn only by how it bends the scene, and
// is lost as it slows: it never arrives.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { mirageSkinShape, syncMirageSkin } from "../../materials/mirage_skin";
import { Easing, saturate } from "../../math";
import { settings } from "../../settings";
import { findCaster, GhostRig, recorderParams, standInGeometry, TimeRecorder } from "../../vfx/time_control";
import type { Shape } from "../../wesl";

const _place = new THREE.Vector3();
const _turn = new THREE.Quaternion();
const UP = new THREE.Vector3(0, 1, 0);

export default class Mirage extends Ability {
  private skin!: Shape;
  /** The double: a copy of the cast's caster when it was given one, else the stand-in figure. */
  private rig!: GhostRig;
  private recorder!: TimeRecorder;
  private readonly rec = recorderParams();

  createShaders(): void {
    this.skin = this.shape(mirageSkinShape(standInGeometry()));
    this.rig = new GhostRig(this, { shape: this.skin, renderOrder: 0 });
    this.recorder = new TimeRecorder();
  }

  /** The halt: long enough to watch the double fail to arrive. */
  get impactDuration(): number {
    return Math.max(0.05, settings.mirage.lifetime * settings.global.lifetime);
  }
  get fadeDuration(): number {
    return Math.max(0.05, settings.mirage.fadeTime);
  }
  get instanceCount(): number {
    return 0;
  }

  /** Seconds since the double drew level with the target. */
  private sinceArrival(): number {
    if (this.phase === AbilityPhase.IMPACT) return this.impactTime;
    if (this.phase === AbilityPhase.FADE) return this.impactDuration + this.fadeTime;
    return 0;
  }

  /** Metres of ground the double has covered: the cast's front while it runs, then the halt
   * carries it exactly `haltCoast` metres further (its speed falls as (1 - x)², whose distance
   * is 1 - (1 - x)³). */
  private travelled(): number {
    if (this.phase === AbilityPhase.TRAVEL) return this.front;
    const c = settings.mirage;
    const x = saturate(this.sinceArrival() / Math.max(0.02, c.haltTime));
    return this.length + c.haltCoast * Easing.outCubic(x);
  }

  /** 0..1 of running speed: how visible the double is hangs off it. */
  private motion(): number {
    if (this.phase === AbilityPhase.TRAVEL) return 1;
    const x = saturate(this.sinceArrival() / Math.max(0.02, settings.mirage.haltTime));
    const remaining = 1 - x;
    return remaining * remaining;
  }

  onSpawn(): void {
    // A cast starts with an empty track, of this cast's caster.
    const caster = findCaster(this);
    this.rig.setSource(caster);
    if (this.recorder.source !== caster) this.recorder.attach(caster);
    this.recorder.clear();
    this.rig.visible = true;
    this.sync(0);
  }

  /** Records the caster, poses and places the double and gives its skin this frame's settings. */
  private sync(dt: number): void {
    const c = settings.mirage;
    const g = settings.global;
    const now = this.age;
    const heading = Math.atan2(this.direction.x, this.direction.z);

    // The pose: a few frames behind the caster's, so the double reads as a body in motion.
    // Without a caster the track is where the cast stands and faces.
    if (dt > 0) {
      this.rec.rate = c.rate;
      this.rec.window = c.window;
      this.recorder.sample(now, this.rec, this.origin, _turn.setFromAxisAngle(UP, heading));
      this.recorder.trim(now, this.rec);
    }
    this.recorder.poseAt(Math.max(0, now - c.poseDelay), this.rig);

    // Where it is: on the line it was aimed down, not following the caster.
    const along = this.travelled();
    _place.copy(this.origin).addScaledVector(this.direction, c.figureLead + along).addScaledVector(this.side, c.figureSide);
    _place.y = 0;
    this.rig.place(_place, heading);
    this.rig.setScale(Math.max(0.05, c.figureScale));

    // How much of it you get: at a dead stop there's nothing there at all.
    const motion = this.motion();
    const seen = c.stillness + (1 - c.stillness) * Math.pow(motion, Math.max(0.05, c.stopPower));

    syncMirageSkin(this.skin, seen);
    this.skin.u.uRippleScale.value = c.refractRippleScale * g.noiseFrequency;
    this.skin.u.uRippleSpeed.value = c.refractRippleSpeed * g.noiseSpeed;

    // The light, such as it is, rides the double's chest.
    this.position.copy(_place);
    this.position.y = c.figureScale * 1.35;
  }

  onTravel(dt: number): void {
    this.sync(dt);
    this.ctx.shake.rumble(settings.mirage.rumble * settings.global.cameraShake, dt);
  }

  // No impact: the double doesn't arrive. It stops being visible while it's still moving, and
  // then stops.

  onFade(dt: number): void {
    this.sync(dt);
    // The rumble dies on the curve the silhouette does.
    this.ctx.shake.rumble(settings.mirage.rumble * this.motion() * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.rig.visible = false;
    this.recorder.clear();
  }
}
