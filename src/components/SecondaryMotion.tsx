// i18n-area: physics
import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import { isReferencePreset, REFERENCE_PRESET, TUNED_HAZE_PRESET, type JsonValue, type Project, type SecondaryMotionChoices } from '../models';
import type { ProjectInspection } from '../build/models';
import { StateLabel } from './Primitives';
import { SelectField } from './CustomizationPages';
import { charmNamed, namedBreast, namedButt, rigidNamed } from '../preparation/secondary-bones';
import { STOPPED_BEFORE_MOVING_PARTS, stoppedBeforeMovingParts, type PreviewActions, type PreviewState } from './previewLink';
import { changedCount, kindName, KIND_LABELS, listOf, PhysicsPresets, shownPresetMessage, TuningSliders, tunedCount, withTuning, type PresetMessage, type TuningKind } from './MotionTuning';
import { m, mc, t, tc, tp, useT } from '../i18n';
import { sentences } from '../build/words';
import { preparedMotionRoots } from '../build/readiness';
import { partReasonSentence } from './partReasons';
import { limitHold } from './travelLimits';
import { api } from '../api';
import { carrierOf, forParts, leftOutOf, withBone, type PartBones } from './partBones';
import { Explain, useExplanations } from '../studio/Explanations';
/** Part types most models have, offered before an Analyze names this model's own. */
const COMMON_KINDS:TuningKind[]=['hair','streamer','tail','ear','cloth','long_skirt','accessory'];
/** A part kind as one word (Analyze's kinds and the part type choice), shown in lower case in English. */
const PART_KIND_WORDS:string[]=[mc('part kind','hair'),mc('part kind','streamer'),mc('part kind','tail'),mc('part kind','ear'),mc('part kind','cloth'),mc('part kind','long skirt'),mc('part kind','sheet'),mc('part kind','accessory'),mc('part kind','breast'),mc('part kind','butt'),mc('part kind','charm'),mc('part kind','rigid')];
/** A part kind's shown word (the saved kind stays the identifier; an unknown kind shows as it is). */
export const partKindWord=(kind:string)=>{const word=kind.replaceAll('_',' ');return PART_KIND_WORDS.includes(word)?tc('part kind',word):word;};
/** A part's line under its type: the analysis's reason (in the interface language where it is known) and the
 * app's own sentence after it, two sentences in either language. With no sentence of the app's the line stays
 * "reason. " as it always was. */
const reasonLine=(part:{reason:string;roll_locked:boolean;review_recommended:boolean})=>{
  const own=part.roll_locked?t('Twist protection planned.'):part.review_recommended?t('Review this part.'):'';
  const reason=partReasonSentence(part.reason);
  return own?sentences(reason,own):`${reason} `;
};
// `sentences`: two whole sentences one after the other (a space in English, none between two Chinese ones).

/** Part types that can be fine-tuned: from the last Analyze, the chosen part types, breast, butt and
 * charm groups, and any type already tuned. Before an Analyze every common type is offered (the
 * model's own types are not known yet). In the order of the labels. */
export function tunableKinds(project:Project,report:ProjectInspection|null):TuningKind[]{
  const cfg=project.customization.secondary_motion??{},selected=cfg.roots??preparedMotionRoots(project);
  const prepared=(project.preparation_options.physics_kinds??{}) as Record<string,unknown>;
  const found=new Set<string>(Object.keys(cfg.tuning??{}));
  const analyzed=report&&'dmx' in report?report.secondary_motion?.parts??[]:[];
  for(const part of analyzed)found.add(part.kind);
  if(!analyzed.length)for(const kind of COMMON_KINDS)found.add(kind);
  for(const root of selected){const kind=cfg.part_kinds?.[root]??prepared[root];if(typeof kind==='string')found.add(kind);}
  if(breastGroups(project,report).length)found.add('breast');
  if(buttGroups(project,report).some(root=>cfg.part_kinds?.[root]==='butt'))found.add('butt');
  if(charmGroups(project,report).some(root=>cfg.part_kinds?.[root]!=='rigid'))found.add('charm');
  return (Object.keys(KIND_LABELS) as TuningKind[]).filter(kind=>found.has(kind));
}
export { preparedMotionRoots } from '../build/readiness';
type Movement='automatic'|'balanced'|'stiff'|'soft';
type Update=(choice:Partial<SecondaryMotionChoices>)=>void;
/** Moving-part groups that are breasts: by name, by the preparation choice, or by the last Analyze. */
export function breastGroups(project:Project,report:ProjectInspection|null):string[]{
  const kinds=(project.preparation_options.physics_kinds??{}) as Record<string,unknown>;
  const analyzed=report&&'dmx' in report?report.secondary_motion?.parts??[]:[];
  return preparedMotionRoots(project).filter(root=>(namedBreast(root)||kinds[root]==='breast'||analyzed.some(p=>p.root===root&&p.kind==='breast'))&&!movesAsOther(analyzed,root,'breast'));
}
/** Analyze typed this breast- or butt-named group as another part: a longer part (a cape, a garment) hangs from the bone
 * and the group moves as that part (an MMD rig's 胸上2.L/R). Its switch would set Breast or Rigid and override that. */
const movesAsOther=(parts:{root:string;kind:string}[],root:string,kind:string)=>parts.some(p=>p.root===root&&p.kind!==kind&&p.kind!=='rigid');
/** Breast- or butt-named groups that move as the longer part hanging from them (see movesAsOther). */
function carryingGroups(project:Project,report:ProjectInspection|null,named:(root:string)=>boolean,kind:string):string[]{
  const analyzed=report&&'dmx' in report?report.secondary_motion?.parts??[]:[];
  return preparedMotionRoots(project).filter(root=>named(root)&&movesAsOther(analyzed,root,kind));
}
const carryingNote=(roots:string[],part:'breast'|'butt')=><div className="breast-motion-control"><p className="hint">{part==='breast'
  ?t('Breast motion: {roots} carry a longer part (a cape or garment) and move with it, so they do not bounce as breasts. To make them bounce instead, choose Breast as their part type on the Moving parts tab; a part typed Breast bounces only while Breast motion is on.',{roots:listOf(roots)})
  :t('Butt motion: {roots} carry a longer part (a cape or garment) and move with it, so they do not bounce as butts. To make them bounce instead, choose Butt as their part type on the Moving parts tab.',{roots:listOf(roots)})}</p></div>;
/** The on/off switch of a part type (a checkbox with the switch role, so it reads as on/off). */
function MotionSwitch({label,checked,disabled,onChange}:{label:string;checked:boolean;disabled:boolean;onChange:(on:boolean)=>void}){
  const t=useT();
  return <div className="motion-switch-row"><label className="motion-switch"><input type="checkbox" role="switch" checked={checked} disabled={disabled} onChange={event=>onChange(event.target.checked)}/><span className="motion-switch-track" aria-hidden="true"/><span className="motion-switch-label">{label}</span></label><span className="motion-switch-state" aria-hidden="true">{checked?t('On'):t('Off')}</span></div>;
}
/** Whether a part type's switch is on, shared by the switch and its chip so the two always agree. */
function selectedRoots(project:Project){const cfg=project.customization.secondary_motion??{};return cfg.roots??preparedMotionRoots(project);}
const allMoving=(project:Project,groups:string[])=>{const kinds=project.customization.secondary_motion?.part_kinds??{},selected=selectedRoots(project);return groups.length>0&&groups.every(root=>kinds[root]!=='rigid'&&selected.includes(root));};
function breastState(project:Project,report:ProjectInspection|null){
  const groups=breastGroups(project,report),wanted=project.preparation_options.breast_motion===true;
  // With Breast motion off or unset, Analyze holds every part typed Breast still (parts.rs still_breasts).
  return {groups,on:wanted&&allMoving(project,groups),wanted,carrying:carryingGroups(project,report,namedBreast,'breast')};
}
/** Whether the check of the prepared model found a chest pair (`api.chestPairFound`): null while it is read, when the
 * model was not prepared, or when it cannot be read. */
