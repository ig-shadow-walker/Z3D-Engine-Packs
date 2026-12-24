// Unmake: a wall of dark stone blocks heaves up out of the floor behind a travelling front,
// stands, and then comes apart into cubes that drift up and wink out, bigger cubes as it goes
// (the reference's UnmakeAbility.js). The blocks are a growth field, their going is the cube
// dissolve, and the trench they leave is a ground field.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { DissolveMode, DissolveSpace, MAX_RUNGS, dissolveParams, dissolveUniforms, patchDissolveMaterial, syncDissolve, type DissolveBox } from "../../vfx/dissolve";
import { GroundField, GroundMode, type GroundParams } from "../../vfx/ground_field";
import { GrowthEmerge, GrowthField, GrowthLayout, type GrowthParams, growthDisruptUniforms } from "../../vfx/growth_field";
import type { Shape, ShapeOptions } from "../../wesl";
import unmakeWesl from "./unmake.wesl?raw";

/** The most blocks a cast. */
const MAX_BLOCKS = 160;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();

// The params of the three shared systems, filled from the settings every frame.
const _growth: GrowthParams = {};
const _shape: { segments: number; round: number; chip: number; chipScale: number } = { segments: 12, round: 0.22, chip: 0.3, chipScale: 3.2 };
const _trench: GroundParams = {};
const _dissolve = dissolveParams();

/** A block on the unit shape: a cube with its corners rounded toward a sphere and chips knocked
 * out of it on a coarse lattice, dense enough for the dissolve to cut cubes out of. */
