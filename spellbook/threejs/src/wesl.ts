// Drawing with the engine's own shaders. A spellbook shader is one WGSL file (`.wesl`) that the
// Z3D engine and three.js both run: here it's wrapped for three.js's WebGPU renderer. Its
// `u_name()` numbers come from uniforms made here, its `@vertex` entry point places the mesh
// (three's own vertex stage otherwise), and its `@fragment` entry point gives the colour, or a
// lit surface (`shade`) that three's standard material then lights.
//
//   const shape = makeShape(fx, { name: "Feathers", source: featherWesl, geometry, blend: "blend",
//     lit: true, uniforms: { uAge: 0, uOrigin: new THREE.Vector3(), uWind: new THREE.Vector2() } });
//   shape.u.uAge.value = 1.5;           // u_age() in the shader
//   scene.add(shape.mesh);
//
// WebGPU only: under the renderer's WebGL2 fallback these shaders can't run.

import * as THREE from "three/webgpu";
import {
  attribute, cameraFar, cameraNear, cameraPosition, cameraProjectionMatrix, cameraViewMatrix, Fn, normalWorld, normalWorldGeometry, perspectiveDepthToViewZ, positionWorld, screenCoordinate, screenSize, screenUV,
  transformNormalToView, uniform, uniformArray, uv, varying, vec3, vec4, viewportDepthTexture, viewportSharedTexture, wgsl, wgslFn,
} from "three/tsl";
import commonWesl from "./shaders/common.wesl?raw";
import noiseWesl from "./shaders/noise.wesl?raw";

// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Node = any;
// A WGSL function called with its arguments by name (three's types don't cover this).
const call = (fn: Node, args: Record<string, Node>): Node => fn(args);

/** The native engine's brightness for a unit of the reference's colour (`GLOW_GAIN` in
 * shaders/common.wesl). three.js draws those units as they are, so its gain starts at one over it. */
export const GLOW_GAIN = Number(/const GLOW_GAIN: f32 = ([0-9.]+);/.exec(commonWesl)?.[1] ?? 1);

/** "refract": premultiplied, for shaders that read the scene behind them (`scene_color`). */
export type FxBlend = "add" | "premultiplied" | "blend" | "opaque" | "refract";
export type UniformValue = number | THREE.Vector2 | THREE.Vector3 | THREE.Vector4 | THREE.Color | THREE.Vector4[];

/** What every shape's shader shares: the clock, the brightness and the sun. */
export class FxShared {
  /** Seconds on the game's clock (wrapping at an hour): the shaders' `time()`. */
  readonly time = uniform(0);
  /** How bright a unit of a glowing effect is. */
  readonly gain = uniform(1 / GLOW_GAIN);
  /** Towards the sun, its colour times its strength, and the ambient light. */
  readonly sunDir = uniform(new THREE.Vector3(0.45, 0.78, 0.44).normalize());
  readonly sunColor = uniform(new THREE.Vector3(0.6, 0.6, 0.6));
  readonly ambient = uniform(new THREE.Vector3(0.05, 0.06, 0.08));
}

export interface ShapeOptions {
  name: string;
  /** The shader's WGSL (the `.wesl` file's text). */
  source: string;
  geometry: THREE.BufferGeometry;
  blend: FxBlend;
  /** The shader's numbers: `uAge` (or `age`) is `u_age()` in the shader. */
  uniforms?: Record<string, UniformValue>;
  /** Its fragment shader ends in `shade(...)`: lit by the scene's lights. */
  lit?: boolean;
  /** Its shader reads the scene's depth (`soft`). */
  readsDepth?: boolean;
  /** Its fragment shader reads the scene's depth away from its own pixel: `scene_view_z(frag)`
   * with a made-up `frag` (pixels) reads there. Without it, `scene_view_z` reads the fragment's
   * own pixel whatever it is given. */
  depthLookups?: boolean;
  doubleSided?: boolean;
  depthTest?: boolean;
  depthWrite?: boolean;
  /** Text swapped in the source before it's used (a system's options). */
  replace?: [string, string][];
  /** Other shader files this one imports from (after the pack's noise and common, which every
   * shape gets): their text, in order. */
  includes?: string[];
}

