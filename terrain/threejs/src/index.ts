// The terrain pack for three.js games: its demo landscape, ready to look at, and its models with
// the pack's cliff texture. z3d copies this folder into a game as src/packs/terrain/, and the
// pack's textures, models, brushes and demo terrain into public/packs/terrain/ (the same files
// the Z3D demo reads: assets/packs/terrain/ there).
//
//   import { loadTerrainDemo } from "../packs/terrain";
//   const demo = await loadTerrainDemo(game);       // the landscape, sun, sky, tunnel and rocks
//
// The demo is the Z3D demo scene (assets/packs/terrain/demo.bsn in a Z3D game) placed the same
// way: the terrain packs/terrain/demo, the tunnel in the cave's two mouths, rocks framing them.

import * as THREE from "three/webgpu";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { component, setMaps, setSky, type Game } from "../../z3d";
import { Terrain, type TerrainOptions } from "../../z3d/terrain";

/** The pack's folder in public/. */
export const PACK = "packs/terrain";

/** The pack's models (public/packs/terrain/models/<name>.glb). */
export type PackModel = "RockA" | "RockB" | "RockC" | "Tunnel" | PackStone;
/** The scanned stones (Poly Haven, CC0), with their own textures: StoneA-D 1.2-2.2 m across, Pebble 0.3 m. */
export type PackStone = "StoneA" | "StoneB" | "StoneC" | "StoneD" | "Pebble";
const STONES: readonly string[] = ["StoneA", "StoneB", "StoneC", "StoneD", "Pebble"];

interface Rock {
  model: PackModel;
  at: [number, number, number];
  axis: [number, number, number];
  angle: number;
  scale: number;
}
interface Mouth {
  name: string;
  at: [number, number, number];
  rocks: Rock[];
}

// The demo scene's placements (demo.bsn): the tunnel, then the rocks round each mouth.
const TUNNEL = { at: [18.71, 19.9, -2.9] as const, turn: 0.0644, scale: 0.3 };
const MOUTHS: Mouth[] = [
  { name: "WestMouth", at: [-51.6, 17, -12], rocks: [
    { model: "RockC", at: [0.5, 10, 1.5], axis: [0.142, 0.284, 0.948], angle: 1.5, scale: 0.85 },
    { model: "RockA", at: [-7.8, 2.5, 0.5], axis: [0.365, 0.913, 0.183], angle: 0.9, scale: 0.85 },
    { model: "RockB", at: [7.6, 2.8, 0.8], axis: [-0.268, 0.894, 0.358], angle: 2.2, scale: 0.7 },
    { model: "RockA", at: [5.5, 7.5, 2], axis: [0.941, 0.188, 0.282], angle: 1.2, scale: 0.6 },
    { model: "RockB", at: [-6, 7, 2], axis: [0.176, 0.44, 0.88], angle: 2.6, scale: 0.55 },
    { model: "RockB", at: [2, 12.5, 4], axis: [0.074, 0.741, 0.667], angle: 1.4, scale: 0.7 },
  ] },
  { name: "EastMouth", at: [91.6, 17, -12], rocks: [
    { model: "RockC", at: [-0.5, 10, 1.5], axis: [-0.183, 0.365, 0.913], angle: 1.65, scale: 0.85 },
    { model: "RockB", at: [-7.6, 2.8, 0.8], axis: [0.282, 0.941, -0.188], angle: 1.1, scale: 0.75 },
    { model: "RockA", at: [7.8, 2.5, 0.5], axis: [-0.37, 0.925, 0.092], angle: 2.4, scale: 0.85 },
    { model: "RockB", at: [-5.5, 7.5, 2], axis: [0.941, 0.282, -0.188], angle: 0.8, scale: 0.55 },
    { model: "RockA", at: [6, 7, 2], axis: [0.268, -0.358, 0.894], angle: 1.9, scale: 0.6 },
    { model: "RockB", at: [1, 13.5, 4.5], axis: [-0.162, 0.808, 0.566], angle: 2.3, scale: 0.6 },
  ] },
];
// The sun's direction (as the Z3D scene's light looks), the sky, the haze and the camera.
const SUN = new THREE.Vector3(0.55, -0.55, 0.6).normalize();
const SKY = new THREE.Color().setRGB(0.5, 0.64, 0.86, THREE.SRGBColorSpace);
const SKY_INTENSITY = 1.2;
const FOG = { color: new THREE.Color().setRGB(0.62, 0.72, 0.85, THREE.SRGBColorSpace), near: 350, far: 2200 };
const CAMERA = { from: new THREE.Vector3(0, 52, -140), at: new THREE.Vector3(20, 22, 0) };

const loader = new GLTFLoader();
const models = new Map<PackModel, Promise<{ geometry: THREE.BufferGeometry; material: THREE.Material }>>();
let rockMaterial: THREE.MeshStandardNodeMaterial | null = null;

/**
 * The pack's cliff texture on a rock material (shared by every model `loadPackModel` makes): its
 * colour, its normal map, and its roughness from the normal map's alpha (Terrain3D's packing).
 */
export function packRockMaterial(): THREE.MeshStandardNodeMaterial {
  if (!rockMaterial) {
    rockMaterial = new THREE.MeshStandardNodeMaterial({ color: new THREE.Color().setRGB(0.8, 0.78, 0.75, THREE.SRGBColorSpace), roughness: 1 });
    setMaps(rockMaterial, {
      map: `${PACK}/textures/rock023_alb_ht.png`,
      normalMap: `${PACK}/textures/rock023_nrm_rgh.png`,
      roughnessMap: `${PACK}/textures/rock023_nrm_rgh.png#roughness=a`,
    });
  }
  return rockMaterial;
}

