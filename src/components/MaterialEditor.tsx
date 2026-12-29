// i18n-area: appearance
import { useEffect, useId, useMemo, useRef, useState, type ReactNode } from 'react';
import { revealRow, useAskedRow } from '../askedRow';
import type { Texture } from 'three';
import { DecimalInput } from './DecimalInput';
import type { AppearanceMaterial, FaceLayerKind, JsonValue, Material, Project } from '../models';
import { ImagePreview } from './ImagePreview';
import { api, basename } from '../api';
import { FILE_GONE, isFileGone } from '../extras/goneFiles';
import { FilePathInput } from './FilePathInput';
import { FileName } from './Paths';
import { Check, SelectField, changeCustomization } from './CustomizationPages';
import { Section, StateLabel } from './Primitives';
import { StudioCard, type StudioTone } from '../studio/Studio';
import { StudioPlaces, type StudioPlace } from '../studio/StudioPlaces';
import { Explain, useExplanations } from '../studio/Explanations';
/** A card's explanation: under its title in Full; in Short its "?" sits at the end of the title's line. */
const cardNote=(level:string,note:ReactNode)=>level==='short'?{actions:note}:{sub:note};
import { appearanceRowIndex, changeSummary, colorValues } from '../extras/colorAdapter';
import { addSurface, colorsEdits, includeSurfaces, removeSurface, rowsFor, setSurface, SURFACE_CHANGE, SURFACE_KEYS, SURFACE_MAX, SURFACE_ON_TOP, SURFACE_START, surfaceLimit, type SurfaceKey } from './surfaceRows';
import { m, mc, tc, tp, tpc, useT } from '../i18n';
import { T } from '../i18n/T';
import { sentences } from '../build/words';

/** Two whole sentences one after the other (a space in English, none in Chinese). */

/** `whole`: only the whole part of a typed number is kept, for a value that is saved as a whole number. */
export function NumberField({label,value,update,disabled,min=0,max=1,step=.01,whole=false}:{label:string;value:number;update:(value:number)=>void;disabled:boolean;min?:number;max?:number;step?:number;whole?:boolean}){
  return <label className="number-field"><span>{label}</span><input type="number" value={value} min={min} max={max} step={step} disabled={disabled} onChange={event=>{if(event.target.value!==''&&Number.isFinite(event.target.valueAsNumber))update(whole?Math.trunc(event.target.valueAsNumber):event.target.valueAsNumber);}}/></label>;
}
/** A value with a slider and a number box (the box takes any number the field allows; the slider
 * shows it clamped to its range). `digits`: the box shows that many decimals (a shape key's "0.60"). */
export function SliderField({label,value,update,disabled,min=0,max=1,step=.01,digits}:{label:string;value:number;update:(value:number)=>void;disabled:boolean;min?:number;max?:number;step?:number;digits?:number}){
  const t=useT();
  return <div className="slider-field"><span className="slider-field-label">{label}</span><input type="range" aria-label={t('{label} slider',{label})} min={min} max={max} step={step} value={Math.min(max,Math.max(min,value))} disabled={disabled} onChange={event=>update(Number(event.target.value))}/>{digits!==undefined
    ?<DecimalInput value={value} change={update} label={label} disabled={disabled} min={min} max={max} step={step} digits={digits}/>
    :<input type="number" aria-label={label} value={value} min={min} max={max} step={step} disabled={disabled} onChange={event=>{if(event.target.value!==''&&Number.isFinite(event.target.valueAsNumber))update(event.target.valueAsNumber);}}/>}</div>;
}
export function ColorField({label,value,update,disabled}:{label:string;value:[number,number,number];update:(value:[number,number,number])=>void;disabled:boolean}){
  const hex='#'+value.map(x=>Math.min(255,Math.max(0,Math.round(x*255))).toString(16).padStart(2,'0')).join('');
  return <div className="color-field"><label>{label}<input type="color" aria-label={label} value={hex} disabled={disabled} onChange={event=>{const text=event.target.value;update([parseInt(text.slice(1,3),16)/255,parseInt(text.slice(3,5),16)/255,parseInt(text.slice(5,7),16)/255]);}}/></label><span className="mono">{hex.toUpperCase()}</span></div>;
}
const channels=[['color',m('Base color')],['normal',m('Normal')],['roughness',m('Roughness')],['metalness',m('Metalness')],['ao',m('Ambient occlusion')],['emission',m('Emission')],['opacity',m('Opacity')]] as const;
const MAIN_CHANNELS=4;
const presets=[mc('surface preset','generic'),mc('surface preset','cloth'),mc('surface preset','painted metal'),mc('surface preset','bare metal'),mc('surface preset','skin'),mc('surface preset','hair'),mc('surface preset','emissive'),mc('surface preset','transparent')];
/** A surface preset's shown name (the saved value is the English name). */
const presetName=(preset:string)=>tc('surface preset',preset);
/** The material's own values that can be overridden, as their ticks and sliders show them. */
const OVERRIDE:Record<'roughness'|'metalness',string>={roughness:m('Override roughness'),metalness:m('Override metalness')};
const VALUE_NAME:Record<'roughness'|'metalness',string>={roughness:m('roughness'),metalness:m('metalness')};
/** The Surface changes row editor's values, with the row's number. */
const ROW_OVERRIDE:Record<SurfaceKey,string>={roughness:m('Override roughness {index}'),metalness:m('Override metalness {index}'),opacity:m('Override opacity {index}'),emission:m('Override emission {index}')};
const ROW_VALUE:Record<SurfaceKey,string>={roughness:m('roughness {index}'),metalness:m('metalness {index}'),opacity:m('opacity {index}'),emission:m('emission {index}')};
type Props={project:Project;update:(project:Project)=>void;disabled:boolean;fail:(title:string,error:unknown)=>void};
const rgb=(color:[number,number,number]|undefined|null)=>color?`rgb(${color.map(x=>Math.round(Math.min(1,Math.max(0,x))*255)).join(' ')})`:undefined;
/** A colour as the tint field shows it (#7A2D35). */
const hexOf=(value:[number,number,number])=>'#'+value.map(x=>Math.min(255,Math.max(0,Math.round(x*255))).toString(16).padStart(2,'0')).join('').toUpperCase();
/** The parts of the material inspector, each a small box over its own panel. */
type InspectorPart='images'|'surface'|'changes';
/** The material's Changes on top row as its box counts it: how many values it changes (the colour
 * counts once) and whether it is included. Nothing when the material has no such row. */
