import { indexBuffer, type PreviewScene, type Slice } from '../preview/packet';

/** One of the hero's own pieces of a render node, as the hero's 3D view carries it (`hero_scene`,
 * `pieces`): each part is some triangles of one of the scene's meshes (`mesh` is its place in the
 * scene's meshes, `indices` number that mesh's vertices). The faces are the ones a build keeps. */
export interface ScenePiece { node: string; id: string; parts: {mesh: number; indices: Slice}[] }

/** The key of a piece on its render node (a piece id is unique only on its node). */
export const pieceKey = (node: string, id: string) => `${node}\n${id}`;

/** The pieces a hero scene can draw (none when the scene carries none, or is not loaded). */
export function scenePieces(scene: PreviewScene | null | undefined): ScenePiece[] {
  const pieces = (scene?.metadata as {pieces?: unknown} | undefined)?.pieces;
  return Array.isArray(pieces) ? pieces as ScenePiece[] : [];
}

/** A separate part of one of your meshes, as your model's preview carries it (`own_parts`): `mesh`
 * is the mesh's name in your model, each of `parts` some triangles of one of the preview's meshes. */
export interface OwnScenePiece { mesh: string; id: string; parts: {mesh: number; indices: Slice}[] }

/** The separate parts your model's preview can draw (none when it carries none). */
export function ownScenePieces(scene: PreviewScene | null | undefined): OwnScenePiece[] {
  const parts = (scene?.metadata as {own_parts?: unknown} | undefined)?.own_parts;
  return Array.isArray(parts) ? parts as OwnScenePiece[] : [];
}

/** Your model's preview without the separate parts switched off (`choices`: mesh → part id → kept,
 * as the project saves them): the meshes they sit in draw the rest of their triangles over the same
 * vertices. The scene as it is while no part it carries is off. */
export function withoutOffParts<S extends PreviewScene | null>(scene: S, choices: Record<string, Record<string, boolean>> | undefined): S {
  if (!scene || !choices) return scene;
  const off = ownScenePieces(scene).filter(part => choices[part.mesh]?.[part.id] === false);
  if (!off.length) return scene;
  const taken = new Map<number, Set<string>>();
  for (const part of off) for (const slice of part.parts) {
    const set = taken.get(slice.mesh) ?? new Set<string>(); taken.set(slice.mesh, set);
    const indices = indexBuffer(scene, slice.indices);
    for (let at = 0; at + 2 < indices.length; at += 3) set.add(`${indices[at]},${indices[at + 1]},${indices[at + 2]}`);
  }
  // The kept triangles of each mesh that loses some, appended to a copy of the scene's data.
  const kept = new Map<number, Uint32Array>();
  for (const [index, without] of taken) {
    const mesh = scene.metadata.meshes[index];
    if (!mesh) continue;
    const indices = indexBuffer(scene, mesh.indices), rest: number[] = [];
    for (let at = 0; at + 2 < indices.length; at += 3) if (!without.has(`${indices[at]},${indices[at + 1]},${indices[at + 2]}`)) rest.push(indices[at], indices[at + 1], indices[at + 2]);
    kept.set(index, Uint32Array.from(rest));
  }
  const extra = [...kept.values()].reduce((sum, list) => sum + list.byteLength, 0);
  const start = Math.ceil(scene.buffer.byteLength / 4) * 4;
  const buffer = new ArrayBuffer(start + extra);
  new Uint8Array(buffer).set(new Uint8Array(scene.buffer));
  let end = start;
  const meshes = scene.metadata.meshes.map((mesh, index) => {
    const list = kept.get(index);
    if (!list) return mesh;
    new Uint32Array(buffer, end, list.length).set(list);
    const indices: Slice = {offset: end - scene.dataOffset, count: list.length};
    end += list.byteLength;
    return {...mesh, indices, index_count: list.length};
  });
  return {...scene, buffer, metadata: {...scene.metadata, meshes}};
}

/** Your model's preview without the meshes named in `left` (your mesh names, as Mesh mapping lists the
 * meshes no render node uses): the game does not show them, so Physics & preview draws them neither.
 * The separate parts still carried keep pointing at their own meshes. The scene as it is while none
 * of its meshes is named. */
export function withoutMeshes<S extends PreviewScene | null>(scene: S, left: readonly string[]): S {
  if (!scene || !left.length) return scene;
  const out = new Set(left);
  if (!scene.metadata.meshes.some(mesh => out.has(mesh.source_name))) return scene;
  const place = new Map<number, number>();
  const meshes = scene.metadata.meshes.filter((mesh, index) => {
    if (out.has(mesh.source_name)) return false;
    place.set(index, place.size);
    return true;
  });
  const metadata: PreviewScene['metadata'] & {own_parts?: OwnScenePiece[]} = {...scene.metadata, meshes};
  const parts = ownScenePieces(scene);
  if (parts.length) metadata.own_parts = parts
    .map(part => ({...part, parts: part.parts.filter(slice => place.has(slice.mesh)).map(slice => ({...slice, mesh: place.get(slice.mesh)!}))}))
    .filter(part => part.parts.length);
  return {...scene, metadata};
}
