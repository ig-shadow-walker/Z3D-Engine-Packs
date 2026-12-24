// A live liquid heightfield (the reference's vfx/LiquidSurface.js): lava, blood, water. One
// subdivided sheet whose shader displaces it by four directional waves, chop, ripple packets and,
// in WAVE mode, one travelling crest that curls over; the shading knows how fast the skin is
// moving, and from that draws a crust that cracks along the flow, and foam (liquid_surface.wesl).
//
//   const _o = liquidParams();                                   // module scope
//   this.pool = new LiquidSurface({ mode: LiquidMode.POOL, segments: 96 });   // in createShaders
//   this.group.add(this.pool.object3D);
//   this.pool.setPlacement(centre, this.direction, UP);          // every frame
//   _o.sizeX = _o.sizeZ = c.zoneRadius * 2;
//   this.pool.visible = true;
//   this.pool.update(this.age, _o);
//   this.pool.rippleAtWorld(hit, 1);                             // when something lands in it
//   this.pool.reset();                                           // in onDestroy

import * as THREE from "three/webgpu";
import { putColor } from "../color";
import { frame, fx } from "../frame";
import { settings } from "../settings";
import { makeShape, type Shape } from "../wesl";
import liquidSurfaceWesl from "./liquid_surface.wesl?raw";

export const LiquidMode = Object.freeze({
  /** A standing pool: swell, chop and ripples only. */
  POOL: 0,
  /** POOL plus one travelling crest that curls, thins and breaks. */
  WAVE: 1,
});

/** Ripple packets a sheet carries at once (the oldest is replaced). */
const RIPPLE_SLOTS = 8;