function surfaceRow(project:Project,material:string){
  const rows=project.customization.appearance?.materials??[];
  const index=appearanceRowIndex(rows,material);
  if(index<0)return undefined;
  const row=rows[index];
  return {count:SURFACE_KEYS.filter(key=>row[key]!==undefined).length+(colorValues(row)?1:0),enabled:row.enabled??true};
}

/** A material Build & install still asks about: generated, and not reviewed or with several
 * images to choose from (the same rule as `readiness.ts materialReviewCount`). */
export const needsLook=(material:Material)=>material.mode==='generate'&&(!material.confirmed||Boolean(material.ambiguous?.length));
/** At or above this Metalness a generated material counts as fully metal (`metalOnly`). */
export const METAL_ONLY=.9;
/** A generated material that is fully metal without a Metalness image, outside the Bare metal preset
 * (which is metal on purpose): in the game it shows only reflections tinted by its colour, not the
 * colour itself. A model from an FBX file prepared before `plain_metal` often has Metalness 1 on every material. Only a note: nothing is changed. */
export const metalOnly=(material:Material)=>material.mode!=='keep'&&(material.preset??'generic')!=='bare metal'&&typeof material.metalness==='number'&&material.metalness>=METAL_ONLY&&!material.textures?.metalness;
/** The word a material's row and label show, and its tone. The text is English (shown with `t`). */
export function materialStatus(material:Material):{text:string;tone:'ok'|'attention'|'quiet'}{
  if(material.mode==='keep')return material.confirmed?{text:m('Reviewed'),tone:'ok'}:{text:m('Keep source VMAT'),tone:'quiet'};
  // Neither generated nor kept (an older saved row): Build & install does not ask about it.
  if(material.mode!=='generate')return material.confirmed?{text:m('Reviewed'),tone:'ok'}:{text:m('Saved'),tone:'quiet'};
  if(material.ambiguous?.length)return {text:m('Choose an image'),tone:'attention'};
  if(!material.confirmed)return !material.textures?.color&&!material.candidates?.color?.length?{text:m('No image found'),tone:'attention'}:{text:m('Needs review'),tone:'attention'};
  return {text:m('Reviewed'),tone:'ok'};
}
/** A texture file of the material is not on the disk now (the page asks: `useGoneFiles`). A build reads every one, so it stops there. */
export const textureGone=(material:Material)=>Object.values(material.textures??{}).some(path=>typeof path==='string'&&isFileGone(path));
/** `materialStatus`, and that a texture file is gone before it. */
export const shownStatus=(material:Material):ReturnType<typeof materialStatus>=>textureGone(material)?{text:FILE_GONE,tone:'attention'}:materialStatus(material);
const DOES_SOMETHING=['pointerdown','keydown','wheel'];
/** Brings the field of a missing file into sight when its material (or the box it is in: `place`) comes on view, and when
 * the file is found missing after that, unless the user has gone on to something else on the page. Null: not on view. */
function useMissingField(place:string|null,missing:boolean){
  const seen=useRef<string|null>(null),elsewhere=useRef(false);
  useEffect(()=>{
    const note=(event:Event)=>{elsewhere.current=!(event.target instanceof Element&&event.target.closest('.material-inspector'));};
    for(const event of DOES_SOMETHING)window.addEventListener(event,note,true);
    return()=>{for(const event of DOES_SOMETHING)window.removeEventListener(event,note,true);};
  },[]);
  useEffect(()=>{
    if(seen.current!==place){seen.current=place;elsewhere.current=false;}
    if(place===null||!missing||elsewhere.current)return;
    // After the page that opens has drawn the material; not when another box was opened since.
    let frame=requestAnimationFrame(()=>{frame=requestAnimationFrame(()=>revealRow('.material-channel.missing-file',true));});
    return()=>cancelAnimationFrame(frame);
  },[place,missing]);
}
/** Where an image choice came from, as preparation recorded it (`texture_match_sources`). */
function matchSource(material:Material,key:string):string{
  const sources=material.texture_match_sources;
  if(sources&&typeof sources==='object'&&!Array.isArray(sources)){const value=(sources as Record<string,unknown>)[key];if(typeof value==='string')return value;}
  return '';
}
/** The material's `texture_match_sources` without `key` (the key removed when it empties), as a
 * partial update; nothing when there was no label for it. */
function withoutSource(material:Material|null,key:string):Partial<Material>{
  const sources=material?.texture_match_sources;
  if(!sources||typeof sources!=='object'||Array.isArray(sources)||!(key in sources))return {};
  const rest={...sources as Record<string,JsonValue>};delete rest[key];
  return {texture_match_sources:Object.keys(rest).length?rest:undefined};
}

/** A material's picture: its base-color image when the 3D view has loaded it (`texture`, drawn
 * small, nothing loaded for it), else its base tint. */
