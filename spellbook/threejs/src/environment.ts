// What spells read of the scene around them (the reference's Environment, as much of it as a
// spell touches): the sun and the background. The spellbook keeps it in step with the game's scene.

import * as THREE from "three/webgpu";

export interface Environment {
  /** The scene's sun, if it has one. */
  sun: THREE.DirectionalLight | null;
  sunIntensity: number;
  backgroundColor: THREE.Color;
  shadowRadius: number;
  /** The reference's sky picture: spells' reflections use the shaders' `env_reflect` instead. */
  equirect: null;
  /** The reference patched its shadow pass for meshes its shaders move; here a shape whose shader
   * places its vertices casts no shadow, so this does nothing. */
  registerShadowCasterWithPatch(mesh: THREE.Object3D, patch?: unknown): void;
}

export const environment: Environment = {
  sun: null,
  sunIntensity: 2.6,
  backgroundColor: new THREE.Color(0x121820),
  shadowRadius: 1,
  equirect: null,
  registerShadowCasterWithPatch() {},
};
