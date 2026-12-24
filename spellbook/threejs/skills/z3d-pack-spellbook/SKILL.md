---
name: z3d-pack-spellbook
description: The spellbook pack in a three.js game made with z3d - 100 spell effects in 15 schools rebuilt from threejs-vfx (aether, arcane, blood, chrono, flame, forge, frost, hive, ink, lumen, stone, storm, tide, verdant, void: Glacier, Chain Arc, Meteor, Dragonbreath, Black Ice, Singularity, Hourglass, Anvilfall, Locust Tide, Tiderush, Grovecall, Inkbloom, Godspear and the rest), each a line cast or an area cast with its travel, impact and fade, tuned through its spell file. Use when the game needs spells, magic attacks, abilities, hazards or showpiece effects, cast with spellbook.cast.
---

# The spellbook pack (three.js)

This game has the spellbook pack (z3d.toml's `[packs]`): 100 spells in 15 schools, rebuilt from
threejs-vfx (MIT). Its code is in `src/packs/spellbook/`, its spell files in
`public/packs/spellbook/spells/`. `z3d pack info spellbook` lists everything.

```ts
import * as THREE from "three/webgpu";
import type { Game } from "../z3d";
import { Spellbook } from "../packs/spellbook";

export async function spells(game: Game, caster: THREE.Object3D) {
  const spellbook = await Spellbook.create(game);
  await spellbook.warm("glacier"); // its file, code and shaders, ahead of the first cast
  return (aim: THREE.Vector3) =>
    spellbook.cast({ spell: "glacier", from: caster.position.clone(), to: aim, seed: 7, caster });
}
```

- `from`: where the caster stands, on the floor. Its height is the floor the whole spell runs
  on (spells are flat-floor effects: on a slope, cast from the height the spell should lie at).
- `to`: where it's aimed. Only its direction and distance from `from` count.
- `seed`: the same seed gives the same cast. `caster`: the caster's own object, for spells that
  echo it (mirage, echostep, afterimage, rewind copy its meshes).
- `cast` returns the cast's `CastState`: `phase` ("loading", "travel", "impact", "fade",
  "done"), `age`, `u` (0 to 1 along its path), `pos` (its front, in the world), `error`. It is
  also on an object named Cast in the scene: `z3d query CastState`. The game reads `pos` and
  `phase` to decide what a spell hits and when; the pack draws, it doesn't deal damage.
- `spellbook.spells()` (ids), `info(id)` (name, school, `zone`, `range`, `minRange`,
  `zoneRadius`, `cooldown`, `blurb`; there once the spell was warmed or cast), `warm(id)`,
  `clear()` (ends every cast). A spell's code and shaders load on first use: warm the spells a
  level uses while it loads.

## The spells

`spell` is the file's name. A **line** cast runs along the floor from `from` towards `to` (its
length is the distance between them, up to the spell's reach); a **zone** cast lands on a circle
round `to`. Reach is how far the spell is meant to be aimed; `info` gives it, with the nearest
distance, the circle's radius and the cooldown, for aiming and pacing.
**Aether**

| Spell | Cast | Reach (m) | What it looks like |
|---|---|---|---|
| `aurora` | zone | 22, circle 6 | Sheets of banded light rise around the circle, ripple for a long while, and climb away. |
| `cyclone` | zone | 22, circle 5 | A vortex touches down on the circle, grinds the floor, and ropes out from the bottom up. |
| `featherfall` | zone | 17, circle 5.2 | Feathers come down over the circle — stalling, sideslipping, catching, and gliding. |
| `mirage` | line | 26 | A double of the caster sprints the line, drawn only in refraction, and is lost as it slows. |
| `resonance` | line | 20 | Rings run down the line and reflect, and the interference stands still where it lands. |
| `skyfracture` | line | 26 | The crack shows on the floor first, then the sky splits, then the pressure arrives. |
| `slipstream` | line | 22 | A blade of vacuum opens along the line and the world behind it slides. |

**Arcane**

