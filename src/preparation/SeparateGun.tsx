// i18n-area: prepare
import { lazy, Suspense, useEffect, useMemo, useRef, useState } from 'react';
import { m, useT } from '../i18n';
import { shownHero } from '../i18n/gameNames';
import { T } from '../i18n/T';
import { nextSentence } from './models';
import { api, basename, errorText, type WeaponModel } from '../api';
import type { JsonValue, Project, VariantChoices } from '../models';
import { changeCustomization } from '../components/customization';
import { characterGunTurn } from './recordedTurn';
import { weaponLike } from '../components/WeaponModels';
import { SelectField } from '../components/CustomizationPages';
import type { PreparationAnalysis, PreparationOptions, WeaponChoice, WeaponPreview } from './models';
import { adjustments, nudge, previewShapes, withAdjustments, type Nudge } from './gun';
import { pathKey } from '../paths';
const WeaponViewport=lazy(()=>import('./WeaponViewport'));
type Operate=(label:string,operation:()=>Promise<void>,cancel?:boolean)=>Promise<unknown>;
const asOptions=(options:PreparationOptions)=>JSON.parse(JSON.stringify(options)) as Record<string,JsonValue>;

export interface SeparateGunProps {
  project:Project;analysis:PreparationAnalysis;options:PreparationOptions;busy:boolean;operate:Operate;
  change:(values:Partial<PreparationOptions>)=>void;
  /** Where this project is saved; the gun project is saved next to it. */
  projectPath?:string|null;
  /** Saves this project first (when it was never saved); resolves to its path. */
  saveProject?:()=>Promise<string|undefined>;
  /** Replaces the whole project (to link the gun project into the mod). */
  updateProject:(project:Project)=>void;
}

/** The gun project file beside this project: Name.dmb.json -> Name.gun-<model>.dmb.json. */
export function gunProjectPath(parent:string,model:string){
  const slash=Math.max(parent.lastIndexOf('/'),parent.lastIndexOf('\\'));
  const folder=parent.slice(0,slash+1),stem=parent.slice(slash+1).replace(/\.dmb\.json$/i,'').replace(/\.json$/i,'');
  const gun=basename(model).replace(/\.vmdl(_c)?$/i,'').replace(/[^A-Za-z0-9_-]+/g,'_');
  return `${folder}${stem}.gun-${gun}.dmb.json`;
}

/** Whether two paths name the same gun model: a typed one can have other letters or the compiled ending. */
const sameGun=(a:string|undefined,b:string|undefined)=>{const key=(path='')=>path.replace(/\\/g,'/').replace(/_c$/i,'').toLowerCase();return key(a)===key(b);};

/** Whether `linked` is a gun project made beside ANOTHER project file (its `gunProjectPath`): a copy that Save as
 * made before it left the gun project behind still links the first project's. It is never prepared again or saved
 * over from here; this project makes its own beside its file. A weapon project with a name of the user's own is
 * not such a file. */
export function gunProjectOfAnother(linked:string,parent:string){
  if(!/\.gun-[^\\/]*\.dmb\.json$/i.test(linked))return false;
  const prefix=gunProjectPath(parent,'x.vmdl').replace(/x\.dmb\.json$/,'');
  return !pathKey(linked).startsWith(pathKey(prefix));
}

/** Where the gun project of `parent` is written, and which gun project it starts from.
 * `file`: never a file another project uses. Its own (linked here, made beside this project or not linked by any
 * other project) is prepared again in place. `from`: a linked weapon project with a name of the user's own that
 * another project links too (`linkedBy`): it stays as it is, and this project goes on with a copy of it. */