export function MaterialThumb({texture,material,size=36,label}:{texture?:Texture;material?:Material;size?:number;label?:string}){
  const t=useT();
  const canvas=useRef<HTMLCanvasElement>(null);
  useEffect(()=>{
    const element=canvas.current,image=texture?.image as CanvasImageSource&{width?:number;height?:number;naturalWidth?:number;naturalHeight?:number}|undefined;
    const context=element?.getContext?.('2d');
    if(!element||!context||!image)return;
    const width=image.naturalWidth||image.width||0,height=image.naturalHeight||image.height||0;
    if(!width||!height)return;
    const side=Math.min(width,height);
    try{context.clearRect(0,0,element.width,element.height);context.drawImage(image,(width-side)/2,(height-side)/2,side,side,0,0,element.width,element.height);}catch{/* an image that cannot be drawn keeps the tint */}
  },[texture]);
  const image=Boolean(material?.textures?.color);
  if(texture)return <canvas ref={canvas} className="material-thumb" width={size*2} height={size*2} style={{width:size,height:size}} role="img" aria-label={label??t('Base color image')}/>;
  return <span className={`material-thumb ${material?.mode!=='keep'&&!image?'no-image':''} ${image?'has-image':''}`} style={{width:size,height:size,background:material?.mode==='keep'?undefined:image?undefined:rgb(material?.color??[.5,.5,.5])}} title={image?t('Image assigned. Show Textures in the 3D view to see it here.'):undefined} aria-hidden="true"/>;
}

