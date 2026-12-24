// What every shader shares this frame (the reference's core/FrameUniforms.js): the clock, and
// the regions of bent time.

import * as THREE from "three/webgpu";
import { FxShared } from "./wesl";

export const MAX_TIME_REGIONS = 4;

export const fx = new FxShared();

export const frame = {
  /** The real floor's height under the cast running now: shared systems add it to the heights
   * spells give them (spells work with the floor at 0). */
  castFloor: 0,
  /** Seconds on the game's clock: the shaders' `time()`. */
  uTime: fx.time,
  uDelta: { value: 0 },
  uLightDir: fx.sunDir,
  /** The regions of bent time standing now (chrono spells). */
  uTimeRegionCount: { value: 0 },
  uTimeRegion: Array.from({ length: MAX_TIME_REGIONS }, () => new THREE.Vector4(0, 0, 0, 0)),
  uTimeRegionWarp: Array.from({ length: MAX_TIME_REGIONS }, () => new THREE.Vector4(0, 0, 0, 1)),
};
