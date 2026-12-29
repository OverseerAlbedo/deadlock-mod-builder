/** Native preparation IPC. Large prepared vertex/face arrays stay on disk. */
// i18n-area: prepare
import type { JsonValue, Material, PropChoices } from '../models';
import { m, t, tc } from '../i18n';
export type Vec3 = [number,number,number];
export type Quat = [number,number,number,number];
export type Matrix4 = [Quat,Quat,Quat,Quat];
export type PreparationMode = 'prepared' | 'rigged_humanoid' | 'unrigged_humanoid' | 'weapon';
export const ROLES = ['pelvis','spine','chest','neck','head','upperarm_L','forearm_L','hand_L','thigh_L','shin_L','foot_L','upperarm_R','forearm_R','hand_R','thigh_R','shin_R','foot_R'] as const;
export type Role = typeof ROLES[number];
export interface Bone {name:string;parent:string|null;position:Vec3;matrix?:Matrix4;deform?:boolean;physics?:{policy:string;dynamic_bodies:string[];kinematic_bodies:string[]};/** Gun candidates this bone belongs to (marked at inspection); charms hang from these. */weapon?:string[]}
export interface PreparedBone extends Bone {local_position:Vec3;local_rotation:Quat;local_scale:number;matrix:Matrix4;inverse_bind_matrix:Matrix4;length:number}
export interface Skeleton {m_boneName:string[];m_nParent:number[];m_bonePosParent:Vec3[];m_boneRotParent:Quat[];m_boneScaleParent:number[];m_nFlag:number[]}
export interface Identification {roles:Partial<Record<Role,string>>;missing:Role[];errors:string[];status:string;evidence:string}
export interface LandmarkEstimate {landmarks?:Partial<Record<Role,Vec3>>;bounds?:[Vec3,Vec3];status?:string;explanation?:string;errors?:string[]}
export type SceneStatus = 'character'|'included'|'repaired'|'bound'|'converted'|'excluded'|'ignored';
export interface SceneObject {name:string;type:string;status:SceneStatus|string;reason:string;bone?:string}
export interface SceneReceipt {policy:string;character_rig:string|null;objects:SceneObject[];notes:string[];warning:string}
export type SceneChoices = {exclude?:string[];include?:string[];character?:string};
export type Hand = 'right'|'left';
/** Model fitting → Feet on the floor; the same choices as `retarget.py FLOOR_MODES` and Rust `fitting::FLOOR_MODES`. */
export const FLOOR_MODES = ['ankles','legs','lift','shins'] as const;
export type FloorFit = typeof FLOOR_MODES[number];
export const FLOOR_CHOICES: [FloorFit,string][] = [
  ['ankles','Line up the ankles'],
  ['legs','Shorten or lengthen the legs'],
  ['lift','Move the whole character up or down'],
  ['shins','Shorten the shins'],
];
/** The Feet on the floor choices a Leg joints choice in `LEGS_ON_HERO_JOINTS` takes (the others would take the legs
 * off the hero's joints again); the shortened shins need such a choice. Rust `fitting::ON_JOINTS_FLOORS`. */
export const ON_JOINTS_FLOORS: readonly FloorFit[] = ['ankles','shins'];
/** The Feet on the floor choices offered for the Leg joints in use (`onJoints`: Preserve source proportions with a
 * choice in `LEGS_ON_HERO_JOINTS`), and whether the current one cannot be used with it (it then stays listed). */
export function floorFor(onJoints:boolean,floor:FloorFit):{choices:[FloorFit,string][];conflict:boolean}{
  const fits=(value:FloorFit)=>onJoints?ON_JOINTS_FLOORS.includes(value):value!=='shins';
  return {choices:FLOOR_CHOICES.filter(([value])=>fits(value)||value===floor),conflict:!fits(floor)};
}
/** Feet on the floor when none was ever chosen (no `fit_floor`): Shorten the shins with the legs on the hero's joints
 * (`onJoints`) when the model's own ankles can be added (`ownAnkles`, `ownAnklesFor`), Line up the ankles everywhere
 * else. Rust `fitting::default_floor`, `retarget.py default_floor`. */