| Spell | Cast | Reach (m) | What it looks like |
|---|---|---|---|
| `arcanevolley` | line | 24 | Seven bolts weave apart down the line and land on one point together. |
| `astralgate` | zone | 22, circle 4.6 | A ring gate tears open in the air and obelisks of astral stone climb out through it. |
| `beam` | line | 26 | A charged column of light is let out along the line, and holds there burning. |
| `chronofracture` | zone | 22, circle 5 | Panes of stopped time hang over the circle, hold dead still, and break all at once. |
| `glyphstorm` | line | 26 | A blizzard of burning marks storms downrange and settles into a lattice. |
| `prismlance` | line | 22 | A white lance breaks on a floating prism and finishes as a fan of colour. |
| `runeseal` | zone | 21, circle 4.6 | A seal writes itself on the floor, catches from the middle out, and goes off. |
| `spellbreak` | zone | 20, circle 5 | A bell of arcane glass closes over the zone and breaks — and so does anything standing inside it. |
| `starfall` | zone | 22, circle 5 | Cold stars fall out of one point in the sky and open rings across the circle. |

**Blood**

| Spell | Cast | Reach (m) | What it looks like |
|---|---|---|---|
| `bonecage` | zone | 16, circle 5 | Ribs of dry bone punch up around the circle and lay over into a dome. |
| `crimsontide` | line | 22 | A wave of blood surges down the line, curls, breaks and soaks away. |
| `hemolance` | line | 20 | Hair-thin lances ripple down the line and leave their mist hanging after them. |
| `plaguebloom` | zone | 20, circle 5 | A boiling cloud settles over the circle and the floor blisters and bursts beneath it. |
| `sanguinepact` | zone | 20, circle 4.6 | A pool draws itself, sends up a mist column, and beads of blood climb around it until the pact seals. |

**Chrono**

| Spell | Cast | Reach (m) | What it looks like |
|---|---|---|---|
| `afterimage` | line | 22 | The cast leaves frozen copies of itself down the line, and every one of them is still live. |
| `echostep` | line | 20 | Three copies of the caster run the line, each replaying what you just did, later and fainter. |
| `entropy` | zone | 20, circle 5.5 | A wave of decay crosses the floor — rust, dust, moss and pitting — and then takes it all back. |
| `hourglass` | zone | 18, circle 3.6 | Sand drains into a heap, the zone goes weightless, and then it all falls up. |
| `rewind` | line | 22 | A gouge tears down the line, stops, and then unhappens — debris, dust and all. |
| `stasisfield` | zone | 20, circle 5 | A sphere of stopped time shuts over the circle and everything caught inside it holds. |

**Flame**

| Spell | Cast | Reach (m) | What it looks like |
|---|---|---|---|
| `dragonbreath` | line | 17 | A sustained cone of flame, hollow down the middle, burning a track into the floor. |
| `emberflock` | line | 22 | A flock of ember birds streams downrange, then collapses and goes up. |
| `firewalk` | line | 22 | Footprints ignite in sequence down the line, each throwing a short pillar of flame. |
| `firewhip` | line | 17 | A burning lash is thrown down the line and cracks in mid-air where the loop runs off the tip. |
| `magma` | zone | 20, circle 4.6 | A molten pool splits the floor open and throws blobs back into itself. |
| `meteor` | line | 20 | A burning rock is lobbed downrange and tears the floor open where it lands. |
| `pyroclasm` | zone | 20, circle 6 | A dome of ash collapses onto its own centre, then blasts out past the boundary. |
| `sunspear` | line | 30 | A white-fire javelin arcs downrange, bending the world behind it, and opens a sun on the floor. |
| `wildfire` | zone | 20, circle 6.5 | Fire spreads across the circle cell by cell, jumping gaps and leaving unburnt islands. |

**Forge**

