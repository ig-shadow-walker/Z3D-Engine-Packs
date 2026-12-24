// Carapace: a dome of chitin plates that closes over the aimed spot.
//
// The dome is a PlateShell: the Voronoi cells of a half sphere, each a solid plate that flies in
// and locks against its neighbours from the ground up. Its footprint is the aim circle. The floor
// under it is a GroundField in plate mode that spreads with the dome, so the floor and the shell
// are one event.
//
// Three beats: motes run ahead of the front while it travels; at the impact the plates close (the
// impact phase is as long as the build, then the hold); through the fade the seams come apart
// along the tessellation and the dome is withdrawn. No shatter: the plates stop touching.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { Easing, clamp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { PlateShell, plateShellParams } from "../../vfx/colony";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";

const TAU = Math.PI * 2;

/** The most plates: `sites` is held to it. */
const MAX_PLATES = 96;

/** The most plates that may shed chips in one frame, so a dropped frame doesn't land thirty at
 * once. */
const CHIP_BATCH = 4;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _plate = new THREE.Vector3();
const _shell = plateShellParams();
const _apron = groundFieldParams();

export default class Carapace extends Ability {
  private shell!: PlateShell;
  /** The floor the dome grows out of, in the same interlocking plates. */
  private apron!: GroundField;
  private chips!: ParticleSystem;
  private dust!: ParticleSystem;
  private motes!: ParticleSystem;
  private dustEmitter!: RateEmitter;
  private moteEmitter!: RateEmitter;
  /** The one thing a cast keeps: it seeds the sites' spiral and the plates' dice. */
  private seed = 0;
  /** The seams have started to open. */
  private opened = false;
  /** Plates that have shed their chips. */
  private landed = 0;
  private live = 0;

