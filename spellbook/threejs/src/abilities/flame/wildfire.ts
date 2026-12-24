// Wildfire (the reference's abilities/flame/WildfireAbility.js): spread as a cellular automaton.
// A dart of fire lands in the aimed circle, a handful of cells catch, and from there the fire
// spreads generation by generation across a lattice: skewed by a wind, refusing ground with no
// fuel, throwing the occasional ember over the top, and sometimes catching again behind its own
// front. The scar, the flames, the pall and the light are all reports of the automaton's state.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { clamp, Easing, hash11, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { HullShape, Medium, VolumeHull } from "../../vfx/volume_hull";
import type { Shape } from "../../wesl";
import {
  cellsShape, createCellAttributes, createCellGeometry, flamesShape, syncCells, syncFlames, syncLattice, type Lattice,
} from "../../materials/wildfire";

/** The largest lattice the buffers are built for: 30 by 30 cells. */
const MAX_GRID = 30;
const MAX_CELLS = MAX_GRID * MAX_GRID;

/** Cell states. */
const UNBURNT = 0;
const BURNING = 1;
const SPENT = 2;

/** The eight neighbours as (dx, dy) pairs, orthogonals first. */
const NEIGHBOURS = new Int8Array([1, 0, -1, 0, 0, 1, 0, -1, 1, 1, 1, -1, -1, 1, -1, -1]);
/** 1 / |offset|, so a diagonal's wind term is not √2 times an orthogonal's. */
const NEIGHBOUR_NORM = [1, 1, 1, 1, 0.7071, 0.7071, 0.7071, 0.7071];

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _front = new THREE.Vector3();
const _spot = groundFieldParams();

/** One lattice tap of value noise: a hash, so the map is reproducible per seed. */
function latticeValue(x: number, y: number, seed: number): number {
  return hash11(x * 157.31 + y * 311.7 + seed * 13.7);
}

/** Value noise on the fuel lattice (CPU state: the automaton reads it). */
function fuelNoise(x: number, y: number, seed: number): number {
  const x0 = Math.floor(x);
  const y0 = Math.floor(y);
  const fx = x - x0;
  const fy = y - y0;
  const sx = fx * fx * (3 - 2 * fx);
  const sy = fy * fy * (3 - 2 * fy);
  const n00 = latticeValue(x0, y0, seed);
  const n10 = latticeValue(x0 + 1, y0, seed);
  const n01 = latticeValue(x0, y0 + 1, seed);
  const n11 = latticeValue(x0 + 1, y0 + 1, seed);
  return lerp(lerp(n00, n10, sx), lerp(n01, n11, sx), sy);
}

export default class Wildfire extends Ability {
  private attributes!: { lattice: THREE.InstancedBufferAttribute; state: THREE.InstancedBufferAttribute };
  private cellGeometry!: THREE.InstancedBufferGeometry;
  private flameGeometry!: THREE.InstancedBufferGeometry;
  private cells!: Shape;
  private flames!: Shape;
  private pall!: VolumeHull;
  private scorch!: GroundField;
  private motes!: ParticleSystem;
  private smoke!: ParticleSystem;
  private moteEmitter!: RateEmitter;
  private smokeEmitter!: RateEmitter;
  /** The automaton: each cell's state and the fuel left in it. */
  private state = new Uint8Array(MAX_CELLS);
  private fuel = new Float32Array(MAX_CELLS);
  /** Lattice width for this cast (a count, fixed at spawn), cells in play. */
  private grid = MAX_GRID;
  private cellCount = 0;
  /** Seconds of unspent simulation time. */
  private clock = 0;
  /** Cells burning now and where they are, in lattice coordinates. */
  private burning = 0;
  private centroidX = 0;
  private centroidY = 0;
  private extent = 0;
  private seed = 0;
  private lattice: Lattice = {
    centre: new THREE.Vector3(), forward: new THREE.Vector3(0, 0, 1), sideAxis: new THREE.Vector3(1, 0, 0),
    grid: 24, pitch: 0.4, jitter: 0.06, lift: 0.014, now: 0,
  };

