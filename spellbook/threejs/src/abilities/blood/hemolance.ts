// Hemolance: a fanned volley of blood needles thrown at one point, each leaving a thread of red
// mist in the air behind it. The needles leave one after another, so the volley arrives as a
// ripple with the flash on the last one, and each leaves a pool where it lands.
//
// The mist is the trail: one strip of ribbons that mirrors the needles' straight flights, each
// point of it as old as the time since its needle passed, swelling and lifting as it ages.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { Easing, hash11, saturate } from "../../math";
import { ParticleShape, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { FlightMode, Projectile, Stagger, projectileParams } from "../../vfx/projectile";
import type { Shape } from "../../wesl";
import needleWesl from "./hemolance.wesl?raw";
import mistWesl from "./hemolance_mist.wesl?raw";

/** The most needles a volley. */
const MAX_NEEDLES = 16;
/** Samples along one mist thread. */
const MIST_NODES = 28;
/** Three sides: a lance, not a rod. */
const NEEDLE_SIDES = 3;
/** How many pools the floor carries at once. */
const FLOOR_MARKS = 12;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _launch = new THREE.Vector3();
const _land = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _hand = new THREE.Vector3();
const _flight = projectileParams();
const _ground = groundFieldParams();

/** One needle in unit space: the tip at y = 1, the tail at y = -1, the widest ring a third of
 * the way back from the tip. */
function createNeedleGeometry(): THREE.BufferGeometry {
  const sides = NEEDLE_SIDES;
  const rings = [
    [-1.0, 0.0],
    [-0.62, 0.55],
    [0.34, 1.0],
    [1.0, 0.0],
  ];

  const angles: number[] = [];
  for (let i = 0; i < sides; i++) angles.push((i / sides) * Math.PI * 2);

  const ringPoints = rings.map(([y, r]) => angles.map((angle) => [Math.cos(angle) * r, y, Math.sin(angle) * r]));

  const positions: number[] = [];
  const push = (p: number[]) => positions.push(p[0], p[1], p[2]);
  for (let ring = 0; ring < ringPoints.length - 1; ring++) {
    const lower = ringPoints[ring];
    const upper = ringPoints[ring + 1];
    for (let i = 0; i < sides; i++) {
      const j = (i + 1) % sides;
      push(lower[i]); push(lower[j]); push(upper[i]);
      push(lower[j]); push(upper[j]); push(upper[i]);
    }
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.computeVertexNormals();
  return geometry;
}

/** The mist: one instanced strip that carries a ribbon a needle. */
class MistThreads {
  readonly capacity: number;
  readonly geometry: THREE.InstancedBufferGeometry;
  readonly shape: Shape;
  readonly mesh: THREE.Mesh;
  /** (launch, delay), (land, flight time), (seed, hand). */
  private readonly launch: THREE.InstancedBufferAttribute;
  private readonly land: THREE.InstancedBufferAttribute;
  private readonly dice: THREE.InstancedBufferAttribute;
  private live = 0;

  constructor(ability: Ability, { capacity = MAX_NEEDLES, nodes = MIST_NODES } = {}) {
    this.capacity = Math.max(1, Math.round(capacity));

    const positions = new Float32Array(nodes * 2 * 3);
    for (let i = 0; i < nodes; i++) {
      const v = i / (nodes - 1);
      const o = i * 6;
      positions[o] = v;
      positions[o + 1] = -1;
      positions[o + 3] = v;
      positions[o + 4] = 1;
    }
    const indices: number[] = [];
    for (let i = 0; i < nodes - 1; i++) {
      const a = i * 2;
      indices.push(a, a + 1, a + 2, a + 1, a + 3, a + 2);
    }

    this.launch = new THREE.InstancedBufferAttribute(new Float32Array(this.capacity * 4), 4);
    this.land = new THREE.InstancedBufferAttribute(new Float32Array(this.capacity * 4), 4);
    this.dice = new THREE.InstancedBufferAttribute(new Float32Array(this.capacity * 4), 4);
    for (const attribute of [this.launch, this.land, this.dice]) attribute.setUsage(THREE.DynamicDrawUsage);

    const geometry = new THREE.InstancedBufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
    geometry.setAttribute("fx0", this.launch);
    geometry.setAttribute("fx1", this.land);
    geometry.setAttribute("fx2", this.dice);
    geometry.setIndex(indices);
    geometry.instanceCount = 0;
    this.geometry = geometry;

    this.shape = ability.shape({
      name: "Hemolance:mist",
      source: mistWesl,
      geometry,
      blend: "blend",
      readsDepth: true,
      doubleSided: true,
      uniforms: {
        uClock: 0, uPathCurve: 1, uLife: 0.85, uWidth: 0.022, uSpread: 0.17, uDrift: 0.34, uWander: 0.15, uWanderScale: 1.3, uWanderSpeed: 0.35,
        uColorA: getColor("#ff5a66").clone(), uColorB: getColor("#c01a28").clone(), uColorC: getColor("#6e0d16").clone(), uColorD: getColor("#2a0508").clone(),
        uOpacity: 0.9, uCore: 3.4, uFalloff: 1.7, uSoftFade: 0.35, uShaderIntensity: 1,
      },
    });
    this.mesh = this.shape.mesh;
    this.mesh.renderOrder = 11;
    this.mesh.visible = false;
  }

  get drawCalls(): number {
    return 1;
  }

  get count(): number {
    return this.live;
  }

  setThread(slot: number, launch: THREE.Vector3, land: THREE.Vector3, delay: number, flightTime: number, seed: number, hand: number): void {
    if (slot >= this.capacity) return;
    this.launch.setXYZW(slot, launch.x, launch.y, launch.z, delay);
    this.land.setXYZW(slot, land.x, land.y, land.z, flightTime);
    this.dice.setXYZW(slot, seed, hand, 0, 0);
  }

  commit(count: number): void {
    this.live = Math.max(0, Math.min(this.capacity, count));
    this.geometry.instanceCount = this.live;
    this.mesh.visible = this.live > 0;
    this.launch.needsUpdate = true;
    this.land.needsUpdate = true;
    this.dice.needsUpdate = true;
  }

  reset(): void {
    this.live = 0;
    this.geometry.instanceCount = 0;
    this.mesh.visible = false;
  }

  dispose(): void {
    this.geometry.dispose();
    this.shape.material.dispose();
    this.mesh.parent?.remove(this.mesh);
  }
}

export default class Hemolance extends Ability {
  private needles!: Projectile;
  private mist!: MistThreads;
  /** Every pool, in one quad. */
  private pools!: GroundField;
  /** Blood thrown up off the floor: lit, so it reads as a liquid. */
  private droplets!: ParticleSystem;
  /** Spray thrown back along the lance. */
  private spray!: ParticleSystem;
  /** The red haze that hangs where the volley struck. */
  private haze!: ParticleSystem;
  /** Rolled per cast. */
  private seed = 0;
  /** Has the last needle landed? The flash goes on the end of the ripple. */
  private closed = false;
  /** Needles drawn on the last sync. */
  private live = 0;

  createShaders(): void {
    // (Ordinary transparency, drawn after the mist.)
    this.needles = new Projectile(this, {
      geometry: createNeedleGeometry,
      shape: (geometry) => ({
        name: "Hemolance:needles",
        source: needleWesl,
        geometry,
        blend: "blend",
        doubleSided: true,
        depthWrite: false,
        uniforms: {
          uColorCore: getColor("#ff8a92").clone(), uColorEdge: getColor("#c01a28").clone(), uColorDeep: getColor("#3a0509").clone(),
          uGlow: 1.5, uOpacity: 1, uRim: 3, uTip: 2.2,
          uGlobalGlow: 1, uShaderIntensity: 1,
        },
      }),
      capacity: MAX_NEEDLES,
      trail: false,
      renderOrder: 12,
      name: "Hemolance",
    });

    this.mist = new MistThreads(this, { capacity: MAX_NEEDLES, nodes: MIST_NODES });

    this.pools = new GroundField(this.group, { mode: GroundMode.POCK, marks: FLOOR_MARKS, additive: false, depthTest: true, name: "Hemolance:pools" });
    this.pools.setVisible(false);

    _ground.centre = _centre;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    this.droplets = particles.get("hemolance.droplets", { capacity: 900, shape: ParticleShape.SOFT, additive: false, lit: true, softFade: 0.3 });
    this.droplets.uniforms.uDrag.value = 0.5;
    this.droplets.uniforms.uEndSize.value = 0.7;
    this.droplets.uniforms.uSizeIn.value = 0.04;
    this.droplets.uniforms.uFadeIn.value = 0.05;
    this.droplets.uniforms.uFadeOut.value = 0.6;

    this.spray = particles.get("hemolance.spray", { capacity: 1000, shape: ParticleShape.STREAK, additive: false, stretch: true, softFade: 0.25 });
    this.spray.uniforms.uDrag.value = 1.8;
    this.spray.uniforms.uEndSize.value = 0.25;
    this.spray.uniforms.uSizeIn.value = 0.02;
    this.spray.uniforms.uFadeIn.value = 0.03;
    this.spray.uniforms.uFadeOut.value = 0.4;

    // Hides what's behind it, so it can sit in front of the threads and soften them.
    this.haze = particles.get("hemolance.haze", { capacity: 700, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.haze.uniforms.uDrag.value = 2.1;
    this.haze.uniforms.uEndSize.value = 2.4;
    this.haze.uniforms.uSizeIn.value = 0.14;
    this.haze.uniforms.uFadeIn.value = 0.2;
    this.haze.uniforms.uFadeOut.value = 0.35;
  }

  get instanceCount(): number {
    return this.live + this.mist.count;
  }

  /** Seconds from the cast to the last needle landing. */
  get volleyDuration(): number {
    const c = settings.hemolance;
    const last = Math.max(0, Math.min(MAX_NEEDLES, Math.round(c.needles)) - 1);
    return this.needleDelay(last) + this.needleFlight();
  }

  /** Long enough for the whole volley and half the mist's life, whatever `lifetime` says. */
  get impactDuration(): number {
    const c = settings.hemolance;
    const needed = this.volleyDuration + Math.max(0, c.mistLife) * 0.5;
    return Math.max(0.05, Math.max(c.lifetime, needed) * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.hemolance.fadeTime);
  }

  /** A heartbeat: a strong beat, a weaker one and a rest. */
  lightShimmer(): number {
    const c = settings.hemolance;
    const beat = this.age * Math.max(0.05, c.lightPulseSpeed);
    const wave = Math.pow(Math.sin(beat * Math.PI), 2) * (0.65 + 0.35 * Math.sin(beat * Math.PI * 0.5));
    return 1 - saturate(c.lightPulse) * (1 - wave);
  }

  /** Where the volley leaves the caster. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.hemolance;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  private yaw(): number {
    return Math.atan2(this.direction.x, this.direction.z);
  }

  /** When needle `index` leaves, seconds: the same ripple the projectile works out. */
  private needleDelay(index: number): number {
    const c = settings.hemolance;
    return (Math.max(0, c.volleyLead) + Math.max(0, c.ripplePhase) * index) / this.clock();
  }

  /** Seconds a needle is in the air. */
  private needleFlight(): number {
    return Math.max(0.02, settings.hemolance.needleTime) / this.clock();
  }

  private clock(): number {
    return Math.max(0.05, settings.global.speed);
  }

  onSpawn(): void {
    this.pools.clearMarks();
    this.pools.setVisible(true);
    this.mist.reset();
    this.closed = false;
    this.live = 0;

    this.seed = rand() * 100;
    this.needles.roll(this.seed);

    this.sync(1);
    this.muzzleFx();
  }

  /** The flight, from the live settings. */
  private fillFlight() {
    const c = settings.hemolance;
    const p = _flight;
    const clock = this.clock();
    const count = Math.max(0, Math.min(MAX_NEEDLES, Math.round(c.needles)));

    p.mode = FlightMode.VOLLEY;
    // (`needleDelay` mirrors the ripple, and only the ripple.)
    p.stagger = Stagger.RIPPLE;
    p.count = count;
    p.radius = c.needleRadius;
    p.sizeJitter = 0;
    p.stretch = c.needleLength;
    p.align = c.needleAlign;
    p.spin = c.needleSpin;
    p.flash = c.needleFlash;

    p.handForward = c.handForward;
    p.handSide = c.handSide;
    p.handHeight = c.handHeight;
    p.fanWidth = c.fanWidth;
    p.skyBack = 0;
    p.skyHeight = 0;
    p.skyScatter = 0;

    p.landHeight = c.landHeight;
    p.spreadSide = c.spreadSide;
    p.spreadForward = c.spreadForward;
    p.landInZone = false;
    p.zoneRadius = 1;
    p.zoneBias = 0.5;

    // Dead straight, which is what lets the mist mirror it.
    p.pathCurve = c.pathCurve;
    p.apex = 0;
    p.apexCurve = 1;
    p.weaveSide = 0;
    p.weaveUp = 0;
    p.weaveTurns = 1;
    p.weaveTurnsUp = 1;
    p.weavePhase = 0;
    p.weaveDecay = 1;

    p.flightTime = this.needleFlight();
    p.speedJitter = 0;
    p.lead = this.needleDelay(0);
    p.window = (Math.max(0, c.ripplePhase) * Math.max(0, count - 1)) / clock;
    p.fillBias = 0;
    p.fillScatter = 0;
    p.hashCell = 1;
    p.linger = 0;
    p.sink = 0;
    p.load = 0;

    // No trail: the mist strip is the trail.
    p.trailWidth = 0;
    p.trailOpacity = 0;

    return p;
  }

  /** The pools, from the live settings. */
  private fillGround(fade: number) {
    const c = settings.hemolance;
    const g = settings.global;
    const p = _ground;

    p.centre = _centre;
    p.yaw = this.yaw();
    p.height = c.fieldHeight;
    p.radius = c.fieldRadius;
    p.length = c.fieldRadius * 2;
    p.grow = 1;
    p.recede = 0;
    p.progress = 1;
    p.inscribe = 1;
    p.ignite = 0;
    p.fade = fade;
    p.seed = this.seed;

    p.edge = c.fieldEdge;
    p.ragged = c.fieldRagged;
    p.raggedScale = c.fieldRaggedScale;
    p.warp = c.fieldWarp;

    p.relief = c.fieldRelief;
    p.normalStep = 0.04;
    p.ambient = 0.26;
    p.wrap = 0.4;
    p.specular = c.fieldSpecular;
    p.gloss = c.fieldGloss;
    p.parallax = 0.12;

    p.cell = 0.5;
    p.cellJitter = 0.8;
    p.seam = 0.05;
    p.thickness = c.poolThickness;
    p.lift = c.poolRim;
    p.depth = c.poolDepth;
    p.width = 0.5;
    p.sharp = 0.5;
    p.detail = c.poolDetail;
    p.swirl = 0;
    p.arms = 5;
    // The dig rate, run fast: blood arrives at the speed of the hit.
    p.speed = c.poolSpread;
    p.flow = 0;
    p.windAngle = 0;

    p.markLife = c.poolLife;
    p.markRadius = c.poolRadius;

    p.additive = false;
    p.emissive = c.fieldEmissive * g.glow;
    p.opacity = c.fieldOpacity;
    p.depthFade = 0.35;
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

  /** Lays a thread behind each needle, from the endpoints the projectile has just worked out. */
  private layThreads(count: number): void {
    const flight = this.needleFlight();
    for (let i = 0; i < count; i++) {
      this.needles.pointAt(i, 0, _launch);
      this.needles.landPoint(i, _land);
      // Half the threads take their width to the other side of the axis, so they don't all
      // catch the light alike.
      const hand = hash11(this.seed + i * 4.13) < 0.5 ? -1 : 1;
      this.mist.setThread(i, _launch, _land, this.needleDelay(i), flight, hash11(this.seed + i * 9.7), hand);
    }
    this.mist.commit(count);
  }

  private syncMist(fade: number): void {
    const c = settings.hemolance;
    const g = settings.global;
    const u = this.mist.shape.u;

    u.uClock.value = this.age;
    u.uPathCurve.value = Math.max(0.05, c.pathCurve);
    u.uLife.value = Math.max(0.02, c.mistLife * g.lifetime);
    u.uWidth.value = c.mistWidth;
    u.uSpread.value = c.mistSpread;
    u.uDrift.value = c.mistDrift;
    u.uWander.value = c.mistWander * g.turbulence;
    u.uWanderScale.value = c.mistWanderScale * g.noiseFrequency;
    u.uWanderSpeed.value = c.mistWanderSpeed * g.noiseSpeed;
    u.uColorA.value.copy(getColor(c.colorMistA));
    u.uColorB.value.copy(getColor(c.colorMistB));
    u.uColorC.value.copy(getColor(c.colorMistC));
    u.uColorD.value.copy(getColor(c.colorMistD));
    u.uOpacity.value = c.mistOpacity * fade * g.opacity;
    u.uCore.value = c.mistCore;
    u.uFalloff.value = c.mistFalloff;
    u.uSoftFade.value = c.mistSoftFade;
    u.uShaderIntensity.value = g.shaderIntensity;
  }

  /** The live settings into the needle material and the three particle systems. */
  private syncLook(fade: number): void {
    const c = settings.hemolance;
    const g = settings.global;

    const u = this.needles.shape!.u;
    u.uColorCore.value.copy(getColor(c.colorNeedleCore));
    u.uColorEdge.value.copy(getColor(c.colorNeedleEdge));
    u.uColorDeep.value.copy(getColor(c.colorNeedleDeep));
    u.uGlow.value = c.needleGlow * g.glow;
    u.uOpacity.value = c.needleOpacity * fade * g.opacity;
    u.uRim.value = Math.max(0.05, c.needleRim);
    u.uTip.value = c.needleTip;
    u.uGlobalGlow.value = g.glow;
    u.uShaderIntensity.value = g.shaderIntensity;

    this.droplets.setGradient(getColor(c.colorDropletA), getColor(c.colorDropletB), getColor(c.colorDropletC), getColor(c.colorDropletD));
    this.droplets.uniforms.uGravity.value.set(0, c.dropletGravity, 0);
    this.droplets.uniforms.uSizeScale.value = c.dropletSize * g.particleSize * 7;
    this.droplets.uniforms.uLifeScale.value = c.dropletLifetime * 0.5 * g.particleLifetime;
    this.droplets.uniforms.uSpeedScale.value = g.particleSpeed;
    this.droplets.uniforms.uOpacity.value = g.opacity;
    this.droplets.uniforms.uTurbulence.value = 0.2 * g.turbulence;

    this.spray.setGradient(getColor(c.colorSprayA), getColor(c.colorSprayB), getColor(c.colorSprayC), getColor(c.colorSprayD));
    this.spray.uniforms.uGravity.value.set(0, c.sprayGravity, 0);
    this.spray.uniforms.uSizeScale.value = c.spraySize * g.particleSize * 7;
    this.spray.uniforms.uLifeScale.value = c.sprayLifetime * 0.5 * g.particleLifetime;
    this.spray.uniforms.uSpeedScale.value = g.particleSpeed;
    this.spray.uniforms.uOpacity.value = g.opacity;
    this.spray.uniforms.uStretch.value = c.sprayStretch;
    this.spray.uniforms.uTurbulence.value = 0.25 * g.turbulence;

    this.haze.setGradient(getColor(c.colorHazeA), getColor(c.colorHazeB), getColor(c.colorHazeC), getColor(c.colorHazeD));
    this.haze.uniforms.uGravity.value.set(0, c.hazeRise, 0);
    this.haze.uniforms.uSizeScale.value = c.hazeSize * g.particleSize;
    this.haze.uniforms.uLifeScale.value = c.hazeLifetime * 0.5 * g.particleLifetime;
    this.haze.uniforms.uSpeedScale.value = c.hazeSpeed * g.particleSpeed;
    this.haze.uniforms.uOpacity.value = c.hazeOpacity * g.opacity;
    this.haze.uniforms.uTurbulence.value = 0.35 * g.turbulence;
  }

  /** One frame of the whole spell. */
  private sync(fade: number): void {
    // The pools are anchored where the needles converge, not at the caster.
    this.pointAt(1, _centre);
    this.syncLook(fade);

    const p = this.fillFlight();
    this.needles.setBasis(this.origin, this.direction, this.side, this.length);
    this.needles.update(this.age, p);
    this.live = this.needles.count;

    for (let i = 0; i < this.needles.arrivalCount; i++) this.needleImpact(this.needles.arrivals[i]);

    this.layThreads(Math.max(0, Math.min(MAX_NEEDLES, Math.round(settings.hemolance.needles))));
    this.syncMist(fade);
    this.pools.update(this.fillGround(fade));
  }

  /** The burst at the caster's hand as the volley leaves. */
  private muzzleFx(): void {
    const c = settings.hemolance;
    const g = settings.global;
    this.handPoint(_hand);

    this.ctx.bursts.spawn(BurstMode.WATER, _hand, {
      radius: c.muzzleSize * 0.25,
      endRadius: c.muzzleSize * g.explosionIntensity,
      life: 0.35,
      intensity: c.muzzleIntensity,
      opacity: 0.85,
      fresnel: 1.5,
      displace: 0.4,
      colorA: getColor(c.colorMuzzleA),
      colorB: getColor(c.colorMuzzleB),
      colorC: getColor(c.colorMuzzleC),
    });

    _emit.position = _hand;
    _emit.radius = 0.14;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.7).setY(0.4).normalize();
    _emit.speed = c.spraySpeed * 0.6;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.7;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.6;
    _emit.life = c.sprayLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.spray.emit(Math.round(18 * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
  }

  /** One needle has landed. */
  private needleImpact(index: number): void {
    const c = settings.hemolance;
    const g = settings.global;
    const time = frame.uTime.value;
    this.needles.landPoint(index, _pos);

    // The pool, as fractions of the footprint.
    const yaw = this.yaw();
    const cos = Math.cos(yaw);
    const sin = Math.sin(yaw);
    const ox = _pos.x - _centre.x;
    const oz = _pos.z - _centre.z;
    const radius = Math.max(0.05, c.fieldRadius);
    const strength = 0.6 + 0.4 * hash11(this.seed + index * 5.31);
    this.pools.mark((cos * ox - sin * oz) / radius, (sin * ox + cos * oz) / radius, time, strength);

    // The splash.
    this.ctx.bursts.spawn(BurstMode.WATER, _pos, {
      radius: c.shellSize * 0.2,
      endRadius: c.shellSize * g.explosionIntensity,
      life: Math.max(0.05, c.shellLife),
      intensity: c.shellIntensity,
      opacity: 0.8,
      fresnel: 1.6,
      displace: 0.5,
      squash: 0.85,
      colorA: getColor(c.colorShellA),
      colorB: getColor(c.colorShellB),
      colorC: getColor(c.colorShellC),
    });

    // Spray thrown back along the lance, droplets thrown up.
    _emit.position = _pos;
    _emit.radius = 0.08;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(-0.75).setY(0.5).normalize();
    _emit.speed = c.spraySpeed;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.8;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.12;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sprayLifetime;
    _emit.lifeVariance = 0.55;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.spray.emit(Math.round(c.sprayBurst * g.particleCount), _emit);

    _emit.radius = 0.16;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.dropletSpeed;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.95;
    _emit.size = 0.14;
    _emit.life = c.dropletLifetime;
    _emit.spin = 0;
    this.droplets.emit(Math.round(c.dropletBurst * g.particleCount), _emit);

    _emit.radius = 0.3;
    _emit.speed = c.hazeSpeed;
    _emit.spread = 1.0;
    _emit.size = 0.7;
    _emit.life = c.hazeLifetime;
    _emit.spin = 0.3;
    this.haze.emit(Math.round(c.hazeBurst * g.particleCount), _emit);

    // The room.
    this.position.copy(_pos);
    this.lightBoost = Math.min(50, this.lightBoost + c.lightPunch * g.explosionIntensity);
    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);

    // The flash belongs to the last needle: the ripple builds and the flash ends it.
    const last = Math.max(0, Math.min(MAX_NEEDLES, Math.round(c.needles)) - 1);
    if (!this.closed && index >= last) {
      this.closed = true;
      this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    }
  }

  onTravel(dt: number): void {
    this.sync(1);
    // The light rides the leading needle while any are flying, so the floor lights up ahead of
    // the volley.
    if (this.live > 0) this.needles.slotPosition(0, this.position);
    this.ctx.shake.rumble(settings.hemolance.rumble * settings.global.cameraShake, dt);
  }

  // The front reaching the end of the line isn't an event here: each needle brings its own.
  onImpact(): void {}

  onFade(dt: number, t: number): void {
    // `t` runs 0 to 1 while the volley holds, then 1 to 2 while the mist lets go.
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));
    this.sync(fade);
    if (t <= 1 && this.live > 0) {
      this.needles.slotPosition(0, this.position);
      this.ctx.shake.rumble(settings.hemolance.rumble * settings.global.cameraShake, dt);
    }
  }

  onDestroy(): void {
    this.needles.reset();
    this.mist.reset();
    this.pools.clearMarks();
    this.pools.setVisible(false);
    this.live = 0;
    this.closed = false;
  }

  dispose(): void {
    this.needles.dispose();
    this.mist.dispose();
    this.pools.dispose();
    super.dispose();
  }
}
