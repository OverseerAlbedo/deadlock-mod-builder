import type { Project } from '../models';
import type { MadeWith, PreparationAnalysis, PreparationOptions, ResumedPreparation, Vec3 } from './models';
import { sceneAsRead } from './conversionChoices';
import { askedTurnOf, turnChanged, turnsOf } from './modelTurn';
import { chestPairBones } from './secondary-bones';
import { asOptions } from './preparationShared';
import { isOwnCopyOf, userFileOf } from './sameModel';
import { samePath } from './WeaponPanel';

/** The project with the mode, the choices and the expression its prepared model was made with. */
export function projectAsMade(project:Project,made:MadeWith):Project{
  const options={...made.options},now=project.preparation_options as PreparationOptions;
  // A record from before the choice does not say how the fingers were bent (Rust `choices.rs finger_curl_changed`).
  if(typeof options.fit_finger_curl!=='boolean'&&typeof now.fit_finger_curl==='boolean')options.fit_finger_curl=now.fit_finger_curl;
  // The turn is told from its check (`turnsOf`).
  delete options.source_rotation;
  const customization=made.expression?{...project.customization,enabled:true,face:{...made.expression,enabled:true}}:{...project.customization,face:{...project.customization.face,enabled:false}};
  return {...project,model_input_mode:made.mode,preparation_options:asOptions(options),customization} as Project;
}
/** Whether `file` is the model file that `analysis` was made of: the user's own, or the app's copy of it from this or another check. */
export const isFileOf=(file:string,analysis:PreparationAnalysis)=>!file||samePath(file,analysis.source)||samePath(file,analysis.source_original)||samePath(file,userFileOf(analysis))||isOwnCopyOf(file,analysis);

/** What a held check of the model file was made with. A conversion takes these from the check, not from the project. */
export interface HeldCheck {
  /** The gun file and the scene objects (`choicesOfCheck`). */choices:string;/** Breast motion was on, so breast bones were added where they were missing. */breasts:boolean;
  /** The file that was read, and the app's copy of it. */file:string;copy:string;/** The orientation asked for. */rotation:Vec3;/** The turns it stands for (`turnsOf`). */turns:readonly Vec3[];
  /** The model file as the project names it with this check. */named:string;/** The project had a turn of its own. */typed?:boolean;
}
/** The choices that a check reads and the page checks the file again for by itself. */
export const choicesOfCheck=(options:PreparationOptions)=>JSON.stringify([options.weapon_source??'',sceneAsRead(options.scene)]);
/** The held check of a preparation opened again. A check of an earlier version did not store its choices: then the
 * conversion's count. The gun file is the one the check added. `same`: the saved-model check calls the project's choices the
 * ones of the conversion, so a check that read the conversion's scene objects needs no other for the project's. */
export function heldOf(value:ResumedPreparation,project:Project,same=false):HeldCheck{
  const now=project.preparation_options as PreparationOptions,made=value.made_with,checked=made?.checked_with;
  const gun=value.analysis.weapon_file?.selection.source??'',wanted=now.weapon_source??'';
  const read=checked?checked.scene:made?made.options.scene:now.scene;
  const scene=same&&made&&choicesOfCheck({scene:read??undefined})===choicesOfCheck({scene:made.options.scene})?now.scene:read;
  return {choices:choicesOfCheck({weapon_source:samePath(gun,wanted)?wanted:gun,scene:scene??undefined}),breasts:checked?.breast_motion===true,
    file:isFileOf(project.preparation_source,value.analysis)?userFileOf(value.analysis):project.preparation_source,copy:value.analysis.source,rotation:askedTurnOf(value),turns:turnsOf(value),named:project.preparation_source};
}
/** Whether a conversion from the check `value` would not have what the project now says: another model file or turn of it, scene objects
 * or gun file, or breast motion on for a model whose missing breast bones no check has tried to add. */
export function checkIsStale(held:HeldCheck,value:PreparationAnalysis,project:Project):boolean{
  const options=project.preparation_options as PreparationOptions,{bones,weighted_bones,breast_bones}=value.analysis;
  return (project.preparation_source!==held.named&&!isFileOf(project.preparation_source,value))||turnChanged(options,held.turns)||held.choices!==choicesOfCheck(options)
    ||(project.model_input_mode==='rigged_humanoid'&&options.breast_motion===true&&!held.breasts&&!breast_bones&&!chestPairBones(bones,weighted_bones,options.source_roles??{}).length);
}
