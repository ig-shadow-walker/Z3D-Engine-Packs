// The spells, one module each (after Ultra Elements' spell modules). A module exports a `spell`
// function that sets it up once its file is in and returns its `Spell`. Adding one: its module
// here, a line in `makeSpell`, its id in SPELLS, and its <id>.spell.toml in both the pack's
// threejs/public/spells and z3d/assets/spells.

import type { Fx, Spell, SpellFile } from "../spell";
import * as ballLightning from "./ball-lightning";
import * as blackFlame from "./black-flame";
import * as emberSwarm from "./ember-swarm";
import * as fire from "./fire";
import * as fireTornado from "./fire-tornado";
import * as phoenix from "./phoenix";
import * as frozenLightning from "./frozen-lightning";
import * as absoluteZero from "./absolute-zero";
import * as blizzard from "./blizzard";
import * as ice from "./ice";
import * as auroraVeil from "./aurora-veil";
import * as light from "./light";
import * as acid from "./acid";
import * as plagueSwarm from "./plague-swarm";
import * as arcane from "./arcane";
import * as starfall from "./starfall";
import * as dustDevils from "./dust-devils";
import * as lightning from "./lightning";
import * as water from "./water";
import * as tsunami from "./tsunami";
import * as earth from "./earth";
import * as fissure from "./fissure";
import * as lavaGeyser from "./lava-geyser";
import * as solarFlare from "./solar-flare";
import * as supernova from "./supernova";
import * as wind from "./wind";
import * as portal from "./portal";
import * as voidSpells from "./void";
import * as thunderstorm from "./thunderstorm";

/** The spells this pack has, by file name. */
export const SPELLS = ["lightning", "ball-lightning", "thunderstorm", "fire", "phoenix", "ember-swarm", "water", "tsunami", "ice", "absolute-zero", "blizzard", "earth", "fissure", "lava-geyser", "wind", "dust-devils", "void", "portal", "light", "solar-flare", "aurora-veil", "supernova", "acid", "plague-swarm", "arcane", "starfall", "frozen-lightning", "fire-tornado", "black-flame"] as const;

/** Sets a spell up once its file is in. */
export function makeSpell(file: SpellFile, fx: Fx): Spell | null {
  switch (file.id) {
    case "plague-swarm":
      return plagueSwarm.spell(file, fx) as Spell;
    case "acid":
      return acid.spell(file, fx) as Spell;
    case "lightning":
      return lightning.spell(file, fx) as Spell;
    case "water":
      return water.spell(file, fx) as unknown as Spell;
    case "tsunami":
      return tsunami.spell(file, fx) as unknown as Spell;
    case "earth":
      return earth.spell(file, fx) as Spell;
    case "fissure":
      return fissure.spell(file, fx) as Spell;
    case "lava-geyser":
      return lavaGeyser.spell(file, fx) as Spell;
    case "void":
      return voidSpells.spell(file, fx) as Spell;
    case "portal":
      return portal.spell(file, fx) as Spell;
    case "black-flame":
      return blackFlame.spell(file, fx) as Spell;
    case "ice":
      return ice.spell(file, fx) as Spell;
    case "absolute-zero":
      return absoluteZero.spell(file, fx) as Spell;
    case "blizzard":
      return blizzard.spell(file, fx) as Spell;
    case "ball-lightning":
      return ballLightning.spell(file, fx) as Spell;
    case "light":
      return light.spell(file, fx) as Spell;
    case "aurora-veil":
      return auroraVeil.spell(file, fx) as Spell;
    case "fire-tornado":
      return fireTornado.spell(file, fx) as Spell;
    case "fire":
      return fire.spell(file, fx) as Spell;
    case "arcane":
      return arcane.spell(file, fx) as Spell;
    case "starfall":
      return starfall.spell(file, fx) as Spell;
    case "wind":
      return wind.spell(file, fx) as Spell;
    case "dust-devils":
      return dustDevils.spell(file, fx) as Spell;
    case "solar-flare":
      return solarFlare.spell(file, fx) as Spell;
    case "supernova":
      return supernova.spell(file, fx) as Spell;
    case "frozen-lightning":
      return frozenLightning.spell(file, fx) as Spell;
    case "thunderstorm":
      return thunderstorm.spell(file, fx) as Spell;
    case "phoenix":
      return phoenix.spell(file, fx) as Spell;
    case "ember-swarm":
      return emberSwarm.spell(file, fx) as Spell;
    default:
      return null;
  }
}
