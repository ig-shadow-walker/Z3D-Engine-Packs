---
name: z3d-pack-elements
description: The elements pack in a z3d game - 39 elemental spells rebuilt from Ultra Elements (lightning, fire, water, ice, earth, wind, void, light, acid, arcane and hybrids such as Thunderstrike, Fireball, Tsunami, Absolute Zero, Meteor, Cyclone, Singularity, Judgment, Supernova, Plague Swarm, Starfall, Fire Tornado), cast with the Cast component, each with a charge, an impact and an aftermath, tuned through its spell file. Use when the game needs spells, magic attacks, elemental effects or a caster's abilities.
---

# The elements pack

This game has the elements pack (z3d.toml's `[packs]`). Its 39 spells (29 spell files, some
with two forms) are rebuilt from Ultra Elements; `z3d pack info elements` lists everything in it.

## Casting

A cast is an entity with a `Cast`. It runs through its phases (charge, then travel for
projectiles and beams, impact, linger) and goes when done:

```rust
use z3d_pack_elements::{Cast, SpellTarget};

fn cast_at(mut commands: Commands, focus: Vec3, target: Entity, at: Vec3) {
    commands.spawn(Cast {
        spell: "fire".into(),
        form: "Fireball".into(),
        from: focus,
        to: at,
        target: Some(target),
        ..default()
    });
}
```

- `from`: the caster's focus (where the charge gathers). `to`: what it's aimed at: a target's chest (about 1.1 m up), or a point on the floor for spells cast at the ground.
- `target`: what it strikes. Put `SpellTarget` on anything spells can strike, chain between or
  wrap round; projectiles also stop on any `SpellTarget` in their way.
- `preset`: one of the spell's presets; empty for none.
- `seed`: the same seed casts the same spell, for pictures and playtests (0 picks one).

`CastState` shows where a cast is: `z3d query "CastState.phase == Impact"`. Spells mark what
they hit in its `SpellStatus` (`shock`, `burn`, `freeze`, `wet`, `corrupt`, `dissolve`, easing
back to 0); the game decides what those do (damage, slowing, a shader).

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

Each spell's file (`assets/packs/elements/spells/<spell>.spell.toml`) holds its settings, their ranges, presets, timings
and particle kinds; the Z3D and three.js versions of the pack read the same files. The files
belong to the pack: use a preset, or ask the person before changing the pack's own file
(`z3d pack update` replaces it).

## What it uses

The engine's effect systems (its `vfx` feature): one particle pool, effect lights, shapes drawn
with the spells' own shaders (refraction through the scene behind them), shockwaves, the ground
field (scorch, puddles, frost, cracks, acid and corruption left on the floor, drawn over the
game's own floor), impacts on what's struck, ribbons, sigils, spikes, volumes, a gas fluid (fire
and smoke) and a particle liquid (water), and the camera's flash and gloom (`ScreenFlash`),
field-of-view punch (`FovPunch`), shake and hitstop.

- `VfxSettings.brightness` scales every effect against the scene, `VfxSettings.light` the light
  they throw (1: as the spells were made).
- Players' less-motion setting is `ScreenFlash.strength` (below 0.5 dims the flashes and drops
  the punch).
- Costs worth knowing: the gas fluid (Fireball, Inferno, Corrosion Cloud, Meteor's dust, Lava
  Geyser, Phoenix, Supernova, the hybrids) and the water spells simulate on the CPU, about 2 ms a
  frame each while they run; impacts and some shapes turn on the camera's depth prepass.

## Checking it

- Pictures through a cast: `z3d pause`, spawn the cast, then `z3d step 20` and `z3d shot`
  several times through its charge, impact and aftermath (the spell file's `[timing]` says how
  long each lasts).
- `z3d query Cast` lists casts in flight.
