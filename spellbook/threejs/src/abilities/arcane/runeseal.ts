// Runic Seal: a seal inscribed on the floor, which then goes off.
//
// Every mark is the RUNE mode of the GroundField: rings of glyphs, a chord armature, a tick
// collar and a central sigil, all inked on one clock. Four beats, all on the cast's own age:
// inscribe (a scribe line of motes runs out and the seal writes itself), ignite (a front crosses
// the seal from the middle out, shedding embers), discharge (a column of light stands up out of
// the writing and a flattened pressure shell runs across the floor, with a burst, a shockwave and
// a scorch) and burn out (the strokes char and the seal fades, leaving the scorch).
// A cast keeps only a seed, a roll for the armature's bearing and the beats already fired;
// every size is read from the settings each frame.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { Shell, ShellMode, type ShellState } from "../../vfx/shell";
import { Tube, TubePath, type TubeState } from "../../vfx/tube";

const TAU = Math.PI * 2;

/** How many points one frame's embers are split between, so the ignition front is sampled
 * round its circle rather than from one spot. */
const EMBER_ARCS = 5;

const _seal = groundFieldParams();
const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _hit = new THREE.Vector3();

export default class Runeseal extends Ability {
  /** The seal: shaded rather than added, so the incision can be darker than the floor. */
  private field!: GroundField;
  /** The discharge column. */
  private column!: Tube;
  /** The ring: a pressure shell squashed flat, so its rim runs across the floor. */
  private wave!: Shell;

  /** Decorrelates the glyph choice. */
  private seed = 0;
  /** 0..1, turned into the armature's starting bearing every frame. */
  private armRoll = 0;
  /** Beats already fired: one-way. */
  private ignited = false;
  private discharged = false;
  /** Seconds since the discharge went off. */
  private dischargeAge = 0;
  /** Metres of scribe travel already paid out in motes. */
  private scribeDistance = 0;
  private live = 1;

  private readonly centre = new THREE.Vector3();
  private tube!: TubeState & { origin: THREE.Vector3; target: THREE.Vector3; side: THREE.Vector3 };
  private shell!: ShellState & { origin: THREE.Vector3; axis: THREE.Vector3; side: THREE.Vector3 };

  private embers!: ParticleSystem;
  private motes!: ParticleSystem;
  private smoke!: ParticleSystem;
  private emberEmitter!: RateEmitter;
  private moteEmitter!: RateEmitter;
  private smokeEmitter!: RateEmitter;

