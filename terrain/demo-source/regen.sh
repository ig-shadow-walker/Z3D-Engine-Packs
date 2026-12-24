#!/bin/bash
# Remakes the terrain pack's demo landscape. Run it from a z3d game that has the pack added
# (`z3d pack add terrain`), with the path to this repo's packs/terrain as the argument:
#
#   bash <repo>/packs/terrain/demo-source/regen.sh <repo>/packs/terrain
#
# Two passes: generate with scatter (the engine rewrites terrain.toml), then the hand-written
# terrain.toml again and a generate without scatter (same land; the CLI keeps the instances
# files and lists them in [files]). Then copy the game's assets/packs/terrain/demo back into
# the pack's z3d/assets/demo and threejs/public/demo.
set -e
PACK="${1:?usage: regen.sh <path to packs/terrain>}"
SRC="$PACK/demo-source"
D=assets/packs/terrain/demo
cp "$SRC/terrain.master.toml" "$D/terrain.toml"
z3d terrain generate --terrain packs/terrain/demo
cp "$SRC/terrain.master.toml" "$D/terrain.toml"
z3d terrain generate --terrain packs/terrain/demo --no-scatter
rm -rf "$PACK/z3d/assets/demo" "$PACK/threejs/public/demo"
cp -R "$D" "$PACK/z3d/assets/demo"
cp -R "$D" "$PACK/threejs/public/demo"
echo "Demo remade in $PACK (z3d and threejs parts)."
