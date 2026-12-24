// Aurora Veil: a ring of light sheets comes up round the cast's point, ripples there, then climbs
// away. The one spell with no impact: nothing bursts, flashes or shakes.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { Easing, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { Curtain, CurtainLayout, CurtainMode, curtainParams } from "../../vfx/curtain";

const MAX_SHEETS = 12;
// Quads along a sheet (the ripple needs them) and up it.
const SEGMENTS_X = 48;
const SEGMENTS_Y = 20;

const TAU = Math.PI * 2;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _up = new THREE.Vector3(0, 1, 0);

const _veil = curtainParams();

export default class Aurora extends Ability {
  private veil!: Curtain;
  /** The one number a cast rolls for the layout as a whole. */
  private seed = 0;
  private drift!: ParticleSystem;
  private driftEmitter!: RateEmitter;

  createShaders(): void {
    this.veil = new Curtain({ capacity: MAX_SHEETS, segmentsX: SEGMENTS_X, segmentsY: SEGMENTS_Y, mode: CurtainMode.AURORA, layout: CurtainLayout.RING, floor: true, renderOrder: 9, name: "Aurora:Veil" });
    this.group.add(this.veil.object3D);
    this.shapes.push(...this.veil.shapes);
  }

  createParticles(): void {
    this.drift = this.ctx.particles.get("aurora.drift", { capacity: 260, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.7 });
    this.drift.uniforms.uDrag.value = 1.2;
    this.drift.uniforms.uEndSize.value = 0.5;
    this.drift.uniforms.uSizeIn.value = 0.22;
    this.drift.uniforms.uFadeIn.value = 0.28;
    this.drift.uniforms.uFadeOut.value = 0.4;
    this.driftEmitter = new RateEmitter();
  }

