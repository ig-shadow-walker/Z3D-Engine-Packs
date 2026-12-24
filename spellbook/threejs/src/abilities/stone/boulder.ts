// Rolling Ruin: a boulder rolls down the cast line gouging a rut, and breaks apart on arrival.
//
// The rock is one rolling Projectile body with no trail: what it leaves behind is the rut, a
// ground field fed a force sample every step of the cast. Where it is pressing and how hard
// come off the projectile each frame and drive the dust, the chips and the rumble. At the end
// of the line it is swapped for a ShatterField burst of cut rock that carries on down the line.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { createAsteroidGeometry } from "../../geometry";
import { Easing, clamp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { FlightMode, Projectile, Stagger, projectileParams } from "../../vfx/projectile";
import { ShatterField, ShatterLayout, shatterParams, type ShatterLook } from "../../vfx/shatter_field";

const TAU = Math.PI * 2;

/** Contact samples the rut can hold. */
const RUT_MARKS = 16;
/** Shapes of broken rock. */
const CHUNK_VARIANTS = 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _contact = new THREE.Vector3();
const _inherit = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _flight = projectileParams();
const _rut = groundFieldParams();
const _debris = shatterParams();
_debris.origin = new THREE.Vector3();
_debris.direction = new THREE.Vector3();
_debris.side = new THREE.Vector3();
const _look: ShatterLook = {
  colorA: new THREE.Color(),
  colorB: new THREE.Color(),
  colorEdge: new THREE.Color(),
  colorScene: new THREE.Color(),
};

export default class Boulder extends Ability {
  private rockMaterial!: THREE.MeshStandardMaterial;
  private body!: Projectile;
  /** The rut it gouges. */
  private rut!: GroundField;
  /** What it breaks into. */
  private chunks!: ShatterField;
  /** The plume off the contact patch. */
  private dust!: ParticleSystem;
  /** Chips of floor spat backwards out from under it. */
  private chips!: ParticleSystem;
  private dustEmitter!: RateEmitter;
  private chipEmitter!: RateEmitter;
  private shattered = false;
  /** Rolled per cast. */
  private seed = 0;
  /** The rut's samples, and the fraction of the cast each was taken at. */
  private markSlots: (THREE.Vector4 | null)[] = new Array(RUT_MARKS).fill(null);
  private markU = new Float32Array(RUT_MARKS);
  private markCount = 0;
  private markedU = 0;

  createShaders(): void {
    this.rockMaterial = new THREE.MeshStandardMaterial({ color: 0x6e6455, roughness: 0.95, metalness: 0.02, flatShading: true });

    this.body = new Projectile(this, {
      capacity: 1,
      geometry: () => this.rockGeometry(),
      // The shape settings move real vertices (the silhouette and the shadow have to see
      // them), so a change rebuilds the rock.
      shapeKey: () => this.shapeKey(),
      material: this.rockMaterial,
      // No trail: a rock is not on fire.
      trail: false,
      renderOrder: 2,
      castShadow: true,
      name: "Boulder",
    });

    // A gouge is a hole: it shades the floor, never lights it.
    this.rut = new GroundField(this.group, { mode: GroundMode.RUT, marks: RUT_MARKS, additive: false, depthTest: true, name: "BoulderRut" });
    this.rut.setVisible(false);

    this.chunks = new ShatterField(this, {
      geometry: (variant) => this.chunkGeometry(variant),
      variants: CHUNK_VARIANTS,
      capacity: 160,
      additive: false,
      depthWrite: true,
      renderOrder: 2,
      castShadow: true,
      receiveShadow: true,
      name: "boulder.chunks",
    });
  }

  /** The rock, from the shape settings. */
  private rockGeometry(): THREE.BufferGeometry {
    const c = settings.boulder;
    return createAsteroidGeometry({
      seed: 6.1,
      detail: clamp(Math.round(c.rockDetail), 0, 3),
      lumpiness: c.rockLumps,
      noiseScale: c.rockLumpScale,
      roughness: c.rockRough,
      cuts: Math.round(c.rockCuts),
      cutDepth: c.rockCutDepth,
      craters: Math.round(c.rockCraters),
      craterDepth: c.rockCraterDepth,
    });
  }

  /** The same rock, cut: enough deep planar slices off a lumpy sphere leave a wedge with flat
   * fracture faces, which is what a boulder breaks into. */
  private chunkGeometry(variant: number): THREE.BufferGeometry {
    const c = settings.boulder;
    return createAsteroidGeometry({
      seed: 21.7 + variant * 13.3,
      // Low subdivision on purpose: a heavily sliced rock at detail 2 rounds itself back off
      // into a pebble, and these have to keep their corners.
      detail: 1,
      lumpiness: c.rockLumps * 0.8,
      noiseScale: c.rockLumpScale * 1.6,
      roughness: c.rockRough,
      cuts: 9 + variant * 2,
      cutDepth: 0.55,
      craters: 1,
    });
  }

  /** Names the settings the rock's shape is made from. */
  private shapeKey(): string {
    const c = settings.boulder;
    return `${Math.round(c.rockDetail)}|${c.rockLumps.toFixed(3)}|${c.rockLumpScale.toFixed(3)}|${c.rockRough.toFixed(3)}|${Math.round(c.rockCuts)}|${c.rockCutDepth.toFixed(3)}|${Math.round(c.rockCraters)}|${c.rockCraterDepth.toFixed(3)}`;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Not additive: dust thrown up by something heavy has to hide what's behind it, or the
    // rock reads as travelling through a fog rather than making one.
    this.dust = particles.get("boulder.dust", { capacity: 2600, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.dust.uniforms.uDrag.value = 2.0;
    this.dust.uniforms.uEndSize.value = 3.0;
    this.dust.uniforms.uSizeIn.value = 0.1;
    this.dust.uniforms.uFadeIn.value = 0.12;
    this.dust.uniforms.uFadeOut.value = 0.36;

    this.chips = particles.get("boulder.chips", { capacity: 2200, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.chips.uniforms.uDrag.value = 0.22;
    this.chips.uniforms.uEndSize.value = 0.85;
    this.chips.uniforms.uFadeOut.value = 0.74;

    this.dustEmitter = new RateEmitter();
    this.chipEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.body.count + this.chunks.count;
  }

  get impactDuration(): number {
    const c = settings.boulder;
    return Math.max(0.3, (c.debrisLifetime + c.holdTime) * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.2, settings.boulder.rutFadeTime);
  }

  /** The rock's radius, metres. */
  get rockRadius(): number {
    return Math.max(0.05, settings.boulder.radius);
  }

  /** Metres a second down the line, now. */
  get rollSpeed(): number {
    return this.speedAt(this.u);
  }

  private speedAt(u: number): number {
    const c = settings.boulder;
    const curve = Math.max(0.05, c.pathCurve);
    const base = c.speed * settings.global.speed;
    return base * curve * Math.pow(Math.max(u, 1e-4), curve - 1);
  }

  /** How hard it is pressing, 0 to 1. */
  get contactLoad(): number {
    return this.loadAt(this.u);
  }

  private loadAt(u: number): number {
    const c = settings.boulder;
    const ratio = this.speedAt(u) / Math.max(0.1, c.loadSpeed);
    return saturate(Math.pow(saturate(ratio), Math.max(0.05, c.loadCurve)) * c.loadPeak);
  }

  /** How far down the track it is, 0 to 1. */
  get trackProgress(): number {
    return this.trackAt(this.u);
  }

  private trackAt(u: number): number {
    return saturate(Math.pow(saturate(u), Math.max(0.05, settings.boulder.pathCurve)));
  }

  onSpawn(): void {
    this.dustEmitter.reset();
    this.chipEmitter.reset();
    this.seed = rand() * 100;
    this.shattered = false;
    this.markedU = 0;
    this.markCount = 0;
    this.markSlots.fill(null);

    this.body.reset();
    this.body.roll(this.seed);
    this.chunks.clear();
    this.rut.clearMarks();
    this.rut.setVisible(false);

    this.sync(1);
    this.muzzleFx();
  }

  /** One frame of the whole spell. */
  private sync(fade: number): void {
    const c = settings.boulder;
    const g = settings.global;

    // The flight. No `align` and no `spin`: either would put a second rotation on top of the
    // rolling one and the contact point would stop being at rest.
    _flight.mode = FlightMode.ROLL;
    _flight.stagger = Stagger.NONE;
    _flight.count = this.shattered ? 0 : 1;
    _flight.radius = this.rockRadius;
    _flight.sizeJitter = 0;
    _flight.stretch = 1;
    _flight.flash = c.flash;

    _flight.handForward = c.handForward;
    _flight.handSide = c.handSide;
    _flight.spreadSide = 0;
    _flight.spreadForward = 0;

    _flight.pathCurve = c.pathCurve;
    // It is on the floor: a rolling body that lofts is a bounce.
    _flight.apex = 0;
    _flight.load = this.contactLoad;
    _flight.linger = 0;
    _flight.sink = 0;

    const flightTime = Math.max(0.05, this.length / Math.max(0.2, c.speed * g.speed));
    _flight.flightTime = flightTime;
    _flight.speedJitter = 0;
    _flight.lead = 0;
    _flight.window = 0;

    this.body.setBasis(this.origin, this.direction, this.side, this.length);
    // The clock is the cast's own front, not the wall clock.
    this.body.update(this.u * flightTime, _flight);

    // Where it is pressing.
    if (!this.shattered && this.body.count > 0) _contact.copy(this.body.contact);

    this.syncRut(fade);
    this.syncChunks(fade);

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = c.dustSpeed * g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;

    this.chips.setGradient(getColor(c.colorChipA), getColor(c.colorChipB), getColor(c.colorChipC), getColor(c.colorChipD));
    this.chips.uniforms.uGravity.value.set(0, c.chipGravity, 0);
    this.chips.uniforms.uSizeScale.value = c.chipSize * g.particleSize * 7;
    this.chips.uniforms.uLifeScale.value = g.particleLifetime;
    this.chips.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chips.uniforms.uOpacity.value = g.opacity;

    this.rockMaterial.color.copy(getColor(c.colorRock));
  }

  private syncRut(fade: number): void {
    const c = settings.boulder;
    const g = settings.global;

    // Every sample already on the floor is worked out again: the fraction of the cast it was
    // taken at is the event, and where that is along the track and how hard the body was
    // pressing there follow the live settings.
    for (let i = 0; i < this.markCount; i++) {
      const slot = this.markSlots[i];
      if (!slot) continue;
      const u = this.markU[i];
      slot.y = this.trackAt(u);
      slot.w = this.loadAt(u);
    }

    const p = _rut;
    p.centre = _centre.copy(this.origin).addScaledVector(this.direction, c.handForward);
    p.yaw = Math.atan2(this.direction.x, this.direction.z);
    p.height = c.rutHeight;
    // (Only sizes the quad in a rut.)
    p.radius = Math.max(0.2, c.rutWidth * 3);
    p.length = Math.max(0.5, this.length - c.handForward);
    p.progress = this.trackProgress;
    p.grow = 1;
    p.recede = 0;
    p.fade = fade;
    p.seed = this.seed;

    p.edge = c.rutEdge;
    p.ragged = c.rutRagged;
    p.raggedScale = c.rutRaggedScale;
    p.warp = c.rutWarp;

    p.relief = c.rutRelief;
    p.normalStep = c.rutNormalStep;
    p.ambient = c.rutAmbient;
    p.wrap = c.rutWrap;
    p.specular = c.rutSpecular;
    p.gloss = c.rutGloss;
    p.parallax = c.rutParallax;

    p.width = c.rutWidth;
    p.depth = c.rutDepth;
    p.sharp = c.rutSharp;
    p.detail = c.rutChatterDepth;
    // The pitch of the chatter is the body's own circumference: grow the boulder and the
    // marks it prints get further apart.
    p.cell = Math.max(0.05, TAU * this.rockRadius * c.rutChatter);
    p.lift = c.rutSpoil;
    p.thickness = c.rutSpoilWidth;
    p.seam = c.rutSampleBlend;
    // The track's own lateral drift.
    p.swirl = c.rutDrift;
    p.speed = 1;
    p.flow = 0;
    p.windAngle = 0;

    p.additive = false;
    p.emissive = c.rutEmissive;
    p.opacity = c.rutOpacity;
    p.depthFade = c.rutDepthFade;
    p.colorBase = c.colorRutBase;
    p.colorEdge = c.colorRutEdge;
    p.colorGlow = c.colorRutChurn;
    p.colorDeep = c.colorRutDeep;

    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;

    this.rut.update(p);
    this.rut.setVisible(fade > 0.004 && this.trackProgress > 0.001);
  }

  private syncChunks(fade: number): void {
    const c = settings.boulder;
    const g = settings.global;
    const p = _debris;

    p.layout = ShatterLayout.LINE;
    p.origin!.copy(this.origin);
    p.direction!.copy(this.direction);
    p.side!.copy(this.side);
    p.length = this.length;
    p.width = this.rockRadius;
    p.spawnRadius = this.rockRadius * c.debrisScatter;
    p.spawnHeight = this.rockRadius * c.debrisHeight;

    p.speed = c.debrisSpeed;
    p.speedJitter = c.debrisSpeedJitter;
    p.spread = c.debrisSpread;
    p.upBias = c.debrisUp;
    // What it was doing when it stopped: a burst with an inherited velocity and a low spread
    // is a thing that shattered.
    p.inherit = _inherit.copy(this.direction).multiplyScalar(this.rollSpeed);
    p.inheritScale = c.debrisInherit;

    p.gravity = c.debrisGravity;
    p.drag = c.debrisDrag;

    p.size = c.debrisSize;
    p.sizeJitter = c.debrisSizeJitter;
    p.shrink = c.debrisShrink;
    p.shrinkPower = c.debrisShrinkPower;
    p.spin = c.debrisSpin;
    p.spinJitter = c.debrisSpinJitter;

    p.lifetime = c.debrisLifetime * g.lifetime;

    p.floor = 0;
    p.floorSpin = c.debrisFloorSpin;
    p.randomness = g.randomness;

    _look.colorA!.copy(getColor(c.colorChunkA));
    _look.colorB!.copy(getColor(c.colorChunkB));
    _look.colorEdge!.copy(getColor(c.colorChunkEdge));
    _look.colorScene!.copy(getColor(c.colorChunkTint));
    _look.opacity = fade * g.opacity;
    _look.glow = c.chunkGlow * g.glow;
    _look.rim = c.chunkRim * g.fresnel;
    _look.rimPower = c.chunkRimPower;
    _look.shade = c.chunkShade;
    _look.ambient = c.chunkAmbient;
    _look.fadeStart = c.chunkFadeStart;
    _look.soft = c.chunkSoft;
    _look.sceneMix = 0;
    _look.refract = 0;
    _look.saturation = 0;
    this.chunks.sync(_look);

    this.chunks.update(this.age, p);
  }

  /** Posts a contact sample at `u` of the cast. */
  private postSample(u: number): void {
    if (this.markCount >= RUT_MARKS) return;
    const index = this.markCount++;
    this.markU[index] = saturate(u);
    this.markSlots[index] = this.rut.mark(0, this.trackAt(u), this.age, this.loadAt(u));
  }

  /** The burst where the rock is thrown down. */
  private muzzleFx(): void {
    const c = settings.boulder;
    const g = settings.global;

    _pos.copy(this.origin).addScaledVector(this.direction, c.handForward);
    _pos.y = this.rockRadius * 0.4;

    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.muzzleSize * 0.3,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.5,
      intensity: c.muzzleIntensity,
      opacity: 0.7,
      fresnel: 1.1,
      displace: 0.6,
      squash: 0.5,
      colorA: getColor(c.colorDustB),
      colorB: getColor(c.colorDustA),
      colorC: getColor(c.colorRock),
    });

    _emit.position = _pos;
    _emit.radius = this.rockRadius * 0.8;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(-0.4).setY(1).normalize();
    _emit.speed = c.chipSpeed * 0.7;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.7;
    _emit.life = c.chipLifetime * 0.7;
    _emit.lifeVariance = 0.5;
    _emit.spin = 8;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.chips.emit(Math.round(12 * g.particleCount), _emit);

    this.lightBoost = c.lightIntensity * 0.4 * g.explosionIntensity;
  }

  /** Dust and chips off the contact patch, as hard as it is pressing. */
  private contactFx(dt: number, load: number): void {
    const c = settings.boulder;
    const g = settings.global;
    const time = frame.uTime.value;

    const dustCount = Math.round(this.dustEmitter.tick(dt, c.dustRate * load) * g.particleCount);
    if (dustCount > 0) {
      _pos.copy(_contact);
      _pos.y = c.dustHeight;
      _emit.position = _pos;
      _emit.radius = this.rockRadius * 0.9;
      // Behind and up: the plume is what the rock has already run over.
      _emit.direction = _dir.copy(this.direction).multiplyScalar(-c.dustBack).setY(1).normalize();
      _emit.speed = c.dustSpeed;
      _emit.speedVariance = 0.75;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.75;
      _emit.sizeVariance = 0.5;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.5;
      _emit.tint = null;
      _emit.time = time;
      this.dust.emit(dustCount, _emit);
    }

    const chipCount = Math.round(this.chipEmitter.tick(dt, c.chipRate * load) * g.particleCount);
    if (chipCount > 0) {
      _pos.copy(_contact);
      _pos.y = 0.04;
      _emit.position = _pos;
      _emit.radius = this.rockRadius * 0.7;
      // Spat out sideways off the contact patch, alternating sides, with a little backspin:
      // the spray a wheel throws.
      const sign = rand() < 0.5 ? 1 : -1;
      _emit.direction = _dir.copy(this.side).multiplyScalar(sign * c.chipSpray).addScaledVector(this.direction, -c.chipBack).setY(1).normalize();
      _emit.speed = c.chipSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 0.6;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.75;
      _emit.life = c.chipLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 10;
      _emit.tint = null;
      _emit.time = time;
      this.chips.emit(chipCount, _emit);
    }
  }

  onTravel(dt: number): void {
    const c = settings.boulder;
    const g = settings.global;

    this.sync(1);

    // Straight off the projectile on the frame it worked them out.
    const load = this.body.contactLoad;

    // A contact sample every `1 / rutSamples` of the cast, not of the track: the two differ by
    // `pathCurve`, and stepping in the cast fraction lets that curve stay live.
    const step = 1 / clamp(Math.round(c.rutSamples), 1, RUT_MARKS);
    while (this.u - this.markedU >= step) {
      this.markedU += step;
      this.postSample(this.markedU);
    }

    // The light rides with the rock, low, so the dust it is making catches it.
    this.position.y = c.lightHeight;

    this.contactFx(dt, load);

    // Rumble the whole way, by how fast it is going.
    this.ctx.shake.rumble(c.rumble * saturate(this.rollSpeed / Math.max(0.1, c.loadSpeed)) * g.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.boulder;
    const g = settings.global;
    const time = frame.uTime.value;

    // The last sample, at the very end of the track, so the rut's head is filled in.
    this.postSample(1);
    this.markedU = 1;

    this.pointAt(1, _pos);
    _contact.copy(_pos).setY(0);
    _pos.y = this.rockRadius;

    // It breaks. `along = 1` puts the fragments at the far end of the line and the inherited
    // velocity carries them on down it, so the pile ends up in front of where the rock stopped.
    this.chunks.burst(this.age, Math.round(c.debrisCount * g.particleCount), 1, 0);
    this.shattered = true;

    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.burstSize * 0.3,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.8,
      intensity: c.burstIntensity,
      opacity: 0.85,
      fresnel: 1.1,
      displace: 0.7,
      squash: 0.55,
      colorA: getColor(c.colorDustB),
      colorB: getColor(c.colorDustA),
      colorC: getColor(c.colorRock),
    });

    this.ctx.decals.spawn(DecalType.CRACK, _contact, {
      radius: c.crackRadius,
      life: c.crackLife,
      width: c.crackWidth,
      intensity: c.crackIntensity,
      colorA: getColor(c.colorRutDeep),
      colorB: getColor(c.colorRutChurn),
      height: 0.014,
    });
    this.ctx.decals.spawn(DecalType.DUSTRING, _contact, {
      radius: c.impactDust,
      life: c.crackLife * 0.5,
      intensity: 0.6,
      colorA: getColor(c.colorDustA),
      colorB: getColor(c.colorDustB),
      height: 0.01,
    });

    _emit.position = _pos;
    _emit.radius = this.rockRadius;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.5).setY(1).normalize();
    _emit.speed = c.chipSpeed * 1.8;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.13;
    _emit.sizeVariance = 0.8;
    _emit.life = c.chipLifetime * 1.3;
    _emit.lifeVariance = 0.5;
    _emit.spin = 12;
    _emit.tint = null;
    _emit.time = time;
    this.chips.emit(Math.round(c.burstChips * g.particleCount), _emit);

    _emit.radius = this.rockRadius * 1.6;
    _emit.speed = c.dustSpeed * 1.9;
    _emit.spread = 1.0;
    _emit.size = 1.1;
    _emit.life = c.dustLifetime * 1.2;
    _emit.spin = 0.6;
    this.dust.emit(Math.round(c.burstDust * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.4 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.boulder;

    // `t` runs 0 to 1 while the pieces are flying, then 1 to 2 while the rut goes.
    const fade = t <= 1 ? 1 : 1 - Easing.inQuad(saturate(t - 1));
    this.sync(fade);
    this.pointAt(1, this.position).setY(c.lightHeight);

    // Dust keeps rolling off the pile for a moment after it lands, then stops.
    const settle = this.phase === AbilityPhase.IMPACT ? 1 - saturate(t / 0.6) : 0;
    if (settle > 0.001) this.contactFx(dt, settle * c.settleDust);

    this.ctx.shake.rumble(c.settleRumble * fade * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.shattered = false;
    this.markedU = 0;
    this.markCount = 0;
    this.markSlots.fill(null);
    this.body.reset();
    this.chunks.clear();
    this.rut.clearMarks();
    this.rut.setVisible(false);
  }

  dispose(): void {
    this.body.dispose();
    this.rut.dispose();
    this.chunks.dispose();
    this.rockMaterial.dispose();
    super.dispose();
  }
}