  createShaders(): void {
    this.field = new GroundField(this.group, { mode: GroundMode.RUNE, additive: false, name: "RunicSeal" });
    this.field.setVisible(false);

    this.column = new Tube({ path: TubePath.STRAIGHT, prefix: "column", nodes: 72, sides: 26, renderOrder: 12 });
    this.group.add(this.column.group);
    this.shapes.push(...this.column.shapes);

    this.wave = new Shell({ mode: ShellMode.PRESSURE, prefix: "wave", nodes: 40, sides: 48, renderOrder: 13 });
    this.group.add(this.wave.group);
    this.shapes.push(...this.wave.shapes);

    this.tube = { origin: new THREE.Vector3(), target: new THREE.Vector3(), side: new THREE.Vector3(), progress: 1, fade: 0, widthFade: 1, seed: 0, time: 0 };
    this.shell = { origin: new THREE.Vector3(), axis: new THREE.Vector3(0, 1, 0), side: new THREE.Vector3(1, 0, 0), span: 1, t: 0, fade: 0, seed: 0 };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Velocity-stretched, so a rising ember reads as a streak of burning ink.
    this.embers = particles.get("runeseal.embers", { capacity: 3200, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.3 });
    this.embers.uniforms.uDrag.value = 1.1;
    this.embers.uniforms.uEndSize.value = 0.2;
    this.embers.uniforms.uSizeIn.value = 0.04;
    this.embers.uniforms.uFadeIn.value = 0.05;
    this.embers.uniforms.uFadeOut.value = 0.5;

    // The ink itself lifting off the writing, and the scribe line on the way out.
    this.motes = particles.get("runeseal.motes", { capacity: 2400, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.45 });
    this.motes.uniforms.uDrag.value = 1.5;
    this.motes.uniforms.uEndSize.value = 0.18;
    this.motes.uniforms.uSizeIn.value = 0.07;
    this.motes.uniforms.uFadeIn.value = 0.1;
    this.motes.uniforms.uFadeOut.value = 0.42;

    // Char smoke: not added, so it hides the writing it comes off.
    this.smoke = particles.get("runeseal.smoke", { capacity: 1800, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.smoke.uniforms.uDrag.value = 1.9;
    this.smoke.uniforms.uEndSize.value = 3.2;
    this.smoke.uniforms.uSizeIn.value = 0.14;
    this.smoke.uniforms.uFadeIn.value = 0.2;
    this.smoke.uniforms.uFadeOut.value = 0.3;

    this.emberEmitter = new RateEmitter();
    this.moteEmitter = new RateEmitter();
    this.smokeEmitter = new RateEmitter();
  }

  /** A beat's length in seconds, under the global lifetime. */
  private span(seconds: number): number {
    return Math.max(0.01, seconds * settings.global.lifetime);
  }

  /** The impact phase holds all four beats. */
  get impactDuration(): number {
    const c = settings.runeseal;
    return this.span(c.inscribeTime) + this.span(c.igniteTime) + this.span(c.dischargeTime) + this.span(c.holdTime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.runeseal.fadeTime);
  }

  get instanceCount(): number {
    return this.live;
  }

  /** Burning ink breathes rather than flickers. */
  lightShimmer(): number {
    const c = settings.runeseal;
    return 1 - saturate(c.lightPulse) * 0.5 * (1 - Math.cos(this.age * c.lightPulseSpeed));
  }

  private get radius(): number {
    return Math.max(0.2, settings.runeseal.zoneRadius);
  }

  /** The far end of the aimed line, on the floor. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** Where the scribe line leaves the caster. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.runeseal;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** A point on the scribe line at `s` along it, 0..1: it drops from the hand to just above the
   * floor at the seal. */
  private scribePoint(s: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.runeseal;
    const t = saturate(s);
    out
      .copy(this.origin)
      .addScaledVector(this.direction, lerp(c.handForward, this.length, t))
      .addScaledVector(this.side, c.handSide * (1 - t));
    out.y = lerp(c.handHeight, c.scribeLift, t);
    return out;
  }

  private inscribeAmount(): number {
    return saturate(this.age / this.span(settings.runeseal.inscribeTime));
  }

  private igniteAmount(): number {
    const c = settings.runeseal;
    return saturate((this.age - this.span(c.inscribeTime)) / this.span(c.igniteTime));
  }

  private dischargeAmount(): number {
    return saturate(this.dischargeAge / this.span(settings.runeseal.dischargeTime));
  }

  onSpawn(): void {
    this.emberEmitter.reset();
    this.moteEmitter.reset();
    this.smokeEmitter.reset();

    this.ignited = false;
    this.discharged = false;
    this.dischargeAge = 0;
    this.scribeDistance = 0;

    this.seed = rand() * 100;
    this.armRoll = rand();

    this.field.setVisible(true);
    this.sync(1, 0);
    this.castFx();
  }

  /** Pushes the settings and the cast's state into the seal, the column, the ring and the
   * particle systems. `fade`: 1 while the seal stands; `scorch`: 0..1 how far it has charred. */
  private sync(fade: number, scorch: number): void {
    const c = settings.runeseal;
    const g = settings.global;

    this.centrePoint(this.centre);
    const radius = this.radius;

    const s = _seal;
    s.centre = this.centre;
    s.yaw = Math.atan2(this.direction.x, this.direction.z);
    s.height = c.sealHeight;
    s.radius = radius;

    s.grow = 1;
    s.recede = 0;
    s.inscribe = this.inscribeAmount();
    s.ignite = this.igniteAmount();
    s.scorch = scorch;
    s.fade = fade;
    s.seed = this.seed;

    s.edge = c.sealEdge;
    s.ragged = c.sealRagged;
    s.raggedScale = c.sealRaggedScale;
    s.warp = c.sealWarp;

    s.relief = c.relief;
    s.ambient = c.ambient;
    s.wrap = c.wrap;
    s.specular = c.specular;
    s.gloss = c.gloss;

    // In RUNE, depth is how far the nib cuts and thickness the bevel on its walls.
    s.depth = c.incision;
    s.thickness = c.incisionWidth;

    s.rings = c.rings;
    s.ringInner = c.ringInner;
    s.glyphSize = c.glyphSize;
    s.glyphStroke = c.glyphStroke;
    s.glyphGap = c.glyphGap;
    s.spin = c.spin;
    s.spinFalloff = c.spinFalloff;
    s.rule = c.rule;

    s.armStart = c.armStart;
    s.armRadius = c.armRadius;
    s.armSides = c.armSides;
    s.armTangent = c.armTangent;
    s.armStroke = c.armStroke;
    s.armPhase = c.armPhase + this.armRoll * TAU;
    s.armSpin = c.armSpin;

    s.tickCount = c.tickCount;
    s.tickRadius = c.tickRadius;
    s.tickLength = c.tickLength;
    s.tickStroke = c.tickStroke;
    s.tickMajor = c.tickMajor;
    s.tickMajorLen = c.tickMajorLen;

    s.sigilStart = c.sigilStart;
    s.sigilRadius = c.sigilRadius;
    s.sigilSize = c.sigilSize;
    s.sigilArms = c.sigilArms;
    s.sigilStroke = c.sigilStroke;
    s.sigilRing = c.sigilRing;
    s.sigilSpin = c.sigilSpin;

    s.additive = false;
    s.emissive = c.sealEmissive * g.shaderIntensity;
    s.opacity = c.sealOpacity;
    s.depthFade = c.sealDepthFade;
    s.colorBase = c.colorInk;
    s.colorEdge = c.colorRule;
    s.colorGlow = c.colorFire;
    s.colorDeep = c.colorChar;

    s.noiseStrength = g.noiseStrength;
    s.noiseFrequency = g.noiseFrequency;
    s.noiseSpeed = g.noiseSpeed;
    s.opacityScale = g.opacity;

    this.field.update(s);

    // The column thins out rather than dims: it narrows to a thread and lets go.
    const dis = this.dischargeAmount();
    const rise = Easing.outCubic(saturate(this.dischargeAge / Math.max(0.01, c.columnRise)));
    const collapse = 1 - Math.pow(dis, Math.max(0.2, c.columnCollapse));

    const t = this.tube;
    t.origin.copy(this.centre);
    t.origin.y = c.sealHeight;
    t.target.copy(this.centre);
    t.target.y = c.sealHeight + Math.max(0.05, c.columnHeight) * rise;
    t.side.copy(this.side);
    t.progress = 1;
    t.fade = this.discharged ? fade * collapse : 0;
    t.widthFade = 1 - Math.pow(dis, 1.6) * 0.85;
    t.seed = this.seed;
    t.time = this.dischargeAge;
    this.column.sync(c, t, g);
    this.column.visible = t.fade! > 0.002;

    const w = this.shell;
    w.origin.copy(this.centre);
    w.origin.y = c.sealHeight;
    w.axis.set(0, 1, 0);
    w.side.copy(this.side);
    w.span = radius * 2;
    w.t = dis;
    w.fade = this.discharged ? fade : 0;
    w.seed = this.seed;
    this.wave.sync(c, w, g);
    this.wave.visible = w.fade > 0.002 && dis < 0.999;

    this.live = 1 + (this.column.visible ? 3 : 0) + (this.wave.visible ? 1 : 0);

    this.embers.setGradient(getColor(c.colorEmberA), getColor(c.colorEmberB), getColor(c.colorEmberC), getColor(c.colorEmberD));
    // Upward gravity: burning ink lifts off the floor.
    this.embers.uniforms.uGravity.value.set(0, c.emberRise, 0);
    this.embers.uniforms.uSizeScale.value = c.emberSize * g.particleSize * 7;
    this.embers.uniforms.uLifeScale.value = c.emberLifetime * 0.5 * g.particleLifetime;
    this.embers.uniforms.uSpeedScale.value = g.particleSpeed;
    this.embers.uniforms.uOpacity.value = g.opacity;
    this.embers.uniforms.uGlow.value = 1.2 * g.glow;
    this.embers.uniforms.uStretch.value = c.emberStretch;
    this.embers.uniforms.uTurbulence.value = 0.3 * g.turbulence;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = 0.95 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = 0.4 * g.turbulence;
  }

  /** A small flare of motes at the hand as the scribe line leaves it. */
  private castFx(): void {
    const c = settings.runeseal;
    const g = settings.global;

    this.handPoint(_pos);
    _emit.position = _pos;
    _emit.radius = 0.14;
    _emit.direction = _dir.copy(this.direction);
    _emit.speed = c.moteSpeed * 3.5;
    _emit.speedVariance = 0.7;
    _emit.spread = 0.55;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.12;
    _emit.sizeVariance = 0.6;
    _emit.life = c.moteLifetime * 0.7;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.motes.emit(Math.round(26 * g.particleCount), _emit);

    this.lightBoost = c.lightIntensity * 0.35 * g.explosionIntensity;
  }

  /** Motes paid out per metre of scribe travel, so the line has the same density at any range. */
  private scribeFx(): void {
    const c = settings.runeseal;
    const step = 1 / Math.max(0.05, c.scribeRate);
    const time = frame.uTime.value;

    while (this.front - this.scribeDistance >= step) {
      this.scribeDistance += step;
      const s = saturate(this.scribeDistance / this.length);
      this.scribePoint(s, _pos);

      _emit.position = _pos;
      _emit.radius = 0.1;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.6;
      _emit.spread = 0.8;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.07;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime * 0.55;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(2, _emit);
    }
  }

  /** Everything the standing seal sheds. `scale`: thinned as it burns down; `ignite`: where the
   * ignition front is. */
  private sealFx(dt: number, scale: number, ignite: number): void {
    const c = settings.runeseal;
    const g = settings.global;
    const time = frame.uTime.value;
    const radius = this.radius;
    const centre = this.centre;

    // Embers off the ignition front: an annulus at ignite x radius, held a little inside the
    // rim, opening out to cover the seal once the front has crossed.
    const rate = this.discharged ? c.emberDischargeRate : c.emberRate;
    let emberCount = Math.round(this.emberEmitter.tick(dt, rate * scale * ignite) * g.particleCount);
    if (emberCount > 0) {
      _emit.speed = c.emberSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.75;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.13;
      _emit.sizeVariance = 0.7;
      _emit.life = c.emberLifetime;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;

      const inset = 1 - saturate(c.emberInset);
      const band = lerp(0.14, 0.9, ignite) * radius;
      const front = ignite * radius * inset;

      const per = Math.ceil(emberCount / Math.min(emberCount, EMBER_ARCS));
      while (emberCount > 0) {
        const a = rand() * TAU;
        const r = Math.max(0, front + randRange(-band, band) * 0.5);
        _pos.set(centre.x + Math.cos(a) * r, 0.04, centre.z + Math.sin(a) * r);
        _emit.position = _pos;
        _emit.radius = radius * 0.06 + 0.05;
        // Up and slightly outward, along the bevel of the cut.
        _emit.direction = _dir.set(Math.cos(a) * 0.3, 1, Math.sin(a) * 0.3).normalize();
        this.embers.emit(Math.min(per, emberCount), _emit);
        emberCount -= per;
      }
    }

    // Gold motes hanging over the writing.
    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      const a = rand() * TAU;
      const r = radius * Math.sqrt(rand());
      _pos.set(centre.x + Math.cos(a) * r, randRange(0.05, 0.4), centre.z + Math.sin(a) * r);
      _emit.position = _pos;
      _emit.radius = radius * 0.12;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.06;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(moteCount, _emit);
    }

    // Char smoke, once there is char to make it.
    const smokeCount = Math.round(this.smokeEmitter.tick(dt, c.smokeRate * scale * ignite) * g.particleCount);
    if (smokeCount > 0) {
      const a = rand() * TAU;
      const r = radius * Math.sqrt(rand());
      _pos.set(centre.x + Math.cos(a) * r, 0.12, centre.z + Math.sin(a) * r);
      _emit.position = _pos;
      _emit.radius = radius * 0.2;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.smokeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.9;
      _emit.size = 0.9;
      _emit.sizeVariance = 0.5;
      _emit.life = c.smokeLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.35;
      _emit.time = time;
      this.smoke.emit(smokeCount, _emit);
    }
  }

  /** The two one-shots, tested against the beat lengths every frame. Both are one-way. */
  private checkBeats(): void {
    const c = settings.runeseal;
    if (!this.ignited && this.age >= this.span(c.inscribeTime)) {
      this.ignited = true;
      this.igniteFx();
    }
    if (!this.discharged && this.age >= this.span(c.inscribeTime) + this.span(c.igniteTime)) {
      this.discharged = true;
      this.dischargeAge = 0;
      this.dischargeFx();
    }
  }

  /** The seal catches: quiet, the loud part is two beats away. */
  private igniteFx(): void {
    const c = settings.runeseal;
    const g = settings.global;
    this.ctx.flash.trigger(getColor(c.colorIgniteFlash), c.igniteFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.6 * g.explosionIntensity;
  }

  /** The seal goes off: the burst, the shockwave, the burn and the embers. */
  private dischargeFx(): void {
    const c = settings.runeseal;
    const g = settings.global;
    const time = frame.uTime.value;
    const radius = this.radius;

    this.centrePoint(_hit);

    // The shell of hot air over the writing.
    _pos.copy(_hit).setY(c.sealHeight + 0.2);
    this.ctx.bursts.spawn(BurstMode.FIRE, _pos, {
      radius: c.burstSize * 0.2,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.6,
      intensity: c.burstIntensity,
      opacity: 0.75,
      fresnel: 1.5,
      displace: 0.5,
      squash: 0.7,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring that snaps out across the floor under the pressure shell.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _hit, {
      radius: radius * 2.1 * g.explosionIntensity,
      life: 0.65,
      width: 0.05,
      intensity: 1.0,
      colorA: getColor(c.colorBurstB),
      colorB: getColor(c.colorBurstC),
    });

    // The burn the seal stands in, which outlives the cast.
    this.ctx.decals.spawn(DecalType.SCORCH, _hit, {
      radius: c.scorchRadius,
      life: c.scorchLife,
      intensity: c.scorchIntensity,
      colorA: getColor(c.colorScorch),
      colorB: getColor(c.colorSoot),
      height: 0.012,
    });

    // Embers blown up out of every stroke at once.
    _emit.position = _hit;
    _emit.radius = radius * 0.75;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.emberSpeed * 2.4;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.5;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.18;
    _emit.sizeVariance = 0.8;
    _emit.life = c.emberLifetime * 1.6;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.embers.emit(Math.round(c.burstEmbers * g.particleCount), _emit);

    _emit.radius = radius * 0.55;
    _emit.speed = c.smokeSpeed * 2.4;
    _emit.spread = 1.0;
    _emit.size = 1.5;
    _emit.life = c.smokeLifetime * 1.2;
    _emit.spin = 0.5;
    this.smoke.emit(Math.round(c.burstSmoke * g.particleCount), _emit);

    this.ctx.shake.add(c.dischargeShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.dischargeFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.6 * g.explosionIntensity;
  }

  onTravel(dt: number): void {
    this.sync(1, 0);
    // The beats run on the cast's own age, so a short cast can ignite while still in the air.
    this.checkBeats();

    // The light rides the scribe line out, then sits on the seal.
    this.scribePoint(this.u, this.position);

    this.scribeFx();
    this.sealFx(dt, 1, this.igniteAmount());
    this.ctx.shake.rumble(settings.runeseal.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    // Nothing fires on arrival: the beats are on the seal's own clock.
    this.centrePoint(this.position);
  }

  onFade(dt: number, t: number): void {
    const c = settings.runeseal;
    if (this.discharged) this.dischargeAge += dt;
    this.checkBeats();

    // t runs 0..1 while the seal stands, then 1..2 while it burns down. Charring follows the
    // discharge: the fire leaves the ink over the back half of the column's life.
    const out = saturate(t - 1);
    const scorch = saturate(this.dischargeAmount() * 2 - 1);
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(out);

    this.sync(fade, scorch);

    // The light climbs into the column while it's up and settles back onto the scar.
    this.centrePoint(this.position);
    this.position.y =
      c.sealHeight + Math.max(0.05, c.columnHeight) * saturate(c.lightHeight) * (this.discharged ? 1 - this.dischargeAmount() * 0.6 : 0);

    this.sealFx(dt, fade * (t <= 1 ? 1 : 0.45), this.igniteAmount());
    this.ctx.shake.rumble(c.rumble * fade * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.live = 1;
    this.ignited = false;
    this.discharged = false;
    this.dischargeAge = 0;
    this.field.setVisible(false);
    this.column.visible = false;
    this.wave.visible = false;
  }

  dispose(): void {
    this.field.dispose();
    this.column.dispose();
    this.wave.dispose();
    super.dispose();
  }
}