  createShaders(): void {
    this.attributes = createCellAttributes(MAX_CELLS, MAX_GRID);
    this.cellGeometry = createCellGeometry(this.attributes, true);
    this.flameGeometry = createCellGeometry(this.attributes, false);

    this.cells = this.shape(cellsShape(this.cellGeometry));
    this.cells.mesh.renderOrder = 7;
    this.flames = this.shape(flamesShape(this.flameGeometry));
    this.flames.mesh.renderOrder = 12;

    // The haze over the front.
    this.pall = new VolumeHull({ hull: HullShape.CYLINDER, medium: Medium.FLAME, prefix: "pall", maxSteps: 40, renderOrder: 13 });
    this.group.add(this.pall.mesh);

    // Where the spot fires landed.
    this.scorch = new GroundField(this.group, { mode: GroundMode.POCK, marks: 14, additive: false, name: "Wildfire:scorch" });
    this.scorch.setVisible(false);

    this.grid = MAX_GRID;
    this.cellCount = 0;
    this.clock = 0;
    this.burning = 0;
    this.centroidX = 0;
    this.centroidY = 0;
    this.extent = 0;
    this.seed = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Embers off the front.
    this.motes = particles.get("wildfire.motes", { capacity: 2400, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.35 });
    this.motes.uniforms.uDrag.value = 1.2;
    this.motes.uniforms.uEndSize.value = 0.2;
    this.motes.uniforms.uSizeIn.value = 0.05;
    this.motes.uniforms.uFadeIn.value = 0.07;
    this.motes.uniforms.uFadeOut.value = 0.4;

    // The pall off the burnt ground.
    this.smoke = particles.get("wildfire.smoke", { capacity: 2000, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.2 });
    this.smoke.uniforms.uDrag.value = 1.9;
    this.smoke.uniforms.uEndSize.value = 3.4;
    this.smoke.uniforms.uSizeIn.value = 0.12;
    this.smoke.uniforms.uFadeIn.value = 0.18;
    this.smoke.uniforms.uFadeOut.value = 0.32;

    this.moteEmitter = new RateEmitter();
    this.smokeEmitter = new RateEmitter();
  }

  /** Cells burning now. */
  get instanceCount(): number {
    return this.burning;
  }
  get impactDuration(): number {
    return Math.max(0.1, settings.wildfire.holdTime * settings.global.lifetime);
  }
  get fadeDuration(): number {
    return Math.max(0.1, settings.wildfire.smoulderTime);
  }
  /** Fire gutters, on its own clock. */
  lightShimmer(): number {
    const c = settings.wildfire;
    const step = Math.floor(this.age * Math.max(1, c.lightFlickerSpeed));
    const noise = Math.abs(Math.sin(step * 78.233) * 43758.5453) % 1;
    return 1 - saturate(c.lightFlicker) * noise;
  }

  /** Metres between cell centres, now. */
  private pitch(): number {
    return (2 * Math.max(0.2, settings.wildfire.zoneRadius)) / this.grid;
  }

  /** The middle of the zone: the far end of the aimed line. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** Where cell `index` is, as the shaders place it. */
  private cellPoint(index: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.wildfire;
    const pitch = this.pitch();
    const l = this.attributes.lattice.array;
    const half = (this.grid - 1) * 0.5;
    const x = (l[index * 4] - half) * pitch + l[index * 4 + 2] * pitch * c.cellJitter;
    const y = (l[index * 4 + 1] - half) * pitch + l[index * 4 + 3] * pitch * c.cellJitter;
    this.centrePoint(out);
    out.addScaledVector(this.side, x).addScaledVector(this.direction, y);
    out.y = c.cellLift;
    return out;
  }

  /** The wind in the lattice's frame: x across, y downrange. */
  private windX(): number {
    const c = settings.wildfire;
    return Math.sin(c.windAngle) * c.windBias;
  }

  private windY(): number {
    const c = settings.wildfire;
    return Math.cos(c.windAngle) * c.windBias;
  }

