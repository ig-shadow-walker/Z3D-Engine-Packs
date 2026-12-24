// Quench: white-hot billets and offcuts drop into a bath at the end of the cast line; the vapour
// blanket holds, collapses, and the steam comes off all at once.
//
// Each part cools on a three-stage curve (film boiling, nucleate boiling, convection), slowed by
// its size. The heat the parts shed together drives the steam, the boil and the light. Every
// part's temperature is worked out in closed form from the time since the plunge.
import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { frame } from "../../frame";
import { Easing, clamp, hash11, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { HardAxis, HardMesh, HardShape, ShapeCache, blackbodyColor, boltShape, createHardSurfaceMaterial, hardSurfaceParams, plateShape, syncHardSurfaceMaterial, type HardSurfaceMaterial } from "../../vfx/hard_surface";
import { HullShape, Medium, VolumeHull } from "../../vfx/volume_hull";

const MAX_PLATES = 8;
const MAX_BOLTS = 16;
const MAX_PARTS = MAX_PLATES + MAX_BOLTS;
const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _dummy = new THREE.Object3D();
const _hot = new THREE.Color();
const _tint = new THREE.Color();
const _plate = plateShape();
const _bolt = boltShape();
const _cool = { kelvin: 0, flux: 0, stage: 0 };

type QuenchSettings = typeof settings.quench;

/**
 * The reference's `coolingCurve`: film boiling while the vapour blanket holds, nucleate boiling
 * once it collapses, then convection. `scale` stretches every time constant (bigger parts cool
 * slower). Writes the temperature (kelvin), the rate it is shedding heat and the stage to `out`.
 */
function coolingCurve(c: QuenchSettings, elapsed: number, scale: number, out: typeof _cool): typeof _cool {
  const bath = c.tempBath;
  const start = Math.max(bath + 1, c.tempStart);
  const film = Math.max(0, c.filmTime) * scale;
  const filmTau = Math.max(0.02, c.filmTau) * scale;
  const boilTau = Math.max(0.02, c.boilTau) * scale;
  const convTau = Math.max(0.02, c.convectTau) * scale;
  const boilEnd = clamp(c.boilEnd, bath + 1, start);
  const t = Math.max(0, elapsed);
  if (t <= film) {
    const kelvin = bath + (start - bath) * Math.exp(-t / filmTau);
    out.kelvin = kelvin;
    out.flux = (kelvin - bath) / filmTau;
    out.stage = 0;
    return out;
  }
  const atCollapse = bath + (start - bath) * Math.exp(-film / filmTau);
  if (atCollapse > boilEnd) {
    const boilFor = boilTau * Math.log((atCollapse - bath) / (boilEnd - bath));
    if (t <= film + boilFor) {
      const kelvin = bath + (atCollapse - bath) * Math.exp(-(t - film) / boilTau);
      out.kelvin = kelvin;
      out.flux = (kelvin - bath) / boilTau;
      out.stage = 1;
      return out;
    }
    const kelvin = bath + (boilEnd - bath) * Math.exp(-(t - film - boilFor) / convTau);
    out.kelvin = kelvin;
    out.flux = (kelvin - bath) / convTau;
    out.stage = 2;
    return out;
  }
  const kelvin = bath + (atCollapse - bath) * Math.exp(-(t - film) / convTau);
  out.kelvin = kelvin;
  out.flux = (kelvin - bath) / convTau;
  out.stage = 2;
  return out;
}

export default class Quench extends Ability {
  private metal!: HardSurfaceMaterial;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private look!: any;
  private cache!: ShapeCache;
  /** The billets (plates) and the offcuts (bolts). */
  private plates!: HardMesh;
  private bolts!: HardMesh;
  private steamHull!: VolumeHull;
  /** The water the parts go into. */
  private bath!: GroundField;
  private bathParams = groundFieldParams();
  private steam!: ParticleSystem;
  private sparks!: ParticleSystem;
  private drops!: ParticleSystem;
  private steamEmitter!: RateEmitter;
  private sparkEmitter!: RateEmitter;
  private dropEmitter!: RateEmitter;
  /** Rolls per part, plates first (`MAX_PLATES` of them), then bolts. */
  private sizeRoll = new Float32Array(MAX_PARTS);
  private radiusRoll = new Float32Array(MAX_PARTS);
  private angleRoll = new Float32Array(MAX_PARTS);
  private yawRoll = new Float32Array(MAX_PARTS);
  private tiltRoll = new Float32Array(MAX_PARTS);
  private kelvin = new Float32Array(MAX_PARTS);
  private partPower = new Float32Array(MAX_PARTS);
  private powerTotal = 0;
  private seed = 0;
  private plunged = false;
  private plungeAge = 0;
  /** How hard the bath is boiling, 0..1. */
  private boil = 0;
  /** The biggest part's temperature: it drives the light. */
  private heroKelvin = 300;
  private fade = 1;
  private live = 0;
  /** The light's strength from the hero's temperature, kept for `lightShimmer`. */
  private lightEmit = 1;

  createShaders(): void {
    this.metal = createHardSurfaceMaterial({ environment: this.ctx.environment });
    this.look = hardSurfaceParams();
    this.cache = new ShapeCache({ capacity: 2 });
    this.plates = this.makeMesh(this.cache.get(0, HardShape.PLATE, _plate), MAX_PLATES, "Quench:billets");
    this.bolts = this.makeMesh(this.cache.get(1, HardShape.BOLT, _bolt), MAX_BOLTS, "Quench:offcuts");
    this.steamHull = new VolumeHull({ hull: HullShape.CYLINDER, medium: Medium.SMOKE, prefix: "steam", maxSteps: 48, renderOrder: 12 });
    this.group.add(this.steamHull.mesh);
    this.bath = new GroundField(this.group, { mode: GroundMode.POOL, name: "Quench:bath" });
    this.bath.setVisible(false);
  }

  private makeMesh(geometry: THREE.BufferGeometry, capacity: number, name: string): HardMesh {
    const mesh = new HardMesh(this, geometry, this.metal, capacity);
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    mesh.renderOrder = 2;
    mesh.count = 0;
    mesh.visible = false;
    mesh.name = name;
    return mesh;
  }

  createParticles(): void {
    const particles = this.ctx.particles;
    this.steam = particles.get("quench.steam", { capacity: 2200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.2 });
    this.steam.uniforms.uDrag.value = 1.4;
    this.steam.uniforms.uEndSize.value = 3.4;
    this.steam.uniforms.uSizeIn.value = 0.1;
    this.steam.uniforms.uFadeIn.value = 0.12;
    this.steam.uniforms.uFadeOut.value = 0.34;

    this.sparks = particles.get("quench.sparks", { capacity: 1400, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.7;
    this.sparks.uniforms.uEndSize.value = 0.2;
    this.sparks.uniforms.uSizeIn.value = 0.03;
    this.sparks.uniforms.uFadeIn.value = 0.04;
    this.sparks.uniforms.uFadeOut.value = 0.5;

    this.drops = particles.get("quench.drops", { capacity: 1600, shape: ParticleShape.SOFT, additive: false, lit: true, softFade: 0.3 });
    this.drops.uniforms.uDrag.value = 0.6;
    this.drops.uniforms.uEndSize.value = 0.5;
    this.drops.uniforms.uFadeOut.value = 0.55;

    this.steamEmitter = new RateEmitter();
    this.sparkEmitter = new RateEmitter();
    this.dropEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.live;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.quench.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.quench.fadeTime);
  }

  /** The reference scales its light by the hottest part's glow (capped by `lightCeiling`); that rides on the shimmer here. */
  lightShimmer(): number {
    return (0.94 + 0.06 * Math.sin(this.age * 4.3) * Math.sin(this.age * 1.7)) * this.lightEmit;
  }

  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out);
  }

  private get plateCount(): number {
    return clamp(Math.round(settings.quench.plateCount), 0, MAX_PLATES);
  }

  private get boltCount(): number {
    return clamp(Math.round(settings.quench.boltCount), 0, MAX_BOLTS);
  }

  private sizeOf(index: number): number {
    const c = settings.quench;
    const plate = index < MAX_PLATES;
    const base = plate ? c.plateSize : c.boltSize;
    const jitter = saturate(plate ? c.plateSizeJitter : c.boltSizeJitter);
    return Math.max(0.02, base * (1 - jitter * this.sizeRoll[index]));
  }

  /** Where part `index` is: scattered over the zone, dropping from the entry height to its rest depth as `drop` runs 0..1. */
  private placeOf(index: number, drop: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.quench;
    const radius = Math.max(0.2, c.zoneRadius) * saturate(c.scatter);
    const r = radius * Math.sqrt(this.radiusRoll[index]);
    const a = this.angleRoll[index] * TAU;
    this.centrePoint(out);
    out.x += Math.cos(a) * r;
    out.z += Math.sin(a) * r;
    out.y = lerp(c.entryHeight, c.restDepth, Easing.inQuad(saturate(drop)));
    return out;
  }

  private resolveCooling(): void {
    const c = settings.quench;
    const elapsed = this.plunged ? Math.max(0, this.age - this.plungeAge) : 0;
    const reference = Math.max(1, c.steamRef);
    const massRef = Math.max(0.02, c.massRef);
    const exponent = Math.max(0, c.massExponent);
    const plates = this.plateCount;
    const bolts = this.boltCount;
    let power = 0;
    let hero = c.tempBath;
    let heroSize = -1;
    for (let slot = 0; slot < 2; slot++) {
      const first = slot === 0 ? 0 : MAX_PLATES;
      const count = slot === 0 ? plates : bolts;
      for (let n = 0; n < count; n++) {
        const index = first + n;
        const size = Math.max(0.02, this.sizeOf(index));
        const ratio = size / massRef;
        coolingCurve(c, elapsed, Math.pow(ratio, exponent), _cool);
        this.kelvin[index] = _cool.kelvin;
        // What it sheds goes with its volume.
        const share = ratio * ratio * ratio * _cool.flux;
        this.partPower[index] = share;
        power += share;
        if (size > heroSize) {
          heroSize = size;
          hero = _cool.kelvin;
        }
      }
    }
    this.powerTotal = power;
    this.boil = saturate(power / reference);
    this.heroKelvin = this.plunged ? hero : Math.max(c.tempBath, c.tempStart);
    const emit = Math.pow(Math.max(this.heroKelvin, 1) / Math.max(c.heatRef, 1), Math.max(c.heatExponent, 0.1));
    this.lightEmit = Math.min(emit, Math.max(0.01, c.lightCeiling));
  }

  private heatOf(kelvin: number): number {
    const c = settings.quench;
    const cold = c.heatCold;
    const hot = Math.max(cold + 1, c.heatHot);
    return saturate((kelvin - cold) / (hot - cold));
  }

  private syncParts(drop: number): void {
    const c = settings.quench;
    _plate.width = c.plateWidth;
    _plate.depth = c.plateDepth;
    _plate.thickness = c.plateThickness;
    _plate.corner = c.plateCorner;
    _plate.bevel = c.plateBevel;
    _plate.bolts = Math.round(c.plateBolts);
    _plate.boltRadius = c.plateBoltRadius;
    _plate.boltInset = c.plateBoltInset;
    _plate.counterSink = c.plateCounterSink;
    _plate.counterDepth = c.plateCounterDepth;
    _plate.creaseAngle = c.plateCrease;
    _plate.axis = HardAxis.Y;
    _bolt.length = c.boltLength;
    _bolt.headHeight = c.boltHeadHeight;
    _bolt.headChamfer = c.boltHeadChamfer;
    _bolt.washer = c.boltWasher;
    _bolt.washerRadius = c.boltWasherRadius;
    _bolt.shankRadius = c.boltShankRadius;
    _bolt.threadTurns = Math.round(c.boltThreadTurns);
    _bolt.threadDepth = c.boltThreadDepth;
    _bolt.threadFrom = c.boltThreadFrom;
    _bolt.tipTaper = c.boltTipTaper;
    _bolt.creaseAngle = c.boltCrease;
    _bolt.axis = HardAxis.X;
    this.plates.geometry = this.cache.get(0, HardShape.PLATE, _plate);
    this.bolts.geometry = this.cache.get(1, HardShape.BOLT, _bolt);

    const plates = this.plateCount;
    const bolts = this.boltCount;
    // They tumble on the way down and settle level as they land.
    const tumble = 1 - saturate(drop);
    this.writeInstances(this.plates, 0, plates, drop, tumble);
    this.writeInstances(this.bolts, MAX_PLATES, bolts, drop, tumble);
    this.live = plates + bolts;
  }

  private writeInstances(mesh: HardMesh, first: number, count: number, drop: number, tumble: number): void {
    const c = settings.quench;
    for (let n = 0; n < count; n++) {
      const index = first + n;
      const size = this.sizeOf(index);
      this.placeOf(index, drop, _pos);
      _dummy.position.copy(_pos);
      _dummy.rotation.set(
        (this.tiltRoll[index] * 2 - 1) * c.entryTilt * tumble + (this.tiltRoll[index] - 0.5) * c.plateLean,
        this.yawRoll[index] * TAU,
        (this.yawRoll[index] * 2 - 1) * c.entryTilt * tumble + (this.yawRoll[index] - 0.5) * c.plateLean,
      );
      _dummy.scale.setScalar(size);
      _dummy.updateMatrix();
      mesh.setMatrixAt(n, _dummy.matrix);
      mesh.setHeatAt(n, this.heatOf(this.kelvin[index]));
    }
    mesh.count = count;
    mesh.visible = count > 0;
    mesh.update();
  }

  private syncMetal(): void {
    const c = settings.quench;
    const g = settings.global;
    const p = this.look;
    p.colorMetal = c.colorMetal;
    p.colorDeep = c.colorDeep;
    p.colorScale = c.colorScale;
    p.colorPolish = c.colorPolish;
    p.colorSpec = c.colorSpec;
    p.roughness = c.roughness;
    p.metalness = c.metalness;
    p.envIntensity = c.envIntensity;
    p.brush = Math.round(clamp(c.brush, 0, 2));
    p.brushAxisX = 0;
    p.brushAxisY = 1;
    p.brushAxisZ = 0;
    p.anisotropy = c.anisotropy;
    p.specular = c.specular;
    p.grain = c.grain;
    p.grainScale = c.grainScale;
    p.grainStretch = c.grainStretch;
    p.scale = c.scale;
    p.scaleScale = c.scaleScale;
    p.scaleSharp = c.scaleSharp;
    p.pit = c.pit;
    p.pitScale = c.pitScale;
    p.wear = c.wear;
    p.wearGrain = c.wearGrain;
    // Each part carries its own heat.
    p.heat = 0;
    p.heatCold = c.heatCold;
    p.heatHot = c.heatHot;
    p.heatRef = c.heatRef;
    p.heatExponent = c.heatExponent;
    p.heatGlow = c.heatGlow;
    p.heatTint = c.heatTint;
    p.heatEdge = c.heatEdge;
    p.glow = g.glow;
    p.shaderIntensity = g.shaderIntensity;
    p.noiseFrequency = g.noiseFrequency;
    syncHardSurfaceMaterial(this.metal, p);
  }

  private syncSteam(fade: number): void {
    const c = settings.quench;
    const g = settings.global;
    const radius = Math.max(0.2, c.zoneRadius);
    const body = Math.pow(saturate(this.boil), Math.max(0.05, c.steamCurve));
    this.centrePoint(_centre);
    _centre.y = c.steamLift;
    this.steamHull
      .place(_centre, this.direction)
      .setSize(radius * c.steamWidth, radius * c.steamHeight * 0.5, radius * c.steamWidth)
      .setFade(body * fade * c.steamFade)
      .sync(c, g);
  }

  private syncBath(grow: number, fade: number): void {
    const c = settings.quench;
    const g = settings.global;
    const p = this.bathParams;
    this.centrePoint(_centre);
    p.centre = _centre;
    p.yaw = Math.atan2(this.direction.x, this.direction.z);
    p.height = 0.012;
    p.radius = Math.max(0.2, c.zoneRadius);
    p.grow = grow;
    p.fade = fade;
    p.seed = this.seed;
    p.edge = c.fieldEdge;
    p.ragged = c.fieldRagged;
    p.raggedScale = c.fieldRaggedScale;
    p.warp = c.fieldWarp;
    p.relief = c.fieldRelief;
    p.specular = c.fieldSpecular;
    p.gloss = c.fieldGloss;
    p.cell = c.fieldCell;
    p.thickness = c.fieldThickness;
    p.depth = c.fieldDepth;
    p.sharp = c.fieldSharp;
    p.detail = c.fieldDetail;
    p.flow = c.fieldFlow;
    p.speed = c.fieldSpeed;
    p.windAngle = c.fieldWindAngle;
    p.parallax = c.fieldParallax;
    p.opacity = c.fieldOpacity;
    // The water glows with the boil.
    p.emissive = c.fieldEmissive * (0.25 + 1.6 * saturate(this.boil));
    p.colorBase = c.colorFieldBase;
    p.colorEdge = c.colorFieldEdge;
    p.colorGlow = c.colorFieldGlow;
    p.colorDeep = c.colorFieldDeep;
    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;
    this.bath.setVisible(fade > 0.001);
    this.bath.update(p);
  }

  private syncParticles(): void {
    const c = settings.quench;
    const g = settings.global;
    this.steam.setGradient(getColor(c.colorSteamA), getColor(c.colorSteamB), getColor(c.colorSteamC), getColor(c.colorSteamD));
    this.steam.uniforms.uGravity.value.set(0, c.steamRise, 0);
    this.steam.uniforms.uSizeScale.value = c.steamSize * g.particleSize;
    this.steam.uniforms.uLifeScale.value = c.steamLifetime * 0.5 * g.particleLifetime;
    this.steam.uniforms.uSpeedScale.value = c.steamSpeed * g.particleSpeed;
    this.steam.uniforms.uOpacity.value = c.steamOpacity * g.opacity;
    this.steam.uniforms.uTurbulence.value = c.steamTurbulence * g.turbulence;

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.heatGlow * 0.5 * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
    this.sparks.uniforms.uTurbulence.value = 0.25 * g.turbulence;

    this.drops.setGradient(getColor(c.colorDropA), getColor(c.colorDropB), getColor(c.colorDropC), getColor(c.colorDropD));
    this.drops.uniforms.uGravity.value.set(0, c.dropGravity, 0);
    this.drops.uniforms.uSizeScale.value = c.dropSize * g.particleSize * 7;
    this.drops.uniforms.uLifeScale.value = c.dropLifetime * 0.5 * g.particleLifetime;
    this.drops.uniforms.uSpeedScale.value = g.particleSpeed;
    this.drops.uniforms.uOpacity.value = g.opacity;
  }

  /** Steam off the bath, drops thrown up by the boil, and sparks off whichever part is shedding the most heat. */
  private boilFx(dt: number, fade: number): void {
    const c = settings.quench;
    const g = settings.global;
    const boil = saturate(this.boil) * fade;
    if (boil <= 1e-3) return;
    const time = frame.uTime.value;
    const radius = Math.max(0.2, c.zoneRadius) * saturate(c.scatter);
    const parts = this.plateCount + this.boltCount;

    const steamCount = Math.round(this.steamEmitter.tick(dt, c.steamRate * boil) * g.particleCount);
    if (steamCount > 0) {
      this.centrePoint(_pos);
      _pos.y = Math.max(0.02, c.steamLift);
      _emit.position = _pos;
      _emit.radius = radius * 1.05;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.steamSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.75;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 1.0;
      _emit.sizeVariance = 0.5;
      _emit.life = c.steamLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = 0.35;
      _emit.tint = null;
      _emit.time = time;
      this.steam.emit(steamCount, _emit);
    }

    const dropCount = Math.round(this.dropEmitter.tick(dt, c.dropRate * boil) * g.particleCount);
    if (dropCount > 0) {
      this.centrePoint(_pos);
      _pos.y = 0.05;
      _emit.position = _pos;
      _emit.radius = radius;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.dropSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 0.6;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.8;
      _emit.life = c.dropLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.drops.emit(dropCount, _emit);
    }

    const sparkCount = Math.round(this.sparkEmitter.tick(dt, c.sparkRate * boil) * g.particleCount);
    if (sparkCount > 0 && parts > 0) {
      const index = this.pickPart();
      this.placeOf(index, 1, _pos);
      _pos.y = Math.max(_pos.y, 0.03);
      blackbodyColor(this.kelvin[index], _hot);
      _emit.position = _pos;
      _emit.radius = this.sizeOf(index) * 0.5;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.sparkSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.14;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sparkLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = _tint.copy(_hot);
      _emit.time = time;
      this.sparks.emit(sparkCount, _emit);
      _emit.tint = null;
    }
  }

  /** A part picked by the heat it is shedding. */
  private pickPart(): number {
    const plates = this.plateCount;
    const bolts = this.boltCount;
    let ticket = rand() * this.powerTotal;
    let last = 0;
    for (let slot = 0; slot < 2; slot++) {
      const first = slot === 0 ? 0 : MAX_PLATES;
      const count = slot === 0 ? plates : bolts;
      for (let n = 0; n < count; n++) {
        const index = first + n;
        last = index;
        ticket -= this.partPower[index];
        if (ticket <= 0) return index;
      }
    }
    return last;
  }

  onSpawn(): void {
    this.steamEmitter.reset();
    this.sparkEmitter.reset();
    this.dropEmitter.reset();
    this.seed = rand() * 100;
    this.plunged = false;
    this.plungeAge = 0;
    this.boil = 0;
    this.heroKelvin = settings.quench.tempStart;
    this.fade = 1;
    this.live = 0;
    for (let i = 0; i < MAX_PARTS; i++) {
      this.sizeRoll[i] = hash11(this.seed * 3.11 + i * 7.31);
      this.radiusRoll[i] = hash11(this.seed * 5.77 + i * 2.19);
      this.angleRoll[i] = hash11(this.seed * 1.93 + i * 9.07);
      this.yawRoll[i] = hash11(this.seed * 8.41 + i * 4.53);
      this.tiltRoll[i] = hash11(this.seed * 6.29 + i * 1.37);
    }
    this.resolveCooling();
    this.syncMetal();
    this.syncParticles();
    this.syncParts(0);
    this.syncSteam(0);
    this.syncBath(0, 1);
  }

  onTravel(_dt: number): void {
    this.fade = 1;
    this.resolveCooling();
    this.syncMetal();
    this.syncParticles();
    // The parts fall as the cast travels; the bath opens under them.
    this.syncParts(this.u);
    this.syncSteam(0);
    this.syncBath(this.u, 1);
    this.placeOf(0, this.u, this.position);
  }

  onImpact(): void {
    const c = settings.quench;
    const g = settings.global;
    const time = frame.uTime.value;
    this.plunged = true;
    this.plungeAge = this.age;
    this.resolveCooling();
    this.centrePoint(_centre);
    this.ctx.bursts.spawn(BurstMode.WATER, _centre, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.6,
      intensity: c.burstIntensity,
      opacity: 0.75,
      fresnel: 1.8,
      displace: 0.55,
      squash: 0.6,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The splash: water thrown up, and the first steam.
    const radius = Math.max(0.2, c.zoneRadius) * saturate(c.scatter);
    _pos.copy(_centre);
    _pos.y = 0.06;
    _emit.position = _pos;
    _emit.radius = radius * 0.8;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.dropSpeed * 2.4;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.75;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.13;
    _emit.sizeVariance = 0.8;
    _emit.life = c.dropLifetime * 1.4;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.drops.emit(Math.round(c.splashDrops * g.particleCount), _emit);
    _emit.speed = c.steamSpeed * 1.6;
    _emit.spread = 0.9;
    _emit.size = 0.9;
    _emit.life = c.steamLifetime;
    _emit.spin = 0.4;
    this.steam.emit(Math.round(c.splashSteam * g.particleCount), _emit);

    this.ctx.shake.add(c.plungeShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.plungeFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.4 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    const c = settings.quench;
    // `t` runs 0 to 1 while the parts cool in the bath, then 1 to 2 as it all fades.
    this.fade = t <= 1 ? 1 : 1 - Easing.inQuad(saturate(t - 1));
    this.resolveCooling();
    this.syncMetal();
    this.syncParticles();
    this.syncParts(1);
    this.syncSteam(this.fade);
    this.syncBath(1, this.fade);
    this.boilFx(dt, this.fade);
    this.centrePoint(this.position);
    this.position.y = Math.max(0.2, c.restDepth + 0.4);
  }

  onDestroy(): void {
    this.live = 0;
    this.plunged = false;
    this.boil = 0;
    this.powerTotal = 0;
    for (const mesh of [this.plates, this.bolts]) {
      mesh.count = 0;
      mesh.visible = false;
      mesh.update();
    }
    this.steamHull.setFade(0);
    this.bath.setVisible(false);
  }

  dispose(): void {
    this.steamHull.dispose();
    this.bath.dispose();
    this.plates.dispose();
    this.bolts.dispose();
    this.cache.dispose();
    this.metal.dispose();
    super.dispose();
  }
}