function createBlockGeometry(variant: number, shape: typeof _shape | null): THREE.BufferGeometry {
  const n = Math.max(3, Math.min(18, Math.round(shape?.segments ?? 12)));
  const roundness = Math.max(0, Math.min(1, shape?.round ?? 0.22));
  const chip = Math.max(0, Math.min(1, shape?.chip ?? 0.3));
  const chipScale = Math.max(0.2, shape?.chipScale ?? 3.2);
  const seed = 5.7 + variant * 31.3;

  const hash3 = (x: number, y: number, z: number) => {
    const s = Math.sin(x * 127.1 + y * 311.7 + z * 74.7 + seed) * 43758.5453;
    return s - Math.floor(s);
  };

  // Each face: its normal, then the two directions across it.
  const FACES = [
    [1, 0, 0, 0, 0, -1, 0, 1, 0],
    [-1, 0, 0, 0, 0, 1, 0, 1, 0],
    [0, 1, 0, 1, 0, 0, 0, 0, -1],
    [0, -1, 0, 1, 0, 0, 0, 0, 1],
    [0, 0, 1, 1, 0, 0, 0, 1, 0],
    [0, 0, -1, -1, 0, 0, 0, 1, 0],
  ];
  const side = n + 1;
  const perFace = side * side;
  const positions = new Float32Array(perFace * FACES.length * 3);
  const indices = new Uint16Array(n * n * 6 * FACES.length);
  let write = 0;
  let index = 0;

  for (let f = 0; f < FACES.length; f++) {
    const [nx, ny, nz, ux, uy, uz, vx, vy, vz] = FACES[f];
    const base = f * perFace;
    for (let j = 0; j <= n; j++) {
      const v = j / n - 0.5;
      for (let i = 0; i <= n; i++) {
        const u = i / n - 0.5;
        let x = nx * 0.5 + ux * u + vx * v;
        let y = ny * 0.5 + uy * u + vy * v;
        let z = nz * 0.5 + uz * u + vz * v;
        // Toward the sphere the cube sits in.
        const len = Math.max(1e-5, Math.hypot(x, y, z));
        x = lerp(x, (x / len) * 0.5, roundness);
        y = lerp(y, (y / len) * 0.5, roundness);
        z = lerp(z, (z / len) * 0.5, roundness);
        // Chips: whole lattice cells pushed in or out along the normal.
        const cx = Math.floor(x * chipScale);
        const cy = Math.floor(y * chipScale);
        const cz = Math.floor(z * chipScale);
        const knock = (hash3(cx, cy, cz) - 0.62) * chip * 0.16;
        const out = Math.max(1e-5, Math.hypot(x, y, z));
        x += (x / out) * knock;
        y += (y / out) * knock;
        z += (z / out) * knock;
        positions[write++] = x;
        positions[write++] = y + 0.5;
        positions[write++] = z;
      }
    }
    for (let j = 0; j < n; j++) {
      for (let i = 0; i < n; i++) {
        const k = base + j * side + i;
        indices[index++] = k;
        indices[index++] = k + 1;
        indices[index++] = k + side + 1;
        indices[index++] = k;
        indices[index++] = k + side + 1;
        indices[index++] = k + side;
      }
    }
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setIndex(new THREE.BufferAttribute(indices, 1));
  return geometry;
}

/** The blocks' material (the reference's `createMatterMaterial`) and its dissolve. */
function matterMaterial(): { material: Omit<ShapeOptions, "geometry">; dissolve: DissolveBox } {
  const material: Omit<ShapeOptions, "geometry"> = {
    name: "Unmake matter",
    source: unmakeWesl,
    blend: "opaque",
    lit: true,
    doubleSided: false,
    uniforms: {
      uColorStone: new THREE.Color(), uColorSeam: new THREE.Color(), uColorBirth: new THREE.Color(),
      uSeamCell: 0.18, uSeamWidth: 0.06, uSeamGlow: 0.85, uSeamCeiling: 0.8, uSeamFade: 0.7, uSeamGrain: 0.35, uGrainScale: 5.5, uBirthFlash: 1.1,
      uStoneRoughness: 0.85, uStoneMetalness: 0.06,
      ...growthDisruptUniforms(),
    },
  };
  const dissolve = patchDissolveMaterial(material, {
    mode: DissolveMode.VOXEL,
    space: DissolveSpace.LOCAL,
    uniforms: dissolveUniforms({ voxel: 1, erode: 0, space: DissolveSpace.LOCAL }),
  });
  return { material, dissolve };
}

/** The palette and the seams from the settings (the reference material's `sync`). */
function syncMatter(u: Shape["u"]): void {
  const c = settings.unmake;
  const g = settings.global;
  u.uColorStone.value.copy(getColor(c.colorStone));
  u.uColorSeam.value.copy(getColor(c.colorSeam));
  u.uColorBirth.value.copy(getColor(c.colorBirth));
  // The seams are the lattice the dissolve cuts along.
  u.uSeamCell.value = Math.max(0.01, c.cellSize);
  u.uSeamWidth.value = c.seamWidth;
  u.uSeamGlow.value = c.seamGlow * g.glow;
  u.uSeamCeiling.value = c.seamCeiling;
  u.uSeamFade.value = c.seamFade;
  u.uSeamGrain.value = c.grain * g.shaderIntensity;
  u.uGrainScale.value = c.grainScale * g.noiseFrequency;
  u.uBirthFlash.value = c.birthFlash;
  u.uStoneRoughness.value = c.stoneRoughness;
  u.uStoneMetalness.value = c.stoneMetalness;
}

export default class Unmake extends Ability {
  private field!: GrowthField;
  private dissolveBox!: DissolveBox;
  /** The trench the wall came out of: a track with a mark under each block. */
  private trench!: GroundField;
  private chips!: ParticleSystem;
  private gloom!: ParticleSystem;
  private motes!: ParticleSystem;
  private chipEmitter!: RateEmitter;
  private gloomEmitter!: RateEmitter;
  private moteEmitter!: RateEmitter;
  private seed = 0;

  createShaders(): void {
    const { material, dissolve } = matterMaterial();
    this.dissolveBox = dissolve;

    this.field = new GrowthField(this.group, {
      geometry: createBlockGeometry,
      material,
      shape: this.fillShape(),
      variants: 3,
      capacity: MAX_BLOCKS,
      renderOrder: 2,
      castShadow: true,
      receiveShadow: true,
    });
    this.field.onBreach = (index, position, radius, height) => this.onBreach(index, position, radius, height);

    this.trench = new GroundField(this.group, { mode: GroundMode.RUT, marks: 16, additive: false, depthTest: true, name: "UnmakeTrench" });
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Stone chips, lit by the scene.
    this.chips = particles.get("unmake.chips", { capacity: 2200, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.chips.uniforms.uDrag.value = 0.3;
    this.chips.uniforms.uEndSize.value = 0.7;
    this.chips.uniforms.uFadeOut.value = 0.62;

    // Dark haze around the wall.
    this.gloom = particles.get("unmake.gloom", { capacity: 1800, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.15 });
    this.gloom.uniforms.uDrag.value = 2.1;
    this.gloom.uniforms.uEndSize.value = 2.6;
    this.gloom.uniforms.uSizeIn.value = 0.14;
    this.gloom.uniforms.uFadeIn.value = 0.2;
    this.gloom.uniforms.uFadeOut.value = 0.36;

    // Motes of the ember's light, rising as the wall goes.
    this.motes = particles.get("unmake.motes", { capacity: 1600, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 1.7;
    this.motes.uniforms.uEndSize.value = 0.12;
    this.motes.uniforms.uSizeIn.value = 0.05;
    this.motes.uniforms.uFadeIn.value = 0.07;
    this.motes.uniforms.uFadeOut.value = 0.45;

    this.chipEmitter = new RateEmitter();
    this.gloomEmitter = new RateEmitter();
    this.moteEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.field.count;
  }

  get impactDuration(): number {
    return Math.max(0.1, settings.unmake.standTime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    const c = settings.unmake;
    return Math.max(0.1, c.unmakeTime + c.settleTime);
  }

  /** Stone is steady. */
  lightShimmer(): number {
    return 1;
  }

  /** 0 while the wall stands, then 0..1 over `unmakeTime`. */
  private progress(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    return saturate(this.fadeTime / Math.max(0.05, settings.unmake.unmakeTime));
  }

  /** Which rung of the ladder is letting go now. */
  private rung(): number {
    const c = settings.unmake;
    const rungs = Math.max(1, Math.min(MAX_RUNGS, Math.round(c.rungs)));
    return Math.min(rungs - 1, Math.floor(this.progress() * rungs));
  }

  /** The chips grow with the cubes. */
  private chipSize(): number {
    const c = settings.unmake;
    return c.chipSize * Math.pow(2, this.rung() * saturate(c.chipRungGain));
  }

  /** The geometry's shape controls. */
  private fillShape(): typeof _shape {
    const c = settings.unmake;
    _shape.segments = c.blockSegments;
    _shape.round = c.blockRound;
    _shape.chip = c.blockChip;
    _shape.chipScale = c.blockChipScale;
    return _shape;
  }

  private fillGrowth(): GrowthParams {
    const c = settings.unmake;
    const g = settings.global;
    const p = _growth;

    p.layout = GrowthLayout.LINE;
    p.emerge = GrowthEmerge.PUSH;
    p.origin = this.origin;
    p.direction = this.direction;
    p.side = this.side;
    p.length = this.length;

    p.widthNear = c.widthNear;
    p.width = c.width;
    p.widthCurve = c.widthCurve;
    p.frontBias = c.frontBias;
    p.clumping = c.clumping;
    p.scatter = c.scatter;
    p.clusterRadius = c.clusterRadius;

    // A block is as wide as it is tall: one set of numbers sizes both.
    p.heightNear = c.blockNear;
    p.height = c.blockFar;
    p.heightCurve = c.blockCurve;
    p.heightJitter = c.blockJitter;
    p.crown = c.crown;
    p.crownPower = c.crownPower;
    p.peak = c.peak;
    p.peakWidth = c.peakWidth;
    p.rubble = c.rubble;
    p.rubbleScale = c.rubbleScale;
    p.rubbleSpread = c.rubbleSpread;
    p.minHeight = c.minBlock;

    p.radiusNear = c.blockNear;
    p.radius2 = c.blockFar;
    p.radiusCurve = c.blockCurve;
    p.radiusJitter = c.blockJitter;
    p.minRadius = c.minBlock;

    p.lean = c.lean;
    p.leanJitter = c.leanJitter;
    p.leanRamp = c.leanRamp;
    p.leanForward = c.leanForward;
    p.leanOutward = c.leanOutward;
    p.twist = c.twist;
    p.tilt = c.tilt;
    p.baseHeight = 0;
    p.baseJitter = 0;

    p.riseTime = c.riseTime;
    p.riseOvershoot = c.riseOvershoot;
    p.settle = c.settle;
    p.springRate = c.springRate;
    p.emergeSink = c.emergeSink;
    p.birthScale = c.birthScale;
    p.birthFade = c.birthFade;
    p.breachAt = c.breachAt;
    p.sinkDepth = 0;

    p.randomness = g.randomness;
    return p;
  }

  private fillDissolve(): typeof _dissolve {
    const c = settings.unmake;
    const g = settings.global;
    const p = _dissolve;

    p.progress = this.progress();
    p.seed = this.seed;
    p.space = DissolveSpace.LOCAL;

    p.voxel = 1;
    p.cell = c.cellSize;
    p.rungs = c.rungs;
    p.take = c.take;
    p.span = c.span;
    p.block = c.blockiness;
    p.facet = c.facet;
    p.hold = c.hold;
    p.drift = c.drift;
    p.driftBiasX = 0;
    p.driftBiasY = c.driftUp;
    p.driftBiasZ = 0;
    p.lift = c.lift;
    p.gravity = c.gravity;
    p.tumble = c.tumble;
    p.wobble = c.wobble;
    p.wobbleRate = c.wobbleRate;

    p.erode = c.erode;
    p.noiseScale = c.noiseScale;
    p.warp = c.warp;
    p.edge = c.edgeWidth;
    p.biasX = 0;
    p.biasY = 0;
    p.biasZ = 0;
    p.biasAmount = 0;

    p.colorEdge = c.colorEdge;
    p.colorEmber = c.colorEmber;
    p.glow = c.unmakeGlow * g.glow;
    return p;
  }

  private fillTrench(front: number, fade: number): GroundParams {
    const c = settings.unmake;
    const g = settings.global;
    const p = _trench;

    p.centre = this.origin;
    p.yaw = Math.atan2(this.direction.x, this.direction.z);
    p.height = c.trenchHeight;
    p.length = this.length;
    // (A rut pads its quad by the radius: the trench's, not the cast's.)
    p.radius = c.trenchWidth * 2.2;
    p.width = c.trenchWidth;

    p.progress = front;
    p.grow = 1;
    p.recede = 0;
    p.fade = fade;
    p.seed = this.seed;

    p.edge = c.trenchEdge;
    p.ragged = c.trenchRagged;
    p.raggedScale = c.trenchRaggedScale;
    p.warp = c.trenchWarp;

    p.relief = c.trenchRelief;
    p.normalStep = 0.07;
    p.ambient = c.trenchAmbient;
    p.wrap = 0.5;
    p.specular = 0.2;
    p.gloss = 20;
    p.parallax = 0.25;

    p.depth = c.trenchDepth;
    p.lift = c.trenchLift;
    p.thickness = c.trenchThickness;
    p.seam = 1.2;
    p.cell = 1;
    p.sharp = c.trenchSharp;
    p.detail = c.trenchDetail;
    p.swirl = 0.2;
    p.speed = 1;
    p.flow = 0;
    p.windAngle = 0;

    p.markLife = c.trenchMarkLife;
    p.markRadius = c.trenchWidth;

    p.additive = false;
    p.emissive = c.trenchEmissive * g.glow;
    p.opacity = c.trenchOpacity;
    p.depthFade = 0.4;

    p.colorBase = c.colorTrench;
    p.colorDeep = c.colorTrenchDeep;
    p.colorEdge = c.colorTrenchEdge;
    p.colorGlow = c.colorTrenchGlow;

    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;
    return p;
  }

  onSpawn(): void {
    const c = settings.unmake;
    this.chipEmitter.reset();
    this.gloomEmitter.reset();
    this.moteEmitter.reset();
    this.seed = rand() * 100;

    this.trench.clearMarks();
    this.trench.setVisible(true);
    this.field.plant(Math.min(MAX_BLOCKS, Math.max(1, Math.round(c.blockCount))), c.clusterShare);

    this.sync(0, 1);
  }

  /** Chips, and a gouge in the trench under a block as it breaks the surface. */
  private onBreach(_index: number, position: THREE.Vector3, radius: number, height: number): void {
    const c = settings.unmake;
    const g = settings.global;

    const s = saturate(_pos.copy(position).sub(this.origin).dot(this.direction) / this.length);
    this.trench.mark(0, s, this.age, saturate(0.35 + height / Math.max(0.1, c.blockFar)));

    _emit.position = _pos.copy(position).setY(0.05);
    _emit.radius = radius * 1.3;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.25).setY(1).normalize();
    _emit.speed = c.chipSpeed;
    _emit.speedVariance = 0.75;
    _emit.spread = 0.8;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = c.chipSize;
    _emit.sizeVariance = 0.7;
    _emit.life = c.chipLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 8;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.chips.emit(Math.round(c.breachChips * g.particleCount), _emit);
  }

  /** Reads everything again. `front`: 0..1, how far the front has come; `fade`: 0..1 on the
   * trench. */
  private sync(front: number, fade: number): void {
    syncMatter(this.field.u);
    const dissolve = this.fillDissolve();
    syncDissolve(this.dissolveBox, dissolve);
    this.field.syncGeometry(this.fillShape());
    // The shadows go with the matter: the blocks' shrink away as the dissolve runs.
    this.field.shadowScale = 1 - dissolve.progress * dissolve.progress;
    this.field.update(this.age, this.fillGrowth(), 0);
    this.trench.update(this.fillTrench(front, fade));
    this.syncParticles();
  }

  private syncParticles(): void {
    const c = settings.unmake;
    const g = settings.global;

    this.chips.setGradient(getColor(c.colorChipA), getColor(c.colorChipB), getColor(c.colorChipC), getColor(c.colorChipD));
    this.chips.uniforms.uGravity.value.set(0, c.chipGravity, 0);
    this.chips.uniforms.uSizeScale.value = g.particleSize * 7;
    this.chips.uniforms.uLifeScale.value = g.particleLifetime;
    this.chips.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chips.uniforms.uOpacity.value = g.opacity;

    this.gloom.setGradient(getColor(c.colorGloomA), getColor(c.colorGloomB), getColor(c.colorGloomC), getColor(c.colorGloomD));
    this.gloom.uniforms.uGravity.value.set(0, c.gloomRise, 0);
    this.gloom.uniforms.uSizeScale.value = c.gloomSize * g.particleSize;
    this.gloom.uniforms.uLifeScale.value = c.gloomLifetime * 0.5 * g.particleLifetime;
    this.gloom.uniforms.uSpeedScale.value = c.gloomSpeed * g.particleSpeed;
    this.gloom.uniforms.uOpacity.value = c.gloomOpacity * g.opacity;
    this.gloom.uniforms.uTurbulence.value = 0.4 * g.turbulence;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = c.unmakeGlow * 0.7 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;
  }

  /** Dark haze rolling off whatever part of the wall stands. */
  private gloomFx(dt: number, reach: number, scale: number): void {
    const c = settings.unmake;
    const g = settings.global;
    const count = Math.round(this.gloomEmitter.tick(dt, c.gloomRate * scale) * g.particleCount);
    if (count <= 0) return;

    const s = rand() * Math.max(0.02, reach);
    this.pointAt(s, _pos).setY(lerp(c.blockNear, c.blockFar, s) * 0.5);

    _emit.position = _pos;
    _emit.radius = lerp(c.widthNear, c.width, s);
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.gloomSpeed;
    _emit.speedVariance = 0.7;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.85;
    _emit.sizeVariance = 0.5;
    _emit.life = c.gloomLifetime;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0.35;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.gloom.emit(count, _emit);
  }

  /** What comes off the wall as it is unmade: chips the size of the cubes going, and motes. */
  private unmakeFx(dt: number, scale: number): void {
    const c = settings.unmake;
    const g = settings.global;
    const time = frame.uTime.value;

    const chipCount = Math.round(this.chipEmitter.tick(dt, c.chipRate * scale) * g.particleCount);
    if (chipCount > 0) {
      const s = rand();
      this.pointAt(s, _pos);
      const size = lerp(c.blockNear, c.blockFar, s);
      _pos.y = size * 0.55;

      _emit.position = _pos;
      _emit.radius = lerp(c.widthNear, c.width, s);
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.chipSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = this.chipSize();
      _emit.sizeVariance = 0.5;
      _emit.life = c.chipLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 9;
      _emit.tint = null;
      _emit.time = time;
      this.chips.emit(chipCount, _emit);
    }

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      const s = rand();
      this.pointAt(s, _pos);
      _pos.y = lerp(c.blockNear, c.blockFar, s) * 0.6;

      _emit.position = _pos;
      _emit.radius = lerp(c.widthNear, c.width, s) * 1.1;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = c.moteSize;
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
    const c = settings.unmake;
    this.field.triggerUpTo(this.age, this.u, c.riseStagger, c.frontBias, false);
    this.sync(this.u, 1);

    this.pointAt(this.u, this.position);
    this.position.y = lerp(c.blockNear, c.blockFar, this.u) * 0.7;

    this.gloomFx(dt, this.u, 0.7);
    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.unmake;
    const g = settings.global;

    // Everything still buried goes up now, the cluster at the far end included.
    this.field.triggerUpTo(this.age, 1, c.riseStagger, c.frontBias, true);

    this.pointAt(1, _pos).setY(c.blockFar * 0.4);
    _emit.position = _pos;
    _emit.radius = c.width * 0.9;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.3).setY(1).normalize();
    _emit.speed = c.chipSpeed * 1.8;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = c.chipSize * 1.4;
    _emit.sizeVariance = 0.75;
    _emit.life = c.chipLifetime * 1.3;
    _emit.lifeVariance = 0.5;
    _emit.spin = 11;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.chips.emit(Math.round(c.impactChips * g.particleCount), _emit);

    this.ctx.shake.add(c.heaveShake * g.explosionIntensity * g.cameraShake);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  onFade(dt: number, _t: number): void {
    const c = settings.unmake;
    const progress = this.progress();

    // The trench stays most of the way through the settle: what is left when the wall isn't.
    const fade = 1 - saturate((this.fadeTime - c.unmakeTime) / Math.max(0.05, c.settleTime)) * 0.85;
    this.sync(1, fade);

    this.pointAt(0.6, this.position);
    this.position.y = c.blockFar * (0.7 - 0.5 * progress);

    const running = this.phase === AbilityPhase.FADE && progress < 1 ? 0.4 + 0.6 * progress : 0;
    this.unmakeFx(dt, running);
    this.gloomFx(dt, 1, 0.35 + 0.65 * running);
    this.ctx.shake.rumble((running > 0 ? c.unmakeRumble : c.rumble) * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.field.clear();
    this.trench.clearMarks();
    this.trench.setVisible(false);
    this.dissolveBox.uDis[0].x = 0;
  }

  dispose(): void {
    this.field.dispose();
    this.trench.dispose();
    super.dispose();
  }
}
