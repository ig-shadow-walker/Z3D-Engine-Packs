// Geyser (the reference's abilities/tide/GeyserAbility.js): a vent opens, a column stands out of
// it, and the column comes back down as rain.
//
// Four beats. The cast reaches the circle and a pool wells up. The vent blows: a column of water
// stands to `jetHeight` over `chargeTime` and holds at full pressure for `holdTime`, breathing.
// Then the pressure fails: the column collapses over `collapseTime` and, on that frame, the water
// in the air is handed to a hundred drops. They arc over, come down, and each one puts its own
// ripple into the pool it came out of.
//
// The rain is the column: every number it flies on is asked of the FUNNEL tube (`pointAt`,
// `radiusAt`) at the moment of the pressure loss, and the ballistics follow from the inherited
// velocity against `gravity`. There is no rain radius and no flight time setting.
//
// The order matters: column, then pool, then drops, then arrivals. A ripple is measured against
// this frame's pool, and the drops read their launch off the column.
//
// A cast keeps a seed and two timestamps: the vent opening and the pressure failing.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { geyserDropShape, syncGeyserDrop } from "../../materials/geyser_drop";
import { Easing, clamp, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { LiquidMode, LiquidSurface, liquidParams } from "../../vfx/liquid_surface";
import { FlightMode, Projectile, Stagger, projectileParams } from "../../vfx/projectile";
import { Tube, TubePath, type TubeState } from "../../vfx/tube";

const TAU = Math.PI * 2;

/** The most drops (`droplets` is held to it). */
const MAX_DROPS = 128;
/** Samples along the column: FUNNEL wants enough to keep the flare smooth. */
const COLUMN_NODES = 80;
/** Facets round the column's barrel. */
const COLUMN_SIDES = 26;
/** The vent pool's grid resolution. */
const POOL_SEGMENTS = 96;

const _liq = liquidParams();
// The lava terms the module ships on: spring water has no skin, isn't self-lit and has no
// glowing seams.
_liq.crust = 0;
_liq.emissive = 0;
_liq.seamGlow = 0;
_liq.meltGlow = 0;

const _proj = projectileParams();
const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _hit = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);

/** One drop in unit space. The Projectile lays its +Y along the heading, so +Y is the blunt
 * leading end and -Y the point it is drawn out to behind. */
