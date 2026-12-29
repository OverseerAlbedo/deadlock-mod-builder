// The turn of a project's model file for a place that has no preparation open.
import { api } from '../api';
import type { Project } from '../models';
import type { Vec3 } from './models';
import { turnOf } from './modelTurn';

/** The project's own turn, else the one that the saved-model check says its prepared model was checked with (`asked_turn`, zeros for
 * none asked); undefined where neither is known. */
export async function recordedTurnOf(project:Project):Promise<Vec3|undefined>{
  const own=turnOf(project.preparation_options);if(own||!project.preparation_report)return own;
  const check=await Promise.resolve().then(()=>api.preparationHandoffCheck(project)).catch(()=>null);
  return check&&check.state!=='nothing'?turnOf({source_rotation:check.asked_turn}):undefined;
}
/** The turn for a gun project that takes its gun from the character's file, which is read as the character was. A `gunFile` has a turn of
 * its own: none is given then, nor where the record tells zeros. */
export async function characterGunTurn(project:Project,gunFile:string|undefined,options:Parameters<typeof turnOf>[0]=project.preparation_options):Promise<Vec3|undefined>{
  if(gunFile)return undefined;
  const own=turnOf(options);if(own)return own;
  const turn=await recordedTurnOf(project);return turn?.some(Boolean)?turn:undefined;
}
