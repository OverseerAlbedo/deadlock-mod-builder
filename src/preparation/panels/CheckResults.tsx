// i18n-area: prepare
import type { Dispatch, SetStateAction } from 'react';
import { tp, useT } from '../../i18n';
import { nameList } from '../../build/words';
import type { IssueKind, ReviewIssue } from '../models';
import { PrepIcon, type PrepPanel } from '../PreparationChrome';
import { BUTTON_NAMES, TAB_NAMES } from '../pageNames';
import { LEG_TITLES } from './FitPanel';
import { shownIssue } from '../reviewIssueTexts';
/** The one-click fix offered next to an issue of this kind (`ReviewIssue.kind`, set by the review). */
const FIXES:Record<IssueKind,string>={stale_following:BUTTON_NAMES.refreshTheMatches,stale_physics_groups:BUTTON_NAMES.useDetectedGroups,arm_twins:BUTTON_NAMES.refreshTheMatches};
/** The tab an issue belongs to, from the backend's `tab` (`roles`, `landmarks`, `mapping`,
 * `physics bones`, `weapon`, `model fitting`, `shape keys`, …). */
export function issueSection(tab:string):PrepPanel{
  return /shape/i.test(tab)?'shapes':/mapping/i.test(tab)?'mapping':/roles|landmark/i.test(tab)?'roles':/physics|secondary/i.test(tab)?'physics':/weapon|gun/i.test(tab)?'weapon':'review';
}
/** The result of Check for problems (or of Prepare model when it stopped). Each item is headed by
 * the tab it opens; `open` also gets the backend's tab so Fit & review can open the right group.
 * The issue messages come from the review (Rust): those with a template in `reviewIssueTexts.ts` are shown in
 * the interface language, the others as they come. */
export function CheckResults({issues,reviewKey,currentKey:key,stillHolds,setMatchesOpen,setPanel,jump,fix,busy=false,open,pelvisAway,chooseJoints,shortLegs=false,ownBreasts,chooseOwnBreasts}:{issues:ReviewIssue[];reviewKey:string;/** The current choices' key (the page's `key`). */currentKey:string;
  /** Whether the check still holds for the current choices (the heading's line only); by default the keys are equal. */stillHolds?:boolean;setMatchesOpen:Dispatch<SetStateAction<boolean>>;setPanel:Dispatch<SetStateAction<PrepPanel|null>>;jump:(id:string)=>void;
  /** Runs the one-click fix of an issue kind, then checks again. */fix?:(kind:IssueKind)=>void;busy?:boolean;
  /** Called with the backend's tab when Open section is pressed (after the tab is chosen). */open?:(tab:string)=>void;
  /** The pelvis bone's distance from the hip joints as a share of the body height, when it is far
   * enough for the suggestion (`pelvisPlace.ts`); `chooseJoints` chooses Leg joints "joints" and opens
   * Fit & review → Legs. The suggestion is not a problem: it never blocks preparing. */pelvisAway?:number|null;chooseJoints?:()=>void;
  /** A hero with short legs while the model keeps its own arms (`shortLegsSuggestion`): the same
   * suggestion with its own reason (the pelvis reason wins when both apply). */shortLegs?:boolean;
  /** The model's own breast bones (Chest_L / Chest_R) when the project still uses the breast bones the app added
   * (`ownBreastsSuggestion`); `chooseOwnBreasts` switches to them in one step. A suggestion, never a problem. */ownBreasts?:string[];chooseOwnBreasts?:()=>void}){
  const t=useT();
  const why=pelvisAway!=null?t('Your model’s pelvis bone sits away from its hip joints ({percent}% of its height). With Leg joints “{current}”, the body is placed by that bone, so the knees and ankles can end up off the hero’s and bend or stretch oddly. “{choice}” puts the legs on the hero’s joints instead.',{percent:(pelvisAway*100).toFixed(1),current:t(LEG_TITLES.pelvis),choice:t(LEG_TITLES.joints)})
    :shortLegs?t('The hero’s legs are much shorter than your model’s, so with your model’s own arms its knees would sit off the hero’s knee joints and crease when they bend. “{choice}” keeps the knees on the hero’s joints and shortens the shins instead.',{choice:t(LEG_TITLES.joints)}):null;
  const legs=why&&chooseJoints?<div className="prep-check-suggestion" role="note"><p>{why}</p><div className="row"><button disabled={busy} onClick={chooseJoints}>{t('Choose it in {tab} → {group}',{tab:t(TAB_NAMES.review),group:t('Legs')})}<PrepIcon name="arrow" size={16}/></button></div></div>:null;
  const breasts=ownBreasts?.length&&chooseOwnBreasts?<div className="prep-check-suggestion" role="note"><p>{t('Your model has breast bones of its own: {bones}. This project still moves the two breast bones the app added for breast motion. Your model’s own bones carry the breast skin, so they move the breasts as a whole. Your breast settings move with them; then check again.',{bones:nameList(ownBreasts)})}</p><div className="row"><button disabled={busy} onClick={chooseOwnBreasts}>{t('Use my model’s breast bones')}</button></div></div>:null;
  return (
      <section className={`prep-check-results ${issues.length?'has-issues':'passed'}`} id="prep-check-results" aria-label={t('Review results')} aria-live="polite"><div className="prep-check-heading"><PrepIcon name={issues.length?'info':'check'}/><div><h2>{issues.length?tp(issues.length,{one:'{count} thing to fix before preparing',other:'{count} things to fix before preparing'}):(stillHolds??reviewKey===key)?t('No problems found.'):t('Choices changed. Check again.')}</h2>{issues.length>0&&<p>{t('Open the matching section, make your changes, then click Prepare model again.')}</p>}</div></div>{issues.length>0&&<ul>{issues.map((issue,index)=>{const section=issueSection(issue.tab);const kind=issue.kind&&issue.kind in FIXES?issue.kind as IssueKind:null;return <li key={index}><div><strong>{t(TAB_NAMES[section])}</strong><p>{shownIssue(issue.message)}</p></div><div className="row">{kind&&fix&&reviewKey===key&&<button disabled={busy} onClick={()=>fix(kind)}>{t(FIXES[kind])}</button>}<button onClick={()=>{if(section==='roles'||section==='mapping')setMatchesOpen(true);setPanel(section);open?.(issue.tab);jump('prep-review-workspace');}}>{t('Open section')}<PrepIcon name="arrow" size={16}/></button></div></li>;})}</ul>}{legs}{breasts}</section>
  );
}
