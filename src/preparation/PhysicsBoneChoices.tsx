// i18n-area: prepare
import { useId, type ReactNode } from 'react';
import { t, tp, useT } from '../i18n';
import { nameList } from '../build/words';
import { nextSentence, type PreparationOptions } from './models';
import { MAX_KEPT_BONES, MAX_KEPT_GROUPS, groupFamilies, keptPhysicsBones, type GroupFamily, type PhysicsGroup } from './secondary-bones';
import { BUTTON_NAMES } from './pageNames';
import { undetectedRoots, offeredGroups } from './savedChoices';
import { PrepCard, PrepCardHeading } from './panels/PrepCard';

/** Breast motion for the current inspection: detected breast bones, whether
 * they were added by the builder, and the result when none could be added. */
export interface BreastChoice {count:number;/** The breast bones that move with Breast motion on (the roots `breastMotionOptions` keeps as parts); `count` when absent. */moving?:number;toggle:(enabled:boolean)=>void;added?:boolean;result?:{status:string;reason?:string};reinspect?:()=>void;/** Saved roots that stay on the chest while Breast motion is off or unset (heldBreastRoots): not reported as no longer detected. */held?:string[]}
/** Butt bones found in the current inspection (named, or a low mirrored pair on the hips). */
export interface ButtChoice {count:number;toggle:(enabled:boolean)=>void}
function breastHint(breasts:BreastChoice,on:boolean):string{
  const amount=t('Turn the bounce on or off and choose the amount on the Physics & preview page.');
  const moving=breasts.moving??breasts.count;
  if(on&&breasts.count>0&&breasts.added)return nextSentence(t('Breast bones were added where the chest has breasts.'),amount);
  if(on&&moving>0)return nextSentence(tp(moving,{one:'Kept: {count} breast bone.',other:'Kept: {count} breast bones.'}),amount);
  // A pair the check found that no rule moves: Blender adds none either (the rig has its own), so nothing changes.
  if(on&&breasts.count>0)return t('The chest pair that was found is not a part that can move, so Breast motion changes nothing for this model.');
  // The reason comes from the inspection (Blender); only the fallback is the app's.
  if(on&&breasts.result)return breasts.result.reason?t('No breast bones were added: {reason}',{reason:breasts.result.reason}):t('No breast bones were added: the chest shape could not be measured.');
  if(on)return t('This model has no breast bones. Inspect again to add them where the chest has breasts.');
  return breasts.count>0?tp(breasts.count,{one:'Off. {count} breast bone was found; it does not bounce.',other:'Off. {count} breast bones were found; they do not bounce.'}):t('Off. This model has no breast bones; turning this on adds them where the chest has breasts (inspect again afterwards).');
}
/** The short notice beside Breast motion: green when the check found a chest pair (or the bones were added), red when it
 * found none; with Breast motion on and the inspection unable to add any, it also says the switch does nothing here. */
function ChestPairNotice({breasts,on}:{breasts:BreastChoice;on:boolean}){
  const t=useT(),found=breasts.count>0;
  return <p className={`chest-pair-notice ${found?'found':'none'}`}>{found?t('Chest pair found'):on&&breasts.result?t('No chest pair found: this does nothing for this model'):t('No chest pair found')}</p>;
}
/** A family of groups (one anchor bone, one name stem) gets a row with Untick all / Tick all from this many groups. */
export const FAMILY_ROW_MIN=6;
/** A message about groups no longer detected, with how many groups Use the detected groups adds when it adds any. */
export function withAddedGroups(line:string,count=0):string{
  return count?nextSentence(line,tp(count,{one:'{use} also adds {count} group found since your choices were saved.',other:'{use} also adds {count} groups found since your choices were saved.'},{use:t(BUTTON_NAMES.useDetectedGroups)})):line;
}
/** Said where the model has no group left to keep, with the button that goes on without moving parts. */
export const nothingLeft=(button:string,prepares=false)=>{
  const names={button:t(button),keep:t(BUTTON_NAMES.keepPhysicsBones)};
  return prepares?t('No moving parts are found in your model any more. {button} switches “{keep}” off and prepares your model.',names):t('No moving parts are found in your model any more. {button} switches “{keep}” off.',names);
};
/** The row of a detected group (a label on the character scrolls to it). */
export const groupRowId=(root:string)=>`prep-group-${Array.from(root).map(c=>/[A-Za-z0-9_-]/.test(c)?c:`-${c.codePointAt(0)!.toString(16)}`).join('')}`;

