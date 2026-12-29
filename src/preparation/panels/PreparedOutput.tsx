// i18n-area: prepare
import { Fragment, useState, type Dispatch, type SetStateAction } from 'react';
import { m, tp, useT } from '../../i18n';
import { T } from '../../i18n/T';
import { nameList } from '../../build/words';
import { api, basename } from '../../api';
import type { Project } from '../../models';
import type { PreparationAnalysis, PreparationResult } from '../models';
import { Section } from '../../components/Primitives';
import { PathValue } from '../../components/Paths';
import { BUTTON_NAMES, CHOICES_CHANGED, PREPARE_AGAIN, STEP_NAMES } from '../pageNames';
import type { PreparedRefusal } from '../choicesChanged';
import type { PreviewScene } from '../../preview/packet';
import { PrepIcon } from '../PreparationChrome';
import { preparedNote, preparedNoteRows, preparedNoteRowText } from '../preparedNotes';
import type { Operate, PrepView } from '../preparationShared';
/** The "Prepared output" card: its head holds the ready line, the prepared files' fold and the actions; below it the files
 * while their fold is open (a row of the card, so the page grows with them), then the notes. The warnings come from the conversion (Blender), shown in the interface language where a note is known. */
export function PreparedOutput({beforeGunMoves=false,refusal=null,leftOut=[],result,busy,setView,jump,preparedPreview,previewPrepared,project,operate,analysis,convert,usedResult}:{/** The gun was moved, turned or resized since this conversion: the card says so, and showing or re-exporting the result waits for the next one. */beforeGunMoves?:boolean;/** The model in use cannot be used as it is (`usePreparedRefusal`). */refusal?:PreparedRefusal|null;/** What this conversion left out because of its Character size, already in the interface language. */leftOut?:readonly string[];result:PreparationResult;busy:boolean;setView:Dispatch<SetStateAction<PrepView>>;jump:(id:string)=>void;preparedPreview:PreviewScene|null;previewPrepared:()=>Promise<void>;project:Project;operate:Operate;analysis:PreparationAnalysis|null;convert:(correction?:boolean)=>Promise<void>;usedResult:boolean}){
  const t=useT();
  const [filesOpen,setFilesOpen]=useState(false);
  return (
    <Section title={t('Prepared output')} className="prep-card prep-output" id="prep-output" actions={<>{beforeGunMoves?<div className="prep-output-ready earlier"><PrepIcon name="info"/><div><strong>{t(CHOICES_CHANGED.gun)}</strong><p>{t(CHOICES_CHANGED.gunText,{prepare:t(BUTTON_NAMES.prepareModel)})}</p></div></div>:refusal?<div className="prep-output-ready earlier"><PrepIcon name="info"/><div><strong>{t(refusal.choices?CHOICES_CHANGED.earlier:PREPARE_AGAIN.output)}</strong>{!refusal.choices&&<p>{refusal.text(t)}</p>}</div></div>:<div className="prep-output-ready"><PrepIcon name="check"/><div>{usedResult?<><strong>{t('This model is in use in your project')}</strong><p>{t('Show it in the 3D view, or continue to {page}.',{page:t(STEP_NAMES.appearance)})}</p></>:<><strong>{t('Your converted model is ready to preview')}</strong><p>{t('Inspect the result, then use it in your project.')}</p></>}</div></div>}<div className="prep-output-head-end"><details className="prep-output-files" onToggle={event=>setFilesOpen(event.currentTarget.open)}><summary aria-controls="prep-output-files-list">{t('Prepared files')}<PrepIcon name="folder" size={16}/></summary></details><div className="prep-output-actions"><button className="prep-primary" disabled={busy||beforeGunMoves} onClick={()=>{setView('result');jump('prep-review-workspace');if(!preparedPreview)void previewPrepared();}}>{t(BUTTON_NAMES.showResult)}</button><button disabled={busy||project.preparation_blend!==result.blend} onClick={()=>void operate(m('Blender could not be opened'),()=>api.preparationOpenBlend(project))}>{t('Open accepted Blender file')}</button><button disabled={busy||!analysis||beforeGunMoves} onClick={()=>void convert(true)}>{t('Re-export corrections')}</button></div></div></>}>{filesOpen&&<dl id="prep-output-files-list" className="summary-list prep-output-files-list" aria-label={t('Prepared files')}><div><dt>{t('Model')}</dt><dd><PathValue path={result.dmx}/></dd></div><div><dt>{t('Editable Blender file')}</dt><dd><PathValue path={result.blend}/></dd></div><div><dt>{t('Preparation report')}</dt><dd><PathValue path={result.report}/></dd></div></dl>}{!usedResult&&<p className="hint" style={beforeGunMoves?{visibility:'hidden'}:undefined}>{t('Use {file} to store this preparation in the project before opening its editable file.',{file:basename(result.dmx)})}</p>}<PreparedNotes notes={[...leftOut,...result.warnings]}/></Section>
  );
}