  /** Rolls the terrain: two octaves of value noise, clipped to the disc. */
  private rollFuel(): void {
    const c = settings.wildfire;
    const g = this.grid;
    const scale = Math.max(0.2, c.fuelScale) / g;
    for (let y = 0; y < g; y++) {
      for (let x = 0; x < g; x++) {
        const i = y * g + x;
        const u = (x / (g - 1)) * 2 - 1;
        const v = (y / (g - 1)) * 2 - 1;
        if (u * u + v * v > 1) {
          // Nothing to burn outside the circle.
          this.fuel[i] = 0;
          continue;
        }
        const coarse = fuelNoise(x * scale, y * scale, this.seed);
        const fine = fuelNoise(x * scale * 2.7 + 11.3, y * scale * 2.7 - 7.1, this.seed + 3);
        this.fuel[i] = saturate(coarse * 0.68 + fine * 0.32 + c.fuelBias);
      }
    }
  }

  /** Lights a cell, now. */
  private catch(index: number, now: number): void {
    const s = this.attributes.state.array;
    this.state[index] = BURNING;
    s[index * 4 + 1] = this.fuel[index];
    s[index * 4 + 2] = now;
    this.attributes.state.needsUpdate = true;
  }

  /** One generation. `gate` (0..1) closes the spread down without stopping the burn. */
  private generation(now: number, gate: number): void {
    const c = settings.wildfire;
    const g = this.grid;
    const state = this.state;
    const cells = this.attributes.state.array;

    const burnTime = Math.max(0.05, c.burnTime * settings.global.lifetime);
    const spread = saturate(c.spread) * saturate(gate);
    const windX = this.windX();
    const windY = this.windY();
    const floor = c.fuelFloor;

    for (let y = 0; y < g; y++) {
      for (let x = 0; x < g; x++) {
        const i = y * g + x;
        if (state[i] !== BURNING) continue;
        // The generation boundary: a cell lit this generation waits for the next.
        if (cells[i * 4 + 2] === now) continue;

        for (let n = 0; n < 8; n++) {
          const dx = NEIGHBOURS[n * 2];
          const dy = NEIGHBOURS[n * 2 + 1];
          const nx = x + dx;
          const ny = y + dy;
          if (nx < 0 || ny < 0 || nx >= g || ny >= g) continue;

          const j = ny * g + nx;
          if (state[j] === BURNING) continue;

          const fuel = this.fuel[j];
          if (fuel < floor) continue;

          let p = spread * fuel;
          if (n >= 4) p *= c.diagonalBias;
          // Downwind gets a bonus and upwind pays for it.
          p *= 1 + (dx * windX + dy * windY) * NEIGHBOUR_NORM[n];
          if (state[j] === SPENT) {
            if (fuel < c.reburnFloor) continue;
            p *= c.reburnChance;
          }
          if (rand() < p) this.catch(j, now);
        }

        // An ember over the top.
        if (rand() < c.spotChance * saturate(gate)) this.spotFire(x, y, now);

        // Burnt out: what the burn didn't eat stays, to come back over later.
        const burn = Math.max(cells[i * 4 + 1], 0.05) * burnTime;
        if (now - cells[i * 4 + 2] >= burn) {
          state[i] = SPENT;
          this.fuel[i] *= 1 - saturate(c.consume);
        }
      }
    }
  }

  /** An ember carried downwind, landing two to `spotRange` cells away. */
  private spotFire(x: number, y: number, now: number): void {
    const c = settings.wildfire;
    const g = this.grid;
    const windX = this.windX();
    const windY = this.windY();

    const bearing = Math.abs(windX) + Math.abs(windY) < 1e-3 ? rand() * Math.PI * 2 : Math.atan2(windY, windX) + (rand() - 0.5) * 1.7;
    const reach = 2 + Math.floor(rand() * Math.max(1, Math.round(c.spotRange)));
    const nx = Math.round(x + Math.cos(bearing) * reach);
    const ny = Math.round(y + Math.sin(bearing) * reach);
    if (nx < 0 || ny < 0 || nx >= g || ny >= g) return;

    const j = ny * g + nx;
    if (this.state[j] === BURNING || this.fuel[j] < c.fuelFloor) return;
    this.catch(j, now);

    // A scorch where it landed, in fractions of the radius.
    const half = (g - 1) * 0.5;
    this.scorch.mark(clamp((nx - half) / half, -1, 1), clamp((ny - half) / half, -1, 1), frame.uTime.value, 1);
  }

