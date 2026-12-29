// The small drawings of the Fit & review choices: which joints a choice moves and where it puts them.
// Decorative (the card's title and help say it); drawn in the theme's colours through classes in
// prepStudio.css (`.prep-fit-pic`): a body part, the hero's joint (dashed ring or line), your model's joint
// (dot; the warning colour when it stays off the hero's), the floor and arrows.
import type { ReactNode } from 'react';
import type { FloorFit, LegJointFit, PreparationOptions } from './models';

type FitMode=NonNullable<PreparationOptions['fit_mode']>;
type ArmSkinning=NonNullable<PreparationOptions['arm_skinning']>;
export type FitDrawingOf={group:'fit';value:FitMode}|{group:'floor';value:FloorFit}|{group:'legs';value:LegJointFit}|{group:'arms';value:ArmSkinning};

const frame=(kind:string,children:ReactNode)=><svg className={`prep-fit-pic prep-fit-pic-${kind}`} viewBox="0 0 110 84" fill="none" aria-hidden="true" focusable="false">{children}</svg>;

/** Two legs: the hero's knees (dashed rings) at `heroKnee`, your model's knees (dots) at `modelKnee`. */
function legs(heroKnee:number,modelKnee:number){
  const off=heroKnee!==modelKnee;
  return frame('legs',<>
    <g className="part"><path d={`M34 6h18l-2 ${modelKnee-6}h-14z`}/><path d={`M58 6h18l-2 ${modelKnee-6}h-14z`}/><path d={`M37 ${modelKnee}h12l-2 ${78-modelKnee}h-9z`}/><path d={`M61 ${modelKnee}h12l-1 ${78-modelKnee}h-9z`}/></g>
    <g className="hero"><circle cx="43" cy={heroKnee} r="8"/><circle cx="67" cy={heroKnee} r="8"/></g>
    <g className={off?'joint off':'joint'}><circle cx="43" cy={modelKnee} r="4"/><circle cx="67" cy={modelKnee} r="4"/></g>
    {off&&<g className="arrow"><path d={`M80 ${heroKnee}v${modelKnee-heroKnee}`}/><path d={`M77 ${modelKnee-3}l3 3l3 -3`}/></g>}
  </>);
}
/** Shins and feet over the floor: `gap` between the soles and the floor; `lift` draws an arrow by the legs. */
function feet(gap:number,lift=false){
  return frame('feet',<>
    <path className="floor" d="M8 70h94"/>
    <g className="part"><path d={`M38 4h12l-1 ${54-gap}h-10z`}/><path d={`M62 4h12l-1 ${54-gap}h-10z`}/><path d={`M36 ${58-gap}h14l8 12h-22z`}/><path d={`M60 ${58-gap}h14l8 12h-22z`}/></g>
    <g className={gap?'joint off':'joint'}><circle cx="44" cy={58-gap} r="3"/><circle cx="68" cy={58-gap} r="3"/></g>
    {gap>0&&<path className="arrow" d={`M92 ${70-gap}v${gap}`}/>}
    {lift&&<g className="arrow"><path d="M20 58V18"/><path d="M17 21l3 -3l3 3"/><path d="M17 55l3 3l3 -3"/></g>}
  </>);
}
/** A body: with `fitted` the hero's torso and arms dashed over it, otherwise only the hero's hands as dots. */
function body(fitted:boolean){
  return frame('body',<>
    <g className="part"><ellipse cx="55" cy="12" rx="7" ry="8"/><path d="M44 22h22l-3 26h-16z"/><path d="M44 23l-22 3v5l22 1z"/><path d="M66 23l22 3v5l-22 1z"/><path d="M47 48h7l-1 30h-5z"/><path d="M56 48h7l-1 30h-5z"/></g>
    {fitted?<g className="hero"><path d="M42 21h26l-4 28h-18z"/><path d="M42 23l-24 3M68 23l24 3"/></g>:<g className="joint"><circle cx="22" cy="28" r="2.6"/><circle cx="88" cy="28" r="2.6"/></g>}
  </>);
}
/** An arm from shoulder to hand: with `twist` the hero's twist joints dashed across the forearm. */
function arm(twist:boolean){
  return frame('arm',<>
    <g className="part"><path d="M8 34h50v14h-50z"/><path d="M58 35h34v12h-34z"/><path d="M92 36l12 2v6l-12 2z"/></g>
    <g className="joint"><circle cx="58" cy="41" r="3"/><circle cx="92" cy="41" r="3"/></g>
    {twist&&<g className="hero"><path d="M68 30v22M80 30v22"/></g>}
  </>);
}

/** The drawing of one choice. */
export function FitDrawing(of:FitDrawingOf){
  switch(of.group){
    case 'fit':return body(of.value==='match_target');
    case 'floor':return of.value==='ankles'?feet(10):of.value==='lift'?feet(0,true):feet(0);
    case 'legs':return of.value==='pelvis'?legs(34,46):of.value==='hips'?legs(38,44):legs(40,40);
    case 'arms':return arm(of.value==='smooth_twist');
  }
}
