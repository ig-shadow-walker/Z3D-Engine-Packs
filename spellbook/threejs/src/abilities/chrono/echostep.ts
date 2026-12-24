// Echo Step: the caster's own recorded motion, run down the line by three copies of them, each
// further behind the present and each fainter; their footfalls cut a rut in the floor. Every
// delay, stride and step is re-read from the settings each frame: the cast keeps one dice roll
// and the recorder's timestamps.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { clamp, Easing, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { findCaster, ghostLook, GhostRig, recorderParams, TimeRecorder } from "../../vfx/time_control";

/** The most echoes a cast draws. The `ghosts` setting clamps here. */
const MAX_GHOSTS = 4;

/** Events the rut carries. Each footfall posts one; past this the oldest are replaced, so the
 * floor forgets the far end of the line first. */
const TRACK_MARKS = 12;

const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _turn = new THREE.Quaternion();
const UP = new THREE.Vector3(0, 1, 0);
const _emit = {} as Emit;

export default class Echostep extends Ability {
  /** The caster's track through the cast. */
  private recorder!: TimeRecorder;
  /** The echoes: copies of the cast's caster when it was given one, else the stand-in figure. */
  private ghosts: GhostRig[] = [];
  /** The floor's memory of the run: a strip, as long as the cast. */
  private track!: GroundField;
  private readonly look = ghostLook();
  private readonly rec = recorderParams();
  private readonly ground = groundFieldParams();
  /** Which step slot each echo last printed. `-1`: it hasn't stepped yet. */
  private readonly stepIndex = new Int32Array(MAX_GHOSTS).fill(-1);
  /** Where each echo is along the line, 0..1. */
  private readonly ghostS = new Float32Array(MAX_GHOSTS);
  private seed = 0;
  /** Echoes drawn now. */
  private live = 0;
  /** The amber that comes off an echo. */
  private motes!: ParticleSystem;
  /** Floor dust kicked by a footfall: not added light, so it sits in front of the rut. */
  private dust!: ParticleSystem;
  private moteEmitter!: RateEmitter;

  createShaders(): void {
    // 150 samples is the most the track keeps; how finely it's written (`sampleRate`) and how
    // much is kept (`memory`) are settings.
    this.recorder = new TimeRecorder({ capacity: 150, bones: 96 });

    // Each echo has its own material: its own fade and its own erosion.
    for (let i = 0; i < MAX_GHOSTS; i++) {
      const ghost = new GhostRig(this, { renderOrder: 4 + i });
      ghost.visible = false;
      this.ghosts.push(ghost);
    }

    this.track = new GroundField(this.group, { mode: GroundMode.RUT, marks: TRACK_MARKS, additive: false, name: "echostep.track" });
    this.ground.centre = new THREE.Vector3();
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    this.motes = particles.get("echostep.motes", { capacity: 1600, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.5 });
    this.motes.uniforms.uDrag.value = 1.9;
    this.motes.uniforms.uEndSize.value = 0.18;
    this.motes.uniforms.uSizeIn.value = 0.09;
    this.motes.uniforms.uFadeIn.value = 0.12;
    this.motes.uniforms.uFadeOut.value = 0.45;

    this.dust = particles.get("echostep.dust", { capacity: 1200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 0.9 });
    this.dust.uniforms.uDrag.value = 2.4;
    this.dust.uniforms.uEndSize.value = 2.2;
    this.dust.uniforms.uSizeIn.value = 0.14;
    this.dust.uniforms.uFadeIn.value = 0.18;
    this.dust.uniforms.uFadeOut.value = 0.35;

    this.moteEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.live;
  }

  /** The echoes hold at the far end before they're let go. */
  get impactDuration(): number {
    return Math.max(0.05, settings.echostep.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.echostep.fadeTime);
  }

  /** A slow swell rather than a flicker: two beats an octave apart, so the period isn't plainly
   * one sine. */
  lightShimmer(): number {
    const c = settings.echostep;
    const t = this.age * c.lightPulseSpeed;
    return 1 - c.lightPulse * (0.5 - 0.5 * Math.cos(t) * Math.cos(t * 0.37));
  }

  /** How far behind the front echo `i` runs, in metres, before the catch-up. */
  private strideOf(i: number): number {
    const c = settings.echostep;
    return c.ghostStride * (i + 1) * Math.pow(c.strideGrowth, i);
  }

  /** Which instant echo `i` is replaying, on the recorder's own clock. */
  private instantOf(i: number, now: number): number {
    const c = settings.echostep;
    return now - c.ghostDelay * (i + 1) * Math.pow(c.delayGrowth, i);
  }

