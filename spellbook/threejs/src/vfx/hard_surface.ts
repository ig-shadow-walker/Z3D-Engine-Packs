// Machined metal bodies (the reference's vfx/HardSurface.js): gears, pistons, saw blades, plates,
// bolts and anvils built from their measurements, the brushed-metal surface they're drawn with,
// and two solvers (a meshing gear train, and the sparks off a grinding contact).
//
// Shapes: `gearShape()`, `pistonShape()` ... give a kind's measurements; `createGearGeometry()`
// ... (or `hardSurfaceGeometry(kind, shape)`) build a unit body (1 across or 1 tall, whichever is
// larger) standing on y = 0, centred on the y axis, with creased normals and each vertex's edge
// wear (`aEdge`). `ShapeCache` rebuilds one only when a measurement changes.
//
// Drawing: `createHardSurfaceMaterial()` is the look (`hardSurfaceParams()`), and a `HardMesh`
// draws one geometry at up to `capacity` places with it (the reference's `Mesh` or
// `InstancedMesh` with the patched material):
//
//   // In createShaders():
//   this.metal = createHardSurfaceMaterial();
//   this.cache = new ShapeCache({ capacity: 1 });
//   this.gears = new HardMesh(this, this.cache.get(0, HardShape.GEAR, gearShape()), this.metal, 12);
//   this.gears.castShadow = true;
//   // Each frame:
//   syncHardSurfaceMaterial(this.metal, { ...hardSurfaceParams(), colorMetal: c.colorMetal, glow: g.glow });
//   this.gears.geometry = this.cache.get(0, HardShape.GEAR, shape);
//   this.gears.count = 2;
//   this.gears.setMatrixAt(0, matrix);
//   this.gears.setHeatAt(0, 0.3);
//   this.gears.update();
//
// A `HardMesh` made without a capacity is one body, placed with its `position`, `rotation` and
// `scale`. The bodies are placed here, on the CPU, into one mesh, and the shader
// (`hard_surface.wesl`) reads each vertex's place on the unit body, its world normal, its edge
// wear and its body's heat. Another system that places bodies itself (`Projectile`) can draw
// them with the same surface: `material.shapeOptions(name, geometry)` is its shape, and
// `material.adopt(shape)` keeps that shape's numbers in step with the material.

import * as THREE from "three/webgpu";
import { BufferAttribute, BufferGeometry, Color, ShapeUtils, Vector2, Vector3 } from "three/webgpu";
import { getColor } from "../color";
import { clamp, hash11, saturate, smoothstep } from "../math";
import type { Emit } from "../particles";
import { rand } from "../random";
import type { Shape, ShapeOptions } from "../wesl";
import hardSurfaceWesl from "./hard_surface.wesl?raw";