| Spell | Cast | Reach (m) | What it looks like |
|---|---|---|---|
| `anvilfall` | zone | 20, circle 3.4 | A machined anvil falls out of nowhere, dishes the floor under itself, and stays there. |
| `gearlock` | zone | 22, circle 5.2 | A train of involute gears winds up out of the floor, meshes, runs, and seizes. |
| `pistondrive` | line | 22 | A battery of hydraulic rams bolts itself into the lane and slams down the line on a cam. |
| `quench` | zone | 20, circle 4.2 | White-hot stock is plunged; the vapour blanket collapses and the steam is enormous. |
| `sawline` | line | 20 | A machined blade buries its rim in the floor and runs the line, throwing sparks off the contact tangent. |
| `shrapnel` | zone | 22, circle 5 | A canister opens over the circle and throws machined steel that bounces off the floor. |

**Frost**

| Spell | Cast | Reach (m) | What it looks like |
|---|---|---|---|
| `avalanche` | line | 19 | Snow piles, slumps and finds its angle of repose, collapsing forward over itself. |
| `blackice` | zone | 20, circle 5 | Meltwater floods the circle and freezes into a mirror that reflects the real room. |
| `glacier` | zone | 18, circle 4.6 | A ring of blades closes around the footprint, stands, and breaks apart. |
| `hail` | zone | 26, circle 5 | Freezing air stands over the circle and then it comes down, pocking the floor white. |
| `ice` | line | 15 | A fracture front races out and a field of crystal tears up behind it. |
| `rime` | line | 16 | Sheet ice glazes the floor and peels up off it behind the front. |
| `shatterlance` | line | 20 | A single lance assembles in the air, hangs, fires, and breaks apart on arrival. |

**Hive**

| Spell | Cast | Reach (m) | What it looks like |
|---|---|---|---|
| `broodburst` | zone | 18, circle 4.8 | A clutch of eggs swells, thins, splits, and lets the floor fill with crawlers. |
| `carapace` | zone | 20, circle 3.6 | Chitin plates fly in and lock into a dome that closes with no gaps. |
| `hivecolumn` | zone | 19, circle 4.4 | Comb cells bud outward from a seed, refusing each other, into a tower. |
| `locusttide` | line | 21 | A colony thrown down the line closes into a fist, opens into a wall and lands as a spear. |
| `waspfunnel` | zone | 19, circle 4.2 | A nest opens on the circle and a funnel of wasps stands out of it, surging as it climbs. |
| `webline` | line | 22 | A drag-line bites and an orb web spins across the lane, film and all. |

**Ink**

| Spell | Cast | Reach (m) | What it looks like |
|---|---|---|---|
| `inkbloom` | zone | 20, circle 5.2 | A bead of ink opens on the water in branching fingers, wet at the edge and drying behind it. |
| `origami` | line | 21 | A flight of folded cranes runs the line and comes apart into flat sheets of writing. |
| `scrollward` | zone | 19, circle 4.6 | A ring of scrolls stands up and pays itself out into a wall of writing. |
| `sealscript` | zone | 17, circle 3.4 | A column of characters is written top-to-bottom in the air over a wash of ink. |
| `splatterbrand` | line | 22 | A loaded brush is flung down the line: a directional mass, a crown of spikes, and droplets thrown past it. |
| `sumistroke` | line | 22 | One enormous brushstroke down the line, which runs out of ink before the end. |

**Lumen**

| Spell | Cast | Reach (m) | What it looks like |
|---|---|---|---|
| `dawnbreak` | zone | 20, circle 6.5 | Takes hold of the sun and swings it overhead; every shadow on the stage sweeps with it. |
| `eclipse` | zone | 21, circle 5.6 | The light goes wrong first — colour drains, the key cools — and only then does the black disc open. |
| `godspear` | line | 24 | A colonnade of lit air walks down the line, and the room’s own dust burns as it drifts through. |
| `photonlattice` | zone | 22, circle 5 | A grid of thin beams hangs over the circle; the crossings are bright because two beams add there. |
| `refractcascade` | line | 26 | The shot reaches the far end by bouncing off panes that reflect the real room. |
| `solarlens` | zone | 20, circle 5.2 | A burning glass hangs over the circle and walks its focus across the floor. |

**Stone**

