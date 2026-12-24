// Starfall: a rain of cold light called onto a far circle. The call sweeps out to the circle and
// inscribes it on the floor, the rain drops stars into it on staggered timers, and the fade lets
// the last rings weather off the stone.
//
// Every star leaves the same place, `skyBack` metres behind the caster and `skyHeight` up, and
// lands somewhere on the disc: their trails fan out of one knot in the sky, which reads as depth
// above the camera. A cast keeps a seed, whether the first star has landed, and one timestamp an
// impact (in the floor's marks); every metre is read from the settings each frame.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { Easing, hash11, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { FlightMode, Projectile, Stagger, projectileParams } from "../../vfx/projectile";
import starWesl from "./starfall.wesl?raw";

/** The most stars a call. */
const MAX_STARS = 40;
/** How many impacts the floor carries at once (the oldest are replaced). */
const FLOOR_MARKS = 16;
/** Facets around the body. Five reads as a shard; eight reads as a pill. */
const STAR_SIDES = 5;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _hand = new THREE.Vector3();
/** Filled from `settings.starfall` every frame and handed to the modules. */
const _flight = projectileParams();
const _ground = groundFieldParams();

/**
 * One star: a faceted spindle in unit space, nose at y = 1 and tail at y = -1, a unit across.
 * The widest ring sits just behind the nose, so the body itself has a direction.
 */