export const floorDefault=(onJoints:boolean,ownAnkles:boolean):FloorFit=>onJoints&&ownAnkles?'shins':'ankles';
/** Whether the model's own ankles can be added (Rust `service::own_ankles_default`): a model with its own skeleton
 * and no tested cloth setup for this hero (which refuses them). */
export const ownAnklesFor=(project:{model_input_mode:string;original_model:string;customization:{enabled?:boolean;physics?:{enabled?:boolean;hero_path?:string}}}):boolean=>
  project.model_input_mode==='rigged_humanoid'&&!(project.customization.enabled===true&&project.customization.physics?.enabled===true&&project.customization.physics.hero_path===project.original_model);
/** A project prepared before Shorten the shins became the default (Rust `leg_way::earlier`, `api.preparationEarlierLegWay`):
 * the way its prepared model was made with and the way a new preparation would use. */
export interface EarlierLegWay {prepared:FloorFit;now:FloorFit;
  /** The moving parts a new preparation would hang from another bone (Rust `service::moving_parts_prepared_earlier`; left out when none);
   * then `prepared` and `now` may be the same way. */
  moving_parts?:string[]}
/** The words of the card and the sidebar dot on a model prepared with an earlier version of the app (English;
 * translated where they are drawn; `earlierVersion.ts`). */
export const EARLIER_VERSION={
  title:m('Your model was prepared with an earlier version of the app.'),
  badge:m('Earlier version'),
  intro:m('{file} still works and builds as it is. Since then the app prepares a model like yours better:'),
  outro:m('Click Prepare model again to use them. Your other choices stay as they are.'),
  prepare:m('Prepare model again'),
  keep:m('Keep it as it is'),
  dot:m('Prepared with an earlier version of the app'),
  moving:m('Moving parts: long panels that hang from the upper arm ({names}) are now carried by the chest, so they swing with the body instead of with the arm.'),
  shins:m('Feet: with the legs on the hero’s joints, only the shins get shorter now, so shoes taller than the hero’s feet stand on the floor (Shorten the shins).'),
};
/** The help line of each Feet on the floor card (English; translated where it is drawn). */
export const FLOOR_HELP: Record<FloorFit,string> = {
  ankles: m('The fit lines up your model’s ankles with the hero’s, as before. Feet taller than the hero’s (heels, thick soles) then reach below the floor, shorter ones float.'),
  legs: m('Scales everything below the hips up or down so the soles touch the floor. The hips, body and arms stay on the hero’s joints, but your model’s knees and ankles move off the hero’s (up when the legs get shorter), so the ankle movement can look a little off.'),
  lift: m('Moves the whole model up or down so the soles touch the floor. Nothing is stretched, but the body, arms and hands sit that much off the hero’s joints (and the gun).'),
  shins: m('Shortens (or lengthens) only the shins so the soles touch the floor; the hips and knees stay on the hero’s joints, and the feet turn about your model’s own ankles. For Leg joints that put the legs on the hero’s joints, with a model that has its own skeleton.'),
};
/** Smoother hips: the three hip fixes, in the order of the page (`fitting.rs HIP_HELPERS`, `HIP_BLEND`, `HIP_PUSH`). */
export const HIP_FIX_KEYS=['fit_hip_helpers','fit_hip_blend','fit_hip_push'] as const;
export type HipFixKey=typeof HIP_FIX_KEYS[number];
/** Model fitting → Leg joints (Preserve source proportions only); the same choices as `retarget.py LEG_JOINT_MODES` and Rust `fitting::LEG_JOINT_MODES`. */
export const LEG_JOINT_MODES = ['pelvis','hips','scaled','scaled_joints','joints'] as const;
export type LegJointFit = typeof LEG_JOINT_MODES[number];
/** Choices that put the legs on the hero's joints: Feet on the floor takes only `ON_JOINTS_FLOORS` with them. */
export const LEGS_ON_HERO_JOINTS: readonly LegJointFit[] = ['scaled_joints','joints'];
export const LEG_JOINT_CHOICES: [LegJointFit,string][] = [
  ['pelvis','As before (body placed by the pelvis bone) · default'],
  ['joints','Hip joints, and legs on the hero’s joints (no resizing) · recommended if the knees stretch'],
  ['hips','Place the body by the hip joints'],
  ['scaled','Hip joints, and resize the character to the hero’s leg length'],
  ['scaled_joints','Hip joints, resize, and legs on the hero’s joints'],
];
/** The help line of each Leg joints card (English; translated where it is drawn). The two
 * choices that resize the character end with the same caution about stretched shoulders. */