export interface Shape {
  mesh: THREE.Mesh;
  material: THREE.Material;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  u: Record<string, { value: any }>;
  /** 0..1: the shader's `fx.globals.z`. */
  opacity: { value: number };
  /** The height of the floor the shape stands on (`floor_height()`). */
  floor: { value: number };
  /** Its shader places the vertices itself (it has a `@vertex` entry point). */
  ownVertex: boolean;
}

/** `uAge` → `age`, `uColor0` → `color0`, `uTurbFrequency` → `turb_frequency`. */
export function uniformName(key: string): string {
  const bare = /^u[A-Z0-9]/.test(key) ? key[1].toLowerCase() + key.slice(2) : key;
  return bare.replace(/[A-Z]/g, (c) => `_${c.toLowerCase()}`);
}

const TSL_TYPES: Record<string, string> = { f32: "float", "vec2<f32>": "vec2", "vec3<f32>": "vec3", "vec4<f32>": "vec4", u32: "uint", i32: "int" };

interface Field {
  name: string;
  type: string;
  location: number | null;
  builtin: string | null;
  flat: boolean;
}

function parseStruct(source: string, name: string): Field[] {
  const match = new RegExp(`struct\\s+${name}\\s*\\{([^}]*)\\}`).exec(source);
  if (!match) throw new Error(`The shader has no struct ${name}.`);
  const fields: Field[] = [];
  const body = match[1].replace(/\/\/[^\n]*/g, "");
  const field = /((?:@\w+(?:\([^)]*\))?\s*)*)(\w+)\s*:\s*([\w<>]+)/g;
  for (let m = field.exec(body); m; m = field.exec(body)) {
    const location = /@location\((\d+)\)/.exec(m[1]);
    const builtin = /@builtin\((\w+)\)/.exec(m[1]);
    fields.push({ name: m[2], type: m[3], location: location ? Number(location[1]) : null, builtin: builtin ? builtin[1] : null, flat: /@interpolate\(flat\)/.test(m[1]) });
  }
  return fields;
}

/** Removes the function that starts at `at` (through its closing brace). */
function cutFunction(source: string, at: number): string {
  const open = source.indexOf("{", at);
  let depth = 0;
  for (let i = open; i < source.length; i++) {
    if (source[i] === "{") depth++;
    else if (source[i] === "}" && --depth === 0) return source.slice(0, at) + source.slice(i + 1);
  }
  return source;
}

/** A shader file as plain WGSL: no imports, no stage attributes. */
function plain(source: string): string {
  return source
    .replace(/^\s*import\s[^;]*;/gm, "")
    .replace(/@location\(\d+\)\s*/g, "")
    .replace(/@builtin\(\w+\)\s*/g, "")
    .replace(/@interpolate\(\w+\)\s*/g, "");
}

