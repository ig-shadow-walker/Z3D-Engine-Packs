---
name: z3d-pack-terrain
description: The terrain pack in a z3d game - real ground textures for the engine's terrain (grass and cliff rock from ambientCG, packed as Terrain3D packs them), Terrain3D's rock and tunnel models, its 35 sculpting brushes (hill, mountain, peak, stones, terrain, texture...), and a demo landscape (hills, a cliff band, a cave with the tunnel in it, a path, scattered rocks and grass) with a ready demo scene. Use when a terrain needs textures, rocks or brushes, or to show or start from a finished terrain.
---

# The terrain pack

This game has the terrain pack (z3d.toml's `[packs]`): files only, in `assets/packs/terrain/`.
The engine's terrain itself is the z3d-terrain skill. The pack's files belong to the pack (`z3d
pack update` replaces them): copy a file or folder into the game's own folders before changing it.

| Path in assets/ | What |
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
| `packs/terrain/prefabs/rock_a.bsn`, `rock_b.bsn`, `rock_c.bsn`, `tunnel.bsn` | those models with the cliff texture, for scenes |
| `packs/terrain/prefabs/stone_a.bsn` to `stone_d.bsn`, `pebble.bsn` | the stones, for scenes |
| `packs/terrain/brushes/*.png` | Terrain3D's 35 brushes, 16-bit greyscale |
| `packs/terrain/demo/` | the demo landscape: terrain.toml, recipe.toml and 2 × 2 regions of 256 |
| `packs/terrain/demo.bsn` | the demo scene |

Textures are 1024² and packed the Terrain3D way: albedo with height in alpha (`_alb_ht`), normal
(OpenGL) with roughness in alpha (`_nrm_rgh`). Ten ground types to paint with: grass and dry
grass, dirt, mud, sand, gravel, forest floor, snow, and two rocks (grey Rock023 for cliffs,
warm Rock061). A texture of your own from any PBR set: `z3d terrain pack-texture` (the z3d-terrain skill
has it; every texture in one terrain must be the same size). Scattered gravel: the stones in `[[meshes]]`
(`scene = "packs/terrain/models/Pebble.glb"`, with their own textures, so no `[meshes.material]`).
On a model's own material the same pictures work through the engine's channel lists:
`normal_map_texture: Some("packs/terrain/textures/rock023_nrm_rgh.png")` and
`metallic_roughness_texture: Some("packs/terrain/textures/rock023_nrm_rgh.png#roughness=a")`
(the pack's prefabs do this).

## The demo

`packs/terrain/demo.bsn` holds the demo landscape (`Terrain { source: "packs/terrain/demo" }`),
a sun, a SkyLight (the sky lighting the land and drawn behind it) with haze, a camera over the valley, and the tunnel standing in the
cave's two mouths at the foot of the cliffs, framed by rocks. The terrain needs z3d.toml's
`[terrain]` table (`z3d terrain new` adds it; or add the line `[terrain]` yourself). To open it,
make it the start scene and look:

```toml
# z3d.toml
start_scene = "packs/terrain/demo.bsn"

[terrain]
```

```bash
z3d pause
z3d step 30
z3d shot
z3d shot --from -48,26,-40 --at -52,21,-10
z3d stop
```

Or put it in a scene of the game's own: `:"packs/terrain/demo.bsn"` on an entity.

The land, 512 m across (x and z from -256 to 256): grassy hills in the north, a band of cliffs
across the middle (about 17 m at its foot, a plateau at 40-60 m above), the cave's mouths at
(-51.6, 17, -13) and (91.6, 17, -13), a stone path up the valley to the west mouth, boulders at
the foot of the cliffs and grass in patches. Its texture ids: 0 cliff, 1 grass; its meshes: 0
grass, 1 rock_a, 2 rock_b, 3 rock_c.

`packs/terrain/demo/recipe.toml` makes the land (layers, a hole layer for each mouth, texturing
rules, scatter rules). To change it, copy the folder first, point the scene at the copy, then
generate:

```bash
mkdir -p assets/terrain
cp -R assets/packs/terrain/demo assets/terrain/valley
z3d terrain generate valley
z3d terrain map texture --terrain valley
```

The tunnel's mouths are fitted to the recipe's cliff and holes (the `flatten`, `mountain` and
`hole` layers); moving one means moving the others.

## The textures in a terrain

`[[textures]]` paths are relative to `assets/`. Texture ids are the order of the list:

```toml
# assets/terrain/island/terrain.toml (beside the lines z3d writes)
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

Then use those ids in recipes (`texture = 0` in a `[[textures]]` rule) and brushes (`z3d terrain
paint 10,20 --texture 1`). `z3d terrain info` lists them.

## Brushes

`--brush` takes a brush's name: the PNGs in `assets/packs/terrain/brushes/` (and the game's own
in `assets/brushes/`) are found by name, without `.png`. `z3d terrain` (the running game's terrain)
lists the brushes there are.

```bash
z3d terrain raise 40,60 --brush mountain2 --size 60 --strength 8
z3d terrain raise -20,10 --brush hill1 --size 40 --strength 3 --spin 1 --repeat 3
z3d terrain lower 60,-40 --brush peak1 --size 25 --strength 4 --angle 45
z3d terrain smooth 40,60 --brush terrain3 --size 50
z3d terrain paint 10,20 --texture 0 --brush stones --size 15 --mode spray
z3d terrain save
```

The names: `acrylic1`, `circle0`-`circle4`, `hill1`, `hill2`, `mountain1`-`mountain4`,
`peak1`-`peak3`, `ring1`, `smoke`, `square1`-`square5`, `stones`, `terrain1`-`terrain6`,
`texture1`-`texture5`, `vegetation1`. A brush is how strongly the edit applies across it (white
full, black none); `--falloff` adds a round fade on top of the picture (0: the picture as it is).

## Rocks

Scattered by the terrain's instancer: name the models in terrain.toml's `[[meshes]]` (paths
relative to `assets/`), then scatter them with recipe rules or the brush:

```toml
# assets/terrain/island/terrain.toml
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

```toml
# assets/terrain/island/recipe.toml
[[scatter]]
mesh = "rock"
density = 0.002          # per square metre
slope_range = [12.0, 50.0]
scale = [0.15, 0.4]      # the models are big: 0.1-0.5 makes boulders
tilt = 25.0
height_offset = -1.0     # sink them in a little
```

```bash
z3d terrain generate island
z3d terrain instances 40,60 --mesh rock --size 30 --density 0.01 --scale 0.2,0.5
```

One rock placed by hand in a scene (the prefab carries the cliff texture):

```bsn
#Boulder
:"packs/terrain/prefabs/rock_a.bsn"
Transform::from_xyz(12.0, 3.0, -8.0).with_rotation(Quat::from_rotation_y(0.7)).with_scale(Vec3::splat(0.4))
```

The tunnel goes the same way (`:"packs/terrain/prefabs/tunnel.bsn"`, about 0.3 scale); put a hole
in the ground where it meets the terrain (`z3d terrain hole`, or a recipe's `hole` layer) and
rocks round the opening to hide the seams, as the demo does.
