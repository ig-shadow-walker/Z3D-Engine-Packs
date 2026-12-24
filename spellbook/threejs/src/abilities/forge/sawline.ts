// Sawline: a machined circular saw drops into the floor at the caster's feet and runs down the
// aimed line, cutting a kerf and throwing a sheaf of sparks off the contact tangent; it grinds at
// the far end, hurls glowing offcuts on its last bite, then dives into its own cut.
//
// The sparks leave along the rim's velocity `ω × r` at the contact, which walks along the chord
// where the circle crosses the floor (`contactPhase`). The blade spins far faster than it moves,
// so it's a body of its own rather than a rolling projectile; the offcuts are a projectile.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, clamp, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { BrushMode, GrindContact, HardAxis, HardMesh, HardShape, ShapeCache, blackbodyColor, createHardSurfaceMaterial, createPlateGeometry, grindParams, hardSurfaceParams, heatToKelvin, plateShape, sawbladeShape, type HardSurfaceMaterial } from "../../vfx/hard_surface";
import { FlightMode, Projectile, Stagger, projectileParams } from "../../vfx/projectile";

const TAU = Math.PI * 2;

/** The most slugs the last bite throws (`offcutCount` is clamped to it). */
const MAX_OFFCUTS = 24;
/** The blade's tessellation, fixed (the reference's constants). */
const FLANK_STEPS = 3;
const GULLET_STEPS = 3;
const SLOT_STEPS = 3;
const ARBOR_SEGMENTS = 20;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _hub = new THREE.Vector3();
const _contact = new THREE.Vector3();
const _arc = new THREE.Vector3();
const _rim = new THREE.Vector3();
const _normal = new THREE.Vector3(0, 1, 0);
const _spinAxis = new THREE.Vector3();
const _basisX = new THREE.Vector3();
const _basisY = new THREE.Vector3(0, 1, 0);
const _basisZ = new THREE.Vector3();
const _basis = new THREE.Matrix4();
const _qBase = new THREE.Quaternion();
const _qSpin = new THREE.Quaternion();
const _qLean = new THREE.Quaternion();
const _tint = new THREE.Color();
const _bb = new THREE.Color();

const _hard = hardSurfaceParams();
const _grind = grindParams();
const _ground = groundFieldParams();
const _flight = projectileParams();

/** The blade's shape: proportions only, refilled from the settings every frame. */
const _saw = sawbladeShape({ axis: HardAxis.X, flankSteps: FLANK_STEPS, gulletSteps: GULLET_STEPS, slotSteps: SLOT_STEPS, arborSegments: ARBOR_SEGMENTS });
/** The offcut slug's shape. */
const _slug = plateShape({ bolts: 0, axis: HardAxis.Y });

export default class Sawline extends Ability {
  private cache!: ShapeCache;
  private metal!: HardSurfaceMaterial;
  private slag!: HardSurfaceMaterial;
  private blade!: HardMesh;
  private kerf!: GroundField;
  private offcuts!: Projectile;
  private grind!: GrindContact;
  private sparks!: ParticleSystem;
  private grit!: ParticleSystem;
  private smoke!: ParticleSystem;
  private sparkEmitter!: RateEmitter;
  private gritEmitter!: RateEmitter;
  private smokeEmitter!: RateEmitter;
  /** True on the frames the rim is in the floor. */
  private cutting = false;
  /** Rolled per cast. */
  private seed = 0;
  /** Metres of travel already posted to the kerf as contact samples. */
  private markDistance = 0;
  /** The cast's beats, 0..1: how far the rim has sunk, how far through the exit, the kerf's opacity. */
  private b = { cut: 0, dive: 0, fade: 1 };

