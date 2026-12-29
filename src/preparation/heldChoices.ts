// i18n-area: prepare
// What was chosen on Prepare model for the next check of a model file. The project takes it with that check and not before, so
// that a prepared model stays as it is until then: saving does not keep it, and the app says so before it is lost.
import { m, t } from '../i18n';
import type { Vec3 } from './models';

export interface HeldChoices {/** Another model file than the project's. */file?:string;/** The turn typed for a file that is not the project's, or for none yet. */turn?:Vec3}
export const sameHeld=(a:HeldChoices|null,b:HeldChoices|null)=>JSON.stringify([a?.file,a?.turn])===JSON.stringify([b?.file,b?.turn]);
/** That saving does not keep them, in English (for a row of Notifications, which draws it translated); '' where nothing is held. */
export function heldLine(held:HeldChoices|null):string{
  if(held?.file&&held.turn)return m('The model file you chose and the orientation you typed on Prepare model are not checked yet, so saving does not keep them.');
  if(held?.file)return m('The model file you chose on Prepare model is not checked yet, so saving does not keep it.');
  return held?.turn?m('The orientation you typed on Prepare model is not checked yet, so saving does not keep it.'):'';
}
/** The same in the interface language. */
export const heldNote=(held:HeldChoices|null)=>{const line=heldLine(held);return line&&t(line);};
