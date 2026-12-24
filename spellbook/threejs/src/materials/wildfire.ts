// Wildfire's two shapes (the reference's materials/WildfireMaterial.js): the burnt floor
// (`wildfire_cells.wesl`) and the flames standing on it (`wildfire_flames.wesl`). Both place every
// cell of the automaton from the same lattice numbers, written by `syncLattice`, so a flame can
// never part company with the scar under it.

import * as THREE from "three/webgpu";
import { getColor } from "../color";
import { saturate } from "../math";
import { rand } from "../random";
import { settings } from "../settings";
import type { Shape, ShapeOptions } from "../wesl";
import cellsWesl from "./wildfire_cells.wesl?raw";
import flamesWesl from "./wildfire_flames.wesl?raw";

/** Where the lattice is (the reference's `createWildfirePlacement`). */
export interface Lattice {
  centre: THREE.Vector3;
  forward: THREE.Vector3;
  sideAxis: THREE.Vector3;
  grid: number;
  pitch: number;
  jitter: number;
  lift: number;
  now: number;
}

/** The per-cell numbers both meshes share (the reference's `createCellAttributes`): `fx0` the
 * lattice coordinate and two jitter rolls, `fx1` a dice roll, the fuel it caught with and when it
 * caught (negative: not yet). */
export function createCellAttributes(capacity: number, grid: number): { lattice: THREE.InstancedBufferAttribute; state: THREE.InstancedBufferAttribute } {
  const lattice = new Float32Array(capacity * 4);
  const state = new Float32Array(capacity * 4);
  for (let i = 0; i < capacity; i++) {
    lattice[i * 4] = i % grid;
    lattice[i * 4 + 1] = Math.floor(i / grid);
    lattice[i * 4 + 2] = rand() * 2 - 1;
    lattice[i * 4 + 3] = rand() * 2 - 1;
    state[i * 4] = rand() * 100;
    state[i * 4 + 1] = 0;
    state[i * 4 + 2] = -1;
  }
  return {
    lattice: new THREE.InstancedBufferAttribute(lattice, 4).setUsage(THREE.DynamicDrawUsage),
    state: new THREE.InstancedBufferAttribute(state, 4).setUsage(THREE.DynamicDrawUsage),
  };
}

/** A unit quad a cell, flat in XZ for the scar or upright in XY for the flame. */
export function createCellGeometry(attributes: { lattice: THREE.InstancedBufferAttribute; state: THREE.InstancedBufferAttribute }, ground: boolean): THREE.InstancedBufferGeometry {
  const geometry = new THREE.InstancedBufferGeometry();
  const position = ground
    ? new Float32Array([-0.5, 0, -0.5, 0.5, 0, -0.5, 0.5, 0, 0.5, -0.5, 0, 0.5])
    : new Float32Array([-0.5, -0.5, 0, 0.5, -0.5, 0, 0.5, 0.5, 0, -0.5, 0.5, 0]);
  geometry.setAttribute("position", new THREE.BufferAttribute(position, 3));
  geometry.setIndex(new THREE.BufferAttribute(new Uint16Array([0, 1, 2, 0, 2, 3]), 1));
  geometry.setAttribute("fx0", attributes.lattice);
  geometry.setAttribute("fx1", attributes.state);
  geometry.instanceCount = 0;
  geometry.boundingSphere = new THREE.Sphere(new THREE.Vector3(), 1e4);
  return geometry;
}

function latticeUniforms() {
  return {
    uCentre: new THREE.Vector3(), uForward: new THREE.Vector3(0, 0, 1), uSideAxis: new THREE.Vector3(1, 0, 0),
    uGrid: 24, uPitch: 0.4, uJitter: 0.06, uLift: 0.014, uNow: 0,
  };
}

/** The burnt floor (the reference's `createCellMaterial`): alpha-blended. */
export function cellsShape(geometry: THREE.BufferGeometry): ShapeOptions {
  return {
    name: "Wildfire cells",
    source: cellsWesl,
    geometry,
    blend: "blend",
    readsDepth: true,
    depthWrite: false,
    uniforms: {
      ...latticeUniforms(),
      uCellSize: 0.42, uBlock: 0.55, uRough: 0.45, uRoughScale: 2.6, uCatchTime: 0.22, uBurnTime: 2.2, uCharTime: 0.6, uAshTime: 2.0,
      uVein: 0.55, uOpacity: 1, uGlow: 2.0, uFade: 1, uSoftFade: 0.3,
      uColorFlash: new THREE.Color(), uColorEmber: new THREE.Color(), uColorChar: new THREE.Color(), uColorAsh: new THREE.Color(), uGlobalGlow: 1,
    },
  };
}

