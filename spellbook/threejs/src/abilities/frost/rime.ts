// Rimewalker: a corridor of sheet ice that peels up off the floor (the reference's
// RimeAbility.js). Plates a few centimetres thick glaze the floor behind a freezing front, lock,
// then lift their downwind edge and roll it back like paper curling off a hot pan, each on its
// own clock, so the corridor peels in a wave. A pool of glaze freezes out where the front
// grounds; after the hold the curls snap off and a sublimation front runs the corridor from the
// caster's end, taking the ice with it.
//
// The roll is in the plates' shader (materials/sheet_ice), clocked off the growth field's birth
// flash, whose fade the spell sets to the curl time.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { sheetIceMaterial, syncSheetIce } from "../../materials/sheet_ice";
import { clamp, hash11, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, type GroundParams } from "../../vfx/ground_field";
import { GrowthEmerge, GrowthField, GrowthLayout, type GrowthParams } from "../../vfx/growth_field";
import { ShatterField, ShatterLayout, type ShatterLook, type ShatterParams } from "../../vfx/shatter_field";

const TAU = Math.PI * 2;

/** The most plates in one corridor. */
const MAX_PLATES = 216;
/** Distinct plan outlines. */
const PLATE_VARIANTS = 3;
/** Distinct silhouettes for the snapped-off curls. */
const CURL_VARIANTS = 2;
/** How many points along the corridor one snap's fragments are split between (one burst puts a
 * whole batch in one place). */
const SNAP_BATCHES = 10;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _target = new THREE.Vector3();

interface PlateShape {
  facets: number;
  rings: number;
  rimJitter: number;
  buckle: number;
  thickness: number;
}

/** One plate of sheet ice, flat, on a growth field's unit shape: an irregular disc of `facets`
 * sides cut into `rings` bands (the resolution of the shader's roll), extruded to `thickness`
 * (a ratio of the plate's height scale) and gently buckled. */
