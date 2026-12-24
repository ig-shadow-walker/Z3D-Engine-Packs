---
name: z3d-pack-terrain
description: The terrain pack in a three.js game made with z3d - real ground textures for z3d's terrain (grass and cliff rock from ambientCG, packed as Terrain3D packs them), Terrain3D's rock and tunnel models, its 35 brush pictures, and a demo landscape (hills, a cliff band, a cave with the tunnel in it, a path, scattered rocks and grass) loaded with loadTerrainDemo. Use when a terrain needs textures or rocks, or to show or start from a finished terrain.
---

# The terrain pack (three.js)

This game has the terrain pack (z3d.toml's `[packs]`): its code is in `src/packs/terrain/`, its
files in `public/packs/terrain/`. z3d's terrain itself is the z3d-threejs-terrain skill. The
pack's files belong to the pack (`z3d pack update` replaces them): copy a file or folder into the
game's own folders before changing it.

| Path in public/ | What |
|---|---|
| `packs/terrain/textures/rock023_alb_ht.png`, `rock023_nrm_rgh.png` | cliff rock (ambientCG Rock023, CC0) |
| `packs/terrain/textures/ground037_alb_ht.png`, `ground037_nrm_rgh.png` | grass (ambientCG Ground037, CC0) |
| `packs/terrain/textures/grass_ground_*` | dry grass, olive and straw (Poly Haven grass_ground, CC0) |
| `packs/terrain/textures/ground103_*` | dirt, light earth for paths and bare ground (ambientCG Ground103, CC0) |
| `packs/terrain/textures/ground036_*` | mud, grey and wet (ambientCG Ground036, CC0) |
| `packs/terrain/textures/ground080_*` | sand, rippled beach sand (ambientCG Ground080, CC0) |
| `packs/terrain/textures/gravel022_*` | gravel and pebbles (ambientCG Gravel022, CC0) |
| `packs/terrain/textures/ground023_*` | forest floor, leaves and twigs (ambientCG Ground023, CC0) |
| `packs/terrain/textures/snow010a_*` | snow, clean and lumpy (ambientCG Snow010A, CC0) |
| `packs/terrain/textures/rock061_*` | warm brown layered rock (ambientCG Rock061, CC0) |
| `packs/terrain/models/RockA.glb`, `RockB.glb`, `RockC.glb` | rocks, 5-15 m tall as modelled (Terrain3D's demo) |
| `packs/terrain/models/Tunnel.glb` | a curved cave passage, 520 × 30 × 250 m as modelled |
| `packs/terrain/models/StoneA.glb` to `StoneD.glb` | scanned stones 1.2-2.2 m across, own textures (Poly Haven, CC0) |
| `packs/terrain/models/Pebble.glb` | a scanned 30 cm stone, own textures (Poly Haven, CC0) |
| `packs/terrain/brushes/*.png` | Terrain3D's 35 brushes (for Z3D's live sculpting; kept for a game's own tools) |
| `packs/terrain/demo/` | the demo landscape: terrain.toml, recipe.toml and 2 × 2 regions of 256 |

Textures are 1024² and packed the Terrain3D way: albedo with height in alpha (`_alb_ht`), normal
(OpenGL) with roughness in alpha (`_nrm_rgh`). Ten ground types to paint with: grass and dry
grass, dirt, mud, sand, gravel, forest floor, snow, and two rocks (grey Rock023 for cliffs,
warm Rock061). A texture of your own from any PBR set: `z3d terrain pack-texture` (the z3d-terrain skill
has it; every texture in one terrain must be the same size). Scattered gravel: the stones in `[[meshes]]`
(`scene = "packs/terrain/models/Pebble.glb"`, with their own textures, so no `[meshes.material]`).
On a model's own material, z3d's `setMaps` reads them: `normalMap: ".../rock023_nrm_rgh.png"`
and `roughnessMap: ".../rock023_nrm_rgh.png#roughness=a"` (as `packRockMaterial()` does).

## The demo

`loadTerrainDemo` puts the demo in the scene: the landscape (`packs/terrain/demo`), a sun, a sky
lighting the land (z3d's `setSky`, also the background) with haze, the tunnel standing in the cave's two mouths at the foot of the cliffs with
rocks round them, and the camera over the valley. It's the Z3D demo scene, placed the same way.

```ts
import type { Game } from "../z3d";
import { loadTerrainDemo } from "../packs/terrain";

export async function setup(game: Game) {
  const demo = await loadTerrainDemo(game);
  // Its parts: demo.terrain (a Terrain), demo.tunnel, demo.props (the TerrainDemo group), demo.sun.
  return demo.terrain;
}
```

Options: `camera: false` keeps the game's camera, `lights: false` leaves out the sun, sky and
haze; `target` and `parent` are `Terrain.load`'s. Then `z3d pause`, `z3d step 30` and `z3d shot`
(and `z3d shot --from -48,26,-40 --at -52,21,-10` for the west mouth), `z3d stop` at the end.

The land, 512 m across (x and z from -256 to 256): grassy hills in the north, a band of cliffs
across the middle (about 17 m at its foot, a plateau at 40-60 m above), the cave's mouths at
(-51.6, 17, -13) and (91.6, 17, -13), a stone path up the valley to the west mouth, boulders at
the foot of the cliffs and grass in patches. Its texture ids: 0 cliff, 1 grass; its meshes: 0
grass, 1 rock_a, 2 rock_b, 3 rock_c. `public/packs/terrain/demo/recipe.toml` made it.

To start from it, copy the folder and load the copy:

```bash
mkdir -p public/terrain
cp -R public/packs/terrain/demo public/terrain/valley
z3d terrain generate valley
z3d terrain map texture --terrain valley
```

`z3d terrain generate` remakes the land and paint from the recipe in a three.js game too, but not
the recipe's `[[scatter]]` rules: those run in Z3D's engine. The copied `.instances.bin` files stay
as they are (the rocks and grass), so change the land away from them only if they can go; to
scatter again, generate the folder in a Z3D game and copy it back.

## The textures in a terrain

`[[textures]]` paths are relative to `public/`. Texture ids are the order of the list:

```toml
# public/terrain/hills/terrain.toml
[material]
auto_base_texture = 0        # cliff on slopes
auto_overlay_texture = 1     # grass on the flat

[[textures]]                 # 0
name = "cliff"
albedo = "packs/terrain/textures/rock023_alb_ht.png"
normal = "packs/terrain/textures/rock023_nrm_rgh.png"
normal_depth = 1.5
ao_strength = 1.0

[[textures]]                 # 1
name = "grass"
albedo = "packs/terrain/textures/ground037_alb_ht.png"
normal = "packs/terrain/textures/ground037_nrm_rgh.png"
albedo_color = [0.62, 0.78, 0.56, 1.0]
detiling_rotation = 0.161
```

Recipes paint with those ids (`texture = 0` in a `[[textures]]` rule); `z3d terrain info` lists
them.

## Rocks and the tunnel

Scattered rocks are `[[meshes]]` in terrain.toml (paths relative to `public/`) with instances
from a Z3D game's instancer (see above):

```toml
# public/terrain/hills/terrain.toml
[[meshes]]
name = "rock"
scene = "packs/terrain/models/RockB.glb"
lod_ranges = [300.0]
[meshes.material]
albedo = "packs/terrain/textures/rock023_alb_ht.png"
normal_map = "packs/terrain/textures/rock023_nrm_rgh.png"
roughness_map = "packs/terrain/textures/rock023_nrm_rgh.png#roughness=a"   # roughness is in the alpha
roughness = 1.0
```

One placed by hand: `loadPackModel` gives a model as a mesh with the pack's cliff texture (one
shared material, `packRockMaterial()`):

```ts
import type { Game } from "../z3d";
import type { Terrain } from "../z3d/terrain";
import { loadPackModel } from "../packs/terrain";

export async function boulder(game: Game, terrain: Terrain) {
  const rock = await loadPackModel("RockA");
  rock.scale.setScalar(0.4); // the models are big: 0.1-0.5 makes boulders
  rock.position.set(12, (terrain.height(12, -8) ?? 0) - 0.5, -8);
  rock.rotation.y = 0.7;
  game.scene.add(rock);
  return rock;
}
```

The tunnel goes the same way (`loadPackModel("Tunnel")`, about 0.3 scale). Where it meets the
ground, the terrain needs a hole (a recipe's `hole` layer, or one made in a Z3D game) and rocks
round the opening hide the seams, as the demo does.