const DEFAULTS = {
  // The sheet.
  sizeX: 8, // metres, along the surface's +X
  sizeZ: 8, // metres, across
  fill: 1, // 0..1 of the half-extent the liquid reaches
  round: 1, // 0 rectangular footprint, 1 elliptical
  edgeSoft: 0.14, // 0..1 of the field over which the waterline fades
  edgeNoise: 0.35, // 0..1 how ragged that line is
  edgeScale: 0.9, // cycles per metre of the raggedness
  seed: 0,
  opacity: 1,
  contactFade: 0.25, // metres of soft fade against opaque geometry

  // The swell: four directional waves.
  waveAmpA: 0.09, // metres
  waveAmpB: 0.05,
  waveAmpC: 0.03,
  waveAmpD: 0.02,
  waveLengthA: 5.5, // metres, crest to crest
  waveLengthB: 3.1,
  waveLengthC: 1.7,
  waveLengthD: 0.9,
  waveSpeedA: 1.1, // metres/second
  waveSpeedB: 0.8,
  waveSpeedC: 0.55,
  waveSpeedD: 0.4,
  waveAngleA: 0.0, // radians
  waveAngleB: 1.05,
  waveAngleC: 2.4,
  waveAngleD: 3.9,
  steepness: 0.45, // 0 sine, 1 Gerstner cusps. Above about 1 the mesh folds through itself.

  // Chop.
  chop: 0.035, // metres
  chopScale: 1.6, // cycles per metre
  chopSpeed: 0.35, // metres/second the field drifts
  detail: 0.012, // metres: fragment-only, lives in the normal
  detailScale: 7.5,
  detailSpeed: 0.9,

  // Ripples.
  rippleAmp: 0.18, // metres at strength 1
  rippleSpeed: 3.2, // metres/second the front travels
  rippleLength: 1.0, // metres, crest to crest inside the packet
  rippleWidth: 0.75, // metres of the gaussian envelope
  rippleDecay: 1.3, // seconds to 1/e
  rippleSpread: 2.6, // metres over which it also thins with radius

  // The flow field.
  flowAngle: 0, // radians, the bulk drift's bearing
  flowSpeed: 0.25, // metres/second
  flowRadial: 0.6, // metres/second outward at the centre
  flowRadialFall: 3.2, // metres to 1/e
  flowEddy: 0.5, // metres/second of curl swirl
  flowEddyScale: 0.28, // cycles per metre
  flowEddySpeed: 0.12, // Hz the eddies churn
  flowGravity: 2.2, // metres/second per unit of surface slope

  // The crust (0 for water and blood).
  crust: 0, // 0..1 master; 0 skips the whole block
  crustForm: 0.35, // m/s below which the skin is unbroken
  crustBreak: 1.5, // m/s above which there is none
  crustFormTime: 0.7, // seconds for the first skin to chill
  crackScale: 1.15, // cycles per metre across the flow
  crackStretch: 4.5, // how many times longer features are along it
  crackWidth: 0.18, // 0..1 of the field: the seam's width
  crustAdvect: 1, // 0..1 how strongly the pattern is carried by the flow
  crustPeriod: 2.4, // seconds before the flow map resets
  crustBump: 0.4, // 0..1 how much the skin roughens the normal
  seamGlow: 2.6,
  meltGlow: 1.2, // glow of the bare melt between the plates

  // Foam.
  foam: 0, // 0..1 master
  foamScale: 5.5, // cycles per metre of the speckle
  foamSharp: 1.4,
  foamCrest: 1.1, // how much the breaking lip seeds it
  foamSpeed: 0.5, // how much surface speed seeds it

  // The travelling wave (WAVE mode).
  waveFront: 0.5, // 0..1 along +X. The spell drives this.
  crestHeight: 1.1, // metres
  crestBack: 2.2, // metres: the back slope's 1/e length
  crestFace: 0.3, // metres: the front face's 1/e length
  crestCurl: 0.55, // metres of forward throw per metre of height
  crestWidth: 0.8, // 0..1 of the half-extent across the wave
  crestFeather: 0.3, // 0..1 of that, over which the ends die
  crestBreak: 0.35, // 0..1 how ragged the lip is
  crestBreakScale: 1.3, // cycles per metre along the lip

  // Shading.
  poolDepth: 0.4, // metres of liquid under the mean plane
  depthTint: 1.5, // Beer-Lambert density, per metre
  translucency: 1.0, // backlight through the folded lip
  ambient: 0.28,
  specular: 1.3,
  shininess: 64, // Blinn-Phong exponent
  fresnel: 1.1,
  envIntensity: 0.7,
  skyIntensity: 0.45,
  emissive: 0, // self-lit body: lava needs it, water must not have it
  glow: 1,
  normalEps: 0.045, // metres: the finite-difference step

  colorDeep: "#0a2230" as string | THREE.Color,
  colorShallow: "#2c7f92" as string | THREE.Color,
  colorCrust: "#120806" as string | THREE.Color,
  colorSeam: "#ff5a12" as string | THREE.Color,
  colorHot: "#ffe08a" as string | THREE.Color,
  colorFoam: "#eef6f8" as string | THREE.Color,
  colorSpec: "#ffffff" as string | THREE.Color,
  colorSky: "#3a5570" as string | THREE.Color,
};

export type LiquidParams = typeof DEFAULTS;

/** Every key `update()` takes, with its default. */
export function liquidParams(): LiquidParams {
  return { ...DEFAULTS };
}

const num = (v: number | undefined | null, d: number): number => (v === undefined || v === null ? d : v);

export interface LiquidOptions {
  /** Grid resolution per side: 96 is a good default (below about 48 the cusps facet). */
  segments?: number;
  mode?: number;
  /** A heightfield is a solid: its own crests hide its far side. */
  depthWrite?: boolean;
  /** Needed once `crestCurl` folds the sheet. */
  doubleSide?: boolean;
  renderOrder?: number;
  name?: string;
}

const _ax = new THREE.Vector3();
const _ay = new THREE.Vector3();
const _az = new THREE.Vector3();
const _rel = new THREE.Vector3();

export class LiquidSurface {
  readonly geometry: THREE.BufferGeometry;
  readonly material: THREE.Material;
  readonly mesh: THREE.Mesh;
  /** Its shape (its shader's floor follows the cast by itself). */
  readonly shape: Shape;
  // The packets: (u, v, born, strength). Fractions of the half-extents and a timestamp, never
  // metres, so standing ripples move with the sheet when it's resized.
  private readonly _ripples: THREE.Vector4[] = [];
  private _nextSlot = 0;
  private _now = 0;
  private _halfX = DEFAULTS.sizeX * 0.5;
  private _halfZ = DEFAULTS.sizeZ * 0.5;

