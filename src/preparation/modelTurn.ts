// The turn the user gave the model file (`preparation_options.source_rotation`, degrees X, Y, Z). A project without it says
// nothing about its model's turn; one that has it is compared as the saved-model check does (Rust `choices.rs orientation_changed`).
import type { PreparationOptions, ResumedPreparation, Vec3 } from './models';

/** The project's own turn; undefined where none was typed, also for a value that is none. */
export function turnOf(options:PreparationOptions|Record<string,unknown>|undefined):Vec3|undefined{
  const turn=(options as {source_rotation?:unknown}|undefined)?.source_rotation;
  return Array.isArray(turn)&&turn.length===3&&turn.every(value=>typeof value==='number'&&Number.isFinite(value))?turn as Vec3:undefined;
}
export const sameTurn=(a:Vec3,b:Vec3)=>a.every((value,axis)=>Math.abs(value-b[axis])<1e-4);
/** Whether the project's turn is another one than `turns`, the ones that a check stands for. */
export const turnChanged=(options:PreparationOptions|Record<string,unknown>|undefined,turns:readonly Vec3[])=>{const turn=turnOf(options);return turn!==undefined&&!turns.some(known=>sameTurn(known,turn));};
/** The turn to check a saved preparation's file with again: the one its check was asked for. A model lying down is then turned
 * upright by itself again, and a check from no turn stays one. An answer that does not say it leaves the turn the check used. */
export const askedTurnOf=({analysis,made_with:made}:ResumedPreparation):Vec3=>made?.asked_turn??made?.checked_with?.rotation??analysis.rotation;
/** The turns that the check of a saved preparation stands for: the one it used (a model lying down is turned upright by itself)
 * and the one it was asked for. The record of a check of an earlier version (without `checked_with`) can hold a turn that version
 * kept without reading it, which then counts too. A project that holds no turn is no change either way (`turnChanged`). */
export function turnsOf(saved:ResumedPreparation):Vec3[]{
  const {analysis,made_with:made}=saved,recorded=made?.checked_with?undefined:turnOf(made?.options);
  return [made?.rotation??analysis.rotation,askedTurnOf(saved),...(recorded?[recorded]:[])];
}