function createStarGeometry(): THREE.BufferGeometry {
  const sides = STAR_SIDES;
  // Heights and radii.
  const rings = [
    [-1.0, 0.0],
    [-0.55, 0.42],
    [0.1, 1.0],
    [0.45, 0.78],
    [1.0, 0.0],
  ];

  const angles: number[] = [];
  for (let i = 0; i < sides; i++) {
    // Jittered once and shared by every ring, so the facets stay straight edges down the body.
    const jitter = (hash11(i * 7.31 + 3.7) - 0.5) * ((Math.PI * 2) / sides) * 0.4;
    angles.push((i / sides) * Math.PI * 2 + jitter);
  }

  const ringPoints = rings.map(([y, r], ringIndex) =>
    angles.map((angle, i) => {
      const wobble = 1 + (hash11(ringIndex * 13.9 + i * 5.1) - 0.5) * 0.22;
      const rr = r * wobble;
      return [Math.cos(angle) * rr, y, Math.sin(angle) * rr];
    }),
  );

  const positions: number[] = [];
  const push = (p: number[]) => positions.push(p[0], p[1], p[2]);
  for (let ring = 0; ring < ringPoints.length - 1; ring++) {
    const lower = ringPoints[ring];
    const upper = ringPoints[ring + 1];
    for (let i = 0; i < sides; i++) {
      const j = (i + 1) % sides;
      push(lower[i]); push(lower[j]); push(upper[i]);
      push(lower[j]); push(upper[j]); push(upper[i]);
    }
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  // Separate triangles with a normal a face: crisp facets.
  geometry.computeVertexNormals();
  return geometry;
}

export default class Starfall extends Ability {
  private stars!: Projectile;
  /** Every impact ring, in one quad. */
  private floorField!: GroundField;
  /** Chips of light thrown out of an impact. */
  private sparks!: ParticleSystem;
  /** Slow cold motes: released by an impact, and shed by every star still in the air. */
  private motes!: ParticleSystem;
  /** Floor dust: the one grey thing, so the impacts read as hitting stone. */
  private dust!: ParticleSystem;
  private sparkleEmitter!: RateEmitter;
  /** Rolled per cast, so two calls never fill the circle in one order. */
  private seed = 0;
  /** Has any star landed yet? The screen flash fires once, on the first. */
  private struck = false;
  /** Stars drawn on the last sync. */
  private live = 0;

  createShaders(): void {
    this.stars = new Projectile(this, {
      geometry: createStarGeometry,
      shape: (geometry) => ({
        name: "Starfall:stars",
        source: starWesl,
        geometry,
        blend: "add",
        doubleSided: true,
        uniforms: {
          uColorCore: getColor("#ffffff").clone(), uColorEdge: getColor("#c0d8ff").clone(), uColorDeep: getColor("#3a5fd0").clone(),
          uGlow: 2.6, uOpacity: 1, uRim: 2.2, uHeat: 1.6, uFacet: 0.55, uFacetScale: 9,
          uGlobalGlow: 1, uShaderIntensity: 1,
        },
      }),
      capacity: MAX_STARS,
      trail: true,
      trailNodes: 32,
      trailAdditive: true,
      renderOrder: 12,
      name: "Starfall",
    });

    // Additive: a star leaves light on the floor rather than a stain.
    this.floorField = new GroundField(this.group, { mode: GroundMode.POCK, marks: FLOOR_MARKS, additive: true, depthTest: true, name: "Starfall:floor" });
    this.floorField.setVisible(false);

    _ground.centre = _centre;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Stretched along their velocity under gravity, so they don't read as a round pop.
    this.sparks = particles.get("starfall.sparks", { capacity: 1400, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.3;
    this.sparks.uniforms.uEndSize.value = 0.2;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.03;
    this.sparks.uniforms.uFadeOut.value = 0.45;

    this.motes = particles.get("starfall.motes", { capacity: 1400, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 1.5;
    this.motes.uniforms.uEndSize.value = 0.18;
    this.motes.uniforms.uSizeIn.value = 0.05;
    this.motes.uniforms.uFadeIn.value = 0.07;
    this.motes.uniforms.uFadeOut.value = 0.42;

    // Not additive, so it really hides what's behind it.
    this.dust = particles.get("starfall.dust", { capacity: 900, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.dust.uniforms.uDrag.value = 2.0;
    this.dust.uniforms.uEndSize.value = 2.6;
    this.dust.uniforms.uSizeIn.value = 0.12;
    this.dust.uniforms.uFadeIn.value = 0.18;
    this.dust.uniforms.uFadeOut.value = 0.34;

    this.sparkleEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.live;
  }

  /** The rain holds for `lifetime`: every arrival should land inside it. */
  get impactDuration(): number {
    return Math.max(0.05, settings.starfall.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.starfall.fadeTime);
  }

  /** A cold twinkle: two sines at rates that don't repeat on a beat, mostly near full with an
   * occasional dip. */
  lightShimmer(): number {
    const c = settings.starfall;
    const rate = Math.max(0.05, c.lightTwinkleSpeed);
    const wave = Math.sin(this.age * rate * 2.399) * Math.sin(this.age * rate * 1.111);
    return 1 - saturate(c.lightTwinkle) * 0.5 * (1 - wave);
  }

  /** The centre of the circle the stars fall into. */
  private zoneCentre(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out);
  }

  /** Where the call leaves the caster. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.starfall;
    out.copy(this.origin).addScaledVector(this.direction, c.callForward);
    out.y = c.callHeight;
    return out;
  }

  /** The floor quad's yaw: its +Z runs downrange, the frame `mark()` takes its hits in. */
  private yaw(): number {
    return Math.atan2(this.direction.x, this.direction.z);
  }

  onSpawn(): void {
    this.sparkleEmitter.reset();
    this.floorField.clearMarks();
    this.floorField.setVisible(true);
    this.struck = false;
    this.live = 0;

    this.seed = rand() * 100;
    this.stars.roll(this.seed);

    this.sync(1);
    this.callFx();
  }

  /** The flight, from the live settings. Every key is written, the unused ones too. */
  private fillFlight(fade: number) {
    const c = settings.starfall;
    const g = settings.global;
    const p = _flight;
    const clock = Math.max(0.05, g.speed);

    p.mode = FlightMode.FALL;
    p.stagger = Stagger.HASH;
    p.count = Math.max(0, Math.min(MAX_STARS, Math.round(c.stars)));
    p.radius = c.starSize;
    p.sizeJitter = c.starSizeJitter;
    p.stretch = c.starStretch;
    p.align = c.starAlign;
    p.spin = c.starSpin;
    p.flash = c.starFlash;

    p.handForward = c.callForward;
    p.handSide = 0;
    p.handHeight = c.callHeight;
    p.fanWidth = 0;
    p.skyBack = c.skyBack;
    p.skyHeight = c.skyHeight;
    p.skyScatter = c.skyScatter;

    p.landHeight = c.spreadHeight;
    p.spreadSide = 0;
    p.spreadForward = 0;
    p.landInZone = true;
    p.zoneRadius = c.zoneRadius;
    p.zoneBias = c.zoneBias;

    // A star falls: it doesn't arc or weave.
    p.pathCurve = c.fallCurve;
    p.apex = 0;
    p.apexCurve = 1;
    p.weaveSide = 0;
    p.weaveUp = 0;
    p.weaveTurns = 1;
    p.weaveTurnsUp = 1;
    p.weavePhase = 0;
    p.weaveDecay = 1;

    // Divided by the global speed so the rain keeps pace with the front.
    p.flightTime = Math.max(0.02, c.fallTime / clock);
    p.speedJitter = c.fallJitter;
    p.lead = Math.max(0, c.starLead / clock);
    p.window = Math.max(0.01, c.starWindow / clock);
    p.fillBias = c.fillBias;
    p.fillScatter = c.fillScatter;
    p.hashCell = c.hashCell;
    p.linger = 0;
    p.sink = 0;
    p.load = 0;

    p.trailSpan = c.trailSpan;
    p.trailBurn = c.trailBurn;
    p.trailWidth = c.trailWidth;
    p.trailTaper = c.trailTaper;
    p.trailLift = c.trailLift;
    p.trailOpacity = c.trailOpacity * fade * g.opacity;
    p.trailGlow = c.trailGlow * g.glow;
    p.trailCore = c.trailCore;
    p.trailHeadBias = c.trailHeadBias;
    p.trailNoise = c.trailNoise * g.noiseStrength;
    p.trailNoiseScale = c.trailNoiseScale * g.noiseFrequency;
    p.trailNoiseSpeed = c.trailNoiseSpeed * g.noiseSpeed;
    p.trailSoftFade = c.trailSoftFade;

    return p;
  }

  /** The floor quad, from the live settings. */
  private fillGround(fade: number) {
    const c = settings.starfall;
    const g = settings.global;
    const p = _ground;

    p.centre = _centre;
    p.yaw = this.yaw();
    p.height = c.fieldHeight;
    p.radius = c.zoneRadius;
    p.length = c.zoneRadius * 2;
    // The circle inscribes itself as the call sweeps out to it, then holds.
    p.grow = this.phase === AbilityPhase.TRAVEL ? saturate(this.u) : 1;
    p.recede = 0;
    p.progress = 1;
    p.inscribe = 1;
    p.ignite = 0;
    p.fade = fade;
    p.seed = this.seed;

    p.edge = c.fieldEdge;
    p.ragged = c.fieldRagged;
    p.raggedScale = c.fieldRaggedScale;
    p.warp = c.fieldWarp;

    p.relief = c.fieldRelief;
    p.normalStep = 0.05;
    p.ambient = 0.3;
    p.wrap = 0.45;
    p.specular = c.fieldSpecular;
    p.gloss = c.fieldGloss;
    p.parallax = 0.2;

    p.cell = 0.5;
    p.cellJitter = 0.8;
    p.seam = 0.05;
    p.thickness = c.ringThickness;
    p.lift = c.ringRim;
    p.depth = c.ringDepth;
    p.width = 0.5;
    p.sharp = 0.5;
    p.detail = c.ringDetail;
    p.swirl = 0;
    p.arms = 5;
    // How fast a crater digs itself in: run slow, a rim travelling outward. The ring.
    p.speed = c.ringDig;
    p.flow = 0;
    p.windAngle = 0;

    p.markLife = c.ringLife;
    p.markRadius = c.ringRadius;

    p.additive = true;
    p.emissive = c.fieldEmissive * g.glow;
    p.opacity = c.fieldOpacity;
    p.depthFade = 0.4;
    p.colorBase = c.colorFieldBase;
    p.colorEdge = c.colorFieldEdge;
    p.colorGlow = c.colorFieldGlow;
    p.colorDeep = c.colorFieldDeep;

    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;

    return p;
  }

  /** The live settings into the star material and the three particle systems. */
  private syncLook(fade: number): void {
    const c = settings.starfall;
    const g = settings.global;

    const u = this.stars.shape!.u;
    u.uColorCore.value.copy(getColor(c.colorStarCore));
    u.uColorEdge.value.copy(getColor(c.colorStarEdge));
    u.uColorDeep.value.copy(getColor(c.colorStarDeep));
    u.uGlow.value = c.starGlow * g.glow;
    u.uOpacity.value = c.starOpacity * fade * g.opacity;
    u.uRim.value = Math.max(0.05, c.starRim);
    u.uHeat.value = c.starHeat;
    u.uFacet.value = c.starFacet;
    u.uFacetScale.value = c.starFacets;
    u.uGlobalGlow.value = g.glow;
    u.uShaderIntensity.value = g.shaderIntensity;

    this.stars.setTrailColors(c.colorTrailA, c.colorTrailB, c.colorTrailC, c.colorTrailD);

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.starGlow * 0.5 * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
    this.sparks.uniforms.uTurbulence.value = 0.2 * g.turbulence;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = 0.9 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = c.dustSpeed * g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = 0.3 * g.turbulence;
  }

  /** One frame of the whole spell. `fade` is 1 while the rain is lit, falling to 0 as it lets go. */
  private sync(fade: number): void {
    const c = settings.starfall;

    this.zoneCentre(_centre);
    this.syncLook(fade);

    this.stars.setBasis(this.origin, this.direction, this.side, this.length);
    this.stars.update(this.age, this.fillFlight(fade));
    this.live = this.stars.count;

    // (Arrivals are raised by `update()` and not again, so they're used straight away.)
    for (let i = 0; i < this.stars.arrivalCount; i++) this.starImpact(this.stars.arrivals[i]);

    this.floorField.update(this.fillGround(fade));

    // The light sits over the circle until the first star lands, and then rides whichever one
    // landed last.
    if (!this.struck) {
      this.position.copy(_centre);
      this.position.y = Math.min(2, c.zoneRadius * 0.35);
    }
  }

  /** The flash at the caster's hand as the call goes up. */
  private callFx(): void {
    const c = settings.starfall;
    const g = settings.global;
    this.handPoint(_hand);

    this.ctx.bursts.spawn(BurstMode.AIR, _hand, {
      radius: c.callSize * 0.25,
      endRadius: c.callSize * g.explosionIntensity,
      life: 0.4,
      intensity: c.callIntensity,
      opacity: 0.85,
      fresnel: 1.7,
      displace: 0.4,
      colorA: getColor(c.colorCallA),
      colorB: getColor(c.colorCallB),
      colorC: getColor(c.colorCallC),
    });

    _emit.position = _hand;
    _emit.radius = 0.16;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.moteSpeed * 2.2;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.09;
    _emit.sizeVariance = 0.6;
    _emit.life = c.moteLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.motes.emit(Math.round(26 * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
  }

  /** One star has landed. */
  private starImpact(index: number): void {
    const c = settings.starfall;
    const g = settings.global;
    const time = frame.uTime.value;
    this.stars.landPoint(index, _pos);

    // The ring on the floor: the offset from the middle, turned into the quad's own frame and
    // divided by the radius, so the rings move out with the circle.
    const yaw = this.yaw();
    const cos = Math.cos(yaw);
    const sin = Math.sin(yaw);
    const ox = _pos.x - _centre.x;
    const oz = _pos.z - _centre.z;
    const radius = Math.max(0.05, c.zoneRadius);
    const strength = 0.7 + 0.3 * hash11(this.seed + index * 3.77);
    this.floorField.mark((cos * ox - sin * oz) / radius, (sin * ox + cos * oz) / radius, time, strength);

    // The shell.
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.shellSize * 0.2,
      endRadius: c.shellSize * g.explosionIntensity,
      life: Math.max(0.05, c.shellLife),
      intensity: c.shellIntensity,
      opacity: 0.8,
      fresnel: 1.8,
      displace: 0.35,
      squash: 0.72,
      colorA: getColor(c.colorShellA),
      colorB: getColor(c.colorShellB),
      colorC: getColor(c.colorShellC),
    });

    // Sparks, motes and dust.
    _emit.position = _pos;
    _emit.radius = 0.1;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.sparkSpeed;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.95;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.16;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sparkLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.sparks.emit(Math.round(c.sparkBurst * g.particleCount), _emit);

    _emit.radius = 0.24;
    _emit.speed = c.moteSpeed;
    _emit.spread = 1.0;
    _emit.size = 0.09;
    _emit.life = c.moteLifetime;
    _emit.spin = 0;
    this.motes.emit(Math.round(c.moteBurst * g.particleCount), _emit);

    _emit.radius = c.ringRadius * 0.8;
    _emit.speed = c.dustSpeed;
    _emit.spread = 0.85;
    _emit.size = 0.7;
    _emit.life = c.dustLifetime;
    _emit.spin = 0.35;
    this.dust.emit(Math.round(c.dustBurst * g.particleCount), _emit);

    // The room.
    this.position.copy(_pos);
    this.lightBoost = Math.min(60, this.lightBoost + c.lightPunch * g.explosionIntensity);
    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);

    // The screen flash fires once, for the first star: twenty-two of them is a strobe.
    if (!this.struck) {
      this.struck = true;
      this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    }
  }

  /** Glitter shed by the stars that are still falling. */
  private sparkleFx(dt: number): void {
    const c = settings.starfall;
    const g = settings.global;
    if (this.live <= 0) return;

    // A rate a star in the air, so the glitter follows the arrivals.
    const rate = c.sparkleRate * this.live;
    const count = Math.round(this.sparkleEmitter.tick(dt, rate) * g.particleCount);
    if (count <= 0) return;

    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.moteSpeed * 0.4;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.06;
    _emit.sizeVariance = 0.7;
    _emit.life = c.moteLifetime * 0.7;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;

    for (let i = 0; i < count; i++) {
      const slot = Math.floor(rand() * this.live);
      this.stars.slotPosition(slot, _pos);
      _emit.position = _pos;
      _emit.radius = c.starSize * 1.4;
      this.motes.emit(1, _emit);
    }
  }

  onTravel(dt: number): void {
    this.sync(1);
    this.sparkleFx(dt);
    this.ctx.shake.rumble(settings.starfall.rumble * settings.global.cameraShake * 0.4, dt);
  }

  // The call arriving isn't an event on the floor: the stars are already falling and each one
  // brings its own impact.
  onImpact(): void {}

  onFade(dt: number, t: number): void {
    // `t` runs 0 to 1 while the rain holds, then 1 to 2 while the light lets go. Cubic, so the
    // last rings hang on and then go.
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));
    this.sync(fade);
    this.sparkleFx(dt);
    this.ctx.shake.rumble(settings.starfall.rumble * settings.global.cameraShake * (t <= 1 ? 1 : 0), dt);
  }

  onDestroy(): void {
    this.stars.reset();
    this.floorField.clearMarks();
    this.floorField.setVisible(false);
    this.live = 0;
    this.struck = false;
  }

  dispose(): void {
    this.stars.dispose();
    this.floorField.dispose();
    super.dispose();
  }
}
