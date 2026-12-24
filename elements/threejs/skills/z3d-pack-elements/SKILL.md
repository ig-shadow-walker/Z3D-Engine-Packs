---
name: z3d-pack-elements
description: The elements pack in a three.js game made with z3d - 39 elemental spells rebuilt from Ultra Elements (lightning, fire, water, ice, earth, wind, void, light, acid, arcane and hybrids such as Thunderstrike, Fireball, Tsunami, Absolute Zero, Meteor, Cyclone, Singularity, Judgment, Supernova, Plague Swarm, Starfall, Fire Tornado), cast with elements.cast, each with a charge, an impact and an aftermath, tuned through its spell file. Use when the game needs spells, magic attacks, elemental effects or a caster's abilities.
---

# The elements pack (three.js)

This game has the elements pack (z3d.toml's `[packs]`): its code is in `src/packs/elements/`,
its spell files and baked noise in `public/packs/elements/`. `z3d pack info elements` lists
everything.

```ts
import * as THREE from "three/webgpu";
import type { Game } from "../z3d";
import { Elements } from "../packs/elements";

export async function spells(game: Game, focus: THREE.Object3D, dummy: THREE.Object3D) {
  const elements = await Elements.create(game);
  // Things spells strike and chain between.
  elements.target(dummy);
  return () =>
    elements.cast({
      spell: "fire",
      form: "Fireball",
      from: focus.getWorldPosition(new THREE.Vector3()),
      to: dummy.getWorldPosition(new THREE.Vector3()).setY(1.1),
      target: dummy,
      seed: 7,
    });
}
```

- `from`: the caster's focus, where the charge gathers. `to`: what it's aimed at: a target's chest (about 1.1 m up), or a point on the floor for spells cast at the ground.
- `target`: what it strikes; projectiles also stop on any marked target in their way.
- `preset`: one of the spell's presets. `seed`: the same seed casts the same spell.
- Each cast is an object named Cast with a `CastState` while it runs: `z3d query CastState`.
  Struck targets get a `SpellStatus` (`shock`, `burn`, `freeze`, `wet`, `corrupt`, `dissolve`,
  easing back to 0); the game decides what those do.
- `elements.brightness` scales every effect against the scene (1: as the spells were made);
  `elements.lights.gain` the light they throw; `elements.kick.strength` the flash and punch
  (players' less-motion setting: below 0.5 dims flashes and drops the punch).

## The spells

`spell` is the file's name; `form` one of its forms (only six spells have forms); `preset` one of
its three presets (empty for the spell as made). Shapes: a strike lands at or under `to`, a projectile or
beam travels from `from` to `to`, an area spell plays out round `to`.

| Spell | Forms | Shape | Presets |
|---|---|---|---|
| `lightning` | `"Thunderstrike"`, `"Chain Arc"` | strike | `crimson`, `violet`, `white hot` |
| `ball-lightning` | | projectile | `st elmo`, `ember`, `violet storm` |
| `thunderstorm` | | area | `supercell`, `monsoon`, `dry lightning` |
| `fire` | `"Fireball"`, `"Inferno"` | projectile | `hellfire`, `blue flame`, `soulfire` |
| `phoenix` | | projectile | `sun phoenix`, `azure phoenix`, `ember hawk` |
| `ember-swarm` | | area | `forge sparks`, `fireflies`, `witch fire` |
| `water` | `"Tidal Lance"`, `"Geyser"` | beam | `tropical`, `abyssal`, `violet tide` |
| `tsunami` | | area | `rogue wave`, `tropical`, `abyssal` |
| `ice` | `"Glacial Spike"`, `"Ice Wall"` | projectile | `glacier`, `rime`, `black ice` |
| `absolute-zero` | | area | `glacier`, `whiteout`, `cryo` |
| `blizzard` | | area | `whiteout`, `polar vortex`, `sleet` |
| `earth` | `"Upheaval"`, `"Meteor"` | projectile | `molten`, `desert`, `tectonic` |
| `fissure` | | area | `obsidian rift`, `cataclysm`, `sulfur vent` |
| `lava-geyser` | | area | `hawaiian fountain`, `strombolian`, `sulfur blue` |
| `wind` | `"Cyclone"`, `"Wind Slash"` | projectile | `dust devil`, `gale`, `spirit wind` |
| `dust-devils` | | area | `red planet`, `ash devils`, `autumn whirl` |
| `void` | `"Singularity"`, `"Rift"` | projectile | `gargantua`, `violet disk`, `abyssal` |
| `portal` | | area | `event horizon`, `ember ring`, `abyss` |
| `light` | `"Judgment"` (strike), `"Radiant Lance"` (beam) | | `dawn`, `seraphic`, `solar flare` |
| `solar-flare` | | projectile | `red dwarf`, `blue giant`, `white dwarf` |
| `aurora-veil` | | area | `substorm`, `quiet arc`, `blood aurora` |
| `supernova` | | area | `betelgeuse`, `blue hypergiant`, `kilonova` |
| `acid` | `"Toxic Bloom"`, `"Corrosion Cloud"` | projectile | `bile`, `venom`, `radioactive` |
| `plague-swarm` | | area | `locusts`, `fireflies`, `blight` |
| `arcane` | `"Arcane Barrage"`, `"Aegis"` | projectile | `frost ward`, `golden aegis`, `void swarm` |
| `starfall` | | area | `meteor shower`, `grand comets`, `twilight` |
| `frozen-lightning` | | strike | `aurora`, `void ice`, `glacier` |
| `fire-tornado` | | area | `firestorm`, `blue whirl`, `hell spout` |
| `black-flame` | | area | `hellmouth`, `soul fire`, `eclipse` |

What each looks like, to pick one for the person's idea:

- **Lightning.** Thunderstrike: a stepped leader, then a blinding return stroke onto the
  target's crown, restrikes, a cooling channel. Chain Arc: the bolt jumps on to the nearest
  other targets. Ball Lightning: a plasma sphere drifts and weaves to the target throwing arcs,
  swells and detonates in branching bolts and a scorched Lichtenberg burn. Thunderstorm: a
  turning storm deck dims the scene (the game's sun and ambient, restored after), sheets of
  rain, strike after strike, a soaked floor.
- **Fire.** Fireball: a flame teardrop that bursts into a simulated rolling fireball and dark
  smoke, the scorched floor still burning. Inferno: a ring of ground heats, then a roaring fire
  column swirls up under heat haze. Phoenix: a firebird glides and dives into the target, bursts
  into burning feathers and leaves its wings scorched on the floor. Ember Swarm: thousands of
  embers murmurate, wind round the target as an orbiting shell, and burst into ash.
- **Water.** Tidal Lance: a fire-hose jet of glassy water that tears into beads and floods the
  floor round the target. Geyser: a dome heaves up and a column of separating jets bursts
  through it and falls back into a pool. Tsunami: a slate-blue wall rears behind the target,
  curls into a barrel over it, plunges and runs on as a foaming bore. A real (particle) liquid
  that refracts what's behind it.
- **Ice.** Glacial Spike: a refracting crystal flies and lands as a frost nova of ice spikes.
  Ice Wall: a curved row of tall ice spikes erupts across the line to the target. Absolute
  Zero: a bell of freezing fog slams down, the scene inside drains to cold grey, then it
  shatters. Blizzard: a wind-driven snowstorm with drifts, ending in a flash-freeze.
- **Earth.** Upheaval: a crack races out and rock spikes burst up in sequence to the target.
  Meteor: a boulder built from torn-up floor is lobbed into a crater. Fissure: the ground splits
  over lava, which fountains along the cut and crusts over. Lava Geyser: a vent opens and a lava
  fountain throws glowing bombs.
- **Wind.** Cyclone: a dust funnel walks to the target, dragging everything in and flinging
  debris. Wind Slash: an almost invisible refracting crescent that cuts a line in the floor.
  Dust Devils: three twisters braid round the target, merge and blow out in a dust ring.
- **Void.** Singularity: a black hole with an accretion disk drifts out bending the scene into
  a ring, implodes and lets go. Rift: a jagged tear in space shears the scene round it and zips
  shut. Portal: two linked portals stream matter through into the target's back.
- **Light.** Judgment: a holy sigil, a storm overhead, a shaft of braided light slamming down.
  Radiant Lance: a held beam to the first thing in its way. Solar Flare: a miniature sun flies
  and bursts into an arcade of white-gold loops. Aurora Veil: folding aurora curtains light the
  ground and cleanse it. Supernova: a red giant over the target implodes into an instant black
  hole and explodes, with a pulsar's beams after.
- **Acid.** Toxic Bloom: a lobbed blob splashes into a glowing, frothing pool that dissolves
  targets. Corrosion Cloud: a heavy toxic gas slumps along the floor raining acid. Plague Swarm:
  thousands of insects murmurate, pour onto the target, wrap it and corrode it.
- **Arcane.** Arcane Barrage: eight homing plasma missiles from a runic circle. Aegis: a
  soap-film dome round the target (or the caster with the `anchor = "caster"` setting) that
  ripples where it's struck and burns away when its `duration` ends. Starfall: a lens of night
  opens and stars streak down, the last as a nova.
- **Hybrids.** Frozen Lightning: a bolt freezes into an ice lattice with its light trapped
  inside, then shatters. Fire Tornado: a spiral burns in like a fuse and a flaming funnel
  erupts from its eye. Black Flame: a column of light-drinking black fire on a void sigil.

## Tuning a spell

Each spell's file (`public/packs/elements/spells/<spell>.spell.toml`) holds its settings, their ranges, presets, timings
and particle kinds; the Z3D and three.js versions of the pack read the same files. The files
belong to the pack: use a preset, or ask the person before changing the pack's own file
(`z3d pack update` replaces it).
After changing a file, `elements.load("<spell>")` reads it again.

Needs WebGPU or the WebGL2 fallback (three's WebGPURenderer picks). The gas fluid and the water
spells simulate on the CPU (coarser grids than the Z3D version's, to stay cheap in a browser).

## Checking it

Pictures through a cast: `z3d pause`, cast, then `z3d step 20` and `z3d shot` a few times through
its charge, impact and aftermath (the spell file's `[timing]` says how long each lasts).