export const LEG_JOINT_HELP: Record<LegJointFit,string> = {
  pelvis: m('The body is placed by your model’s pelvis bone, as before. When that bone sits away from the hip joints, the body can lean a little and the knees and ankles sit off the hero’s, so knees can stretch in deep bends (jumping, crouching). If they do, try the recommended choice: Hip joints, and legs on the hero’s joints (no resizing).'),
  hips: m('Places and turns the body by its hip joints instead of the pelvis bone. Nothing is resized; the knees and ankles usually come closer to the hero’s, but legs longer or shorter than the hero’s still leave them a little off.'),
  scaled: m('Also scales the whole character evenly so its legs are as long as the hero’s. The character becomes smaller or larger by the ratio of the leg lengths, head and arms included, so the upper body moves relative to the hero’s skeleton and hands and head sit a little differently. Resizing can stretch the shoulders while the arms are aligned to the hero’s joints, so try it only when the other choices do not suit your character.'),
  scaled_joints: m('Scales the character as above and puts the hips, knees and ankles exactly on the hero’s joints. Thighs and shins are lengthened or shortened to the hero’s (their thickness stays), so the knees bend where the hero’s do; the upper body moves relative to the hero’s skeleton. Resizing can stretch the shoulders while the arms are aligned to the hero’s joints, so try it only when the other choices do not suit your character.'),
  joints: m('The one to try when the default leaves the knees stretching. Puts the hips, knees and ankles exactly on the hero’s joints without resizing the character. Thighs and shins are lengthened or shortened to the hero’s (their thickness stays); the upper body keeps its size and moves relative to the hero’s skeleton, so hands and head sit a little differently.'),
};
/** Two whole sentences shown one after the other (a space in English, none in Chinese). */
export const nextSentence=(first:string,next:string)=>tc('sentences','{first} {next}',{first,next});
/** What a conversion measured for Leg joints (`rest_alignment.leg_joint_fit`, inches). */
export interface LegFitAudit {policy:string;mode:LegJointFit;applied:boolean;ignored_reason?:string|null;/** This fit's own scale; the size really used is it times `character_size` (`characterSize.ts sizeUsed`). */body_scale:number;/** The Character size of this conversion in percent, when it is not 100. */character_size?:number;length_scale?:Record<string,number>;lean_degrees?:number;joint_offsets_inches:Record<string,number>;knee_gap_at_90_degrees_inches?:number|null;measured_after_floor?:boolean}
/** One plain line about the measured leg fit, or null without measurements. */
export function legFitLine(audit:LegFitAudit|null|undefined):string|null{
  if(!audit)return null;
  const o=audit.joint_offsets_inches??{},knees=[o.knee_L,o.knee_R].filter((v):v is number=>typeof v==='number');
  if(!knees.length)return null;
  const knee=Math.max(...knees),gap=audit.knee_gap_at_90_degrees_inches??0,size=Math.round((audit.body_scale??1)*(audit.character_size??100));
  const lengths=audit.length_scale??{},thigh=lengths.thigh_L,shin=lengths.shin_L;
  const values={knee:knee.toFixed(1),gap:gap.toFixed(1),size};
  let line=gap>=0.05&&knee>=0.05?t('This conversion: knees {knee} in from the hero’s knee joints, about {gap} in of stretch in a 90° bend. Character size {size}%.',values)
    :t('This conversion: knees {knee} in from the hero’s knee joints. Character size {size}%.',values);
  if((audit.mode==='scaled_joints'||audit.mode==='joints')&&typeof thigh==='number'&&typeof shin==='number')line=nextSentence(line,t('Thighs {thigh}%, shins {shin}% of their length.',{thigh:Math.round(thigh*100),shin:Math.round(shin*100)}));
  if(audit.ignored_reason)line=nextSentence(line,t('Leg joints is not used for this hero (its unusual proportions have their own fit).'));
  return line;
}
/** Model fitting → Arms → Your model's own arms: the limits of a hero with extreme proportions
 * (long arm, uneven arms, short legs), equal to Rust `own_arms::EXTREME_LIMITS` and `retarget.py`
 * (the Rust test reads this line). Only the arms keep the own arms from being made: a hero with
 * short legs only is fitted as an ordinary hero. */
