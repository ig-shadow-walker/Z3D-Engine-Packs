// Cinder Fall: a burning rock lobbed along the aimed line, heating up on the way in, which
// bursts where it lands, tears the floor open and throws its own shattered chunks about (the
// reference's MeteorAbility.js).
//
// A cast keeps only dice: one seed, one tumble axis and a few unitless rolls a chunk. The arc,
// the rock's size, the trail and the chunks' whole ballistic flight are worked out from the
// settings every frame, so a meteor already in the air follows them.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { RibbonGeometry, RibbonMode, createAsteroidGeometry } from "../../geometry";
import { createRockGeometry, meteorShape, placeRocks, syncMeteor, type RockPlace } from "../../materials/meteor";
import { fireHullReach, fireShape, syncFire } from "../../materials/volumetric_fire";
import { Easing, lerp, saturate, smoothstep } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import type { Shape } from "../../wesl";

/** The most debris chunks. */
const MAX_CHUNKS = 28;
/** Slot 0 is the meteor; 1.. are the chunks it breaks into. */
const SLOTS = MAX_CHUNKS + 1;
/** How many points along the frame's travel the particle trail is split between. */
const TRAIL_BATCHES = 3;
/** Samples along the centre line of the flame's proxy hull. */
const TRAIL_NODES = 48;
const TAU = Math.PI * 2;

/** The stream's radius profile, 0 tail to 1 head, in units of `trailWidth` (kept in step with
 * `flame_profile` in volumetric_fire.wesl, so the hull contains the volume). */
function radiusProfile(u: number, headSize: number, wakeSpread: number): number {
  const body = (0.34 + 0.66 * Math.pow(u, 0.55)) * (1 + wakeSpread * Math.pow(1 - u, 1.8));
  return body * (1 + (headSize - 1) * smoothstep(0.62, 1, u));
}

interface Chunk {
  /** Bearing of the throw, radians. */
  angle: number;
  /** 0..1 of the loft cone. */
  elevation: number;
  /** 0..1 speed jitter. */
  speed: number;
  /** 0..1 size jitter. */
  size: number;
  /** -1..1 tumble rate. */
  spin: number;
  spinAxis: THREE.Vector3;
}

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _back = new THREE.Vector3();
const _heading = new THREE.Vector3();
const _impact = new THREE.Vector3();
const _ahead = new THREE.Vector3();
const _behind = new THREE.Vector3();
const _cam = new THREE.Vector3();

export default class Meteor extends Ability {
  private rock!: Shape;
  private template!: Float32Array;
  private shapeKey = "";
  private places: RockPlace[] = [];
  /** What the rock mesh was last built from. */
  private placedKey = "";
  private seeds = new Float32Array(SLOTS);
  private ribbon!: RibbonGeometry;
  private trail!: Shape;
  private trailPoints: THREE.Vector3[] = [];
  private hullPoints: THREE.Vector3[] = [];
  private chunks: Chunk[] = [];
  private chunkCount = 0;
  private used = 0;
  private seed = 0;
  private tumbleAxis = new THREE.Vector3(0, 1, 0);
  /** How far along the line the trail was last paid out from. */
  private lastU = 0;
  private embers!: ParticleSystem;
  private sparks!: ParticleSystem;
  private smoke!: ParticleSystem;
  private debris!: ParticleSystem;
  private emberEmitter!: RateEmitter;
  private sparkEmitter!: RateEmitter;
  private smokeEmitter!: RateEmitter;

  createShaders(): void {
    this.template = this.buildTemplate();
    this.shapeKey = this.currentShapeKey();
    for (let i = 0; i < SLOTS; i++) this.seeds[i] = rand() * 10;
    this.rock = this.shape(meteorShape(createRockGeometry(this.template, SLOTS)));
    this.rock.mesh.castShadow = true;
    this.rock.mesh.receiveShadow = true;
    this.rock.mesh.renderOrder = 2;
    for (let i = 0; i < SLOTS; i++) {
      this.places.push({ position: new THREE.Vector3(), rotation: new THREE.Quaternion(), scale: 1, seed: this.seeds[i], heat: 0 });
    }

    // The fire trail's proxy hull: two points past the sampled window pad its end caps.
    this.ribbon = new RibbonGeometry(TRAIL_NODES + 2, { frame: true });
    for (let i = 0; i <= TRAIL_NODES; i++) this.trailPoints.push(new THREE.Vector3());
    for (let i = 0; i <= TRAIL_NODES + 2; i++) this.hullPoints.push(new THREE.Vector3());
    this.trail = this.shape(fireShape(this.ribbon.geometry));
    // After the non-additive smoke, before the additive particles.
    this.trail.mesh.renderOrder = 11;

    for (let i = 0; i < MAX_CHUNKS; i++) this.chunks.push({ angle: 0, elevation: 0, speed: 0, size: 0, spin: 0, spinAxis: new THREE.Vector3(0, 1, 0) });
  }

