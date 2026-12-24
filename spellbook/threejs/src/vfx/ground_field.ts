// Marks on the ground (the reference's vfx/GroundField.js): one quad lying on the floor, drawing a
// substance in metres from its anchor, in one of ten modes: sheet ice in plates (PLATE), an
// inscribed seal (RUNE), craters where things landed (POCK), a track a body rolled (RUT), wet
// ground (WET), blisters that swell and burst (PUSTULE), a pit (FUNNEL), spiral grooves (SCOUR), a
// hex lattice that charges (LATTICE) and a pool (POOL). The shader is ground_field.wesl; each
// mode is its own cut of it.
//
//   // createShaders():
//   this.floor = new GroundField(this.group, { mode: GroundMode.WET, name: "nightfall.floor" });
//   this.floor.setVisible(false);
//   // every frame it shows (every measurement is re-read: a params object kept by the spell):
//   _floor.centre = hub; _floor.yaw = Math.atan2(dir.x, dir.z); _floor.radius = 6; _floor.grow = k; ...
//   this.floor.update(_floor);
//   // POCK and RUT take events: x and z as fractions of the radius in the field's frame.
//   this.craters.mark(x / radius, z / radius, frame.uTime.value, strength);
//
// What `cell`, `seam`, `thickness`, `lift`, `depth`, `width`, `swirl`, `arms`, `speed`, `flow`
// and `windAngle` mean depends on the mode:
//
// |             | PLATE      | RUNE         | POCK      | RUT           | WET           | PUSTULE         | FUNNEL    | SCOUR        | LATTICE      | POOL         |
// | cell        | plate size |              | grain     | chatter pitch | puddle scale  | blister size    | lip block |              | hex size     | ripple scale |
// | seam        | plate gap  |              |           | force blend   |               | skin gap        | block gap |              | node size    |              |
// | thickness   | sheet      | stroke depth | rim width | spoil width   |               |                 | lip drop  |              | trace width  | meniscus     |
// | lift        | curl       |              | rim       | spoil height  | ripple        | dome height     | spoil     | ridge        | trace height | wave height  |
// | depth       |            | incision     | crater    | gouge         | puddle        | crater          | the pit   | groove       | etch         | body depth   |
// | width       |            |              |           | half-width    |               |                 |           |              |              |              |
// | swirl       |            |              |           | track wander  |               |                 |           | spiral pitch |              |              |
// | arms        |            |              |           |               |               |                 |           | groove count |              |              |
// | speed       |            |              | dig rate  |               | ripple rate   | bursts a second |           | rotation     | charge rate  | ripple rate  |
// | flow        |            |              |           |               | drift         | splatter speed  |           |              |              | drift        |
// | windAngle   | downwind   |              |           |               | drift bearing |                 |           |              |              | flow bearing |

import * as THREE from "three/webgpu";
import { putColor } from "../color";
import { frame, fx } from "../frame";
import { settings } from "../settings";
import { makeShape, type Shape, type UniformValue } from "../wesl";
import groundFieldWesl from "./ground_field.wesl?raw";
import { disruptBlock } from "./hook_fields";
import { acquireGroundQuad, releaseGroundQuad } from "./quads";

export const GroundMode = Object.freeze({ PLATE: 0, RUNE: 1, POCK: 2, RUT: 3, WET: 4, PUSTULE: 5, FUNNEL: 6, SCOUR: 7, LATTICE: 8, POOL: 9 });

export const GROUND_MODE_NAMES = Object.freeze(["PLATE", "RUNE", "POCK", "RUT", "WET", "PUSTULE", "FUNNEL", "SCOUR", "LATTICE", "POOL"]);

/** RUNE: the most nested rings, and the glyphs in its alphabet. */
export const RUNE_RINGS = 4;
export const GLYPH_COUNT = 24;

/** The most marks a mode holds (the Z3D engine's shapes have room for as many). */
const MARK_ROOM: Record<number, number> = { [GroundMode.POCK]: 64, [GroundMode.RUT]: 63 };