export const OWN_ARMS_EXTREME_LIMITS=[1.05,0.10,1.45] as const;
/** Whether the hero has a long or uneven arm the own arms are not made for (Rust `own_arms::extreme_hero`):
 * from the hero's joints and the reviewed body roles; false when a role is missing (the conversion
 * then decides, and fits the arms to the hero with the same reason). */
export function ownArmsExtremeHero(target:readonly {name:string;position:Vec3}[],roles:Partial<Record<Role,string>>|undefined):boolean{
  const at=new Map(target.map(bone=>[bone.name,bone.position] as const));
  const p=(role:string)=>{const name=(roles as Record<string,string|undefined>|undefined)?.[role];return name===undefined?undefined:at.get(name);};
  const length=(a:string,b:string)=>{const u=p(a),v=p(b);return u&&v?Math.hypot(u[0]-v[0],u[1]-v[1],u[2]-v[2]):undefined;};
  const torso=length('pelvis','head');
  if(torso===undefined||torso<1e-6)return false;
  const arm=(s:string)=>{const a=length(`upperarm_${s}`,`forearm_${s}`),b=length(`forearm_${s}`,`hand_${s}`);return a===undefined||b===undefined?undefined:(a+b)/torso;};
  const leg=(s:string)=>{const a=length(`thigh_${s}`,`shin_${s}`),b=length(`shin_${s}`,`foot_${s}`);return a===undefined||b===undefined?undefined:a+b;};
  const left=arm('L'),right=arm('R'),legL=leg('L'),legR=leg('R');
  if(left===undefined||right===undefined||legL===undefined||legR===undefined)return false;
  const [longArm,asymmetry]=OWN_ARMS_EXTREME_LIMITS;
  return Math.max(left,right)>longArm||Math.abs(left-right)/Math.max(Math.min(left,right),1e-6)>asymmetry;
}
/** What a conversion with Preserve source proportions, own arms made (Rust `OwnArmsSummary`). */
export interface OwnArmsSummary {shoulders_inches:number;hero_shoulders_inches:number;parts_on_arms:number}
/** Why a conversion fitted the arms to the hero although the model's own arms were chosen (Rust `own_arms::Fallback`). */
export type OwnArmsFallbackReason='no_skeleton'|'hero'|'bones'|'cloth'|'poses'|'game_unread'|'failed'|'reach';
export interface OwnArmsFallback {reason:OwnArmsFallbackReason;detail?:string|null;/** The Character size in percent, when it alone kept the arms from reaching. */character_size?:number|null}
/** Why the model's own arms cannot be made for this project, as far as the page knows before converting
 * (Rust `service::own_arms_use`): no skeleton, a tested cloth setup for this hero, or a hero with a long or
 * uneven arm; null when they can be (the conversion may still find a reason). */
export function ownArmsBlocked(project:{model_input_mode:string;original_model:string;customization:{enabled?:boolean;physics?:{enabled?:boolean;hero_path?:string}}},extremeHero:boolean):OwnArmsFallbackReason|null{
  if(project.model_input_mode!=='rigged_humanoid')return 'no_skeleton';
  if(!ownAnklesFor(project))return 'cloth';
  return extremeHero?'hero':null;
}
/** The plain line saying why the arms are fitted to the hero instead of the model's own arms. `size`: the Character size
 * in percent, when it alone is the reason. */