  /** Steps the simulation by real time, only while the clock runs. */
  private step(dt: number, gate: number): void {
    if (dt <= 0) return;
    const step = 1 / Math.max(1, settings.wildfire.tickRate);
    this.clock += dt;
    // Bounded: a huge dt mustn't spend a second catching up.
    let budget = 6;
    while (this.clock >= step && budget-- > 0) {
      this.clock -= step;
      this.generation(this.age, gate);
    }
    if (this.clock > step) this.clock = 0;
  }

  /** Where the fire is, as counts and lattice coordinates. */
  private measureFront(): void {
    const g = this.grid;
    const state = this.state;
    let count = 0;
    let sx = 0;
    let sy = 0;
    for (let i = 0; i < this.cellCount; i++) {
      if (state[i] !== BURNING) continue;
      count++;
      sx += i % g;
      sy += (i / g) | 0;
    }
    this.burning = count;
    if (count === 0) {
      this.extent = 0;
      return;
    }
    this.centroidX = sx / count;
    this.centroidY = sy / count;

    let extent = 0;
    for (let i = 0; i < this.cellCount; i++) {
      if (state[i] !== BURNING) continue;
      const dx = (i % g) - this.centroidX;
      const dy = ((i / g) | 0) - this.centroidY;
      const d = Math.sqrt(dx * dx + dy * dy);
      if (d > extent) extent = d;
    }
    this.extent = extent;
  }

  /** A burning cell picked at random, or -1. */
  private randomBurning(): number {
    if (this.burning <= 0) return -1;
    let pick = Math.floor(rand() * this.burning);
    for (let i = 0; i < this.cellCount; i++) {
      if (this.state[i] !== BURNING) continue;
      if (pick-- <= 0) return i;
    }
    return -1;
  }

  onSpawn(): void {
    const c = settings.wildfire;

    this.moteEmitter.reset();
    this.smokeEmitter.reset();
    this.scorch.clearMarks();
    this.scorch.setVisible(false);

    this.seed = rand() * 100;
    // A count, fixed for the cast.
    this.grid = clamp(Math.round(c.grid), 8, MAX_GRID);
    this.cellCount = this.grid * this.grid;
    this.clock = 0;
    this.burning = 0;
    this.centroidX = (this.grid - 1) * 0.5;
    this.centroidY = (this.grid - 1) * 0.5;
    this.extent = 0;

    const lattice = this.attributes.lattice.array;
    const cells = this.attributes.state.array;
    for (let i = 0; i < MAX_CELLS; i++) {
      lattice[i * 4] = i % this.grid;
      lattice[i * 4 + 1] = (i / this.grid) | 0;
      cells[i * 4 + 1] = 0;
      cells[i * 4 + 2] = -1;
      this.state[i] = UNBURNT;
      this.fuel[i] = 0;
    }
    this.attributes.lattice.needsUpdate = true;
    this.attributes.state.needsUpdate = true;

    this.rollFuel();
    this.sync(1);
    this.castFx();
  }

  private sync(fade: number): void {
    this.centrePoint(_centre);
    this.measureFront();

    this.cellGeometry.instanceCount = this.cellCount;
    this.flameGeometry.instanceCount = this.cellCount;

    const c = settings.wildfire;
    const pitch = this.pitch();
    const l = this.lattice;
    l.centre.copy(_centre);
    l.forward.copy(this.direction);
    l.sideAxis.copy(this.side);
    l.grid = this.grid;
    l.pitch = pitch;
    l.jitter = pitch * c.cellJitter;
    l.lift = c.cellLift;
    l.now = this.age;
    syncLattice(this.cells, l);
    syncLattice(this.flames, l);
    syncCells(this.cells, pitch, fade);
    syncFlames(this.flames, this.windX(), this.windY(), fade);

    this.syncPall(fade);
    this.syncScorch(fade);
    this.syncParticles();
  }