/** Every measurement `update` reads, with the reference's defaults. Lengths are metres. */
export function groundFieldParams() {
  return {
    // Where it is: the anchor on the floor in the spell's space (RUT: the start of the track),
    // radians about the vertical (local +z is downrange), metres above the floor.
    centre: null as THREE.Vector3 | null,
    yaw: 0, height: 0.02, radius: 4, length: 10,
    // The beats, 0..1: the front spreading, the outside eaten back, RUT: how far the body has
    // rolled, RUNE: how much is inked and how far it has lit (inner ring first).
    grow: 1, recede: 0, progress: 1, inscribe: 1, ignite: 0, fade: 1, seed: 0,
    // The silhouette: metres of feather on the front, the fraction of the radius it wanders by,
    // lobes per metre, metres of domain warp on the lobes.
    edge: 0.35, ragged: 0.28, raggedScale: 0.7, warp: 0.5,
    // Relief: how hard the height field tilts the normal, metres between its taps, the floor on
    // the diffuse term, the terminator's wrap, the highlight and its exponent, metres of
    // view-driven offset on interior detail.
    relief: 0.6, normalStep: 0.06, ambient: 0.32, wrap: 0.45, specular: 0.5, gloss: 24, parallax: 0.35,
    // The shapes (see the table above); `sharp` is the profile's hardness, `detail` fine grain.
    cell: 0.55, cellJitter: 0.85, seam: 0.05, thickness: 0.05, lift: 0.12, depth: 0.25, width: 0.5, sharp: 0.5, detail: 0.6, swirl: 0.3, arms: 5, speed: 1.2, flow: 0.35, windAngle: 0.6,
    // RUNE: nested rings (1..4), the innermost as a fraction of the radius, a glyph's em box and
    // half-stroke in metres, the slot pitch in glyph widths, radians a second for ring 0 and how
    // much slower each ring out turns, the compass circles' half-width, how far it has burnt down.
    rings: 3, ringInner: 0.35, glyphSize: 0.55, glyphStroke: 0.045, glyphGap: 1.35, spin: 0.12, spinFalloff: 0.6, rule: 0.012, scorch: 0,
    // The armature: where in the inscription it begins, its circle (a fraction of the radius),
    // its chords, their apothem (a fraction of its radius), a line's half-width, the first
    // chord's bearing and its turn. The tick collar: how many, its radius, a tick's length and
    // half-width, every which tick is a long one and by how much.
    armStart: 1, armRadius: 0.66, armSides: 7, armTangent: 0.4, armStroke: 0.02, armPhase: 0.35, armSpin: -0.05, tickCount: 60, tickRadius: 0.95, tickLength: 0.13, tickStroke: 0.011, tickMajor: 6, tickMajorLen: 0.15,
    // The central sigil: where it begins, how far its glyph sits out, its em box, its symmetry,
    // its stroke, its enclosing circle, its turn.
    sigilStart: 1, sigilRadius: 0.36, sigilSize: 0.72, sigilArms: 5, sigilStroke: 0.032, sigilRing: 0.92, sigilSpin: 0.06,
    // Events: seconds a mark takes to weather away, and a full-strength mark's radius.
    markLife: 6, markRadius: 0.7,
    // Output. `depthFade`: metres over which it fades behind what stands on it.
    additive: false, emissive: 1, opacity: 1, depthFade: 0.5, colorBase: "#8a8f96" as string | THREE.Color, colorEdge: "#dfe8f0" as string | THREE.Color, colorGlow: "#ffd27a" as string | THREE.Color, colorDeep: "#161a1e" as string | THREE.Color,
    // The spellbook's multipliers (`settings.global`), where a spell passes them on.
    noiseStrength: 1, noiseFrequency: 1, noiseSpeed: 1, opacityScale: 1,
  };
}

export type GroundParams = Partial<ReturnType<typeof groundFieldParams>>;