const TAU = Math.PI * 2;
const DEG = Math.PI / 180;
const _v3a = new Vector3();
const _v3b = new Vector3();
const _v3c = new Vector3();
const _v3d = new Vector3();
const _colorScratch = new Color();
export const HardAxis = Object.freeze({
  Y: 0,
  X: 1,
  Z: 2
});
export const HardShape = Object.freeze({
  GEAR: 0,
  PISTON: 1,
  SAWBLADE: 2,
  PLATE: 3,
  BOLT: 4,
  ANVIL: 5
});
export const HARD_SHAPE_NAMES = Object.freeze(["GEAR", "PISTON", "SAWBLADE", "PLATE", "BOLT", "ANVIL"]);
export function gearShape(overrides?: any): any {
  return {
    teeth: 14,
    pressureAngle: 20,
    addendum: 1.0,
    dedendum: 1.25,
    backlash: 0.04,
    rootFillet: 0.45,
    flankSteps: 6,
    tipSteps: 2,
    rootSteps: 2,
    thickness: 0.22,
    chamfer: 0.018,
    bore: 0.3,
    boreSegments: 28,
    boreChamfer: 0.014,
    lightenHoles: 0,
    lightenRadius: 0.14,
    lightenRing: 0.58,
    lightenSegments: 16,
    creaseAngle: 30,
    axis: HardAxis.Y,
    ...overrides
  };
}
export function pistonShape(overrides?: any): any {
  return {
    length: 2.4,
    segments: 24,
    baseRadius: 0.46,
    baseHeight: 0.16,
    baseChamfer: 0.05,
    rodRadius: 0.17,
    collarAt: 0.46,
    collarRadius: 0.3,
    collarHeight: 0.13,
    collarChamfer: 0.045,
    headAt: 0.7,
    headRadius: 0.5,
    headChamfer: 0.07,
    rings: 2,
    ringDepth: 0.035,
    ringHeight: 0.05,
    faceRecess: 0.05,
    creaseAngle: 26,
    axis: HardAxis.Y,
    ...overrides
  };
}
export function sawbladeShape(overrides?: any): any {
  return {
    teeth: 22,
    rake: 14,
    clearance: 26,
    gullet: 0.16,
    gulletSteps: 4,
    flankSteps: 3,
    tipLand: 0.35,
    thickness: 0.05,
    chamfer: 0.012,
    arbor: 0.16,
    arborSegments: 20,
    slots: 4,
    slotDepth: 0.3,
    slotWidth: 0.035,
    slotSteps: 3,
    creaseAngle: 30,
    axis: HardAxis.X,
    ...overrides
  };
}
export function plateShape(overrides?: any): any {
  return {
    width: 1.0,
    depth: 0.7,
    thickness: 0.12,
    corner: 0.1,
    cornerSteps: 4,
    bevel: 0.03,
    bolts: 4,
    boltRadius: 0.055,
    boltInset: 0.16,
    boltSegments: 14,
    counterSink: 0.03,
    counterDepth: 0.035,
    creaseAngle: 34,
    axis: HardAxis.Y,
    ...overrides
  };
}
export function boltShape(overrides?: any): any {
  return {
    length: 2.2,
    headHeight: 0.62,
    headChamfer: 0.09,
    washer: 0.06,
    washerRadius: 0.62,
    shankRadius: 0.29,
    shankSegments: 18,
    threadTurns: 9,
    threadDepth: 0.035,
    threadFrom: 0.28,
    threadSteps: 6,
    tipTaper: 0.1,
    creaseAngle: 28,
    axis: HardAxis.Y,
    ...overrides
  };
}
export function anvilShape(overrides?: any): any {
  return {
    height: 0.66,
    faceWidth: 0.5,
    faceDepth: 0.42,
    faceHeight: 0.14,
    waistWidth: 0.24,
    waistDepth: 0.22,
    waistHeight: 0.28,
    baseWidth: 0.52,
    baseDepth: 0.44,
    baseHeight: 0.12,
    corner: 0.11,
    cornerSteps: 3,
    fillet: 0.62,
    filletPasses: 4,
    sections: 26,
    horn: 0.46,
    hornRadius: 0.3,
    hornDroop: 0.06,
    hornSections: 10,
    hornSteps: 12,
    creaseAngle: 34,
    axis: HardAxis.Y,
    ...overrides
  };
}
const SHAPE_FACTORIES = [gearShape, pistonShape, sawbladeShape, plateShape, boltShape, anvilShape];
export function hardShape(kind: any, overrides?: any): any {
  const factory = SHAPE_FACTORIES[kind];
  if (!factory) throw new Error(`HardSurface: unknown shape kind ${kind}`);
  return factory(overrides);
}
class Surface {
  pos: number[];
  tri: number[];
  hint: number[];
  constructor() {
    this.pos = [] as any[];
    this.tri = [] as any[];
    this.hint = [] as any[];
  }
  vertex(x: any, y: any, z: any, hint = 0): any {
    this.pos.push(x, y, z);
    this.hint.push(hint);
    return this.hint.length - 1;
  }
  face(a: any, b: any, c: any): any {
    this.tri.push(a, b, c);
  }
  quad(a: any, b: any, c: any, d: any): any {
    this.tri.push(a, b, c, a, c, d);
  }
  get vertexCount() {
    return this.hint.length;
  }
}
const CREASE_WEAR = 0.22;
function finishSurface(surface: Surface, options: any = {}): THREE.BufferGeometry {
  const { creaseAngle = 30, axis = HardAxis.Y } = options;
  const creaseCos = Math.cos(clamp(creaseAngle, 1, 179) * DEG);
  const pos = surface.pos;
  const src = surface.tri;
  const vertexCount = surface.vertexCount;
  let cx = 0;
  let cy = 0;
  let cz = 0;
  for (let i = 0; i < vertexCount; i++) {
    cx += pos[i * 3];
    cy += pos[i * 3 + 1];
    cz += pos[i * 3 + 2];
  }
  if (vertexCount > 0) {
    cx /= vertexCount;
    cy /= vertexCount;
    cz /= vertexCount;
  }
  const groups = new Array(vertexCount);
  for (let i = 0; i < vertexCount; i++) groups[i] = [] as any[];
  const kept = [] as any[];
  const cornerGroup = [] as any[];
  for (let t = 0; t < src.length; t += 3) {
    const a = src[t];
    const b = src[t + 1];
    const c = src[t + 2];
    const ax = pos[a * 3];
    const ay = pos[a * 3 + 1];
    const az = pos[a * 3 + 2];
    const ux = pos[b * 3] - ax;
    const uy = pos[b * 3 + 1] - ay;
    const uz = pos[b * 3 + 2] - az;
    const vx = pos[c * 3] - ax;
    const vy = pos[c * 3 + 1] - ay;
    const vz = pos[c * 3 + 2] - az;
    let nx = uy * vz - uz * vy;
    let ny = uz * vx - ux * vz;
    let nz = ux * vy - uy * vx;
    const area2 = Math.hypot(nx, ny, nz);
    if (!(area2 > 1e-12)) continue;
    const inv = 1 / area2;
    const fx = nx * inv;
    const fy = ny * inv;
    const fz = nz * inv;
    kept.push(a, b, c);
    for (const v of [a, b, c]) {
      const list = groups[v];
      let picked = -1;
      for (let g = 0; g < list.length; g++) {
        const group = list[g];
        const len = Math.hypot(group[0], group[1], group[2]);
        if (len <= 1e-12) continue;
        if ((group[0] * fx + group[1] * fy + group[2] * fz) / len >= creaseCos) {
          picked = g;
          break;
        }
      }
      if (picked < 0) {
        picked = list.length;
        list.push([0, 0, 0]);
      }
      const group = list[picked];
      group[0] += nx;
      group[1] += ny;
      group[2] += nz;
      cornerGroup.push(picked);
    }
  }
  const outPos = [] as any[];
  const outNormal = [] as any[];
  const outEdge = [] as any[];
  const base = new Array(vertexCount);
  for (let v = 0; v < vertexCount; v++) {
    const list = groups[v];
    base[v] = outEdge.length;
    const px = pos[v * 3];
    const py = pos[v * 3 + 1];
    const pz = pos[v * 3 + 2];
    for (let g = 0; g < list.length; g++) {
      const group = list[g];
      const len = Math.hypot(group[0], group[1], group[2]) || 1;
      const nx = group[0] / len;
      const ny = group[1] / len;
      const nz = group[2] / len;
      outPos.push(px, py, pz);
      outNormal.push(nx, ny, nz);
      let edge = surface.hint[v];
      if (list.length > 1) {
        const dx = px - cx;
        const dy = py - cy;
        const dz = pz - cz;
        const dlen = Math.hypot(dx, dy, dz) || 1;
        const outward = (nx * dx + ny * dy + nz * dz) / dlen;
        edge = Math.max(edge, CREASE_WEAR * smoothstep(-0.25, 0.35, outward));
      }
      outEdge.push(saturate(edge));
    }
  }
  const index = new Array(kept.length);
  for (let i = 0; i < kept.length; i++) index[i] = base[kept[i]] + cornerGroup[i];
  seatUnit(outPos, outNormal, axis);
  const geometry = new BufferGeometry();
  geometry.setAttribute("position", new BufferAttribute(Float32Array.from(outPos), 3));
  geometry.setAttribute("normal", new BufferAttribute(Float32Array.from(outNormal), 3));
  geometry.setAttribute("aEdge", new BufferAttribute(Float32Array.from(outEdge), 1));
  // (The same wear in `uv.x`, where a system that places the body itself reads it.)
  geometry.setAttribute("uv", new BufferAttribute(Float32Array.from(outEdge.flatMap((e: number) => [e, 0])), 2));
  geometry.setIndex(
    outEdge.length > 65535 ? new BufferAttribute(Uint32Array.from(index), 1) : new BufferAttribute(Uint16Array.from(index), 1)
  );
  geometry.computeBoundingSphere();
  return geometry;
}
function seatUnit(pos: any, normal: any, axis: any): any {
  const count = pos.length / 3;
  if (!count) return;
  for (let i = 0; i < count; i++) {
    const x = pos[i * 3];
    const y = pos[i * 3 + 1];
    const z = pos[i * 3 + 2];
    const nx = normal[i * 3];
    const ny = normal[i * 3 + 1];
    const nz = normal[i * 3 + 2];
    if (axis === HardAxis.Y) {
      pos[i * 3 + 1] = z;
      pos[i * 3 + 2] = -y;
      normal[i * 3 + 1] = nz;
      normal[i * 3 + 2] = -ny;
    } else if (axis === HardAxis.X) {
      pos[i * 3] = z;
      pos[i * 3 + 2] = -x;
      normal[i * 3] = nz;
      normal[i * 3 + 2] = -nx;
    }
  }
  let minX = Infinity;
  let maxX = -Infinity;
  let minY = Infinity;
  let maxY = -Infinity;
  let minZ = Infinity;
  let maxZ = -Infinity;
  for (let i = 0; i < count; i++) {
    const x = pos[i * 3];
    const y = pos[i * 3 + 1];
    const z = pos[i * 3 + 2];
    if (x < minX) minX = x;
    if (x > maxX) maxX = x;
    if (y < minY) minY = y;
    if (y > maxY) maxY = y;
    if (z < minZ) minZ = z;
    if (z > maxZ) maxZ = z;
  }
  const midX = (minX + maxX) * 0.5;
  const midZ = (minZ + maxZ) * 0.5;
  let radius = 0;
  for (let i = 0; i < count; i++) {
    const dx = pos[i * 3] - midX;
    const dz = pos[i * 3 + 2] - midZ;
    const r = Math.hypot(dx, dz);
    if (r > radius) radius = r;
  }
  const span = Math.max(radius * 2, maxY - minY, 1e-4);
  const scale = 1 / span;
  for (let i = 0; i < count; i++) {
    pos[i * 3] = (pos[i * 3] - midX) * scale;
    pos[i * 3 + 1] = (pos[i * 3 + 1] - minY) * scale;
    pos[i * 3 + 2] = (pos[i * 3 + 2] - midZ) * scale;
  }
}
const MITER_MIN = 0.34;
function insetContour(points: any, inset: any): any {
  const n = points.length;
  const out = new Array(n);
  for (let i = 0; i < n; i++) {
    const p = points[i];
    const prev = points[(i - 1 + n) % n];
    const next = points[(i + 1) % n];
    let ax = p.x - prev.x;
    let ay = p.y - prev.y;
    let al = Math.hypot(ax, ay) || 1;
    ax /= al;
    ay /= al;
    let bx = next.x - p.x;
    let by = next.y - p.y;
    let bl = Math.hypot(bx, by) || 1;
    bx /= bl;
    by /= bl;
    const n1x = -ay;
    const n1y = ax;
    const n2x = -by;
    const n2y = bx;
    let mx = n1x + n2x;
    let my = n1y + n2y;
    const ml = Math.hypot(mx, my);
    if (ml < 1e-6) {
      mx = n2x;
      my = n2y;
    } else {
      mx /= ml;
      my /= ml;
    }
    const cos = Math.max(mx * n2x + my * n2y, MITER_MIN);
    const scale = inset / cos;
    out[i] = new Vector2(p.x + mx * scale, p.y + my * scale);
  }
  return out;
}
function circleContour(cx: any, cy: any, radius: any, segments: any, winding = 1): any {
  const out = [] as any[];
  const n = Math.max(3, Math.round(segments));
  for (let i = 0; i < n; i++) {
    const a = (winding * i * TAU) / n;
    out.push(new Vector2(cx + Math.cos(a) * radius, cy + Math.sin(a) * radius));
  }
  return out;
}
function extrudeContour(surface: any, spec: any): any {
  const {
    outline,
    holes = [],
    z0 = 0,
    z1 = 1,
    chamfer = 0,
    chamferDepth = null,
    holeChamfer = 0,
    holeChamferDepth = null,
    hint = 0
  } = spec;
  const height = z1 - z0;
  const cDepth = Math.min(chamferDepth ?? chamfer, height * 0.45);
  const hDepth = Math.min(holeChamferDepth ?? holeChamfer, height * 0.45);
  const heights = [z0, z0 + cDepth, z0 + hDepth, z1 - hDepth, z1 - cDepth, z1]
    .sort((a: any, b: any) => a - b)
    .filter((z: any, i: any, list: any) => i === 0 || z - list[i - 1] > 1e-7);
  const rampAt = (z: any, inset: any, depth: any): any => {
    if (inset <= 1e-7) return 0;
    const fromBottom = depth > 1e-7 ? saturate((z - z0) / depth) : 1;
    const fromTop = depth > 1e-7 ? saturate((z1 - z) / depth) : 1;
    return inset * (1 - Math.min(fromBottom, fromTop));
  };
  const levels = heights.map((z: any) => ({
    z,
    oi: rampAt(z, chamfer, cDepth),
    hi: rampAt(z, holeChamfer, hDepth)
  }));
  const contours = [outline, ...holes];
  const rings = [] as any[];
  for (const level of levels) {
    const row = [] as any[];
    for (let c = 0; c < contours.length; c++) {
      const inset = c === 0 ? level.oi : level.hi;
      const full = c === 0 ? chamfer : holeChamfer;
      const pts = inset > 1e-7 ? insetContour(contours[c], inset) : contours[c];
      const ids = new Array(pts.length);
      const wear = full > 1e-7 ? Math.max(hint, inset / full) : hint;
      for (let i = 0; i < pts.length; i++) ids[i] = surface.vertex(pts[i].x, pts[i].y, level.z, wear);
      row.push({ ids, pts });
    }
    rings.push(row);
  }
  for (let l = 0; l < rings.length - 1; l++) {
    for (let c = 0; c < contours.length; c++) {
      const lower = rings[l][c].ids;
      const upper = rings[l + 1][c].ids;
      const n = lower.length;
      for (let i = 0; i < n; i++) {
        const j = (i + 1) % n;
        surface.quad(lower[i], lower[j], upper[j], upper[i]);
      }
    }
  }
  capContourRing(surface, rings[0], false);
  capContourRing(surface, rings[rings.length - 1], true);
}
function capContourRing(surface: any, row: any, up: any): any {
  const outline = row[0];
  const holes = row.slice(1);
  const faces = ShapeUtils.triangulateShape(
    outline.pts,
    holes.map((h: any) => h.pts)
  );
  const flat = [...outline.ids];
  for (const hole of holes) flat.push(...hole.ids);
  for (const face of faces) {
    const a = flat[face[0]];
    const b = flat[face[1]];
    const c = flat[face[2]];
    if (a === undefined || b === undefined || c === undefined) continue;
    if (up) surface.face(a, b, c);
    else surface.face(a, c, b);
  }
}
function revolveProfile(surface: any, spec: any): any {
  const { stations, segments = 24, radial = null, capBottom = true, capTop = true, hint = 0 } = spec;
  const n = Math.max(3, Math.round(segments));
  const rings = [] as any[];
  for (const station of stations) {
    const r = Math.max(station.r, 0);
    const wear = station.hint ?? hint;
    if (r < 1e-5) {
      rings.push({ pole: true, ids: [surface.vertex(0, 0, station.z, wear)] });
      continue;
    }
    const ids = new Array(n);
    for (let i = 0; i < n; i++) {
      const a = (i * TAU) / n;
      const rr = radial ? radial(station.z, a, r) : r;
      ids[i] = surface.vertex(Math.cos(a) * rr, Math.sin(a) * rr, station.z, wear);
    }
    rings.push({ pole: false, ids });
  }
  for (let s = 0; s < rings.length - 1; s++) {
    const lower = rings[s];
    const upper = rings[s + 1];
    if (lower.pole && upper.pole) continue;
    if (lower.pole) {
      for (let i = 0; i < n; i++) surface.face(lower.ids[0], upper.ids[i], upper.ids[(i + 1) % n]);
    } else if (upper.pole) {
      for (let i = 0; i < n; i++) surface.face(upper.ids[0], lower.ids[(i + 1) % n], lower.ids[i]);
    } else {
      for (let i = 0; i < n; i++) {
        const j = (i + 1) % n;
        surface.quad(lower.ids[i], lower.ids[j], upper.ids[j], upper.ids[i]);
      }
    }
  }
  const first = rings[0];
  const last = rings[rings.length - 1];
  if (capBottom && !first.pole) {
    const centre = surface.vertex(0, 0, stations[0].z, hint);
    for (let i = 0; i < n; i++) surface.face(centre, first.ids[(i + 1) % n], first.ids[i]);
  }
  if (capTop && !last.pole) {
    const centre = surface.vertex(0, 0, stations[stations.length - 1].z, hint);
    for (let i = 0; i < n; i++) surface.face(centre, last.ids[i], last.ids[(i + 1) % n]);
  }
}
function loftSections(surface: any, sections: any, options: any = {}): any {
  const { capFirst = true, capLast = true, hint = 0, hints = null } = options;
  const rings = sections.map((section: any, s: any) => {
    const ids = new Array(section.length);
    const wear = hints?.[s] ?? hint;
    for (let i = 0; i < section.length; i++) {
      const p = section[i];
      ids[i] = surface.vertex(p.x, p.y, p.z, wear);
    }
    return ids;
  });
  for (let s = 0; s < rings.length - 1; s++) {
    const lower = rings[s];
    const upper = rings[s + 1];
    const n = lower.length;
    for (let i = 0; i < n; i++) {
      const j = (i + 1) % n;
      surface.quad(lower[i], lower[j], upper[j], upper[i]);
    }
  }
  const fan = (ring: any, section: any, forward: any): any => {
    let cx = 0;
    let cy = 0;
    let cz = 0;
    for (const p of section) {
      cx += p.x;
      cy += p.y;
      cz += p.z;
    }
    const inv = 1 / Math.max(1, section.length);
    const centre = surface.vertex(cx * inv, cy * inv, cz * inv, hint);
    const n = ring.length;
    for (let i = 0; i < n; i++) {
      const j = (i + 1) % n;
      if (forward) surface.face(centre, ring[i], ring[j]);
      else surface.face(centre, ring[j], ring[i]);
    }
  };
  if (capFirst) fan(rings[0], sections[0], false);
  if (capLast) fan(rings[rings.length - 1], sections[sections.length - 1], true);
}
function roundedRect(halfWidth: any, halfDepth: any, corner: any, steps: any, z: any): any {
  const r = Math.min(corner, halfWidth * 0.99, halfDepth * 0.99);
  const x = Math.max(halfWidth - r, 0);
  const y = Math.max(halfDepth - r, 0);
  const n = Math.max(1, Math.round(steps));
  const out = [] as any[];
  const arc = (ox: any, oy: any, from: any): any => {
    for (let i = 0; i <= n; i++) {
      const a = from + (i / n) * (Math.PI / 2);
      out.push(new Vector3(ox + Math.cos(a) * r, oy + Math.sin(a) * r, z));
    }
  };
  arc(x, y, 0);
  arc(-x, y, Math.PI / 2);
  arc(-x, -y, Math.PI);
  arc(x, -y, Math.PI * 1.5);
  return out;
}
function smoothProfile(keys: any, samples: any, weight: any, passes: any): any {
  const count = Math.max(3, Math.round(samples));
  const out = [] as any[];
  const zFirst = keys[0].z;
  const zLast = keys[keys.length - 1].z;
  for (let i = 0; i < count; i++) {
    const z = zFirst + ((zLast - zFirst) * i) / (count - 1);
    let k = 0;
    while (k < keys.length - 2 && keys[k + 1].z < z) k++;
    const a = keys[k];
    const b = keys[k + 1];
    const t = b.z - a.z > 1e-9 ? clamp((z - a.z) / (b.z - a.z), 0, 1) : 0;
    out.push({ z, w: a.w + (b.w - a.w) * t, d: a.d + (b.d - a.d) * t });
  }
  const k = saturate(weight);
  for (let pass = 0; pass < Math.max(0, Math.round(passes)); pass++) {
    const copy = out.map((s: any) => ({ ...s }));
    for (let i = 1; i < out.length - 1; i++) {
      out[i].w = copy[i].w + ((copy[i - 1].w + copy[i + 1].w) * 0.5 - copy[i].w) * k;
      out[i].d = copy[i].d + ((copy[i - 1].d + copy[i + 1].d) * 0.5 - copy[i].d) * k;
      out[i].z = copy[i].z + ((copy[i - 1].z + copy[i + 1].z) * 0.5 - copy[i].z) * k;
    }
  }
  return out;
}
function involute(alpha: any): any {
  return Math.tan(alpha) - alpha;
}
function toothHalfAngle(x: any, baseRadius: any, psiPitch: any, invAlpha: any): any {
  const cosAx = clamp(baseRadius / Math.max(x, 1e-6), -1, 1);
  const alphaX = Math.acos(cosAx);
  return psiPitch + invAlpha - involute(alphaX);
}
function gearRadii(shape: any): any {
  const teeth = Math.max(4, Math.round(shape.teeth));
  const addendum = Math.max(shape.addendum, 0.05);
  const dedendum = Math.max(shape.dedendum, addendum * 0.2);
  const module = 1 / (teeth + 2 * addendum);
  const pitch = (module * teeth) / 2;
  const alpha = clamp(shape.pressureAngle, 5, 35) * DEG;
  const base = pitch * Math.cos(alpha);
  const tip = pitch + addendum * module;
  const root = Math.max(pitch - dedendum * module, module * 0.15);
  const psiPitch = (Math.PI / (2 * teeth)) * (1 - clamp(shape.backlash, 0, 0.5));
  const invAlpha = involute(alpha);
  const capAngle = (Math.PI / teeth) * 0.92;
  let flankStart = Math.max(base, root) + 1e-5;
  if (toothHalfAngle(flankStart, base, psiPitch, invAlpha) > capAngle) {
    let lo = flankStart;
    let hi = tip;
    for (let i = 0; i < 28; i++) {
      const mid = (lo + hi) * 0.5;
      if (toothHalfAngle(mid, base, psiPitch, invAlpha) > capAngle) lo = mid;
      else hi = mid;
    }
    flankStart = hi;
  }
  let outer = tip;
  if (toothHalfAngle(tip, base, psiPitch, invAlpha) <= 1e-4) {
    let lo = flankStart;
    let hi = tip;
    for (let i = 0; i < 28; i++) {
      const mid = (lo + hi) * 0.5;
      if (toothHalfAngle(mid, base, psiPitch, invAlpha) > 1e-4) lo = mid;
      else hi = mid;
    }
    outer = Math.max(lo, flankStart * 1.02);
  }
  return {
    teeth,
    module,
    alpha,
    pitch,
    base,
    tip,
    outer,
    root,
    psiPitch,
    invAlpha,
    capAngle,
    flankStart,
    halfAtStart: clamp(toothHalfAngle(flankStart, base, psiPitch, invAlpha), 1e-4, capAngle),
    halfAtTip: Math.max(toothHalfAngle(outer, base, psiPitch, invAlpha), 0),
    pointed: outer < tip - 1e-6
  };
}
export function gearPitchFraction(shape: any): number {
  const r = gearRadii(gearShape(shape));
  return r.pitch / r.outer;
}
export function gearRootFraction(shape: any): number {
  const r = gearRadii(gearShape(shape));
  return r.root / r.outer;
}
function gearOutline(shape: any): any {
  const {
    teeth,
    base,
    root,
    psiPitch,
    invAlpha,
    flankStart,
    halfAtStart,
    halfAtTip,
    outer: tipRadius,
    pointed
  } = gearRadii(shape);
  const flankSteps = Math.max(2, Math.round(shape.flankSteps));
  const tipSteps = Math.max(1, Math.round(shape.tipSteps));
  const rootSteps = Math.max(1, Math.round(shape.rootSteps));
  const gapHalf = Math.PI / teeth - halfAtStart;
  const filletSpan = clamp(shape.rootFillet, 0, 1) * Math.max(gapHalf, 0) * 0.8;
  const points = [] as any[];
  const at = (radius: any, angle: any) => points.push(new Vector2(Math.cos(angle) * radius, Math.sin(angle) * radius));
  for (let k = 0; k < teeth; k++) {
    const centre = (k * TAU) / teeth;
    const gapFrom = centre - Math.PI / teeth + filletSpan;
    const gapTo = centre - halfAtStart - filletSpan;
    for (let i = 0; i < rootSteps; i++) {
      at(root, gapFrom + ((gapTo - gapFrom) * i) / rootSteps);
    }
    const fx0 = Math.cos(gapTo) * root;
    const fy0 = Math.sin(gapTo) * root;
    const cxT = Math.cos(centre - halfAtStart) * root;
    const cyT = Math.sin(centre - halfAtStart) * root;
    const fx1 = Math.cos(centre - halfAtStart) * flankStart;
    const fy1 = Math.sin(centre - halfAtStart) * flankStart;
    for (let i = 0; i < 3; i++) {
      const t = i / 3;
      const u = 1 - t;
      points.push(
        new Vector2(u * u * fx0 + 2 * u * t * cxT + t * t * fx1, u * u * fy0 + 2 * u * t * cyT + t * t * fy1)
      );
    }
    for (let i = 0; i < flankSteps; i++) {
      const x = flankStart + ((tipRadius - flankStart) * i) / flankSteps;
      at(x, centre - Math.max(toothHalfAngle(x, base, psiPitch, invAlpha), halfAtTip));
    }
    if (pointed) {
      at(tipRadius, centre);
    } else {
      for (let i = 0; i <= tipSteps; i++) {
        at(tipRadius, centre - halfAtTip + ((2 * halfAtTip) * i) / tipSteps);
      }
    }
    for (let i = flankSteps - 1; i >= 0; i--) {
      const x = flankStart + ((tipRadius - flankStart) * i) / flankSteps;
      at(x, centre + Math.max(toothHalfAngle(x, base, psiPitch, invAlpha), halfAtTip));
    }
    const gx0 = Math.cos(centre + halfAtStart) * flankStart;
    const gy0 = Math.sin(centre + halfAtStart) * flankStart;
    const cxL = Math.cos(centre + halfAtStart) * root;
    const cyL = Math.sin(centre + halfAtStart) * root;
    const gx1 = Math.cos(centre + halfAtStart + filletSpan) * root;
    const gy1 = Math.sin(centre + halfAtStart + filletSpan) * root;
    for (let i = 1; i <= 3; i++) {
      const t = i / 3;
      const u = 1 - t;
      points.push(
        new Vector2(u * u * gx0 + 2 * u * t * cxL + t * t * gx1, u * u * gy0 + 2 * u * t * cyL + t * t * gy1)
      );
    }
  }
  return dedupeContour(points);
}
function dedupeContour(points: any, epsilon = 1e-6): any {
  const out = [] as any[];
  for (const p of points) {
    const last = out[out.length - 1];
    if (last && Math.abs(last.x - p.x) < epsilon && Math.abs(last.y - p.y) < epsilon) continue;
    out.push(p);
  }
  while (out.length > 3) {
    const first = out[0];
    const last = out[out.length - 1];
    if (Math.abs(first.x - last.x) < epsilon && Math.abs(first.y - last.y) < epsilon) out.pop();
    else break;
  }
  return out;
}
export function createGearGeometry(shape: any = gearShape()): THREE.BufferGeometry {
  const s = gearShape(shape);
  const radii = gearRadii(s);
  const surface = new Surface();
  const holes = [] as any[];
  const bore = clamp(s.bore, 0, 0.85) * radii.outer;
  if (bore > 1e-3) holes.push(circleContour(0, 0, bore, s.boreSegments, -1));
  const lighten = Math.max(0, Math.round(s.lightenHoles));
  if (lighten > 0) {
    const ring = clamp(s.lightenRing, 0, 0.92) * radii.outer;
    const r = Math.max(clamp(s.lightenRadius, 0, 0.4) * radii.outer, 1e-3);
    for (let i = 0; i < lighten; i++) {
      const a = (i * TAU) / lighten;
      holes.push(circleContour(Math.cos(a) * ring, Math.sin(a) * ring, r, s.lightenSegments, -1));
    }
  }
  const thickness = Math.max(s.thickness, 0.01);
  extrudeContour(surface, {
    outline: gearOutline(s),
    holes,
    z0: 0,
    z1: thickness,
    chamfer: Math.min(s.chamfer, thickness * 0.4),
    holeChamfer: Math.min(s.boreChamfer, thickness * 0.4)
  });
  return finishSurface(surface, { creaseAngle: s.creaseAngle, axis: s.axis });
}
function sawOutline(shape: any): any {
  const teeth = Math.max(3, Math.round(shape.teeth));
  const tip = 0.5;
  const gulletRadius = Math.max(tip * (1 - clamp(shape.gullet, 0.02, 0.6)), tip * 0.2);
  const pitchAngle = TAU / teeth;
  const land = clamp(shape.tipLand, 0.02, 0.7) * pitchAngle * 0.5;
  const logDepth = Math.log(tip / gulletRadius);
  let tanRake = Math.tan(clamp(shape.rake, -35, 45) * DEG);
  let tanClear = Math.tan(clamp(shape.clearance, 0, 60) * DEG);
  const sum = (tanRake + tanClear) * logDepth;
  const upper = (pitchAngle - 2 * land) * 0.82;
  const lower = -2 * land * 0.82;
  let k = 1;
  if (sum > upper && sum > 1e-9) k = upper / sum;
  else if (sum < lower && sum < -1e-9) k = lower / sum;
  tanRake *= k;
  tanClear *= k;
  const steps = Math.max(1, Math.round(shape.flankSteps));
  const gulletSteps = Math.max(1, Math.round(shape.gulletSteps));
  const points = [] as any[];
  const at = (radius: any, angle: any) => points.push(new Vector2(Math.cos(angle) * radius, Math.sin(angle) * radius));
  for (let k = 0; k < teeth; k++) {
    const centre = k * pitchAngle;
    for (let i = 0; i <= steps; i++) {
      const r = gulletRadius + ((tip - gulletRadius) * i) / steps;
      at(r, centre - land - tanClear * Math.log(tip / r));
    }
    at(tip, centre + land);
    for (let i = 1; i <= steps; i++) {
      const r = tip - ((tip - gulletRadius) * i) / steps;
      at(r, centre + land + tanRake * Math.log(tip / r));
    }
    const from = centre + land + tanRake * logDepth;
    const to = centre + pitchAngle - land - tanClear * logDepth;
    for (let i = 1; i < gulletSteps; i++) {
      at(gulletRadius, from + ((to - from) * i) / gulletSteps);
    }
  }
  return dedupeContour(points);
}
function slotContour(angle: any, from: any, to: any, halfWidth: any, steps: any): any {
  const points = [] as any[];
  const cos = Math.cos(angle);
  const sin = Math.sin(angle);
  const perpX = -sin;
  const perpY = cos;
  const n = Math.max(1, Math.round(steps));
  const cap = (radius: any, sign: any): any => {
    for (let i = 0; i <= n; i++) {
      const a = (Math.PI * i) / n;
      const w = Math.cos(a) * halfWidth * sign;
      const d = Math.sin(a) * halfWidth * sign;
      points.push(new Vector2(cos * (radius + d) + perpX * w, sin * (radius + d) + perpY * w));
    }
  };
  cap(to, 1);
  cap(from, -1);
  points.reverse();
  return dedupeContour(points);
}
export function createSawbladeGeometry(shape: any = sawbladeShape()): THREE.BufferGeometry {
  const s = sawbladeShape(shape);
  const surface = new Surface();
  const tip = 0.5;
  const holes = [] as any[];
  const arbor = clamp(s.arbor, 0, 0.6) * tip;
  if (arbor > 1e-3) holes.push(circleContour(0, 0, arbor, s.arborSegments, -1));
  const slots = Math.max(0, Math.round(s.slots));
  if (slots > 0) {
    const gulletRadius = tip * (1 - clamp(s.gullet, 0.02, 0.6));
    const to = gulletRadius - tip * 0.03;
    const from = Math.max(to - clamp(s.slotDepth, 0.02, 0.7) * tip, arbor + tip * 0.06);
    const halfWidth = Math.max(clamp(s.slotWidth, 0.005, 0.2) * tip, 1e-3);
    if (to - from > halfWidth * 2.2) {
      for (let i = 0; i < slots; i++) {
        holes.push(slotContour((i * TAU) / slots + Math.PI / slots, from, to, halfWidth, s.slotSteps));
      }
    }
  }
  const thickness = Math.max(s.thickness, 0.006);
  extrudeContour(surface, {
    outline: sawOutline(s),
    holes,
    z0: 0,
    z1: thickness,
    chamfer: Math.min(s.chamfer, thickness * 0.4),
    holeChamfer: Math.min(s.chamfer * 0.6, thickness * 0.3)
  });
  return finishSurface(surface, { creaseAngle: s.creaseAngle, axis: s.axis });
}
export function createPlateGeometry(shape: any = plateShape()): THREE.BufferGeometry {
  const s = plateShape(shape);
  const surface = new Surface();
  const halfW = Math.max(s.width, 0.05) * 0.5;
  const halfD = Math.max(s.depth, 0.05) * 0.5;
  const short = Math.min(halfW, halfD) * 2;
  const corner = clamp(s.corner, 0, 0.5) * short;
  const outline = roundedRect(halfW, halfD, corner, s.cornerSteps, 0).map((p: any) => new Vector2(p.x, p.y));
  const bolts = Math.max(0, Math.round(s.bolts));
  const holes = [] as any[];
  if (bolts > 0) {
    const inset = clamp(s.boltInset, 0.05, 0.45) * short;
    const r = Math.max(clamp(s.boltRadius, 0.005, 0.25) * short, 1e-3);
    const x = Math.max(halfW - inset, 0);
    const y = Math.max(halfD - inset, 0);
    const spots = [
      [x, y],
      [-x, y],
      [-x, -y],
      [x, -y],
      [0, y],
      [0, -y],
      [x, 0],
      [-x, 0]
    ];
    for (let i = 0; i < Math.min(bolts, spots.length); i++) {
      holes.push(circleContour(spots[i][0], spots[i][1], r, s.boltSegments, -1));
    }
  }
  const thickness = Math.max(s.thickness, 0.01);
  extrudeContour(surface, {
    outline,
    holes,
    z0: 0,
    z1: thickness,
    chamfer: Math.min(s.bevel, thickness * 0.4),
    holeChamfer: clamp(s.counterSink, 0, 0.3) * short,
    holeChamferDepth: Math.min(s.counterDepth, thickness * 0.45)
  });
  return finishSurface(surface, { creaseAngle: s.creaseAngle, axis: s.axis });
}
export function createPistonGeometry(shape: any = pistonShape()): THREE.BufferGeometry {
  const s = pistonShape(shape);
  const surface = new Surface();
  const length = Math.max(s.length, 0.2);
  const stations = [] as any[];
  const add = (r: any, z: any, hint = 0) => stations.push({ r: Math.max(r, 0), z, hint });
  const baseR = Math.max(s.baseRadius, 0.02);
  const rodR = clamp(s.rodRadius, 0.01, baseR);
  const baseH = Math.max(s.baseHeight, 0.01) * length * 0.25;
  const baseC = Math.min(s.baseChamfer, baseH * 0.45, baseR * 0.45);
  add(0, 0);
  add(baseR - baseC, 0, 1);
  add(baseR, baseC);
  add(baseR, baseH - baseC);
  add(baseR - baseC, baseH, 1);
  add(rodR, baseH + baseC * 0.4);
  const collarZ = clamp(s.collarAt, 0.05, 0.95) * length;
  const collarR = clamp(s.collarRadius, rodR, baseR * 1.2);
  const collarH = Math.max(s.collarHeight, 0.01) * length * 0.5;
  const collarC = Math.min(s.collarChamfer, collarH * 0.45, (collarR - rodR) * 0.9 + 1e-4);
  add(rodR, Math.max(collarZ - collarH * 0.5 - collarC, baseH + baseC));
  add(collarR - collarC, collarZ - collarH * 0.5, 1);
  add(collarR, collarZ - collarH * 0.5 + collarC);
  add(collarR, collarZ + collarH * 0.5 - collarC);
  add(collarR - collarC, collarZ + collarH * 0.5, 1);
  add(rodR, collarZ + collarH * 0.5 + collarC);
  const headZ = clamp(s.headAt, 0.2, 0.98) * length;
  const headR = Math.max(s.headRadius, collarR);
  const headC = Math.min(s.headChamfer, headR * 0.4, (length - headZ) * 0.4);
  add(rodR, Math.max(headZ - headC, collarZ + collarH * 0.5 + collarC * 1.5));
  add(headR - headC, headZ, 1);
  add(headR, headZ + headC);
  const rings = Math.max(0, Math.round(s.rings));
  const crown = length;
  const ringSpan = crown - headC - (headZ + headC);
  if (rings > 0 && ringSpan > 0) {
    const depth = Math.min(s.ringDepth, headR * 0.5);
    const height = Math.min(s.ringHeight * length * 0.4, ringSpan / (rings * 2.4));
    for (let i = 0; i < rings; i++) {
      const z = headZ + headC + (ringSpan * (i + 0.7)) / (rings + 0.4);
      add(headR, z - height, 1);
      add(headR - depth, z - height * 0.35);
      add(headR - depth, z + height * 0.35);
      add(headR, z + height, 1);
    }
  }
  add(headR, crown - headC);
  const recess = clamp(s.faceRecess, 0, 0.4);
  add(headR - headC, crown, 1);
  if (recess > 1e-4) {
    add(headR * 0.72, crown, 1);
    add(headR * 0.6, crown - recess * headR * 0.5);
    add(0, crown - recess * headR * 0.55);
  } else {
    add(0, crown);
  }
  for (let i = 1; i < stations.length; i++) {
    if (stations[i].z < stations[i - 1].z) stations[i].z = stations[i - 1].z;
  }
  revolveProfile(surface, {
    stations,
    segments: s.segments,
    capBottom: stations[0].r > 1e-5,
    capTop: stations[stations.length - 1].r > 1e-5
  });
  return finishSurface(surface, { creaseAngle: s.creaseAngle, axis: s.axis });
}
export function createBoltGeometry(shape: any = boltShape()): THREE.BufferGeometry {
  const s = boltShape(shape);
  const surface = new Surface();
  const length = Math.max(s.length, 0.3);
  const headHeight = Math.max(s.headHeight, 0.05);
  const acrossFlats = 0.5;
  const acrossCorners = acrossFlats / Math.cos(Math.PI / 6);
  const hex = [] as any[];
  for (let i = 0; i < 6; i++) {
    const a = (i * TAU) / 6 + Math.PI / 6;
    hex.push(new Vector2(Math.cos(a) * acrossCorners, Math.sin(a) * acrossCorners));
  }
  extrudeContour(surface, {
    outline: hex,
    z0: length - headHeight,
    z1: length,
    chamfer: Math.min(s.headChamfer, headHeight * 0.4, acrossFlats * 0.4)
  });
  const shankR = clamp(s.shankRadius, 0.02, acrossFlats * 0.95);
  const washer = Math.max(s.washer, 0);
  const washerR = Math.max(s.washerRadius * 0.5, shankR);
  const shankTop = length - headHeight;
  const stations = [] as any[];
  const add = (r: any, z: any, hint = 0) => stations.push({ r: Math.max(r, 0), z, hint });
  const taper = clamp(s.tipTaper, 0, 0.5) * length;
  add(0, 0);
  add(shankR * 0.45, 0, 1);
  if (taper > 1e-3) add(shankR, taper);
  else add(shankR, 0);
  const threadFrom = clamp(s.threadFrom, 0, 0.9) * shankTop;
  const threadTo = Math.max(threadFrom, shankTop - washer * 1.2);
  const turns = Math.max(0, Math.round(s.threadTurns));
  const depth = clamp(s.threadDepth, 0, shankR * 0.6);
  const threaded = turns > 0 && depth > 1e-4 && threadTo - threadFrom > 1e-3;
  if (threaded) {
    const steps = Math.max(3, Math.round(s.threadSteps)) * turns;
    for (let i = 0; i <= steps; i++) {
      add(shankR, threadFrom + ((threadTo - threadFrom) * i) / steps);
    }
  } else {
    add(shankR, threadTo);
  }
  if (washer > 1e-4) {
    add(shankR, shankTop - washer);
    add(washerR, shankTop - washer, 1);
    add(washerR, shankTop, 1);
  } else {
    add(shankR, shankTop);
  }
  add(0, shankTop);
  for (let i = 1; i < stations.length; i++) {
    if (stations[i].z < stations[i - 1].z) stations[i].z = stations[i - 1].z;
  }
  const pitch = threaded ? (threadTo - threadFrom) / turns : 1;
  revolveProfile(surface, {
    stations,
    segments: s.shankSegments,
    capBottom: false,
    capTop: false,
    radial: threaded
      ? (z: any, theta: any, r: any): any => {
          if (z < threadFrom - 1e-6 || z > threadTo + 1e-6 || r < shankR - 1e-6) return r;
          const phase = (z - threadFrom) / pitch - theta / TAU;
          const f = phase - Math.floor(phase);
          return r - depth * (1 - Math.abs(f * 2 - 1));
        }
      : null
  });
  return finishSurface(surface, { creaseAngle: s.creaseAngle, axis: s.axis });
}
export function createAnvilGeometry(shape: any = anvilShape()): THREE.BufferGeometry {
  const s = anvilShape(shape);
  const surface = new Surface();
  const height = Math.max(s.height, 0.15);
  const baseH = Math.max(s.baseHeight, 0.02) * height;
  const waistH = Math.max(s.waistHeight, 0.02) * height;
  const faceH = Math.max(s.faceHeight, 0.02) * height;
  const total = baseH + waistH + faceH;
  const k = total > 1e-4 ? height / total : 1;
  const zBase = baseH * k;
  const zWaist = zBase + waistH * k;
  const zTop = zWaist + faceH * k;
  const keys = [
    { z: 0, w: s.baseWidth * 0.5, d: s.baseDepth * 0.5 },
    { z: zBase * 0.55, w: s.baseWidth * 0.5, d: s.baseDepth * 0.5 },
    { z: zBase, w: s.waistWidth * 0.62, d: s.waistDepth * 0.62 },
    { z: zBase + (zWaist - zBase) * 0.45, w: s.waistWidth * 0.5, d: s.waistDepth * 0.5 },
    { z: zWaist, w: s.waistWidth * 0.62, d: s.waistDepth * 0.62 },
    { z: zWaist + (zTop - zWaist) * 0.42, w: s.faceWidth * 0.5, d: s.faceDepth * 0.5 },
    { z: zTop, w: s.faceWidth * 0.5, d: s.faceDepth * 0.5 }
  ];
  const profile = smoothProfile(keys, s.sections, s.fillet, s.filletPasses);
  const sections = profile.map((station: any) => {
    const half = Math.min(station.w, station.d);
    return roundedRect(
      Math.max(station.w, 1e-3),
      Math.max(station.d, 1e-3),
      clamp(s.corner, 0, 0.9) * half,
      s.cornerSteps,
      station.z
    );
  });
  const bodyHints = sections.map((_: any, i: any) => (i === sections.length - 1 ? 1 : i === sections.length - 2 ? 0.45 : 0));
  loftSections(surface, sections, { capFirst: true, capLast: true, hints: bodyHints });
  const reach = Math.max(s.horn, 0) * 1;
  if (reach > 1e-3) {
    const rootX = Math.max(s.faceWidth, 0.05) * 0.5 - 1e-3;
    const rootR = Math.max(clamp(s.hornRadius, 0.05, 1) * s.faceDepth * 0.5, 1e-3);
    const centreZ = zTop - Math.min(rootR, faceH * k * 0.9);
    const steps = Math.max(3, Math.round(s.hornSteps));
    const count = Math.max(3, Math.round(s.hornSections));
    const hornSections = [] as any[];
    for (let i = 0; i <= count; i++) {
      const t = i / count;
      const x = rootX + reach * t;
      const r = Math.max(rootR * (1 - t * t * (3 - 2 * t)) * (1 - t * 0.15) + rootR * 0.06 * (1 - t), 1e-3);
      const droop = s.hornDroop * t * t;
      const ring = [] as any[];
      for (let j = 0; j < steps; j++) {
        const a = (j * TAU) / steps;
        ring.push(new Vector3(x, Math.cos(a) * r, centreZ - droop + Math.sin(a) * r));
      }
      hornSections.push(ring);
    }
    loftSections(surface, hornSections, { capFirst: false, capLast: true });
  }
  return finishSurface(surface, { creaseAngle: s.creaseAngle, axis: s.axis });
}
const GEOMETRY_FACTORIES = [
  createGearGeometry,
  createPistonGeometry,
  createSawbladeGeometry,
  createPlateGeometry,
  createBoltGeometry,
  createAnvilGeometry
];
export function hardSurfaceGeometry(kind: number, shape?: any): THREE.BufferGeometry {
  const factory = GEOMETRY_FACTORIES[kind];
  if (!factory) throw new Error(`HardSurface: unknown shape kind ${kind}`);
  return factory(shape);
}
export class ShapeCache {
  capacity: number;
  /** Whether the last `get` built its geometry anew. */
  changed: boolean;
  private _slots: Map<any, any>;
  constructor(options: any = {}) {
    const { capacity = 8 } = options;
    this.capacity = Math.max(1, Math.round(capacity));
    this._slots = new Map();
    this.changed = false;
  }
  get size() {
    return this._slots.size;
  }
  get(slot: number | string, kind: number, shape: any): THREE.BufferGeometry {
    let entry = this._slots.get(slot);
    if (!entry) {
      if (this._slots.size >= this.capacity) {
        throw new Error(`HardSurface: ShapeCache is full at ${this.capacity} slots — raise capacity`);
      }
      entry = { kind: -1, keys: null, values: null, geometry: null };
      this._slots.set(slot, entry);
    }
    const keys = entry.keys ?? Object.keys(shape);
    let changed = entry.geometry === null || entry.kind !== kind || entry.keys === null;
    if (!changed) {
      for (let i = 0; i < keys.length; i++) {
        if (+shape[keys[i]] !== entry.values[i]) {
          changed = true;
          break;
        }
      }
    }
    this.changed = changed;
    if (!changed) return entry.geometry;
    if (entry.keys === null) {
      entry.keys = keys;
      entry.values = new Float64Array(keys.length);
    }
    for (let i = 0; i < keys.length; i++) entry.values[i] = +shape[keys[i]];
    entry.kind = kind;
    entry.geometry?.dispose();
    entry.geometry = hardSurfaceGeometry(kind, shape);
    return entry.geometry;
  }
  dispose(): any {
    for (const entry of this._slots.values()) entry.geometry?.dispose();
    this._slots.clear();
  }
}
export function gearTrainParams(): any {
  return {
    origin: null,
    direction: null,
    side: null,
    module: 0.16,
    addendum: 1.0,
    teeth: null,
    spin: 1.6,
    time: 0,
    phase: 0,
    bearingSpread: 0.13,
    bearingBias: 0,
    lift: 0.02,
    reverse: false
  };
}
const DEFAULT_TEETH = [10, 14, 18];
export class GearTrain {
  capacity: number;
  private _nodes: { teethRoll: number; bearingRoll: number }[];
  private _count: number;
  private _teeth: Int32Array;
  private _pitch: Float64Array;
  private _tip: Float64Array;
  private _angle: Float64Array;
  private _rate: Float64Array;
  private _u: Float64Array;
  private _v: Float64Array;
  private _bearing: Float64Array;
  private _handed: number;
  private _lift: number;
  constructor(options: any = {}) {
    const { capacity = 12 } = options;
    this.capacity = Math.max(1, Math.round(capacity));
    this._nodes = [] as any[];
    for (let i = 0; i < this.capacity; i++) {
      this._nodes.push({
        teethRoll: 0,
        bearingRoll: 0
      });
    }
    this._count = 0;
    this._teeth = new Int32Array(this.capacity);
    this._pitch = new Float64Array(this.capacity);
    this._tip = new Float64Array(this.capacity);
    this._angle = new Float64Array(this.capacity);
    this._rate = new Float64Array(this.capacity);
    this._u = new Float64Array(this.capacity);
    this._v = new Float64Array(this.capacity);
    this._bearing = new Float64Array(this.capacity);
    this._handed = -1;
    this._lift = 0;
  }
  get count() {
    return this._count;
  }
  plant(count: number, seed = rand() * 100): number {
    this._count = clamp(Math.round(count), 0, this.capacity);
    for (let i = 0; i < this._count; i++) {
      const node = this._nodes[i];
      node.teethRoll = hash11(seed * 7.13 + i * 3.77);
      node.bearingRoll = hash11(seed * 2.91 + i * 9.41) * 2 - 1;
    }
    return this._count;
  }
  clear(): any {
    this._count = 0;
  }
  solve(p: any): void {
    const teethList = Array.isArray(p.teeth) && p.teeth.length ? p.teeth : DEFAULT_TEETH;
    const module = Math.max(p.module ?? 0.16, 1e-4);
    const addendum = p.addendum ?? 1;
    const spread = (p.bearingSpread ?? 0.13) * TAU;
    const bias = (p.bearingBias ?? 0) * TAU;
    const spin = (p.spin ?? 1.6) * (p.reverse ? -1 : 1);
    const time = p.time ?? 0;
    this._lift = p.lift ?? 0;
    const direction = p.direction;
    const side = p.side;
    this._handed =
      direction && side ? Math.sign(direction.z * side.x - direction.x * side.z) || -1 : -1;
    let bearing = 0;
    for (let i = 0; i < this._count; i++) {
      const node = this._nodes[i];
      const pick = clamp(Math.floor(node.teethRoll * teethList.length), 0, teethList.length - 1);
      const teeth = Math.max(4, Math.round(teethList[pick]));
      this._teeth[i] = teeth;
      this._pitch[i] = (module * teeth) / 2;
      this._tip[i] = this._pitch[i] + addendum * module;
      if (i === 0) {
        this._u[0] = 0;
        this._v[0] = 0;
        this._bearing[0] = 0;
        this._angle[0] = (p.phase ?? 0) * TAU + spin * time;
        this._rate[0] = spin;
        continue;
      }
      bearing += bias + node.bearingRoll * spread;
      this._bearing[i] = bearing;
      const distance = this._pitch[i - 1] + this._pitch[i];
      this._u[i] = this._u[i - 1] + Math.cos(bearing) * distance;
      this._v[i] = this._v[i - 1] + Math.sin(bearing) * distance;
      const zPrev = this._teeth[i - 1];
      const ratio = zPrev / teeth;
      this._angle[i] = bearing + Math.PI + ratio * (bearing - this._angle[i - 1]) - Math.PI / teeth;
      this._rate[i] = -ratio * this._rate[i - 1];
    }
  }
  teethOf(i: number): number {
    return this._teeth[i];
  }
  pitchRadiusOf(i: number): number {
    return this._pitch[i];
  }
  tipRadiusOf(i: number): number {
    return this._tip[i];
  }
  scaleOf(i: number, pitchFraction = 0): number {
    if (pitchFraction > 1e-6) return (this._pitch[i] * 2) / pitchFraction;
    return this._tip[i] * 2;
  }
  angleOf(i: number): number {
    return this._angle[i];
  }
  rateOf(i: number): number {
    return this._rate[i];
  }
  yawOf(i: number): number {
    return this._handed * this._angle[i];
  }
  positionOf(i: number, p: any, out: THREE.Vector3): THREE.Vector3 {
    out.set(0, 0, 0);
    if (p.origin) out.copy(p.origin);
    if (p.direction) out.addScaledVector(p.direction, this._u[i]);
    if (p.side) out.addScaledVector(p.side, this._v[i]);
    out.y += this._lift;
    return out;
  }
  contactOf(i: number, p: any, out: THREE.Vector3): THREE.Vector3 {
    if (i <= 0) return this.positionOf(0, p, out);
    const a = this._pitch[i - 1];
    const b = this._pitch[i];
    const t = a + b > 1e-9 ? a / (a + b) : 0.5;
    this.positionOf(i - 1, p, out);
    this.positionOf(i, p, _v3a);
    return out.lerp(_v3a, t);
  }
}
export const BrushMode = Object.freeze({
  LINEAR: 0,
  CIRCUMFERENTIAL: 1,
  RADIAL: 2
});
export const BRUSH_MODE_NAMES = Object.freeze(["LINEAR", "CIRCUMFERENTIAL", "RADIAL"]);
export function hardSurfaceParams(): any {
  return {
    colorMetal: "#9aa1a9",
    colorDeep: "#3d4248",
    colorScale: "#2b2723",
    colorPolish: "#e6edf5",
    colorSpec: "#fff3e2",
    roughness: 0.36,
    metalness: 0.94,
    envIntensity: 1.0,
    brush: BrushMode.CIRCUMFERENTIAL,
    brushAxisX: 0,
    brushAxisY: 1,
    brushAxisZ: 0,
    anisotropy: 0.78,
    specular: 1.5,
    grain: 0.55,
    grainScale: 90,
    grainStretch: 24,
    scale: 0.3,
    scaleScale: 6.5,
    scaleSharp: 0.55,
    pit: 0.35,
    pitScale: 55,
    wear: 0.6,
    wearGrain: 0.4,
    heat: 0,
    heatCold: 300,
    heatHot: 2000,
    heatRef: 1250,
    heatExponent: 4,
    heatGlow: 2.4,
    heatTint: 0.8,
    heatEdge: 0.22,
    glow: 1,
    shaderIntensity: 1,
    noiseFrequency: 1
  };
}
export function blackbodyColor(kelvin: number, out: THREE.Color = _colorScratch): THREE.Color {
  const t = clamp(kelvin, 700, 25000);
  const i1 = 1 / t;
  const i2 = i1 * i1;
  const i3 = i2 * i1;
  let x;
  if (t < 1667) {
    const u = 1000 * i1;
    x = 0.32933 + 0.495206 * u - 0.171736 * u * u;
  } else if (t < 4000) {
    x = -0.2661239e9 * i3 - 0.2343589e6 * i2 + 0.8776956e3 * i1 + 0.17991;
  } else {
    x = -3.0258469e9 * i3 + 2.1070379e6 * i2 + 0.2226347e3 * i1 + 0.24039;
  }
  const x2 = x * x;
  const x3 = x2 * x;
  let y;
  if (t < 2222) y = -1.1063814 * x3 - 1.3481102 * x2 + 2.18555832 * x - 0.20219683;
  else if (t < 4000) y = -0.9549476 * x3 - 1.37418593 * x2 + 2.09137015 * x - 0.16748867;
  else y = 3.081758 * x3 - 5.8733867 * x2 + 3.75112997 * x - 0.37001483;
  y = Math.max(y, 1e-3);
  const bigX = x / y;
  const bigZ = (1 - x - y) / y;
  let r = 3.2404542 * bigX - 1.5371385 - 0.4985314 * bigZ;
  let g = -0.969266 * bigX + 1.8760108 + 0.041556 * bigZ;
  let b = 0.0556434 * bigX - 0.2040259 + 1.0572252 * bigZ;
  r = Math.max(r, 0);
  g = Math.max(g, 0);
  b = Math.max(b, 0);
  const peak = Math.max(r, g, b, 1e-4);
  out.setRGB(r / peak, g / peak, b / peak);
  return out;
}
export function heatToKelvin(heat: number, p?: any): number {
  const cold = p?.heatCold ?? 300;
  const hot = p?.heatHot ?? 2000;
  return cold + (hot - cold) * saturate(heat);
}

