// Hive Column: a tower of comb that is built in front of you.
//
// Four beats: a scent runner races out along the aimed line, dragging dust off the floor; at the
// impact one seed cell is laid and the colony works outward from it on a stagger, cell by cell,
// climbing into layers, while a mat of wax charges across the floor underneath; the tower stands,
// its recesses lit; through the fade it withdraws into the floor in the order it was built,
// throwing the chips it was made of.
//
// The comb is a LatticeGrowth; this file owns the beats, the palette and the feedback. Each frame
// it works out which cells have landed, and every newly landed cell throws its own puff of wax
// and, sometimes, a chip. The wax mat's front is the largest lattice radius a landed cell has
// reached, so the charge on the floor stops where the comb above it stops.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, clamp, hash11, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { LatticeGrowth, latticeGrowthParams } from "../../vfx/colony";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";

/** The most comb cells: `cells` is held to it. */
const MAX_CELLS = 240;

/** The most freshly landed cells that may each throw a puff of wax in one frame: a cap for when
 * the clock jumps, not a rate. */
const MAX_LANDINGS_PER_FRAME = 6;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _hand = new THREE.Vector3();

export default class Hivecolumn extends Ability {
  private comb!: LatticeGrowth;
  /** The comb's params, filled from the settings every frame. */
  private lattice = latticeGrowthParams();
  /** The wax the tower is seated on: its front crosses the lattice, cell by cell. */
  private mat!: GroundField;
  private matParams = groundFieldParams();
  private matCentre = new THREE.Vector3();
  private motes!: ParticleSystem;
  private dust!: ParticleSystem;
  private chips!: ParticleSystem;
  private moteEmitter!: RateEmitter;
  private dustEmitter!: RateEmitter;
  /** Casts so far (wrapped): only used to roll a seed. */
  private casts = 0;
  /** The growth's dice, rolled again every cast. */
  private seed = 0;
  /** How many landings have already been given feedback. */
  private landed = 0;
  /** The largest lattice radius a landed cell has reached, in lattice units. */
  private reachUnits = 0;
  /** The collapse has fired. */
  private collapsed = false;

