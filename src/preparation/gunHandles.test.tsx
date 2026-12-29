import { useRef, useState } from 'react';
import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { HistoryContext, type HistoryControls } from '../history/useProjectHistory';
import { ProjectHistory } from '../history/projectHistory';
import { WeaponPanel, weaponDefaults } from './WeaponPanel';
import { PerspectiveCamera, Vector3 } from 'three';
import { dragInches, GunHandles, handleSpots, placeReadout, snapInches, type HandleSpots, type WeaponHandles } from './GunHandles';
import { GUN_ARROW, gunAngle, gunFrame } from './gunView';
import type { PreparationAnalysis, PreparationOptions, WeaponCandidate } from './models';
import type { Project } from '../models';
import sourceFixture from '../../src-tauri/crates/deadlock-preparation/tests/fixtures/reference.json';
import projectFixture from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const native=vi.hoisted(()=>({preparationWeaponPreview:vi.fn(),validateAssetPath:vi.fn(),discoverWeaponModels:vi.fn()}));
vi.mock('../api',async original=>({...await original<typeof import('../api')>(),api:native}));
// The 3D view needs WebGL: a stand-in draws the REAL handles at fixed places (the grip at 100,100;
// Forward to the right, Up upwards, Right to the left; 40 px an inch) and shows the gun it would draw.
vi.mock('./WeaponViewport',async()=>{const {GunHandles}=await import('./GunHandles');return {default:function Stand({handles}:{handles?:WeaponHandles}){
  return <div>{handles&&<><GunHandles spots={{origin:[100,100],tips:[[200,100],[100,0],[0,100]],perInch:[40,40,40]}} colors={['red','yellow','blue']} {...handles}/><output data-testid="drawn">{JSON.stringify(handles.wanted.offset??[0,0,0])}</output></>}</div>;}};});

const pistol:WeaponCandidate={id:'Pistol',objects:['Pistol'],vertices:24,bounds:[[0,0,0],[1,1,1]],sample:[[0,0,0]],attach_bone:'hand_R',attach_kind:'bone_parent',keywords:['pistol'],elongation:3};
const base={source:'C:\\source.blend',source_original:'C:\\source.blend',source_sha256:'a'.repeat(64),target_model:'models/heroes/test.vmdl',target_sha256:'b'.repeat(64),analysis:sourceFixture.inspection,target:sourceFixture.target,target_skeleton:sourceFixture.skeleton,target_scale_audit:sourceFixture.scale_audit,suggestions:sourceFixture.cases[1].expected,rotation:[0,0,0],geometry_customization:{props:[],face:null},clothing:null} as unknown as PreparationAnalysis;
const heroGun={policy:'weapon-fit-v1',source:'meshes',separate_model:false,meshes:['test_gun'],primary:['test_gun'],model_meshes:['test_body','test_gun'],bones:['weapon'],notes:[]};
const single={...base,analysis:{...base.analysis,weapons:[pistol]},weapon_reference:heroGun,weapon_suggestion:{enabled:true,action:'replace',objects:['Pistol']}} as PreparationAnalysis;
const left:WeaponCandidate={...pistol,id:'L',objects:['L'],gun_file:true,side:'left',attach_kind:'placed'};
const right:WeaponCandidate={...pistol,id:'R',objects:['R'],gun_file:true,side:'right',attach_kind:'placed'};
const dual={...base,analysis:{...base.analysis,weapons:[right,left]},weapon_reference:{...heroGun,meshes:['gun_r','gun_l'],sides:[{side:'right',meshes:['gun_r'],primary:['gun_r'],bones:['w_R']},{side:'left',meshes:['gun_l'],primary:['gun_l'],bones:['w_L']}]},weapon_suggestion:{enabled:true,action:'replace',objects:['R'],left:{objects:['L']}}} as unknown as PreparationAnalysis;
const frame={grip:[0,0,0],muzzle:[1,0,0],forward:[1,0,0],up:[0,0,1],length:1,confidence:'high',notes:[]};
const fit={policy:'weapon-fit-v1',scale:1,muzzle_offset_mm:3,skin:'rigid',skin_bones:['weapon'],notes:[],matrix:[[1,0,0,0],[0,1,0,0],[0,0,1,0],[0,0,0,1]],source:frame,target:frame};
const project={...projectFixture.cases[0].expected,original_model:base.target_model,preparation_source:base.source_original,preparation_options:{},model_input_mode:'rigged_humanoid'} as unknown as Project;
beforeEach(()=>{vi.clearAllMocks();native.preparationWeaponPreview.mockResolvedValue({fitted:[[0,0,0]],reference:[[0,0,0]],fit,hands:[{side:'right',fit,fitted:[[0,0,0]],reference:[[0,0,0]]},{side:'left',fit,fitted:[[0,0,0]],reference:[[0,0,0]]}]});});

