import type { PreparationAnalysis, PreparationOptions } from '../models';
import { PhysicsBoneChoices } from '../PhysicsBoneChoices';
import { chestPairBones, heldBreastRoots, movingBreasts, breastMotionOptions, buttBones, buttMotionOptions, hangsFromGun, type PhysicsGroup } from '../secondary-bones';
/** The Moving parts tab. `marked`: the group a label on the character pointed at. */
export function MovingPartsPanel({physics,analysis,options,changeOptions,busy,inspect,marked,motionRoots}:{physics:PhysicsGroup[];analysis:PreparationAnalysis;options:PreparationOptions;changeOptions:(values:Partial<PreparationOptions>)=>void;busy:boolean;inspect:(auto?:boolean)=>Promise<void>;marked?:string;motionRoots?:string[]}){
  return (
    <PhysicsBoneChoices groups={physics} gunParts={physics.filter(g=>hangsFromGun(g.root,analysis.analysis.bones,options.source_roles??{})).map(g=>g.root)} options={options} change={changeOptions} busy={busy} marked={marked} motionRoots={motionRoots} breasts={{count:chestPairBones(analysis.analysis.bones,analysis.analysis.weighted_bones,options.source_roles??{}).length,moving:movingBreasts(analysis.analysis.bones,analysis.analysis.weighted_bones,options).length,toggle:enabled=>changeOptions(breastMotionOptions(analysis.analysis.bones,analysis.analysis.weighted_bones,options,enabled)),added:Boolean(analysis.breast_generation),result:analysis.analysis.breast_bones,reinspect:()=>void inspect(),held:heldBreastRoots(analysis.analysis.bones,analysis.analysis.weighted_bones,options)}} butts={{count:buttBones(analysis.analysis.bones,analysis.analysis.weighted_bones,options.source_roles??{}).length,toggle:enabled=>changeOptions(buttMotionOptions(analysis.analysis.bones,analysis.analysis.weighted_bones,options,enabled))}}/>
  );
}
