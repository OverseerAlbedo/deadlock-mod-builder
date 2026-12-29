// What a conversion is made with: the saved preparation choices with every choice at its effective value
// (an unset choice is its default, as the conversion reads it), the bookkeeping it does not read left out
// (a conversion always sends the review confirmations confirmed) and the kept moving parts in a fixed order. Two projects whose
// choices read the same here are converted alike, whichever of them writes a default out and whichever
// leaves it unset.
import type { Project } from '../models';
import { SHAPE_BLINK_DEGREES, type Blink, type FaceMotion } from './faceInGame';
import { settledChoice } from './gun';
import { floorDefault, HIP_FIX_KEYS, LEGS_ON_HERO_JOINTS, ownAnklesFor, type PreparationOptions, type SceneChoices, type Vec3, type WeaponChoice } from './models';
import { turnChanged } from './modelTurn';

/** Each choice the conversion reads with a default when it is unset. Butt motion is not here: unset (a project from before
 * the choice), butt bones with physics or a name of their own move, and off holds them on the hips. */
export const CHOICE_DEFAULTS:Readonly<Record<string,unknown>>={
  fit_mode:'match_target',
  fit_leg_joints:'pelvis',
  fit_own_arms:false,
  fit_character_size:100,
  fit_arm_joints:true,
  fit_finger_curl:true,
  fit_finger_joints:true,
  fit_foot_turn:true,
  arm_skinning:'source',
  influence_limit:4,
  breast_motion:false,
  preserve_physics_bones:false,
  automatic_secondary_motion:false,
  face_follows_hero:false,
  shape_key_mode:'',
  mapping_anchors:{},
  weapon_source:'',
  face_blink_shape:'',
  face_mouth_shape:'',
  ...Object.fromEntries(HIP_FIX_KEYS.map(key=>[key,false])),
};
/** What the conversion does not read: the review confirmations, how the page asks for suggestions, the moving parts already shown, and the part types and source
 * springs, which Analyze reads from the project, also those of a kept part. */
export const NOT_READ=['reviewed','follow_motion_reviewed','complete_mapping','physics_offered','physics_kinds','physics_springs'];

/** The angles that a blink and a mouth made from a shape key are made for (`made_lids.py` and `made_mouth.py`), undefined where
 * the conversion makes none. `mouthKept`: the conversion kept the mouth's weights, which are the same at any angle. A build reads every other number of the blink and of the face's movement from the project. */
function madeAngles(options:Record<string,unknown>,mouthKept:boolean):{lids?:number;jaw?:number}{
  if(options.face_follows_hero!==true)return {};
  const {face_bones,face_blink,face_motion}=options as {face_bones?:Record<string,string>;face_blink?:Blink;face_motion?:FaceMotion},shape=(key:string)=>typeof options[key]==='string'&&options[key]!=='';
  return {
    ...(shape('face_blink_shape')&&face_blink&&typeof face_blink==='object'&&face_bones?.lid_L!==''&&face_bones?.lid_R!==''?{lids:face_blink.closed_degrees??SHAPE_BLINK_DEGREES}:{}),
    ...(!mouthKept&&shape('face_mouth_shape')&&typeof face_motion?.jaw_degrees==='number'&&face_bones?.jaw!==''?{jaw:face_motion.jaw_degrees}:{}),
  };
}

/** The same value, its object keys in order (arrays keep theirs). */
export function ordered(value:unknown):unknown{
  if(Array.isArray(value))return value.map(ordered);
  if(value&&typeof value==='object')return Object.fromEntries(Object.keys(value as object).sort().map(key=>[key,ordered((value as Record<string,unknown>)[key])]));
  return value;
}

/** The scene objects set aside and brought in and the chosen character, as a check reads them: the order of the names,
 * empty lists and a cleared character do not count (Rust `choices.rs scene`). */
export function sceneAsRead(scene:SceneChoices|null|undefined):[string[],string[],string]{
  const names=(list?:string[])=>[...new Set(list??[])].sort();
  return [names(scene?.exclude),names(scene?.include),scene?.character??''];
}
/** The choices as the conversion would read them (see the head of this file). `mouthKept`: the conversion they are compared
 * with kept the mouth's weights (`PreparationResult.mouth_kept`). `turns`: the turns of the model file its check stands for. */
export function conversionChoices(project:Project,mouthKept=false,turns:readonly Vec3[]=[]):Record<string,unknown>{
  const options={...(project.preparation_options as PreparationOptions)} as Record<string,unknown>;
  for(const key of NOT_READ)delete options[key];
  // A stored null is a choice never made.
  for(const key of Object.keys(options))if(options[key]===null)delete options[key];
  for(const [key,value] of Object.entries(CHOICE_DEFAULTS))if(options[key]===undefined)options[key]=value;
  // No turn in the project, and one that the conversion's check stands for, are no choice of another.
  if(!turnChanged(options,turns))delete options.source_rotation;
  // Character size is used with Preserve source proportions only (Rust `fitting::character_size_in_use`).
  if(options.fit_mode!=='preserve_proportions')options.fit_character_size=100;
  // The saved-model check before a preview or a build (Rust `fitting.rs check_unchanged`) compares Feet on the floor
  // as stored: the choice, or Line up the ankles when none was chosen (`fitting.rs floor`), not the way the
  // conversion used. Both readings are kept, so the last conversion is never called in use where that check refuses.
  options.floor_as_stored=options.fit_floor===undefined||options.fit_floor===null?'ankles':options.fit_floor;
  if(options.fit_floor===undefined||options.fit_floor===null){
    const legsOnJoints=options.fit_mode==='preserve_proportions'&&(LEGS_ON_HERO_JOINTS as readonly unknown[]).includes(options.fit_leg_joints);
    options.fit_floor=floorDefault(legsOnJoints,ownAnklesFor(project));
  }
  const {lids,jaw}=madeAngles(options,mouthKept);
  if(lids===undefined)delete options.face_blink;else options.face_blink=lids;
  if(jaw===undefined)delete options.face_motion;else options.face_motion=jaw;
  // The kept groups are read only while moving parts are kept.
  if(options.preserve_physics_bones===false)delete options.physics_roots;
  if(Array.isArray(options.physics_roots))options.physics_roots=[...(options.physics_roots as unknown[])].sort();
  options.scene=sceneAsRead(options.scene as SceneChoices|undefined);
  if(options.weapon&&typeof options.weapon==='object')options.weapon=settledChoice(options.weapon as WeaponChoice);
  return ordered(options) as Record<string,unknown>;
}