function createIcePlateGeometry(variant: number, shape: Partial<PlateShape> | null): THREE.BufferGeometry {
  const seed = 3.1 + variant * 17.3;
  const sides = clamp(Math.round(shape?.facets ?? 11), 5, 24);
  const rings = clamp(Math.round(shape?.rings ?? 8), 2, 20);
  const rim = clamp(shape?.rimJitter ?? 0.34, 0, 0.95);
  const buckle = shape?.buckle ?? 0.055;
  const thickness = Math.max(1e-4, shape?.thickness ?? 0.04);

  // One radius a bearing, shared by every ring, so the edges run on from the centre out.
  const outline: number[] = [];
  for (let i = 0; i < sides; i++) outline.push(0.5 * (1 - rim * hash11(seed * 3.1 + i * 7.7)));

  // Smooth, and zero at the centre so the plate sits down.
  const lift = (x: number, z: number, radial: number) => buckle * Math.sin(x * 6.1 + seed * 2.3) * Math.cos(z * 5.3 - seed * 1.7) * radial;

  const bottom: number[][][] = [];
  const top: number[][][] = [];
  for (let r = 0; r < rings; r++) {
    const radial = 0.12 + 0.88 * (r / (rings - 1));
    const ringBottom: number[][] = [];
    const ringTop: number[][] = [];
    for (let i = 0; i < sides; i++) {
      const angle = (i / sides) * TAU;
      const radius = outline[i] * radial;
      const x = Math.cos(angle) * radius;
      const z = Math.sin(angle) * radius;
      const y = lift(x, z, radial);
      ringBottom.push([x, y, z]);
      ringTop.push([x, y + thickness, z]);
    }
    bottom.push(ringBottom);
    top.push(ringTop);
  }

  const centreBottom = [0, 0, 0];
  const centreTop = [0, thickness, 0];
  const positions: number[] = [];
  const tri = (p: number[], q: number[], r: number[]) => {
    positions.push(p[0], p[1], p[2], q[0], q[1], q[2], r[0], r[1], r[2]);
  };

  for (let i = 0; i < sides; i++) {
    const j = (i + 1) % sides;
    // The middle of both faces; the top face comes out +Y.
    tri(centreTop, top[0][j], top[0][i]);
    tri(centreBottom, bottom[0][i], bottom[0][j]);
    for (let r = 0; r < rings - 1; r++) {
      tri(top[r][i], top[r][j], top[r + 1][i]);
      tri(top[r][j], top[r + 1][j], top[r + 1][i]);
      tri(bottom[r][j], bottom[r][i], bottom[r + 1][i]);
      tri(bottom[r][j], bottom[r + 1][i], bottom[r + 1][j]);
    }
    // The cut edge: what makes the ice read as thin when it stands up on its hinge.
    const outer = rings - 1;
    tri(top[outer][i], top[outer][j], bottom[outer][j]);
    tri(top[outer][i], bottom[outer][j], bottom[outer][i]);
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.computeVertexNormals();
  return geometry;
}

/** One curl that snapped off: a strip of ice bent through most of a half-turn, inside a unit
 * sphere and centred on its own origin (the tumble turns about it). */
function createCurlFragmentGeometry(variant: number): THREE.BufferGeometry {
  const seed = 5.7 + variant * 13.1;
  const segments = 6;
  const arc = 1.4 + hash11(seed) * 1.6;
  const radius = 0.42;
  const halfWidth = 0.11 + hash11(seed * 2.3) * 0.13;
  const yMid = radius * (Math.cos(arc * 0.5) + 1) * 0.5;

  const positions: number[] = [];
  const tri = (p: number[], q: number[], r: number[]) => {
    positions.push(p[0], p[1], p[2], q[0], q[1], q[2], r[0], r[1], r[2]);
  };
  const point = (s: number, side: number) => {
    const bend = (s / segments - 0.5) * arc;
    const w = halfWidth * (0.45 + 0.55 * Math.sin(Math.PI * (s / segments)));
    return [radius * Math.sin(bend), radius * Math.cos(bend) - yMid, w * side];
  };
  for (let s = 0; s < segments; s++) {
    const q0 = point(s, -1);
    const q1 = point(s, 1);
    const q2 = point(s + 1, 1);
    const q3 = point(s + 1, -1);
    tri(q0, q1, q2);
    tri(q0, q2, q3);
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.computeVertexNormals();
  return geometry;
}

export default class Rime extends Ability {
  private plates!: GrowthField;
  private glaze!: GroundField;
  private curls!: ShatterField;
  private plateShape: PlateShape = { facets: 11, rings: 8, rimJitter: 0.34, buckle: 0.055, thickness: 0.04 };
  private growth: GrowthParams = {};
  private ground: GroundParams = {};
  private shatter: Partial<ShatterParams> = {};
  private look: ShatterLook = {};
  private mist!: ParticleSystem;
  private glints!: ParticleSystem;
  private chips!: ParticleSystem;
  private mistEmitter!: RateEmitter;
  private glintEmitter!: RateEmitter;
  /** Re-rolled each cast so two corridors don't freeze in the same pattern. */
  private seed = 0;
  /** The age the glaze pool started freezing out, or -1. */
  private poolTime = -1;
  private snapped = false;

  createShaders(): void {
    this.fillShape();
    this.plates = new GrowthField(this.group, {
      geometry: createIcePlateGeometry,
      material: sheetIceMaterial(),
      shape: this.plateShape,
      variants: PLATE_VARIANTS,
      capacity: MAX_PLATES,
      renderOrder: 2,
      // The roll is in the shader and the shadow pass draws the flat plate: they take the
      // stage's shadows and throw none.
      castShadow: false,
      receiveShadow: true,
    });
    this.plates.onBreach = (_index, position, radius) => this.lockFx(position, radius);

    this.glaze = new GroundField(this.group, { mode: GroundMode.PLATE, additive: false, name: "Rime:glaze" });

    this.curls = new ShatterField(this, { geometry: createCurlFragmentGeometry, variants: CURL_VARIANTS, capacity: 192, renderOrder: 6, name: "rime.curls" });

    this.growth = {
      layout: GrowthLayout.LINE,
      emerge: GrowthEmerge.SCALE,
      origin: new THREE.Vector3(),
      direction: new THREE.Vector3(0, 0, 1),
      side: new THREE.Vector3(1, 0, 0),
      length: 1,
      // Sheets are all one thickness, and it rides the height scale: the variety is in the
      // footprint only.
      heightJitter: 0,
      lean: 0,
      baseHeight: 0,
    };
    this.ground = { centre: new THREE.Vector3() };
    this.shatter = { layout: ShatterLayout.LINE, origin: new THREE.Vector3(), direction: new THREE.Vector3(0, 0, 1), side: new THREE.Vector3(1, 0, 0), length: 1 };
    this.look = {};
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Vapour off the freezing front: not additive, so it occludes.
    this.mist = particles.get("rime.mist", { capacity: 2400, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.mist.uniforms.uDrag.value = 2.1;
    this.mist.uniforms.uEndSize.value = 2.8;
    this.mist.uniforms.uSizeIn.value = 0.12;
    this.mist.uniforms.uFadeIn.value = 0.18;
    this.mist.uniforms.uFadeOut.value = 0.3;

    // Ice crystals hanging in the air over the corridor.
    this.glints = particles.get("rime.glints", { capacity: 2000, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.glints.uniforms.uDrag.value = 1.3;
    this.glints.uniforms.uEndSize.value = 0.16;
    this.glints.uniforms.uSizeIn.value = 0.05;
    this.glints.uniforms.uFadeIn.value = 0.07;
    this.glints.uniforms.uFadeOut.value = 0.34;

    // Chips knocked loose as a plate locks.
    this.chips = particles.get("rime.chips", { capacity: 1600, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.chips.uniforms.uDrag.value = 0.3;
    this.chips.uniforms.uEndSize.value = 0.7;
    this.chips.uniforms.uFadeOut.value = 0.7;

    this.mistEmitter = new RateEmitter();
    this.glintEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.plates.count + this.curls.count;
  }
  get impactDuration(): number {
    return Math.max(0.1, settings.rime.lifetime * settings.global.lifetime);
  }
  get fadeDuration(): number {
    const c = settings.rime;
    return Math.max(0.1, c.snapDelay + c.sublimeTime);
  }
  /** Ice breathes: a slow cosine, never a stutter. */
  lightShimmer(): number {
    const c = settings.rime;
    return 1 - c.lightPulse * (0.5 - 0.5 * Math.cos(this.age * c.lightPulseSpeed * TAU));
  }

  /** The plate's shape numbers. The thickness goes in as a ratio of the plate's height scale, so
   * the sheet comes out `thickness` metres thick however tall the peel is set. */
  private fillShape(): PlateShape {
    const c = settings.rime;
    const shape = this.plateShape;
    shape.facets = c.facets;
    shape.rings = c.rings;
    shape.rimJitter = c.rimJitter;
    shape.buckle = c.buckle;
    shape.thickness = c.thickness / Math.max(0.02, c.plateHeight);
    return shape;
  }

  /** Footprint, silhouette and eruption of the plates. */
  private fillGrowth(): GrowthParams {
    const c = settings.rime;
    const g = settings.global;
    const p = this.growth;
    p.origin!.copy(this.origin);
    p.direction!.copy(this.direction);
    p.side!.copy(this.side);
    p.length = this.length;
    p.widthNear = c.widthNear;
    p.width = c.width;
    p.widthCurve = c.widthCurve;
    p.frontBias = c.frontBias;
    p.clumping = c.clumping;
    p.scatter = c.scatter;
    p.clusterRadius = c.clusterRadius;
    p.heightNear = c.plateHeight;
    p.height = c.plateHeightFar;
    p.heightCurve = c.heightCurve;
    p.crown = c.crown;
    p.crownPower = c.crownPower;
    p.radiusNear = c.plateRadius;
    p.radius2 = c.plateRadiusFar;
    p.radiusCurve = c.radiusCurve;
    p.radiusJitter = c.radiusJitter;
    p.tilt = c.tilt;
    p.twist = c.twist;
    p.riseTime = c.riseTime;
    p.riseOvershoot = c.riseOvershoot;
    p.settle = c.settle;
    p.springRate = c.springRate;
    p.birthScale = c.birthScale;
    // The birth flash is the curl clock.
    p.birthFade = Math.max(0.05, c.curlTime);
    p.randomness = g.randomness;
    return p;
  }

  /** The glaze pool where the front grounds out. The quad is yawed onto the cast, so in its own
   * frame downrange is +Z and its plates lift the same way the corridor's do. */
  private fillGround(grow: number, recede: number, fade: number): GroundParams {
    const c = settings.rime;
    const g = settings.global;
    const p = this.ground;
    this.pointAt(1, p.centre!);
    p.yaw = Math.atan2(this.direction.x, this.direction.z);
    p.height = c.poolHeight;
    p.radius = c.poolRadius;
    p.seed = this.seed;
    p.grow = grow;
    p.recede = recede;
    p.fade = fade;
    p.edge = c.poolEdge;
    p.ragged = c.poolRagged;
    p.raggedScale = c.poolRaggedScale;
    p.warp = c.poolWarp;
    p.relief = c.poolRelief;
    p.normalStep = c.poolNormalStep;
    p.ambient = c.poolAmbient;
    p.wrap = c.poolWrap;
    p.specular = c.poolSpecular;
    p.gloss = c.poolGloss;
    p.parallax = c.poolParallax;
    p.cell = c.poolCell;
    p.cellJitter = c.poolCellJitter;
    p.seam = c.poolSeam;
    p.thickness = c.poolThickness;
    p.lift = c.poolLift;
    p.detail = c.poolDetail;
    p.windAngle = 0;
    p.additive = false;
    p.emissive = c.poolEmissive;
    p.opacity = c.poolOpacity;
    p.depthFade = c.poolDepthFade;
    p.colorBase = c.colorPoolBase;
    p.colorEdge = c.colorPoolEdge;
    p.colorGlow = c.colorPoolGlow;
    p.colorDeep = c.colorPoolDeep;
    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;
    return p;
  }

  /** The flight of one snapped-off curl. */
  private fillShatter(): Partial<ShatterParams> {
    const c = settings.rime;
    const g = settings.global;
    const p = this.shatter;
    p.origin!.copy(this.origin);
    p.direction!.copy(this.direction);
    p.side!.copy(this.side);
    p.length = this.length;
    p.width = c.width;
    p.spawnRadius = c.shardSpawnRadius;
    p.spawnHeight = c.shardSpawnHeight;
    p.speed = c.shardSpeed;
    p.speedJitter = c.shardSpeedJitter;
    p.spread = c.shardSpread;
    p.upBias = c.shardUpBias;
    p.gravity = c.shardGravity;
    p.drag = c.shardDrag;
    p.size = c.shardSize;
    p.sizeJitter = c.shardSizeJitter;
    p.shrink = c.shardShrink;
    p.shrinkPower = c.shardShrinkPower;
    p.spin = c.shardSpin;
    p.spinJitter = c.shardSpinJitter;
    p.lifetime = c.shardLifetime;
    p.floor = c.shardFloor;
    p.floorSpin = c.shardFloorSpin;
    p.randomness = g.randomness;
    return p;
  }

  /** Colours and shading of the fragments. */
  private fillLook(): ShatterLook {
    const c = settings.rime;
    const g = settings.global;
    const look = this.look;
    look.colorA = getColor(c.colorShardA);
    look.colorB = getColor(c.colorShardB);
    look.colorEdge = getColor(c.colorShardEdge);
    look.opacity = c.shardOpacity * g.opacity;
    look.glow = c.shardGlow * g.glow;
    look.rim = c.shardRim;
    look.rimPower = c.shardRimPower;
    look.shade = c.shardShade;
    look.ambient = c.shardAmbient;
    look.fadeStart = c.shardFadeStart;
    look.soft = c.shardSoft;
    return look;
  }

  /** How far the sublimation front has run, in metres downrange of the caster: well below the
   * corridor until the snap, then from just behind the caster to just past the target. */
  private sublimeFront(): number {
    const c = settings.rime;
    if (this.phase !== AbilityPhase.FADE) return -1e4;
    const k = saturate((this.fadeTime - c.snapDelay) / Math.max(0.05, c.sublimeTime));
    return lerp(-c.sublimeEdge, this.length + c.sublimeEdge * 2, k);
  }

  /** 0..1: how far the glaze pool has frozen out. */
  private poolGrowth(): number {
    if (this.poolTime < 0) return 0;
    return saturate((this.age - this.poolTime) / Math.max(0.05, settings.rime.poolGrow));
  }

  /** 0..1: how far the pool has been eaten back. It goes last, and from its rim. */
  private poolRecede(): number {
    const c = settings.rime;
    if (this.phase !== AbilityPhase.FADE) return 0;
    const k = saturate((this.fadeTime - c.snapDelay) / Math.max(0.05, c.sublimeTime));
    const hold = Math.min(0.98, c.poolHold);
    return saturate((k - hold) / (1 - hold));
  }

  onSpawn(): void {
    const c = settings.rime;
    this.mistEmitter.reset();
    this.glintEmitter.reset();
    this.poolTime = -1;
    this.snapped = false;
    this.seed = rand() * 100;

    this.curls.clear();
    this.plates.plant(Math.min(MAX_PLATES, Math.round(c.plateCount)), c.clusterShare);

    this.syncUniforms();
    this.muzzleFx();
  }

  /** The live settings into the sheet material, the fragments and the particles. */
  private syncUniforms(): void {
    const c = settings.rime;
    const g = settings.global;
    const u = this.plates.u;

    syncSheetIce(u);
    // The cast's own frame, which the material can't read for itself.
    u.uCurlDir.value.set(this.direction.x, this.direction.z);
    u.uSublimeOrigin.value.copy(this.origin);
    u.uSublimeDir.value.copy(this.direction);
    u.uSublimeFront.value = this.sublimeFront();

    this.curls.sync(this.fillLook());

    this.mist.setGradient(getColor(c.colorMistA), getColor(c.colorMistB), getColor(c.colorMistC), getColor(c.colorMistD));
    this.mist.uniforms.uGravity.value.set(0, c.mistRise, 0);
    this.mist.uniforms.uSizeScale.value = c.mistSize * g.particleSize;
    this.mist.uniforms.uLifeScale.value = c.mistLifetime * 0.5 * g.particleLifetime;
    this.mist.uniforms.uSpeedScale.value = c.mistSpeed * g.particleSpeed;
    this.mist.uniforms.uOpacity.value = c.mistOpacity * g.opacity;
    this.mist.uniforms.uTurbulence.value = 0.35 * g.turbulence;

    this.glints.setGradient(getColor(c.colorGlintA), getColor(c.colorGlintB), getColor(c.colorGlintC), getColor(c.colorGlintD));
    this.glints.uniforms.uGravity.value.set(0, c.glintRise, 0);
    this.glints.uniforms.uSizeScale.value = c.glintSize * g.particleSize * 7;
    this.glints.uniforms.uLifeScale.value = c.glintLifetime * 0.5 * g.particleLifetime;
    this.glints.uniforms.uSpeedScale.value = c.glintSpeed * g.particleSpeed;
    this.glints.uniforms.uOpacity.value = g.opacity;
    this.glints.uniforms.uGlow.value = 0.9 * g.glow;
    this.glints.uniforms.uTurbulence.value = c.glintTurbulence * g.turbulence;

    this.chips.setGradient(getColor(c.colorChipA), getColor(c.colorChipB), getColor(c.colorChipC), getColor(c.colorChipD));
    this.chips.uniforms.uGravity.value.set(0, c.chipGravity, 0);
    this.chips.uniforms.uSizeScale.value = c.chipSize * g.particleSize * 7;
    this.chips.uniforms.uLifeScale.value = c.chipLifetime * 0.5 * g.particleLifetime;
    this.chips.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chips.uniforms.uOpacity.value = g.opacity;
  }

  /** The plates, the glaze and the fragments against the live settings. */
  private syncFields(grow: number, recede: number, fade: number): void {
    this.plates.syncGeometry(this.fillShape());
    this.plates.update(this.age, this.fillGrowth(), 0);
    this.glaze.update(this.fillGround(grow, recede, fade));
    this.curls.update(this.age, this.fillShatter());
  }

  /** A breath of frost at the caster's hand as the front leaves it. */
  private muzzleFx(): void {
    const c = settings.rime;
    const g = settings.global;
    _pos.copy(this.origin).addScaledVector(this.direction, 0.5).setY(0.4);
    this.ctx.bursts.spawn(BurstMode.FROST, _pos, {
      radius: c.burstSize * 0.15,
      endRadius: c.burstSize * 0.55 * g.explosionIntensity,
      life: 0.5,
      intensity: c.burstIntensity * 0.7,
      opacity: 0.8,
      fresnel: 1.4,
      displace: 0.4,
      squash: 0.7,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  /** Chips knocked loose where one plate locks onto the stone. */
  private lockFx(position: THREE.Vector3, radius: number): void {
    const c = settings.rime;
    const g = settings.global;
    _pos.copy(position).setY(0.05);
    _emit.position = _pos;
    _emit.radius = radius * 0.5;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.45).setY(1).normalize();
    _emit.speed = c.chipSpeed;
    _emit.speedVariance = 0.75;
    _emit.spread = 0.85;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.09;
    _emit.sizeVariance = 0.7;
    _emit.life = c.chipLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 8;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.chips.emit(Math.round(c.breachChips * g.particleCount), _emit);
  }

  /** Vapour off the freezing front and crystals hanging over the corridor. `scale` thins it once
   * the corridor is only standing. */
  private corridorFx(dt: number, scale: number): void {
    const c = settings.rime;
    const g = settings.global;
    const time = frame.uTime.value;
    const reach = this.phase === AbilityPhase.TRAVEL ? Math.max(0.03, this.u) : 1;

    const mistCount = Math.round(this.mistEmitter.tick(dt, c.mistRate * scale) * g.particleCount);
    if (mistCount > 0) {
      // Off the front while it runs, off the whole corridor once it has landed.
      const s = this.phase === AbilityPhase.TRAVEL ? reach : rand() * reach;
      this.pointAt(s, _pos).setY(0.14);
      _emit.position = _pos;
      _emit.radius = lerp(c.widthNear, c.width, s) * 1.2;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.mistSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.8;
      _emit.sizeVariance = 0.5;
      _emit.life = c.mistLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.4;
      _emit.tint = null;
      _emit.time = time;
      this.mist.emit(mistCount, _emit);
    }

    const glintCount = Math.round(this.glintEmitter.tick(dt, c.glintRate * scale) * g.particleCount);
    if (glintCount > 0) {
      const s = rand() * reach;
      this.pointAt(s, _pos).setY(0.35);
      _emit.position = _pos;
      _emit.radius = lerp(c.widthNear, c.width, s);
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.glintSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.07;
      _emit.sizeVariance = 0.6;
      _emit.life = c.glintLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.glints.emit(glintCount, _emit);
    }
  }

  /** The curls letting go all at once along the whole corridor, in batches down the line. */
  private snapFx(): void {
    const c = settings.rime;
    const g = settings.global;
    const total = Math.round(c.shardCount * g.particleCount);
    const per = Math.max(1, Math.round(total / SNAP_BATCHES));
    for (let batch = 0; batch < SNAP_BATCHES; batch++) {
      this.curls.burst(this.age, per, (batch + 0.5) / SNAP_BATCHES, randRange(-0.85, 0.85));
    }
    this.ctx.shake.add(c.snapShake * g.explosionIntensity * g.cameraShake);
  }

  onTravel(dt: number): void {
    const c = settings.rime;
    this.syncUniforms();
    this.plates.triggerUpTo(this.age, this.u, c.lockStagger, c.frontBias, false);
    this.syncFields(this.poolGrowth(), 0, saturate(this.poolGrowth() * 3));
    this.corridorFx(dt, 1);
    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.rime;
    const g = settings.global;
    const time = frame.uTime.value;

    // Everything still waiting locks now, the terminal ring included.
    this.plates.triggerUpTo(this.age, 1, c.lockStagger, c.frontBias, true);
    this.poolTime = this.age;

    this.pointAt(1, _target);
    _pos.copy(_target).setY(0.35);

    // The shell of freezing vapour where the front grounded out.
    this.ctx.bursts.spawn(BurstMode.FROST, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.85,
      intensity: c.burstIntensity,
      opacity: 0.85,
      fresnel: 1.4,
      displace: 0.5,
      squash: 0.68,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring that snaps outward across the floor.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _target, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.7,
      width: 0.05,
      intensity: 0.85,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    // Chips and vapour off the landing.
    _emit.position = _pos;
    _emit.radius = c.poolRadius * 0.5;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.chipSpeed * 1.8;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.13;
    _emit.sizeVariance = 0.8;
    _emit.life = c.chipLifetime * 1.3;
    _emit.lifeVariance = 0.5;
    _emit.spin = 9;
    _emit.tint = null;
    _emit.time = time;
    this.chips.emit(Math.round(40 * g.particleCount), _emit);

    _emit.speed = c.mistSpeed * 2.6;
    _emit.spread = 1.0;
    _emit.size = 1.4;
    _emit.life = c.mistLifetime * 1.3;
    _emit.spin = 0.5;
    this.mist.emit(Math.round(70 * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.2 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.rime;
    if (this.phase === AbilityPhase.FADE && !this.snapped && this.fadeTime >= c.snapDelay) {
      this.snapped = true;
      this.snapFx();
    }

    this.syncUniforms();
    this.syncFields(this.poolGrowth(), this.poolRecede(), saturate(this.poolGrowth() * 3));

    // The light rides the front out, sits on the pool through the hold, then walks back down
    // the corridor with the sublimation band.
    const front = this.sublimeFront();
    if (front > 0) {
      this.pointAt(saturate(front / Math.max(0.1, this.length)), this.position);
      this.position.y = 0.3;
    }

    // Vapour keeps coming off the standing corridor, and harder as the front eats it.
    const boil = this.phase === AbilityPhase.FADE ? 1.4 : 0.5;
    this.corridorFx(dt, boil * (t <= 1 ? 1 : 1 - saturate((t - 1) * 0.6)));
  }

  onDestroy(): void {
    this.plates.clear();
    this.curls.clear();
    this.poolTime = -1;
    this.snapped = false;
    this.plates.u.uSublimeFront.value = -1e4;
    this.glaze.update(this.fillGround(0, 0, 0));
  }

  dispose(): void {
    this.plates.dispose();
    this.curls.dispose();
    this.glaze.dispose();
    super.dispose();
  }
}
