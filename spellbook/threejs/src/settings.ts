// The spells' settings: `settings.featherfall.zoneRadius`, as the reference reads them. Each
// spell's come from its `<id>.spell.toml` (the same file the Z3D engine reads) the first time
// it's cast; `settings.global` multiplies every spell at once.

import { parseToml, type Table } from "./toml";

export interface SpellInfo {
  id: string;
  name: string;
  school: string;
  /** An area cast (aimed with a circle) or a line cast (aimed with an arrow). */
  zone: boolean;
  range: number;
  minRange: number;
  zoneRadius: number;
  cooldown: number;
  blurb: string;
}

/** Multipliers over every spell: 1 is as each spell's file says. */
export const global = {
  speed: 1, lifetime: 1, glow: 1, shaderIntensity: 1, noiseStrength: 1, noiseFrequency: 1, noiseSpeed: 1, turbulence: 1, randomness: 1,
  particleCount: 1, particleLifetime: 1, particleSpeed: 1, particleSize: 1, emissionRate: 1, lightIntensity: 1, lightRadius: 1,
  distortion: 1, fresnel: 1, opacity: 1, animationSpeed: 1, cameraShake: 1, explosionIntensity: 1,
  /** How strong spells' screen flashes are (0: none). */
  flash: 1,
};

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export const settings: { global: typeof global } & Record<string, any> = { global };

export const infos = new Map<string, SpellInfo>();

/** Reads a spell file's text into `settings[id]`. */
export function readSpell(text: string): SpellInfo {
  const table = parseToml(text);
  const s = (table.settings ?? {}) as Table;
  const id = String(table.id);
  // Keep the object (spells hold on to it); a reload changes its values.
  settings[id] = Object.assign(settings[id] ?? {}, s);
  const number = (key: string, fallback: number) => (typeof s[key] === "number" ? (s[key] as number) : fallback);
  const info: SpellInfo = {
    id, name: String(table.name ?? id), school: String(table.school ?? ""), zone: table.cast === "zone",
    range: number("range", 14), minRange: number("minRange", 0), zoneRadius: table.cast === "zone" ? number("zoneRadius", 0) : 0, cooldown: number("cooldown", 1), blurb: String(table.blurb ?? ""),
  };
  infos.set(id, info);
  return info;
}
