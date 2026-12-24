// Just enough TOML for spell files: [tables] and [dotted."quoted".tables], key = value with
// strings, numbers, booleans and arrays of them, and # comments. Spell files use nothing else.

export type Value = string | number | boolean | Value[] | Table;
export interface Table {
  [key: string]: Value;
}

function parseValue(text: string, line: number): Value {
  const t = text.trim();
  if (t.startsWith('"')) {
    const end = t.lastIndexOf('"');
    return t.slice(1, end).replace(/\\"/g, '"').replace(/\\\\/g, "\\");
  }
  if (t === "true" || t === "false") return t === "true";
  if (t.startsWith("[")) {
    const inner = t.slice(1, t.lastIndexOf("]"));
    const items: Value[] = [];
    let depth = 0, start = 0, inString = false;
    for (let i = 0; i < inner.length; i++) {
      const c = inner[i];
      if (c === '"' && inner[i - 1] !== "\\") inString = !inString;
      else if (!inString && c === "[") depth++;
      else if (!inString && c === "]") depth--;
      else if (!inString && depth === 0 && c === ",") {
        if (inner.slice(start, i).trim()) items.push(parseValue(inner.slice(start, i), line));
        start = i + 1;
      }
    }
    if (inner.slice(start).trim()) items.push(parseValue(inner.slice(start), line));
    return items;
  }
  const n = Number(t);
  if (t !== "" && !Number.isNaN(n)) return n;
  throw new Error(`line ${line}: \`${t}\` isn't a value spell files use`);
}

function keyPath(text: string): string[] {
  const parts: string[] = [];
  const re = /\s*(?:"([^"]*)"|([A-Za-z0-9_-]+))\s*(?:\.|$)/y;
  let m: RegExpExecArray | null;
  re.lastIndex = 0;
  while (re.lastIndex < text.length && (m = re.exec(text))) parts.push(m[1] ?? m[2]);
  return parts;
}

/** Strips a comment that isn't inside a string. */
function stripComment(line: string): string {
  let inString = false;
  for (let i = 0; i < line.length; i++) {
    if (line[i] === '"' && line[i - 1] !== "\\") inString = !inString;
    if (line[i] === "#" && !inString) return line.slice(0, i);
  }
  return line;
}

export function parseToml(text: string): Table {
  const root: Table = {};
  let current = root;
  text.split(/\r?\n/).forEach((raw, i) => {
    const line = stripComment(raw).trim();
    if (!line) return;
    if (line.startsWith("[")) {
      current = root;
      for (const key of keyPath(line.slice(1, line.lastIndexOf("]")))) {
        current[key] ??= {};
        current = current[key] as Table;
      }
      return;
    }
    const eq = line.indexOf("=");
    if (eq < 0) throw new Error(`line ${i + 1}: expected key = value`);
    const path = keyPath(line.slice(0, eq));
    let table = current;
    for (const key of path.slice(0, -1)) {
      table[key] ??= {};
      table = table[key] as Table;
    }
    table[path[path.length - 1]] = parseValue(line.slice(eq + 1), i + 1);
  });
  return root;
}
