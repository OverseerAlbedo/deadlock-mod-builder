import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { Canvas, useFrame, useThree } from '@react-three/fiber';
import { AnimationMixer, Box3, Group, LoopRepeat, Material, Mesh, MeshStandardMaterial, SkeletonHelper, Vector3, type AnimationAction, type Texture } from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import type { GLTF } from 'three/examples/jsm/loaders/GLTFLoader.js';
import { exactGltfLoader } from './skinning';
import type { GltfPreview } from './gltf-packet';
import { Check, SelectField } from '../components/CustomizationPages';
import { PreviewBoundary } from './PreviewBoundary';
import { tp, useT } from '../i18n';
import { useViewStage } from '../theme/ViewBackdrop';
import { StudioViewer, ViewerShow } from '../studio/StudioViewer';
import './viewerFrame.css';
import { faceBox, frontView, headJoints, shapeOverrides, VIEW_FOV, type ShapeKeyView } from './shapeView';
// i18n-area: preview

export function disposeGltf(gltf:GLTF){const materials=new Set<Material>(),textures=new Set<Texture>();gltf.scene.traverse(object=>{if(object instanceof Mesh){object.geometry.dispose();for(const material of Array.isArray(object.material)?object.material:[object.material]){materials.add(material);for(const value of Object.values(material))if(value&&typeof value==='object'&&'isTexture' in value&&value.isTexture)textures.add(value as Texture);}}});materials.forEach(material=>material.dispose());textures.forEach(texture=>texture.dispose());}
/** `front`: the camera looks at the box from the front (+Z), as the Shape keys tab frames the face or the body. */
function Controls({bounds,reset,front=false}:{bounds:Box3;reset:number;front?:boolean}){
  const {camera,gl,invalidate}=useThree();
  useEffect(()=>{const controls=new OrbitControls(camera,gl.domElement);const center=bounds.getCenter(new Vector3()),size=bounds.getSize(new Vector3()).length();controls.target.copy(center);camera.position.copy(center).add(front?new Vector3(0,0,frontView(bounds).distance):new Vector3(size*.85,size*.4,size*.85));camera.near=Math.max(size/10000,.001);camera.far=Math.max(size*100,100);if('updateProjectionMatrix' in camera)camera.updateProjectionMatrix();controls.update();controls.addEventListener('change',()=>invalidate());invalidate();return()=>controls.dispose();},[bounds,camera,gl,invalidate,reset,front]);return null;
}
function AnimatedScene({gltf,clip,playing,rate,seek,morphs,skeleton,wireframe,timeChanged,select,hidden}:{gltf:GLTF;clip:number;playing:boolean;rate:number;seek:{time:number;revision:number};morphs:Record<string,Record<number,number>>;skeleton:boolean;wireframe:boolean;timeChanged:(time:number)=>void;select:(mesh:Mesh|null)=>void;hidden:Set<string>}){
  const {invalidate}=useThree();const mixer=useMemo(()=>new AnimationMixer(gltf.scene),[gltf]);const action=useRef<AnimationAction|null>(null),elapsed=useRef(0);
  const helper=useMemo(()=>new SkeletonHelper(gltf.scene),[gltf]);
  const meshes=useMemo(()=>{const values:Mesh[]=[];gltf.scene.traverse(object=>{if(object instanceof Mesh)values.push(object);});return values;},[gltf]);
  const underlying=useMemo(()=>new Map(meshes.map(mesh=>[mesh.uuid,mesh.morphTargetInfluences?[...mesh.morphTargetInfluences]:[]])),[meshes]);
  function restoreMorphs(){for(const mesh of meshes)if(mesh.morphTargetInfluences){const values=underlying.get(mesh.uuid)??[];mesh.morphTargetInfluences.splice(0,mesh.morphTargetInfluences.length,...values);}}
  function captureMorphs(){for(const mesh of meshes)if(mesh.morphTargetInfluences)underlying.set(mesh.uuid,[...mesh.morphTargetInfluences]);}
  function overrides(){for(const mesh of meshes){const values=morphs[mesh.userData.dmbMorphGroup??mesh.uuid];if(values&&mesh.morphTargetInfluences)for(const [index,value] of Object.entries(values))mesh.morphTargetInfluences[Number(index)]=value;}}
  useEffect(()=>{restoreMorphs();mixer.stopAllAction();action.current=clip>=0&&gltf.animations[clip]?mixer.clipAction(gltf.animations[clip]).reset().setLoop(LoopRepeat,Infinity).play():null;mixer.setTime(0);captureMorphs();overrides();timeChanged(0);invalidate();return()=>{mixer.stopAllAction();mixer.uncacheRoot(gltf.scene);};},[clip,gltf,mixer,invalidate]);
  useEffect(()=>{restoreMorphs();mixer.setTime(seek.time);captureMorphs();overrides();gltf.scene.updateMatrixWorld(true);invalidate();},[seek,mixer,gltf,invalidate]);
  useEffect(()=>{restoreMorphs();overrides();gltf.scene.updateMatrixWorld(true);invalidate();},[morphs,invalidate,underlying,gltf]);
  useEffect(()=>{for(const mesh of meshes)mesh.visible=!hidden.has(mesh.uuid);invalidate();},[hidden,meshes,invalidate]);
  useEffect(()=>{for(const mesh of meshes)for(const material of Array.isArray(mesh.material)?mesh.material:[mesh.material])if(material instanceof MeshStandardMaterial){material.wireframe=wireframe;}invalidate();},[wireframe,meshes,invalidate]);
  useEffect(()=>()=>{helper.geometry.dispose();(helper.material as Material).dispose();},[helper]);
  useFrame((_,delta)=>{if(playing&&action.current){restoreMorphs();mixer.update(Math.min(delta,.1)*rate);captureMorphs();overrides();elapsed.current+=delta;if(elapsed.current>.1){elapsed.current=0;timeChanged(action.current.time);}}});
  return <><primitive object={gltf.scene} onClick={(event:{stopPropagation:()=>void;object:unknown})=>{event.stopPropagation();select(event.object instanceof Mesh?event.object:null);}}/>{skeleton&&<primitive object={helper}/>}</>;
}
/** `shapes` (Prepare model → Shape keys): the page sets every key's weight and the framing, and
 * the view shows only the stage with `overlay` on it (its own tools and expression sliders hide). */
