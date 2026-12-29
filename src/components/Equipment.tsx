// i18n-area: appearance
import { useState } from 'react';
import { useAskedRow } from '../askedRow';
import type { EquipmentMesh, ModelSummary, Project, PropChoices, VariantChoices } from '../models';
import { Check, SelectField, changeCustomization } from './CustomizationPages';
import { NumberField } from './MaterialEditor';
import { FilePathInput } from './FilePathInput';
import { isFileGone, useGoneFiles } from '../extras/goneFiles';
import { HeroPicker } from './HeroPicker';
import { StudioCard } from '../studio/Studio';
import { Explain, useExplanations } from '../studio/Explanations';
import { StudioWarning } from '../studio/StudioGrammar';
import { weaponLike } from './WeaponModels';
import { m, mc, tc, useT } from '../i18n';

type Props={project:Project;update:(project:Project)=>void;disabled:boolean;fail:(title:string,error:unknown)=>void;summary:ModelSummary|null};
const HANDLING=[["keep",m('Keep original')],["hide",m('Hide')],["replace",m('Replace with prepared meshes')]] as const;
const SHORT={keep:mc('accessory handling','Keep'),hide:mc('accessory handling','Hide'),replace:mc('accessory handling','Replace')} as const;
/** A prop's position and rotation fields, by axis, with the prop's number. */
const VECTOR_LABELS:Record<'translation'|'rotation',readonly [string,string,string]>={
  translation:[m('Position X ({index})'),m('Position Y ({index})'),m('Position Z ({index})')],
  rotation:[m('Rotation X ({index})'),m('Rotation Y ({index})'),m('Rotation Z ({index})')],
};
/** The row label in front of a prop's three position or rotation fields. */
const VECTOR_ROW:Record<'translation'|'rotation',string>={translation:mc('prop values','Position'),rotation:mc('prop values','Rotation')};
/** The accessory rows that change something: a mesh hidden or replaced (with a mesh chosen), a prop with
 * its file, a variant model chosen; rows still empty or switched off are not counted. */
export function equipmentCount(project:Project){const equipment=project.customization.equipment??{};return (equipment.meshes??[]).filter(row=>Boolean(row.target)&&(row.action==='hide'||(row.action==='replace'&&(row.sources??[]).some(Boolean)))).length+(equipment.props??[]).filter(row=>row.enabled!==false&&Boolean(row.source)).length+(equipment.variants??[]).filter(row=>row.enabled!==false&&Boolean(row.model)&&!weaponLike(row.model??'')).length;}
/** The files of the attached props that a build would use. */
export const usedPropFiles=(project:Project)=>{const equipment=project.customization.equipment;return equipment?.enabled?(equipment.props??[]).filter(row=>row.enabled!==false).map(row=>row.source):[];};
/** The equipment rows (`customization.equipment`) change through this one function, so a weapon
 * model row the Gun tab writes and the rows here share the same object. */
export function equipmentChange(project:Project,update:(project:Project)=>void){
  const equipment=project.customization.equipment??{};
  return (values:Partial<NonNullable<Project['customization']['equipment']>>)=>update(changeCustomization(project,{equipment:{...equipment,...values}}));
}
/** A bone that Prepare model adds to the model (moving parts, breast motion, own arms). A prop is attached before they are
 * added and only to a bone of the hero, so the preparation refuses one on them. Same prefix as secondary_bones.rs and own_arms.rs. */
const addedBone=(name:string)=>/^dmb_/i.test(name);
const meshNames=(text:string)=>text.split(',').map(name=>name.trim()).filter(Boolean);
/** The prepared meshes of an accessory, typed with commas between them. What is typed stands as it is while it names the
 * saved meshes (a comma before the next name, too); leaving the field, or a change made elsewhere, shows the saved names. */
function MeshNames({names,update,disabled}:{names:readonly string[];update:(names:string[])=>void;disabled:boolean}){
  const [typed,setTyped]=useState('');
  const saved=(text:string)=>JSON.stringify(meshNames(text))===JSON.stringify(names);
  return <input disabled={disabled} value={typed&&saved(typed)?typed:names.join(', ')} onBlur={()=>setTyped('')} onChange={event=>{const text=event.target.value;setTyped(text);if(!saved(text))update(meshNames(text));}}/>;
}
/** Accessories & props: the hero's own weapons and accessories (keep, hide, or replace with your
 * prepared meshes), props attached to a bone, and alternate forms. Weapon models are on the Gun tab.
 * Three boxed sections, each with its Add button in its head; an accessory is one row, a prop a card. */
