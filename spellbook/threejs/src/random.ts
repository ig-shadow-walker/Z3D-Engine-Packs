// The casts' random numbers. The reference calls Math.random(); here every spell and shared
// system calls `rand()`, which draws from the cast being run, so the same seed gives the same cast.

let state = 1;

function pcg(v: number): number {
  const s = (Math.imul(v, 747796405) + 2891336453) >>> 0;
  const word = Math.imul(((s >>> ((s >>> 28) + 4)) ^ s) >>> 0, 277803737) >>> 0;
  return ((word >>> 22) ^ word) >>> 0;
}

/** 0 to 1 (never 1): in place of Math.random(). */
export function rand(): number {
  state = pcg(state);
  return (state >>> 8) / 16777216;
}

export const randRange = (a: number, b: number): number => a + rand() * (b - a);
export const randSign = (): number => (rand() < 0.5 ? -1 : 1);

/** The runtime switches to a cast's numbers before running it, and keeps where it got to. */
export function useRandom(s: number): void {
  state = s >>> 0 || 1;
}
export function randomState(): number {
  return state;
}
export function seedState(seed: number): number {
  return pcg((seed ^ 0x51ed270b) >>> 0);
}
