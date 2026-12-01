import type { PreparationAnalysis, PreparationOptions, Vec3 } from './models';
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