export function ownArmsFallbackLine(reason:OwnArmsFallbackReason,hero:string,size?:number|null):string{
  if(size)return t('Character size {size}% kept your model’s own arms from reaching the hero’s hands, so the app fitted the arms to the hero. At 100% they reach.',{size});
  switch(reason){
    case 'no_skeleton':return t('Your model’s own arms need a skeleton, and this model has none, so the app fits the arms to the hero.');
    case 'cloth':return t('Your model’s own arms add arm bones that the tested cloth setup for this hero was not made with, so the app fits the arms to the hero.');
    case 'poses':return t('Your model’s own arms need the hero’s animations, and they could not be read, so the app fitted the arms to the hero. Check that the game is chosen in Settings, then prepare the model again.');
    case 'game_unread':return t('Some of the game’s files could not be read, for example because the game is being updated, so your model’s own arms could not be made and the app fitted the arms to the hero. Prepare the model again when the game is ready.');
    case 'failed':return t('Your model’s own arms could not be made from this model, so the app fitted the arms to the hero.');
    case 'reach':return t('Your model’s own arms could not reach the hero’s hands in its animations (a hand stayed more than 4 in away), so the app fitted the arms to the hero.');
    default:return t('Your model’s own arms are not ready for {hero} yet, so the app fits the arms to the hero.',{hero});
  }
}
/** A small triangle mesh: x, y, z per vertex and three vertex indices per triangle. */
export interface Shape {positions:number[];triangles:number[]}
/** gun_file: the gun comes from the Gun tab's gun file. attach_kind "placed": moved into the hand by its grip; "bone_part": the vertices of one merged mesh fully on a bone below a hand (objects names that bone). side: the hand of a gun-file pair. */
export interface WeaponCandidate {id:string;objects:string[];vertices:number;bounds:[Vec3,Vec3];sample:Vec3[];attach_bone?:string|null;attach_kind:string;keywords:string[];elongation:number;gun_file?:boolean;/** Deform bones the gun objects are weighted to. */bones?:string[];side?:Hand|null;/** Centres of the parts named for the front, rear and grip. */hints?:{front?:Vec3;rear?:Vec3;grip?:Vec3};/** The gun as a small solid mesh for the fit preview. */shape?:Shape}
/** One gun of a gun-file pair: where it went and the charm bones it keeps. */
export interface GunFileGun {side:Hand|null;objects:string[];bone?:string|null;hand?:string|null;placed:boolean;charm_bones?:string[]}
/** What Blender did with the gun file: its kept objects and the bone holding them (each gun of a pair under guns). */
export interface WeaponFileReceipt {policy:string;file:string;objects:string[];bone?:string|null;hand?:string|null;placed:boolean;guns?:GunFileGun[];charm_bones?:string[]}
export interface WeaponFileRecord {selection:{source:string;source_files?:SourceProof[]};source:string;source_sha256:string;hand?:string|null;left_hand?:string|null}
/** One gun of a dual-wield hero (points are omitted here). */
export interface WeaponSide {side:Hand;meshes:string[];primary:string[];bones:string[];shape?:Shape}
export interface WeaponReference {policy:string;source:'meshes'|'skeleton'|string;separate_model:boolean;meshes:string[];primary:string[];model_meshes:string[];bones:string[];notes:string[];/** A gun in each hand (Haze). */sides?:WeaponSide[];/** Gun meshes whose files could not be read. */unreadable?:string[];/** The hero's weapon is part of its body mesh (no gun mesh, no separate model). */gun_in_body?:boolean;/** The hero's gun(s) and body as small solid meshes for the fit preview. */shape?:Shape;body_shape?:Shape;/** The hero holding its gun (first frame of its idle clip): the posed body and each hand's rest-to-stance matrix. */stance?:WeaponStance}
export interface WeaponStance {clip:string;body_shape:Shape;hands:Partial<Record<Hand,number[][]>>}
/** The left hand of a dual-wield hero: your gun for it (empty = a copy of the right gun), or keep the hero's own gun. */
export type WeaponHand = {objects?:string[];keep?:boolean;flip?:boolean;roll?:number;/** Degrees the muzzle tilts up and turns to the gun's right, around the grip. */pitch?:number;yaw?:number;scale?:number;offset?:Vec3;bone?:string};
/** Saved as options.weapon. action: replace = fit to the hero's gun; remove = leave out; keep = follow the hand bones. The adjustments are the right (or only) gun's. */
export type WeaponChoice = {enabled?:boolean;action?:''|'replace'|'remove'|'keep';objects?:string[];fit?:'match'|'keep_size';flip?:boolean;roll?:number;/** Degrees the muzzle tilts up and turns to the gun's right, around the grip. */pitch?:number;yaw?:number;scale?:number;offset?:Vec3;skin?:'auto'|'rigid';bone?:string;left?:WeaponHand;/** Join each gun's parts into one mesh (default on). */merge?:boolean};
export interface WeaponFrame {grip:Vec3;muzzle:Vec3;forward:Vec3;up:Vec3;length:number;confidence:string;notes:string[];/** How the barrel direction was found: hint, names, grip, shape, bones, flipped or flipped_names (flipped against the part names). */direction?:string}
export interface WeaponFit {policy:string;source:WeaponFrame;target:WeaponFrame;matrix:number[][];scale:number;muzzle_offset_mm:number;skin:string;skin_bones:string[];notes:string[]}
/** One hand of the preview; no fit when the hero keeps its own gun in that hand. */
export interface WeaponHandPreview {side:Hand;fit:WeaponFit|null;fitted:Vec3[];reference:Vec3[]}
export interface WeaponPreview {fit:WeaponFit;fitted:Vec3[];reference:Vec3[];/** Both hands of a dual-wield hero. */hands?:WeaponHandPreview[];/** The hero's body around the guns. */body?:Vec3[]}
/** Bone weights without their skeleton (worker.py `missing_skeleton`): the armature was deleted or never saved with the mesh. */
export interface MissingSkeleton {policy:string;/** Vertex groups that carry weights on the kept character meshes. */groups:number;meshes:string[];/** An armature modifier without its object was on one of them. */modifier:boolean}
export interface Inspection {/** Present only when the file has bone weights but no skeleton. */missing_skeleton?:MissingSkeleton;scene?:SceneReceipt;weapons?:WeaponCandidate[];source_helpers?:{policy:string;rigid_body_meshes:number;joint_empties:number;warning:string;objects:{name:string;kind:string}[]}[];warnings?:string[];armatures:number;bones:Bone[];vertices:number;bounds:[Vec3,Vec3];meshes:{name:string;vertices:number;polygons:number;materials:string[];disconnected_components:number}[];morphs:{name:string;mesh:string;shape:string;/** On one of the model file's own meshes (an expression can be baked from it); unset in analyses saved before the mark. */own?:boolean;/** Per bone, the share of what the key moves down that the bone carries (`made_mouth.py`; absent before the measure). */down_weights?:Record<string,number>;/** The panel of an MMD file's morph (brows, eyes, mouth, other); absent for other files and in analyses saved before it was read. */panel?:'brows'|'eyes'|'mouth'|'other'}[];weighted_bones:string[];suggested_mode:PreparationMode;humanoid:Identification|LandmarkEstimate;status:string;/** Result of adding breast bones for breast motion. */breast_bones?:{policy:string;status:string;reason?:string;bones?:string[]};weapon_file?:WeaponFileReceipt;/** The source rig's own MMD/VRM spring settings by bone (source_springs.py). */springs?:Record<string,import('./springs').SpringValues>}
export interface FollowProposal {anchor:string;target:string;group:string;automatic:boolean;reason:string}
export interface MappingEntry {source:string;target:string|null;group:string;label:string;reason:string;automatic:boolean;follow?:FollowProposal;
  /** A twin of an arm bone: that arm bone (`automap::MappingEntry::twin`). */twin?:string}