// What the engine gives its shaders (`z3d_engine::vfx::{fx, scene, lit}` and Bevy's view), for
// three.js: filled in from this frame's nodes before a shader's own code runs.
const PRELUDE = /* wgsl */ `
struct SbView {
  world_position: vec3<f32>,
  clip_from_world: mat4x4<f32>,
  view_from_world: mat4x4<f32>,
  clip_from_view: mat4x4<f32>,
  viewport: vec4<f32>,
  exposure: f32,
}
struct SbFx {
  globals: vec4<f32>,
  sun_dir: vec4<f32>,
  sun_color: vec4<f32>,
  ambient: vec4<f32>,
}
var<private> view: SbView;
var<private> fx: SbFx;
var<private> sb_scene_z: f32;

fn time() -> f32 { return fx.globals.x; }
fn floor_height() -> f32 { return fx.globals.w; }
fn emit(c: vec3<f32>) -> vec3<f32> { return c * fx.globals.y; }
fn view_z(p: vec3<f32>) -> f32 { return -(view.view_from_world * vec4<f32>(p, 1.0)).z; }
fn screen_uv(frag: vec4<f32>) -> vec2<f32> { return frag.xy / view.viewport.zw; }
fn scene_view_z(frag: vec4<f32>) -> f32 { return sb_scene_z; }
fn soft_fade(frag: vec4<f32>, z: f32, dist: f32) -> f32 { return clamp((sb_scene_z - z) / dist, 0.0, 1.0); }
fn env_reflect(r: vec3<f32>, roughness: f32) -> vec3<f32> {
  let up = clamp(r.y * 0.5 + 0.5, 0.0, 1.0);
  let sky = fx.ambient.rgb * mix(0.35, 1.6, up);
  let sharp = pow(max(1.0 - roughness, 0.0), 2.0);
  let lobe = pow(max(dot(r, fx.sun_dir.xyz), 0.0), mix(8.0, 900.0, sharp));
  return sky + fx.sun_color.rgb * lobe * mix(0.5, 30.0, sharp);
}

struct Surface {
  color: vec3<f32>,
  alpha: f32,
  normal: vec3<f32>,
  roughness: f32,
  metallic: f32,
  reflectance: f32,
  emissive: vec3<f32>,
  occlusion: f32,
}
var<private> sb_surface: Surface;
fn surface_new() -> Surface {
  var s: Surface;
  s.color = vec3<f32>(0.8);
  s.alpha = 1.0;
  s.normal = vec3<f32>(0.0, 1.0, 0.0);
  s.roughness = 0.5;
  s.metallic = 0.0;
  s.reflectance = 0.5;
  s.emissive = vec3<f32>(0.0);
  s.occlusion = 1.0;
  return s;
}
// three's standard material does the lighting, from what's kept here.
fn shade(s: Surface, world: vec3<f32>, frag: vec4<f32>) -> vec4<f32> {
  sb_surface = s;
  sb_surface.emissive = s.emissive * fx.globals.y;
  return vec4<f32>(s.color, s.alpha * fx.globals.z);
}

// What a shape drawn with the mesh's own vertices gets (Bevy's VertexOutput).
struct VertexOutput {
  position: vec4<f32>,
  world_position: vec4<f32>,
  world_normal: vec3<f32>,
  uv: vec2<f32>,
}
`;

const FRAME = "sb_time: f32, sb_gain: f32, sb_opacity: f32, sb_floor: f32, sb_cam: vec3<f32>, sb_proj: mat4x4<f32>, sb_viewm: mat4x4<f32>, sb_size: vec2<f32>, sb_sun_dir: vec3<f32>, sb_sun_color: vec3<f32>, sb_ambient: vec3<f32>";
const SET_FRAME = `
  fx.globals = vec4<f32>(sb_time, sb_gain, sb_opacity, sb_floor);
  fx.sun_dir = vec4<f32>(sb_sun_dir, 0.0);
  fx.sun_color = vec4<f32>(sb_sun_color, 1.0);
  fx.ambient = vec4<f32>(sb_ambient, 1.0);
  view.world_position = sb_cam;
  view.clip_from_view = sb_proj;
  view.view_from_world = sb_viewm;
  view.clip_from_world = sb_proj * sb_viewm;
  view.viewport = vec4<f32>(0.0, 0.0, sb_size);
  view.exposure = 1.0;`;

const ATTRIBUTES = ["position", "uv", "fx0", "fx1", "fx2", "fx3", "fx4", "fx5"];

/** Reading the scene's colour needs the scene's texture, which WGSL can't keep in a variable:
 * every function that calls `scene_color` (itself or through another) gets the texture as a
 * leading parameter, and every call passes it on. */
function threadSceneColor(source: string): { source: string; threaded: Set<string> } {
  return threadTexture(source, "scene_color", "sb_ct", "texture_2d<f32>", "sb_scene_color");
}

/** The depth texture's WGSL type is only known when the material is built (multisampled under
 * antialiasing), so the threaded source names it `SB_DEPTH_T` until then. */
const DEPTH_T = "SB_DEPTH_T";

/** The same for the depth texture, read through `scene_view_z` (`depthLookups`). */
function threadSceneDepth(source: string): { source: string; threaded: Set<string> } {
  return threadTexture(source, "scene_view_z", "sb_dt", DEPTH_T, "sb_scene_view_z");
}

/** The opaque scene's view depth at any pixel of the frame's depth texture (`depthLookups`). */
function depthLookup(type: string, reversed: boolean): string {
  // (A depth texture loads a number; the colour stand-in of compatibility mode a vector.)
  const load = type.startsWith("texture_depth") ? "" : ".x";
  const z = reversed ? "near * far / (near + (far - near) * d)" : "near * far / (far - (far - near) * d)";
  return `
var<private> sb_depth_range: vec2<f32>;
fn sb_scene_view_z(t: ${type}, frag: vec4<f32>) -> f32 {
    let top = vec2<i32>(textureDimensions(t)) - vec2<i32>(1);
    let d = textureLoad(t, clamp(vec2<i32>(frag.xy), vec2<i32>(0), top), 0)${load};
    let near = sb_depth_range.x;
    let far = sb_depth_range.y;
    return ${z};
}
`;
}