  /** Places, poses and dresses every echo. `dt` is 0 on a paused frame; `fade` is 1 while the
   * run holds, falling to 0 as it's let go; `catchUp` is how far the echoes have closed on the
   * far end. */
  private syncGhosts(dt: number, fade: number, catchUp: number): void {
    const c = settings.echostep;
    const g = settings.global;
    const now = frame.uTime.value;
    const count = clamp(Math.round(c.ghosts), 1, MAX_GHOSTS);
    this.live = 0;

    // The figure faces its own +z, so the cast's heading is the turn that takes +z onto
    // `direction`.
    const yaw = Math.atan2(this.direction.x, this.direction.z);

    // The recording. A frame that hasn't moved on far enough for the rate writes nothing, so the
    // track stops growing on a paused frame while the ghosts keep reading it. (Without a caster
    // the track is where the cast stands and faces.)
    this.rec.rate = c.sampleRate;
    this.rec.window = c.memory;
    this.recorder.sample(now, this.rec, this.origin, _turn.setFromAxisAngle(UP, yaw));
    this.recorder.trim(now, this.rec);

    const lead = this.u * this.length;
    const look = this.look;

    look.tint = c.colorGhost;
    look.deep = c.colorGhostDeep;
    look.rimColor = c.colorRim;
    look.bleach = c.bleach;
    look.facing = c.facing;
    look.rimPower = c.rimPower;
    look.bandScale = c.bandScale;
    look.bandSpeed = c.bandSpeed;
    look.erodeScale = c.erodeScale;
    look.edge = c.erodeEdge;
    look.edgeGlow = c.edgeGlow;

    for (let i = 0; i < MAX_GHOSTS; i++) {
      const ghost = this.ghosts[i];
      if (i >= count) {
        ghost.visible = false;
        continue;
      }

      // Where.
      const stride = this.strideOf(i) * (1 - catchUp);
      const s = saturate((lead - stride) / this.length);
      this.ghostS[i] = s;

      this.pointAt(s, _pos);
      // A weave on where along the line it is (not on the clock): the train slides along a
      // fixed serpentine instead of shimmying on the spot.
      const wob = Math.sin((s * c.weaveWaves + this.seed + i * 0.37) * Math.PI * 2);
      _pos.addScaledVector(this.side, wob * c.weave * (i + 1));
      _pos.y = c.ghostLift - c.ghostSink * i;

      // Older echoes are turned a little further off the line of travel, about the middle.
      ghost.place(_pos, yaw + c.ghostYaw * (i - (count - 1) * 0.5));
      ghost.setScale(Math.max(0.02, c.ghostScale * (1 - c.scaleDecay * i)));

      // When.
      const inTrack = this.recorder.poseAt(this.instantOf(i, now), ghost);

      // How it looks.
      const dim = Math.pow(c.opacityDecay, i);
      look.fade = saturate(c.ghostOpacity * dim * fade * g.opacity);
      look.rim = c.rim * dim;
      look.glow = c.bandGlow * dim;
      look.erode = saturate(c.erode + c.erodeStep * i + (1 - fade) * c.erodeOut);
      look.seed = this.seed + i * 3.7;
      ghost.sync(look);

      // An echo with no recording behind it waits, rather than standing as a duplicate.
      ghost.visible = inTrack && look.fade > 0.002;
      if (ghost.visible) this.live++;

      // The footfall: an event, so only on a real frame.
      if (dt > 0) this.footfall(i, s, now);
    }
  }

  /** Posts a contact force into the rut when echo `i` crosses a step boundary. The step pattern
   * has no units (`floor(s × steps + stagger)`), and the mark carries a fraction, a weight and a
   * timestamp. */
  private footfall(i: number, s: number, now: number): void {
    const c = settings.echostep;
    const steps = Math.max(1, Math.round(c.steps));
    const slot = Math.floor(s * steps + i * c.stepStagger);
    if (slot === this.stepIndex[i]) return;
    const first = this.stepIndex[i] < 0;
    this.stepIndex[i] = slot;
    if (first || s <= 0.0001) return;

    const weight = saturate(c.stepWeight * Math.pow(c.weightDecay, i));
    this.track.mark(0, s, now, weight);

    // And the dust it lifts.
    const g = settings.global;
    const count = Math.round(c.dustPerStep * weight * g.particleCount);
    if (count <= 0) return;

    this.pointAt(s, _pos);
    _pos.y = c.dustHeight;
    _emit.position = _pos;
    _emit.radius = c.dustSpread;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(-0.35).setY(1).normalize();
    _emit.speed = c.dustSpeed;
    _emit.speedVariance = 0.7;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.5;
    _emit.sizeVariance = 0.6;
    _emit.life = c.dustLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0.3;
    _emit.tint = null;
    _emit.time = now;
    this.dust.emit(count, _emit);
  }

