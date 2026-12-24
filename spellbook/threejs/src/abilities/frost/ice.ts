// Frost Lance: a fracture front races away from the caster and a field of crystal spikes tears
// out of the floor behind it, ankle-high at the caster and a wall of blades at the far end, with
// a last cluster thrown up around the impact. Rime spreads on the ground, fog rolls off the base
// and glitter drifts up out of the wreckage.
//
// A spike's record holds only what the dice decided (fractions and jitters) and the moment it
// erupted. Every metre, radian and second comes from the settings each frame, so a field that is
// already standing follows them.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { crystal } from "../../geometry";
import { createIceGeometry, createIceInstances, iceShape, syncIce, type IceInstances } from "../../materials/ice";
import { Easing, lerp, saturate, smoothstep } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import type { Shape } from "../../wesl";

/** The most crystals a cast. */
const MAX_SPIKES = 288;
/** Distinct crystal shapes in the field: their facets differ, not just their proportions. */
const VARIANTS = 3;
const SLOTS = Math.ceil(MAX_SPIKES / VARIANTS);
const TAU = Math.PI * 2;

type IceSettings = typeof settings.ice;
type GlobalSettings = typeof settings.global;

interface SpikeRecord {
  /** 0..1 down the cast's line. */
  along: number;
  /** -1..1 across the band, before clumping. */
  lateral: number;
  /** -1..1 more sideways jitter. */
  scatter: number;
  /** The impact cluster's bearing and distance (0..1). */
  angle: number;
  radial: number;
  /** Held back for the cluster at the far end. */
  impact: boolean;
  /** Demoted to ankle-height wreckage. */
  rubble: boolean;
  heightJitter: number;
  radiusJitter: number;
  leanJitter: number;
  pitchJitter: number;
  yaw: number;
  /** 0..1 of `riseStagger`. */
  stagger: number;
  /** The age it was triggered at, or -1. */
  eruptTime: number;
  shattered: boolean;
}

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _place = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _lean = new THREE.Vector3();
const _axis = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);
const _spin = new THREE.Quaternion();
const _tilt = new THREE.Quaternion();

export default class Ice extends Ability {
  private crystals: Shape[] = [];
  private instances: IceInstances[] = [];
  /** The geometry settings the shapes were made with. */
  private shapeKey = "";
  private records: SpikeRecord[] = [];
  private activeCount = 0;
  private impactStart = MAX_SPIKES;
  private frostDistance = 0;
  private mist!: ParticleSystem;
  private shards!: ParticleSystem;
  private glitter!: ParticleSystem;
  private mistEmitter!: RateEmitter;
  private glitterEmitter!: RateEmitter;

  createShaders(): void {
    for (let v = 0; v < VARIANTS; v++) {
      const instances = createIceInstances(SLOTS);
      // A crystal's seed belongs to its slot.
      for (let i = 0; i < SLOTS; i++) instances.place.array[i * 4 + 3] = rand() * 10;
      const shape = this.shape(iceShape(createIceGeometry(this.buildCrystal(v), instances)));
      shape.mesh.receiveShadow = true;
      shape.mesh.frustumCulled = false;
      shape.mesh.renderOrder = 2;
      this.crystals.push(shape);
      this.instances.push(instances);
    }
    this.shapeKey = this.geometryKey();

    for (let i = 0; i < MAX_SPIKES; i++) {
      this.records.push({ along: 0, lateral: 0, scatter: 0, angle: 0, radial: 0, impact: false, rubble: false, heightJitter: 0, radiusJitter: 0, leanJitter: 0, pitchJitter: 0, yaw: 0, stagger: 0, eruptTime: -1, shattered: false });
    }
  }

  /** One crystal shape: the variant only moves the seed. */
  private buildCrystal(variant: number) {
    const c = settings.ice;
    return crystal({ seed: 7.3 + variant * 21.7, sides: c.facets, taper: c.taper, roughness: c.roughness, bend: c.bend });
  }

  private geometryKey(): string {
    const c = settings.ice;
    return `${Math.round(c.facets)}|${c.taper.toFixed(3)}|${c.roughness.toFixed(3)}|${c.bend.toFixed(3)}`;
  }

