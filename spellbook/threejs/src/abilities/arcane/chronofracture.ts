// Chronofracture: panes of frozen time hung over the circle. They open out of nothing over half
// a second, then stand completely still (no drift, no shimmer, no turning) until, a fifth of a
// second before the end, hairline fractures ink across every pane and they all break at once.
//
// Four things draw: the panes (one mesh of up to 28 quads with their own shader), one
// refraction hull made of the same quads, the flakes of the break (a ShatterField, empty until
// then), and a rune seal on the floor, inked while the panes assemble.
//
// A cast keeps nine dice a pane, a seed and two instants: where a pane hangs, how big it is and
// which way it faces are worked out from the settings every frame.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { clamp, hash11, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { DistortionField, DistortionMode, type DistortionParams } from "../../vfx/distortion";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { ShatterField, ShatterLayout, shatterParams, type ShatterLook } from "../../vfx/shatter_field";
import type { Shape } from "../../wesl";
import paneWesl from "./chronofracture.wesl?raw";

/** The most panes: past this the circle stops reading as sheets hanging in the air. */
const MAX_PANES = 28;
/** Fragment shapes in the break: a sliver and a chip. */
const SHARD_VARIANTS = 2;
/** The most fragments in the air: `paneCount` times `shardsPerPane` is clamped into this. */
const SHARD_CAPACITY = 224;
const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
/** Held by `_shatter.origin` across the frame. */
const _shatterOrigin = new THREE.Vector3();
const _normal = new THREE.Vector3();
const _right = new THREE.Vector3();
const _lift = new THREE.Vector3();
const _corner = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);
const _tilt = new THREE.Quaternion();
const _shatter = shatterParams();
const _ground = groundFieldParams();
const _refract: DistortionParams = {};
const _look: ShatterLook = {
  colorA: new THREE.Color(),
  colorB: new THREE.Color(),
  colorEdge: new THREE.Color(),
  colorScene: new THREE.Color(),
  opacity: 1,
  glow: 1,
  rim: 1,
  rimPower: 2,
  shade: 1,
  ambient: 0.4,
  fadeStart: 0.6,
  soft: 0.2,
  sceneMix: 0.7,
  refract: 0.05,
  saturation: 0.25,
};

/** One fragment, unit size: a flat polygon, because a pane breaks into flakes and a chunky
 * shard reads as rock. */