  /** The volume, on the centroid of the burning cells and sized to them. */
  private syncPall(fade: number): void {
    const c = settings.wildfire;
    const g = settings.global;

    if (this.burning <= 0) {
      this.pall.setFade(0).sync(c, g);
      return;
    }

    const pitch = this.pitch();
    const half = (this.grid - 1) * 0.5;
    _front
      .copy(_centre)
      .addScaledVector(this.side, (this.centroidX - half) * pitch)
      .addScaledVector(this.direction, (this.centroidY - half) * pitch);

    // Sized out by its margin, so the flame (not the hull) is the size asked for.
    const k = Math.max(1, c.pallSlack) / Math.max(0.2, 1 - c.pallMargin);
    const radius = Math.max(pitch, (this.extent + 1) * pitch * c.pallSpread);
    const weight = saturate(this.burning / Math.max(1, c.pallCells));

    this.pall
      .place(_front)
      .setSize(radius * k, c.pallHeight * k, radius * k)
      .setFade(fade * weight)
      .sync(c, g);
  }

  /** Where the spot fires landed. */
  private syncScorch(fade: number): void {
    const c = settings.wildfire;
    const g = settings.global;

    _spot.centre = _centre;
    _spot.yaw = Math.atan2(this.direction.x, this.direction.z);
    _spot.height = c.spotHeight;
    _spot.radius = Math.max(0.2, c.zoneRadius);
    _spot.grow = 1;
    _spot.recede = 0;
    _spot.fade = fade;
    _spot.seed = this.seed;

    _spot.edge = c.spotEdge;
    _spot.ragged = c.spotRagged;
    _spot.raggedScale = c.spotRaggedScale;
    _spot.warp = c.spotWarp;

    _spot.relief = c.spotRelief;
    _spot.normalStep = c.spotNormalStep;
    _spot.ambient = c.spotAmbient;
    _spot.wrap = c.spotWrap;
    _spot.specular = c.spotSpecular;
    _spot.gloss = c.spotGloss;
    _spot.parallax = c.spotParallax;

    _spot.depth = c.spotDepth;
    _spot.lift = c.spotLift;
    _spot.markLife = c.spotMarkLife;
    _spot.markRadius = c.spotMarkRadius;

    _spot.additive = false;
    _spot.emissive = c.spotEmissive;
    _spot.opacity = c.spotOpacity;
    _spot.depthFade = c.spotDepthFade;
    _spot.colorBase = c.colorSpotBase;
    _spot.colorEdge = c.colorSpotEdge;
    _spot.colorGlow = c.colorSpotGlow;
    _spot.colorDeep = c.colorSpotDeep;

    _spot.noiseStrength = g.noiseStrength;
    _spot.noiseFrequency = g.noiseFrequency;
    _spot.noiseSpeed = g.noiseSpeed;
    _spot.opacityScale = g.opacity;

    this.scorch.update(_spot);
    this.scorch.setVisible(this.phase !== AbilityPhase.TRAVEL && fade > 0.004);
  }

  private syncParticles(): void {
    const c = settings.wildfire;
    const g = settings.global;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = c.moteGlow * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = 0.35 * g.turbulence;
  }

  /** The dart leaving the hand. */
  private castFx(): void {
    const c = settings.wildfire;
    const g = settings.global;

    _pos.copy(this.origin).addScaledVector(this.direction, c.handForward);
    _pos.y = c.handHeight;

    _emit.position = _pos;
    _emit.radius = 0.18;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.8).setY(0.4).normalize();
    _emit.speed = c.moteSpeed * 3;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.7;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.09;
    _emit.sizeVariance = 0.7;
    _emit.life = c.moteLifetime * 0.6;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.motes.emit(Math.round(18 * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.3 * g.explosionIntensity;
  }

  /** Embers and smoke, born on cells the automaton says are burning. */
  private frontFx(dt: number, scale: number): void {
    const c = settings.wildfire;
    const g = settings.global;
    const time = frame.uTime.value;
    if (this.burning <= 0) return;

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      const pick = this.randomBurning();
      if (pick >= 0) {
        this.cellPoint(pick, _pos);
        _emit.position = _pos;
        _emit.radius = this.pitch() * 0.6;
        _emit.direction = _dir.set(this.windX() * 0.3, 1, this.windY() * 0.3).normalize();
        _emit.speed = c.moteSpeed;
        _emit.speedVariance = 0.85;
        _emit.spread = 0.8;
        _emit.inherit = null;
        _emit.anchor = null;
        _emit.size = 0.07;
        _emit.sizeVariance = 0.7;
        _emit.life = c.moteLifetime;
        _emit.lifeVariance = 0.5;
        _emit.spin = 0;
        _emit.tint = null;
        _emit.time = time;
        this.motes.emit(moteCount, _emit);
      }
    }

    const smokeCount = Math.round(this.smokeEmitter.tick(dt, c.smokeRate * scale) * g.particleCount);
    if (smokeCount > 0) {
      const pick = this.randomBurning();
      if (pick >= 0) {
        this.cellPoint(pick, _pos).setY(0.2);
        _emit.position = _pos;
        _emit.radius = this.pitch() * 1.5;
        _emit.direction = _dir.set(this.windX() * 0.4, 1, this.windY() * 0.4).normalize();
        _emit.speed = c.smokeSpeed;
        _emit.speedVariance = 0.7;
        _emit.spread = 0.9;
        _emit.inherit = null;
        _emit.anchor = null;
        _emit.size = 0.9;
        _emit.sizeVariance = 0.5;
        _emit.life = c.smokeLifetime;
        _emit.lifeVariance = 0.4;
        _emit.spin = 0.4;
        _emit.tint = null;
        _emit.time = time;
        this.smoke.emit(smokeCount, _emit);
      }
    }
  }

