// Torrent (the reference's abilities/tide/TorrentAbility.js): a cutting jet walks down the line,
// and the sheet it throws fans out along the surface it hits.
//
// The spray knows which way the surface faces. Reflect the jet about the surface normal,
// `r = d - 2(d·n)n`: the in-plane part of `r` is the axis the sheet runs down, and the reversed
// normal part is all that can lift a crown. The flux spreads round the azimuth by the Poisson
// kernel (materials/deflection_sheet.wesl); the droplets are drawn from the same density by its
// exact inverse CDF (the wrapped Cauchy), so the sheet, the crown and the spray agree.
//
// The contact point walks down the line, so the incidence goes from steep to grazing and the fan
// narrows and lies down over one cast.
//
// Drawn: a STRAIGHT tube for the column (3 draws), one grid for the sheet, a GroundField WET for
// the soak. A cast keeps a seed and its timestamps; the whole surface frame is rebuilt from the
// settings every frame.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { createBeamTubeGeometry } from "../../geometry";
import { deflectionSheetShape, syncDeflectionSheet, type SheetState } from "../../materials/deflection_sheet";
import { saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { Tube, TubePath, type TubeState } from "../../vfx/tube";
import type { Shape } from "../../wesl";

const TAU = Math.PI * 2;

/** The sheet's grid: rings out from the contact point, and bearings round it (the outline is a
 * function of the bearing, and 72 is where its polygon stops showing on a wide fan). */
const SHEET_RINGS = 22;
const SHEET_BEARINGS = 72;

/** How many bearings one frame's spray is split between, so the rim sheds along its whole edge. */
const SPRAY_BATCHES = 5;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _mouth = new THREE.Vector3();
const _contact = new THREE.Vector3();
const _normal = new THREE.Vector3();
const _axis = new THREE.Vector3();
const _binormal = new THREE.Vector3();
const _reflect = new THREE.Vector3();
const _jet = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);
const _ground = groundFieldParams();

export default class Torrent extends Ability {
  private jet!: Tube;
  private sheetGeometry!: THREE.BufferGeometry;
  private sheet!: Shape;
  private wet!: GroundField;
  private spray!: ParticleSystem;
  private drops!: ParticleSystem;
  private mist!: ParticleSystem;
  private sprayEmitter!: RateEmitter;
  private dropEmitter!: RateEmitter;
  private mistEmitter!: RateEmitter;
  /** Rolled for each cast. */
  private seed = 0;
  /** Metres of contact-point travel already paid out in foam marks. */
  private markDistance = 0;
  /** Seconds since the jet first touched down. */
  private contactAge = 0;
  /** The in-plane momentum fraction this frame, 0..0.985. */
  private k = 0;
  /** The reversed normal momentum this frame, 0..1. */
  private crown = 0;
  private tubeState!: TubeState & { origin: THREE.Vector3; target: THREE.Vector3; side: THREE.Vector3 };
  private sheetState!: SheetState;