/** What makes a hard surface's shape: a spell (`Ability.shape`). */
export interface ShapeHost {
  shape(options: ShapeOptions): Shape;
}

export interface HardSurfaceMaterialOptions {
  /** (The reference registers its shadow pass here; the scene's own lights do that now.) */
  environment?: unknown;
  /** Every triangle lit by its own face instead of the creased normals. */
  flatShading?: boolean;
}

/** The metal's surface (the reference's patched `MeshStandardMaterial`). One can dress any
 * number of `HardMesh`es; `syncHardSurfaceMaterial` gives it a look. */
export class HardSurfaceMaterial {
  roughness = 0.36;
  metalness = 0.94;
  /** (Kept from the reference; the scene's own reflections aren't scaled by it here.) */
  envMapIntensity = 1;
  readonly flatShading: boolean;
  readonly userData: {
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    uniforms: Record<string, { value: any }>;
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    sync: (p?: any) => HardSurfaceMaterial;
    colorCache?: Record<string, string>;
  };
  private readonly shapes: Shape[] = [];

  constructor(options: HardSurfaceMaterialOptions = {}) {
    this.flatShading = options.flatShading === true;
    this.userData = {
      uniforms: {
        uColorMetal: { value: new Color("#9aa1a9") },
        uColorDeep: { value: new Color("#3d4248") },
        uColorScale: { value: new Color("#2b2723") },
        uColorPolish: { value: new Color("#e6edf5") },
        uColorSpec: { value: new Color("#fff3e2") },
        uBrushMode: { value: BrushMode.CIRCUMFERENTIAL },
        uBrushAxis: { value: new Vector3(0, 1, 0) },
        uAniso: { value: 0.78 },
        uSpecular: { value: 1.5 },
        uGrain: { value: 0.55 },
        uGrainScale: { value: 90 },
        uGrainStretch: { value: 24 },
        uScale: { value: 0.3 },
        uScaleScale: { value: 6.5 },
        uScaleSharp: { value: 0.55 },
        uPit: { value: 0.35 },
        uPitScale: { value: 55 },
        uWear: { value: 0.6 },
        uWearGrain: { value: 0.4 },
        uHeat: { value: 0 },
        uHeatCold: { value: 300 },
        uHeatHot: { value: 2000 },
        uHeatRef: { value: 1250 },
        uHeatExponent: { value: 4 },
        uHeatGlow: { value: 2.4 },
        uHeatTint: { value: 0.8 },
        uHeatEdge: { value: 0.22 },
      },
      sync: (p) => syncHardSurfaceMaterial(this, p),
    };
  }

