// i18n-area: prepare
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type PointerEvent as ReactPointerEvent, type ReactNode } from 'react';
import { useHistory } from '../history/useProjectHistory';
import { nudgeHands } from './gun';
import type { Hand, WeaponChoice } from './models';

/* The drag handles on the gun in its 3D view: three arrows from the grip (Forward, Up, Right, the
   app's three moves `offset[0..2]` in inches along the original gun's frame). A drag is another way
   to press the move buttons: it writes the same per-hand values through `nudge` (rounded to 0.05,
   held within ±50 inches), once, when the pointer is let go, as one Undo step. Escape during a drag
   puts the gun back. The arrows are drawn over the canvas (their places come from the view), so
   pressing one never starts an orbit. Keyboard users keep the buttons. */

export type Axis=0|1|2;
type Point={x:number;y:number};
/** Where the handles are, in pixels of the view: the grip, each arrow's tip (null for an axis that
 * points nearly at the camera, which cannot be dragged), how many pixels the first inch from the
 * grip is along it, and (when known) how many inches the arrows are long and the view's size. */
export interface HandleSpots{origin:[number,number];tips:([number,number]|null)[];perInch:number[];length?:number;size?:[number,number]}
type Spot=[number,number];
/** An arrow shorter than this on the screen points too nearly at the camera to be dragged. */
const SHORTEST=20;

/** The handles' places from a projection of points of the view onto the screen (`on`; null behind the
 * camera): the grip, the arrows' tips `length` inches along each axis, and the grip moved one inch
 * along each axis, which gives how far an inch is on the screen at the grip itself. */
export function handleSpots(on:(point:[number,number,number])=>Spot|null,grip:[number,number,number],tips:[number,number,number][],length:number,size?:[number,number]):HandleSpots|null{
  const origin=on(grip);
  if(!origin)return null;
  const ends=tips.map(on),perInch=tips.map(tip=>{
    const inch=on([0,1,2].map(i=>grip[i]+(tip[i]-grip[i])/length) as [number,number,number]);
    return inch?Math.hypot(inch[0]-origin[0],inch[1]-origin[1]):0;
  });
  return {origin,tips:ends.map(end=>end&&Math.hypot(end[0]-origin[0],end[1]-origin[1])>=SHORTEST?end:null),perInch,length,...(size?{size}:{})};
}

/** Inches along `axis` for a pointer moved from `from` to `to`: the part of the move along the arrow
 * on the screen, turned into inches so that the grip, drawn moved by them, lands under the pointer
 * (an arrow pointing away from the camera gets shorter towards its tip: with the arrow's length
 * known, that perspective is taken into account; else an inch counts as at the grip). */
export function dragInches(spots:HandleSpots,axis:Axis,from:Point,to:Point):number{
  const tip=spots.tips[axis],perInch=spots.perInch[axis];
  if(!tip||!(perInch>0))return 0;
  const dx=tip[0]-spots.origin[0],dy=tip[1]-spots.origin[1],far=Math.hypot(dx,dy);
  if(far<1e-6)return 0;
  const along=((to.x-from.x)*dx+(to.y-from.y)*dy)/far,length=spots.length;
  if(!length||!(length>0))return along/perInch;
  // Along the arrow's line the screen distance of a point t inches from the grip is p·t / (1 + q·t)
  // (a straight line seen in perspective), with p and q from the first inch and the tip.
  const q=Math.abs(far-perInch*length)<1e-9?0:(perInch*length-far)/(length*(far-perInch)),p=perInch*(1+q),below=p-q*along;
  // Past the point where the line vanishes: as far as the move can go.
  return below>1e-9?along/below:Math.sign(along)*1e6;
}
/** A dragged move snapped to the move buttons' step (0.25 inch), so a drag and the same distance in
 * button presses give the same value. */
export const DRAG_STEP=.25;
export const snapInches=(inches:number)=>Math.round(inches/DRAG_STEP)*DRAG_STEP+0;

