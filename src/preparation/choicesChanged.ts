// i18n-area: prepare
// Why the prepared model a project uses cannot be used as it is, as Build's own check of the saved model answers it
// (`build/handoffState.ts`), and what makes it usable again.
import { useEffect, useState } from 'react';
import { api } from '../api';
import { handoffRefusal, type HandoffAnswer } from '../build/handoffState';
import { shownBackendMessage } from '../components/Notifications';
import { m, type t as shown } from '../i18n';
import { nextSentence } from './models';
import type { Project } from '../models';
import { BUTTON_NAMES, CHOICES_CHANGED, PREPARE_AGAIN } from './pageNames';

/** What makes the model usable again. `prepare`: Prepare model on the last preparation. `read`: the model file read again
 * and prepared. `choices`: the message names a choice to change first. */
type Way='prepare'|'read'|'choices';
/** What that check says (the start of its sentences: Rust `service.rs`, `fitting.rs`, `choices.rs`, `provenance.rs`, `own_arms.rs`), what
 * the page says for it, and what resolves it. `of`: only where the file belongs to that. `choice`: a choice of the user's changed, as the title then says. */
export const REFUSALS:readonly {says:string;of?:'garment'|'prop';reason:string|null;way:Way;choice?:true}[]=[
  // Also what is said for another model file whose moving parts are not those of the prepared model.
  {says:'The moving-part choices changed since this model was prepared',reason:m('The moving parts changed.'),way:'prepare',choice:true},
  // Model fitting changed: the title says it.
  {says:'Model fitting changed since this model was prepared',reason:null,way:'prepare'},
  {says:'The prepared model does not match the Model fitting choice',reason:null,way:'prepare'},
  {says:'The gun choices changed since this model was prepared',reason:m('The gun choices changed.'),way:'prepare',choice:true},
  {says:"The gun's placement changed since this model was prepared",reason:m("The gun's placement changed."),way:'prepare',choice:true},
  {says:'The model file or its preparation mode changed since this model was prepared',reason:m('The model file or its preparation mode changed.'),way:'prepare',choice:true},
  {says:"The model's orientation changed since this model was prepared",reason:m("The model's orientation changed."),way:'prepare',choice:true},
  {says:'The scene objects changed since this model was prepared',reason:m('The scene objects changed.'),way:'prepare',choice:true},
  {says:'The shape key handling changed since this model was prepared',reason:m('The shape key handling changed.'),way:'prepare',choice:true},
  {says:'The face choices changed since this model was prepared',reason:m('The face choices changed.'),way:'prepare',choice:true},
  {says:'The hair, cloth, breast or butt motion choices changed since this model was prepared',reason:m('The hair, cloth, breast or butt motion choices changed.'),way:'prepare',choice:true},
  {says:'The body roles or joint matches changed since this model was prepared',reason:m('The body roles or joint matches changed.'),way:'prepare',choice:true},
  {says:'The landmarks changed since this model was prepared',reason:m('The landmarks changed.'),way:'prepare',choice:true},
  {says:'The finger bend or the maximum skin influences changed since this model was prepared',reason:m('The finger bend or the maximum skin influences changed.'),way:'prepare',choice:true},
  {says:'Face in the game changed since this model was prepared',reason:m('The blink or mouth angle changed.'),way:'prepare',choice:true},
  {says:'The own arms or own ankles of this prepared model are missing or changed',reason:m('The file with its own arms or ankles is missing or was changed.'),way:'prepare'},
  {says:'The prepared model file changed after it was prepared',reason:m('Something outside the app changed the prepared file.'),way:'prepare'},
  {says:'The prepared model file is missing or cannot be read',reason:m('The prepared file is missing or cannot be read.'),way:'prepare'},
  // Also where the hero's bones were read by the older version, which only a new check replaces.
  {says:'This model was prepared by an older version of the app',reason:m('An older version of the app prepared it and placed its bones another way.'),way:'read'},
  {says:"The record of this model's preparation is missing or cannot be read",reason:m('The record of its preparation is missing or cannot be read.'),way:'read'},
  {says:"The record of this model's preparation is damaged",reason:m('The record of its preparation is damaged, or another version of the app wrote it.'),way:'read'},
  {says:'The hero changed since this model was checked and prepared',reason:m('The hero changed since this model was prepared.'),way:'read'},
  {says:'The attached props or the expression changed since the model was prepared',reason:m('The attached props or the expression changed since this model was prepared.'),way:'read'},
  {says:'The attached props were checked by an older version of the app',reason:m('An older version of the app prepared the attached props and kept no record of their files.'),way:'read'},
  {says:'Clothing selection changed',reason:m('The added garment changed since this model was prepared.'),way:'read'},
  {says:'The gun file changed since the model was checked',reason:m('The gun file changed since this model was prepared.'),way:'read'},
  {says:'The gun file is not where it was when the model was checked',reason:m('The gun file, or a file it uses, is not where it was. Put it back or choose it again first.'),way:'read'},
  {says:'A file the model was prepared from is no longer chosen, or is now another kind of file (the file of the added garment)',reason:m('The file of the added garment is no longer chosen, or is another kind of file now.'),way:'read'},
  {says:'A file the model was prepared from is no longer chosen, or is now another kind of file (the file of attached prop ',reason:m('The file of attached prop {number} is no longer chosen, or is another kind of file now.'),way:'read'},
  {says:'A file the model was prepared from changed since the model was checked',of:'garment',reason:m('A file of the added garment changed: {file}.'),way:'read'},
  {says:'A file the model was prepared from changed since the model was checked',of:'prop',reason:m('A file of attached prop {number} changed: {file}.'),way:'read'},
  {says:'A file the model was prepared from is not where it was when the model was checked',of:'garment',reason:m('A file of the added garment is not where it was: {file}. Put it back or choose it again first.'),way:'read'},
  {says:'A file the model was prepared from is not where it was when the model was checked',of:'prop',reason:m('A file of attached prop {number} is not where it was: {file}. Put it back or choose it again first.'),way:'read'},
  {says:'Prepare this humanoid and accept its review',reason:m('This project needs a model that the app prepared, and the model file in use is not one.'),way:'read'},
];
/** The file. */
const PATH=/ the model was checked: (.*?) \(a file of (?:the added garment|attached prop \d+)\)\. (?:On Prepare model, click|Put it back)/;
/** What it belongs to, and the prop's number. */
const OF=/ \((?:a|the) file of (the added garment|attached prop (\d+))\)\. /;

