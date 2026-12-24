// The two unit quads flat effects are drawn on (the reference's vfx/quads.js): one lying on the
// floor, shared and counted, and one standing, shared for good.

import * as THREE from "three/webgpu";

let _ground: THREE.BufferGeometry | null = null;
let _groundRefs = 0;
let _upright: THREE.BufferGeometry | null = null;

/** A 1 by 1 quad lying on the floor (x and z from -0.5 to 0.5, facing up). Give it back with
 * `releaseGroundQuad` when the effect is disposed. */
export function acquireGroundQuad(): THREE.BufferGeometry {
  if (!_ground) {
    _ground = new THREE.PlaneGeometry(1, 1, 1, 1);
    _ground.rotateX(-Math.PI / 2);
    _ground.name = "vfx.groundQuad";
  }
  _groundRefs++;
  return _ground;
}

export function releaseGroundQuad(): void {
  if (--_groundRefs <= 0) {
    _ground?.dispose();
    _ground = null;
    _groundRefs = 0;
  }
}

export function groundQuadRefs(): number {
  return _groundRefs;
}

/** A 1 by 1 quad standing in the xy plane (facing +z): billboards and screens. Never disposed
 * by its users. */
export function uprightQuad(): THREE.BufferGeometry {
  if (!_upright) {
    _upright = new THREE.PlaneGeometry(1, 1);
    _upright.name = "vfx.uprightQuad";
  }
  return _upright;
}

export function disposeQuads(): void {
  _ground?.dispose();
  _ground = null;
  _groundRefs = 0;
  _upright?.dispose();
  _upright = null;
}