/** What the handles call while a drag runs. */
export interface GunDragControls{start:(axis:Axis)=>void;move:(axis:Axis,inches:number)=>void;end:(axis:Axis,inches:number)=>void;cancel:()=>void}
/** What the gun panel gives the 3D view for the handles (optional; without them the view is as
 * before). `hand`: the gun the handles sit on (`both`: on the right gun, moving both); `wanted`: the
 * choice as the panel has it now (during a drag, as the drag would leave it); `drawn`: the choice the
 * shown preview was computed for. Each gun is drawn moved by the difference of the two, so it follows
 * the pointer at once and stays where it was let go until the next preview arrives. */
export interface WeaponHandles{drag:GunDragControls;hand:Hand|'both';wanted:WeaponChoice;drawn:WeaponChoice;labels:readonly string[];readout?:ReactNode;disabled?:boolean}
/** A drag in progress: its axis, how far (raw inches) and the choice when it began. */
export interface GunDragState{axis:Axis;inches:number;start:WeaponChoice}

/** The drag of the gun panel: `wanted` is the choice as the drag would leave it (drawn at once), and
 * `set` is called once when the drag ends with a change. The app's history sees one gesture. */
export function useGunDrag({choice,hand,set}:{choice:WeaponChoice;hand:Hand|'both';set:(next:WeaponChoice)=>void}){
  const history=useHistory();
  const historyRef=useRef(history);historyRef.current=history;
  const latest=useRef({choice,hand,set});latest.current={choice,hand,set};
  const [live,setLive]=useState<GunDragState|null>(null);
  const start=useRef<WeaponChoice|null>(null);
  const close=()=>{if(start.current){start.current=null;setLive(null);historyRef.current?.gesture(false);}};
  useEffect(()=>()=>{if(start.current){start.current=null;historyRef.current?.gesture(false);}},[]);
  const moved=(from:WeaponChoice,axis:Axis,inches:number)=>nudgeHands(from,latest.current.hand,{kind:'move',axis,inches});
  const controls=useRef<GunDragControls>({
    start:axis=>{if(start.current)return;start.current=latest.current.choice;historyRef.current?.gesture(true);setLive({axis,inches:0,start:latest.current.choice});},
    move:(axis,inches)=>{const from=start.current;if(from)setLive({axis,inches,start:from});},
    end:(axis,inches)=>{
      const from=start.current;if(!from)return;
      const next=moved(from,axis,inches);
      // The value is written once, inside the gesture, so the whole drag is one Undo step.
      if(JSON.stringify(next)!==JSON.stringify(from))latest.current.set(next);
      close();
    },
    cancel:()=>close(),
  }).current;
  return {controls,live,wanted:live?moved(live.start,live.axis,live.inches):choice};
}

/** The handles' look and input, laid over the canvas. `spots` come from the view; `colors` are the
 * three arrows' colours as they read on its backdrop; `readout` is shown by the pointer while dragging. */
/** paper and ink: the 3D view's own backdrop and text colours, so the tags read on the view's look. */
/** Where the drag's read-out goes (its top-left corner in the view): the first corner by the pointer
 * that fits in the view (`size`) and leaves the dragged arrow's tag (`taken`, in the view) free, else a
 * place beside that tag, else the place that covers the least of it. */