/** The action of the card's and the bar's main button: `model` and `gun` choose a missing file. */
export type RefusalAction=Way|'model'|'gun';
/** The main button's name for each action (a choice to change first: Prepare model, or the preparation is opened). */
export const RESOLVE_NAMES={prepare:BUTTON_NAMES.prepareModel,choices:BUTTON_NAMES.prepareModel,read:BUTTON_NAMES.prepareAutomatically,model:BUTTON_NAMES.chooseModelFile,gun:BUTTON_NAMES.chooseGunFile} as const;
/** Prepare model on the open preparation would stop again. */
export const refusesPrepare=(action:RefusalAction)=>action==='read'||action==='model'||action==='gun';
/** Where the user chose what the refusal names, outside this page. */
export type ChosenPlace='props'|'expression'|'garment';
export const PLACE_NAMES:Record<ChosenPlace,string>={props:m('Open the attached props'),expression:m('Open the expression'),garment:m('Open the added garment')};
function placeOf(project:Project,says:string|undefined,of:string|undefined):ChosenPlace|null{
  const {equipment,clothing}=project.customization,props=equipment?.enabled?(equipment.props??[]).filter(row=>row.enabled!==false&&row.source):[];
  if(says?.startsWith('Clothing selection'))return 'garment';
  if(says?.startsWith('The attached props or the expression'))return props.length?'props':'expression';
  if(says?.startsWith('The attached props'))return 'props';
  if(!says?.startsWith('A file the model was prepared from'))return null;
  if(of)return of==='the added garment'?'garment':'props';
  return props.length?'props':clothing?.enabled&&clothing.source?'garment':null;
}
export interface PreparedRefusal {
  /** The place that `reason` is about, where it is not on this page. */place:ChosenPlace|null;
  /** The number of the attached prop it is about, where the check says it. */prop?:string;
  /** The moving parts, the fit or the gun changed since the model was prepared. */choices:boolean;
  action:RefusalAction;title:string;
  /** Why, and what the main button does, in the interface language. `earlier`: the model was also made by an earlier version
   * (`useEarlierVersion`), which is said in place of what the button does where there is a reason to give. */text:(t:typeof shown,earlier?:boolean)=>string;
}
/** What the app says of a file that is there and is of another kind (Rust `intake.rs`). */
export const isOtherKind=(error:unknown)=>typeof error==='object'&&error!==null&&'message' in error&&error.message==='Unsupported file or folder';
/** Every sentence the page can tell apart; for any other the check's own sentence is the reason. */
export const refusalOf=(message:string)=>{
  const of=OF.exec(message)?.[1],whose=of&&(of==='the added garment'?'garment':'prop');
  return REFUSALS.find(known=>message.includes(known.says)&&(!known.of||known.of===whose));
};

