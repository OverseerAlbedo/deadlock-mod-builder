// i18n-area: prepare
import { useEffect, useMemo, useRef, useState } from 'react';
import { t, useLanguage, useT } from '../i18n';
import { useViewColors, useViewStage } from '../theme/ViewBackdrop';
import { Canvas, useThree } from '@react-three/fiber';
import { Box3, BufferAttribute, BufferGeometry, Mesh, MeshStandardMaterial, PerspectiveCamera, Vector3 } from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import { exactGltfLoader } from '../preview/skinning';
import { disposeGltf } from '../preview/GltfViewport';
import { PreviewBoundary } from '../preview/PreviewBoundary';
import type { GltfPreview } from '../preview/gltf-packet';
import { checksSampleLine, frameDistance, MovementDock, MOVEMENTS, SelectionStrip, VIEW_FROM, ViewTools } from './MappingControls';
import { MappingMotion } from './mapping-motion';
import { checkMapping, type MappingChecks } from './mapping-checks';
import { BUTTON_NAMES } from './pageNames';
import { nextSentence, ROLES, type Bone, type PreparationOptions, type Role } from './models';
import { SelectedLabelTracker } from './SelectedLabelTracker';
import { BoneHighlight, litMessage, type LitResult } from './boneHighlight';
import { ModelLabels, ModelLabelTracker, useLabelLayer, type ModelLabelSet } from '../studio/ModelLabels';
import { Explain, useExplanations } from '../studio/Explanations';

/** What the view lights: a bone of the source rig and the name the line under the view uses for it. */
export interface LitBone { bone: string; name: string }
const scratch=new Vector3();

const links:[Role,Role][]=[['pelvis','spine'],['spine','chest'],['chest','neck'],['neck','head'],...(['L','R'] as const).flatMap(side=>[
  ['chest',`upperarm_${side}`],[`upperarm_${side}`,`forearm_${side}`],[`forearm_${side}`,`hand_${side}`],['pelvis',`thigh_${side}`],[`thigh_${side}`,`shin_${side}`],[`shin_${side}`,`foot_${side}`],
] as [Role,Role][])];
const emptyBones:Bone[]=[];
/** How the conversion will change what the movement test shows, by the fitting choice (one whole sentence per case). */
function fitSentence(options:PreparationOptions):string{
  if(options.fit_mode!=='preserve_proportions')return t('Conversion fits it to the hero’s rest pose and joint spacing, which can change the silhouette.');
  switch(options.fit_leg_joints){
    case 'joints':return t('Your fitting choice keeps the source torso proportions and puts the legs on the hero’s joints. Enabled arm fitting aligns the converted arms to the hero’s joints.');
    case 'scaled_joints':return t('Your fitting choice keeps the source torso proportions and puts the legs on the hero’s joints, sized to the hero’s leg length. Enabled arm fitting aligns the converted arms to the hero’s joints.');
    case 'scaled':return t('Your fitting choice keeps the source torso and leg proportions, sized to the hero’s leg length. Enabled arm fitting aligns the converted arms to the hero’s joints.');
    default:return t('Your fitting choice keeps the source torso and leg proportions. Enabled arm fitting aligns the converted arms to the hero’s joints.');
  }
}
/** The camera of the view: placed anew for a new model, a new size or Reset view, then turned by the mouse. Its matrices are
 * brought up to date with every change: the labels are placed before the frame is drawn, and with a camera of the frame
 * before they would stay where the joints were in the old size. */
