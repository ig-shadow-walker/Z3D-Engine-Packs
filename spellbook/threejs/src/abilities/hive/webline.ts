// Web Line: a drag-line thrown down the lane, and an orb web spun across it.
//
// Four beats: a drag-line of silk motes pays out from the caster's hand to the hub point; the
// line bites, guy-lines snap out to floor anchors as catenaries and the disc spins (radials from
// the hub outward, then the spiral from the rim inward, film filling in behind the threads); the
// web shivers from the catch and then breathes; and it tears: the film goes first and from the
// rim inward, the threads go slack, the guys let go and the disc sinks.
//
// The web is a WebGraph: strands plus the thin film between them. The film's alpha is a pure
// grazing term, so panels appear and vanish as the view turns round them. A cast keeps one
// number, `seed`, and which beats it has fired; every metre is read from the settings each
// frame. The guys are one FilamentPaths role each (a role carries one pair of anchors), from a
// real rim node of the web to the floor.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, clamp, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { WebGraph, webGraphParams } from "../../vfx/colony";
import { FilamentPaths, MAX_FILAMENT_ROLES, filamentLook } from "../../vfx/filament_paths";

/** Guy-lines the web can hang from: one role each, and four is the ceiling on roles. */
const MAX_GUYS = MAX_FILAMENT_ROLES;

const _web = webGraphParams();
const _look = filamentLook();
const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _hub = new THREE.Vector3();
const _node = new THREE.Vector3();
const _anchor = new THREE.Vector3();
const _normal = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);

export default class Webline extends Ability {
  /** The web: the strands and the membrane. */
  private web!: WebGraph;
  /** The guy-lines. */
  private anchors!: FilamentPaths;
  private silk!: ParticleSystem;
  private dust!: ParticleSystem;
  private chaff!: ParticleSystem;
  private silkEmitter!: RateEmitter;
  private dustEmitter!: RateEmitter;
  private chaffEmitter!: RateEmitter;
  /** Rolled every cast: two webs are not the same web. */
  private seed = 0;
  /** One-way: a beat can't fire twice. */
  private caught = false;
  private torn = false;
  /** Metres of drag-line already paid out in motes. */
  private dragDistance = 0;
  private live = 0;

