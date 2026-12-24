// Tiderush (the reference's abilities/tide/TiderushAbility.js): a breaking wave that lights the
// floor through itself. A heightfield wave surges down the aimed line, curls, dumps past the end
// and runs off; the caustic net on the floor is bound to the same height field, so the light on
// the ground is the wave seen a second time.
//
// The sheet is a fixed-length window of water (`sheetSpan`) with the crest seated at `crestSeat`
// along it, so there is always water ahead of the lip for the net to play in. The swell is
// written in mirror pairs because the net's frame is the sheet's mirror image across the lane: a
// wave set symmetric about the lane maps onto itself.
//
// A cast keeps one dice roll, the seed.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { Caustics, CausticShape, CausticSource, causticsParams } from "../../vfx/caustics";
import { LiquidMode, LiquidSurface, liquidParams } from "../../vfx/liquid_surface";

/** How many points along the lip one frame's droplets are split between: a breaking wave sheds
 * along its whole lip. */
const SPRAY_BATCHES = 5;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _lip = new THREE.Vector3();
const _anchor = new THREE.Vector3();
const _netCentre = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);

// What the shared modules read, refilled every frame.
const _liquid = liquidParams();
const _net = causticsParams();
_net.centre = _netCentre;

export default class Tiderush extends Ability {
  private surface!: LiquidSurface;
  private net!: Caustics;
  private spray!: ParticleSystem;
  private mist!: ParticleSystem;
  private glints!: ParticleSystem;
  private sprayEmitter!: RateEmitter;
  private mistEmitter!: RateEmitter;
  private glintEmitter!: RateEmitter;
  private rippleEmitter!: RateEmitter;
  /** Rolled for each cast so no two waves break the same way. */
  private seed = 0;
  /** Metres of front travel already paid out in floor marks. */
  private wetDistance = 0;
  /** Ripple packets this cast has posted (at most the sheet's eight slots). */
  private packets = 0;

