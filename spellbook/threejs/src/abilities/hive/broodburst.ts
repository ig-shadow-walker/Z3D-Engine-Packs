// Broodburst: a clutch that swells, splits, and lets something out.
//
// Four beats: the clutch is carried out along the aimed line to the circle, trailing spore haze;
// eggs accrete in place on a wave that runs from the middle of the circle outward, each one
// inflating until the thing inside shows through the shell and the seam gives; as each egg
// splits it lets its crawlers out, which pin to the floor, mill about the husks and close into a
// ring that keeps widening; and in the fade the husks sink, the ring lets go and the crawlers
// wink out in the order they arrived.
//
// Every egg has its own timer, and the timer is the shell: the growth field's birth value runs
// 1 to 0 over the sum of the rise and the swell, and the egg material puts every beat of the
// hatch on thresholds of that one number. The eggs are laid on a radial wave with a random
// stagger each, so the middle is hatching while the rim is still swelling.
//
// The crawlers follow the floor: the colony's `cling` overwrites an agent's height at the very
// end, so the lattice, the lag and the banking all still work but the swarm can't leave the
// ground.
//
// The hatch ledger: an egg throws goo and shell fragments when it splits, and that moment is
// worked out again every frame from the field's own timestamps, with no timer kept here.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { broodEggMaterial, syncBroodEgg } from "../../materials/brood_egg";
import { Easing, clamp, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { ColonyShape, ColonySwarm, colonySwarmParams } from "../../vfx/colony";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { GrowthEmerge, GrowthField, GrowthLayout, growthParams } from "../../vfx/growth_field";
import { LeadPath } from "../../vfx/swarm";

const TAU = Math.PI * 2;

/** The most eggs a cast: `eggs` is held to this. */
const MAX_EGGS = 72;
/** The most crawlers: `crawlers` is held to this. */
const MAX_CRAWLERS = 256;
/** Distinct shells. They differ in where their seam wanders and in nothing else. */
const VARIANTS = 3;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _hand = new THREE.Vector3();

interface EggShape {
  rings: number;
  sides: number;
  tear: number;
}

/** A seam edge's bearing at height `v`, in radians. Both halves ask with the same arguments and
 * get the same answer, so the closed egg has no gap. The two edges wander independently (`edge`
 * 0 is the one at +π/2, 1 the one at −π/2), on two sines that don't line up, so the tear reads
 * as torn and not cut. */
function seamBearing(v: number, tear: number, variant: number, edge: number): number {
  const k = variant * 3.77 + edge * 11.3;
  const w = Math.sin(v * 9.1 + k) * 0.62 + Math.sin(v * 17.7 + k * 1.7) * 0.38;
  return (edge === 0 ? Math.PI * 0.5 : -Math.PI * 0.5) + tear * w;
}

/** One egg on a growth field's unit shape: two separate half-shells that meet along a torn seam
 * (corners doubled along it), so the split can be a rigid motion; each half closed underneath
 * with a fan, so an opened husk has a bottom. A corner's own numbers (`extra`):
 * (cos bearing, sin bearing, rim weight, which half). */
function createEggGeometry(variant: number, shape: EggShape): THREE.BufferGeometry {
  const rings = Math.max(6, Math.min(28, Math.round(shape.rings)));
  const sides = Math.max(5, Math.min(24, Math.round(shape.sides)));
  const tear = Math.max(0, Math.min(0.6, shape.tear));

  const perHalf = (rings + 1) * (sides + 1) + 1;
  const total = perHalf * 2;
  const triangles = (rings * sides * 2 + sides) * 2;

  const position = new Float32Array(total * 3);
  const extra = new Float32Array(total * 4);
  const index = new Uint16Array(triangles * 3);

  let vtx = 0;
  let tri = 0;

  for (let h = 0; h < 2; h++) {
    const sign = h === 0 ? 1 : -1;
    const base = vtx;

    for (let j = 0; j <= rings; j++) {
      const v = j / rings;
      // Sampled from 0.12, not 0: the base is a disc, an egg bedded into the ground.
      const profile = Math.pow(Math.max(0, Math.sin(Math.PI * (0.12 + 0.88 * v))), 0.7) * (1 - 0.28 * v);
      const r = 0.5 * profile;

      // This half's two seam edges. Half 0 runs from the −π/2 seam to the +π/2 one, half 1 the
      // rest of the way round.
      const a0 = h === 0 ? seamBearing(v, tear, variant, 1) : seamBearing(v, tear, variant, 0);
      const a1 = h === 0 ? seamBearing(v, tear, variant, 0) : seamBearing(v, tear, variant, 1) + TAU;

      for (let k = 0; k <= sides; k++) {
        const f = k / sides;
        const bearing = a0 + (a1 - a0) * f;
        position[vtx * 3] = Math.cos(bearing) * r;
        position[vtx * 3 + 1] = v;
        position[vtx * 3 + 2] = Math.sin(bearing) * r;
        extra[vtx * 4] = Math.cos(bearing);
        extra[vtx * 4 + 1] = Math.sin(bearing);
        // 1 on either seam edge, 0 in the middle of the half.
        extra[vtx * 4 + 2] = Math.abs(f * 2 - 1);
        extra[vtx * 4 + 3] = sign;
        vtx++;
      }
    }

    // The underside's centre.
    const capCentre = vtx;
    position[capCentre * 3] = 0;
    position[capCentre * 3 + 1] = 0;
    position[capCentre * 3 + 2] = 0;
    extra[capCentre * 4] = 1;
    extra[capCentre * 4 + 1] = 0;
    extra[capCentre * 4 + 2] = 0;
    extra[capCentre * 4 + 3] = sign;
    vtx++;

    const stride = sides + 1;
    for (let j = 0; j < rings; j++) {
      for (let k = 0; k < sides; k++) {
        const n0 = base + j * stride + k;
        const n1 = n0 + 1;
        const n2 = n0 + stride;
        const n3 = n2 + 1;
        index[tri++] = n0;
        index[tri++] = n2;
        index[tri++] = n1;
        index[tri++] = n1;
        index[tri++] = n2;
        index[tri++] = n3;
      }
    }
    for (let k = 0; k < sides; k++) {
      index[tri++] = base + k;
      index[tri++] = base + k + 1;
      index[tri++] = capCentre;
    }
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(position, 3));
  geometry.setAttribute("extra", new THREE.BufferAttribute(extra, 4));
  geometry.setIndex(new THREE.BufferAttribute(index, 1));
  return geometry;
}

export default class Broodburst extends Ability {
  /** The clutch. */
  private field!: GrowthField;
  private growth = growthParams();
  private eggShape: EggShape = { rings: 16, sides: 12, tear: 0.16 };
  /** What comes out of it. */
  private crawlers!: ColonySwarm;
  private flock = colonySwarmParams();
  /** The wet patch it sits in. */
  private slick!: GroundField;
  private slickParams = groundFieldParams();
  private goo!: ParticleSystem;
  private chips!: ParticleSystem;
  private haze!: ParticleSystem;
  private gooEmitter!: RateEmitter;
  private hazeEmitter!: RateEmitter;
  private seed = 0;
  /** The eggs whose seam has given, redone every frame. */
  private hatched = new Uint8Array(MAX_EGGS);
  private hatchedCount = 0;

  createShaders(): void {
    const c = settings.broodburst;

    this.growth.layout = GrowthLayout.ZONE;
    this.growth.emerge = GrowthEmerge.SCALE;
    this.growth.centre = new THREE.Vector3();

    this.eggShape = { rings: c.eggRings, sides: c.eggSides, tear: c.seamTear };
    // The eggs take shadows and cast none.
    this.field = new GrowthField(this.group, {
      geometry: createEggGeometry,
      material: broodEggMaterial(),
      shape: this.eggShape,
      variants: VARIANTS,
      capacity: MAX_EGGS,
      renderOrder: 2,
      castShadow: false,
      receiveShadow: true,
    });

    // Not additive: crawlers cover crawlers.
    this.crawlers = new ColonySwarm(this, { capacity: MAX_CRAWLERS, additive: false, renderOrder: 12, name: "broodburst.crawlers" });

    this.slick = new GroundField(this.group, { mode: GroundMode.WET, additive: false, renderOrder: 6, name: "BroodSlick" });
    this.slickParams.centre = new THREE.Vector3();

    this.seed = 0;
    this.hatched.fill(0);
    this.hatchedCount = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Goo: lit, so it reads as matter thrown out of an egg and not as sparks.
    this.goo = particles.get("broodburst.goo", { capacity: 2000, shape: ParticleShape.SOFT, additive: false, lit: true, softFade: 0.3 });
    this.goo.uniforms.uDrag.value = 1.1;
    this.goo.uniforms.uEndSize.value = 0.35;
    this.goo.uniforms.uSizeIn.value = 0.05;
    this.goo.uniforms.uFadeIn.value = 0.05;
    this.goo.uniforms.uFadeOut.value = 0.5;

    // Shell fragments.
    this.chips = particles.get("broodburst.chips", { capacity: 1200, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.chips.uniforms.uDrag.value = 0.35;
    this.chips.uniforms.uEndSize.value = 0.6;
    this.chips.uniforms.uFadeOut.value = 0.6;

    // Spore haze.
    this.haze = particles.get("broodburst.haze", { capacity: 1400, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.haze.uniforms.uDrag.value = 2.0;
    this.haze.uniforms.uEndSize.value = 2.4;
    this.haze.uniforms.uSizeIn.value = 0.14;
    this.haze.uniforms.uFadeIn.value = 0.2;
    this.haze.uniforms.uFadeOut.value = 0.34;

    this.gooEmitter = new RateEmitter();
    this.hazeEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.field.count + this.crawlers.count;
  }

  /** The circle's radius, in metres. */
  private get radius(): number {
    return Math.max(0.05, settings.broodburst.zoneRadius);
  }

  /** Seconds from an egg starting to rise to its shell being gone: the whole ramp the material
   * puts its thresholds on. */
  private eggRamp(): number {
    const c = settings.broodburst;
    return Math.max(0.05, c.riseTime + c.swellTime);
  }

  /** Seconds from an egg being laid to its seam giving. */
  private firstSplit(): number {
    return this.eggRamp() * saturate(settings.broodburst.splitAt);
  }

  /** The lay, its stagger, one whole egg ramp and the crawl. */
  get impactDuration(): number {
    const c = settings.broodburst;
    return Math.max(0.2, (c.layTime + c.layStagger + this.eggRamp() + c.crawlTime) * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.2, settings.broodburst.scatterTime);
  }

  /** Seconds since the clutch arrived, running on through the fade. */
  private clutchAge(): number {
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    if (this.phase === AbilityPhase.IMPACT) return this.impactTime;
    return this.impactDuration + this.fadeTime;
  }

  /** 0..1: how far out from the centre the laying wave has got. */
  private layFront(): number {
    const c = settings.broodburst;
    return Easing.outCubic(saturate(this.clutchAge() / Math.max(0.02, c.layTime)));
  }

  /** 0..1 across the crawl: it starts when the first seam gives. */
  private crawlBeat(): number {
    const c = settings.broodburst;
    const start = c.layTime + this.firstSplit();
    return saturate((this.clutchAge() - start) / Math.max(0.05, c.crawlTime));
  }

  /** 0..1 across the fade. */
  private scatter(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    const c = settings.broodburst;
    return saturate(this.fadeTime / Math.max(0.05, c.scatterTime));
  }

  /** The middle of the circle, on the floor. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.broodburst;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** A slow, deep pulse: something breathing in there. */
  lightShimmer(): number {
    const c = settings.broodburst;
    return 1 - saturate(c.lightPulse) * 0.5 * (1 - Math.cos(this.age * c.lightPulseRate));
  }

  onSpawn(): void {
    const c = settings.broodburst;

    this.gooEmitter.reset();
    this.hazeEmitter.reset();
    this.hatched.fill(0);
    this.hatchedCount = 0;

    this.seed = rand() * 100;

    this.field.plant(Math.min(MAX_EGGS, Math.round(c.eggs)), c.clusterShare);
    this.crawlers.roll(this.seed);

    this.sync(1);
    this.muzzleFx();
  }

  /** The clutch's measurements from the settings. */
  private fillGrowth(): void {
    const c = settings.broodburst;
    const g = settings.global;
    const p = this.growth;
    const R = this.radius;

    this.centrePoint(p.centre!);
    p.origin = this.origin;
    p.direction = this.direction;
    p.side = this.side;
    p.length = this.length;

    p.radius = R;
    p.innerRadius = R * saturate(c.innerFrac);
    p.radialCurve = c.radialCurve;
    p.radialJitter = c.radialJitter;
    p.angleJitter = c.angleJitter;

    p.heightNear = c.eggHeight;
    p.height = c.eggHeightRim;
    p.heightCurve = c.heightCurve;
    p.heightJitter = c.heightJitter;
    p.radiusNear = c.eggRadius;
    p.radius2 = c.eggRadiusRim;
    p.radiusCurve = c.radiusCurve;
    p.radiusJitter = c.radiusJitter;

    // Eggs sit; they don't lean.
    p.lean = 0;
    p.tilt = c.eggTilt;
    p.twist = 1;

    p.riseTime = c.riseTime;
    p.riseOvershoot = c.riseOvershoot;
    p.settle = c.settleTime;
    p.springRate = c.springRate;
    p.emergeSink = c.eggSink;
    p.birthScale = c.birthScale;
    p.sinkDepth = c.sinkDepth;

    // The whole hatch: the material's ramp.
    p.birthFade = this.eggRamp();
    // Never: the hatch is the event here, not the breach.
    p.breachAt = 2;
    p.randomness = g.randomness;
  }

  /** The crawlers' flock from the settings. `scatter`: 0..1 across the fade. */
  private fillFlock(scatter: number): void {
    const c = settings.broodburst;
    const g = settings.global;
    const p = this.flock;
    const R = this.radius;
    const beat = this.crawlBeat();
    // The crawlers come out as the eggs open.
    const hatched = this.field.count > 0 ? this.hatchedCount / this.field.count : 0;

    p.count = clamp(Math.round(c.crawlers * g.particleCount), 0, MAX_CRAWLERS);

    // The lead circles the middle of the clutch.
    p.leadMode = LeadPath.ORBIT;
    p.leadS = 0;
    p.leadRate = c.crawlLeadRate;
    p.orbitRadius = c.crawlOrbitRadius;
    p.orbitHeight = 0;
    p.orbitTurns = c.crawlOrbitTurns;
    p.endHeight = c.crawlHeight;
    p.handForward = c.handForward;
    p.handSide = c.handSide;
    p.handHeight = c.handHeight;
    p.leadRise = 0;

    p.latticeX = c.crawlLatticeX;
    p.latticeY = c.crawlLatticeY;
    p.latticeZ = c.crawlLatticeZ;
    p.spacingSide = c.crawlSpacing;
    p.spacingUp = c.crawlSpacingUp;
    p.lag = c.crawlLag;
    p.jitter = c.crawlJitter * g.randomness;
    p.churn = c.crawlChurn;
    p.breathe = c.crawlBreathe;
    p.breatheRate = c.crawlBreatheRate;
    p.wander = c.crawlWander;
    p.wanderScale = c.crawlWanderScale * g.noiseFrequency;
    p.wanderSpeed = c.crawlWanderSpeed * g.noiseSpeed;
    p.gather = c.crawlGather;

    p.size = c.crawlSize;
    p.aspect = c.crawlAspect;
    p.sizeJitter = c.crawlSizeJitter * g.randomness;
    p.billboard = 0;
    p.bank = c.crawlBank;
    p.bankMax = c.crawlBankMax;
    p.dihedral = c.crawlDihedral;
    p.flapRate = c.crawlScuttle;
    p.silhouette = clamp(Math.round(c.crawlShape), 0, 4);
    p.sweep = c.crawlSweep;
    p.edgeGain = c.crawlEdgeGain;
    p.lit = c.crawlLit;

    p.reveal = saturate(hatched * (1 - scatter) - scatter * 0.15);
    p.revealSpread = c.crawlRevealSpread;

    p.tint = c.crawlTint;
    p.tintJitter = c.crawlTintJitter * g.randomness;
    p.tintAlong = c.crawlTintAlong;
    p.opacity = c.crawlOpacity * g.opacity;
    p.glow = c.crawlGlow * g.glow;
    p.softFade = c.crawlSoftFade;

    // A ring about the clutch that closes as the crawl goes on and keeps widening.
    p.shapeA = ColonyShape.RING;
    p.shapeB = ColonyShape.RING;
    p.shapeBlend = 0;
    p.condense = c.crawlCondense * Easing.outQuad(saturate(beat * 3)) * (1 - scatter);
    const ring = R * (c.crawlRing + c.crawlRingGrow * beat);
    p.shapeWidth = ring;
    p.shapeDepth = ring;
    p.shapeHeight = R * c.crawlRingThick;
    p.shapeForward = 0;
    p.shapeSide = 0;
    p.shapeUp = 0;
    p.shapeSpin = c.crawlSpin;
    p.shapeFill = c.crawlFill;
    p.shapeSteps = clamp(Math.round(c.crawlSteps), 1, 4);
    p.shapeSlack = c.crawlSlack;
    p.shapeRough = c.crawlRough;

    p.waveAmp = 0;

    // Pinned to the floor.
    p.cling = 1;
    p.floorY = 0;
    p.crawlHeight = c.crawlHeight;
  }

  /** The wet patch from the settings. */
  private fillSlick(scatter: number): void {
    const c = settings.broodburst;
    const g = settings.global;
    const p = this.slickParams;
    const R = this.radius * c.slickRadius;

    this.centrePoint(p.centre!);
    p.radius = R;
    p.height = c.slickHeight;
    p.seed = this.seed;
    // Spreads with the laying wave, dries back in the fade.
    p.grow = this.layFront();
    p.recede = saturate(c.slickDry) * scatter;
    p.fade = 1;

    p.edge = c.slickEdge;
    p.ragged = c.slickRagged;
    p.raggedScale = c.slickRaggedScale;
    p.warp = c.slickWarp;
    p.relief = c.slickRelief;
    p.ambient = c.slickAmbient;
    p.specular = c.slickSpecular;
    p.gloss = c.slickGloss;
    p.cell = c.slickCell;
    p.lift = c.slickLift;
    p.depth = c.slickDepth;
    p.detail = c.slickDetail;
    p.sharp = c.slickSharp;
    p.flow = c.slickFlow;
    p.speed = c.slickSpeed;

    p.additive = false;
    p.emissive = c.slickEmissive * g.shaderIntensity;
    p.opacity = c.slickOpacity;
    p.depthFade = c.slickDepthFade;
    p.colorBase = c.colorSlickBase;
    p.colorEdge = c.colorSlickEdge;
    p.colorGlow = c.colorSlickGlow;
    p.colorDeep = c.colorSlickDeep;

    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;
  }

  /** The three modules and the three particle systems from the settings. `fade`: 1 while the
   * clutch stands, down to 0 as it dies. */
  private sync(fade: number): void {
    const c = settings.broodburst;
    const g = settings.global;
    const scatter = this.scatter();

    // The clutch.
    this.eggShape.rings = c.eggRings;
    this.eggShape.sides = c.eggSides;
    this.eggShape.tear = c.seamTear;
    this.field.syncGeometry(this.eggShape);
    syncBroodEgg(this.field.u, fade);
    this.fillGrowth();
    // `scatter` is the retract: the husks sink back as the crawlers leave.
    this.field.update(this.age, this.growth, scatter);

    // The crawlers.
    this.fillFlock(scatter);
    this.crawlers.setBasis(this.origin, this.direction, this.side, this.length);
    this.crawlers.setColors(c.colorCrawlA, c.colorCrawlB, c.colorCrawlC, c.colorCrawlD);
    this.crawlers.update(this.age, this.flock);

    // The slick.
    this.fillSlick(scatter);
    this.slick.setVisible((this.slickParams.grow as number) > 0);
    this.slick.update(this.slickParams);

    this.goo.setGradient(getColor(c.colorGooA), getColor(c.colorGooB), getColor(c.colorGooC), getColor(c.colorGooD));
    this.goo.uniforms.uGravity.value.set(0, c.gooGravity, 0);
    this.goo.uniforms.uSizeScale.value = c.gooSize * g.particleSize * 7;
    this.goo.uniforms.uLifeScale.value = c.gooLifetime * 0.5 * g.particleLifetime;
    this.goo.uniforms.uSpeedScale.value = g.particleSpeed;
    this.goo.uniforms.uOpacity.value = g.opacity;
    this.goo.uniforms.uGlow.value = c.gooGlow * g.glow;

    this.chips.setGradient(getColor(c.colorChipA), getColor(c.colorChipB), getColor(c.colorChipC), getColor(c.colorChipD));
    this.chips.uniforms.uGravity.value.set(0, c.chipGravity, 0);
    this.chips.uniforms.uSizeScale.value = c.chipSize * g.particleSize * 7;
    this.chips.uniforms.uLifeScale.value = c.chipLifetime * 0.5 * g.particleLifetime;
    this.chips.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chips.uniforms.uOpacity.value = g.opacity;

    this.haze.setGradient(getColor(c.colorHazeA), getColor(c.colorHazeB), getColor(c.colorHazeC), getColor(c.colorHazeD));
    this.haze.uniforms.uGravity.value.set(0, c.hazeRise, 0);
    this.haze.uniforms.uSizeScale.value = c.hazeSize * g.particleSize;
    this.haze.uniforms.uLifeScale.value = c.hazeLifetime * 0.5 * g.particleLifetime;
    this.haze.uniforms.uSpeedScale.value = c.hazeSpeed * g.particleSpeed;
    this.haze.uniforms.uOpacity.value = c.hazeOpacity * g.opacity;
    this.haze.uniforms.uTurbulence.value = 0.4 * g.turbulence;
  }

  /** Redoes the hatch ledger and fires the burst for every egg whose seam has just given. An
   * egg is due once the cast's age passes its own eruption plus the split delay; dragging the
   * split later un-hatches it, so it can go again. */
  private walkHatches(): void {
    const c = settings.broodburst;
    const now = this.age;
    const delay = this.eggRamp() * saturate(c.splitAt);
    const count = this.field.count;

    let hatched = 0;
    for (let i = 0; i < count; i++) {
      const erupt = this.field.records[i].eruptTime;
      const due = erupt >= 0 && now >= erupt + delay;
      if (due) {
        hatched++;
        if (!this.hatched[i]) {
          this.hatched[i] = 1;
          this.hatchFx(i);
        }
      } else if (this.hatched[i]) {
        this.hatched[i] = 0;
      }
    }
    this.hatchedCount = hatched;
  }

  private muzzleFx(): void {
    const c = settings.broodburst;
    const g = settings.global;

    this.handPoint(_hand);
    this.ctx.bursts.spawn(BurstMode.EARTH, _hand, {
      radius: c.muzzleSize * 0.25,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.4,
      intensity: c.muzzleIntensity,
      opacity: 0.6,
      fresnel: 1.3,
      displace: 0.5,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    _emit.position = _hand;
    _emit.radius = 0.16;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.7).setY(0.4).normalize();
    _emit.speed = c.gooSpeed * 1.2;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.85;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.08;
    _emit.sizeVariance = 0.7;
    _emit.life = c.gooLifetime * 0.7;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.goo.emit(Math.round(18 * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.4 * g.explosionIntensity;
  }

  /** Spore haze off the clutch as it is carried out. */
  private carryFx(dt: number): void {
    const c = settings.broodburst;
    const g = settings.global;

    const count = Math.round(this.hazeEmitter.tick(dt, c.hazeRate * 0.5) * g.particleCount);
    if (count <= 0) return;

    _emit.position = _pos.copy(this.position).setY(0.12);
    _emit.radius = 0.45;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.hazeSpeed;
    _emit.speedVariance = 0.7;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.55;
    _emit.sizeVariance = 0.5;
    _emit.life = c.hazeLifetime * 0.7;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0.4;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.haze.emit(count, _emit);
  }

  /** One egg giving: a gout of goo and a scatter of shell fragments, from where that egg is. */
  private hatchFx(index: number): void {
    const c = settings.broodburst;
    const g = settings.global;
    const time = frame.uTime.value;

    this.field.positionOf(index, this.growth, _pos);
    const height = this.field.heightOf(index, this.growth);
    const radius = this.field.radiusOf(index, this.growth);
    _pos.y += height * 0.55;

    const goo = Math.round(c.gooBurst * g.particleCount);
    if (goo > 0) {
      _emit.position = _pos;
      _emit.radius = radius * 0.6;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.gooSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 0.8;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.8;
      _emit.life = c.gooLifetime;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.goo.emit(goo, _emit);
    }

    const chips = Math.round(c.chipBurst * g.particleCount);
    if (chips > 0) {
      _emit.position = _pos;
      _emit.radius = radius * 0.9;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.chipSpeed;
      _emit.speedVariance = 0.9;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.08;
      _emit.sizeVariance = 0.7;
      _emit.life = c.chipLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = c.chipSpin;
      _emit.tint = null;
      _emit.time = time;
      this.chips.emit(chips, _emit);
    }
  }

  /** What the standing clutch sheds: goo dripping off an opened husk picked at random, and haze
   * over the whole circle. `scale`: 0..1, thinned through the fade. */
  private clutchFx(dt: number, scale: number): void {
    const c = settings.broodburst;
    const g = settings.global;
    const time = frame.uTime.value;
    const count = this.field.count;
    if (count <= 0) return;

    this.centrePoint(_centre);

    const goo = Math.round(this.gooEmitter.tick(dt, c.gooRate * scale) * g.particleCount);
    if (goo > 0) {
      const index = Math.min(count - 1, Math.floor(rand() * count));
      // Only an opened egg drips.
      if (this.hatched[index]) {
        this.field.positionOf(index, this.growth, _pos);
        _pos.y += this.field.heightOf(index, this.growth) * 0.4;
        _emit.position = _pos;
        _emit.radius = this.field.radiusOf(index, this.growth) * 0.8;
        _emit.direction = _dir.set(0, 1, 0);
        _emit.speed = c.gooSpeed * 0.35;
        _emit.speedVariance = 0.8;
        _emit.spread = 1.0;
        _emit.inherit = null;
        _emit.anchor = null;
        _emit.size = 0.07;
        _emit.sizeVariance = 0.7;
        _emit.life = c.gooLifetime;
        _emit.lifeVariance = 0.5;
        _emit.spin = 0;
        _emit.tint = null;
        _emit.time = time;
        this.goo.emit(goo, _emit);
      }
    }

    const haze = Math.round(this.hazeEmitter.tick(dt, c.hazeRate * scale) * g.particleCount);
    if (haze > 0) {
      const bearing = rand() * TAU;
      const r = this.radius * Math.sqrt(rand());
      _pos.set(_centre.x + Math.cos(bearing) * r, 0.14, _centre.z + Math.sin(bearing) * r);
      _emit.position = _pos;
      _emit.radius = this.radius * 0.14;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.hazeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.95;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.65;
      _emit.sizeVariance = 0.5;
      _emit.life = c.hazeLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.35;
      _emit.tint = null;
      _emit.time = time;
      this.haze.emit(haze, _emit);
    }
  }

  onTravel(dt: number): void {
    this.sync(1);
    this.position.y = 0.3;
    this.carryFx(dt);
    this.ctx.shake.rumble(settings.broodburst.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.broodburst;
    const g = settings.global;
    const time = frame.uTime.value;

    this.centrePoint(_centre);
    _pos.copy(_centre).setY(c.eggHeight * 0.4);

    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.7,
      intensity: c.burstIntensity,
      opacity: 0.5,
      fresnel: 1.4,
      displace: 0.5,
      squash: 0.6,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.ctx.decals.spawn(DecalType.FOAM, _centre, {
      radius: this.radius * c.slickDecalRadius,
      life: c.slickDecalLife,
      intensity: c.slickDecalIntensity,
      colorA: getColor(c.colorMat),
      colorB: getColor(c.colorMatEdge),
    });
    this.ctx.decals.spawn(DecalType.DUSTRING, _centre, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.8,
      width: 0.05,
      intensity: 0.6,
      colorA: getColor(c.colorMatEdge),
      colorB: getColor(c.colorMat),
    });

    _emit.position = _pos;
    _emit.radius = this.radius * 0.4;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.gooSpeed * 1.6;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.09;
    _emit.sizeVariance = 0.8;
    _emit.life = c.gooLifetime * 1.2;
    _emit.lifeVariance = 0.55;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.goo.emit(Math.round(c.burstGoo * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.8 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.broodburst;
    const scatter = this.scatter();

    // The laying wave runs outward from the middle of the circle. Through the fade the front is
    // past everything.
    const front = t <= 1 ? this.layFront() : 1;
    this.field.triggerRadial(this.age, front, c.layStagger, false, front >= 0.999);

    const fade = 1 - Easing.inQuad(scatter);
    this.fillGrowth();
    this.walkHatches();
    this.sync(fade);

    // The light rides the clutch and lifts a little once the crawlers are out.
    this.centrePoint(this.position);
    this.position.y = lerp(c.eggHeight * 0.6, c.lightHeight, this.crawlBeat());

    this.clutchFx(dt, t <= 1 ? 1 : 1 - scatter);
  }

  onDestroy(): void {
    this.field.clear();
    this.crawlers.reset();
    this.slick.setVisible(false);
    syncBroodEgg(this.field.u, 1);
    this.hatched.fill(0);
    this.hatchedCount = 0;
  }

  dispose(): void {
    this.field.dispose();
    this.crawlers.dispose();
    this.slick.dispose();
    super.dispose();
  }
}
