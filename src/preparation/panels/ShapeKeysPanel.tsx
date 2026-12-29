// i18n-area: prepare
import { useEffect, useId, useLayoutEffect, useRef, useState, type RefObject } from 'react';
import { m, t, tp, useLanguage, useT } from '../../i18n';
import { T } from '../../i18n/T';
import type { Customization } from '../../models';
import type { PreparationAnalysis, PreparationOptions } from '../models';
import { expressionOf } from '../expression';
import { KEY_GROUPS, keyMatches, keyRows, type KeyGroup, type KeyRow } from '../shapeKeyNames';
import { StudioOptionCards, type StudioOption } from '../../studio/StudioChoices';
import { DecimalInput } from '../../components/DecimalInput';
import type { Project } from '../../models';
import './shapeKeys.css';
import { useExplanations } from '../../studio/Explanations';
import { EndMark } from './ExplainedLine';

type ShapeKeys=NonNullable<PreparationOptions['shape_key_mode']>;
/** The Shape key handling cards: the two stored modes, and the third card (the page's own value,
 * never stored in `shape_key_mode`): the expression of `customization.face`. */
export type ShapeCard=ShapeKeys|'expression';
/** The expression (`customization.face`). */
export type FaceChoice=NonNullable<Customization['face']>;
const SHAPE_OPTIONS:StudioOption<ShapeCard>[]=[
  {value:'current_static',title:m('Keep the saved shape (static)')},
  {value:'basis_static',title:m('Use the base shape (static)')},
  {value:'expression',title:m('Choose an expression (static)')},
];
export const GROUP_NAMES:Record<KeyGroup,string>={brows:m('Brows'),eyes:m('Eyes'),mouth:m('Mouth'),other:m('Other')};
/** The sentences under the expression's list (and under the 3D view beside it). */
export const EXPRESSION_NOTE=m('The expression starts from the base shape: the values saved in your file are not added. It is baked into the prepared model when you click Prepare model. A mesh whose shape keys are masked, driven or animated is refused, and animated expressions are not exported.');
export const NAMES_NOTE=m('Names in your language come from the app’s word list; the file’s own name is the small one beside it.');
/** The card shown (the expression wins over a stored mode, as the conversion reads it). */
export function shapeCardOf(project:Project,options:PreparationOptions):ShapeCard|''{return expressionOf(project)?'expression':options.shape_key_mode??'';}
/** The word on the Shape keys tab: the choice made, or that one is needed. */
export function shapeTabWord(card:ShapeCard|''):string{return card==='expression'?t('Expression'):card==='current_static'?t('Saved shape'):card==='basis_static'?t('Base shape'):t('Needs your choice');}

/** The Shape keys tab of Prepare model: the three cards, and for the third the list of the model
 * file's own shape keys, each by its readable name with the file's name beside it, a slider, a
 * number and a reset. Search by either name, Changed only, Reset all and the group chips filter
 * the list; it scrolls in its own box beside the 3D view, which follows the sliders. */