  createShaders(): void {
    // The recess is deeper than the module's default: what says hive is the rim being dark
    // against a hole with something glowing at the bottom of it.
    this.comb = new LatticeGrowth(this, { capacity: MAX_CELLS, sides: 6, wall: 0.24, recess: 0.66, renderOrder: 2 });
    this.mat = new GroundField(this.group, { mode: GroundMode.LATTICE, additive: false, renderOrder: 6, name: "HiveWaxMat" });
    this.matParams.centre = this.matCentre;

    this.casts = 0;
    this.seed = 0;
    this.landed = 0;
    this.reachUnits = 0;
    this.collapsed = false;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Wax motes: warm air with flecks in it.
    this.motes = particles.get("hivecolumn.motes", { capacity: 2200, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 1.8;
    this.motes.uniforms.uEndSize.value = 0.4;
    this.motes.uniforms.uSizeIn.value = 0.08;
    this.motes.uniforms.uFadeIn.value = 0.1;
    this.motes.uniforms.uFadeOut.value = 0.42;

    // Dry dust off the floor the tower is pushing through: it covers the comb behind it.
    this.dust = particles.get("hivecolumn.dust", { capacity: 1500, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.dust.uniforms.uDrag.value = 2.1;
    this.dust.uniforms.uEndSize.value = 2.5;
    this.dust.uniforms.uSizeIn.value = 0.13;
    this.dust.uniforms.uFadeIn.value = 0.18;
    this.dust.uniforms.uFadeOut.value = 0.32;

    // Chips of comb, lit: the only solid matter in the cast.
    this.chips = particles.get("hivecolumn.chips", { capacity: 1200, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.chips.uniforms.uDrag.value = 0.3;
    this.chips.uniforms.uEndSize.value = 0.7;
    this.chips.uniforms.uFadeOut.value = 0.65;

    this.moteEmitter = new RateEmitter();
    this.dustEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.comb.count;
  }

  /** Cells the colony may try for this frame. */
  private cellCount(): number {
    return clamp(Math.round(settings.hivecolumn.cells), 1, MAX_CELLS);
  }

  /** Seconds from the seed cell being laid to the last cell settling: more cells buy a longer
   * build, not a faster one. */
  private buildTime(): number {
    const c = settings.hivecolumn;
    return this.cellCount() * Math.max(0.001, c.stagger) + Math.max(0.03, c.growTime) + c.buildPad;
  }

  /** Build, then stand. */
  get impactDuration(): number {
    const c = settings.hivecolumn;
    return Math.max(0.2, (this.buildTime() + c.holdTime) * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.2, settings.hivecolumn.collapseTime);
  }

  /** The footprint, in metres: what the aim circle measured out. */
  private get radius(): number {
    return Math.max(0.05, settings.hivecolumn.zoneRadius);
  }

  /** Seconds since the seed cell was laid. */
  private combAge(): number {
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    if (this.phase === AbilityPhase.IMPACT) return this.impactTime;
    return this.impactDuration + this.fadeTime;
  }

  /** 1 while the tower stands, easing to 0 as it withdraws. */
  private retract(): number {
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    if (this.phase !== AbilityPhase.FADE) return 1;
    const c = settings.hivecolumn;
    return 1 - Easing.inCubic(saturate(this.fadeTime / Math.max(0.05, c.collapseTime)));
  }

  /** How many cells have landed, 0..count, from the clock alone. The `growTime * 0.55` bias is
   * where a cell reads as having arrived: a puff fired on the first frame of its ramp would come
   * off a cell still buried in the floor. */
  private landedCount(): number {
    const c = settings.hivecolumn;
    const t = this.combAge() - Math.max(0.03, c.growTime) * 0.55;
    if (t < 0) return 0;
    return clamp(Math.floor(t / Math.max(0.001, c.stagger)) + 1, 0, this.comb.count);
  }

  /** The middle of the circle: the far end of the aimed line. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** Where the cast leaves the caster. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.hivecolumn;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** Metres from the floor to the crown of the tower. */
  private towerHeight(): number {
    const c = settings.hivecolumn;
    return c.baseY + c.heightPeak + Math.max(0, Math.round(c.layers) - 1) * c.layerHeight;
  }

  /** The comb gutters like something alive. */
  lightShimmer(): number {
    const c = settings.hivecolumn;
    return 1 - saturate(c.lightPulse) * 0.5 * (1 - Math.cos(this.age * c.lightPulseRate));
  }

  onSpawn(): void {
    this.moteEmitter.reset();
    this.dustEmitter.reset();
    this.landed = 0;
    this.reachUnits = 0;
    this.collapsed = false;

    // The seed has to change every cast: the comb only grows again when its structure changes.
    // A counter times the golden ratio keeps consecutive casts apart; the random term keeps two
    // casts from laying out the same tower.
    this.casts = (this.casts + 1) & 4095;
    this.seed = this.casts * 0.6180339887 + rand() * 0.5;

    this.sync();
    this.muzzleFx();
  }

  /** The lattice's params from the settings. */
  private fillLattice(): void {
    const c = settings.hivecolumn;
    const g = settings.global;
    const p = this.lattice;

    // The structure: changing any of these grows the colony again.
    p.cells = this.cellCount();
    p.seed = this.seed;
    p.drift = c.drift;
    p.refuse = c.refuse;
    p.climb = c.climb;
    p.outward = c.outward;
    p.layers = c.layers;

    // The metres.
    p.pitch = c.pitch;
    p.cellRadius = c.cellRadius;
    p.sizeJitter = c.sizeJitter * g.randomness;
    p.heightBase = c.heightBase;
    p.heightPeak = c.heightPeak;
    p.heightFalloff = c.heightFalloff;
    p.layerHeight = c.layerHeight;
    p.baseY = c.baseY;
    p.rise = c.rise;

    // The clock.
    p.stagger = c.stagger;
    p.growTime = c.growTime;
    p.overshoot = c.overshoot;
    p.retract = this.retract();

    // The surface.
    p.tintRadius = c.tintRadius;
    p.tintJitter = c.tintJitter * g.randomness;
    p.wrap = c.combWrap;
    p.rimPow = c.rimPow;
    p.rimGain = c.rimGain * g.shaderIntensity;
    p.sheenPow = c.sheenPow;
    p.sheenGain = c.sheenGain * g.shaderIntensity;
    p.coreGlow = c.coreGlow * g.shaderIntensity;
    p.flashGain = c.flashGain;
    p.glow = c.combGlow * g.glow;

    p.combA = c.colorCombA;
    p.combB = c.colorCombB;
    p.combC = c.colorCombC;
    p.combD = c.colorCombD;
    p.coreColor = c.colorCombCore;
    p.rimColor = c.colorCombRim;
    p.sheenColor = c.colorCombSheen;
    p.flashColor = c.colorCombFlash;
  }

  /** The wax mat's params. `grow` is not a clock: it is the colony's own reach in metres over the
   * mat's radius, so the charge on the floor stops where the comb above it stops. */
  private fillMat(): void {
    const c = settings.hivecolumn;
    const g = settings.global;
    const p = this.matParams;
    const R = this.radius * c.floorRadius;

    this.centrePoint(this.matCentre);
    p.radius = R;
    p.height = c.floorHeight;
    p.seed = this.seed;
    p.grow = saturate((this.reachUnits * c.pitch) / Math.max(0.05, R));
    p.recede = 0;
    p.fade = this.retract();

    p.edge = c.floorEdge;
    p.ragged = c.floorRagged;
    p.raggedScale = c.floorRaggedScale;
    p.warp = c.floorWarp;

    p.relief = c.floorRelief;
    p.ambient = c.floorAmbient;
    p.wrap = c.floorWrap;
    p.specular = c.floorSpecular;
    p.gloss = c.floorGloss;
    p.parallax = c.floorParallax;

    p.cell = c.floorCell;
    p.seam = c.floorSeam;
    p.thickness = c.floorThickness;
    p.lift = c.floorLift;
    p.depth = c.floorDepth;
    p.detail = c.floorDetail;
    p.sharp = c.floorSharp;
    p.speed = c.floorSpeed;

    p.additive = false;
    p.emissive = c.floorEmissive * g.shaderIntensity;
    p.opacity = c.floorOpacity;
    p.depthFade = c.floorDepthFade;
    p.colorBase = c.colorFloorBase;
    p.colorEdge = c.colorFloorEdge;
    p.colorGlow = c.colorFloorGlow;
    p.colorDeep = c.colorFloorDeep;

    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;
  }

  /** The comb, the mat and the three particle systems from the settings. The order matters: the
   * comb is grown before the ledger walks it (the landed count is held to the comb's count), and
   * the ledger runs before the mat is filled (the mat's front is the reach the ledger just
   * recorded). */
  private sync(): void {
    const c = settings.hivecolumn;
    const g = settings.global;

    this.centrePoint(_centre);

    this.fillLattice();
    this.comb.setPlacement(_centre, this.direction);
    this.comb.update(this.combAge(), this.lattice);

    this.walkLandings();

    this.fillMat();
    this.mat.setVisible(this.matParams.fade > 0 && this.matParams.grow > 0);
    this.mat.update(this.matParams);

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = c.moteGlow * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = c.dustSpeed * g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = 0.35 * g.turbulence;

    this.chips.setGradient(getColor(c.colorChipA), getColor(c.colorChipB), getColor(c.colorChipC), getColor(c.colorChipD));
    this.chips.uniforms.uGravity.value.set(0, c.chipGravity, 0);
    this.chips.uniforms.uSizeScale.value = c.chipSize * g.particleSize * 7;
    this.chips.uniforms.uLifeScale.value = c.chipLifetime * 0.5 * g.particleLifetime;
    this.chips.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chips.uniforms.uOpacity.value = g.opacity;
  }

  /** The puff at the caster's hand as the runner leaves it. */
  private muzzleFx(): void {
    const c = settings.hivecolumn;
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
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.65).setY(0.45).normalize();
    _emit.speed = c.moteSpeed * 3;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.9;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.08;
    _emit.sizeVariance = 0.7;
    _emit.life = c.moteLifetime * 0.6;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.motes.emit(Math.round(24 * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.4 * g.explosionIntensity;
  }

  /** Dust kicked up under the scent runner while it crosses the floor. */
  private runnerFx(dt: number): void {
    const c = settings.hivecolumn;
    const g = settings.global;

    const count = Math.round(this.dustEmitter.tick(dt, c.dustRate * 0.6) * g.particleCount);
    if (count <= 0) return;

    _emit.position = _pos.copy(this.position).setY(0.1);
    _emit.radius = 0.5;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.dustSpeed;
    _emit.speedVariance = 0.7;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.6;
    _emit.sizeVariance = 0.5;
    _emit.life = c.dustLifetime * 0.7;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0.4;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.dust.emit(count, _emit);
  }

  /** Walks the ledger of landed cells forward: the lattice reach the wax mat's front reads (every
   * landed cell), and the puff of wax each landing throws (capped). */
  private walkLandings(): void {
    const landed = this.landedCount();

    if (landed < this.landed) {
      // The build ran backwards: drop the ledger and fill it again, the reach with it.
      this.landed = landed;
      this.reachUnits = 0;
      for (let i = 0; i < landed; i++) this.recordReach(i);
      return;
    }

    let puffs = 0;
    for (let i = this.landed; i < landed; i++) {
      this.recordReach(i);
      if (puffs < MAX_LANDINGS_PER_FRAME) {
        this.landingFx(i);
        puffs++;
      }
    }
    this.landed = landed;
  }

  /** Folds cell `index` into the lattice reach: metres over the pitch, so it means "this many
   * cells out from the seed". */
  private recordReach(index: number): void {
    this.centrePoint(_centre);
    this.comb.cellPoint(index, this.lattice, _pos, 0);
    const units = Math.hypot(_pos.x - _centre.x, _pos.z - _centre.z) / Math.max(0.01, settings.hivecolumn.pitch);
    if (units > this.reachUnits) this.reachUnits = units;
  }

  /** The wax a single cell throws as it snaps into place, off the cell's own rim. */
  private landingFx(index: number): void {
    const c = settings.hivecolumn;
    const g = settings.global;
    const time = frame.uTime.value;

    this.comb.cellPoint(index, this.lattice, _pos, 1);

    const motes = Math.round(c.cellMotes * g.particleCount);
    if (motes > 0) {
      _emit.position = _pos;
      _emit.radius = c.cellRadius * 0.9;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.07;
      _emit.sizeVariance = 0.7;
      _emit.life = c.moteLifetime * 0.8;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(motes, _emit);
    }

    // Only some cells shed: the tower is occasionally breaking something on its way up.
    if (hash11(index * 7.31 + this.seed) < c.cellChipChance) {
      _emit.position = _pos;
      _emit.radius = c.cellRadius;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.chipSpeed * 0.5;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.7;
      _emit.life = c.chipLifetime * 0.7;
      _emit.lifeVariance = 0.5;
      _emit.spin = c.chipSpin;
      _emit.tint = null;
      _emit.time = time;
      this.chips.emit(Math.max(1, Math.round(g.particleCount)), _emit);
    }
  }

  /** Wax motes off the standing tower and dust off the floor around it. `scale`: 0..1, thinned
   * out as the tower dies. */
  private towerFx(dt: number, scale: number): void {
    const c = settings.hivecolumn;
    const g = settings.global;
    const time = frame.uTime.value;
    const count = this.comb.count;
    if (count <= 0) return;

    this.centrePoint(_centre);

    const motes = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (motes > 0) {
      // From a cell that has landed, so the motes climb the tower as it builds.
      const live = Math.max(1, this.landed);
      const index = Math.min(live - 1, (rand() * live) | 0);
      this.comb.cellPoint(index, this.lattice, _pos, 1);
      _emit.position = _pos;
      _emit.radius = c.cellRadius * 1.6;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.07;
      _emit.sizeVariance = 0.7;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(motes, _emit);
    }

    const dustCount = Math.round(this.dustEmitter.tick(dt, c.dustRate * scale) * g.particleCount);
    if (dustCount > 0) {
      const bearing = rand() * Math.PI * 2;
      const r = this.radius * Math.sqrt(rand());
      _pos.set(_centre.x + Math.cos(bearing) * r, 0.12, _centre.z + Math.sin(bearing) * r);
      _emit.position = _pos;
      _emit.radius = this.radius * 0.14;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.dustSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.95;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.7;
      _emit.sizeVariance = 0.5;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.35;
      _emit.tint = null;
      _emit.time = time;
      this.dust.emit(dustCount, _emit);
    }
  }

  /** The one-shot as the tower lets go of the floor. */
  private collapseFx(): void {
    const c = settings.hivecolumn;
    const g = settings.global;
    const time = frame.uTime.value;

    this.centrePoint(_centre);
    _pos.copy(_centre).setY(this.towerHeight() * 0.4);

    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.burstSize * 0.3,
      endRadius: c.burstSize * 0.9 * g.explosionIntensity,
      life: 0.8,
      intensity: c.burstIntensity * 0.8,
      opacity: 0.5,
      fresnel: 1.4,
      displace: 0.55,
      squash: 0.7,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    _emit.position = _pos;
    _emit.radius = this.radius * 0.7;
    _emit.direction = _dir.set(0, 0.5, 0).normalize();
    _emit.speed = c.chipSpeed;
    _emit.speedVariance = 0.9;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.12;
    _emit.sizeVariance = 0.8;
    _emit.life = c.chipLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = c.chipSpin;
    _emit.tint = null;
    _emit.time = time;
    this.chips.emit(Math.round(c.collapseChips * g.particleCount), _emit);

    _emit.position = _pos;
    _emit.radius = this.radius * 0.8;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.dustSpeed * 2.0;
    _emit.speedVariance = 0.8;
    _emit.spread = 1.0;
    _emit.size = 1.3;
    _emit.life = c.dustLifetime * 1.2;
    _emit.spin = 0.5;
    this.dust.emit(Math.round(40 * g.particleCount), _emit);

    this.ctx.decals.spawn(DecalType.DUSTRING, _centre, {
      radius: c.shockRadius * 0.9 * g.explosionIntensity,
      life: 0.9,
      width: 0.06,
      intensity: 0.6,
      colorA: getColor(c.colorSeatEdge),
      colorB: getColor(c.colorSeat),
    });

    this.ctx.shake.add(c.impactShake * 0.6 * g.explosionIntensity * g.cameraShake);
    this.lightBoost = c.lightIntensity * 0.6 * g.explosionIntensity;
  }

  onTravel(dt: number): void {
    this.sync();

    // The light rides the runner, just off the floor.
    this.position.y = 0.28;

    this.runnerFx(dt);
    this.ctx.shake.rumble(settings.hivecolumn.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.hivecolumn;
    const g = settings.global;
    const time = frame.uTime.value;

    this.centrePoint(_centre);

    // The shell as the seed cell is laid.
    _pos.copy(_centre).setY(c.heightPeak * 0.4);
    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.7,
      intensity: c.burstIntensity,
      opacity: 0.55,
      fresnel: 1.4,
      displace: 0.5,
      squash: 0.65,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The mat of wax the whole tower is seated on.
    this.ctx.decals.spawn(DecalType.FOAM, _centre, {
      radius: this.radius * c.seatRadius,
      life: c.seatLife,
      intensity: c.seatIntensity,
      colorA: getColor(c.colorSeat),
      colorB: getColor(c.colorSeatEdge),
    });

    // And the ring of dust pushed out as it takes hold.
    this.ctx.decals.spawn(DecalType.DUSTRING, _centre, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.8,
      width: 0.05,
      intensity: 0.65,
      colorA: getColor(c.colorSeatEdge),
      colorB: getColor(c.colorSeat),
    });

    _emit.position = _pos;
    _emit.radius = this.radius * 0.35;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.moteSpeed * 2.2;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.08;
    _emit.sizeVariance = 0.8;
    _emit.life = c.moteLifetime * 1.2;
    _emit.lifeVariance = 0.55;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.motes.emit(Math.round(c.burstMotes * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.9 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.hivecolumn;

    this.sync();

    if (!this.collapsed && this.phase === AbilityPhase.FADE) {
      this.collapsed = true;
      this.collapseFx();
    }

    // The light climbs with the tower and rides it back down.
    const retract = this.retract();
    this.centrePoint(this.position);
    this.position.y = this.towerHeight() * saturate(c.lightHeight) * retract;

    this.towerFx(dt, t <= 1 ? 1 : retract * 0.5);
  }

  onDestroy(): void {
    this.comb.reset();
    this.mat.setVisible(false);
    this.landed = 0;
    this.reachUnits = 0;
    this.collapsed = false;
  }

  dispose(): void {
    this.comb.dispose();
    this.mat.dispose();
    super.dispose();
  }
}
