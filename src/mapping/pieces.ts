import type { PreviewScene, Slice } from '../preview/packet';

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