  /** The light rides the centroid of what is burning. */
  private placeLight(): void {
    const c = settings.wildfire;
    if (this.burning <= 0) {
      this.centrePoint(this.position);
      this.position.y = c.lightHeight;
      return;
    }
    const pitch = this.pitch();
    const half = (this.grid - 1) * 0.5;
    this.centrePoint(this.position)
      .addScaledVector(this.side, (this.centroidX - half) * pitch)
      .addScaledVector(this.direction, (this.centroidY - half) * pitch);
    this.position.y = c.lightHeight;
  }

  onTravel(dt: number): void {
    this.sync(1);
    // Nothing burns yet; the light rides the dart.
    this.position.y = 0.6;
    this.ctx.shake.rumble(settings.wildfire.rumble * 0.4 * settings.global.cameraShake, dt);
  }

  /** The dart lands: a handful of cells catch, and the automaton takes over. */
  onImpact(): void {
    const c = settings.wildfire;
    const g = settings.global;
    const grid = this.grid;
    const half = (grid - 1) * 0.5;

    this.centrePoint(_centre);

    const seeds = Math.max(1, Math.round(c.seeds));
    for (let s = 0; s < seeds; s++) {
      // The first lands dead centre; the rest scatter.
      const angle = rand() * Math.PI * 2;
      const reach = s === 0 ? 0 : Math.sqrt(rand()) * saturate(c.seedSpread) * half;
      const x = clamp(Math.round(half + Math.cos(angle) * reach), 0, grid - 1);
      const y = clamp(Math.round(half + Math.sin(angle) * reach), 0, grid - 1);
      const i = y * grid + x;
      // A seed ignores the fuel floor: something has to start.
      if (this.fuel[i] <= 0) this.fuel[i] = c.fuelFloor;
      this.catch(i, this.age);
    }

    _pos.copy(_centre).setY(0.35);
    this.ctx.bursts.spawn(BurstMode.FIRE, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.65,
      intensity: c.burstIntensity,
      opacity: 0.8,
      fresnel: 1.4,
      displace: 0.7,
      squash: 0.6,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.ctx.shake.add(c.landShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.landFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.8 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    // The spread is closed down over the second half rather than switched off.
    const gate = t <= 1 ? 1 : 1 - Easing.inQuad(saturate(t - 1));
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1) * 0.85);

    this.step(dt, gate);
    this.sync(fade);
    this.placeLight();
    this.frontFx(dt, fade);
    this.ctx.shake.rumble(settings.wildfire.rumble * fade * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.burning = 0;
    this.cellCount = 0;
    this.clock = 0;
    this.cellGeometry.instanceCount = 0;
    this.flameGeometry.instanceCount = 0;
    this.cells.u.uFade.value = 0;
    this.flames.u.uFade.value = 0;
    this.pall.setFade(0);
    this.scorch.setVisible(false);
    this.scorch.clearMarks();
  }
}