  /** A shape drawn with this surface (solid, lit, single sided). Its geometry's vertices carry:
   * `position` in cast space, `uv.x` the edge wear and `uv.y` the body's own heat, `fx0.xyz` the
   * vertex on the unit body and `fx1.xyz` its world normal. */
  shapeOptions(name: string, geometry: THREE.BufferGeometry): ShapeOptions {
    const uniforms: Record<string, number | THREE.Color | THREE.Vector3> = {};
    for (const [key, uniform] of Object.entries(this.userData.uniforms)) {
      uniforms[key] = typeof uniform.value === "number" ? uniform.value : uniform.value.clone();
    }
    uniforms.uRoughness = this.roughness;
    uniforms.uMetalness = this.metalness;
    uniforms.uFlat = this.flatShading ? 1 : 0;
    return { name, source: hardSurfaceWesl, geometry, blend: "opaque", lit: true, doubleSided: false, uniforms };
  }

  /** Keeps a shape made from `shapeOptions` in step with this material. */
  adopt(shape: Shape): Shape {
    if (!this.shapes.includes(shape)) this.shapes.push(shape);
    this.apply(shape);
    return shape;
  }

  /** Writes the material's numbers to one of its shapes (or to all of them). */
  apply(only?: Shape): void {
    const from = this.userData.uniforms;
    for (const shape of only ? [only] : this.shapes) {
      for (const key in from) {
        const value = from[key].value;
        if (typeof value === "number") shape.u[key].value = value;
        else shape.u[key].value.copy(value);
      }
      shape.u.uRoughness.value = this.roughness;
      shape.u.uMetalness.value = this.metalness;
      shape.u.uFlat.value = this.flatShading ? 1 : 0;
    }
  }

