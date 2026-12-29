// i18n-area: prepare
import { Suspense, type Dispatch, type SetStateAction } from 'react';
import { useT } from '../../i18n';
import type { Project } from '../../models';
import type { PreparationAnalysis, PreparationOptions, Vec3 } from '../models';
import { NumberField } from '../../components/MaterialEditor';
import { Disclosure } from '../../components/Primitives';
import { CompactPathField } from '../../components/Paths';
import { basename } from '../../api';
import { FilePathInput } from '../../components/FilePathInput';
import { isFileGone } from '../../extras/goneFiles';
import { BUTTON_NAMES, TAB_NAMES } from '../pageNames';
import { gunMark } from '../gunMark';
import type { GltfPreview } from '../../preview/gltf-packet';
import { StudioView } from '../../studio/Studio';
import { PrepIcon, type PrepPanel } from '../PreparationChrome';
import { GltfViewport, type Operate, type PrepView } from '../preparationShared';
import { Explain } from '../../studio/Explanations';
/** The file types the model file field takes, shown next to it before a check. */
export const SOURCE_TYPES='BLEND · GLB · glTF · FBX · PMX · PMD';
// The model file field's placeholder names the formats of `sourceFormats.ts SOURCE_FORMATS_TEXT` in one whole sentence.
/** Whether a path is the app's own copy of a model file, which a prepared project names (Rust `provenance.rs not_the_checked_file`). */
const namesOwnCopy=(path:string)=>/[\\/]humanoid_preparation[\\/]/i.test(path);
/** What was the "Your model" card: the model file, the gun file (before a check; afterwards it is
 * on the Gun tab), the orientation and the three start buttons. Shown openly before a check and in
 * the top bar's "Model file & orientation" menu after it. The gun file field shows its
 * label translated and passes its English `name` for the failure titles. */
export function SourceFields({turnHeld=false,analysis,source,busy,sourceChanged,browse,options,operate,changeOptions,rotation,turnModel,project,setPanel,inspect,setView,loadPreview}:{/** The turn shown waits for a check of its file. */turnHeld?:boolean;analysis:PreparationAnalysis|null;source:string;busy:boolean;sourceChanged:(path:string)=>void;browse:()=>Promise<void>;options:PreparationOptions;operate:Operate;changeOptions:(values:Partial<PreparationOptions>)=>void;rotation:Vec3;turnModel:(turn:Vec3)=>void;project:Project;setPanel:Dispatch<SetStateAction<PrepPanel|null>>;expert:boolean;inspect:(auto?:boolean)=>Promise<void>;setView:Dispatch<SetStateAction<PrepView>>;loadPreview:(mapping?:boolean)=>Promise<void>}){
  const t=useT();
  return (
    <div className={`prep-source ${analysis?'is-inspected':''}`} id="prep-source">
      <CompactPathField label={t('Model file')} value={source} disabled={busy} update={sourceChanged} browse={browse} placeholder={t('Choose a Blender, GLB, glTF, FBX or MMD (.pmx, .pmd) file…')}/>
      {!analysis&&source&&source!==project.preparation_source&&<p className="hint" role="status">{namesOwnCopy(project.preparation_source)?t('This file is read once you check it. Until then the project keeps the model it was prepared from, also when you save.'):project.preparation_source?t('The project takes this file once it is checked. Until then it keeps {file}, also when you save.',{file:basename(project.preparation_source)}):t('The project takes this file once it is checked. Until then saving does not keep it.')}</p>}
      {!analysis&&<div className="prep-source-gun"><FilePathInput label={t('Gun from another file (optional)')} name="Gun from another file (optional)" kind="weapon" value={typeof options.weapon_source==='string'?options.weapon_source:''} gone={isFileGone(options.weapon_source)} mark={gunMark(options.weapon_source,source)} disabled={busy} fail={(title,error)=>void operate(title,async()=>{throw error;})} update={path=>changeOptions({weapon_source:path||undefined,weapon:undefined,reviewed:false})}/><span className="prep-label-mark" data-label={t('Gun from another file (optional)')}><Explain label={t('Gun from another file (optional)')}><p className="hint">{t('Only if your gun is in a separate file; it is prepared together with your character.')}</p></Explain></span></div>}
      {analysis&&<p className="hint">{t('The gun file is on the {tab} tab.',{tab:t(TAB_NAMES.weapon)})}</p>}
      <Disclosure title={t('Model orientation')} hint={rotation.some(Boolean)?t('Turned {x}, {y}, {z}° (X, Y, Z)',{x:rotation[0],y:rotation[1],z:rotation[2]}):t('Optional: turn the model before checking it (lying-down models are turned upright automatically)')}><div className="override-grid">{(['X','Y','Z'] as const).map((axis,index)=><NumberField key={axis} label={t('Source rotation {axis} (degrees)',{axis})} value={rotation[index]} min={-360} max={360} step={1} disabled={busy} update={value=>{const next=[...rotation] as Vec3;next[index]=value;turnModel(next);}}/>)}</div></Disclosure>
      {turnHeld&&<p className="hint" role="status">{t('The project takes this orientation once the model file is checked. Until then saving does not keep it.')}</p>}
      <div className="prep-source-actions"><button className="prep-primary" disabled={busy||!source||!project.original_model} onClick={()=>{setPanel(null);void inspect(true);}}><PrepIcon name="review" size={18}/>{t(BUTTON_NAMES.prepareAutomatically)}</button><button className="prep-secondary" disabled={busy||!source||!project.original_model} onClick={()=>{setPanel(null);void inspect();}}>{t(BUTTON_NAMES.loadAndCheck)}</button><button disabled={busy||!source} onClick={()=>{setView('model');void loadPreview();}}><PrepIcon name="eye" size={18}/>{t('Preview the model and animation')}</button></div>
      <p className="hint">{project.original_model?t('Checks, matches and prepares your model in one go, and stops only where a choice is needed. Your file is never changed.'):t('Choose the hero in Character & model first.')}</p>
    </div>
  );
}

/** The source preview shown before the model is checked, in the frame's view card. */
export function SourcePreview({preview,setPreview}:{preview:GltfPreview;setPreview:Dispatch<SetStateAction<GltfPreview|null>>}){
  const t=useT();
  return (
    <StudioView title={t('Source preview')} className="prep-source-preview" bar={<strong className="prep-view-title">{t('Source preview')}</strong>} barEnd={<button type="button" onClick={()=>setPreview(null)}>{t('Close source preview')}</button>}><Suspense fallback={<p className="studio-view-wait">{t('Loading source renderer…')}</p>}><GltfViewport preview={preview}/></Suspense></StudioView>
  );
}
