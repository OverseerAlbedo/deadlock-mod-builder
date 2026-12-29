// i18n-area: build
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { runningText } from '../operationText';
import type { Project } from '../models';
import { basename, type VpkSlots } from '../api';
import type { BuildResult, ProjectInspection, OriginalValidation, PreparedModel } from './models';
import { projectReadiness, modelEnabled, type PreviousAnalysis, type ReadinessRow, type ReviewDestination, type ReviewIssue } from './readiness';
import { handoffRefusal, shownRefusal, useHandoffAnswer } from './handoffState';
import { Check } from '../components/CustomizationPages';
import { NumberField } from '../components/MaterialEditor';
import { Section, StateLabel } from '../components/Primitives';
import { PathValue } from '../components/Paths';
import { revealSection } from '../components/workflowNavigation';
import { nodesNeedingChoice, propsLeftOut, propsLeftOutText } from './MeshMapping';
import { changesSince, loadBuildRecord } from './changes';
import { InstalledMods } from './InstalledMods';
import { SizeDetails } from './ModSize';
import { includedExtras } from './includedExtras';
import { BeyondHero } from './BeyondHero';
import { useTakenBack } from './takenBack';
import { changeCustomization } from '../components/customization';
import { formatDateTime, m, tc, tp, tpc, useT } from '../i18n';
import { analysisNote } from './analysisNotes';
import { T } from '../i18n/T';
import { shownHero } from '../i18n/gameNames';
import { StudioActionBar, StudioPageHead, StudioTabPanel, type StudioTone } from '../studio/Studio';
import { StudioPlaces, type StudioPlace } from '../studio/StudioPlaces';
import { Explain, Explanations, useExplanations } from '../studio/Explanations';
import './buildStudio.css';

/** The page's places: the box row's ids (`build-tab-<id>` / `build-panel-<id>`). */
type BuildPlace = 'checklist' | 'customize' | 'analysis' | 'installed' | 'developer';

/** A section of the page shown as a box's panel: the section, always open, its summary kept as the
 * panel's heading line (its id and its line stay where the page's links and tests find them). */
function PanelSection({title, hint, id, children}: {title: string; hint?: string; id?: string; children: ReactNode}) {
  return <details className="disclosure build-panel-section" id={id} open><summary tabIndex={-1} onClick={event=>event.preventDefault()}><span>{title}</span>{hint && <>{' '}<small>{hint}</small></>}</summary><div className="disclosure-content">{children}</div></details>;
}

/** One box's panel (all stay mounted, so the slot rescan and Installed mods keep their timing). A link of the
 * page into a closed panel opens its box through `revealSection`. */
function BuildPanel({id, active, children}: {id: BuildPlace; active: boolean; children: ReactNode}) {
  return <StudioTabPanel base="build" id={id} active={active} className="build-panel"><div className="build-panel-body">{children}</div></StudioTabPanel>;
}

/** A developer section with its explanation: in Full the line under the heading as before (after `lead`); in Short
 * its "?" ends the heading line, so it never stands alone on a line of its own. */
function ExplainedSection({title, hint, actions, lead, children}: {title: string; hint: string; actions: ReactNode; lead?: ReactNode; children?: ReactNode}) {
  const [level] = useExplanations();
  const explain = <Explain label={title}><p className="hint">{hint}</p></Explain>;
  return level === 'short'
    ? <Section className="build-explained" title={title} actions={<>{explain}{actions}</>}>{lead}{children}</Section>
    : <Section title={title} actions={actions}>{lead}{explain}{children}</Section>;
}

/** How often the slot status reads the folders again while this page is open (ms). */
export const SLOT_RESCAN_MS=3000;
/** Whether the chosen slot is free: the folders are read again each time the slot
 * changes, the window comes back, every few seconds while the page is open (a VPK
 * deleted in Explorer is seen without returning focus), and when the project is analyzed (`scan`). */
function SlotStatus({project,slots,scan}:{project:Project;slots:VpkSlots|null;scan?:()=>void}){
  const t=useT();
  useEffect(()=>{
    if(!scan)return;
    scan();
    const visible=()=>{if(window.document.visibilityState==='visible')scan();};
    window.addEventListener('focus',scan);
    window.document.addEventListener('visibilitychange',visible);
    const timer=window.setInterval(visible,SLOT_RESCAN_MS);
    return()=>{window.removeEventListener('focus',scan);window.document.removeEventListener('visibilitychange',visible);window.clearInterval(timer);};
  },[project.vpk_number,project.id,project.original_model]);// eslint-disable-line react-hooks/exhaustive-deps
  if(!slots||slots.configured_slot!==project.vpk_number)return null;
  const own=slots.previous_outputs.includes(project.vpk_number);
  return <StateLabel tone={slots.configured_slot_occupied?'attention':'ready'}>{slots.configured_slot_occupied?t('In use by another VPK in the game’s addons folder'):slots.configured_slot_own_install?t('Your installed build of this project · Install replaces it'):own?t('Free · your earlier build of this project uses it'):tc('vpk slot','Free')}</StateLabel>;
}

