// Solar Lens: a burning glass hung over the aimed circle (the reference's SolarLensAbility).
//
// Three beats. The element climbs out to the zone as the front runs down the line; on arrival it
// pulls focus, the cone under it collapsing from a soft wash into a coin-sized spot; then the spot
// walks a rosette across the floor for `lifetime` seconds, charring a trail of pits.
//
// Four shapes: the element (a sundisc Shell), the light arriving on the floor (Caustics, SCROLL
// source, CONE envelope: the apex is the element, the axis the element-to-spot line), the char
// (GroundField POCK, its pits stored as fractions of the zone radius) and a LensFlare on the burn,
// occlusion-tested against the scene. Pulling focus is one number, the cone angle, ramped from
// `focusWide` to `focusTight`; the flare, the light, the embers and the pits all read the same
// 0..1. A cast keeps a seed, the moment focus was pulled and how many pits it has laid.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { clamp, Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { Caustics, CausticShape, CausticSource, causticsParams } from "../../vfx/caustics";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { LensFlare, lensFlareParams } from "../../vfx/lens_flare";
import { Shell, ShellMode } from "../../vfx/shell";

const TAU = Math.PI * 2;

/** Pits the char field carries at once (the oldest is recycled). */
const CHAR_MARKS = 64;
/** Ghosts built into the flare. */
const FLARE_GHOSTS = 8;
/** Pits laid in one frame, at most. */
const MAX_MARKS_PER_FRAME = 6;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _lens = new THREE.Vector3();
const _focus = new THREE.Vector3();
const _walk = new THREE.Vector3();
const _axis = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _disc = {
  origin: new THREE.Vector3(),
  axis: new THREE.Vector3(0, -1, 0),
  side: new THREE.Vector3(1, 0, 0),
  span: 1,
  t: 0,
  fade: 1,
  seed: 0,
};
const _net = causticsParams();
const _flare = lensFlareParams();
const _char = groundFieldParams();

export default class SolarLens extends Ability {
  private disc!: Shell;
  private net!: Caustics;
  private char!: GroundField;
  private flare!: LensFlare;

  private embers!: ParticleSystem;
  private smoke!: ParticleSystem;
  private motes!: ParticleSystem;
  private emberEmitter!: RateEmitter;
  private smokeEmitter!: RateEmitter;
  private moteEmitter!: RateEmitter;

  /** The one dice roll a cast makes. */
  private seed = 0;
  /** When focus was pulled, on the cast's clock; -1 before. */
  private igniteAt = -1;
  /** Pits laid so far. */
  private marksLaid = 0;

