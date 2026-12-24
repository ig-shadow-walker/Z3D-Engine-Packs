// Spellbreak: a bell of arcane glass closes over the zone, stands for a beat and breaks. It is
// the one spell that reaches outside its own shapes: it holds the disruption hook and publishes
// a sphere (a centre, a radius and three powers) that other spells' shaders read, so whatever
// stands inside is drained, dimmed and eroded.
//
// Three beats run on their own clock from the moment the front lands: the bell closing
// (`sealTime`), the bell standing (`holdTime`) and a pressure ring crossing the zone after it
// breaks (`ringTime`). While the front is still in the air the field is already open at
// `warnSpan` of its radius.
//
// A cast keeps a seed, one flag and two clocks.

import * as THREE from "three/webgpu";
import { Ability, AbilityPhase } from "../../ability";
import { getColor } from "../../color";
import { BurstMode } from "../../effects/bursts";
import { DecalType } from "../../effects/decals";
import { frame } from "../../frame";
import { clamp, Easing, lerp, saturate } from "../../math";
import { ParticleShape, RateEmitter, type Emit, type ParticleSystem } from "../../particles";
import { rand, randRange } from "../../random";
import { settings } from "../../settings";
import { DistortionFacing, DistortionField, DistortionMode, type DistortionParams } from "../../vfx/distortion";
import { Hook, sceneHooks, type DisruptToken } from "../../vfx/scene_hooks";
import { ShatterField, ShatterLayout, shatterParams, type ShatterLook } from "../../vfx/shatter_field";
import { Shell, ShellMode, type ShellState } from "../../vfx/shell";

const TAU = Math.PI * 2;

/** Two silhouettes, so the field doesn't read as one pane copied. */
const PANE_VARIANTS = 2;
/** The most panes in the air: `paneCount` is clamped into this. */
const MAX_PANES = 180;
/** The most places round the bell a frame's glints start from. */
const GLINT_ARCS = 5;

const _panes = shatterParams();
const _look = {} as ShatterLook;
const _push = {} as DistortionParams;
const _emit = {} as Emit;
const _pos = new THREE.Vector3();
const _dir = new THREE.Vector3();
const _hit = new THREE.Vector3();

/**
 * One pane of glass, inside a unit sphere centred on its own origin (the tumble turns about
 * that point). An irregular convex outline, two faces and a band of side quads, flat shaded so
 * the edge catches the light apart from the faces.
 */