export function BuildPage({project,update,report,fresh,prepared,original,busy,inspect,prepare,validateOriginal,build,result,install,installed,openOutput,chooseFreeSlot,go,openHelp,analyzing=false,building=false,expert=true,slots=null,scanSlots,previous=null,openProjectFile}: {
  /** Opens the page (or `page:tab`) a help button names. */openHelp?:(target:string)=>void;
  /** Expert shows the developer tools and raw receipts. */expert?:boolean;
  /** Opens a saved project file (Installed mods → Open its project), as Open… does, unsaved-changes question included. */openProjectFile?:(path:string)=>void;
  /** The project as last analyzed (and whether a build checked the live project since): a
   * report that is not current stays the working list while it is for the same model, hero and mode. */previous?:PreviousAnalysis|null;
  /** The last VPK slot scan (refreshed at Analyze and by `scanSlots`), for the checklist and the slot status. */slots?:VpkSlots|null;scanSlots?:()=>void;
  project:Project;update:(project:Project)=>void;report:ProjectInspection|null;fresh:boolean;
  prepared:PreparedModel|null;original:OriginalValidation|null;busy:boolean;
  build:(overwriteOutput:boolean,overwriteInstall:boolean)=>void; result:BuildResult|null; install:(path:string|null,overwrite:boolean)=>void;installed:string|null;openOutput?:()=>void;chooseFreeSlot?:()=>void;
  inspect:()=>void;prepare:(offline:boolean)=>void;validateOriginal:(compile:boolean)=>void;go?:(page:ReviewDestination,section?:string)=>void;analyzing?:boolean;/** A build runs now: the bar says so in its title. */building?:boolean;
}) {
  const t=useT();
  // In Short the slot's "?" ends the slot's line; in Full its sentence stays under that line.
  const short=useExplanations()[0]==='short';
  /** The line under Output settings: what the ticks below will do, in the Output row's words (readiness.ts). */
  const outputLine=modelEnabled(project)&&!project.compile_model?t('Slot {slot} · {output}',{slot:project.vpk_number,output:t('Source preparation only')})
      :!project.build_vpk?t('Slot {slot} · {output}',{slot:project.vpk_number,output:t('Compile only · no VPK')})
      :project.install?t('Slot {slot} · compilation, packaging and installation',{slot:project.vpk_number}):t('Slot {slot} · compilation and packaging',{slot:project.vpk_number});
  const [offline,setOffline]=useState(false),[overwriteInstall,setOverwriteInstall]=useState(false);
  // A build replaces this project's own earlier output (its private output folder; the old one is backed up),
  // and installing replaces this project's own installed build of that slot: neither asks again. Replacing
  // another mod's VPK in the addons folder still needs the box below. Only that box is sent: the back end reads
  // the slot again when Build mod, Validate and install this VPK or Install an existing VPK starts, and checks
  // it once more right before the copy, so a file another program put there after this page read the slot is
  // not replaced without it.
  const replaceInstall=overwriteInstall;
  const runBuild=()=>build(true,replaceInstall);
  // Build's own check of the prepared model. Until it has answered for the project as it is now nothing builds; the rows
  // keep its last answer meanwhile, or say Checking… when there is none. A check that fails holds nothing back.
  // While a build or another operation runs, coming back to the window asks nothing: the build checks the model itself.
  const handoff=useHandoffAnswer(project,busy);
  const prepareFirst=shownRefusal(handoffRefusal(handoff.check));
  const state=projectReadiness(project,report,fresh,slots,overwriteInstall,previous,prepareFirst);
  const modelReport=report&&'dmx' in report?report:null;
  // The mapping is edited on step 4; this page names its state and links there.
  const mappingOpen=modelReport?nodesNeedingChoice(modelReport,project.meshes).length:0,propsOpen=modelReport?propsLeftOut(modelReport,project,fresh):[];
  const componentReport=report&&'model_enabled' in report?report:null;
  const blockers: (ReviewIssue & {analyze?:boolean})[] = [...state.issues];
  if (!state.current && !state.kept && state.hasInputs) blockers.push({text:report?t('Project changed. Analyze the current inputs again.'):t('Analyze the project to check compatibility, materials and mappings.'),action:m('Analyze project'),analyze:true});
  // Actions stay English (they are compared); they are translated where they are drawn.
  const actionText=({help,action}:ReviewIssue)=>help?.label??(action?t(action):t('View details'));
  const blocking=(count:number)=>tp(count,{one:'{count} issue blocking build',other:'{count} issues blocking build'});
  function act(page?:ReviewDestination,section?:string){if(page&&page!=='build')go?.(page,section);else if(section)revealSection(section);}
  function rowAction(row:ReadinessRow){if(row.key==='skeleton')inspect();else if(row.help)openHelp?.(row.help.page);else act(row.page,row.section);}
  function issueAction(issue:ReviewIssue){if(issue.help)openHelp?.(issue.help.page);else if(issue.action==='Choose free slot'&&chooseFreeSlot)chooseFreeSlot();else act(issue.page,issue.section);}
  /** The detail-level item's own tick: the same `review_lods` as the box under Mesh mapping → Detail levels
   * (its own words, so both can be found). Not while a strategy is still to be chosen (a tick cannot close the
   * item then: only the link stays), and on a Done row only while it is the tick that closes it. */
  // A tick redraws the list (as the list of the last analysis), so the tick is a new box: the keyboard goes to it.
  const lodFocus=useRef(false);
  const lodBox=(lod:boolean,done:boolean)=>lod&&project.lod_strategy!=='choose'&&(!done||project.review_lods)&&<label className="checkbox review-ack"><input type="checkbox" checked={project.review_lods} disabled={busy} ref={box=>{if(box&&lodFocus.current){lodFocus.current=false;box.focus();}}} onChange={event=>{lodFocus.current=true;update({...project,review_lods:event.target.checked});}}/>{t('I have reviewed the detail levels')}</label>;
  /** The item of meshes without skin weights has its own tick the same way: `allow_unskinned`, the box "Allow unskinned
   * geometry" under Appearance & weapons → Mesh options; on a Done row only while it is the tick that closes it. */
  const unskinnedFocus=useRef(false);
  const unskinnedBox=(unskinned:boolean,done:boolean)=>unskinned&&(!done||project.allow_unskinned)&&<label className="checkbox review-ack"><input type="checkbox" checked={project.allow_unskinned} disabled={busy} ref={box=>{if(box&&unskinnedFocus.current){unskinnedFocus.current=false;box.focus();}}} onChange={event=>{unskinnedFocus.current=true;update({...project,allow_unskinned:event.target.checked});}}/>{t('I have reviewed the meshes without skin weights')}</label>;
  const pipelineSteps = state.refused ? t('Analyze to see what the last build found, then build again.') : state.hasInputs && !state.ready ? t('Resolve the items above before building.') : state.kept ? state.verified ? t('The last build checked this project. Build checks it again and validates outputs before publishing.') : t('The project changed since the last analysis: Build checks it again before it starts and validates outputs before publishing.') : t('Current files and compiled outputs are rechecked before publication.');
  // What the project's own rows ask the build to include; the model's analysis does not list them.
  // Changes taken back on Installed mods stay out of an install: neither line counts them, and both follow a take back at once.
  const taken = useTakenBack(project);
  const extras = includedExtras(project, modelEnabled(project), taken);
  // Every action in the list of things to do is a boxed button (`review-action`, the plain button look, like
  // Analyze project), never a bare-text tertiary one, so each reads as something to press in every theme.
  // The list of the last analysis, kept after project edits until Analyze runs again.
  const keptTitle = state.refused?t('The last build found something that still needs a choice'):state.items.length?state.open?t('{open} of {total} left on the list from the last analysis',{open:state.open,total:state.items.length}):state.verified?t('The last build checked this project'):t('Everything on the list from the last analysis is handled'):state.open?blocking(state.open):t('Project changed since the last analysis');
  const keptList = state.kept&&<div className="build-blockers kept-review">
    <h2 id="build-requirements">{keptTitle}</h2>
    <ul className="review-issues">{state.items.map(item=><li key={item.key} className={`review-item review-item-${item.state}`}>
      <span><span className="issue-symbol" aria-hidden="true">{item.state==='done'?'✓':item.state==='changed'?'↻':'!'}</span>{item.text}{item.state!=='open'&&<span className="review-state">{item.state==='done'?t('Done'):t('Changed · checked again by Build or Analyze')}</span>}</span>
      {lodBox(item.key==='lod',item.state==='done')}{unskinnedBox(item.key==='unskinned',item.state==='done')}
      {item.state!=='done'&&<button className="review-action" disabled={busy} onClick={()=>issueAction(item)}>{actionText(item)}</button>}
    </li>)}
    <li className="review-item review-item-analyze"><span><span className="issue-symbol" aria-hidden="true">{'—'}</span>{state.refused?t('Analyze to see what is left.'):state.open?t('Analyze again to refresh the whole list.'):state.verified?t('Analyze again to refresh the analysis details (optional).'):state.items.length?t('Everything on the list is handled. Build checks the project again before it starts; Analyze again is optional.'):t('Build checks the project again before it starts; Analyze again is optional.')}</span><button className={state.refused?'primary':undefined} disabled={busy} onClick={inspect}>{analyzing?t('Analyzing…'):t('Analyze project')}</button></li></ul>
  </div>;
  const output = state.rows.find(row=>row.key==='output')!;
  const record = loadBuildRecord(project.id), changed = record ? changesSince(record.project, project) : null;
  const mayBuild=!busy&&state.ready&&!handoff.waiting,checking=handoff.unknown&&state.ready;
  // Ctrl+B opens this page and builds when nothing blocks it; pressed before the prepared model is checked, it waits for the answer.
  const buildAsked=useRef(false);
  useEffect(()=>{const shortcut=()=>{if(handoff.waiting)buildAsked.current=!busy;else if(mayBuild)runBuild();};window.addEventListener('dmb-build-shortcut',shortcut);return()=>window.removeEventListener('dmb-build-shortcut',shortcut);},[busy,mayBuild,handoff.waiting,build,replaceInstall]);
  useEffect(()=>{if(handoff.waiting||!buildAsked.current)return;buildAsked.current=false;if(mayBuild)runBuild();},[handoff.waiting]);// eslint-disable-line react-hooks/exhaustive-deps
  // The box row: the checklist and the output are the build; the analysis is found by the app; the game's
  // installed mods and the developer tools are a quieter group the usual project does not open.
  const [place,setPlace]=useState<BuildPlace>('checklist');
  const [installedLine,setInstalledLine]=useState<{text:string;attention:boolean}|null>(null);
  const openIssues=state.kept?state.open:blockers.length;
  const slotHint=<Explain label={t('VPK slot')}><p className="hint">{t('The game’s addons folder is checked again every time the slot changes, you come back to the app or the project is analyzed, so a VPK you deleted frees its slot at once.')}</p></Explain>;
  const slotFile=<p className="mono">pak{String(project.vpk_number).padStart(2,'0')}_dir.vpk</p>,slotStatus=<SlotStatus project={project} slots={slots} scan={scanSlots}/>;
  const checklistBox:StudioPlace<BuildPlace>={id:'checklist',label:t('Project checklist'),value:openIssues?blocking(openIssues):state.refused||!state.ready?t('Needs attention'):checking?t('Checking…'):t('Nothing blocks the build'),tone:openIssues||state.refused||!state.ready?'attention':checking?'quiet':'ok'};
  const analysisLine=report?fresh?tp(report.warnings.length,{one:'{count} review note · full inspection available',other:'{count} review notes · full inspection available'}):t('Previous analysis · run Analyze project to refresh'):'';
  const places:{build:StudioPlace<BuildPlace>[];found:StudioPlace<BuildPlace>[];tools:StudioPlace<BuildPlace>[]}={
    build:[checklistBox,{id:'customize',label:t('Customize build'),value:outputLine,tone:output.tone==='attention'?'attention':'ok'}],
    found:report?[{id:'analysis',label:t('Analysis details'),value:analysisLine,tone:!fresh?'quiet':modelReport&&(modelReport.needs_review||modelReport.vertex_preflight.errors.length)?'attention':'ok'}]:[],
    tools:[{id:'installed',label:t('Installed mods'),value:installedLine?.text??t('Not checked'),tone:installedLine?installedLine.attention?'attention':'ok':'quiet'},
      ...(expert?[{id:'developer' as const,label:t('Developer / compiler tools'),value:t('Source preparation, compiler tests and existing VPK installation'),tone:'quiet' as const}]:[])],
  };
  // A box that is not there (no analysis yet, Simple mode) shows the checklist.
  const shown:BuildPlace=[...places.build,...places.found,...places.tools].some(box=>box.id===place)?place:'checklist';
  const decision=Boolean(keptList)||blockers.length>0;
  const barTone:StudioTone=checking?'quiet':decision?state.ready&&!state.refused&&!openIssues?'ok':'attention':state.ready?'ok':'quiet';
  // After a build the bar's text already says the last build checked the project: its title then says what is next.
  const checkedByBuild=state.kept&&!state.refused&&state.items.length>0&&!state.open&&state.verified;
  const barTitle=building?t(runningText('Build did not complete')):checking?t('Checking…'):state.kept&&!checkedByBuild?keptTitle:state.kept?state.title:blockers.length?blocking(blockers.length):state.title;
  const hero=project.original_model?shownHero(project.hero_name)||basename(project.original_model).replace(/\.vmdl(_c)?$/,''):'';
  return <div className="build-studio">
    <StudioPageHead step={t('Step {step} of {total}',{step:6,total:6})} title={t('Build & install')} hero={hero?<span aria-hidden="true">{hero}</span>:undefined} text={t('Check your project, make the mod and add it to the game. Anything that needs a choice is listed here.')} explanations={<Explanations/>}
      card={result&&<div className="last-build" role="status" aria-label={t('Last completed build')}><span className="build-completed">{result.compiled?t('Build completed'):t('Build finished')}</span><span className="muted">{result.vpk?basename(result.vpk):t('No VPK')}{result.installed?` · ${t('installed')}`:result.vpk?` · ${t('not installed')}`:''}{record?` · ${formatDateTime(record.time,{hour:'2-digit',minute:'2-digit'})}`:''}</span><span className="build-head-actions">{openOutput&&<button className="studio-action-box" disabled={busy} onClick={openOutput}>{t('Open output folder')}</button>}<button className="studio-action-box" onClick={()=>revealSection('last-build')}>{t('Check in game')}</button></span></div>}/>
    <StudioPlaces className="build-places" label={t('Build & install sections')} base="build" active={shown} onSelect={setPlace} groups={[
      {id:'build',label:t('This build'),places:places.build},
      {id:'found',label:t('Found automatically'),places:places.found},
      {id:'tools',label:t('Game and tools'),quiet:true,places:places.tools},
    ]}/>
    <BuildPanel id="checklist" active={shown==='checklist'}>
    {decision&&<section className={`build-action-panel ${(state.kept?state.open||state.refused:blockers.length)?'has-blockers':''}`} aria-label={t('Build decision')}>
      {keptList||<div className="build-blockers"><h2 id="build-requirements">{blocking(blockers.length)}</h2><ul className="review-issues">{blockers.map((issue,index)=><li key={index}><span><span className="issue-symbol" aria-hidden="true">{issue.analyze?'—':'!'}</span>{issue.text}</span>{lodBox(issue.section==='lod-review',false)}{unskinnedBox(issue.ack==='unskinned',false)}<button className={issue.analyze?'primary':'review-action'} disabled={busy} onClick={()=>issue.analyze?inspect():issueAction(issue)}>{issue.analyze&&analyzing?t('Analyzing…'):actionText(issue)}</button>{issue.withoutModel&&<button className="review-action" disabled={busy} onClick={()=>update(changeCustomization(project,{model_enabled:false}))}>{t(issue.withoutModel)}</button>}</li>)}</ul>{blockers.length>0&&state.hasInputs&&!state.ready&&<p className="hint build-blockers-note">{t('Resolve the items above before building.')}</p>}</div>}
    </section>}
    {result&&<Section title={t('Last completed build')} id="last-build" className="build-last" actions={<span className="build-last-actions">{openOutput&&<button className="studio-action-box" disabled={busy} onClick={openOutput}>{t('Open output folder')}</button>}{result.vpk&&!result.installed&&<button className="studio-action-box" disabled={busy} onClick={()=>install(result.vpk,replaceInstall)}>{t('Validate and install this VPK')}</button>}</span>}><div className="build-last-body"><dl className="summary-list"><dt>{t('Model compilation')}</dt><dd>{result.compiled?<span className="build-completed">{t('Completed')}</span>:t('Not performed')}</dd><dt>VPK</dt><dd><PathValue path={result.vpk} empty={t('Not packaged')}/></dd><dt>{t('Installation')}</dt><dd><PathValue path={result.installed} empty={t('Not installed')}/></dd><dt>{t('Receipt')}</dt><dd><PathValue path={result.manifest} empty={t('No package manifest')}/></dd>{result.prepared&&<><dt>{t('Prepared workspace')}</dt><dd><PathValue path={result.prepared}/></dd></>}</dl>{result.size&&<dl className="summary-list build-size"><dt>{t('Size')}</dt><dd><SizeDetails size={result.size} madeHere/></dd></dl>}
      <div className="check-in-game"><strong>{t('Check in game')}</strong>{!modelEnabled(project)?<ul><li>{extras?t('What you replaced ({extras}) in the hero select screen and in a match',{extras}):t('Your extras in the hero select screen and in a match')}</li></ul>:<ul><li>{t('The character in the hero select screen and in a match')}</li><li>{t('Arms and elbows while running, aiming and using abilities')}</li><li>{t('The gun in the hand, and the fingers around it')}</li><li>{project.preparation_options.breast_motion===true||project.preparation_options.butt_motion===true?t('Hair, cloth, tails and other moving parts, breast and butt bounce'):t('Hair, cloth, tails and other moving parts')}</li><li>{t('Clipping through the body')}</li></ul>}</div></div></Section>}
    <div className="review-layout build-main">
    <section className="review-validation" aria-label={t('Build readiness')}>
      <div className="section-heading"><h2>{t('Project checklist')}</h2><span className="muted">{state.current?t('Current analysis'):state.kept?t('Last analysis · project changed since'):t('Analysis required')}</span></div>
      <div className="table-scroll"><table className="validation-table"><caption className="sr-only">{t('Current project validation')}</caption><thead><tr><th scope="col">{tc('column','Item')}</th><th scope="col">{tc('column','Status')}</th><th scope="col">{tc('column','Details')}</th><th scope="col">{tc('column','Action')}</th></tr></thead><tbody>{state.rows.map(row=>{
        const needsAnalysis=row.key==='skeleton';
        const action=row.action;
        const unchecked=handoff.unknown&&row.key==='model';
        const tone=analyzing&&row.key==='skeleton'?'working':unchecked?'neutral':row.tone;
        const label=analyzing&&row.key==='skeleton'?m('Processing'):unchecked?m('Checking…'):row.status??(row.tone==='ready'?m('Ready'):row.tone==='attention'?m('Needs attention'):m('Not checked'));
        const shownAction=row.help?.label??(action?t(action):'');
        return <tr key={row.key} className={row.tone==='attention'?'build-row-attention':undefined}><th scope="row">{t(row.label)}</th><td><StateLabel tone={tone}>{t(label)}</StateLabel></td><td className="validation-detail">{row.value}</td><td><button className="review-action" disabled={busy||(needsAnalysis&&!state.hasInputs)||(!needsAnalysis&&row.page!=='build'&&!go)} onClick={()=>rowAction(row)} aria-label={t('{action} {item}',{action:shownAction,item:t(row.label).toLowerCase()})}>{shownAction}</button></td></tr>;
      })}</tbody></table></div>
      {modelReport&&modelEnabled(project)&&<div className={`mapping-link ${mappingOpen||propsOpen.length?'attention':'done'}`} role="status"><span className="mapping-link-state">{mappingOpen?t('Needs a choice'):propsOpen.length?t('Needs attention'):t('Done')}</span><span><strong>{t('Mesh mapping')}</strong> · {mappingOpen?tp(mappingOpen,{one:'{count} part of the hero needs a choice',other:'{count} parts of the hero need a choice'}):propsOpen.length?propsLeftOutText(propsOpen):tp(modelReport.model.meshes.length,{one:'{count} part of the hero set',other:'{count} parts of the hero set'})}{(mappingOpen>0||!propsOpen.length)&&<> · {t('on step 4, Mesh mapping')}</>}</span><button className="studio-action-box" disabled={busy||!go} onClick={()=>go?.('mapping','mesh-mapping')}>{t('Open Mesh mapping')}</button></div>}
    </section>
    <div className="review-controls build-side">
    <div className="output-summary"><span className="eyebrow">{t('Output')}</span><strong>{output.value}{result&&(result.compiled||result.vpk)&&output.tone!=='attention'&&<span className="build-completed" style={{marginLeft:10}}>{t('Completed')}</span>}</strong><span className="muted">{!project.compile_model&&modelEnabled(project)?t('Prepare source files only'):[modelEnabled(project)?t('Compile model'):t('Build extra assets'),project.build_vpk?t('Package after validation'):'',project.build_vpk&&project.install?t('Install after success'):''].filter(Boolean).join(' · ')}</span>{extras&&<span className="muted">{t('Extras included: {extras}',{extras})}</span>}</div>
    {changed&&<div className="build-changes" aria-label={t('Changes since the last build')}><span className="eyebrow">{t('Since the last build · {time}',{time:formatDateTime(record!.time)})}</span>{changed.length?<ul>{changed.map(item=><li key={item}>{t(item)}</li>)}</ul>:<p className="muted">{t('Nothing changed.')}</p>}</div>}
    <BeyondHero project={project} expert={expert} taken={taken}/>
    </div>
    </div>
    </BuildPanel>
    <BuildPanel id="customize" active={shown==='customize'}>
    <PanelSection title={t('Customize build')} hint={t('VPK slot, compile, package and install')} id="customize-build">
    <PanelSection title={t('Output settings')} hint={outputLine} id="output-settings">
      <NumberField label={t('VPK slot')} value={project.vpk_number} min={2} max={99} step={1} whole update={vpk_number=>update({...project,vpk_number})} disabled={busy}/><div className="row">{chooseFreeSlot&&<button className="studio-action-box" disabled={busy} onClick={chooseFreeSlot}>{t('Choose free slot')}</button>}{short?<div className="build-slot-line">{slotFile}{slotStatus}{slotHint}</div>:<>{slotFile}{slotStatus}</>}</div>{!short&&slotHint}
      <Check label={t('Compile replacement model')} value={project.compile_model} onChange={compile_model=>update({...project,compile_model})} disabled={busy}/><Check label={t('Package a VPK after validation')} value={project.build_vpk} onChange={build_vpk=>update({...project,build_vpk})} disabled={busy}/><Check label={t('Install after successful validation and packaging')} value={project.install} onChange={install=>update({...project,install})} disabled={busy}/>
      <details className="technical"><summary>{t('Replace existing output')}</summary><Check label={t('Replace an existing installed VPK at the selected slot')} value={overwriteInstall} onChange={setOverwriteInstall} disabled={busy}/></details>
    </PanelSection>
    </PanelSection>
    </BuildPanel>
    {report&&<BuildPanel id="analysis" active={shown==='analysis'}><PanelSection title={t('Analysis details')} id="analysis-details">
      {modelReport?<>
        <p className={`status ${!fresh||modelReport.needs_review||modelReport.vertex_preflight.errors.length?'status-skipped':'status-succeeded'}`}>{!fresh?state.kept?t('Project changed since this analysis · Build checks it again'):t('Project changed · analyze again'):modelReport.vertex_preflight.errors.length?t('Blocking problems found'):modelReport.needs_review?t('Analysis needs review'):t('Analysis passed · compilation still required')}</p>
        <div className="inline-stats"><span><T text="<strong>{count}</strong> bones" values={{count:modelReport.dmx.bones.length.toLocaleString()}}/></span><span><T text="<strong>{count}</strong> source meshes" values={{count:modelReport.dmx.meshes.length.toLocaleString()}}/></span><span><T text="<strong>{count}</strong> source triangles" values={{count:modelReport.geometry.source_triangles.toLocaleString()}}/></span></div>
        {modelReport.vertex_preflight.errors.length>0&&<ul className="issue-list">{modelReport.vertex_preflight.errors.map((value,index)=><li key={index}>{value}</li>)}</ul>}
        {modelReport.warnings.length>0&&<ul className="issue-list">{modelReport.warnings.map((value,index)=><li key={index}>{analysisNote(value)}</li>)}</ul>}
        <p className="hint">{analysisNote(modelReport.vertex_preflight.count_scope)}</p>
      </>:<><p className="status">{fresh?t('Extra assets inspected · compilation still required'):state.kept?t('Project changed since this analysis · Build checks it again'):t('Project changed · analyze again')}</p><p>{[
        tpc('analysis counts',componentReport?.icons.length??0,{one:'{count} icons',other:'{count} icons'}),
        componentReport?.item_icons?.length?tp(componentReport.item_icons.length,{one:'{count} item icon',other:'{count} item icons'}):'',
        componentReport?.item_names?.rows?.length?tp(componentReport.item_names.rows.length,{one:'{count} item name',other:'{count} item names'}):'',
        componentReport?.hero_tags?.rows?.length?tp(componentReport.hero_tags.rows.length,{one:'{count} hero tag',other:'{count} hero tags'}):'',
        componentReport?.name_pictures?.rows?.length?tp(componentReport.name_pictures.rows.length,{one:'{count} name picture',other:'{count} name pictures'}):'',
        tpc('analysis counts',componentReport?.animations.length??0,{one:'{count} animations',other:'{count} animations'}),
        tpc('analysis counts',componentReport?.effects.length??0,{one:'{count} effects',other:'{count} effects'}),
        componentReport?.effect_edits?.length?tp(componentReport.effect_edits.length,{one:'{count} effect edit',other:'{count} effect edits'}):'',
        tpc('analysis counts',componentReport?.audio.length??0,{one:'{count} audio replacements',other:'{count} audio replacements'}),
        componentReport?.ability_objects?.length?tp(componentReport.ability_objects.length,{one:'{count} ability object',other:'{count} ability objects'}):'',
        componentReport?.materials?.length?tp(componentReport.materials.length,{one:'{count} hero color',other:'{count} hero colors'}):'',
      ].filter(Boolean).join(' · ')}</p>{report.warnings.length>0&&<ul>{report.warnings.map((warning,index)=><li key={index}>{analysisNote(warning)}</li>)}</ul>}</>}
      {expert&&<details className="technical"><summary>{modelReport?t('Complete native inspection receipt'):t('Extra asset inspection receipt')}</summary><pre>{JSON.stringify(report,null,2)}</pre></details>}
    </PanelSection></BuildPanel>}
    <BuildPanel id="installed" active={shown==='installed'}><InstalledMods busy={busy} expert={expert} onOpenProject={openProjectFile} onSummary={setInstalledLine}/></BuildPanel>
    {expert&&<BuildPanel id="developer" active={shown==='developer'}><PanelSection title={t('Developer / compiler tools')}>
      <ExplainedSection title={t('Compiler preparation')} hint={t('Preparation writes compiler sources without compiling, packaging or installing.')} actions={<button className="studio-action-box" disabled={busy||!modelReport||!fresh||modelReport.needs_review||Boolean(modelReport.vertex_preflight.errors.length)} onClick={()=>prepare(offline)}>{t('Prepare source files')}</button>} lead={<Check label={t('Prepare offline source workspace')} value={offline} onChange={setOffline} disabled={busy}/>}>{prepared&&<dl className="summary-list"><dt>{t('Content')}</dt><dd><PathValue path={prepared.content}/></dd><dt>{t('Compiled output directory')}</dt><dd><PathValue path={prepared.game}/></dd><dt>{tc('output','Model')}</dt><dd><PathValue path={prepared.model}/></dd><dt>{t('Generated materials')}</dt><dd>{prepared.generated_materials.length}</dd></dl>}</ExplainedSection>
      <ExplainedSection title={t('Original model test')} hint={t('Test the original character with the selected toolchain. The result is not packaged or installed.')} actions={<div className="row"><button className="studio-action-box" disabled={busy||!project.original_model} onClick={()=>validateOriginal(false)}>{t('Inspect compiler plan')}</button><button className="studio-action-box" disabled={busy||!project.original_model} onClick={()=>validateOriginal(true)}>{t('Compile original test')}</button></div>}>{original&&<><p className="status">{original.compiled?t('Original test compiled'):t('Original compiler plan inspected')}</p>{original.compiled_model&&<PathValue path={original.compiled_model}/>}<details className="technical"><summary>{t('Original test receipt')}</summary><pre>{JSON.stringify(original,null,2)}</pre></details></>}</ExplainedSection>
      <ExplainedSection title={t('Install an existing VPK')} hint={t('The selected VPK is copied privately and checked against the current game before installation.')} actions={<button className="studio-action-box" disabled={busy||!project.original_model} onClick={()=>install(null,replaceInstall)}>{t('Choose VPK to validate and install…')}</button>}>{installed&&<div className="row"><StateLabel tone="ready">{t('Installed')}</StateLabel><PathValue path={installed}/></div>}</ExplainedSection>
    </PanelSection></BuildPanel>}
    <StudioActionBar atFoot tone={barTone} title={barTitle} text={<span id="build-explanation">{!state.hasInputs?t('Choose the required inputs above to enable analysis.'):pipelineSteps}</span>}>
      {report&&<button className="studio-action-box" disabled={busy} onClick={inspect} aria-label={t('Re-analyze project')}>{analyzing?t('Analyzing…'):state.current?t('Re-analyze'):t('Analyze again')}</button>}
      <button className="primary build-primary" disabled={!mayBuild} aria-describedby="build-explanation" onClick={runBuild}>{t('Build mod')}</button>
    </StudioActionBar>
  </div>;
}