export function ShapeKeysPanel({analysis,options,project,busy,changeOptions,changeExpression}:{analysis:PreparationAnalysis;options:PreparationOptions;project:Project;busy:boolean;
  changeOptions:(values:Partial<PreparationOptions>)=>void;
  /** One project update: the expression, with `activate` switching customization on, and preparation choices beside it. */changeExpression:(face:FaceChoice,activate:boolean,values?:Partial<PreparationOptions>)=>void}){
  const t=useT(),language=useLanguage();
  const base=useId().replace(/:/g,'');
  const morphs=analysis.analysis.morphs??[],expression=expressionOf(project);
  const card=shapeCardOf(project,options);
  // The third card turns the expression on (customization too); a plain card while it is on turns
  // it off (its weights kept) and stores the mode in one write; otherwise a plain card stores the mode only.
  const face=project.customization.face;
  const chooseShape=(value:ShapeCard)=>value==='expression'?changeExpression({...face,enabled:true,mode:'static',weights:face?.weights??{}},true)
    :expression?changeExpression({...face,enabled:false},false,{shape_key_mode:value,reviewed:false})
    :changeOptions({shape_key_mode:value,reviewed:false});
  // Each card carries the sentence of what the 3D view then shows; the
  // expression's sentence stays under its list while that card is chosen.
  const helps:Partial<Record<ShapeCard,string>>={current_static:t('The 3D view shows the shape saved in your file. To set each key yourself, choose an expression.'),basis_static:t('The 3D view shows the base shape: every shape key at 0.'),expression:expression?undefined:t(EXPRESSION_NOTE)};
  const shapeOptions=SHAPE_OPTIONS.map(option=>({...option,title:t(option.title),help:helps[option.value]}));
  const short=useExplanations()[0]==='short';
  // What becomes of the one kept shape: the last line; Short: the "?" at the end of the title.
  const plainNote=<p className="hint sk-plain-hint">{t('One shape is baked into the prepared model; animated expressions are not exported. Your file keeps all shape keys.')}</p>;
  return <div className="studio-card sk-panel">
    <div className="studio-card-head"><h2 className="prep-tab-card-title">{t('Shape keys')}</h2>{!expression&&<EndMark label={t('Shape keys')}>{plainNote}</EndMark>}</div>
    <p className="studio-card-sub sk-detected">{morphs.length===1
      ?<T text="<strong>{count} shape key detected.</strong> Choose how to keep the model’s shape during conversion." values={{count:morphs.length}}/>
      :<T text="<strong>{count} shape keys detected.</strong> Choose how to keep the model’s shape during conversion." values={{count:morphs.length}}/>}</p>
    <div className="sk-choices"><span className="sk-choices-label" aria-hidden="true">{t('Shape key handling')}</span><StudioOptionCards explain label={t('Shape key handling')} name={`${base}-shapes`} options={shapeOptions} value={card} disabled={busy} onChange={chooseShape}/></div>
    {expression?<ExpressionList analysis={analysis} weights={expression} busy={busy} language={language} set={next=>changeExpression({...face,enabled:true,mode:'static',weights:next},true)}/>
      :<>
        {/* Back to no choice: the key is removed (the old drop-down's empty entry stored '', which
            the review and Blender read the same way), so Prepare model asks for a choice again.
            Unset has no behaviour of its own. */}
        {options.shape_key_mode&&<p className="prep-fit-clear"><button type="button" className="tertiary" disabled={busy} onClick={()=>changeOptions({shape_key_mode:undefined,reviewed:false})}>{t('Clear this choice')}</button> <span className="hint">{t('Prepare model then asks again.')}</span></p>}
        {!short&&plainNote}
      </>}
  </div>;
}

/** The expression's list: search, Changed only, Reset all, the group chips and one row per key.
 * A slider at 0 REMOVES the weight and Reset all empties them; weights of keys the model does not
 * offer are counted in a line with "Remove them" (Prepare model stops while they are saved). */
function ExpressionList({analysis,weights,busy,language,set}:{analysis:PreparationAnalysis;weights:Record<string,number>;busy:boolean;language:string;set:(weights:Record<string,number>)=>void}){
  const t=useT();
  const short=useExplanations()[0]==='short';
  const [search,setSearch]=useState(''),[changedOnly,setChangedOnly]=useState(false),[group,setGroup]=useState<KeyGroup|'all'>('all');
  const rows=keyRows(analysis.analysis.morphs??[],language==='zh-CN'?'zh':'en');
  const unknown=Object.keys(weights).filter(name=>!rows.some(row=>row.name===name));
  const changed=(row:KeyRow)=>(weights[row.name]??0)!==0;
  const count=(g:KeyGroup|'all')=>rows.filter(row=>g==='all'||row.group===g).length;
  const changedIn=(g:KeyGroup|'all')=>rows.filter(row=>(g==='all'||row.group===g)&&changed(row)).length;
  const groups=KEY_GROUPS.filter(g=>count(g)>0);
  const open=group!=='all'&&!groups.includes(group)?'all':group;
  const shown=rows.filter(row=>(open==='all'||row.group===open)&&(!changedOnly||changed(row))&&keyMatches(row,search));
  const setWeight=(name:string,value:number)=>{const next={...weights};const clamped=Math.min(1,Math.max(0,Number.isFinite(value)?value:0));if(clamped===0)delete next[name];else next[name]=clamped;set(next);};
  const list=useRef<HTMLDivElement>(null);
  useListHeight(list);
  if(!rows.length)return <p className="hint">{t('None of these shape keys is on your model file’s own meshes, so no expression can be made of them.')}</p>;
  return <>
    <div className="sk-tools">
      <input className="sk-search" type="search" value={search} placeholder={tp(rows.length,{other:'Name or file’s name… ({count})'})} aria-label={t('Find a key by its name or the file’s name')} onChange={event=>setSearch(event.target.value)}/>
      <span className="sk-tool-buttons">
        <button type="button" className="sk-toggle" aria-pressed={changedOnly} onClick={()=>setChangedOnly(value=>!value)}>{t('Changed only')} <small>{changedIn('all')}</small></button>
        <button type="button" className="tertiary sk-reset-all" disabled={busy||!changedIn('all')} onClick={()=>set({})}>{t('Reset all')}</button>
      </span>
    </div>
    <div className="sk-groups" role="group" aria-label={t('Groups of shape keys')}>
      {(['all',...groups] as const).map(g=><button key={g} type="button" className="sk-group" aria-pressed={open===g} onClick={()=>setGroup(g)}>{g==='all'?t('All'):t(GROUP_NAMES[g])} <small>{count(g)}</small>{changedIn(g)>0&&<span className="sk-dot" aria-hidden="true"/>}</button>)}
    </div>
    {unknown.length>0&&<div className="sk-missing"><p className="hint">{tp(unknown.length,{one:'{count} shape key of this expression is not in this model, and Prepare model stops while it is saved.',other:'{count} shape keys of this expression are not in this model, and Prepare model stops while they are saved.'})}</p><button type="button" className="tertiary" disabled={busy} onClick={()=>set(Object.fromEntries(Object.entries(weights).filter(([name])=>!unknown.includes(name))))}>{t('Remove them')}</button></div>}
    <div className="sk-list" ref={list} role="group" aria-label={t('Shape keys')}>
      {shown.length?KEY_GROUPS.map(g=>{const inGroup=shown.filter(row=>row.group===g);if(!inGroup.length)return null;const n=changedIn(g);
        return <section key={g} className="sk-group-rows" aria-label={t(GROUP_NAMES[g])}>
          <div className="sk-group-head">{t(GROUP_NAMES[g])} <small>{inGroup.length<count(g)?t('{shown} of {total}',{shown:inGroup.length,total:count(g)}):count(g)}</small>{n>0&&<small className="sk-changed">· {tp(n,{one:'{count} changed',other:'{count} changed'})}</small>}</div>
          {inGroup.map(row=><KeyRowView key={row.name} row={row} value={weights[row.name]??0} busy={busy} change={value=>setWeight(row.name,value)}/>)}
        </section>;})
        :<p className="sk-empty-list">{t('No key matches this search.')}</p>}
    </div>
    <div className="sk-notes-narrow"><p className="hint">{t(EXPRESSION_NOTE)}<EndMark><span className="sk-about">{t(NAMES_NOTE)}</span></EndMark></p>{!short&&<p className="sk-about">{t(NAMES_NOTE)}</p>}</div>
  </>;
}

