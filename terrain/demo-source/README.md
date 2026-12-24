# Demo source

How the terrain pack's demo was made. Not installed into games.

- `terrain.master.toml`: the hand-written terrain.toml (material, layers, the recipe's
  settings). `regen.sh` puts it back before each generate pass.
- `regen.sh`: remakes the landscape from a game that has the pack added and copies the result
  into both parts of the pack.
- `gen_scene.py`: writes the cave mouths' rock placements from one list, for both engines:
  `python3 gen_scene.py <out.bsn> <out.ts>`. Paste the BSN into `z3d/assets/demo.bsn` and the
  table into `threejs/src/index.ts` (`MOUTHS`).
