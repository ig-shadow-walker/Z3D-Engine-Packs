// Bloomburst: the meadow that is forced open and then thrown away (the reference's
// BloomburstAbility.js). A growth front runs out across the floor to the target circle; stalks push
// up out of the footprint each carrying a closed bud, and the buds unfurl in a wave from the middle
// of the circle out to its rim. The field stands open, breathing pollen; then every petal lets go
// on the same frame, tumbling outward, the pollen swells into a volume that drifts and settles,
// and the bare stalks fold back into the floor.
//
// The unfurl is in the flowers' shader (materials/petal), clocked off the growth field's birth
// flash, whose fade the spell sets to the rise plus the unfurl.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { petalMaterial, syncPetal } from "../../materials/petal";
import { Easing, hash11, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { GrowthEmerge, GrowthField, GrowthLayout, growthParams } from "../../vfx/growth_field";
import { HullShape, Medium, VolumeHull } from "../../vfx/volume_hull";

const TAU = Math.PI * 2;

/** The most flowers a cast. */
const MAX_FLOWERS = 96;
/** Distinct flower silhouettes (they differ in petal count and in whether the ring of blades is
 * turned half a slot). */
const VARIANTS = 3;

/** The pose baked into the vertex buffer: the closed bud. The shader rewrites every corner from
 * live uniforms; these only give the mesh a shape of its own. */
const NOMINAL = {
  stemTop: 0.44,
  stemRadius: 0.05,
  heartRadius: 0.09,
  width: 0.3,
  widthBias: 0.78,
  taper: 0.7,
  budMidOut: 0.02,
  budMidUp: 0.34,
  budTipOut: 0.05,
  budTipUp: 0.7,
};

interface FlowerShape {
  petals: number;
  segments: number;
  sides: number;
}

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _hand = new THREE.Vector3();

/**
 * One flower on a growth field's unit shape: a tapered stalk prism with a cap, and a ring of
 * blades hinged on the cap's rim. A blade is three columns wide (the middle one is the midrib the
 * crease folds about). A corner's own numbers (`extra`): (along, across, bearing, dice); a stalk
 * corner's dice is -1 and its `across` the radial scale (0 at the cap's centre).
 */
function createFlowerGeometry(variant: number, shape: FlowerShape): THREE.BufferGeometry {
  const blades = Math.max(3, Math.min(14, Math.round(shape.petals) + (variant === 1 ? 1 : variant === 2 ? -1 : 0)));
  const segments = Math.max(2, Math.min(24, Math.round(shape.segments)));
  const sides = Math.max(3, Math.min(16, Math.round(shape.sides)));

  const stalkVerts = sides * 2 + 1;
  const total = stalkVerts + blades * (segments + 1) * 3;
  const triangles = sides * 3 + blades * segments * 4;

  const position = new Float32Array(total * 3);
  const extra = new Float32Array(total * 4);
  const index = new Uint16Array(triangles * 3);

  let v = 0;
  let t = 0;

  // The stalk: two rings and a cap fan.
  for (let ring = 0; ring < 2; ring++) {
    const along = ring;
    const r = NOMINAL.stemRadius + (NOMINAL.heartRadius - NOMINAL.stemRadius) * along;
    for (let s = 0; s < sides; s++) {
      const bearing = (s / sides) * TAU;
      position[v * 3] = Math.cos(bearing) * r;
      position[v * 3 + 1] = NOMINAL.stemTop * along;
      position[v * 3 + 2] = Math.sin(bearing) * r;
      extra[v * 4] = along;
      extra[v * 4 + 1] = 1;
      extra[v * 4 + 2] = bearing;
      extra[v * 4 + 3] = -1;
      v++;
    }
  }
  const capCentre = v;
  position[v * 3 + 1] = NOMINAL.stemTop;
  extra[v * 4] = 1;
  extra[v * 4 + 1] = 0;
  extra[v * 4 + 2] = 0;
  extra[v * 4 + 3] = -1;
  v++;

  for (let s = 0; s < sides; s++) {
    const n0 = s;
    const n1 = (s + 1) % sides;
    const n2 = sides + s;
    const n3 = sides + ((s + 1) % sides);
    index[t++] = n0;
    index[t++] = n2;
    index[t++] = n3;
    index[t++] = n0;
    index[t++] = n3;
    index[t++] = n1;
    index[t++] = n2;
    index[t++] = capCentre;
    index[t++] = n3;
  }

  // The ring of blades.
  for (let k = 0; k < blades; k++) {
    // Variant 2 is turned half a slot, so two flowers side by side don't show their petals on the
    // same bearings.
    const bearing = ((k + (variant === 2 ? 0.5 : 0)) / blades) * TAU;
    // A dice roll a blade, fixed by the geometry.
    const dice = hash11(k * 12.9898 + variant * 7.13 + blades * 3.77);
    const base = v;

    for (let j = 0; j <= segments; j++) {
      const along = j / segments;
      const ms = 1 - along;
      const cx = ms * ms * NOMINAL.heartRadius + 2 * ms * along * NOMINAL.budMidOut + along * along * NOMINAL.budTipOut;
      const cy = 2 * ms * along * NOMINAL.budMidUp + along * along * NOMINAL.budTipUp;
      const halfWidth = NOMINAL.width * Math.pow(Math.max(Math.sin(Math.PI * Math.pow(along, NOMINAL.widthBias)), 0), NOMINAL.taper);

      for (let i = 0; i < 3; i++) {
        const across = i - 1;
        position[v * 3] = Math.cos(bearing) * cx - Math.sin(bearing) * (across * halfWidth);
        position[v * 3 + 1] = NOMINAL.stemTop + cy;
        position[v * 3 + 2] = Math.sin(bearing) * cx + Math.cos(bearing) * (across * halfWidth);
        extra[v * 4] = along;
        extra[v * 4 + 1] = across;
        extra[v * 4 + 2] = bearing;
        extra[v * 4 + 3] = dice;
        v++;
      }
    }

    for (let j = 0; j < segments; j++) {
      for (let i = 0; i < 2; i++) {
        const n0 = base + j * 3 + i;
        const n1 = n0 + 1;
        const n2 = n0 + 3;
        const n3 = n2 + 1;
        index[t++] = n0;
        index[t++] = n2;
        index[t++] = n1;
        index[t++] = n1;
        index[t++] = n2;
        index[t++] = n3;
      }
    }
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(position, 3));
  geometry.setAttribute("extra", new THREE.BufferAttribute(extra, 4));
  geometry.setIndex(new THREE.BufferAttribute(index, 1));
  geometry.computeVertexNormals();
  return geometry;
}

export default class Bloomburst extends Ability {
  private field!: GrowthField;
  private pollen!: VolumeHull;
  private growth!: ReturnType<typeof growthParams> & { centre: THREE.Vector3 };
  private flowerShape!: FlowerShape;
  private pollenMotes!: ParticleSystem;
  private confetti!: ParticleSystem;
  private haze!: ParticleSystem;
  private pollenEmitter!: RateEmitter;
  private hazeEmitter!: RateEmitter;
  /** Re-rolled each cast so no two meadows draw the same ring. */
  private seed = 0;
  /** Seconds since the field took hold: drives the opening wave, nothing else. */
  private bloomTime = 0;
  /** The release is one event across the field. */
  private released = false;

  createShaders(): void {
    const c = settings.bloomburst;

    this.growth = { ...growthParams(), centre: new THREE.Vector3() };
    this.growth.layout = GrowthLayout.ZONE;
    this.growth.emerge = GrowthEmerge.PUSH;
    // The three numbers that can't be a uniform, so they rebuild the mesh.
    this.flowerShape = { petals: c.petals, segments: c.petalSegments, sides: c.stalkSides };

    this.field = new GrowthField(this.group, {
      geometry: createFlowerGeometry,
      material: petalMaterial(),
      shape: this.flowerShape,
      variants: VARIANTS,
      capacity: MAX_FLOWERS,
      renderOrder: 2,
      // The shadow pass draws the closed bud, not the shader's pose: no cast, receive only.
      castShadow: false,
      receiveShadow: true,
    });
    this.field.onBreach = (index, position, radius) => this.breachFx(index, position, radius);

    // The pollen: a spore cylinder standing over the circle.
    this.pollen = new VolumeHull({ hull: HullShape.CYLINDER, medium: Medium.SPORE, prefix: "pollen", maxSteps: 40, renderOrder: 12 });
    this.group.add(this.pollen.mesh);

    this.seed = 0;
    this.bloomTime = 0;
    this.released = false;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Pollen motes: slow, additive, curl-driven; they hang rather than fly.
    this.pollenMotes = particles.get("bloomburst.pollen", { capacity: 2600, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.45 });
    this.pollenMotes.uniforms.uDrag.value = 1.9;
    this.pollenMotes.uniforms.uEndSize.value = 0.5;
    this.pollenMotes.uniforms.uSizeIn.value = 0.1;
    this.pollenMotes.uniforms.uFadeIn.value = 0.12;
    this.pollenMotes.uniforms.uFadeOut.value = 0.45;

    // Torn petal fragments: lit, not additive.
    this.confetti = particles.get("bloomburst.confetti", { capacity: 1600, shape: ParticleShape.LEAF, additive: false, lit: true, softFade: 0.3 });
    this.confetti.uniforms.uDrag.value = 1.15;
    this.confetti.uniforms.uEndSize.value = 0.9;
    this.confetti.uniforms.uFadeIn.value = 0.05;
    this.confetti.uniforms.uFadeOut.value = 0.55;

    // A low green haze off the ground the field grows out of.
    this.haze = particles.get("bloomburst.haze", { capacity: 1400, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.haze.uniforms.uDrag.value = 2.2;
    this.haze.uniforms.uEndSize.value = 2.6;
    this.haze.uniforms.uSizeIn.value = 0.14;
    this.haze.uniforms.uFadeIn.value = 0.2;
    this.haze.uniforms.uFadeOut.value = 0.32;

    this.pollenEmitter = new RateEmitter();
    this.hazeEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.field.count;
  }

  /** Grow, open on the wave, then stand. */
  get impactDuration(): number {
    const c = settings.bloomburst;
    return Math.max(0.2, (c.riseTime + c.waveTime + c.unfurlTime + c.holdTime) * settings.global.lifetime);
  }

  /** The petals let go, then the stalks fold back in behind them. */
  get fadeDuration(): number {
    const c = settings.bloomburst;
    return Math.max(0.2, c.releaseTime + c.witherTime);
  }

  /** The live footprint, metres. */
  get radius(): number {
    return Math.max(0.05, settings.bloomburst.zoneRadius);
  }

  /** The middle of the circle: the far end of the aimed line. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** Where the cast leaves the caster. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.bloomburst;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** 0..1: how far the opening wave has crossed the circle. */
  private waveFront(): number {
    const c = settings.bloomburst;
    return Easing.outCubic(saturate(this.bloomTime / Math.max(0.02, c.waveTime)));
  }

  /** 0..1: how far the petals have let go (only in the fade). */
  private releaseAmount(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    const c = settings.bloomburst;
    return Easing.outCubic(saturate(this.fadeTime / Math.max(0.02, c.releaseTime)));
  }

  /** 0..1: how far the bare stalks have folded back into the floor. */
  private witherAmount(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    const c = settings.bloomburst;
    return saturate((this.fadeTime - c.releaseTime) / Math.max(0.05, c.witherTime));
  }

  /** The growth params from the live settings, every call. */
  private fillGrowth(): void {
    const c = settings.bloomburst;
    const g = settings.global;
    const p = this.growth;
    const R = this.radius;

    this.centrePoint(p.centre);
    p.origin = this.origin;
    p.direction = this.direction;
    p.side = this.side;
    p.length = this.length;

    p.radius = R;
    p.innerRadius = R * saturate(c.innerFrac);
    p.radialCurve = c.radialCurve;
    p.radialJitter = c.radialJitter;
    p.angleJitter = c.angleJitter;

    p.heightNear = c.heightNear;
    p.height = c.height;
    p.heightCurve = c.heightCurve;
    p.heightJitter = c.heightJitter;
    p.radiusNear = c.stalkRadius;
    p.radius2 = c.stalkRadiusTop;
    p.radiusCurve = c.radiusCurve;
    p.radiusJitter = c.radiusJitter;

    p.lean = c.lean;
    p.leanJitter = c.leanJitter;
    p.leanRamp = c.leanRamp;
    p.leanOutward = c.leanOutward;
    p.leanForward = c.leanForward;
    p.tilt = c.tilt;
    p.twist = c.twist;

    p.riseTime = c.riseTime;
    p.riseOvershoot = c.riseOvershoot;
    p.settle = c.settle;
    p.springRate = c.springRate;
    p.emergeSink = c.emergeSink;
    p.birthScale = c.birthScale;
    p.breachAt = c.breachAt;
    p.sinkDepth = c.sinkDepth;
    // The birth flash is the unfurl clock: it spans the rise as well as the opening.
    p.birthFade = Math.max(0.02, c.riseTime + c.unfurlTime);

    p.randomness = g.randomness;
  }

  onSpawn(): void {
    const c = settings.bloomburst;

    this.pollenEmitter.reset();
    this.hazeEmitter.reset();
    this.bloomTime = 0;
    this.released = false;
    this.seed = rand() * 100;

    this.field.plant(Math.min(MAX_FLOWERS, Math.round(c.flowers)), c.coreShare);
    this.pollen.setFade(0);

    this.sync(0, 0);
    this.muzzleFx();
  }

  /** The live settings into the flowers, the pollen volume and the particles, and every flower
   * re-placed. */
  private sync(release: number, wither: number): void {
    const c = settings.bloomburst;
    const g = settings.global;

    // The flowers.
    this.flowerShape.petals = c.petals;
    this.flowerShape.segments = c.petalSegments;
    this.flowerShape.sides = c.stalkSides;
    this.field.syncGeometry(this.flowerShape);

    syncPetal(this.field.u, release);
    this.fillGrowth();
    this.field.update(this.age, this.growth, wither);

    // The pollen volume: the circle's footprint, swelling as the petals are given up; its base
    // sinks as it settles.
    const R = this.radius * c.pollenRadius * (1 + (c.pollenSwell - 1) * release);
    const lift = Math.max(0.05, c.pollenLift * (1 - c.pollenSettle * wither));
    const idle = saturate(c.pollenHaze);
    const fade = Math.max(idle * (1 - wither), release * (1 - wither));

    this.centrePoint(_pos);
    _pos.y = c.pollenBase * (1 - c.pollenSettle * wither);
    this.pollen.place(_pos, this.direction).setSize(R, lift, R).setFade(fade).sync(c, g);

    // The three particle systems.
    this.pollenMotes.setGradient(getColor(c.colorPollenA), getColor(c.colorPollenB), getColor(c.colorPollenC), getColor(c.colorPollenD));
    this.pollenMotes.uniforms.uGravity.value.set(0, c.pollenDrift, 0);
    this.pollenMotes.uniforms.uSizeScale.value = c.pollenSize * g.particleSize * 7;
    this.pollenMotes.uniforms.uLifeScale.value = c.pollenLifetime * 0.5 * g.particleLifetime;
    this.pollenMotes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.pollenMotes.uniforms.uOpacity.value = g.opacity;
    this.pollenMotes.uniforms.uGlow.value = c.pollenGlow * g.glow;
    this.pollenMotes.uniforms.uTurbulence.value = c.pollenTurbulence * g.turbulence;

    this.confetti.setGradient(getColor(c.colorConfettiA), getColor(c.colorConfettiB), getColor(c.colorConfettiC), getColor(c.colorConfettiD));
    this.confetti.uniforms.uGravity.value.set(0, c.confettiGravity, 0);
    this.confetti.uniforms.uSizeScale.value = c.confettiSize * g.particleSize * 7;
    this.confetti.uniforms.uLifeScale.value = c.confettiLifetime * 0.5 * g.particleLifetime;
    this.confetti.uniforms.uSpeedScale.value = g.particleSpeed;
    this.confetti.uniforms.uOpacity.value = g.opacity;

    this.haze.setGradient(getColor(c.colorHazeA), getColor(c.colorHazeB), getColor(c.colorHazeC), getColor(c.colorHazeD));
    this.haze.uniforms.uGravity.value.set(0, c.hazeRise, 0);
    this.haze.uniforms.uSizeScale.value = c.hazeSize * g.particleSize;
    this.haze.uniforms.uLifeScale.value = c.hazeLifetime * 0.5 * g.particleLifetime;
    this.haze.uniforms.uSpeedScale.value = c.hazeSpeed * g.particleSpeed;
    this.haze.uniforms.uOpacity.value = c.hazeOpacity * g.opacity;
    this.haze.uniforms.uTurbulence.value = 0.4 * g.turbulence;
  }

  /** The puff of spores at the caster's hand as the growth front leaves it. */
  private muzzleFx(): void {
    const c = settings.bloomburst;
    const g = settings.global;

    this.handPoint(_hand);

    this.ctx.bursts.spawn(BurstMode.EARTH, _hand, {
      radius: c.muzzleSize * 0.25,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.45,
      intensity: c.muzzleIntensity,
      opacity: 0.6,
      fresnel: 1.3,
      displace: 0.55,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    _emit.position = _hand;
    _emit.radius = 0.16;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.6).setY(0.5).normalize();
    _emit.speed = c.pollenSpeed * 3;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.09;
    _emit.sizeVariance = 0.7;
    _emit.life = c.pollenLifetime * 0.6;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.pollenMotes.emit(Math.round(28 * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  /** Haze laid under the growth front while it races out. */
  private frontFx(dt: number): void {
    const c = settings.bloomburst;
    const g = settings.global;

    const hazeCount = Math.round(this.hazeEmitter.tick(dt, c.hazeRate * 0.55) * g.particleCount);
    if (hazeCount > 0) {
      _emit.position = _pos.copy(this.position).setY(0.1);
      _emit.radius = 0.55;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.hazeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.7;
      _emit.sizeVariance = 0.5;
      _emit.life = c.hazeLifetime * 0.8;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.4;
      _emit.tint = null;
      _emit.time = frame.uTime.value;
      this.haze.emit(hazeCount, _emit);
    }
  }

  /** A puff of spores, and for some stalks a mat of moss, where a stalk breaks the surface. */
  private breachFx(index: number, position: THREE.Vector3, radius: number): void {
    const c = settings.bloomburst;
    const g = settings.global;

    _emit.position = _pos.copy(position).setY(0.05);
    _emit.radius = radius * 0.8;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.hazeSpeed * 1.4;
    _emit.speedVariance = 0.7;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.45;
    _emit.sizeVariance = 0.5;
    _emit.life = c.hazeLifetime * 0.6;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0.5;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.haze.emit(Math.round(2 * g.particleCount), _emit);

    // Only some stalks get a mat: the ground is patchy under a meadow grown in half a second.
    if (hash11(index * 3.7 + this.seed) < 0.45) {
      this.ctx.decals.spawn(DecalType.FOAM, position, {
        radius: c.mossRadius * randRange(0.6, 1.25),
        life: c.mossLife,
        intensity: c.mossIntensity,
        colorA: getColor(c.colorMoss),
        colorB: getColor(c.colorMossEdge),
      });
    }
  }

  /** Pollen off the open hearts (at a flower that is actually there), and haze off the ground
   * between them. `scale` thins it as the field dies. */
  private fieldFx(dt: number, scale: number): void {
    const c = settings.bloomburst;
    const g = settings.global;
    const time = frame.uTime.value;
    const count = this.field.count;
    if (count <= 0) return;

    const pollenCount = Math.round(this.pollenEmitter.tick(dt, c.pollenRate * scale) * g.particleCount);
    if (pollenCount > 0) {
      const index = Math.min(count - 1, (rand() * count) | 0);
      const open = this.field.emergenceOf(index, this.age, this.growth);
      if (open > 0.2) {
        this.field.positionOf(index, this.growth, _pos);
        _pos.y += this.field.heightOf(index, this.growth) * c.stemFrac;
        _emit.position = _pos;
        _emit.radius = this.field.radiusOf(index, this.growth) * c.petalWidth * 2;
        _emit.direction = _dir.set(0, 1, 0);
        _emit.speed = c.pollenSpeed;
        _emit.speedVariance = 0.85;
        _emit.spread = 1.0;
        _emit.inherit = null;
        _emit.anchor = null;
        _emit.size = 0.07;
        _emit.sizeVariance = 0.7;
        _emit.life = c.pollenLifetime;
        _emit.lifeVariance = 0.5;
        _emit.spin = 0;
        _emit.tint = null;
        _emit.time = time;
        this.pollenMotes.emit(pollenCount, _emit);
      }
    }

    const hazeCount = Math.round(this.hazeEmitter.tick(dt, c.hazeRate * scale) * g.particleCount);
    if (hazeCount > 0) {
      const bearing = rand() * TAU;
      const r = this.radius * Math.sqrt(rand());
      this.centrePoint(_centre);
      _pos.set(_centre.x + Math.cos(bearing) * r, 0.12, _centre.z + Math.sin(bearing) * r);
      _emit.position = _pos;
      _emit.radius = this.radius * 0.15;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.hazeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.95;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.8;
      _emit.sizeVariance = 0.5;
      _emit.life = c.hazeLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.35;
      _emit.tint = null;
      _emit.time = time;
      this.haze.emit(hazeCount, _emit);
    }
  }

  /** The one-shot when every petal in the circle lets go at once. */
  private releaseFx(): void {
    const c = settings.bloomburst;
    const g = settings.global;
    const time = frame.uTime.value;
    const R = this.radius;

    this.centrePoint(_centre);
    _pos.copy(_centre).setY(c.heightNear * 0.5);

    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.burstSize * 0.3,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.9,
      intensity: c.burstIntensity,
      opacity: 0.45,
      fresnel: 1.5,
      displace: 0.5,
      squash: 0.55,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The pollen the field was holding, all of it at once.
    _emit.position = _pos;
    _emit.radius = R * 0.85;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.pollenSpeed * 2.4;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.08;
    _emit.sizeVariance = 0.8;
    _emit.life = c.pollenLifetime * 1.4;
    _emit.lifeVariance = 0.55;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.pollenMotes.emit(Math.round(c.burstPollen * g.particleCount), _emit);

    // And the petals themselves.
    _emit.radius = R * 0.9;
    _emit.direction = _dir.set(0, 0.55, 0).normalize();
    _emit.speed = c.confettiSpeed;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.size = 0.12;
    _emit.sizeVariance = 0.7;
    _emit.life = c.confettiLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = c.confettiSpin;
    this.confetti.emit(Math.round(c.burstConfetti * g.particleCount), _emit);

    this.ctx.decals.spawn(DecalType.DUSTRING, _centre, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.9,
      width: 0.06,
      intensity: 0.7,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.2 * g.explosionIntensity;
  }

  onTravel(dt: number): void {
    this.sync(0, 0);

    // The light rides the front, just off the floor.
    this.position.y = 0.3;

    this.frontFx(dt);
    this.ctx.shake.rumble(settings.bloomburst.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.bloomburst;
    const g = settings.global;

    this.bloomTime = 0;
    this.centrePoint(_centre);

    // The mat of moss the whole field is seated on.
    this.ctx.decals.spawn(DecalType.FOAM, _centre, {
      radius: this.radius * c.mossSpread,
      life: c.mossLife * 1.5,
      intensity: c.mossIntensity * 0.8,
      colorA: getColor(c.colorMoss),
      colorB: getColor(c.colorMossEdge),
    });

    // And the ring pushed out as it takes hold.
    this.ctx.decals.spawn(DecalType.DUSTRING, _centre, {
      radius: c.shockRadius * 0.8 * g.explosionIntensity,
      life: 0.8,
      width: 0.05,
      intensity: 0.6,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    this.ctx.shake.add(c.impactShake * 0.5 * g.explosionIntensity * g.cameraShake);
    this.lightBoost = c.lightIntensity * 0.7 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.bloomburst;

    if (t <= 1) this.bloomTime += dt;

    // The wave fills from the middle out; inverted, the core group is held until the front has
    // reached the middle.
    const invert = !!c.waveInvert;
    const front = t <= 1 ? this.waveFront() : 1;
    this.field.triggerRadial(this.age, front, c.waveStagger, invert, !invert || front >= 0.999);

    const release = this.releaseAmount();
    const wither = this.witherAmount();

    if (!this.released && release > 0) {
      this.released = true;
      this.releaseFx();
    }

    this.sync(release, wither);

    // The light climbs into the field and stays there.
    this.centrePoint(this.position);
    this.position.y = c.heightNear * saturate(c.lightHeight) * (1 - wither);

    this.fieldFx(dt, t <= 1 ? 1 : (1 - release) * 0.5);
  }

  onDestroy(): void {
    this.field.clear();
    this.pollen.setFade(0);
    syncPetal(this.field.u, 0);
    this.released = false;
    this.bloomTime = 0;
  }

  dispose(): void {
    this.field.dispose();
    this.pollen.dispose();
    super.dispose();
  }
}
