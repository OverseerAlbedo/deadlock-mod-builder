// i18n-area: prepare
import { useEffect, useRef, useState } from 'react';
import { m, useT } from '../i18n';
import { api, errorText } from '../api';
import type { JsonValue, Project } from '../models';
import { shownReason } from '../components/Notifications';
import { OpenSettings } from '../components/OpenSettings';
import { Section } from '../components/Primitives';
import { isFileOf } from './madeWith';
import { isOtherKind } from './choicesChanged';
import { askHandoff, handoffRefusal, useHandoffAnswer } from '../build/handoffState';
import { openFor } from '../dialogs';
import { extensions } from '../components/FilePathInput';
import { BUTTON_NAMES, PREPARE_AGAIN } from './pageNames';
import { isAppCopy } from './sameModel';
import { ordered } from './conversionChoices';
import { settledChoice, withAutomaticSkin } from './gun';
import { pathKey, samePath, WeaponPanel, weaponDefaults } from './WeaponPanel';
import type { SeparateGunProps } from './SeparateGun';
import type { PreparationAnalysis, PreparationOptions, Vec3 } from './models';
import { turnChanged, turnsOf } from './modelTurn';
import { checkMissing } from './checkMissing';
import { gunChoiceOptions } from './secondary-bones';
import { motionForKept } from './savedChoices';
type Operate=(label:string,operation:()=>Promise<void>,cancel?:boolean)=>Promise<unknown>;
const asOptions=(options:PreparationOptions)=>JSON.parse(JSON.stringify(options)) as Record<string,JsonValue>;
/** The gun choices as a conversion reads them (`settledChoice`), to compare with those the prepared model was made with. */
const gunOf=(options:PreparationOptions)=>JSON.stringify(ordered([options.weapon?settledChoice(options.weapon):null,pathKey(options.weapon_source??'')]));
/** The start of the refusal of a conversion whose check is of another model file (Rust `provenance.rs MODEL_FILE_NOT_CHECKED`). */
const MODEL_FILE_NOT_CHECKED='The model file changed since the model was checked';
/** What the saved-model check says of another model file, before any other comparison (Rust `choices.rs MODEL_FILE_CHANGED`). */
const ANOTHER_MODEL_FILE='The model file or its preparation mode changed since this model was prepared';
/** What it says of a gun file whose content is another one, or that is not there (Rust `provenance.rs check_weapon_file_read`). */
const GUN_FILE_CHANGED=['The gun file changed since the model was checked','The gun file is not where it was when the model was checked'];
/** Whether a conversion from `analysis` compares the content of `file`: only with the proof of the checked file, and never for
 * the app's own copies (Rust `provenance.rs not_the_checked_file`). */
const comparable=(file:string,analysis:PreparationAnalysis)=>Boolean(analysis.source_files?.some(proof=>proof.relative===''))&&!isAppCopy(file)&&!isAppCopy(analysis.source_original);
/** Reopened preparations by report path, so returning to this step does not read them again. */
const opened=new Map<string,{analysis:PreparationAnalysis;turns:readonly Vec3[];applied:readonly string[];unproven:string;/** The gun choices whose check failed. */unasked:string}>();