| Spell | Cast | Reach (m) | What it looks like |
|---|---|---|---|
| `boulder` | line | 22 | A boulder rolls down the line gouging a rut, and breaks apart on arrival. |
| `obsidian` | zone | 26, circle 6.5 | Volcanic glass opens out of the floor in curved shells, stands, and goes to flakes. |
| `petrify` | line | 17 | Grey facets gather out of the air into a stone column, then run out as sand. |
| `sinkhole` | zone | 24, circle 5 | The floor cracks, drops away into a funnel and swallows its own lip. |
| `stonespine` | line | 20 | Slabs of floor tear loose and heave over on their hinges like river ice. |
| `tectonic` | zone | 20, circle 6.4 | Five fissures race out to the boundary at different speeds, dust riding each tip. |

**Storm**

| Spell | Cast | Reach (m) | What it looks like |
|---|---|---|---|
| `balllightning` | line | 18 | A caged orb of current walks downrange at walking pace, then opens. |
| `chainarc` | line | 26 | The discharge hops from node to node down the line, lighting one segment at a time. |
| `railcoil` | line | 26 | Coils collapse along the barrel and the shot is simply already there, cooling as it dies. |
| `sheetlightning` | zone | 30, circle 9 | A fracture buried in cloud strobes, and every real shadow on the stage snaps with it. |
| `snare` | zone | 20, circle 4.4 | A trap of current snaps open on the circle and hauls the air up into a pillar. |
| `stormwall` | line | 22 | A curtain of rain rises across your heading, restrikes from inside, and drains away. |
| `thunder` | line | 24 | A bundle of lightning filaments snaps out, gutters, and blows out. |
| `thunderclap` | zone | 20, circle 6 | A white flash and a dome, a beat of nothing, and then the pressure front arrives. |

**Tide**

| Spell | Cast | Reach (m) | What it looks like |
|---|---|---|---|
| `brinelock` | line | 19 | A lane of brine is thrown up in splash crowns and stopped mid-air as clear ice. |
| `bubblecage` | zone | 18, circle 4.2 | A cage of soap film closes on the circle, drains, and bursts one bubble at a time. |
| `geyser` | zone | 21, circle 6 | A vent blows a column of water into the air, and the column comes back down as rain. |
| `tiderush` | line | 20 | A wave runs down the line and throws its own refracted light on the floor ahead of it. |
| `torrent` | line | 15 | A cutting jet walks down the line and fans its spray out along the surface it hits. |
| `undertow` | zone | 19, circle 6.5 | A whirlpool opens on the circle and winds everything loose down into it. |

**Verdant**

| Spell | Cast | Reach (m) | What it looks like |
|---|---|---|---|
| `bloomburst` | zone | 21, circle 4.6 | Flowers unfurl in a wave across the circle, then throw their petals at once. |
| `grovecall` | zone | 22, circle 5 | Six trees rise on a wave around the circle and the sun comes through them. |
| `mycelium` | line | 17 | A fungal mat runs out under the flagstones and shows only as light coming up through the mortar. |
| `sporefall` | zone | 19, circle 5.4 | A slab of spores pours across the floor and glowing motes rise out of it. |
| `thornwake` | line | 20 | A barbed bramble tears up along the line and vines thread it into one mass. |
| `vinelash` | line | 17 | A vine grows down the line, leafing as it goes, then snaps back and sheds. |

**Void**

| Spell | Cast | Reach (m) | What it looks like |
|---|---|---|---|
| `nightfall` | zone | 22, circle 6.5 | A dome of dark closes over the circle from the rim in, and the floor goes out under it. |
| `silence` | zone | 20, circle 4.2 | A sphere of the world stops being rendered. Not black — absent. |
| `singularity` | zone | 22, circle 5.2 | A gravity well opens over the circle, bends the floor around it, and then inverts. |
| `soulchain` | line | 20 | A chain of ghost-iron links is thrown out, snaps taut, and breaks link by link. |
| `umbralspears` | line | 20 | Near-black spears rise out of the shadow, lit only along a violet rim. |
| `unmake` | line | 21 | A lane of matter is heaved out of the floor and then stops existing, cube by growing cube. |
| `voidrift` | line | 20 | A slit tears open along the line and the stars behind it move at the wrong rate. |