/** The flames (the reference's `createFlameMaterial`): added light. */
export function flamesShape(geometry: THREE.BufferGeometry): ShapeOptions {
  return {
    name: "Wildfire flames",
    source: flamesWesl,
    geometry,
    blend: "add",
    readsDepth: true,
    depthWrite: false,
    uniforms: {
      ...latticeUniforms(),
      uHeight: 0.85, uWidth: 0.16, uCatchTime: 0.22, uBurnTime: 2.2, uLean: 0.3, uWind: new THREE.Vector2(0, 1), uWaver: 0.05, uWaverRate: 3.6,
      uTaper: 1.25, uBulge: 0.5, uNoiseScale: 2.1, uNoiseSpeed: 2.6, uErosion: 0.95, uOpacity: 1, uGlow: 1.6, uFade: 1, uSoftFade: 0.4,
      uColorA: new THREE.Color(), uColorB: new THREE.Color(), uColorC: new THREE.Color(), uColorD: new THREE.Color(), uGlobalGlow: 1,
    },
  };
}

/** The lattice, the clock and where the zone is (the reference's `_syncPlacement`). */
export function syncLattice(shape: Shape, l: Lattice): void {
  const u = shape.u;
  u.uCentre.value.copy(l.centre);
  u.uForward.value.copy(l.forward);
  u.uSideAxis.value.copy(l.sideAxis);
  u.uGrid.value = l.grid;
  u.uPitch.value = l.pitch;
  u.uJitter.value = l.jitter;
  u.uLift.value = l.lift;
  u.uNow.value = l.now;
}

/** The burnt floor's numbers (the reference's `_syncCells`). */
export function syncCells(shape: Shape, pitch: number, fade: number): void {
  const c = settings.wildfire;
  const g = settings.global;
  const u = shape.u;
  u.uCellSize.value = pitch * c.cellFill;
  u.uBlock.value = saturate(c.blockiness);
  u.uRough.value = c.cellRough * g.noiseStrength;
  u.uRoughScale.value = c.cellRoughScale * g.noiseFrequency;
  u.uCatchTime.value = c.catchTime;
  u.uBurnTime.value = c.burnTime * g.lifetime;
  u.uCharTime.value = c.charTime;
  u.uAshTime.value = c.ashTime;
  u.uVein.value = c.cellVein;
  u.uOpacity.value = c.cellOpacity * g.opacity;
  u.uGlow.value = c.cellGlow * g.glow;
  u.uFade.value = fade;
  u.uSoftFade.value = c.cellSoftFade;

  u.uColorFlash.value.copy(getColor(c.colorFlash));
  u.uColorEmber.value.copy(getColor(c.colorEmber));
  u.uColorChar.value.copy(getColor(c.colorChar));
  u.uColorAsh.value.copy(getColor(c.colorAsh));
  u.uGlobalGlow.value = g.glow;
}

/** The flames' numbers (the reference's `_syncFlames`). The wind is in the lattice's frame. */
export function syncFlames(shape: Shape, windX: number, windY: number, fade: number): void {
  const c = settings.wildfire;
  const g = settings.global;
  const u = shape.u;
  u.uHeight.value = c.flameHeight;
  u.uWidth.value = c.flameWidth;
  // The same two numbers the cells burn on, so a tongue can't outlive the ember under it.
  u.uCatchTime.value = c.catchTime;
  u.uBurnTime.value = c.burnTime * g.lifetime;
  u.uLean.value = c.flameLean;
  u.uWind.value.set(windX, windY);
  u.uWaver.value = c.flameWaver;
  u.uWaverRate.value = c.flameWaverRate;

  u.uTaper.value = c.flameTaper;
  u.uBulge.value = c.flameBulge;
  u.uNoiseScale.value = c.flameNoiseScale * g.noiseFrequency;
  u.uNoiseSpeed.value = c.flameNoiseSpeed * g.noiseSpeed;
  u.uErosion.value = c.flameErosion * g.noiseStrength;
  u.uOpacity.value = c.flameOpacity * g.opacity;
  u.uGlow.value = c.flameGlow * g.glow;
  u.uFade.value = fade;
  u.uSoftFade.value = c.flameSoftFade;

  u.uColorA.value.copy(getColor(c.colorFlameA));
  u.uColorB.value.copy(getColor(c.colorFlameB));
  u.uColorC.value.copy(getColor(c.colorFlameC));
  u.uColorD.value.copy(getColor(c.colorFlameD));
  u.uGlobalGlow.value = g.glow;
}