/** Step 3: the gun of a prepared model, changed and applied here (the model is prepared again in one click). */
export function WeaponsSection({project,update,busy,operate,refreshPreview,openPreparation,separate}:{
  project:Project;update:(project:Project)=>void;busy:boolean;operate:Operate;
  /** Reload the 3D preview of the prepared model after the gun changed. */refreshPreview?:()=>void;
  /** Go to Prepare model and prepare again (a new gun file needs a new inspection). */openPreparation:()=>void;
  separate?:Omit<SeparateGunProps,'project'|'analysis'|'options'|'busy'|'operate'|'change'|'updateProject'>;
}){
  const t=useT();
  const updateRef=useRef(update);updateRef.current=update;
  const [analysis,setAnalysis]=useState<PreparationAnalysis|null>(null),[turns,setTurns]=useState<readonly Vec3[]>([]),[applied,setApplied]=useState<readonly string[]>([]),/** What the backend refused the reading with. */
    [failure,setFailure]=useState<unknown>(null);
  // The saved preparation has no check of its model file: only Prepare model makes one.
  const [gone,setGone]=useState(false);
  // The gun choices that nothing the saved-model check read speaks against, while it left files unread: no change is offered for them.
  const [unproven,setUnproven]=useState('');
  // The gun choices whose saved-model check failed: a change is offered for them, and the check is asked again.
  const [unasked,setUnasked]=useState('');
  // The model file that the review or the conversion stopped at, because the open check is of another one.
  const [unchecked,setUnchecked]=useState('');
  const options=project.preparation_options as PreparationOptions;
  const report=project.preparation_report;
  const loaded=useRef('');
  async function load(){
    if(!report)return;
    loaded.current=report;setGone(false);
    const known=opened.get(report);
    if(known){setAnalysis(known.analysis);setTurns(known.turns);setApplied(known.applied);setUnproven(known.unproven);setUnasked(known.unasked);setFailure(null);return;}
    await operate(m('The saved preparation could not be opened'),async()=>{
      try{
        const value=await api.preparationResume(project);
        // The gun of the model in use: a saved change that was not applied still waits. Choices that read otherwise can prepare
        // the same, which the saved-model check knows.
        const turns=turnsOf(value),now=gunOf(options);const applied=[value.made_with?gunOf(value.made_with.options):now];
        const check=applied[0]===now?null:await Promise.resolve().then(()=>api.preparationHandoffCheck(project)).catch(()=>null);
        if(check?.state==='passes')applied.push(now);
        const unproven=check?.state==='unread'?now:'';setUnproven(unproven);
        const unasked=applied[0]!==now&&!check?now:'';setUnasked(unasked);
        opened.set(report,{analysis:value.analysis,turns,applied,unproven,unasked});
        setAnalysis(value.analysis);setTurns(turns);setApplied(applied);setFailure(null);
      }catch(error){if(checkMissing(error)){setGone(true);return;}setFailure(error??'');throw error;}
    },true);
  }
  useEffect(()=>{if(report&&loaded.current!==report&&!busy){setAnalysis(null);void load();}},[report,busy]);// eslint-disable-line react-hooks/exhaustive-deps
  // Where the project names another path, the saved-model check compares the file as a conversion would: the card then says it
  // before the user asks for a conversion that is refused.
  const named=project.preparation_source,elsewhere=Boolean(report&&analysis&&!busy&&!isFileOf(named,analysis)&&comparable(named,analysis));
  useEffect(()=>{
    if(!elsewhere)return;
    return askHandoff(project,check=>{if(handoffRefusal(check)?.message.includes(ANOTHER_MODEL_FILE))setUnchecked(named);});
  },[elsewhere,named,analysis]);// eslint-disable-line react-hooks/exhaustive-deps
  // Rigid gun skinning on a gun that follows one bone by itself changes nothing in the model. Choices known only by an answer with
  // unread files are asked about as well, also where the section opens again.
  const gunNow=gunOf(options),automatic=withAutomaticSkin(options),known=applied.includes(gunNow),left=!known&&unproven===gunNow;
  const doubtful=Boolean(report&&analysis&&!busy&&!known&&(left||unasked===gunNow||automatic&&applied.includes(gunOf(automatic))));
  useEffect(()=>{
    if(!doubtful)return;
    return askHandoff(project,check=>{
      if(!check)return;
      const both=check.state==='passes'?[...applied,gunNow]:applied,open=check.state==='unread'?gunNow:'',kept=opened.get(report);
      if(kept)opened.set(report,{...kept,applied:both,unproven:open,unasked:''});
      setApplied(both);setUnproven(open);setUnasked('');
    });
  },[doubtful,gunNow]);// eslint-disable-line react-hooks/exhaustive-deps
  // A gun file edited or moved since: asked while the project has one, and again when the user comes back to the app.
  const gunFile=options.weapon_source??'',gunCheck=useHandoffAnswer(report&&analysis&&gunFile?project:null,busy).check;
  const fileChanged=Boolean(gunFile&&GUN_FILE_CHANGED.some(says=>handoffRefusal(gunCheck)?.message.includes(says))),[gunGone,setGunGone]=useState({file:'',bad:false});
  useEffect(()=>{
    if(!fileChanged)return;
    let live=true;
    void Promise.resolve().then(()=>api.validateAssetPath(gunFile,'weapon')).then(()=>({file:'',bad:false}),(error:unknown)=>({file:gunFile,bad:isOtherKind(error)})).then(gone=>{if(live)setGunGone(gone);});
    return ()=>{live=false;};
  },[fileChanged,gunFile,gunCheck]);
  if(!report)return <Section title={t('Weapons')} id="weapons"><p className="hint">{project.dmx?t('Your model was added as a ready-made DMX, so its gun is used as it is. To replace the hero\'s gun with yours, prepare your Blender, FBX or glTF model in Prepare model.'):t('Prepare your model first; then you can replace the hero\'s gun here.')}</p></Section>;
  if(gone)return <Section title={t('Weapons')} id="weapons"><p role="status">{t("The check of this model's file is missing or cannot be read (its analysis.json was moved, renamed, deleted or damaged). Click {button}: Prepare model opens, checks the file and prepares it.",{button:t('Prepare again with this model file')})}</p><div className="row"><button className="prep-primary" disabled={busy} onClick={openPreparation}>{t('Prepare again with this model file')}</button><button disabled={busy} onClick={()=>void load()}>{t('Try again')}</button></div></Section>;
  if(!analysis)return <Section title={t('Weapons')} id="weapons"><p className="hint">{failure!==null?t('The saved preparation could not be opened: {error}',{error:shownReason(failure)}):t('Opening the prepared model\'s gun…')}</p>{failure!==null&&<div className="again-or-settings"><button disabled={busy} onClick={()=>void load()}>{t('Try again')}</button><OpenSettings error={failure}/></div>}</Section>;
  const change=(values:Partial<PreparationOptions>)=>{const next={...options,...gunChoiceOptions(analysis.analysis.bones,analysis.analysis.weighted_bones,options,values)};updateRef.current({...project,preparation_options:asOptions(next),customization:motionForKept(project.customization,next)} as Project);};
  const pending=!known&&!left;
  // The same file may be spelled differently (\\?\ prefix, case, slashes).
  const needsInspection=Boolean(options.weapon_source||analysis.weapon_file)&&!samePath(options.weapon_source??'',analysis.weapon_file?.selection.source??'');
  const otherModel=unchecked!==''&&unchecked===project.preparation_source;
  // The open check is of another turn of the model file than the project's: only Prepare model can check it again.
  const turned=turnChanged(options,turns);
  const missing=fileChanged&&gunGone.file===gunFile,newGunFile=needsInspection||fileChanged;
  /** The gun file that is not where it was, chosen again. */
  async function chooseGun(){await operate(m('Could not select the gun file'),async()=>{const title=t('Gun from another file (optional)'),path=await openFor('gun-file',{title,multiple:false,directory:false,filters:[{name:title,extensions:extensions.weapon}]});if(typeof path==='string')change({weapon_source:await api.validateAssetPath(path,'weapon'),weapon:undefined,reviewed:false});});}
  /** Prepare the model again with the new gun choice (same inspection) and use it. */
  async function apply(){
    if(!analysis)return;
    await operate(m('The gun change could not be applied'),async()=>{
      const chosen={...options,reviewed:true,...(Object.keys(options.mapping_anchors??{}).length?{follow_motion_reviewed:true}:{})};
      const ready={...project,preparation_options:asOptions(chosen)} as Project;
      const issues=await api.preparationReview(ready,analysis,chosen);
      // The choices are those for the project's file: where that is not the checked one, the review compares them with the other
      // file, and Prepare model is the way on for them too.
      if(issues.length&&!isFileOf(project.preparation_source,analysis)){setUnchecked(project.preparation_source);return;}
      if(issues.length)throw new Error(issues.map(i=>i.message).join('\n'));
      let converted;
      try{converted=await api.preparationConvert(ready,analysis,chosen,false);}
      catch(error){
        // Only Prepare model can check the new file: the card says so and leads there.
        if(!errorText(error).includes(MODEL_FILE_NOT_CHECKED))throw error;
        setUnchecked(project.preparation_source);return;
      }
      let accepted;
      try{accepted=await api.preparationAccept(ready,converted);}
      catch(error){if(!checkMissing(error))throw error;setGone(true);return;}
      updateRef.current(accepted);
      const applied=[gunOf(accepted.preparation_options as PreparationOptions)];setApplied(applied);
      // The same inspection made this preparation too.
      opened.set(accepted.preparation_report,{analysis,turns,applied,unproven:'',unasked:''});
      loaded.current=accepted.preparation_report;
      refreshPreview?.();
    },true);
  }
  const shown:PreparationOptions=options.weapon?options:{...options,weapon:weaponDefaults(analysis,undefined)};
  return <section className="weapons-step" id="weapons" aria-label={t('Weapons')}>
    {/* The apply card sits under the gun summary, beside the fit preview (the shared panel's `actions`). */}
    <div className="prep-workspace"><WeaponPanel project={project} analysis={analysis} options={shown} change={change} busy={busy} operate={operate} reinspect={openPreparation} separate={separate?{...separate,updateProject:value=>updateRef.current(value)}:undefined}
      actions={(pending||newGunFile||otherModel||turned)&&<div className="prep-gun-apply" role="status"><div><strong>{otherModel?t('Your project names another model file now.'):turned?t("The model's orientation changed."):missing?t(gunGone.bad?PREPARE_AGAIN.badGun:PREPARE_AGAIN.noGun):newGunFile?t('Your gun file changed.'):t('Your gun changes are not in the model yet.')}</strong><p className="studio-note">{otherModel&&!options.weapon_source?t('Prepare model checks that file and prepares it. Your gun was part of the file before: only a gun in the new file is used.'):otherModel?t('Prepare model checks that file and prepares it with your gun.'):turned?t('Prepare model checks your model file in the new orientation and prepares it with your gun.'):newGunFile?t('The new gun file is loaded when the model is prepared again.'):t('Apply them to prepare the model again with your gun (about a minute); the preview then shows the result on your character.')}</p></div>
        {missing&&!otherModel&&!turned?<button className="prep-primary" disabled={busy} onClick={()=>void chooseGun()}>{t(BUTTON_NAMES.chooseGunFile)}</button>:otherModel||turned||newGunFile?<button className="prep-primary" disabled={busy} onClick={openPreparation}>{otherModel||turned?t('Prepare again with this model file'):t('Prepare again with this gun file')}</button>:<button className="prep-primary" disabled={busy} onClick={()=>void apply()}>{t('Apply gun changes')}</button>}</div>}/>
    </div>
  </section>;
}
