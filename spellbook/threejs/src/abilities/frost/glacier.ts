// Glacial Crown: a cold front races along the floor to the aimed point, the disc freezes outward
// to its boundary and a wall of crystal tears up out of the ground around it: a ring of blades
// leaning outward with a skirt of wreckage banked against their feet. It stands, glints and
// breathes cold off its rim, then shatters plate by plate and sinks back into the floor. The
// middle stays open.
//
// A shard's record holds only what the dice decided (a role, a bearing, fractions and jitters)
// and the moment it erupts. Every metre, radian and second comes from the settings each frame,
// so a crown that is already standing follows them.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { crystal } from "../../geometry";
import { createFrostFieldGeometry, createFrostVeilGeometry, frostFieldShape, frostVeilShape, syncFrostField, syncFrostVeil, type FrostFieldState, type FrostVeilState } from "../../materials/frost_field";
import { createGlacierGeometry, createGlacierInstances, glacierShape, syncGlacier, type GlacierInstances } from "../../materials/glacier";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import type { Shape } from "../../wesl";

/** The most shards a cast. */
const MAX_SPIKES = 320;
/** Distinct crystal shapes in the crown: their facets differ, not just their proportions. */
const VARIANTS = 3;
const SLOTS = Math.ceil(MAX_SPIKES / VARIANTS);
const TAU = Math.PI * 2;

/** What a shard is for: where it stands, how tall it is, which way it leans and when it goes up. */
const Role = Object.freeze({
  /** The wall of blades on the boundary. */
  RING: 0,
  /** The broken shards banked against its foot, inside and out. */
  SKIRT: 1,
  /** The spire in the middle (off by default). */
  CORE: 2,
});

type GlacierSettings = typeof settings.glacier;
type GlobalSettings = typeof settings.global;

interface ShardRecord {
  role: number;
  /** Its bearing about the centre, in radians. */
  angle: number;
  /** Ring: -1..1 seat jitter. Skirt: 0..1 across the band. Core: 0..1 out. */
  radial: number;
  /** Held back to push up during the hold. */
  late: boolean;
  /** Demoted to ankle-height wreckage. */
  rubble: boolean;
  heightJitter: number;
  radiusJitter: number;
  leanJitter: number;
  /** -1..1 splay off its own radius. */
  fanJitter: number;
  yaw: number;
  /** 0..1 of its role's scatter. */
  stagger: number;
  /** The age it erupts at, or -1. */
  eruptTime: number;
  breached: boolean;
  crumbled: boolean;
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

/** The shortest signed angle from `b` to `a`, in radians (-π..π). */
function angleDelta(a: number, b: number): number {
  const d = a - b;
  return Math.atan2(Math.sin(d), Math.cos(d));
}

export default class Glacier extends Ability {
  private blades: Shape[] = [];
  private instances: GlacierInstances[] = [];
  private field!: Shape;
  private veil!: Shape;
  /** The geometry settings the shapes were made with. */
  private shapeKey = "";
  private records: ShardRecord[] = [];
  private activeCount = 0;
  private drawn = 0;
  /** Rolled a cast, so no two crowns draw the same ring. */
  private seed = 0;
  /** Seconds since the crown started opening. */
  private openTime = 0;
  /** The bearing the front arrived on: where the sweep starts. */
  private entryAngle = 0;
  private frostDistance = 0;
  private centre = new THREE.Vector3();
  private fieldState: FrostFieldState = { centre: new THREE.Vector3(), radius: 1, quadSize: 1, freeze: 0, fade: 1, seed: 0 };
  private veilState: FrostVeilState = { centre: new THREE.Vector3(), radius: 1, height: 1, turn: 0, fade: 1, seed: 0 };
  private mist!: ParticleSystem;
  private shards!: ParticleSystem;
  private glitter!: ParticleSystem;
  private snow!: ParticleSystem;
  private mistEmitter!: RateEmitter;
  private glitterEmitter!: RateEmitter;
  private snowEmitter!: RateEmitter;
  private rimeEmitter!: RateEmitter;
  private vapourEmitter!: RateEmitter;
  private ringEmitter!: RateEmitter;

  createShaders(): void {
    for (let v = 0; v < VARIANTS; v++) {
      const instances = createGlacierInstances(SLOTS);
      // A blade's seed belongs to its slot.
      for (let i = 0; i < SLOTS; i++) instances.place.array[i * 4 + 3] = rand() * 10;
      const shape = this.shape(glacierShape(createGlacierGeometry(this.buildCrystal(v), instances)));
      shape.mesh.frustumCulled = false;
      shape.mesh.renderOrder = 2;
      this.blades.push(shape);
      this.instances.push(instances);
    }
    this.shapeKey = this.geometryKey();

    // The sheet of ice on the floor: over the decals, under the crystals.
    this.field = this.shape(frostFieldShape(createFrostFieldGeometry()));
    this.field.mesh.renderOrder = 7;
    this.field.mesh.frustumCulled = false;
    this.field.mesh.visible = false;

    // The curtain of cold air standing on the boundary.
    this.veil = this.shape(frostVeilShape(createFrostVeilGeometry()));
    this.veil.mesh.renderOrder = 9;
    this.veil.mesh.frustumCulled = false;
    this.veil.mesh.visible = false;

    for (let i = 0; i < MAX_SPIKES; i++) {
      this.records.push({ role: Role.SKIRT, angle: 0, radial: 0, late: false, rubble: false, heightJitter: 0, radiusJitter: 0, leanJitter: 0, fanJitter: 0, yaw: 0, stagger: 0, eruptTime: -1, breached: false, crumbled: false });
    }
  }

