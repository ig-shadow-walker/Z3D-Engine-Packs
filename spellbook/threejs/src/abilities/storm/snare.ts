// Voltaic Snare: a trap, not a throw. A leash of lightning runs out along the floor to the aimed
// point; where it arrives the ground takes a charge and a tower of lightning stands up on it: a
// pinched column of helical strands, tendrils crawling out over the floor to the boundary, arcs
// skittering around the rim, and a charged circle under it all. It holds, pulling motes inward
// and up, burning the floor around its edge, then lets go.
//
// The whole cage is in the shader: a cast keeps its seed and how long the trap has been open,
// and every metre, radian and second comes from the settings each frame.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { createBoltRibbonGeometry } from "../../geometry";
import { SnarePass, createSnareFieldGeometry, snareCageShape, snareFieldShape, syncSnareCage, syncSnareField, type SnareFieldState, type SnareState } from "../../materials/snare";
import { Easing, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import type { Shape } from "../../wesl";

/** The most ribbons each role may have. */
const MAX_LEASH = 6;
const MAX_COLUMN = 16;
const MAX_TENDRIL = 20;
const MAX_RIM = 14;
const MAX_FILAMENTS = MAX_LEASH + MAX_COLUMN + MAX_TENDRIL + MAX_RIM;
/** Samples along one ribbon: how fine a kink can be. */
const NODES = 64;
/** How many points one frame's sparks, and its updraft motes, are split between. */
const SPARK_BATCHES = 5;
const UPDRAFT_BATCHES = 4;

const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();

function clampCount(value: number, max: number): number {
  return Math.max(0, Math.min(max, Math.round(value)));
}

export default class Snare extends Ability {
  private geometry!: THREE.InstancedBufferGeometry;
  /** The halo, then the core: two passes over the same ribbons. */
  private cage: { shape: Shape; pass: number }[] = [];
  private field!: Shape;
  /** Rolled a cast, so no two traps draw the same cage. */
  private seed = 0;
  /** Seconds since the trap snapped open. */
  private openTime = 0;
  /** Metres of the leash's travel already paid out in ground burns. */
  private burnDistance = 0;
  private filamentCount = 1;
  private readonly state: SnareState = { centre: new THREE.Vector3(), hand: new THREE.Vector3(), front: new THREE.Vector3(), radius: 1, height: 1, fade: 1, seed: 0, counts: { leash: 0, column: 0, tendril: 0, rim: 0 } };
  private readonly fieldState: SnareFieldState = { centre: new THREE.Vector3(), turn: 0, radius: 1, quadSize: 1, fade: 1, seed: 0 };
  private sparks!: ParticleSystem;
  private updraft!: ParticleSystem;
  private smoke!: ParticleSystem;
  private debris!: ParticleSystem;
  private sparkEmitter!: RateEmitter;
  private updraftEmitter!: RateEmitter;
  private smokeEmitter!: RateEmitter;
  private debrisEmitter!: RateEmitter;
  private arcEmitter!: RateEmitter;
  private pulseEmitter!: RateEmitter;
  private ringEmitter!: RateEmitter;

  createShaders(): void {
    this.geometry = createBoltRibbonGeometry(NODES, MAX_FILAMENTS);
    [SnarePass.GLOW, SnarePass.CORE].forEach((pass, index) => {
      const shape = this.shape(snareCageShape(this.geometry, pass));
      shape.mesh.frustumCulled = false;
      // The halo first, so the core adds on top of it.
      shape.mesh.renderOrder = 11 + index * 2;
      this.cage.push({ shape, pass });
    });

    this.field = this.shape(snareFieldShape(createSnareFieldGeometry()));
    this.field.mesh.name = "SnareField";
    // Over the decals, under the cage.
    this.field.mesh.renderOrder = 7;
    this.field.mesh.frustumCulled = false;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Sparks: streaks stretched along their velocity, under gravity.
    this.sparks = particles.get("snare.sparks", { capacity: 4000, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.4;
    this.sparks.uniforms.uEndSize.value = 0.25;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.03;
    this.sparks.uniforms.uFadeOut.value = 0.45;

    // The updraft: motes drawn in across the floor and up the column.
    this.updraft = particles.get("snare.updraft", { capacity: 3000, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.updraft.uniforms.uDrag.value = 0.9;
    this.updraft.uniforms.uEndSize.value = 0.2;
    this.updraft.uniforms.uSizeIn.value = 0.05;
    this.updraft.uniforms.uFadeIn.value = 0.1;
    this.updraft.uniforms.uFadeOut.value = 0.45;

    // Haze off the charged floor: not added light, so it hides what's behind it.
    this.smoke = particles.get("snare.smoke", { capacity: 2000, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.smoke.uniforms.uDrag.value = 1.8;
    this.smoke.uniforms.uEndSize.value = 3.0;
    this.smoke.uniforms.uSizeIn.value = 0.12;
    this.smoke.uniforms.uFadeIn.value = 0.16;
    this.smoke.uniforms.uFadeOut.value = 0.3;

    // Chips shaken off the floor.
    this.debris = particles.get("snare.debris", { capacity: 1600, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.debris.uniforms.uDrag.value = 0.25;
    this.debris.uniforms.uEndSize.value = 0.8;
    this.debris.uniforms.uFadeOut.value = 0.7;

    this.sparkEmitter = new RateEmitter();
    this.updraftEmitter = new RateEmitter();
    this.smokeEmitter = new RateEmitter();
    this.debrisEmitter = new RateEmitter();
    this.arcEmitter = new RateEmitter();
    this.pulseEmitter = new RateEmitter();
    this.ringEmitter = new RateEmitter();
  }

  /** Two passes over the same ribbons. */
  get instanceCount(): number {
    return this.filamentCount * this.cage.length;
  }

  /** The trap stands for its lifetime after it snaps open, then lets go. */
  get impactDuration(): number {
    return Math.max(0.05, settings.snare.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.snare.fadeTime);
  }

  /** Lightning gutters: a hard stutter, on the clock the cage's own flicker runs on. */
  lightShimmer(): number {
    const c = settings.snare;
    const step = Math.floor(this.age * Math.max(1, c.lightFlickerSpeed));
    const noise = Math.abs(Math.sin(step * 127.1) * 43758.5453) % 1;
    return 1 - saturate(c.lightFlicker) * noise;
  }

  /** Where the leash leaves the caster. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.snare;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** The trap's point on the floor. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** The leash's travelling tip, hugging the floor. */
  private frontPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.snare;
    const u = this.phase === AbilityPhase.TRAVEL ? this.u : 1;
    return this.pointAt(u, out).setY(c.leashCling);
  }

  /** How far open the footprint is, 0 to 1 and a little past: it snaps out and overshoots. */
  private openAmount(): number {
    const snap = Math.max(0.01, settings.snare.snapTime);
    const t = saturate(this.openTime / snap);
    const bump = Math.sin(Math.PI * Math.pow(t, 1.7));
    return Easing.outCubic(t) * (1 + 0.16 * bump);
  }

  /** How far the column has climbed, 0 to 1: slower than the footprint opens. */
  private climbAmount(): number {
    const snap = Math.max(0.01, settings.snare.snapTime) * 1.7;
    return Easing.outCubic(saturate(this.openTime / snap));
  }

  /** The trap's full footprint, in metres. */
  get radius(): number {
    return Math.max(0.05, settings.snare.zoneRadius);
  }

  onSpawn(): void {
    this.sparkEmitter.reset();
    this.updraftEmitter.reset();
    this.smokeEmitter.reset();
    this.debrisEmitter.reset();
    this.arcEmitter.reset();
    this.pulseEmitter.reset();
    this.ringEmitter.reset();

    this.burnDistance = 0;
    this.openTime = 0;
    this.seed = rand() * 100;
    this.fieldState.turn = rand() * TAU;

    this.sync(1);
    this.muzzleFx();
  }

  /**
   * The settings and the cast's state into the cage, the field and the particle systems.
   * @param fade 1 while the trap is lit, falling to 0 as it lets go
   */
  private sync(fade: number): void {
    const c = settings.snare;
    const g = settings.global;
    const state = this.state;
    const travelling = this.phase === AbilityPhase.TRAVEL;

    this.centrePoint(state.centre);
    this.handPoint(state.hand);
    this.frontPoint(state.front);

    const open = travelling ? 0 : this.openAmount();
    state.radius = Math.max(0.05, this.radius * open);
    state.height = Math.max(0.05, c.height * (travelling ? 0 : this.climbAmount()));
    state.fade = fade;
    state.seed = this.seed;

    // The leash while the cast travels; the cage once it has landed.
    const counts = state.counts;
    counts.leash = travelling ? clampCount(c.leashStrands, MAX_LEASH) : 0;
    counts.column = travelling ? 0 : clampCount(c.strands, MAX_COLUMN);
    counts.tendril = travelling ? 0 : clampCount(c.tendrils, MAX_TENDRIL);
    counts.rim = travelling ? 0 : clampCount(c.rimArcs, MAX_RIM);

    this.filamentCount = counts.leash + counts.column + counts.tendril + counts.rim;
    this.geometry.instanceCount = Math.max(1, this.filamentCount);

    for (const { shape, pass } of this.cage) syncSnareCage(shape, pass, state);

    const fieldState = this.fieldState;
    fieldState.centre.set(state.centre.x, c.fieldHeight, state.centre.z);
    fieldState.radius = state.radius;
    // The quad is cut to the footprint, with a margin for the boundary's glow.
    fieldState.quadSize = (this.radius + c.fieldBoundary + 0.6) * 2;
    fieldState.fade = travelling ? 0 : fade;
    fieldState.seed = this.seed;
    syncSnareField(this.field, fieldState);
    this.field.mesh.visible = !travelling;

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.glow * 0.6 * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
    this.sparks.uniforms.uTurbulence.value = 0.25 * g.turbulence;

    this.updraft.setGradient(getColor(c.colorUpdraftA), getColor(c.colorUpdraftB), getColor(c.colorUpdraftC), getColor(c.colorUpdraftD));
    this.updraft.uniforms.uGravity.value.set(0, c.updraftRise, 0);
    this.updraft.uniforms.uSizeScale.value = c.updraftSize * g.particleSize * 7;
    this.updraft.uniforms.uLifeScale.value = c.updraftLifetime * 0.5 * g.particleLifetime;
    this.updraft.uniforms.uSpeedScale.value = g.particleSpeed;
    this.updraft.uniforms.uOpacity.value = g.opacity;
    this.updraft.uniforms.uGlow.value = 1.1 * g.glow;
    this.updraft.uniforms.uTurbulence.value = c.updraftTurbulence * g.turbulence;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = 0.35 * g.turbulence;

    this.debris.setGradient(getColor(c.colorDebrisA), getColor(c.colorDebrisB), getColor(c.colorDebrisC), getColor(c.colorDebrisD));
    this.debris.uniforms.uGravity.value.set(0, c.debrisGravity, 0);
    this.debris.uniforms.uSizeScale.value = c.debrisSize * g.particleSize * 7;
    this.debris.uniforms.uLifeScale.value = g.particleLifetime;
    this.debris.uniforms.uSpeedScale.value = g.particleSpeed;
    this.debris.uniforms.uOpacity.value = g.opacity;
  }

  /** The flash at the caster's hand as the leash leaves it. */
  private muzzleFx(): void {
    const c = settings.snare;
    const g = settings.global;

    this.handPoint(_pos);

    this.ctx.bursts.spawn(BurstMode.STORM, _pos, {
      radius: c.muzzleSize * 0.2,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.3,
      intensity: c.muzzleIntensity,
      opacity: 0.9,
      fresnel: 1.5,
      displace: 0.5,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    _emit.position = _pos;
    _emit.radius = 0.16;
    _emit.direction = _dir.copy(this.direction);
    _emit.speed = c.sparkSpeed * 1.4;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.8;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.18;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sparkLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.sparks.emit(Math.round(34 * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.7 * g.explosionIntensity;
  }

  /** What the leash sheds while it runs out: sparks along it and a trail of burns under it. */
  private leashFx(dt: number): void {
    const c = settings.snare;
    const g = settings.global;
    const time = frame.uTime.value;

    const sparkCount = Math.round(this.sparkEmitter.tick(dt, c.sparkRate * 0.5) * g.particleCount);
    if (sparkCount > 0) {
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.4).setY(0.6).normalize();
      _emit.speed = c.sparkSpeed * 0.8;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.14;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sparkLifetime * 0.8;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;

      let remaining = sparkCount;
      const per = Math.ceil(sparkCount / Math.min(sparkCount, SPARK_BATCHES));
      while (remaining > 0) {
        this.pointAt(randRange(0.1, 1) * this.u, _pos).setY(c.leashCling + 0.05);
        _emit.position = _pos;
        _emit.radius = 0.22;
        this.sparks.emit(Math.min(per, remaining), _emit);
        remaining -= per;
      }
    }

    const step = 1 / Math.max(0.05, c.trailRate);
    while (this.front - this.burnDistance >= step) {
      this.burnDistance += step;
      const s = saturate(this.burnDistance / this.length);
      this.pointAt(s, _pos);
      _pos.x += this.side.x * randRange(-0.4, 0.4);
      _pos.z += this.side.z * randRange(-0.4, 0.4);
      this.ctx.decals.spawn(DecalType.ARC, _pos, { radius: c.arcRadius * randRange(0.5, 0.85), life: c.arcLife * 0.7, width: c.arcBranches, intensity: c.arcIntensity * 0.8, colorA: getColor(c.colorEmber), colorB: getColor(c.colorArc) });
    }
  }

  /**
   * What the standing trap does: sparks off the column and the rim, motes pulled inward and up,
   * smoke and chips off the floor, burns around the edge, pressure shells at the column's foot
   * and rings across the floor.
   * @param scale 0 to 1: thinned as the trap lets go
   */
  private fieldFx(dt: number, scale: number): void {
    const c = settings.snare;
    const g = settings.global;
    const time = frame.uTime.value;
    const centre = this.state.centre;
    const radius = this.state.radius;
    const height = this.state.height;

    let sparkCount = Math.round(this.sparkEmitter.tick(dt, c.sparkRate * scale) * g.particleCount);
    if (sparkCount > 0) {
      _emit.speed = c.sparkSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.16;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sparkLifetime;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;

      const per = Math.ceil(sparkCount / Math.min(sparkCount, SPARK_BATCHES));
      while (sparkCount > 0) {
        if (rand() < 0.66) {
          // Off the column, anywhere up its height.
          _pos.copy(centre).setY(randRange(0.1, 1) * height);
          _emit.radius = radius * c.columnSpread * 1.4 + 0.1;
          _emit.direction = _dir.set(0, 1, 0);
        } else {
          // Off the rim.
          const a = rand() * TAU;
          _pos.set(centre.x + Math.cos(a) * radius, 0.08, centre.z + Math.sin(a) * radius);
          _emit.radius = 0.25;
          _emit.direction = _dir.set(Math.cos(a) * 0.4, 1, Math.sin(a) * 0.4).normalize();
        }
        _emit.position = _pos;
        this.sparks.emit(Math.min(per, sparkCount), _emit);
        sparkCount -= per;
      }
    }

    let updraftCount = Math.round(this.updraftEmitter.tick(dt, c.updraftRate * scale) * g.particleCount);
    if (updraftCount > 0) {
      _emit.speed = c.updraftSpeed;
      _emit.speedVariance = 0.5;
      // Tight headings: these are being pulled, not thrown.
      _emit.spread = 0.25;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.6;
      _emit.life = c.updraftLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;

      const per = Math.ceil(updraftCount / Math.min(updraftCount, UPDRAFT_BATCHES));
      while (updraftCount > 0) {
        const a = rand() * TAU;
        const r = radius * (1 - c.updraftInset) * Math.sqrt(rand());
        _pos.set(centre.x + Math.cos(a) * r, randRange(0.05, 0.5), centre.z + Math.sin(a) * r);
        _emit.position = _pos;
        _emit.radius = 0.2;
        // Inward along the floor and up: drawn into the column.
        _emit.direction = _dir.set(centre.x - _pos.x, 0, centre.z - _pos.z).normalize().multiplyScalar(0.8).setY(1).normalize();
        this.updraft.emit(Math.min(per, updraftCount), _emit);
        updraftCount -= per;
      }
    }

    const smokeCount = Math.round(this.smokeEmitter.tick(dt, c.smokeRate * scale) * g.particleCount);
    if (smokeCount > 0) {
      const a = rand() * TAU;
      const r = radius * Math.sqrt(rand());
      _pos.set(centre.x + Math.cos(a) * r, 0.15, centre.z + Math.sin(a) * r);
      _emit.position = _pos;
      _emit.radius = radius * 0.25;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.smokeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.8;
      _emit.sizeVariance = 0.5;
      _emit.life = c.smokeLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.4;
      _emit.tint = null;
      _emit.time = time;
      this.smoke.emit(smokeCount, _emit);
    }

    const debrisCount = Math.round(this.debrisEmitter.tick(dt, c.debrisRate * scale) * g.particleCount);
    if (debrisCount > 0) {
      const a = rand() * TAU;
      const r = radius * Math.sqrt(rand());
      _pos.set(centre.x + Math.cos(a) * r, 0.06, centre.z + Math.sin(a) * r);
      _emit.position = _pos;
      _emit.radius = 0.3;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.debrisSpeed;
      _emit.speedVariance = 0.75;
      _emit.spread = 0.7;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.debrisLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 8;
      _emit.tint = null;
      _emit.time = time;
      this.debris.emit(debrisCount, _emit);
    }

    // Branching burns around the edge.
    const arcCount = this.arcEmitter.tick(dt, c.arcRate * scale);
    for (let i = 0; i < arcCount; i++) {
      const a = rand() * TAU;
      const r = radius * randRange(0.72, 1.02);
      _pos.set(centre.x + Math.cos(a) * r, 0, centre.z + Math.sin(a) * r);
      this.ctx.decals.spawn(DecalType.ARC, _pos, { radius: c.arcRadius * randRange(0.7, 1.25), life: c.arcLife, width: c.arcBranches, intensity: c.arcIntensity, colorA: getColor(c.colorEmber), colorB: getColor(c.colorArc) });
    }

    // Pressure shells at the column's foot, flattened: spreading over the floor.
    const pulseCount = this.pulseEmitter.tick(dt, c.pulseRate * scale);
    for (let i = 0; i < pulseCount; i++) {
      _pos.copy(centre).setY(height * randRange(0.02, 0.14));
      this.ctx.bursts.spawn(BurstMode.STORM, _pos, {
        radius: c.pulseSize * 0.25,
        endRadius: c.pulseSize * g.explosionIntensity,
        life: 0.42,
        intensity: c.pulseIntensity,
        opacity: 0.3,
        fresnel: 2.2,
        displace: 0.5,
        squash: 0.45,
        colorA: getColor(c.colorBurstA),
        colorB: getColor(c.colorBurstB),
        colorC: getColor(c.colorBurstC),
      });
    }

    const ringCount = this.ringEmitter.tick(dt, c.ringRate * scale);
    for (let i = 0; i < ringCount; i++) {
      this.ctx.decals.spawn(DecalType.SHOCKWAVE, centre, { radius: radius * 1.05, life: 0.7, width: 0.06, intensity: 0.6, colorA: getColor(c.colorShockA), colorB: getColor(c.colorShockB) });
    }
  }

  onTravel(dt: number): void {
    this.sync(1);
    // The light rides the leash's tip, a little off the floor.
    this.frontPoint(this.position);
    this.position.y += 0.3;
    this.leashFx(dt);
    this.ctx.shake.rumble(settings.snare.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.snare;
    const g = settings.global;
    const time = frame.uTime.value;

    this.openTime = 0;
    this.centrePoint(_pos);

    // The ground taking the charge.
    this.ctx.bursts.spawn(BurstMode.STORM, _pos, {
      radius: c.burstSize * 0.2,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.45,
      intensity: c.burstIntensity,
      opacity: 0.6,
      fresnel: 1.6,
      displace: 0.6,
      squash: 0.55,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, { radius: c.shockRadius * g.explosionIntensity, life: 0.65, width: 0.05, intensity: 1.0, colorA: getColor(c.colorShockA), colorB: getColor(c.colorShockB) });
    this.ctx.decals.spawn(DecalType.SCORCH, _pos, { radius: c.scorchRadius, life: c.scorchLife, intensity: c.scorchIntensity, colorA: getColor(c.colorScorch), colorB: getColor(c.colorEmber), height: 0.012 });

    // Branching burns around the edge as it snaps open.
    const marks = 6;
    for (let i = 0; i < marks; i++) {
      const a = (i / marks + rand() * 0.1) * TAU;
      const r = this.radius * randRange(0.85, 1.0);
      this.centrePoint(_pos);
      _pos.x += Math.cos(a) * r;
      _pos.z += Math.sin(a) * r;
      this.ctx.decals.spawn(DecalType.ARC, _pos, { radius: c.arcRadius * randRange(1.1, 1.7), life: c.arcLife * 1.5, width: c.arcBranches, intensity: c.arcIntensity, colorA: getColor(c.colorEmber), colorB: getColor(c.colorArc) });
    }

    // Sparks, chips and haze thrown up off the floor.
    this.centrePoint(_pos);
    _emit.position = _pos;
    _emit.radius = this.radius * 0.35;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.sparkSpeed * 1.9;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.2;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sparkLifetime * 1.4;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.sparks.emit(Math.round(c.burstSparks * g.particleCount), _emit);

    _emit.radius = this.radius * 0.6;
    _emit.speed = c.debrisSpeed * 1.7;
    _emit.spread = 0.8;
    _emit.size = 0.13;
    _emit.life = c.debrisLifetime * 1.3;
    _emit.spin = 10;
    this.debris.emit(Math.round(c.burstDebris * g.particleCount), _emit);

    _emit.speed = c.smokeSpeed * 2.0;
    _emit.spread = 1.0;
    _emit.size = 1.4;
    _emit.life = c.smokeLifetime * 1.2;
    _emit.spin = 0.5;
    this.smoke.emit(Math.round(40 * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.4 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.snare;
    this.openTime += dt;

    // `t` runs 0 to 1 while the trap stands, then 1 to 2 while it lets go.
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));
    this.sync(fade);

    // The light sits in the column.
    this.centrePoint(this.position);
    this.position.y = this.state.height * saturate(c.lightHeight);

    this.fieldFx(dt, fade * (t <= 1 ? 1 : 0.4));
    this.ctx.shake.rumble(c.holdShake * fade * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.filamentCount = 1;
    this.geometry.instanceCount = 1;
    this.field.mesh.visible = false;
    for (const { shape } of this.cage) shape.u.uFade.value = 0;
    this.field.u.uFade.value = 0;
  }
}