  /** Remakes the crystal shapes when a shape setting moves (facets, taper, roughness and bend
   * are in the geometry). */
  private syncGeometry(): void {
    const key = this.geometryKey();
    if (key === this.shapeKey) return;
    this.shapeKey = key;
    for (let v = 0; v < VARIANTS; v++) {
      const mesh = this.crystals[v].mesh;
      const previous = mesh.geometry as THREE.InstancedBufferGeometry;
      const geometry = createIceGeometry(this.buildCrystal(v), this.instances[v]);
      geometry.instanceCount = previous.instanceCount;
      mesh.geometry = geometry;
      previous.dispose();
    }
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Ground fog rolling off the eruption: not added light, it has to hide what's behind it.
    this.mist = particles.get("ice.mist", { capacity: 3200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.2 });
    this.mist.uniforms.uDrag.value = 1.9;
    this.mist.uniforms.uEndSize.value = 3.4;
    this.mist.uniforms.uSizeIn.value = 0.1;
    this.mist.uniforms.uFadeIn.value = 0.14;
    this.mist.uniforms.uFadeOut.value = 0.3;

    // Chips torn off the crystals as they punch through the floor.
    this.shards = particles.get("ice.shards", { capacity: 2400, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.shards.uniforms.uDrag.value = 0.22;
    this.shards.uniforms.uEndSize.value = 0.85;
    this.shards.uniforms.uFadeOut.value = 0.72;

    // The rising plume of glitter.
    this.glitter = particles.get("ice.glitter", { capacity: 2800, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.glitter.uniforms.uDrag.value = 1.1;
    this.glitter.uniforms.uEndSize.value = 0.18;
    this.glitter.uniforms.uSizeIn.value = 0.05;
    this.glitter.uniforms.uFadeIn.value = 0.06;
    this.glitter.uniforms.uFadeOut.value = 0.35;

    this.mistEmitter = new RateEmitter();
    this.glitterEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.activeCount;
  }

  /** The field stands for its lifetime, then the fade withdraws it. */
  get impactDuration(): number {
    return Math.max(0.2, settings.ice.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    const c = settings.ice;
    return Math.max(0.2, c.shatterDelay + c.sinkTime);
  }

  onSpawn(): void {
    const c = settings.ice;

    this.mistEmitter.reset();
    this.glitterEmitter.reset();
    this.frostDistance = 0;

    const wanted = Math.min(MAX_SPIKES, Math.max(1, Math.round(c.spikeCount * c.density)));
    // The last slice is held back for the cluster thrown up at the impact point.
    const impactCount = Math.round(wanted * 0.22);
    this.activeCount = wanted;
    this.impactStart = wanted - impactCount;

    for (let i = 0; i < wanted; i++) {
      const record = this.records[i];
      const impact = i >= this.impactStart;

      record.impact = impact;
      record.eruptTime = -1;
      record.shattered = false;
      record.yaw = rand() * TAU;
      record.stagger = rand();
      record.heightJitter = randRange(-1, 1);
      record.radiusJitter = randRange(-1, 1);
      record.leanJitter = randRange(-1, 1);
      record.pitchJitter = randRange(-1, 1);
      record.scatter = randRange(-1, 1);
      record.rubble = rand() < c.rubble;

      if (impact) {
        record.angle = rand() * TAU;
        // The square root keeps the cluster evenly dense, not piled in the middle.
        record.radial = Math.sqrt(rand());
        record.along = 1;
      } else {
        // `frontBias` under 1 crowds the field toward the impact point.
        record.along = Math.pow((i + rand()) / Math.max(1, this.impactStart), c.frontBias);
        record.lateral = randRange(-1, 1);
      }
    }

    for (let i = wanted; i < MAX_SPIKES; i++) this.records[i].eruptTime = -1;
    for (const shape of this.crystals) (shape.mesh.geometry as THREE.InstancedBufferGeometry).instanceCount = 0;
  }

  /** Half the band's width at `s` along the line, in metres. */
  private halfWidth(s: number, c: IceSettings): number {
    return lerp(c.widthNear, c.width, Math.pow(saturate(s), c.widthCurve));
  }

  /** A record's signed sideways offset, as a share of the local half-width. */
  private lateralNorm(record: SpikeRecord, c: IceSettings): number {
    const raw = record.lateral;
    const clumped = Math.sign(raw) * Math.pow(Math.abs(raw), c.clumping);
    return clumped + record.scatter * c.scatter;
  }

  /** Where a spike stands now. */
  private spikePosition(record: SpikeRecord, c: IceSettings, out: THREE.Vector3): THREE.Vector3 {
    if (record.impact) {
      const reach = this.halfWidth(1, c) * 1.25 * record.radial;
      this.pointAt(1, out);
      out.x += Math.cos(record.angle) * reach;
      out.z += Math.sin(record.angle) * reach;
      return out;
    }
    this.pointAt(record.along, out);
    return out.addScaledVector(this.side, this.lateralNorm(record, c) * this.halfWidth(record.along, c));
  }

  /** A spike's full height, in metres. */
  private spikeHeight(record: SpikeRecord, c: IceSettings, g: GlobalSettings): number {
    let h = lerp(c.heightNear, c.height, Math.pow(saturate(record.along), c.heightCurve));
    // The swell at the impact point.
    h *= 1 + (c.peak - 1) * smoothstep(1 - c.peakWidth, 1, record.along);
    // A domed silhouette: the blades on the flanks are shorter than the spine.
    const edge = record.impact ? record.radial : saturate(Math.abs(this.lateralNorm(record, c)));
    h *= lerp(1, 1 - saturate(c.crown), Math.pow(edge, 1.4));
    h *= 1 + record.heightJitter * c.heightJitter * g.randomness;
    if (record.rubble) h *= c.rubbleScale;
    return Math.max(0.02, h);
  }

  /** A spike's base radius, in metres. */
  private spikeRadius(record: SpikeRecord, c: IceSettings, g: GlobalSettings): number {
    const grow = lerp(0.72, 1.15, Math.pow(saturate(record.along), 0.6));
    const jitter = 1 + record.radiusJitter * c.radiusJitter * g.randomness;
    return Math.max(0.01, c.radius * grow * jitter * (record.rubble ? 1.25 : 1));
  }

  /** Triggers every spike the fracture front has reached (`limit`: how far down the line). */
  private triggerUpTo(limit: number, includeImpact: boolean): void {
    const c = settings.ice;
    for (let i = 0; i < this.activeCount; i++) {
      const record = this.records[i];
      if (record.eruptTime >= 0) continue;
      if (record.impact && !includeImpact) continue;
      if (!record.impact && record.along > limit) continue;
      record.eruptTime = this.age + record.stagger * c.riseStagger;
    }
  }

  /** How far out of the ground a spike is: 0 to 1, with a springy overshoot past 1; negative
   * while it's still buried. */
  private emergence(record: SpikeRecord, c: IceSettings): number {
    if (record.eruptTime < 0) return -1;
    const elapsed = this.age - record.eruptTime;
    if (elapsed < 0) return -1;

    const riseTime = Math.max(0.02, c.riseTime);
    const rise = Easing.outQuint(saturate(elapsed / riseTime));
    if (elapsed <= riseTime) return rise;

    // The punch-through carries past full height and settles back.
    const after = elapsed - riseTime;
    const spring = Math.sin(after * 14) * Math.exp(-after / Math.max(0.05, c.settle));
    return 1 + c.riseOvershoot * spring;
  }

  /**
   * Places every crystal from the live settings.
   * @param retract 0..1: the whole field withdrawing into the floor
   */
  private updateSpikes(retract: number): void {
    const c = settings.ice;
    const g = settings.global;
    const birthFade = Math.max(0.02, c.birthFade);
    const used = [0, 0, 0];

    for (let i = 0; i < this.activeCount; i++) {
      const record = this.records[i];
      const variant = i % VARIANTS;
      const slot = (i / VARIANTS) | 0;
      const { place, turn, size } = this.instances[variant];
      const at = slot * 4;
      const emerge = this.emergence(record, c);
      used[variant] = Math.max(used[variant], slot + 1);

      if (emerge < 0) {
        // Still buried: parked out of sight.
        place.array[at] = 0;
        place.array[at + 1] = -999;
        place.array[at + 2] = 0;
        turn.array[at] = turn.array[at + 1] = turn.array[at + 2] = 0;
        turn.array[at + 3] = 1;
        size.array[at] = size.array[at + 1] = 0.0001;
        size.array[at + 2] = 0;
        continue;
      }

      const height = this.spikeHeight(record, c, g);
      const radius = this.spikeRadius(record, c, g);

      // Chips at the moment it breaks the surface.
      if (!record.shattered && emerge > 0.25) {
        record.shattered = true;
        this.breachFx(record, c, g, radius);
      }

      // It leans away from the caster, and outward across the band.
      const outward = record.impact ? Math.sign(Math.cos(record.angle)) * record.radial : this.lateralNorm(record, c);
      _lean.copy(this.direction).multiplyScalar(0.75).addScaledVector(this.side, outward * 0.85);
      if (_lean.lengthSq() < 1e-6) _lean.copy(this.direction);
      _lean.normalize();

      const leanAngle = c.lean * (0.35 + 0.65 * record.along) * (1 + record.leanJitter * c.leanJitter * g.randomness);

      // Turning about (up × lean) tips the crystal's own +Y toward `lean`.
      _axis.crossVectors(_up, _lean).normalize();
      _tilt.setFromAxisAngle(_axis, leanAngle);
      _spin.setFromAxisAngle(_up, record.yaw * c.twist);
      _tilt.multiply(_spin);

      // It slides up out of the floor.
      const settled = Math.min(1, emerge);
      this.spikePosition(record, c, _place);
      _place.y = (emerge - 1) * height * 0.85;
      if (retract > 0) _place.y -= Easing.inCubic(retract) * (height + radius + 0.4);

      const scale = lerp(0.86, 1, settled);
      place.array[at] = _place.x;
      place.array[at + 1] = _place.y;
      place.array[at + 2] = _place.z;
      turn.array[at] = _tilt.x;
      turn.array[at + 1] = _tilt.y;
      turn.array[at + 2] = _tilt.z;
      turn.array[at + 3] = _tilt.w;
      size.array[at] = radius * scale;
      size.array[at + 1] = height * scale;
      size.array[at + 2] = saturate(1 - (this.age - record.eruptTime) / birthFade);
    }

    for (let v = 0; v < VARIANTS; v++) {
      (this.crystals[v].mesh.geometry as THREE.InstancedBufferGeometry).instanceCount = used[v];
      this.instances[v].place.needsUpdate = true;
      this.instances[v].turn.needsUpdate = true;
      this.instances[v].size.needsUpdate = true;
    }
  }

  private syncUniforms(): void {
    const c = settings.ice;
    const g = settings.global;

    this.syncGeometry();
    for (const shape of this.crystals) syncIce(shape);

    this.mist.setGradient(getColor(c.colorMistA), getColor(c.colorMistB), getColor(c.colorMistC), getColor(c.colorMistD));
    this.mist.uniforms.uGravity.value.set(0, c.mistRise, 0);
    this.mist.uniforms.uSizeScale.value = c.mistSize * g.particleSize;
    this.mist.uniforms.uLifeScale.value = c.mistLifetime * 0.5 * g.particleLifetime;
    this.mist.uniforms.uSpeedScale.value = c.mistSpeed * g.particleSpeed;
    this.mist.uniforms.uOpacity.value = c.mistOpacity * g.opacity;
    this.mist.uniforms.uTurbulence.value = 0.4 * g.turbulence;

    this.shards.setGradient(getColor(c.colorShardA), getColor(c.colorShardB), getColor(c.colorShardC), getColor(c.colorShardD));
    this.shards.uniforms.uGravity.value.set(0, c.shardGravity, 0);
    this.shards.uniforms.uSizeScale.value = c.shardSize * g.particleSize * 7;
    this.shards.uniforms.uLifeScale.value = g.particleLifetime;
    this.shards.uniforms.uSpeedScale.value = g.particleSpeed;
    this.shards.uniforms.uOpacity.value = g.opacity;

    this.glitter.setGradient(getColor(c.colorSparkleA), getColor(c.colorSparkleB), getColor(c.colorSparkleC), getColor(c.colorSparkleD));
    this.glitter.uniforms.uGravity.value.set(0, c.sparkleRise, 0);
    this.glitter.uniforms.uSizeScale.value = c.sparkleSize * g.particleSize * 7;
    this.glitter.uniforms.uLifeScale.value = c.sparkleLifetime * 0.5 * g.particleLifetime;
    this.glitter.uniforms.uSpeedScale.value = g.particleSpeed;
    this.glitter.uniforms.uOpacity.value = g.opacity;
    this.glitter.uniforms.uGlow.value = 0.9 * g.glow;
    this.glitter.uniforms.uTurbulence.value = c.sparkleTurbulence * g.turbulence;
  }

  /** Chips and a puff where a crystal breaks the surface. */
  private breachFx(record: SpikeRecord, c: IceSettings, g: GlobalSettings, radius: number): void {
    const time = frame.uTime.value;
    this.spikePosition(record, c, _pos).setY(0.08);

    _emit.position = _pos;
    _emit.radius = radius * 0.8;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.35).setY(1).normalize();
    _emit.speed = c.shardSpeed;
    _emit.speedVariance = 0.7;
    _emit.spread = 0.75;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.7;
    _emit.life = c.shardLifetime;
    _emit.lifeVariance = 0.45;
    _emit.spin = 7;
    _emit.tint = null;
    _emit.time = time;
    this.shards.emit(Math.round(c.breachShards * g.particleCount), _emit);

    // Only some spikes puff: a few hundred smoking at once buries the field in haze.
    if (rand() < 0.4) {
      _emit.speed = 0.7;
      _emit.spread = 1.0;
      _emit.size = 0.6;
      _emit.sizeVariance = 0.5;
      _emit.life = c.mistLifetime * 0.7;
      _emit.spin = 0.5;
      this.mist.emit(Math.round(2 * g.particleCount), _emit);
    }
  }

  /** Fog, glitter and rime shed along the travelling front. */
  private frontFx(dt: number): void {
    const c = settings.ice;
    const g = settings.global;
    const time = frame.uTime.value;
    const halfWidth = this.halfWidth(this.u, c);

    const mistCount = Math.round(this.mistEmitter.tick(dt, c.mistRate) * g.particleCount);
    if (mistCount > 0) {
      _emit.position = _pos.copy(this.position).setY(0.18);
      _emit.radius = halfWidth * 0.9;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.mistSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.9;
      _emit.sizeVariance = 0.5;
      _emit.life = c.mistLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.5;
      _emit.tint = null;
      _emit.time = time;
      this.mist.emit(mistCount, _emit);
    }

    const glitterCount = Math.round(this.glitterEmitter.tick(dt, c.sparkleRate) * g.particleCount);
    if (glitterCount > 0) {
      _emit.position = _pos.copy(this.position).setY(0.5);
      _emit.radius = halfWidth;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.sparkleSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.85;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.6;
      _emit.life = c.sparkleLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.glitter.emit(glitterCount, _emit);
    }

    // Rime laid on the floor as the fracture passes over it.
    const step = 1 / Math.max(0.1, c.frostRate);
    while (this.front - this.frostDistance >= step) {
      this.frostDistance += step;
      const s = saturate(this.frostDistance / this.length);
      const width = this.halfWidth(s, c);
      this.pointAt(s, _pos);
      _pos.x += this.side.x * randRange(-0.7, 0.7) * width;
      _pos.z += this.side.z * randRange(-0.7, 0.7) * width;
      this.ctx.decals.spawn(DecalType.FROST, _pos, {
        radius: width * c.frostSpread * randRange(0.6, 1.15),
        life: c.frostLife,
        width: c.frostCrystals,
        intensity: c.frostIntensity,
        colorA: getColor(c.colorFrost),
        colorB: getColor(c.colorFrostEdge),
      });
    }
  }

  onTravel(dt: number): void {
    this.syncUniforms();
    this.triggerUpTo(this.u, false);
    this.updateSpikes(0);
    this.frontFx(dt);
    this.ctx.shake.rumble(settings.ice.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.ice;
    const g = settings.global;
    const time = frame.uTime.value;

    // Everything still buried goes up now, including the cluster at the end.
    this.triggerUpTo(1, true);

    this.pointAt(1, _pos).setY(0.6);

    // The shell of freezing vapour.
    this.ctx.bursts.spawn(BurstMode.FROST, _pos, {
      radius: c.burstSize * 0.3,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.95,
      intensity: c.burstIntensity,
      opacity: 0.85,
      fresnel: 1.3,
      displace: 0.55,
      squash: 0.72,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring that snaps outward across the floor.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, { radius: c.shockRadius * g.explosionIntensity, life: 0.75, width: 0.06, intensity: 0.9, colorA: getColor(c.colorShockA), colorB: getColor(c.colorShockB) });

    // A broad rime patch under the cluster.
    this.ctx.decals.spawn(DecalType.FROST, _pos, { radius: this.halfWidth(1, c) * c.frostSpread * 2.2, life: c.frostLife * 1.3, width: c.frostCrystals, intensity: c.frostIntensity, colorA: getColor(c.colorFrost), colorB: getColor(c.colorFrostEdge) });

    // Chips, fog and glitter thrown out of the impact.
    _emit.position = _pos.setY(0.4);
    _emit.radius = this.halfWidth(1, c) * 0.8;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.shardSpeed * 1.8;
    _emit.speedVariance = 0.75;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.16;
    _emit.sizeVariance = 0.8;
    _emit.life = c.shardLifetime * 1.4;
    _emit.lifeVariance = 0.5;
    _emit.spin = 9;
    _emit.tint = null;
    _emit.time = time;
    this.shards.emit(Math.round(c.burstShards * g.particleCount), _emit);

    _emit.speed = c.mistSpeed * 2.4;
    _emit.spread = 1.0;
    _emit.size = 1.6;
    _emit.life = c.mistLifetime * 1.5;
    _emit.spin = 0.6;
    this.mist.emit(Math.round(90 * g.particleCount), _emit);

    _emit.speed = c.sparkleSpeed * 1.6;
    _emit.spread = 0.8;
    _emit.size = 0.1;
    _emit.life = c.sparkleLifetime * 1.3;
    _emit.spin = 0;
    this.glitter.emit(Math.round(150 * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.6 * g.explosionIntensity;
  }

  onFade(dt: number): void {
    const c = settings.ice;
    this.syncUniforms();

    let retract = 0;
    if (this.phase === AbilityPhase.FADE) retract = saturate((this.fadeTime - c.shatterDelay) / Math.max(0.05, c.sinkTime));
    this.updateSpikes(retract);

    // The field keeps steaming while it stands, then stops as it withdraws.
    if (retract < 0.6) {
      const g = settings.global;
      const count = Math.round(this.glitterEmitter.tick(dt, c.sparkleRate * 0.35) * g.particleCount);
      if (count > 0) {
        this.pointAt(randRange(0.25, 1), _pos).setY(0.35);
        _emit.position = _pos;
        _emit.radius = this.halfWidth(1, c);
        _emit.direction = _dir.set(0, 1, 0);
        _emit.speed = c.sparkleSpeed * 0.7;
        _emit.speedVariance = 0.8;
        _emit.spread = 0.9;
        _emit.inherit = null;
        _emit.anchor = null;
        _emit.size = 0.08;
        _emit.sizeVariance = 0.6;
        _emit.life = c.sparkleLifetime;
        _emit.lifeVariance = 0.5;
        _emit.spin = 0;
        _emit.tint = null;
        _emit.time = frame.uTime.value;
        this.glitter.emit(count, _emit);
      }
    }
  }

  onDestroy(): void {
    this.activeCount = 0;
    for (const shape of this.crystals) (shape.mesh.geometry as THREE.InstancedBufferGeometry).instanceCount = 0;
  }
}