export function Controls({bounds,reset}:{bounds:Box3;reset:number}){
  const {camera,gl,invalidate,size}=useThree();
  useEffect(()=>{const controls=new OrbitControls(camera,gl.domElement),center=bounds.getCenter(new Vector3()),span=Math.max(bounds.getSize(new Vector3()).length(),.01);controls.target.copy(center);const distance=frameDistance(bounds.getSize(new Vector3()),camera instanceof PerspectiveCamera?camera.fov:40,size.width/Math.max(size.height,1));camera.position.copy(center).add(new Vector3(...VIEW_FROM).normalize().multiplyScalar(distance));camera.near=span/10000;camera.far=span*100;if('updateProjectionMatrix' in camera)camera.updateProjectionMatrix();controls.addEventListener('change',()=>{camera.updateMatrixWorld();invalidate();});controls.update();camera.updateMatrixWorld();invalidate();return()=>controls.dispose();},[bounds,reset,camera,gl,invalidate,size.width,size.height]);return null;
}
function Scene({motion,points,highlight,span,selected,select,markers,wireframe,litKey}:{motion:MappingMotion;points:Partial<Record<Role,Vector3>>;highlight:Vector3|null;span:number;selected:Role;select:(r:Role)=>void;markers:boolean;wireframe:boolean;/** Changes when the lit bone's weights were rewritten (draws again). */litKey:string}){
  const {invalidate}=useThree();const view=useViewColors();
  useEffect(()=>{invalidate();},[litKey,invalidate]);
  const geometry=useMemo(()=>{const positions:number[]=[];for(const [a,b] of links)if(points[a]&&points[b])positions.push(...points[a]!.toArray(),...points[b]!.toArray());return new BufferGeometry().setAttribute('position',new BufferAttribute(new Float32Array(positions),3));},[points]);
  useEffect(()=>()=>geometry.dispose(),[geometry]);
  useEffect(()=>{motion.gltf.scene.traverse(object=>{if(object instanceof Mesh)for(const material of Array.isArray(object.material)?object.material:[object.material])if(material instanceof MeshStandardMaterial)material.wireframe=wireframe;});invalidate();},[motion,points,highlight,markers,wireframe,invalidate]);
  return <><primitive object={motion.gltf.scene}/>{markers&&<>
    <lineSegments geometry={geometry} renderOrder={10}><lineBasicMaterial depthTest={false} color={view.ink('#a6bbcb')} transparent opacity={.7}/></lineSegments>
    {ROLES.map(role=>points[role]&&<mesh key={role} position={points[role]} renderOrder={11} onClick={e=>{e.stopPropagation();select(role);}}><sphereGeometry args={[span*(role===selected ? .012 : .007),12,8]}/><meshBasicMaterial depthTest={false} color={view.ink(role===selected?'#ffffff':role.endsWith('_L')?'#64d5c2':role.endsWith('_R')?'#f4b975':'#89adff')}/></mesh>)}
    {highlight&&<mesh position={highlight} renderOrder={12}><sphereGeometry args={[span*.011,12,8]}/><meshBasicMaterial depthTest={false} wireframe color={view.ink('#ff71d7')}/></mesh>}
  </>}</>;
}
export default function MappingViewport({preview,target,sourceBones=emptyBones,options,selected,select,selectedBone,labels,lit,roleLine=true}:{preview:GltfPreview;target:Bone[];sourceBones?:Bone[];options:PreparationOptions;selected:Role;/** Selects a role; `keepBone` (a movement) leaves the selected bone. */select:(role:Role,keepBone?:boolean)=>void;selectedBone:string;
  /** The open place selects body roles (the line names the selected role); false: it selects bones (the line names the selected bone). */roleLine?:boolean;
  /** Optional labels on the character (the page's set for the open tab). */labels?:ModelLabelSet;
  /** Optional: the bone whose skin to light (Show what it moves); null lights nothing. Undefined (a tab that
   * selects no role or bone: Moving parts) hides the switch and the line naming the selected role. */lit?:LitBone|null}){
  const t=useT(),language=useLanguage(),stage=useViewStage(),view=useViewColors();
  const [loaded,setLoaded]=useState<{motion:MappingMotion;bounds:Box3;highlight:BoneHighlight}|null>(null),[error,setError]=useState('');
  const [showLit,setShowLit]=useState(true),[litResult,setLitResult]=useState<LitResult|null>(null);
  const layer=useLabelLayer();
  const [movement,setMovement]=useState<Role|'secondary'|null>(null),[secondaryJoint,setSecondaryJoint]=useState(''),[degrees,setDegrees]=useState(30),[axis,setAxis]=useState<'X'|'Y'|'Z'>('Y'),[reset,setReset]=useState(0),[markers,setMarkers]=useState(true),[wireframe,setWireframe]=useState(false);
  const [checks,setChecks]=useState<MappingChecks|null>(null),[checking,setChecking]=useState(false),[checkError,setCheckError]=useState(''),[checkRun,setCheckRun]=useState(0);
  const checkKey=JSON.stringify([options.mapping,options.source_roles,options.target_roles,options.preserve_physics_bones,options.physics_roots]);
  const latest=useRef({options,movement,degrees,axis,secondaryJoint});latest.current={options,movement,degrees,axis,secondaryJoint};
  const runningCheck=useRef<Promise<void>|null>(null);
  useEffect(()=>{let stale=false,dispose:()=>void=()=>{};const exact=exactGltfLoader();setLoaded(null);setError('');setMovement(null);
    void exact.loader.parseAsync(preview.glb,'').then(gltf=>{
      dispose=()=>{disposeGltf(gltf);exact.dispose();};if(stale){dispose();return;}
      try{const motion=new MappingMotion(gltf,target,sourceBones),highlight=new BoneHighlight(gltf.scene);dispose=()=>{highlight.dispose();motion.dispose();disposeGltf(gltf);exact.dispose();};setLoaded({motion,bounds:new Box3().setFromObject(gltf.scene),highlight});}catch(cause){dispose();throw cause;}
    }).catch(cause=>{if(!stale)setError(cause instanceof Error?cause.message:String(cause));});
    return()=>{stale=true;dispose();exact.dispose();};
  },[preview,target,sourceBones]);
  useEffect(()=>{
    if(!loaded)return;let stale=false;setChecks(null);setCheckError('');setChecking(true);
    const timer=setTimeout(()=>{const previous=runningCheck.current;const run=async()=>{await previous;if(stale)return;const value=await checkMapping(loaded.motion,options,()=>stale);if(!stale)setChecks(value);};runningCheck.current=run().catch(cause=>{if(!stale)setCheckError(cause instanceof Error?cause.message:String(cause));}).finally(()=>{
      if(!stale){const value=latest.current;if(value.movement==='secondary')loaded.motion.bendPreserved(value.options,value.secondaryJoint,value.degrees,value.axis);else loaded.motion.pose(value.options,value.movement,value.degrees,value.axis);setChecking(false);setReset(n=>n+1);}
    });},180);
    return()=>{stale=true;clearTimeout(timer);};
  },[loaded,checkKey,checkRun]);
  // The lit bone's weights are written once per choice (never per frame).
  const litBone=lit&&showLit?lit.bone:'';
  useEffect(()=>{if(!loaded)return;const result=loaded.highlight.show(litBone?loaded.motion.bones.get(litBone)??null:null);setLitResult(litBone?result:null);},[loaded,litBone]);
  const pose=useMemo(()=>{if(!loaded)return null;const result=movement==='secondary'?loaded.motion.bendPreserved(options,secondaryJoint,degrees,axis):loaded.motion.pose(options,movement,degrees,axis),points:Partial<Record<Role,Vector3>>={};for(const role of ROLES){const name=options.source_roles?.[role],point=name?loaded.motion.point(name):null;if(point)points[role]=point;}return {...result,points,highlight:loaded.motion.point(movement==='secondary'?secondaryJoint:selectedBone)};},[loaded,options,movement,degrees,axis,selectedBone,secondaryJoint,language]);// eslint-disable-line react-hooks/exhaustive-deps
  const short=useExplanations()[0]==='short';
  if(error)return <p role="alert">{t('Mapping preview could not be rendered: {error}',{error:t(error)})}</p>;
  if(!loaded||!pose)return <p className="quiet-empty">{t('Loading source geometry and joints…')}</p>;
  const span=Math.max(loaded.bounds.getSize(new Vector3()).length(),.01);
  const preservedGroups=loaded.motion.preserved(options),preservedNames=new Set(preservedGroups.flatMap(g=>g.source_bones));
  function probe(role:Role,rotation:'X'|'Y'|'Z',angle:number){setMovement(role);setAxis(rotation);setDegrees(angle);select(role,true);}
  // Labels sit at the middle of their bones as posed (so they follow a movement test).
  const shownLabels=labels?.items.length?labels:undefined;
  const labelBones=new Map((shownLabels?.items??[]).map(item=>[item.id,item.bones??[]]));
  const anchor=(id:string,out:Vector3)=>{let n=0;out.set(0,0,0);for(const name of labelBones.get(id)??[]){const bone=loaded.motion.bones.get(name);if(!bone)continue;out.add(scratch.setFromMatrixPosition(bone.matrixWorld));n++;}if(!n)return false;out.multiplyScalar(1/n);return true;};
  // One selected bone (Joint matches): its label stands on the outer side of the joint, measured from the pelvis.
  const one=shownLabels?.crowd!=='hide'&&shownLabels?.items.length===1&&shownLabels.items[0].active&&shownLabels.items[0].bones?.length===1?shownLabels.items[0]:undefined;
  const middle=(out:Vector3)=>{const pelvis=loaded.motion.bones.get(options.source_roles?.pelvis??'');if(pelvis)out.setFromMatrixPosition(pelvis.matrixWorld);else loaded.bounds.getCenter(out);};
  const preservedBones=preservedGroups.map(g=>({root:g.root,bones:g.source_bones.filter(n=>loaded.motion.bones.has(n))}));
  const choose=(index:number)=>{const move=MOVEMENTS[index];if(!move.role)setMovement(null);else probe(move.role,move.axis,move.degrees);};
  // The view, the Show column at its right edge, Try a movement at its foot, then the notes. In Short the two notes go
  // behind a "?" at the end of the line they explain: the movement test's on Try a movement's line, the samples on the checks' line.
  const movementLine=<p className="hint">{nextSentence(nextSentence(t('This movement test shows your original model.'),fitSentence(options)),t('Use “{button}” in Prepared output to review that shape before building. Game animation and cloth simulation are not shown here.',{button:t(BUTTON_NAMES.showResult)}))}</p>;
  return <div className="preview-shell mapping-preview">
    <div className="mapping-mid">
      <PreviewBoundary><div className="viewport" {...stage}><Canvas frameloop="demand" dpr={[1,1.5]} camera={{fov:40,up:[0,1,0]}}><ambientLight intensity={1.5}/><directionalLight position={[6,10,8]} intensity={2}/><directionalLight position={[-6,4,-8]} intensity={.7}/><Controls bounds={loaded.bounds} reset={reset}/><Scene motion={loaded.motion} points={pose.points} highlight={pose.highlight} span={span} selected={selected} select={select} markers={markers} wireframe={wireframe} litKey={`${litBone}|${litResult?.moved??''}`}/>{one?<SelectedLabelTracker layer={layer} id={one.id} bone={loaded.motion.bones.get(one.bones![0])} scene={loaded.motion.gltf.scene} middle={middle}/>:shownLabels&&<ModelLabelTracker layer={layer} ids={shownLabels.items.map(item=>item.id)} anchor={anchor} hide={shownLabels.crowd==='hide'?shownLabels.items.filter(item=>item.active).map(item=>item.id):undefined}/>}</Canvas>{shownLabels&&<ModelLabels layer={layer} set={shownLabels}/>}
      {/* The lines of the open place, in a band over the top of the view (the view stays where it is on every place); drawn only where the place has lines. */}
      {lit!==undefined&&<SelectionStrip options={options} selected={selected} selectedBone={selectedBone} roleLine={roleLine} kept={preservedNames.has(selectedBone)} lit={lit&&showLit&&litResult?{text:litMessage(lit.name,litResult),moved:litResult.moved>0}:null}/>}
      </div></PreviewBoundary>
      <ViewTools markers={markers} setMarkers={setMarkers} lit={lit!==undefined?showLit:undefined} setLit={setShowLit} wireframe={wireframe} setWireframe={setWireframe} reset={()=>setReset(v=>v+1)} labelled={Boolean(shownLabels)} ink={view.ink}/>
    </div>
    {!pose.points[selected]&&<p role="status" className="mapping-missing">{t('This role has no matching source joint in the preview.')}</p>}
    <MovementDock movement={movement} choose={choose} preserved={preservedBones} joint={secondaryJoint} chooseJoint={value=>{setSecondaryJoint(value);setMovement(value?'secondary':null);setDegrees(20);setAxis('X');}} degrees={degrees} setDegrees={setDegrees} axis={axis} setAxis={setAxis} checking={checking} status={pose.message||undefined} checks={checks} checkError={checkError} runChecks={()=>setCheckRun(n=>n+1)} probe={probe} moveHelp={short?<Explain label={t('Try a movement')}>{movementLine}</Explain>:undefined} checksHelp={short&&checks?<Explain label={t('Automatic movement checks')}>{checksSampleLine(checks)}</Explain>:undefined}/>
    <div className="mapping-notes">
      {!short&&checks&&<p className="hint">{checksSampleLine(checks)}</p>}
      {!short&&movementLine}
      {preview.metadata.warnings.length>0&&<details className="technical"><summary>{t('Source preview notes')}</summary><ul>{preview.metadata.warnings.map((warning,i)=><li key={i}>{warning}</li>)}</ul></details>}
    </div>
  </div>;
}
