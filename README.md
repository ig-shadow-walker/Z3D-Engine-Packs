# Packs

Packs are optional add-ons for z3d games, like Unity's packages: effects, script systems,
three.js components, assets, and the skills that teach agents to use them. They build on
the engine; the engine's own technology stays in the engine. A person downloads one only when a game takes it (`z3d pack add <name>`),
and only games that list a pack build it in. Each folder here is one pack. They're released
apart from z3d, in this repository's own GitHub releases: `z3d pack publish` packs the new
versions into a release and lists them in the catalog (`packs.toml`) that z3d reads.

This checkout sits beside the engine's (`../Z3D-Engine`) and its Bevy fork (`../ZettaBevy`):
the workspace here builds the packs' crates against them, and a z3d built in the engine's
checkout finds the packs here.

## A pack's folder

```text
<name>/
  pack.toml              what it is (below)
  z3d/                   its part for Z3D games; every part is optional
    crate/               a Rust crate named z3d_pack_<name> (dashes become _), with a plugin `Pack`
    assets/              copied into the game's assets/packs/<name>/
    skills/<skill>/      skills, copied beside z3d's own (.agents/skills, .claude/skills)
  threejs/               its part for three.js games
    src/                 copied into the game's src/packs/<name>/ (import z3d's runtime from "../../z3d")
    public/              copied into the game's public/packs/<name>/
    skills/<skill>/
```

A pack has a z3d/ folder, a threejs/ folder, or both. `elements/` uses every part.
`z3d pack new <folder>` writes a working one to start from.

```toml
# pack.toml
name = "embers"             # lowercase letters, digits and dashes (the folder's name)
description = "One sentence: what it adds to a game."
author = "Zetta 3D"         # the maker's name or an alias
version = "0.1.0"           # the crate's version must be the same
z3d = "0.1"                 # the z3d versions it works with (see Versions below)

[requires]                  # other packs it needs, if any
# sparks = "0.2"
```

A maker writes two things: the description and their name or alias. `z3d pack new` asks
for both and fills in the rest.

## Versions

Three version rules keep games working as packs and z3d move on:

- **A pack says which z3d it works with** (`z3d =` in pack.toml). z3d and its engine are
  released together, so this is also the engine version. Use it to say the pack needs
  engine changes that came in a given z3d:

  | `z3d =` | means |
  | --- | --- |
  | `"0.3"` | 0.3.x only (the default kind: a new minor version of z3d may change the engine) |
  | `">=0.3"` | 0.3 and every later version |
  | `">=0.3, <0.6"` | from 0.3 up to (not including) 0.6 |
  | `"~0.3.2"` | 0.3.2 and later 0.3.x |

  z3d takes the newest version of a pack that works with it. When a newer one needs a newer
  z3d, it says so (`z3d packs`, `z3d pack info`, `z3d pack add`): `z3d upgrade`, then
  `z3d pack update <name>`. A pack made only for older z3d versions is reported as not
  updated yet. A game whose pack no longer fits (after an upgrade) stops at the build with
  what to do.
- **A game pins exact versions** in z3d.toml's `[packs]`. It changes only with
  `z3d pack add` or `z3d pack update`, so every computer builds the same game.
- **A published version never changes.** The catalog keeps every version ever published, and
  `z3d pack publish` refuses a version that's already out with other
  contents. Changed contents get a new version. A computer refuses one too: if a pack
  version it already has arrives with other contents, it's rejected.

`[requires]` uses the same requirements for other packs (`sparks = ">=0.2"`).

### When a new z3d comes out

A pack that says `z3d = "0.1"` keeps working with every 0.1.x. For 0.2 (or 1.0) it needs a new
version that says so, or people on the new z3d can't add it. `z3d release` checks this first,
before it builds anything: it compiles every pack here with the z3d being released, in a test
game for each engine, and says which are

- **ready**: nothing to do;
- **working, but not published**: `z3d pack publish <name>`;
- **compiling, but not listing the new z3d**: raise `z3d =` in pack.toml and `z3d_engine`'s
  version in the crate's Cargo.toml, give the pack a new version if this one is already out,
  then publish;
- **not compiling**: fix it first.

It never stops the release. New pack versions can be published before it: z3d takes the newest
version made for the z3d a person has, so people on the old one keep getting the old packs.
Compiling is all it checks: try a pack in a game to see that it still looks right.

