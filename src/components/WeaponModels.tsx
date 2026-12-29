// i18n-area: appearance
import { useState } from 'react';
import { saveFor } from '../dialogs';
import { api, basename, type WeaponModel } from '../api';
import type { Project, VariantChoices } from '../models';
import { Check } from './CustomizationPages';
import { FilePathInput } from './FilePathInput';
import { characterGunTurn } from '../preparation/recordedTurn';
import { Explain, useExplanations } from '../studio/Explanations';
import { m, tp, useT } from '../i18n';

export const weaponLike=(path:string)=>/weapon|gun|pistol|rifle|shotgun|revolver|smg|blaster|launcher|cannon|wpn|firearm/i.test(basename(path))||/\/weapons\//i.test(path);

/** Heroes whose gun is a separate model: build that model from the character file, or from a separate gun file, in its own project. */
export function WeaponModels({project,variants,change,disabled,fail}:{project:Project;variants:VariantChoices[];change:(variants:VariantChoices[])=>void;disabled:boolean;fail:(title:string,error:unknown)=>void}){
  const t=useT();
  // In Short, the "?" ends the fold's first line (Take the gun from) instead of standing alone.
  const [level]=useExplanations(),short=level==='short';
  const options=project.preparation_options as Record<string,unknown>;
  // The Gun tab's gun file, when set, is the natural source of the weapon project.
  const parentGunFile=typeof options.weapon_source==='string'?options.weapon_source:'';
  const [found,setFound]=useState<WeaponModel[]|null>(null),[path,setPath]=useState(''),[working,setWorking]=useState(false);
  const [gunSource,setGunSource]=useState<'character'|'file'>(parentGunFile?'file':'character'),[gunFile,setGunFile]=useState(parentGunFile);
  const rows=variants.map((row,index)=>({row,index})).filter(({row})=>weaponLike(row.model??''));
  async function discover(){setWorking(true);try{const list=await api.discoverWeaponModels(project);setFound(list);if(list.length&&!path)setPath(list[0].path);}catch(error){fail(m('Weapon models could not be listed'),error);}finally{setWorking(false);}}
  async function create(model:string){
    setWorking(true);
    try{
      const draft=(await api.newProject()).project;
      const child=await api.selectHero({...draft,name:Array.from(`${project.name||'character'}_weapon`).slice(0,41).join('')},model);
      // A gun file is the whole source: the character's gun choice and scene choices name other objects.
      const fromFile=gunSource==='file',turn=await characterGunTurn(project,fromFile?gunFile:undefined);
      const prepared:Project={...child,model_input_mode:'weapon',preparation_source:fromFile?gunFile:project.preparation_source,
        preparation_options:fromFile?{}:{...(options.weapon?{weapon:{...(options.weapon as object),enabled:true,action:'replace'}}:{}),...(options.scene?{scene:options.scene as Project['preparation_options'][string]}:{}),...(turn?{source_rotation:turn}:{})},
        vpk_number:project.vpk_number,install:false,compile_model:true,build_vpk:true};
      const file=await saveFor('project',{title:t('Save the weapon project'),defaultPath:`${prepared.name}.dmb.json`,filters:[{name:'Deadlock Mod Builder project',extensions:['json']}]});
      if(!file)return;
      const saved=await api.saveProject(file,prepared);
      change([...variants,{enabled:true,model,project:saved.path??file}]);
    }catch(error){fail(m('The weapon project could not be created'),error);}
    finally{setWorking(false);}
  }
  const busy=disabled||working;
  const aboutWeapon=<Explain label={t('Weapon model')}><p className="hint">{t('Some heroes carry their gun as a separate model. To replace it with your gun, create a weapon project for that model: it uses your character file or a separate gun file, keeps only the gun and fits it to the original gun\'s grip, barrel and size. It is built into this mod together with the character. Open the new project afterwards and prepare its model once on Prepare model.')}</p></Explain>;
  return <details className="technical prep-weapon-models"><summary>{tp(rows.length,{other:'Weapon model ({count})'})}</summary>
    {!short&&aboutWeapon}
    <fieldset className="prep-weapon-actions" disabled={busy}><legend>{t('Take the gun from')}{short&&aboutWeapon}</legend>
      <label className="checkbox checkbox-line"><input type="radio" name="weapon-gun-source" checked={gunSource==='character'} onChange={()=>setGunSource('character')}/>{project.preparation_source?t('The character file ({file})',{file:basename(project.preparation_source)}):t('The character file')}</label>
      <label className="checkbox checkbox-line"><input type="radio" name="weapon-gun-source" checked={gunSource==='file'} onChange={()=>setGunSource('file')}/>{t('A separate gun file (Blender, FBX, glTF or MMD)')}</label>
    </fieldset>
    {gunSource==='file'&&<FilePathInput label={t('Gun file')} name="Gun file" kind="weapon" value={gunFile} update={setGunFile} disabled={busy} fail={fail}/>}
    <div className="row"><button disabled={busy} onClick={()=>void discover()}>{t('Find this hero\'s weapon models')}</button></div>
    {found&&(found.length?<div className="field"><label htmlFor="weapon-model-choice">{t('Weapon model')}</label><select id="weapon-model-choice" value={path} disabled={busy} onChange={event=>setPath(event.target.value)}>{found.map(item=><option key={item.path} value={item.path}>{item.label} — {item.path}</option>)}</select></div>
      :<p className="hint">{t('No separate weapon model was found next to this hero. Its gun is probably part of the hero model: use the Gun tab in Prepare model instead.')}</p>)}
    <label className="field">{t('Or enter a weapon model path')}<input value={path} disabled={busy} placeholder="models/…/weapon.vmdl" onChange={event=>setPath(event.target.value.trim())}/></label>
    <div className="row"><button disabled={busy||!/\.vmdl(_c)?$/i.test(path)||(gunSource==='file'&&!gunFile)} onClick={()=>void create(path.replace(/_c$/i,''))}>{t('Create weapon project')}</button></div>
    {rows.map(({row,index})=><div className="asset-editor" key={index}>
      <div className="section-heading"><Check label={t('Build weapon model {name}',{name:basename(row.model??'')})} value={row.enabled??true} onChange={enabled=>change(variants.map((v,i)=>i===index?{...v,enabled}:v))} disabled={busy}/><button className="tertiary" disabled={busy} onClick={()=>change(variants.filter((_,i)=>i!==index))}>{t('Remove')}</button></div>
      <p className="path mono">{row.model}</p>
      <FilePathInput label={t('Weapon project for {name}',{name:basename(row.model??'')})} name={`Weapon project for ${basename(row.model??'')}`} kind="variant_project" value={row.project??''} update={project=>change(variants.map((v,i)=>i===index?{...v,project}:v))} disabled={busy} fail={fail}/>
    </div>)}
  </details>;
}