  createShaders(): void {
    // Twelve samples: the sag on an outer chord is a real curve. Two film subdivisions: a patch
    // drawn as two flat triangles cuts across its own belly.
    this.web = new WebGraph(this, { maxRings: 8, maxSpokes: 16, samples: 12, filmSubdiv: 2, renderOrder: 11 });

    // The guy-lines: catenaries, which leave their anchors steeply, as a pinned thread does.
    this.anchors = new FilamentPaths(this.group, { samples: 48, capacity: MAX_GUYS * 4, renderOrder: 12 });

    this.seed = 0;
    this.caught = false;
    this.torn = false;
    this.dragDistance = 0;
    this.live = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Silk: the drag-line on the way out, then loose fibre lifting off the finished web.
    this.silk = particles.get("webline.silk", { capacity: 2200, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.silk.uniforms.uDrag.value = 1.7;
    this.silk.uniforms.uEndSize.value = 0.2;
    this.silk.uniforms.uSizeIn.value = 0.07;
    this.silk.uniforms.uFadeIn.value = 0.1;
    this.silk.uniforms.uFadeOut.value = 0.42;

    // Dust the web has already caught, shaken out of it: not additive, so it covers the film
    // behind it.
    this.dust = particles.get("webline.dust", { capacity: 1400, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.dust.uniforms.uDrag.value = 2.1;
    this.dust.uniforms.uEndSize.value = 2.4;
    this.dust.uniforms.uSizeIn.value = 0.16;
    this.dust.uniforms.uFadeIn.value = 0.22;
    this.dust.uniforms.uFadeOut.value = 0.3;

    // Torn fibre: a broken thread curls, and it is lit, not additive.
    this.chaff = particles.get("webline.chaff", { capacity: 1200, shape: ParticleShape.LEAF, additive: false, lit: true, softFade: 0.3 });
    this.chaff.uniforms.uDrag.value = 1.3;
    this.chaff.uniforms.uEndSize.value = 0.7;
    this.chaff.uniforms.uFadeIn.value = 0.06;
    this.chaff.uniforms.uFadeOut.value = 0.5;

    this.silkEmitter = new RateEmitter();
    this.dustEmitter = new RateEmitter();
    this.chaffEmitter = new RateEmitter();
  }

  /** A beat's length in seconds, under the global lifetime. */
  private span(seconds: number): number {
    return Math.max(0.01, seconds * settings.global.lifetime);
  }

  /** The impact phase holds the spin and the hang. */
  get impactDuration(): number {
    const c = settings.webline;
    return this.span(c.spinTime) + this.span(c.holdTime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.webline.fadeTime);
  }

  get instanceCount(): number {
    return this.live;
  }

  /** Silk breathes: a slow cosine, the light moving across a surface that is barely there. */
  lightShimmer(): number {
    const c = settings.webline;
    return 1 - saturate(c.lightPulse) * 0.5 * (1 - Math.cos(this.age * c.lightPulseSpeed));
  }

  /** Where the drag-line leaves the caster. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.webline;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** The hub: held `hubShort` metres this side of the aim point, so the web stands in the
   * lane. */
  private hubPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.webline;
    this.pointAt(1, out).addScaledVector(this.direction, -c.hubShort);
    out.y = c.hubHeight;
    return out;
  }

  /** A point on the drag-line at `s` along it, 0..1. */
  private dragPoint(s: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.webline;
    const t = saturate(s);
    out
      .copy(this.origin)
      .addScaledVector(this.direction, lerp(c.handForward, this.length - c.hubShort, t))
      .addScaledVector(this.side, c.handSide * (1 - t));
    out.y = lerp(c.handHeight, c.hubHeight, t);
    return out;
  }

  /** The web's plane normal: the cast direction, tipped back by `lean`, so a band of panels
   * flares from the first frame. */
  private webNormal(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.webline;
    return out.copy(this.direction).multiplyScalar(Math.cos(c.lean)).setY(Math.sin(c.lean));
  }

  /** Seconds since the drag-line bit: zero while it is still in the air. */
  private sinceCatch(): number {
    return this.phase === AbilityPhase.TRAVEL ? 0 : this.impactTime + this.fadeTime;
  }

  /** 0..1: how much of the web has been spun. */
  private grow(): number {
    return saturate(this.sinceCatch() / this.span(settings.webline.spinTime));
  }

  /** 0..1: the shiver after the catch, dying away on `snapDecay`. */
  private shiver(): number {
    const c = settings.webline;
    if (!this.caught) return 0;
    return Math.exp(-this.sinceCatch() * Math.max(0.01, c.snapDecay));
  }

  /** Live rings and spokes, held as `WebGraph` holds them. */
  private ringCount(): number {
    return clamp(Math.round(settings.webline.rings), 1, this.web.maxRings);
  }

  private spokeCount(): number {
    return clamp(Math.round(settings.webline.spokes), 3, this.web.maxSpokes);
  }

  onSpawn(): void {
    this.silkEmitter.reset();
    this.dustEmitter.reset();
    this.chaffEmitter.reset();

    this.caught = false;
    this.torn = false;
    this.dragDistance = 0;

    this.seed = rand() * 100;
    this.web.roll(this.seed);

    this.sync(1, 0);
    this.castFx();
  }

  /** The web, its guys and the three particle systems from the settings: every frame, drawn yet
   * or not. `fade`: 1 while the web hangs, down to 0 as it comes down. `tear`: 0..1, how far
   * through letting go it is. */
  private sync(fade: number, tear: number): void {
    const c = settings.webline;
    const g = settings.global;
    const p = _web;

    const grow = this.grow();
    const shiver = this.shiver();
    // The film is gone by `tearFilm` of the way through the tear, well before the threads are: a
    // web loses its sheets first and hangs on as a frame.
    const filmGone = saturate(tear / Math.max(0.01, c.tearFilm));

    this.hubPoint(_hub);
    this.webNormal(_normal);

    // The graph.
    p.rings = c.rings;
    p.spokes = c.spokes;
    p.radius = c.radius;
    p.squash = c.squash;
    p.ringCurve = c.ringCurve;
    p.ringJitter = c.ringJitter * g.randomness;
    p.spokeJitter = c.spokeJitter * g.randomness;
    p.twist = c.twist;
    // The disc sinks as it lets go: the rim comes down and the hub doesn't.
    p.droop = c.droop + c.tearDroop * tear;
    p.depth = c.depth;

    // The strands.
    p.slack = c.slack + c.tearSlack * tear;
    // One number carries both the breeze and the catch: the shiver is a wider, faster version of
    // the same standing wave.
    p.sway = (c.sway + c.snapSway * shiver) * g.turbulence;
    p.swayRate = lerp(c.swayRate, c.snapRate, shiver);
    p.strandWidth = c.strandWidth;
    p.widthJitter = c.widthJitter * g.randomness;
    p.chordWidth = c.chordWidth;
    p.strandOpacity = c.strandOpacity * fade * g.opacity;
    p.strandGlow = c.strandGlow * g.glow;
    p.silkPower = c.silkPower;
    p.silkGain = c.silkGain;
    p.coreBias = c.coreBias;
    p.strandColor = c.colorStrand;
    p.silkColor = c.colorSilk;

    // The membrane.
    p.dish = c.dish;
    p.grazePower = c.grazePower;
    p.filmOpacity = c.filmOpacity * fade * g.opacity;
    p.filmBands = c.filmBands;
    p.filmShift = c.filmShift;
    p.filmSheen = c.filmSheen;
    p.filmSheenPower = c.filmSheenPower;
    p.filmFill = c.filmFill * (1 - filmGone);
    p.tearBias = c.tearBias;
    // The shiver flexes the whole sheet at once, so it flashes at once.
    p.filmGlow = c.filmGlow * g.glow * (1 + c.snapFlash * shiver);
    p.filmA = c.colorFilmA;
    p.filmB = c.colorFilmB;
    p.filmC = c.colorFilmC;
    p.filmD = c.colorFilmD;

    // The spinning.
    p.grow = grow;
    p.growFeather = c.growFeather;
    p.orderScatter = c.orderScatter;

    this.web.setPlacement(_hub, _normal, _up);
    this.web.update(this.age, p);

    this.syncGuys(fade, tear, grow);
    this.syncParticles();

    this.live = this.web.count + this.anchors.liveCount;
  }

  /** The guy-lines. The near end is a real rim node read back out of the web, so a guy stays
   * attached through every setting that moves the rim. The far end is that node's own horizontal
   * offset from the hub, pushed `guyReach` further out and dropped to the floor, with alternate
   * guys splayed fore and aft. */
  private syncGuys(fade: number, tear: number, grow: number): void {
    const c = settings.webline;
    const g = settings.global;
    const count = clamp(Math.round(c.guys), 0, MAX_GUYS);
    const threads = Math.max(1, Math.round(c.guyThreads));
    const rim = this.ringCount() - 1;
    const spokes = this.spokeCount();

    // The guys are the frame threads and a frame goes up first: drawn over the leading `guyLead`
    // of the spin.
    const drawn = saturate(grow / Math.max(0.05, c.guyLead));

    for (let i = 0; i < MAX_GUYS; i++) {
      const role = this.anchors.role(i);
      if (i >= count) {
        role.retire();
        continue;
      }

      const spoke = Math.round((spokes * (i + 0.5)) / count) % spokes;
      this.web.nodePoint(rim, spoke, _web, _node);

      // Where it is pinned: the node's own horizontal reach from the hub decides how far out, so
      // a squashed web pins its anchors closer in.
      _anchor.set(_node.x - _hub.x, 0, _node.z - _hub.z);
      _anchor.multiplyScalar(1 + c.guyReach).add(_node);
      // Alternate guys go fore and aft.
      const sign = i % 2 === 0 ? 1 : -1;
      _anchor.addScaledVector(this.direction, c.guySplay * sign);
      _anchor.y = c.guyFloor;

      role.link(
        _node,
        _anchor,
        c.guySlack,
        c.guyCurve,
        c.guySwing * g.turbulence,
        c.guySwingSpeed,
        // Taut once the web is up, slack again as it lets go.
        c.guyTaut * grow * (1 - tear),
        c.guySpread,
      );
      // Tapered at the rim end and square at the floor: a thread arriving at an anchor doesn't
      // fade out, it stops.
      role.style(1, 1, c.guyDim, 1).ends(1, 0, 1, 0).draw(drawn, 0.1, c.guyFloor, 0);
      role.count = threads;
    }

    _look.width = c.guyWidth;
    _look.glowWidth = c.guyGlowWidth;
    _look.glowOpacity = c.guyGlowOpacity;
    _look.jitter = c.guyJitter;
    _look.jitterScale = c.guyJitterScale;
    _look.octaves = c.guyOctaves;
    _look.jitterFalloff = c.guyJitterFalloff;
    _look.crawl = c.guyCrawl;
    _look.pinch = c.guyPinch;
    _look.restrike = c.guyRestrike;
    _look.flicker = c.guyFlicker;
    _look.flickerSpeed = c.guyFlickerSpeed;
    _look.strandFlash = c.guyStrandFlash;
    _look.coreSharp = c.guyCoreSharp;
    _look.glowFalloff = c.guyGlowFalloff;
    _look.softFade = c.guySoftFade;
    _look.opacity = c.guyOpacity;
    _look.glow = c.guyGlow;
    _look.colorCore = c.colorGuyCore;
    _look.colorInner = c.colorGuyInner;
    _look.colorOuter = c.colorGuyOuter;
    _look.colorHalo = c.colorGuyHalo;

    _look.randomness = g.randomness;
    _look.noiseStrength = g.noiseStrength;
    _look.noiseFrequency = g.noiseFrequency;
    _look.noiseSpeed = g.noiseSpeed;
    _look.opacityScale = g.opacity;
    _look.glowScale = g.glow;

    this.anchors.sync(_look, fade, this.seed);
    this.anchors.visible = count > 0 && drawn > 0.002 && fade > 0.002;
  }

  /** The three particle systems' colours and scales, every frame. */
  private syncParticles(): void {
    const c = settings.webline;
    const g = settings.global;

    this.silk.setGradient(getColor(c.colorSilkA), getColor(c.colorSilkB), getColor(c.colorSilkC), getColor(c.colorSilkD));
    this.silk.uniforms.uGravity.value.set(0, c.silkRise, 0);
    this.silk.uniforms.uSizeScale.value = c.silkSize * g.particleSize * 7;
    this.silk.uniforms.uLifeScale.value = c.silkLifetime * 0.5 * g.particleLifetime;
    this.silk.uniforms.uSpeedScale.value = g.particleSpeed;
    this.silk.uniforms.uOpacity.value = g.opacity;
    this.silk.uniforms.uGlow.value = 0.85 * g.glow;
    this.silk.uniforms.uTurbulence.value = c.silkTurbulence * g.turbulence;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = c.dustSpeed * g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = 0.35 * g.turbulence;

    this.chaff.setGradient(getColor(c.colorChaffA), getColor(c.colorChaffB), getColor(c.colorChaffC), getColor(c.colorChaffD));
    this.chaff.uniforms.uGravity.value.set(0, c.chaffGravity, 0);
    this.chaff.uniforms.uSizeScale.value = c.chaffSize * g.particleSize * 7;
    this.chaff.uniforms.uLifeScale.value = c.chaffLifetime * 0.5 * g.particleLifetime;
    this.chaff.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chaff.uniforms.uOpacity.value = g.opacity;
  }

  /** A small puff of silk at the hand as the line leaves it. */
  private castFx(): void {
    const c = settings.webline;
    const g = settings.global;

    this.handPoint(_pos);
    _emit.position = _pos;
    _emit.radius = 0.12;
    _emit.direction = _dir.copy(this.direction);
    _emit.speed = c.silkSpeed * 4;
    _emit.speedVariance = 0.7;
    _emit.spread = 0.5;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.6;
    _emit.life = c.silkLifetime * 0.6;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.silk.emit(Math.round(18 * g.particleCount), _emit);

    this.lightBoost = c.lightIntensity * 0.25 * g.explosionIntensity;
  }

  /** Motes paid out per metre of drag-line travel, so the line arrives at the same density at
   * five metres or at twenty. */
  private dragFx(): void {
    const c = settings.webline;
    const step = 1 / Math.max(0.05, c.dragRate);
    const time = frame.uTime.value;

    while (this.front - this.dragDistance >= step) {
      this.dragDistance += step;
      this.dragPoint(saturate(this.dragDistance / this.length), _pos);

      _emit.position = _pos;
      _emit.radius = 0.06;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.silkSpeed * 0.4;
      _emit.speedVariance = 0.6;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.05;
      _emit.sizeVariance = 0.6;
      _emit.life = c.silkLifetime * 0.7;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.silk.emit(2, _emit);
    }
  }

  /** What the standing web sheds, each from a real node of the graph. `scale`: 0..1, thinned as
   * the web comes down. `tear`: 0..1, no fibre comes off a web that isn't tearing. */
  private webFx(dt: number, scale: number, tear: number): void {
    const c = settings.webline;
    const g = settings.global;
    const time = frame.uTime.value;
    const rings = this.ringCount();
    const spokes = this.spokeCount();

    const silkCount = Math.round(this.silkEmitter.tick(dt, c.silkRate * scale) * g.particleCount);
    if (silkCount > 0) {
      this.web.nodePoint(Math.floor(rand() * rings), Math.floor(rand() * spokes), _web, _pos);
      _emit.position = _pos;
      _emit.radius = c.radius * 0.12;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.silkSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.05;
      _emit.sizeVariance = 0.6;
      _emit.life = c.silkLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.silk.emit(silkCount, _emit);
    }

    const dustCount = Math.round(this.dustEmitter.tick(dt, c.dustRate * scale) * g.particleCount);
    if (dustCount > 0) {
      this.web.nodePoint(Math.floor(rand() * rings), Math.floor(rand() * spokes), _web, _pos);
      _emit.position = _pos;
      _emit.radius = c.radius * 0.25;
      // Down and slightly downrange: dirt letting go of a thread, not smoke.
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.2).setY(-1).normalize();
      _emit.speed = c.dustSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.8;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.7;
      _emit.sizeVariance = 0.5;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.25;
      _emit.tint = null;
      _emit.time = time;
      this.dust.emit(dustCount, _emit);
    }

    const chaffCount = Math.round(this.chaffEmitter.tick(dt, c.chaffRate * tear) * g.particleCount);
    if (chaffCount > 0) {
      this.web.nodePoint(Math.floor(rand() * rings), Math.floor(rand() * spokes), _web, _pos);
      _emit.position = _pos;
      _emit.radius = c.radius * 0.3;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.chaffSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.7;
      _emit.life = c.chaffLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 5;
      _emit.tint = null;
      _emit.time = time;
      this.chaff.emit(chaffCount, _emit);
    }
  }

  /** The line bites: a puff of air, dust off the floor, and the shiver. */
  private catchFx(): void {
    const c = settings.webline;
    const g = settings.global;
    const time = frame.uTime.value;

    this.hubPoint(_hub);

    this.ctx.bursts.spawn(BurstMode.AIR, _hub, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.45,
      intensity: c.burstIntensity,
      opacity: 0.55,
      fresnel: 1.8,
      displace: 0.35,
      squash: 0.85,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // On the floor under the hub, where the guys are about to be pinned.
    _pos.set(_hub.x, 0, _hub.z);
    this.ctx.decals.spawn(DecalType.DUSTRING, _pos, {
      radius: c.dustRingRadius * g.explosionIntensity,
      life: c.dustRingLife,
      intensity: c.dustRingIntensity,
      colorA: getColor(c.colorDustRingA),
      colorB: getColor(c.colorDustRingB),
    });

    _emit.position = _hub;
    _emit.radius = 0.25;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(-0.3).setY(0.6).normalize();
    _emit.speed = c.silkSpeed * 3;
    _emit.speedVariance = 0.8;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.08;
    _emit.sizeVariance = 0.7;
    _emit.life = c.silkLifetime * 1.2;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.silk.emit(Math.round(30 * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorCatchFlash), c.catchFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.7 * g.explosionIntensity;
  }

  /** The web lets go: one throw of fibre off the whole disc at once. */
  private tearFx(): void {
    const c = settings.webline;
    const g = settings.global;
    const time = frame.uTime.value;

    this.hubPoint(_hub);

    _emit.position = _hub;
    _emit.radius = c.radius * 0.75;
    _emit.direction = _dir.set(0, -1, 0);
    _emit.speed = c.chaffSpeed * 1.4;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.11;
    _emit.sizeVariance = 0.8;
    _emit.life = c.chaffLifetime * 1.4;
    _emit.lifeVariance = 0.6;
    _emit.spin = 7;
    _emit.tint = null;
    _emit.time = time;
    this.chaff.emit(Math.round(c.chaffTear * g.particleCount), _emit);

    _emit.radius = c.radius * 0.6;
    _emit.direction = _dir.set(0, -1, 0);
    _emit.speed = c.dustSpeed * 2.2;
    _emit.spread = 0.9;
    _emit.size = 0.9;
    _emit.life = c.dustLifetime;
    _emit.spin = 0.4;
    this.dust.emit(Math.round(28 * g.particleCount), _emit);
  }

  onTravel(dt: number): void {
    this.sync(1, 0);

    // The light rides the drag-line out to the hub.
    this.dragPoint(this.u, this.position);

    this.dragFx();
    this.ctx.shake.rumble(settings.webline.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    this.caught = true;
    this.catchFx();
    this.hubPoint(this.position);
  }

  onFade(dt: number, t: number): void {
    // `t` runs 0..1 through the spin and the hang, then 1..2 as it comes down.
    const tear = saturate(t - 1);
    // Cubic, so the last threads hang on and then go.
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(tear);

    if (!this.torn && tear > 0) {
      this.torn = true;
      this.tearFx();
    }

    this.sync(fade, tear);

    // The light sits at the hub and comes down with the disc.
    this.hubPoint(this.position);
    this.position.y -= settings.webline.tearDroop * tear * 0.5;

    this.webFx(dt, fade, tear);
  }

  onDestroy(): void {
    this.caught = false;
    this.torn = false;
    this.dragDistance = 0;
    this.live = 0;
    this.web.reset();
    this.anchors.clear();
    this.anchors.visible = false;
  }

  dispose(): void {
    this.web.dispose();
    this.anchors.dispose();
    super.dispose();
  }
}