function useChestPair(project:Project,load:((project:Project)=>Promise<boolean|null>)|undefined):boolean|null{
  const [found,setFound]=useState<boolean|null>(null);
  const roles=JSON.stringify(project.preparation_options.source_roles??{});
  useEffect(()=>{
    let current=true;
    setFound(null);
    Promise.resolve().then(()=>load?load(project):null).then(value=>{if(current)setFound(typeof value==='boolean'?value:null);},()=>{if(current)setFound(null);});
    return ()=>{current=false;};
    // The check's result changes only with the prepared model and its roles.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  },[project.preparation_report,roles,load]);
  return found;
}
function buttState(project:Project,report:ProjectInspection|null){
  const groups=buttGroups(project,report);
  return {groups,on:allMoving(project,groups),wanted:project.preparation_options.butt_motion===true,carrying:carryingGroups(project,report,namedButt,'butt')};
}
/** One place to turn breast motion on or off and set its amount. It applies at
 * the next Analyze and Build when the prepared model already has breast bones;
 * otherwise it says what Model preparation needs to do. */
export function BreastMotion({project,update,preparation,openPreparation,disabled,report,loadChestPair=api.chestPairFound,loadChestPairMoves=api.chestPairMoves}:{project:Project;update:Update;preparation?:(values:Record<string,JsonValue>)=>void;openPreparation?:()=>void;disabled:boolean;report:ProjectInspection|null;/** Reads whether the check of the prepared model found a chest pair (`api.chestPairFound`). */loadChestPair?:(project:Project)=>Promise<boolean|null>;/** Reads whether that pair would move with Breast motion on (`api.chestPairMoves`). */loadChestPairMoves?:(project:Project)=>Promise<boolean|null>}){
  const t=useT();
  const cfg=project.customization.secondary_motion??{};
  const {groups:breasts,on,wanted,carrying}=breastState(project,report),kinds={...cfg.part_kinds};
  // Green when the check found a pair (Breast motion on or off), red only when it found none.
  const checked=useChestPair(project,loadChestPair),found=checked===true||breasts.length>0;
  // A pair no rule moves (a named pair under a joint of its own): preparing again changes nothing, so the hint says so.
  const moves=useChestPair(project,loadChestPairMoves),stays=checked===true&&moves===false;
  if(!breasts.length&&carrying.length)return carryingNote(carrying,'breast');
  const amount=(cfg.profiles?.[breasts[0]]??'automatic') as Movement;
  function toggle(enabled:boolean){
    if(!breasts.length){preparation?.({breast_motion:enabled});return;}
    // Off holds the breast bones still (they stay in the model); on bounces them.
    for(const root of breasts){if(enabled)kinds[root]='breast';else kinds[root]='rigid';}
    update({part_kinds:kinds,...(cfg.roots&&enabled?{roots:[...new Set([...cfg.roots,...breasts])]}:{})});
    if(enabled&&!wanted)preparation?.({breast_motion:true});
  }
  return <div className="breast-motion-control">
    <MotionSwitch label={t('Breast motion')} checked={on||(!breasts.length&&wanted)} disabled={disabled} onChange={toggle}/>
    {(found||checked===false)&&<p className={`chest-pair-notice ${found?'found':'none'}`}>{found?t('Chest pair found'):t('No chest pair found')}</p>}
    {breasts.length>0?<>
      <p className="hint">{on?t('On for {roots}. Applies at the next Analyze and Build; no conversion needed.',{roots:listOf(breasts)}):t('Off: {roots} follow the chest without bouncing.',{roots:listOf(breasts)})}</p>
      {on&&<SelectField label={t('Breast movement')} value={amount} values={[["automatic",t('Automatic bounce')],["soft",t('More movement')],["stiff",t('Stiffer')]]} onChange={value=>update({profiles:{...cfg.profiles,...Object.fromEntries(breasts.map(root=>[root,value as Movement]))}})} disabled={disabled}/>}
    </>:<p className="hint">{wanted?stays?t('The chest pair that was found is not a part that can move, so Breast motion changes nothing for this model.'):t('The prepared model has no breast bones that can move yet. On Prepare model, inspect again (breast bones are added where the chest has breasts), then click Prepare model again.'):t('Turn on to give the breasts a soft bounce. Prepare model then keeps or adds breast bones the next time you click Prepare model.')}{wanted&&!stays&&openPreparation&&<> <button type="button" className="tertiary" disabled={disabled} onClick={openPreparation}>{t('Open Prepare model')}</button></>}</p>}
  </div>;
}
/** Moving-part groups that are butts: by name, by the preparation choice, or by the last Analyze. */
export function buttGroups(project:Project,report:ProjectInspection|null):string[]{
  const kinds=(project.preparation_options.physics_kinds??{}) as Record<string,unknown>;
  const analyzed=report&&'dmx' in report?report.secondary_motion?.parts??[]:[];
  return preparedMotionRoots(project).filter(root=>(namedButt(root)||kinds[root]==='butt'||analyzed.some(p=>p.root===root&&p.kind==='butt'))&&!movesAsOther(analyzed,root,'butt'));
}
/** Butt motion, separate from breast motion and off by default: its own switch and amount (a smaller, stiffer bounce).
 * With butt bones in the prepared model it applies at the next Analyze and Build; otherwise Model preparation must keep
 * them first (convert again). */
export function ButtMotion({project,update,preparation,openPreparation,disabled,report}:{project:Project;update:Update;preparation?:(values:Record<string,JsonValue>)=>void;openPreparation?:()=>void;disabled:boolean;report:ProjectInspection|null}){
  const t=useT();
  const cfg=project.customization.secondary_motion??{};
  const {groups:butts,on,wanted,carrying}=buttState(project,report),kinds={...cfg.part_kinds};
  if(!butts.length&&carrying.length)return carryingNote(carrying,'butt');
  if(!butts.length&&!wanted)return null;
  const amount=(cfg.profiles?.[butts[0]]??'automatic') as Movement;
  function toggle(enabled:boolean){
    if(!butts.length){preparation?.({butt_motion:enabled});return;}
    for(const root of butts)kinds[root]=enabled?'butt':'rigid';
    update({part_kinds:kinds,...(cfg.roots&&enabled?{roots:[...new Set([...cfg.roots,...butts])]}:{})});
  }
  return <div className="breast-motion-control">
    <MotionSwitch label={t('Butt motion')} checked={on||(!butts.length&&wanted)} disabled={disabled} onChange={toggle}/>
    {butts.length>0?<>
      <p className="hint">{on?t('On for {roots}: a small bounce, stiffer than breasts. Applies at the next Analyze and Build.',{roots:listOf(butts)}):t('Off: {roots} follow the hips without bouncing.',{roots:listOf(butts)})}</p>
      {on&&<SelectField label={t('Butt movement')} value={amount} values={[["automatic",t('Automatic small bounce')],["soft",t('More movement')],["stiff",t('Stiffer')]]} onChange={value=>update({profiles:{...cfg.profiles,...Object.fromEntries(butts.map(root=>[root,value as Movement]))}})} disabled={disabled}/>}
    </>:<p className="hint">{t('The prepared model has no butt bones that can move yet. On the Moving parts tab of Prepare model, turn on Keep butt bones (for butt motion), then click Prepare model again.')}{openPreparation&&<> <button type="button" className="tertiary" disabled={disabled} onClick={openPreparation}>{t('Open Prepare model')}</button></>}</p>}
  </div>;
}
/** Moving-part groups that are charms (gun charms, keychains, pendants): by name, by the preparation's part type for
 * parts hanging from the gun, or by the last Analyze (a part on a fitted gun's weapon bone). */
export function charmGroups(project:Project,report:ProjectInspection|null):string[]{
  const kinds=(project.preparation_options.physics_kinds??{}) as Record<string,unknown>;
  const analyzed=report&&'dmx' in report?report.secondary_motion?.parts??[]:[];
  return preparedMotionRoots(project).filter(root=>charmNamed(root)||kinds[root]==='charm'||analyzed.some(p=>p.root===root&&p.kind==='charm'));
}
/** Gun charm motion on or off, and how much. Off holds the charms still on the gun (part type Rigid); no conversion needed. */
export function CharmMotion({project,update,disabled,report}:{project:Project;update:Update;disabled:boolean;report:ProjectInspection|null}){
  const t=useT();
  const cfg=project.customization.secondary_motion??{};
  const charms=charmGroups(project,report),kinds={...cfg.part_kinds};
  if(!charms.length)return null;
  const on=allMoving(project,charms);
  const amount=(cfg.profiles?.[charms[0]]??'automatic') as Movement;
  function toggle(enabled:boolean){
    for(const root of charms)kinds[root]=enabled?'charm':'rigid';
    update({part_kinds:kinds,...(cfg.roots&&enabled?{roots:[...new Set([...cfg.roots,...charms])]}:{})});
  }
  return <div className="breast-motion-control">
    <MotionSwitch label={t('Gun charm motion')} checked={on} disabled={disabled} onChange={toggle}/>
    <p className="hint">{on?t('On for {roots}: a light swing that settles quickly and does not sag into the gun. Applies at the next Analyze and Build.',{roots:listOf(charms)}):t('Off: {roots} stay still on the gun.',{roots:listOf(charms)})}</p>
    {on&&<SelectField label={t('Charm movement')} value={amount} values={[["automatic",t('Automatic light swing')],["soft",t('More movement')],["stiff",t('Stiffer')]]} onChange={value=>update({profiles:{...cfg.profiles,...Object.fromEntries(charms.map(root=>[root,value as Movement]))}})} disabled={disabled}/>}
  </div>;
}
/** Ear names, as the native part rule reads them (parts.rs semantic): ear, ears or mimi as a word, or 耳. */
export const earNamed=(name:string)=>name.toLowerCase().split(/[^a-z0-9]+/).some(s=>['ear','ears','mimi'].includes(s))||name.includes('耳');
/** Moving-part groups that are ears: by name, by the preparation's part type, or by the last Analyze. */
export function earGroups(project:Project,report:ProjectInspection|null):string[]{
  const kinds=(project.preparation_options.physics_kinds??{}) as Record<string,unknown>;
  const analyzed=report&&'dmx' in report?report.secondary_motion?.parts??[]:[];
  return preparedMotionRoots(project).filter(root=>(earNamed(root)&&!rigidNamed(root))||kinds[root]==='ear'||analyzed.some(p=>p.root===root&&p.kind==='ear'));
}
/** Ear motion on (the default) or off. Off holds the ears still on the head (part type Rigid); on returns them to automatic ear motion.
 * As Breast, Butt and Charm: on only while every ear part is ticked and moving (`allMoving`), so with an ear unticked the switch
 * reads Off and its click (On) ticks the ears again; Off writes Rigid only for ticked ears (Analyze refuses a part type on an
 * unticked group). */
export function EarMotion({project,update,disabled,report}:{project:Project;update:Update;disabled:boolean;report:ProjectInspection|null}){
  const t=useT();
  const cfg=project.customization.secondary_motion??{};
  const ears=earGroups(project,report);
  if(!ears.length)return null;
  const on=allMoving(project,ears);
  function toggle(enabled:boolean){
    const kinds={...cfg.part_kinds},selected=selectedRoots(project);
    for(const root of ears){if(enabled)delete kinds[root];else if(selected.includes(root))kinds[root]='rigid';}
    update({part_kinds:kinds,...(cfg.roots&&enabled?{roots:[...new Set([...cfg.roots,...ears])]}:{})});
  }
  return <div className="breast-motion-control">
    <MotionSwitch label={t('Ear motion')} checked={on} disabled={disabled} onChange={toggle}/>
    <p className="hint">{on?t('On for {roots}: the ears sway lightly with the head. Applies at the next Analyze and Build.',{roots:listOf(ears)}):t('Off: {roots} follow the head without moving; anything hanging from them, such as earrings in the same group, stays still too.',{roots:listOf(ears)})}</p>
  </div>;
}
/** A part type with its own on/off switch (breasts, butt, gun charms, ears), as its chip and panel show it:
 * `off` when the switch is off, `bones` when the prepared model has groups of that type to move.
 * Null when the switch is not offered (no such groups and nothing asked for). The label is English. */
type SwitchInfo={label:string;off:boolean;bones:boolean};
function switchInfo(kind:TuningKind,project:Project,report:ProjectInspection|null):SwitchInfo|null{
  if(kind==='breast'){const s=breastState(project,report);return {label:m('Breast motion'),bones:s.groups.length>0,off:s.groups.length?!s.on:s.carrying.length?false:!s.wanted};}
  if(kind==='butt'){const s=buttState(project,report);if(!s.groups.length&&!s.wanted&&!s.carrying.length)return null;return {label:m('Butt motion'),bones:s.groups.length>0,off:s.groups.length?!s.on:s.carrying.length?false:!s.wanted};}
  if(kind==='charm'){const charms=charmGroups(project,report);return charms.length?{label:m('Gun charm motion'),bones:true,off:!allMoving(project,charms)}:null;}
  if(kind==='ear'){const ears=earGroups(project,report);return ears.length?{label:m('Ear motion'),bones:true,off:!allMoving(project,ears)}:null;}
  return null;
}
/** The chips: every part type, always, in the order of the labels (a type's values are kept for a
 * model that has it, so the list never changes with the analysis), and the switches that are offered
 * (so a type switched off is marked Off and can be switched on again). */
function partChips(project:Project,report:ProjectInspection|null){
  const switches=new Map<TuningKind,SwitchInfo>();
  for(const kind of ['breast','butt','charm','ear'] as TuningKind[]){const info=switchInfo(kind,project,report);if(info)switches.set(kind,info);}
  // Sheets only on a model that has them (the detection found one, or the type is chosen or tuned).
  const cfg=project.customization.secondary_motion,analyzed=report&&'dmx' in report?report.secondary_motion?.parts??report.secondary_motion?.preview_nodes??[]:[];
  const sheets=analyzed.some(part=>part.kind==='sheet')||Boolean(cfg?.tuning?.sheet)||Object.values(cfg?.part_kinds??{}).includes('sheet');
  return {kinds:(Object.keys(KIND_LABELS) as TuningKind[]).filter(kind=>kind!=='sheet'||sheets),switches};
}
/** How many parts of each type the last Analyze recorded (rigid parts left out), or null when it
 * recorded none: the numbers on the chips. Read from that report also after a slider made it stale. */
export function partCounts(report:ProjectInspection|null|undefined):Map<string,number>|null{
  if(!report||!('dmx' in report))return null;
  const parts=report.secondary_motion?.parts??report.secondary_motion?.preview_nodes??report.motion_preview_nodes??[];
  const roots=new Map<string,Set<string>>();
  for(const part of parts){if(part.kind==='rigid')continue;const set=roots.get(part.kind)??new Set<string>();set.add(part.root);roots.set(part.kind,set);}
  return roots.size?new Map([...roots].map(([kind,set])=>[kind,set.size])):null;
}


/** The chip Fine-tune shows: the one chosen, or the first changed type, or the first type the model
 * has (`counts`), or the first type. */
export function fineTuneChip(project:Project,report:ProjectInspection|null,chosen:TuningKind|null,counts:Map<string,number>|null=null):TuningKind|null{
  const {kinds}=partChips(project,report),tuning=project.customization.secondary_motion?.tuning;
  return chosen&&kinds.includes(chosen)?chosen:kinds.find(kind=>changedCount(tuning?.[kind])>0)??kinds.find(kind=>(counts?.get(kind)??0)>0)??kinds[0]??null;
}

/** Part-type chips (a tab list: arrow keys, Home and End move between them) and the panel of the chosen type.
 * `chosen`/`choose`: the chip, held by the page so labels on the character can pick it and it survives a tab switch. */
function FineTune({project,update,disabled,report,preparation,openPreparation,chosen:held,choose,counts=null,explain=null}:{/** In Short, the sliders' "?" at the end of the type's heading line. */explain?:ReactNode;project:Project;update:Update;disabled:boolean;report:ProjectInspection|null;preparation?:(values:Record<string,JsonValue>)=>void;openPreparation?:()=>void;chosen?:TuningKind|null;choose?:(kind:TuningKind)=>void;/** Parts per type from the last Analyze (the chips' numbers), or null before one recorded any. */counts?:Map<string,number>|null}){
  const t=useT();
  const cfg=project.customization.secondary_motion??{};
  const {kinds,switches}=partChips(project,report);
  const [own,setOwn]=useState<TuningKind|null>(null);
  const chosen=choose?held??null:own,setChosen=choose??setOwn;
  const tabs=useRef(new Map<TuningKind,HTMLButtonElement>());
  const id=useId();
  const changed=(kind:TuningKind)=>changedCount(cfg.tuning?.[kind]);
  const active=fineTuneChip(project,report,chosen,counts);
  // After an Analyze the boxes show in two rows, the types the model has first; the list keeps the labels'
  // order (CSS order places the boxes) and the arrow keys go in the shown order.
  const present=counts?kinds.filter(kind=>(counts.get(kind)??0)>0):[],absent=kinds.filter(kind=>!present.includes(kind));
  const order=[...present,...absent],split=present.length>0&&absent.length>0;
  if(!active)return null;
  function move(event:KeyboardEvent<HTMLDivElement>){
    const at=order.indexOf(active!);
    const next=({ArrowRight:at+1,ArrowDown:at+1,ArrowLeft:at-1,ArrowUp:at-1,Home:0,End:order.length-1} as Record<string,number>)[event.key];
    if(next===undefined)return;
    event.preventDefault();
    event.stopPropagation();
    const kind=order[(next+order.length)%order.length];
    setChosen(kind);tabs.current.get(kind)?.focus();
  }
  const info=switches.get(active),count=changed(active),label=kindName(active);
  // Only from a current Automatic analysis (the page passes no report otherwise), never while the type's switch is off.
  const analyzed=report&&'dmx' in report?report:null;
  const hold=analyzed?.secondary_motion?.preview_nodes&&!info?.off?limitHold(analyzed.secondary_motion.preview_nodes,active,cfg.tuning?.[active],analyzed.motion_travel_before_body):null;
  const props={project,update,disabled,report};
  const control:ReactNode=active==='breast'?<BreastMotion {...props} preparation={preparation} openPreparation={openPreparation}/>:active==='butt'?<ButtMotion {...props} preparation={preparation} openPreparation={openPreparation}/>:active==='charm'?<CharmMotion {...props}/>:active==='ear'?<EarMotion {...props}/>:active==='sheet'?<p className="hint">{t('Cloth made of many bones side by side. Neighbouring bones are linked, so each sheet hangs from where it is fixed and swings as one piece.')}</p>:null;
  return <>
    <div className={`tune-chips physics-types${split?' split':''}`} role="tablist" aria-label={t('Part types to fine-tune')} onKeyDown={move}>
      {split&&<><span className="physics-types-label" aria-hidden="true" style={{order:0}}>{t('In your model')}</span><span className="physics-types-label later" aria-hidden="true" style={{order:present.length+1}}>{t('Not in your model: values kept for any model that has them')}</span></>}
      {kinds.map(kind=>{const n=changed(kind),off=switches.get(kind)?.off,parts=counts?.get(kind)??0;
        // The name in one piece: a browser puts a space before the hidden count's comma otherwise.
        const name=`${kindName(kind)}${off?` ${t('Off')}`:''}${n>0?tp(n,{other:', {count} changed'}):''}${parts>0?tp(parts,{one:', {count} part in your model',other:', {count} parts in your model'}):''}`;
        return <button key={kind} type="button" role="tab" aria-label={name} id={`${id}-${kind}`} aria-selected={kind===active} aria-controls={`${id}-panel`} tabIndex={kind===active?0:-1}
        ref={element=>{if(element)tabs.current.set(kind,element);else tabs.current.delete(kind);}} className={`tune-chip physics-type ${off===undefined?'':off?'switch off':'switch on'} ${n?'changed':''} ${counts&&!parts?'absent':''}`} style={split?{order:order.indexOf(kind)+(parts?1:2)}:undefined} onClick={()=>setChosen(kind)}>
        {n>0&&<span className="tune-dot" aria-hidden="true"/>}<span>{kindName(kind)}</span>{off&&<>{' '}<small>{t('Off')}</small></>}{parts>0&&<span className="tune-chip-count" aria-hidden="true">{parts}</span>}{n>0&&<span className="sr-only">{tp(n,{other:', {count} changed'})}</span>}
      </button>;})}
    </div>
    <div className="tune-panel" role="tabpanel" id={`${id}-panel`} aria-labelledby={`${id}-${active}`}>
      <div className="tune-panel-head"><h3>{label}</h3>{count>0&&<span className="tune-count">{tp(count,{one:'{count} changed',other:'{count} changed'})}</span>}{explain}{count>0&&<button type="button" className="tertiary compact" disabled={disabled} onClick={()=>update({tuning:withTuning(cfg.tuning,active,null)})}>{t('Reset {kind}',{kind:label.toLowerCase()})}</button>}</div>
      {counts&&!(counts.get(active)??0)&&!info?.bones&&<p className="hint tune-absent">{t('Your model had no {kind} at the last Analyze. These values are kept for any model that has them.',{kind:label.toLowerCase()})}</p>}
      {control}
      {(!info||info.bones)&&<TuningSliders kind={active} cfg={cfg} update={update} disabled={disabled||Boolean(info?.off)}/>}
      {hold&&<p className="hint tune-limit-note" role="status">{hold.limit==='body'?t('Most joints of {kind} are held by their travel limit, which keeps them off the body, more than by their pull: Stiffness changes little here. Swing range widens that limit.',{kind:label.toLowerCase()}):t('Most joints of {kind} are held by a fixed travel limit more than by their pull: Stiffness changes little here, and no slider on this page widens that limit.',{kind:label.toLowerCase()})}</p>}
      {info?.bones&&info.off&&<p className="hint tune-off-reason">{t('{name} is off, so these sliders do nothing. Turn it on above to fine-tune {kind}.',{name:t(info.label),kind:label.toLowerCase()})}</p>}
    </div>
  </>;
}

/** What every piece of the Automatic motion controls takes. */
export type MotionProps={expert?:boolean;/** Whether this build carries the reference presets (optional data); otherwise only Automatic is offered. */referencePresets?:boolean;project:Project;update:Update;disabled:boolean;report:ProjectInspection|null;fresh:boolean;preparation?:(values:Record<string,JsonValue>)=>void;openPreparation?:()=>void};

/** The state the pieces share, from the project and the last Analyze. */
function motionState({project,report,fresh}:MotionProps){
  const cfg=project.customization.secondary_motion??{},roots=preparedMotionRoots(project);
  const selected=cfg.roots??roots,reference=cfg.preset===REFERENCE_PRESET,refPreset=isReferencePreset(cfg.preset);
  const checked=fresh&&report&&'dmx' in report?report.secondary_motion:null;
  const waitingForMapping=fresh&&report&&'dmx' in report&&!checked&&report.unresolved_meshes.length>0;
  // Kept moving-part bones only in meshes left out of the build (issue #5).
  const leftOut=fresh&&report&&'dmx' in report&&!checked?report.secondary_meshes_left_out??[]:[];
  const waiting=leftOut.length?t('add {meshes} to the main body node on step 4, Mesh mapping, then Analyze again',{meshes:listOf(leftOut)}):waitingForMapping?t('complete Mesh mapping, then Analyze again'):t('analyze to check');
  // The preparation showed its detected groups and there were none: nothing in the rig can move.
  const offered=project.preparation_options.physics_offered;
  const nothingDetected=Array.isArray(offered)&&offered.length===0;
  const presetHint=reference?t('Accepted back streamers: flexible along their length, with anti-twist, damping and travel limits. Hair, ears, white cloth and tail keep their accepted tuning. Analyze fits the preset to compatible conversions of the reference model, including Preserve source proportions.'):refPreset?t('Uses the exact tuned setup: accepted hair and tail, stiffer top ears, more movement in the back strips. Analyze fits the preset to compatible conversions of the reference model.'):t('Build creates and compiles motion for the physics groups kept during model preparation. Body joints are excluded. Hair, streamers, tails, ears, long skirts, cloth and optional breast motion receive separate defaults. Halos, hats and hairpins stay rigid. Hair, tail and streamer chains receive automatic twist protection.');
  return {cfg,roots,selected,refPreset,checked,waiting,nothingDetected,presetHint,fineTune:!refPreset&&roots.length>0,tuned:tunedCount(cfg),rep:fresh?report:null};
}
const emptyText=(nothingDetected:boolean)=>nothingDetected?t('No moving parts were found in your model’s rig. Automatic secondary motion moves the hair, cloth and tail bones a model already has; clothes weighted only to body bones cannot move.'):t('No prepared physics groups are saved. On the Moving parts tab of Prepare model, turn on Keep existing physics bones (rig only), then click Prepare model again.');
const groupCount=(n:number)=>tp(n,{one:'{count} group',other:'{count} groups'});

/** The top bar's status line in Automatic mode: what the last Analyze recorded, or what is missing. */
export function motionStatusLine(props:MotionProps):string{
  const {roots,selected,refPreset,checked,waiting,nothingDetected}=motionState(props);
  if(!roots.length)return nothingDetected?t('No moving parts found in your model’s rig'):t('No prepared physics groups saved');
  if(!checked)return `${tp(refPreset?roots.length:selected.length,{one:'{count} group selected',other:'{count} groups selected'})} · ${waiting}`;
  const bones=checked.preview_nodes?.length??0,kinds=new Set((checked.parts??checked.preview_nodes??[]).map(part=>part.kind).filter(kind=>kind!=='rigid')).size;
  return [groupCount(checked.groups.length),bones?tp(bones,{one:'{count} moving bone',other:'{count} moving bones'}):'',kinds?tp(kinds,{one:'{count} part type',other:'{count} part types'}):'',t('recorded by the last Analyze')].filter(Boolean).join(' · ');
}
/** The status words of the Fine-tune and Moving parts tabs in Automatic mode. */
export function motionTabWords(props:MotionProps){
  const {roots,refPreset,fineTune,tuned}=motionState(props);
  return {
    finetune:fineTune?(tuned?{status:tp(tuned,{one:'{count} changed',other:'{count} changed'}),tone:'changed' as const}:{status:t('all automatic'),tone:'quiet' as const}):refPreset?{status:t('preset'),tone:'quiet' as const}:{status:t('no parts'),tone:'attention' as const},
    parts:fineTune?{status:groupCount(roots.length),tone:'quiet' as const}:refPreset?{status:t('preset'),tone:'quiet' as const}:{status:t('none kept'),tone:'attention' as const},
  };
}

/** The preset choice, saved presets, the changed count and Reset all (the page's top bar). */
export function MotionTools(props:MotionProps){
  const t=useT();
  const {update,disabled,expert=true,referencePresets=true}=props;
  const {cfg,refPreset,fineTune,tuned}=motionState(props);
  const referenceOptions:[string,string][]=[[REFERENCE_PRESET,m('Reference hair and cloth')],[TUNED_HAZE_PRESET,m('Tuned Haze conversion')]];
  // A build without the optional reference data lists only Automatic; a project saved with a preset still shows its choice so the note below can explain it.
  const presetOptions:[string,string][]=[["automatic",t('Automatic — match movement to each part')],...(referencePresets?referenceOptions.map(([key,text]):[string,string]=>[key,t(text)]):referenceOptions.filter(([key])=>key===cfg.preset).map(([key,text]):[string,string]=>[key,t('{name} (not included in this build)',{name:t(text)})]))];
  const [confirming,setConfirming]=useState(false);
  // Kept as English with its values (or the backend's words) and drawn translated, so it follows a change of language.
  const [presetMessage,setPresetMessage]=useState<PresetMessage|null>(null);
  const presetId=useId();
  return <div className="motion-tools">
    {(expert||refPreset)&&<span className="motion-preset-select" title={t('Secondary motion preset')}><label htmlFor={presetId}>{t('Preset')}</label><select id={presetId} aria-label={t('Secondary motion preset')} className="compact" value={cfg.preset??'automatic'} disabled={disabled} onChange={event=>update({preset:event.target.value as SecondaryMotionChoices['preset']})}>{presetOptions.map(([key,text])=><option value={key} key={key}>{text}</option>)}</select></span>}
    {fineTune&&<PhysicsPresets cfg={cfg} update={update} disabled={disabled} report={setPresetMessage}/>}
    {fineTune&&<span className={`tune-count ${tuned?'':'quiet'}`} title={tuned?tp(tuned,{one:'{count} setting changed from automatic',other:'{count} settings changed from automatic'}):t('Every slider is at automatic')}>{tuned?tp(tuned,{one:'{count} changed',other:'{count} changed'}):t('All automatic')}</span>}
    {fineTune&&tuned>0&&!confirming&&<button type="button" className="tertiary compact" disabled={disabled} onClick={()=>setConfirming(true)}>{t('Reset all…')}</button>}
    {fineTune&&presetMessage&&<p className="hint motion-studio-message" role="status">{shownPresetMessage(presetMessage)}</p>}
    {fineTune&&confirming&&<div className="capability-notice tuning-reset-warning" role="alertdialog" aria-label={t('Reset all fine-tuning')}><strong>{t('Put every slider back to automatic?')}</strong><p>{tp(tuned,{one:'{count} setting across all part types will be cleared. Saved presets are kept; the next Analyze and Build use the automatic values.',other:'{count} settings across all part types will be cleared. Saved presets are kept; the next Analyze and Build use the automatic values.'})}</p><div className="row"><button type="button" className="primary" disabled={disabled} onClick={()=>{update({tuning:{}});setConfirming(false);}}>{t('Reset all')}</button><button type="button" onClick={()=>setConfirming(false)}>{t('Keep my values')}</button></div></div>}
  </div>;
}

/** The line above the sliders that says why they are not seen working in the preview, with the
 * one button that fixes it: load the character, go to Build & install for an Analyze, or switch
 * to Movement (exactly the preview's own Movement button). Quiet when the sliders are seen working.
 * `flash`: a counter the page raises when a slider changed while the line shows; each new value
 * highlights the line once. It never switches the view by itself. */
export function PreviewHint({state,actions,next,openMapping,flash=0}:{state:PreviewState|null;actions:{current:PreviewActions};next?:()=>void;/** Opens step 4, Mesh mapping. */openMapping?:()=>void;flash?:number}){
  const t=useT();
  if(!state)return null;
  const line=(text:string,button?:ReactNode)=><div key={flash} className={`preview-hint ${flash?'flash':''}`} role="status"><span>{text}</span>{button}</div>;
  if(!state.loaded)return line(t('Your character is not shown yet, so the sliders cannot be seen working.'),<button type="button" className="primary compact" disabled={!state.canMove} onClick={()=>actions.current.load?.()}>{t('Show my character')}</button>);
  if(state.analyzing&&!state.nodes)return line(t('Analyzing your moving parts… they swing here when it finishes.'));
  // The mapping needs a choice, or changed since the last Analyze: one large button, hard to miss.
  const toMapping=openMapping??actions.current.openMapping;
  if(state.mapping==='choice')return line(t('Mesh mapping needs a choice: some parts of the hero have none yet. Choose them on step 4, then Analyze.'),toMapping&&<button type="button" className="primary big-action" onClick={toMapping}>{t('Go to Mesh mapping')}</button>);
  if((state.mapping==='changed'||state.mapping==='inputs')&&!state.analyzing)return line(state.mapping==='changed'?t('Mesh mapping changed since the last analysis. The sliders work on what that analysis found; Analyze now to include the new mapping.'):t('Your choices changed since the last analysis. The sliders work on what that analysis found; Analyze now to include them.'),<button type="button" className="primary big-action" disabled={!state.canMove} onClick={()=>actions.current.analyze?.()}>{t('Analyze now')}</button>);
  // The Movement button analyzes by itself when nothing is analyzed yet, so one click is enough here.
  if(!state.nodes&&!state.analyzed)return line(t('Nothing is analyzed yet in this session. See it move analyzes your moving parts first, then shows them moving.'),<button type="button" className="primary compact" disabled={!state.canMove} onClick={()=>actions.current.showMovement?.()}>{t('See it move')}</button>);
  if(!state.nodes&&state.stopped)return line(t(STOPPED_BEFORE_MOVING_PARTS),toMapping?<button type="button" className="primary compact" onClick={toMapping}>{t('Go to Mesh mapping')}</button>:next&&<button type="button" className="primary compact" onClick={next}>{t('Go to Build & install')}</button>);
  if(!state.nodes)return line(t('The last Analyze recorded nothing that swings: check the Moving parts tab, then Analyze again on Build & install.'),next&&<button type="button" className="primary compact" onClick={next}>{t('Go to Build & install')}</button>);
  if(state.mode==='still')return line(t('The sliders show in Movement.'),<button type="button" className="primary compact" disabled={!state.canMove} onClick={()=>actions.current.showMovement?.()}>{t('See it move')}</button>);
  return <p className="hint preview-hint-quiet" role="status">{tp(state.nodes,{one:'{count} moving bone follows your sliders.',other:'{count} moving bones follow your sliders.'})}</p>;
}
/** Whether the line asks for something (any state other than the sliders working in Movement). */
export const previewHintShown=(state:PreviewState|null)=>Boolean(state&&(!state.loaded||!state.nodes||state.mode==='still'||state.mapping));

/** The Fine-tune tab: part-type chips, the chosen type's switch and sliders, and their notes. */
export function MotionFineTune({chosen,choose,previewHint,lastReport=null,...props}:MotionProps&{chosen?:TuningKind|null;choose?:(kind:TuningKind)=>void;/** The line about the preview (PreviewHint), right above the sliders. */previewHint?:ReactNode;/** The last model report, also when a slider made it stale: only the chips' numbers read it. */lastReport?:ProjectInspection|null}){
  const t=useT();
  const {project,update,disabled,preparation,openPreparation,referencePresets=true}=props;
  const {roots,refPreset,nothingDetected,presetHint,fineTune,rep}=motionState(props);
  const counts=partCounts(lastReport??rep);
  const short=useExplanations()[0]==='short';
  // In Short every "?" ends the line it explains: the types' one ends the heading's line, the sliders' one the type's heading.
  const typesHint=<Explain label={t('Fine-tune movement')}><p className="hint tune-common">{counts?t('The number is how many parts of that type your model had at the last Analyze. Types without a number are not in it; their values are kept for any model that has them.'):t('Every part type is listed. After the next Analyze, each type your model has shows how many parts it has.')}</p></Explain>;
  const slidersHint=<Explain><p className="hint">{t('Each slider starts at the automatic value. The change applies to every part of that type at the next Analyze and Build; a part\'s own Movement choice on the Moving parts tab is applied first.')}</p></Explain>;
  return <div className="motion-studio-controls">
    {short&&fineTune?<div className="motion-studio-label-line"><h3 className="motion-studio-label">{t('Fine-tune movement')}</h3>{typesHint}</div>:<h3 className="motion-studio-label">{t('Fine-tune movement')}</h3>}
    {refPreset&&<>{!referencePresets&&<p className="hint">{t('This copy of the app was built without the reference presets. Choose Automatic; Analyze stops with that message otherwise.')}</p>}<p className="hint">{presetHint}</p><p className="hint">{t('The fine-tune sliders, the motion switches and the Moving parts tab apply to the Automatic preset only.')}</p></>}
    {roots.length===0&&<p role="status" className="motion-empty">{emptyText(nothingDetected)}</p>}
    {!refPreset&&roots.length===0&&<><BreastMotion project={project} update={update} preparation={preparation} openPreparation={openPreparation} disabled={disabled} report={rep}/><ButtMotion project={project} update={update} preparation={preparation} openPreparation={openPreparation} disabled={disabled} report={rep}/></>}
    {fineTune&&<>
      {!short&&typesHint}
      {previewHint}
      <FineTune project={project} update={update} disabled={disabled} report={rep} preparation={preparation} openPreparation={openPreparation} chosen={chosen} choose={choose} counts={counts} explain={short?slidersHint:null}/>
      {!short&&slidersHint}
    </>}
  </div>;
}

type Filter='all'|'changed'|'still';
/** Rigid parts with this many joints or more are worth a look: the line above the list says how many
 * parts are not simulated (ornaments typed Rigid by their name are easy to miss). */
export const LONG_STILL_PART_JOINTS=3;
/** The part type choices: the saved value and its shown name. */
/** Sheet is offered only on a part the detection found to be a sheet (or already typed Sheet): a sheet
 * moves along the model's own joints, which only the detection plans. */
export const sheetOffered=(analyzed:string|undefined,chosen:string|undefined)=>analyzed==='sheet'||chosen==='sheet';
const PART_TYPE_CHOICES:[string,string][]=[["hair",m('Hair')],["streamer",m('Streamer / ribbon')],["tail",m('Tail')],["ear",m('Ear')],["cloth",m('Cloth')],["long_skirt",m('Long skirt')],["sheet",m('Sheet (cloth of many bones)')],["accessory",m('Accessory')],["breast",m('Breast (gentle spring)')],["butt",m('Butt (small bounce)')],["charm",m('Charm (light swing)')],["rigid",m('Rigid — follows its bone')]];
/** "Bones ▾" under a moving part: opens the part's ticks (BoneTicks) and says how many of its bones are left out. Not
 * shown for a part of one bone (nothing to leave out). */
function BoneToggle({root,part,ready,open,toggle,cfg}:{root:string;part:PartBones|null;ready:boolean;open:boolean;toggle:()=>void;cfg:SecondaryMotionChoices}){
  const t=useT();
  if(!ready||(part&&part.bones.length<2))return null;
  const out=part?leftOutOf(part,cfg.left_out_bones).size:0;
  return <span className="moving-parts-bones-toggle">
    <button type="button" aria-expanded={open} aria-controls={`bones-${groupKey(root)}`} onClick={toggle}>{t('Bones')} <span aria-hidden="true">{open?'▴':'▾'}</span></button>
    {part&&out>0&&<>{' · '}<span className="moving-parts-bones-count">{tp(part.bones.length,{other:'{out} of {count} bones left out'},{out})}</span></>}
  </span>;
}
/** An id-safe form of a part's root. */
const groupKey=(root:string)=>Array.from(root).map(c=>/[A-Za-z0-9_-]/.test(c)?c:`-${c.codePointAt(0)!.toString(16)}`).join('');
/** A moving part's bones, one tick each: an unticked bone is left out and moves with the bone above it (applies at the
 * next Analyze and Build; the prepared model stays as it is). The first bone cannot be unticked: the part is. */
function BoneTicks({root,part,cfg,update,disabled}:{root:string;part:PartBones|null;cfg:SecondaryMotionChoices;update:Update;disabled:boolean}){
  const t=useT();
  const out=part?leftOutOf(part,cfg.left_out_bones):new Set<string>();
  return <div id={`bones-${groupKey(root)}`} className="moving-parts-bones" role="group" aria-label={t('Bones of {root}',{root})}>
    {part?<>
      <p className="hint">{t('Untick a bone to leave it out: it then moves with the bone above it, and the bones below it keep moving. Applies at the next Analyze and Build; no need to prepare the model again.')}</p>
      <ul>{part.bones.map((bone,i)=>{const left=out.has(bone.name);return <li key={bone.name} className={left?'left-out':''}>
        <label className="checkbox"><input type="checkbox" checked={!left} disabled={disabled||i===0} onChange={event=>update({left_out_bones:withBone({...cfg.left_out_bones,[root]:[...out]},root,bone.name,!event.target.checked)})}/><code>{bone.name}</code></label>
        {i===0?<small>{t('first bone: untick the whole part above instead')}</small>:left?<small>{t('left out: moves with {bone}',{bone:carrierOf(part,bone.name,out)})}</small>:null}
      </li>;})}</ul>
    </>:<p className="hint">{t('The bones of this part could not be read from the prepared model. Prepare the model again to list them.')}</p>}
  </div>;
}
/** The Moving parts tab: a part type and a movement for every kept moving part (with the include
 * tick), a filter and a search, automatic hair movement, the source springs and the notes.
 * `highlight`: a part type picked on the character (its first part is scrolled to and marked). */
export function MovingParts({highlight,previewHint,loadBones=api.movingPartBones,lastReport=null,...props}:MotionProps&{highlight?:{kind:string;at:number}|null;/** The last model report while it is for this prepared model, also after a change made it stale: a part's detected
 * type and its reason still show from it (a bone ticked out, a slider moved). */lastReport?:ProjectInspection|null;/** The line about the preview (PreviewHint), above the list. */previewHint?:ReactNode;/** Reads the bones of each kept part from the saved preparation (`api.movingPartBones`). */loadBones?:(project:Project)=>Promise<PartBones[]>}){
  const t=useT();
  // In Short the list's "?" ends the card's heading line (Physics & preview passes it there).
  const short=useExplanations()[0]==='short';
  const {project,update,disabled}=props;
  const {cfg,roots,selected,refPreset,checked,nothingDetected,fineTune}=motionState(props);
  const [filter,setFilter]=useState<Filter>('all');
  const [query,setQuery]=useState('');
  const [marked,setMarked]=useState<string|null>(null);
  const list=useRef<HTMLDivElement>(null);
  // The bones of each kept part, read from the saved preparation (no Analyze needed): null while reading, 'failed' when unreadable.
  const [partBones,setPartBones]=useState<PartBones[]|'failed'|null>(null);
  const [opened,setOpened]=useState<string|null>(null);
  const report_=project.preparation_report;
  useEffect(()=>{
    let current=true;setPartBones(null);
    Promise.resolve().then(()=>loadBones(project)).then(parts=>{if(current)setPartBones(parts);},()=>{if(current)setPartBones('failed');});
    return ()=>{current=false;};
    // eslint-disable-next-line react-hooks/exhaustive-deps -- read again only for another prepared model
  },[report_]);
  const bonesOf=(root:string)=>Array.isArray(partBones)?partBones.find(part=>part.root===root)??null:null;
  const prepared=(project.preparation_options.physics_kinds??{}) as Record<string,unknown>;
  // A part's detected type and reason: from the current Analyze, else from the last one of this prepared model.
  const lastParts=checked?.parts??(lastReport&&'dmx' in lastReport?lastReport.secondary_motion?.parts:undefined);
  const partOf=(root:string)=>lastParts?.find(p=>p.root===root);
  const kindOf=(root:string)=>cfg.part_kinds?.[root]??partOf(root)?.kind??(typeof prepared[root]==='string'?prepared[root] as string:null);
  const changed=(root:string)=>!selected.includes(root)||cfg.part_kinds?.[root]!==undefined||(cfg.profiles?.[root]!==undefined&&cfg.profiles[root]!=='automatic')||(cfg.left_out_bones?.[root]?.length??0)>0;
  const changedRoots=roots.filter(changed);
  // A part typed Rigid is not simulated at all: its bones follow the body (an unticked part is shown as excluded instead).
  const still=(root:string)=>selected.includes(root)&&kindOf(root)==='rigid';
  const stillRoots=roots.filter(still);
  const groupOf=(root:string)=>checked?.groups.find(g=>g.root===root||g.source_root===root);
  const longStill=stillRoots.some(root=>(groupOf(root)?.bones.length??0)>=LONG_STILL_PART_JOINTS);
  const words=query.trim().toLowerCase();
  // A search finds a part by its name or its part type (as saved, and as shown).
  const shown=roots.filter(root=>{const kind=kindOf(root)??'';return (filter==='all'||(filter==='changed'?changed(root):still(root)))&&(!words||root.toLowerCase().includes(words)||kind.replaceAll('_',' ').includes(words)||(kind!==''&&partKindWord(kind).toLowerCase().includes(words)));});
  // A label on the character picked a part type: show and mark its first part.
  useEffect(()=>{
    if(!highlight)return;
    const root=roots.find(r=>kindOf(r)===highlight.kind);
    setMarked(root??null);
    if(!root)return;
    setFilter('all');setQuery('');
    requestAnimationFrame(()=>list.current?.querySelector<HTMLElement>(`[data-root="${CSS.escape(root)}"]`)?.scrollIntoView?.({block:'nearest',behavior:'smooth'}));
    // eslint-disable-next-line react-hooks/exhaustive-deps -- only a new pick moves the mark
  },[highlight]);
  const springs=Object.values((project.preparation_options.physics_springs??{}) as Record<string,{source?:string}>);
  const springSources=[...new Set(springs.map(s=>s.source==='vrm'?'VRM':'MMD'))];
  const springSource=springSources.length>1?t('{first} and {next}',{first:springSources[0],next:springSources[1]}):springSources[0]??'';
  const hairMotion=checked?.hair_motion,longSkirt=checked?.long_skirt;
  if(!fineTune)return <div className="moving-parts"><p className="hint">{refPreset?t('The Moving parts tab applies to the Automatic preset only.'):nothingDetected?t('Nothing to list: your model’s rig has no hair, cloth or tail bones that can move.'):t('Nothing to list yet: the prepared model keeps no moving parts. See the Fine-tune tab for what to do.')}</p></div>;
  return <div className="moving-parts">
    {!short&&<Explain><p className="studio-card-sub">{t('Choose which parts move and how. The app picks a type and a movement for each part; change one when it guessed wrong.')}</p></Explain>}
    {previewHint}
    {longStill&&<p className="hint moving-parts-still-note" role="status">{tp(stillRoots.length,{one:'{count} part is not simulated: it is typed Rigid, so it follows its bone without moving. Change its part type in its row to make it move.',other:'{count} parts are not simulated: they are typed Rigid, so they follow their bones without moving. Change a part type in its row to make that part move.'})}</p>}
    <div className="moving-parts-filter">
      <div className="segmented" role="radiogroup" aria-label={t('Show moving parts')}>
        <button type="button" role="radio" aria-checked={filter==='all'} onClick={()=>setFilter('all')}>{tp(roots.length,{other:'All {count}'})}</button>
        <button type="button" role="radio" aria-checked={filter==='changed'} onClick={()=>setFilter('changed')}>{tp(changedRoots.length,{other:'Changed {count}'})}</button>
        {(stillRoots.length>0||filter==='still')&&<button type="button" role="radio" aria-checked={filter==='still'} onClick={()=>setFilter('still')}>{tp(stillRoots.length,{other:'Not simulated {count}'})}</button>}
      </div>
      <input type="search" className="compact" aria-label={t('Find a part')} placeholder={t('Find a part…')} value={query} onChange={event=>setQuery(event.target.value)}/>
    </div>
    <div className="moving-parts-list" ref={list}>
      <div className="moving-parts-row moving-parts-head" aria-hidden="true"><span>{t('Moving part')}</span><span>{t('Part type')}</span><span>{tc('moving parts','Movement')}</span></div>
      {shown.map(root=>{const part=partOf(root),group=groupOf(root),on=selected.includes(root);return <div key={root} data-root={root} className={`moving-parts-row ${marked===root?'marked':''} ${on?'':'excluded'} ${still(root)?'still':''}`}>
        <div className="moving-parts-name"><label><input type="checkbox" checked={on} disabled={disabled||(selected.length===1&&on)} onChange={e=>{const next=e.target.checked?[...selected,root]:selected.filter(r=>r!==root);const profiles=Object.fromEntries(Object.entries(cfg.profiles??{}).filter(([r])=>next.includes(r)));const part_kinds=Object.fromEntries(Object.entries(cfg.part_kinds??{}).filter(([r])=>next.includes(r)));update({roots:next,profiles,part_kinds,left_out_bones:forParts(cfg.left_out_bones,next)});}}/> {root}</label>
          {group&&<small>{tp(group.bones.length,{one:'{count} bone · hangs from {anchor}',other:'{count} bones · hangs from {anchor}'},{anchor:group.anchor})}</small>}
          <BoneToggle root={root} part={bonesOf(root)} ready={partBones!==null} open={opened===root} toggle={()=>setOpened(opened===root?null:root)} cfg={cfg}/></div>
        <div>{still(root)&&<span className="moving-parts-still">{t('Not simulated')}</span>}<SelectField label={t('Part type for {root}',{root})} value={cfg.part_kinds?.[root]??'automatic'} values={[["automatic",part?t('Automatic — {kind}',{kind:partKindWord(part.kind)}):t('Automatic')],...PART_TYPE_CHOICES.filter(([value])=>value!=='sheet'||sheetOffered(part?.kind,cfg.part_kinds?.[root])).map(([value,text]):[string,string]=>[value,t(text)])]} onChange={value=>{const part_kinds={...cfg.part_kinds};if(value==='automatic')delete part_kinds[root];else part_kinds[root]=value as NonNullable<SecondaryMotionChoices['part_kinds']>[string];update({part_kinds});}} disabled={disabled||!on}/>
          {part&&<p className="hint">{reasonLine(part)}</p>}</div>
        <div><SelectField label={t('Movement for {root}',{root})} value={cfg.profiles?.[root]??'automatic'} values={[["automatic",t('Automatic for this part')],["balanced",t('Balanced')],["stiff",t('Stiffer')],["soft",t('More movement')]]} onChange={value=>update({profiles:{...cfg.profiles,[root]:value as 'automatic'|'balanced'|'stiff'|'soft'}})} disabled={disabled||!on}/></div>
        {opened===root&&<BoneTicks root={root} part={bonesOf(root)} cfg={cfg} update={update} disabled={disabled||!on}/>}
      </div>;})}
      {!shown.length&&<p className="hint">{filter==='changed'&&!words?t('Every part has its automatic type and movement.'):filter==='still'&&!words?t('Every part is simulated.'):t('No part matches.')}</p>}
    </div>
    {hairMotion&&hairMotion.custom_profile_groups.length>0&&<div className="moving-parts-note"><p role="status">{tp(hairMotion.custom_profile_groups.length,{one:'Custom movement overrides: {count} hair group. These retain your chosen settings instead of automatic length adjustment.',other:'Custom movement overrides: {count} hair groups. These retain your chosen settings instead of automatic length adjustment.'})}</p><button type="button" disabled={disabled} onClick={()=>update({profiles:Object.fromEntries(Object.entries(cfg.profiles??{}).filter(([root])=>!hairMotion.custom_profile_groups.includes(root)))})}>{t('Use automatic hair movement')}</button></div>}
    {hairMotion&&hairMotion.review_groups.length>0&&<p role="status" className="moving-parts-note">{tp(hairMotion.review_groups.length,{one:'Shared hair movement could not be verified for {count} group. Review those hair bones on this tab.',other:'Shared hair movement could not be verified for {count} groups. Review those hair bones on this tab.'})}</p>}
    {springs.length>0&&<div className="source-springs moving-parts-note"><label className="checkbox checkbox-line"><input type="checkbox" checked={cfg.use_source_springs===true} disabled={disabled} onChange={event=>update({use_source_springs:event.target.checked})}/>{tp(springs.length,{one:'Start from your model\'s own {source} spring settings ({count} part)',other:'Start from your model\'s own {source} spring settings ({count} parts)'},{source:springSource})}</label>
      <Explain><p className="hint">{t('Off: the builder\'s own values (used for every model so far). On: those parts start from the stiffness, damping and gravity your model came with; the sliders then adjust from there. Applies at the next Analyze and Build.')}</p></Explain></div>}
    {longSkirt?.stability?.seams?.length?<p role="status" className="moving-parts-note">{t('Connected coat and skirt panels receive separation limits. Intentional openings are kept.')}</p>:null}
  </div>;
}

/** Where a text's last piece starts: its last word, or its last two characters when it is written without spaces. The
 * piece is kept on one line with the "?" after it, so the "?" never starts a line of its own. */
export function lastPiece(text:string):number{const at=text.lastIndexOf(' ')+1;return at>0&&text.length-at<=20?at:Math.max(0,text.length-2);}

/** What the last Analyze recorded for the moving parts, and the mode's notes (the Physics mode tab). */
export function MotionStatus(props:MotionProps){
  const t=useT();
  const {expert=true}=props;
  const {roots,refPreset,checked,presetHint,rep}=motionState(props);
  const protectedCount=checked?.parts?.filter(p=>p.roll_locked).length??0;
  const hairMotion=checked?.hair_motion,longSkirt=checked?.long_skirt;
  const detected=checked?.parts?t('Detected: {parts}.',{parts:Object.entries(checked.parts.reduce<Record<string,number>>((counts,p)=>({...counts,[p.kind]:(counts[p.kind]??0)+1}),{})).map(([kind,n])=>tp(n,{other:'{count} {kind}'},{kind:partKindWord(kind)})).join(' · ')}):'';
  const reviewNote=checked?.parts?.some(p=>p.review_recommended)?t('Some parts need review; check their type and twist protection on the Moving parts tab.'):'';
  // In Short the mode's "?" ends the last line above it.
  const short=useExplanations()[0]==='short';
  const modeHint=<Explain>{expert&&!refPreset&&<p className="hint">{presetHint}</p>}
    <p className="hint">{sentences(t('This mode replaces the original hero’s cloth simulation. Skeleton, animations and rigid-body physics are retained.'),refPreset?t('Body collision for the new moving parts is not added.'):t('Body colliders on the legs, arms, hips, neck and head (those your rig allows, measured by Analyze) keep the new moving parts out of the body.'))}</p></Explain>;
  const aboutText=t('The movement preview swings what Analyze recorded; nothing is analyzed when this page opens.'),aboutEnd=lastPiece(aboutText);
  return <div className="motion-studio-foot">
    <h4>{t('What the last Analyze recorded')}</h4>
    {checked?<div className="studio-cards motion-status-grid">
      {roots.length>0&&<p><StateLabel tone="ready">{tp(checked.groups.length,{one:'{count} group checked · native fitting checked during Build',other:'{count} groups checked · native fitting checked during Build'})}</StateLabel></p>}
      {checked.parts&&<p role="status">{reviewNote?sentences(detected,reviewNote):`${detected} `}</p>}
      {checked.parts&&<p role="status">{tp(protectedCount,{one:'Twist protection planned for {count} group · checked during Build.',other:'Twist protection planned for {count} groups · checked during Build.'})}</p>}
      {hairMotion&&hairMotion.shared_profile_groups.length>0&&<p role="status">{tp(hairMotion.shared_profile_groups.length,{one:'Automatic hair movement: {count} group. Longer strands receive softer settings based on their length relative to the character. Short hair keeps its existing movement.',other:'Automatic hair movement: {count} groups. Longer strands receive softer settings based on their length relative to the character. Short hair keeps its existing movement.'})}</p>}
      {hairMotion&&(hairMotion.length_adjusted_groups?.length??0)>0&&<p role="status">{tp(hairMotion.length_adjusted_groups!.length,{one:'Long-hair softening applied to {count} group.',other:'Long-hair softening applied to {count} groups.'})}</p>}
      {hairMotion&&(hairMotion.jump_protected_groups?.length??0)>0&&<p role="status">{tp(hairMotion.jump_protected_groups!.length,{one:'Hair jump protection: stretch resistance and height limits for {count} group.',other:'Hair jump protection: stretch resistance and height limits for {count} groups.'})}</p>}
      {longSkirt&&<p role="status">{tp(longSkirt.groups.length,{one:'Long-skirt support: {count} group with mesh-verified panel connections, stretch resistance and bounded movement.',other:'Long-skirt support: {count} groups with mesh-verified panel connections, stretch resistance and bounded movement.'})}</p>}
    </div>:stoppedBeforeMovingParts(rep,props.project)?<p className="studio-note">{t(STOPPED_BEFORE_MOVING_PARTS)}</p>:<p className="studio-note">{t('Nothing recorded for this version of the project yet: Analyze checks the moving parts (Analyze and continue on step 4, Mesh mapping).')}</p>}
    <div className="motion-mode-about"><span className="motion-mode-about-label">{t('About this mode')}</span>
    <p className="studio-note">{short?<>{aboutText.slice(0,aboutEnd)}<span className="note-end">{aboutText.slice(aboutEnd)} {modeHint}</span></>:aboutText}</p>
    {!short&&modeHint}</div>
  </div>;
}