export function MaterialEditor({project,update,disabled,fail,analyze,checked=false,selected:chosen,select:choose,thumbs,openColors,labelHint,inward,shown=true}:Props&{analyze:()=>void;checked?:boolean;
  /** Materials the last analysis found facing inward (`inward_materials`): built without the outline. */inward?:Record<string,number>;
  /** The selected material, when the page holds it (the 3D view picks it too). */selected?:string|null;select?:(name:string|null)=>void;
  /** Loaded base-color images by material (from the 3D view), for the pictures in the list. */thumbs?:Record<string,Texture>;
  /** Whether the page shows this part now. */shown?:boolean;
  /** Opens Extras → Colors. */openColors?:()=>void;
  /** A line under the search (the page: "or click a part of the character"). */labelHint?:string}){
  const t=useT();
  const [own,setOwn]=useState<string|null>(null),[search,setSearch]=useState('');
  // The open part of the inspector stays open from one material to the next.
  const [inspectorPart,setInspectorPart]=useState<InspectorPart>('images');
  const inspectorBase=`material-${useId().replace(/:/g,'')}`;
  const names=Object.keys(project.materials);
  const selected=chosen!==undefined?chosen:own, setSelected=choose??setOwn;
  const materials=useMemo(()=>Object.keys(project.materials).filter(name=>name.toLowerCase().includes(search.toLowerCase())),[project.materials,search]);
  const active=selected?project.materials[selected]:null;
  // A failure's help leads to the material its message names.
  useAskedRow('Material','.material-list .selected',name=>{if(!project.materials[name])return false;setSearch('');setSelected(name);return true;});
  const edit=(values:Partial<Material>)=>{if(selected&&active)update({...project,materials:{...project.materials,[selected]:{...active,...values}}});};
  // An image set by hand (a file, a listed candidate or no image) is the user's choice: the
  // preparation's "Found by" label no longer describes the channel, so it is dropped.
  const editTexture=(key:string,source:string)=>edit({textures:{...active?.textures,[key]:source},ambiguous:(active?.ambiguous??[]).filter(channel=>channel!==key),confirmed:false,...withoutSource(active,key)});
  async function candidate(key:string,value:string){if(!value)return;try{editTexture(key,value==='__none__'?'':await api.validateAssetPath(value,'texture'));}catch(error){fail(m('Texture could not be selected'),error);}}
  const count=names.length;
  const assigned=Object.values(project.materials).reduce((sum,m)=>sum+Object.values(m.textures??{}).filter(Boolean).length,0);
  const review=Object.values(project.materials).filter(needsLook).length;
  const canAccept=(material:Material)=>!material.confirmed&&(material.mode==='keep'||!material.ambiguous?.length);
  const pending=Object.values(project.materials).filter(canAccept).length;
  const unresolved=Object.values(project.materials).filter(material=>material.mode!=='keep'&&Boolean(material.ambiguous?.length)).length;
  const metal=Object.values(project.materials).filter(metalOnly).length;
  function acceptAll(){if(disabled||!pending)return;update({...project,materials:Object.fromEntries(Object.entries(project.materials).map(([name,material])=>[name,canAccept(material)?{...material,confirmed:true}:material]))});}
  const prerequisite=!project.original_model||!project.dmx;
  // Previous: the material above in the list; Next to review: the next one Build & install still asks about.
  const at=selected?names.indexOf(selected):-1;
  const previous=at>0?names[at-1]:null;
  const nextReview=[...names.slice(at+1),...names.slice(0,Math.max(0,at))].find(name=>name!==selected&&needsLook(project.materials[name]))??null;
  const appearance=project.customization.appearance??{};
  const assignments=review?`${tp(count,{other:'{count} assignments'})} · ${tpc('materials',review,{one:'{count} needs review',other:'{count} need review'})}`:checked?tpc('materials',count,{other:'{count} assignments checked'}):tpc('materials',count,{other:'{count} assignments saved'});
  const acceptHint=t('Accept all confirms the current material and image choices across the entire list.');
  // In Short, a "?" ends the line it explains instead of standing on a line of its own.
  const [level]=useExplanations(),short=level==='short';
  const acceptNote=count>0&&!unresolved?<Explain><p className="hint">{acceptHint}</p></Explain>:null;
  const list=<StudioCard className="material-list-card" title={t('Materials')} badge={count?String(count):undefined}
    actions={<><button className={pending?'accept-all':undefined} disabled={disabled||!pending} onClick={acceptAll} title={t('Recommended: check the list first')}>{t('Accept all')}</button><button disabled={disabled||!project.dmx||!project.original_model} onClick={analyze}>{t('Analyze materials')}</button></>}>
    <div className="materials-summary"><StateLabel tone={review||Object.values(project.materials).some(textureGone)?'attention':checked?'ready':'neutral'}>{count?assignments:t('No material assignments')}</StateLabel><span>{tp(assigned,{other:'{count} texture assignments'})}</span>{short&&acceptNote}</div>
    {prerequisite&&<p className="hint">{t('Choose a character and replacement model first to analyze materials.')}</p>}
    {pending>0&&<p className="materials-accept-callout" role="status">{pending===1?<T text="<strong>{count} material is ready.</strong> Check the list, then click <strong>Accept all</strong> (recommended)." values={{count:pending}}/>:<T text="<strong>{count} materials are ready.</strong> Check the list, then click <strong>Accept all</strong> (recommended)." values={{count:pending}}/>}</p>}
    {metal>0&&<p className="hint material-metal-note" role="note">{tp(metal,{one:'{count} material has Metalness at or near 1 and no Metalness image. In the game such a surface shows only reflections, not its colour: set its Metalness to 0 unless it is metal.',other:'{count} materials have Metalness at or near 1 and no Metalness image. In the game such surfaces show only reflections, not their colour: set their Metalness to 0 unless they are metal.'})}</p>}
    {count>0&&(unresolved>0?<p className="hint">{sentences(acceptHint,tp(unresolved,{one:'{count} material still needs a choice between multiple images.',other:'{count} materials still need a choice between multiple images.'}))}</p>:!short&&acceptNote)}
    {!count?<p className="quiet-empty">{t('Choose a character and model, then analyze materials to find their textures.')}</p>:<>
      <input className="material-search" aria-label={t('Search materials')} placeholder={t('Search materials…')} value={search} onChange={event=>setSearch(event.target.value)}/>
      {labelHint&&<p className="hint material-list-hint">{labelHint}</p>}
      <ul className="material-list">{materials.map(name=>{const material=project.materials[name],status=shownStatus(material);return <li key={name}><button className={selected===name?'selected':''} aria-current={selected===name?'true':undefined} disabled={disabled} onClick={()=>setSelected(name)}>
        <MaterialThumb texture={thumbs?.[name]} material={material}/>
        <span className="material-row-text"><span className="file-name" title={name}>{basename(name)}</span><span className={`material-status ${status.tone}`}>{t(status.text)}</span>
        <small>{tpc('materials',Object.values(material.textures??{}).filter(Boolean).length,{other:'{count} textures'})} · {material.mode==='keep'?t('Keep source material'):presetName(material.preset??'generic')}</small>{material.mode!=='keep'&&inward?.[name]!==undefined&&<small className="material-inward">{t('Faces inward: drawn without an outline')}</small>}</span></button></li>;})}</ul></>}
    <div className="material-list-options">
      <Check label={t('Generate missing materials')} value={project.generate_materials} onChange={generate_materials=>update({...project,generate_materials})} disabled={disabled}/>
      <Check label={t('Include surface changes')} value={appearance.enabled??false} onChange={enabled=>update(includeSurfaces(project,enabled))} disabled={disabled}/>
      <button type="button" className="tertiary" disabled={disabled||(appearance.materials?.length??0)>=surfaceLimit} title={t('A surface change you point at a material yourself; it is listed under Other saved surface changes')} onClick={()=>update(changeCustomization(project,{appearance:{...appearance,enabled:true,materials:[...(appearance.materials??[]),{enabled:true,target:''}]}}))}>{t('Add a surface change by hand')}</button>
      <Explain><p className="hint">{t('Analyze materials recovers image links from the prepared Blender model and matches files in your texture folder. Existing choices are preserved; multiple matches need a choice.')}</p></Explain>
    </div>
  </StudioCard>;
  const channel=(key:typeof channels[number][0],english:string)=>{const label=t(english),candidates=active?.candidates?.[key]??[],source=active?matchSource(active,key):'',current=active?.textures?.[key]??'';
    // A reviewed choice next to the one image the model links (Prepare again keeps the
    // choice and lists that image): a quiet offer, never a review item.
    const other=active?.confirmed&&current&&candidates.length===1&&candidates[0]!==current?candidates[0]:null;
    return <div className={`material-channel ${isFileGone(current)?'missing-file':''}`} key={key}>
    <MaterialThumb texture={key==='color'&&selected?thumbs?.[selected]:undefined} material={key==='color'?active??undefined:undefined} size={28}/>
    <div className="material-channel-fields"><FilePathInput gone={isFileGone(active?.textures?.[key])} label={label} name={english} kind="texture" value={active?.textures?.[key]??''} update={path=>editTexture(key,path)} disabled={disabled} fail={fail}/>
      {candidates.length>0&&<>{candidates.length>1&&<p className="hint">{t('Multiple {name} images found. Choose explicitly or use no image.',{name:label.toLowerCase()})}</p>}<SelectField label={t('{name} candidates',{name:label})} value="" values={[["",t('Choose a candidate…')],["__none__",t('Use no image')],...candidates.map(path=>[path,path] as const)]} onChange={path=>void candidate(key,path)} disabled={disabled}/></>}
      {source&&active?.textures?.[key]&&<p className="hint material-source">{t('Found by: {source}',{source})}</p>}
      {other&&<p className="hint material-other-image">{t('The preparation found another image for this material: {name}.',{name:basename(other)})}<button type="button" className="tertiary" disabled={disabled} onClick={()=>void candidate(key,other)}>{t('Use it')}</button></p>}
      {active?.textures?.[key]&&<ImagePreview path={active.textures[key]} disabled={disabled} fail={fail}/>}</div>
  </div>;};
  const more=channels.slice(MAIN_CHANNELS),moreOpen=Boolean(active&&more.some(([key])=>active.ambiguous?.includes(key)||isFileGone(active.textures?.[key])||(active.candidates?.[key]?.length??0)>0));
  // The inspector's three parts as a second row of boxes (Images, Surface, Changes on top); all three
  // stay mounted, only the open one shows. A kept source VMAT has no Images.
  const kept=active?.mode==='keep';
  const part:InspectorPart=kept&&inspectorPart==='images'?'surface':inspectorPart;
  useMissingField(shown&&active&&part==='images'?selected:null,Boolean(active&&!kept&&textureGone(active)));
  const onTop=active&&selected?surfaceRow(project,selected):undefined;
  const parts:StudioPlace<InspectorPart>[]=active&&selected?[
    ...(kept?[]:[{id:'images' as const,label:t('Images'),value:t('{count} of {total} set',{count:channels.filter(([key])=>active.textures?.[key]).length,total:channels.length}),tone:(active.ambiguous?.length||textureGone(active)?'attention':'quiet') as StudioTone}]),
    {id:'surface',label:t('Surface'),value:kept?t('Keep source VMAT'):`${presetName(active.preset??'generic')} · ${hexOf(active.color??[.5,.5,.5])}`,tone:metalOnly(active)?'attention':'quiet'},
    {id:'changes',label:t('Changes on top'),value:onTop?.count?tp(onTop.count,{one:'{count} change',other:'{count} changes'}):t('Unchanged'),tone:onTop?.count&&onTop.enabled?'changed':'quiet'},
  ]:[];
  const partPanel=(id:InspectorPart,children:ReactNode)=><div role="tabpanel" id={`${inspectorBase}-part-${id}`} aria-labelledby={`${inspectorBase}-tab-${id}`} hidden={part!==id} className={`material-part material-part-${id}`}>{children}</div>;
  const editor=active&&selected?<StudioCard className="material-inspector" title={basename(selected)} actions={<button className="tertiary" onClick={()=>setSelected(null)}>{t('Close')}</button>}>
    <div className="material-inspector-head"><MaterialThumb texture={thumbs?.[selected]} material={active} size={56}/><div><p className="path mono"><FileName name={selected}/></p>{active.mode!=='keep'&&<p className="hint">{active.textures?.color?t('Base color image: {name}',{name:basename(active.textures.color)}):t('No base-color image selected. This material currently uses its base tint.')}</p>}</div></div>
    {metalOnly(active)&&<p className="hint material-metal-note">{t('Metalness at or near 1 and no Metalness image: in the game this surface shows only reflections, not its colour. Set Metalness to 0 unless it is metal.')}</p>}
    <StudioPlaces size="small" label={t('Material settings')} base={inspectorBase} className="material-parts" ids={{tab:id=>`${inspectorBase}-tab-${id}`,panel:id=>`${inspectorBase}-part-${id}`}} groups={[{id:'parts',places:parts}]} active={part} onSelect={setInspectorPart}/>
    {active.mode!=='keep'&&partPanel('images',<>
      <h4 className="sr-only">{t('Images')}</h4>
      <div className="material-channels">{channels.slice(0,MAIN_CHANNELS).map(([key,label])=>channel(key,label))}</div>
      <details className="material-more-images" open={moreOpen||undefined}><summary>{t('More images:')} {more.map(([key,label])=><span key={key} className="material-more-chip">{t(label)} <small>{active.textures?.[key]?tc('image','set'):tc('image','none')}</small></span>)}</summary><div className="material-channels">{more.map(([key,label])=>channel(key,label))}</div></details>
      <Explain label={t('Images')}><p className="hint">{t('Each image offers the candidates found for this material, “Use no image”, and your own file.')}</p></Explain>
    </>)}
    {partPanel('surface',<>
      <h4 className="sr-only">{t('Surface')}</h4>
      <SelectField label={t('Material handling')} value={active.mode??'generate'} values={[["generate",t('Generate from these choices')],["keep",t('Keep source VMAT')]]} onChange={mode=>edit({mode,confirmed:false})} disabled={disabled}/>
      {active.mode!=='keep'&&<><SelectField label={t('Surface preset')} value={active.preset??'generic'} values={presets.map(preset=>[preset,presetName(preset)])} onChange={preset=>edit({preset,confirmed:false})} disabled={disabled}/>{(active.preset??'generic')==='generic'&&<Explain label={t('Surface preset')}><p className="hint">{t('Generic is a neutral fallback. It does not reproduce Blender procedural shading or infer colors.')}</p></Explain>}<ColorField label={t('Base tint')} value={active.color??[.5,.5,.5]} update={color=>edit({color,confirmed:false})} disabled={disabled}/>{(['roughness','metalness'] as const).map(key=><div className="material-value" key={key}><Check label={t(OVERRIDE[key])} value={active[key]!=null} onChange={enabled=>edit({[key]:enabled?.5:null,confirmed:false})} disabled={disabled}/>{active[key]!=null&&<SliderField label={t(VALUE_NAME[key])} value={active[key]!} update={value=>edit({[key]:value,confirmed:false})} disabled={disabled}/>}</div>)}</>}
    </>)}
    {partPanel('changes',<SurfaceOnTop project={project} material={selected} update={update} disabled={disabled} openColors={openColors}/>)}
    <div className="material-inspector-foot"><Check label={t('I have reviewed this material choice')} value={active.confirmed??false} onChange={confirmed=>edit({confirmed})} disabled={disabled||(active.mode!=='keep'&&Boolean(active.ambiguous?.length))}/>
      <span className="material-walk"><button type="button" disabled={!previous} onClick={()=>previous&&setSelected(previous)}><span aria-hidden="true">←</span> {t('Previous')}</button><button type="button" className={nextReview?'primary':undefined} disabled={!nextReview} title={nextReview?undefined:t('Nothing else to review')} onClick={()=>nextReview&&setSelected(nextReview)}>{t('Next to review')} <span aria-hidden="true">→</span></button></span></div>
  </StudioCard>:count>0?<StudioCard className="material-inspector empty"><p className="studio-note">{labelHint?t('Choose a material in the list or click a part of the character to see its images and settings.'):t('Choose a material in the list to see its images and settings.')}</p></StudioCard>:null;
  return <section className="materials-studio" id="materials" aria-label={t('Materials')}>
    <div className={`material-layout ${editor?'with-inspector':''}`}>{list}{editor}</div>
    <OtherSurfaceChanges project={project} update={update} disabled={disabled} fail={fail}/>
  </section>;
}