function createShardGeometry(variant: number): THREE.BufferGeometry {
  const sides = 3 + variant; // a sliver, then a chip
  const positions = new Float32Array(sides * 3);
  const normals = new Float32Array(sides * 3);
  const indices = new Uint16Array((sides - 2) * 3);

  for (let i = 0; i < sides; i++) {
    const angle = (i / sides) * TAU + variant * 0.73;
    const radius = 0.34 + 0.66 * hash11(i * 3.71 + variant * 11.13);
    positions[i * 3 + 0] = Math.cos(angle) * radius;
    positions[i * 3 + 1] = Math.sin(angle) * radius;
    positions[i * 3 + 2] = (hash11(i * 7.19 + variant * 5.31) - 0.5) * 0.12;
    normals[i * 3 + 2] = 1;
  }
  for (let i = 1; i < sides - 1; i++) {
    indices[(i - 1) * 3 + 0] = 0;
    indices[(i - 1) * 3 + 1] = i;
    indices[(i - 1) * 3 + 2] = i + 1;
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setAttribute("normal", new THREE.BufferAttribute(normals, 3));
  geometry.setIndex(new THREE.BufferAttribute(indices, 1));
  return geometry;
}

/** A pane's dice: nothing here has a unit. */
interface Pane {
  /** 0..1 of a turn about the circle. */
  angle: number;
  /** 0..1, square-rooted so the band fills evenly. */
  radial: number;
  heightRoll: number;
  yawRoll: number;
  tiltRoll: number;
  sizeRoll: number;
  /** 0..1 of the stagger. */
  delayRoll: number;
  /** 0..10. */
  seed: number;
}

export default class Chronofracture extends Ability {
  /** The panes: one quad a pane, already placed. `uv` is the corner in metres from the pane's
   * centre, `fx0` is (normal, seed), `fx1` is (half width, half height, open). */
  private paneGeometry!: THREE.BufferGeometry;
  private panePositions!: Float32Array;
  private paneUvs!: Float32Array;
  private paneFacing!: Float32Array;
  private paneSize!: Float32Array;
  private panes!: Shape;

  /** The same quads, bending what is behind them. */
  private hullGeometry!: THREE.BufferGeometry;
  private hullPositions!: Float32Array;
  private hullNormals!: Float32Array;
  private hullPositionAttribute!: THREE.BufferAttribute;
  private hullNormalAttribute!: THREE.BufferAttribute;
  private hull!: DistortionField;

  /** The break: empty until then. */
  private shatter!: ShatterField;
  /** The seal on the floor. */
  private seal!: GroundField;

  private seed = 0;
  /** The cast's age when the last pane locked, and when they broke (-1 before). */
  private lockedAt = -1;
  private shatterAt = -1;
  private readonly dice: Pane[] = [];
  private liveCount = 0;

  /** Dust that stopped when time did. */
  private motes!: ParticleSystem;
  /** The sparks a pane throws as it locks, and the glitter of the break. */
  private glints!: ParticleSystem;
  /** The heavy debris. */
  private chips!: ParticleSystem;
  private moteEmitter!: RateEmitter;
  private glintEmitter!: RateEmitter;

  createShaders(): void {
    // The panes.
    const indices = new Uint16Array(MAX_PANES * 6);
    for (let i = 0; i < MAX_PANES; i++) {
      const base = i * 4;
      const o = i * 6;
      indices[o + 0] = base;
      indices[o + 1] = base + 1;
      indices[o + 2] = base + 2;
      indices[o + 3] = base + 2;
      indices[o + 4] = base + 1;
      indices[o + 5] = base + 3;
    }

    this.paneGeometry = new THREE.BufferGeometry();
    this.panePositions = new Float32Array(MAX_PANES * 4 * 3);
    this.paneUvs = new Float32Array(MAX_PANES * 4 * 2);
    this.paneFacing = new Float32Array(MAX_PANES * 4 * 4);
    this.paneSize = new Float32Array(MAX_PANES * 4 * 4);
    this.paneGeometry.setAttribute("position", new THREE.BufferAttribute(this.panePositions, 3));
    this.paneGeometry.setAttribute("uv", new THREE.BufferAttribute(this.paneUvs, 2));
    this.paneGeometry.setAttribute("fx0", new THREE.BufferAttribute(this.paneFacing, 4));
    this.paneGeometry.setAttribute("fx1", new THREE.BufferAttribute(this.paneSize, 4));
    this.paneGeometry.setIndex(new THREE.BufferAttribute(indices.slice(), 1));
    this.paneGeometry.setDrawRange(0, 0);

    // Not additive: the wash has to be able to make what is behind it darker and greyer.
    this.panes = this.shape({
      name: "Chronofracture:panes",
      source: paneWesl,
      geometry: this.paneGeometry,
      blend: "blend",
      readsDepth: true,
      doubleSided: true,
      depthTest: true,
      depthWrite: false,
      uniforms: {
        uColorGlass: new THREE.Color(), uColorGhost: new THREE.Color(), uColorRim: new THREE.Color(), uColorSeam: new THREE.Color(), uColorCrack: new THREE.Color(),
        uOpacity: 0.34, uGlow: 1.2, uFrost: 0.6, uFrostScale: 1.4, uGrain: 0.3, uFringe: 0.7, uFringeOffset: 0.05,
        uRim: 1.1, uRimPower: 2.6, uBorder: 0.045, uStill: 0, uStillSpeed: 0.35, uSoft: 0.35,
        uSeamWidth: 0.09, uSeamGlow: 3.4, uCrack: 0, uCrackArms: 7, uCrackRings: 1.6, uCrackWidth: 0.012, uCrackGlow: 2.2,
        uFade: 1, uGlobalGlow: 1, uShaderIntensity: 1,
      },
    });
    this.panes.mesh.name = "Chronofracture:panes";
    this.panes.mesh.frustumCulled = false;
    this.panes.mesh.renderOrder = 9;

    // The refraction hull: every pane in one buffer, rewritten every frame, so they all
    // refract for one draw.
    this.hullGeometry = new THREE.BufferGeometry();
    this.hullPositions = new Float32Array(MAX_PANES * 4 * 3);
    this.hullNormals = new Float32Array(MAX_PANES * 4 * 3);
    this.hullPositionAttribute = new THREE.BufferAttribute(this.hullPositions, 3);
    this.hullNormalAttribute = new THREE.BufferAttribute(this.hullNormals, 3);
    this.hullGeometry.setAttribute("position", this.hullPositionAttribute);
    this.hullGeometry.setAttribute("normal", this.hullNormalAttribute);
    this.hullGeometry.setIndex(new THREE.BufferAttribute(indices, 1));
    this.hullGeometry.setDrawRange(0, 0);

    this.hull = new DistortionField({ mode: DistortionMode.REFRACT, geometry: this.hullGeometry, renderOrder: 4, name: "chronofracture.panes" });
    // Two-sided: half the panes always face away from the eye.
    this.hull.material.side = THREE.DoubleSide;
    this.group.add(this.hull.object3D);
    this.shapes.push(...this.hull.shapes);

    // The break.
    this.shatter = new ShatterField(this, { geometry: createShardGeometry, variants: SHARD_VARIANTS, capacity: SHARD_CAPACITY, additive: false, depthWrite: false, renderOrder: 10, name: "chronofracture.shards" });

    // The seal.
    this.seal = new GroundField(this.group, { mode: GroundMode.RUNE, additive: false, renderOrder: 7, name: "Chronofracture:seal" });

    for (let i = 0; i < MAX_PANES; i++) {
      this.dice.push({ angle: 0, radial: 0, heightRoll: 0, yawRoll: 0, tiltRoll: 0, sizeRoll: 0, delayRoll: 0, seed: 0 });
    }
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Dust that stopped when time did: emitted almost without speed, so it hangs.
    this.motes = particles.get("chronofracture.motes", { capacity: 1400, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.5 });
    this.motes.uniforms.uDrag.value = 3.2;
    this.motes.uniforms.uEndSize.value = 0.6;
    this.motes.uniforms.uSizeIn.value = 0.25;
    this.motes.uniforms.uFadeIn.value = 0.3;
    this.motes.uniforms.uFadeOut.value = 0.45;

    this.glints = particles.get("chronofracture.glints", { capacity: 2200, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.glints.uniforms.uDrag.value = 1.6;
    this.glints.uniforms.uEndSize.value = 0.2;
    this.glints.uniforms.uSizeIn.value = 0.03;
    this.glints.uniforms.uFadeIn.value = 0.04;
    this.glints.uniforms.uFadeOut.value = 0.5;

    // Lit rather than additive: falling glass is a solid.
    this.chips = particles.get("chronofracture.chips", { capacity: 1200, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.chips.uniforms.uDrag.value = 0.3;
    this.chips.uniforms.uEndSize.value = 0.7;
    this.chips.uniforms.uFadeOut.value = 0.65;

    this.moteEmitter = new RateEmitter();
    this.glintEmitter = new RateEmitter();
  }

  /** Panes drawn plus fragments in the air. */
  get instanceCount(): number {
    return this.liveCount + this.shatter.count;
  }

  /** Assembly then hold. The break is the boundary into the fade. */
  get impactDuration(): number {
    const c = settings.chronofracture;
    return Math.max(0.05, (c.assembleTime + c.holdTime) * settings.global.lifetime);
  }

  /** How long the fragments have to fall. */
  get fadeDuration(): number {
    return Math.max(0.05, settings.chronofracture.fadeTime);
  }

  /** Seconds the panes take to open: scaled by `lifetime` as the impact phase is. */
  private get assembleSpan(): number {
    return Math.max(0.02, settings.chronofracture.assembleTime * settings.global.lifetime);
  }

  /** The light doesn't gutter: it sits at full while the panes open and drops to `lightHold`
   * once they are still, a step on the frame the last pane locks. */
  lightShimmer(): number {
    const c = settings.chronofracture;
    if (this.phase === AbilityPhase.TRAVEL) return 1;
    if (this.shatterAt >= 0) return c.lightHold;
    return this.impactTime >= this.assembleSpan ? c.lightHold : 1;
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this.glintEmitter.reset();
    this.shatter.clear();

    this.seed = rand() * 100;
    this.lockedAt = -1;
    this.shatterAt = -1;
    this.liveCount = 0;

    // Nine dice a pane. Every metre they stand at is worked out in `placePanes`.
    for (let i = 0; i < MAX_PANES; i++) {
      const pane = this.dice[i];
      pane.angle = rand();
      pane.radial = Math.sqrt(rand());
      pane.heightRoll = rand() * 2 - 1;
      pane.yawRoll = rand() * 2 - 1;
      pane.tiltRoll = rand() * 2 - 1;
      pane.sizeRoll = rand() * 2 - 1;
      pane.delayRoll = rand();
      pane.seed = rand() * 10;
    }

    this.syncPaneLook(0, 1);
    this.syncSeal(0, 0, 1);
    this.syncShatterLook();
  }

  /** The centre of the circle, on the floor. */
  private zoneCentre(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out);
  }

  /** Places every pane and rewrites the refraction hull to match. `age`: seconds since the
   * panes started opening (under 0 before). Returns the panes drawn. */
  private placePanes(age: number): number {
    const c = settings.chronofracture;
    const count = clamp(Math.round(c.paneCount), 0, MAX_PANES);
    if (count <= 0 || age < 0) {
      this.paneGeometry.setDrawRange(0, 0);
      this.panes.mesh.visible = false;
      this.hullGeometry.setDrawRange(0, 0);
      this.hull.visible = false;
      return 0;
    }
    this.panes.mesh.visible = true;
    this.hull.visible = true;

    this.zoneCentre(_centre);

    const span = this.assembleSpan;
    const stagger = clamp(c.assembleStagger, 0, 0.98);
    const openSpan = Math.max(0.02, span * (1 - stagger));
    const curve = Math.max(0.05, c.assembleCurve);
    const jitter = settings.global.randomness;

    for (let i = 0; i < count; i++) {
      const pane = this.dice[i];

      // Ease-in: a pane creeps apart and then snaps the last of the way.
      const raw = saturate((age - pane.delayRoll * stagger * span) / openSpan);
      const open = Math.pow(raw, curve);

      // Where it hangs.
      const bearing = pane.angle * TAU;
      const cos = Math.cos(bearing);
      const sin = Math.sin(bearing);
      const radius = c.zoneRadius * lerp(c.paneInner, c.paneReach, pane.radial);

      _pos
        .copy(_centre)
        .addScaledVector(this.direction, cos * radius)
        .addScaledVector(this.side, sin * radius);
      _pos.y = c.paneHeight + pane.heightRoll * c.paneRise * jitter;

      // Which way it faces: radially outward, blended toward the cast's heading.
      _normal
        .copy(this.direction)
        .multiplyScalar(cos)
        .addScaledVector(this.side, sin);
      if (_normal.lengthSq() < 1e-8) _normal.copy(this.direction);
      _normal.normalize().lerp(this.direction, 1 - saturate(c.paneFaceOut));
      if (_normal.lengthSq() < 1e-8) _normal.copy(this.direction);
      _normal.normalize();
      _normal.applyAxisAngle(_up, pane.yawRoll * c.paneYaw * jitter);

      _right.crossVectors(_up, _normal);
      if (_right.lengthSq() < 1e-8) _right.set(1, 0, 0);
      _right.normalize();

      _tilt.setFromAxisAngle(_right, pane.tiltRoll * c.paneTilt * jitter);
      _normal.applyQuaternion(_tilt).normalize();
      _lift.crossVectors(_normal, _right).normalize();

      const scale = 1 + pane.sizeRoll * c.paneSizeJitter * jitter;
      const width = Math.max(0.02, c.paneWidth * scale);
      const height = Math.max(0.02, width * c.paneAspect);

      // The pane's own quad, and the same quad in the refraction hull. Only the open part
      // refracts, so the warp grows with the pane.
      const halfW = width * 0.5;
      const halfH = height * 0.5;
      for (let corner = 0; corner < 4; corner++) {
        const sx = corner & 1 ? 1 : -1;
        const sy = corner & 2 ? 1 : -1;
        const k = i * 4 + corner;

        _corner
          .copy(_pos)
          .addScaledVector(_right, sx * halfW)
          .addScaledVector(_lift, sy * halfH);
        this.panePositions[k * 3 + 0] = _corner.x;
        this.panePositions[k * 3 + 1] = _corner.y;
        this.panePositions[k * 3 + 2] = _corner.z;
        this.paneUvs[k * 2 + 0] = sx * halfW;
        this.paneUvs[k * 2 + 1] = sy * halfH;
        this.paneFacing[k * 4 + 0] = _normal.x;
        this.paneFacing[k * 4 + 1] = _normal.y;
        this.paneFacing[k * 4 + 2] = _normal.z;
        this.paneFacing[k * 4 + 3] = pane.seed;
        this.paneSize[k * 4 + 0] = halfW;
        this.paneSize[k * 4 + 1] = halfH;
        this.paneSize[k * 4 + 2] = open;
        this.paneSize[k * 4 + 3] = 0;

        _corner
          .copy(_pos)
          .addScaledVector(_right, sx * halfW * open)
          .addScaledVector(_lift, sy * halfH);
        this.hullPositions[k * 3 + 0] = _corner.x;
        this.hullPositions[k * 3 + 1] = _corner.y;
        this.hullPositions[k * 3 + 2] = _corner.z;
        this.hullNormals[k * 3 + 0] = _normal.x;
        this.hullNormals[k * 3 + 1] = _normal.y;
        this.hullNormals[k * 3 + 2] = _normal.z;
      }
    }

    this.paneGeometry.getAttribute("position").needsUpdate = true;
    this.paneGeometry.getAttribute("uv").needsUpdate = true;
    this.paneGeometry.getAttribute("fx0").needsUpdate = true;
    this.paneGeometry.getAttribute("fx1").needsUpdate = true;
    this.paneGeometry.setDrawRange(0, count * 6);
    this.hullPositionAttribute.needsUpdate = true;
    this.hullNormalAttribute.needsUpdate = true;
    this.hullGeometry.setDrawRange(0, count * 6);
    return count;
  }

  /** The panes' look and the hull's, every frame. */
  private syncPaneLook(crack: number, fade: number): void {
    const c = settings.chronofracture;
    const g = settings.global;
    const u = this.panes.u;

    u.uColorGlass.value.copy(getColor(c.colorGlass));
    u.uColorGhost.value.copy(getColor(c.colorGhost));
    u.uColorRim.value.copy(getColor(c.colorRim));
    u.uColorSeam.value.copy(getColor(c.colorSeam));
    u.uColorCrack.value.copy(getColor(c.colorCrack));

    u.uOpacity.value = c.paneOpacity * g.opacity;
    u.uGlow.value = c.paneGlow * g.glow;
    u.uFrost.value = c.frost * g.noiseStrength;
    u.uFrostScale.value = c.frostScale * g.noiseFrequency;
    u.uGrain.value = c.grain;
    u.uFringe.value = c.fringe;
    u.uFringeOffset.value = c.fringeOffset;
    u.uRim.value = c.rim * g.fresnel;
    u.uRimPower.value = c.rimPower;
    u.uBorder.value = c.border;
    u.uStill.value = c.stillness;
    u.uStillSpeed.value = c.stillSpeed * g.noiseSpeed;
    u.uSoft.value = c.paneSoft;
    u.uSeamWidth.value = c.seamWidth;
    u.uSeamGlow.value = c.seamGlow;
    u.uCrack.value = crack;
    u.uCrackArms.value = Math.max(1, Math.round(c.crackArms));
    u.uCrackRings.value = c.crackRings;
    u.uCrackWidth.value = c.crackWidth;
    u.uCrackGlow.value = c.crackGlow;
    u.uFade.value = fade;
    u.uGlobalGlow.value = g.glow;
    u.uShaderIntensity.value = g.shaderIntensity;

    // The hull rides the same beats.
    _refract.strength = c.refractStrength * fade;
    _refract.power = c.refractPower;
    _refract.opacity = c.refractOpacity;
    _refract.ripple = c.refractRipple;
    _refract.rippleScale = c.refractRippleScale;
    _refract.rippleSpeed = c.refractRippleSpeed;
    _refract.depthReject = c.refractDepthReject;
    _refract.depthFade = c.refractDepthFade;
    _refract.seed = this.seed;
    this.hull.update(_refract);
  }

  /** The seal on the floor. `grow`: the front spreading out; `inscribe`: how much of the script
   * has been inked; `fade`: the whole seal. */
  private syncSeal(grow: number, inscribe: number, fade: number): void {
    const c = settings.chronofracture;
    const g = settings.global;

    this.zoneCentre(_centre);
    _ground.centre = _centre;
    _ground.yaw = Math.atan2(this.direction.x, this.direction.z);
    _ground.height = c.sealHeight;
    _ground.radius = Math.max(0.1, c.zoneRadius * c.sealScale);

    _ground.grow = grow;
    _ground.recede = 0;
    _ground.inscribe = inscribe;
    // The innermost ring is already alight while the outer one is still being written.
    _ground.ignite = saturate(inscribe * 1.35 - 0.35);
    _ground.fade = fade;
    _ground.seed = this.seed;

    _ground.edge = c.sealEdge;
    _ground.ragged = c.sealRagged;
    _ground.raggedScale = c.sealRaggedScale;
    _ground.warp = c.sealWarp;

    _ground.relief = c.sealRelief;
    _ground.normalStep = c.sealNormalStep;
    _ground.ambient = c.sealAmbient;
    _ground.wrap = c.sealWrap;
    _ground.specular = c.sealSpecular;
    _ground.gloss = c.sealGloss;
    _ground.parallax = c.sealParallax;

    _ground.cell = c.sealCell;
    _ground.detail = c.sealDetail;
    _ground.thickness = c.sealThickness;
    _ground.depth = c.sealDepth;

    _ground.rings = Math.round(c.sealRings);
    _ground.ringInner = c.sealRingInner;
    _ground.glyphSize = c.sealGlyphSize;
    _ground.glyphStroke = c.sealGlyphStroke;
    _ground.glyphGap = c.sealGlyphGap;
    _ground.spin = c.sealSpin;
    _ground.spinFalloff = c.sealSpinFalloff;
    _ground.rule = c.sealRule;

    _ground.additive = false;
    _ground.emissive = c.sealEmissive;
    _ground.opacity = c.sealOpacity;
    _ground.depthFade = c.sealDepthFade;
    _ground.colorBase = c.colorSealBase;
    _ground.colorEdge = c.colorSealEdge;
    _ground.colorGlow = c.colorSealGlow;
    _ground.colorDeep = c.colorSealDeep;

    _ground.noiseStrength = g.noiseStrength;
    _ground.noiseFrequency = g.noiseFrequency;
    _ground.noiseSpeed = g.noiseSpeed;
    _ground.opacityScale = g.opacity;

    this.seal.update(_ground);
  }

  /** The fragments' colours and shading. */
  private syncShatterLook(): void {
    const c = settings.chronofracture;
    const g = settings.global;

    (_look.colorA as THREE.Color).copy(getColor(c.colorShardA));
    (_look.colorB as THREE.Color).copy(getColor(c.colorShardB));
    (_look.colorEdge as THREE.Color).copy(getColor(c.colorShardEdge));
    (_look.colorScene as THREE.Color).copy(getColor(c.colorShardScene));
    _look.opacity = c.shardOpacity * g.opacity;
    _look.glow = c.shardGlow * g.glow;
    _look.rim = c.shardRim * g.fresnel;
    _look.rimPower = c.shardRimPower;
    _look.shade = c.shardShade;
    _look.ambient = c.shardAmbient;
    _look.fadeStart = c.shardFadeStart;
    _look.soft = c.shardSoft;
    _look.sceneMix = c.shardSceneMix;
    _look.refract = c.shardRefract;
    _look.saturation = c.shardSaturation;
    this.shatter.sync(_look);
  }

  /** The fragments' flight. A line laid across the circle rather than a zone, because a burst
   * can only be aimed with `along` and `lateral`, and a pane that broke on the left has to
   * leave its glass on the left. */
  private syncShatterFlight(): void {
    const c = settings.chronofracture;
    const g = settings.global;
    const reach = Math.max(0.01, Math.max(c.paneInner, c.paneReach));
    const half = c.zoneRadius * reach;

    this.zoneCentre(_centre);
    _shatter.layout = ShatterLayout.LINE;
    _shatter.origin = _shatterOrigin.copy(_centre).addScaledVector(this.direction, -half);
    _shatter.direction = this.direction;
    _shatter.side = this.side;
    _shatter.length = half * 2;
    _shatter.width = half;
    _shatter.centre = null;
    _shatter.radius = half;

    _shatter.spawnHeight = c.paneHeight;
    _shatter.spawnRadius = c.shardScatter;

    _shatter.speed = c.shardSpeed;
    _shatter.speedJitter = c.shardSpeedJitter;
    _shatter.spread = c.shardSpread;
    _shatter.upBias = c.shardUp;
    _shatter.inherit = null;
    _shatter.inheritScale = 1;

    _shatter.gravity = c.shardGravity;
    _shatter.drag = c.shardDrag;

    _shatter.size = c.shardSize;
    _shatter.sizeJitter = c.shardSizeJitter;
    _shatter.shrink = c.shardShrink;
    _shatter.shrinkPower = c.shardShrinkPower;
    _shatter.spin = c.shardSpin;
    _shatter.spinJitter = c.shardSpinJitter;

    _shatter.lifetime = c.shardLifetime;
    _shatter.floor = c.shardFloor;
    _shatter.floorSpin = c.shardFloorSpin;
    _shatter.randomness = g.randomness;

    this.shatter.update(this.age, _shatter);
  }

  /** A random point inside the band the panes hang in. */
  private bandPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.chronofracture;
    const bearing = rand() * TAU;
    const radius = c.zoneRadius * lerp(c.paneInner, c.paneReach, Math.sqrt(rand()));
    this.zoneCentre(out);
    out.addScaledVector(this.direction, Math.cos(bearing) * radius);
    out.addScaledVector(this.side, Math.sin(bearing) * radius);
    out.y = c.paneHeight + (rand() * 2 - 1) * c.paneRise;
    return out;
  }

  /** Motes and glints. `scale`: hard down during the hold, because dust that is visibly
   * streaming is dust that has not stopped. */
  private airFx(dt: number, scale: number): void {
    const c = settings.chronofracture;
    const g = settings.global;
    const time = frame.uTime.value;

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      this.bandPoint(_pos);
      _emit.position = _pos;
      _emit.radius = c.zoneRadius * 0.12;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.9;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(moteCount, _emit);
    }

    const glintCount = Math.round(this.glintEmitter.tick(dt, c.glintRate * scale) * g.particleCount);
    if (glintCount > 0) {
      this.bandPoint(_pos);
      _emit.position = _pos;
      _emit.radius = c.paneWidth * 0.6;
      _emit.direction = _dir.set(0, -1, 0);
      _emit.speed = c.glintSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.18;
      _emit.sizeVariance = 0.7;
      _emit.life = c.glintLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.glints.emit(glintCount, _emit);
    }
  }

  /** The particles' gradients and scales, every frame. */
  private syncParticles(): void {
    const c = settings.chronofracture;
    const g = settings.global;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteDrift, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = 0.85 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.glints.setGradient(getColor(c.colorGlintA), getColor(c.colorGlintB), getColor(c.colorGlintC), getColor(c.colorGlintD));
    this.glints.uniforms.uGravity.value.set(0, c.glintGravity, 0);
    this.glints.uniforms.uSizeScale.value = c.glintSize * g.particleSize * 7;
    this.glints.uniforms.uLifeScale.value = c.glintLifetime * 0.5 * g.particleLifetime;
    this.glints.uniforms.uSpeedScale.value = g.particleSpeed;
    this.glints.uniforms.uOpacity.value = g.opacity;
    this.glints.uniforms.uGlow.value = 1.1 * g.glow;
    this.glints.uniforms.uStretch.value = c.glintStretch;

    this.chips.setGradient(getColor(c.colorChipA), getColor(c.colorChipB), getColor(c.colorChipC), getColor(c.colorChipD));
    this.chips.uniforms.uGravity.value.set(0, c.chipGravity, 0);
    this.chips.uniforms.uSizeScale.value = c.chipSize * g.particleSize * 7;
    this.chips.uniforms.uLifeScale.value = c.chipLifetime * 0.5 * g.particleLifetime;
    this.chips.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chips.uniforms.uOpacity.value = g.opacity;
  }

  onTravel(_dt: number): void {
    const c = settings.chronofracture;

    this.syncParticles();
    // The seal is inked ahead of the panes: by the time the front lands, the script is already
    // most of the way round.
    this.syncSeal(this.u, saturate(this.u * 0.8), 1);
    this.syncPaneLook(0, 1);
    this.syncShatterLook();
    this.syncShatterFlight();
    this.liveCount = this.placePanes(-1);

    // The light rides the front out and then sits in the middle of the band.
    this.position.y = lerp(0.2, c.paneHeight, saturate(this.u));
  }

  /** Nothing one-shot: the impact is the assembly. */
  onImpact(): void {
    this.ctx.shake.add(settings.chronofracture.breakShake * 0.25 * settings.global.cameraShake);
  }

  onFade(dt: number, t: number): void {
    const c = settings.chronofracture;

    this.syncParticles();
    this.syncShatterLook();

    if (t <= 1) {
      // Assembly, then the hold.
      const age = this.impactTime;
      const span = this.assembleSpan;
      const remaining = Math.max(0, this.impactDuration - age);
      const assembling = age < span;

      // The one moving thing in the hold, and it lasts `crackLead` seconds.
      const crack = c.crackLead > 1e-4 ? saturate(1 - remaining / c.crackLead) : 0;

      this.syncPaneLook(crack, 1);
      this.syncSeal(1, saturate(0.8 + (age / Math.max(span, 1e-3)) * 0.2), 1);
      this.liveCount = this.placePanes(age);
      this.syncShatterFlight();

      if (!assembling && this.lockedAt < 0) {
        this.lockedAt = this.age;
        this.ctx.flash.trigger(getColor(c.colorFreezeFlash), c.freezeFlash * settings.global.explosionIntensity);
      }

      // Emission collapses to almost nothing once the panes are still.
      this.airFx(dt, assembling ? 1 : 0.12);

      this.zoneCentre(this.position);
      this.position.y = c.paneHeight;
      return;
    }

    // The break, and the fall.
    if (this.shatterAt < 0) this.shatterPanes();

    const fall = saturate(t - 1);
    this.syncPaneLook(1, 0);
    this.liveCount = this.placePanes(-1);
    this.syncSeal(1, 1, 1 - fall * fall);
    this.syncShatterFlight();
    this.airFx(dt, 0.25 * (1 - fall));

    this.zoneCentre(this.position);
    this.position.y = c.paneHeight * (1 - fall * 0.7);
  }

  /** All at once: every pane throws its glass from its own footprint on the same frame, because
   * a staggered break is a collapse and this is a failure. */
  private shatterPanes(): void {
    const c = settings.chronofracture;
    const g = settings.global;
    const time = frame.uTime.value;

    this.shatterAt = this.age;

    // The fragments, pane by pane.
    const count = clamp(Math.round(c.paneCount), 0, MAX_PANES);
    const per = Math.max(0, Math.round(c.shardsPerPane));
    const reach = Math.max(0.01, Math.max(c.paneInner, c.paneReach));
    for (let i = 0; i < count; i++) {
      const pane = this.dice[i];
      const bearing = pane.angle * TAU;
      const fraction = lerp(c.paneInner, c.paneReach, pane.radial) / reach;
      // The circle is mapped onto 0..1 along the line, its centre at 0.5.
      this.shatter.burst(this.age, per, 0.5 + 0.5 * Math.cos(bearing) * fraction, Math.sin(bearing) * fraction);
    }

    // The shell of released time.
    this.zoneCentre(_pos);
    _pos.y = c.paneHeight;
    this.ctx.bursts.spawn(BurstMode.FROST, _pos, {
      radius: c.breakBurst * 0.25,
      endRadius: c.breakBurst * g.explosionIntensity,
      life: 0.6,
      intensity: c.breakBurstIntensity,
      opacity: 0.85,
      fresnel: 1.7,
      displace: 0.4,
      squash: 0.9,
      colorA: getColor(c.colorBreakA),
      colorB: getColor(c.colorBreakB),
      colorC: getColor(c.colorBreakC),
    });

    // Glitter and heavy debris.
    _emit.position = _pos;
    _emit.radius = c.zoneRadius * 0.85;
    _emit.direction = _dir.set(0, -0.35, 0).normalize();
    _emit.speed = c.glintSpeed * 2.4;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.24;
    _emit.sizeVariance = 0.8;
    _emit.life = c.glintLifetime * 1.6;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.glints.emit(Math.round(c.glintBurst * g.particleCount), _emit);

    _emit.speed = c.chipSpeed;
    _emit.size = 0.16;
    _emit.life = c.chipLifetime;
    _emit.spin = 9;
    this.chips.emit(Math.round(c.chipBurst * g.particleCount), _emit);

    // The room notices.
    this.ctx.shake.add(c.breakShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorBreakFlash), c.breakFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * c.lightBreak * 0.1 * g.explosionIntensity;
  }

  onDestroy(): void {
    this.shatter.clear();
    this.liveCount = 0;
    this.paneGeometry.setDrawRange(0, 0);
    this.panes.mesh.visible = false;
    this.hullGeometry.setDrawRange(0, 0);
    this.hull.visible = false;
    this.panes.u.uFade.value = 0;
  }

  dispose(): void {
    this.paneGeometry.dispose();
    this.hullGeometry.dispose();
    this.hull.dispose();
    this.shatter.dispose();
    this.seal.dispose();
    super.dispose();
  }
}