export function Equipment({project,update,disabled,fail,summary}:Props){
  const t=useT();
  const equipment=project.customization.equipment??{},meshes=equipment.meshes??[],props=equipment.props??[],variants=equipment.variants??[];
  const change=equipmentChange(project,update);
  const meshEdit=(index:number,value:Partial<EquipmentMesh>)=>change({enabled:true,meshes:meshes.map((row,i)=>i===index?{...row,...value}:row)});
  const propEdit=(index:number,value:Partial<PropChoices>)=>change({enabled:true,props:props.map((row,i)=>i===index?{...row,...value}:row)});
  const variantEdit=(index:number,value:Partial<VariantChoices>)=>change({enabled:true,variants:variants.map((row,i)=>i===index?{...row,...value}:row)});
  const forms=variants.filter(v=>!weaponLike(v.model??'')).length;
  // In Short each "?" sits at the end of the title's line it explains; in Full the text is under it.
  const [level]=useExplanations(),short=level==='short';
  const replaceNote=<Explain label={t('Replace with prepared meshes')}><p className="hint">{t('Replace uses one or more of your prepared meshes, chosen in the list beside it.')}</p></Explain>;
  const formsNote=<Explain label={t('Alternate forms')}><p className="hint">{t('A hero’s other form (a transformation, for example) uses a separate project so it keeps its own skeleton.')}</p></Explain>;
  const used=(row:(typeof props)[number])=>Boolean(equipment.enabled)&&row.enabled!==false;
  useGoneFiles(usedPropFiles(project));
  // The prop that a message names by its number.
  const [asked,setAsked]=useState('');
  useAskedRow('Attached prop',`.equipment-prop[data-prop="${asked}"]`,name=>{if(!props[Number(name)-1])return false;if(asked!==name){setAsked(name);return false;}return true;});
  const cardNote=<Explain label={t('Accessories and props')}>{t('Keep, hide, or replace accessories. Props require model preparation; alternate forms use separate projects to retain their own skeletons.')}</Explain>;
  // A section's number of rows: a count pill beside its title (a space before it keeps the heading's name readable).
  const count=(value:number)=><> <span className="equipment-count">{value}</span></>;
  const remove=(onClick:()=>void)=><button type="button" className="studio-action-box equipment-remove" disabled={disabled} onClick={onClick}>{t('Remove')}</button>;
  return <StudioCard title={t('Accessories and props')} className="equipment-card" {...(short?{actions:cardNote}:{sub:cardNote})}>
    <div className={`equipment-include ${equipment.enabled?'on':''}`}><Check label={t('Include equipment changes')} value={equipment.enabled??false} onChange={enabled=>change({enabled})} disabled={disabled}/></div>
    <div className="equipment-section">
      <div className="equipment-head"><h4>{t('Weapons and accessories')}{count(meshes.length)}</h4>{short&&meshes.length>0&&replaceNote}<button type="button" className="studio-action-box equipment-add" disabled={disabled||meshes.length>=256} onClick={()=>change({enabled:true,meshes:[...meshes,{target:'',action:'keep',sources:[],include_lods:true}]})}>{t('Add accessory change')}</button></div>
      {meshes.length>0&&<div className="equipment-body">
        {meshes.map((row,index)=>{const action=row.action??'keep';return <div className={`equipment-row equipment-accessory ${action}`} key={index}>
          <strong className="equipment-name">{t('Accessory {index}',{index:index+1})}</strong>
          <div className="segmented equipment-handling" role="radiogroup" aria-label={t('Accessory handling {index}',{index:index+1})}>{HANDLING.map(([value,label])=><button key={value} type="button" role="radio" aria-checked={action===value} title={t(label)} disabled={disabled} onClick={()=>meshEdit(index,{action:value})}>{tc('accessory handling',SHORT[value])}</button>)}</div>
          <SelectField label={t('Original mesh {index}',{index:index+1})} value={row.target??''} values={[["",t('Choose a saved original mesh…')],...[...new Set([...Object.keys(project.meshes),...(row.target?[row.target]:[])])].map(name=>[name,name] as const)]} onChange={target=>meshEdit(index,{target})} disabled={disabled}/>
          <Check label={t('Apply accessory {index} to matching detail levels',{index:index+1})} value={row.include_lods??true} onChange={include_lods=>meshEdit(index,{include_lods})} disabled={disabled}/>
          {remove(()=>change({meshes:meshes.filter((_,i)=>i!==index)}))}
          {action==='replace'&&<div className="equipment-replace"><label className="field">{t('Prepared mesh names {index}',{index:index+1})}<MeshNames names={row.sources??[]} update={sources=>meshEdit(index,{sources})} disabled={disabled}/></label><SelectField label={t('Add prepared mesh {index}',{index:index+1})} value="" values={[["",t('Choose a source mesh…')],...(summary?.meshes??[]).map(mesh=>[mesh.name,mesh.name] as const)]} onChange={name=>{if(name)meshEdit(index,{sources:[...new Set([...(row.sources??[]),name])]});}} disabled={disabled}/></div>}
        </div>;})}
        {!short&&replaceNote}
      </div>}
    </div>
    <div className="equipment-section">
      <div className="equipment-head"><h4>{t('Attached props')}{count(props.length)}</h4><button type="button" className="studio-action-box equipment-add" disabled={disabled||props.length>=64} onClick={()=>change({enabled:true,props:[...props,{enabled:true,source:'',bone:'',translation:[0,0,0],rotation:[0,0,0],scale:1}]})}>{t('Attach a prop')}</button></div>
      {props.length>0&&<div className="equipment-body">
        {props.map((row,index)=><div className={`equipment-row equipment-prop ${row.enabled===false?'off':''}`} data-prop={index+1} key={index}>
          <div className="equipment-row-head"><Check label={t('Include prop {index}',{index:index+1})} value={row.enabled??true} onChange={enabled=>propEdit(index,{enabled})} disabled={disabled}/>{remove(()=>change({props:props.filter((_,i)=>i!==index)}))}</div>
          <div className="equipment-prop-source">
            <FilePathInput label={t('Prop model {index}',{index:index+1})} name={`Prop model ${index+1}`} kind="prop" value={row.source??''} gone={used(row)&&isFileGone(row.source)} update={source=>propEdit(index,{source})} disabled={disabled} fail={fail}/>
            <SelectField label={t('Attach prop {index} to bone',{index:index+1})} value={row.bone??''} values={[["",t('Choose a model bone…')],...[...new Set([...(summary?.bones??[]).filter(name=>!addedBone(name)),...(row.bone?[row.bone]:[])])].map(name=>[name,name] as const)]} onChange={bone=>propEdit(index,{bone})} disabled={disabled}/>
          </div>
          {addedBone(row.bone??'')&&<StudioWarning>{t('Prepare model added the bone {bone} itself, so a prop cannot be attached to it. Choose one of the hero’s own bones.',{bone:row.bone??''})}</StudioWarning>}
          <div className="equipment-xyz">
            {(['translation','rotation'] as const).map(key=><div className="vector-fields" key={key}><span className="equipment-xyz-label" aria-hidden="true">{tc('prop values',VECTOR_ROW[key])}</span>{[0,1,2].map(axis=><NumberField key={axis} label={t(VECTOR_LABELS[key][axis],{index:index+1})} value={row[key]?.[axis]??0} min={-100000} max={100000} step={.1} update={value=>{const vector:[number,number,number]=[...(row[key]??[0,0,0])];vector[axis]=value;propEdit(index,{[key]:vector});}} disabled={disabled}/>)}</div>)}
            <div className="vector-fields"><span className="equipment-xyz-label" aria-hidden="true">{tc('prop values','Scale')}</span><NumberField label={t('Prop scale {index}',{index:index+1})} value={row.scale??1} min={.0001} max={10000} step={.0001} update={scale=>propEdit(index,{scale})} disabled={disabled}/></div>
          </div>
        </div>)}
      </div>}
    </div>
    <div className="equipment-section">
      <div className="equipment-head"><h4>{t('Alternate forms')}{count(forms)}</h4>{short&&formsNote}<button type="button" className="studio-action-box equipment-add" disabled={disabled||variants.length>=16} onClick={()=>change({enabled:true,variants:[...variants,{enabled:true,model:'',project:''}]})}>{t('Add alternate form')}</button></div>
      <div className="equipment-body">
        {variants.map((row,index)=>weaponLike(row.model??'')?null:<div className="equipment-row equipment-form" key={index}><div className="equipment-row-head"><Check label={t('Include alternate form {index}',{index:index+1})} value={row.enabled??true} onChange={enabled=>variantEdit(index,{enabled})} disabled={disabled}/>{remove(()=>change({variants:variants.filter((_,i)=>i!==index)}))}</div><p className="path mono">{row.model||t('No alternate model selected')}</p><HeroPicker current={row.model??''} disabled={disabled} select={hero=>variantEdit(index,{model:hero.path})} fail={fail}/><FilePathInput label={t('Project for alternate form {index}',{index:index+1})} name={`Project for alternate form ${index+1}`} kind="variant_project" value={row.project??''} update={path=>variantEdit(index,{project:path})} disabled={disabled} fail={fail}/></div>)}
        {!short&&formsNote}
      </div>
    </div>
  </StudioCard>;
}
