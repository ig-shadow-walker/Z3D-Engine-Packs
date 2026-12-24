# Where the terrain pack's assets come from

- `textures/ground037_*`, `textures/rock023_*`: ambientCG (https://ambientcg.com), CC0 1.0
  Universal (https://docs.ambientcg.com/license/): Ground037 (grass) and Rock023 (cliff), packed
  as Terrain3D packs them (albedo + height, normal + roughness).
- `textures/ground103_*` (dirt), `ground036_*` (mud), `ground080_*` (sand), `gravel022_*`
  (gravel), `ground023_*` (forest floor), `snow010a_*` (snow), `rock061_*` (warm layered rock):
  ambientCG (https://ambientcg.com), CC0 1.0 Universal, from their 1K PNG sets.
- `textures/grass_ground_*` (dry grass): Poly Haven (https://polyhaven.com/a/grass_ground), CC0.
- Those eight were packed with `z3d terrain pack-texture` from each set's colour, displacement,
  normal (OpenGL) and roughness maps.
- `models/StoneA.glb` to `StoneD.glb`: four stones from Poly Haven's rock_moss_set_02
  (https://polyhaven.com/a/rock_moss_set_02), CC0; `models/Pebble.glb`: Poly Haven's rock_07
  (https://polyhaven.com/a/rock_07), CC0. Each was split into its own GLB with its textures
  embedded as 512 px PNGs.
- `models/RockA.glb`, `RockB.glb`, `RockC.glb`, `Tunnel.glb` and `brushes/*.png`: from Terrain3D's
  demo and editor (https://github.com/TokisanGames/Terrain3D), MIT, see LICENSE-Terrain3D.txt.
- The brushes were converted from Terrain3D's EXR files to 16-bit greyscale PNG (their red
  channel, 0-1 as 0-65535), as z3d's engine reads PNG; the brush is how strongly an edit applies.
- `demo/` (the demo landscape: terrain.toml, recipe.toml and its regions), `demo.bsn` and
  `prefabs/*.bsn` (Z3D), and `threejs/src/index.ts` (the three.js demo): made for this pack,
  z3d's take on Terrain3D's demo scene (the tunnel and rocks placed in the cave's mouths as its
  demo places them). Remade with `z3d terrain generate --terrain packs/terrain/demo` in a Z3D game
  (the scatter rules run in the engine), then copied into both parts.