  dispose(): void {
    this.shapes.length = 0;
  }
}

export function createHardSurfaceMaterial(options: HardSurfaceMaterialOptions = {}): HardSurfaceMaterial {
  return new HardSurfaceMaterial(options);
}

// eslint-disable-next-line @typescript-eslint/no-explicit-any
function writeColor(uniform: { value: THREE.Color }, hex: string, cacheKey: string, cache: Record<string, string>): void {
  if (cache[cacheKey] === hex) return;
  cache[cacheKey] = hex;
  uniform.value.copy(getColor(hex));
}

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export function syncHardSurfaceMaterial(material: HardSurfaceMaterial, p: any = {}): HardSurfaceMaterial {
  const u = material.userData.uniforms;
  if (!u) return material;
  const cache = (material.userData.colorCache ??= {});
  const glow = p.glow ?? 1;
  const intensity = p.shaderIntensity ?? 1;
  const frequency = p.noiseFrequency ?? 1;
  writeColor(u.uColorMetal, p.colorMetal ?? "#9aa1a9", "metal", cache);
  writeColor(u.uColorDeep, p.colorDeep ?? "#3d4248", "deep", cache);
  writeColor(u.uColorScale, p.colorScale ?? "#2b2723", "scale", cache);
  writeColor(u.uColorPolish, p.colorPolish ?? "#e6edf5", "polish", cache);
  writeColor(u.uColorSpec, p.colorSpec ?? "#fff3e2", "spec", cache);
  u.uBrushMode.value = p.brush ?? BrushMode.CIRCUMFERENTIAL;
  u.uBrushAxis.value.set(p.brushAxisX ?? 0, p.brushAxisY ?? 1, p.brushAxisZ ?? 0);
  u.uAniso.value = saturate(p.anisotropy ?? 0.78);
  u.uSpecular.value = (p.specular ?? 1.5) * intensity;
  u.uGrain.value = (p.grain ?? 0.55) * intensity;
  u.uGrainScale.value = (p.grainScale ?? 90) * frequency;
  u.uGrainStretch.value = Math.max(p.grainStretch ?? 24, 1);
  u.uScale.value = saturate(p.scale ?? 0.3);
  u.uScaleScale.value = (p.scaleScale ?? 6.5) * frequency;
  u.uScaleSharp.value = saturate(p.scaleSharp ?? 0.55);
  u.uPit.value = saturate(p.pit ?? 0.35);
  u.uPitScale.value = (p.pitScale ?? 55) * frequency;
  u.uWear.value = saturate(p.wear ?? 0.6);
  u.uWearGrain.value = saturate(p.wearGrain ?? 0.4);
  u.uHeat.value = saturate(p.heat ?? 0);
  u.uHeatCold.value = Math.max(p.heatCold ?? 300, 1);
  u.uHeatHot.value = Math.max(p.heatHot ?? 2000, u.uHeatCold.value + 1);
  u.uHeatRef.value = Math.max(p.heatRef ?? 1250, 1);
  u.uHeatExponent.value = Math.max(p.heatExponent ?? 4, 0.1);
  u.uHeatGlow.value = (p.heatGlow ?? 2.4) * glow;
  u.uHeatTint.value = saturate(p.heatTint ?? 0.8);
  u.uHeatEdge.value = saturate(p.heatEdge ?? 0.22);
  material.roughness = clamp(p.roughness ?? 0.36, 0.02, 1);
  material.metalness = saturate(p.metalness ?? 0.94);
  material.envMapIntensity = p.envIntensity ?? 1;
  material.apply();
  return material;
}