/** Why the project's model in use has to be prepared again. Null without a project, until the check has answered for the
 * project as it is now, and when it passes or gives no answer. `answer`: the check's for that project; `source`: the model file as the page has it. */
export function usePreparedRefusal(project:Project|null,source:string,{check,waiting}:HandoffAnswer):PreparedRefusal|null{
  const refusal=waiting||!project?null:handoffRefusal(check);
  const known=refusal?refusalOf(refusal.message):undefined,way:Way=refusal&&!known?'choices':known?.way??'prepare';
  const gun=typeof project?.preparation_options.weapon_source==='string'?project.preparation_options.weapon_source:'';
  // Reading the model again needs its files: a missing one is chosen first.
  const reads=Boolean(refusal)&&way==='read',asked=JSON.stringify([source,gun]);
  const [missing,setMissing]=useState<{asked:string;file:'model'|'gun'|null;/** It is there, but of a kind that cannot be used. */bad?:boolean}|null>(null);
  useEffect(()=>{
    if(!reads)return;
    let live=true;
    const wrong=(path:string)=>Promise.resolve().then(()=>api.validateAssetPath(path,'weapon')).then(()=>null,(error:unknown)=>({bad:isOtherKind(error)}));
    void (async()=>{
      const model=source?await wrong(source):{bad:false},gunFile=!model&&gun?await wrong(gun):null;
      if(live)setMissing({asked,file:model?'model':gunFile?'gun':null,bad:(model??gunFile)?.bad});
    })();
    return ()=>{live=false;};
  },[reads,asked,check]);// eslint-disable-line react-hooks/exhaustive-deps
  if(!refusal)return null;
  const bad=reads&&missing?.asked===asked&&missing.bad,file=reads?source?missing?.asked===asked?missing.file:null:'model':null,action:RefusalAction=file??way,choices=known?.reason===null||known?.choice===true;
  return {place:placeOf(project!,known?.says,OF.exec(refusal.message)?.[1]),prop:OF.exec(refusal.message)?.[2],choices,action,title:choices?CHOICES_CHANGED.title:PREPARE_AGAIN.title,text:(t,earlier=false)=>{
    // A gun file that is not there did not change: only that is said.
    const reason=action==='gun'&&known?.says.startsWith('The gun file ')?'':known?known.reason&&t(known.reason,{file:PATH.exec(refusal.message)?.[1]??'',number:OF.exec(refusal.message)?.[2]??''}):shownBackendMessage(refusal.message,refusal.translations);
    const next=action==='choices'?'':action==='prepare'?t(CHOICES_CHANGED.text,{prepare:t(BUTTON_NAMES.prepareModel)})
      :action==='read'?t(PREPARE_AGAIN.read,{prepare:t(BUTTON_NAMES.prepareAutomatically)})
      :action==='gun'?t(bad?PREPARE_AGAIN.badGun:PREPARE_AGAIN.noGun):source?t(bad?PREPARE_AGAIN.badModel:PREPARE_AGAIN.noModel):t(PREPARE_AGAIN.unknownModel);
    if(earlier&&!known?.says.includes('older version'))return nextSentence(reason||next,t(PREPARE_AGAIN.earlier));
    return reason&&next?nextSentence(reason,next):reason||next;
  }};
}