## Tuning

- A spell: `public/packs/spellbook/spells/<id>.spell.toml` holds its settings: colours, sizes, counts, timings and every
part's own numbers, as the original's editor had them. The Z3D and three.js versions of the pack
read the same files and run the same shader files, so a spell looks the same in both. The files
belong to the pack: ask the person before changing the pack's own file (`z3d pack update`
replaces it).
- All spells at once: `spellbook.settings`, multipliers where 1 is as the files say: `speed`,
  `lifetime`, `glow`, `particleCount`, `particleSize`, `lightIntensity`, `lightRadius`,
  `distortion`, `opacity`, `animationSpeed`, `explosionIntensity` and more; `cameraShake` and
  `flash` (0: none) are the ones for players' comfort settings. `spellbook.maxCasts` (8) is the
  most at once, one more retires the oldest.
- `spellbook.brightness` scales every effect against the scene (1: as the spells were made).

## What to know

- Needs WebGPU (three's WebGPURenderer on its WebGPU backend): the spells' shaders are WGSL and
  don't draw on the WebGL2 fallback. `Spellbook.create` warns when the game runs on the fallback.
- Spells light the scene with their own point lights, leave marks on the floor (drawn over the
  game's floor at the cast's height), and shake the camera and flash the screen.
- The pack never changes the game's materials, sun or sky. Spells that darken or tint the scene
  (nightfall, eclipse, dawnbreak, silence, entropy) draw that over the picture: shadows don't
  move with a spell's light.
- The original's bloom is not part of the pack: glows are a little thinner than in threejs-vfx's
  own demo unless the game adds bloom.
- Costs: one spell is tens of draw calls and a few thousand particles at most; the heavy ones
  are the full-screen ones above and the refracting ones (mirage, slipstream, stasisfield,
  voidrift and others read the frame behind them). `settings.particleCount` and `maxCasts` are
  the levers.

## Differences from threejs-vfx

- astralgate's obelisks cast their whole shadow, even the part still below the gate.
- Mirrors (blackice's ice sheet, refractcascade's panes) reflect a stand-in sky only: no scene
  objects, no caster, and their brightness follows the game's ambient light. Their
  `resolution`, `priority` and budget settings do nothing.
- Spells that hang light off the sun (grovecall's shafts, godspear's spears, umbralspears'
  shadow band) use the game's sun, so they lean differently under a high or low sun.
- There's no environment map, so metal and glassy surfaces read a little darker than the
  original: forge metal (anvilfall, gearlock, pistondrive, quench, sawline, shrapnel), soulchain's
  iron, brinelock's ice, vinelash's bark. Their environment settings (`envIntensity`, `ironEnv`,
  `iceEnvIntensity`, `barkEnv`, `stoneEnv`) do nothing.
- Other settings that do nothing: godspear's room-dust ones (`dustGain`, `dustTint`,
  `dustSwell`, `colorDust`: the original lit its own stage's dust), prismlance's
  `colorChipScene`, `prismCrackEdge` and `prismCrackGlow` (dead in the original too).
- Camera shake takes only an amount; the original's decay and frequency are dropped.
- eclipse's colour grade covers the scene, particles and domes, not other spells' bursts,
  tubes or floor marks drawn while it holds.
- grovecall's trees and thornwake's thorns are drawn. In the original their materials failed to
  compile, so only their shadows showed.
- Kept as the original has them: skyfracture never draws its fracture lines; shell rims are
  unlit; sawline's blade swings round its rim; growth fields (spears, ribs, trees) ignore
  Spellbreak's disruption unless switched on (`growthDisrupt.enabled = true`, set before the spells load).

## Checking it

Pictures through a cast: `z3d pause`, cast with a seed, then `z3d step 20` and `z3d shot` a few
times through its travel, impact and fade (the spell file's `lifetime` and `speed` say how
long). `CastState.error` says why a cast didn't start.
