// Chain Arc (the reference's abilities/storm/ChainArcAbility.js): a discharge that hops down a
// scatter of nodes between the hand and the target. Each node bursts, burns the floor under it
// and may earth through a spike as the front reaches it; the last one grounds out in a shell, a
// ring and a crawl of current over the floor.

import * as THREE from "three/webgpu";
import { Ability } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { clamp, Easing, hash11, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { ArcNetwork, arcNetworkParams } from "../../vfx/arc_network";
import { FilamentPaths, type FilamentRole, filamentLook, MAX_CHAIN_NODES } from "../../vfx/filament_paths";

/** Nodes along one filament: a polyline has corners to resolve. */
const SAMPLES = 96;

/** Filaments across all three roles. */
const CAPACITY = 40;

// Role slots on the shared strip. The chain first: the capacity is handed out in role order, so
// it can't be starved by the crawl.
const ROLE_CHAIN = 0;
const ROLE_SPIKE = 1;
const ROLE_CRAWL = 2;

const _target = new THREE.Vector3();
const _from = new THREE.Vector3();
const _to = new THREE.Vector3();
const _pole = new THREE.Vector3();
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _emit = {} as Emit;

type Config = typeof settings.chainarc;
type Global = typeof settings.global;

export default class ChainArc extends Ability {
  private paths!: FilamentPaths;
  private net!: ArcNetwork;
  private spikeRole!: FilamentRole;
  private crawlRole!: FilamentRole;
  /** The network's params and the filaments' look, in one object. */
  private p = Object.assign(arcNetworkParams(), filamentLook());
  private seed = 0;
  /** The route the scatter was last rolled for. */
  private appliedRoute = Number.NaN;
  /** The node that last fired, and when: the spike hangs off it. */
  private earthNode = -1;
  private earthAt = -1;
  /** When the chain grounded out; negative until it has. */
  private impactAt = -1;
  private sparks!: ParticleSystem;
  private motes!: ParticleSystem;
  private smoke!: ParticleSystem;
  private debris!: ParticleSystem;
  private sparkEmitter!: RateEmitter;
  private moteEmitter!: RateEmitter;
  private smokeEmitter!: RateEmitter;

  createShaders(): void {
    // One strip, three roles: the chain, the earthing spike and the floor crawl.
    this.paths = new FilamentPaths(this.group, { samples: SAMPLES, capacity: CAPACITY, renderOrder: 11 });

    this.net = new ArcNetwork(this.group, { paths: this.paths, role: ROLE_CHAIN });
    this.spikeRole = this.paths.role(ROLE_SPIKE);
    this.crawlRole = this.paths.role(ROLE_CRAWL);

    this.net.onNode = this.nodeFired.bind(this);

    this.seed = 0;
    this.appliedRoute = Number.NaN;
    this.earthNode = -1;
    this.earthAt = -1;
    this.impactAt = -1;
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Sparks off the nodes and the lit chain.
    this.sparks = particles.get("chainarc.sparks", { capacity: 3200, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.25 });
    this.sparks.uniforms.uDrag.value = 1.4;
    this.sparks.uniforms.uEndSize.value = 0.25;
    this.sparks.uniforms.uSizeIn.value = 0.02;
    this.sparks.uniforms.uFadeIn.value = 0.03;
    this.sparks.uniforms.uFadeOut.value = 0.45;

    // Charged motes hanging in the air it passed through.
    this.motes = particles.get("chainarc.motes", { capacity: 2000, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.4 });
    this.motes.uniforms.uDrag.value = 1.6;
    this.motes.uniforms.uEndSize.value = 0.15;
    this.motes.uniforms.uSizeIn.value = 0.06;
    this.motes.uniforms.uFadeIn.value = 0.08;
    this.motes.uniforms.uFadeOut.value = 0.4;

    // Smoke off the burns.
    this.smoke = particles.get("chainarc.smoke", { capacity: 1200, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.1 });
    this.smoke.uniforms.uDrag.value = 1.8;
    this.smoke.uniforms.uEndSize.value = 3.0;
    this.smoke.uniforms.uSizeIn.value = 0.12;
    this.smoke.uniforms.uFadeIn.value = 0.16;
    this.smoke.uniforms.uFadeOut.value = 0.3;

    // Chips off the floor.
    this.debris = particles.get("chainarc.debris", { capacity: 1200, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.debris.uniforms.uDrag.value = 0.25;
    this.debris.uniforms.uEndSize.value = 0.8;
    this.debris.uniforms.uFadeOut.value = 0.7;

    this.sparkEmitter = new RateEmitter();
    this.moteEmitter = new RateEmitter();
    this.smokeEmitter = new RateEmitter();
  }

  get instanceCount(): number {
    return this.paths.liveCount;
  }

  get impactDuration(): number {
    return Math.max(0.05, settings.chainarc.lifetime * settings.global.lifetime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.chainarc.fadeTime);
  }

  /** A stepped flicker: the light snaps between levels as the chain restrikes. */
  lightShimmer(): number {
    const c = settings.chainarc;
    const step = Math.floor(this.age * Math.max(1, c.lightFlickerSpeed));
    const noise = Math.abs(Math.sin(step * 127.1) * 43758.5453) % 1;
    return 1 - saturate(c.lightFlicker) * noise;
  }

  /** Where the chain leaves the caster. */
  private handPoint(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.chainarc;
    out.copy(this.origin).addScaledVector(this.direction, c.handForward).addScaledVector(this.side, c.handSide);
    out.y = c.handHeight;
    return out;
  }

  /** Where it grounds out. */
  private impactPoint(out: THREE.Vector3): THREE.Vector3 {
    this.pointAt(1, out);
    out.y = settings.chainarc.endHeight;
    return out;
  }

  /** The node the front is at. */
  private frontPoint(out: THREE.Vector3): THREE.Vector3 {
    const i = clamp(Math.floor(this.net.cursor), 0, this.net.nodeCount - 1);
    return this.net.nodePoint(i, out);
  }

  /** Seconds per hop: the cast's speed over the chain's hops, so a longer cast takes longer. */
  private hopTime(c: Config, g: Global): number {
    const segments = Math.max(1, clamp(Math.round(c.nodes), 2, MAX_CHAIN_NODES) - 1);
    const speed = Math.max(0.01, c.speed * g.speed);
    return Math.max(1e-4, (this.length / segments / speed) * Math.max(0.05, c.hopStretch));
  }

  /** Whether node `i` earths, from the cast's seed: the same answer every frame. */
  private earths(i: number, c: Config): boolean {
    if (i < 0) return false;
    return hash11(this.seed * 7.31 + i * 13.71) < saturate(c.earthChance);
  }

  private fillParams(): void {
    const c = settings.chainarc;
    const g = settings.global;
    const p = this.p;

    // The graph.
    p.nodes = c.nodes;
    p.filaments = c.filaments;
    p.scatter = c.scatter;
    p.lift = c.lift;
    p.alongJitter = c.alongJitter;
    p.sag = c.hopSag;
    p.bow = c.hopBow;
    p.floorY = c.floorY;

    // The clock.
    p.hopTime = this.hopTime(c, g);
    p.hold = c.hold;
    p.overlap = c.overlap;
    p.tip = c.tip;

    // The chain's share of the look.
    p.kink = c.kink;
    p.chainWidth = c.chainWidth;
    p.dim = c.dim;
    p.groundDamp = c.groundDamp;

    // The ribbon, shared by all three roles.
    p.width = c.width;
    p.glowWidth = c.glowWidth;
    p.glowOpacity = c.glowOpacity;
    p.jitter = c.jitter;
    p.jitterScale = c.jitterScale;
    p.octaves = c.octaves;
    p.jitterFalloff = c.jitterFalloff;
    p.crawl = c.crawl;
    p.pinch = c.pinch;
    p.restrike = c.restrike;
    p.flicker = c.flicker;
    p.flickerSpeed = c.flickerSpeed;
    p.strandFlash = c.strandFlash;
    p.coreSharp = c.coreSharp;
    p.glowFalloff = c.glowFalloff;
    p.softFade = c.softFade;
    p.opacity = c.opacity;
    p.glow = c.glow;
    p.colorCore = c.colorCore;
    p.colorInner = c.colorInner;
    p.colorOuter = c.colorOuter;
    p.colorHalo = c.colorHalo;

    p.randomness = g.randomness;
    p.noiseStrength = g.noiseStrength;
    p.noiseFrequency = g.noiseFrequency;
    p.noiseSpeed = g.noiseSpeed;
    p.opacityScale = g.opacity;
    p.glowScale = g.glow;
  }

  /** One frame of the chain: the clock, the three roles and the look. */
  private step(dt: number, fade: number): void {
    const c = settings.chainarc;

    this.fillParams();
    this.reroute(c);

    this.handPoint(this.net.from);
    this.impactPoint(this.net.to);
    this.net.update(dt, this.p, fade);

    this.syncSpike(c, fade);
    this.syncCrawl(c, fade);
    this.paths.sync(this.p, fade, this.seed);
  }

  /** Re-rolls the scatter when the route setting moves, mid-cast too. */
  private reroute(c: Config): void {
    const wanted = this.seed + c.route;
    if (wanted === this.appliedRoute) return;
    this.net.reseed(wanted);
    this.appliedRoute = wanted;
  }

  /** The spike earthing the node that last fired, if that node earths. */
  private syncSpike(c: Config, fade: number): void {
    const role = this.spikeRole;
    if (this.earthNode < 0 || !this.earths(this.earthNode, c)) return void role.retire();

    const k = 1 - saturate((this.age - this.earthAt) / Math.max(0.02, c.spikeLife));
    if (k <= 0) return void role.retire();

    this.net.nodePoint(Math.min(this.earthNode, this.net.nodeCount - 1), _from);
    _to.set(_from.x, Math.min(c.spikeFloor, _from.y - 0.05), _from.z);

    role.count = Math.max(1, Math.round(c.spikeStrands));
    role.line(_from, _to, c.spikeSag, c.spikeNear, c.spikeSpread, c.spikeCurve, c.spikeTwist, c.spikeTwistSpeed, c.spikeConverge);
    role.style(c.spikeKink, c.spikeWidth, c.spikeDim * k * fade, c.spikeGroundDamp);
    role.ends(0, 1, 0, 1);
    role.draw(2, 0.12, c.spikeFloor, c.spikeTipGlow);
  }

  /** The current crawling out over the floor from where the chain grounded. */
  private syncCrawl(c: Config, fade: number): void {
    const role = this.crawlRole;
    if (this.impactAt < 0) return void role.retire();

    const since = this.age - this.impactAt;
    const k = 1 - saturate(since / Math.max(0.05, c.crawlLife));
    if (k <= 0 || c.crawlStrands < 1) return void role.retire();

    this.pointAt(1, _from);
    _from.y = c.crawlFloor;
    _pole.set(_from.x, _from.y + 1, _from.z);

    const grow = saturate(since / Math.max(0.02, c.crawlGrow));

    role.count = Math.round(c.crawlStrands);
    role.meander(_from, _pole, c.crawlInner, c.crawlReach, c.crawlCurve, c.crawlWander, c.crawlArch, c.crawlHug, c.crawlSpin);
    role.style(c.crawlKink, c.crawlWidth, c.crawlDim * k * fade, c.crawlGroundDamp);
    role.ends(0, 1, 0, 1);
    role.draw(grow + c.crawlTip, c.crawlTip, c.crawlFloor, c.crawlTipGlow);
  }

  /** A node the front has just reached: the shell, the sparks, the burn under it and the light. */
  private nodeFired(index: number, position: THREE.Vector3, count: number): void {
    const c = settings.chainarc;
    const g = settings.global;
    const time = frame.uTime.value;

    this.earthNode = index;
    this.earthAt = this.age;

    // The shell of ionised air.
    this.ctx.bursts.spawn(BurstMode.STORM, position, {
      radius: c.nodeBurstSize * 0.2,
      endRadius: c.nodeBurstSize * g.explosionIntensity,
      life: 0.28,
      intensity: c.nodeBurstIntensity,
      opacity: 0.9,
      fresnel: 1.5,
      displace: 0.5,
      colorA: getColor(c.colorNodeA),
      colorB: getColor(c.colorNodeB),
      colorC: getColor(c.colorNodeC),
    });

    // The spark spray, thrown along the heading of the next hop.
    _emit.position = position;
    _emit.radius = 0.14;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.4).setY(0.6).normalize();
    _emit.speed = c.sparkSpeed * 1.4;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.95;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.18;
    _emit.sizeVariance = 0.7;
    _emit.life = c.sparkLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.sparks.emit(Math.round(c.nodeSparks * g.particleCount), _emit);

    // The burn under this node, and only under this node.
    _pos.set(position.x, 0, position.z);

    this.ctx.decals.spawn(DecalType.ARC, _pos, {
      radius: c.nodeArcRadius * randRange(0.7, 1.2),
      life: c.nodeArcLife,
      width: c.nodeArcBranches,
      intensity: c.nodeArcIntensity,
      colorA: getColor(c.colorEmber),
      colorB: getColor(c.colorArc),
    });
    this.ctx.decals.spawn(DecalType.SCORCH, _pos, {
      radius: c.nodeScorchRadius * randRange(0.7, 1.3),
      life: c.nodeScorchLife,
      intensity: c.nodeScorchIntensity,
      colorA: getColor(c.colorScorch),
      colorB: getColor(c.colorEmber),
      height: 0.015,
    });

    // Chips off the floor beneath it.
    _emit.position = _pos;
    _emit.radius = c.nodeScorchRadius * 1.6;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.debrisSpeed;
    _emit.speedVariance = 0.75;
    _emit.spread = 0.8;
    _emit.size = 0.1;
    _emit.life = c.debrisLifetime;
    _emit.spin = 8;
    this.debris.emit(Math.round(c.nodeDebris * g.particleCount), _emit);

    // The last node punches harder.
    const last = index >= count - 1;
    this.lightBoost = c.nodeLightPunch * (last ? 1.6 : 1) * g.explosionIntensity;
  }

  /** Sparks, motes and smoke shed along the part of the chain that's lit. */
  private chainFx(dt: number, scale: number): void {
    const c = settings.chainarc;
    const g = settings.global;
    const time = frame.uTime.value;
    const lit = clamp(Math.floor(this.net.cursor), 0, this.net.nodeCount - 1);

    let sparkCount = Math.round(this.sparkEmitter.tick(dt, c.sparkRate * scale) * g.particleCount);
    if (sparkCount > 0) {
      _emit.direction = _dir.copy(this.direction).multiplyScalar(0.4).setY(0.55).normalize();
      _emit.speed = c.sparkSpeed;
      _emit.speedVariance = 0.85;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.15;
      _emit.sizeVariance = 0.7;
      _emit.life = c.sparkLifetime;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;

      // Spread over the lit nodes, a few emits a frame.
      const batches = Math.min(sparkCount, lit + 1);
      const per = Math.ceil(sparkCount / Math.max(1, batches));
      while (sparkCount > 0) {
        const node = Math.floor(rand() * (lit + 1));
        this.net.nodePoint(node, _pos);
        _emit.position = _pos;
        _emit.radius = c.scatter * 0.22 + 0.05;
        this.sparks.emit(Math.min(per, sparkCount), _emit);
        sparkCount -= per;
      }
    }

    const moteCount = Math.round(this.moteEmitter.tick(dt, c.moteRate * scale) * g.particleCount);
    if (moteCount > 0) {
      this.net.nodePoint(Math.floor(rand() * (lit + 1)), _pos);
      _emit.position = _pos;
      _emit.radius = c.scatter * 0.35 + 0.2;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.moteSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.08;
      _emit.sizeVariance = 0.6;
      _emit.life = c.moteLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.motes.emit(moteCount, _emit);
    }

    const smokeCount = Math.round(this.smokeEmitter.tick(dt, c.smokeRate * scale) * g.particleCount);
    if (smokeCount > 0) {
      this.net.nodePoint(Math.floor(rand() * (lit + 1)), _pos);
      _pos.y = 0.15;
      _emit.position = _pos;
      _emit.radius = c.nodeScorchRadius * 2.2;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.smokeSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.9;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.8;
      _emit.sizeVariance = 0.5;
      _emit.life = c.smokeLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.4;
      _emit.tint = null;
      _emit.time = time;
      this.smoke.emit(smokeCount, _emit);
    }
  }

  private syncParticles(): void {
    const c = settings.chainarc;
    const g = settings.global;

    this.sparks.setGradient(getColor(c.colorSparkA), getColor(c.colorSparkB), getColor(c.colorSparkC), getColor(c.colorSparkD));
    this.sparks.uniforms.uGravity.value.set(0, c.sparkGravity, 0);
    this.sparks.uniforms.uSizeScale.value = c.sparkSize * g.particleSize * 7;
    this.sparks.uniforms.uLifeScale.value = c.sparkLifetime * 0.5 * g.particleLifetime;
    this.sparks.uniforms.uSpeedScale.value = g.particleSpeed;
    this.sparks.uniforms.uOpacity.value = g.opacity;
    this.sparks.uniforms.uGlow.value = c.glow * 0.6 * g.glow;
    this.sparks.uniforms.uStretch.value = c.sparkStretch;
    this.sparks.uniforms.uTurbulence.value = 0.25 * g.turbulence;

    this.motes.setGradient(getColor(c.colorMoteA), getColor(c.colorMoteB), getColor(c.colorMoteC), getColor(c.colorMoteD));
    this.motes.uniforms.uGravity.value.set(0, c.moteRise, 0);
    this.motes.uniforms.uSizeScale.value = c.moteSize * g.particleSize * 7;
    this.motes.uniforms.uLifeScale.value = c.moteLifetime * 0.5 * g.particleLifetime;
    this.motes.uniforms.uSpeedScale.value = g.particleSpeed;
    this.motes.uniforms.uOpacity.value = g.opacity;
    this.motes.uniforms.uGlow.value = 0.9 * g.glow;
    this.motes.uniforms.uTurbulence.value = c.moteTurbulence * g.turbulence;

    this.smoke.setGradient(getColor(c.colorSmokeA), getColor(c.colorSmokeB), getColor(c.colorSmokeC), getColor(c.colorSmokeD));
    this.smoke.uniforms.uGravity.value.set(0, c.smokeRise, 0);
    this.smoke.uniforms.uSizeScale.value = c.smokeSize * g.particleSize;
    this.smoke.uniforms.uLifeScale.value = c.smokeLifetime * 0.5 * g.particleLifetime;
    this.smoke.uniforms.uSpeedScale.value = c.smokeSpeed * g.particleSpeed;
    this.smoke.uniforms.uOpacity.value = c.smokeOpacity * g.opacity;
    this.smoke.uniforms.uTurbulence.value = 0.35 * g.turbulence;

    this.debris.setGradient(getColor(c.colorDebrisA), getColor(c.colorDebrisB), getColor(c.colorDebrisC), getColor(c.colorDebrisD));
    this.debris.uniforms.uGravity.value.set(0, c.debrisGravity, 0);
    this.debris.uniforms.uSizeScale.value = c.debrisSize * g.particleSize * 7;
    this.debris.uniforms.uLifeScale.value = c.debrisLifetime * 0.5 * g.particleLifetime;
    this.debris.uniforms.uSpeedScale.value = g.particleSpeed;
    this.debris.uniforms.uOpacity.value = g.opacity;
  }

  onSpawn(): void {
    this.sparkEmitter.reset();
    this.moteEmitter.reset();
    this.smokeEmitter.reset();

    this.seed = rand() * 100;
    this.appliedRoute = Number.NaN;
    this.earthNode = -1;
    this.earthAt = -1;
    this.impactAt = -1;

    this.net.reset(this.seed);
    this.syncParticles();
    this.step(0, 1);
    this.frontPoint(this.position);

    const c = settings.chainarc;
    this.ctx.flash.trigger(getColor(c.colorCastFlash), c.castFlash * settings.global.explosionIntensity);
  }

  /** The front is the chain's clock, not metres a second: the cast arrives when the last node
   * lights. */
  advance(dt: number): boolean {
    this.step(dt, 1);
    const previous = this.u;
    this.u = this.net.progress;
    this.front = this.u * this.length;
    this.frontPoint(this.position);
    return this.u >= 1 && previous < 1;
  }

  onTravel(dt: number): void {
    this.syncParticles();
    this.chainFx(dt, 1);
    this.ctx.shake.rumble(settings.chainarc.rumble * settings.global.cameraShake, dt);
  }

  onImpact(): void {
    const c = settings.chainarc;
    const g = settings.global;
    const time = frame.uTime.value;

    this.impactAt = this.age;
    this.impactPoint(_target);
    this.pointAt(1, _pos);

    // The shell at the last node.
    this.ctx.bursts.spawn(BurstMode.STORM, _target, {
      radius: c.burstSize * 0.2,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.7,
      intensity: c.burstIntensity,
      opacity: 0.9,
      fresnel: 1.6,
      displace: 0.6,
      squash: 0.8,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring that snaps outward across the floor.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _pos, {
      radius: c.shockRadius * g.explosionIntensity,
      life: 0.6,
      width: 0.05,
      intensity: 1.0,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    // A wide burn where it grounded out: the node burn, scaled up.
    this.ctx.decals.spawn(DecalType.ARC, _pos, {
      radius: c.nodeArcRadius * 2.4,
      life: c.nodeArcLife * 1.6,
      width: c.nodeArcBranches,
      intensity: c.nodeArcIntensity,
      colorA: getColor(c.colorEmber),
      colorB: getColor(c.colorArc),
    });
    this.ctx.decals.spawn(DecalType.SCORCH, _pos, {
      radius: c.nodeScorchRadius * 2.6,
      life: c.nodeScorchLife * 1.4,
      intensity: c.nodeScorchIntensity * 1.3,
      colorA: getColor(c.colorScorch),
      colorB: getColor(c.colorEmber),
      height: 0.015,
    });

    // Sparks and chips blown out of the strike.
    _emit.position = _target;
    _emit.radius = 0.3;
    _emit.direction = _dir.copy(this.direction).multiplyScalar(0.5).setY(0.7).normalize();
    _emit.speed = c.sparkSpeed * 2.2;
    _emit.speedVariance = 0.85;
    _emit.spread = 1.0;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.22;
    _emit.sizeVariance = 0.8;
    _emit.life = c.sparkLifetime * 1.5;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.sparks.emit(Math.round(c.burstSparks * g.particleCount), _emit);

    _emit.position = _pos;
    _emit.radius = c.nodeScorchRadius * 2;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.debrisSpeed * 1.8;
    _emit.spread = 0.85;
    _emit.size = 0.14;
    _emit.life = c.debrisLifetime * 1.3;
    _emit.spin = 10;
    this.debris.emit(Math.round(c.burstDebris * g.particleCount), _emit);

    _emit.speed = c.smokeSpeed * 2.2;
    _emit.spread = 1.0;
    _emit.size = 1.5;
    _emit.life = c.smokeLifetime * 1.3;
    _emit.spin = 0.5;
    this.smoke.emit(Math.round(40 * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
  }

  onFade(dt: number, t: number): void {
    const fade = t <= 1 ? 1 : 1 - Easing.inCubic(saturate(t - 1));
    this.step(dt, fade);
    this.syncParticles();
    this.frontPoint(this.position);
    this.chainFx(dt, fade * lerp(0.5, 0.25, saturate(t - 1)));
  }

  onDestroy(): void {
    this.net.clear();
    this.spikeRole.retire();
    this.crawlRole.retire();
    this.paths.clear();
    this.earthNode = -1;
    this.impactAt = -1;
  }

  dispose(): void {
    this.paths.dispose();
    super.dispose();
  }
}