export interface MappingAssistance {policy:string;entries:MappingEntry[];labels:Record<string,string>;warnings:string[];anchors?:Record<string,string>;arm_deformation?:Record<string,{target:string;role:Role;kind:'shoulder'|'twist'}>;preset?:string}
export interface Suggestions {source?:Identification;target:Identification;mapping:Record<string,string>;assistance?:MappingAssistance}
export interface ScaleAudit {policy:string;bone_count:number;local_scale_tolerance:number;world_scale_tolerance:number;world_joint_tolerance_mm:number;max_local_scale_delta:number;max_world_scale_delta:number;max_world_joint_delta_mm:number;max_omitted_scale_world_joint_drift_mm:number;max_omitted_scale_world_scale_drift:number;approximated_bones:number;scaled_bones:number;bones:{name:string;original_scale:number;export_scale:number;local_scale_delta:number;cumulative_scale:number;original_cumulative_scale:number;world_scale_delta:number;world_joint_delta_mm:number;omitted_scale_world_joint_drift_mm:number}[];original_skeleton_modified:boolean;exact_scale_preservation:boolean;world_inverse_bind_consistent:boolean;native_compiler_validated:boolean}
export type SourceProof = {relative:string;sha256:string};
export interface ClothingSelection {source:string;mode:string;source_files?:SourceProof[]}
export interface StaticFace {enabled?:boolean;mode?:string;weights?:Record<string,number>}
export interface PropSelection extends PropChoices {mode?:string;source_files?:SourceProof[]}
export interface PropRecord {selection:PropSelection;source:string;source_sha256:string;analysis:Inspection}
export interface GeometryRecord {props:PropRecord[];face:StaticFace|null}
export interface PreparationAnalysis {/** The app's own copy of the model file, and its checksum. */source:string;source_sha256:string;/** The user's model file (`relative` is empty) and the files beside it that went into the model. Missing where an earlier check's record is gone. */source_files?:SourceProof[];source_original:string;/** For a check of the app's own copy: the user's file behind that copy, where it is known. */own_model_file?:{path:string;sha256:string};source_input:{received:string;resolved:string;cwd:string};root:string;target_model:string;target_sha256:string;target_skeleton:Skeleton;target:PreparedBone[];target_scale_audit:ScaleAudit;analysis:Inspection;suggestions:Suggestions;rotation:Vec3;geometry_customization:GeometryRecord;clothing:{selection:ClothingSelection;source:string;source_sha256:string}|null;weapon_reference?:WeaponReference|null;weapon_suggestion?:WeaponChoice|null;/** Breast bones added in Blender for this inspection. */breast_generation?:JsonValue|null;/** The gun file this inspection added. */weapon_file?:WeaponFileRecord|null}
/** Keep unfinished review values while saving; native review determines readiness. */
export interface PreparationOptions {/** The turn the user gave the model file (`modelTurn.ts`); absent where none was typed. */source_rotation?:Vec3;source_roles?:Partial<Record<Role,string>>;target_roles?:Partial<Record<Role,string>>;mapping?:Record<string,string>;mapping_anchors?:Record<string,string>;follow_motion_reviewed?:boolean;preserve_physics_bones?:boolean;physics_roots?:string[];physics_offered?:string[];automatic_secondary_motion?:boolean;/** Optional gentle breast motion (off by default). */breast_motion?:boolean;/** Optional butt motion, separate from breasts (off by default). */butt_motion?:boolean;/** Part types chosen during preparation, for example breast. */physics_kinds?:Record<string,string>;shape_key_mode?:''|'current_static'|'basis_static';fit_mode?:'match_target'|'preserve_proportions';fit_arm_joints?:boolean;/** Bend the fingers to the hero's resting curl (default on). */fit_finger_curl?:boolean;/** Model fitting → Put finger joints on the hero's, Preserve source proportions only (default on; off keeps the model's own finger joints). */fit_finger_joints?:boolean;/** Model fitting → Turn the feet toward the hero's, Preserve source proportions on a rigged source only (default on; off keeps the model's own foot direction). */fit_foot_turn?:boolean;/** Model fitting → Arms (Preserve source proportions): true is Your model's own arms, on bones of their own where they can be made (a rigged source, an ordinary hero; elsewhere the arms are fitted to the hero and the conversion says why); false is Arms fitted to the hero. Absent (a project saved before the choice) is false; a new project gets Settings → Arms for new models at its first check. Kept, and not used, with Match hero proportions. */fit_own_arms?:boolean;/** Model fitting → Feet on the floor (default ankles: the fit as before). */fit_floor?:FloorFit;/** Model fitting → Character size, Preserve source proportions only: a whole percent of the automatic size, 80 to 125 (absent: 100). Kept, and not used, with Match hero proportions. */fit_character_size?:number;/** Model fitting → Leg joints, Preserve source proportions only (default pelvis: the fit as before). */fit_leg_joints?:LegJointFit;/** Fit & review → Legs → Smoother hips → Hip details (`fitting.rs HIP_HELPERS`, `HIP_BLEND`, `HIP_PUSH`): each true when chosen, absent when not (never stored false, so a project that chose none prepares as before). */fit_hip_helpers?:boolean;fit_hip_blend?:boolean;fit_hip_push?:boolean;arm_skinning?:'source'|'smooth_twist';landmarks?:Partial<Record<Role,number[]>>;influence_limit?:number;reviewed?:boolean;complete_mapping?:boolean;scene?:SceneChoices;weapon?:WeaponChoice;/** Gun file: take the gun from this file instead of the character file. */weapon_source?:string;/** Fit & review → Face in the game (Beta, off when absent): the model's jaw and eyes follow the hero's (`face.rs`). */face_follows_hero?:boolean;/** The model's own bone per face part ("" leaves the part on the head). */face_bones?:Record<string,string>;/** A blink in the clips made from the user's animations (absent: none). */face_blink?:{every_seconds?:number;closed_seconds?:number;closed_degrees?:number};/** The movement the app adds to the hero's own animations (Face in the game, listed heroes only; absent: none). */face_motion?:{eyes_degrees?:number;jaw_degrees?:number};/** Blink from the model's own shape key ('mesh/key'; a model without eyelid bones, listed heroes only): `made_lids.py` gives the points it moves to the hero's upper eyelids at conversion. */face_blink_shape?:string;/** Mouth from the model's own open-mouth shape key ('mesh/key'; lips that do not follow the jaw bone, listed heroes only, with the app moving the mouth): `made_mouth.py` gives the points it moves to the hero's jaw at conversion, for the saved jaw amount. */face_mouth_shape?:string;[key:string]:JsonValue|undefined}
/** Review issues the page fixes in one click (Rust `following::STALE_KIND`, `secondary_bones::STALE_GROUPS_KIND`,
 * `leg_chains::ARM_TWINS_KIND`). */