/** The Surface changes row Extras → Colors edits for this material, applied on top of it at build:
 * roughness, metalness, opacity and glow (each only when ticked; unticked keeps the material's own
 * value) and the colour, shown here and edited in Extras → Colors. The material's own generation
 * values above are a separate thing and stay as they are. */
function SurfaceOnTop({project,material,update,disabled,openColors}:{project:Project;material:string;update:(project:Project)=>void;disabled:boolean;openColors?:()=>void}){
  const t=useT();
  const [level]=useExplanations(),short=level==='short';
  const rows=project.customization.appearance?.materials??[];
  const index=appearanceRowIndex(rows,material);
  const row:AppearanceMaterial|undefined=index>=0?rows[index]:undefined;
  const others=rowsFor(project,material).filter(i=>i!==index).length;
  const colorHere=index>=0&&!colorsEdits(project,index);
  function value(key:SurfaceKey,next:number|undefined){
    if(index>=0){
      const changed=setSurface(project,index,key,next);
      const after=changed.customization.appearance!.materials![index];
      // A row this left with nothing (no value, colour, range or other key, still included) goes, as Extras → Colors drops one.
      const empty=Object.keys(after).every(name=>name==='target'||(name==='enabled'&&after.enabled!==false));
      update(empty?removeSurface(project,index):changed);
    }else if(next!==undefined){const added=addSurface(project,material);if(added)update(setSurface(added,rows.length,key,next));}
  }
  const colors=row?colorValues(row):null;
  const aboutChanges=<Explain label={t('Changes on top')}><p className="hint">{t('Applied by the build on top of this material, also to a kept source VMAT, while Include surface changes is on. Unchecked values preserve the existing material parameter.')}</p></Explain>;
  const aboutColor=<Explain label={t('Color')}><p className="hint">{t('Extras → Colors edits the color: a tint, hue, saturation and brightness, and color ranges, with your model in 3D.')}</p></Explain>;
  return <div className="surface-on-top">
    <h4 className="sr-only">{t('Changes on top')}</h4>
    {!short&&aboutChanges}
    {row&&(short?<div className="explain-line"><Check label={t('Include this material’s changes')} value={row.enabled??true} onChange={enabled=>update(setSurface(project,index,'enabled',enabled))} disabled={disabled}/>{aboutChanges}</div>:<Check label={t('Include this material’s changes')} value={row.enabled??true} onChange={enabled=>update(setSurface(project,index,'enabled',enabled))} disabled={disabled}/>)}
    {SURFACE_KEYS.map((key,place)=><div className={short&&!row&&place===0?'material-value explain-line':'material-value'} key={key}><Check label={t(SURFACE_CHANGE[key])} value={row?.[key]!==undefined} onChange={on=>value(key,on?SURFACE_START[key]:undefined)} disabled={disabled||(!row&&rows.length>=surfaceLimit)}/>{short&&!row&&place===0&&aboutChanges}{row?.[key]!==undefined&&<SliderField label={t(SURFACE_ON_TOP[key])} value={row[key] as number} max={SURFACE_MAX[key]} step={key==='emission'?.1:.01} update={next=>value(key,next)} disabled={disabled}/>}</div>)}
    <div className="surface-color"><span className="surface-color-label">{t('Color')}</span>{colors?.color&&<span className="material-thumb small" style={{background:rgb(colors.color)}} aria-hidden="true"/>}<span className="surface-color-summary">{colors?changeSummary(colors):t('Unchanged')}</span>
      {colorHere?<span className="hint">{t('Edited under Other saved surface changes below.')}</span>:openColors&&<button type="button" disabled={disabled} onClick={openColors}>{t('Edit color in Extras → Colors')}</button>}{short&&!colorHere&&aboutColor}</div>
    {!short&&!colorHere&&aboutColor}
    {others>0&&<p className="hint">{tp(others,{one:'{count} more saved change for this material is under Other saved surface changes. The build uses one included change per material.',other:'{count} more saved changes for this material are under Other saved surface changes. The build uses one included change per material.'})}</p>}
    {row&&<button type="button" className="tertiary" disabled={disabled} onClick={()=>update(removeSurface(project,index))}>{t('Remove this material’s changes')}</button>}
  </div>;
}