const _m4 = new THREE.Matrix4();
const _m3 = new THREE.Matrix3();
const _n = new Vector3();
const _p = new Vector3();
let _meshes = 0;

/** One geometry drawn at up to `capacity` places with a hard-surface material (the reference's
 * `Mesh`, or its `InstancedMesh` with a per-instance `aHeat`). Set the geometry, `count`, each
 * body's matrix and heat, then `update()` once a frame (where the reference sets
 * `instanceMatrix.needsUpdate`). Made without a capacity it is one body, placed with
 * `position`, `rotation` and `scale` like a `Mesh`. */
export class HardMesh {
  readonly shape: Shape;
  readonly material: HardSurfaceMaterial;
  readonly capacity: number;
  /** How many of its places are drawn. */
  count: number;
  visible = true;
  /** One body's place (used when it was made without a capacity). */
  readonly position: THREE.Vector3;
  readonly rotation: THREE.Euler;
  readonly quaternion: THREE.Quaternion;
  readonly scale: THREE.Vector3;
  private readonly single: boolean;
  private readonly body = new THREE.Object3D();
  private unit: THREE.BufferGeometry;
  private built: THREE.BufferGeometry | null = null;
  private readonly matrices: Float32Array;
  private readonly heat: Float32Array;
  private positions!: THREE.BufferAttribute;
  private normals!: THREE.BufferAttribute;
  private uvs!: THREE.BufferAttribute;
  private fx1!: THREE.BufferAttribute;
  private dirty = true;
  private drawn = -1;