  createShaders(): void {
    // 96 segments a side: below about 48 the cusps facet and the curl turns into a chamfer.
    this.surface = new LiquidSurface({
      segments: 96,
      mode: LiquidMode.WAVE,
      depthWrite: true, // a heightfield is a solid: its crest must hide its own back
      doubleSide: true, // needed once `crestCurl` folds the sheet over
      renderOrder: 8,
      name: "Tiderush:sheet",
    });
    this.group.add(this.surface.object3D);

    // The net: a DISC, which doesn't care which way the quad is turned, sized and centred on
    // the travelling window every frame.
    this.net = new Caustics(this.group, {
      source: CausticSource.WAVE,
      shape: CausticShape.DISC,
      additive: true,
      depthTest: true,
      renderOrder: 7,
      name: "Tiderush:net",
    });
    // One height field, two consumers: the bound numbers belong to the surface.
    this.net.bindSource(this.surface.uniforms);

    this.seed = 0;
    this.wetDistance = 0;
    this.packets = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // The droplets thrown off the lip: soft rounds, not streaks.
    this.spray = particles.get("tiderush.spray", { capacity: 2400, shape: ParticleShape.SOFT, additive: false, lit: true, softFade: 0.3 });
    this.spray.uniforms.uDrag.value = 0.6;
    this.spray.uniforms.uEndSize.value = 0.5;
    this.spray.uniforms.uSizeIn.value = 0.03;
    this.spray.uniforms.uFadeIn.value = 0.04;
    this.spray.uniforms.uFadeOut.value = 0.5;

    // The haze standing over the break, non-additive so it hides the sheet behind it.
    this.mist = particles.get("tiderush.mist", { capacity: 1200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.mist.uniforms.uDrag.value = 1.9;
    this.mist.uniforms.uEndSize.value = 2.4;
    this.mist.uniforms.uSizeIn.value = 0.14;
    this.mist.uniforms.uFadeIn.value = 0.2;
    this.mist.uniforms.uFadeOut.value = 0.35;

    // Glints: airborne droplets catching the light the floor catches. The only light here.
    this.glints = particles.get("tiderush.glints", { capacity: 1400, shape: ParticleShape.SOFT, additive: true, softFade: 0.2 });
    this.glints.uniforms.uDrag.value = 0.9;
    this.glints.uniforms.uEndSize.value = 0.3;
    this.glints.uniforms.uSizeIn.value = 0.02;
    this.glints.uniforms.uFadeIn.value = 0.03;
    this.glints.uniforms.uFadeOut.value = 0.55;

    this.sprayEmitter = new RateEmitter();
    this.mistEmitter = new RateEmitter();
    this.glintEmitter = new RateEmitter();
    this.rippleEmitter = new RateEmitter();
  }

  /** How many of the sheet's eight ripple slots this cast has posted into. */
  get instanceCount(): number {
    return this.packets;
  }

  /** The crest pitches over and collapses. */
  get impactDuration(): number {
    return Math.max(0.05, settings.tiderush.breakTime * settings.global.lifetime);
  }

  /** Then it runs off the floor. */
  get fadeDuration(): number {
    return Math.max(0.05, settings.tiderush.drainTime);
  }

  /** A slow swell on the light, so the wet floor breathes. */
  lightShimmer(): number {
    return 0.87 + 0.13 * Math.sin(this.age * 2.3);
  }

  /** 0..1 how far the crest has run down the line. */
  private surge(): number {
    return this.phase === AbilityPhase.TRAVEL ? this.u : 1;
  }

  /** 0..1 through the break. */
  private breakAmount(): number {
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    if (this.phase === AbilityPhase.IMPACT) return saturate(this.impactTime / this.impactDuration);
    return 1;
  }

  /** 0..1 through the run-off. */
  private drainAmount(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    return saturate(this.fadeTime / this.fadeDuration);
  }

  /** The crest's height in metres now: it grows over the first `crestRise` of the run, swells
   * to `crestPeak` and dumps at the break, and is a dying swell through the run-off. */
  private crestHeightNow(): number {
    const c = settings.tiderush;
    const brk = this.breakAmount();
    const drain = this.drainAmount();
    if (drain > 0) return c.crestHeight * 0.24 * (1 - Easing.outQuad(drain));
    if (brk > 0) {
      // Fast rise, slow dump: the lip is highest just as it pitches forward.
      const bump = Math.sin(Math.PI * Math.pow(brk, 0.8));
      return c.crestHeight * lerp(1, c.crestPeak, bump) * (1 - Easing.inQuad(brk) * 0.7);
    }
    const rise = saturate(this.surge() / Math.max(0.02, c.crestRise));
    return c.crestHeight * Easing.outCubic(rise);
  }

  /** Metres of forward throw per metre of height: the overhang. */
  private crestCurlNow(): number {
    const c = settings.tiderush;
    return c.crestCurl * lerp(1, c.crestCurlPeak, Easing.outCubic(this.breakAmount()));
  }

  /** 0..1 how ragged the lip is: it tears itself apart as it goes over. */
  private crestBreakNow(): number {
    const c = settings.tiderush;
    return Math.min(1, c.crestBreak * lerp(1, c.crestBreakPeak, Easing.outCubic(this.breakAmount())));
  }

  /** Metres down the line the crest stands, with its throw past the end. */
  private crestDistance(): number {
    const c = settings.tiderush;
    return this.surge() * this.length + c.crestOvershoot * Easing.outCubic(this.breakAmount());
  }

  onSpawn(): void {
    this.sprayEmitter.reset();
    this.mistEmitter.reset();
    this.glintEmitter.reset();
    this.rippleEmitter.reset();
    this.wetDistance = 0;
    this.packets = 0;

    this.surface.clearRipples();
    this.net.reset();

    this.seed = rand() * 100;

    this.sync(1);
  }

  /** Reads the window, the sheet and the net from the settings and gives them to their modules.
   * The sheet is updated before the net, which reads the sheet's numbers. `fade` is 1 while the
   * wave stands, going to 0 as it runs off. */
  private sync(fade: number): void {
    const c = settings.tiderush;
    const g = settings.global;

    // The travelling window: `tail` is pinned behind the caster until the window has run far
    // enough for its own length to take over.
    const crest = this.crestDistance();
    const head = crest + c.sheetSpan * (1 - c.crestSeat);
    const tail = Math.max(crest - c.sheetSpan * c.crestSeat, -c.sheetTail);
    const span = Math.max(0.2, head - tail);

    _anchor
      .copy(this.origin)
      .addScaledVector(this.direction, (head + tail) * 0.5)
      .setY(c.sheetHeight);
    this.surface.setPlacement(_anchor, this.direction, _up);

    _liquid.sizeX = span;
    _liquid.sizeZ = Math.max(0.2, c.sheetWidth);
    // Solved, not swept: once the tail unpins this is exactly `crestSeat`.
    _liquid.waveFront = saturate((crest - tail) / span);
    _liquid.fill = c.sheetFill * lerp(1, 0.05, Easing.inQuad(this.drainAmount()));
    _liquid.round = c.sheetRound;
    _liquid.edgeSoft = c.sheetEdge;
    _liquid.edgeNoise = c.sheetRagged;
    _liquid.edgeScale = c.sheetRaggedScale;
    _liquid.seed = this.seed;
    _liquid.opacity = c.sheetOpacity * fade * g.opacity;
    _liquid.contactFade = c.contactFade;

    // The swell, in mirror pairs.
    _liquid.waveAmpA = c.swellAmpA;
    _liquid.waveAmpB = c.swellAmpB;
    _liquid.waveAmpC = c.swellAmpC;
    _liquid.waveAmpD = c.swellAmpD;
    _liquid.waveLengthA = c.swellLengthA;
    _liquid.waveLengthB = c.swellLengthB;
    _liquid.waveLengthC = c.swellLengthC;
    _liquid.waveLengthD = c.swellLengthD;
    _liquid.waveSpeedA = c.swellSpeedA;
    _liquid.waveSpeedB = c.swellSpeedB;
    _liquid.waveSpeedC = c.swellSpeedC;
    _liquid.waveSpeedD = c.swellSpeedD;
    _liquid.waveAngleA = c.swellAngleA;
    _liquid.waveAngleB = c.swellAngleB;
    _liquid.waveAngleC = c.swellAngleC;
    _liquid.waveAngleD = c.swellAngleD;
    _liquid.steepness = c.steepness;

    _liquid.chop = c.chop * g.noiseStrength;
    _liquid.chopScale = c.chopScale * g.noiseFrequency;
    _liquid.chopSpeed = c.chopSpeed * g.noiseSpeed;
    _liquid.detail = c.detail * g.noiseStrength;
    _liquid.detailScale = c.detailScale * g.noiseFrequency;
    _liquid.detailSpeed = c.detailSpeed * g.noiseSpeed;

    _liquid.rippleAmp = c.rippleAmp;
    _liquid.rippleSpeed = c.rippleSpeed;
    _liquid.rippleLength = c.rippleLength;
    _liquid.rippleWidth = c.rippleWidth;
    _liquid.rippleDecay = c.rippleDecay;
    _liquid.rippleSpread = c.rippleSpread;

    // The flow: foam, and nothing else.
    _liquid.flowAngle = c.flowAngle;
    _liquid.flowSpeed = c.flowSpeed;
    _liquid.flowRadial = c.flowRadial;
    _liquid.flowRadialFall = c.flowRadialFall;
    _liquid.flowEddy = c.flowEddy;
    _liquid.flowEddyScale = c.flowEddyScale;
    _liquid.flowEddySpeed = c.flowEddySpeed;
    _liquid.flowGravity = c.flowGravity;

    _liquid.foam = c.foam;
    _liquid.foamScale = c.foamScale * g.noiseFrequency;
    _liquid.foamSharp = c.foamSharp;
    _liquid.foamCrest = c.foamCrest;
    _liquid.foamSpeed = c.foamSpeed;
    // The froth's speed gate (these are the crust's numbers too; the crust is off).
    _liquid.crustForm = c.foamGateLow;
    _liquid.crustBreak = Math.max(c.foamGateHigh, c.foamGateLow + 0.01);
    // Neither is gated by `crust`: left at their defaults they light the whole sheet with
    // `colorHot` once foam asks for a surface speed. Water is not lit from inside.
    _liquid.meltGlow = 0;
    _liquid.seamGlow = 0;

    const crestHeight = this.crestHeightNow();
    _liquid.crestHeight = crestHeight;
    _liquid.crestBack = c.crestBack;
    _liquid.crestFace = c.crestFace;
    _liquid.crestCurl = this.crestCurlNow();
    _liquid.crestWidth = c.crestWidth;
    _liquid.crestFeather = c.crestFeather;
    _liquid.crestBreak = this.crestBreakNow();
    _liquid.crestBreakScale = c.crestBreakScale * g.noiseFrequency;

    _liquid.poolDepth = c.poolDepth;
    _liquid.depthTint = c.depthTint;
    _liquid.translucency = c.translucency;
    _liquid.ambient = c.ambient;
    _liquid.specular = c.specular;
    _liquid.shininess = c.shininess;
    _liquid.fresnel = c.fresnel * g.fresnel;
    _liquid.envIntensity = c.envIntensity;
    _liquid.skyIntensity = c.skyIntensity;
    _liquid.glow = c.glow * g.glow;
    _liquid.normalEps = c.normalEps;
    _liquid.colorDeep = c.colorDeep;
    _liquid.colorShallow = c.colorShallow;
    _liquid.colorFoam = c.colorFoam;
    _liquid.colorSpec = c.colorSpec;
    _liquid.colorSky = c.colorSky;

    this.surface.visible = _liquid.opacity > 0.002;
    this.surface.update(this.age, _liquid);

    // The net, centred on the window in the window's own frame: the yaw lays the quad's local
    // +X along the sheet's axis, since the bound height field is sampled in the sheet's metres.
    _netCentre.copy(_anchor).setY(0);
    _net.yaw = Math.atan2(-this.direction.z, this.direction.x);
    _net.height = c.netHeight;
    // A disc sized off the water's half-width, so the light stops where the water does.
    _net.radius = Math.max(0.2, c.sheetWidth * 0.5 * c.netReach);
    _net.fade = fade;
    // The lever arm of the fold: the net sharpens as the wave stands up.
    _net.depth = c.netDepth + c.netDepthCrest * crestHeight;
    _net.ior = c.netIor;
    _net.dispersion = c.netDispersion;
    _net.sampleStep = c.netStep;
    _net.absorb = c.netAbsorb;
    _net.foldFloor = c.netFoldFloor;
    _net.threshold = c.netThreshold;
    // The collapse folds the surface hardest, so the floor flares with it.
    _net.gain = c.netGain * lerp(1, c.netBreakGain, Easing.outQuad(this.breakAmount()) * (1 - this.drainAmount()));
    _net.sharpness = c.netSharp;
    _net.rolloff = c.netRolloff;
    _net.penumbra = c.netPenumbra;
    _net.wash = c.netWash;
    _net.fringeAt = c.netFringeAt;
    _net.emissive = c.netEmissive;
    _net.opacity = c.netOpacity;
    _net.depthFade = c.netDepthFade;
    _net.additive = true;
    _net.colorNet = c.colorNet;
    _net.colorFringe = c.colorFringe;
    _net.colorWash = c.colorWash;
    _net.noiseStrength = g.noiseStrength;
    _net.noiseFrequency = g.noiseFrequency;
    _net.noiseSpeed = g.noiseSpeed;
    _net.opacityScale = g.opacity;
    this.net.setVisible(fade > 0.002);
    this.net.update(_net);

    this.spray.setGradient(getColor(c.colorSprayA), getColor(c.colorSprayB), getColor(c.colorSprayC), getColor(c.colorSprayD));
    this.spray.uniforms.uGravity.value.set(0, c.sprayGravity, 0);
    this.spray.uniforms.uSizeScale.value = c.spraySize * g.particleSize * 7;
    this.spray.uniforms.uLifeScale.value = c.sprayLifetime * 0.5 * g.particleLifetime;
    this.spray.uniforms.uSpeedScale.value = g.particleSpeed;
    this.spray.uniforms.uOpacity.value = g.opacity;
    this.spray.uniforms.uGlow.value = 0.4 * g.glow;
    this.spray.uniforms.uTurbulence.value = 0.2 * g.turbulence;

    this.mist.setGradient(getColor(c.colorMistA), getColor(c.colorMistB), getColor(c.colorMistC), getColor(c.colorMistD));
    this.mist.uniforms.uGravity.value.set(0, c.mistRise, 0);
    this.mist.uniforms.uSizeScale.value = c.mistSize * g.particleSize;
    this.mist.uniforms.uLifeScale.value = c.mistLifetime * 0.5 * g.particleLifetime;
    this.mist.uniforms.uSpeedScale.value = c.mistSpeed * g.particleSpeed;
    this.mist.uniforms.uOpacity.value = c.mistOpacity * g.opacity;
    this.mist.uniforms.uTurbulence.value = c.mistTurbulence * g.turbulence;

    this.glints.setGradient(getColor(c.colorGlintA), getColor(c.colorGlintB), getColor(c.colorGlintC), getColor(c.colorGlintD));
    this.glints.uniforms.uGravity.value.set(0, c.glintGravity, 0);
    this.glints.uniforms.uSizeScale.value = c.glintSize * g.particleSize * 7;
    this.glints.uniforms.uLifeScale.value = c.glintLifetime * 0.5 * g.particleLifetime;
    this.glints.uniforms.uSpeedScale.value = g.particleSpeed;
    this.glints.uniforms.uOpacity.value = g.opacity;
    this.glints.uniforms.uGlow.value = c.glintGlow * g.glow;
  }

  /** Droplets, mist and glints off the lip, and the ripple packets the lip leaves in the water
   * behind it (the net has bound the same packets, so they ring the floor too). `scale` thins
   * them out once the wave is only running off. */
  private tideFx(dt: number, scale: number): void {
    const c = settings.tiderush;
    const g = settings.global;
    const time = frame.uTime.value;

    let sprayCount = Math.round(this.sprayEmitter.tick(dt, c.sprayRate * scale) * g.particleCount);
    if (sprayCount > 0) {
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.75).setY(0.65).normalize();
      _emit.speed = c.spraySpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.7;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.75;
      _emit.life = c.sprayLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;

      // Split along the lip, never all from one point.
      const batches = Math.min(sprayCount, SPRAY_BATCHES);
      const per = Math.ceil(sprayCount / batches);
      while (sprayCount > 0) {
        this.surface.lipPosition(_liquid, _pos, randRange(-1, 1));
        _emit.position = _pos;
        _emit.radius = c.spraySize * 2.5 + 0.08;
        this.spray.emit(Math.min(per, sprayCount), _emit);
        sprayCount -= per;
      }
    }

    const glintCount = Math.round(this.glintEmitter.tick(dt, c.glintRate * scale) * g.particleCount);
    if (glintCount > 0) {
      this.surface.lipPosition(_liquid, _pos, randRange(-1, 1));
      _emit.position = _pos;
      _emit.radius = c.sheetWidth * 0.12;
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.5).setY(0.85).normalize();
      _emit.speed = c.glintSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.07;
      _emit.sizeVariance = 0.8;
      _emit.life = c.glintLifetime;
      _emit.lifeVariance = 0.6;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.glints.emit(glintCount, _emit);
    }

    const mistCount = Math.round(this.mistEmitter.tick(dt, c.mistRate * scale) * g.particleCount);
    if (mistCount > 0) {
      this.surface.lipPosition(_liquid, _pos, randRange(-0.8, 0.8));
      _emit.position = _pos;
      _emit.radius = c.sheetWidth * 0.22;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.mistSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.7;
      _emit.sizeVariance = 0.5;
      _emit.life = c.mistLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.3;
      _emit.tint = null;
      _emit.time = time;
      this.mist.emit(mistCount, _emit);
    }

    // The lip smacking the water behind it: `waveFront` is already a fraction of the sheet.
    const packets = this.rippleEmitter.tick(dt, c.rippleRate * scale);
    for (let i = 0; i < packets; i++) {
      const u = _liquid.waveFront * 2 - 1;
      this.surface.ripple(u, randRange(-c.rippleSpan, c.rippleSpan), randRange(0.5, 1.1), this.age);
    }
    if (packets > 0) this.packets = Math.min(8, this.packets + packets);
  }