/** Saved surface changes the Materials editor does not show through a material: rows without a
 * material, for a material the prepared model no longer has, more rows for one material, and every
 * row while the replacement model is off (Extras → Colors then edits the hero's own colours). They
 * keep the full row editor. Nothing when there are none. */
function OtherSurfaceChanges({project,update,disabled,fail}:Props){
  const rows=project.customization.appearance?.materials??[];
  const only=rows.flatMap((_,index)=>colorsEdits(project,index)?[]:[index]);
  if(!only.length)return null;
  return <AppearanceOverrides project={project} update={update} disabled={disabled} fail={fail} only={only}/>;
}

/** Experimental color editor. The CSS preview approximates the build-time HSV change applied to a copy of the base-color image. */
export function colorFilter(row:AppearanceMaterial){return `hue-rotate(${row.hue??0}deg) saturate(${row.saturation??1}) brightness(${row.brightness??1})`;}
function ColorAdjustment({row,index,image,edit,remove,disabled,fail}:{row:AppearanceMaterial;index:number;image?:string;edit:(values:Partial<AppearanceMaterial>)=>void;remove:()=>void;disabled:boolean;fail:Props['fail']}){
  const t=useT();
  const active=row.hue!==undefined||row.saturation!==undefined||row.brightness!==undefined;
  const number=index+1;
  const slider=(key:'hue'|'saturation'|'brightness',label:string,name:string,min:number,max:number,step:number,neutral:number,format:(value:number)=>string)=><label className="color-slider"><span>{label}</span><input type="range" aria-label={name} min={min} max={max} step={step} value={row[key]??neutral} disabled={disabled} onChange={event=>edit({[key]:Number(event.target.value)})}/><output>{format(row[key]??neutral)}</output></label>;
  return <div className="color-adjustment"><Check label={t('Adjust colors {index} (experimental)',{index:number})} value={active} onChange={enabled=>enabled?edit({hue:0,saturation:1,brightness:1}):remove()} disabled={disabled}/>
    {active&&<><div className="color-sliders">{slider('hue',t('Hue shift'),t('Hue shift {index}',{index:number}),-180,180,1,0,v=>`${v}°`)}{slider('saturation',t('Saturation'),t('Saturation {index}',{index:number}),0,2,.05,1,v=>`${Math.round(v*100)}%`)}{slider('brightness',t('Brightness'),t('Brightness {index}',{index:number}),0,2,.05,1,v=>`${Math.round(v*100)}%`)}</div>
      <button className="tertiary" disabled={disabled} onClick={()=>edit({hue:0,saturation:1,brightness:1})}>{t('Reset colors {index}',{index:number})}</button>
      {image?<ImagePreview path={image} disabled={disabled} fail={fail} filter={colorFilter(row)} label={t('Preview adjusted base color')}/>:<p className="hint">{t('No base-color image is assigned in Materials; a plain base color is adjusted instead.')}</p>}
      <p className="hint">{t('Build changes a copy of this material’s base-color image (or its plain color). Your files and other materials stay unchanged. The preview is approximate; check the result in game.')}</p></>}
  </div>;
}
const faceLayers:[FaceLayerKind,string][]=[['blush','blush'],['tears','tears'],['other','other hidden layers']];
/** The shown name of each face layer kind. */
const FACE_LAYER_TITLES:Record<string,string>={blush:m('Blush'),tears:m('Tears'),other:m('Other hidden layers')};
/** The Hidden / Shown choice of a face layer kind, named with its material count. */
function faceLayerChoice(kind:string,label:string,count:number):string{
  if(kind==='blush')return tp(count,{one:'Show blush ({count} material)',other:'Show blush ({count} materials)'});
  if(kind==='tears')return tp(count,{one:'Show tears ({count} material)',other:'Show tears ({count} materials)'});
  if(kind==='other')return tp(count,{one:'Show other hidden layers ({count} material)',other:'Show other hidden layers ({count} materials)'});
  return `Show ${label} (${count} material${count===1?'':'s'})`;
}
/** The face layer kinds a model has, with their material counts. */
export const faceLayerCounts=(project:Project)=>faceLayers.map(([kind,label])=>({kind,label,count:Object.values(project.materials).filter(m=>m.face_layer===kind).length})).filter(row=>row.count>0);
/** Face layers the source keeps invisible until an expression shows them (MMD blush, tears): hidden
 * unless shown here. Hidden writes false, Shown true (`customization.face_layers`). */
