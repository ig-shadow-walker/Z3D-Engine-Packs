// Abyssal Cage: a far cast whose colour is a measurement.
//
// A bell of black water heaves out of the circle, and what it leaves standing is a cage of soap
// film: thirty-odd bubbles on a squashed sphere round the footprint, draining, marbling and
// bursting one at a time from their own crowns. The film's hue is thin-film interference worked
// out in its shader (materials/thin_film.wesl), not a picked colour.
//
// The bell is a Shell (DOME, prefix `bell`), the cage one instanced shape, the standing water a
// GroundField (POOL). A cast keeps one seed and four unitless dice a bubble. A bubble's pop is a
// latch tested against a deadline read from the settings every frame, so it re-arms.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { createBubbleGeometry, syncThinFilm, thinFilmShape, type FilmState } from "../../materials/thin_film";
import { saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { GroundField, GroundMode, groundFieldParams } from "../../vfx/ground_field";
import { Shell, ShellMode, type ShellState } from "../../vfx/shell";
import type { Shape } from "../../wesl";

const TAU = Math.PI * 2;
/** The golden angle: a Fibonacci lattice spaces the bubbles with no seam, pole or rows. */
const GOLDEN_ANGLE = Math.PI * (3 - Math.sqrt(5));
/** The most bubbles (the `bubbles` setting clamps here). */
const MAX_BUBBLES = 64;

const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _centre = new THREE.Vector3();
const _ground = groundFieldParams();

export default class Bubblecage extends Ability {
  /** Beat 1: the water bell. */
  private bell!: Shell;
  private filmGeometry!: THREE.InstancedBufferGeometry;
  private film!: Shape;
  /** The standing water underneath. */
  private pool!: GroundField;

  private seed = 0;
  /** How many bubbles this cast planted. */
  private count = 0;
  /** Unit directions on the cage, packed xyz. */
  private dirs = new Float32Array(MAX_BUBBLES * 3);
  private seeds = new Float32Array(MAX_BUBBLES);
  /** Size fractions: the metre is `bubbleRadius`. */
  private scales = new Float32Array(MAX_BUBBLES);
  /** Where in `popSpread` each one's deadline sits. */
  private pops = new Float32Array(MAX_BUBBLES);
  /** Has each one burst, as of this frame. */
  private burst = new Uint8Array(MAX_BUBBLES);

  private state!: ShellState & { origin: THREE.Vector3; axis: THREE.Vector3; side: THREE.Vector3 };
  private filmState: FilmState = { centre: new THREE.Vector3(), age: 0, seed: 0, fade: 1, collapse: 0 };

  private drops!: ParticleSystem;
  private mist!: ParticleSystem;
  private fizz!: ParticleSystem;
  private dropEmitter!: RateEmitter;
  private mistEmitter!: RateEmitter;
  private fizzEmitter!: RateEmitter;

  createShaders(): void {
    this.bell = new Shell({ mode: ShellMode.DOME, prefix: "bell", nodes: 40, sides: 52 });
    this.group.add(this.bell.group);
    this.shapes.push(...this.bell.shapes);

    this.filmGeometry = createBubbleGeometry(MAX_BUBBLES, 26, 18);
    this.film = this.shape(thinFilmShape(this.filmGeometry));
    this.film.mesh.frustumCulled = false;
    this.film.mesh.renderOrder = 13;

    this.pool = new GroundField(this.group, { mode: GroundMode.POOL, depthTest: true, name: "bubblecage.pool" });

    this.state = { origin: new THREE.Vector3(), axis: new THREE.Vector3(0, 1, 0), side: new THREE.Vector3(1, 0, 0), span: 0, t: 0, fade: 1, seed: 0 };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Droplets off a bursting film: lit, not added, as water catches the light.
    this.drops = particles.get("bubblecage.drops", { capacity: 2400, shape: ParticleShape.SOFT, additive: false, lit: true, softFade: 0.2 });
    this.drops.uniforms.uDrag.value = 0.9;
    this.drops.uniforms.uEndSize.value = 0.5;
    this.drops.uniforms.uSizeIn.value = 0.04;
    this.drops.uniforms.uFadeIn.value = 0.05;
    this.drops.uniforms.uFadeOut.value = 0.5;

    // The haze the bell throws up and the bursts top up.
    this.mist = particles.get("bubblecage.mist", { capacity: 1800, shape: ParticleShape.SMOKE, additive: false, curl: true, softFade: 1.0 });
    this.mist.uniforms.uDrag.value = 2.4;
    this.mist.uniforms.uEndSize.value = 2.6;
    this.mist.uniforms.uSizeIn.value = 0.12;
    this.mist.uniforms.uFadeIn.value = 0.18;
    this.mist.uniforms.uFadeOut.value = 0.35;

    // Fizz: small bubbles running up the inside of the cage.
    this.fizz = particles.get("bubblecage.fizz", { capacity: 1600, shape: ParticleShape.SOFT, additive: true, curl: true, softFade: 0.3 });
    this.fizz.uniforms.uDrag.value = 1.1;
    this.fizz.uniforms.uEndSize.value = 1.4;
    this.fizz.uniforms.uSizeIn.value = 0.1;
    this.fizz.uniforms.uFadeIn.value = 0.1;
    this.fizz.uniforms.uFadeOut.value = 0.45;

    this.dropEmitter = new RateEmitter();
    this.mistEmitter = new RateEmitter();
    this.fizzEmitter = new RateEmitter();
  }

  /** Beat 1, seconds: the water bell heaving up and going again. */
  private bellSpan(): number {
    return Math.max(0.02, settings.bubblecage.bellTime * settings.global.lifetime);
  }

  /** Beat 2, seconds: the cage standing. */
  private holdSpan(): number {
    return Math.max(0.05, settings.bubblecage.holdTime * settings.global.lifetime);
  }

  get impactDuration(): number {
    return this.bellSpan() + this.holdSpan();
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.bubblecage.fadeTime);
  }

  /** Bubbles still standing. */
  get instanceCount(): number {
    let live = 0;
    for (let i = 0; i < this.count; i++) if (!this.burst[i]) live++;
    return live;
  }

  /** Seconds since the bell landed, rebuilt from the live spans. */
  private clock(): number {
    if (this.phase === AbilityPhase.FADE) return this.impactDuration + this.fadeTime;
    if (this.phase === AbilityPhase.TRAVEL) return 0;
    return this.impactTime;
  }

  /** 0 while the cage stands, to 1 as the fade hauls the deadlines in. */
  private collapse(): number {
    if (this.phase !== AbilityPhase.FADE) return 0;
    return saturate(this.fadeTime / this.fadeDuration);
  }

  /** A soft swell rather than a flicker. */
  lightShimmer(): number {
    const c = settings.bubblecage;
    return 1 - saturate(c.cageBreathe * 4) * (0.5 - 0.5 * Math.cos(this.age * TAU * c.cageBreatheSpeed));
  }

  /** Where the cage hangs: seated so the bottom of the squashed sphere just touches the stone. */
  private cageCentre(out: THREE.Vector3): THREE.Vector3 {
    const c = settings.bubblecage;
    this.pointAt(1, out);
    out.y = c.zoneRadius * c.cageRadius * c.cageSquash + c.cageLift;
    return out;
  }

  /** The centre of bubble `index`: the mean position, without the jostle. */
  private bubblePoint(index: number, out: THREE.Vector3): THREE.Vector3 {
    const c = settings.bubblecage;
    const radius = c.zoneRadius * c.cageRadius;
    const seed = this.seeds[index];
    const breathe = 1 + c.cageBreathe * Math.sin(this.clock() * TAU * c.cageBreatheSpeed + seed * TAU + this.seed);
    this.cageCentre(out);
    const k = radius * breathe;
    out.x += this.dirs[index * 3] * k;
    out.y += this.dirs[index * 3 + 1] * k * c.cageSquash;
    out.z += this.dirs[index * 3 + 2] * k;
    return out;
  }

  /** Seconds after the cage was raised at which bubble `index` gives way. */
  private popDeadline(index: number): number {
    const c = settings.bubblecage;
    const born = this.seeds[index] * Math.max(0, c.bubbleStagger);
    const collapse = this.collapse();
    const life = Math.max(0.05, c.popTime * (1 - c.popCollapse * collapse));
    return born + life + this.pops[index] * c.popSpread * (1 - collapse);
  }

  /** Rolls the cage: a direction, a seed, a size fraction and a pop roll a bubble. */
  private plant(): void {
    const c = settings.bubblecage;
    const count = Math.max(1, Math.min(MAX_BUBBLES, Math.round(c.bubbles)));
    const scatter = saturate(c.bubbleScatter) * settings.global.randomness;
    // One turn for the whole lattice, so two casts don't weave alike.
    const phase = rand() * TAU;

    for (let i = 0; i < count; i++) {
      const y = 1 - ((i + 0.5) * 2) / count;
      const ring = Math.sqrt(Math.max(0, 1 - y * y));
      const theta = i * GOLDEN_ANGLE + phase;
      this.dirs[i * 3] = Math.cos(theta) * ring;
      this.dirs[i * 3 + 1] = y;
      this.dirs[i * 3 + 2] = Math.sin(theta) * ring;
      this.seeds[i] = rand();
      this.scales[i] = 1 + randRange(-scatter, scatter);
      this.pops[i] = rand();
      this.burst[i] = 0;
    }

    const a = this.filmGeometry.getAttribute("fx0") as THREE.InstancedBufferAttribute;
    const b = this.filmGeometry.getAttribute("fx1") as THREE.InstancedBufferAttribute;
    for (let i = 0; i < count; i++) {
      a.setXYZW(i, this.dirs[i * 3], this.dirs[i * 3 + 1], this.dirs[i * 3 + 2], this.seeds[i]);
      b.setXYZW(i, this.scales[i], this.pops[i], 0, 0);
    }
    a.needsUpdate = true;
    b.needsUpdate = true;

    this.count = count;
    // Nothing is drawn until the bell lands.
    this.filmGeometry.instanceCount = 0;
  }

  onSpawn(): void {
    this.dropEmitter.reset();
    this.mistEmitter.reset();
    this.fizzEmitter.reset();

    this.seed = rand() * 100;
    this.plant();
    this.bell.visible = true;
    this.pool.setVisible(false);
    this.sync(0);
  }

  /** Feeds the film, the pool and the particle systems. `fade`: a master on all of it. */
  private sync(fade: number): void {
    const c = settings.bubblecage;
    const g = settings.global;

    this.cageCentre(this.filmState.centre);
    this.filmState.age = this.clock();
    this.filmState.seed = this.seed;
    this.filmState.fade = fade;
    this.filmState.collapse = this.collapse();
    syncThinFilm(this.film, this.filmState);

    const local = this.clock();
    _ground.centre = this.pointAt(1, _pos);
    _ground.yaw = Math.atan2(this.direction.x, this.direction.z);
    _ground.height = c.poolHeight;
    _ground.radius = Math.max(0.05, c.zoneRadius * c.poolRadius);
    _ground.grow = saturate(local / Math.max(0.02, c.poolGrow));
    _ground.recede = this.collapse() * saturate(c.poolDry);
    _ground.fade = fade;
    _ground.seed = this.seed;
    _ground.edge = c.poolEdge;
    _ground.ragged = c.poolRagged;
    _ground.raggedScale = c.poolRaggedScale * g.noiseFrequency;
    _ground.warp = c.poolWarp * g.noiseStrength;
    _ground.relief = c.poolRelief;
    _ground.normalStep = c.poolNormalStep;
    _ground.ambient = c.poolAmbient;
    _ground.wrap = c.poolWrap;
    _ground.specular = c.poolSpecular;
    _ground.gloss = c.poolGloss;
    _ground.cell = c.poolCell * g.noiseFrequency;
    _ground.depth = c.poolDepth;
    _ground.lift = c.poolLift;
    _ground.thickness = c.poolThickness;
    _ground.detail = c.poolDetail;
    _ground.flow = c.poolFlow;
    _ground.speed = c.poolSpeed * g.noiseSpeed;
    _ground.windAngle = c.poolWind;
    _ground.emissive = c.poolEmissive;
    _ground.opacity = c.poolOpacity;
    _ground.opacityScale = g.opacity;
    _ground.noiseStrength = g.noiseStrength;
    _ground.noiseFrequency = g.noiseFrequency;
    _ground.noiseSpeed = g.noiseSpeed;
    _ground.colorBase = c.colorPoolBase;
    _ground.colorEdge = c.colorPoolEdge;
    _ground.colorGlow = c.colorPoolGlow;
    _ground.colorDeep = c.colorPoolDeep;
    this.pool.update(_ground);

    this.drops.setGradient(getColor(c.colorDropA), getColor(c.colorDropB), getColor(c.colorDropC), getColor(c.colorDropD));
    this.drops.uniforms.uGravity.value.set(0, c.dropGravity, 0);
    this.drops.uniforms.uSizeScale.value = c.dropSize * g.particleSize * 7;
    this.drops.uniforms.uLifeScale.value = c.dropLifetime * 0.5 * g.particleLifetime;
    this.drops.uniforms.uSpeedScale.value = g.particleSpeed;
    this.drops.uniforms.uOpacity.value = g.opacity;

    this.mist.setGradient(getColor(c.colorMistA), getColor(c.colorMistB), getColor(c.colorMistC), getColor(c.colorMistD));
    this.mist.uniforms.uGravity.value.set(0, c.mistRise, 0);
    this.mist.uniforms.uSizeScale.value = c.mistSize * g.particleSize;
    this.mist.uniforms.uLifeScale.value = c.mistLifetime * 0.5 * g.particleLifetime;
    this.mist.uniforms.uSpeedScale.value = c.mistSpeed * g.particleSpeed;
    this.mist.uniforms.uOpacity.value = c.mistOpacity * g.opacity;
    this.mist.uniforms.uTurbulence.value = 0.3 * g.turbulence;

    this.fizz.setGradient(getColor(c.colorFizzA), getColor(c.colorFizzB), getColor(c.colorFizzC), getColor(c.colorFizzD));
    this.fizz.uniforms.uGravity.value.set(0, c.fizzRise, 0);
    this.fizz.uniforms.uSizeScale.value = c.fizzSize * g.particleSize * 7;
    this.fizz.uniforms.uLifeScale.value = c.fizzLifetime * 0.5 * g.particleLifetime;
    this.fizz.uniforms.uSpeedScale.value = g.particleSpeed;
    this.fizz.uniforms.uOpacity.value = g.opacity;
    this.fizz.uniforms.uGlow.value = 1.1 * g.glow;
    this.fizz.uniforms.uTurbulence.value = c.fizzTurbulence * g.turbulence;
  }

  /** The bell, seated at `at`, `t` 0..1 through its heave. */
  private syncBell(at: THREE.Vector3, t: number, fade: number): void {
    const state = this.state;
    state.origin.copy(at);
    state.origin.y = 0;
    state.axis.set(0, 1, 0);
    state.side.copy(this.side);
    state.t = saturate(t);
    state.fade = saturate(fade);
    state.seed = this.seed;
    this.bell.sync(settings.bubblecage, state, settings.global);
  }

  /** Fires every bubble past its deadline this frame; one that is back before it is re-armed. */
  private rupture(): void {
    for (let i = 0; i < this.count; i++) {
      const gone = this.clock() >= this.popDeadline(i);
      if (gone === Boolean(this.burst[i])) continue;
      if (!gone) {
        this.burst[i] = 0;
        continue;
      }
      this.burst[i] = 1;
      this.burstFx(i);
    }
  }

  /** One bubble giving way: droplets, a puff, and a foam mark under it. */
  private burstFx(index: number): void {
    const c = settings.bubblecage;
    const g = settings.global;
    const time = frame.uTime.value;
    const radius = c.zoneRadius * c.bubbleRadius * this.scales[index];

    this.bubblePoint(index, _pos);

    _emit.position = _pos;
    _emit.radius = radius * 0.85;
    // Outward from the cage's middle, along the surface the film used to be.
    _emit.direction = _dir.copy(_pos).sub(this.cageCentre(_centre)).normalize();
    _emit.speed = c.dropSpeed;
    _emit.speedVariance = 0.8;
    _emit.spread = 0.95;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.12;
    _emit.sizeVariance = 0.7;
    _emit.life = c.dropLifetime;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.drops.emit(Math.round(c.popDroplets * g.particleCount), _emit);

    _emit.speed = c.mistSpeed * 1.6;
    _emit.spread = 1.0;
    _emit.size = 0.5;
    _emit.life = c.mistLifetime;
    _emit.spin = 0.3;
    this.mist.emit(Math.round(c.popMist * g.particleCount), _emit);

    // The foam it leaves on the water underneath.
    _pos.y = 0;
    this.ctx.decals.spawn(DecalType.FOAM, _pos, {
      radius: c.popFoamRadius * randRange(0.75, 1.3),
      life: c.popFoamLife,
      intensity: c.popFoamIntensity,
      colorA: getColor(c.colorFoamA),
      colorB: getColor(c.colorFoamB),
    });
  }

  /** What the standing cage sheds: drips off the films, mist inside it, fizz up its wall.
   * `scale`: thinned as the cage gives out. */
  private cageFx(dt: number, scale: number): void {
    const c = settings.bubblecage;
    const g = settings.global;
    const time = frame.uTime.value;
    if (this.count === 0) return;

    this.cageCentre(_centre);
    const radius = c.zoneRadius * c.cageRadius;

    const dropCount = Math.round(this.dropEmitter.tick(dt, c.dropRate * scale) * g.particleCount);
    if (dropCount > 0) {
      // Off a bubble, not off the middle.
      this.bubblePoint(Math.floor(rand() * this.count), _pos);
      _emit.position = _pos;
      _emit.radius = c.zoneRadius * c.bubbleRadius;
      _emit.direction = _dir.set(0, -1, 0);
      _emit.speed = c.dropSpeed * 0.35;
      _emit.speedVariance = 0.6;
      _emit.spread = 0.5;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.1;
      _emit.sizeVariance = 0.7;
      _emit.life = c.dropLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;
      this.drops.emit(dropCount, _emit);
    }

    const mistCount = Math.round(this.mistEmitter.tick(dt, c.mistRate * scale) * g.particleCount);
    if (mistCount > 0) {
      _emit.position = _centre;
      _emit.radius = radius * 0.8;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.mistSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 1.0;
      _emit.size = 0.7;
      _emit.sizeVariance = 0.5;
      _emit.life = c.mistLifetime;
      _emit.lifeVariance = 0.4;
      _emit.spin = 0.25;
      _emit.time = time;
      this.mist.emit(mistCount, _emit);
    }

    const fizzCount = Math.round(this.fizzEmitter.tick(dt, c.fizzRate * scale) * g.particleCount);
    if (fizzCount > 0) {
      this.pointAt(1, _pos);
      _pos.y = 0.05;
      _emit.position = _pos;
      _emit.radius = c.zoneRadius * c.poolRadius * 0.7;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.fizzSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.35;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.7;
      _emit.life = c.fizzLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0;
      _emit.time = time;
      this.fizz.emit(fizzCount, _emit);
    }
  }

  onTravel(_dt: number): void {
    const c = settings.bubblecage;
    // A bead of black water on its way: the bell at its start radius, dimmed.
    this.bell.visible = true;
    this.syncBell(this.position, 0, saturate(c.bellOpacity) * 0.5);
    this.filmGeometry.instanceCount = 0;
    this.pool.setVisible(false);
    this.sync(1);
  }

  onImpact(): void {
    const c = settings.bubblecage;
    const g = settings.global;
    const time = frame.uTime.value;

    for (let i = 0; i < this.count; i++) this.burst[i] = 0;
    this.filmGeometry.instanceCount = this.count;
    this.pool.setVisible(true);

    this.pointAt(1, _pos);

    this.ctx.bursts.spawn(BurstMode.WATER, _pos, {
      radius: c.burstSize * 0.25,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.65,
      intensity: c.burstIntensity,
      opacity: 0.9,
      fresnel: 2.0,
      displace: 0.55,
      squash: 0.75,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    this.ctx.decals.spawn(DecalType.RIPPLE, _pos, {
      radius: c.rippleRadius * g.explosionIntensity,
      life: c.rippleLife,
      intensity: c.rippleIntensity,
      colorA: getColor(c.colorRippleA),
      colorB: getColor(c.colorRippleB),
    });

    _emit.position = _pos;
    _emit.radius = c.zoneRadius * 0.3;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.dropSpeed * 2.4;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.8;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.16;
    _emit.sizeVariance = 0.8;
    _emit.life = c.dropLifetime * 1.4;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.drops.emit(Math.round(c.popDroplets * 3 * g.particleCount), _emit);

    _emit.speed = c.mistSpeed * 3.0;
    _emit.spread = 1.0;
    _emit.size = 1.2;
    _emit.life = c.mistLifetime * 1.2;
    _emit.spin = 0.4;
    this.mist.emit(Math.round(c.mistRate * 0.8 * g.particleCount), _emit);

    this.ctx.shake.add(c.impactShake * g.explosionIntensity);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.impactFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.2 * g.explosionIntensity;
  }

  onFade(dt: number, _t: number): void {
    const c = settings.bubblecage;
    const local = this.clock();
    const bell = this.bellSpan();
    const collapse = this.collapse();

    // The light sits at the cage's own height.
    this.cageCentre(this.position);

    // Beat 1: the bell, which doesn't dim but goes.
    const inBell = local <= bell;
    this.bell.visible = inBell;
    const t1 = saturate(local / bell);
    this.syncBell(_pos.copy(this.position).setY(0), t1, inBell ? 1 - t1 * t1 * t1 : 0);

    // Beat 2: the cage.
    this.filmGeometry.instanceCount = this.count;
    this.sync(1 - collapse * 0.35);
    this.rupture();
    this.cageFx(dt, (1 - collapse) * (inBell ? 0.5 : 1));

    // A cage coming apart rumbles faintly as its pool drains.
    this.ctx.shake.rumble(c.impactShake * 0.06 * (1 - collapse), dt);
  }

  onDestroy(): void {
    this.filmGeometry.instanceCount = 0;
    this.bell.visible = false;
    this.pool.setVisible(false);
    this.count = 0;
    this.burst.fill(0);
  }

  dispose(): void {
    this.bell.dispose();
    this.pool.dispose();
    super.dispose();
  }
}
