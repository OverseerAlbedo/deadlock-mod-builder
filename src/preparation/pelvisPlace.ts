import { LEGS_ON_HERO_JOINTS, OWN_ARMS_EXTREME_LIMITS, ownArmsBlocked, ownArmsExtremeHero, type LegFitAudit, type PreparationAnalysis, type PreparationOptions, type Vec3 } from './models';
import type { Project } from '../models';

/** Preserve source proportions places the body by the pelvis role bone (Leg joints "pelvis", the
 * default). When that bone sits further than this share of the body height from the midpoint of
 * the two thigh joints, the legs end up off the hero's (some MMD rigs put it well behind the hips).
 * Nothing changes by itself: the check results only suggest the Leg joints choice "joints". */
export const PELVIS_AWAY_SHARE=0.05;

const distance=(a:Vec3,b:Vec3)=>Math.hypot(a[0]-b[0],a[1]-b[1],a[2]-b[2]);

/** How far the pelvis role bone sits from the midpoint of the thigh joints, as a share of the body
 * height (head joint above the lower ankle joint), from the inspection's rest bones and the chosen
 * body roles; null when a role or a bone is missing. */
export function pelvisAway(analysis:PreparationAnalysis,options:PreparationOptions):number|null{
  const roles=options.source_roles??{};
  const place=(role:'pelvis'|'thigh_L'|'thigh_R'|'head'|'foot_L'|'foot_R'):Vec3|null=>{
    const name=roles[role];
    return (name&&analysis.analysis.bones.find(b=>b.name===name)?.position)||null;
  };
  const pelvis=place('pelvis'),left=place('thigh_L'),right=place('thigh_R'),head=place('head'),footL=place('foot_L'),footR=place('foot_R');
  if(!pelvis||!left||!right||!head||!footL||!footR)return null;
  const height=head[2]-Math.min(footL[2],footR[2]);
  if(!(height>1e-6))return null;
  const middle:Vec3=[(left[0]+right[0])/2,(left[1]+right[1])/2,(left[2]+right[2])/2];
  return distance(pelvis,middle)/height;
}

/** The share to mention in the check results, or null when the suggestion does not apply: a rigged
 * character with Preserve source proportions, Leg joints unset or "pelvis", and the pelvis bone
 * further than `PELVIS_AWAY_SHARE` of the body height from the hip joints. */
export function pelvisSuggestion(analysis:PreparationAnalysis|null|undefined,project:Project,options:PreparationOptions):number|null{
  if(!analysis||project.model_input_mode!=='rigged_humanoid'||options.fit_mode!=='preserve_proportions')return null;
  if((options.fit_leg_joints??'pelvis')!=='pelvis')return null;
  const share=pelvisAway(analysis,options);
  return share!==null&&share>PELVIS_AWAY_SHARE?share:null;
}

/** Whether the hero's legs are short for its body as the fit measures them (`retarget.py hero_extremes`
 * 'legs', Rust `own_arms::extreme_hero`): both legs (thigh to shin to foot joint) over twice the torso
 * (pelvis to head) below the third of `OWN_ARMS_EXTREME_LIMITS`; false when a role or a bone is missing. */
export function shortLegsHero(target:readonly {name:string;position:Vec3}[],roles:Partial<Record<string,string>>|undefined):boolean{
  const at=new Map(target.map(bone=>[bone.name,bone.position] as const));
  const p=(role:string)=>{const name=roles?.[role];return name===undefined?undefined:at.get(name);};
  const length=(a:string,b:string)=>{const u=p(a),v=p(b);return u&&v?distance(u,v):undefined;};
  const torso=length('pelvis','head');
  const legs=['L','R'].map(s=>{const a=length(`thigh_${s}`,`shin_${s}`),b=length(`shin_${s}`,`foot_${s}`);return a===undefined||b===undefined?undefined:a+b;});
  if(torso===undefined||torso<1e-6||legs.some(leg=>leg===undefined))return false;
  return (legs[0]!+legs[1]!)/(2*torso)<OWN_ARMS_EXTREME_LIMITS[2];
}

/** With the model's own arms, a hero whose only unusual proportion is short legs is fitted as an ordinary
 * hero (`retarget.py proportion_maps`, `own_lengths_kept`): the model keeps its own leg lengths, so its
 * knees sit off the hero's knee joints. The check results then suggest Leg joints "joints" (knees on the
 * hero's joints; Feet on the floor's default shortens the shins), only while neither Leg joints nor Feet on
 * the floor was ever chosen. Nothing is chosen by itself. */
export function shortLegsSuggestion(analysis:PreparationAnalysis|null|undefined,project:Project,options:PreparationOptions):boolean{
  if(!analysis||project.model_input_mode!=='rigged_humanoid'||options.fit_mode!=='preserve_proportions')return false;
  if(options.fit_own_arms!==true||options.fit_leg_joints!==undefined||options.fit_floor!==undefined)return false;
  const roles=options.target_roles;
  if(ownArmsBlocked(project,ownArmsExtremeHero(analysis.target,roles))!==null)return false;
  return shortLegsHero(analysis.target,roles);
}

/** The hero's body height (head joint above the lower ankle joint, in the hero's units, which the
 * leg-fit measurements share: inches), from its joints and the reviewed hero roles; null when a role
 * or a bone is missing. */
export function heroHeight(target:readonly {name:string;position:Vec3}[],roles:Partial<Record<string,string>>|undefined):number|null{
  const at=new Map(target.map(bone=>[bone.name,bone.position] as const));
  const p=(role:string)=>{const name=roles?.[role];return name===undefined?undefined:at.get(name);};
  const head=p('head'),left=p('foot_L'),right=p('foot_R');
  if(!head||!left||!right)return null;
  const height=head[2]-Math.min(left[2],right[2]);
  return height>1e-6?height:null;
}

/** The knee offset the last conversion measured (`leg_fit`, the farther knee), when it is large enough
 * to suggest Leg joints "joints": over `PELVIS_AWAY_SHARE` of the hero's body height, the share the
 * pelvis suggestion above uses for legs that end up off the hero's. The knees then fold the shin's skin
 * when they bend deeply (a jump). Only for the choice that conversion used (a changed choice waits
 * for the next one), a rigged character with Preserve source proportions, Leg joints applied and not
 * already on the hero's joints. A suggestion only: nothing is chosen or saved by itself. */
export function kneeSuggestion(analysis:PreparationAnalysis|null|undefined,project:Project,options:PreparationOptions,leg:LegFitAudit|null|undefined):{inches:number;share:number}|null{
  if(!analysis||!leg||project.model_input_mode!=='rigged_humanoid'||options.fit_mode!=='preserve_proportions')return null;
  const current=options.fit_leg_joints??'pelvis';
  if(LEGS_ON_HERO_JOINTS.includes(current)||leg.mode!==current||!leg.applied||leg.ignored_reason)return null;
  const offsets=leg.joint_offsets_inches??{},knees=[offsets.knee_L,offsets.knee_R].filter((v):v is number=>typeof v==='number');
  const height=heroHeight(analysis.target,options.target_roles);
  if(!knees.length||height===null)return null;
  const inches=Math.max(...knees),share=inches/height;
  return share>PELVIS_AWAY_SHARE?{inches,share}:null;
}