/** The panel inside the app's history: every change is recorded as a hand edit is. */
function setup(analysis:PreparationAnalysis){
  const history=new ProjectHistory(),writes:PreparationOptions[]=[];
  const asProject=(options:PreparationOptions)=>({...project,preparation_options:options}) as unknown as Project;
  function Harness(){
    const start={weapon:weaponDefaults(analysis,undefined)} as PreparationOptions;
    const [options,setOptions]=useState(start),latest=useRef(start);
    const controls:HistoryControls={canUndo:false,canRedo:false,undo:()=>undefined,redo:()=>undefined,gesture:on=>history.gesture(on),fence:()=>history.fence()};
    const change=(values:Partial<PreparationOptions>)=>{const next={...latest.current,...values};history.record(asProject(latest.current),asProject(next));latest.current=next;writes.push(next);setOptions(next);};
    return <HistoryContext.Provider value={controls}><WeaponPanel project={project} analysis={analysis} options={options} change={change} busy={false} operate={async(_,task)=>task()}/></HistoryContext.Provider>;
  }
  render(<Harness/>);
  return {history,writes,weapon:()=>writes.at(-1)?.weapon};
}
const handle=async(axis:0|1|2)=>{await screen.findByTestId('drawn');return document.querySelector(`.gun-handle-tag[data-axis="${axis}"]`)!;};
const at=(x:number,y:number)=>({clientX:x,clientY:y,pointerId:1});