/** One key: the readable name with the file's name small beside it (or the file's name alone,
 * marked when it has no word and is not in Latin letters), a slider, a number and a reset. */
function KeyRowView({row,value,busy,change}:{row:KeyRow;value:number;busy:boolean;change:(value:number)=>void}){
  const t=useT();
  // The name a screen reader hears: both names, so two keys with one readable name stay apart.
  const name=row.text?t('{name} ({file})',{name:row.text,file:row.label}):row.label;
  return <div className={`sk-row ${value!==0?'on':''}`}>
    {/* One line in a column of its own: a long name is cut, the whole name is in the hover. */}
    <span className="sk-name" title={name}>{row.text?<><strong>{row.text}</strong><small lang="ja">{row.label}</small></>
      :<><span className="sk-own" lang={row.noWord?'ja':undefined}>{row.label}</span>{row.noWord&&<span className="sk-noword" title={t('The app’s word list has no word for this name: it keeps the file’s own name.')}>{t('not translated')}</span>}</>}</span>
    <input type="range" min={0} max={1} step={.01} value={value} disabled={busy} aria-label={t('{label} slider',{label:name})} onChange={event=>change(Number(event.target.value))}/>
    <DecimalInput value={value} change={change} label={name} disabled={busy}/>
    <button type="button" className="sk-zero" disabled={busy} hidden={value===0} title={t('Back to 0')} aria-label={t('Back to 0: {name}',{name})} onClick={()=>change(0)}>↺</button>
  </div>;
}

/** The list fills the height left in the page's scrolling box below the tab strip (as the 3D view
 * beside it does), at least 240 px; below 960 px the CSS lets it grow and the page scrolls. */
function useListHeight(list:RefObject<HTMLDivElement|null>){
  const [tick,setTick]=useState(0);
  useEffect(()=>{const resize=()=>setTick(n=>n+1);window.addEventListener('resize',resize);return()=>window.removeEventListener('resize',resize);},[]);
  useLayoutEffect(()=>{
    const box=list.current;if(!box)return;
    const scroller=box.closest('.workspace')as HTMLElement|null,strip=box.closest('.prep-review-workspace')?.querySelector('[role="tablist"]');
    if(!scroller||!strip)return;
    const offset=box.getBoundingClientRect().top-strip.getBoundingClientRect().top;
    // 10 px above the strip once it is scrolled to the top, 28 px below the list for the card's foot.
    const height=Math.max(240,Math.floor(scroller.clientHeight-offset-10-28));
    if(scroller.clientHeight>0)box.style.setProperty('--sk-list-h',`${height}px`);
  });
  return tick;
}