export function FaceDetails({project,update,disabled}:{project:Project;update:(project:Project)=>void;disabled:boolean}){
  const t=useT();
  const [level]=useExplanations();
  const counts=faceLayerCounts(project);
  if(!counts.length)return null;
  const shown=project.customization.face_layers??{};
  const set=(kind:FaceLayerKind,value:boolean)=>update(changeCustomization(project,{face_layers:{...shown,[kind]:value}}));
  return <StudioCard title={t('Face details')} className="face-details" {...cardNote(level,<Explain label={t('Face details')}>{t('Your model keeps these layers invisible until an expression shows them. Deadlock has no expressions, so they stay hidden unless you show them here. A shown layer keeps the soft edges of its own image.')}</Explain>)}>
    <div id="face-details" className="face-layer-list">{counts.map(({kind,label,count})=><div className={`face-layer ${shown[kind]===true?'shown':''}`} key={kind}>
      <div><strong>{FACE_LAYER_TITLES[kind]?t(FACE_LAYER_TITLES[kind]):label[0].toUpperCase()+label.slice(1)}</strong><small>{tp(count,{one:'{count} material',other:'{count} materials'})}</small></div>
      <div className="segmented" role="radiogroup" aria-label={faceLayerChoice(kind,label,count)}>
        <button type="button" role="radio" aria-checked={shown[kind]!==true} disabled={disabled} onClick={()=>set(kind,false)}>{t('Hidden')}</button>
        <button type="button" role="radio" aria-checked={shown[kind]===true} disabled={disabled} onClick={()=>set(kind,true)}>{t('Shown')}</button>
      </div></div>)}</div>
    <p className="hint">{t('Applied when you build; no new preparation is needed.')}</p>
  </StudioCard>;
}
/** The expression's sliders, one per shape key (`name` is stored, `label` shown), with a search
 * field above more than eight and Reset all while a weight is not 0. Each caller decides what a
 * change and Reset all store (Appearance keeps zeros, Fit & review removes them). */
export function ShapeKeySliders({keys,weights,change,reset,disabled,off=false}:{keys:{name:string;label:string}[];weights:Record<string,number>;change:(name:string,value:number)=>void;reset:()=>void;disabled:boolean;/** Drawn dimmed (the expression is off). */off?:boolean}){
  const t=useT();
  const [search,setSearch]=useState('');
  const shown=keys.filter(key=>key.name.toLowerCase().includes(search.toLowerCase()));
  return <>
    {keys.length>8&&<input className="material-search" aria-label={t('Find a shape key')} placeholder={tp(keys.length,{other:'Find a shape key… ({count})'})} value={search} onChange={event=>setSearch(event.target.value)}/>}
    <div className={`shape-keys ${off?'off':''}`}>{shown.map(key=><SliderField key={key.name} label={key.label} value={weights[key.name]??0} update={next=>change(key.name,next)} disabled={disabled} digits={2}/>)}</div>
    {keys.some(key=>(weights[key.name]??0)!==0)&&<button type="button" className="tertiary" disabled={disabled} onClick={reset}>{t('Reset all')}</button>}
  </>;
}
/** A static expression baked into the model at preparation (`customization.face`): the switch and
 * a weight per saved shape key. Shape keys come only from saved weights. */
