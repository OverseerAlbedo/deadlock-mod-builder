// i18n-area: prepare
// Fit & review → Face in the game (Beta): whether the model's jaw, eyes and upper eyelids follow
// the hero's own face bones (`face_follows_hero`, `face_bones`; Rust `face.rs`) and a blink in the
// animations the app makes from the user's own animations (`face_blink`; Rust `blink.rs`). All
// off unless the user switches a row on; with every row off the three keys are absent, so a
// project saves and builds as before. The per-hero facts are measured from the game
// (`resources/catalog/hero_face_motion.json`).
import { m } from '../i18n';
import facts from '../../resources/catalog/hero_face_motion.json';
import type { FaceReach, PreparationOptions, PreparedBone, Suggestions } from './models';

/** The label of this one feature and its note. No other feature carries them. */
export const BETA=m('Beta');
export const BETA_NOTE=m('Beta: new in this version. It may not look right on every model.');

export type FacePart='jaw'|'eye_L'|'eye_R'|'lid_L'|'lid_R';
export type FaceReason='hero_has_no_face_bones'|'model_has_no_face_bones'|'hero_has_no_bone'|'model_has_no_bone'|'chosen_bone_missing'|'left_out';
export interface FaceReportPart {part:FacePart;model:string|null;hero:string|null;reason:FaceReason|null}
export interface FaceReport {reason:FaceReason|null;parts:FaceReportPart[]}
export interface Blink {every_seconds?:number;closed_seconds?:number;closed_degrees?:number}
/** How far the lids close by default: a blink made from the model's shape key needs the largest
 * angle (Rust `made_clip::SHAPE_BLINK_DEGREES`, `made_lids.py`; kept equal by a Rust test). */
export const BLINK_DEGREES=30;
export const SHAPE_BLINK_DEGREES=60;
/** The blink's angle as the build uses it (Rust `made_clips::project_blink`): the saved one, else
 * the default of a blink on eyelid bones or of one made from a shape key. */
export function closedDegrees(options:PreparationOptions):number{
  const blink=options.face_blink&&typeof options.face_blink==='object'?options.face_blink as Blink:null;
  if(typeof blink?.closed_degrees==='number')return blink.closed_degrees;
  const bones=(options.face_bones??{}) as Partial<Record<FacePart,string>>;
  const shape=options.face_follows_hero===true&&!!blink&&typeof options.face_blink_shape==='string'&&options.face_blink_shape!==''&&bones.lid_L!==''&&bones.lid_R!=='';
  return shape?SHAPE_BLINK_DEGREES:BLINK_DEGREES;
}

/** The sentences of Rust `face::sentence` (kept equal by a Rust test). */
export const REASONS:Record<FaceReason,string>={
  hero_has_no_face_bones:m('This hero has no face bones of its own, so the face cannot move with the hero.'),
  model_has_no_face_bones:m('Your model has no jaw, eye or eyelid bones under its head, so its face cannot move with the hero.'),
  hero_has_no_bone:m('The hero has no bone for this part.'),
  model_has_no_bone:m('No bone of your model was found for this part. Choose one if your model has it.'),
  chosen_bone_missing:m('The bone chosen for this part is not in your model. Choose it again.'),
  left_out:m('Left out by your choice: this part follows the head.'),
};

/** The hero's own bones per part, the first the hero has is used (Rust `face::HERO_BONES`, kept
 * equal by a Rust test). */
export const HERO_BONES:Record<FacePart,readonly string[]>={
  jaw:['jaw_0','jaw'],
  eye_L:['eye_L','eye_0_L'],
  eye_R:['eye_R','eye_0_R'],
  lid_L:['lid_upper_mid_pivot_L','lid_upper_mid_L','lid_upper_L'],
  lid_R:['lid_upper_mid_pivot_R','lid_upper_mid_R','lid_upper_R'],
};
const ALL_HERO_BONES=new Set(Object.values(HERO_BONES).flat());
export function heroBone(target:readonly Pick<PreparedBone,'name'>[],part:FacePart):string|null{
  const names=new Set(target.map(bone=>bone.name));
  return HERO_BONES[part].find(name=>names.has(name))??null;
}