  createShaders(): void {
    // The element: one ring with an inner radius of zero.
    this.disc = new Shell({ mode: ShellMode.SUNDISC, prefix: "disc", segments: 96, renderOrder: 12 });
    this.group.add(this.disc.group);
    this.shapes.push(...this.disc.shapes);

    // The light arriving on the floor.
    this.net = new Caustics(this.group, { source: CausticSource.SCROLL, shape: CausticShape.CONE, additive: true, renderOrder: 7, name: "SolarLens:net" });

    // The char, under everything.
    this.char = new GroundField(this.group, { mode: GroundMode.POCK, marks: CHAR_MARKS, additive: false, renderOrder: 3, name: "SolarLens:char" });

    // The artefact on the glass: drawn at 3000.
    this.flare = new LensFlare({ ghosts: FLARE_GHOSTS, name: "SolarLens" });
    this.group.add(this.flare.object3D);
    this.shapes.push(...this.flare.shapes);
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Embers off the burning point: streaks that rise up a thermal.
    this.embers = particles.get("solarlens.embers", { capacity: 1600, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.embers.uniforms.uDrag.value = 1.9;
    this.embers.uniforms.uEndSize.value = 0.2;
    this.embers.uniforms.uSizeIn.value = 0.03;
    this.embers.uniforms.uFadeIn.value = 0.05;
    this.embers.uniforms.uFadeOut.value = 0.5;

    // Smoke off the char: not additive, so it hides the net under it.
    this.smoke = particles.get("solarlens.smoke", { capacity: 1400, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.smoke.uniforms.uDrag.value = 1.7;
    this.smoke.uniforms.uEndSize.value = 3.2;
    this.smoke.uniforms.uSizeIn.value = 0.14;
    this.smoke.uniforms.uFadeIn.value = 0.2;
    this.smoke.uniforms.uFadeOut.value = 0.32;

    // Dust turning over inside the cone.
    this.motes = particles.get("solarlens.motes", { capacity: 1200, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 1.5;
    this.motes.uniforms.uEndSize.value = 0.3;
    this.motes.uniforms.uSizeIn.value = 0.08;
    this.motes.uniforms.uFadeIn.value = 0.12;
    this.motes.uniforms.uFadeOut.value = 0.42;

    this.emberEmitter = new RateEmitter();
    this.smokeEmitter = new RateEmitter();
    this.moteEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.char.markCount + this.disc.instanceCount;
  }

  /** The burn is the long phase; the element only travels for a moment. */
  get impactDuration(): number {
    return Math.max(0.05, settings.solarlens.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.solarlens.fadeTime);
  }

  /** A lens breathes; it doesn't gutter. */
  lightShimmer(): number {
    const c = settings.solarlens;
    return 1 - c.lightPulse * (0.5 - 0.5 * Math.cos(this.age * c.lightPulseSpeed * TAU));
  }

  /** How far focus has been pulled, 0..1. */
  private get focus(): number {
    const c = settings.solarlens;
    if (this.igniteAt < 0) return 0;
    const t = saturate((this.age - this.igniteAt) / Math.max(0.01, c.focusTime));
    return Math.pow(t, Math.max(0.05, c.focusCurve));
  }

  /** Turns of the walk's carrier angle. */
  private get walkPhase(): number {
    const c = settings.solarlens;
    if (this.igniteAt < 0) return 0;
    return Math.max(0, this.age - this.igniteAt) * c.walkSpeed;
  }

  /** The rosette, in fractions of the zone radius: x along `side`, y along `direction`. */
  private walkOffset(phase: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.solarlens;
    const theta = phase * TAU + c.walkPhase;
    const lobe = 0.5 - 0.5 * Math.cos(c.walkPetals * theta);
    let r = lerp(c.walkInner, c.walkOuter, lobe);
    // Jitter on the radius, not the position, so the spot doesn't judder sideways.
    r += c.walkWobble * Math.sin(theta * c.walkWobbleRate + this.seed);
    out.x = Math.cos(theta) * r;
    out.y = Math.sin(theta) * r;
    return out;
  }

  /** The middle of the aimed circle, on the floor. */
  private zoneCentre(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out);
  }

  /** Where the burning point is: straight under the element before ignition, then on the walk. */
  private focusPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.solarlens;
    this.zoneCentre(out);
    if (this.igniteAt < 0) {
      out.addScaledVector(this.direction, c.lensLead);
      out.y = 0;
      return out;
    }
    this.walkOffset(this.walkPhase, _walk);
    const radius = c.zoneRadius;
    out.addScaledVector(this.side, _walk.x * radius).addScaledVector(this.direction, _walk.y * radius);
    out.y = 0;
    return out;
  }

  /** Where the element hangs: it rides the front and climbs as it goes, then bobs and sways. */
  private lensPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.solarlens;
    const u = this.phase === AbilityPhase.TRAVEL ? this.u : 1;
    const climb = Math.pow(u, Math.max(0.05, c.lensClimb));

    this.pointAt(u, out);
    out.addScaledVector(this.direction, c.lensLead * u);
    out.addScaledVector(this.side, c.lensSway * Math.sin(this.age * c.lensSwaySpeed * TAU + this.seed) * u);
    out.y = c.lensAltitude * climb + c.lensBob * Math.sin(this.age * c.lensBobSpeed * TAU + this.seed * 0.7) * u;
    return out;
  }

  /** The lit patch's radius on the floor, metres. */
  private spotRadius(): number {
    const c = settings.solarlens;
    this.lensPoint(_lens);
    this.focusPoint(_focus);
    const drop = Math.max(0.2, _lens.distanceTo(_focus));
    return drop * Math.tan(lerp(c.focusWide, c.focusTight, this.focus));
  }

  onSpawn(): void {
    this.emberEmitter.reset();
    this.smokeEmitter.reset();
    this.moteEmitter.reset();
    this.char.clearMarks();
    this.net.reset();

    this.igniteAt = -1;
    this.marksLaid = 0;
    this.seed = rand() * 100;

    this.disc.visible = true;
    this.net.setVisible(true);
    this.char.setVisible(true);
    // Nothing is burning yet.
    this.flare.visible = false;

    this.syncUniforms(1);

    const c = settings.solarlens;
    const g = settings.global;
    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.3 * g.explosionIntensity;
  }

  /** Pushes the settings and the cast's state into all four systems. `fade` is 1 while the lens
   * burns, going to 0 as it lets go. */
  private syncUniforms(fade: number): void {
    const c = settings.solarlens;
    const g = settings.global;
    const focus = this.focus;

    this.lensPoint(_lens);
    this.focusPoint(_focus);
    this.zoneCentre(_centre);
    _axis.subVectors(_focus, _lens);
    const drop = Math.max(0.2, _axis.length());
    _axis.multiplyScalar(1 / drop);

    // The element: Shell eases its radius on `t` itself.
    const disc = _disc;
    disc.origin.copy(_lens);
    disc.axis.copy(_axis);
    disc.side.copy(this.side);
    disc.span = Math.max(0.05, drop);
    disc.t = focus;
    disc.fade = fade;
    disc.seed = this.seed;
    this.disc.sync(c, disc, g);

    // The light on the floor. The cone angle is the whole of pulling focus.
    const net = _net;
    net.centre = _focus;
    net.lightAxis = _axis;
    net.yaw = 0;
    net.height = 0.016;
    net.radius = Math.max(0.1, c.netRadius);
    net.length = Math.max(0.2, c.netRadius * 2);
    net.fade = fade * lerp(0.35, 1, focus);
    net.front = 0.5;
    net.now = this.igniteAt < 0 ? 0 : this.igniteAt;
    net.seed = this.seed;

    net.depth = c.netDepth;
    net.ior = c.netIor;
    net.dispersion = c.netDispersion;
    net.sampleStep = c.netSampleStep;
    net.absorb = c.netAbsorb;

    net.foldFloor = c.netFoldFloor;
    net.threshold = c.netThreshold;
    net.gain = c.netGain;
    net.sharpness = c.netSharpness;
    net.rolloff = c.netRolloff;

    net.sourceAmp = c.netAmp;
    net.cellScale = c.netCellScale;
    net.cellRatio = c.netCellRatio;
    net.cellJitter = c.netCellJitter;
    net.driftAngle = c.netDriftAngle;
    net.driftSpeed = c.netDriftSpeed;
    net.boil = c.netBoil;
    net.ridgeMix = c.netRidgeMix;
    net.ridgeScale = c.netRidgeScale;
    net.ridgePower = c.netRidgePower;

    net.penumbra = c.netPenumbra;
    net.coneAngle = clamp(lerp(c.focusWide, c.focusTight, focus), 0.01, 1.5);
    net.projectorHeight = drop;

    net.additive = true;
    net.emissive = c.netEmissive * g.glow;
    net.opacity = c.netOpacity * g.opacity;
    net.wash = c.netWash;
    net.fringeAt = c.netFringeAt;
    net.depthFade = c.netDepthFade;
    net.colorNet = c.colorNet;
    net.colorFringe = c.colorFringe;
    net.colorWash = c.colorWash;
    net.noiseStrength = g.noiseStrength;
    net.noiseFrequency = g.noiseFrequency;
    net.noiseSpeed = g.noiseSpeed;
    net.opacityScale = 1;
    this.net.update(net);

    // The char.
    const char = _char;
    char.centre = _centre;
    char.yaw = 0;
    char.height = 0.012;
    char.radius = Math.max(0.2, c.zoneRadius);
    char.length = Math.max(0.2, c.zoneRadius * 2);
    char.grow = 1;
    char.recede = 0;
    char.fade = fade;
    char.seed = this.seed;

    char.edge = c.charEdge;
    char.ragged = c.charRagged;
    char.raggedScale = c.charRaggedScale;
    char.warp = c.charWarp;

    char.relief = c.charRelief;
    char.normalStep = c.charNormalStep;
    char.ambient = c.charAmbient;
    char.wrap = c.charWrap;
    char.specular = c.charSpecular;
    char.gloss = c.charGloss;
    char.parallax = c.charParallax;

    char.depth = c.charDepth;
    char.lift = c.charLift;
    char.sharp = c.charSharp;
    char.detail = c.charDetail;

    char.markLife = c.charMarkLife;
    char.markRadius = c.charMarkRadius;

    char.additive = false;
    char.emissive = c.charEmissive * g.glow;
    char.opacity = c.charOpacity * g.opacity;
    char.depthFade = c.charDepthFade;
    char.colorBase = c.colorCharBase;
    char.colorEdge = c.colorCharEdge;
    char.colorGlow = c.colorCharGlow;
    char.colorDeep = c.colorCharDeep;
    char.noiseStrength = g.noiseStrength;
    char.noiseFrequency = g.noiseFrequency;
    char.noiseSpeed = g.noiseSpeed;
    char.opacityScale = 1;
    this.char.update(char);

    // The flare, a few centimetres over the burn so a body crosses it rather than only feet.
    this.flare.setAnchorXYZ(_focus.x, _focus.y + c.focusLift, _focus.z);

    const f = _flare;
    f.intensity = c.flareIntensity * focus * fade * g.glow;
    f.opacity = c.flareOpacity * g.opacity;
    f.seed = this.seed;
    f.headroom = c.flareHeadroom;
    f.occlusion = c.flareOcclusion;
    f.occRadius = c.flareOccRadius;
    f.occTaps = c.flareOccTaps;
    f.occFade = c.flareOccFade;
    f.occSpin = c.flareOccSpin;
    f.edgeStart = c.flareEdgeStart;
    f.edgeEnd = c.flareEdgeEnd;
    f.coreSize = c.flareCoreSize;
    f.coreGlow = c.flareCoreGlow;
    f.burstBlades = c.flareBurstBlades;
    f.burstLength = c.flareBurstLength;
    f.burstSharp = c.flareBurstSharp;
    f.burstJitter = c.flareBurstJitter;
    f.burstSpin = c.flareBurstSpin;
    f.haloSize = c.flareHaloSize;
    f.haloWidth = c.flareHaloWidth;
    f.haloGlow = c.flareHaloGlow;
    f.streakLength = c.flareStreakLength;
    f.streakThickness = c.flareStreakThickness;
    f.streakFalloff = c.flareStreakFalloff;
    f.streakTight = c.flareStreakTight;
    f.streakGlow = c.flareStreakGlow;
    f.streakTilt = c.flareStreakTilt;
    f.streakGrain = c.flareStreakGrain;
    f.streakChroma = c.flareStreakChroma;
    f.ghosts = c.flareGhosts;
    f.ghostSpacing = c.flareGhostSpacing;
    f.ghostStride = c.flareGhostStride;
    f.ghostScatter = c.flareGhostScatter;
    f.ghostSize = c.flareGhostSize;
    f.ghostSizeStep = c.flareGhostSizeStep;
    f.ghostSizeScatter = c.flareGhostSizeScatter;
    f.ghostBlades = c.flareGhostBlades;
    f.ghostRound = c.flareGhostRound;
    f.ghostRoundStep = c.flareGhostRoundStep;
    f.ghostSpin = c.flareGhostSpin;
    f.ghostFill = c.flareGhostFill;
    f.ghostRim = c.flareGhostRim;
    f.ghostRimWidth = c.flareGhostRimWidth;
    f.ghostSoft = c.flareGhostSoft;
    f.ghostChroma = c.flareGhostChroma;
    f.ghostGlow = c.flareGhostGlow;
    f.ring = c.flareRing;
    f.ringSpacing = c.flareRingSpacing;
    f.ringSize = c.flareRingSize;
    f.ringWidth = c.flareRingWidth;
    f.ringBlades = c.flareRingBlades;
    f.ringChroma = c.flareRingChroma;
    f.ringGlow = c.flareRingGlow;
    f.colorCore = c.colorFlareCore;
    f.colorHalo = c.colorFlareHalo;
    f.colorStreak = c.colorFlareStreak;
    f.colorStreakEdge = c.colorFlareStreakEdge;
    f.colorGhostA = c.colorFlareGhostA;
    f.colorGhostB = c.colorFlareGhostB;
    f.colorGhostC = c.colorFlareGhostC;
    f.colorGhostD = c.colorFlareGhostD;
    f.colorRing = c.colorFlareRing;
    this.flare.update(f);
    this.flare.visible = f.intensity > 0.005;

    // The three particle systems.
    this.embers.setGradient(getColor(c.colorEmberA), getColor(c.colorEmberB), getColor(c.colorEmberC), getColor(c.colorEmberD));
    this.embers.uniforms.uGravity.value.set(0, c.emberGravity, 0);
    this.embers.uniforms.uSizeScale.value = c.emberSize * g.particleSize * 7;
    this.embers.uniforms.uLifeScale.value = c.emberLifetime * 0.5 * g.particleLifetime;
    this.embers.uniforms.uSpeedScale.value = g.particleSpeed;
    this.embers.uniforms.uOpacity.value = g.opacity;
    this.embers.uniforms.uGlow.value = 1.2 * g.glow;
    this.embers.uniforms.uStretch.value = c.emberStretch;
    this.embers.uniforms.uTurbulence.value = 0.3 * g.turbulence;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = 0.4 * g.turbulence;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = 0.9 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    // The light sits on the burn, where the energy ends up.
    this.position.copy(_focus).setY(0.25);
  }

  /** Lays the pits the walk's phase says should exist by now (a count, recomputed, so dragging the
   * walk backwards rewinds it). */
  private burnFloor(): void {
    const c = settings.solarlens;
    if (this.igniteAt < 0) return;

    const perTurn = Math.max(0.1, c.charMarksPerTurn);
    const want = Math.floor(Math.max(0, this.walkPhase) * perTurn);
    if (want < this.marksLaid) {
      this.marksLaid = want;
      return;
    }

    const now = frame.uTime.value;
    let laid = 0;
    while (this.marksLaid < want && laid < MAX_MARKS_PER_FRAME) {
      this.marksLaid++;
      laid++;
      // At the phase the pit belongs to, so a long frame lays a line, not a cluster.
      this.walkOffset(this.marksLaid / perTurn, _pos);
      this.char.mark(_pos.x, _pos.y, now, saturate(this.focus));
    }
  }

  /** Embers, smoke and motes. `scale` thins them as the lens lets go. */
  private burnFx(dt: number, scale: number): void {
    const c = settings.solarlens;
    const g = settings.global;
    const time = frame.uTime.value;
    const focus = this.focus;
    const spot = this.spotRadius();
    this.focusPoint(_focus);

    const emberCount = Math.round(this.emberEmitter.tick(dt, c.emberRate * focus * scale) * g.particleCount);
    if (emberCount > 0) {
      _emit.position = _focus;
      _emit.radius = Math.max(0.02, spot * 0.8 + c.emberScatter * c.zoneRadius);
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.emberSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.55;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.12;
      _emit.sizeVariance = 0.7;
      _emit.life = c.emberLifetime;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.embers.emit(emberCount, _emit);
    }

    const smokeCount = Math.round(this.smokeEmitter.tick(dt, c.smokeRate * focus * scale) * g.particleCount);
    if (smokeCount > 0) {
      _pos.copy(_focus).setY(0.1);
      _emit.position = _pos;
      _emit.radius = Math.max(0.05, spot * 1.2);
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.smokeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.5;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.7;
      _emit.sizeVariance = 0.5;
      _emit.life = c.smokeLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = 0.35;
      _emit.tint = null;
      _emit.time = time;
      this.smoke.emit(smokeCount, _emit);
    }

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      // Seeded inside the cone: a height up the axis, spread by the cone's width there.
      this.lensPoint(_lens);
      const up = rand();
      _pos.copy(_focus).lerp(_lens, up);
      _emit.position = _pos;
      _emit.radius = Math.max(0.05, lerp(spot, spot * 6, up) * c.moteSpread);
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.07;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(moteCount, _emit);
    }
  }

  onTravel(dt: number): void {
    const c = settings.solarlens;
    this.syncUniforms(1);
    // The light rides the element while nothing is burning yet.
    this.lensPoint(this.position);
    this.burnFx(dt, 0.35);
    this.ctx.shake.rumble(c.rumble * 0.4 * settings.global.cameraShake, dt);
  }

  /** The element arrives and tips over: focus starts being pulled. */
  onImpact(): void {
    const c = settings.solarlens;
    const g = settings.global;

    this.igniteAt = this.age;
    this.marksLaid = 0;

    this.focusPoint(_pos);
    _pos.y = 0.2;

    this.ctx.bursts.spawn(BurstMode.FIRE, _pos, {
      radius: c.igniteSize * 0.2,
      endRadius: c.igniteSize * g.explosionIntensity,
      life: 0.5,
      intensity: c.igniteIntensity,
      opacity: 0.75,
      fresnel: 1.4,
      displace: 0.45,
      squash: 0.6,
      colorA: getColor(c.colorIgniteA),
      colorB: getColor(c.colorIgniteB),
      colorC: getColor(c.colorIgniteC),
    });

    _emit.position = _pos;
    _emit.radius = 0.18;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.emberSpeed * 2.2;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.8;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.16;
    _emit.sizeVariance = 0.8;
    _emit.life = c.emberLifetime * 1.4;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.embers.emit(Math.round(c.igniteEmbers * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.igniteFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.7 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    // Cubic on the way out: the spot holds and then goes.
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));
    this.syncUniforms(fade);
    this.burnFloor();
    this.burnFx(dt, fade);
    this.ctx.shake.rumble(settings.solarlens.rumble * fade * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.flare.visible = false;
    this.disc.visible = false;
    this.net.setVisible(false);
    this.char.setVisible(false);
    this.char.clearMarks();
    this.igniteAt = -1;
    this.marksLaid = 0;
  }

  dispose(): void {
    this.disc.dispose();
    this.net.dispose();
    this.char.dispose();
    this.flare.dispose();
    super.dispose();
  }
}
