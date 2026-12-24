// Sinkhole: the ground cracks in a ring, drops out into a funnel with a black throat, swallows
// the rock that falls into it and closes again.
//
// The hole is real geometry: a disc of rings and spokes that a vertex shader sinks into a bowl.
// A ground field draws the cracked apron round it, and a Projectile drops rock into the throat.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { createAsteroidGeometry } from "../../geometry";
import { Easing, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { FlightMode, Projectile, Stagger, projectileParams } from "../../vfx/projectile";
import type { Shape } from "../../wesl";
import funnelWesl from "./sinkhole.wesl?raw";

const TAU = Math.PI * 2;
/** The most rocks that fall in. */
const MAX_CHUNKS = 48;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();

/** A disc as a grid: `position.x` is the angle as a fraction of a turn, `position.y` runs from 0
 * at the centre to 1 at the edge. */
function createFunnelGeometry(spokes: number, rings: number): THREE.BufferGeometry {
  const cols = spokes + 1;
  const positions = new Float32Array((rings + 1) * cols * 3);
  let o = 0;
  for (let r = 0; r <= rings; r++) {
    const u = r / rings;
    for (let s = 0; s <= spokes; s++) {
      positions[o++] = s / spokes;
      positions[o++] = u;
      positions[o++] = 0;
    }
  }

  const indices = new Uint16Array(rings * spokes * 6);
  let i = 0;
  for (let r = 0; r < rings; r++) {
    for (let s = 0; s < spokes; s++) {
      const inner0 = r * cols + s;
      const inner1 = inner0 + 1;
      const outer0 = inner0 + cols;
      const outer1 = outer0 + 1;
      indices[i++] = inner0;
      indices[i++] = outer0;
      indices[i++] = outer1;
      indices[i++] = inner0;
      indices[i++] = outer1;
      indices[i++] = inner1;
    }
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  geometry.setIndex(new THREE.BufferAttribute(indices, 1));
  return geometry;
}

export default class Sinkhole extends Ability {
  private funnel!: Shape;
  private funnelGeometry!: THREE.BufferGeometry;
  private spokes = 0;
  private rings = 0;
  /** The cracked ground round the hole. */
  private apron!: GroundField;
  private apronParams = groundFieldParams();
  /** The rock that falls in. */
  private chunkMaterial!: THREE.MeshStandardMaterial;
  private chunks!: Projectile;
  private chunkParams = projectileParams();
  private dust!: ParticleSystem;
  private pebbles!: ParticleSystem;
  private dustEmitter!: RateEmitter;
  private pebbleEmitter!: RateEmitter;
  /** Rolled per cast. */
  private seed = 0;
  /** Has the floor gone? */
  private blown = false;

  createShaders(): void {
    this.funnelGeometry = createFunnelGeometry(56, 36);
    this.spokes = 56;
    this.rings = 36;

    this.funnel = this.shape({
      name: "SinkholeFunnel",
      source: funnelWesl,
      geometry: this.funnelGeometry,
      blend: "blend",
      doubleSided: true,
      depthWrite: true,
      uniforms: {
        uCentre: new THREE.Vector3(),
        uRadius: 5, uApron: 1.45, uApronFade: 1.08, uDepth: 6.5, uDrop: 0, uWallCurve: 2.4, uLip: 0.3,
        uRough: 0.75, uRoughScale: 1.1, uCalve: 0, uCalveCells: 14, uCalveDrop: 0.95, uSpokes: 56, uRings: 36, uSeed: 0,
        uColorGround: new THREE.Color(), uColorWall: new THREE.Color(), uColorDeep: new THREE.Color(), uColorVoid: new THREE.Color(), uColorLip: new THREE.Color(),
        uAmbient: 0.28, uWrap: 0.42, uSpecular: 0.25, uGloss: 18, uDepthTint: 1.4, uStrata: 0.5, uStrataScale: 1.4, uGrit: 0.5, uGritScale: 9,
        uThroat: 0.16, uRimLight: 0.6, uOpacity: 1, uFade: 0,
      },
    });
    // Drawn whatever is in front of it, and writing its own depth: the hole is below the floor
    // it is cut into, and what falls in has to be hidden by its walls, not by the floor.
    this.funnel.material.depthFunc = THREE.AlwaysDepth;
    this.funnel.mesh.frustumCulled = false;
    this.funnel.mesh.renderOrder = 9;
    this.funnel.mesh.visible = false;

    this.apron = new GroundField(this.group, { mode: GroundMode.FUNNEL, additive: false, name: "SinkholeApron" });
    this.apronParams.centre = _centre;

    this.chunkMaterial = new THREE.MeshStandardMaterial({ color: 0xffffff, roughness: 0.95, metalness: 0, flatShading: true, transparent: true, depthWrite: true });
    this.chunks = new Projectile(this, {
      geometry: createAsteroidGeometry({ seed: 12.7, detail: 1, lumpiness: 0.34, noiseScale: 1.8, roughness: 0.22, cuts: 8, cutDepth: 0.3, craters: 3, craterDepth: 0.14, craterSize: 0.45 }),
      material: this.chunkMaterial,
      capacity: MAX_CHUNKS,
      trail: false,
      renderOrder: 12,
      castShadow: false,
      name: "Sinkhole",
    });
    this.chunkParams.mode = FlightMode.FALL;
    this.chunkParams.stagger = Stagger.HASH;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    this.dust = particles.get("sinkhole.dust", { capacity: 3000, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.3 });
    this.dust.uniforms.uDrag.value = 2.0;
    this.dust.uniforms.uEndSize.value = 4.0;
    this.dust.uniforms.uSizeIn.value = 0.1;
    this.dust.uniforms.uFadeIn.value = 0.12;
    this.dust.uniforms.uFadeOut.value = 0.34;

    this.pebbles = particles.get("sinkhole.pebbles", { capacity: 1400, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.2 });
    this.pebbles.uniforms.uDrag.value = 0.2;
    this.pebbles.uniforms.uEndSize.value = 0.7;
    this.pebbles.uniforms.uFadeOut.value = 0.55;

    this.dustEmitter = new RateEmitter();
    this.pebbleEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.chunks.count;
  }

  get impactDuration(): number {
    const c = settings.sinkhole;
    return Math.max(0.2, (c.crackTime + c.dropTime + c.lifetime) * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.2, settings.sinkhole.sinkTime);
  }

  lightShimmer(): number {
    return 0.9 + 0.1 * Math.sin(this.age * 2.7);
  }

  /** The middle of the hole, on the floor. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** Rebuilds the disc when its resolution moves. */
  private syncMesh(): void {
    const c = settings.sinkhole;
    const spokes = Math.max(12, Math.min(96, Math.round(c.spokes)));
    const rings = Math.max(8, Math.min(64, Math.round(c.rings)));
    if (spokes === this.spokes && rings === this.rings) return;

    const previous = this.funnelGeometry;
    this.funnelGeometry = createFunnelGeometry(spokes, rings);
    this.funnel.mesh.geometry = this.funnelGeometry;
    previous.dispose();
    this.spokes = spokes;
    this.rings = rings;
  }

  private syncUniforms(drop: number, calve: number, fade: number): void {
    const c = settings.sinkhole;
    const g = settings.global;
    const u = this.funnel.u;

    this.syncMesh();
    this.centrePoint(_centre);

    u.uCentre.value.copy(_centre);
    u.uRadius.value = Math.max(0.2, c.zoneRadius);
    u.uApron.value = c.apron;
    u.uApronFade.value = c.apronFade;
    u.uDepth.value = c.depth;
    u.uDrop.value = drop;
    u.uWallCurve.value = c.wallCurve;
    u.uLip.value = c.lip;
    u.uRough.value = c.rough * g.shaderIntensity;
    u.uRoughScale.value = c.roughScale * g.noiseFrequency;
    u.uCalve.value = calve;
    u.uCalveCells.value = Math.max(3, Math.round(c.calveCells));
    u.uCalveDrop.value = c.calveDrop;
    u.uSpokes.value = this.spokes;
    u.uRings.value = this.rings;
    u.uSeed.value = this.seed;

    u.uColorGround.value.copy(getColor(c.colorGround));
    u.uColorWall.value.copy(getColor(c.colorWall));
    u.uColorDeep.value.copy(getColor(c.colorDeep));
    u.uColorVoid.value.copy(getColor(c.colorVoid));
    u.uColorLip.value.copy(getColor(c.colorLip));
    u.uAmbient.value = c.ambient;
    u.uWrap.value = c.wrap;
    u.uSpecular.value = c.specular;
    u.uGloss.value = c.gloss;
    u.uDepthTint.value = c.depthTint;
    u.uStrata.value = c.strata * g.shaderIntensity;
    u.uStrataScale.value = c.strataScale * g.noiseFrequency;
    u.uGrit.value = c.grit * g.shaderIntensity;
    u.uGritScale.value = c.gritScale * g.noiseFrequency;
    u.uThroat.value = c.throat;
    u.uRimLight.value = c.rimLight * g.glow;
    u.uOpacity.value = c.opacity * g.opacity;
    u.uFade.value = fade;

    this.funnel.mesh.visible = fade > 0.003;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = c.dustSpeed * g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;

    this.pebbles.setGradient(getColor(c.colorPebbleA), getColor(c.colorPebbleB), getColor(c.colorPebbleC), getColor(c.colorPebbleD));
    this.pebbles.uniforms.uGravity.value.set(0, c.pebbleGravity, 0);
    this.pebbles.uniforms.uSizeScale.value = c.pebbleSize * g.particleSize * 7;
    this.pebbles.uniforms.uLifeScale.value = c.pebbleLifetime * 0.5 * g.particleLifetime;
    this.pebbles.uniforms.uSpeedScale.value = c.pebbleSpeed * g.particleSpeed;
    this.pebbles.uniforms.uOpacity.value = g.opacity;

    this.chunkMaterial.color.copy(getColor(c.colorDebris));
    this.chunkMaterial.roughness = c.debrisRoughness;
  }

  private syncApron(grow: number, fade: number): void {
    const c = settings.sinkhole;
    const g = settings.global;
    const p = this.apronParams;

    this.centrePoint(_centre);
    p.centre = _centre;
    p.yaw = Math.atan2(this.direction.x, this.direction.z);
    p.height = 0.02;
    p.radius = Math.max(0.2, c.zoneRadius);
    p.grow = grow;
    p.fade = fade;
    p.seed = this.seed;

    p.edge = c.fieldEdge;
    p.ragged = c.fieldRagged;
    p.raggedScale = c.fieldRaggedScale;
    p.warp = c.fieldWarp;
    p.relief = c.fieldRelief;
    p.cell = c.fieldCell;
    p.cellJitter = c.fieldCellJitter;
    p.seam = c.fieldSeam;
    p.thickness = c.fieldThickness;
    p.lift = c.fieldLift;
    p.depth = c.fieldDepth;
    p.sharp = c.fieldSharp;
    p.detail = c.fieldDetail;
    p.parallax = c.fieldParallax;
    p.opacity = c.fieldOpacity;

    p.colorBase = c.colorFieldBase;
    p.colorEdge = c.colorFieldEdge;
    p.colorGlow = c.colorFieldGlow;
    p.colorDeep = c.colorFieldDeep;

    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;

    this.apron.update(p);
  }

  private syncChunks(): void {
    const c = settings.sinkhole;
    const g = settings.global;
    const p = this.chunkParams;

    this.chunks.setBasis(this.origin, this.direction, this.side, this.length);

    p.mode = FlightMode.FALL;
    p.stagger = Stagger.HASH;
    p.count = Math.min(MAX_CHUNKS, Math.round(c.debrisCount * g.particleCount));
    p.radius = c.debrisRadius;
    p.sizeJitter = c.debrisSizeJitter;
    p.spin = c.debrisSpin;
    p.align = 0;
    p.stretch = 1;
    p.flash = c.debrisFlash;

    // From a ring above the rim...
    p.skyBack = c.debrisBack - this.length;
    p.skyHeight = c.debrisLaunchHeight;
    p.skyScatter = c.debrisSpread * c.zoneRadius;
    // ...into the throat, below the floor.
    p.zoneRadius = c.debrisSinkSpread * c.zoneRadius;
    p.zoneBias = 0.5;
    p.landHeight = -c.debrisSinkDepth;
    p.landInZone = true;

    p.pathCurve = c.debrisPathCurve;
    p.apex = 0;
    p.weaveSide = 0;
    p.weaveUp = 0;

    p.flightTime = c.debrisFlightTime;
    p.speedJitter = c.debrisSpeedJitter;
    p.lead = c.debrisLead;
    p.window = c.debrisWindow;
    p.fillBias = c.debrisFillBias;
    p.fillScatter = c.debrisFillScatter;
    p.hashCell = c.debrisHashCell;
    p.linger = 0;
    p.sink = 0;

    this.chunks.update(this.age, p);
  }

  onSpawn(): void {
    this.dustEmitter.reset();
    this.pebbleEmitter.reset();
    this.blown = false;
    this.seed = rand() * 100;
    this.chunks.roll(this.seed);
    this.chunks.reset();

    this.apron.setVisible(true);
    this.syncUniforms(0, 0, 0);
    this.syncApron(0, 1);
  }

  /** The floor goes. */
  private blast(): void {
    const c = settings.sinkhole;
    const g = settings.global;
    const time = frame.uTime.value;

    this.centrePoint(_pos);
    _pos.y = 0.35;
    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.burstSize * 0.3,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 1.2,
      intensity: c.burstIntensity,
      opacity: 0.85,
      fresnel: 1.0,
      displace: 0.75,
      squash: 0.45,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.centrePoint(_pos);
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.8,
      width: 0.06,
      intensity: 0.8,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    _pos.y = 0.25;
    _emit.position = _pos;
    _emit.radius = c.zoneRadius * 0.95;
    _emit.direction = _dir.set(0, saturate(c.blastLift), 0);
    _emit.speed = c.blastSpeed;
    _emit.speedVariance = 0.7;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 1.5;
    _emit.sizeVariance = 0.6;
    _emit.life = c.dustLifetime * 1.4;
    _emit.lifeVariance = 0.45;
    _emit.spin = 0.5;
    _emit.tint = null;
    _emit.time = time;
    this.dust.emit(Math.round(c.blastDust * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.6 * g.explosionIntensity;
  }

  /** Dust off the hole and pebbles running down its wall while it is open. */
  private settleFx(dt: number, scale: number, drop: number): void {
    const c = settings.sinkhole;
    const g = settings.global;
    const time = frame.uTime.value;
    if (drop < 0.05) return;

    this.centrePoint(_centre);

    const dustCount = Math.round(this.dustEmitter.tick(dt, c.dustRate * scale) * g.particleCount);
    if (dustCount > 0) {
      _pos.copy(_centre);
      _pos.y = 0.2;
      _emit.position = _pos;
      _emit.radius = c.zoneRadius * 0.8;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.dustSpeed;
      _emit.speedVariance = 0.75;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 1.1;
      _emit.sizeVariance = 0.5;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.35;
      _emit.tint = null;
      _emit.time = time;
      this.dust.emit(dustCount, _emit);
    }

    const pebbleCount = Math.round(this.pebbleEmitter.tick(dt, c.pebbleRate * scale) * g.particleCount);
    if (pebbleCount > 0) {
      // From a band of the wall near the rim, down and in.
      const band = 1 - saturate(c.pebbleBand) * rand();
      const angle = rand() * TAU;
      const r = c.zoneRadius * band;
      _pos.set(_centre.x + Math.cos(angle) * r, 0, _centre.z + Math.sin(angle) * r);
      _pos.y = -c.depth * Math.pow(Math.max(0, 1 - band), Math.max(0.05, c.wallCurve)) * drop;
      _emit.position = _pos;
      _emit.radius = c.zoneRadius * 0.06;
      _emit.direction = _dir.set(_centre.x - _pos.x, 0, _centre.z - _pos.z).normalize().multiplyScalar(0.45).setY(-1).normalize();
      _emit.speed = c.pebbleSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.4;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.7;
      _emit.life = c.pebbleLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 9;
      _emit.tint = null;
      _emit.time = time;
      this.pebbles.emit(pebbleCount, _emit);
    }
  }

  onTravel(dt: number): void {
    const c = settings.sinkhole;
    this.syncUniforms(0, 0, 0);
    // The cracks run out across the zone as the cast travels.
    this.syncApron(this.u * 0.75, 1);
    this.syncChunks();
    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
    this.centrePoint(this.position);
  }

  onImpact(): void {
    this.centrePoint(this.position);
  }

  onFade(dt: number, t: number): void {
    const c = settings.sinkhole;
    const crackTime = Math.max(0.02, c.crackTime);
    const dropTime = Math.max(0.02, c.dropTime);
    const held = this.phase === AbilityPhase.IMPACT ? this.impactTime : this.impactDuration;

    const crack = saturate(held / crackTime);
    const drop = Easing.inOutCubic(saturate((held - crackTime) / dropTime));
    const calve = saturate(c.calve) * saturate((held - crackTime * 0.55) / (dropTime * 1.5));

    // Closing: the bowl rises back first, then the whole thing fades.
    let fade = 1;
    let open = drop;
    if (this.phase === AbilityPhase.FADE) {
      const shut = saturate(this.fadeTime / Math.max(0.05, c.sinkTime));
      open = drop * (1 - Easing.inCubic(shut));
      fade = 1 - Easing.inQuad(saturate((shut - 0.55) / 0.45));
    }

    this.syncUniforms(open, calve, fade);
    this.syncApron(1, fade);
    this.syncChunks();

    if (!this.blown && drop > 0.06) {
      this.blown = true;
      this.blast();
    }

    const shake = this.phase === AbilityPhase.IMPACT ? c.settleShake : c.settleShake * (2 - t);
    this.ctx.shake.rumble(shake * (0.4 + 0.6 * crack) * open * settings.global.cameraShake, dt);

    this.settleFx(dt, fade * (t <= 1 ? 1 : 0.35), open);
    this.centrePoint(this.position);
  }

  onDestroy(): void {
    this.chunks.reset();
    this.apron.setVisible(false);
    this.funnel.mesh.visible = false;
    this.funnel.u.uFade.value = 0;
    this.blown = false;
  }

  dispose(): void {
    this.funnelGeometry.dispose();
    this.apron.dispose();
    this.chunks.dispose();
    this.chunkMaterial.dispose();
    super.dispose();
  }
}