export interface GroundOptions {
  mode?: number;
  /** POCK and RUT: how many events it holds. */
  marks?: number;
  /** Added to the floor instead of laid over it. */
  additive?: boolean;
  depthTest?: boolean;
  renderOrder?: number | null;
  name?: string | null;
}

/** Cuts a shader file down to the blocks asked for. A line `//#if A B` keeps what follows, up to
 * its `//#else` or `//#endif`, when any of its names is in `names` (`!A`: when A isn't);
 * `//#else` keeps the rest otherwise. Blocks nest. Dropped lines are left empty. */
export function pickBlocks(source: string, names: readonly string[]): string {
  const out: string[] = [];
  // For each open block: whether it's kept, and whether what's around it is.
  const open: [boolean, boolean][] = [];
  for (const line of source.split("\n")) {
    const text = line.trimStart();
    const around = open.length === 0 || open[open.length - 1][0];
    if (text.startsWith("//#if ")) {
      const wanted = text.slice(6).trim().split(/\s+/).some((term) => (term.startsWith("!") ? !names.includes(term.slice(1)) : names.includes(term)));
      open.push([around && wanted, around]);
      out.push("");
    } else if (text.startsWith("//#else")) {
      const block = open[open.length - 1];
      if (block) block[0] = block[1] && !block[0];
      out.push("");
    } else if (text.startsWith("//#endif")) {
      open.pop();
      out.push("");
    } else {
      out.push(around ? line : "");
    }
  }
  return out.join("\n");
}

export class GroundField {
  readonly parent: THREE.Object3D | null;
  readonly mode: number;
  /** How many events it holds (POCK and RUT). */
  readonly marks: number;
  geometry: THREE.BufferGeometry | null;
  readonly mesh: THREE.Mesh;
  readonly material: THREE.Material;
  private readonly shape: Shape;
  // Each event: x, z (fractions of the radius), the time it was posted, its strength.
  private readonly _marks: THREE.Vector4[];
  private _markCount = 0;
  private _markNext = 0;
  private _additive: boolean;
  private readonly _renderOrder: number | null;

