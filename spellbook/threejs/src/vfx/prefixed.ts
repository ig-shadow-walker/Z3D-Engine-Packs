// Settings blocks named with a prefix (the reference's vfx/prefixedBlock.js). Modules a spell may
// want two of (VolumeHull, Tube, Shell) read `c[keys.radius]` where `keys.radius` is
// "tubeRadius", so two of them in one spell don't share a name.

/** A finite number, or the fallback (a NaN in a uniform draws nothing, silently). */
export function num(value: unknown, fallback: number): number {
  return typeof value === "number" && value === value ? value : fallback;
}

/** A string (a "#rrggbb" colour), or the fallback. */
export function str(value: unknown, fallback: string): string {
  return typeof value === "string" ? value : fallback;
}

/** `("tube", "radius")` is "tubeRadius"; an empty prefix keeps the bare name. */
export function prefixed(prefix: string, name: string): string {
  return prefix ? prefix + name.charAt(0).toUpperCase() + name.slice(1) : name;
}

/** The bare name to prefixed name map, made once so a frame builds no strings. */
export function buildKeys(fieldNames: readonly string[], prefix: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const name of fieldNames) out[name] = prefixed(prefix, name);
  return out;
}

/** A settings fragment: the neutral defaults, a mode's own over them, then the caller's
 * overrides (keyed with the prefix). */
export function buildDefaults(fieldNames: readonly string[], fields: Record<string, unknown>, tuning: Record<string, unknown>, prefix: string, overrides: Record<string, unknown> = {}): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const name of fieldNames) out[prefixed(prefix, name)] = name in tuning ? tuning[name] : fields[name];
  return Object.assign(out, overrides);
}

/** Warns once, naming every key the block is missing (the module falls back to its defaults).
 * The caller keeps the once. Returns the missing keys. */
export function auditBlock(label: string, keys: Record<string, string>, fieldNames: readonly string[], block: Record<string, unknown>, remedy: string): string[] {
  const missing: string[] = [];
  for (const name of fieldNames) if (!(keys[name] in block)) missing.push(keys[name]);
  if (missing.length) {
    console.warn(`[${label}] settings block is missing ${missing.length} key(s); falling back to defaults. Spread ${remedy} into the block. Missing: ${missing.join(", ")}`);
  }
  return missing;
}
