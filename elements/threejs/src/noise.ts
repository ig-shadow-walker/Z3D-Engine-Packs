// Hashes and noise the same on every computer: integer PCG (after Jarzynski & Olano 2020), the
// same bits as the engine's Rust and the original's shaders; smooth gradient noise; curl noise.

/** A 32-bit integer hash. */
export function pcg(v: number): number {
  const s = (Math.imul(v >>> 0, 747796405) + 2891336453) >>> 0;
  const w = Math.imul((s >>> ((s >>> 28) + 4)) ^ s, 277803737) >>> 0;
  return ((w >>> 22) ^ w) >>> 0;
}

/** 0..1 from an integer. */
export function urand(v: number): number {
  return pcg(v >>> 0) / 4294967296;
}

/** Piecewise-linear value noise on the integer lattice, -1..1. */
export function lnoise(x: number, salt: number): number {
  const i = Math.floor(x);
  const k = (i + salt) >>> 0;
  const a = urand(k);
  const b = urand((k + 1) >>> 0);
  return (a + (b - a) * (x - i)) * 2 - 1;
}

const GRADIENTS = [
  [1, 1, 0], [-1, 1, 0], [1, -1, 0], [-1, -1, 0], [1, 0, 1], [-1, 0, 1],
  [1, 0, -1], [-1, 0, -1], [0, 1, 1], [0, -1, 1], [0, 1, -1], [0, -1, -1],
];

function hash3(x: number, y: number, z: number): number {
  return pcg((Math.imul(x, 0x8da6b343) ^ Math.imul(y, 0xd8163841) ^ Math.imul(z, 0xcb1ab31f)) >>> 0);
}

const fade = (t: number) => t * t * t * (t * (t * 6 - 15) + 10);

/** Gradient noise, about -1..1; `salt` picks an independent field. */
export function noise3(x: number, y: number, z: number, salt: number): number {
  const ix = Math.floor(x), iy = Math.floor(y), iz = Math.floor(z);
  const fx = x - ix, fy = y - iy, fz = z - iz;
  const corner = (dx: number, dy: number, dz: number) => {
    const g = GRADIENTS[((hash3(ix + dx, iy + dy, iz + dz) ^ salt) >>> 0) % 12];
    return g[0] * (fx - dx) + g[1] * (fy - dy) + g[2] * (fz - dz);
  };
  const u = fade(fx), v = fade(fy), w = fade(fz);
  const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
  const x00 = lerp(corner(0, 0, 0), corner(1, 0, 0), u);
  const x10 = lerp(corner(0, 1, 0), corner(1, 1, 0), u);
  const x01 = lerp(corner(0, 0, 1), corner(1, 0, 1), u);
  const x11 = lerp(corner(0, 1, 1), corner(1, 1, 1), u);
  return lerp(lerp(x00, x10, v), lerp(x01, x11, v), w);
}

/** Curl noise: a flow that neither bunches up nor thins out. Writes into `out`. */
export function curl3(x: number, y: number, z: number, out: [number, number, number]): [number, number, number] {
  const e = 0.05;
  const f = (px: number, py: number, pz: number, salt: number) => noise3(px, py, pz, salt);
  const d = (salt: number, ax: number, ay: number, az: number) => (f(x + ax * e, y + ay * e, z + az * e, salt) - f(x - ax * e, y - ay * e, z - az * e, salt)) / (2 * e);
  // Three fields (salts as in the engine), their partial derivatives, then the curl.
  const A = 0x1234, B = 0x9e37, C = 0x5bd1;
  out[0] = (d(C, 0, 1, 0) - d(B, 0, 0, 1)) * 0.35;
  out[1] = (d(A, 0, 0, 1) - d(C, 1, 0, 0)) * 0.35;
  out[2] = (d(B, 1, 0, 0) - d(A, 0, 1, 0)) * 0.35;
  return out;
}
