import type { Project } from '../models';
import type { ObjectFit } from '../extras/objectTypes';
import type { ReloadDoorOffer } from './models';
import type { Mappings, PieceChoices } from './MeshMapping';

/** What shows where the hero's reload prop was (Rust `ReloadDoorShow`). */
export type ReloadDoorShow = 'left_out' | 'game_door' | 'own';
/** The ONE stored choice (Rust `deadlock_project::reload_door::ReloadDoor`); absent = left out. */
export interface ReloadDoorChoice { show?: ReloadDoorShow; source?: string; fit?: ObjectFit }

/** The stored choice of `project` (a project saved before the choice existed is left out). */
export function doorChoice(project: Project): ReloadDoorShow {
  return project.customization.reload_door?.show ?? 'left_out';
}

/** The project with `show` chosen: the stored choice (one step), and the prop's nodes and pieces
 * written as Analyze writes them (Rust `reload_doors::apply`), so the page agrees before the
 * next Analyze. The own object keeps the nodes switched off: the build draws it on them. A
 * `source` given is stored with it; the file is kept when another choice is made. */
export function withDoorChoice(project: Project, offer: ReloadDoorOffer | undefined, show: ReloadDoorShow, source?: string): Project {
  const stored: ReloadDoorChoice = { ...(project.customization.reload_door ?? {}), show };
  if (source !== undefined) stored.source = source;
  if (!stored.source) delete stored.source;
  const { mesh_pieces: oldPieces, ...rest } = project;
  let meshes = project.meshes, pieces = oldPieces;
  if (offer) ({ meshes, pieces } = withDoorNodes(offer, project.meshes ?? {}, oldPieces ?? {}, show === 'game_door'));
  return { ...rest, meshes, ...(pieces && Object.keys(pieces).length ? { mesh_pieces: pieces } : {}), customization: { ...project.customization, reload_door: stored } };
}

/** The project with the own object's fit (absent when it is the default fit). */
export function withDoorFit(project: Project, fit: ObjectFit): Project {
  const stored: ReloadDoorChoice = { ...(project.customization.reload_door ?? {}) };
  const plain = (fit.size ?? 'match') === 'match' && (fit.scale ?? 1) === 1 && !fit.on_base && !(fit.turns?.roll || fit.turns?.tip || fit.turns?.turn);
  if (plain) delete stored.fit; else stored.fit = fit;
  return { ...project, customization: { ...project.customization, reload_door: stored } };
}

/** The mapping and piece choices with the game's door shown (`on`: every level kept, its pieces of
 * other nodes kept) or not (switched off, the piece choices dropped). */
export function withDoorNodes(offer: ReloadDoorOffer, meshes: Mappings, pieces: PieceChoices, on: boolean): {meshes: Mappings; pieces: PieceChoices} {
  const nextMeshes: Mappings = {...meshes};
  for (const node of offer.nodes) nextMeshes[node] = on ? '@keep' : '@disable';
  const nextPieces: PieceChoices = {...pieces};
  for (const {node, id} of offer.pieces) {
    const row = {...(nextPieces[node] ?? {})};
    if (on) row[id] = true; else delete row[id];
    if (Object.keys(row).length) nextPieces[node] = row; else delete nextPieces[node];
  }
  return {meshes: nextMeshes, pieces: nextPieces};
}