function createDropletGeometry(): THREE.BufferGeometry {
  const c = settings.geyser;
  const facets = clamp(Math.round(c.dropFacets), 4, 24);
  const rings = clamp(Math.round(c.dropRings), 3, 24);
  const taper = Math.max(0, c.dropTaper);
  const pinch = clamp(c.dropPinch, 0, 0.9);

  const levels = rings + 1;
  const radii = new Float32Array(levels);
  let widest = 1e-4;
  for (let i = 0; i < levels; i++) {
    // 0 at the trailing point, 1 at the leading end.
    const u = i / rings;
    const y = -1 + 2 * u;
    // An ellipsoid of revolution, dragged to a point behind and necked aft of the shoulder.
    let r = Math.sqrt(Math.max(0, 1 - y * y));
    r *= Math.pow(u, taper);
    r *= 1 - pinch * Math.exp(-Math.pow((u - 0.34) / 0.22, 2));
    radii[i] = Math.max(r, 0.004);
    if (radii[i] > widest) widest = radii[i];
  }
  // `dropRadius` is then the drop's real half-width.
  const scale = 1 / widest;

  const positions = new Float32Array(levels * facets * 3);
  const indices: number[] = [];
  let write = 0;
  for (let i = 0; i < levels; i++) {
    const y = -1 + (2 * i) / rings;
    const r = radii[i] * scale;
    for (let f = 0; f < facets; f++) {
      const theta = (f / facets) * TAU;
      positions[write++] = Math.cos(theta) * r;
      positions[write++] = y;
      positions[write++] = Math.sin(theta) * r;
    }
  }
  for (let i = 0; i < rings; i++) {
    for (let f = 0; f < facets; f++) {
      const next = (f + 1) % facets;
      const lowNear = i * facets + f;
      const lowFar = i * facets + next;
      const highNear = (i + 1) * facets + f;
      const highFar = (i + 1) * facets + next;
      indices.push(lowNear, highNear, lowFar, lowFar, highNear, highFar);
    }
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  return geometry;
}

export default class Geyser extends Ability {
  private pool!: LiquidSurface;
  private column!: Tube;
  private drops!: Projectile;
  private spray!: ParticleSystem;
  private steam!: ParticleSystem;
  private grit!: ParticleSystem;
  private sprayEmitter!: RateEmitter;
  private steamEmitter!: RateEmitter;
  private gritEmitter!: RateEmitter;
  /** What the column is told each frame: rolls and timestamps only. */
  private state!: TubeState & { origin: THREE.Vector3; target: THREE.Vector3; side: THREE.Vector3 };
  /** Rolled for each cast so two vents don't spit the same pattern. */
  private seed = 0;
  /** The cast's age when the vent opened, or -1. */
  private ventAt = -1;
  /** The cast's age when the pressure failed, or -1. */
  private blowAt = -1;
  /** The pressure loss, once. */
  private blown = false;
  /** Drops drawn last frame. */
  private live = 0;
  /** 0..1 the column's pressure, worked out once a frame in `sync`. */
  private gate = 0;

  createShaders(): void {
    // The vent pool.
    this.pool = new LiquidSurface({ segments: POOL_SEGMENTS, mode: LiquidMode.POOL, depthWrite: true, doubleSide: true, renderOrder: 3, name: "geyser.pool" });
    this.group.add(this.pool.object3D);

    // The column.
    this.column = new Tube({ path: TubePath.FUNNEL, prefix: "jet", nodes: COLUMN_NODES, sides: COLUMN_SIDES, renderOrder: 11 });
    this.group.add(this.column.group);
    this.shapes.push(...this.column.shapes);

    // The rain. The geometry is a factory: the Projectile rebuilds it whenever `shapeKey()` moves.
    this.drops = new Projectile(this, {
      capacity: MAX_DROPS,
      geometry: createDropletGeometry,
      shapeKey: () => {
        const c = settings.geyser;
        return `${Math.round(c.dropFacets)}|${Math.round(c.dropRings)}|${c.dropTaper}|${c.dropPinch}`;
      },
      shape: geyserDropShape,
      trail: true,
      trailNodes: 22,
      trailAdditive: true,
      renderOrder: 6,
      castShadow: false,
    });

    this.state = { origin: new THREE.Vector3(), target: new THREE.Vector3(), side: new THREE.Vector3(), progress: 0, fade: 0, widthFade: 1, seed: 0, time: 0 };
    this.seed = 0;
    this.ventAt = -1;
    this.blowAt = -1;
    this.blown = false;
    this.live = 0;
    this.gate = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // The water shed off the column, and the splash under every landing.
    this.spray = particles.get("geyser.spray", { capacity: 3200, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.3 });
    this.spray.uniforms.uDrag.value = 1.4;
    this.spray.uniforms.uEndSize.value = 0.28;
    this.spray.uniforms.uSizeIn.value = 0.05;
    this.spray.uniforms.uFadeIn.value = 0.05;
    this.spray.uniforms.uFadeOut.value = 0.45;

    // The boil: not additive, so it hides the column behind it.
    this.steam = particles.get("geyser.steam", { capacity: 1800, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.steam.uniforms.uDrag.value = 1.9;
    this.steam.uniforms.uEndSize.value = 3.0;
    this.steam.uniforms.uSizeIn.value = 0.14;
    this.steam.uniforms.uFadeIn.value = 0.2;
    this.steam.uniforms.uFadeOut.value = 0.32;

    // What the vent tears out of the floor with the water.
    this.grit = particles.get("geyser.grit", { capacity: 1200, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.grit.uniforms.uDrag.value = 0.35;
    this.grit.uniforms.uEndSize.value = 0.6;
    this.grit.uniforms.uFadeOut.value = 0.65;

    this.sprayEmitter = new RateEmitter();
    this.steamEmitter = new RateEmitter();
    this.gritEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.live;
  }

  /** The vent runs for the whole of the impact. */
  get impactDuration(): number {
    return Math.max(0.1, settings.geyser.lifetime * settings.global.lifetime);
  }

  /** The pool settling once the rain is down. */
  get fadeDuration(): number {
    return Math.max(0.1, settings.geyser.fadeTime);
  }

  /** The centre of the footprint, the far end of the aimed line. */
  private ventPoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** Seconds since the vent opened (-1 before). Measured across the phase boundary, because
   * `chargeTime + holdTime` can be dragged past `lifetime`. */
  private runElapsed(): number {
    if (this.ventAt < 0) return -1;
    return this.age - this.ventAt;
  }

  /** 0..1 how far the column has stood up. */
  private rise(): number {
    const elapsed = this.runElapsed();
    if (elapsed < 0) return 0;
    return Easing.outCubic(saturate(elapsed / Math.max(0.02, settings.geyser.chargeTime)));
  }

  /** 0..1 how far the column has fallen back in since it lost pressure. */
  private collapse(): number {
    if (!this.blown) return 0;
    return saturate((this.age - this.blowAt) / Math.max(0.05, settings.geyser.collapseTime));
  }

  /** 0..1 the pressure in the column now: the surge breathes the height, the width and every
   * rate the vent throws at. */
  private pressure(): number {
    const c = settings.geyser;
    const elapsed = this.runElapsed();
    if (elapsed < 0) return 0;
    const breathe = 1 + c.surge * Math.sin(elapsed * TAU * c.surgeRate);
    return saturate(this.rise() * (1 - Easing.inCubic(this.collapse())) * breathe);
  }

  /** 0..1 the pressure the column had on the frame it failed, from the two timestamps and the
   * live `chargeTime` (dragging the charge re-throws the rain in the air). */
  private blowPressure(): number {
    if (!this.blown) return 0;
    const elapsed = Math.max(0, this.blowAt - this.ventAt);
    return Easing.outCubic(saturate(elapsed / Math.max(0.02, settings.geyser.chargeTime)));
  }

  /** 0..1 how far the pool has welled up. */
  private fill(): number {
    const c = settings.geyser;
    if (this.phase === AbilityPhase.TRAVEL) return saturate(c.preFill) * this.u;
    const open = Easing.outCubic(saturate(this.runElapsed() / Math.max(0.02, c.ventRise)));
    return lerp(saturate(c.preFill), 1, open);
  }

  onSpawn(): void {
    this.sprayEmitter.reset();
    this.steamEmitter.reset();
    this.gritEmitter.reset();

    this.seed = rand() * 100;
    this.ventAt = -1;
    this.blowAt = -1;
    this.blown = false;
    this.live = 0;
    this.gate = 0;

    this.pool.reset();
    this.pool.visible = true;
    this.drops.reset();
    this.drops.roll(this.seed);
    this.column.visible = false;

    this.sync();
  }

  /** The column, the pool and the rain from the live settings, in that order. */
  private sync(): void {
    const c = settings.geyser;
    const g = settings.global;

    const pressure = this.pressure();
    this.gate = pressure;
    this.ventPoint(_centre);

    // The column: from the vent up to whatever it has reached, retracting from the head down
    // as it falls in.
    const state = this.state;
    state.origin.copy(_centre);
    state.origin.y = c.poolHeight + c.jetBase;
    state.target.copy(state.origin);
    state.target.y = state.origin.y + Math.max(0.1, c.jetHeight);
    state.side.copy(this.side);
    state.progress = this.rise() * (1 - Easing.inCubic(this.collapse()));
    state.fade = this.phase === AbilityPhase.TRAVEL ? 0 : saturate(pressure * 1.4);
    state.widthFade = lerp(1, Math.max(0.01, c.jetTaper), this.collapse());
    state.seed = this.seed;
    state.time = Math.max(0, this.runElapsed());
    this.column.sync(c, state, g);
    this.column.visible = (state.fade as number) > 0.002 && (state.progress as number) > 0.002;

    // The pool.
    _pos.copy(_centre);
    _pos.y = c.poolHeight;
    this.pool.setPlacement(_pos, this.direction, _up);

    _liq.sizeX = c.zoneRadius * 2;
    _liq.sizeZ = c.zoneRadius * 2;
    _liq.fill = this.fill();
    _liq.round = c.round;
    _liq.edgeSoft = c.edgeSoft;
    _liq.edgeNoise = c.edgeNoise;
    _liq.edgeScale = c.edgeScale;
    _liq.seed = this.seed;
    _liq.opacity = c.poolOpacity * g.opacity;
    _liq.contactFade = c.contactFade;

    _liq.waveAmpA = c.waveAmpA;
    _liq.waveAmpB = c.waveAmpB;
    _liq.waveAmpC = c.waveAmpC;
    _liq.waveAmpD = c.waveAmpD;
    _liq.waveLengthA = c.waveLengthA;
    _liq.waveLengthB = c.waveLengthB;
    _liq.waveLengthC = c.waveLengthC;
    _liq.waveLengthD = c.waveLengthD;
    _liq.waveSpeedA = c.waveSpeedA;
    _liq.waveSpeedB = c.waveSpeedB;
    _liq.waveSpeedC = c.waveSpeedC;
    _liq.waveSpeedD = c.waveSpeedD;
    _liq.waveAngleA = c.waveAngleA;
    _liq.waveAngleB = c.waveAngleB;
    _liq.waveAngleC = c.waveAngleC;
    _liq.waveAngleD = c.waveAngleD;
    _liq.steepness = c.steepness;

    _liq.chop = c.chop;
    _liq.chopScale = c.chopScale * g.noiseFrequency;
    _liq.chopSpeed = c.chopSpeed * g.noiseSpeed;
    _liq.detail = c.detail;
    _liq.detailScale = c.detailScale * g.noiseFrequency;
    _liq.detailSpeed = c.detailSpeed * g.noiseSpeed;

    _liq.rippleAmp = c.rippleAmp;
    _liq.rippleSpeed = c.rippleSpeed;
    _liq.rippleLength = c.rippleLength;
    _liq.rippleWidth = c.rippleWidth;
    _liq.rippleDecay = c.rippleDecay;
    _liq.rippleSpread = c.rippleSpread;

    _liq.flowAngle = c.flowAngle;
    _liq.flowSpeed = c.flowSpeed;
    // The boil is the vent's own outflow: it lives and dies with the pressure.
    _liq.flowRadial = c.flowRadial * (0.25 + 0.75 * pressure);
    _liq.flowRadialFall = c.flowRadialFall;
    _liq.flowEddy = c.flowEddy;
    _liq.flowEddyScale = c.flowEddyScale * g.noiseFrequency;
    _liq.flowEddySpeed = c.flowEddySpeed * g.noiseSpeed;
    _liq.flowGravity = c.flowGravity;

    _liq.foam = c.foam;
    _liq.foamScale = c.foamScale * g.noiseFrequency;
    _liq.foamSharp = c.foamSharp;
    _liq.foamCrest = c.foamCrest;
    _liq.foamSpeed = c.foamSpeed;

    _liq.poolDepth = c.poolDepth;
    _liq.depthTint = c.depthTint;
    _liq.translucency = c.translucency;
    _liq.ambient = c.ambient;
    _liq.specular = c.specular;
    _liq.shininess = c.shininess;
    _liq.fresnel = c.fresnel * g.fresnel;
    _liq.envIntensity = c.envIntensity;
    _liq.skyIntensity = c.skyIntensity;
    _liq.glow = c.poolGlow * g.glow;
    _liq.normalEps = c.normalEps;

    _liq.colorDeep = c.colorDeep;
    _liq.colorShallow = c.colorShallow;
    _liq.colorFoam = c.colorFoam;
    _liq.colorSpec = c.colorSpec;
    _liq.colorSky = c.colorSky;

    this.pool.update(this.age, _liq);
    this.pool.visible = _liq.fill > 0.001 && _liq.opacity > 0.001;

    // The rain.
    this.syncRain();

    // The particle systems.
    this.spray.setGradient(getColor(c.colorSprayA), getColor(c.colorSprayB), getColor(c.colorSprayC), getColor(c.colorSprayD));
    this.spray.uniforms.uGravity.value.set(0, c.sprayGravity, 0);
    this.spray.uniforms.uSizeScale.value = c.spraySize * g.particleSize * 7;
    this.spray.uniforms.uLifeScale.value = c.sprayLifetime * 0.5 * g.particleLifetime;
    this.spray.uniforms.uSpeedScale.value = g.particleSpeed;
    this.spray.uniforms.uOpacity.value = g.opacity;
    this.spray.uniforms.uGlow.value = c.poolGlow * 0.7 * g.glow;
    this.spray.uniforms.uTurbulence.value = c.sprayTurbulence * g.turbulence;

    this.steam.setGradient(getColor(c.colorSteamA), getColor(c.colorSteamB), getColor(c.colorSteamC), getColor(c.colorSteamD));
    this.steam.uniforms.uGravity.value.set(0, c.steamRise, 0);
    this.steam.uniforms.uSizeScale.value = c.steamSize * g.particleSize;
    this.steam.uniforms.uLifeScale.value = c.steamLifetime * 0.5 * g.particleLifetime;
    this.steam.uniforms.uSpeedScale.value = c.steamSpeed * g.particleSpeed;
    this.steam.uniforms.uOpacity.value = c.steamOpacity * g.opacity;
    this.steam.uniforms.uTurbulence.value = 0.4 * g.turbulence;

    this.grit.setGradient(getColor(c.colorGritA), getColor(c.colorGritB), getColor(c.colorGritC), getColor(c.colorGritD));
    this.grit.uniforms.uGravity.value.set(0, c.gritGravity, 0);
    this.grit.uniforms.uSizeScale.value = c.gritSize * g.particleSize * 7;
    this.grit.uniforms.uLifeScale.value = c.gritLifetime * 0.5 * g.particleLifetime;
    this.grit.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grit.uniforms.uOpacity.value = g.opacity;

    // The light: over the cast while it travels, then riding the column.
    if (this.phase === AbilityPhase.TRAVEL) {
      this.pointAt(this.u, this.position);
      this.position.y = c.poolHeight;
    } else {
      this.column.pointAt(saturate(c.lightRide), this.position);
      this.position.y += c.lightHeight;
    }
  }

  /** The whole flight, asked of the column: the launch is `pointAt` and `radiusAt`, the
   * ballistics the inherited velocity against `gravity`. */
  private syncRain(): void {
    const c = settings.geyser;
    const g = settings.global;

    const gravity = Math.max(0.05, c.gravity);
    const seedAt = saturate(c.seedAt);

    // Where the water tears off and how wide the column is there. The collapse taper is divided
    // back out: the rain left a column still at full width.
    this.column.pointAt(seedAt, _pos);
    const headY = _pos.y;
    const seedRadius = this.column.radiusAt(seedAt) / Math.max(this.state.widthFade as number, 1e-3);

    // What it is doing then: up, and around.
    const rise = Math.max(0, c.columnSpeed * this.blowPressure());
    const apex = (rise * rise) / (2 * gravity);
    const drop = Math.max(0.05, headY - c.poolHeight + apex);
    const flight = Math.max(0.05, rise / gravity + Math.sqrt((2 * drop) / gravity));
    const swirl = TAU * Math.abs(c.jetSpin) * seedRadius * c.swirlCarry;

    _proj.mode = FlightMode.FALL;
    _proj.stagger = Stagger.HASH;
    _proj.count = this.blown ? Math.min(MAX_DROPS, Math.round(c.droplets)) : 0;
    _proj.radius = c.dropRadius;
    _proj.sizeJitter = c.dropSizeJitter * g.randomness;
    _proj.stretch = c.dropStretch;
    _proj.align = c.dropAlign;
    _proj.spin = c.dropSpin;
    _proj.flash = c.dropFlash;

    // FALL leaves from `origin - direction * skyBack ± scatter` at `skyHeight`: no setback, the
    // plume stands over the vent.
    _proj.skyBack = 0;
    _proj.skyHeight = headY;
    _proj.skyScatter = seedRadius;

    _proj.landHeight = c.poolHeight;
    _proj.landInZone = true;
    // The ring: water on the rim is thrown outward for the whole flight.
    _proj.zoneRadius = seedRadius + (swirl + c.spreadSpeed) * flight;
    _proj.zoneBias = Math.max(0.05, c.dropRingBias);

    _proj.pathCurve = c.dropPathCurve;
    _proj.apex = apex;
    _proj.apexCurve = c.dropApexCurve;
    // A ballistic drop doesn't weave.
    _proj.weaveSide = 0;
    _proj.weaveUp = 0;

    _proj.flightTime = flight;
    _proj.speedJitter = c.dropSpeedJitter;
    _proj.lead = c.dropLead;
    _proj.window = c.dropWindow;
    _proj.fillBias = c.dropFillBias;
    _proj.fillScatter = c.dropFillScatter;
    _proj.hashCell = c.dropHashCell;
    _proj.linger = c.dropLinger;
    _proj.sink = c.dropSink;

    _proj.trailSpan = c.trailSpan;
    _proj.trailBurn = c.trailBurn;
    _proj.trailWidth = c.trailWidth;
    _proj.trailTaper = c.trailTaper;
    _proj.trailLift = c.trailLift;
    _proj.trailOpacity = c.trailOpacity * g.opacity;
    _proj.trailGlow = c.trailGlow * g.glow;
    _proj.trailCore = c.trailCore;
    _proj.trailHeadBias = c.trailHeadBias;
    _proj.trailNoise = c.trailNoise * g.turbulence;
    _proj.trailNoiseScale = c.trailNoiseScale * g.noiseFrequency;
    _proj.trailNoiseSpeed = c.trailNoiseSpeed * g.noiseSpeed;
    _proj.trailSoftFade = c.trailSoftFade;

    syncGeyserDrop(this.drops.shape!);
    this.drops.setTrailColors(c.colorTrailA, c.colorTrailB, c.colorTrailC, c.colorTrailD);
    this.drops.syncGeometry();

    // A centimetre of line keeps the landing disc on the water it came out of.
    _pos.copy(_centre);
    _pos.y = c.poolHeight;
    this.drops.setBasis(_pos, this.direction, this.side, 0.01);
    // Drop time starts when the pressure fails.
    this.drops.update(this.blown ? Math.max(0, this.age - this.blowAt) : 0, _proj);
    this.live = this.drops.count;

    // The arrivals, straight after the update.
    for (let i = 0; i < this.drops.arrivalCount; i++) {
      const index = this.drops.arrivals[i];
      this.drops.landPoint(index, _hit);
      this.pool.rippleAtWorld(_hit, c.rippleStrength, this.age);
      this.splashFx(_hit);
    }
  }

  /** A point on the column's surface at height fraction `t`. */
  private columnPoint(t: number, out: THREE.Vector3): THREE.Vector3 {
    const radius = this.column.radiusAt(t);
    const bearing = rand() * TAU;
    this.column.pointAt(t, out);
    out.x += Math.cos(bearing) * radius;
    out.z += Math.sin(bearing) * radius;
    return out;
  }

  /** Spray, steam and grit while the vent runs. */
  private ventFx(dt: number): void {
    const c = settings.geyser;
    const g = settings.global;
    const time = frame.uTime.value;
    const gate = this.gate;

    const sprayCount = Math.round(this.sprayEmitter.tick(dt, c.sprayRate * gate) * g.particleCount);
    if (sprayCount > 0) {
      // Off the barrel, crowded towards the head where the column is widest.
      const t = Math.sqrt(rand());
      this.columnPoint(t, _pos);
      _emit.position = _pos;
      _emit.radius = this.column.radiusAt(t) * 0.35;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.spraySpeed * lerp(1.2, 0.45, t);
      _emit.speedVariance = 0.8;
      _emit.spread = lerp(0.25, 0.9, t);
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = c.spraySize;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sprayLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.spray.emit(sprayCount, _emit);
    }

    // Steam keeps coming off the pool after the column has gone: gated on the pool.
    const steamGate = this.fill();
    const steamCount = Math.round(this.steamEmitter.tick(dt, c.steamRate * steamGate) * g.particleCount);
    if (steamCount > 0) {
      const bearing = rand() * TAU;
      const radius = c.zoneRadius * steamGate * Math.sqrt(rand());
      _pos.set(_centre.x + Math.cos(bearing) * radius, c.poolHeight, _centre.z + Math.sin(bearing) * radius);
      _emit.position = _pos;
      _emit.radius = c.zoneRadius * 0.3;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.steamSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.95;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = c.steamSize;
      _emit.sizeVariance = 0.5;
      _emit.life = c.steamLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.3;
      _emit.tint = null;
      _emit.time = time;
      this.steam.emit(steamCount, _emit);
    }

    const gritCount = Math.round(this.gritEmitter.tick(dt, c.gritRate * gate) * g.particleCount);
    if (gritCount > 0) {
      this.columnPoint(0.04, _pos);
      _emit.position = _pos;
      _emit.radius = this.column.skirtRadius * 0.6;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.gritSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 0.35;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = c.gritSize;
      _emit.sizeVariance = 0.7;
      _emit.life = c.gritLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 9;
      _emit.tint = null;
      _emit.time = time;
      this.grit.emit(gritCount, _emit);
    }
  }

  /** The little crown one drop throws where it goes back in. */
  private splashFx(point: THREE.Vector3): void {
    const c = settings.geyser;
    const g = settings.global;
    const count = Math.round(c.splashPerDrop * g.particleCount);
    if (count <= 0) return;
    _emit.position = point;
    _emit.radius = c.dropRadius * 1.6;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.spraySpeed * 0.5;
    _emit.speedVariance = 0.9;
    // Wide and shallow: a splash leaves sideways.
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = c.spraySize * 0.7;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sprayLifetime * 0.6;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.spray.emit(count, _emit);
  }

  onTravel(dt: number): void {
    this.sync();
    this.ventFx(dt);
  }

  onImpact(): void {
    const c = settings.geyser;
    const g = settings.global;
    const time = frame.uTime.value;

    // The first of the two timestamps.
    this.ventAt = this.age;

    this.ventPoint(_centre);
    _pos.copy(_centre);
    _pos.y = c.poolHeight;

    // The shell of spray as the vent lets go.
    this.ctx.bursts.spawn(BurstMode.WATER, _pos, {
      radius: c.burstSize * 0.2,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.7,
      intensity: c.burstIntensity,
      opacity: 0.85,
      fresnel: 1.7,
      displace: 0.6,
      squash: 0.6,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring across the floor.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _centre, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.6,
      width: 0.06,
      intensity: 1.0,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    // Wet stone outside the waterline: evenly spaced with a jittered bearing.
    const marks = Math.max(0, Math.round(c.wetMarks));
    for (let i = 0; i < marks; i++) {
      const bearing = ((i + randRange(-0.35, 0.35)) / marks) * TAU;
      const radius = c.zoneRadius * randRange(0.9, 1.3);
      _pos.set(_centre.x + Math.cos(bearing) * radius, 0, _centre.z + Math.sin(bearing) * radius);
      this.ctx.decals.spawn(DecalType.FOAM, _pos, {
        radius: c.wetRadius * randRange(0.7, 1.3),
        life: c.wetLife,
        intensity: c.wetIntensity,
        colorA: getColor(c.colorWet),
        colorB: getColor(c.colorWetEdge),
        height: 0.012,
      });
    }

    // The first throw out of the bore.
    _pos.copy(_centre);
    _pos.y = c.poolHeight;
    _emit.position = _pos;
    _emit.radius = c.zoneRadius * 0.18;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.spraySpeed * 2.2;
    _emit.speedVariance = 0.9;
    _emit.spread = 0.5;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = c.spraySize * 1.2;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sprayLifetime * 1.3;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.spray.emit(Math.round(70 * g.particleCount), _emit);

    _emit.speed = c.gritSpeed * 1.5;
    _emit.spread = 0.6;
    _emit.size = c.gritSize * 1.3;
    _emit.life = c.gritLifetime;
    _emit.spin = 11;
    this.grit.emit(Math.round(40 * g.particleCount), _emit);

    this.ctx.shake.add(c.ventShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.ventFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.9 * g.explosionIntensity;
  }

  /** The pressure fails. All it keeps is a timestamp: the rain is re-derived every frame. */
  private blow(): void {
    const c = settings.geyser;
    const g = settings.global;

    this.blown = true;
    this.blowAt = this.age;

    // The head of the column bursting as it stops being held up.
    const seedAt = saturate(c.seedAt);
    this.column.pointAt(seedAt, _pos);
    const headRadius = this.column.radiusAt(seedAt);
    this.ctx.bursts.spawn(BurstMode.WATER, _pos, {
      radius: headRadius,
      endRadius: c.burstSize * 1.3 * g.explosionIntensity,
      life: 0.65,
      intensity: c.burstIntensity * 0.8,
      opacity: 0.75,
      fresnel: 1.9,
      displace: 0.7,
      squash: 0.75,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    _emit.position = _pos;
    _emit.radius = headRadius;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.spraySpeed * 1.4;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = c.spraySize;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sprayLifetime * 1.2;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.spray.emit(Math.round(60 * g.particleCount), _emit);
  }

  /** Impact and fade are one beat: every clock here runs off the two timestamps. */
  onFade(dt: number, _t: number): void {
    const c = settings.geyser;
    if (!this.blown && this.runElapsed() >= c.chargeTime + c.holdTime) this.blow();

    this.sync();
    this.ventFx(dt);
    // The ground shakes while the column stands on it.
    this.ctx.shake.rumble(c.rumble * this.gate * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.live = 0;
    this.gate = 0;
    this.blown = false;
    this.ventAt = -1;
    this.blowAt = -1;
    this.drops.reset();
    this.pool.reset();
    this.pool.visible = false;
    this.column.visible = false;
  }

  dispose(): void {
    this.pool.dispose();
    this.column.dispose();
    this.drops.dispose();
    super.dispose();
  }
}