  constructor(parent: THREE.Object3D | null, { mode = GroundMode.PLATE as number, marks = 12, additive = false, depthTest = true, renderOrder = null, name = null }: GroundOptions = {}) {
    this.parent = parent;
    this.mode = mode;
    const marked = mode === GroundMode.POCK || mode === GroundMode.RUT;
    this.marks = marked ? Math.min(MARK_ROOM[mode], Math.max(1, Math.round(marks))) : 0;
    this.geometry = acquireGroundQuad();
    this._marks = Array.from({ length: this.marks }, () => new THREE.Vector4(0, 0, -1e4, 1));

    const uniforms: Record<string, UniformValue> = {
      uAnchor: new THREE.Vector3(), uYaw: 0, uQuadSize: new THREE.Vector2(1, 1),
      uRadius: 4, uSeed: 0, uGrow: 1, uRecede: 0, uEdge: 0.35, uRagged: 0.28, uRaggedScale: 0.7, uWarp: 0.5,
      uRelief: 0.6, uNormalStep: 0.06, uAmbient: 0.32, uWrap: 0.45, uSpecular: 0.5, uGloss: 24, uParallax: 0.35,
      uCell: 0.55, uCellJitter: 0.85, uSeam: 0.05, uThickness: 0.05, uLift: 0.12, uDepth: 0.25, uWidth: 0.5, uSharp: 0.5, uDetail: 0.6,
      uSwirl: 0.3, uArms: 5, uSpeed: 1.2, uFlow: 0.35, uWind: new THREE.Vector2(0.56, 0.83),
      // (The fade is part of the opacity, and the spellbook's glow part of the colours.)
      uOpacity: 1, uEmissive: 1, uDepthFade: 0.5, uAdditive: additive ? 1 : 0,
      uColorBase: new THREE.Color(0.54, 0.56, 0.59), uColorEdge: new THREE.Color(0.87, 0.91, 0.94), uColorGlow: new THREE.Color(1, 0.82, 0.48), uColorDeep: new THREE.Color(0.09, 0.1, 0.12),
      // The scene hooks' disruption field: the hooks' own vectors, so it follows them.
      uDisruptRegion: disruptBlock.uDisruptRegion, uDisruptPower: disruptBlock.uDisruptPower, uDisruptGrain: 6,
    };
    if (mode === GroundMode.RUNE) {
      Object.assign(uniforms, {
        uRings: 3, uRingInner: 0.35, uGlyphSize: 0.55, uGlyphStroke: 0.045, uGlyphGap: 1.35, uSpin: 0.12, uSpinFalloff: 0.6, uRule: 0.012, uInscribe: 1, uIgnite: 0, uScorch: 0,
        uArmStart: 1, uArmRadius: 0.66, uArmSides: 7, uArmTangent: 0.4, uArmStroke: 0.02, uArmPhase: 0.35, uArmSpin: -0.05,
        uTickCount: 60, uTickRadius: 0.95, uTickLength: 0.13, uTickStroke: 0.011, uTickMajor: 6, uTickMajorLen: 0.15,
        uSigilStart: 1, uSigilRadius: 0.36, uSigilSize: 0.72, uSigilArms: 5, uSigilStroke: 0.032, uSigilRing: 0.92, uSigilSpin: 0.06,
      });
    }
    if (marked) Object.assign(uniforms, { uMarkCount: 0, uMarkLife: 6, uMarkRadius: 0.7, uMarks: this._marks });
    if (mode === GroundMode.RUT) Object.assign(uniforms, { uLength: 10, uProgress: 1 });

    this.shape = makeShape(fx, {
      name: name ?? `GroundField:${GROUND_MODE_NAMES[mode] ?? mode}`,
      source: pickBlocks(groundFieldWesl, [GROUND_MODE_NAMES[mode]]).replace("const GF_MARKS: i32 = 12;", `const GF_MARKS: i32 = ${this.marks};`),
      geometry: this.geometry,
      blend: "premultiplied",
      readsDepth: true,
      depthTest,
      uniforms,
    });
    this.mesh = this.shape.mesh;
    this.material = this.shape.material;
    this.mesh.renderOrder = renderOrder ?? (additive ? 8 : 6);
    this._additive = additive;
    this._renderOrder = renderOrder;

    parent?.add(this.mesh);
  }

  get object3D(): THREE.Mesh {
    return this.mesh;
  }

  get uniforms(): Shape["u"] {
    return this.shape.u;
  }

  get drawCalls(): number {
    return 1;
  }

  get markCount(): number {
    return this._markCount;
  }

  setVisible(visible: boolean): void {
    this.mesh.visible = visible;
  }

  /** Posts an event (POCK: a crater; RUT: a force sample at `z` of the way down the track). `x`
   * and `z` are fractions of the radius in the field's frame; `time` is `frame.uTime.value`.
   * Returns the slot, or null in a mode without marks. */
  mark(x: number, z: number, time: number, strength = 1): THREE.Vector4 | null {
    if (this.marks === 0) return null;
    const slot = this._marks[this._markNext];
    slot.set(x, z, time, strength);
    this._markNext = (this._markNext + 1) % this.marks;
    this._markCount = Math.min(this._markCount + 1, this.marks);
    this.shape.u.uMarkCount.value = this._markCount;
    return slot;
  }

  clearMarks(): void {
    this._markCount = 0;
    this._markNext = 0;
    if (this.marks === 0) return;
    this.shape.u.uMarkCount.value = 0;
    for (let i = 0; i < this.marks; i++) this._marks[i].set(0, 0, -1e4, 1);
  }