export async function gunProjectFile(linked:string|undefined,parent:string,model:string,linkedBy:(file:string)=>Promise<string[]>):Promise<{file:string;own:boolean;from?:string}>{
  const beside=linked!==undefined&&/\.gun-[^\\/]*\.dmb\.json$/i.test(linked);
  if(linked!==undefined&&!gunProjectOfAnother(linked,parent)&&(beside||!(await linkedBy(linked)).length))return {file:linked,own:true};
  const first=gunProjectPath(parent,model),from=linked!==undefined&&!beside?linked:undefined;
  let file=first;
  for(let count=2;(await linkedBy(file)).length;count++)file=first.replace(/\.dmb\.json$/,`-${count}.dmb.json`);
  return {file,own:false,from};
}

/** The opened gun project; applied: its gun choice when last converted. */
type Session={path:string;project:Project;analysis:PreparationAnalysis;applied:string};

/** Heroes whose gun is a separate model: "use my gun" makes that model from your gun in a linked gun project. */
export function SeparateGun({project,options,busy,operate,projectPath,saveProject,updateProject}:SeparateGunProps){
  const t=useT();
  // `english` names the operations (their labels stay English); `hero` is only shown.
  const english=project.hero_name||basename(project.original_model).replace(/\.vmdl(_c)?$/,''),hero=shownHero(project.hero_name)||english;
  const variants=project.customization.equipment?.variants??[];
  const linked=variants.find(v=>weaponLike(v.model??'')&&v.project);
  // A copy made by Save as keeps which gun model it replaced, without the first project's gun project.
  const left=variants.find(v=>weaponLike(v.model??'')&&!v.project);
  const [models,setModels]=useState<WeaponModel[]|null>(null),[model,setModel]=useState(linked?.model??left?.model??'');
  const [session,setSession]=useState<Session|null>(null);
  const [preview,setPreview]=useState<{key:string;value?:WeaponPreview;error?:string}|null>(null);
  const asked=useRef(false);
  const gunFile=options.weapon_source??'';
  async function discover(){await operate(`Could not find ${english}'s gun model`,async()=>{const list=await api.discoverWeaponModels(project);setModels(list);const held=list.find(found=>sameGun(found.path,model))??(model?undefined:list[0]);if(held)setModel(held.path.replace(/_c$/i,''));});}
  useEffect(()=>{if(!asked.current&&!busy&&!linked&&models===null){asked.current=true;void discover();}},[busy]);// eslint-disable-line react-hooks/exhaustive-deps
  /** Prepare (or prepare again) the gun project and link it; your gun is left off the character's body. */
  async function prepare(adjusted?:WeaponChoice){
    if(!model)return;
    await operate(`${english}'s gun model could not be made from your gun`,async()=>{
      let parentPath=projectPath??undefined;
      if(!parentPath)parentPath=await saveProject?.();
      if(!parentPath)throw new Error('Save your project first, so the gun project can be saved next to it.');
      // This project's own gun project is prepared again in place; one of another project is never written.
      const parent=parentPath;
      const {file:path,own:ownGun,from}=await gunProjectFile(linked&&sameGun(linked.model,model)&&linked.project?linked.project:undefined,parent,model,file=>api.projectLinkedBy(file,parent));
      let existing=ownGun||from?(await api.openProject(from??path).catch(()=>null))?.project:null;
      if(from&&existing)existing=(await api.saveProjectAs(path,existing,from)).document.project;
      let child=existing??await api.selectHero({...(await api.newProject()).project,name:Array.from(`${project.name||'character'}_gun`).slice(0,41).join('')},model);
      const source=gunFile||project.preparation_source;
      const turn=await characterGunTurn(project,gunFile,options);
      child={...child,model_input_mode:'weapon',preparation_source:source,preparation_options:gunFile?{}:asOptions({scene:options.scene,source_rotation:turn}),vpk_number:project.vpk_number,install:false,compile_model:true,build_vpk:true};
      const childAnalysis=await api.preparationInspect(child,source,turn??[0,0,0]);
      const candidates=childAnalysis.analysis.weapons??[];
      // The gun the character uses (its own gun) or the gun file's (right-hand) gun.
      const own=options.weapon?.objects;
      const suggested=childAnalysis.weapon_suggestion??undefined;
      const objects=!gunFile&&own?.length&&candidates.some(c=>c.objects.length===own.length&&c.objects.every(n=>own.includes(n)))?own:suggested?.objects;
      if(!objects?.length)throw new Error('No gun was found to make the gun model from. Check that your gun is a visible mesh.');
      const previous=(existing?.preparation_options as PreparationOptions|undefined)?.weapon;
      const base:WeaponChoice={...(suggested??{}),...(adjusted??previous??{}),objects,enabled:true,action:'replace'};
      const childOptions:PreparationOptions={...(child.preparation_options as PreparationOptions),weapon:base,reviewed:true};
      child={...child,preparation_options:asOptions(childOptions)};
      const issues=await api.preparationReview(child,childAnalysis,childOptions);
      if(issues.length)throw new Error(issues.map(i=>i.message).join('\n'));
      const result=await api.preparationConvert(child,childAnalysis,childOptions,false);
      const accepted=await api.preparationAccept(child,result);
      const saved=await api.saveProject(path,accepted);
      setSession({path:saved.path??path,project:saved.project,analysis:childAnalysis,applied:JSON.stringify((saved.project.preparation_options as PreparationOptions).weapon)});
      // Link it into this mod, and leave your gun off the character's body.
      const equipment=project.customization.equipment??{};
      const others=(equipment.variants??[]).filter(v=>!sameGun(v.model,model));
      const variant:VariantChoices={enabled:true,model,project:saved.path??path};
      const weapon=options.weapon?.objects?.length?{...options.weapon,enabled:true,action:'remove' as const}:options.weapon;
      updateProject(changeCustomization({...project,preparation_options:asOptions({...options,weapon,reviewed:false})},{equipment:{...equipment,enabled:true,variants:[...others,variant]}}));
    },true);
  }
  async function resume(){
    if(!linked?.project)return;
    await operate(m('The gun project could not be opened'),async()=>{
      const document=await api.openProject(linked.project!);
      const resumed=await api.preparationResume(document.project);
      setSession({path:linked.project!,project:document.project,analysis:resumed.analysis,applied:JSON.stringify((document.project.preparation_options as PreparationOptions).weapon)});
    },true);
  }
  function unlink(){
    const equipment=project.customization.equipment??{};
    updateProject(changeCustomization(project,{equipment:{...equipment,variants:(equipment.variants??[]).filter(v=>v!==linked)}}));
    setSession(null);
  }
  // Fit preview of the gun project, live while adjusting (applied with "Apply changes").
  const choice=(session?.project.preparation_options as PreparationOptions|undefined)?.weapon;
  const key=JSON.stringify([choice,session?.path]);
  useEffect(()=>{
    if(!session||!choice)return;
    let current=true;
    const timer=window.setTimeout(()=>{api.preparationWeaponPreview(session.project,session.analysis,session.project.preparation_options as PreparationOptions).then(value=>{if(current)setPreview({key,value});}).catch(error=>{if(current)setPreview(last=>({key,error:errorText(error),value:last?.value}));});},300);
    return ()=>{current=false;window.clearTimeout(timer);};
  },[key]);// eslint-disable-line react-hooks/exhaustive-deps
  const shown=preview?.key===key?preview:null;
  // The last result stays on screen while the next one is computed.
  const shownValue=session&&choice?preview?.value:undefined;
  const shapes=useMemo(()=>session&&choice?previewShapes(session.analysis,choice,'weapon_model'):undefined,[session?.analysis,JSON.stringify(choice?.objects)]);// eslint-disable-line react-hooks/exhaustive-deps
  const adjust=(change:Nudge)=>{if(!session||!choice)return;const next=withAdjustments(choice,'right',nudge(adjustments(choice,'right'),change));setSession({...session,project:{...session.project,preparation_options:asOptions({...(session.project.preparation_options as PreparationOptions),weapon:next})}});};
  const pending=Boolean(session&&choice&&session.applied!==JSON.stringify(choice));
  const button=(label:string,change:Nudge)=><button type="button" className="prep-secondary" disabled={busy} onClick={()=>adjust(change)}>{label}</button>;
  const makes=gunFile?t("The app makes {hero}'s gun model from the gun in {file}, fits it to the original gun's grip, barrel and size, and builds it into the same mod.",{hero,file:basename(gunFile)})
    :t("The app makes {hero}'s gun model from the gun in your character file, fits it to the original gun's grip, barrel and size, and builds it into the same mod.",{hero});
  return <div className="prep-separate-gun">
    {linked?<div className="prep-gun-linked" role="status">
      <p><T text="<strong>Your gun replaces {hero}'s gun model ({model}).</strong> It is made in a linked gun project ({project}) and built into this mod together with the character. Your gun is left off the character's body." values={{hero,model:basename(linked.model??''),project:basename(linked.project??'')}}/></p>
      <div className="row"><button className="prep-secondary" disabled={busy} onClick={()=>void (session?prepare(choice):resume())}>{session?t('Make it again'):t('Adjust the fit')}</button><button className="prep-quiet" disabled={busy} onClick={unlink}>{t("Stop replacing {hero}'s gun",{hero})}</button></div>
    </div>:<>
      {models&&models.length>1&&<SelectField label={t("{hero}'s gun model",{hero})} value={model} values={models.map(found=>[found.path.replace(/_c$/i,''),`${found.label} — ${found.path}`] as const)} disabled={busy} onChange={setModel}/>}
      {models&&!models.length&&<p className="hint">{t('No separate gun model was found for {hero} in the game files, so the gun cannot be replaced. You can leave your gun out or keep it in the hand in Advanced.',{hero})}</p>}
      <div className="row"><button className="prep-primary" disabled={busy||!model} onClick={()=>void prepare()}><T text="Use my gun instead of {hero}'s <em>recommended</em>" values={{hero}} tags={{em:chunk=><em className="prep-recommended">{chunk}</em>}}/></button>{models===null&&<button className="prep-secondary" disabled={busy} onClick={()=>void discover()}>{t("Find {hero}'s gun model",{hero})}</button>}</div>
      <p className="hint">{projectPath?makes:nextSentence(makes,t('Your project is saved first, so the gun project can be saved next to it.'))}</p>
    </>}
    {session&&choice&&<div className="prep-weapon-fit">
      {shown?.error?<p className="hint" role="alert">{t('The fit could not be previewed: {error}',{error:shown.error})}</p>:shownValue?<Suspense fallback={<p>{t('Loading the 3D preview…')}</p>}><WeaponViewport preview={shownValue} shapes={shapes}/></Suspense>:<div className="prep-weapon-viewport prep-weapon-loading"><p>{t('Fitting your gun…')}</p></div>}
      <div className="prep-gun-adjust" role="group" aria-label={t('Adjust the gun model')}>
        <div className="prep-gun-adjust-row">{button(t('Flip direction'),{kind:'flip'})}{button(t('Turn ⟲ 90°'),{kind:'turn',degrees:-90})}{button(t('Turn ⟳ 90°'),{kind:'turn',degrees:90})}{button(t('Smaller'),{kind:'size',factor:1/1.1})}{button(t('Bigger'),{kind:'size',factor:1.1})}{button(t('Reset'),{kind:'reset'})}</div>
      </div>
      <div className="row"><button className="prep-primary" disabled={busy||!pending} onClick={()=>void prepare(choice)}>{t("Apply changes to {hero}'s gun model",{hero})}</button>{pending&&<span className="hint">{t('Your adjustments are shown in the preview; Apply makes the gun model again with them.')}</span>}</div>
    </div>}
  </div>;
}