  constructor({ segments = 96, mode = LiquidMode.POOL as number, depthWrite = true, doubleSide = true, renderOrder = 3, name = "LiquidSurface" }: LiquidOptions = {}) {
    const n = Math.max(2, Math.round(segments));

    // A unit square: every metre it occupies comes from uHalf in the vertex shader.
    this.geometry = new THREE.PlaneGeometry(1, 1, n, n);
    this.geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);

    for (let i = 0; i < RIPPLE_SLOTS; i++) this._ripples.push(new THREE.Vector4(0, 0, 0, 0));

    const color = (key: keyof LiquidParams) => new THREE.Color(DEFAULTS[key] as string);
    this.shape = makeShape(fx, {
      name: `${name}:surface`,
      source: liquidSurfaceWesl,
      geometry: this.geometry,
      blend: "blend",
      readsDepth: true,
      depthWrite,
      doubleSided: doubleSide,
      uniforms: {
        uAnchor: new THREE.Vector3(),
        uAxisX: new THREE.Vector3(1, 0, 0),
        uAxisY: new THREE.Vector3(0, 1, 0),
        uAxisZ: new THREE.Vector3(0, 0, 1),
        uColorDeep: color("colorDeep"),
        uColorShallow: color("colorShallow"),
        uColorCrust: color("colorCrust"),
        uColorSeam: color("colorSeam"),
        uColorHot: color("colorHot"),
        uColorFoam: color("colorFoam"),
        uColorSpec: color("colorSpec"),
        uColorSky: color("colorSky"),
        uWaveAmp: new THREE.Vector4(),
        uWaveLength: new THREE.Vector4(1, 1, 1, 1),
        uWaveSpeed: new THREE.Vector4(),
        uWaveAngle: new THREE.Vector4(),
        uRipples: this._ripples,
        uHalf: new THREE.Vector2(DEFAULTS.sizeX * 0.5, DEFAULTS.sizeZ * 0.5),
        uNow: 0,
        uSeed: DEFAULTS.seed,
        uMode: mode,
        uSteepness: DEFAULTS.steepness,
        uChop: DEFAULTS.chop,
        uChopScale: DEFAULTS.chopScale,
        uChopSpeed: DEFAULTS.chopSpeed,
        uDetail: DEFAULTS.detail,
        uDetailScale: DEFAULTS.detailScale,
        uDetailSpeed: DEFAULTS.detailSpeed,
        uRippleAmp: DEFAULTS.rippleAmp,
        uRippleSpeed: DEFAULTS.rippleSpeed,
        uRippleLength: DEFAULTS.rippleLength,
        uRippleWidth: DEFAULTS.rippleWidth,
        uRippleDecay: DEFAULTS.rippleDecay,
        uRippleSpread: DEFAULTS.rippleSpread,
        uWaveFront: DEFAULTS.waveFront,
        uCrestHeight: DEFAULTS.crestHeight,
        uCrestBack: DEFAULTS.crestBack,
        uCrestFace: DEFAULTS.crestFace,
        uCrestCurl: DEFAULTS.crestCurl,
        uCrestWidth: DEFAULTS.crestWidth,
        uCrestFeather: DEFAULTS.crestFeather,
        uCrestBreak: DEFAULTS.crestBreak,
        uCrestBreakScale: DEFAULTS.crestBreakScale,
        uFill: DEFAULTS.fill,
        uRound: DEFAULTS.round,
        uEdgeSoft: DEFAULTS.edgeSoft,
        uEdgeNoise: DEFAULTS.edgeNoise,
        uEdgeScale: DEFAULTS.edgeScale,
        uFlowAngle: DEFAULTS.flowAngle,
        uFlowSpeed: DEFAULTS.flowSpeed,
        uFlowRadial: DEFAULTS.flowRadial,
        uFlowRadialFall: DEFAULTS.flowRadialFall,
        uFlowEddy: DEFAULTS.flowEddy,
        uFlowEddyScale: DEFAULTS.flowEddyScale,
        uFlowEddySpeed: DEFAULTS.flowEddySpeed,
        uFlowGravity: DEFAULTS.flowGravity,
        uCrust: DEFAULTS.crust,
        uCrustForm: DEFAULTS.crustForm,
        uCrustBreak: DEFAULTS.crustBreak,
        uCrustFormTime: DEFAULTS.crustFormTime,
        uCrackScale: DEFAULTS.crackScale,
        uCrackStretch: DEFAULTS.crackStretch,
        uCrackWidth: DEFAULTS.crackWidth,
        uCrustAdvect: DEFAULTS.crustAdvect,
        uCrustPeriod: DEFAULTS.crustPeriod,
        uCrustBump: DEFAULTS.crustBump,
        uSeamGlow: DEFAULTS.seamGlow,
        uMeltGlow: DEFAULTS.meltGlow,
        uFoam: DEFAULTS.foam,
        uFoamScale: DEFAULTS.foamScale,
        uFoamSharp: DEFAULTS.foamSharp,
        uFoamCrest: DEFAULTS.foamCrest,
        uFoamSpeed: DEFAULTS.foamSpeed,
        uPoolDepth: DEFAULTS.poolDepth,
        uDepthTint: DEFAULTS.depthTint,
        uTranslucency: DEFAULTS.translucency,
        uAmbient: DEFAULTS.ambient,
        uSpecular: DEFAULTS.specular,
        uShininess: DEFAULTS.shininess,
        uFresnel: DEFAULTS.fresnel,
        uEnvIntensity: DEFAULTS.envIntensity,
        uSkyIntensity: DEFAULTS.skyIntensity,
        uEmissive: DEFAULTS.emissive,
        uGlow: DEFAULTS.glow,
        uOpacity: DEFAULTS.opacity,
        uNormalEps: DEFAULTS.normalEps,
        uContactFade: DEFAULTS.contactFade,
        uGlobalGlow: 1,
        uShaderIntensity: 1,
      },
    });
    this.material = this.shape.material;
    this.mesh = this.shape.mesh;
    this.mesh.name = name;
    this.mesh.renderOrder = renderOrder;
    // Placed entirely by the vertex shader.
    this.mesh.frustumCulled = false;
    this.mesh.matrixAutoUpdate = false;
    this.mesh.visible = false;
  }

  /** Add this to the spell's group. */
  get object3D(): THREE.Mesh {
    return this.mesh;
  }

  get uniforms(): Shape["u"] {
    return this.shape.u;
  }

  /** Always one. */
  get drawCalls(): number {
    return 1;
  }

  get visible(): boolean {
    return this.mesh.visible;
  }

  set visible(v: boolean) {
    this.mesh.visible = !!v;
  }

  get mode(): number {
    return this.shape.u.uMode.value;
  }

  /** POOL or WAVE: a number the shader branches on, free to change mid-cast. */
  set mode(m: number) {
    this.shape.u.uMode.value = m | 0;
  }

  /** Places the sheet: `anchor` is the centre of its mean plane, `along` its local +X (a WAVE
   * travels this way), `up` its normal at rest. */
  setPlacement(anchor: THREE.Vector3, along: THREE.Vector3, up: THREE.Vector3): this {
    const u = this.shape.u;
    u.uAnchor.value.copy(anchor);
    _ax.copy(along).normalize();
    _az.crossVectors(up, _ax).normalize();
    _ay.crossVectors(_ax, _az).normalize();
    u.uAxisX.value.copy(_ax);
    u.uAxisY.value.copy(_ay);
    u.uAxisZ.value.copy(_az);
    return this;
  }

  /** Injects a circular wave. `u` and `v` are -1..1 across the sheet's half-extents (no metres),
   * `strength` multiplies `rippleAmp`, `now` is the clock `update()` last saw unless given.
   * Returns the slot it took. */
  ripple(u: number, v: number, strength = 1, now = this._now): number {
    const slot = this._oldestSlot(now);
    this._ripples[slot].set(u, v, now, Math.max(0, strength));
    return slot;
  }

  /** The same from a point in the spell's space, measured against the live placement: call it
   * after `update()` on the frame it should be measured against. */
  rippleAtWorld(position: THREE.Vector3, strength = 1, now = this._now): number {
    const un = this.shape.u;
    _rel.copy(position).sub(un.uAnchor.value);
    const u = _rel.dot(un.uAxisX.value) / Math.max(this._halfX, 1e-4);
    const v = _rel.dot(un.uAxisZ.value) / Math.max(this._halfZ, 1e-4);
    return this.ripple(u, v, strength, now);
  }

  /** A free slot if there is one; otherwise the oldest, never the newest. */
  private _oldestSlot(now: number): number {
    let best = 0;
    let bestAge = -1;
    for (let i = 0; i < RIPPLE_SLOTS; i++) {
      const r = this._ripples[i];
      if (r.w <= 0) return i;
      const age = now - r.z;
      if (age > bestAge) {
        bestAge = age;
        best = i;
      }
    }
    // Round-robin as a tie-break so a burst of same-frame impacts spreads out.
    const slot = this._nextSlot;
    this._nextSlot = (this._nextSlot + 1) % RIPPLE_SLOTS;
    return bestAge > 0 ? best : slot;
  }

  clearRipples(): this {
    for (let i = 0; i < RIPPLE_SLOTS; i++) this._ripples[i].set(0, 0, 0, 0);
    this._nextSlot = 0;
    return this;
  }

  /** Hides it and blanks the packets: ready for the next cast. */
  reset(): this {
    this.clearRipples();
    this._now = 0;
    this.shape.u.uNow.value = 0;
    this.mesh.visible = false;
    return this;
  }

  /** Reads every measurement: call it every frame the sheet shows. `now` is seconds since the
   * cast began (the ripples' clock); `p` a plain object kept at module scope and refilled. */
  update(now: number, p: Partial<LiquidParams>): this {
    const u = this.shape.u;
    this._now = now;
    u.uNow.value = now;

    this._halfX = Math.max(num(p.sizeX, DEFAULTS.sizeX), 0.01) * 0.5;
    this._halfZ = Math.max(num(p.sizeZ, DEFAULTS.sizeZ), 0.01) * 0.5;
    u.uHalf.value.set(this._halfX, this._halfZ);
    u.uSeed.value = num(p.seed, DEFAULTS.seed);

    u.uWaveAmp.value.set(num(p.waveAmpA, DEFAULTS.waveAmpA), num(p.waveAmpB, DEFAULTS.waveAmpB), num(p.waveAmpC, DEFAULTS.waveAmpC), num(p.waveAmpD, DEFAULTS.waveAmpD));
    u.uWaveLength.value.set(num(p.waveLengthA, DEFAULTS.waveLengthA), num(p.waveLengthB, DEFAULTS.waveLengthB), num(p.waveLengthC, DEFAULTS.waveLengthC), num(p.waveLengthD, DEFAULTS.waveLengthD));
    u.uWaveSpeed.value.set(num(p.waveSpeedA, DEFAULTS.waveSpeedA), num(p.waveSpeedB, DEFAULTS.waveSpeedB), num(p.waveSpeedC, DEFAULTS.waveSpeedC), num(p.waveSpeedD, DEFAULTS.waveSpeedD));
    u.uWaveAngle.value.set(num(p.waveAngleA, DEFAULTS.waveAngleA), num(p.waveAngleB, DEFAULTS.waveAngleB), num(p.waveAngleC, DEFAULTS.waveAngleC), num(p.waveAngleD, DEFAULTS.waveAngleD));
    // Past about 1 the Gerstner term pulls vertices through one another.
    u.uSteepness.value = Math.min(num(p.steepness, DEFAULTS.steepness), 1.2);

    u.uChop.value = num(p.chop, DEFAULTS.chop);
    u.uChopScale.value = num(p.chopScale, DEFAULTS.chopScale);
    u.uChopSpeed.value = num(p.chopSpeed, DEFAULTS.chopSpeed);
    u.uDetail.value = num(p.detail, DEFAULTS.detail);
    u.uDetailScale.value = num(p.detailScale, DEFAULTS.detailScale);
    u.uDetailSpeed.value = num(p.detailSpeed, DEFAULTS.detailSpeed);

    u.uRippleAmp.value = num(p.rippleAmp, DEFAULTS.rippleAmp);
    u.uRippleSpeed.value = num(p.rippleSpeed, DEFAULTS.rippleSpeed);
    u.uRippleLength.value = num(p.rippleLength, DEFAULTS.rippleLength);
    u.uRippleWidth.value = num(p.rippleWidth, DEFAULTS.rippleWidth);
    u.uRippleDecay.value = num(p.rippleDecay, DEFAULTS.rippleDecay);
    u.uRippleSpread.value = num(p.rippleSpread, DEFAULTS.rippleSpread);

    u.uWaveFront.value = num(p.waveFront, DEFAULTS.waveFront);
    u.uCrestHeight.value = num(p.crestHeight, DEFAULTS.crestHeight);
    u.uCrestBack.value = num(p.crestBack, DEFAULTS.crestBack);
    u.uCrestFace.value = num(p.crestFace, DEFAULTS.crestFace);
    u.uCrestCurl.value = num(p.crestCurl, DEFAULTS.crestCurl);
    u.uCrestWidth.value = num(p.crestWidth, DEFAULTS.crestWidth);
    u.uCrestFeather.value = num(p.crestFeather, DEFAULTS.crestFeather);
    u.uCrestBreak.value = num(p.crestBreak, DEFAULTS.crestBreak);
    u.uCrestBreakScale.value = num(p.crestBreakScale, DEFAULTS.crestBreakScale);

    u.uFill.value = num(p.fill, DEFAULTS.fill);
    u.uRound.value = num(p.round, DEFAULTS.round);
    u.uEdgeSoft.value = num(p.edgeSoft, DEFAULTS.edgeSoft);
    u.uEdgeNoise.value = num(p.edgeNoise, DEFAULTS.edgeNoise);
    u.uEdgeScale.value = num(p.edgeScale, DEFAULTS.edgeScale);

    u.uFlowAngle.value = num(p.flowAngle, DEFAULTS.flowAngle);
    u.uFlowSpeed.value = num(p.flowSpeed, DEFAULTS.flowSpeed);
    u.uFlowRadial.value = num(p.flowRadial, DEFAULTS.flowRadial);
    u.uFlowRadialFall.value = num(p.flowRadialFall, DEFAULTS.flowRadialFall);
    u.uFlowEddy.value = num(p.flowEddy, DEFAULTS.flowEddy);
    u.uFlowEddyScale.value = num(p.flowEddyScale, DEFAULTS.flowEddyScale);
    u.uFlowEddySpeed.value = num(p.flowEddySpeed, DEFAULTS.flowEddySpeed);
    u.uFlowGravity.value = num(p.flowGravity, DEFAULTS.flowGravity);

    u.uCrust.value = num(p.crust, DEFAULTS.crust);
    u.uCrustForm.value = num(p.crustForm, DEFAULTS.crustForm);
    u.uCrustBreak.value = num(p.crustBreak, DEFAULTS.crustBreak);
    u.uCrustFormTime.value = num(p.crustFormTime, DEFAULTS.crustFormTime);
    u.uCrackScale.value = num(p.crackScale, DEFAULTS.crackScale);
    u.uCrackStretch.value = num(p.crackStretch, DEFAULTS.crackStretch);
    u.uCrackWidth.value = num(p.crackWidth, DEFAULTS.crackWidth);
    u.uCrustAdvect.value = num(p.crustAdvect, DEFAULTS.crustAdvect);
    u.uCrustPeriod.value = num(p.crustPeriod, DEFAULTS.crustPeriod);
    u.uCrustBump.value = num(p.crustBump, DEFAULTS.crustBump);
    u.uSeamGlow.value = num(p.seamGlow, DEFAULTS.seamGlow);
    u.uMeltGlow.value = num(p.meltGlow, DEFAULTS.meltGlow);

    u.uFoam.value = num(p.foam, DEFAULTS.foam);
    u.uFoamScale.value = num(p.foamScale, DEFAULTS.foamScale);
    u.uFoamSharp.value = num(p.foamSharp, DEFAULTS.foamSharp);
    u.uFoamCrest.value = num(p.foamCrest, DEFAULTS.foamCrest);
    u.uFoamSpeed.value = num(p.foamSpeed, DEFAULTS.foamSpeed);

    u.uPoolDepth.value = num(p.poolDepth, DEFAULTS.poolDepth);
    u.uDepthTint.value = num(p.depthTint, DEFAULTS.depthTint);
    u.uTranslucency.value = num(p.translucency, DEFAULTS.translucency);
    u.uAmbient.value = num(p.ambient, DEFAULTS.ambient);
    u.uSpecular.value = num(p.specular, DEFAULTS.specular);
    u.uShininess.value = num(p.shininess, DEFAULTS.shininess);
    u.uFresnel.value = num(p.fresnel, DEFAULTS.fresnel);
    u.uEnvIntensity.value = num(p.envIntensity, DEFAULTS.envIntensity);
    u.uSkyIntensity.value = num(p.skyIntensity, DEFAULTS.skyIntensity);
    u.uEmissive.value = num(p.emissive, DEFAULTS.emissive);
    u.uGlow.value = num(p.glow, DEFAULTS.glow);
    u.uOpacity.value = num(p.opacity, DEFAULTS.opacity);
    u.uNormalEps.value = num(p.normalEps, DEFAULTS.normalEps);
    u.uContactFade.value = num(p.contactFade, DEFAULTS.contactFade);
    u.uGlobalGlow.value = settings.global.glow;
    u.uShaderIntensity.value = settings.global.shaderIntensity;

    putColor(u.uColorDeep.value, p.colorDeep || undefined, DEFAULTS.colorDeep);
    putColor(u.uColorShallow.value, p.colorShallow || undefined, DEFAULTS.colorShallow);
    putColor(u.uColorCrust.value, p.colorCrust || undefined, DEFAULTS.colorCrust);
    putColor(u.uColorSeam.value, p.colorSeam || undefined, DEFAULTS.colorSeam);
    putColor(u.uColorHot.value, p.colorHot || undefined, DEFAULTS.colorHot);
    putColor(u.uColorFoam.value, p.colorFoam || undefined, DEFAULTS.colorFoam);
    putColor(u.uColorSpec.value, p.colorSpec || undefined, DEFAULTS.colorSpec);
    putColor(u.uColorSky.value, p.colorSky || undefined, DEFAULTS.colorSky);

    // (The shader places it by uAnchor; the mesh's own place is where it sorts.)
    this.mesh.position.copy(u.uAnchor.value);
    this.mesh.updateMatrix();
    this.shape.floor.value = frame.castFloor;
    return this;
  }

  /** Where the breaking lip is, in the spell's space: the point to emit droplets from. Only the
   * crest's profile (no chop, no ripples), so emitters leave a clean moving line. `p` is what
   * `update()` was given; `across` is -1..1 along the lip. */
  lipPosition(p: Partial<LiquidParams>, out: THREE.Vector3, across = 0): THREE.Vector3 {
    const u = this.shape.u;
    const halfX = Math.max(num(p.sizeX, DEFAULTS.sizeX), 0.01) * 0.5;
    const halfZ = Math.max(num(p.sizeZ, DEFAULTS.sizeZ), 0.01) * 0.5;

    const h = this.lipHeight(p, across);
    const x = (num(p.waveFront, DEFAULTS.waveFront) - 0.5) * halfX * 2 + h * num(p.crestCurl, DEFAULTS.crestCurl);
    const z = across * num(p.crestWidth, DEFAULTS.crestWidth) * halfZ;

    out.copy(u.uAnchor.value).addScaledVector(u.uAxisX.value, x).addScaledVector(u.uAxisY.value, h).addScaledVector(u.uAxisZ.value, z);
    return out;
  }

  /** The crest's height in metres at a -1..1 position along the lip. */
  lipHeight(p: Partial<LiquidParams>, across = 0): number {
    if (this.mode === LiquidMode.POOL) return 0;
    const width = Math.min(Math.max(num(p.crestWidth, DEFAULTS.crestWidth), 0), 1);
    const feather = Math.max(num(p.crestFeather, DEFAULTS.crestFeather), 1e-3);
    // `across` is a fraction of the crest's own width: the coordinate the shader thresholds.
    const a = Math.abs(across) * width;
    const edge0 = Math.max(width - feather, 0);
    const span = Math.max(width - edge0, 1e-4);
    const t = Math.min(Math.max((a - edge0) / span, 0), 1);
    const lateral = 1 - t * t * (3 - 2 * t);
    return num(p.crestHeight, DEFAULTS.crestHeight) * lateral;
  }

  dispose(): void {
    this.mesh.visible = false;
    this.geometry.dispose();
    this.material.dispose();
    this.mesh.parent?.remove(this.mesh);
  }
}