/** One measured face part of a hero (`face_motion::Part`). */
export interface MeasuredPart {bones:string[];clips:number;typical_degrees:number;widest_degrees:number;widest_clip:string}
export interface HeroFace {hero:string;model:string;clips:number;jaw?:MeasuredPart|null;eyes?:MeasuredPart|null;lids?:MeasuredPart|null}
const key=(path:string)=>path.trim().toLowerCase().replace(/\\/g,'/').replace(/_c$/,'');
/** The measured facts of the hero with this model (path, any case, with or without `_c`). */
export function heroFace(model:string):HeroFace|null{
  return (facts.heroes as HeroFace[]).find(hero=>key(hero.model)===key(model))??null;
}

/** The rows as switched on: from the saved choices. */
export interface FaceRows {jaw:boolean;eyes:boolean;blink:boolean}
export function faceRows(options:PreparationOptions):FaceRows{
  const on=options.face_follows_hero===true,bones=(options.face_bones??{}) as Partial<Record<FacePart,string>>;
  return {jaw:on&&bones.jaw!=='',eyes:on&&bones.eye_L!==''&&bones.eye_R!=='',blink:on&&!!options.face_blink&&bones.lid_L!==''&&bones.lid_R!==''};
}

/** The choices for these rows. Every row off: the three keys are removed (absent, as before the
 * feature); a row off leaves its parts out (""), a row on keeps the user's own bone or none (found
 * by name). The blink keeps its saved settings. */
export function faceChoices(options:PreparationOptions,rows:FaceRows):Pick<PreparationOptions,'face_follows_hero'|'face_bones'|'face_blink'|'face_motion'|'face_blink_shape'|'face_mouth_shape'>{
  if(!rows.jaw&&!rows.eyes&&!rows.blink)return {face_follows_hero:undefined,face_bones:undefined,face_blink:undefined,face_motion:undefined,face_blink_shape:undefined,face_mouth_shape:undefined};
  const saved=(options.face_bones??{}) as Partial<Record<FacePart,string>>,bones:Partial<Record<FacePart,string>>={};
  const set=(parts:FacePart[],on:boolean)=>{for(const part of parts){const own=saved[part];if(!on)bones[part]='';else if(own)bones[part]=own;}};
  set(['jaw'],rows.jaw);set(['eye_L','eye_R'],rows.eyes);set(['lid_L','lid_R'],rows.blink);
  const blink=options.face_blink&&typeof options.face_blink==='object'?options.face_blink as Blink:{};
  const saved_motion=faceMotion(options),motion:FaceMotion={};
  if(rows.eyes&&saved_motion.eyes_degrees!=null)motion.eyes_degrees=saved_motion.eyes_degrees;
  if(rows.jaw&&saved_motion.jaw_degrees!=null)motion.jaw_degrees=saved_motion.jaw_degrees;
  return {face_follows_hero:true,face_bones:Object.keys(bones).length?bones:undefined,face_blink:rows.blink?blink:undefined,face_motion:Object.keys(motion).length?motion:undefined,face_blink_shape:rows.blink&&typeof options.face_blink_shape==='string'&&options.face_blink_shape?options.face_blink_shape:undefined,
    face_mouth_shape:motion.jaw_degrees!=null&&typeof options.face_mouth_shape==='string'&&options.face_mouth_shape?options.face_mouth_shape:undefined};
}

/** The heroes whose own animations get the movement the app adds (Rust `face_clips::HEROES`,
 * kept equal by a Rust test); every other hero's rows stay as they are. */
export const MOVING_HEROES:readonly string[]=['models/heroes_wip/abrams/abrams.vmdl'];
export function movesHero(model:string):boolean{return MOVING_HEROES.includes(key(model));}
/** The amounts (Rust `face_track`: limits and the values a new choice starts with). */
export const EYES={min:2,max:25,start:10} as const;
export const JAW={min:1,max:20,start:5} as const;
export interface FaceMotion {eyes_degrees?:number;jaw_degrees?:number}
export function faceMotion(options:PreparationOptions):FaceMotion{
  const value=options.face_motion;
  return value&&typeof value==='object'?value as FaceMotion:{};
}
/** The choice with one amount set (a number) or removed (null); none left removes the key. The
 * mouth from a shape key goes with the mouth's movement. */
export function withMotion(options:PreparationOptions,part:keyof FaceMotion,value:number|null):Pick<PreparationOptions,'face_motion'|'face_mouth_shape'>{
  const next:FaceMotion={...faceMotion(options)};
  if(value==null)delete next[part];else next[part]=value;
  return {face_motion:Object.keys(next).length?next:undefined,...(part==='jaw_degrees'&&value==null?{face_mouth_shape:undefined}:{})};
}

