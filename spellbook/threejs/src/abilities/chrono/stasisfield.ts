// Stasis Field: a sphere of stopped time dropped over the aimed circle. The spell is the region
// it opens in the shared time field: everything that follows the field (every particle system)
// is held at the instant the sphere shut for as long as it's inside. What the spell itself draws
// is two things that say where the boundary is: a refracting hull and a hex lattice on the floor.
//
// While the seed flies the region's hold instant trails the clock by a growing lag, so the inside
// falls further behind and then stops. A cast keeps a seed, the instant it started and the
// instant it shut; every metre, second and rate is read from the settings each frame.
//
// With all four regions taken the hull and the lattice still draw and nothing stops.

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
import { DistortionField, DistortionMode, type DistortionParams } from "../../vfx/distortion";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { timeField, timeRegionParams, type TimeRegion } from "../../vfx/time_control";

/** Segments on the refraction hull: enough that its edge is a circle at five metres and the
 * refraction isn't faceted. */
const HULL_SEGMENTS = 30;
const HULL_RINGS = 20;

const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _floor = new THREE.Vector3();
const _ground = groundFieldParams();
const _warp = timeRegionParams();
const _glass: DistortionParams = {};

export default class Stasisfield extends Ability {
  private hullGeometry!: THREE.SphereGeometry;
  /** The glass: the only thing standing in the air. It bends what's behind it and gives no light. */
  private glass!: DistortionField;
  /** The floor mark, on the field's own stopped clock. */
  private lattice!: GroundField;
  /** The slot in the shared field (null when its four are taken). */
  private region: TimeRegion | null = null;
  /** Rolled per cast, so two fields don't crawl alike. */
  private seed = 0;
  /** The instant the cast started, on the effects' clock. */
  private spawnClock = 0;
  /** The instant the field shut (-1 before it has). */
  private holdClock = -1;
  /** Whether the catch-up has gone off. */
  private released = false;
  /**
   * The cast's beats, all fractions, worked out again every frame.
   *   arm      0..1  how far the field is from closed
   *   rate     0..1  the clock's rate inside it
   *   release  0..1  how far through the catch-up it is
   *   fade     1..0  how much of it is there
   */
  private readonly b = { arm: 0, rate: 1, release: 0, fade: 0 };

  /** The motes the field catches. */
  private motes!: ParticleSystem;
  /** A thin haze off the floor. */
  private haze!: ParticleSystem;
  private moteEmitter!: RateEmitter;
  private hazeEmitter!: RateEmitter;

