// i18n-area: prepare
import { Suspense, useState, type Dispatch, type SetStateAction } from 'react';
import { m, useT } from '../../i18n';
import type { Project } from '../../models';
import type { PreparationAnalysis, PreparationOptions, PreparationResult, Role, Vec3 } from '../models';
import type { GltfPreview } from '../../preview/gltf-packet';
import type { PreviewScene } from '../../preview/packet';
import type { ModelLabelSet } from '../../studio/ModelLabels';
import { StudioView } from '../../studio/Studio';
import { PrepIcon } from '../PreparationChrome';
import type { LitBone } from '../MappingViewport';
import { GltfViewport, MappingViewport, Viewport, type PrepView } from '../preparationShared';
import type { ShapeKeyView } from '../../preview/shapeView';
import { EXPRESSION_NOTE, NAMES_NOTE, type ShapeCard } from './ShapeKeysPanel';
import { useExplanations } from '../../studio/Explanations';
import { EndMark } from './ExplainedLine';
import { sameTurn } from '../modelTurn';
const VIEW_NAMES={model:m('Your model'),joints:m('Joint check'),result:m('Result')} as const;
/** What the Shape keys tab gives the view: the card chosen ('' none), the expression's weights,
 * the framing and the head role's source bone. */
export interface ShapesView {card:ShapeCard|'';weights:Record<string,number>;frame:'face'|'whole';setFrame:(frame:'face'|'whole')=>void;head?:string}
const BASE:Record<string,number>={};
/** The weights Your model shows: the file's saved values with Keep the saved shape and with no
 * choice yet, every key at 0 with Use the base shape, the expression's weights with the third card. */
export function shapeKeyView(shapes:ShapesView):ShapeKeyView{
  return {weights:shapes.card==='expression'?shapes.weights:shapes.card==='basis_static'?BASE:null,frame:shapes.frame,head:shapes.head};
}
/** Face / Whole model on the stage and a caption at its foot that says what the view shows. */
function ShapesOverlay({shapes}:{shapes:ShapesView}){
  const t=useT();
  const frames=[['face',t('Face')],['whole',t('Whole model')]] as const;
  return <>
    <div className="segmented sk-frame" role="radiogroup" aria-label={t('Framing')}>{frames.map(([id,label])=><button key={id} type="button" role="radio" aria-checked={shapes.frame===id} onClick={()=>shapes.setFrame(id)}>{label}</button>)}</div>
    <div className="sk-caption">{shapes.card==='expression'?<span className="sk-live"><i aria-hidden="true"/>{t('Follows the sliders')}</span>
      :<span className="sk-still">{shapes.card==='basis_static'?t('Base shape: every key at 0'):t('As saved in your file')}</span>}</div>
  </>;
}
/** The 3D view card on the left of every tab: the Your model / Joint check / Result switch and
 * its three views. Each view loads only on a click. The page keeps this card in one place (same
 * parent, same element) so a tab change never remounts it or drops a loaded preview. The open tab's
 * labels on the character (`labels`) and the bone whose skin is lit (`lit`) reach the Joint check
 * view only once it is loaded; nothing is loaded to show them. */