/** The mouth from the model's open-mouth shape key (Rust `hero_copy`, `made_mouth.py` CHOICE; kept
 * equal by a Rust test). */
export const MOUTH_SHAPE_CHOICE='face_mouth_shape';
/** The lips follow the jaw bone when it carries at least this share of what an open-mouth shape key
 * moves down (`made_mouth.py` LIPS_FOLLOW; kept equal by a Rust test). */
export const LIPS_FOLLOW=0.3;
/** The eyes and the blink turn about the hero's own eye and eyelid bones: farther than this (inches,
 * the model's eyes from the hero's after the conversion, `face_track::EYES_REACH_INCHES`; kept equal
 * by a Rust test) they are not offered and a build leaves them out. */
export const EYES_REACH_INCHES=5;
/** Where the last conversion put the model's eyes, when too far from the hero's for the eyes and the
 * blink (null: near enough, or not measured). */
export function eyesAway(reach:FaceReach|null|undefined):{inches:number;place:'above'|'below'|'away'}|null{
  if(!reach||!(reach.eyes_inches>EYES_REACH_INCHES))return null;
  const place=reach.up_inches<=-0.7*reach.eyes_inches?'below':reach.up_inches>=0.7*reach.eyes_inches?'above':'away';
  return {inches:Math.round(reach.eyes_inches),place};
}
/** Shape key names that open the mouth in common model formats (MMD, VRoid, VRChat, ARKit). */
const OPEN_MOUTH=new Set(['あ','a','aa','ah','mouth_a','mth_a','fcl_mth_a','vrc.v_aa','v_aa','jawopen','jaw_open','mouthopen','mouth_open','mouth open','open_mouth','口开','張嘴','张嘴']);
export function opensMouth(shape:string):boolean{
  const name=shape.trim().toLowerCase();
  return OPEN_MOUTH.has(name)||(name.includes('mouth')&&name.includes('open'));
}
type MeasuredMorph={name:string;shape:string;own?:boolean;down_weights?:Record<string,number>};
/** Whether the model's lips follow its jaw bone, measured with the chosen open-mouth shape key or one
 * found by name: 'follow', 'apart' (the jaw bone moves the chin, not the lips) or 'unknown' (no
 * such key, or an analysis made before the measure). */
export interface LipsCheck {state:'follow'|'apart'|'unknown';key:string|null;share:number|null}
export function lipsCheck(morphs:readonly MeasuredMorph[]|undefined,jawBone:string|null|undefined,chosen?:string):LipsCheck{
  const own=(morphs??[]).filter(m=>m.own!==false);
  const morph=(chosen?own.find(m=>m.name===chosen):undefined)??own.find(m=>opensMouth(m.shape));
  if(!morph||!jawBone||(own.some(m=>m.down_weights)===false))return {state:'unknown',key:morph?.name??null,share:null};
  const share=morph.down_weights?.[jawBone]??0;
  return {state:share>=LIPS_FOLLOW?'follow':'apart',key:morph.name,share};
}

/** The mapping without what follows the hero's face bones (the matches the face choice made),
 * so a refresh with the face off brings back the head. */
export function withoutFace(options:PreparationOptions):PreparationOptions{
  const mapping={...(options.mapping??{})},anchors={...(options.mapping_anchors??{})};
  for(const [source,target] of Object.entries(mapping))if(ALL_HERO_BONES.has(target)){delete mapping[source];delete anchors[source];}
  return {...options,mapping,mapping_anchors:anchors};
}

/** What the last suggestion says about the face (absent while every row is off). */
export function faceReport(suggestions:Suggestions|undefined):FaceReport|null{
  const face=(suggestions?.assistance as {face?:FaceReport}|undefined)?.face;
  return face??null;
}

/** How a row stands: works (the hero's own animations move it), still (measured, they never do),
 * unmeasured (no facts for this hero), cannot (no bone to follow). */
export type RowState='works'|'still'|'unmeasured'|'cannot';
export function rowState(heroHas:boolean,measured:MeasuredPart|null|undefined,known:boolean):RowState{
  if(!heroHas)return 'cannot';
  if(!known)return 'unmeasured';
  return measured&&measured.clips>0?'works':'still';
}