  createShaders(): void {
    // A hull, not a billboard: a real sphere refracts along its own normal, hardest where the
    // view runs along the skin and not at all through the middle, which is what makes it a
    // closed volume of glass.
    this.hullGeometry = new THREE.SphereGeometry(1, HULL_SEGMENTS, HULL_RINGS);
    this.glass = new DistortionField({ mode: DistortionMode.REFRACT, geometry: this.hullGeometry, renderOrder: 1, name: "stasisfield.glass" });
    this.group.add(this.glass.object3D);
    this.shapes.push(...this.glass.shapes);

    this.lattice = new GroundField(this.group, { mode: GroundMode.LATTICE, additive: false, renderOrder: 4, name: "stasisfield.lattice" });
    this.lattice.setVisible(false);
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Soft and added, with a long life: a held mote doesn't spend its life, so it comes back
    // with nearly all of it left.
    this.motes = particles.get("stasisfield.motes", { capacity: 1400, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 2.4;
    this.motes.uniforms.uEndSize.value = 0.5;
    this.motes.uniforms.uSizeIn.value = 0.14;
    this.motes.uniforms.uFadeIn.value = 0.16;
    this.motes.uniforms.uFadeOut.value = 0.5;

    // Not additive, so it really hides what's behind it.
    this.haze = particles.get("stasisfield.haze", { capacity: 900, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.haze.uniforms.uDrag.value = 2.6;
    this.haze.uniforms.uEndSize.value = 2.2;
    this.haze.uniforms.uSizeIn.value = 0.14;
    this.haze.uniforms.uFadeIn.value = 0.2;
    this.haze.uniforms.uFadeOut.value = 0.35;

    this.moteEmitter = new RateEmitter();
    this.hazeEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.glass.visible ? 2 : 1;
  }

  /** The field holds through the whole impact phase. */
  get impactDuration(): number {
    return Math.max(0.05, settings.stasisfield.holdTime * settings.global.lifetime);
  }

  /** The fade is the catch-up plus the settle after it. */
  get fadeDuration(): number {
    const c = settings.stasisfield;
    return Math.max(0.05, c.releaseTime + c.settleTime);
  }

  /** Dead steady: a light flickering over a sphere where nothing may move would say time is
   * passing. */
  lightShimmer(): number {
    return 1;
  }

  /** Where the sphere hangs: it rides the seed out, then sits over the circle. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.stasisfield;
    const s = this.phase === AbilityPhase.TRAVEL ? this.u : 1;
    this.pointAt(s, out);
    // Off the hand at the start, at its standing height once it has landed.
    out.y = lerp(c.handHeight, c.fieldHeight, Easing.outQuad(s));
    if (this.phase === AbilityPhase.TRAVEL) out.addScaledVector(this.direction, c.handForward * (1 - s));
    return out;
  }

  /** The floor under the sphere. */
  private floorPoint(out: THREE.Vector3): THREE.Vector3 {
    const s = this.phase === AbilityPhase.TRAVEL ? this.u : 1;
    return this.pointAt(s, out);
  }

  /** The held sphere's outer radius, metres. */
  private fieldRadius(): number {
    const c = settings.stasisfield;
    return Math.max(0.05, c.zoneRadius * c.fieldScale);
  }

  /** The beats from the phase clock. `t`: 0..1 through the impact phase, then 1..2 through the
   * fade. */
  private resolveBeats(t: number): void {
    const c = settings.stasisfield;
    const b = this.b;

    if (this.phase === AbilityPhase.TRAVEL) {
      b.arm = Math.pow(saturate(this.u), Math.max(0.05, c.armCurve));
      b.rate = lerp(1, saturate(c.holdRate), b.arm);
      b.release = 0;
      b.fade = b.arm;
      return;
    }

    if (t <= 1) {
      b.arm = 1;
      b.rate = saturate(c.holdRate);
      b.release = 0;
      b.fade = 1;
      return;
    }

    // The catch-up. `releaseFrac` is where in the fade the inside has finished rejoining the
    // world; after it the hull fades out over a scene that's running again.
    const releaseFrac = saturate(c.releaseTime / Math.max(c.releaseTime + c.settleTime, 1e-3));
    const s = saturate(t - 1);
    b.arm = 1;
    b.release = saturate(s / Math.max(releaseFrac, 1e-3));
    // The rate comes back, not the strength: easing the weight to zero would let go from the
    // rim inward and leave the middle the last thing to move.
    b.rate = lerp(saturate(c.holdRate), 1, Easing.inOutCubic(b.release));
    b.fade = 1 - Easing.inCubic(saturate((s - releaseFrac) / Math.max(1 - releaseFrac, 1e-3)));
  }

  /** The clock the inside of the sphere lives on, as an age since the cast: read back from the
   * field, after the region's sync. */
  private interiorAge(centre: THREE.Vector3): number {
    return timeField.clockAt(frame.uTime.value, centre) - this.spawnClock;
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this.hazeEmitter.reset();

    this.seed = rand() * 100;
    this.spawnClock = frame.uTime.value;
    this.holdClock = -1;
    this.released = false;

    this.region = this.borrow(timeField.acquire());

    this.glass.visible = true;
    this.lattice.setVisible(true);

    this.resolveBeats(0);
    this.sync();
    this.castFx();
  }

  /** The live settings and the beats, into the region and the two things that draw. The region
   * goes first: the lattice's clock is read back from the field. */
  private sync(): void {
    this.centrePoint(_centre);
    this.syncRegion(_centre);

    this.syncGlass(_centre);
    this.syncLattice(this.interiorAge(_centre));
    this.syncParticles();

    // The light is at the sphere's centre, not on the floor line.
    this.position.copy(_centre);
  }

  /** The region: nothing drawn, and the whole spell. */
  private syncRegion(centre: THREE.Vector3): void {
    const c = settings.stasisfield;
    const b = this.b;
    const region = this.region;
    if (!region) return;

    // Until the field shuts, its hold instant follows the clock at a lag that grows on the same
    // curve as the grip.
    if (this.holdClock < 0) region.lock(frame.uTime.value - Math.max(0, c.armLag) * b.arm);

    region.place(centre);
    _warp.radius = this.fieldRadius();
    _warp.core = saturate(c.fieldCore);
    _warp.strength = saturate(c.fieldStrength) * b.arm;
    _warp.rate = b.rate;
    region.sync(_warp);
  }

  /** The hull: its radius is its scale, read again every frame. */
  private syncGlass(centre: THREE.Vector3): void {
    const c = settings.stasisfield;
    const b = this.b;
    const radius = this.fieldRadius() * Math.max(0.01, c.glassScale);

    const mesh = this.glass.object3D;
    mesh.position.copy(centre);
    mesh.position.y += c.glassLift;
    mesh.scale.set(radius, radius * Math.max(0.05, c.glassSquash), radius);
    // The anchor is still read by the falloff with distance.
    this.glass.setAnchor(mesh.position);

    _glass.strength = c.glassStrength * b.fade;
    _glass.power = c.glassPower;
    _glass.ripple = c.glassRipple;
    _glass.rippleScale = c.glassRippleScale * settings.global.noiseFrequency;
    _glass.rippleSpeed = c.glassRippleSpeed * settings.global.noiseSpeed;
    _glass.opacity = c.glassOpacity * b.fade;
    _glass.depthReject = c.glassDepthReject;
    _glass.depthFade = c.glassDepthFade;
    _glass.perspective = c.glassPerspective;
    _glass.perspectiveRef = c.glassPerspectiveRef;
    _glass.seed = this.seed;
    this.glass.update(_glass);
  }

  /** The lattice, on the field's clock instead of the cast's age: its front spreads, stops where
   * it had got to when the field shut, and finishes in a rush during the catch-up. */
  private syncLattice(interior: number): void {
    const c = settings.stasisfield;
    const g = settings.global;
    const b = this.b;

    _ground.centre = this.floorPoint(_floor);
    _ground.yaw = 0;
    _ground.height = c.latticeHeight;
    _ground.radius = this.fieldRadius() * Math.max(0.05, c.latticeScale);
    _ground.length = _ground.radius * 2;

    _ground.grow = saturate(interior / Math.max(0.02, c.latticeTime));
    _ground.recede = 0;
    _ground.progress = 1;
    _ground.inscribe = 1;
    _ground.ignite = 0;
    _ground.fade = b.fade;
    _ground.seed = this.seed;

    _ground.edge = c.latticeEdge;
    _ground.ragged = c.latticeRagged;
    _ground.raggedScale = c.latticeRaggedScale;
    _ground.warp = c.latticeWarp;

    _ground.relief = c.latticeRelief;
    _ground.normalStep = c.latticeNormalStep;
    _ground.ambient = c.latticeAmbient;
    _ground.wrap = c.latticeWrap;
    _ground.specular = c.latticeSpecular;
    _ground.gloss = c.latticeGloss;
    _ground.parallax = c.latticeParallax;

    _ground.cell = c.latticeCell;
    _ground.seam = c.latticeSeam;
    _ground.thickness = c.latticeThickness;
    _ground.lift = c.latticeLift;
    _ground.depth = c.latticeDepth;
    _ground.sharp = c.latticeSharp;
    _ground.detail = c.latticeDetail;
    // The cells' own crawl, held to the rate the field holds everything else to.
    _ground.speed = c.latticeSpeed * b.rate;

    _ground.additive = false;
    _ground.emissive = c.latticeEmissive;
    _ground.opacity = c.latticeOpacity;
    _ground.depthFade = c.latticeDepthFade;
    _ground.colorBase = c.colorLatticeBase;
    _ground.colorEdge = c.colorLatticeEdge;
    _ground.colorGlow = c.colorLatticeGlow;
    _ground.colorDeep = c.colorLatticeDeep;

    _ground.noiseStrength = g.noiseStrength;
    _ground.noiseFrequency = g.noiseFrequency;
    _ground.noiseSpeed = g.noiseSpeed;
    _ground.opacityScale = g.opacity;

    this.lattice.update(_ground);
  }

  /** Both particle systems, coloured and scaled again every frame. */
  private syncParticles(): void {
    const c = settings.stasisfield;
    const g = settings.global;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = c.moteOpacity * g.opacity;
    this.motes.uniforms.uGlow.value = c.moteGlow * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.haze.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.haze.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.haze.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.haze.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.haze.uniforms.uSpeedScale.value = c.dustSpeed * g.particleSpeed;
    this.haze.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.haze.uniforms.uTurbulence.value = 0.3 * g.turbulence;
  }

  /** The seed leaving the caster's hand: almost nothing. */
  private castFx(): void {
    const c = settings.stasisfield;
    const g = settings.global;
    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.25 * g.explosionIntensity;
  }

  /** The trickle of dust into the field, and the haze under it. Motes start in a shell at the
   * rim, the one part of the field where things still crawl. `scale`: 0..1. */
  private fieldFx(dt: number, scale: number): void {
    const c = settings.stasisfield;
    const g = settings.global;
    const time = frame.uTime.value;
    const radius = this.fieldRadius();

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      const bearing = rand() * TAU;
      const pitch = Math.acos(randRange(-1, 1));
      const r = radius * randRange(1 - saturate(c.rimBand), 1);
      this.centrePoint(_pos);
      _pos.x += Math.sin(pitch) * Math.cos(bearing) * r;
      _pos.y += Math.cos(pitch) * r;
      _pos.z += Math.sin(pitch) * Math.sin(bearing) * r;
      // Never under the floor.
      _pos.y = Math.max(0.05, _pos.y);

      _emit.position = _pos;
      _emit.radius = radius * saturate(c.rimBand) * 0.35;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.9;
      _emit.spread = 1;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.65;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(moteCount, _emit);
    }

    const hazeCount = Math.round(this.hazeEmitter.tick(dt, c.dustRate * scale) * g.particleCount);
    if (hazeCount > 0) {
      const bearing = rand() * TAU;
      const r = radius * Math.sqrt(rand());
      this.floorPoint(_pos);
      _pos.x += Math.cos(bearing) * r;
      _pos.z += Math.sin(bearing) * r;
      _pos.y = 0.12;

      _emit.position = _pos;
      _emit.radius = radius * 0.15;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.dustSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.8;
      _emit.sizeVariance = 0.5;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.25;
      _emit.tint = null;
      _emit.time = time;
      this.haze.emit(hazeCount, _emit);
    }
  }

  onTravel(dt: number): void {
    this.resolveBeats(0);
    this.sync();
    // Emission comes in with the grip: the seed isn't a field yet.
    this.fieldFx(dt, this.b.arm);
    this.ctx.shake.rumble(settings.stasisfield.rumble * settings.global.cameraShake, dt);
  }

  /** The field shuts: the one frame in the cast that punches. */
  onImpact(): void {
    const c = settings.stasisfield;
    const g = settings.global;
    const time = frame.uTime.value;

    // The hold instant stops following the clock. It's read back off the region (with the lag
    // the arming had built up): stamping it afresh would jerk the inside forward.
    this.holdClock = this.region ? this.region.hold : frame.uTime.value;

    this.resolveBeats(0);
    this.centrePoint(_pos);

    // A pressure shell: the burst with the least body in it.
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.snapBurstSize * 0.25,
      endRadius: c.snapBurstSize * g.explosionIntensity,
      life: 0.45,
      intensity: c.snapBurstIntensity,
      opacity: 0.7,
      fresnel: 2.6,
      displace: 0.25,
      squash: 0.9,
      colorA: getColor(c.colorSnapA),
      colorB: getColor(c.colorSnapB),
      colorC: getColor(c.colorSnapC),
    });

    // One ring on the floor at the boundary.
    this.floorPoint(_floor);
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _floor, {
      radius: c.snapRingRadius * g.explosionIntensity,
      life: 0.5,
      width: 0.04,
      intensity: c.snapRingIntensity,
      colorA: getColor(c.colorRingA),
      colorB: getColor(c.colorRingB),
    });

    // A last gasp of dust for the field to catch.
    const radius = this.fieldRadius();
    this.centrePoint(_centre);
    _emit.position = _centre;
    _emit.radius = radius * 0.9;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.moteSpeed * 2.5;
    _emit.speedVariance = 0.8;
    _emit.spread = 1;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.7;
    _emit.life = c.moteLifetime;
    _emit.lifeVariance = 0.45;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.motes.emit(Math.round(c.snapMotes * g.particleCount), _emit);

    _emit.position = this.floorPoint(_floor);
    _emit.radius = radius * 0.7;
    _emit.speed = c.dustSpeed * 1.6;
    _emit.spread = 0.95;
    _emit.size = 1.1;
    _emit.life = c.dustLifetime;
    _emit.spin = 0.3;
    this.haze.emit(Math.round(c.snapDust * g.particleCount), _emit);

    this.ctx.shake.add(c.snapShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorSnapFlash), c.snapFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.9 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.stasisfield;
    const g = settings.global;

    // The catch-up, on the first frame of the fade: the frame the inside's clock starts moving
    // again.
    if (t > 1 && !this.released) {
      this.released = true;
      this.releaseFx();
    }

    this.resolveBeats(t);
    this.sync();

    // While it's shut it keeps drawing dust in at the rim; once it lets go there's nothing left
    // to catch.
    this.fieldFx(dt, t <= 1 ? 1 : 1 - this.b.release);

    if (t <= 1) this.ctx.shake.rumble(c.rumble * 0.5 * g.cameraShake, dt);
  }

  /** The field lets go, and the held seconds arrive at once. */
  private releaseFx(): void {
    const c = settings.stasisfield;
    const g = settings.global;

    this.centrePoint(_pos);
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.releaseBurstSize * 0.3,
      endRadius: c.releaseBurstSize * g.explosionIntensity,
      life: 0.6,
      intensity: c.releaseBurstIntensity,
      opacity: 0.6,
      fresnel: 2.2,
      displace: 0.35,
      colorA: getColor(c.colorReleaseA),
      colorB: getColor(c.colorReleaseB),
      colorC: getColor(c.colorReleaseC),
    });

    this.ctx.shake.add(c.releaseShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorReleaseFlash), c.releaseFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  onDestroy(): void {
    this.region = this.region?.release() ?? null;
    this.holdClock = -1;
    this.released = false;
    this.glass.visible = false;
    this.lattice.setVisible(false);
    this.b.arm = 0;
    this.b.fade = 0;
    this.b.rate = 1;
    this.b.release = 0;
  }

  dispose(): void {
    this.glass.dispose();
    this.hullGeometry.dispose();
    this.lattice.dispose();
    super.dispose();
  }
}