  constructor(host: ShapeHost, geometry: THREE.BufferGeometry, material: HardSurfaceMaterial, capacity?: number) {
    this.single = capacity === undefined;
    this.capacity = Math.max(1, Math.round(capacity ?? 1));
    this.count = this.capacity;
    this.material = material;
    this.unit = geometry;
    this.matrices = new Float32Array(this.capacity * 16);
    for (let i = 0; i < this.capacity; i++) _m4.identity().toArray(this.matrices, i * 16);
    this.heat = new Float32Array(this.capacity);
    this.position = this.body.position;
    this.rotation = this.body.rotation;
    this.quaternion = this.body.quaternion;
    this.scale = this.body.scale;
    this.shape = host.shape(material.shapeOptions(`HardSurface:${_meshes++}`, this.allocate()));
    this.shape.mesh.frustumCulled = false;
    material.adopt(this.shape);
  }

  get mesh(): THREE.Mesh {
    return this.shape.mesh;
  }

  /** The unit body every place draws. */
  get geometry(): THREE.BufferGeometry {
    return this.unit;
  }

  set geometry(geometry: THREE.BufferGeometry) {
    if (geometry === this.unit) return;
    this.unit = geometry;
    const old = this.built;
    this.shape.mesh.geometry = this.allocate();
    old?.dispose();
  }