let tunnel: THREE.MeshStandardNodeMaterial | null = null;

// The tunnel keeps the colour alone: its UVs stretch the texture along the passage, and a normal
// map turns that stretch into streaks.
function tunnelMaterial(): THREE.MeshStandardNodeMaterial {
  if (!tunnel) {
    tunnel = new THREE.MeshStandardNodeMaterial({ color: new THREE.Color().setRGB(0.8, 0.78, 0.75, THREE.SRGBColorSpace), roughness: 0.9 });
    setMaps(tunnel, { map: `${PACK}/textures/rock023_alb_ht.png` });
  }
  return tunnel;
}

/**
 * One of the pack's models as a mesh, named after it. RockA-C and the tunnel get the pack's cliff
 * texture (the tunnel is 520 × 30 × 250 m as modelled; the demo scales it to 0.3); the stones keep
 * their own scanned textures.
 */
export async function loadPackModel(name: PackModel): Promise<THREE.Mesh> {
  let model = models.get(name);
  if (!model) {
    model = loader.loadAsync(`${PACK}/models/${name}.glb`).then((gltf) => {
      let found: THREE.Mesh | null = null;
      gltf.scene.traverse((o) => {
        if (!found && (o as THREE.Mesh).isMesh) found = o as THREE.Mesh;
      });
      if (!found) throw new Error(`${PACK}/models/${name}.glb has no mesh`);
      const mesh: THREE.Mesh = found;
      // Stones keep the file's scale (the node's), baked into the geometry.
      const geometry = mesh.geometry.clone().applyMatrix4(new THREE.Matrix4().makeScale(mesh.scale.x, mesh.scale.y, mesh.scale.z));
      const own = Array.isArray(mesh.material) ? mesh.material[0] : mesh.material;
      const material = STONES.includes(name) ? own : name === "Tunnel" ? tunnelMaterial() : packRockMaterial();
      return { geometry, material };
    });
    models.set(name, model);
  }
  const { geometry, material } = await model;
  const mesh = new THREE.Mesh(geometry, material);
  mesh.name = name;
  mesh.castShadow = true;
  mesh.receiveShadow = true;
  return mesh;
}

export interface TerrainDemoOptions extends TerrainOptions {
  /** Put the camera at the demo's viewpoint over the valley (default true). */
  camera?: boolean;
  /** Add the demo's sun, sky colour and haze (default true). */
  lights?: boolean;
}

/** What `loadTerrainDemo` made. */
export interface TerrainDemo {
  terrain: Terrain;
  /** `TerrainDemo`: the tunnel and the cave mouths' rocks. */
  props: THREE.Group;
  tunnel: THREE.Mesh;
  sun: THREE.DirectionalLight | null;
}

/**
 * Loads the pack's demo landscape (public/packs/terrain/demo/) into the scene, with the tunnel in
 * the cave's mouths and the rocks round them, and (unless told not to) the demo's sun, sky, haze
 * and camera.
 */
export async function loadTerrainDemo(game: Game, options: TerrainDemoOptions = {}): Promise<TerrainDemo> {
  const { camera = true, lights = true, ...terrainOptions } = options;
  const parent = terrainOptions.parent ?? game.scene;
  let sun: THREE.DirectionalLight | null = null;
  if (lights) {
    game.scene.fog = new THREE.Fog(FOG.color.clone(), FOG.near, FOG.far);
    sun = new THREE.DirectionalLight(0xffffff, 2.6);
    sun.name = "Sun";
    sun.position.copy(SUN).multiplyScalar(-400);
    sun.castShadow = true;
    sun.shadow.mapSize.set(4096, 4096);
    const s = sun.shadow.camera;
    s.left = s.bottom = -300;
    s.right = s.top = 300;
    s.near = 1;
    s.far = 1000;
    sun.shadow.bias = -0.0005;
    sun.shadow.normalBias = 0.5;
    parent.add(sun, sun.target);
    // The sky lights the land from all round (as the Z3D scene's SkyLight does) and is the background.
    setSky(game.scene, { sky: SKY.clone(), horizon: FOG.color.clone(), ground: new THREE.Color(0x4a4636), intensity: SKY_INTENSITY });
  }
  if (camera) {
    game.camera.fov = 45;
    game.camera.far = 3000;
    game.camera.position.copy(CAMERA.from);
    game.camera.lookAt(CAMERA.at);
    game.camera.updateProjectionMatrix();
  }
  const [terrain, tunnel] = await Promise.all([Terrain.load(game, `${PACK}/demo`, terrainOptions), loadPackModel("Tunnel")]);

  const props = new THREE.Group();
  props.name = "TerrainDemo";
  tunnel.position.set(...TUNNEL.at);
  tunnel.rotation.y = TUNNEL.turn;
  tunnel.scale.setScalar(TUNNEL.scale);
  props.add(tunnel);
  for (const mouth of MOUTHS) {
    const group = new THREE.Group();
    group.name = mouth.name;
    group.position.set(...mouth.at);
    for (const rock of mouth.rocks) {
      const mesh = await loadPackModel(rock.model);
      mesh.position.set(...rock.at);
      mesh.quaternion.setFromAxisAngle(new THREE.Vector3(...rock.axis).normalize(), rock.angle);
      mesh.scale.setScalar(rock.scale);
      group.add(mesh);
    }
    props.add(group);
  }
  parent.add(props);
  component(props, "TerrainDemo", { source: `${PACK}/demo`, mouths: MOUTHS.map((m) => m.name) });
  return { terrain, props, tunnel, sun };
}