function createPaneGeometry(variant: number, shape: { sides: number; thickness: number; ragged: number }): THREE.BufferGeometry {
  const sides = Math.max(3, Math.round(shape.sides));
  const half = Math.max(0.004, shape.thickness) * 0.5;
  const ragged = saturate(shape.ragged);

  // The same two panes every time, whatever else has been cast.
  const hash = (n: number): number => {
    const s = Math.sin((n + variant * 37.13) * 12.9898) * 43758.5453;
    return s - Math.floor(s);
  };

  const rim: number[][] = [];
  for (let i = 0; i < sides; i++) {
    const bearing = (i / sides + (hash(i * 1.7) - 0.5) * ((ragged * 0.7) / sides)) * TAU;
    const reach = 0.5 * (1 - ragged * 0.55 * hash(i * 3.9 + 11));
    rim.push([Math.cos(bearing) * reach, Math.sin(bearing) * reach]);
  }

  const positions: number[] = [];
  const push = (x: number, y: number, z: number): void => {
    positions.push(x, y, z);
  };

  for (let i = 0; i < sides; i++) {
    const a = rim[i];
    const b = rim[(i + 1) % sides];
    push(0, half, 0); push(a[0], half, a[1]); push(b[0], half, b[1]);
    push(0, -half, 0); push(b[0], -half, b[1]); push(a[0], -half, a[1]);
    push(a[0], half, a[1]); push(a[0], -half, a[1]); push(b[0], half, b[1]);
    push(b[0], half, b[1]); push(a[0], -half, a[1]); push(b[0], -half, b[1]);
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  geometry.computeVertexNormals();
  return geometry;
}

export default class Spellbreak extends Ability {
  /** The bell. */
  private bell!: Shell;
  /** The bell's settings: the spell's block, with the two radii the aim circle gives. */
  private glass!: Record<string, any>;
  /** What is left of it. */
  private panes!: ShatterField;
  /** The pressure ring after the break. */
  private push!: DistortionField;

  private glints!: ParticleSystem;
  private dust!: ParticleSystem;
  private grit!: ParticleSystem;
  private glintEmitter!: RateEmitter;
  private dustEmitter!: RateEmitter;
  private gritEmitter!: RateEmitter;

  /** Decorrelates the bell's billow and the panes' seed. */
  private seed = 0;
  /** One way: the bell breaks once. */
  private broken = false;
  /** Seconds since the front landed. */
  private land = 0;
  /** Seconds since the bell broke. */
  private since = 0;
  /** The borrowed disruption hook. Null between casts. */
  private field: DisruptToken | null = null;
  private live = 1;

  /** The zone's anchor, rewritten every frame from the cast. */
  private centre = new THREE.Vector3();
  private state!: ShellState & { origin: THREE.Vector3; axis: THREE.Vector3; side: THREE.Vector3 };

  createShaders(): void {
    // A dome, for the seal band where it meets the floor: the brightest line on the shape.
    this.bell = new Shell({ mode: ShellMode.DOME, prefix: "glass", nodes: 44, sides: 52, renderOrder: 13 });
    this.group.add(this.bell.group);
    this.shapes.push(...this.bell.shapes);

    // Every other key reads through to the spell's own block, which is never written to.
    this.glass = Object.create(settings.spellbreak);
    this.glass.glassRadius = 1;
    this.glass.glassRadiusEnd = 1;

    const c = settings.spellbreak;
    const shape = { sides: clamp(Math.round(c.paneSides), 3, 8), thickness: c.paneThickness, ragged: c.paneRagged };
    this.panes = new ShatterField(this, {
      geometry: (variant) => createPaneGeometry(variant, shape),
      variants: PANE_VARIANTS,
      capacity: MAX_PANES,
      renderOrder: 7,
      name: "spellbreak.panes",
    });

    // Billboarded, so the front reads as a sphere of pressure rather than a ring on the floor.
    this.push = new DistortionField({ mode: DistortionMode.SHOCK, facing: DistortionFacing.BILLBOARD, name: "Spellbreak:push" });
    this.group.add(this.push.object3D);
    this.shapes.push(...this.push.shapes);

    sceneHooks.observe(this.bell.shapes[0].material);

    this.state = { origin: new THREE.Vector3(), axis: new THREE.Vector3(0, 1, 0), side: new THREE.Vector3(1, 0, 0), span: 1, t: 0, fade: 0, seed: 0 };
  }

  createParticles(): void {
    const particles = this.ctx.particles;

    // Glints off the glass: a chip catching the light is a streak, not a dot.
    this.glints = particles.get("spellbreak.glints", { capacity: 2600, shape: ParticleShape.STREAK, additive: true, stretch: true, softFade: 0.28 });
    this.glints.uniforms.uDrag.value = 1.3;
    this.glints.uniforms.uEndSize.value = 0.2;
    this.glints.uniforms.uSizeIn.value = 0.03;
    this.glints.uniforms.uFadeIn.value = 0.04;
    this.glints.uniforms.uFadeOut.value = 0.45;

    // The drained colour, leaving. Not additive: pigment coming out of the air must not make
    // the room brighter.
    this.dust = particles.get("spellbreak.dust", { capacity: 2200, shape: ParticleShape.SOFT, additive: false, curl: true, softFade: 0.6 });
    this.dust.uniforms.uDrag.value = 1.7;
    this.dust.uniforms.uEndSize.value = 2.2;
    this.dust.uniforms.uSizeIn.value = 0.1;
    this.dust.uniforms.uFadeIn.value = 0.15;
    this.dust.uniforms.uFadeOut.value = 0.35;

    // Glass powder off the floor under the break.
    this.grit = particles.get("spellbreak.grit", { capacity: 1400, shape: ParticleShape.CHIP, additive: false, lit: true, softFade: 0.25 });
    this.grit.uniforms.uDrag.value = 0.3;
    this.grit.uniforms.uEndSize.value = 0.7;
    this.grit.uniforms.uFadeOut.value = 0.65;

    this.glintEmitter = new RateEmitter();
    this.dustEmitter = new RateEmitter();
    this.gritEmitter = new RateEmitter();
  }

  /** A beat's length in seconds, under the global lifetime. */
  private span(seconds: number): number {
    return Math.max(0.01, seconds * settings.global.lifetime);
  }

  /** All three beats: the bell closing, the bell standing and the ring crossing the zone. */
  get impactDuration(): number {
    const c = settings.spellbreak;
    return this.span(c.sealTime) + this.span(c.holdTime) + this.span(c.ringTime);
  }

  get fadeDuration(): number {
    return Math.max(0.05, settings.spellbreak.fadeTime);
  }

  get instanceCount(): number {
    return this.live;
  }

  /** Glass swells, it doesn't gutter: something held shut under pressure. */
  lightShimmer(): number {
    const c = settings.spellbreak;
    return 1 - saturate(c.lightPulse) * 0.5 * (1 - Math.cos(this.age * c.lightPulseSpeed));
  }

  /** The footprint, metres. */
  private get radius(): number {
    return Math.max(0.2, settings.spellbreak.zoneRadius);
  }

  /** Where the zone is: the far end of the aimed line, on the floor. */
  private centrePoint(out: THREE.Vector3): THREE.Vector3 {
    return this.pointAt(1, out).setY(0);
  }

  /** 0..1: how far the bell has closed. */
  private sealAmount(): number {
    return saturate(this.land / this.span(settings.spellbreak.sealTime));
  }

  /** 0..1: how far the pressure ring has crossed the zone. */
  private ringAmount(): number {
    if (!this.broken) return 0;
    return saturate(this.since / this.span(settings.spellbreak.ringTime));
  }

  onSpawn(): void {
    this.glintEmitter.reset();
    this.dustEmitter.reset();
    this.gritEmitter.reset();

    this.broken = false;
    this.land = 0;
    this.since = 0;
    this.panes.clear();

    this.seed = rand() * 100;

    // Given back however the cast ends.
    this.field = this.borrow(sceneHooks.acquire(Hook.DISRUPT, this));

    this.sync(1);
    this.castFx();
  }

  /** The hook, the bell, the panes, the pressure ring and the particles from the settings and
   * the cast as they are now. `fade` is 1 while the cast stands and falls to 0 as it lets go. */
  private sync(fade: number): void {
    const c = settings.spellbreak;
    const g = settings.global;

    this.centrePoint(this.centre);
    const radius = this.radius;
    const travelling = this.phase === AbilityPhase.TRAVEL;
    const seal = travelling ? 0 : this.sealAmount();
    const ring = this.ringAmount();

    // The field, which is the spell.
    this.syncField(fade, travelling, seal);

    // The bell. Its two radii follow the aim circle.
    const glass = this.glass;
    glass.glassRadius = Math.max(0.01, radius * c.domeStart);
    glass.glassRadiusEnd = Math.max(0.02, radius * c.domeSpan);

    const state = this.state;
    state.origin.copy(this.centre);
    state.axis.set(0, 1, 0);
    state.side.copy(this.side);
    state.span = radius * 2;
    state.t = seal;
    // The bell doesn't dim when it breaks, it stops existing: a cubic drop over the first fifth
    // of the ring beat hands over to the panes.
    const gone = this.broken ? Easing.inCubic(saturate(this.since / (this.span(c.ringTime) * 0.2))) : 0;
    // Another Spellbreak has the room: say so on the rim.
    const owned = this.field && !this.field.driving ? 0.45 : 1;
    state.fade = travelling ? 0 : fade * (1 - gone) * owned;
    state.seed = this.seed;
    this.bell.sync(glass, state, g);
    this.bell.visible = state.fade > 0.002;

    // The panes.
    const p = _panes;
    p.layout = ShatterLayout.ZONE;
    p.origin = this.origin;
    p.direction = this.direction;
    p.side = this.side;
    p.length = this.length;
    p.centre = this.centre;
    p.radius = radius * c.paneSpawnSpan;
    p.width = radius;

    p.spawnRadius = c.paneSpawnRadius;
    p.spawnHeight = c.paneSpawnHeight;

    p.speed = c.paneSpeed;
    p.speedJitter = c.paneSpeedJitter;
    p.spread = c.paneSpread;
    p.upBias = c.paneUp;
    p.inherit = null;
    p.inheritScale = 1;

    p.gravity = c.paneGravity;
    p.drag = c.paneDrag;

    p.size = c.paneSize;
    p.sizeJitter = c.paneSizeJitter;
    p.shrink = c.paneShrink;
    p.shrinkPower = c.paneShrinkPower;
    p.spin = c.paneSpin;
    p.spinJitter = c.paneSpinJitter;

    p.lifetime = c.paneLifetime;
    p.floor = 0;
    p.floorSpin = c.paneFloorSpin;
    p.randomness = g.randomness;

    this.panes.sync(this.paneLook());
    this.live = 1 + this.panes.update(this.age, p);

    // The push. `wave` is where the front is, metres from the anchor, read off the beat.
    const pushRadius = Math.max(0.05, radius * c.pushSpan);
    this.push.setAnchorXYZ(this.centre.x, c.pushLift, this.centre.z);
    _push.width = pushRadius * 2;
    _push.height = pushRadius * 2;
    _push.radius = pushRadius;
    _push.wave = pushRadius * ring;
    _push.thickness = c.pushThickness;
    _push.compression = c.pushCompression;
    _push.rarefaction = c.pushRarefaction;
    _push.rings = c.pushRings;
    _push.ringGap = c.pushRingGap;
    _push.ringDecay = c.pushRingDecay;
    _push.window = c.pushWindow;
    _push.maxOffset = c.pushMaxOffset;
    _push.depthFade = c.pushDepthFade;
    _push.seed = this.seed;
    _push.strength = c.pushStrength * fade;
    _push.opacity = c.pushOpacity;
    this.push.update(_push);
    this.push.visible = this.broken && ring < 0.999 && fade > 0.01;

    // The three particle systems.
    this.glints.setGradient(getColor(c.colorGlintA), getColor(c.colorGlintB), getColor(c.colorGlintC), getColor(c.colorGlintD));
    this.glints.uniforms.uGravity.value.set(0, c.glintGravity, 0);
    this.glints.uniforms.uSizeScale.value = c.glintSize * g.particleSize * 7;
    this.glints.uniforms.uLifeScale.value = c.glintLifetime * 0.5 * g.particleLifetime;
    this.glints.uniforms.uSpeedScale.value = g.particleSpeed;
    this.glints.uniforms.uOpacity.value = g.opacity;
    this.glints.uniforms.uGlow.value = 1.1 * g.glow;
    this.glints.uniforms.uStretch.value = c.glintStretch;
    this.glints.uniforms.uTurbulence.value = 0.22 * g.turbulence;

    this.dust.setGradient(getColor(c.colorDustA), getColor(c.colorDustB), getColor(c.colorDustC), getColor(c.colorDustD));
    this.dust.uniforms.uGravity.value.set(0, c.dustRise, 0);
    this.dust.uniforms.uSizeScale.value = c.dustSize * g.particleSize * 7;
    this.dust.uniforms.uLifeScale.value = c.dustLifetime * 0.5 * g.particleLifetime;
    this.dust.uniforms.uSpeedScale.value = g.particleSpeed;
    this.dust.uniforms.uOpacity.value = g.opacity;
    this.dust.uniforms.uTurbulence.value = c.dustTurbulence * g.turbulence;

    this.grit.setGradient(getColor(c.colorGritA), getColor(c.colorGritB), getColor(c.colorGritC), getColor(c.colorGritD));
    this.grit.uniforms.uGravity.value.set(0, c.gritGravity, 0);
    this.grit.uniforms.uSizeScale.value = c.gritSize * g.particleSize * 7;
    this.grit.uniforms.uLifeScale.value = g.particleLifetime;
    this.grit.uniforms.uSpeedScale.value = g.particleSpeed;
    this.grit.uniforms.uOpacity.value = g.opacity;
  }

  /** The published region. While the front is in the air the field is already open at
   * `warnSpan` of its radius, ramped by how far the front has travelled; once it lands it grows
   * to full with the seal, and the erosion spikes on the frame the bell breaks. */
  private syncField(fade: number, travelling: boolean, seal: number): void {
    const token = this.field;
    if (!token) return;
    const c = settings.spellbreak;

    const full = Math.max(0.05, this.radius * c.fieldSpan);
    const warn = full * saturate(c.warnSpan);

    // A sphere, so the lift matters: at 0 a bolt at chest height is half outside it.
    token.atPoint(this.centre);
    token.centre.y += c.fieldLift;

    if (travelling) {
      const reach = saturate(this.u);
      token.region(lerp(full * 0.15, warn, reach), c.fieldEdge);
      token.power(c.warnDrain * reach, 0, c.warnDim * reach);
    } else {
      token.region(lerp(warn, full, seal), c.fieldEdge);

      // The bite: read off a timestamp, so it can be re-shaped while it is half over.
      let fracture = c.fracture * seal;
      if (this.broken) {
        const bite = 1 - saturate(this.since / Math.max(0.02, c.fractureFall));
        fracture = lerp(c.fracture, c.fractureBite, Easing.outCubic(bite));
      }
      token.power(c.drain * seal, fracture, c.dim * seal);
    }

    token.shardSize(c.shardPixels);
    token.blend(fade);
  }

  private paneLook(): ShatterLook {
    const c = settings.spellbreak;
    const g = settings.global;
    const look = _look;
    look.colorA = getColor(c.colorPaneA);
    look.colorB = getColor(c.colorPaneB);
    look.colorEdge = getColor(c.colorPaneEdge);
    look.colorScene = getColor(c.colorPaneScene);
    look.opacity = c.paneOpacity * g.opacity;
    look.glow = c.paneGlow * g.glow;
    look.rim = c.paneRim * g.fresnel;
    look.rimPower = c.paneRimPower;
    look.shade = c.paneShade;
    look.ambient = c.paneAmbient;
    look.fadeStart = c.paneFadeStart;
    look.soft = c.paneSoft;
    look.sceneMix = c.paneSceneMix;
    look.refract = c.paneRefract;
    look.saturation = c.paneSaturation;
    return look;
  }

  /** A small null flare at the hand as the front leaves it. */
  private castFx(): void {
    const c = settings.spellbreak;
    const g = settings.global;

    _pos.copy(this.origin).addScaledVector(this.direction, 0.6).setY(1.25);

    _emit.position = _pos;
    _emit.radius = 0.16;
    _emit.direction = _dir.copy(this.direction);
    _emit.speed = c.glintSpeed * 1.4;
    _emit.speedVariance = 0.7;
    _emit.spread = 0.6;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.14;
    _emit.sizeVariance = 0.6;
    _emit.life = c.glintLifetime * 0.7;
    _emit.lifeVariance = 0.5;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = frame.uTime.value;
    this.glints.emit(Math.round(22 * g.particleCount), _emit);

    this.lightBoost = c.lightIntensity * 0.3 * g.explosionIntensity;
  }

  /** Everything the standing cast sheds. `scale` thins it as the cast lets go. */
  private zoneFx(dt: number, scale: number): void {
    const c = settings.spellbreak;
    const g = settings.global;
    const time = frame.uTime.value;
    const radius = this.radius;
    const centre = this.centre;

    // Glints, on the bell's own surface.
    let glintCount = Math.round(this.glintEmitter.tick(dt, c.glintRate * scale) * g.particleCount);
    if (glintCount > 0) {
      _emit.speed = c.glintSpeed;
      _emit.speedVariance = 0.8;
      _emit.spread = 0.7;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.11;
      _emit.sizeVariance = 0.7;
      _emit.life = c.glintLifetime;
      _emit.lifeVariance = 0.55;
      _emit.spin = 0;
      _emit.tint = null;
      _emit.time = time;

      const shell = radius * Math.max(0.02, c.domeSpan);
      const per = Math.ceil(glintCount / Math.min(glintCount, GLINT_ARCS));
      while (glintCount > 0) {
        const a = rand() * TAU;
        const e = rand() * Math.PI * 0.5;
        const ring = Math.cos(e) * shell;
        _pos.set(centre.x + Math.cos(a) * ring, Math.sin(e) * shell * Math.max(0.02, c.glassHeight), centre.z + Math.sin(a) * ring);
        _emit.position = _pos;
        _emit.radius = radius * 0.05 + 0.04;
        _emit.direction = _dir.set(Math.cos(a) * 0.5, 0.7, Math.sin(a) * 0.5).normalize();
        this.glints.emit(Math.min(per, glintCount), _emit);
        glintCount -= per;
      }
    }

    // The drained colour, coming out of the whole volume.
    const dustCount = Math.round(this.dustEmitter.tick(dt, c.dustRate * scale) * g.particleCount);
    if (dustCount > 0) {
      const a = rand() * TAU;
      const r = radius * Math.sqrt(rand());
      _pos.set(centre.x + Math.cos(a) * r, randRange(0.1, c.fieldLift * 1.6), centre.z + Math.sin(a) * r);
      _emit.position = _pos;
      _emit.radius = radius * 0.16;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.dustSpeed;
      _emit.speedVariance = 0.75;
      _emit.spread = 1.0;
      _emit.inherit = null;
      _emit.anchor = null;
      _emit.size = 0.5;
      _emit.sizeVariance = 0.55;
      _emit.life = c.dustLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 0.25;
      _emit.tint = null;
      _emit.time = time;
      this.dust.emit(dustCount, _emit);
    }

    // Grit, only once there is broken glass to make it.
    if (!this.broken) return;
    const gritCount = Math.round(this.gritEmitter.tick(dt, c.gritRate * scale) * g.particleCount);
    if (gritCount > 0) {
      const a = rand() * TAU;
      const r = radius * Math.sqrt(rand());
      _pos.set(centre.x + Math.cos(a) * r, 0.08, centre.z + Math.sin(a) * r);
      _emit.position = _pos;
      _emit.radius = radius * 0.12;
      _emit.direction = _dir.set(0, 1, 0);
      _emit.speed = c.gritSpeed;
      _emit.speedVariance = 0.7;
      _emit.spread = 0.85;
      _emit.size = 0.09;
      _emit.sizeVariance = 0.7;
      _emit.life = c.gritLifetime;
      _emit.lifeVariance = 0.5;
      _emit.spin = 9;
      _emit.time = time;
      this.grit.emit(gritCount, _emit);
    }
  }

  /** The one-shot, tested against the beat lengths as they are now. */
  private checkBeats(): void {
    const c = settings.spellbreak;
    if (this.broken) return;
    if (this.land < this.span(c.sealTime) + this.span(c.holdTime)) return;
    this.broken = true;
    this.since = 0;
    this.breakFx();
  }

  /** The bell goes: the panes, the shell of dead air, the ring, the flash. */
  private breakFx(): void {
    const c = settings.spellbreak;
    const g = settings.global;
    const time = frame.uTime.value;
    const radius = this.radius;

    this.centrePoint(_hit);

    this.panes.burst(this.age, Math.min(MAX_PANES, Math.round(c.paneCount * g.particleCount)), 1, 0);

    // The shell of dead air over the zone.
    _pos.copy(_hit).setY(c.fieldLift * 0.7);
    this.ctx.bursts.spawn(BurstMode.AIR, _pos, {
      radius: c.burstSize * 0.2,
      endRadius: c.burstSize * g.explosionIntensity,
      life: 0.55,
      intensity: c.burstIntensity,
      opacity: 0.7,
      fresnel: 1.8,
      displace: 0.35,
      squash: 0.8,
      colorA: getColor(c.colorBurstA),
      colorB: getColor(c.colorBurstB),
      colorC: getColor(c.colorBurstC),
    });

    // The ring on the floor, under the pressure front.
    this.ctx.decals.spawn(DecalType.SHOCKWAVE, _hit, {
      radius: radius * c.shockSpan * g.explosionIntensity,
      life: 0.7,
      width: 0.05,
      intensity: 1.0,
      colorA: getColor(c.colorShockA),
      colorB: getColor(c.colorShockB),
    });

    // Glints, grit and a hard slug of drained colour, all at once.
    _emit.position = _hit;
    _emit.radius = radius * 0.7;
    _emit.direction = _dir.set(0, 1, 0);
    _emit.speed = c.glintSpeed * 2.1;
    _emit.speedVariance = 0.85;
    _emit.spread = 0.95;
    _emit.inherit = null;
    _emit.anchor = null;
    _emit.size = 0.16;
    _emit.sizeVariance = 0.8;
    _emit.life = c.glintLifetime * 1.5;
    _emit.lifeVariance = 0.6;
    _emit.spin = 0;
    _emit.tint = null;
    _emit.time = time;
    this.glints.emit(Math.round(c.glintBreak * g.particleCount), _emit);

    _emit.radius = radius * 0.55;
    _emit.speed = c.dustSpeed * 2.6;
    _emit.spread = 1.0;
    _emit.size = 0.9;
    _emit.life = c.dustLifetime * 1.2;
    _emit.spin = 0.4;
    this.dust.emit(Math.round(c.dustBreak * g.particleCount), _emit);

    _emit.radius = radius * 0.6;
    _emit.speed = c.gritSpeed * 1.8;
    _emit.spread = 0.85;
    _emit.size = 0.11;
    _emit.life = c.gritLifetime * 1.3;
    _emit.spin = 11;
    this.grit.emit(Math.round(c.gritBreak * g.particleCount), _emit);

    this.ctx.shake.add(c.breakShake * g.explosionIntensity * g.cameraShake);
    this.ctx.flash.trigger(getColor(c.colorFlash), c.breakFlash * g.explosionIntensity);
    this.lightBoost = c.lightIntensity * 1.4 * g.explosionIntensity;
  }

  onTravel(dt: number): void {
    this.sync(1);

    // The light rides the null front out and then sits over the zone.
    this.pointAt(this.u, this.position).setY(settings.spellbreak.fieldLift * 0.6);

    this.zoneFx(dt, 0.35);
    this.ctx.shake.rumble(settings.spellbreak.rumble * settings.global.cameraShake, dt);
  }

  /** Nothing fires here: the bell's beats run on their own clock from the landing. */
  onImpact(): void {
    this.land = 0;
    this.centrePoint(this.position);
  }

  onFade(dt: number, t: number): void {
    const c = settings.spellbreak;
    this.land += dt;
    if (this.broken) this.since += dt;
    this.checkBeats();

    // `t` runs 0..1 while the cast stands, then 1..2 while it lets go. The let-go holds near
    // full strength for most of the fade and then drops, so colour returns to the room after
    // the last pane has landed.
    const out = saturate(t - 1);
    const fade = t <= 1 ? 1 : 1 - Math.pow(out, Math.max(0.05, c.releaseCurve));

    this.sync(fade);

    this.centrePoint(this.position);
    this.position.y = c.fieldLift * (this.broken ? 0.45 : 0.9);

    this.zoneFx(dt, fade * (this.broken ? 0.55 : 1));
    this.ctx.shake.rumble(c.rumble * fade * 0.5 * settings.global.cameraShake, dt);
  }

  onDestroy(): void {
    this.live = 1;
    this.broken = false;
    this.land = 0;
    this.since = 0;
    this.panes.clear();
    this.bell.visible = false;
    this.push.visible = false;
    this.field?.release();
    this.field = null;
  }

  dispose(): void {
    this.bell.dispose();
    this.panes.dispose();
    this.push.dispose();
    super.dispose();
  }
}