export function placeReadout(at:Point,[w,h]:[number,number],[width,height]:[number,number],taken:{left:number;top:number;right:number;bottom:number}|null):[number,number]{
  const clamp=(value:number,low:number,high:number)=>Math.min(Math.max(value,low),Math.max(low,high));
  const overlap=(x:number,y:number)=>!taken?0:Math.max(0,Math.min(x+w,taken.right)-Math.max(x,taken.left))*Math.max(0,Math.min(y+h,taken.bottom)-Math.max(y,taken.top));
  const near=[[at.x+14,at.y+14],[at.x-14-w,at.y+14],[at.x+14,at.y-14-h],[at.x-14-w,at.y-14-h]];
  const beside=taken?[[taken.left,taken.bottom+8],[taken.left,taken.top-8-h],[taken.right+8,taken.top],[taken.left-8-w,taken.top],[taken.right+8,taken.bottom+8],[taken.left-8-w,taken.top-8-h]]:[];
  const places=[...near,...beside].map(([x,y])=>[clamp(x,4,width-w-4),clamp(y,4,height-h-4)] as [number,number]);
  return places.find(([x,y])=>overlap(x,y)===0)??places.reduce((best,place)=>overlap(...place)<overlap(...best)?place:best);
}
export function GunHandles({spots,colors,labels,drag,readout,disabled,paper,ink}:{spots:HandleSpots|null;colors:readonly string[];labels:readonly string[];drag:GunDragControls;readout?:ReactNode;disabled?:boolean;paper?:string;ink?:string}){
  const box=useRef<HTMLDivElement>(null);
  const dragRef=useRef(drag);dragRef.current=drag;
  const grab=useRef<{axis:Axis;from:Point;spots:HandleSpots;pointer:number|undefined}|null>(null);
  const [held,setHeld]=useState<Axis|null>(null);
  const [at,setAt]=useState<Point|null>(null);
  const local=(event:{clientX:number;clientY:number}):Point=>{const rect=box.current?.getBoundingClientRect();return {x:event.clientX-(rect?.left??0),y:event.clientY-(rect?.top??0)};};
  useEffect(()=>{
    if(held===null)return;
    const inches=(event:PointerEvent)=>{const g=grab.current!;return snapInches(dragInches(g.spots,g.axis,g.from,{x:event.clientX,y:event.clientY}));};
    const mine=(event:PointerEvent)=>grab.current!==null&&(grab.current.pointer===undefined||event.pointerId===undefined||event.pointerId===grab.current.pointer);
    const finish=()=>{grab.current=null;setHeld(null);setAt(null);};
    const move=(event:PointerEvent)=>{if(!mine(event))return;dragRef.current.move(grab.current!.axis,inches(event));setAt(local(event));};
    const up=(event:PointerEvent)=>{if(!mine(event))return;dragRef.current.end(grab.current!.axis,inches(event));finish();};
    const cancel=(event:PointerEvent)=>{if(!mine(event))return;dragRef.current.cancel();finish();};
    const key=(event:KeyboardEvent)=>{if(event.key!=='Escape')return;event.preventDefault();event.stopPropagation();dragRef.current.cancel();finish();};
    window.addEventListener('pointermove',move);window.addEventListener('pointerup',up);window.addEventListener('pointercancel',cancel);window.addEventListener('keydown',key,true);
    return()=>{window.removeEventListener('pointermove',move);window.removeEventListener('pointerup',up);window.removeEventListener('pointercancel',cancel);window.removeEventListener('keydown',key,true);};
  },[held]);
  // Taken away in the middle of a drag (the view changed): the gun goes back, nothing is written.
  useEffect(()=>()=>{if(grab.current){grab.current=null;dragRef.current.cancel();}},[]);
  useEffect(()=>{if(disabled&&grab.current){grab.current=null;setHeld(null);setAt(null);dragRef.current.cancel();}},[disabled]);
  // Tags and the read-out stay inside the view: each tag is moved in from an edge it would cross, and
  // the read-out takes the first corner by the pointer that fits and leaves the dragged arrow's tag free.
  useLayoutEffect(()=>{
    const root=box.current,width=root?.clientWidth??0,height=root?.clientHeight??0;
    if(!root||!width||!height)return;
    const clamp=(value:number,low:number,high:number)=>Math.min(Math.max(value,low),Math.max(low,high));
    for(const tag of root.querySelectorAll<HTMLElement>('.gun-handle-tag')){
      const x=Number(tag.dataset.x),y=Number(tag.dataset.y),halfW=tag.offsetWidth/2,halfH=tag.offsetHeight/2;
      tag.style.left=`${clamp(x,halfW+4,width-halfW-4)}px`;tag.style.top=`${clamp(y,halfH+4,height-halfH-4)}px`;
    }
    const readout=root.querySelector<HTMLElement>('.gun-handle-readout');
    if(!readout||!at)return;
    const tag=root.querySelector<HTMLElement>('.gun-handle-tag.held'),box_=root.getBoundingClientRect(),taken=tag?.getBoundingClientRect();
    const [x,y]=placeReadout(at,[readout.offsetWidth,readout.offsetHeight],[width,height],taken?{left:taken.left-box_.left,top:taken.top-box_.top,right:taken.right-box_.left,bottom:taken.bottom-box_.top}:null);
    readout.style.transform="none";readout.style.left=`${x}px`;readout.style.top=`${y}px`;
  });
  // The mouse wheel over a handle zooms the view as it does beside it, and does not scroll the page:
  // a listener that may cancel (React's own wheel listener is passive) passes a copy to the canvas.
  const hasSpots=Boolean(spots);
  useEffect(()=>{
    const root=box.current;
    if(!root)return;
    const wheel=(event:WheelEvent)=>{
      event.preventDefault();
      const canvas=root.parentElement?.querySelector('canvas');
      canvas?.dispatchEvent(new WheelEvent('wheel',{deltaX:event.deltaX,deltaY:event.deltaY,deltaZ:event.deltaZ,deltaMode:event.deltaMode,clientX:event.clientX,clientY:event.clientY,screenX:event.screenX,screenY:event.screenY,ctrlKey:event.ctrlKey,shiftKey:event.shiftKey,altKey:event.altKey,metaKey:event.metaKey,bubbles:true,cancelable:true}));
    };
    root.addEventListener('wheel',wheel,{passive:false});
    return()=>root.removeEventListener('wheel',wheel);
  },[hasSpots]);
  if(!spots)return null;
  function begin(axis:Axis,event:ReactPointerEvent<Element>){
    if(disabled||grab.current||event.button>0)return;
    event.preventDefault();event.stopPropagation();
    (event.currentTarget as Element).setPointerCapture?.(event.pointerId);
    grab.current={axis,from:{x:event.clientX,y:event.clientY},spots:spots!,pointer:event.pointerId};
    dragRef.current.start(axis);setHeld(axis);setAt(local(event));
  }
  const [ox,oy]=spots.origin;
  return <div ref={box} className={`gun-handles${held!==null?' held':''}${disabled?' disabled':''}`} aria-hidden="true" style={paper||ink?{'--gun-handle-paper':paper,'--gun-handle-ink':ink} as CSSProperties:undefined}>
    <svg className="gun-handles-lines">
      {spots.tips.map((tip,index)=>{
        if(!tip)return null;
        const axis=index as Axis,[tx,ty]=tip,dx=tx-ox,dy=ty-oy,length=Math.hypot(dx,dy)||1,ux=dx/length,uy=dy/length;
        const head=`${tx+ux*10},${ty+uy*10} ${tx-uy*6},${ty+ux*6} ${tx+uy*6},${ty-ux*6}`;
        return <g key={axis} className={`gun-handle gun-handle-${axis}${held===axis?' held':''}`} style={{color:colors[axis]}} data-axis={axis} onPointerDown={event=>begin(axis,event)}>
          {held===axis&&<line className="gun-handle-track" x1={ox-ux*4000} y1={oy-uy*4000} x2={ox+ux*4000} y2={oy+uy*4000}/>}
          <line className="gun-handle-hit" x1={ox} y1={oy} x2={tx} y2={ty}/>
          <line className="gun-handle-shaft" x1={ox} y1={oy} x2={tx} y2={ty}/>
          <polygon className="gun-handle-head" points={head}/>
        </g>;
      })}
      <circle className="gun-handle-grip" cx={ox} cy={oy} r={5}/>
    </svg>
    {spots.tips.map((tip,index)=>{
      if(!tip)return null;
      const axis=index as Axis,dx=tip[0]-ox,dy=tip[1]-oy,length=Math.hypot(dx,dy)||1;
      const x=tip[0]+dx/length*30,y=tip[1]+dy/length*30;
      return <span key={axis} className={`gun-handle-tag gun-handle-${axis}${held===axis?' held':''}`} data-axis={axis} data-x={x} data-y={y} style={{left:x,top:y,color:colors[axis]}} onPointerDown={event=>begin(axis,event)}>{labels[axis]}</span>;
    })}
    {held!==null&&at&&readout&&<span className="gun-handle-readout" style={{left:at.x,top:at.y,color:colors[held]}}>{readout}</span>}
  </div>;
}
