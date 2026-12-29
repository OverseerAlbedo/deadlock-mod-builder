// The check of the prepared model's file (its analysis.json) is missing or damaged. The model in use can still be built: only opening
// the saved preparation and taking a new one need it (Rust `service.rs CHECK_MISSING`), and stop with this sentence.
import { errorTranslations } from '../api';
import { shownBackendMessage } from '../components/Notifications';
import type { ErrorTranslations } from '../models';
import { turnOf } from './modelTurn';
import type { Vec3 } from './models';

const CHECK_MISSING="The check of this model's file is missing or cannot be read";
export interface CheckMissing {message:string;translations?:ErrorTranslations;/** The turn that check was asked for (as `made_with.asked_turn`), where the records beside it still tell it. */askedTurn?:Vec3}
/** The turn, beside the error's text or inside its details. */
const askedTurnIn=(error:unknown):Vec3|undefined=>{
  const {asked_turn:beside,details}=error as {asked_turn?:unknown;details?:unknown};
  return turnOf({source_rotation:beside})??(typeof details==='object'&&details!==null?turnOf({source_rotation:(details as {asked_turn?:unknown}).asked_turn}):undefined);
};
/** That error, as the backend sends it; null for any other. */
export function checkMissing(error:unknown):CheckMissing|null{
  const message=typeof error==='object'&&error!==null?(error as {message?:unknown}).message:undefined;
  return typeof message==='string'&&message.startsWith(CHECK_MISSING)?{message,translations:errorTranslations(error),askedTurn:askedTurnIn(error)}:null;
}
const onPage=new WeakSet<object>();
/** A page says this error itself, with the way out of it beside the sentence: the line at the top of the window does not repeat it. */
export const saidOnPage=(error:unknown):void=>{if(typeof error==='object'&&error!==null)onPage.add(error);};
export const isSaidOnPage=(error:unknown)=>typeof error==='object'&&error!==null&&onPage.has(error);
/** Its sentence in the interface language. */
export const checkMissingText=({message,translations}:CheckMissing)=>shownBackendMessage(message,translations);
