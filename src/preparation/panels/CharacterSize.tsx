// i18n-area: prepare
import { useId, useLayoutEffect, useState, useSyncExternalStore } from 'react';
import { useT } from '../../i18n';
import { CHARACTER_SIZES, nearestSize, otherSizeUsed, savedSize } from '../characterSize';
import type { LegFitAudit, LegJointFit, PreparationOptions } from '../models';
import { EndMark } from './ExplainedLine';
import { useExplanations } from '../../studio/Explanations';

const {min,automatic,max}=CHARACTER_SIZES;
/** How many Leg joints suggestions the check results show now. They name the same choice as the card's own advice,
 * so the card leaves its advice out while one is on the page. */
let legsAdvice=0;
const listeners=new Set<()=>void>();
const countLegsAdvice=(by:number)=>{legsAdvice+=by;listeners.forEach(listener=>listener());};
const listen=(listener:()=>void)=>{listeners.add(listener);return()=>{listeners.delete(listener);};};
/** Called by the check results: whether their Leg joints suggestion is on the page. */
export function useLegsAdviceShown(shown:boolean){
  useLayoutEffect(()=>{if(!shown)return;countLegsAdvice(1);return()=>countLegsAdvice(-1);},[shown]);
}
/** Character size under the Model fitting cards: a number box and a slider of one value. It is written once, when the
 * slider is let go or the box is left (Enter too), so one drag is one change; the automatic size is stored as no choice. */
export function CharacterSize({options,busy,leg,joints,legTitle,chooseJoints,changeOptions}:{options:PreparationOptions;busy:boolean;/** The last conversion's Leg joints record, while it is shown. */leg:LegFitAudit|null|undefined;/** The Leg joints choice to advise at this size (`jointsChoice`). */joints:LegJointFit|null;legTitle:(choice:LegJointFit)=>string;chooseJoints:(choice:LegJointFit)=>void;changeOptions:(values:Partial<PreparationOptions>)=>void}){
  const t=useT(),id=useId();
  const short=useExplanations()[0]==='short';
  const advisedBelow=useSyncExternalStore(listen,()=>legsAdvice>0);
  const used=options.fit_mode==='preserve_proportions',saved=savedSize(options);
  // What is typed or dragged and not written yet.
  const [draft,setDraft]=useState<string|null>(null);
  const typed=draft===null||draft.trim()===''?NaN:Number(draft);
  const at=Number.isFinite(typed)&&typed>=min&&typed<=max?typed:saved;
  function write(){
    if(draft===null)return;
    setDraft(null);
    if(!Number.isFinite(typed))return;
    const size=nearestSize(typed);
    if(size!==saved)changeOptions({fit_character_size:size===automatic?undefined:size,reviewed:false});
  }
  const about=<p className="prep-fit-size-line">{t('Sized by the head joint’s height above the ankles. Hair and hats are not counted.')}</p>;
  const other=used?otherSizeUsed(leg):null,off=busy||!used;
  return <div className={`prep-fit-size ${used?'':'off'}`} role="group" aria-labelledby={`${id}-name`}>
    <div className="prep-fit-size-head"><div className="prep-fit-size-name"><strong id={`${id}-name`}>{t('Character size')}</strong>{used&&<EndMark label={t('Character size')}>{about}</EndMark>}</div>
      <span className="prep-fit-size-box"><input type="number" aria-label={t('Character size in percent')} min={min} max={max} step={1} value={draft??saved} disabled={off} onChange={event=>setDraft(event.target.value)} onBlur={write} onKeyDown={event=>{if(event.key==='Enter')write();else if(event.key==='Escape')setDraft(null);}}/><span aria-hidden="true">%</span></span></div>
    <input type="range" aria-label={t('{label} slider',{label:t('Character size')})} aria-valuetext={`${Math.round(at)}%`} min={min} max={max} step={1} value={nearestSize(at)} disabled={off} onChange={event=>setDraft(event.target.value)} onPointerUp={write} onKeyUp={write} onBlur={write}/>
    <div className="prep-fit-size-marks" aria-hidden="true"><span>{min}%</span><span>{automatic}%</span><span>{max}%</span></div>
    {!used?<p className="prep-fit-size-line">{t('Not used with Match hero proportions: the hero’s joints set the character’s height there.')}</p>:!short&&about}
    {other&&<p className="prep-fit-size-line" role="status">{other.legs?t('The last conversion made the character {used}%: this Leg joints choice resizes it too.',{used:other.used})
      :t('The last conversion made the character {used}%: the fit for this hero’s unusual proportions resizes it too.',{used:other.used})}</p>}
    {joints&&!advisedBelow&&<div className="prep-check-suggestion" role="note"><p>{t('With this Leg joints choice, the size also moves the hips, knees and ankles against the hero’s joints; “{choice}” keeps them on the joints at any size.',{choice:legTitle(joints)})}</p><div className="row"><button disabled={busy} onClick={()=>chooseJoints(joints)}>{t('Choose “{choice}”',{choice:legTitle(joints)})}</button></div></div>}
  </div>;
}