export function StaticExpression({project,update,disabled}:{project:Project;update:(project:Project)=>void;disabled:boolean}){
  const t=useT();
  const [level]=useExplanations();
  const face=project.customization.face??{},weights=face.weights??{};
  const names=Object.keys(weights);
  const set=(next:Record<string,number>)=>update(changeCustomization(project,{face:{...face,mode:'static',weights:next}}));
  return <StudioCard title={t('Static expression')} className="static-expression" {...cardNote(level,<Explain label={t('Static expression')}>{t('Bakes one expression into the model. It does not add facial animation.')}</Explain>)}>
    <div className={`static-expression-switch ${face.enabled?'on':''}`}><Check label={t('Bake a static expression into the model')} value={face.enabled??false} onChange={enabled=>update(changeCustomization(project,{face:{...face,enabled,mode:'static'}}))} disabled={disabled}/></div>
    {names.length?<ShapeKeySliders keys={names.map(name=>({name,label:name}))} weights={weights} change={(name,next)=>set({...weights,[name]:next})} reset={()=>set(Object.fromEntries(names.map(name=>[name,0])))} disabled={disabled} off={!face.enabled}/>
    :<p className="hint">{t('No shape keys are chosen yet. Choose them on Prepare model → Shape keys → Choose an expression (static).')}</p>}
    <p className="hint">{t('A static expression requires model preparation. It does not add facial animation.')}</p>
  </StudioCard>;
}
/** The full Surface changes row editor. On the page it lists only the rows Extras → Colors does not
 * edit (`only`, as "Other saved surface changes"); without `only` every row, as before. */
export function AppearanceOverrides({project,update,disabled,fail,only}:Props&{only?:number[]}){
  const t=useT();
  const appearance=project.customization.appearance??{},rows=appearance.materials??[];
  const setRows=(materials:AppearanceMaterial[])=>update(changeCustomization(project,{appearance:{...appearance,enabled:true,materials}}));
  const edit=(index:number,values:Partial<AppearanceMaterial>)=>setRows(rows.map((row,i)=>i===index?{...row,...values}:row));
  const removeValue=(index:number,key:keyof AppearanceMaterial)=>{const item={...rows[index]};delete item[key];setRows(rows.map((row,i)=>i===index?item:row));};
  const shown=only?new Set(only):null;
  return <Section title={only?t('Other saved surface changes'):t('Surface changes')} className={only?'other-surface-changes':''} actions={<button disabled={disabled||rows.length>=256} onClick={()=>setRows([...rows,{enabled:true,target:''}])}>{t('Change a material')}</button>}>{!only&&<Check label={t('Include surface changes')} value={appearance.enabled??false} onChange={enabled=>update(changeCustomization(project,{appearance:{...appearance,enabled}}))} disabled={disabled}/>}<Explain label={only?t('Other saved surface changes'):t('Surface changes')}><p className="hint">{only?t('Changes without a material of your model, more than one for a material, or saved while the replacement model is off. Extras → Colors does not edit these, so their colors are edited here.'):t('Extras → Colors edits these colors with your model in 3D, a color picker and color ranges.')}</p></Explain>{rows.map((row,index)=>shown&&!shown.has(index)?null:<div className="asset-editor" key={index}><div className="section-heading"><Check label={t('Include material change {index}',{index:index+1})} value={row.enabled??true} onChange={enabled=>edit(index,{enabled})} disabled={disabled}/><button className="tertiary" onClick={()=>setRows(rows.filter((_,i)=>i!==index))} disabled={disabled}>{t('Remove')}</button></div><SelectField label={t('Material {index}',{index:index+1})} value={row.target??''} values={[["",t('Choose a saved material…')],...[...new Set([...Object.keys(project.materials),...(row.target?[row.target]:[])])].map(name=>[name,name] as const)]} onChange={target=>edit(index,{target})} disabled={disabled}/><Check label={t('Apply tint {index}',{index:index+1})} value={Boolean(row.color)} onChange={enabled=>enabled?edit(index,{color:[1,1,1]}):removeValue(index,'color')} disabled={disabled}/>{row.color&&<ColorField label={t('Tint {index}',{index:index+1})} value={row.color} update={color=>edit(index,{color})} disabled={disabled}/>}<div className="override-grid">{(['roughness','metalness','opacity','emission'] as const).map(key=><div key={key}><Check label={t(ROW_OVERRIDE[key],{index:index+1})} value={row[key]!==undefined} onChange={enabled=>enabled?edit(index,{[key]:key==='opacity'?1:key==='roughness'?.5:0}):removeValue(index,key)} disabled={disabled}/>{row[key]!==undefined&&<NumberField label={t(ROW_VALUE[key],{index:index+1})} value={row[key]!} max={key==='emission'?64:1} update={value=>edit(index,{[key]:value})} disabled={disabled}/>}</div>)}</div><ColorAdjustment row={row} index={index} image={row.target?project.materials[row.target]?.textures?.color||undefined:undefined} edit={values=>edit(index,values)} remove={()=>{const item={...rows[index]};delete item.hue;delete item.saturation;delete item.brightness;setRows(rows.map((value,i)=>i===index?item:value));}} disabled={disabled} fail={fail}/>{(row.ranges?.length??0)>0&&<p className="hint">{tp(row.ranges!.length,{one:'{count} color range from Extras → Colors; edit them there.',other:'{count} color ranges from Extras → Colors; edit them there.'})}</p>}<p className="hint">{t('Unchecked values preserve the existing material parameter.')}</p></div>)}</Section>;
}