  /** The unit rock's triangles, from the settings (the reference's `_buildGeometry`). */
  private buildTemplate(): Float32Array {
    const c = settings.meteor;
    const geometry = createAsteroidGeometry({ seed: 11.7, detail: c.facets, lumpiness: c.lumpiness, noiseScale: c.lumpScale, roughness: c.surfaceRoughness, cuts: c.cuts, cutDepth: c.cutDepth, craters: c.craters, craterDepth: c.craterDepth, craterSize: c.craterSize });
    const array = new Float32Array(geometry.attributes.position.array as Float32Array);
    geometry.dispose();
    return array;
  }

  private currentShapeKey(): string {
    const c = settings.meteor;
    return [Math.round(c.facets), c.lumpiness.toFixed(3), c.lumpScale.toFixed(3), c.surfaceRoughness.toFixed(3), Math.round(c.cuts), c.cutDepth.toFixed(3), Math.round(c.craters), c.craterDepth.toFixed(3), c.craterSize.toFixed(3)].join("|");
  }

  /** Regenerates the rock when a shape setting moves. */
  private syncGeometry(): void {
    const key = this.currentShapeKey();
    if (key === this.shapeKey) return;
    this.shapeKey = key;
    this.template = this.buildTemplate();
    const previous = this.rock.mesh.geometry;
    this.rock.mesh.geometry = createRockGeometry(this.template, SLOTS);
    previous.dispose();
    this.placedKey = "";
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Embers streaming off the rock: buoyant, so the trail rises and hangs.
    this.embers = particles.get("meteor.embers", { capacity: 4000, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.embers.uniforms.uDrag.value = 1.2;
    this.embers.uniforms.uEndSize.value = 0.06;
    this.embers.uniforms.uSizeIn.value = 0.05;
    this.embers.uniforms.uFadeIn.value = 0.05;
    this.embers.uniforms.uFadeOut.value = 0.3;

    // Sparks: velocity-stretched streaks under gravity.
    this.sparks = particles.get("meteor.sparks", { capacity: 3000, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 0.7;
    this.sparks.uniforms.uEndSize.value = 0.25;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeOut.value = 0.5;

    // The smoke column: not additive, so it occludes.
    this.smoke = particles.get("meteor.smoke", { capacity: 2600, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.2 });
    this.smoke.uniforms.uDrag.value = 1.7;
    this.smoke.uniforms.uEndSize.value = 3.6;
    this.smoke.uniforms.uSizeIn.value = 0.12;
    this.smoke.uniforms.uFadeIn.value = 0.18;
    this.smoke.uniforms.uFadeOut.value = 0.32;

    // Grit blown off the floor: lit, so it reads as rock.
    this.debris = particles.get("meteor.debris", { capacity: 1800, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.debris.uniforms.uDrag.value = 0.25;
    this.debris.uniforms.uEndSize.value = 0.85;
    this.debris.uniforms.uFadeOut.value = 0.72;

    this.emberEmitter = new RateEmitter();
    this.sparkEmitter = new RateEmitter();
    this.smokeEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.used;
  }

  /** The crater burns for `lifetime`, then everything withdraws over `fadeTime`. */
  get impactDuration(): number {
    return Math.max(0.2, settings.meteor.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.2, settings.meteor.fadeTime);
  }

  /** Fire gutters: a fast, uneven guttering. */
  lightShimmer(): number {
    const c = settings.meteor;
    const rate = Math.max(0.1, c.lightFlickerSpeed);
    const wobble = Math.sin(this.age * rate) * Math.sin(this.age * rate * 0.37 + 1.7);
    return 1 - saturate(c.lightFlicker) * (0.5 + 0.5 * wobble);
  }

  /* --- the trajectory, every metre from the live settings --- */

  /** Where the meteor leaves the caster's hand. */
  private launchPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.meteor;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** A point on the flight path, `s` from 0 (the hand) to 1 (the target). */
  private arcPoint(s: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.meteor;
    const t = saturate(s);
    out.copy(this.origin).addScaledVector(this.direction, lerp(c.handForward, this.length, t)).addScaledVector(this.side, c.handSide * (1 - t));
    out.y = lerp(c.handHeight, c.endHeight, t) + c.arc * Math.pow(Math.sin(t * Math.PI), Math.max(0.05, c.arcCurve));
    return out;
  }

  /** The unit direction of travel at `s`, differentiated numerically off the arc. */
  private headingAt(s: number, out: THREE.Vector3): THREE.Vector3 {
    this.arcPoint(s + 0.01, _ahead);
    this.arcPoint(s - 0.01, _behind);
    out.subVectors(_ahead, _behind);
    if (out.lengthSq() < 1e-8) return out.copy(this.direction);
    return out.normalize();
  }

  private radius(): number {
    return Math.max(0.02, settings.meteor.radius);
  }

  /** How hot the rock is: 0 at the hand, 1 at the target. */
  private charge(): number {
    if (this.phase !== AbilityPhase.TRAVEL) return 1;
    return Math.pow(saturate(this.u), Math.max(0.05, settings.meteor.chargeCurve));
  }

  /* --- the debris --- */

  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private chunkRadius(record: Chunk, c: any): number {
    return Math.max(0.01, this.radius() * c.chunkScale * lerp(0.45, 1.15, record.size));
  }

  /** The unit direction a chunk is thrown in: a loft cone, biased downrange. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private chunkDirection(record: Chunk, c: any, out: THREE.Vector3): THREE.Vector3 {
    const elevation = lerp(0.12, 1.4, record.elevation) * Math.max(0, c.chunkLoft);
    const flat = Math.cos(elevation);
    out.set(0, Math.sin(elevation), 0);
    out.addScaledVector(this.side, Math.cos(record.angle) * flat);
    out.addScaledVector(this.direction, Math.sin(record.angle) * flat + c.chunkForward);
    if (out.lengthSq() < 1e-8) out.set(0, 1, 0);
    return out.normalize();
  }

  /** Where a chunk is `elapsed` seconds after the impact (closed-form, landing on the floor);
   * returns its own clock, frozen when it lands. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private chunkFlight(record: Chunk, c: any, elapsed: number, out: THREE.Vector3): number {
    const speed = c.chunkSpeed * lerp(0.45, 1.35, record.speed) * settings.global.particleSpeed;
    const gravity = Math.min(-0.01, c.chunkGravity);
    const rest = this.chunkRadius(record, c) * 0.8;
    this.chunkDirection(record, c, _dir);
    this.arcPoint(1, _impact);
    const vy = _dir.y * speed;
    const y0 = _impact.y;
    // 0.5·g·t² + vy·t + (y0 − rest) = 0, the positive root.
    const discriminant = Math.max(0, vy * vy - 2 * gravity * (y0 - rest));
    const landing = (vy + Math.sqrt(discriminant)) / -gravity;
    const t = Math.min(elapsed, landing);
    out.copy(_impact).addScaledVector(_dir, speed * t);
    out.y = Math.max(rest, y0 + vy * t + 0.5 * gravity * t * t);
    return t;
  }

  /** Seconds since the meteor landed. */
  private get sinceImpact(): number {
    if (this.phase === AbilityPhase.FADE) return this.impactDuration + this.fadeTime;
    return this.phase === AbilityPhase.IMPACT ? this.impactTime : 0;
  }

  /* --- casting --- */

  onSpawn(): void {
    this.emberEmitter.reset();
    this.sparkEmitter.reset();
    this.smokeEmitter.reset();
    this.lastU = 0;
    this.chunkCount = 0;
    this.used = 1;
    this.placedKey = "";

    // All a cast keeps: a seed, a tumble axis and the chunks' dice.
    this.seed = rand() * 100;
    const phi = Math.acos(randRange(-1, 1));
    const theta = rand() * TAU;
    const sinPhi = Math.sin(phi);
    this.tumbleAxis.set(sinPhi * Math.cos(theta), Math.cos(phi), sinPhi * Math.sin(theta));
    for (const record of this.chunks) {
      record.angle = rand() * TAU;
      record.elevation = rand();
      record.speed = rand();
      record.size = rand();
      record.spin = randRange(-1, 1);
      const p = Math.acos(randRange(-1, 1));
      const a = rand() * TAU;
      const s = Math.sin(p);
      record.spinAxis.set(s * Math.cos(a), Math.cos(p), s * Math.sin(a));
    }

    this.syncUniforms();
    this.updateRock(0);
    this.updateTrail(0);
    this.launchFx();
  }

  /* --- per-frame state --- */

  /** The live settings into the rock and the four particle systems. */
  private syncUniforms(): void {
    const c = settings.meteor;
    const g = settings.global;

    this.syncGeometry();
    this.headingAt(this.phase === AbilityPhase.TRAVEL ? this.u : 1, _heading);
    syncMeteor(this.rock, this.charge(), _heading);

    // The trail's uniforms are written in `updateTrail`, which knows the hull.

    this.embers.setGradient(getColor(c.colorEmberA), getColor(c.colorEmberB), getColor(c.colorEmberC), getColor(c.colorEmberD));
    this.embers.uniforms.uGravity.value.set(0, c.emberRise, 0);
    this.embers.uniforms.uSizeScale.value = c.emberSize * g.particleSize * 7;
    this.embers.uniforms.uLifeScale.value = c.emberLifetime * 0.5 * g.particleLifetime;
    this.embers.uniforms.uSpeedScale.value = g.particleSpeed;
    this.embers.uniforms.uOpacity.value = g.opacity;
    this.embers.uniforms.uGlow.value = c.emberGlow * g.glow;
    this.embers.uniforms.uTurbulence.value = c.emberTurbulence * g.turbulence;

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.emberGlow * 0.8 * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = 0.45 * g.turbulence;

    this.debris.setGradient(getColor(c.colorDebrisA), getColor(c.colorDebrisB), getColor(c.colorDebrisC), getColor(c.colorDebrisD));
    this.debris.uniforms.uGravity.value.set(0, c.debrisGravity, 0);
    this.debris.uniforms.uSizeScale.value = c.debrisSize * g.particleSize * 7;
    this.debris.uniforms.uLifeScale.value = g.particleLifetime;
    this.debris.uniforms.uSpeedScale.value = g.particleSpeed;
    this.debris.uniforms.uOpacity.value = g.opacity;
  }

  /** Places every rock from the live settings; `retract` 0..1 sinks the debris into the floor. */
  private updateRock(retract: number): void {
    const c = settings.meteor;
    const travelling = this.phase === AbilityPhase.TRAVEL;
    let n = 0;

    // Slot 0: the meteor itself (once it has shattered it isn't drawn).
    if (travelling) {
      const place = this.places[0];
      this.arcPoint(this.u, place.position);
      place.rotation.setFromAxisAngle(this.tumbleAxis, this.age * c.spin);
      place.scale = this.radius();
      place.seed = this.seeds[0];
      place.heat = 1;
      n = 1;
    }

    // The chunks.
    const since = this.sinceImpact;
    const cool = Math.max(0.05, c.chunkCool);
    for (let i = 0; i < this.chunkCount; i++) {
      const record = this.chunks[i];
      const place = this.places[n++];
      const radius = this.chunkRadius(record, c);
      const flight = this.chunkFlight(record, c, since, place.position);
      if (retract > 0) place.position.y -= Easing.inCubic(retract) * (radius * 2 + 0.5);
      place.rotation.setFromAxisAngle(record.spinAxis, record.spin * c.chunkSpin * flight);
      place.scale = radius;
      place.seed = this.seeds[1 + i];
      place.heat = saturate(1 - since / cool);
    }

    this.used = travelling ? 1 : 1 + this.chunkCount;
    this.rock.mesh.visible = n > 0;
    // Rebuilt only when something moved.
    const live = this.places.slice(0, n);
    const key = live.map((p) => `${p.position.x},${p.position.y},${p.position.z},${p.rotation.x},${p.rotation.y},${p.rotation.z},${p.rotation.w},${p.scale},${p.seed},${p.heat}`).join("|");
    if (key !== this.placedKey) {
      placeRocks(this.rock.mesh.geometry, this.template, live);
      this.placedKey = key;
    }
  }

  /** Rebuilds the camera-facing proxy hull the fire is marched inside, sampled straight off the
   * arc; `burn` 0..1 as the trail dies after the impact. */
  private updateTrail(burn: number): void {
    const c = settings.meteor;
    const g = settings.global;
    const head = this.phase === AbilityPhase.TRAVEL ? this.u : 1;
    const span = Math.max(0.05, c.trailSpan) / Math.max(0.1, this.length);
    // Once the rock is gone the tail eats its way up to the head.
    const tail = saturate(head - span * (1 - burn));

    const visible = (head - tail) * this.length > 0.06;
    this.trail.mesh.visible = visible;
    if (!visible) {
      this.ribbon.clear();
      return;
    }

    const count = TRAIL_NODES + 1;
    for (let i = 0; i < count; i++) this.arcPoint(lerp(tail, head, i / (count - 1)), this.trailPoints[i]);

    let length = 0;
    for (let i = 1; i < count; i++) length += this.trailPoints[i].distanceTo(this.trailPoints[i - 1]);
    if (length < 1e-3) {
      this.trail.mesh.visible = false;
      this.ribbon.clear();
      return;
    }

    // The volume thins out as it dies rather than only fading.
    const radius = Math.max(0.01, c.trailWidth) * (1 - burn * 0.65);
    const headSize = c.trailHeadSize;
    const wakeSpread = c.trailWakeSpread;
    const headRadius = radius * headSize;
    const reach = fireHullReach();
    const tailPad = radius * radiusProfile(0, 1, wakeSpread) * reach;
    const headPad = headRadius * reach;

    // Cap padding along the arc's own heading at each end; the wake has floated upward the
    // longer it has been behind the rock.
    const hull = this.hullPoints;
    this.headingAt(tail, _heading);
    hull[0].copy(this.trailPoints[0]).addScaledVector(_heading, -tailPad);
    for (let i = 0; i < count; i++) {
      const age = 1 - i / (count - 1);
      hull[i + 1].copy(this.trailPoints[i]);
      hull[i + 1].y += c.trailRise * Math.pow(age, 1.5);
    }
    hull[0].y += c.trailRise;
    this.headingAt(head, _heading);
    hull[count + 1].copy(this.trailPoints[count - 1]).addScaledVector(_heading, headPad);

    const arcLength = tailPad + length + headPad;

    // The volume is no longer fed once the rock is gone: it thins, cools and tears apart.
    syncFire(this.trail);
    const u = this.trail.u;
    u.uOpacity.value = lerp(c.trailOpacity * g.opacity, 0, burn);
    u.uHeadFade.value = burn * 0.35;
    u.uDetachment.value = lerp(c.trailDetachment, 1.1, burn);
    u.uSeed.value = this.seed * 0.2;
    u.uRadius.value = radius;
    u.uStreamLength.value = length;
    u.uArcLength.value = arcLength;
    u.uTailPad.value = tailPad;

    // Stretched upward and pushed outward by the noise: the hull is wider than the tube.
    const cover = 1.08 * reach * Math.max(1, c.trailPlume);
    this.ctx.camera.getWorldPosition(_cam);
    _cam.y -= this.floor;
    this.ribbon.build(hull, {
      count: count + 2,
      width: 2 * headRadius * cover,
      mode: RibbonMode.BILLBOARD,
      cameraPosition: _cam,
      widthProfile: (t: number) => radiusProfile(saturate((t * arcLength - tailPad) / length), headSize, wakeSpread) / headSize,
    });
  }

  /* --- feedback --- */

  /** The flash at the caster's hand as the rock leaves it. */
  private launchFx(): void {
    const c = settings.meteor;
    const g = settings.global;
    this.launchPoint(_pos);

    // Off by default (muzzleSize 0).
    if (c.muzzleSize > 0) {
      this.ctx.bursts.spawn(BurstMode.FIRE, _pos, {
        radius: c.muzzleSize * 0.25,
        endRadius: c.muzzleSize * g.explosionIntensity,
        life: 0.4,
        intensity: c.muzzleIntensity,
        opacity: 0.85,
        fresnel: 1.2,
        displace: 0.45,
        colorA: getColor(c.colorHot),
        colorB: getColor(c.colorFlameMid),
        colorC: getColor(c.colorFlameEdge),
      });
    }

    _emit.position = _pos;
    _emit.radius = 0.22;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.5).setY(0.7).normalize();
    _emit.speed = c.sparkSpeed * 0.9;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.16;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sparkLifetime * 0.8;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.sparks.emit(Math.round(30 * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.6 * g.explosionIntensity;
  }

  /** Embers, sparks and smoke shed along the stretch of arc covered this frame. */
  private trailFx(dt: number): void {
    const c = settings.meteor;
    const g = settings.global;
    const time = frame.uTime.value;
    const radius = this.radius();

    // Pushed off the back of the rock.
    this.headingAt(this.u, _heading);
    _back.copy(_heading).multiplyScalar(-1);

    let emberCount = Math.round(this.emberEmitter.tick(dt, c.emberRate) * g.particleCount);
    if (emberCount > 0) {
      _emit.direction = _dir.copy(_back).setY(_back.y + 0.35).normalize();
      _emit.speed = c.emberSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.85;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.13;
      _emit.sizeVariance = 0.6;
      _emit.life = c.emberLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;

      const batches = Math.min(emberCount, TRAIL_BATCHES);
      const per = Math.ceil(emberCount / batches);
      while (emberCount > 0) {
        this.arcPoint(lerp(this.lastU, this.u, rand()), _pos);
        _emit.position = _pos;
        _emit.radius = radius * 0.9;
        this.embers.emit(Math.min(per, emberCount), _emit);
        emberCount -= per;
      }
    }

    const sparkCount = Math.round(this.sparkEmitter.tick(dt, c.sparkRate) * g.particleCount);
    if (sparkCount > 0) {
      this.arcPoint(lerp(this.lastU, this.u, rand()), _pos);
      _emit.position = _pos;
      _emit.radius = radius * 0.7;
      _emit.direction = _dir.copy(_back).setY(_back.y + 0.2).normalize();
      _emit.speed = c.sparkSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 0.95;
      _emit.size = 0.15;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sparkLifetime;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      _emit.time = time;
      this.sparks.emit(sparkCount, _emit);
    }

    const smokeCount = Math.round(this.smokeEmitter.tick(dt, c.smokeRate) * g.particleCount);
    if (smokeCount > 0) {
      this.arcPoint(lerp(this.lastU, this.u, rand()), _pos);
      _emit.position = _pos;
      _emit.radius = radius * 1.1;
      _emit.direction = _dir.copy(_back);
      _emit.speed = c.smokeSpeed;
      _emit.speedVariance = 0.6;
      _emit.spread = 0.75;
      _emit.size = 0.85;
      _emit.sizeVariance = 0.5;
      _emit.life = c.smokeLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.5;
      _emit.time = time;
      this.smoke.emit(smokeCount, _emit);
    }
  }

  /** The crater keeps burning after the rock is gone. */
  private craterFx(dt: number, scale: number): void {
    const c = settings.meteor;
    const g = settings.global;
    const time = frame.uTime.value;
    this.arcPoint(1, _impact);

    const emberCount = Math.round(this.emberEmitter.tick(dt, c.emberRate * 0.5 * scale) * g.particleCount);
    if (emberCount > 0) {
      _emit.position = _pos.copy(_impact).setY(0.25);
      _emit.radius = c.scorchRadius * 0.9;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.emberSpeed * 0.8;
      _emit.speedVariance = 0.75;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.14;
      _emit.sizeVariance = 0.6;
      _emit.life = c.emberLifetime * 1.2;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.embers.emit(emberCount, _emit);
    }

    const smokeCount = Math.round(this.smokeEmitter.tick(dt, c.smokeRate * 0.8 * scale) * g.particleCount);
    if (smokeCount > 0) {
      _emit.position = _pos.copy(_impact).setY(0.2);
      _emit.radius = c.scorchRadius * 1.1;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.smokeSpeed * 1.2;
      _emit.speedVariance = 0.6;
      _emit.spread = 0.85;
      _emit.size = 1.3;
      _emit.sizeVariance = 0.5;
      _emit.life = c.smokeLifetime * 1.4;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.6;
      _emit.time = time;
      this.smoke.emit(smokeCount, _emit);
    }
  }

  /* --- phases --- */

  onTravel(dt: number): void {
    this.syncUniforms();
    // The light rides the meteor, not the floor under it.
    this.arcPoint(this.u, this.position);
    this.updateRock(0);
    this.updateTrail(0);
    this.trailFx(dt);
    this.lastU = this.u;
    this.ctx.shake.rumble(settings.meteor.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.meteor;
    const g = settings.global;
    const time = frame.uTime.value;
    const scale = c.burstSize * g.explosionIntensity;

    this.chunkCount = Math.min(MAX_CHUNKS, Math.max(0, Math.round(c.chunkCount)));

    const hot = getColor(c.colorHot);
    const mid = getColor(c.colorFlameMid);
    const edge = getColor(c.colorFlameEdge);

    this.arcPoint(1, _impact);
    _pos.copy(_impact).setY(_impact.y + scale * 0.28);

    // The fireball, and a faster inner flash that sells the detonation.
    this.ctx.bursts.spawn(BurstMode.FIRE, _pos, { radius: scale * 0.22, endRadius: scale, life: 0.9, intensity: c.burstIntensity, opacity: 0.95, fresnel: 1.1, displace: 0.55, turbulence: c.burstTurbulence * 0.6, colorA: hot, colorB: mid, colorC: edge });
    this.ctx.bursts.spawn(BurstMode.FIRE, _pos, { radius: scale * 0.1, endRadius: scale * 0.55, life: 0.35, intensity: c.burstIntensity * 2.2, opacity: 1.0, displace: 0.2, colorA: hot, colorB: hot, colorC: mid });

    // The ring that snaps outward across the floor.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _impact, { radius: c.shockRadius * g.explosionIntensity, life: 0.65, width: 0.07, intensity: 1.2, colorA: getColor(c.colorShockA), colorB: getColor(c.colorShockB) });

    // The crater: molten cracks torn through the floor.
    this.ctx.fissures.spawn(_impact, { radius: c.fissureRadius * g.explosionIntensity, life: c.fissureLife });

    // A burnt patch under the lot.
    this.ctx.decals.spawn(DecalType.SCORCH, _impact, { radius: c.scorchRadius * g.explosionIntensity, life: c.scorchLife, intensity: c.scorchIntensity, colorA: getColor(c.colorScorch), colorB: getColor(c.colorCrack), height: 0.015 });

    // Everything thrown out of it.
    _emit.position = _pos;
    _emit.radius = scale * 0.22;
    _emit.direction = _dir.set(0, 0.6, 0);
    _emit.speed = c.emberSpeed * 2.6;
    _emit.speedVariance = 0.8;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.2;
    _emit.sizeVariance = 0.7;
    _emit.life = c.emberLifetime * 1.5;
    _emit.lifeVariance = 0.55;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.embers.emit(Math.round(c.burstEmbers * g.particleCount), _emit);

    _emit.speed = c.sparkSpeed * 2.4;
    _emit.size = 0.22;
    _emit.life = c.sparkLifetime * 1.6;
    this.sparks.emit(Math.round(c.burstSparks * g.particleCount), _emit);

    _emit.position = _pos.copy(_impact).setY(0.25);
    _emit.radius = c.scorchRadius * 0.7;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.debrisSpeed;
    _emit.speedVariance = 0.75;
    _emit.spread = 0.85;
    _emit.size = 0.15;
    _emit.life = c.debrisLifetime;
    _emit.spin = 9;
    this.debris.emit(Math.round(c.burstDebris * g.particleCount), _emit);

    _emit.speed = c.smokeSpeed * 2.6;
    _emit.spread = 1.0;
    _emit.size = 1.7;
    _emit.sizeVariance = 0.5;
    _emit.life = c.smokeLifetime * 1.6;
    _emit.spin = 0.6;
    this.smoke.emit(Math.round(c.burstSmoke * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 2.4 * g.explosionIntensity;

    this.updateRock(0);
    this.updateTrail(0);
  }

  onFade(dt: number, t: number): void {
    const c = settings.meteor;

    // The trail is no longer fed, so it burns back from the head.
    const burn = saturate(this.sinceImpact / Math.max(0.05, c.trailBurnout));
    this.syncUniforms();

    // The light drops onto the crater and stays there.
    this.arcPoint(1, this.position);

    let retract = 0;
    if (this.phase === AbilityPhase.FADE) retract = saturate((this.fadeTime - c.chunkLinger) / Math.max(0.05, c.chunkSink));

    this.updateRock(retract);
    this.updateTrail(burn);

    // The crater burns while the debris lies there, and stops as it withdraws.
    if (retract < 0.6) this.craterFx(dt, t <= 1 ? 1 - t * 0.5 : 0.25);
  }

  onDestroy(): void {
    this.chunkCount = 0;
    this.used = 0;
    this.ribbon.clear();
    this.rock.mesh.visible = false;
    this.trail.mesh.visible = false;
    this.placedKey = "";
  }
}