export type IssueKind='stale_following'|'stale_physics_groups'|'arm_twins';
export interface ReviewIssue {tab:string;message:string;scope?:string;roles?:string[];bones?:string[];/** Set for a problem with a one-click fix (an `IssueKind`). */kind?:string}
export interface PreparationResult {dmx:string;blend:string;report:string;textures:string;target_model:string;warnings:string[];/** Leg joints as this conversion measured it (Preserve source proportions). */leg_fit?:LegFitAudit|null;/** The own arms this conversion made (absent without them). */own_arms?:OwnArmsSummary|null;/** Why this conversion fitted the arms to the hero although the own arms were chosen. */own_arms_fallback?:OwnArmsFallback|null;/** Face in the game: where this conversion put the model's eyes against the hero's (inches; up_inches negative below). */face_reach?:FaceReach|null;/** Face in the game: the lips already follow the jaw bone, so the model kept its weights although a mouth shape key was chosen, and is the same at any jaw angle. */mouth_kept?:boolean}
/** How far the model's eyes sit from the hero's eye bones after a conversion (the farther side). */
export interface FaceReach {eyes_inches:number;up_inches:number;/** The Character size in percent, when it is not 100. */character_size?:number|null;/** Where the eyes would sit at 100 % (absent when not measured). */eyes_inches_at_100?:number|null}
export interface PreparationReview {target_model:string;dmx_sha256:string;options:PreparationOptions;warnings:string[];attached_prop_meshes:string[];materials:Record<string,Material>;meshes:{name:string;vertices:number;polygons:number}[];rest_alignment_policy:string;native_compiler_validated:boolean;in_game_validated:boolean}
/** The project's choices a check of the model file read (Rust `service::CheckedWith`; null: never chosen). `rotation` is the orientation asked for. */
export interface CheckedWith {scene:SceneChoices|null;breast_motion:boolean|null;mode:string;rotation:Vec3}
/** What a saved preparation was made with (Rust `service::MadeWith`); `source` is the model file as the user chose it. `checked_with` is absent for a check of an earlier version. */
export interface MadeWith {options:PreparationOptions;mode:string;source:string;rotation:Vec3;/** The turn the check was asked for, zeros for none; also for a check of an earlier version. */asked_turn:Vec3;checked_with?:CheckedWith;/** As in `PreparationResult`. */mouth_kept?:boolean;/** The expression baked into the model (absent without one). */expression?:StaticFace}
export interface ResumedPreparation {analysis:PreparationAnalysis;result:PreparationResult;report:PreparationReview;/** Without it the present choices count as those the model was made with. */made_with?:MadeWith}