  /** The wet strip the wave leaves, laid per metre of front travel so its spacing doesn't
   * depend on the speed. */
  private wetFx(): void {
    const c = settings.tiderush;
    const step = 1 / Math.max(0.05, c.wetRate);

    while (this.front - this.wetDistance >= step) {
      this.wetDistance += step;
      const s = saturate(this.wetDistance / this.length);
      this.pointAt(s, _pos);
      // Jittered across the line so the marks don't read as a row of coins.
      const wander = c.sheetWidth * 0.2;
      _pos.x += this.side.x * randRange(-wander, wander);
      _pos.z += this.side.z * randRange(-wander, wander);

      this.ctx.decals.spawn(DecalType.FOAM, _pos, {
        radius: c.wetRadius * randRange(0.75, 1.25),
        life: c.wetLife,
        intensity: c.wetIntensity,
        colorA: getColor(c.colorWetA),
        colorB: getColor(c.colorWetB),
        height: 0.013,
      });
    }
  }

  onTravel(dt: number): void {
    this.sync(1);

    // The light rides the lip, not the floor under it.
    this.surface.lipPosition(_liquid, this.position, 0);

    this.tideFx(dt, 1);
    this.wetFx();

    this.ctx.shake.rumble(settings.tiderush.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.tiderush;
    const g = settings.global;
    const time = frame.uTime.value;

    this.surface.lipPosition(_liquid, _lip, 0);
    this.pointAt(1, _pos);

    // The sheet of water thrown up where it dumps: a splash dome with almost no body.
    this.ctx.bursts.spawn(BurstMode.WATER, _lip, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.6,
      intensity: c.burstIntensity,
      opacity: 0.85,
      fresnel: 1.5,
      displace: 0.7,
      squash: 0.55,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring that runs out across the floor.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.55,
      width: 0.06,
      intensity: 0.9,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    // The tide line where it dumped.
    this.ctx.decals.spawn(DecalType.FOAM, _pos, {
      radius: c.wetRadius * 2.1,
      life: c.wetLife * 1.5,
      intensity: c.wetIntensity * 1.2,
      colorA: getColor(c.colorWetA),
      colorB: getColor(c.colorWetB),
      height: 0.014,
    });

    // Ring the sheet hard: the net has bound the same packets, so the floor rings too.
    const packets = Math.max(0, Math.round(c.burstRipples));
    const frontU = _liquid.waveFront * 2 - 1;
    for (let i = 0; i < packets; i++) {
      this.surface.ripple(frontU, randRange(-c.rippleSpan, c.rippleSpan), randRange(0.7, 1.3), this.age);
    }
    this.packets = Math.min(8, this.packets + packets);

    // Droplets and glints thrown out of the collapse.
    _emit.position = _lip;
    _emit.radius = c.sheetWidth * 0.28;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.6).setY(0.8).normalize();
    _emit.speed = c.spraySpeed * 2.1;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.95;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.12;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sprayLifetime * 1.4;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.spray.emit(Math.round(c.burstSpray * g.particleCount), _emit);

    _emit.speed = c.glintSpeed * 2.4;
    _emit.size = 0.08;
    _emit.life = c.glintLifetime * 1.3;
    this.glints.emit(Math.round(c.burstGlints * g.particleCount), _emit);

    _emit.position = _pos;
    _emit.radius = c.sheetWidth * 0.32;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.mistSpeed * 2.4;
    _emit.spread = 1.0;
    _emit.size = 1.1;
    _emit.life = c.mistLifetime * 1.2;
    _emit.spin = 0.4;
    this.mist.emit(Math.round(36 * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    // `t` runs 0..1 while the crest breaks, then 1..2 while the sheet runs off: the water hangs
    // and then goes.
    const fade = t <= 1 ? 1 : 1 - Easing.inQuad(saturate(t - 1));
    this.sync(fade);

    this.surface.lipPosition(_liquid, this.position, 0);

    // The break is the loudest beat; the run-off is nearly silent.
    this.tideFx(dt, t <= 1 ? 1.3 - 0.4 * t : fade * 0.2);
  }

  onDestroy(): void {
    this.packets = 0;
    this.surface.reset();
    this.net.clearRipples();
    this.net.setVisible(false);
  }

  dispose(): void {
    this.surface.dispose();
    this.net.dispose();
    super.dispose();
  }
}