/** A count with its word: "2 worth a look", or "14 what was done, as 13 rows" where the notes take another number of rows. */
function Count({count,rows,what}:{count:number;rows:number;what:string}){
  return <span className="prep-output-count">{rows===count?<T text="<strong>{count}</strong> {what}" values={{count,what}}/>
    :rows===1?<T text="<strong>{count}</strong> {what}, as <strong>{rows}</strong> row" values={{count,rows,what}}/>
    :<T text="<strong>{count}</strong> {what}, as <strong>{rows}</strong> rows" values={{count,rows,what}}/>}</span>;
}
/** The preparation's notes in up to three boxes, each with its count: those worth a look, open, each with a mark; the
 * notes said alike of several materials, one row each with the materials in a closed fold; what was done, closed, with
 * how many notes came twice and are shown once. A note about one material stays in its group. On a wide card the first
 * box stands beside the others. Under them the counts and their sum, where the notes are in more than one box or one came twice. */
function PreparedNotes({notes}:{notes:readonly string[]}){
  const t=useT();
  const rows=preparedNoteRows(notes);
  if(!rows.length)return null;
  const several=rows.filter(row=>row.materials.length>1),rest=rows.filter(row=>row.materials.length<=1);
  const look=rest.filter(row=>row.group==='look'),done=rest.filter(row=>row.group==='done');
  const materials=new Set(several.flatMap(row=>row.materials)).size;
  // Every note is in one row: a row stands for one note, or for one per material it names.
  const doubled=notes.length-rows.reduce((sum,row)=>sum+Math.max(1,row.materials.length),0);
  // How many of the notes, those that came twice too, each box stands for.
  const alikeNotes=new Set(several.map(row=>row.note)),counts={look:0,materials:0,done:0};
  for(const note of notes){const [own]=preparedNoteRows([note]);counts[own.materials.length&&alikeNotes.has(own.note)?'materials':own.group]++;}
  // The note as said of one material, in the interface language, without that material's name in front.
  const alike=(material:string,note:string)=>{const text=preparedNote(`${material}: ${note}`),at=text.indexOf(material);return at<0?preparedNote(note):text.slice(at+material.length).replace(/^\s*[:：]\s*/,'');};
  const shortList=(names:readonly string[])=>names.length>4?`${nameList(names.slice(0,4))} …`:nameList(names);
  const boxes=[
    look.length>0&&<section key="look" className="prep-output-box prep-output-look" aria-label={t('Worth a look')}><details open><summary><span>{t('Worth a look')}</span><span className="studio-badge quiet">{look.length}</span></summary>
      <ul>{look.map((row,index)=><li key={index}><i aria-hidden="true">!</i><span>{preparedNoteRowText(row)}</span></li>)}</ul></details></section>,
    several.length>0&&<section key="materials" className="prep-output-box prep-output-materials" aria-label={t('Materials')}><details open><summary><span>{t('Materials')}</span><span className="studio-badge quiet">{materials}</span></summary>
      {several.map((row,index)=><div key={index} className="prep-output-material-row"><p><strong>{tp(row.materials.length,{one:'{count} material:',other:'{count} materials:'})}</strong> {alike(row.materials[0],row.note)}</p>
        <details className="prep-output-material-list"><summary><span>{tp(row.materials.length,{one:'The {count} material',other:'The {count} materials'})}</span><small>{shortList(row.materials)}</small></summary><p>{nameList(row.materials)}</p></details></div>)}</details></section>,
    done.length>0&&<details key="done" className="prep-output-box prep-output-done"><summary><span>{t('What was done')}</span><span className="studio-badge quiet">{done.length}</span>{doubled>0&&<small className="prep-output-doubled">{tp(doubled,{one:'one note came twice and is shown once',other:'{count} notes came twice and are shown once'})}</small>}</summary><ul>{done.map((row,index)=><li key={index}>{preparedNoteRowText(row)}</li>)}</ul></details>,
  ].filter(Boolean);
  const parts=[
    look.length>0&&<Count key="look" count={counts.look} rows={look.length} what={t('worth a look')}/>,
    several.length>0&&(several.length===1&&counts.materials===materials?<span key="materials" className="prep-output-count"><T text="<strong>{count}</strong> materials in one row" values={{count:materials}}/></span>
      :<Count key="materials" count={counts.materials} rows={several.length} what={t('about materials')}/>),
    done.length>0&&<Count key="done" count={counts.done} rows={done.length} what={t('what was done')}/>,
  ].filter(Boolean);
  return <div className="prep-output-notes">
    <div className="prep-output-boxes"><div>{boxes[0]}</div>{boxes.length>1&&<div>{boxes.slice(1)}</div>}</div>
    {(parts.length>1||doubled>0)&&<p className="prep-output-sum">{parts.map((part,index)=><Fragment key={index}>{index>0&&<i>+</i>}{part}</Fragment>)}<i>=</i><span className="prep-output-count"><T text="<strong>{count}</strong> notes" values={{count:notes.length}}/></span></p>}
  </div>;
}
