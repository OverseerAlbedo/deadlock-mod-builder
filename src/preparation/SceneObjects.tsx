// i18n-area: prepare
import { useMemo } from 'react';
import { m, tp, useT } from '../i18n';
import type { SceneChoices, SceneObject, SceneReceipt } from './models';
import { useExplanations } from '../studio/Explanations';
import { EndMark } from './panels/ExplainedLine';

const LABEL:Record<string,string>={character:m('Character rig'),included:m('Kept'),repaired:m('Kept (repaired)'),bound:m('Kept (attached)'),converted:m('Kept (converted)'),excluded:m('Set aside'),ignored:m('Ignored')};
const kept=(row:SceneObject)=>['character','included','repaired','bound','converted'].includes(row.status);
/** The check set it aside only because the choices said so (`scene_isolation.py`, `weapon_source.py`). */
const asideByYou=(row:SceneObject)=>row.status==='excluded'&&row.reason.endsWith('excluded by you');

/** Keeps in `names` the objects that the checks set aside by themselves, after the check `receipt` that was asked to bring in
 * `included`: one kept without being brought in is no longer among them. */
export function noteAsideAlone(names:Set<string>,receipt:SceneReceipt,included:readonly string[]){
  for(const row of receipt.objects)if(row.status==='excluded'&&!asideByYou(row))names.add(row.name);else if(kept(row)&&!included.includes(row.name))names.delete(row.name);
}

/** The short count line of Scene objects: `{kept} kept · {n} set aside[ · {n} choices of yours]`. */
export function sceneSummary(receipt:SceneReceipt,choices:SceneChoices){
  const rows=receipt.objects.filter(r=>r.type!=='ARMATURE'||r.status!=='ignored');
  const pending=new Set([...choices.exclude??[],...choices.include??[]]).size+(choices.character?1:0);
  return {kept:rows.filter(kept).length,setAside:rows.filter(r=>r.status==='excluded').length,pending};
}
const NONE:ReadonlySet<string>=new Set();
/** What the importer kept or set aside, with per-object overrides for the next inspection.
 * `bare` leaves out the disclosure around it (the page's Scene objects menu is the disclosure). */
export function SceneObjects({receipt,choices,change,busy,reinspect,bare=false,asideAlone=NONE}:{/** The objects that a check sets aside unless they are brought in (`noteAsideAlone`). */asideAlone?:ReadonlySet<string>;receipt:SceneReceipt;choices:SceneChoices;change:(choices:SceneChoices)=>void;busy:boolean;reinspect:()=>void;bare?:boolean}){
  const t=useT();
  const exclude=new Set(choices.exclude??[]),include=new Set(choices.include??[]);
  const rows=useMemo(()=>receipt.objects.filter(r=>r.type!=='ARMATURE'||r.status!=='ignored'),[receipt]);
  const rigs=receipt.objects.filter(r=>r.type==='ARMATURE');
  const {pending,setAside}=sceneSummary(receipt,choices);
  /** An object set aside by its box and ticked again is as it was before, brought in or not: only its exclusion goes (an
   * exclusion counts before an object brought in). An object that the check sets aside by itself is brought in, and unticked it is no longer brought in. */
  function toggle(row:SceneObject,keep:boolean){
    const nextExclude=new Set(exclude),nextInclude=new Set(include);
    if(keep){if(!nextExclude.delete(row.name)&&(!kept(row)||asideAlone.has(row.name)))nextInclude.add(row.name);}
    else if(asideAlone.has(row.name))nextInclude.delete(row.name);
    else if(kept(row)||asideByYou(row))nextExclude.add(row.name);
    else nextInclude.delete(row.name);
    change({...choices,exclude:[...nextExclude].sort(),include:[...nextInclude].sort()});
  }
  // Short: the "?" at the end of the list's Object heading.
  const short=useExplanations()[0]==='short';
  const about=<p className="hint">{t('The importer keeps the character and sets aside cameras, lights, hidden objects, other characters and scenery. Change any choice, then inspect again. Your source file is never changed.')}</p>;
  const body=<>
    {!short&&about}
    {rigs.length>1&&<label className="field">{t('Character rig')}<select aria-label={t('Character rig')} disabled={busy} value={choices.character??''} onChange={event=>change({...choices,character:event.target.value||undefined})}><option value="">{receipt.character_rig?t('Automatic ({name})',{name:receipt.character_rig}):t('Automatic (none)')}</option>{rigs.map(r=><option key={r.name} value={r.name}>{r.name}</option>)}</select></label>}
    <div className="table-scroll prep-scene-scroll"><table className="prep-scene-table"><thead><tr><th>{t('Keep')}</th><th>{t('Object')}<EndMark label={t('Scene objects')}>{about}</EndMark></th><th>{t('Result')}</th></tr></thead><tbody>{rows.map(row=>{
      const checked=!exclude.has(row.name)&&(include.has(row.name)||(kept(row)&&!asideAlone.has(row.name))||asideByYou(row));
      const locked=row.status==='character'||row.status==='ignored'||row.type==='ARMATURE';
      return <tr key={row.name} className={kept(row)?'is-kept':'is-aside'}>
        <td><input type="checkbox" aria-label={t('Keep {name}',{name:row.name})} checked={checked} disabled={busy||locked} onChange={event=>toggle(row,event.target.checked)}/></td>
        <td><span className="mono">{row.name}</span><small className="hint">{row.type.toLowerCase()}</small></td>
        <td><b className={`prep-scene-status status-${row.status}`}>{LABEL[row.status]?t(LABEL[row.status]):row.status}</b><small className="hint">{row.reason}</small></td>
      </tr>;})}</tbody></table></div>
    {receipt.notes.length>0&&<ul className="prep-scene-notes" aria-label={t('Automatic repairs')}>{receipt.notes.map((note,index)=><li key={index}>{note}</li>)}</ul>}
    <div className="row"><button disabled={busy} onClick={reinspect}>{t('Inspect again with these choices')}</button>{pending>0&&<button className="tertiary" disabled={busy} onClick={()=>change({})}>{t('Reset choices')}</button>}</div>
  </>;
  if(bare)return <div className="prep-scene prep-scene-bare">{body}</div>;
  return <details className="prep-scene" open={setAside>0||pending>0}>
    <summary><strong>{t('Scene objects')}</strong><span>{pending?tp(pending,{one:'{kept} kept · {aside} set aside · {count} choice of yours',other:'{kept} kept · {aside} set aside · {count} choices of yours'},{kept:rows.filter(kept).length,aside:setAside}):t('{kept} kept · {aside} set aside',{kept:rows.filter(kept).length,aside:setAside})}</span></summary>
    {body}
  </details>;
}