export default function GltfViewport({preview,shapes,overlay,framed:inFrame=false}:{preview:GltfPreview;shapes?:ShapeKeyView;overlay?:ReactNode;
  /** The studio viewer frame (opt-in): the view's checks and buttons in a Show column inside the stage's
   * right edge, the animation, mesh and notes under the view, as the Joint check and Result views. */framed?:boolean}){
  const t=useT(),stage=useViewStage();
  const[hidden,setHidden]=useState<Set<string>>(new Set());
  const[gltf,setGltf]=useState<GLTF|null>(null),[error,setError]=useState(''),[playing,setPlaying]=useState(false),[clip,setClip]=useState(-1),[rate,setRate]=useState(1),[time,setTime]=useState(0),[seek,setSeek]=useState({time:0,revision:0}),[reset,setReset]=useState(0),[skeleton,setSkeleton]=useState(false),[wireframe,setWireframe]=useState(false),[selected,setSelected]=useState<Mesh|null>(null),[morphs,setMorphs]=useState<Record<string,Record<number,number>>>({});
  useEffect(()=>{let disposed=false,loaded:GLTF|null=null;const exact=exactGltfLoader();setGltf(null);setError('');setSelected(null);setHidden(new Set());setMorphs({});setClip(-1);setPlaying(false);
    void exact.loader.parseAsync(preview.glb,'').then(value=>{loaded=value;if(disposed){disposeGltf(value);exact.dispose();return;}
      value.scene.traverse(object=>{if(object instanceof Mesh){const association=value.parser.associations.get(object);let node=object.parent;let index=association?.nodes;while(index===undefined&&node){index=value.parser.associations.get(node)?.nodes;node=node.parent;}const group=index!==undefined?`node-${index}`:object.parent?.uuid??object.uuid;object.userData.dmbMorphGroup=group;
        // The node's own name (three.js changes names: spaces, dots and slashes): the mesh of `<mesh>/<key>`.
        object.userData.dmbNodeName=index!==undefined?value.parser.json.nodes?.[index]?.name??'':'';}});setGltf(value);
    }).catch(cause=>{if(!disposed)setError(cause instanceof Error?cause.message:String(cause));});
    return()=>{disposed=true;setPlaying(false);if(loaded)disposeGltf(loaded);exact.dispose();};
  },[preview]);
  const bounds=useMemo(()=>gltf?new Box3().setFromObject(gltf.scene):null,[gltf]);
  const meshList=useMemo(()=>{const values:Mesh[]=[];gltf?.scene.traverse(object=>{if(object instanceof Mesh)values.push(object);});return values;},[gltf]);
  const duration=clip>=0&&gltf?gltf.animations[clip]?.duration??0:0;
  const groups=useMemo(()=>{const rows=new Map<string,{name:string;node:string;dictionary:Record<string,number>;weights:number[]}>();gltf?.scene.traverse(object=>{if(object instanceof Mesh&&object.morphTargetDictionary&&object.morphTargetInfluences){const key=object.userData.dmbMorphGroup??object.uuid;if(!rows.has(key))rows.set(key,{name:object.parent instanceof Group?object.parent.name||object.name:object.name,node:object.userData.dmbNodeName??'',dictionary:object.morphTargetDictionary,weights:[...object.morphTargetInfluences]});}});return [...rows.entries()];},[gltf]);
  // The page's weights replace the technical sliders' overrides while it drives the keys.
  const weights=shapes?.weights;
  const driven=useMemo(()=>shapes?shapeOverrides(groups.map(([id,group])=>({id,node:group.node,dictionary:group.dictionary})),weights??null):null,[shapes!==undefined,groups,weights]);// eslint-disable-line react-hooks/exhaustive-deps
  // Face: the head role's bone, found by its node's own name, and the joints it carries (the eyes,
  // the head's tip), so the face is framed also when the bone sits low at the neck.
  const head=useMemo(()=>{if(!gltf||!shapes?.head)return null;const nodes=gltf.parser.json.nodes??[];let found:{at:Vector3;joints:Vector3[]}|null=null;gltf.scene.updateMatrixWorld(true);gltf.scene.traverse(object=>{const index=gltf.parser.associations.get(object)?.nodes;if(!found&&index!==undefined&&nodes[index]?.name===shapes.head)found={at:object.getWorldPosition(new Vector3()),joints:headJoints(object)};});return found as {at:Vector3;joints:Vector3[]}|null;},[gltf,shapes?.head]);// eslint-disable-line react-hooks/exhaustive-deps
  const framed=useMemo(()=>bounds&&shapes?.frame==='face'?faceBox(bounds,head?.at??null,head?.joints):bounds,[bounds,shapes?.frame,head]);
  if(error)return <p role="alert">{t('Source preview could not be rendered: {error}',{error})}</p>;
  if(!gltf||!bounds||!framed)return <p className="quiet-empty">{t('Loading validated source geometry and animation…')}</p>;
  const canvas=<PreviewBoundary><div className="viewport" {...stage}><Canvas camera={{fov:VIEW_FOV,up:[0,1,0]}} dpr={[1,1.5]} frameloop={playing?'always':'demand'} onPointerMissed={()=>setSelected(null)}><ambientLight intensity={1.5}/><directionalLight position={[6,10,8]} intensity={2}/><directionalLight position={[-6,4,-8]} intensity={.7}/><Controls bounds={framed} reset={reset} front={Boolean(shapes)}/><AnimatedScene gltf={gltf} clip={clip} playing={playing} rate={rate} seek={seek} morphs={driven??morphs} skeleton={skeleton} wireframe={wireframe} timeChanged={setTime} select={setSelected} hidden={hidden}/></Canvas>{overlay}</div></PreviewBoundary>;
  if(shapes)return <div className="preview-shell shape-keys-view">{canvas}</div>;
  const toolbar=inFrame?<ViewerShow label={t('Show')} hint={[t('Orbit · drag / Zoom · scroll / Pan · right drag')]}><Check label={t('Skeleton')} value={skeleton} onChange={setSkeleton} disabled={false}/><Check label={t('Wireframe')} value={wireframe} onChange={setWireframe} disabled={false}/><button onClick={()=>setReset(value=>value+1)}>{t('Reset view')}</button><button disabled={!hidden.size} onClick={()=>setHidden(new Set())}>{t('Show all meshes')}</button></ViewerShow>
    :<div className="viewport-toolbar"><div className="row"><button onClick={()=>setReset(value=>value+1)}>{t('Reset view')}</button><button disabled={!hidden.size} onClick={()=>setHidden(new Set())}>{t('Show all meshes')}</button><Check label={t('Skeleton')} value={skeleton} onChange={setSkeleton} disabled={false}/><Check label={t('Wireframe')} value={wireframe} onChange={setWireframe} disabled={false}/></div><span className="hint">{t('Orbit · drag / Zoom · scroll / Pan · right drag')}</span></div>;
  const rest=<>
    <div className="animation-toolbar"><SelectField label={t('Source animation')} value={String(clip)} values={[["-1",t('Rest pose')],...gltf.animations.map((animation,index)=>[String(index),animation.name||t('Animation {index}',{index:index+1})] as const)]} disabled={false} onChange={value=>{setClip(Number(value));setPlaying(false);setMorphs({});}}/><div className="row"><button disabled={clip<0||duration<=0} onClick={()=>setPlaying(!playing)}>{playing?t('Pause'):t('Play')}</button><button disabled={clip<0} onClick={()=>{setPlaying(false);setTime(0);setSeek(value=>({time:0,revision:value.revision+1}));}}>{t('Restart')}</button><select aria-label={t('Animation speed')} value={rate} onChange={event=>setRate(Number(event.target.value))}>{[.25,.5,1,1.5,2].map(value=><option key={value} value={value}>{value}×</option>)}</select><span className="mono">{time.toFixed(2)} / {duration.toFixed(2)} s</span></div><input aria-label={t('Animation timeline')} type="range" min={0} max={Math.max(duration,.01)} step={.001} value={Math.min(time,duration)} disabled={clip<0||duration<=0} onChange={event=>{const value=Number(event.target.value);setPlaying(false);setTime(value);setSeek(previous=>({time:value,revision:previous.revision+1}));}}/></div>
    <div className="editor-fields"><SelectField label={t('Inspect mesh')} value={selected?.uuid??''} values={[["",t('Choose a mesh…')],...meshList.map(mesh=>[mesh.uuid,hidden.has(mesh.uuid)?t('{name} (hidden)',{name:mesh.name||t('Unnamed mesh')}):mesh.name||t('Unnamed mesh')] as const)]} onChange={id=>setSelected(meshList.find(mesh=>mesh.uuid===id)??null)} disabled={false}/></div>
    {selected&&<div className="mesh-inspector"><strong>{selected.name||t('Selected mesh')}</strong><span>{tp(selected.geometry.getAttribute('position').count,{other:'{count} vertices'},{count:selected.geometry.getAttribute('position').count.toLocaleString()})}</span><button onClick={()=>setHidden(current=>{const next=new Set(current);if(next.has(selected.uuid))next.delete(selected.uuid);else next.add(selected.uuid);return next;})}>{hidden.has(selected.uuid)?t('Show mesh'):t('Hide mesh')}</button><button className="tertiary" onClick={()=>setSelected(null)}>{t('Close')}</button></div>}
    {groups.length>0&&<details className="technical"><summary>{t('Preview expressions')}</summary><button onClick={()=>setMorphs({})}>{t('Clear expression overrides')}</button>{groups.map(([id,group])=><div key={id}><h3>{group.name||t('Morph target group')}</h3>{Object.entries(group.dictionary).map(([name,index])=><label className="morph-control" key={name}><span>{name}</span><input type="range" min={0} max={1} step={.01} value={morphs[id]?.[index]??group.weights[index]??0} onChange={event=>setMorphs(values=>({...values,[id]:{...values[id],[index]:Number(event.target.value)}}))}/><output>{(morphs[id]?.[index]??group.weights[index]??0).toFixed(2)}</output></label>)}</div>)}</details>}
    <p className="hint">{t('Source animation and expressions only. This preview does not run game animation graphs or compiled cloth simulation. Preview controls do not change the build inputs.')}</p>{preview.metadata.warnings.length>0&&<details className="technical"><summary>{t('Preview notes')}</summary><ul>{preview.metadata.warnings.map((warning,index)=><li key={index}>{warning}</li>)}</ul></details>}
  </>;
  return <div className={inFrame?'preview-shell view-framed gltf-framed':'preview-shell'}>{inFrame?<StudioViewer show={toolbar}>{canvas}</StudioViewer>:<>{canvas}{toolbar}</>}{inFrame?<div className="gltf-dock">{rest}</div>:rest}</div>;
}
