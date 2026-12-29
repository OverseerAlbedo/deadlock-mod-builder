import { Component, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { Canvas, useThree } from '@react-three/fiber';
import { Box3, BufferAttribute, BufferGeometry, DoubleSide, PerspectiveCamera, Vector3, Texture } from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import { type PreviewScene } from './packet';
import { surfaceGeometry } from './surfaceGeometry';
import { surfaceSide } from './sides';
import { sourceAlphaLook, sourceSide, textureAlphaKind } from './sourceSurfaces';
import type { Project } from '../models';
import { failureDetail, hiddenFaceLayer, refreshTextures, NO_TEXTURES, shownFaceLayer, textureRequests, type TextureFailure, type TextureState } from './textures';
import { TextureNote } from './TextureNote';
import { stillCamera } from './framing';
import { weightMaterial } from './weight-material';
import { Check, SelectField } from '../components/CustomizationPages';
import { ModelLabels, ModelLabelTracker, restAnchors, useLabelLayer, type ModelLabelSet } from '../studio/ModelLabels';
import { t, tp, tpc, useT } from '../i18n';
import { StudioViewer, ViewerShow } from '../studio/StudioViewer';
import './viewerFrame.css';
import { useViewColors, useViewStage } from '../theme/ViewBackdrop';
// i18n-area: preview

/** A part of the model to frame instead of the whole (`center` in model space, `radius`). */
export interface ViewFrame { center: [number, number, number]; radius: number; /** Where the camera looks from (a direction in model space); absent, as before. */from?: [number, number, number] }
function Controls({scene,reset,frame}:{scene:PreviewScene;reset:number;frame?:ViewFrame|null}){
  const {camera,gl,invalidate,size}=useThree();
  const bounds=scene.metadata.bounds;
  const aspect=size.width/Math.max(size.height,1);
  useEffect(()=>{
    const radius=frame?Math.max(frame.radius,.01):Math.max(new Vector3(...bounds.max).distanceTo(new Vector3(...bounds.min))*.5,.01);
    // The whole model fills the view by the joint view's rule (about four fifths of its height); a part keeps its own distance.
    const placed=stillCamera(bounds.min,bounds.max,frame,camera instanceof PerspectiveCamera?camera.fov:45,aspect);
    const center=new Vector3(...placed.center);
    camera.up.set(0,0,1);camera.position.set(...placed.position);
    if(camera instanceof PerspectiveCamera){camera.near=Math.max(radius/10000,.00001);camera.far=radius*1000;camera.updateProjectionMatrix();}
    const controls=new OrbitControls(camera,gl.domElement);controls.target.copy(center);controls.enableDamping=false;controls.minDistance=radius*.01;controls.maxDistance=radius*100;const redraw=()=>invalidate();controls.addEventListener('change',redraw);controls.update();invalidate();
    return()=>{controls.removeEventListener('change',redraw);controls.dispose();};
  },[camera,gl,invalidate,bounds,reset,frame,aspect]);
  return null;
}
/** What a page adds to the still view (all optional; without them the view is as before): a click
 * on a drawn part names its material (`onPick`; a drag that orbits is not a click), one material
 * drawn alone (`only`) and one drawn lighter in Solid (`marked`). */
interface PickOptions { onPick?: (material: string) => void; only?: string | null; marked?: string | null }
function Model({scene,wireframe,showBones,selected,select,mode,bone,textures,hidden,faceHidden,faceShown,floor,pick,gameSides,materials}:{scene:PreviewScene;wireframe:boolean;gameSides?:boolean;/** The project's materials: surfaces from the model's file (sourceSurfaces.ts). */materials?:Project['materials'];showBones:boolean;selected:number|null;select:(index:number)=>void;mode:string;bone:string;textures:Record<string,Texture>;hidden:Set<number>;/** Face layers the build hides (not drawn when textured) and shows (alpha-blended). */faceHidden:Set<number>;faceShown:Set<number>;floor?:number;pick?:PickOptions}){
  const {gl}=useThree();const view=useViewColors();
  const weights=useMemo(()=>mode==='weights'?scene.metadata.meshes.map(mesh=>weightMaterial(scene,mesh,bone,gl.capabilities.maxTextureSize)):[],[scene,mode,bone,gl]);
  useEffect(()=>()=>weights.forEach(value=>value.dispose()),[weights]);
  const geometries=useMemo(()=>scene.metadata.meshes.map(mesh=>surfaceGeometry(scene,mesh)),[scene]);
  const skeleton=useMemo(()=>{const positions:number[]=[];for(const bone of scene.metadata.bones){if(bone.parent>=0)positions.push(...bone.position,...scene.metadata.bones[bone.parent].position);}const geometry=new BufferGeometry();geometry.setAttribute('position',new BufferAttribute(new Float32Array(positions),3));return geometry;},[scene]);
  useEffect(()=>()=>{geometries.forEach(geometry=>geometry.dispose());skeleton.dispose();},[geometries,skeleton]);
  const size=new Box3(new Vector3(...scene.metadata.bounds.min),new Vector3(...scene.metadata.bounds.max)).getSize(new Vector3());
  const span=Math.max(size.length(),.01),center=new Vector3(...scene.metadata.bounds.min).add(new Vector3(...scene.metadata.bounds.max)).multiplyScalar(.5);
  return <>
    <ambientLight intensity={.7}/><directionalLight position={[center.x+span,center.y-span,center.z+span*2]} intensity={2.2}/><directionalLight position={[center.x-span,center.y+span,center.z+span]} intensity={.6}/>
    {geometries.map((geometry,index)=>{const material=scene.metadata.meshes[index].material,shown=!hidden.has(index)&&!(mode==='textured'&&faceHidden.has(index))&&!(pick?.only&&material!==pick.only);return <mesh key={index} visible={shown} geometry={geometry} onClick={event=>{
      // With a page's picking, parts not drawn (a hidden face layer, another material shown alone) let the click through.
      if(pick?.onPick&&!shown)return;
      event.stopPropagation();select(index);if(pick?.onPick&&event.delta<=4)pick.onPick(material);}}>{mode==='weights'?<primitive object={weights[index].material} attach="material"/>:<meshStandardMaterial key={mode==='textured'&&textures[material]?textures[material].uuid:'plain'} map={mode==='textured'?textures[material]:undefined} color={mode==='textured'&&textures[material]?'#ffffff':selected===index||(pick?.marked&&pick.marked===material)?'#b9c5d4':'#969da5'} roughness={.72} metalness={0} side={gameSides?sourceSide(materials?.[material],surfaceSide(mode,wireframe)):DoubleSide} wireframe={wireframe} {...(mode==='textured'&&faceShown.has(index)?{transparent:true,depthWrite:false}:mode==='textured'&&textures[material]?sourceAlphaLook(materials?.[material],textureAlphaKind(textures[material])):{})}/>}</mesh>;})}
    {showBones&&<lineSegments geometry={skeleton} renderOrder={2}><lineBasicMaterial color={view.ink('#c5d3de')} depthTest={false} transparent opacity={.75}/></lineSegments>}
    <gridHelper args={[span*2,20,view.grid[0],view.grid[1]]} position={[center.x,center.y,floor??scene.metadata.bounds.min[2]]} rotation={[Math.PI/2,0,0]}/>
  </>;
}
class ViewportBoundary extends Component<{children:ReactNode},{message:string|null}>{
  state:{message:string|null}={message:null};
  static getDerivedStateFromError(error:Error){return{message:error.message};}
  render(){return this.state.message?<div className="empty-state"><h2>{t('3D preview could not render')}</h2><p>{this.state.message}</p></div>:this.props.children;}
}
/** `floor`: the grid's height (the game's floor, 0, for a prepared model); the lowest point otherwise. */
/** `shading`/`onShading`/`shared`: the Physics page's character preview holds the shading choice and the
 * loaded textures (shared with the movement view); elsewhere the view keeps its own, Solid first. */
/** `labels`: optional labels on the model, placed at their bones' rest positions (Physics page). */
/** `onPick` / `only` / `marked` / `frame`: the Appearance page picks a material by clicking the
 * model, draws one material alone, marks the chosen one and frames the head; absent, nothing changes. */
export default function Viewport({scene,project,disabled=false,floor,shading,onShading,shared,labels,toolbarSlot,footSlot,onPick,only,marked,frame,gameSides=false,showLabels:heldLabels,onShowLabels,framed=false}:{/** The studio viewer frame (opt-in): the checks, buttons and look in a Show column inside the view's right edge, the notes in `footSlot`; `toolbarSlot` is then not used. Absent, the view is as before. */framed?:boolean;/** The labels' tick held by the caller (one choice for Still and Movement); absent, this view keeps its own. */showLabels?:boolean;onShowLabels?:(shown:boolean)=>void;scene:PreviewScene;/** Draw textured and solid surfaces from the front only, as the game does (`surfaceSide`; the Physics & preview page). */gameSides?:boolean;project?:Project;disabled?:boolean;floor?:number;shading?:string;onShading?:(mode:string)=>void;shared?:TextureState;labels?:ModelLabelSet|null;/** A view card's bar and footer (Physics page): the toolbar and the notes go there. */toolbarSlot?:HTMLElement|null;footSlot?:HTMLElement|null;onPick?:(material:string)=>void;only?:string|null;marked?:string|null;frame?:ViewFrame|null}){
  const t=useT(),stage=useViewStage();
  const pick=useMemo<PickOptions|undefined>(()=>onPick||only||marked?{onPick,only,marked}:undefined,[onPick,only,marked]);
  const [wireframe,setWireframe]=useState(false),[showBones,setShowBones]=useState(false),[reset,setReset]=useState(0),[selected,setSelected]=useState<number|null>(null);
  // Labels with a tick box of their own (`ModelLabelSet.toggle`) are drawn while it is ticked; it starts ticked.
  const [ownLabels,setOwnLabels]=useState(true);
  const showLabels=heldLabels??ownLabels,setShowLabels=(shown:boolean)=>{if(heldLabels===undefined)setOwnLabels(shown);onShowLabels?.(shown);};const drawn=labels&&(showLabels||!labels.toggle)?labels:null;
  const [hidden,setHidden]=useState<Set<number>>(new Set());const generation=useRef(0);
  const [ownMode,setOwnMode]=useState('solid'),[bone,setBone]=useState(''),[ownTextures,setTextures]=useState<Record<string,Texture>>({}),[textureError,setTextureError]=useState(''),[textureFailures,setTextureFailures]=useState<TextureFailure[]>([]),[loading,setLoading]=useState(false);
  const bones=useMemo(()=>[...new Set(scene.metadata.meshes.flatMap(mesh=>mesh.skin?.joint_names??[]))].sort(),[scene]);
  const mode=shading??ownMode,setMode=(next:string)=>{if(onShading)onShading(next);else setOwnMode(next);};
  const textures=shared?shared.textures:ownTextures;
  const faceHidden=useMemo(()=>new Set(project?scene.metadata.meshes.flatMap((mesh,index)=>hiddenFaceLayer(project,mesh.material)?[index]:[]):[]),[scene,project]);
  const faceShown=useMemo(()=>new Set(project?scene.metadata.meshes.flatMap((mesh,index)=>shownFaceLayer(project,mesh.material)?[index]:[]):[]),[scene,project]);
  // The shared texture store owns (and disposes) loaded textures; this view never does.
  useEffect(()=>{generation.current++;setTextures({});setTextureError('');setTextureFailures([]);setBone('');setOwnMode('solid');setHidden(new Set());return()=>{generation.current++;};},[scene]);
  async function loadTextures(){if(!project)return;const version=generation.current;setLoading(true);setTextureError('');setTextureFailures([]);try{const result=await refreshTextures(project.id,textureRequests(project,scene.metadata.meshes.map(mesh=>mesh.material)),undefined,()=>version!==generation.current);if(!result||version!==generation.current)return;const {textures:loaded,failures}=result;setTextures(loaded);setMode('textured');setTextureFailures(failures);setTextureError(failures.map(failureDetail).join('\n')||(!Object.keys(loaded).length?NO_TEXTURES:''));}finally{if(version===generation.current)setLoading(false);}}
  const mesh=selected!==null?scene.metadata.meshes[selected]:null;
  const layer=useLabelLayer();
  const anchors=useMemo(()=>labels?restAnchors(labels.items,new Map(scene.metadata.bones.map(bone=>[bone.name,bone.position]))):null,[labels,scene]);
  const toolbar=<div className={toolbarSlot?'viewport-toolbar studio-view-tools':'viewport-toolbar'}><span className="muted">{floor!==undefined?t('Bind / rest pose · grid at the game’s floor'):t('Bind / rest pose')}</span><select aria-label={t('Preview shading')} value={mode} onChange={event=>setMode(event.target.value)}><option value="solid">{t('Solid')}</option><option value="textured">{shared?t('Textures'):t('Mapped textures')}</option><option value="weights" disabled={!bones.length}>{t('Skin weights')}</option></select><div className="row"><Check label={t('Skeleton')} value={showBones} onChange={setShowBones} disabled={false}/><Check label={t('Wireframe')} value={wireframe} onChange={setWireframe} disabled={false}/>{labels?.toggle&&<Check label={labels.toggle} value={showLabels} onChange={setShowLabels} disabled={false}/>}<button onClick={()=>setReset(value=>value+1)}>{t('Reset view')}</button><button disabled={!hidden.size} onClick={()=>setHidden(new Set())}>{t('Show all meshes')}</button></div></div>;
  const inspect=<div className="editor-fields"><SelectField label={t('Inspect mesh')} value={selected===null?'':String(selected)} values={[["",t('Choose a mesh…')],...scene.metadata.meshes.map((mesh,index)=>[String(index),hidden.has(index)?t('{name} (hidden)',{name:mesh.name}):mesh.name] as const)]} onChange={value=>setSelected(value===''?null:Number(value))} disabled={false}/></div>;
  const notes=<>{mode==='textured'&&(shared?<div className="editor-fields">{shared.status==='loading'?<p className="hint" role="status">{t('Loading textures…')}</p>:shared.message&&<TextureNote message={shared.message} failures={shared.failures}/>}<p className="hint">{t('Colours from your assigned base-color images (and your colour edits), limited to 1024 px. The game’s lighting, shaders and normal maps differ.')}</p></div>:<div className="editor-fields"><button disabled={disabled||loading} onClick={()=>void loadTextures()}>{loading?t('Loading assigned images…'):t('Load assigned color images')}</button>{textureError&&<TextureNote message={textureError} failures={textureFailures}/>}<p className="hint">{t('Assigned color images, limited to 1024 px for preview. Native shader and normal-map appearance can differ.')}</p></div>)}<p className="hint">{t('Drag to orbit · Right-drag to pan · Scroll to zoom. This view does not reproduce Deadlock shaders, animation graphs, or cloth simulation.')}</p></>;
  const more=<>{inspect}<details className="technical"><summary>{t('Preview details and warnings')}</summary>{scene.metadata.warnings.map((warning,index)=><p className="hint" key={index}>{warning}</p>)}<dl><dt>{t('Source')}</dt><dd className="mono path">{scene.metadata.source}</dd><dt>{t('Snapshot hash')}</dt><dd className="mono path">{scene.metadata.source_sha256}</dd></dl></details></>;
  // In a view card (Physics page) the toolbar joins the card's bar and the notes, the mesh list and
  // the details go to its footer, so the 3D view keeps its height; elsewhere the layout is as before.
  // The viewer frame of the studio design (opt-in, `framed`): the view's checks, buttons and look sit
  // in a Show column inside the stage's right edge; the notes go to the card's footer as above.
  if(framed){
    const weights=mode==='weights'&&<div className="editor-fields view-framed-weights"><SelectField label={t('Weight bone')} value={bone} values={[["",t('Choose a joint…')],...bones.map(name=>[name,name] as const)]} onChange={setBone} disabled={false}/><p className="hint">{t('Blue: zero influence · Red: full influence. Uses the source weights without normalization.')}</p></div>;
    const show=<ViewerShow label={t('Show')}>
      <Check label={t('Skeleton')} value={showBones} onChange={setShowBones} disabled={false}/>
      <Check label={t('Wireframe')} value={wireframe} onChange={setWireframe} disabled={false}/>
      {labels?.toggle&&<Check label={labels.toggle} value={showLabels} onChange={setShowLabels} disabled={false}/>}
      <button type="button" onClick={()=>setReset(value=>value+1)}>{t('Reset view')}</button>
      <button type="button" disabled={!hidden.size} onClick={()=>setHidden(new Set())}>{t('Show all meshes')}</button>
      <span className="studio-viewer-label view-framed-sub">{t('Look')}</span>
      <select className="view-framed-look" aria-label={t('Preview shading')} value={mode} onChange={event=>setMode(event.target.value)}><option value="solid">{t('Solid')}</option><option value="textured">{shared?t('Textures'):t('Mapped textures')}</option><option value="weights" disabled={!bones.length}>{t('Skin weights')}</option></select>
      {weights}
    </ViewerShow>;
    const below=<>{mesh&&<div className="mesh-inspector"><strong>{mesh.name}</strong><span>{tp(mesh.vertex_count,{other:'{count} vertices'},{count:mesh.vertex_count.toLocaleString()})} · {tpc('mesh',mesh.index_count/3,{other:'{count} triangles'},{count:(mesh.index_count/3).toLocaleString()})}</span><span className="mono path">{mesh.material}</span><button onClick={()=>setHidden(current=>{const next=new Set(current);if(next.has(selected!))next.delete(selected!);else next.add(selected!);return next;})}>{hidden.has(selected!)?t('Show mesh'):t('Hide mesh')}</button><button className="tertiary" onClick={()=>setSelected(null)}>{t('Clear selection')}</button></div>}</>;
    const foot=<>{notes}<details className="technical viewport-more"><summary>{t('Inspect a mesh and preview details')}</summary>{more}</details></>;
    return <div className="preview-shell view-framed"><StudioViewer show={show}><div className="viewport" {...stage}><ViewportBoundary key={`${scene.metadata.source_sha256}:${mode}`}><Canvas frameloop="demand" dpr={[1,1.5]} gl={{antialias:true}} camera={{position:[2,-4,2],up:[0,0,1],fov:45}} fallback={<div className="empty-state">{t('A WebGL 2 capable graphics driver is required for this preview.')}</div>}><Model gameSides={gameSides} materials={project?.materials} scene={scene} wireframe={wireframe} showBones={showBones} selected={selected} select={setSelected} mode={mode} bone={bone} textures={textures} hidden={hidden} faceHidden={faceHidden} faceShown={faceShown} floor={floor} pick={pick}/><Controls scene={scene} reset={reset} frame={frame}/>{drawn&&anchors&&<ModelLabelTracker layer={layer} ids={drawn.items.map(item=>item.id)} anchor={(id,out)=>{const at=anchors.get(id);if(!at)return false;out.copy(at);return true;}}/>}</Canvas></ViewportBoundary>{drawn&&<ModelLabels layer={layer} set={drawn}/>}<span className="view-framed-pose">{floor!==undefined?t('Bind / rest pose · grid at the game’s floor'):t('Bind / rest pose')}</span></div></StudioViewer>{below}{footSlot?createPortal(foot,footSlot):foot}</div>;
  }
  if(toolbarSlot)return <div className="preview-shell"><div className="viewport" {...stage}><ViewportBoundary key={`${scene.metadata.source_sha256}:${mode}`}><Canvas frameloop="demand" dpr={[1,1.5]} gl={{antialias:true}} camera={{position:[2,-4,2],up:[0,0,1],fov:45}} fallback={<div className="empty-state">{t('A WebGL 2 capable graphics driver is required for this preview.')}</div>}><Model gameSides={gameSides} materials={project?.materials} scene={scene} wireframe={wireframe} showBones={showBones} selected={selected} select={setSelected} mode={mode} bone={bone} textures={textures} hidden={hidden} faceHidden={faceHidden} faceShown={faceShown} floor={floor} pick={pick}/><Controls scene={scene} reset={reset} frame={frame}/>{drawn&&anchors&&<ModelLabelTracker layer={layer} ids={drawn.items.map(item=>item.id)} anchor={(id,out)=>{const at=anchors.get(id);if(!at)return false;out.copy(at);return true;}}/>}</Canvas></ViewportBoundary>{drawn&&<ModelLabels layer={layer} set={drawn}/>}</div>{createPortal(toolbar,toolbarSlot)}{mode==='weights'&&<div className="editor-fields"><SelectField label={t('Weight bone')} value={bone} values={[["",t('Choose a joint…')],...bones.map(name=>[name,name] as const)]} onChange={setBone} disabled={false}/><p className="hint">{t('Blue: zero influence · Red: full influence. Uses the source weights without normalization.')}</p></div>}{mesh&&<div className="mesh-inspector"><strong>{mesh.name}</strong><span>{tp(mesh.vertex_count,{other:'{count} vertices'},{count:mesh.vertex_count.toLocaleString()})} · {tpc('mesh',mesh.index_count/3,{other:'{count} triangles'},{count:(mesh.index_count/3).toLocaleString()})}</span><span className="mono path">{mesh.material}</span><button onClick={()=>setHidden(current=>{const next=new Set(current);if(next.has(selected!))next.delete(selected!);else next.add(selected!);return next;})}>{hidden.has(selected!)?t('Show mesh'):t('Hide mesh')}</button><button className="tertiary" onClick={()=>setSelected(null)}>{t('Clear selection')}</button></div>}{footSlot?createPortal(<>{notes}<details className="technical viewport-more"><summary>{t('Inspect a mesh and preview details')}</summary>{more}</details></>,footSlot):<>{notes}{more}</>}</div>;
  return <div className="preview-shell"><div className="viewport" {...stage}><ViewportBoundary key={`${scene.metadata.source_sha256}:${mode}`}><Canvas frameloop="demand" dpr={[1,1.5]} gl={{antialias:true}} camera={{position:[2,-4,2],up:[0,0,1],fov:45}} fallback={<div className="empty-state">{t('A WebGL 2 capable graphics driver is required for this preview.')}</div>}><Model gameSides={gameSides} materials={project?.materials} scene={scene} wireframe={wireframe} showBones={showBones} selected={selected} select={setSelected} mode={mode} bone={bone} textures={textures} hidden={hidden} faceHidden={faceHidden} faceShown={faceShown} floor={floor} pick={pick}/><Controls scene={scene} reset={reset} frame={frame}/>{drawn&&anchors&&<ModelLabelTracker layer={layer} ids={drawn.items.map(item=>item.id)} anchor={(id,out)=>{const at=anchors.get(id);if(!at)return false;out.copy(at);return true;}}/>}</Canvas></ViewportBoundary>{drawn&&<ModelLabels layer={layer} set={drawn}/>}</div>{toolbar}{inspect}{mode==='weights'&&<div className="editor-fields"><SelectField label={t('Weight bone')} value={bone} values={[["",t('Choose a joint…')],...bones.map(name=>[name,name] as const)]} onChange={setBone} disabled={false}/><p className="hint">{t('Blue: zero influence · Red: full influence. Uses the source weights without normalization.')}</p></div>}{mode==='textured'&&(shared?<div className="editor-fields">{shared.status==='loading'?<p className="hint" role="status">{t('Loading textures…')}</p>:shared.message&&<TextureNote message={shared.message} failures={shared.failures}/>}<p className="hint">{t('Colours from your assigned base-color images (and your colour edits), limited to 1024 px. The game’s lighting, shaders and normal maps differ.')}</p></div>:<div className="editor-fields"><button disabled={disabled||loading} onClick={()=>void loadTextures()}>{loading?t('Loading assigned images…'):t('Load assigned color images')}</button>{textureError&&<TextureNote message={textureError} failures={textureFailures}/>}<p className="hint">{t('Assigned color images, limited to 1024 px for preview. Native shader and normal-map appearance can differ.')}</p></div>)}{mesh&&<div className="mesh-inspector"><strong>{mesh.name}</strong><span>{tp(mesh.vertex_count,{other:'{count} vertices'},{count:mesh.vertex_count.toLocaleString()})} · {tpc('mesh',mesh.index_count/3,{other:'{count} triangles'},{count:(mesh.index_count/3).toLocaleString()})}</span><span className="mono path">{mesh.material}</span><button onClick={()=>setHidden(current=>{const next=new Set(current);if(next.has(selected!))next.delete(selected!);else next.add(selected!);return next;})}>{hidden.has(selected!)?t('Show mesh'):t('Hide mesh')}</button><button className="tertiary" onClick={()=>setSelected(null)}>{t('Clear selection')}</button></div>}<p className="hint">{t('Drag to orbit · Right-drag to pan · Scroll to zoom. This view does not reproduce Deadlock shaders, animation graphs, or cloth simulation.')}</p><details className="technical"><summary>{t('Preview details and warnings')}</summary>{scene.metadata.warnings.map((warning,index)=><p className="hint" key={index}>{warning}</p>)}<dl><dt>{t('Source')}</dt><dd className="mono path">{scene.metadata.source}</dd><dt>{t('Snapshot hash')}</dt><dd className="mono path">{scene.metadata.source_sha256}</dd></dl></details></div>;
}