  /** The rut, cut again from the settings every frame. */
  private syncTrack(fade: number): void {
    const c = settings.echostep;
    const g = settings.global;
    const p = this.ground;

    // The start of the track (a rut slides its own quad downrange by half its length).
    p.centre!.copy(this.origin);
    p.yaw = Math.atan2(this.direction.x, this.direction.z);
    p.height = c.trackHeight;
    p.length = this.length;
    // For a rut the radius only sets how wide the quad is: the track's own half-width is `width`.
    p.radius = c.trackWidth * c.trackCanvas;
    p.progress = this.phase === AbilityPhase.TRAVEL ? this.u : 1;
    p.fade = fade;
    p.seed = this.seed;

    p.edge = c.trackEdge;
    p.width = c.trackWidth;
    p.depth = c.trackDepth;
    p.lift = c.trackSpoil;
    p.thickness = c.trackSpoilWidth;
    p.sharp = c.trackSharp;
    p.detail = c.trackChatterDepth;
    p.cell = c.trackChatter;
    p.swirl = c.trackWander;
    p.raggedScale = c.trackWanderScale;
    p.seam = c.stepBlur;

    p.relief = c.trackRelief;
    p.normalStep = c.trackNormalStep;
    p.ambient = c.trackAmbient;
    p.wrap = c.trackWrap;
    p.specular = c.trackSpecular;
    p.gloss = c.trackGloss;
    p.parallax = c.trackParallax;

    p.emissive = c.trackEmissive * g.glow;
    p.opacity = c.trackOpacity * fade * g.opacity;
    p.depthFade = c.trackDepthFade;
    p.colorBase = c.colorTrack;
    p.colorEdge = c.colorTrackEdge;
    p.colorGlow = c.colorTrackGlow;
    p.colorDeep = c.colorTrackDeep;

    p.noiseStrength = g.turbulence;
    p.noiseFrequency = 1;
    p.noiseSpeed = 1;
    p.opacityScale = 1;

    this.track.update(p);
  }

  /** Amber shed by the echoes themselves. */
  private syncMotes(dt: number, fade: number): void {
    const c = settings.echostep;
    const g = settings.global;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = c.moteOpacity * g.opacity;
    this.motes.uniforms.uGlow.value = c.moteGlow * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;

    if (dt <= 0 || this.live <= 0) return;
    const total = Math.round(this.moteEmitter.tick(dt, c.moteRate * fade) * g.particleCount);
    if (total <= 0) return;

    const per = Math.max(1, Math.round(total / this.live));
    const now = frame.uTime.value;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.moteSpeed;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.7;
    _emit.life = c.moteLifetime;
    _emit.lifeVariance = 0.55;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = now;

    for (let i = 0; i < MAX_GHOSTS; i++) {
      if (!this.ghosts[i].visible) continue;
      this.pointAt(this.ghostS[i], _pos);
      _pos.y = c.moteHeight;
      _emit.position = _pos;
      _emit.radius = c.moteSpread;
      this.motes.emit(per, _emit);
    }
  }

  onSpawn(): void {
    // The echoes copy this cast's caster, and the track is of it.
    const caster = findCaster(this);
    for (const ghost of this.ghosts) ghost.setSource(caster);
    if (this.recorder.source !== caster) this.recorder.attach(caster);
    this.recorder.clear();
    this.track.clearMarks();
    this.moteEmitter.reset();
    this.stepIndex.fill(-1);
    this.live = 0;

    // The one thing the cast keeps.
    this.seed = rand() * 10;

    this.syncGhosts(0, 1, 0);
    this.syncTrack(1);
    this.syncMotes(0, 1);

    const c = settings.echostep;
    this.lightBoost = c.lightIntensity * 0.4 * settings.global.explosionIntensity;
  }

  onTravel(dt: number): void {
    this.syncGhosts(dt, 1, 0);
    this.syncTrack(1);
    this.syncMotes(dt, 1);

    // The light rides the newest echo's chest, not the floor under the front.
    this.pointAt(this.ghostS[0], this.position);
    this.position.y = settings.echostep.lightHeight;
  }

  onImpact(): void {
    const c = settings.echostep;
    const g = settings.global;

    this.pointAt(1, _pos);
    _pos.y = c.arrivalHeight;

    // A thin pressure shell, not a detonation: it only says where the run ended.
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.arrivalSize * 0.25,
      endRadius: c.arrivalSize * g.explosionIntensity,
      life: 0.75,
      intensity: c.arrivalIntensity,
      opacity: 0.55,
      fresnel: 2.2,
      displace: 0.25,
      squash: 0.85,
      colorA: getColor(c.colorArrivalA),
      colorB: getColor(c.colorArrivalB),
      colorC: getColor(c.colorArrivalC),
    });

    this.ctx.shake.add(c.arrivalShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.arrivalFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.8 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.echostep;
    // `t` is 0..1 while the echoes hold at the far end, then 1..2 as they go.
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));

    // The catch-up: once the run is over the echoes close on the arrival point.
    const closing = Math.pow(saturate(t * 0.5), Math.max(0.05, c.catchCurve));
    const catchUp = saturate(c.catchUp * closing);

    this.syncGhosts(dt, fade, catchUp);
    this.syncTrack(fade);
    this.syncMotes(dt, fade * 0.55);

    this.pointAt(this.ghostS[0], this.position);
    this.position.y = c.lightHeight;
  }

  onDestroy(): void {
    // A pooled instance comes back empty: a second cast mustn't draw a track it never walked.
    for (const ghost of this.ghosts) ghost.visible = false;
    this.track.clearMarks();
    this.recorder.clear();
    this.stepIndex.fill(-1);
    this.live = 0;
  }

  dispose(): void {
    for (const ghost of this.ghosts) ghost.dispose();
    this.ghosts.length = 0;
    this.track.dispose();
    this.recorder.detach();
    super.dispose();
  }
}