describe('Drag handles on the gun',()=>{
  it('turns the pointer’s move along an arrow into inches',()=>{
    const spots:HandleSpots={origin:[0,0],tips:[[30,40],null,[0,10]],perInch:[10,0,5]};
    // 50 px along a 50 px arrow at 10 px an inch: 5 inches; a move across the arrow counts nothing.
    expect(dragInches(spots,0,{x:0,y:0},{x:30,y:40})).toBeCloseTo(5);
    expect(dragInches(spots,0,{x:0,y:0},{x:40,y:-30})).toBeCloseTo(0);
    expect(dragInches(spots,1,{x:0,y:0},{x:30,y:40})).toBe(0);
  });
  it('keeps the grip under the pointer: a drag of N px along an arrow moves the drawn grip N px (snapped: within half a step), at any zoom, view and size',()=>{
    type V=[number,number,number];
    const grip:V=[3,-2,40],axes:V[]=[[1,0,0],[0,0,1],[0,-1,0]],length=10;
    // Cameras far and near, square and wide, one looking nearly along Forward (it is seen short).
    const cameras:[V,[number,number]][]=[[[60,-140,70],[548,340]],[[25,-30,52],[1100,1100]],[[130,-12,46],[880,500]],[[8,-9,44],[400,640]]];
    let checked=0;
    for(const [from,[width,height]] of cameras){
      const camera=new PerspectiveCamera(40,width/height,.01,5000);
      camera.position.set(...from);camera.up.set(0,0,1);camera.lookAt(...grip);camera.updateMatrixWorld();camera.updateProjectionMatrix();
      const on=(p:V):[number,number]|null=>{const v=new Vector3(...p).project(camera);return v.z>1||v.z<-1?null:[(v.x+1)/2*width,(1-v.y)/2*height];};
      const spots=handleSpots(on,grip,axes.map(a=>[grip[0]+a[0]*length,grip[1]+a[1]*length,grip[2]+a[2]*length] as V),length,[width,height])!;
      for(const axis of [0,1,2] as const){
        const tip=spots.tips[axis];
        if(!tip)continue;
        const far=Math.hypot(tip[0]-spots.origin[0],tip[1]-spots.origin[1]),ux=(tip[0]-spots.origin[0])/far,uy=(tip[1]-spots.origin[1])/far;
        for(const pixels of [100,-60,25]){
          const inches=dragInches(spots,axis,{x:0,y:0},{x:ux*pixels,y:uy*pixels});
          const moved=on(grip.map((g,i)=>g+axes[axis][i]*inches) as V)!;
          // The grip drawn moved by those inches sits where the pointer went, along the arrow.
          expect(Math.abs((moved[0]-spots.origin[0])*ux+(moved[1]-spots.origin[1])*uy-pixels)).toBeLessThan(1);
          // Snapped to the buttons' step, it is off by at most what half a step (0.125 inch) is on the screen there.
          const snapped=snapInches(inches),at=(t:number)=>{const p=on(grip.map((g,i)=>g+axes[axis][i]*t) as V)!;return (p[0]-spots.origin[0])*ux+(p[1]-spots.origin[1])*uy;};
          const halfStep=Math.abs(at(inches+Math.sign(snapped-inches||1)*.125)-at(inches));
          expect(Math.abs(at(snapped)-pixels)).toBeLessThanOrEqual(halfStep+1e-6);
          checked++;
        }
      }
    }
    expect(checked).toBeGreaterThanOrEqual(27);
  });
  it('keeps the grip under the pointer with the view’s own camera: Angled from the gun’s side, the gun framed closely (60 px: within half a step)',()=>{
    type V=[number,number,number];
    const cross=(a:V,b:V):V=>[a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
    let checked=0;
    for(const [forward,up] of [[[1,0,0],[0,0,1]],[[0,1,0],[0,0,1]]] as [V,V][])for(const left of [false,true])for(const [width,height] of [[548,340],[890,417],[1100,560],[350,300]] as [number,number][]){
      const right=cross(forward,up),grip:V=[3,-12,44],length=30*GUN_ARROW,axes=[forward,up,right];
      // A 30 in gun, 6 in tall, its grip 8 in from the back.
      const points:Vector3[]=[];
      for(const f of [-8,22])for(const u of [-4,2])for(const r of [-1,1])points.push(new Vector3(...grip).addScaledVector(new Vector3(...forward),f).addScaledVector(new Vector3(...up),u).addScaledVector(new Vector3(...right),r));
      const tips=axes.map(a=>grip.map((g,i)=>g+a[i]*length) as V);
      const from=gunAngle(forward,up,right,left),{center,distance}=gunFrame([...points,new Vector3(...grip),...tips.map(t=>new Vector3(...t))],from,up,40,width/height);
      const camera=new PerspectiveCamera(40,width/height,.01,5000);
      camera.up.set(...up);camera.position.copy(center).addScaledVector(new Vector3(...from),distance);camera.lookAt(center);camera.updateMatrixWorld();camera.updateProjectionMatrix();
      const on=(p:V):[number,number]|null=>{const v=new Vector3(...p).project(camera);return v.z>1||v.z<-1?null:[(v.x+1)/2*width,(1-v.y)/2*height];};
      const spots=handleSpots(on,grip,tips,length,[width,height])!;
      for(const axis of [0,1,2] as const){
        const tip=spots.tips[axis]!;
        const far=Math.hypot(tip[0]-spots.origin[0],tip[1]-spots.origin[1]),ux=(tip[0]-spots.origin[0])/far,uy=(tip[1]-spots.origin[1])/far;
        for(const pixels of [60,-60]){
          const inches=dragInches(spots,axis,{x:0,y:0},{x:ux*pixels,y:uy*pixels});
          const at=(t:number)=>{const p=on(grip.map((g,i)=>g+axes[axis][i]*t) as V)!;return (p[0]-spots.origin[0])*ux+(p[1]-spots.origin[1])*uy;};
          expect(Math.abs(at(inches)-pixels)).toBeLessThan(1);
          const snapped=snapInches(inches),halfStep=Math.abs(at(inches+Math.sign(snapped-inches||1)*.125)-at(inches));
          expect(Math.abs(at(snapped)-pixels)).toBeLessThanOrEqual(halfStep+1e-6);
          // One 0.25 in step is about 2 px or more on the screen (the panel's view at 1280 and wider).
          if(width>=548)expect(Math.abs(at(inches+.25)-at(inches))).toBeGreaterThanOrEqual(1.8);
          checked++;
        }
      }
    }
    expect(checked).toBe(96);
  });
  it('never puts the read-out over the dragged arrow’s tag, also at the view’s edges',()=>{
    const size:[number,number]=[156,28],hits=(x:number,y:number,t:{left:number;top:number;right:number;bottom:number})=>x<t.right&&x+size[0]>t.left&&y<t.bottom&&y+size[1]>t.top;
    // Up dragged to the top edge, zoomed in: the tag pressed against the edge under the pointer; and tags near the bottom edge.
    const cases:[{x:number;y:number},[number,number],{left:number;top:number;right:number;bottom:number}][]=[
      [{x:625,y:3},[1100,560],{left:608,top:4,right:642,bottom:26}],
      [{x:622,y:512},[1100,560],{left:608,top:506,right:642,bottom:528}],
      [{x:540,y:330},[548,340],{left:520,top:314,right:546,bottom:336}],
    ];
    // Every pointer place in a small view, its tag around the pointer.
    for(let x=10;x<548;x+=37)for(let y=6;y<340;y+=29)cases.push([{x,y},[548,340],{left:Math.max(4,x-17),top:Math.max(4,y-11),right:Math.max(4,x-17)+34,bottom:Math.max(4,y-11)+22}]);
    for(const [at,view,tag] of cases){
      const [x,y]=placeReadout(at,size,view,tag);
      expect(hits(x,y,tag)).toBe(false);
      expect(x).toBeGreaterThanOrEqual(4);expect(y).toBeGreaterThanOrEqual(4);
      expect(x+size[0]).toBeLessThanOrEqual(view[0]-4);expect(y+size[1]).toBeLessThanOrEqual(view[1]-4);
    }
  });
  it('zooms the view with the wheel over a handle and never scrolls the page',()=>{
    const seen:WheelEvent[]=[];
    render(<div><canvas ref={canvas=>{canvas?.addEventListener('wheel',event=>seen.push(event));}}/><GunHandles spots={{origin:[100,100],tips:[[200,100],[100,0],[0,100]],perInch:[40,40,40]}} colors={['red','yellow','blue']} labels={['Forward','Up','Right']} drag={{start:()=>undefined,move:()=>undefined,end:()=>undefined,cancel:()=>undefined} as never}/></div>);
    const tag=document.querySelector('.gun-handle-tag[data-axis="1"]')!;
    const wheel=new WheelEvent('wheel',{deltaY:100,bubbles:true,cancelable:true});
    tag.dispatchEvent(wheel);
    expect(wheel.defaultPrevented).toBe(true);
    expect(seen).toHaveLength(1);
    expect(seen[0].deltaY).toBe(100);
  });
  it('snaps a drag to the move buttons’ step of 0.25 inch',()=>{
    expect([1.55,1.63,-0.13,0.12,43.4,25.35].map(snapInches)).toEqual([1.5,1.75,-0.25,0,43.5,25.25]);
    expect(Object.is(snapInches(-0.1),0)).toBe(true);
  });
  it('writes the dragged move once, rounded as the buttons round it, as one Undo step after a button click',async()=>{
    const {history,writes,weapon}=setup(single);
    const forward=await handle(0);
    fireEvent.click(screen.getByRole('button',{name:'Forward ▶'}));
    expect(weapon()?.offset).toEqual([.25,0,0]);
    expect(history.undoSteps).toHaveLength(1);
    // Pressing a handle is not passed on to the view (no orbit starts).
    expect(fireEvent.pointerDown(forward,at(200,100))).toBe(false);
    fireEvent.pointerMove(window,at(240,100));
    fireEvent.pointerMove(window,at(260,130));
    // The gun is drawn where the drag has it at once; nothing is written yet.
    expect(JSON.parse(screen.getByTestId('drawn').textContent!)[0]).toBeCloseTo(1.75);
    expect(screen.getByText(/Move forward \(inches\) 0\.25 → 1\.75/)).toBeInTheDocument();
    expect(writes).toHaveLength(1);
    fireEvent.pointerUp(window,at(262,100));
    expect(writes).toHaveLength(2);
    expect(weapon()?.offset?.[0]).toBeCloseTo(1.75);
    expect(weapon()?.offset?.slice(1)).toEqual([0,0]);
    expect(writes[1].reviewed).toBe(false);
    // Its own step, not merged into the click's step a moment before.
    expect(history.undoSteps).toHaveLength(2);
    expect((history.undoSteps[1].before.preparation_options as PreparationOptions).weapon?.offset).toEqual([.25,0,0]);
    // Moves after the drag ended do nothing.
    fireEvent.pointerMove(window,at(400,100));
    expect(writes).toHaveLength(2);
  });
  it('puts the gun back on Escape and writes nothing',async()=>{
    const {history,writes}=setup(single);
    const up=await handle(1);
    fireEvent.pointerDown(up,at(100,0));
    fireEvent.pointerMove(window,at(100,-80));
    expect(JSON.parse(screen.getByTestId('drawn').textContent!)[1]).toBeCloseTo(2);
    fireEvent.keyDown(window,{key:'Escape'});
    expect(JSON.parse(screen.getByTestId('drawn').textContent!)).toEqual([0,0,0]);
    fireEvent.pointerUp(window,at(100,-80));
    expect(writes).toHaveLength(0);
    expect(history.undoSteps).toHaveLength(0);
    // The gesture is closed: the next edit is a step of its own.
    fireEvent.click(screen.getByRole('button',{name:'▲ Up'}));
    expect(history.undoSteps).toHaveLength(1);
  });
  it('holds the move within 50 inches, and a drag back to the start writes nothing',async()=>{
    const {writes,weapon}=setup(single);
    const side=await handle(2);
    fireEvent.pointerDown(side,at(0,100));
    fireEvent.pointerMove(window,at(-50000,100));
    fireEvent.pointerUp(window,at(-50000,100));
    expect(weapon()?.offset).toEqual([0,0,50]);
    fireEvent.pointerDown(side,at(0,100));
    fireEvent.pointerMove(window,at(-30,100));
    fireEvent.pointerUp(window,at(0,100));
    expect(writes).toHaveLength(1);
  });
  it('moves both guns, each in its own hand, while Both guns is chosen',async()=>{
    const {history,weapon}=setup(dual);
    await handle(1);
    fireEvent.click(screen.getByRole('button',{name:'Both guns'}));
    fireEvent.pointerDown(await handle(1),at(100,0));
    fireEvent.pointerMove(window,at(100,-40));
    fireEvent.pointerUp(window,at(100,-40));
    expect(weapon()?.offset).toEqual([0,1,0]);
    expect(weapon()?.left?.offset).toEqual([0,1,0]);
    expect(history.undoSteps).toHaveLength(1);
    // The left gun alone.
    fireEvent.click(screen.getByRole('button',{name:'Left-hand gun'}));
    fireEvent.pointerDown(await handle(0),at(200,100));
    fireEvent.pointerUp(window,at(220,100));
    expect(weapon()?.left?.offset).toEqual([.5,1,0]);
    expect(weapon()?.offset).toEqual([0,1,0]);
    await act(async()=>undefined);
  });
  it('puts the drag hint under the view in Full and behind a "?" beside the view’s title in Short',async()=>{
    const hint='Drag a coloured arrow on the gun to move it; the buttons move it one step at a time.';
    setup(single);await handle(0);
    const foot=document.querySelector('.gun-view-foot')!;
    expect(within(foot as HTMLElement).getByText(hint)).toBeInTheDocument();
    cleanup();localStorage.setItem('dmb.explanations','short');
    setup(single);await handle(0);
    expect(screen.queryByText(hint)).toBeNull();
    const bar=document.querySelector('.prep-gun-view .studio-view-bar') as HTMLElement;
    fireEvent.click(within(bar).getByRole('button',{name:'Gun fit'}));
    expect(await screen.findByText(hint)).toBeInTheDocument();
    expect(document.querySelector('.gun-view-foot .studio-explain')).toBeNull();
    await act(async()=>undefined);
  });
});