  /** Sheets drawn this frame. */
  get instanceCount(): number {
    return this.veil.instanceCount;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.aurora.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.aurora.fadeTime);
  }

  /** One very slow swell. */
  lightShimmer(): number {
    const c = settings.aurora;
    return 1 + c.lightSway * Math.sin(this.age * c.lightSwaySpeed * TAU);
  }

  onSpawn(): void {
    this.driftEmitter.reset();
    this.seed = rand() * 100;
    this.veil.reset();
    this.veil.roll(this.seed);
    this.veil.visible = true;
    this.sync(0, 0);
  }

  /** Works every metre of the curtain out from the settings as they are now. `rise`: 0..1 how
   * far the sheets have come up; `gone`: 0..1 how far through the climb away they are. */
  private sync(rise: number, gone: number): void {
    const c = settings.aurora;
    const g = settings.global;

    this.pointAt(1, _centre);
    // `along` only decides where the ring's first sheet stands; the cast's heading is stable.
    this.veil.setPlacement(_centre, this.direction, _up);
    this.veil.layout = Math.round(c.veilLayout);

    _veil.count = Math.min(MAX_SHEETS, Math.round(c.veilCount));
    _veil.spacing = c.veilSpacing;
    _veil.radius = c.zoneRadius * c.veilSpread;
    _veil.scatter = c.veilScatter;
    _veil.seed = this.seed;

    _veil.width = c.veilWidth;
    _veil.widthJitter = c.veilWidthJitter;
    _veil.height = c.veilHeight;
    _veil.heightJitter = c.veilHeightJitter;
    // The way out: the feet climb.
    _veil.base = c.veilBase + c.fadeLift * gone;
    _veil.taper = c.veilTaper;
    _veil.lean = c.veilLean;
    _veil.leanJitter = c.veilLeanJitter;
    _veil.rise = rise;
    _veil.riseSpread = c.veilRiseSpread;

    const speed = g.noiseSpeed;
    _veil.rippleAmp = c.rippleAmp * g.turbulence;
    _veil.rippleLength = c.rippleLength;
    _veil.rippleSpeed = c.rippleSpeed * speed;
    _veil.rippleCurve = c.rippleCurve;
    _veil.foldAmp = c.foldAmp * g.turbulence;
    _veil.foldLength = c.foldLength;
    _veil.foldSpeed = c.foldSpeed * speed;
    _veil.rippleNoise = c.rippleNoise * g.noiseStrength;
    _veil.rippleNoiseScale = c.rippleNoiseScale * g.noiseFrequency;
    _veil.rippleNoiseSpeed = c.rippleNoiseSpeed * speed;
    _veil.phaseSpread = c.phaseSpread;

    _veil.alphaBase = c.alphaBase;
    _veil.alphaTop = c.alphaTop;
    _veil.alphaCurve = c.alphaCurve;
    _veil.emissionBase = c.emissionBase;
    _veil.emissionTop = c.emissionTop;
    _veil.emissionCurve = c.emissionCurve;

    // The substance drains before the light does.
    _veil.body = c.veilBody * (1 - Easing.inQuad(gone));
    _veil.footFade = c.veilFootFade;
    _veil.headFade = c.veilHeadFade;
    _veil.edgeFade = c.veilEdgeFade;
    _veil.graze = c.veilGraze;
    _veil.grazeFloor = c.veilGrazeFloor;
    _veil.softFade = c.veilSoftFade;
    _veil.opacity = c.veilOpacity * g.opacity * (1 - gone);
    _veil.glow = c.veilGlow * g.glow;
    _veil.tintSpread = c.veilTintSpread;

    _veil.rayScale = c.rayScale * g.noiseFrequency;
    _veil.raySpeed = c.raySpeed * speed;
    _veil.raySharp = c.raySharp;
    _veil.bandScale = c.bandScale * g.noiseFrequency;
    _veil.bandSpeed = c.bandSpeed * speed;
    _veil.hem = c.hem;
    _veil.colorA = c.colorA;
    _veil.colorB = c.colorB;
    _veil.colorC = c.colorC;
    _veil.colorHem = c.colorHem;
    _veil.colorBody = c.colorBody;

    // The wash on the floor.
    _veil.floorSize = c.zoneRadius * c.washSpread;
    _veil.floorFade = c.washFade;
    _veil.wet = c.washWet;
    _veil.wetDark = c.washDark;
    _veil.sheen = c.washSheen;
    _veil.sheenRough = c.washSheenRough * g.noiseFrequency;
    _veil.sheenSpeed = c.washSheenSpeed * speed;
    _veil.floorFresnel = c.washFresnel * g.fresnel;
    _veil.pool = c.washPool * rise;
    _veil.poolWidth = c.washPoolWidth;
    _veil.poolLength = c.washPoolLength;
    _veil.poolSoft = c.washPoolSoft;
    // The floor's rings are an impact, and this spell has none.
    _veil.rings = 0;
    _veil.floorOpacity = c.washOpacity * g.opacity * (1 - gone);
    _veil.colorWet = c.colorWash;
    _veil.colorPool = c.colorPool;
    _veil.colorRing = c.colorRing;

    this.veil.update(this.age, _veil);

    this.drift.setGradient(getColor(c.colorDriftA), getColor(c.colorDriftB), getColor(c.colorDriftC), getColor(c.colorDriftD));
    this.drift.uniforms.uGravity.value.set(0, c.driftRise, 0);
    this.drift.uniforms.uSizeScale.value = c.driftSize * g.particleSize * 7;
    this.drift.uniforms.uLifeScale.value = c.driftLifetime * 0.5 * g.particleLifetime;
    // Metres a second are here, not on each mote, so the setting reaches motes already out.
    this.drift.uniforms.uSpeedScale.value = c.driftSpeed * g.particleSpeed;
    this.drift.uniforms.uOpacity.value = g.opacity;
    this.drift.uniforms.uGlow.value = c.veilGlow * g.glow;
    this.drift.uniforms.uTurbulence.value = c.driftTurbulence * g.turbulence;
  }

  /** Motes through the space the ring encloses. */
  private driftFx(dt: number, rise: number): void {
    const c = settings.aurora;
    const g = settings.global;
    const count = Math.round(this.driftEmitter.tick(dt, c.driftRate * rise) * g.particleCount);
    if (count <= 0) return;

    this.pointAt(1, _centre);
    _pos.set(_centre.x, c.veilHeight * c.driftCeiling * 0.5, _centre.z);

    _emit.position = _pos;
    _emit.radius = c.zoneRadius * c.veilSpread * c.driftSpread;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = 1;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.75;
    _emit.life = c.driftLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.drift.emit(count, _emit);
  }

  /** The light hangs over the ring. */
  private placeLight(): void {
    this.pointAt(1, this.position);
    this.position.y = settings.aurora.lightHeight;
  }

  onTravel(dt: number): void {
    // The sheets come up further the closer the cast gets to its point.
    const rise = saturate(this.u);
    this.sync(rise, 0);
    this.driftFx(dt, rise * 0.4);
    this.placeLight();
  }

  onImpact(): void {}

  /** `t` runs 0 to 1 through the hold, then 1 to 2 through the climb away. */
  onFade(dt: number, t: number): void {
    // It hangs on almost to the end and lets go quickly.
    const gone = t <= 1 ? 0 : Easing.inCubic(saturate(t - 1));
    this.sync(1, gone);
    this.driftFx(dt, 1 - gone);
    this.placeLight();
  }

  onDestroy(): void {
    this.veil.reset();
  }
}