export function ViewColumn({view,setView,result,preparedPreview,previewPrepared,mappingPreview,analysis,options,selectedRole,selectRole,selectedBone,busy,loadPreview,preview,source,project,rotation,labels,lit,labelHint,shapes,roleLine=true}:{view:PrepView;setView:Dispatch<SetStateAction<PrepView>>;result:PreparationResult|null;preparedPreview:PreviewScene|null;previewPrepared:()=>Promise<void>;mappingPreview:GltfPreview|null;analysis:PreparationAnalysis;options:PreparationOptions;selectedRole:Role;selectRole:(role:Role,keepBone?:boolean)=>void;selectedBone:string;busy:boolean;loadPreview:(mapping?:boolean)=>Promise<void>;preview:GltfPreview|null;source:string;project:Project;rotation:Vec3;
  /** Labels on the character for the open tab (Joint check only). */labels?:ModelLabelSet;
  /** The bone whose skin is lit in Joint check (null: none). */lit?:LitBone|null;
  /** The open tab selects body roles (Joint check names the selected role), not bones. */roleLine?:boolean;
  /** A short line beside the view's name while labels are shown (shown as given). */labelHint?:string;
  /** While the Shape keys tab is open: Your model follows its choice and sliders. */shapes?:ShapesView}){
  const t=useT();
  // The Result view's notes go to the view's foot (the studio viewer frame).
  const [foot,setFoot]=useState<HTMLElement|null>(null);
  // The turn the check used: a model lying down was stood upright before the typed one (`rotation`).
  const used=analysis.rotation??rotation,upright=!sameTurn(used,rotation),rotated=used.some(v=>v!==0)&&view!=='result';
  const turned=(rotation:Vec3)=>({rotation:rotation.join(', ')});
  const hint=view==='joints'&&mappingPreview&&labels?.items.length?labelHint:undefined;
  const rotatedLine=rotated?<p className="hint">{upright?t('This view shows the model as it lies in your file. The app stood it upright: the conversion turns it by {rotation}°.',turned(used)):t('The viewer shows the source’s original orientation. Conversion uses the inspected rotation: {rotation}°.',turned(used))}</p>:null;
  // The Shape keys tab: only Your model follows the sliders; the other two views say what they show.
  // In Short that line is the "?" at the end of the view's name.
  const short=useExplanations()[0]==='short';
  const otherLine=<p className="hint sk-view-other">{view==='joints'?t('Joint check shows the shape saved in your file: only Your model follows the shape key choice and the sliders.'):t('Result shows the prepared model with the shape it was prepared with: only Your model follows the shape key choice and the sliders.')}</p>;
  const shapesLine=!shapes?null:view==='model'?(shapes.card==='expression'?<div className="sk-view-notes"><p className="hint">{t(EXPRESSION_NOTE)}<EndMark><span className="sk-about">{t(NAMES_NOTE)}</span></EndMark></p>{!short&&<p className="sk-about">{t(NAMES_NOTE)}</p>}</div>:null)
    :short?null:otherLine;
  return (
    <StudioView title={t('3D view')} className="prep-view" footRef={setFoot}
      bar={<><span className="prep-view-kind">{t('3D view')}</span><strong className="prep-view-title">{t(VIEW_NAMES[view])}</strong>{shapes&&view!=='model'&&<EndMark label={t(VIEW_NAMES[view])}>{otherLine}</EndMark>}{hint&&<span className="prep-view-hint" title={hint}>{hint}</span>}</>}
      barEnd={<div className="studio-view-group prep-view-switch" role="group" aria-label={t('What the 3D view shows')}>{(['model','joints','result'] as const).map(id=><button key={id} type="button" aria-pressed={view===id} disabled={id==='result'&&!result} onClick={()=>{setView(id);if(id==='result'&&!preparedPreview)void previewPrepared();}}>{t(VIEW_NAMES[id])}</button>)}</div>}
      footer={rotatedLine||shapesLine?<>{shapesLine}{rotatedLine}</>:undefined}>
      {view==='joints'&&(mappingPreview?<Suspense fallback={<p className="studio-view-wait">{t('Loading mapping renderer…')}</p>}><MappingViewport preview={mappingPreview} target={analysis.target} sourceBones={analysis.analysis.bones} options={options} selected={selectedRole} select={selectRole} selectedBone={selectedBone} labels={labels} lit={lit} roleLine={roleLine}/></Suspense>:<div className="prep-preview-empty"><div className="prep-preview-orbit"><PrepIcon name="roles" size={88}/></div><h3>{t('See how your joints line up')}</h3><p>{t('Select a joint and try head, arm and knee movements with the current matches.')}</p><button disabled={busy} onClick={()=>void loadPreview(true)}>{t('Load model for mapping review')}</button></div>)}
      {view==='model'&&(preview?<Suspense fallback={<p className="studio-view-wait">{t('Loading source renderer…')}</p>}>{shapes?<GltfViewport preview={preview} shapes={shapeKeyView(shapes)} overlay={<ShapesOverlay shapes={shapes}/>}/>:<GltfViewport framed preview={preview}/>}</Suspense>
        :<div className="prep-preview-empty"><div className="prep-preview-orbit"><PrepIcon name="eye" size={88}/></div><h3>{shapes?t('See the expression on your model'):t('Your model as it is in your file')}</h3><p>{shapes?t('Load your model once: its face then follows every slider at once.'):t('Plays its own animation, if it has one.')}</p><button disabled={busy||!source} onClick={()=>void loadPreview()}>{t('Load your model')}</button></div>)}
      {view==='result'&&(preparedPreview?<Suspense fallback={<p className="studio-view-wait">{t('Loading converted model…')}</p>}><Viewport framed footSlot={foot} scene={preparedPreview} project={project} disabled={busy} floor={0}/></Suspense>:<div className="prep-preview-empty"><div className="prep-preview-orbit"><PrepIcon name="model" size={88}/></div><h3>{t('The converted model')}</h3><button disabled={busy||!result} onClick={()=>void previewPrepared()}>{t('Preview converted model')}</button></div>)}
    </StudioView>
  );
}