/** The WGSL type three gives the frame's depth texture in this build, as its own builder does. */
// eslint-disable-next-line @typescript-eslint/no-explicit-any
function depthTextureType(builder: any, texture: THREE.Texture): string {
  const backend = builder.renderer.backend;
  const samples = backend.utils?.getTextureSampleData ? backend.utils.getTextureSampleData(texture).primarySamples : 1;
  const multisampled = samples > 1 ? "_multisampled" : "";
  return backend.compatibilityMode ? `texture${multisampled}_2d<f32>` : `texture_depth${multisampled}_2d`;
}

function threadTexture(source: string, fnName: string, param: string, type: string, helper: string): { source: string; threaded: Set<string> } {
  const bodies = new Map<string, string>();
  const def = /\bfn\s+(\w+)\s*\(/g;
  for (let m = def.exec(source); m; m = def.exec(source)) {
    const open = source.indexOf("{", m.index);
    let depth = 0;
    let end = open;
    for (let i = open; i < source.length; i++) {
      if (source[i] === "{") depth++;
      else if (source[i] === "}" && --depth === 0) {
        end = i;
        break;
      }
    }
    bodies.set(m[1], source.slice(open, end + 1));
  }
  const threaded = new Set<string>();
  const calls = new RegExp(`\\b${fnName}\\s*\\(`);
  for (const [name, body] of bodies) if (calls.test(body)) threaded.add(name);
  for (let grew = true; grew; ) {
    grew = false;
    for (const [name, body] of bodies) {
      if (threaded.has(name)) continue;
      for (const other of threaded) {
        if (new RegExp(`\\b${other}\\s*\\(`).test(body)) {
          threaded.add(name);
          grew = true;
          break;
        }
      }
    }
  }
  let out = source;
  for (const name of threaded) {
    out = out.replace(new RegExp(`(\\bfn\\s+)?\\b${name}\\s*\\(`, "g"), (_all, isDef) => (isDef ? `fn ${name}(${param}: ${type}, ` : `${name}(${param}, `));
  }
  out = out.replace(new RegExp(`\\b${fnName}\\s*\\(`, "g"), `${helper}(${param}, `);
  return { source: out, threaded };
}

/** A mesh drawn with a spellbook shader. */
export function makeShape(fx: FxShared, options: ShapeOptions): Shape {
  let source = options.source;
  for (const [from, to] of options.replace ?? []) {
    if (!source.includes(from)) throw new Error(`${options.name}: the shader has no "${from}" to replace.`);
    source = source.replace(from, to);
  }

  // The shape's numbers: a uniform each, a private variable the shader's accessor reads, and a
  // parameter that fills it.
  const u: Shape["u"] = {};
  const declare: string[] = [];
  const params: string[] = [];
  const set: string[] = [];
  const args: Record<string, Node> = {};
  for (const [key, value] of Object.entries(options.uniforms ?? {})) {
    const name = uniformName(key);
    if (Array.isArray(value)) {
      const node = uniformArray(value);
      u[key] = { get value() { return value; }, set value(_v) { throw new Error("Change the array's vectors in place."); } };
      declare.push(`var<private> sbu_${name}: array<vec4<f32>, ${value.length}>;\nfn u_${name}(i: u32) -> vec4<f32> { return sbu_${name}[i]; }`);
      value.forEach((_, i) => {
        params.push(`p_${name}_${i}: vec4<f32>`);
        set.push(`sbu_${name}[${i}] = p_${name}_${i};`);
        args[`p_${name}_${i}`] = node.element(i);
      });
      continue;
    }
    const type = typeof value === "number" ? "f32" : (value as THREE.Vector2).isVector2 ? "vec2<f32>" : (value as THREE.Vector4).isVector4 ? "vec4<f32>" : "vec3<f32>";
    const node = uniform(value as number);
    u[key] = node as { value: unknown };
    declare.push(`var<private> sbu_${name}: ${type};\nfn u_${name}() -> ${type} { return sbu_${name}; }`);
    params.push(`p_${name}: ${type}`);
    set.push(`sbu_${name} = p_${name};`);
    args[`p_${name}`] = node;
  }
  const opacity = uniform(1);
  const floor = uniform(0);
  const frame: Record<string, Node> = {
    sb_time: fx.time, sb_gain: fx.gain, sb_opacity: opacity, sb_floor: floor, sb_cam: cameraPosition, sb_proj: cameraProjectionMatrix, sb_viewm: cameraViewMatrix,
    sb_size: screenSize, sb_sun_dir: fx.sunDir, sb_sun_color: fx.sunColor, sb_ambient: fx.ambient,
  };
  const head = [FRAME, ...params].join(", ");
  const fill = `${SET_FRAME}\n  ${set.join("\n  ")}`;

  const vertexEntry = /@vertex\s+fn\s+(\w+)\s*\(\s*\w+\s*:\s*(\w+)\s*\)\s*->\s*(\w+)/.exec(source);
  const fragmentEntry = /@fragment\s+fn\s+(\w+)\s*\(\s*\w+\s*:\s*(\w+)\s*\)\s*->\s*@location\(0\)\s*vec4<f32>/.exec(source);
  if (!fragmentEntry) throw new Error(`${options.name}: the shader has no @fragment entry point taking one struct and returning @location(0) vec4<f32>.`);
  const shared = `${PRELUDE}\n${plain(noiseWesl)}\n${plain(commonWesl)}\n${declare.join("\n")}\n`;
  const includes = (options.includes ?? []).map(plain).join("\n");
  // (The vertex stage has no scene to read.)
  const base = `${shared}\nfn scene_color(uv: vec2<f32>) -> vec3<f32> { return vec3<f32>(0.0); }\n${includes}\n`;
  const vertexBody = plain(cutFunction(source, fragmentEntry.index).replace(/@vertex\s+fn\s+\w+/, "fn sb_vertex"));
  const fragmentAt = /@fragment\s+fn\s+\w+/.exec(vertexEntry ? cutFunction(source, vertexEntry.index) : source)!;
  const fragmentSource = vertexEntry ? cutFunction(source, vertexEntry.index) : source;
  const fragmentBody = plain(fragmentSource.slice(0, fragmentAt.index) + fragmentSource.slice(fragmentAt.index).replace(/@fragment\s+fn\s+\w+/, "fn sb_fragment").replace(/->\s*@location\(0\)\s*/, "-> "));

  const material: THREE.NodeMaterial = options.lit ? new THREE.MeshStandardNodeMaterial() : new THREE.MeshBasicNodeMaterial();
  const fragmentArgs: Record<string, Node> = { ...frame, ...args };
  const fragmentParams: string[] = [];
  const fragmentFill: string[] = [];
  const inType = fragmentEntry[2];

  if (vertexEntry) {
    // The shader places the vertices: its output's clip position is the vertex's, and the rest
    // of its output reaches the fragment stage as varyings.
    const [, , inStruct, outStruct] = vertexEntry;
    const inputs = parseStruct(source, inStruct);
    const outputs = parseStruct(source, outStruct);
    const clip = outputs.find((f) => f.builtin === "position");
    if (!clip) throw new Error(`${options.name}: ${outStruct} has no @builtin(position).`);
    const module = wgsl(`${base}\n${vertexBody}\nvar<private> sb_out: ${outStruct};\n`);
    const attributeParams = inputs.map((f) => `a_${f.name}: ${f.type}`);
    const vertexArgs: Record<string, Node> = { ...frame, ...args };
    for (const f of inputs) {
      if (f.location === null) throw new Error(`${options.name}: ${inStruct}.${f.name} needs a @location.`);
      vertexArgs[`a_${f.name}`] = attribute(ATTRIBUTES[f.location], TSL_TYPES[f.type]);
    }
    const main = wgslFn(
      `fn sb_vs_main(${[...attributeParams, head].join(", ")}) -> vec4<f32> {${fill}\n  var v: ${inStruct};\n${inputs.map((f) => `  v.${f.name} = a_${f.name};`).join("\n")}\n  sb_out = sb_vertex(v);\n  return sb_out.${clip.name};\n}`,
      [module],
    );
    const position = call(main, vertexArgs).toVar("sbClip");
    material.vertexNode = position;
    for (const f of outputs) {
      if (f === clip) continue;
      const get = wgslFn(`fn sb_get_${f.name}(after: vec4<f32>) -> ${f.type} { return sb_out.${f.name}; }`, [module]);
      const v = varying(call(get, { after: position }), `sbv_${f.name}`);
      if (f.flat) v.setInterpolation("flat");
      fragmentParams.push(`v_${f.name}: ${f.type}`);
      fragmentFill.push(`o.${f.name} = v_${f.name};`);
      fragmentArgs[`v_${f.name}`] = v;
    }
    if (inType !== outStruct) throw new Error(`${options.name}: the @fragment entry point must take ${outStruct}.`);
    fragmentFill.push(`o.${clip.name} = sb_frag;`);
  } else {
    if (inType !== "VertexOutput") throw new Error(`${options.name}: without a @vertex entry point, the @fragment entry point takes VertexOutput.`);
    fragmentParams.push("v_world: vec3<f32>", "v_normal: vec3<f32>", "v_uv: vec2<f32>");
    fragmentFill.push("o.world_position = vec4<f32>(v_world, 1.0);", "o.world_normal = normalize(v_normal);", "o.uv = v_uv;", "o.position = sb_frag;");
    fragmentArgs.v_world = positionWorld;
    // (A lit material's own normal is the shader's, so it gets the mesh's.)
    fragmentArgs.v_normal = options.lit ? normalWorldGeometry : normalWorld;
    fragmentArgs.v_uv = uv();
  }

  // The fragment stage: the shader's colour, or its lit surface.
  const scene = threadSceneColor(`${includes}\n${fragmentBody}`);
  const readsColor = scene.threaded.size > 0;
  const lookups = options.depthLookups ? threadSceneDepth(scene.source) : { source: scene.source, threaded: new Set<string>() };
  const readsDepthAt = lookups.threaded.size > 0;
  if (readsDepthAt && options.lit) throw new Error(`${options.name}: depthLookups isn't available to a lit shape.`);
  const fragmentText = (depthType: string, reversed: boolean) => `${shared}\n${readsDepthAt ? depthLookup(depthType, reversed) : ""}\n// The frame's texture comes without a sampler, so its four nearest texels are blended here.\nfn sb_scene_color(t: texture_2d<f32>, uv: vec2<f32>) -> vec3<f32> {\n    let size = vec2<f32>(textureDimensions(t));\n    let at = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)) * size - vec2<f32>(0.5);\n    let corner = floor(at);\n    let f = at - corner;\n    let top = vec2<i32>(size) - vec2<i32>(1);\n    let a = clamp(vec2<i32>(corner), vec2<i32>(0), top);\n    let b = clamp(vec2<i32>(corner) + vec2<i32>(1), vec2<i32>(0), top);\n    let c00 = textureLoad(t, a, 0).rgb;\n    let c10 = textureLoad(t, vec2<i32>(b.x, a.y), 0).rgb;\n    let c01 = textureLoad(t, vec2<i32>(a.x, b.y), 0).rgb;\n    let c11 = textureLoad(t, b, 0).rgb;\n    return mix(mix(c00, c10, f.x), mix(c01, c11, f.x), f.y);\n}\n${lookups.source.replaceAll(DEPTH_T, depthType)}\n`;
  if (readsColor) {
    const behind = viewportSharedTexture(screenUV);
    fragmentArgs.sb_ct = behind;
  }
  const depthTexture: Node = readsDepthAt ? viewportDepthTexture() : null;
  if (readsDepthAt) {
    fragmentArgs.sb_dt = depthTexture;
    fragmentArgs.sb_near = cameraNear;
    fragmentArgs.sb_far = cameraFar;
  }
  fragmentArgs.sb_frag = vec4(screenCoordinate, 0, 1);
  fragmentArgs.sb_depth = options.readsDepth ? perspectiveDepthToViewZ(viewportDepthTexture(screenUV), cameraNear, cameraFar).negate() : 1e9;
  const mainText = (depthType: string) =>
    `fn sb_fs_main(${["sb_frag: vec4<f32>", "sb_depth: f32", ...(readsColor ? ["sb_ct: texture_2d<f32>"] : []), ...(readsDepthAt ? [`sb_dt: ${depthType}`, "sb_near: f32", "sb_far: f32"] : []), ...fragmentParams, head].join(", ")}) -> vec4<f32> {${fill}\n  sb_scene_z = sb_depth;\n  ${readsDepthAt ? "sb_depth_range = vec2<f32>(sb_near, sb_far);" : ""}\n  var o: ${inType};\n  ${fragmentFill.join("\n  ")}\n  return sb_fragment(${lookups.threaded.has("sb_fragment") ? "sb_dt, " : ""}${scene.threaded.has("sb_fragment") ? "sb_ct, " : ""}o);\n}`;
  let fragmentModule: Node = null;
  let color: Node;
  if (readsDepthAt) {
    // Built when the material is: the depth texture's type and the depth buffer's direction are
    // the renderer's.
    const built = new Map<string, Node>();
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const pick = Fn((_inputs: unknown, builder: any) => {
      const type = depthTextureType(builder, depthTexture.value);
      const reversed = builder.renderer.reversedDepthBuffer === true;
      const key = `${type}/${reversed}`;
      let main = built.get(key);
      if (!main) {
        main = wgslFn(mainText(type), [wgsl(fragmentText(type, reversed))]);
        built.set(key, main);
      }
      return call(main, fragmentArgs);
    });
    color = pick().toVar("sbColor");
  } else {
    fragmentModule = wgsl(fragmentText(DEPTH_T, false));
    color = call(wgslFn(mainText(DEPTH_T), [fragmentModule]), fragmentArgs).toVar("sbColor");
  }
  if (options.lit) {
    const surface = (field: string, type: string) => call(wgslFn(`fn sb_surface_${field}(after: vec4<f32>) -> ${type} { return sb_surface.${field}; }`, [fragmentModule]), { after: color });
    const lit = material as THREE.MeshStandardNodeMaterial;
    lit.colorNode = color;
    lit.roughnessNode = surface("roughness", "f32");
    lit.metalnessNode = surface("metallic", "f32");
    lit.emissiveNode = surface("emissive", "vec3<f32>");
    // The surface's normal is in the world already: a mesh that's turned mustn't turn it again.
    lit.normalNode = vertexEntry ? transformNormalToView(vec3(surface("normal", "vec3<f32>"))) : cameraViewMatrix.transformDirection(vec3(surface("normal", "vec3<f32>")));
  } else {
    material.colorNode = color;
    material.fog = false;
    material.lights = false;
  }

  material.name = options.name;
  material.side = options.doubleSided === false ? THREE.FrontSide : THREE.DoubleSide;
  material.depthTest = options.depthTest ?? true;
  switch (options.blend) {
    case "add":
      // The shader gives light to add (its alpha is unused).
      material.transparent = true;
      material.depthWrite = false;
      material.premultipliedAlpha = false;
      material.blending = THREE.CustomBlending;
      material.blendEquation = THREE.AddEquation;
      material.blendSrc = THREE.OneFactor;
      material.blendDst = THREE.OneFactor;
      material.blendSrcAlpha = THREE.ZeroFactor;
      material.blendDstAlpha = THREE.OneFactor;
      break;
    case "premultiplied":
    case "refract":
      material.transparent = true;
      material.depthWrite = false;
      material.premultipliedAlpha = false;
      material.blending = THREE.CustomBlending;
      material.blendEquation = THREE.AddEquation;
      material.blendSrc = THREE.OneFactor;
      material.blendDst = THREE.OneMinusSrcAlphaFactor;
      material.blendSrcAlpha = THREE.OneFactor;
      material.blendDstAlpha = THREE.OneMinusSrcAlphaFactor;
      break;
    case "blend":
      material.transparent = true;
      material.depthWrite = options.depthWrite ?? false;
      break;
    case "opaque":
      material.depthWrite = options.depthWrite ?? true;
      break;
  }

  const mesh = new THREE.Mesh(options.geometry, material);
  mesh.name = options.name;
  mesh.frustumCulled = false;
  if (vertexEntry) mesh.matrixAutoUpdate = false;
  return { mesh, material, u, opacity: opacity as { value: number }, floor: floor as { value: number }, ownVertex: !!vertexEntry };
}