/** A switch: a checkbox drawn as a toggle, its name as the label and the explanation under it
 * (described by, not part of the name, so the name stays what messages quote). */
function SwitchRow({label,value,disabled,onChange,children}:{label:string;value:boolean;disabled?:boolean;onChange:(value:boolean)=>void;children?:ReactNode}){
  const id=useId(),hint=useId();
  return <div className={`prep-switch-row ${value?'on':''}`}>
    <input id={id} type="checkbox" className="prep-switch" checked={value} disabled={disabled} aria-describedby={children?hint:undefined} onChange={event=>onChange(event.target.checked)}/>
    <div className="prep-switch-text"><label htmlFor={id}>{label}</label>{children&&<div id={hint} className="prep-switch-hint">{children}</div>}</div>
  </div>;
}

export function PhysicsBoneChoices({groups,options,change:apply,detected,found,busy,breasts,butts,gunParts=[],marked,motionRoots}:{groups:PhysicsGroup[];options:PreparationOptions;change:(values:Partial<PreparationOptions>)=>void;
  /** What Use the detected groups gives, and the groups it adds (savedChoices.ts detectedChoices). */detected?:()=>{options:PreparationOptions;added:string[]};
  /** Groups found since the choices were saved (savedChoices.ts foundSince): how many are not added yet, the ones already added, and whether the bar at the
   * foot offers Prepare model, which adds them too (the line names only buttons that are there). */found?:{waiting:number;added:string[];barPrepares:boolean;add:()=>void};busy:boolean;breasts?:BreastChoice;butts?:ButtChoice;gunParts?:string[];
  /** Optional: the group a label on the character pointed at (shown marked in the list). */marked?:string;
  /** Optional: the Physics & preview page's own saved selection (customization.secondary_motion.roots; not for a reference preset). */motionRoots?:string[]}){
  const t=useT();
  // The groups you chose from are remembered, so a group you leave off is not re-added on the next inspection; a
  // detected group that no check has added yet and that you did not act on (`touched`) stays new.
  const change=(values:Partial<PreparationOptions>,touched?:string[])=>apply({...values,physics_offered:offeredGroups(groups,options,values,touched)});
  const enabled=options.preserve_physics_bones??false,roots=options.physics_roots??[],selected=groups.filter(g=>roots.includes(g.root));
  // Charms on a replaced gun hang from the fitted gun's weapon bone.
  const fitted=options.weapon?.enabled===true&&options.weapon.action==='replace';
  const anchor=(g:PhysicsGroup)=>fitted&&gunParts.includes(g.root)?t('the fitted gun'):g.target_anchor;
  const charms=groups.filter(g=>gunParts.includes(g.root)),missing=undetectedRoots(groups,options,breasts?.held),use=enabled&&missing.length?detected?.():undefined,none=use?.options.preserve_physics_bones===false;
  const stats=tp(selected.length,{one:'{count} group selected · {bones} bones · {weighted} weighted bones',other:'{count} groups selected · {bones} bones · {weighted} weighted bones'},{bones:selected.reduce((n,g)=>n+g.source_bones.length,0),weighted:selected.reduce((n,g)=>n+g.weighted_bones.length,0)});
  const buttons={use:t(BUTTON_NAMES.useDetectedGroups),load:t(BUTTON_NAMES.loadAndCheck)};
  const charmNames=nameList(charms.map(g=>g.root));
  // The kept bones against the limit Prepare model's own check uses (it decides; nothing here is disabled by it).
  const kept=keptPhysicsBones(groups,options).size,over=kept-MAX_KEPT_BONES;
  // The kept groups against automatic motion's limit (the review decides), and the families large enough for a row
  // of their own: one anchor bone and one name stem, as the review's message names them.
  // Counted as Analyze counts them (secondary_bones::moving_groups): the Physics page's selection of the kept groups when
  // any of it is kept, else every kept group.
  const narrowed=selected.filter(g=>motionRoots?.includes(g.root)),moving=narrowed.length?narrowed.length:selected.length;
  const automatic=options.automatic_secondary_motion===true,groupsOver=moving-MAX_KEPT_GROUPS;
  const families=groupFamilies(groups).filter(f=>f.roots.length>=FAMILY_ROW_MIN);
  const tickFamily=(family:GroupFamily,on:boolean)=>change({physics_roots:on?[...roots,...family.roots.filter(r=>!roots.includes(r))]:roots.filter(r=>!family.roots.includes(r)),reviewed:false},family.roots);
  return <PrepCard explainSub title={t('Hair, cloth and other moving parts')} className="prep-physics-card" sub={t('Hair, cloth, tails and other moving parts in your rig are found and kept automatically. Changes here apply the next time you prepare the model.')}>
    <div className="prep-switches">
      {/* Breast and butt bones first, then the kept bones and their motion. */}
      {breasts&&<SwitchRow label={t('Keep or add breast bones (for breast motion)')} value={options.breast_motion===true} disabled={busy} onChange={breasts.toggle}>
        <ChestPairNotice breasts={breasts} on={options.breast_motion===true}/>
        <p>{breastHint(breasts,options.breast_motion===true)}</p>
        {options.breast_motion===true&&breasts.count===0&&!breasts.result&&breasts.reinspect&&<button type="button" className="prep-inline-action" disabled={busy} onClick={breasts.reinspect}>{t('Inspect again to add breast bones')}</button>}
      </SwitchRow>}
      {butts&&butts.count>0&&<SwitchRow label={t('Keep butt bones (for butt motion)')} value={options.butt_motion===true} disabled={busy} onChange={butts.toggle}>
        <p>{options.butt_motion===true?tp(butts.count,{one:'Kept: {count} butt bone, with a small bounce of their own (separate from breasts). Set the amount on the Physics & preview page.',other:'Kept: {count} butt bones, with a small bounce of their own (separate from breasts). Set the amount on the Physics & preview page.'}):tp(butts.count,{one:'Off (the default). {count} butt bone was found; they follow the hips without moving.',other:'Off (the default). {count} butt bones were found; they follow the hips without moving.'})}</p>
      </SwitchRow>}
      <SwitchRow label={t(BUTTON_NAMES.keepPhysicsBones)} value={enabled} disabled={busy||(!groups.length&&!enabled)} onChange={value=>change({preserve_physics_bones:value,physics_roots:roots.length?roots:groups.map(g=>g.root),reviewed:false})}>
        {enabled&&<p className="prep-physics-stats" role="status">{stats}</p>}
      </SwitchRow>
      {enabled&&<SwitchRow label={t('Automatically add hair, cloth and tail motion when using the prepared model')} value={options.automatic_secondary_motion===true} disabled={busy} onChange={value=>change({automatic_secondary_motion:value,reviewed:false})}>
        <p>{t('Build picks the motion for each part; set the amounts on the Physics & preview page.')}</p>
      </SwitchRow>}
    </div>
    {!groups.length&&<p className="studio-note">{t('No supported physics groups were detected. For a saved preparation from an older version, press {button} again to read its rigid-body bindings.',{button:buttons.load})}</p>}
    {enabled&&<>
      {missing.length>0&&<div role="alert" className="prep-physics-missing prep-callout warn"><p>{none?nothingLeft(BUTTON_NAMES.withoutParts):withAddedGroups(missing.length===1?t('A saved group is no longer detected: {name}. Press {use} to keep only the groups found now, or {load} if you changed the model file.',{name:missing[0],...buttons}):tp(missing.length,{other:'{count} saved groups are no longer detected: {names}. Press {use} to keep only the groups found now, or {load} if you changed the model file.'},{names:nameList(missing),...buttons}),use?.added.length)}</p><button type="button" disabled={busy||!use} onClick={()=>{if(use)apply(use.options);}}>{t(none?BUTTON_NAMES.withoutParts:BUTTON_NAMES.useDetectedGroups)}</button></div>}
      {found&&found.waiting>0?<div role="status" className="prep-physics-found prep-callout"><p>{found.barPrepares?tp(found.waiting,{one:'{count} group was found since your choices were saved. {prepare} adds it, or press {add} and untick it if you do not want it.',other:'{count} groups were found since your choices were saved. {prepare} adds them, or press {add} and untick any you do not want.'},{prepare:t(BUTTON_NAMES.prepareModel),add:t(BUTTON_NAMES.addNow)})
          :tp(found.waiting,{one:'{count} group was found since your choices were saved. Press {add} to add it, then untick it if you do not want it.',other:'{count} groups were found since your choices were saved. Press {add} to add them, then untick any you do not want.'},{add:t(BUTTON_NAMES.addNow)})}</p><button type="button" disabled={busy} onClick={found.add}>{t(BUTTON_NAMES.addNow)}</button></div>
        :found&&found.added.some(root=>roots.includes(root))&&<div role="status" className="prep-physics-found prep-callout ok"><p>{tp(found.added.length,{one:'{count} group found since your choices were saved was added. Untick it if you do not want it.',other:'{count} groups found since your choices were saved were added. Untick any you do not want.'})}</p></div>}
      {groups.length>0&&<div className="prep-physics-groups">
        <PrepCardHeading actions={<><button type="button" disabled={busy||!groups.length} onClick={()=>change({physics_roots:groups.map(g=>g.root),reviewed:false})}>{t('Keep all detected groups')}</button><button type="button" disabled={busy||!roots.length} onClick={()=>change({physics_roots:[],reviewed:false},groups.map(g=>g.root))}>{t('Clear group selection')}</button></>}>{t('Detected groups ({count})',{count:groups.length})}</PrepCardHeading>
        {selected.length>0&&<p className={`prep-kept-count ${over>0?'over':''}`} aria-live="polite" aria-atomic="true">
          <span>{t('Kept bones: {count} of {limit}',{count:kept,limit:MAX_KEPT_BONES})}</span>
          {over>0&&<>{' '}<span>{tp(over,{one:'{count} bone over the limit. Leaving groups out brings it down.',other:'{count} bones over the limit. Leaving groups out brings it down.'})}</span></>}
        </p>}
        {selected.length>0&&automatic&&<p className={`prep-kept-count prep-kept-groups ${groupsOver>0?'over':''}`} aria-live="polite" aria-atomic="true">
          <span>{narrowed.length?t('Moving groups: {count} of {limit} (chosen on Physics & preview)',{count:moving,limit:MAX_KEPT_GROUPS}):t('Kept groups: {count} of {limit}',{count:moving,limit:MAX_KEPT_GROUPS})}</span>
          {groupsOver>0&&<>{' '}<span>{tp(groupsOver,{one:'{count} group over the limit of automatic motion. Unticking a family brings it down.',other:'{count} groups over the limit of automatic motion. Unticking a family brings it down.'})}</span></>}
        </p>}
        {families.length>0&&<div className="prep-group-families" role="group" aria-label={t('Families of groups')}>
          <p className="prep-group-families-title"><strong>{t('Families of groups')}</strong> <small>{t('Groups on one body bone with one name.')}</small></p>
          {families.map(f=>{const on=f.roots.filter(r=>roots.includes(r)).length;return <div key={`${f.stem}\u0000${f.anchor}`} className="prep-group-family">
            <span><strong>{f.stem}</strong> <small>{tp(f.roots.length,{other:'{count} groups → {anchor} · {kept} kept'},{anchor:f.anchor,kept:on})}</small></span>
            <span className="prep-group-family-actions">
              <button type="button" className="tertiary" disabled={busy||on===0} aria-label={t('Untick all {stem} groups on {anchor}',{stem:f.stem,anchor:f.anchor})} onClick={()=>tickFamily(f,false)}>{t('Untick all')}</button>
              <button type="button" className="tertiary" disabled={busy||on===f.roots.length} aria-label={t('Tick all {stem} groups on {anchor}',{stem:f.stem,anchor:f.anchor})} onClick={()=>tickFamily(f,true)}>{t('Tick all')}</button>
            </span>
          </div>;})}
        </div>}
        <div className="prep-group-list">{groups.map(g=>{const id=`${groupRowId(g.root)}-check`;return <div key={g.root} id={groupRowId(g.root)} className={`prep-group-row ${roots.includes(g.root)?'kept':''} ${marked===g.root?'marked':''}`}>
          <input id={id} type="checkbox" checked={roots.includes(g.root)} disabled={busy} onChange={event=>change({physics_roots:event.target.checked?[...roots,g.root]:roots.filter(n=>n!==g.root),reviewed:false},[g.root])}/>
          <label htmlFor={id}><strong>{g.root}</strong><span className="sr-only"> · </span><small>{tp(g.source_bones.length,{other:'{count} bones → {anchor}'},{anchor:anchor(g)})}</small></label>
        </div>;})}</div>
      </div>}
      {charms.length>0&&<p className="studio-note">{fitted
        ?charms.length===1?t('Gun charms: {names} hangs from the gun. They keep their own bones on the fitted gun and get a light swing. Turn it on or off on the Physics & preview page.',{names:charmNames}):t('Gun charms: {names} hang from the gun. They keep their own bones on the fitted gun and get a light swing. Turn it on or off on the Physics & preview page.',{names:charmNames})
        :charms.length===1?t('Gun charms: {names} hangs from the gun. They follow the hand with the gun and get a light swing. Turn it on or off on the Physics & preview page.',{names:charmNames}):t('Gun charms: {names} hang from the gun. They follow the hand with the gun and get a light swing. Turn it on or off on the Physics & preview page.',{names:charmNames})}</p>}
    </>}
  </PrepCard>;
}
