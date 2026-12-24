// What the scene hooks publish (the reference's vfx/hookFields.js): the numbers a shader needs
// to know how disrupted, how heavy and how lit a point is, and how the picture is graded. The shader side is hook_fields.wesl:
//
//   this.shape({ ..., includes: [hookFieldsWesl], uniforms: { ...disruptUniforms(), uAge: 0 } });
//   // vertex:    o.disrupt = disrupt_at(world, u_disrupt_region(), u_disrupt_power());
//   // fragment:  let d = disrupt_shade(colour, alpha, in.disrupt, in.clip.xy, u_disrupt_power(), u_disrupt_shard());
//
// Every shape given these shares the same vectors, so it follows the hook with nothing more to
// do. Everything here is in the world: cast space plus the floor.

import * as THREE from "three/webgpu";
import hookFieldsWesl from "./hook_fields.wesl?raw";

export { hookFieldsWesl };

/** The disruption field: centre and radius; drain, fracture, dim and the edge's softness; a
 * shard's size in pixels (x). */
export const disruptBlock = {
  uDisruptRegion: new THREE.Vector4(0, 0, 0, 0),
  uDisruptPower: new THREE.Vector4(0, 0, 0, 0.35),
  uDisruptShard: new THREE.Vector4(6, 0, 0, 0),
};

/** The gravity well: centre and radius; the scale inside, the scale outside, the edge's softness. */
export const gravityBlock = {
  uGravityWell: new THREE.Vector4(0, 0, 0, 0),
  uGravityMix: new THREE.Vector4(1, 1, 0.25, 0),
};

/** The borrowed sun: towards it (w is 1 while a spell aims it), and what the sun's colour times
 * strength is multiplied by. */
export const keyBlock = {
  uKeyDir: new THREE.Vector4(0, 1, 0, 0),
  uKeyColor: new THREE.Vector4(1, 1, 1, 1),
};

/** The grade hook, for shapes drawn after the stage that grade their own colours: what saturation
 * is multiplied by, what's added to temperature and to lift, and 1 while a spell holds the hook;
 * the corners' darkening before and now. */
export const gradeBlock = {
  uGradeMix: new THREE.Vector4(1, 0, 0, 0),
  uGradeVignette: new THREE.Vector4(0, 0, 0, 0),
};

export function neutraliseDisrupt(): void {
  disruptBlock.uDisruptRegion.set(0, 0, 0, 0);
  disruptBlock.uDisruptPower.set(0, 0, 0, 0.35);
}

export function neutraliseGravity(): void {
  gravityBlock.uGravityWell.set(0, 0, 0, 0);
  gravityBlock.uGravityMix.set(1, 1, 0.25, 0);
}

export function neutraliseKey(): void {
  keyBlock.uKeyDir.set(0, 1, 0, 0);
  keyBlock.uKeyColor.set(1, 1, 1, 1);
}

/** A shape's `uDisruptRegion`, `uDisruptPower` and `uDisruptShard`. */
export function disruptUniforms(): typeof disruptBlock {
  return { ...disruptBlock };
}

/** A shape's `uGravityWell` and `uGravityMix`. */
export function gravityUniforms(): typeof gravityBlock {
  return { ...gravityBlock };
}

/** A shape's `uKeyDir` and `uKeyColor`: the borrowed sun, for shaders that shade by the sun
 * themselves (`key_light_dir` and `key_light_color` in hook_fields.wesl). */
export function keyLightUniforms(): typeof keyBlock {
  return { ...keyBlock };
}

/** A shape's `uGradeMix` and `uGradeVignette`: the grade hook, for shapes drawn after the stage
 * that grade their own colours (`grade_light` and `grade_picture` in hook_fields.wesl), as the
 * reference's grading pass grades every effect. */
export function gradeUniforms(): typeof gradeBlock {
  return { ...gradeBlock };
}

/** GLSL's smoothstep, with edges that may meet (the reference's `smooth01`). */
export function smooth01(a: number, b: number, x: number): number {
  if (b - a <= 0) return x >= b ? 1 : 0;
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
}