  createShaders(): void {
    this.jet = new Tube({ path: TubePath.STRAIGHT, prefix: "jet", nodes: 72, sides: 22 });
    this.group.add(this.jet.group);
    this.shapes.push(...this.jet.shapes);

    // The beam tube's (t, a) grid: t out from the contact point as a share of that bearing's
    // reach, a the bearing.
    this.sheetGeometry = createBeamTubeGeometry(SHEET_RINGS, SHEET_BEARINGS);
    this.sheet = this.shape(deflectionSheetShape(this.sheetGeometry));
    this.sheet.mesh.frustumCulled = false;
    this.sheet.mesh.renderOrder = 9;

    this.wet = new GroundField(this.group, { mode: GroundMode.WET, depthTest: true, name: "torrent.wet" });

    this.tubeState = { origin: new THREE.Vector3(), target: new THREE.Vector3(), side: new THREE.Vector3(), progress: 1, fade: 1, widthFade: 1, seed: 0, time: 0 };
    this.sheetState = {
      contact: new THREE.Vector3(),
      normal: new THREE.Vector3(0, 1, 0),
      axis: new THREE.Vector3(0, 0, 1),
      binormal: new THREE.Vector3(1, 0, 0),
      k: 0,
      crown: 0,
      open: 0,
      age: 0,
      seed: 0,
      fade: 1,
    };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Lit, not added: water is not a light source.
    this.spray = particles.get("torrent.spray", { capacity: 4000, shape: ParticleShape.STREAK, additive: false, lit: true, stretch: true, softFade: 0.2 });
    this.spray.uniforms.uDrag.value = 1.9;
    this.spray.uniforms.uEndSize.value = 0.4;
    this.spray.uniforms.uSizeIn.value = 0.02;
    this.spray.uniforms.uFadeIn.value = 0.03;
    this.spray.uniforms.uFadeOut.value = 0.45;

    // The heavy drops that survive the rim and arc away.
    this.drops = particles.get("torrent.drops", { capacity: 1600, shape: ParticleShape.SOFT, additive: false, lit: true, softFade: 0.2 });
    this.drops.uniforms.uDrag.value = 0.6;
    this.drops.uniforms.uEndSize.value = 0.7;
    this.drops.uniforms.uSizeIn.value = 0.05;
    this.drops.uniforms.uFadeOut.value = 0.55;

    // The atomised haze over the contact point.
    this.mist = particles.get("torrent.mist", { capacity: 1800, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 0.9 });
    this.mist.uniforms.uDrag.value = 2.6;
    this.mist.uniforms.uEndSize.value = 2.4;
    this.mist.uniforms.uSizeIn.value = 0.1;
    this.mist.uniforms.uFadeIn.value = 0.14;
    this.mist.uniforms.uFadeOut.value = 0.35;

    this.sprayEmitter = new RateEmitter();
    this.dropEmitter = new RateEmitter();
    this.mistEmitter = new RateEmitter();
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.torrent.holdTime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.torrent.fadeTime);
  }

  /** Three tube layers, plus the sheet once it's up. */
  get instanceCount(): number {
    return this.jet.drawCalls + (this.contactAge > 0 ? 1 : 0);
  }

  /** A pressure hum: two rates that never settle into a beat. */
  lightShimmer(): number {
    const c = settings.torrent;
    return 0.88 + 0.12 * Math.sin(this.age * c.jetThrobSpeed * TAU) * Math.sin(this.age * 3.1);
  }

  /** Where the jet leaves the caster. */
  private mouthPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.torrent;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** Where the column is landing now, on the floor. */
  private contactPoint(out: THREE.Vector3): THREE.Vector3 {
    const s = this.phase === AbilityPhase.TRAVEL ? Math.max(0.04, this.u) : 1;
    this.pointAt(s, out);
    out.y = settings.torrent.surfaceHeight;
    return out;
  }

  /** The impact surface's normal: tilted off vertical by `surfaceTilt` in the bearing
   * `surfaceRoll`, in the cast's own flat frame. */
  private surfaceNormal(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.torrent;
    const lean = Math.sin(c.surfaceTilt);
    out
      .copy(_up)
      .multiplyScalar(Math.cos(c.surfaceTilt))
      .addScaledVector(this.direction, lean * Math.cos(c.surfaceRoll))
      .addScaledVector(this.side, lean * Math.sin(c.surfaceRoll));
    return out.normalize();
  }

  /** The deflection frame: the reflection `r = d - 2(d·n)n`, its in-plane part (the fan's
   * heading) and its normal part (the crown). Straight down the normal there is no heading: the
   * cast's own is used, and k is 0 there anyway. */
  private buildFrame(): void {
    const c = settings.torrent;
    this.mouthPoint(_mouth);
    this.contactPoint(_contact);
    this.surfaceNormal(_normal);

    _jet.copy(_contact).sub(_mouth);
    if (_jet.lengthSq() < 1e-8) _jet.copy(this.direction);
    _jet.normalize();

    const along = _jet.dot(_normal);
    _reflect.copy(_jet).addScaledVector(_normal, -2 * along);

    _axis.copy(_reflect).addScaledVector(_normal, -_reflect.dot(_normal));
    const inPlane = _axis.length();
    if (inPlane < 1e-4) {
      _axis.copy(this.direction).addScaledVector(_normal, -this.direction.dot(_normal));
      if (_axis.lengthSq() < 1e-8) _axis.copy(this.side);
    }
    _axis.normalize();
    _binormal.crossVectors(_normal, _axis).normalize();

    this.k = Math.min(0.985, Math.max(0, inPlane * saturate(c.fanConcentration)));
    this.crown = Math.abs(along);
  }

  /** A bearing drawn from the fan, radians from the axis: the wrapped Cauchy's inverse CDF. */
  private fanBearing(u: number): number {
    const k = this.k;
    if (k < 1e-4) return (u - 0.5) * TAU;
    return 2 * Math.atan(((1 - k) / (1 + k)) * Math.tan(Math.PI * (u - 0.5)));
  }

  /** The fan's mean reach, metres. */
  private fanReach(): number {
    return Math.max(0.05, settings.torrent.fanReach);
  }

  /** Reach along one bearing, metres: the shader's expression. */
  private reachAt(phi: number): number {
    const k = this.k;
    const q = (1 - k * k) / Math.max(1 + k * k - 2 * k * Math.cos(phi), 1e-4);
    return this.fanReach() * Math.pow(Math.max(q, 1e-4), settings.torrent.fanPower);
  }

  /** A droplet's launch direction: in the surface plane at `phi`, plus the share of the reversed
   * normal momentum `sprayLift` lets it keep. */
  private fanDirection(phi: number, out: THREE.Vector3): THREE.Vector3 {
    out
      .copy(_axis)
      .multiplyScalar(Math.cos(phi))
      .addScaledVector(_binormal, Math.sin(phi))
      .addScaledVector(_normal, this.crown * saturate(settings.torrent.sprayLift));
    return out.normalize();
  }

  onSpawn(): void {
    this.sprayEmitter.reset();
    this.dropEmitter.reset();
    this.mistEmitter.reset();
    this.markDistance = 0;
    this.contactAge = 0;

    this.seed = rand() * 100;

    this.jet.visible = true;
    this.wet.setVisible(true);
    this.sheet.mesh.visible = true;
    this.sync(1, 1);
  }

  /** Feeds the frame and the settings to the column, the sheet, the soak and the particles.
   * `fade`: 0..1 alpha; `widthFade`: 0..1 the column's collapse to a thread. */
  private sync(fade: number, widthFade: number): void {
    const c = settings.torrent;
    const g = settings.global;

    this.buildFrame();

    // The column exists whole from the first frame: what travels is where it lands.
    const state = this.tubeState;
    state.origin.copy(_mouth);
    state.target.copy(_contact);
    state.side.copy(this.side);
    state.progress = 1;
    state.fade = fade;
    state.widthFade = widthFade;
    state.seed = this.seed;
    state.time = this.age;
    this.jet.sync(c, state, g);

    const sheet = this.sheetState;
    sheet.contact.copy(_contact);
    sheet.normal.copy(_normal);
    sheet.axis.copy(_axis);
    sheet.binormal.copy(_binormal);
    sheet.k = this.k;
    sheet.crown = this.crown;
    sheet.open = saturate(this.contactAge / Math.max(0.01, c.openTime)) * widthFade;
    sheet.age = this.age;
    sheet.seed = this.seed;
    sheet.fade = fade;
    syncDeflectionSheet(this.sheet, sheet);

    // The soak: a disc centred downstream along the fan's axis, where the water went.
    const reach = this.fanReach();
    _pos.copy(_contact).addScaledVector(_axis, reach * c.wetBias);
    _pos.y = 0;
    _ground.centre = _pos;
    _ground.yaw = Math.atan2(_axis.x, _axis.z);
    _ground.height = c.wetHeight;
    _ground.radius = Math.max(0.05, reach * c.wetRadius);
    _ground.grow = saturate(this.contactAge / Math.max(0.02, c.wetGrow));
    _ground.recede = this.phase === AbilityPhase.FADE ? saturate(this.fadeTime / this.fadeDuration) * saturate(c.wetDry) : 0;
    _ground.fade = fade;
    _ground.seed = this.seed;
    _ground.edge = c.wetEdge;
    _ground.ragged = c.wetRagged;
    _ground.raggedScale = c.wetRaggedScale * g.noiseFrequency;
    _ground.warp = c.wetWarp * g.noiseStrength;
    _ground.relief = c.wetRelief;
    _ground.normalStep = c.wetNormalStep;
    _ground.ambient = c.wetAmbient;
    _ground.wrap = c.wetWrap;
    _ground.specular = c.wetSpecular;
    _ground.gloss = c.wetGloss;
    _ground.cell = c.wetCell * g.noiseFrequency;
    _ground.depth = c.wetDepth;
    _ground.lift = c.wetLift;
    _ground.detail = c.wetDetail;
    _ground.flow = c.wetFlow;
    _ground.speed = c.wetSpeed * g.noiseSpeed;
    _ground.windAngle = 0;
    _ground.emissive = c.wetEmissive;
    _ground.opacity = c.wetOpacity;
    _ground.opacityScale = g.opacity;
    _ground.noiseStrength = g.noiseStrength;
    _ground.noiseFrequency = g.noiseFrequency;
    _ground.noiseSpeed = g.noiseSpeed;
    _ground.colorBase = c.colorWetBase;
    _ground.colorEdge = c.colorWetEdge;
    _ground.colorGlow = c.colorWetGlow;
    _ground.colorDeep = c.colorWetDeep;
    this.wet.update(_ground);

    this.spray.setGradient(getColor(c.colorSprayA), getColor(c.colorSprayB), getColor(c.colorSprayC), getColor(c.colorSprayD));
    this.spray.uniforms.uGravity.value.set(0, c.sprayGravity, 0);
    this.spray.uniforms.uSizeScale.value = c.spraySize * g.particleSize * 7;
    this.spray.uniforms.uLifeScale.value = c.sprayLifetime * 0.5 * g.particleLifetime;
    this.spray.uniforms.uSpeedScale.value = g.particleSpeed;
    this.spray.uniforms.uOpacity.value = g.opacity;
    this.spray.uniforms.uStretch.value = c.sprayStretch;
    this.spray.uniforms.uTurbulence.value = 0.2 * g.turbulence;

    this.drops.setGradient(getColor(c.colorDropA), getColor(c.colorDropB), getColor(c.colorDropC), getColor(c.colorDropD));
    this.drops.uniforms.uGravity.value.set(0, c.dropGravity, 0);
    this.drops.uniforms.uSizeScale.value = c.dropSize * g.particleSize * 7;
    this.drops.uniforms.uLifeScale.value = c.dropLifetime * 0.5 * g.particleLifetime;
    this.drops.uniforms.uSpeedScale.value = g.particleSpeed;
    this.drops.uniforms.uOpacity.value = g.opacity;

    this.mist.setGradient(getColor(c.colorMistA), getColor(c.colorMistB), getColor(c.colorMistC), getColor(c.colorMistD));
    this.mist.uniforms.uGravity.value.set(0, c.mistRise, 0);
    this.mist.uniforms.uSizeScale.value = c.mistSize * g.particleSize;
    this.mist.uniforms.uLifeScale.value = c.mistLifetime * 0.5 * g.particleLifetime;
    this.mist.uniforms.uSpeedScale.value = c.mistSpeed * g.particleSpeed;
    this.mist.uniforms.uOpacity.value = c.mistOpacity * g.opacity;
    this.mist.uniforms.uTurbulence.value = 0.35 * g.turbulence;
  }

  /** Spray, drops and mist, all thrown into the fan from its rim. `scale`: thinned as the
   * pressure drops. */
  private fanFx(dt: number, scale: number): void {
    const c = settings.torrent;
    const g = settings.global;
    const time = frame.uTime.value;

    let sprayCount = Math.round(this.sprayEmitter.tick(dt, c.sprayRate * scale) * g.particleCount);
    if (sprayCount > 0) {
      _emit.speed = c.spraySpeed;
      _emit.speedVariance = c.spraySpeedVariance;
      _emit.spread = 0.18;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.65;
      _emit.life = c.sprayLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;

      const batches = Math.min(sprayCount, SPRAY_BATCHES);
      const per = Math.ceil(sprayCount / batches);
      while (sprayCount > 0) {
        const phi = this.fanBearing(rand()) + randRange(-c.sprayJitter, c.sprayJitter);
        // Biased outward: the sheet comes apart near the rim.
        const along = Math.sqrt(rand());
        this.fanDirection(phi, _dir);
        _pos
          .copy(_contact)
          .addScaledVector(_axis, Math.cos(phi) * this.reachAt(phi) * along)
          .addScaledVector(_binormal, Math.sin(phi) * this.reachAt(phi) * along);
        _emit.position = _pos;
        _emit.radius = 0.06;
        _emit.direction = _dir;
        this.spray.emit(Math.min(per, sprayCount), _emit);
        sprayCount -= per;
      }
    }

    const dropCount = Math.round(this.dropEmitter.tick(dt, c.dropRate * scale) * g.particleCount);
    if (dropCount > 0) {
      const phi = this.fanBearing(rand());
      const reach = this.reachAt(phi);
      this.fanDirection(phi, _dir);
      _pos
        .copy(_contact)
        .addScaledVector(_axis, Math.cos(phi) * reach)
        .addScaledVector(_binormal, Math.sin(phi) * reach);
      _emit.position = _pos;
      _emit.radius = 0.12;
      _emit.direction = _dir;
      _emit.speed = c.dropSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.3;
      _emit.size = 0.16;
      _emit.sizeVariance = 0.7;
      _emit.life = c.dropLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.tint = null;
      _emit.time = time;
      this.drops.emit(dropCount, _emit);
    }

    const mistCount = Math.round(this.mistEmitter.tick(dt, c.mistRate * scale) * g.particleCount);
    if (mistCount > 0) {
      // The haze stands over the contact point and rises.
      _emit.position = _pos.copy(_contact).addScaledVector(_axis, this.fanReach() * 0.35);
      _emit.radius = this.fanReach() * 0.5;
      _emit.direction = _dir.copy(_normal);
      _emit.speed = c.mistSpeed;
      _emit.speedVariance = 0.75;
      _emit.spread = 0.9;
      _emit.size = 0.6;
      _emit.sizeVariance = 0.55;
      _emit.life = c.mistLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = 0.25;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.tint = null;
      _emit.time = time;
      this.mist.emit(mistCount, _emit);
    }
  }

  /** Foam left on the stone, paid out per metre of contact travel. */
  private markFx(): void {
    const c = settings.torrent;
    const step = 1 / Math.max(0.05, c.foamRate);
    let guard = 24;

    while (this.front - this.markDistance >= step && guard-- > 0) {
      this.markDistance += step;
      const s = saturate(this.markDistance / this.length);
      this.pointAt(s, _pos);
      // Downstream along the fan and jittered across it: the wash, not a dotted line.
      _pos.addScaledVector(_axis, this.fanReach() * randRange(0.1, 0.6));
      _pos.addScaledVector(_binormal, randRange(-0.5, 0.5) * this.fanReach() * 0.35);

      this.ctx.decals.spawn(DecalType.FOAM, _pos, {
        radius: c.foamRadius * randRange(0.7, 1.35),
        life: c.foamLife,
        intensity: c.foamIntensity,
        colorA: getColor(c.colorFoamA),
        colorB: getColor(c.colorFoamB),
      });
    }
  }

  onTravel(dt: number): void {
    const c = settings.torrent;

    // The jet touches down from the first frame: where it touches is what travels.
    this.contactAge = this.age;
    this.sync(1, 1);

    // The light rides the contact point: the fan is what is lit.
    this.position.copy(_contact);

    this.fanFx(dt, 1);
    this.markFx();
    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.torrent;
    const g = settings.global;
    const time = frame.uTime.value;

    this.buildFrame();

    this.ctx.bursts.spawn(BurstMode.WATER, _contact, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.5,
      intensity: c.burstIntensity,
      opacity: 0.85,
      fresnel: 2.2,
      displace: 0.45,
      squash: 0.6,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // A hard slug of spray, still into the fan.
    _emit.speed = c.spraySpeed * 1.6;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.22;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.13;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sprayLifetime * 1.3;
    _emit.lifeVariance = 0.55;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    for (let i = 0; i < SPRAY_BATCHES; i++) {
      const phi = this.fanBearing(rand());
      const reach = this.reachAt(phi) * 0.6;
      this.fanDirection(phi, _dir);
      _pos
        .copy(_contact)
        .addScaledVector(_axis, Math.cos(phi) * reach)
        .addScaledVector(_binormal, Math.sin(phi) * reach);
      _emit.position = _pos;
      _emit.radius = 0.08;
      _emit.direction = _dir;
      this.spray.emit(Math.round(c.sprayRate * 0.12 * g.particleCount), _emit);
    }

    this.ctx.shake.add(c.impactShake * g.explosionIntensity);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.9 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.torrent;

    this.contactAge = this.age;

    // `t` runs 0..1 at full pressure, then 1..2 as the pump dies: the column necks to a thread
    // before it dims.
    const dying = saturate(t - 1);
    const width = 1 - dying * dying;
    const fade = 1 - dying * dying * dying;

    this.sync(fade, width);
    this.position.copy(_contact);

    this.fanFx(dt, fade * width);
    this.ctx.shake.rumble(c.rumble * fade * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.jet.visible = false;
    this.wet.setVisible(false);
    this.contactAge = 0;
    this.markDistance = 0;
    this.k = 0;
    this.crown = 0;
    this.sheet.u.uOpen.value = 0;
    this.sheet.mesh.visible = false;
  }

  dispose(): void {
    this.jet.dispose();
    this.wet.dispose();
    this.sheetGeometry.dispose();
    super.dispose();
  }
}
