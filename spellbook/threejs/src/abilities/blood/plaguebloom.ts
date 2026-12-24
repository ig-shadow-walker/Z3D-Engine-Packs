// Plague Bloom: a patch of ground that seeps, blisters and boils, under a dome of gas. The
// pustules are one ground field, the stain under them another, the gas one volume; each pustule
// that bursts vents a puff and a spatter exactly where the shader pops it.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { frame } from "../../frame";
import { Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { HullShape, Medium, VolumeHull } from "../../vfx/volume_hull";

/** Where in a pustule's cycle it bursts: the ground field's own number. */
const BURST_PHASE = 0.8;
/** The most cells looked at each way from the centre. */
const MAX_CELL_SPAN = 14;
const MAX_VENTS_PER_FRAME = 3;
const TAU = Math.PI * 2;

// The ground field's cell hashes, in the shader's own single precision, so a vent lands on the
// pustule that bursts.
const f32 = Math.fround;
const K_1031 = f32(0.1031);
const K_1030 = f32(0.103);
const K_0973 = f32(0.0973);
const K_3333 = f32(33.33);
const K_ID_X = f32(31.7);
const K_ID_Y = f32(57.1);
const K_OFF_X = f32(7.13);
const K_OFF_Y = f32(113.17);

const fract32 = (x: number): number => f32(x - Math.floor(x));
const dot2 = (x: number, y: number, ax: number, ay: number): number => f32(f32(f32(x) * ax) + f32(f32(y) * ay));

function hash11(p: number): number {
  p = fract32(f32(p * K_1031));
  p = f32(p * f32(p + K_3333));
  p = f32(p * f32(p + p));
  return fract32(p);
}

let _h21x = 0;
let _h21y = 0;
function hash21(p: number): void {
  let x = fract32(f32(p * K_1031));
  let y = fract32(f32(p * K_1030));
  let z = fract32(f32(p * K_0973));
  const d = f32(f32(f32(x * f32(y + K_3333)) + f32(y * f32(z + K_3333))) + f32(z * f32(x + K_3333)));
  x = f32(x + d);
  y = f32(y + d);
  z = f32(z + d);
  _h21x = fract32(f32(f32(x + y) * z));
  _h21y = fract32(f32(f32(x + z) * y));
}

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _pustule = groundFieldParams();
const _stain = groundFieldParams();

export default class Plaguebloom extends Ability {
  private stain!: GroundField;
  private pustules!: GroundField;
  private cloud!: VolumeHull;
  private puffs!: ParticleSystem;
  private spatter!: ParticleSystem;
  private spores!: ParticleSystem;
  private sporeEmitter!: RateEmitter;
  private seed = 0;
  private boilClock = 0;
  private cells = 0;
  private vents = 0;

  createShaders(): void {
    this.stain = new GroundField(this.group, { mode: GroundMode.POOL, additive: false, renderOrder: 5, name: "plaguebloom.stain" });
    this.pustules = new GroundField(this.group, { mode: GroundMode.PUSTULE, additive: false, renderOrder: 6, name: "plaguebloom.pustules" });

    this.cloud = new VolumeHull({ hull: HullShape.DOME, medium: Medium.GAS_BOIL, prefix: "gas", maxSteps: 48, renderOrder: 12 });
    this.group.add(this.cloud.mesh);

    this.seed = 0;
    this.boilClock = 0;
    this.cells = 0;
    this.vents = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // The gas a vent throws up.
    this.puffs = particles.get("plaguebloom.puff", { capacity: 720, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 0.9 });
    this.puffs.uniforms.uDrag.value = 1.9;
    this.puffs.uniforms.uEndSize.value = 3.4;
    this.puffs.uniforms.uSizeIn.value = 0.1;
    this.puffs.uniforms.uFadeIn.value = 0.14;
    this.puffs.uniforms.uFadeOut.value = 0.35;

    // The wet that goes with it.
    this.spatter = particles.get("plaguebloom.spatter", { capacity: 480, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.2 });
    this.spatter.uniforms.uDrag.value = 0.4;
    this.spatter.uniforms.uEndSize.value = 0.55;
    this.spatter.uniforms.uFadeOut.value = 0.62;

    // Motes adrift in the cloud.
    this.spores = particles.get("plaguebloom.spore", { capacity: 300, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.5 });
    this.spores.uniforms.uDrag.value = 1.5;
    this.spores.uniforms.uEndSize.value = 0.4;
    this.spores.uniforms.uSizeIn.value = 0.14;
    this.spores.uniforms.uFadeIn.value = 0.2;
    this.spores.uniforms.uFadeOut.value = 0.45;

    this.sporeEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.cells;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.plaguebloom.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.plaguebloom.fadeTime);
  }

  lightShimmer(): number {
    const c = settings.plaguebloom;
    return 1 + c.lightBreath * Math.sin(this.age * c.lightBreathSpeed * TAU);
  }

  private footprint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out);
  }

  private cellPitch(): number {
    return 1 / Math.max(0.05, settings.plaguebloom.gasBoilScale);
  }

  private boilRate(): number {
    return settings.plaguebloom.gasBoilRate * settings.global.noiseSpeed;
  }

  onSpawn(): void {
    this.sporeEmitter.reset();
    this.stain.clearMarks();
    this.pustules.clearMarks();
    this.seed = rand() * 100;
    this.boilClock = frame.uTime.value;
    this.cells = 0;
    this.vents = 0;
    this.syncBloom(0, 0, 0);
  }

  /** `seep` is the travel, `boil` the rise after the impact, `disperse` the fade. */
  private syncBloom(seep: number, boil: number, disperse: number): void {
    const c = settings.plaguebloom;
    const g = settings.global;
    this.footprint(_centre);

    const open = Math.max(seep * 0.5, boil);
    const gone = Easing.inQuad(saturate(disperse));
    const density = (c.seepDensity * seep * (1 - boil) + boil) * (1 - gone);
    const spread = c.cloudSpread * (0.5 + 0.5 * open) + c.disperseSpread * gone;
    const wide = Math.max(0.05, c.zoneRadius * spread);
    const tall = Math.max(0.05, c.cloudHeight * (0.28 + 0.72 * open));

    _pos.set(_centre.x, c.cloudLift + c.disperseLift * gone, _centre.z);
    this.cloud.place(_pos).setSize(wide, tall, wide).setFade(density).sync(c, g);

    const stainGrow = Math.max(seep, boil);
    _stain.centre = _centre;
    _stain.yaw = 0;
    _stain.height = c.stainHeight;
    _stain.radius = Math.max(0.05, c.zoneRadius * c.stainSpread);
    _stain.grow = stainGrow;
    _stain.recede = gone * c.stainRecede;
    _stain.seed = this.seed;
    _stain.edge = c.stainEdge;
    _stain.ragged = c.stainRagged;
    _stain.raggedScale = c.stainRaggedScale;
    _stain.warp = c.stainWarp;
    _stain.relief = c.stainRelief;
    _stain.normalStep = c.stainNormalStep;
    _stain.ambient = c.stainAmbient;
    _stain.wrap = c.stainWrap;
    _stain.specular = c.stainSpecular;
    _stain.gloss = c.stainGloss;
    _stain.parallax = c.stainParallax;
    _stain.cell = c.stainCell;
    _stain.thickness = c.stainThickness;
    _stain.lift = c.stainLift;
    _stain.depth = c.stainDepth;
    _stain.sharp = c.stainSharp;
    _stain.detail = c.stainDetail;
    _stain.speed = c.stainSpeed;
    _stain.flow = c.stainFlow;
    _stain.windAngle = c.stainWindAngle;
    _stain.additive = false;
    _stain.emissive = c.stainEmissive;
    _stain.opacity = c.stainOpacity;
    _stain.depthFade = c.stainDepthFade;
    _stain.fade = 1;
    _stain.colorBase = c.stainColorBase;
    _stain.colorEdge = c.stainColorEdge;
    _stain.colorGlow = c.stainColorGlow;
    _stain.colorDeep = c.stainColorDeep;
    _stain.noiseStrength = g.noiseStrength;
    _stain.noiseFrequency = g.noiseFrequency;
    _stain.noiseSpeed = g.noiseSpeed;
    _stain.opacityScale = g.opacity;
    this.stain.update(_stain);
    this.stain.setVisible(stainGrow > 0.004);

    _pustule.centre = _centre;
    _pustule.yaw = 0;
    _pustule.height = c.pustuleHeight;
    _pustule.radius = Math.max(0.05, c.zoneRadius);
    _pustule.grow = boil;
    _pustule.recede = gone;
    _pustule.seed = this.seed;
    _pustule.edge = c.pustuleEdge;
    _pustule.ragged = c.pustuleRagged;
    _pustule.raggedScale = c.pustuleRaggedScale;
    _pustule.warp = c.pustuleWarp;
    _pustule.relief = c.pustuleRelief;
    _pustule.normalStep = c.pustuleNormalStep;
    _pustule.ambient = c.pustuleAmbient;
    _pustule.wrap = c.pustuleWrap;
    _pustule.specular = c.pustuleSpecular;
    _pustule.gloss = c.pustuleGloss;
    _pustule.parallax = c.pustuleParallax;
    // The gas boils on the same cells at the same rate, so a blister of gas stands over each
    // pustule.
    _pustule.cell = this.cellPitch();
    _pustule.speed = c.gasBoilRate;
    _pustule.cellJitter = c.pustuleJitter;
    _pustule.seam = c.pustuleSeam;
    _pustule.thickness = c.pustuleSeam;
    _pustule.lift = c.pustuleLift;
    _pustule.depth = c.pustuleDepth;
    _pustule.sharp = c.pustuleSharp;
    _pustule.detail = c.pustuleDetail;
    _pustule.additive = false;
    _pustule.emissive = c.pustuleEmissive;
    _pustule.opacity = c.pustuleOpacity;
    _pustule.depthFade = c.pustuleDepthFade;
    _pustule.fade = 1;
    _pustule.colorBase = c.pustuleColorBase;
    _pustule.colorEdge = c.pustuleColorEdge;
    _pustule.colorGlow = c.pustuleColorGlow;
    _pustule.colorDeep = c.pustuleColorDeep;
    _pustule.noiseStrength = g.noiseStrength;
    _pustule.noiseFrequency = g.noiseFrequency;
    _pustule.noiseSpeed = g.noiseSpeed;
    _pustule.opacityScale = g.opacity;
    this.pustules.update(_pustule);
    this.pustules.setVisible(boil > 0.004);

    this.puffs.setGradient(getColor(c.colorPuffA), getColor(c.colorPuffB), getColor(c.colorPuffC), getColor(c.colorPuffD));
    this.puffs.uniforms.uGravity.value.set(0, c.puffRise, 0);
    this.puffs.uniforms.uSizeScale.value = c.puffSize * g.particleSize;
    this.puffs.uniforms.uLifeScale.value = c.puffLifetime * 0.5 * g.particleLifetime;
    this.puffs.uniforms.uSpeedScale.value = c.puffSpeed * g.particleSpeed;
    this.puffs.uniforms.uOpacity.value = c.puffOpacity * g.opacity;
    this.puffs.uniforms.uTurbulence.value = c.puffTurbulence * g.turbulence;

    this.spatter.setGradient(getColor(c.colorSpatterA), getColor(c.colorSpatterB), getColor(c.colorSpatterC), getColor(c.colorSpatterD));
    this.spatter.uniforms.uGravity.value.set(0, c.spatterGravity, 0);
    this.spatter.uniforms.uSizeScale.value = c.spatterSize * g.particleSize * 7;
    this.spatter.uniforms.uLifeScale.value = c.spatterLifetime * 0.5 * g.particleLifetime;
    this.spatter.uniforms.uSpeedScale.value = c.spatterSpeed * g.particleSpeed;
    this.spatter.uniforms.uOpacity.value = g.opacity;

    this.spores.setGradient(getColor(c.colorSporeA), getColor(c.colorSporeB), getColor(c.colorSporeC), getColor(c.colorSporeD));
    this.spores.uniforms.uGravity.value.set(0, c.sporeRise, 0);
    this.spores.uniforms.uSizeScale.value = c.sporeSize * g.particleSize * 7;
    this.spores.uniforms.uLifeScale.value = c.sporeLifetime * 0.5 * g.particleLifetime;
    this.spores.uniforms.uSpeedScale.value = c.sporeSpeed * g.particleSpeed;
    this.spores.uniforms.uOpacity.value = g.opacity;
    this.spores.uniforms.uGlow.value = c.pustuleEmissive * g.glow;
    this.spores.uniforms.uTurbulence.value = c.sporeTurbulence * g.turbulence;
  }

  /** Walks the pustule cells the shader draws and vents the ones that burst this frame. */
  private vent(boil: number): void {
    this.vents = 0;
    this.cells = 0;
    const c = settings.plaguebloom;
    const g = settings.global;
    const now = frame.uTime.value;
    const prev = this.boilClock;
    this.boilClock = now;
    if (boil <= 0.02) return;
    if (!(now > prev)) return;

    const cell = this.cellPitch();
    const rateBase = this.boilRate();
    const jitter = c.pustuleJitter;
    const share = c.ventShare;
    const radius = Math.max(0.05, c.zoneRadius) * boil;
    const radiusSq = (radius + cell) * (radius + cell);
    const span = Math.min(MAX_CELL_SPAN, Math.ceil(radius / cell) + 1);
    this.footprint(_centre);

    const puffCount = Math.max(0, Math.round(c.ventPuffs * g.particleCount));
    const spatterCount = Math.max(0, Math.round(c.ventSpatter * g.particleCount));
    const time = now;

    for (let j = -span; j <= span; j++) {
      for (let i = -span; i <= span; i++) {
        const cx = i * cell;
        const cz = j * cell;
        if (cx * cx + cz * cz > radiusSq) continue;
        this.cells++;

        const id = hash11(dot2(i, j, K_ID_X, K_ID_Y));
        if (id > share) continue;

        // The cell's clock, as the shader counts it, shifted so a whole number passes at the
        // burst.
        const rate = rateBase * (0.55 + 0.9 * id);
        const bias = id * 7.13 + this.seed - BURST_PHASE;
        if (Math.floor(now * rate + bias) <= Math.floor(prev * rate + bias)) continue;
        if (this.vents >= MAX_VENTS_PER_FRAME) continue;

        hash21(dot2(i, j, K_OFF_X, K_OFF_Y));
        const sx = (i + lerp(0.5, _h21x, jitter)) * cell;
        const sz = (j + lerp(0.5, _h21y, jitter)) * cell;
        if (sx * sx + sz * sz > radius * radius) continue;
        _pos.set(_centre.x + sx, c.pustuleLift * 0.5, _centre.z + sz);

        if (puffCount > 0) {
          _emit.position = _pos;
          _emit.radius = c.ventRadius;
          _emit.direction = _dir.set(0, 1, 0);
          _emit.speed = 1;
          _emit.speedVariance = 0.6;
          _emit.spread = 0.75;
          _emit.inherit = null;
          _emit.anchor = null;
          _emit.size = 0.6;
          _emit.sizeVariance = 0.5;
          _emit.life = c.puffLifetime;
          _emit.lifeVariance = 0.45;
          _emit.spin = 0.25;
          _emit.tint = null;
          _emit.time = time;
          this.puffs.emit(puffCount, _emit);
        }
        if (spatterCount > 0) {
          _emit.position = _pos;
          _emit.radius = c.ventRadius * 0.4;
          _emit.direction = _dir.set(0, 1, 0);
          _emit.speed = 1;
          _emit.speedVariance = 0.8;
          _emit.spread = 0.85;
          _emit.inherit = null;
          _emit.anchor = null;
          _emit.size = 0.12;
          _emit.sizeVariance = 0.7;
          _emit.life = c.spatterLifetime;
          _emit.lifeVariance = 0.5;
          _emit.spin = 9;
          _emit.tint = null;
          _emit.time = time;
          this.spatter.emit(spatterCount, _emit);
        }
        this.vents++;
      }
    }

    // Each burst flickers the light.
    this.lightBoost = Math.min(this.lightBoost + this.vents * c.ventLight, c.lightIntensity);
  }

  private sporeFx(dt: number, boil: number): void {
    const c = settings.plaguebloom;
    const g = settings.global;
    const count = Math.round(this.sporeEmitter.tick(dt, c.sporeRate * boil) * g.particleCount);
    if (count <= 0) return;

    this.footprint(_centre);
    _pos.set(_centre.x, c.cloudHeight * c.sporeCeiling * 0.5, _centre.z);
    _emit.position = _pos;
    _emit.radius = c.zoneRadius * c.sporeSpread;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = 1;
    _emit.speedVariance = 0.8;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.1;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sporeLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.spores.emit(count, _emit);
  }

  onTravel(_dt: number): void {
    const c = settings.plaguebloom;
    this.syncBloom(this.u, 0, 0);
    this.position.y = c.lightHeight;
    this.boilClock = frame.uTime.value;
  }

  onImpact(): void {
    this.boilClock = frame.uTime.value;
  }

  onFade(dt: number, t: number): void {
    const c = settings.plaguebloom;
    const held = t <= 1;
    const boil = held ? Easing.outQuad(saturate((t * this.impactDuration) / Math.max(0.01, c.riseTime))) : 1;
    const disperse = held ? 0 : Math.pow(saturate(t - 1), Math.max(0.05, c.disperseCurve));

    this.syncBloom(1, boil, disperse);
    this.vent(boil * (1 - disperse));
    this.sporeFx(dt, boil * (1 - disperse));

    this.footprint(this.position);
    this.position.y = c.lightHeight;
  }

  onDestroy(): void {
    this.cloud.setFade(0);
    this.stain.setVisible(false);
    this.pustules.setVisible(false);
    this.cells = 0;
    this.vents = 0;
  }

  dispose(): void {
    this.cloud.dispose();
    this.stain.dispose();
    this.pustules.dispose();
    super.dispose();
  }
}