## Official packs and everyone else's

There's no registry and nothing to host for anyone else's packs:

- **Official packs** are ours: the folders here, put out through this repository's GitHub
  releases (`z3d pack publish`). `z3d packs` lists them as
  official, and games add them by name.
- **Anyone's packs.** Anyone can make a pack: `z3d pack new`, `z3d pack check`, then
  `z3d pack build`. They host the archive and its `.sha256` wherever they like, and games
  take it by URL. `z3d packs` lists such packs apart, as not official. Adding one shows who
  made it, where it's from and whether it runs code. The agent instructions say to get the
  person's yes for that pack first.

## Where packs come from

- **The catalog**, in this repository's newest release. Games add packs by name:
  `z3d pack add elements`. `z3d pack publish [names] [--release <tag>]` packs the new
  versions (into `target/publish/<tag>/`, tag `packs-<date>` by default) with a catalog that
  keeps every version already out, and prints the `gh release create` command. It uploads
  nothing. Each archive stays in the release it came out in, and the newest release's
  catalog lists them all. To try a catalog before uploading it, serve that folder and set
  `Z3D_PACKS_URL` to it.
- **Any address.** `z3d pack build <folder>` writes the archive and its `.sha256`. Put both
  side by side anywhere (your site, a GitHub release of your own, itch.io), and games take it
  with `z3d pack add <the archive's URL>`. z3d.toml then records the address and the
  checksum, so every computer gets exactly that pack. `z3d pack update` checks the address:
  replace the archive (and its `.sha256`) with a newer version there to update games.
- **A file or folder** on this computer: `z3d pack add <file or folder>`. It's for trying a
  pack out. z3d.toml can't say where other computers get it.

## Rules

- **Skills** are named `z3d-pack-<name>` or `z3d-pack-<name>-<something>`, and say how to use
  the pack in that kind of game. The engine's skill tests check them like z3d's own skills,
  reading them from this checkout beside the engine's
  (commands, type names, and three.js samples that must compile).
- **The crate** depends on `z3d_engine = "<version>"` by version, not by path: a game's
  `.cargo/config.toml` points it at the engine on that machine (here, the workspace's
  `[patch]` points it at `../Z3D-Engine`). It's a member of this repository's workspace, so
  `cargo test -p z3d_pack_<name>` here tests it.
- **Files a pack copies into a game belong to the pack.** `z3d pack update` replaces them, and
  `z3d pack remove` takes them out. A file someone changed in their game is kept unless they
  pass `--force`. The skills tell agents to copy a file before changing it.
- **Effects and systems** follow z3d's rules: they repeat for a seed, run on the game's clock,
  and are visible to z3d's tools (Reflect components in Z3D, `component()` in three.js).
  Wherever it makes sense, a system has both a CPU path and a GPU path.

## Making one outside this repository

1. `z3d pack new my-pack`. It asks for a description and your name or alias, or takes them
   as `--description` and `--author`; add `--engine z3d` or `--engine threejs` for one part
   only. Then replace the examples.
2. `z3d pack check my-pack` checks pack.toml, the layout and the skills. It then compiles the
   crate in a test Z3D game, and the TypeScript and the skills' samples in a test three.js
   game, with the maker's own z3d. Errors point at the maker's files.
3. Try it in a game: `z3d pack add ../my-pack` (again with `--force` after changes).
4. `z3d pack build my-pack`, then host the archive and its `.sha256`, and share the URL.

## Making and trying one of ours

1. Make the folder here. A z3d built in the engine's checkout beside this one finds the packs
   here.
   (Elsewhere, `Z3D_PACKS_DIR=<folder of packs>` does the same.)
2. In a test game: `z3d pack add <name>`, then `z3d check`, `z3d shot` and so on. After you
   change the pack, `z3d pack update --force` copies the changes in.
3. In the engine's checkout, `cargo test -p z3d_cli --bin z3d` checks every pack's manifest,
   skills and three.js code; here, `cargo test` runs the crates' own tests.
4. To put it out: raise its version (pack.toml and its crate's Cargo.toml) when its contents
   changed, then `z3d pack publish <name>` (the catalog) or `z3d pack build <name>`
   (to host it yourself).