  createShaders(): void {
    this.cache = new ShapeCache({ capacity: 2 });

    this.metal = createHardSurfaceMaterial({ environment: this.ctx.environment });
    this.blade = new HardMesh(this, this.cache.get(0, HardShape.SAWBLADE, this.bladeShape()), this.metal);
    this.blade.renderOrder = 2;
    this.blade.receiveShadow = true;
    this.blade.name = "Sawline:blade";

    this.kerf = new GroundField(this.group, { mode: GroundMode.RUT, marks: 16, additive: false, name: "Sawline:kerf" });
    this.kerf.setVisible(false);

    // The slugs: their own steel, made from the floor rather than the blade, brushed linear.
    this.slag = createHardSurfaceMaterial({ environment: this.ctx.environment });
    this.offcuts = new Projectile(this, {
      geometry: () => createPlateGeometry(this.slugShape()),
      shapeKey: () => String(this.slugKey()),
      shape: (geometry) => this.slag.shapeOptions("Sawline:offcuts", geometry),
      capacity: MAX_OFFCUTS,
      trail: true,
      trailNodes: 24,
      trailAdditive: true,
      renderOrder: 2,
      castShadow: false,
    });
    this.slag.adopt(this.offcuts.shape!);

    this.grind = new GrindContact();
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Velocity-stretched streaks under a hard gravity: the drooping arc a grinder throws.
    this.sparks = particles.get("sawline.sparks", { capacity: 4000, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.1;
    this.sparks.uniforms.uEndSize.value = 0.2;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.02;
    this.sparks.uniforms.uFadeOut.value = 0.5;

    // Cold chips of floor, lit so they read as rubble against the sparks.
    this.grit = particles.get("sawline.grit", { capacity: 1200, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.grit.uniforms.uDrag.value = 0.35;
    this.grit.uniforms.uEndSize.value = 0.7;
    this.grit.uniforms.uFadeOut.value = 0.65;

    // Stone dust, not additive: it hides the sparks behind it.
    this.smoke = particles.get("sawline.smoke", { capacity: 1400, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.smoke.uniforms.uDrag.value = 1.8;
    this.smoke.uniforms.uEndSize.value = 2.6;
    this.smoke.uniforms.uSizeIn.value = 0.14;
    this.smoke.uniforms.uFadeIn.value = 0.18;
    this.smoke.uniforms.uFadeOut.value = 0.32;

    this.sparkEmitter = new RateEmitter();
    this.gritEmitter = new RateEmitter();
    this.smokeEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return 1 + this.offcuts.count;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.sawline.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.sawline.fadeTime);
  }

  /** The light stutters at about tooth rate: a hashed step, not a wave. */
  lightShimmer(): number {
    const c = settings.sawline;
    const step = Math.floor(this.age * Math.max(1, c.lightFlickerSpeed));
    const noise = Math.abs(Math.sin(step * 91.7) * 43758.5453) % 1;
    return 1 - saturate(c.lightFlicker) * noise;
  }

  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private bladeShape(): any {
    const c = settings.sawline;
    _saw.teeth = Math.max(6, Math.round(c.teeth));
    _saw.rake = c.toothRake;
    _saw.clearance = c.toothClearance;
    _saw.gullet = c.toothGullet;
    _saw.tipLand = c.toothLand;
    _saw.thickness = c.bladeThickness;
    _saw.chamfer = c.bladeChamfer;
    _saw.arbor = c.bladeArbor;
    _saw.slots = Math.max(0, Math.round(c.bladeSlots));
    _saw.slotDepth = c.slotDepth;
    _saw.slotWidth = c.slotWidth;
    _saw.creaseAngle = c.bladeCrease;
    return _saw;
  }

  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  private slugShape(): any {
    const c = settings.sawline;
    _slug.width = c.slugWidth;
    _slug.depth = c.slugDepth;
    _slug.thickness = c.slugThickness;
    _slug.corner = c.slugCorner;
    _slug.bevel = c.slugBevel;
    return _slug;
  }

  /** The slug's rebuild key: every number in its outline folded into one. */
  private slugKey(): number {
    const c = settings.sawline;
    return c.slugWidth * 1e0 + c.slugDepth * 1e3 + c.slugThickness * 1e6 + c.slugCorner * 1e9 + c.slugBevel * 1e12;
  }

  /** Half the blade's diameter, metres. */
  private radius(): number {
    return Math.max(0.05, settings.sawline.bladeDiameter * 0.5);
  }

  /** How far off the cast line the blade has drifted `distance` metres out: two octaves, so it
   * drifts rather than slaloms. */
  private wanderAt(distance: number): number {
    const c = settings.sawline;
    const a = distance * c.bladeWanderScale * TAU + this.seed;
    return (Math.sin(a) * 0.65 + Math.sin(a * 2.3 + 1.7) * 0.35) * c.bladeWander;
  }

  /** How far down the line the blade is, 0..1. */
  private reach(): number {
    return this.phase === AbilityPhase.TRAVEL ? this.u : 1;
  }

  /** The hub: a rim `bite` under the floor puts it at `R − bite`, and the exit keeps sinking it. */
  private hubPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.sawline;
    const s = this.reach();
    this.pointAt(s, out);
    out.addScaledVector(this.side, this.wanderAt(s * this.length));
    out.y = this.radius() - c.bladeBite * this.b.cut - c.bladeExit * this.b.dive;
    return out;
  }

  /** Works out the contact and hands it to the grind solver; false when the rim isn't in the
   * floor at all. */
  private solveGrind(): boolean {
    const c = settings.sawline;
    const R = this.radius();
    this.hubPoint(_hub);
    const hubY = _hub.y;
    if (Math.abs(hubY) >= R) return false;

    // The engagement chord: half of it is √(R² − hubY²).
    const half = Math.sqrt(Math.max(0, R * R - hubY * hubY));
    const dx = half * clamp(c.contactPhase, -1, 1);

    // The true point on the arc, where ω × r is taken.
    _arc.copy(_hub).addScaledVector(this.direction, dx);
    _arc.y = hubY - Math.sqrt(Math.max(0, R * R - dx * dx));

    _spinAxis.copy(this.side).applyAxisAngle(this.direction, c.bladeLean).normalize();
    GrindContact.rimVelocity(_rim, _spinAxis, c.bladeSpin, _arc, _hub);

    // Sparks start at the mouth of the kerf, not its bottom.
    _contact.copy(_arc);
    _contact.y = Math.max(_contact.y, 0);

    _normal.set(0, 1, 0);
    this.fillGrind();
    this.grind.solve(_contact, _normal, _rim, _grind);
    return true;
  }

  private fillGrind(): void {
    const c = settings.sawline;
    const g = settings.global;
    _grind.lift = c.grindLift;
    _grind.bounce = c.grindBounce;
    _grind.rise = c.grindRise;
    _grind.speedGain = c.grindGain;
    // Not scaled by the global particle speed: the particles do that once already.
    _grind.speedFloor = c.grindFloor;
    _grind.speedCeiling = c.grindCeiling;
    _grind.fan = c.grindFan;
    _grind.swing = c.grindSwing;
    _grind.graze = c.grindGraze;
    _grind.jets = Math.max(1, Math.round(c.grindJets));
    _grind.spread = c.grindSpread;
    _grind.speedVariance = c.grindVariance * g.randomness;
    _grind.drift = c.grindDrift;
  }

  /** The beats from the phase clock: `t` 0..1 through the impact phase, then 1..2 through the fade. */
  private resolveBeats(t: number): void {
    const c = settings.sawline;
    const b = this.b;
    if (this.phase === AbilityPhase.TRAVEL) {
      b.cut = saturate(this.u / Math.max(c.bladeBiteIn, 1e-3));
      b.dive = 0;
      b.fade = 1;
      return;
    }
    if (t <= 1) {
      b.cut = 1;
      b.dive = 0;
      b.fade = 1;
      return;
    }
    const s = saturate(t - 1);
    b.cut = 1;
    // The blade hangs in the cut for a beat, then goes.
    b.dive = Easing.inQuad(s);
    b.fade = 1 - Easing.inQuad(s);
  }

  onSpawn(): void {
    this.sparkEmitter.reset();
    this.gritEmitter.reset();
    this.smokeEmitter.reset();
    this.markDistance = 0;
    this.cutting = false;

    this.seed = rand() * 100;

    this.offcuts.reset();
    this.offcuts.roll(this.seed);
    this.kerf.clearMarks();
    this.kerf.setVisible(true);
    this.blade.visible = true;

    this.resolveBeats(0);
    this.sync();
    this.dropFx();
  }

  /** Everything that draws, from the live settings; the grind is solved first so the blade,
   * sparks, kerf and light agree on where the cut is. */
  private sync(): void {
    this.cutting = this.solveGrind();
    this.syncBlade();
    this.syncKerf();
    this.syncOffcuts();
    this.syncParticles();
    // The light rides the contact while there is one, and the hub after.
    this.position.copy(this.cutting ? _contact : _hub);
  }

  private syncBlade(): void {
    const c = settings.sawline;
    const g = settings.global;

    this.blade.geometry = this.cache.get(0, HardShape.SAWBLADE, this.bladeShape());
    this.blade.castShadow = c.bladeShadow === true;

    // The unit blade sits on y = 0 with its hub half a diameter up.
    const diameter = Math.max(0.1, c.bladeDiameter);
    this.blade.position.copy(_hub);
    this.blade.position.y -= diameter * 0.5;
    this.blade.scale.setScalar(diameter);

    // lean · spin · base: base takes the blade's own +X (its arbor) onto the cast's side.
    _basisX.copy(this.side);
    _basisY.set(0, 1, 0);
    _basisZ.crossVectors(_basisX, _basisY);
    _basis.makeBasis(_basisX, _basisY, _basisZ);
    _qBase.setFromRotationMatrix(_basis);
    _qSpin.setFromAxisAngle(this.side, c.bladeSpin * this.age);
    _qLean.setFromAxisAngle(this.direction, c.bladeLean);
    this.blade.quaternion.copy(_qLean).multiply(_qSpin).multiply(_qBase);

    const p = _hard;
    p.colorMetal = c.colorMetal;
    p.colorDeep = c.colorDeep;
    p.colorScale = c.colorScale;
    p.colorPolish = c.colorPolish;
    p.colorSpec = c.colorSpec;
    p.roughness = c.steelRough;
    p.metalness = c.steelMetalness;
    p.envIntensity = c.steelEnv;

    // The grain runs round the blade (a surface-ground plate), about its own +X.
    p.brush = BrushMode.CIRCUMFERENTIAL;
    p.brushAxisX = 1;
    p.brushAxisY = 0;
    p.brushAxisZ = 0;
    p.anisotropy = c.brushAniso;
    p.specular = c.brushSpecular;
    p.grain = c.brushGrain;
    p.grainScale = c.brushGrainScale;
    p.grainStretch = c.brushGrainStretch;

    p.scale = c.millScale;
    p.scaleScale = c.millScalePatch;
    p.scaleSharp = c.millScaleSharp;
    p.pit = c.steelPit;
    p.pitScale = c.steelPitScale;
    p.wear = c.steelWear;
    p.wearGrain = c.steelWearGrain;

    // Heat follows engagement: a blade that isn't touching anything makes none.
    p.heat = lerp(c.bladeHeatIdle, c.bladeHeat, saturate(this.b.cut) * (this.cutting ? 1 : 0));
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
    this.metal.userData.sync(p);
    this.blade.update();

    // The slugs: the same bag with their own colours, heat and a linear (rolled) grain.
    p.colorMetal = c.colorSlagMetal;
    p.colorDeep = c.colorSlagDeep;
    p.colorScale = c.colorSlagScale;
    p.colorPolish = c.colorSlagPolish;
    p.colorSpec = c.colorSlagSpec;
    p.roughness = c.slagRough;
    p.metalness = c.slagMetalness;
    p.scale = c.slagScale;
    p.pit = c.slagPit;
    p.brush = BrushMode.LINEAR;
    p.brushAxisX = 0;
    p.brushAxisY = 1;
    p.brushAxisZ = 0;
    p.heat = c.slagHeat;
    p.heatGlow = c.slagHeatGlow;
    p.heatTint = c.slagHeatTint;
    this.slag.userData.sync(p);
  }

  /** The kerf: a rut the length of the cast. */
  private syncKerf(): void {
    const c = settings.sawline;
    const g = settings.global;
    const p = _ground;

    p.centre = this.origin;
    p.yaw = Math.atan2(this.direction.x, this.direction.z);
    p.height = c.kerfHeight;
    // A rut's radius only sizes the quad across the track.
    p.radius = c.kerfWidth + c.kerfThickness * 3 + c.kerfWander;
    p.length = this.length;

    p.grow = 1;
    p.recede = 0;
    p.progress = this.reach();
    p.fade = this.b.fade;
    p.seed = this.seed;

    p.edge = c.kerfEdge;
    p.ragged = 0;
    p.raggedScale = c.kerfWanderScale * g.noiseFrequency;
    p.warp = 0;
    p.swirl = c.kerfWander;

    p.relief = c.kerfRelief;
    p.normalStep = c.kerfNormalStep;
    p.ambient = c.kerfAmbient;
    p.wrap = c.kerfWrap;
    p.specular = c.kerfSpecular;
    p.gloss = c.kerfGloss;
    p.parallax = c.kerfParallax;

    p.width = c.kerfWidth;
    p.depth = c.kerfDepth;
    p.lift = c.kerfLift;
    p.sharp = c.kerfSharp;
    p.thickness = c.kerfThickness;
    p.seam = c.kerfSeam;
    p.detail = c.kerfDetail;

    p.markLife = c.kerfMarkLife;
    p.markRadius = c.kerfMarkRadius;

    p.additive = false;
    p.emissive = c.kerfEmissive * g.glow;
    p.opacity = c.kerfOpacity;
    p.depthFade = c.kerfDepthFade;
    p.colorBase = c.colorKerfBase;
    p.colorEdge = c.colorKerfEdge;
    p.colorGlow = c.colorKerfGlow;
    p.colorDeep = c.colorKerfDeep;

    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;

    this.kerf.update(p);
  }

  /** The offcuts. The basis is pinned to the cast line (launching from its far end), so slugs
   * already in the air don't slide with the blade. */
  private syncOffcuts(): void {
    const c = settings.sawline;
    const g = settings.global;
    const p = _flight;

    p.mode = FlightMode.ARC;
    p.stagger = Stagger.RIPPLE;
    p.count = this.phase === AbilityPhase.TRAVEL ? 0 : Math.min(MAX_OFFCUTS, Math.round(c.offcutCount));
    p.radius = c.offcutRadius;
    p.sizeJitter = c.offcutJitter * g.randomness;
    p.stretch = c.offcutStretch;
    p.align = c.offcutAlign;
    p.spin = c.offcutSpin * g.randomness;
    p.flash = c.offcutFlash;

    p.handForward = this.length;
    p.handSide = this.wanderAt(this.length);
    p.handHeight = Math.max(0.06, this.radius() - c.bladeBite);
    p.landHeight = c.offcutRadius * 0.5;
    p.landInZone = false;
    p.spreadSide = c.offcutSpreadSide;
    p.spreadForward = c.offcutSpreadForward;

    p.pathCurve = c.offcutCurve;
    p.apex = c.offcutApex;
    p.apexCurve = c.offcutApexCurve;
    p.weaveSide = 0;
    p.weaveUp = 0;

    p.flightTime = c.offcutFlight;
    p.speedJitter = c.offcutFlightJitter * g.randomness;
    p.lead = c.offcutLead;
    p.window = c.offcutWindow;
    p.linger = c.offcutLinger;
    p.sink = c.offcutSink;

    p.trailSpan = c.trailSpan;
    p.trailBurn = c.trailBurn;
    p.trailWidth = c.trailWidth;
    p.trailTaper = c.trailTaper;
    p.trailLift = c.trailLift;
    p.trailOpacity = c.trailOpacity * g.opacity;
    p.trailGlow = c.trailGlow * g.glow;
    p.trailCore = c.trailCore;
    p.trailHeadBias = c.trailHeadBias;
    p.trailNoise = c.trailNoise * g.noiseStrength;
    p.trailNoiseScale = c.trailNoiseScale * g.noiseFrequency;
    p.trailNoiseSpeed = c.trailNoiseSpeed * g.noiseSpeed;
    p.trailSoftFade = c.trailSoftFade;

    this.offcuts.setBasis(this.origin, this.direction, this.side, this.length + c.offcutThrow);
    this.offcuts.setTrailColors(c.colorTrailA, c.colorTrailB, c.colorTrailC, c.colorTrailD);
    // Seconds since the last bite.
    this.offcuts.update(this.impactTime + this.fadeTime, p);
  }

  private syncParticles(): void {
    const c = settings.sawline;
    const g = settings.global;

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.sparkGlow * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
    this.sparks.uniforms.uTurbulence.value = 0.18 * g.turbulence;

    this.grit.setGradient(getColor(c.colorGritA), getColor(c.colorGritB), getColor(c.colorGritC), getColor(c.colorGritD));
    this.grit.uniforms.uGravity.value.set(0, c.gritGravity, 0);
    this.grit.uniforms.uSizeScale.value = c.gritSize * g.particleSize * 7;
    this.grit.uniforms.uLifeScale.value = c.gritLifetime * 0.5 * g.particleLifetime;
    this.grit.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grit.uniforms.uOpacity.value = g.opacity;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = 0.3 * g.turbulence;
  }

  /** The spark tint: steel's black-body colour at `sparkHeat`, let over white by `sparkTemper`. */
  private sparkTint(): THREE.Color {
    const c = settings.sawline;
    const kelvin = heatToKelvin(c.sparkHeat, c);
    _tint.setRGB(1, 1, 1).lerp(blackbodyColor(kelvin, _bb), saturate(c.sparkTemper));
    return _tint;
  }

  /** The sheaf: one emit a jet, along the directions the grind solver worked out. */
  private grindFx(dt: number, scale: number): void {
    if (!this.cutting) return;
    const c = settings.sawline;
    const g = settings.global;

    const total = Math.round(this.sparkEmitter.tick(dt, c.sparkRate * scale) * g.particleCount);
    if (total <= 0) return;

    const jets = this.grind.jets;
    const per = Math.max(1, Math.round(total / jets));
    const tint = this.sparkTint();
    const time = frame.uTime.value;

    for (let j = 0; j < jets; j++) {
      this.grind.jet(j, _emit);
      _emit.radius = c.grindLift;
      _emit.anchor = null;
      _emit.size = 0.14;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sparkLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = tint;
      _emit.time = time;
      this.sparks.emit(per, _emit);
    }
  }

  /** Chips back along the reversed tangent, and dust straight up out of the kerf. */
  private spoilFx(dt: number, scale: number): void {
    if (!this.cutting) return;
    const c = settings.sawline;
    const g = settings.global;
    const time = frame.uTime.value;

    const gritCount = Math.round(this.gritEmitter.tick(dt, c.gritRate * scale) * g.particleCount);
    if (gritCount > 0) {
      _dir.copy(this.grind.direction).multiplyScalar(-0.45).setY(0.85).normalize();
      _emit.position = _contact;
      _emit.radius = c.kerfWidth * 1.6;
      _emit.anchor = null;
      _emit.direction = _dir;
      _emit.speed = c.gritSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.85;
      _emit.inherit = null;
      _emit.size = 0.12;
      _emit.sizeVariance = 0.7;
      _emit.life = c.gritLifetime;
      _emit.lifeVariance = 0.45;
      _emit.spin = c.gritSpin;
      _emit.tint = null;
      _emit.time = time;
      this.grit.emit(gritCount, _emit);
    }

    const smokeCount = Math.round(this.smokeEmitter.tick(dt, c.smokeRate * scale) * g.particleCount);
    if (smokeCount > 0) {
      _pos.copy(_contact);
      _pos.y = 0.1;
      _emit.position = _pos;
      _emit.radius = c.kerfWidth * 2.5;
      _emit.anchor = null;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.smokeSpeed;
      _emit.speedVariance = 0.65;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.size = 0.8;
      _emit.sizeVariance = 0.5;
      _emit.life = c.smokeLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.35;
      _emit.tint = null;
      _emit.time = time;
      this.smoke.emit(smokeCount, _emit);
    }
  }

  /** Contact samples posted into the kerf as the blade advances. */
  private kerfFx(): void {
    const c = settings.sawline;
    const step = 1 / Math.max(0.05, c.biteRate);
    while (this.front - this.markDistance >= step) {
      this.markDistance += step;
      const s = saturate(this.markDistance / this.length);
      // (The reference stamps these with the cast's age.)
      this.kerf.mark(0, s, this.age, saturate(this.b.cut));
    }
  }

  /** The blade landing and taking its first bite. */
  private dropFx(): void {
    const c = settings.sawline;
    const g = settings.global;

    this.hubPoint(_pos);
    _pos.y = 0.05;

    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.dropSize * 0.25,
      endRadius: c.dropSize * g.explosionIntensity,
      life: 0.35,
      intensity: c.dropIntensity,
      opacity: 0.8,
      fresnel: 1.8,
      displace: 0.45,
      squash: 0.6,
      colorA: getColor(c.colorDropA),
      colorB: getColor(c.colorDropB),
      colorC: getColor(c.colorDropC),
    });

    _emit.position = _pos;
    _emit.radius = 0.14;
    _emit.anchor = null;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(-0.5).setY(0.6).normalize();
    _emit.speed = Math.max(c.grindFloor, Math.abs(c.bladeSpin) * this.radius() * c.grindGain);
    _emit.speedVariance = 0.8;
    _emit.spread = 0.7;
    _emit.inherit = null;
    _emit.size = 0.16;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sparkLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = this.sparkTint();
    _emit.time = frame.uTime.value;
    this.sparks.emit(Math.round(c.dropSparks * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.5 * g.explosionIntensity;
  }

  onTravel(dt: number): void {
    this.resolveBeats(0);
    this.sync();
    this.kerfFx();
    this.grindFx(dt, 1);
    this.spoilFx(dt, 1);
    this.ctx.shake.rumble(settings.sawline.rumble * settings.global.cameraShake, dt);
  }

  /** The last bite: the blade stalls at the end of the line and throws slugs. */
  onImpact(): void {
    const c = settings.sawline;
    const g = settings.global;

    this.resolveBeats(0);
    this.solveGrind();

    this.ctx.bursts.spawn(BurstMode.EARTH, _contact, {
      radius: c.biteSize * 0.2,
      endRadius: c.biteSize * g.explosionIntensity,
      life: 0.6,
      intensity: c.biteIntensity,
      opacity: 0.9,
      fresnel: 1.6,
      displace: 0.6,
      squash: 0.7,
      colorA: getColor(c.colorBiteA),
      colorB: getColor(c.colorBiteB),
      colorC: getColor(c.colorBiteC),
    });

    // The one-shot sheaf leaves along the same tangent as the stream.
    if (this.cutting) {
      const jets = this.grind.jets;
      const per = Math.max(1, Math.round((c.biteSparks * g.particleCount) / jets));
      const tint = this.sparkTint();
      const time = frame.uTime.value;
      for (let j = 0; j < jets; j++) {
        this.grind.jet(j, _emit);
        _emit.radius = c.grindLift * 2;
        _emit.anchor = null;
        _emit.size = 0.2;
        _emit.sizeVariance = 0.8;
        _emit.life = c.sparkLifetime * 1.5;
        _emit.lifeVariance = 0.6;
        _emit.spin = 0;
        _emit.tint = tint;
        _emit.time = time;
        this.sparks.emit(per, _emit);
      }
    }

    this.ctx.shake.add(c.biteShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.biteFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.2 * g.explosionIntensity;
  }

  onFade(dt: number, t: number): void {
    this.resolveBeats(t);
    this.sync();

    // Thinned as the blade withdraws.
    const scale = 1 - Easing.outQuad(this.b.dive);
    this.grindFx(dt, scale);
    this.spoilFx(dt, scale * 0.7);

    if (t <= 1) {
      this.kerfFx();
      this.ctx.shake.rumble(settings.sawline.rumble * settings.global.cameraShake, dt);
    }

    this.landOffcuts();
  }

  /** Slugs that touched down this frame: a scorch and a spray each. */
  private landOffcuts(): void {
    const count = this.offcuts.arrivalCount;
    if (count <= 0) return;
    const c = settings.sawline;
    const g = settings.global;
    const tint = this.sparkTint();
    const time = frame.uTime.value;

    for (let i = 0; i < count; i++) {
      this.offcuts.landPoint(this.offcuts.arrivals[i], _pos);

      this.ctx.decals.spawn(DecalType.SCORCH, _pos, {
        radius: c.scorchRadius * randRange(0.7, 1.3),
        life: c.scorchLife,
        intensity: c.scorchIntensity,
        colorA: getColor(c.colorScorch),
        colorB: getColor(c.colorEmber),
        height: 0.015,
      });

      _emit.position = _pos;
      _emit.radius = c.offcutRadius;
      _emit.anchor = null;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.gritSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 1;
      _emit.inherit = null;
      _emit.size = 0.12;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sparkLifetime * 0.8;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = tint;
      _emit.time = time;
      this.sparks.emit(Math.round(c.offcutLandSparks * g.particleCount), _emit);
    }
  }

  onDestroy(): void {
    this.offcuts.reset();
    this.kerf.clearMarks();
    this.kerf.setVisible(false);
    this.blade.visible = false;
    this.blade.update();
    this.cutting = false;
    this.markDistance = 0;
  }

  dispose(): void {
    this.cache.dispose();
    this.metal.dispose();
    this.slag.dispose();
    this.offcuts.dispose();
    this.kerf.dispose();
    super.dispose();
  }
}