  createShaders(): void {
    this.shell = new PlateShell(this, { capacity: MAX_PLATES, renderOrder: 2, castShadow: true, receiveShadow: true, name: "Carapace:shell" });
    this.apron = new GroundField(this.group, { mode: GroundMode.PLATE, additive: false, name: "CarapaceApron" });

    this.seed = 0;
    this.opened = false;
    this.landed = 0;
    this.live = 0;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Chips struck off a plate as it lands.
    this.chips = particles.get("carapace.chips", { capacity: 1400, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.chips.uniforms.uDrag.value = 0.4;
    this.chips.uniforms.uEndSize.value = 0.75;
    this.chips.uniforms.uFadeOut.value = 0.65;

    // Dust pushed out from under the rim.
    this.dust = particles.get("carapace.dust", { capacity: 1600, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.dust.uniforms.uDrag.value = 2.0;
    this.dust.uniforms.uEndSize.value = 3.0;
    this.dust.uniforms.uSizeIn.value = 0.14;
    this.dust.uniforms.uFadeIn.value = 0.2;
    this.dust.uniforms.uFadeOut.value = 0.32;

    // Motes: what gets out through the seams.
    this.motes = particles.get("carapace.motes", { capacity: 1800, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 1.6;
    this.motes.uniforms.uEndSize.value = 0.16;
    this.motes.uniforms.uSizeIn.value = 0.07;
    this.motes.uniforms.uFadeIn.value = 0.09;
    this.motes.uniforms.uFadeOut.value = 0.4;

    this.dustEmitter = new RateEmitter();
    this.moteEmitter = new RateEmitter();
  }

  /** A beat's length in seconds, under the global lifetime. */
  private span(seconds: number): number {
    return Math.max(0.01, seconds * settings.global.lifetime);
  }

  /** Seconds the dome takes to close, from the live plate count: worked out from `stagger` and
   * `lockTime`, so the phase and the build can't disagree. */
  private buildSpan(): number {
    const c = settings.carapace;
    const plates = Math.max(1, this.shell.plates);
    return this.span((plates - 1) * c.stagger + c.lockTime);
  }

  /** The build, then the hold. */
  get impactDuration(): number {
    return this.buildSpan() + this.span(settings.carapace.holdTime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.carapace.fadeTime);
  }

  get instanceCount(): number {
    return this.live;
  }

  /** Something in the dome breathes: a slow cosine, so the closed dome looks lived in. */
  lightShimmer(): number {
    const c = settings.carapace;
    return 1 - saturate(c.lightPulse) * 0.5 * (1 - Math.cos(this.age * c.lightPulseSpeed));
  }

  /** The footprint, in metres: what the aim circle measured out. */
  private get radius(): number {
    return Math.max(0.2, settings.carapace.zoneRadius);
  }

  /** The dome's crown height, in metres. */
  private get domeRise(): number {
    return this.radius * Math.max(0.05, settings.carapace.domeHeight);
  }

  /** Where the dome stands: the far end of the aimed line, on the floor. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** Seconds since the front arrived: zero while it is still on its way. */
  private sinceLand(): number {
    return this.phase === AbilityPhase.TRAVEL ? 0 : this.impactTime + this.fadeTime;
  }

  onSpawn(): void {
    this.dustEmitter.reset();
    this.moteEmitter.reset();
    this.opened = false;
    this.landed = 0;
    this.seed = rand() * 100;

    this.apron.setVisible(true);
    this.sync(1, 0);
    this.castFx();
  }

  /** The dome, the apron and the three particle systems from the settings. The dome is synced
   * whether or not it has started to close, so the one that arrives is the one the settings ask
   * for now. `fade`: 1 while the dome stands, down to 0 as it goes; `open`: 0..1 how far the
   * seams have come apart. */
  private sync(fade: number, open: number): void {
    const c = settings.carapace;
    const g = settings.global;
    const p = _shell;
    const now = this.sinceLand();
    const radius = this.radius;
    this.centrePoint(_centre);

    // Only these three cut the dome again.
    p.sites = clamp(Math.round(c.sites), 12, MAX_PLATES);
    p.seed = this.seed;
    p.jitter = Math.max(0, c.jitter * g.randomness);

    // The footprint is the aim circle, in both lateral axes.
    p.radiusX = radius;
    p.radiusZ = radius;
    p.radiusY = this.domeRise;
    p.thickness = c.thickness;
    // The seams open along the tessellation as the dome lets go: the whole exit.
    p.seam = c.seam + c.openSeam * open;
    p.flyOut = c.flyOut;
    p.tumbleSpin = c.tumbleSpin;
    p.tumbleSwing = c.tumbleSwing;

    // Scaled by the global lifetime here and in `buildSpan`, from the same two settings.
    p.stagger = c.stagger * g.lifetime;
    p.lockTime = c.lockTime * g.lifetime;
    p.orderScatter = c.orderScatter;
    // Held at full size and withdrawn late: `openRetract` above 1 keeps the dome its own size
    // while the seams are opening.
    p.retract = 1 - Math.pow(saturate(open), Math.max(0.2, c.openRetract));

    p.tintHeight = c.tintHeight;
    p.tintJitter = c.tintJitter * g.randomness;
    p.wrap = c.wrap;
    p.rimPow = c.rimPow;
    p.rimGain = c.rimGain;
    p.sheenPow = c.sheenPow;
    p.sheenGain = c.sheenGain;
    // The gaps are lit from inside, and get brighter as they widen.
    p.seamGlow = c.seamGlow * (1 + c.openSpill * open) * g.shaderIntensity;
    p.arriveGain = c.arriveGain;
    p.glow = c.glow * fade * g.glow;

    p.plateA = c.colorPlateA;
    p.plateB = c.colorPlateB;
    p.plateC = c.colorPlateC;
    p.plateD = c.colorPlateD;
    p.rimColor = c.colorRim;
    p.sheenColor = c.colorSheen;
    p.seamColor = c.colorSeam;
    p.arriveColor = c.colorArrive;

    this.shell.setPlacement(_centre, this.direction);
    this.shell.update(now, p);

    const a = _apron;
    a.centre = _centre;
    // The quad carries the caster's heading, so the plates' grain runs downrange and the relief
    // is lit from the side the dome is.
    a.yaw = Math.atan2(this.direction.x, this.direction.z);
    a.height = c.apronHeight;
    a.radius = radius * c.apronRadius;
    // The apron spreads with the dome, not ahead of it; receding takes it back out from the rim
    // inward.
    a.grow = this.shell.progress(now, p);
    a.recede = Easing.inQuad(saturate(open));
    a.fade = fade;
    a.seed = this.seed;

    a.edge = c.apronEdge;
    a.ragged = c.apronRagged;
    a.raggedScale = c.apronRaggedScale;
    a.warp = c.apronWarp;

    a.relief = c.apronRelief;
    a.ambient = c.apronAmbient;
    a.wrap = c.apronWrap;
    a.specular = c.apronSpecular;
    a.gloss = c.apronGloss;

    a.cell = c.apronCell;
    a.cellJitter = c.apronCellJitter;
    a.seam = c.apronSeam;
    a.thickness = c.apronThickness;
    a.lift = c.apronLift;

    a.additive = false;
    a.emissive = c.apronEmissive * g.shaderIntensity;
    a.opacity = c.apronOpacity;
    a.depthFade = c.apronDepthFade;
    a.colorBase = c.colorApronBase;
    a.colorEdge = c.colorApronEdge;
    a.colorGlow = c.colorApronGlow;
    a.colorDeep = c.colorApronDeep;

    a.noiseStrength = g.noiseStrength;
    a.noiseFrequency = g.noiseFrequency;
    a.noiseSpeed = g.noiseSpeed;
    a.opacityScale = g.opacity;

    this.apron.update(a);

    this.live = this.shell.count;
    this.syncParticles();
  }

  /** The three particle systems' colours and scales, every frame. */
  private syncParticles(): void {
    const c = settings.carapace;
    const g = settings.global;

    this.chips.setGradient(getColor(c.colorChipA), getColor(c.colorChipB), getColor(c.colorChipC), getColor(c.colorChipD));
    this.chips.uniforms.uGravity.value.set(0, c.chipGravity, 0);
    this.chips.uniforms.uSizeScale.value = c.chipSize * g.particleSize * 7;
    this.chips.uniforms.uLifeScale.value = c.chipLifetime * 0.5 * g.particleLifetime;
    this.chips.uniforms.uSpeedScale.value = g.particleSpeed;
    this.chips.uniforms.uOpacity.value = g.opacity;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = c.dustSpeed * g.particleSpeed;
    this.dust.uniforms.uOpacity.value = c.dustOpacity * g.opacity;
    this.dust.uniforms.uTurbulence.value = 0.35 * g.turbulence;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = 1.15 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;
  }

  /** The cast: a puff of motes off the hand, sent down the line. */
  private castFx(): void {
    const c = settings.carapace;
    const g = settings.global;

    _pos.copy(this.origin).addScaledVector(this.direction, 0.6);
    _pos.y = 1.2;

    _emit.position = _pos;
    _emit.radius = 0.16;
    _emit.direction = _dir.copy(this.direction);
    _emit.speed = c.moteSpeed * 4;
    _emit.speedVariance = 0.7;
    _emit.spread = 0.6;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.09;
    _emit.sizeVariance = 0.6;
    _emit.life = c.moteLifetime * 0.7;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.motes.emit(Math.round(22 * g.particleCount), _emit);

    this.lightBoost = c.lightIntensity * 0.3 * g.explosionIntensity;
  }

  /** Chips off each plate as it lands: `progress` is 0..1 of the dome that has locked. */
  private landingFx(progress: number): void {
    const c = settings.carapace;
    const g = settings.global;
    const plates = this.shell.plates;
    if (plates <= 0) return;

    const front = Math.floor(saturate(progress) * plates);
    const per = Math.round(c.chipLand * g.particleCount);
    let budget = CHIP_BATCH;
    while (this.landed < front && budget-- > 0) {
      const index = this.landed++;
      if (per <= 0) continue;
      this.shell.plateCentre(index, _shell, _plate);

      _emit.position = _plate;
      _emit.radius = 0.12;
      // Outward along the dome's own normal at that plate: a chip flicks off the face it was
      // struck against, not upward.
      _emit.direction = _dir.copy(_plate).sub(_centre).normalize();
      _emit.speed = c.chipSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.7;
      _emit.life = c.chipLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 9;
      _emit.tint = null;
      _emit.time = frame.uTime.value;
      this.chips.emit(per, _emit);
    }
  }

  /** Dust off the rim and motes out through the seams, while the dome stands. */
  private domeFx(dt: number, scale: number, open: number): void {
    const c = settings.carapace;
    const g = settings.global;
    const time = frame.uTime.value;
    const radius = this.radius;

    const dustCount = Math.round(this.dustEmitter.tick(dt, c.dustRate * scale) * g.particleCount);
    if (dustCount > 0) {
      // On the rim, on the floor: the dust is the dome pushing air out from under itself.
      const a = rand() * TAU;
      _pos.set(_centre.x + Math.cos(a) * radius, 0.08, _centre.z + Math.sin(a) * radius);
      _emit.position = _pos;
      _emit.radius = radius * 0.14;
      _emit.direction = _dir.set(Math.cos(a), 0.35, Math.sin(a)).normalize();
      _emit.speed = c.dustSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.7;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.9;
      _emit.sizeVariance = 0.5;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.3;
      _emit.tint = null;
      _emit.time = time;
      this.dust.emit(dustCount, _emit);
    }

    // The leak scales with the gaps: a sealed dome is nearly tight, an open one is pouring.
    const leak = scale * (1 + c.openSpill * 0.35 * open);
    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * leak) * g.particleCount);
    if (moteCount > 0) {
      // On the shell itself, at a random height: the seams are everywhere on it.
      const a = rand() * TAU;
      const h = rand();
      const r = radius * Math.sqrt(Math.max(0, 1 - h * h));
      _pos.set(_centre.x + Math.cos(a) * r, this.domeRise * h, _centre.z + Math.sin(a) * r);
      _emit.position = _pos;
      _emit.radius = radius * 0.08;
      _emit.direction = _dir.set(Math.cos(a) * 0.5, 1, Math.sin(a) * 0.5).normalize();
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.06;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(moteCount, _emit);
    }
  }

  /** The front arrives: a burst inside the footprint, a ring, cracks under the rim, dust. */
  private sealFx(): void {
    const c = settings.carapace;
    const g = settings.global;
    const radius = this.radius;
    this.centrePoint(_centre);

    _pos.copy(_centre).setY(this.domeRise * 0.35);
    this.ctx.bursts.spawn(BurstMode.EARTH, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.7,
      intensity: c.burstIntensity,
      opacity: 0.7,
      fresnel: 1.3,
      displace: 0.55,
      squash: 0.75,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _centre, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.6,
      width: 0.06,
      intensity: 1.0,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    // Fractures under the rim: the floor takes the weight of the dome, and this outlives the
    // cast.
    this.ctx.decals.spawn(DecalType.CRACK, _centre, {
      radius: c.crackRadius,
      life: c.crackLife,
      intensity: c.crackIntensity,
      width: 0.5,
      colorA: getColor(c.colorCrackDeep),
      colorB: getColor(c.colorCrack),
    });

    _emit.position = _centre;
    _emit.radius = radius * 0.9;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.dustSpeed * 3;
    _emit.speedVariance = 0.8;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 1.4;
    _emit.sizeVariance = 0.5;
    _emit.life = c.dustLifetime * 1.3;
    _emit.lifeVariance = 0.4;
    _emit.spin = 0.4;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.dust.emit(Math.round(40 * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorSealFlash), c.sealFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 0.9 * g.explosionIntensity;
  }

  /** The seams let go: chips and what was inside, straight up. */
  private openFx(): void {
    const c = settings.carapace;
    const g = settings.global;
    const radius = this.radius;
    this.centrePoint(_centre);

    _emit.position = _centre;
    _emit.radius = radius * 0.8;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.chipSpeed * 1.5;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.11;
    _emit.sizeVariance = 0.8;
    _emit.life = c.chipLifetime * 1.5;
    _emit.lifeVariance = 0.6;
    _emit.spin = 11;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.chips.emit(Math.round(c.openChips * g.particleCount), _emit);

    _emit.radius = radius * 0.5;
    _emit.speed = c.moteSpeed * 3.5;
    _emit.spread = 0.8;
    _emit.size = 0.08;
    _emit.life = c.moteLifetime * 1.4;
    _emit.spin = 0;
    this.motes.emit(Math.round(70 * g.particleCount), _emit);

    this.ctx.flash.trigger(getColor(c.colorOpenFlash), c.openFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * c.lightSpill * 0.4 * g.explosionIntensity;
  }

  onTravel(dt: number): void {
    this.sync(1, 0);

    // A few motes run out ahead of the front, so the footprint is announced before anything
    // lands on it. Off the line, so they don't read as a dotted trail.
    const c = settings.carapace;
    const g = settings.global;
    const count = Math.round(this.moteEmitter.tick(dt, c.moteRate * 0.4) * g.particleCount);
    if (count > 0) {
      this.pointAt(Math.max(0.05, this.u), _pos);
      _pos.y = randRange(0.1, 0.7);
      _emit.position = _pos;
      _emit.radius = 0.35;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.05;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime * 0.8;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = frame.uTime.value;
      this.motes.emit(count, _emit);
    }

    this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    this.landed = 0;
    this.sealFx();
    this.centrePoint(this.position);
    this.position.y = this.domeRise * settings.carapace.lightHeight;
  }

  onFade(dt: number, t: number): void {
    const c = settings.carapace;

    // `t` runs 0 to 1 through the close and the hold, then 1 to 2 as the seams open. Cubic on
    // the way out, so the dome holds together and then lets go.
    const open = saturate(t - 1);
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(open) * 0.85;

    if (!this.opened && open > 0) {
      this.opened = true;
      this.openFx();
    }

    this.sync(fade, open);

    const progress = this.shell.progress(this.sinceLand(), _shell);
    this.landingFx(progress);
    this.domeFx(dt, fade, open);

    // The light hangs inside the dome, and brightens as the seams widen: it is getting out.
    this.centrePoint(this.position);
    this.position.y = this.domeRise * saturate(c.lightHeight);
    this.lightBoost = Math.max(this.lightBoost, c.lightIntensity * 0.12 * c.lightSpill * open);

    // Still rumbling while plates are landing, and nothing after that.
    if (progress < 1) this.ctx.shake.rumble(c.rumble * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.opened = false;
    this.landed = 0;
    this.live = 0;
    this.shell.reset();
    this.apron.setVisible(false);
  }

  dispose(): void {
    this.shell.dispose();
    this.apron.dispose();
    super.dispose();
  }
}