  /** Reads every measurement and places the quad: call it every frame the field shows. */
  update(p: GroundParams): void {
    const u = this.shape.u;

    const nf = p.noiseFrequency ?? 1;
    const ns = p.noiseStrength ?? 1;
    const nsp = p.noiseSpeed ?? 1;

    const radius = Math.max(0.05, p.radius ?? 4);
    const length = Math.max(0.2, p.length ?? 10);
    const edge = Math.max(0.001, p.edge ?? 0.35);

    u.uRadius.value = radius;
    u.uSeed.value = p.seed ?? 0;
    u.uGrow.value = p.grow ?? 1;
    u.uRecede.value = p.recede ?? 0;
    u.uEdge.value = edge;
    u.uRagged.value = (p.ragged ?? 0.28) * ns;
    u.uRaggedScale.value = (p.raggedScale ?? 0.7) * nf;
    u.uWarp.value = (p.warp ?? 0.5) * ns;

    u.uRelief.value = p.relief ?? 0.6;
    u.uNormalStep.value = Math.max(0.005, p.normalStep ?? 0.06);
    u.uAmbient.value = p.ambient ?? 0.32;
    u.uWrap.value = p.wrap ?? 0.45;
    u.uSpecular.value = p.specular ?? 0.5;
    u.uGloss.value = Math.max(1, p.gloss ?? 24);
    u.uParallax.value = p.parallax ?? 0.35;

    u.uCell.value = Math.max(0.02, p.cell ?? 0.55);
    u.uCellJitter.value = p.cellJitter ?? 0.85;
    u.uSeam.value = Math.max(0.001, p.seam ?? 0.05);
    u.uThickness.value = Math.max(0.001, p.thickness ?? 0.05);
    u.uLift.value = p.lift ?? 0.12;
    u.uDepth.value = p.depth ?? 0.25;
    u.uWidth.value = Math.max(0.01, p.width ?? 0.5);
    u.uSharp.value = p.sharp ?? 0.5;
    u.uDetail.value = p.detail ?? 0.6;
    u.uSwirl.value = p.swirl ?? 0.3;
    // Whole grooves only: a fractional count tears the spiral open along one seam.
    u.uArms.value = Math.max(1, Math.round(p.arms ?? 5));
    u.uSpeed.value = (p.speed ?? 1.2) * nsp;
    u.uFlow.value = (p.flow ?? 0.35) * nsp;
    const wind = p.windAngle ?? 0.6;
    u.uWind.value.set(Math.sin(wind), Math.cos(wind));

    if (this.mode === GroundMode.RUNE) {
      u.uRings.value = Math.min(RUNE_RINGS, Math.max(1, Math.round(p.rings ?? 3)));
      u.uRingInner.value = Math.min(0.95, Math.max(0.02, p.ringInner ?? 0.35));
      u.uGlyphSize.value = Math.max(0.02, p.glyphSize ?? 0.55);
      u.uGlyphStroke.value = Math.max(0.002, p.glyphStroke ?? 0.045);
      u.uGlyphGap.value = Math.max(0.5, p.glyphGap ?? 1.35);
      u.uSpin.value = p.spin ?? 0.12;
      u.uSpinFalloff.value = p.spinFalloff ?? 0.6;
      u.uRule.value = Math.max(0.001, p.rule ?? 0.012);
      u.uInscribe.value = p.inscribe ?? 1;
      u.uIgnite.value = p.ignite ?? 0;
      u.uScorch.value = p.scorch ?? 0;

      // The armature and the tick collar (whole counts, as with `arms`). An `armStart` of 1
      // leaves the rings the whole inscription.
      u.uArmStart.value = Math.min(1, Math.max(0.02, p.armStart ?? 1));
      u.uArmRadius.value = p.armRadius ?? 0.66;
      u.uArmSides.value = Math.max(3, Math.round(p.armSides ?? 7));
      u.uArmTangent.value = p.armTangent ?? 0.4;
      u.uArmStroke.value = Math.max(0.001, p.armStroke ?? 0.02);
      u.uArmPhase.value = p.armPhase ?? 0.35;
      u.uArmSpin.value = p.armSpin ?? -0.05;
      u.uTickCount.value = Math.max(4, Math.round(p.tickCount ?? 60));
      u.uTickRadius.value = p.tickRadius ?? 0.95;
      u.uTickLength.value = Math.max(0.001, p.tickLength ?? 0.13);
      u.uTickStroke.value = Math.max(0.001, p.tickStroke ?? 0.011);
      u.uTickMajor.value = Math.max(1, Math.round(p.tickMajor ?? 6));
      u.uTickMajorLen.value = Math.max(0, p.tickMajorLen ?? 0.15);

      // The central sigil.
      u.uSigilStart.value = Math.min(1, Math.max(0.03, p.sigilStart ?? 1));
      u.uSigilRadius.value = Math.max(0, p.sigilRadius ?? 0.36);
      u.uSigilSize.value = Math.max(0.02, p.sigilSize ?? 0.72);
      u.uSigilArms.value = Math.max(1, Math.round(p.sigilArms ?? 5));
      u.uSigilStroke.value = Math.max(0.002, p.sigilStroke ?? 0.032);
      u.uSigilRing.value = Math.max(0.01, p.sigilRing ?? 0.92);
      u.uSigilSpin.value = p.sigilSpin ?? 0.06;
    }

    if (this.marks > 0) {
      u.uMarkLife.value = Math.max(0.05, p.markLife ?? 6);
      u.uMarkRadius.value = Math.max(0.02, p.markRadius ?? 0.7);
    }
    if (this.mode === GroundMode.RUT) {
      u.uLength.value = length;
      u.uProgress.value = p.progress ?? 1;
    }

    u.uOpacity.value = (p.fade ?? 1) * (p.opacity ?? 1) * (p.opacityScale ?? 1);
    u.uEmissive.value = p.emissive ?? 1;
    u.uDepthFade.value = Math.max(0.001, p.depthFade ?? 0.5);
    // (The spellbook's glow multiplies the whole colour, which is linear in these four.)
    const glow = settings.global.glow;
    putColor(u.uColorBase.value, p.colorBase, "#8a8f96").multiplyScalar(glow);
    putColor(u.uColorEdge.value, p.colorEdge, "#dfe8f0").multiplyScalar(glow);
    putColor(u.uColorGlow.value, p.colorGlow, "#ffd27a").multiplyScalar(glow);
    putColor(u.uColorDeep.value, p.colorDeep, "#161a1e").multiplyScalar(glow);
    u.uDisruptGrain.value = disruptBlock.uDisruptShard.x;

    this.setAdditive(p.additive ?? false);

    // The quad covers the mark at its most ragged and whatever stands outside it (spoil,
    // splatter, a lip).
    const pad = edge + radius * (p.ragged ?? 0.28) + Math.max(p.lift ?? 0, p.thickness ?? 0) * 4 + 0.6;
    const across = (radius + pad) * 2;
    const down = this.mode === GroundMode.RUT ? length + pad * 2 : across;
    u.uQuadSize.value.set(across, down);

    const yaw = p.yaw ?? 0;
    const centre = p.centre;
    const height = p.height ?? 0.02;
    if (centre) {
      // A rut is anchored at the start of its track: the quad slides downrange by half its length.
      const slide = this.mode === GroundMode.RUT ? length * 0.5 : 0;
      this.mesh.position.set(centre.x + Math.sin(yaw) * slide, height, centre.z + Math.cos(yaw) * slide);
    } else {
      this.mesh.position.y = height;
    }
    // (The shader places the quad from these; the mesh's own place is where it sorts.)
    u.uAnchor.value.copy(this.mesh.position);
    u.uYaw.value = yaw;
    this.mesh.updateMatrix();
    this.shape.floor.value = frame.castFloor;
  }

  /** Laid over the floor, or added to it: free to change every frame. */
  setAdditive(additive: boolean): void {
    if (additive === this._additive) return;
    this._additive = additive;
    this.shape.u.uAdditive.value = additive ? 1 : 0;
    this.mesh.renderOrder = this._renderOrder ?? (additive ? 8 : 6);
  }

  dispose(): void {
    this.mesh.parent?.remove(this.mesh);
    this.material.dispose();
    releaseGroundQuad();
    this.geometry = null;
  }
}
