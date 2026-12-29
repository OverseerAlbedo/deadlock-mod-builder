// i18n-area: prepare
import { useEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { m, tc, useT } from '../i18n';
import { useViewColors, useViewStage, ViewLookButton } from '../theme/ViewBackdrop';
import { Canvas, useFrame, useThree } from '@react-three/fiber';
import { Box3, BufferAttribute, BufferGeometry, DoubleSide, Matrix4, NotEqualStencilFunc, PerspectiveCamera, Quaternion, ReplaceStencilOp, Vector3 } from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import { PreviewBoundary } from '../preview/PreviewBoundary';
import { nextSentence, type Hand, type Shape, type Vec3, type WeaponFit, type WeaponHandPreview, type WeaponPreview } from './models';
import { adjustments, type PreviewShapes } from './gun';
import { GunHandles, handleSpots, type HandleSpots, type WeaponHandles } from './GunHandles';
import { arrowScale, closeFrame, GUN_ARROW, gunAngle, gunFrameAround, lengthAlong, TAG_ROOM } from './gunView';

type View='angle'|'front'|'side'|'top';
type Zoom='guns'|'hand'|'body';
type Pose='held'|'rest';
/** Camera directions in hero model space: heroes face +X with +Z up, the right hand at -Y. */
const VIEWS:[View,string,Vec3][]=[['angle',m('Angled'),[1,-.75,.45]],['front',m('Front'),[1,0,.12]],['side',m('Side'),[0,-1,.12]],['top',m('Top'),[0,0,1]]];
const COLORS:Record<Hand,string>={right:'#ffb02e',left:'#4fd1c5'};
/** The three moves' colours (Forward, Up, Right), as the dock's pads show them. */
const AXIS_COLORS=['#ff6159','#f3c331','#4f9dff'] as const;

function cloud(points:Vec3[]){const geometry=new BufferGeometry();geometry.setAttribute('position',new BufferAttribute(new Float32Array(points.flat()),3));geometry.computeBoundingBox();return geometry;}
/** A solid mesh, placed by a fit matrix (row-major 4×4) when one is given. */
function solid(shape:Shape,matrix?:number[][]){
  const geometry=new BufferGeometry();
  geometry.setAttribute('position',new BufferAttribute(new Float32Array(shape.positions),3));
  geometry.setIndex(shape.triangles);
  if(matrix)geometry.applyMatrix4(new Matrix4().fromArray(matrix.flat()).transpose());
  geometry.computeVertexNormals();geometry.computeBoundingBox();
  return geometry;
}
function transform(matrix:number[][],p:Vec3):Vec3{return [0,1,2].map(i=>matrix[i][0]*p[0]+matrix[i][1]*p[1]+matrix[i][2]*p[2]+matrix[i][3]) as Vec3;}
function turn(matrix:number[][],d:Vec3):Vec3{return [0,1,2].map(i=>matrix[i][0]*d[0]+matrix[i][1]*d[1]+matrix[i][2]*d[2]) as Vec3;}
/** Row-major 4×4 product a·b (b first). */
function times(a:number[][],b:number[][]):number[][]{return [0,1,2,3].map(i=>[0,1,2,3].map(j=>a[i][0]*b[0][j]+a[i][1]*b[1][j]+a[i][2]*b[2][j]+a[i][3]*b[3][j]));}
const plus=(a:Vec3,b:Vec3):Vec3=>[a[0]+b[0],a[1]+b[1],a[2]+b[2]];
const scaled=(a:Vec3,s:number):Vec3=>[a[0]*s,a[1]*s,a[2]*s];
/** The three move directions of a fit (`weapon.rs`): the original gun's forward, its up, and right = forward × up. */
function moveAxes(fit:WeaponFit):[Vec3,Vec3,Vec3]{
  const [f,u]=[fit.target.forward,fit.target.up];
  return [f,u,[f[1]*u[2]-f[2]*u[1],f[2]*u[0]-f[0]*u[2],f[0]*u[1]-f[1]*u[0]]];
}
/** Where a move of `inches` along the three axes puts a gun, in the drawn space (`carry`: the holding pose). */
function moveBy(fit:WeaponFit,inches:Vec3,carry?:number[][]):Vec3{
  const axes=moveAxes(fit),rest=plus(plus(scaled(axes[0],inches[0]),scaled(axes[1],inches[1])),scaled(axes[2],inches[2]));
  return carry?turn(carry,rest):rest;
}
/** Frames `bounds` from a view direction (`mirror`: from the hero's left). It frames again only
 * when the view or `frame` changes, so adjusting the gun keeps the camera where you turned it.
 * `aim`: the Angled view's direction and up while the drag handles are shown (`gunAngle`, the gun's up); `points`: framed
 * closely as the camera sees them, instead of the sphere around `bounds`, around `pivot` (your gun's
 * points): the camera looks at the gun's middle and turns around it. */
function Controls({bounds,view,mirror,frame,aim,points,pivot}:{bounds:Box3;view:View;mirror:boolean;frame:string;aim?:{from:Vec3;up:Vec3}|null;points?:Vector3[]|null;pivot?:Vector3[]|null}){
  const {camera,gl,invalidate,size}=useThree();
  const latest=useRef({bounds,aim,points,pivot});latest.current={bounds,aim,points,pivot};
  useEffect(()=>{
    const {bounds,aim,points,pivot}=latest.current,span=Math.max(bounds.getSize(new Vector3()).length(),.01);
    const fov=camera instanceof PerspectiveCamera?camera.fov:40,aspect=size.width/Math.max(size.height,1);
    const [x,y,z]=VIEWS.find(([key])=>key===view)?.[2]??VIEWS[0][2],angled=view==='angle'&&aim,direction:Vec3=angled?aim.from:[x,mirror?-y:y,z];
    // From above, the hero's front is up on the screen; Angled with the handles, the gun's own up.
    const up:Vec3=angled?aim.up:view==='top'?[1,0,0]:[0,0,1];
    const vertical=fov*Math.PI/360,half=Math.min(vertical,Math.atan(Math.tan(vertical)*aspect));
    const {center,distance}=points?gunFrameAround(points,pivot??[],direction,up,fov,aspect):{center:bounds.getCenter(new Vector3()),distance:span*.45/Math.sin(half)};
    camera.up.set(...up);
    camera.position.copy(center).add(new Vector3(...direction).normalize().multiplyScalar(distance));
    camera.near=Math.min(span,distance)/1000;camera.far=Math.max(span,distance)*100;
    if('updateProjectionMatrix' in camera)camera.updateProjectionMatrix();
    const controls=new OrbitControls(camera,gl.domElement);
    controls.target.copy(center);controls.addEventListener('change',()=>invalidate());controls.update();invalidate();
    return()=>controls.dispose();
  },[frame,view,mirror,camera,gl,invalidate,size.width,size.height]);
  return null;
}
/** Puts the handles' 3D points on the screen after every drawn frame (the camera may have turned) and
 * passes their places on when they moved. An arrow seen nearly end-on cannot be dragged. `floor`: the
 * shortest an arrow that can be dragged is drawn, in pixels (the arrows are drawn longer in 3D). */
function Projector({grip,tips,length,floor=0,publish}:{grip:Vec3|null;tips:Vec3[];length:number;floor?:number;publish:(spots:HandleSpots|null)=>void}){
  const {camera,size,invalidate}=useThree();
  const last=useRef('');
  useEffect(()=>{invalidate();},[grip,tips,invalidate]);
  useEffect(()=>()=>publish(null),[]);// eslint-disable-line react-hooks/exhaustive-deps
  useFrame(()=>{
    // The camera's matrices are refreshed only when the frame is drawn, after this: refresh them first.
    camera.updateMatrixWorld();
    const on=(p:Vec3):[number,number]|null=>{const v=new Vector3(...p).project(camera);return v.z>1||v.z<-1?null:[(v.x+1)/2*size.width,(1-v.y)/2*size.height];};
    let spots=grip?handleSpots(on,grip,tips,length,[size.width,size.height]):null;
    const longer=spots&&floor&&grip?arrowScale(spots.perInch,length,floor):1;
    if(grip&&longer>1)spots=handleSpots(on,grip,tips.map(tip=>plus(grip,scaled(plus(tip,scaled(grip,-1)),longer))),length*longer,[size.width,size.height]);
    const key=spots?JSON.stringify([spots.origin,spots.tips,spots.perInch,spots.size].flat(2).map(v=>v===null||v===undefined?null:Math.round((v as number)*10))):'none';
    if(key!==last.current){last.current=key;publish(spots);}
  });
  return null;
}
/** Drawn after the hero's body and the original gun (see the view), so neither covers it. */
function Arrow({from,direction,length,color}:{from:Vec3;direction:Vec3;length:number;color:string}){
  const turn=useMemo(()=>new Quaternion().setFromUnitVectors(new Vector3(0,1,0),new Vector3(...direction).normalize()),[direction]);
  const radius=length*.035,shaft=length*.72;
  return <group position={from} quaternion={turn}>
    <mesh position={[0,shaft/2,0]} renderOrder={3}><cylinderGeometry args={[radius,radius,shaft,10]}/><meshBasicMaterial color={color} transparent/></mesh>
    <mesh position={[0,shaft+length*.14,0]} renderOrder={3}><coneGeometry args={[radius*2.8,length*.28,14]}/><meshBasicMaterial color={color} transparent/></mesh>
  </group>;
}
/** The fire arrows' length as a share of the original gun's length: shorter in the close view of the gun. */
const FIRE_ARROW=.5,FIRE_ARROW_CLOSE=.2;
/** Where the two fire arrows start and end (the original muzzle's, then your gun's), as drawn in the view. */
function fireArrows(fit:WeaponFit,share:number,hand?:number[][],shift?:Vec3){
  const length=Math.max(fit.target.length*share,1e-3);
  const place=(p:Vec3)=>hand?transform(hand,p):p,forward=hand?turn(hand,fit.target.forward):fit.target.forward;
  const original=place(fit.target.muzzle),yours=plus(place(transform(fit.matrix,fit.source.muzzle)),shift??[0,0,0]);
  return {forward,length,original,yours,tips:[plus(original,scaled(forward,length)),plus(yours,scaled(forward,length*.7))]};
}
/** Where shots go: from the original muzzle (grey), and from your gun's muzzle (its colour);
 * `hand` carries both into the holding pose; `shift` moves your gun's arrow with your gun; `share`: their
 * length as a share of the original gun's. */
function FireArrows({fit,color,hand,shift,share=FIRE_ARROW}:{fit:WeaponFit;color:string;hand?:number[][];shift?:Vec3;share?:number}){
  const view=useViewColors();
  const {forward,length,original,yours}=fireArrows(fit,share,hand,shift);
  return <>
    {/* The original muzzle's arrow: a neutral grey, darkened where the backdrop needs it. */}
    <Arrow from={original} direction={forward} length={length} color={view.ink('#adb1b4')}/>
    <Arrow from={yours} direction={forward} length={length*.7} color={view.ink(color)}/>
  </>;
}
/** The hands to draw: both hands of a dual-wield hero, otherwise the one gun. */
function handsOf(preview:WeaponPreview):WeaponHandPreview[]{
  return preview.hands?.length?preview.hands:[{side:'right',fit:preview.fit,fitted:preview.fitted,reference:preview.reference}];
}
/** Your fitted guns as solid shapes (amber, the left gun teal) over the hero's see-through
 * original guns and body, with arrows along the line of fire. Points when an older
 * inspection has no shapes. With a holding pose, everything is shown as the hero holds
 * the gun in game (each gun moves with its hand); Rest shows the hero's rest pose. `foot`: where the
 * line about the arrows goes (the view card's foot, under the pads); without it, under the view. */
export default function WeaponViewport({preview,shapes,focus='right',handles,foot}:{preview:WeaponPreview;shapes?:PreviewShapes;focus?:Hand|'both';handles?:WeaponHandles;foot?:HTMLElement|null}){
  const t=useT(),look=useViewColors(),stage=useViewStage();
  const hands=handsOf(preview),dual=hands.length>1;
  const [view,setView]=useState<View>('angle'),[zoom,setZoom]=useState<Zoom>('hand');
  // A press on the chosen view frames it again (back to its zoom).
  const [again,setAgain]=useState(0);
  const stance=shapes?.stance,[pose,setPose]=useState<Pose>('held'),held=Boolean(stance)&&pose==='held';
  const [spots,setSpots]=useState<HandleSpots|null>(null);
  const scene=useMemo(()=>{
    const guns=hands.map(hand=>{
      const shape=hand.fit?shapes?.guns[hand.side]:undefined,original=shapes?.originals[hand.side];
      const carry=held?stance?.hands[hand.side]??stance?.hands.right:undefined;
      const points=(list:Vec3[])=>cloud(carry?list.map(p=>transform(carry,p)):list);
      return {side:hand.side,fit:hand.fit,carry,
        gun:hand.fit?{geometry:shape?solid(shape,carry?times(carry,hand.fit.matrix):hand.fit.matrix):points(hand.fitted),solid:Boolean(shape)}:null,
        original:{geometry:original?solid(original,carry):points(hand.reference),solid:Boolean(original)}};
    });
    const body=held&&stance?{geometry:solid(stance.body),solid:true}:shapes?.body?{geometry:solid(shapes.body),solid:true}:preview.body?.length?{geometry:cloud(preview.body),solid:false}:null;
    return {guns,body};
  },[preview,shapes,held]);// eslint-disable-line react-hooks/exhaustive-deps
  useEffect(()=>()=>{for(const g of scene.guns){g.gun?.geometry.dispose();g.original.geometry.dispose();}scene.body?.geometry.dispose();},[scene]);
  const solidAll=scene.guns.every(g=>(!g.gun||g.gun.solid)&&g.original.solid);
  // How far each gun is drawn moved: the panel's moves minus the ones the preview already shows.
  const shiftKey=handles?JSON.stringify(scene.guns.map(g=>[adjustments(handles.wanted,g.side).offset,adjustments(handles.drawn,g.side).offset])):'';
  const shifts=useMemo(()=>scene.guns.map(g=>{
    if(!handles||!g.fit)return [0,0,0] as Vec3;
    const wanted=adjustments(handles.wanted,g.side).offset,drawn=adjustments(handles.drawn,g.side).offset;
    return moveBy(g.fit,[wanted[0]-drawn[0],wanted[1]-drawn[1],wanted[2]-drawn[2]],g.carry);
  }),[scene,shiftKey]);// eslint-disable-line react-hooks/exhaustive-deps
  // The handles sit on the grip of the gun they move, as it is drawn now; their arrows are a share of
  // that gun's own length, so they fit in the view that frames it.
  const handleGun=handles?scene.guns.findIndex(g=>g.side===(handles.hand==='left'?'left':'right')&&g.fit):-1;
  const handlePoints=useMemo(()=>{
    const g=scene.guns[handleGun];
    if(!g?.fit)return null;
    const axes=moveAxes(g.fit).map(axis=>g.carry?turn(g.carry,axis):axis);
    const own=g.gun?lengthAlong(g.gun.geometry.getAttribute('position').array,axes[0]):0;
    const length=Math.max(Math.min(g.fit.target.length*.35,own>0?own*GUN_ARROW:Infinity),1e-3);
    const grip=plus(g.carry?transform(g.carry,transform(g.fit.matrix,g.fit.source.grip)):transform(g.fit.matrix,g.fit.source.grip),shifts[handleGun]);
    return {grip,length,axes,tips:axes.map(axis=>plus(grip,scaled(axis,length)))};
  },[scene,handleGun,shifts]);
  // With the drag handles, Gun frames your gun (where it is drawn now), the original gun and the handles closely, from
  // the gun's side, front and above, so a step of the moves can be seen; the hero is drawn only as far as it falls in
  // that frame.
  const close=Boolean(handlePoints)&&zoom==='hand';
  const {bounds,points,pivot}=useMemo(()=>{
    const box=new Box3(),near:Parameters<typeof closeFrame>[0]=[],arrows:Vector3[]=[];
    const add=(geometry:BufferGeometry)=>{if(geometry.boundingBox&&!geometry.boundingBox.isEmpty())box.union(geometry.boundingBox);};
    scene.guns.forEach((g,index)=>{
      if(zoom==='hand'&&focus!=='both'&&g.side!==focus)return;
      // Close: your gun and the original, and the fire arrows' tips, so both arrows stay in the view.
      if(close){if(g.gun&&g.fit){near.push({gun:g.gun.geometry.getAttribute('position').array,shift:shifts[index],original:g.original.geometry.getAttribute('position').array});arrows.push(...fireArrows(g.fit,FIRE_ARROW_CLOSE,g.carry,shifts[index]).tips.map(tip=>new Vector3(...tip)));}}
      else{if(g.gun)add(g.gun.geometry);add(g.original.geometry);}
    });
    // The arrows' tips with room past them for their tags.
    if(close&&handlePoints)arrows.push(new Vector3(...handlePoints.grip),...handlePoints.tips.map(tip=>new Vector3(...plus(handlePoints.grip,scaled(plus(tip,scaled(handlePoints.grip,-1)),1+TAG_ROOM)))));
    const {points,pivot}=closeFrame(near,arrows);
    if(points.length)box.setFromPoints(points);
    if(zoom==='body'&&scene.body)add(scene.body.geometry);
    if(box.isEmpty())box.set(new Vector3(-1,-1,-1),new Vector3(1,1,1));
    // Room around the guns for the hands and arms.
    return {bounds:points.length?box:box.expandByScalar(Math.max(box.getSize(new Vector3()).length()*(zoom==='body'?.04:.12),.01)),points:points.length?points:null,pivot:pivot.length?pivot:null};
  },[scene,zoom,focus,close,shifts,handlePoints]);
  const span=Math.max(bounds.getSize(new Vector3()).length(),.01);
  const aim=handlePoints?{from:gunAngle(handlePoints.axes[0],handlePoints.axes[1],handlePoints.axes[2],handles?.hand==='left'),up:handlePoints.axes[1]}:null;
  const arrows=t("Arrows show where shots go: grey from the original muzzle (shots keep leaving from there), coloured from your gun's muzzle. Your gun's front should point along them; if it points back, use Flip direction. Drag to turn, scroll to zoom.");
  const zooms:[Zoom,string][]=dual?[['hand',focus==='both'?t('Both hands'):focus==='left'?t('Left hand'):t('Right hand')],['guns',t('Both guns')],['body',t('Whole body')]]:[['hand',t('Gun')],['body',t('Whole body')]];
  return <PreviewBoundary><div className="prep-weapon-viewport" aria-label={t('Weapon fit preview')}>
    <div className="prep-weapon-view" role="toolbar" aria-label={t('Preview view')}>
      <div className="prep-weapon-view-group"><span>{tc('camera', 'View')}</span>{VIEWS.map(([key,label])=><button key={key} type="button" aria-pressed={view===key} onClick={()=>{setView(key);setAgain(count=>count+1);}}>{t(label)}</button>)}</div>
      <div className="prep-weapon-view-group"><span>{t('Show')}</span>{zooms.map(([key,label])=><button key={key} type="button" aria-pressed={zoom===key} onClick={()=>setZoom(key)}>{label}</button>)}</div>
      {stance&&<div className="prep-weapon-view-group"><span>{t('Pose')}</span>{([['held',m('Holding')],['rest',m('Rest')]] as [Pose,string][]).map(([key,label])=><button key={key} type="button" aria-pressed={pose===key} title={key==='held'?t('The hero standing with the gun ready, as in game'):t('The hero\'s rest pose the fit is measured in')} onClick={()=>setPose(key)}>{t(label)}</button>)}</div>}
      <ViewLookButton/>
    </div>
    <div className="prep-weapon-canvas" {...stage}>
      <Canvas frameloop="demand" camera={{fov:40}} dpr={[1,2]} gl={{stencil:true}}>
        <hemisphereLight args={['#f4f7f9',look.ground,1.5]}/>
        <directionalLight position={[2,-1.2,3]} intensity={1.8}/>
        <directionalLight position={[-2,1.5,-1]} intensity={.5}/>
        <Controls bounds={bounds} view={view} mirror={zoom==='hand'&&focus==='left'} frame={`${zoom}|${focus}|${held}|${Boolean(handlePoints)}|${again}`} aim={aim} points={points} pivot={pivot}/>
        {handles&&<Projector grip={handlePoints?.grip??null} tips={handlePoints?.tips??[]} length={handlePoints?.length??1} floor={zoom==='hand'?0:40} publish={setSpots}/>}
        {scene.body&&(scene.body.solid
          // Faint and behind the guns: drawn first, once on each pixel however many of its layers overlap
          // there (the stencil), writing no depth, so the original gun, your gun and the arrows drawn after
          // it are never covered.
          ?<mesh geometry={scene.body.geometry} renderOrder={0}><meshStandardMaterial color="#7d8b95" roughness={.9} transparent opacity={handles&&zoom==='hand'?.1:.3} depthWrite={false} stencilWrite stencilRef={1} stencilFunc={NotEqualStencilFunc} stencilZPass={ReplaceStencilOp}/></mesh>
          :<points geometry={scene.body.geometry}><pointsMaterial color={look.ink('#5c6b75')} size={span*.004} sizeAttenuation transparent opacity={.45}/></points>)}
        {scene.guns.map((g,index)=><group key={g.side}>
          {g.original.solid
            ?<mesh geometry={g.original.geometry} renderOrder={1}><meshStandardMaterial color="#b4c6d4" roughness={.6} transparent opacity={.3} depthWrite={false} side={DoubleSide}/></mesh>
            :<points geometry={g.original.geometry}><pointsMaterial color={look.ink('#8fa3b3')} size={span*.006} sizeAttenuation transparent opacity={.75}/></points>}
          {g.gun&&<group position={shifts[index]}>{g.gun.solid
            ?<mesh geometry={g.gun.geometry} renderOrder={2}><meshStandardMaterial color={COLORS[g.side]} roughness={.55} metalness={.05} flatShading side={DoubleSide} transparent/></mesh>
            :<points geometry={g.gun.geometry}><pointsMaterial color={look.ink(COLORS[g.side])} size={span*.008} sizeAttenuation/></points>}</group>}
          {g.fit&&<FireArrows fit={g.fit} color={COLORS[g.side]} hand={g.carry} shift={shifts[index]} share={close?FIRE_ARROW_CLOSE:FIRE_ARROW}/>}
        </group>)}
      </Canvas>
      {handles&&<GunHandles spots={spots} colors={AXIS_COLORS.map(color=>look.ink(color))} labels={handles.labels} drag={handles.drag} readout={handles.readout} disabled={handles.disabled} paper={look.centre} ink={look.text}/>}
    </div>
    <p className="hint"><span className="swatch grey"/>{dual?t('Original guns (see-through)'):t('Original gun (see-through)')}{' '}<span className="swatch amber"/>{dual?t('Your right-hand gun'):t('Your gun')}{dual&&<><span className="swatch teal"/>{t('Your left-hand gun')}</>}</p>
    {(()=>{const line=<p className="hint prep-weapon-arrows">{solidAll?arrows:nextSentence(arrows,t('Solid shapes appear after the model is prepared again.'))}</p>;return foot?createPortal(line,foot):line;})()}
    {/* How the hero is shown: the last line of the notes (in the card's foot when there is one). */}
    {(scene.body||held)&&(()=>{const line=<p className="hint prep-weapon-shown">{scene.body?t('the hero\'s body is shown faintly'):''}{held?<>{scene.body?' · ':''}{t('Holding: the hero\'s idle pose with the gun; your gun moves with the hand as in game')}</>:''}</p>;return foot?createPortal(line,foot):line;})()}
  </div></PreviewBoundary>;
}