  /** One crystal shape: the variant only moves the seed. */
  private buildCrystal(variant: number) {
    const c = settings.glacier;
    return crystal({ seed: 3.9 + variant * 17.3, sides: c.facets, taper: c.taper, roughness: c.roughness, bend: c.bend });
  }

  private geometryKey(): string {
    const c = settings.glacier;
    return `${Math.round(c.facets)}|${c.taper.toFixed(3)}|${c.roughness.toFixed(3)}|${c.bend.toFixed(3)}`;
  }

  /** Remakes the crystal shapes when a shape setting moves (facets, taper, roughness and bend
   * are in the geometry). */
  private syncGeometry(): void {
    const key = this.geometryKey();
    if (key === this.shapeKey) return;
    this.shapeKey = key;
    for (let v = 0; v < VARIANTS; v++) {
      const mesh = this.blades[v].mesh;
      const previous = mesh.geometry as THREE.InstancedBufferGeometry;
      const geometry = createGlacierGeometry(this.buildCrystal(v), this.instances[v]);
      geometry.instanceCount = previous.instanceCount;
      mesh.geometry = geometry;
      previous.dispose();
    }
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Cold air rolling off the ice: not added light, it has to hide what's behind it.
    this.mist = particles.get("glacier.mist", { capacity: 3600, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.2 });
    this.mist.uniforms.uDrag.value = 2.1;
    this.mist.uniforms.uEndSize.value = 3.6;
    this.mist.uniforms.uSizeIn.value = 0.1;
    this.mist.uniforms.uFadeIn.value = 0.14;
    this.mist.uniforms.uFadeOut.value = 0.28;

    // Chips torn off the shards as they punch through the floor, and again as they break up.
    this.shards = particles.get("glacier.shards", { capacity: 3000, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.shards.uniforms.uDrag.value = 0.2;
    this.shards.uniforms.uEndSize.value = 0.8;
    this.shards.uniforms.uFadeOut.value = 0.74;

    // The glitter lifting off the field.
    this.glitter = particles.get("glacier.glitter", { capacity: 3000, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.glitter.uniforms.uDrag.value = 1.1;
    this.glitter.uniforms.uEndSize.value = 0.18;
    this.glitter.uniforms.uSizeIn.value = 0.05;
    this.glitter.uniforms.uFadeIn.value = 0.06;
    this.glitter.uniforms.uFadeOut.value = 0.35;

    // Ice dust falling through the crown from above it.
    this.snow = particles.get("glacier.snow", { capacity: 2600, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.5 });
    this.snow.uniforms.uDrag.value = 1.6;
    this.snow.uniforms.uEndSize.value = 0.5;
    this.snow.uniforms.uSizeIn.value = 0.08;
    this.snow.uniforms.uFadeIn.value = 0.12;
    this.snow.uniforms.uFadeOut.value = 0.5;

    this.mistEmitter = new RateEmitter();
    this.glitterEmitter = new RateEmitter();
    this.snowEmitter = new RateEmitter();
    this.rimeEmitter = new RateEmitter();
    this.vapourEmitter = new RateEmitter();
    this.ringEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.drawn;
  }

  /** The crown blooms, then stands. */
  get impactDuration(): number {
    return Math.max(0.2, settings.glacier.lifetime * settings.global.lifetime);
  }

  /** The collapse: a stagger, then the break-up and the sink. */
  get fadeDuration(): number {
    const c = settings.glacier;
    return Math.max(0.2, c.shatterDelay + c.shatterStagger + c.sinkTime);
  }

  /** The footprint, in metres. */
  get radius(): number {
    return Math.max(0.05, settings.glacier.zoneRadius);
  }

  /** The centre of the crown: the far end of the aimed line. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** Where the front leaves the caster. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.glacier;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** How far the sheet has spread, 0..1 of the boundary. */
  private openAmount(): number {
    const snap = Math.max(0.02, settings.glacier.snapTime);
    return Easing.outCubic(saturate(this.openTime / snap));
  }

  /** How far the thaw has eaten back into the sheet, 0..1. */
  private thawAmount(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    const c = settings.glacier;
    const hold = c.shatterDelay * 0.35;
    return saturate((this.fadeTime - hold) / Math.max(0.05, this.fadeDuration - hold));
  }

  /** Where a shard stands. */
  private spikePosition(record: ShardRecord, c: GlacierSettings, out: THREE.Vector3): THREE.Vector3 {
    const centre = this.centre;
    const R = this.radius;
    let r;
    if (record.role === Role.RING) {
      r = R * (c.ringSeat + record.radial * c.ringScatter);
    } else if (record.role === Role.CORE) {
      r = R * c.coreSpread * record.radial;
    } else {
      // A band around the wall, not a disc: the wreckage banks up against the ring on both
      // sides of it.
      r = R * (c.skirtSeat + Math.pow(record.radial, c.skirtBias) * c.skirtBand);
    }
    return out.set(centre.x + Math.cos(record.angle) * r, 0, centre.z + Math.sin(record.angle) * r);
  }

  /** A shard's full height, in metres. The ring's rides two harmonics of its own bearing,
   * seeded a cast, so the crest is uneven. */
  private spikeHeight(record: ShardRecord, c: GlacierSettings, g: GlobalSettings): number {
    let h;
    if (record.role === Role.RING) {
      const wave = Math.sin(record.angle * 3 + this.seed) * 0.62 + Math.sin(record.angle * 5 - this.seed * 2.1) * 0.38;
      h = c.ringHeight * (1 + c.ringWave * wave);
    } else if (record.role === Role.CORE) {
      h = c.coreHeight * lerp(1, 0.55, record.radial);
    } else {
      // Tallest where it meets the wall and tapering away on both sides.
      h = c.skirtHeight * lerp(0.55, 1.2, 1 - Math.abs(record.radial - 0.5) * 2);
    }
    h *= 1 + record.heightJitter * c.heightJitter * g.randomness;
    if (record.rubble) h *= c.rubbleScale;
    return Math.max(0.02, h);
  }

  /** A shard's base radius, in metres. */
  private spikeRadius(record: ShardRecord, c: GlacierSettings, g: GlobalSettings): number {
    const role = record.role === Role.RING ? 1 : record.role === Role.CORE ? 1.35 : 0.85;
    const jitter = 1 + record.radiusJitter * c.radiusJitter * g.randomness;
    return Math.max(0.01, c.radius * role * jitter * (record.rubble ? 1.3 : 1));
  }

  /** How far a shard leans away from the middle, in radians. */
  private spikeLean(record: ShardRecord, c: GlacierSettings, g: GlobalSettings): number {
    const base = record.role === Role.RING ? c.ringLean : record.role === Role.CORE ? c.coreLean : c.skirtLean;
    return base * (1 + record.leanJitter * c.leanJitter * g.randomness);
  }

  onSpawn(): void {
    const c = settings.glacier;

    this.mistEmitter.reset();
    this.glitterEmitter.reset();
    this.snowEmitter.reset();
    this.rimeEmitter.reset();
    this.vapourEmitter.reset();
    this.ringEmitter.reset();

    this.frostDistance = 0;
    this.openTime = 0;
    this.seed = rand() * 100;
    // The sweep starts on the near side: the bearing from the centre back toward the caster.
    this.entryAngle = Math.atan2(-this.direction.z, -this.direction.x);

    const wanted = Math.min(MAX_SPIKES, Math.max(1, Math.round(c.spikeCount * c.density)));
    const ringCount = Math.round(wanted * saturate(c.ringShare));
    const coreCount = Math.round(wanted * saturate(c.coreShare));
    const lateCount = Math.round(wanted * saturate(c.lateShare));

    this.activeCount = wanted;

    for (let i = 0; i < wanted; i++) {
      const record = this.records[i];

      record.eruptTime = -1;
      record.breached = false;
      record.crumbled = false;
      record.yaw = rand() * TAU;
      record.stagger = rand();
      record.heightJitter = randRange(-1, 1);
      record.radiusJitter = randRange(-1, 1);
      record.leanJitter = randRange(-1, 1);
      record.fanJitter = randRange(-1, 1);

      if (i < ringCount) {
        record.role = Role.RING;
        // Evenly stepped around the circle with a jittered stride, so the wall has no gaps but
        // never looks stamped.
        record.angle = ((i + randRange(-0.4, 0.4)) / Math.max(1, ringCount)) * TAU;
        record.radial = randRange(-1, 1);
        record.rubble = rand() < c.rubble * 0.35;
      } else if (i < ringCount + coreCount) {
        record.role = Role.CORE;
        record.angle = rand() * TAU;
        record.radial = Math.sqrt(rand());
        record.rubble = false;
      } else {
        record.role = Role.SKIRT;
        record.angle = rand() * TAU;
        // Flat across the band: the skirt is an annulus, not a disc.
        record.radial = rand();
        record.rubble = rand() < c.rubble;
      }

      // Only the skirt is held back: sharing the wall out over the hold would break the sweep.
      record.late = record.role === Role.SKIRT && i >= wanted - lateCount;
    }

    for (let i = wanted; i < MAX_SPIKES; i++) this.records[i].eruptTime = -1;
    for (const shape of this.blades) (shape.mesh.geometry as THREE.InstancedBufferGeometry).instanceCount = 0;
    this.drawn = 0;

    this.field.mesh.visible = false;
    this.veil.mesh.visible = false;

    this.sync(1);
    this.muzzleFx();
  }

  /** Gives every shard the moment it goes up: the ring sweeps around from the near side, the
   * skirt follows it outward, the spire comes up last and the late ones are scattered across
   * the hold. */
  private scheduleEruption(): void {
    const c = settings.glacier;
    const hold = Math.max(0.2, c.lifetime * settings.global.lifetime);

    for (let i = 0; i < this.activeCount; i++) {
      const record = this.records[i];
      let delay;

      if (record.late) {
        delay = hold * (0.12 + record.stagger * saturate(c.bloomSpread));
      } else if (record.role === Role.RING) {
        // 0 on the near side, 1 at the far side: the two arms of the wave meet behind the crown.
        const around = Math.abs(angleDelta(record.angle, this.entryAngle)) / Math.PI;
        delay = around * c.sweepTime + record.stagger * c.stagger;
      } else if (record.role === Role.CORE) {
        delay = c.coreDelay + record.stagger * c.stagger;
      } else {
        delay = c.skirtDelay + record.radial * c.skirtWave + record.stagger * c.stagger;
      }

      record.eruptTime = this.age + delay;
    }
  }

  /** How far out of the ground a shard is: 0 to 1, with a springy overshoot past 1; negative
   * while it's still buried. */
  private emergence(record: ShardRecord, c: GlacierSettings): number {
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

  /** How far the ice has crystallised up the shard's own axis, 0..1: done just before the shard
   * tops out, so the freeze front is still travelling while the body moves. */
  private growth(record: ShardRecord, c: GlacierSettings): number {
    if (record.eruptTime < 0) return 0;
    const elapsed = this.age - record.eruptTime;
    return saturate(elapsed / Math.max(0.02, c.riseTime * 0.85));
  }

  /** How far a shard has broken up, 0..1: only in the collapse. */
  private shatterAmount(record: ShardRecord, c: GlacierSettings): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    const delay = c.shatterDelay + record.stagger * c.shatterStagger;
    return saturate((this.fadeTime - delay) / Math.max(0.05, c.sinkTime));
  }

  /** Places every shard from the live settings. */
  private updateSpikes(): void {
    const c = settings.glacier;
    const g = settings.global;
    const birthFade = Math.max(0.02, c.birthFade);
    const used = [0, 0, 0];

    for (let i = 0; i < this.activeCount; i++) {
      const record = this.records[i];
      const variant = i % VARIANTS;
      const slot = (i / VARIANTS) | 0;
      const { place, turn, size, state } = this.instances[variant];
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
        size.array[at + 3] = 0;
        state.array[at] = 0;
        continue;
      }

      const height = this.spikeHeight(record, c, g);
      const radius = this.spikeRadius(record, c, g);
      const shatter = this.shatterAmount(record, c);

      // Chips as it breaks the surface, and again as it breaks up.
      if (!record.breached && emerge > 0.22) {
        record.breached = true;
        this.breachFx(record, c, g, radius);
      }
      if (!record.crumbled && shatter > 0.12) {
        record.crumbled = true;
        this.crumbleFx(record, c, g, radius, height);
      }

      // Thrown outward, and fanned off its own radius: neighbouring blades are splayed to
      // either side of the radius they stand on, so they cross as they go over.
      const bearing = record.angle + record.fanJitter * c.fan;
      _lean.set(Math.cos(bearing), 0, Math.sin(bearing));
      if (_lean.lengthSq() < 1e-6) _lean.copy(this.direction);
      _lean.normalize();

      // Turning about (up × lean) tips the crystal's own +Y toward `lean`.
      _axis.crossVectors(_up, _lean).normalize();
      _tilt.setFromAxisAngle(_axis, this.spikeLean(record, c, g));
      _spin.setFromAxisAngle(_up, record.yaw * c.twist);
      _tilt.multiply(_spin);

      // It slides up out of the floor, and drops back in as it goes.
      const settled = Math.min(1, emerge);
      this.spikePosition(record, c, _place);
      _place.y = (emerge - 1) * height * 0.9;
      if (shatter > 0) _place.y -= Easing.inCubic(shatter) * (height * 0.45 + radius + 0.3);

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
      size.array[at + 3] = this.growth(record, c);
      state.array[at] = shatter;
    }

    this.drawn = 0;
    for (let v = 0; v < VARIANTS; v++) {
      (this.blades[v].mesh.geometry as THREE.InstancedBufferGeometry).instanceCount = used[v];
      this.instances[v].place.needsUpdate = true;
      this.instances[v].turn.needsUpdate = true;
      this.instances[v].size.needsUpdate = true;
      this.instances[v].state.needsUpdate = true;
      this.drawn += used[v];
    }
  }

  /**
   * The live settings and the cast's state for the blades, the sheet, the curtain and the four
   * particle systems.
   * @param fade 1 while the crown stands, falling to 0 as it goes
   */
  private sync(fade: number): void {
    const c = settings.glacier;
    const g = settings.global;
    const travelling = this.phase === AbilityPhase.TRAVEL;

    this.centrePoint(this.centre);
    this.syncGeometry();
    for (const shape of this.blades) syncGlacier(shape);

    const centre = this.centre;
    const radius = this.radius;
    const open = travelling ? 0 : this.openAmount();
    const thaw = this.thawAmount();
    const freeze = open * (1 - thaw);

    // The sheet.
    const fieldState = this.fieldState;
    fieldState.centre.set(centre.x, c.fieldHeight, centre.z);
    fieldState.radius = radius;
    fieldState.quadSize = (radius + c.fieldBoundary + 0.8) * 2;
    fieldState.freeze = freeze;
    fieldState.fade = fade;
    fieldState.seed = this.seed;
    syncFrostField(this.field, fieldState);
    this.field.mesh.visible = !travelling && freeze > 0.002 && fade > 0.002;

    // The curtain.
    const veilHeight = Math.max(0.05, c.veilHeight * Easing.outCubic(open));
    const veilState = this.veilState;
    veilState.centre.set(centre.x, veilHeight * 0.5, centre.z);
    veilState.radius = radius * c.veilRadius;
    veilState.height = veilHeight;
    veilState.turn = this.seed + this.age * c.veilSpin * TAU;
    veilState.fade = fade * (1 - thaw);
    veilState.seed = this.seed;
    syncFrostVeil(this.veil, veilState);
    this.veil.mesh.visible = !travelling && c.veil > 0.001 && open > 0.02 && veilState.fade > 0.004;

    this.mist.setGradient(getColor(c.colorMistA), getColor(c.colorMistB), getColor(c.colorMistC), getColor(c.colorMistD));
    this.mist.uniforms.uGravity.value.set(0, c.mistRise, 0);
    this.mist.uniforms.uSizeScale.value = c.mistSize * g.particleSize;
    this.mist.uniforms.uLifeScale.value = c.mistLifetime * 0.5 * g.particleLifetime;
    this.mist.uniforms.uSpeedScale.value = c.mistSpeed * g.particleSpeed;
    this.mist.uniforms.uOpacity.value = c.mistOpacity * g.opacity;
    this.mist.uniforms.uTurbulence.value = c.mistTurbulence * g.turbulence;

    this.shards.setGradient(getColor(c.colorShardA), getColor(c.colorShardB), getColor(c.colorShardC), getColor(c.colorShardD));
    this.shards.uniforms.uGravity.value.set(0, c.shardGravity, 0);
    this.shards.uniforms.uSizeScale.value = c.shardSize * g.particleSize * 7;
    this.shards.uniforms.uLifeScale.value = g.particleLifetime;
    this.shards.uniforms.uSpeedScale.value = g.particleSpeed;
    this.shards.uniforms.uOpacity.value = g.opacity;

    this.glitter.setGradient(getColor(c.colorGlitterA), getColor(c.colorGlitterB), getColor(c.colorGlitterC), getColor(c.colorGlitterD));
    this.glitter.uniforms.uGravity.value.set(0, c.glitterRise, 0);
    this.glitter.uniforms.uSizeScale.value = c.glitterSize * g.particleSize * 7;
    this.glitter.uniforms.uLifeScale.value = c.glitterLifetime * 0.5 * g.particleLifetime;
    this.glitter.uniforms.uSpeedScale.value = g.particleSpeed;
    this.glitter.uniforms.uOpacity.value = g.opacity;
    this.glitter.uniforms.uGlow.value = c.glitterGlow * g.glow;
    this.glitter.uniforms.uTurbulence.value = c.glitterTurbulence * g.turbulence;

    this.snow.setGradient(getColor(c.colorSnowA), getColor(c.colorSnowB), getColor(c.colorSnowC), getColor(c.colorSnowD));
    // Negative: this one is falling.
    this.snow.uniforms.uGravity.value.set(0, c.snowFall, 0);
    this.snow.uniforms.uSizeScale.value = c.snowSize * g.particleSize * 7;
    this.snow.uniforms.uLifeScale.value = c.snowLifetime * 0.5 * g.particleLifetime;
    this.snow.uniforms.uSpeedScale.value = g.particleSpeed;
    this.snow.uniforms.uOpacity.value = g.opacity;
    this.snow.uniforms.uGlow.value = c.snowGlow * g.glow;
    this.snow.uniforms.uTurbulence.value = c.snowTurbulence * g.turbulence;
  }

  /** The puff at the caster's hand as the front leaves it. */
  private muzzleFx(): void {
    const c = settings.glacier;
    const g = settings.global;

    this.handPoint(_pos);

    this.ctx.bursts.spawn(BurstMode.FROST, _pos, {
      radius: c.muzzleSize * 0.25,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.45,
      intensity: c.muzzleIntensity,
      opacity: 0.75,
      fresnel: 1.4,
      displace: 0.5,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    _emit.position = _pos;
    _emit.radius = 0.18;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.6).setY(0.4).normalize();
    _emit.speed = c.shardSpeed * 0.9;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.85;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.12;
    _emit.sizeVariance = 0.7;
    _emit.life = c.shardLifetime * 0.8;
    _emit.lifeVariance = 0.5;
    _emit.spin = 7;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.shards.emit(Math.round(20 * g.particleCount), _emit);

    _emit.speed = c.glitterSpeed * 0.8;
    _emit.spread = 0.9;
    _emit.size = 0.09;
    _emit.life = c.glitterLifetime * 0.7;
    _emit.spin = 0;
    this.glitter.emit(Math.round(30 * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  /** Fog, glitter and rime laid under the front while it races out. */
  private frontFx(dt: number): void {
    const c = settings.glacier;
    const g = settings.global;
    const time = frame.uTime.value;

    // Fog boiling off the freezing floor.
    const mistCount = Math.round(this.mistEmitter.tick(dt, c.mistRate * 0.5) * g.particleCount);
    if (mistCount > 0) {
      _emit.position = _pos.copy(this.position).setY(0.12);
      _emit.radius = 0.5;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.mistSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.7;
      _emit.sizeVariance = 0.5;
      _emit.life = c.mistLifetime * 0.8;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.5;
      _emit.tint = null;
      _emit.time = time;
      this.mist.emit(mistCount, _emit);
    }

    // Glitter thrown up off the fracture.
    const glitterCount = Math.round(this.glitterEmitter.tick(dt, c.glitterRate * 0.4) * g.particleCount);
    if (glitterCount > 0) {
      _emit.position = _pos.copy(this.position).setY(0.3);
      _emit.radius = 0.4;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.glitterSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.85;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.08;
      _emit.sizeVariance = 0.6;
      _emit.life = c.glitterLifetime * 0.8;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.glitter.emit(glitterCount, _emit);
    }

    // Rime laid on the floor as the front passes over it.
    const frostStep = 1 / Math.max(0.05, c.trailFrostRate);
    while (this.front - this.frostDistance >= frostStep) {
      this.frostDistance += frostStep;
      const s = saturate(this.frostDistance / this.length);
      this.pointAt(s, _pos);
      _pos.x += this.side.x * randRange(-0.9, 0.9);
      _pos.z += this.side.z * randRange(-0.9, 0.9);

      this.ctx.decals.spawn(DecalType.FROST, _pos, {
        radius: c.trailFrostRadius * randRange(0.55, 1.1),
        life: c.frostLife * 0.8,
        width: c.frostCrystals,
        intensity: c.frostIntensity,
        colorA: getColor(c.colorFrost),
        colorB: getColor(c.colorFrostEdge),
      });
    }
  }

  /** Chips and a puff where a shard breaks the surface. */
  private breachFx(record: ShardRecord, c: GlacierSettings, g: GlobalSettings, radius: number): void {
    const time = frame.uTime.value;

    this.spikePosition(record, c, _pos).setY(0.08);

    _emit.position = _pos;
    _emit.radius = radius * 0.9;
    // Chips are thrown outward, away from the middle of the crown: the way the shard leans.
    _emit.direction = _dir.set(Math.cos(record.angle) * 0.55, 1, Math.sin(record.angle) * 0.55).normalize();
    _emit.speed = c.shardSpeed;
    _emit.speedVariance = 0.7;
    _emit.spread = 0.7;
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

    // Only some shards puff: a few hundred steaming at once buries the crown in haze.
    if (rand() < 0.35) {
      _emit.speed = c.mistSpeed * 0.8;
      _emit.spread = 1.0;
      _emit.size = 0.55;
      _emit.sizeVariance = 0.5;
      _emit.life = c.mistLifetime * 0.7;
      _emit.spin = 0.5;
      this.mist.emit(Math.round(2 * g.particleCount), _emit);
    }

    // A collar of rime around the foot of a ring blade, so the wall is seated on the ground.
    if (record.role === Role.RING && rand() < 0.5) {
      this.spikePosition(record, c, _pos);
      this.ctx.decals.spawn(DecalType.FROST, _pos, {
        radius: radius * c.frostCollar * randRange(0.7, 1.3),
        life: c.frostLife,
        width: c.frostCrystals,
        intensity: c.frostIntensity * 0.9,
        colorA: getColor(c.colorFrost),
        colorB: getColor(c.colorFrostEdge),
      });
    }
  }

  /** The burst of plates when a shard starts to come apart. */
  private crumbleFx(record: ShardRecord, c: GlacierSettings, g: GlobalSettings, radius: number, height: number): void {
    const time = frame.uTime.value;

    this.spikePosition(record, c, _pos).setY(height * 0.45);

    _emit.position = _pos;
    _emit.radius = radius * 1.1;
    _emit.direction = _dir.set(Math.cos(record.angle) * 0.7, 0.7, Math.sin(record.angle) * 0.7).normalize();
    _emit.speed = c.shardSpeed * 0.75;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.13;
    _emit.sizeVariance = 0.8;
    _emit.life = c.shardLifetime * 1.2;
    _emit.lifeVariance = 0.5;
    _emit.spin = 9;
    _emit.tint = null;
    _emit.time = time;
    this.shards.emit(Math.round(c.shatterShards * g.particleCount), _emit);

    if (rand() < 0.5) {
      _emit.speed = c.glitterSpeed * 0.6;
      _emit.spread = 1.0;
      _emit.size = 0.07;
      _emit.life = c.glitterLifetime;
      _emit.spin = 0;
      this.glitter.emit(Math.round(6 * g.particleCount), _emit);
    }
  }

  /**
   * Everything the standing crown sheds: cold spilling off the rim, snow through the middle,
   * glitter off the sheet, rime creeping around the boundary, vapour shells off the wall and
   * pressure rings across the floor.
   * @param scale 0..1: thinned out as the crown collapses
   */
  private fieldFx(dt: number, scale: number): void {
    const c = settings.glacier;
    const g = settings.global;
    const time = frame.uTime.value;
    const centre = this.centre;
    const radius = this.radius;
    const open = this.openAmount();

    // Cold air pouring off the rim and out across the floor.
    const mistCount = Math.round(this.mistEmitter.tick(dt, c.mistRate * scale) * g.particleCount);
    if (mistCount > 0) {
      const a = rand() * TAU;
      const r = radius * randRange(0.75, 1.05);
      _pos.set(centre.x + Math.cos(a) * r, randRange(0.05, 0.5), centre.z + Math.sin(a) * r);
      _emit.position = _pos;
      _emit.radius = radius * 0.18;
      // Outward and barely up: heavy air falling off a wall of ice.
      _emit.direction = _dir.set(Math.cos(a), 0.18, Math.sin(a)).normalize();
      _emit.speed = c.mistSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.6;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.85;
      _emit.sizeVariance = 0.5;
      _emit.life = c.mistLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.4;
      _emit.tint = null;
      _emit.time = time;
      this.mist.emit(mistCount, _emit);
    }

    // Glitter lifting off the sheet.
    const glitterCount = Math.round(this.glitterEmitter.tick(dt, c.glitterRate * scale) * g.particleCount);
    if (glitterCount > 0) {
      const a = rand() * TAU;
      const r = radius * Math.sqrt(rand());
      _pos.set(centre.x + Math.cos(a) * r, randRange(0.05, 0.6), centre.z + Math.sin(a) * r);
      _emit.position = _pos;
      _emit.radius = radius * 0.15;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.glitterSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.8;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.08;
      _emit.sizeVariance = 0.6;
      _emit.life = c.glitterLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.glitter.emit(glitterCount, _emit);
    }

    // And ice dust falling back through it.
    const snowCount = Math.round(this.snowEmitter.tick(dt, c.snowRate * scale) * g.particleCount);
    if (snowCount > 0) {
      const a = rand() * TAU;
      const r = radius * c.snowInset * Math.sqrt(rand());
      _pos.set(centre.x + Math.cos(a) * r, c.ringHeight * c.snowHeight * open, centre.z + Math.sin(a) * r);
      _emit.position = _pos;
      _emit.radius = radius * 0.25;
      _emit.direction = _dir.set(0, -1, 0);
      _emit.speed = c.snowSpeed;
      _emit.speedVariance = 0.6;
      _emit.spread = 0.5;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.07;
      _emit.sizeVariance = 0.7;
      _emit.life = c.snowLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.snow.emit(snowCount, _emit);
    }

    // Rime creeping around the boundary.
    const rimeCount = this.rimeEmitter.tick(dt, c.rimeRate * scale);
    for (let i = 0; i < rimeCount; i++) {
      const a = rand() * TAU;
      const r = radius * randRange(0.7, 1.05);
      _pos.set(centre.x + Math.cos(a) * r, 0, centre.z + Math.sin(a) * r);
      this.ctx.decals.spawn(DecalType.FROST, _pos, {
        radius: c.rimeRadius * randRange(0.7, 1.3),
        life: c.frostLife,
        width: c.frostCrystals,
        intensity: c.frostIntensity,
        colorA: getColor(c.colorFrost),
        colorB: getColor(c.colorFrostEdge),
      });
    }

    // Vapour shells shed off the wall: kept low and squashed, so they read as cold coming off
    // the ice, not as bubbles in mid-air.
    const vapourCount = this.vapourEmitter.tick(dt, c.vapourRate * scale);
    for (let i = 0; i < vapourCount; i++) {
      const a = rand() * TAU;
      const x = centre.x + Math.cos(a) * radius * randRange(0.5, 0.95);
      const y = c.ringHeight * randRange(0.05, 0.3) * open;
      const z = centre.z + Math.sin(a) * radius * randRange(0.5, 0.95);
      _pos.set(x, y, z);
      this.ctx.bursts.spawn(BurstMode.FROST, _pos, {
        radius: c.vapourSize * 0.3,
        endRadius: c.vapourSize * g.explosionIntensity,
        life: 0.75,
        intensity: c.vapourIntensity,
        opacity: 0.28,
        fresnel: 1.8,
        displace: 0.55,
        squash: 0.5,
        colorA: getColor(c.colorBurstA),
        colorB: getColor(c.colorBurstB),
        colorC: getColor(c.colorBurstC),
      });
    }

    // Pressure rings pushed out across the floor.
    const ringCount = this.ringEmitter.tick(dt, c.ringRate * scale);
    for (let i = 0; i < ringCount; i++) {
      this.ctx.decals.spawn(DecalType.SHOCKWAVE, centre, {
        radius: radius * 1.08,
        life: 0.8,
        width: 0.05,
        intensity: 0.55,
        colorA: getColor(c.colorShockA),
        colorB: getColor(c.colorShockB),
      });
    }
  }

  onTravel(dt: number): void {
    this.sync(1);
    this.updateSpikes();

    // The light rides the front, a little off the floor.
    this.position.y = 0.35;

    this.frontFx(dt);
    this.ctx.shake.rumble(settings.glacier.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.glacier;
    const g = settings.global;
    const time = frame.uTime.value;

    this.openTime = 0;
    this.scheduleEruption();
    this.centrePoint(_pos);
    _pos.y = 0.5;

    // The shell of freezing vapour thrown off as the sheet snaps outward.
    this.ctx.bursts.spawn(BurstMode.FROST, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.9,
      intensity: c.burstIntensity,
      opacity: 0.8,
      fresnel: 1.4,
      displace: 0.6,
      squash: 0.6,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring that snaps outward across the floor, past the boundary.
    this.centrePoint(_pos);
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, { radius: c.shockRadius * g.explosionIntensity, life: 0.8, width: 0.05, intensity: 1.0, colorA: getColor(c.colorShockA), colorB: getColor(c.colorShockB) });

    // The sheet of rime the crown is seated on.
    this.ctx.decals.spawn(DecalType.FROST, _pos, { radius: this.radius * c.frostSpread, life: c.frostLife * 1.4, width: c.frostCrystals, intensity: c.frostIntensity, colorA: getColor(c.colorFrost), colorB: getColor(c.colorFrostEdge) });

    // Chips, fog and glitter blown out of the bloom.
    this.centrePoint(_pos).setY(0.4);
    _emit.position = _pos;
    _emit.radius = this.radius * 0.5;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.shardSpeed * 1.7;
    _emit.speedVariance = 0.8;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.15;
    _emit.sizeVariance = 0.8;
    _emit.life = c.shardLifetime * 1.3;
    _emit.lifeVariance = 0.5;
    _emit.spin = 9;
    _emit.tint = null;
    _emit.time = time;
    this.shards.emit(Math.round(c.burstShards * g.particleCount), _emit);

    _emit.radius = this.radius * 0.8;
    _emit.speed = c.mistSpeed * 2.2;
    _emit.spread = 1.0;
    _emit.size = 1.3;
    _emit.life = c.mistLifetime * 1.3;
    _emit.spin = 0.6;
    this.mist.emit(Math.round(c.burstMist * g.particleCount), _emit);

    _emit.radius = this.radius * 0.6;
    _emit.speed = c.glitterSpeed * 1.5;
    _emit.spread = 0.9;
    _emit.size = 0.1;
    _emit.life = c.glitterLifetime * 1.2;
    _emit.spin = 0;
    this.glitter.emit(Math.round(c.burstGlitter * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.5 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.glacier;
    this.openTime += dt;

    // `t` runs 0..1 while the crown stands, then 1..2 while it collapses. The thaw carries the
    // sheet and the curtain out; this takes the last of the alpha with it.
    const fade = t <= 1 ? 1 : 1 - Easing.inQuad(saturate(t - 1));

    this.sync(fade);
    this.updateSpikes();

    // The light climbs into the crown and stays there.
    this.centrePoint(this.position);
    this.position.y = c.ringHeight * saturate(c.lightHeight) * this.openAmount();

    this.fieldFx(dt, fade * (t <= 1 ? 1 : 0.35));
    this.ctx.shake.rumble(c.holdShake * fade * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.activeCount = 0;
    this.drawn = 0;
    for (const shape of this.blades) (shape.mesh.geometry as THREE.InstancedBufferGeometry).instanceCount = 0;
    this.field.mesh.visible = false;
    this.veil.mesh.visible = false;
  }
}