  get name(): string {
    return this.shape.mesh.name;
  }

  set name(name: string) {
    this.shape.mesh.name = name;
  }

  get castShadow(): boolean {
    return this.shape.mesh.castShadow;
  }

  set castShadow(on: boolean) {
    this.shape.mesh.castShadow = on;
  }

  get receiveShadow(): boolean {
    return this.shape.mesh.receiveShadow;
  }

  set receiveShadow(on: boolean) {
    this.shape.mesh.receiveShadow = on;
  }

  get renderOrder(): number {
    return this.shape.mesh.renderOrder;
  }

  set renderOrder(order: number) {
    this.shape.mesh.renderOrder = order;
  }

  /** Where body `i` is: the unit body's own space to cast space. */
  setMatrixAt(i: number, matrix: THREE.Matrix4): void {
    if (i < 0 || i >= this.capacity) return;
    const e = matrix.elements;
    const at = i * 16;
    for (let k = 0; k < 16; k++) {
      if (this.matrices[at + k] !== Math.fround(e[k])) {
        this.matrices[at + k] = e[k];
        this.dirty = true;
      }
    }
  }

  /** Body `i`'s own heat, added to the material's (the reference's per-instance `aHeat`). */
  setHeatAt(i: number, heat: number): void {
    if (i < 0 || i >= this.capacity) return;
    if (this.heat[i] !== Math.fround(heat)) {
      this.heat[i] = heat;
      this.dirty = true;
    }
  }

  /** Draws what was set. */
  update(): void {
    if (this.single) {
      this.body.updateMatrix();
      this.setMatrixAt(0, this.body.matrix);
    }
    const count = Math.min(Math.max(0, Math.round(this.count)), this.capacity);
    const mesh = this.shape.mesh;
    mesh.visible = this.visible && count > 0;
    if (!mesh.visible) return;
    if (!this.dirty && this.drawn === count) return;
    const source = this.unit.getAttribute("position");
    const sourceNormal = this.unit.getAttribute("normal");
    const vertices = source.count;
    const positions = this.positions.array as Float32Array;
    const normals = this.normals.array as Float32Array;
    const uvs = this.uvs.array as Float32Array;
    const fx1 = this.fx1.array as Float32Array;
    for (let i = 0; i < count; i++) {
      _m4.fromArray(this.matrices, i * 16);
      // Normals turn with the inverse transpose, so a stretched body is still lit right.
      _m3.getNormalMatrix(_m4);
      const heat = this.heat[i];
      for (let v = 0; v < vertices; v++) {
        const at = i * vertices + v;
        _p.fromBufferAttribute(source, v).applyMatrix4(_m4);
        _n.fromBufferAttribute(sourceNormal, v).applyMatrix3(_m3).normalize();
        positions[at * 3] = _p.x;
        positions[at * 3 + 1] = _p.y;
        positions[at * 3 + 2] = _p.z;
        normals[at * 3] = _n.x;
        normals[at * 3 + 1] = _n.y;
        normals[at * 3 + 2] = _n.z;
        fx1[at * 4] = _n.x;
        fx1[at * 4 + 1] = _n.y;
        fx1[at * 4 + 2] = _n.z;
        uvs[at * 2 + 1] = heat;
      }
    }
    this.positions.needsUpdate = true;
    this.normals.needsUpdate = true;
    this.uvs.needsUpdate = true;
    this.fx1.needsUpdate = true;
    this.built!.setDrawRange(0, count * (this.unit.index ? this.unit.index.count : vertices));
    this.dirty = false;
    this.drawn = count;
  }

  dispose(): void {
    this.built?.dispose();
  }

  /** The merged mesh for the unit body at every place: what never changes is filled in here. */
  private allocate(): THREE.BufferGeometry {
    const unit = this.unit;
    const source = unit.getAttribute("position");
    const edge = unit.getAttribute("aEdge");
    const vertices = source.count;
    const total = vertices * this.capacity;
    const merged = new BufferGeometry();
    this.positions = new BufferAttribute(new Float32Array(total * 3), 3);
    this.normals = new BufferAttribute(new Float32Array(total * 3), 3);
    this.uvs = new BufferAttribute(new Float32Array(total * 2), 2);
    this.fx1 = new BufferAttribute(new Float32Array(total * 4), 4);
    const fx0 = new BufferAttribute(new Float32Array(total * 4), 4);
    const local = fx0.array as Float32Array;
    const uvs = this.uvs.array as Float32Array;
    for (let i = 0; i < this.capacity; i++) {
      for (let v = 0; v < vertices; v++) {
        const at = i * vertices + v;
        local[at * 4] = source.getX(v);
        local[at * 4 + 1] = source.getY(v);
        local[at * 4 + 2] = source.getZ(v);
        uvs[at * 2] = edge ? edge.getX(v) : 0;
      }
    }
    for (const attribute of [this.positions, this.normals, this.uvs, this.fx1]) attribute.setUsage(THREE.DynamicDrawUsage);
    merged.setAttribute("position", this.positions);
    merged.setAttribute("normal", this.normals);
    merged.setAttribute("uv", this.uvs);
    merged.setAttribute("fx0", fx0);
    merged.setAttribute("fx1", this.fx1);
    const unitIndex = unit.index;
    const perBody = unitIndex ? unitIndex.count : vertices;
    const index = new Uint32Array(perBody * this.capacity);
    for (let i = 0; i < this.capacity; i++) {
      for (let k = 0; k < perBody; k++) index[i * perBody + k] = (unitIndex ? unitIndex.getX(k) : k) + i * vertices;
    }
    merged.setIndex(new BufferAttribute(index, 1));
    merged.setDrawRange(0, 0);
    this.built = merged;
    this.dirty = true;
    this.drawn = -1;
    return merged;
  }
}

export function grindParams(): any {
  return {
    lift: 0.05,
    bounce: 0.55,
    rise: 0.3,
    speedGain: 0.55,
    speedFloor: 1.2,
    speedCeiling: 26,
    fan: 0.6,
    swing: 0.22,
    graze: 0.04,
    jets: 5,
    spread: 0.1,
    speedVariance: 0.5,
    drift: 0.12
  };
}
export class GrindContact {
  origin: THREE.Vector3;
  direction: THREE.Vector3;
  normal: THREE.Vector3;
  binormal: THREE.Vector3;
  rimSpeed: number;
  speed: number;
  jets: number;
  private _inherit: THREE.Vector3;
  private _jet: THREE.Vector3;
  private _spread: number;
  private _variance: number;
  private _fan: number;
  private _swing: number;
  private _graze: number;
  constructor() {
    this.origin = new Vector3();
    this.direction = new Vector3();
    this.normal = new Vector3(0, 1, 0);
    this.binormal = new Vector3(1, 0, 0);
    this.rimSpeed = 0;
    this.speed = 0;
    this.jets = 1;
    this._inherit = new Vector3();
    this._jet = new Vector3();
    this._spread = 0.1;
    this._variance = 0.5;
    this._fan = 0.6;
    this._swing = 0.22;
    this._graze = 0.04;
  }
  static rimVelocity(out: THREE.Vector3, axis: THREE.Vector3, rate: number, point: THREE.Vector3, centre: THREE.Vector3): THREE.Vector3 {
    _v3a.copy(axis).normalize().multiplyScalar(rate);
    _v3b.copy(point).sub(centre);
    return out.copy(_v3a).cross(_v3b);
  }
  solve(contact: THREE.Vector3, normal: THREE.Vector3, rimVel: THREE.Vector3, p: any = {}): this {
    const lift = p.lift ?? 0.05;
    const bounce = saturate(p.bounce ?? 0.55);
    const rise = saturate(p.rise ?? 0.3);
    this.normal.copy(normal);
    if (this.normal.lengthSq() < 1e-8) this.normal.set(0, 1, 0);
    this.normal.normalize();
    this.rimSpeed = rimVel.length();
    this.origin.copy(contact).addScaledVector(this.normal, lift);
    _v3c.copy(rimVel);
    const into = _v3c.dot(this.normal);
    if (into < 0) _v3c.addScaledVector(this.normal, -(1 + bounce) * into);
    if (_v3c.lengthSq() < 1e-10) _v3c.copy(this.normal);
    _v3c.normalize();
    _v3c.addScaledVector(this.normal, rise).normalize();
    this.direction.copy(_v3c);
    _v3d.copy(this.normal).cross(this.direction);
    if (_v3d.lengthSq() < 1e-10) {
      _v3d.set(this.normal.y, this.normal.z, this.normal.x).cross(this.normal);
    }
    this.binormal.copy(_v3d).normalize();
    const gain = p.speedGain ?? 0.55;
    const floor = p.speedFloor ?? 1.2;
    const ceiling = p.speedCeiling ?? 26;
    this.speed = clamp(this.rimSpeed * gain, floor, Math.max(ceiling, floor));
    this._inherit.copy(rimVel).multiplyScalar(p.drift ?? 0.12);
    this.jets = Math.max(1, Math.round(p.jets ?? 5));
    this._fan = p.fan ?? 0.6;
    this._swing = p.swing ?? 0.22;
    this._graze = Math.max(p.graze ?? 0.04, 0);
    this._spread = p.spread ?? 0.1;
    this._variance = p.speedVariance ?? 0.5;
    return this;
  }
  jet(index: number, emit: Emit): Emit {
    const t = this.jets > 1 ? index / (this.jets - 1) - 0.5 : 0;
    const angle = t * this._fan;
    const swing = (hash11(index * 12.9898 + 4.1) * 2 - 1) * this._swing;
    this._jet.copy(this.direction).applyAxisAngle(this.binormal, angle);
    this._jet.applyAxisAngle(this.normal, swing).normalize();
    const under = this._graze - this._jet.dot(this.normal);
    if (under > 0) this._jet.addScaledVector(this.normal, under).normalize();
    emit.position = this.origin;
    emit.direction = this._jet;
    emit.speed = this.speed;
    emit.spread = this._spread;
    emit.speedVariance = this._variance;
    emit.inherit = this._inherit;
    return emit;
  }
}

