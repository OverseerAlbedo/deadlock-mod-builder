// i18n-area: prepare
// Fit & review → Proportions → Character size (`fit_character_size`; Rust `fitting.rs`, `retarget.py character_size`):
// a whole percent of the automatic size, used with Preserve source proportions only.
import { t } from '../i18n';
import { eyesAway, faceRows } from './faceInGame';
import { LEGS_ON_HERO_JOINTS, nextSentence, ownArmsFallbackLine, type FaceReach, type LegFitAudit, type LegJointFit, type PreparationOptions, type PreparationResult } from './models';

/** The smallest, the automatic and the largest size (Rust `fitting::CHARACTER_SIZE_LIMITS`). */
export const CHARACTER_SIZES={min:80,automatic:100,max:125} as const;
/** The saved size as it is stored; the automatic size when none was chosen. */
export function savedSize(options:PreparationOptions):number{
  const size=options.fit_character_size;
  return typeof size==='number'&&Number.isFinite(size)?size:CHARACTER_SIZES.automatic;
}
/** A typed or moved value as the size it stands for: a whole percent, out of range the nearest end. */
export const nearestSize=(value:number)=>Math.min(CHARACTER_SIZES.max,Math.max(CHARACTER_SIZES.min,Math.round(value)));

/** The size a conversion really gave the character, when it is not its Character size: a Leg joints choice that
 * resizes, or the own fit of a hero with unusual proportions, scales the character too. */
export function otherSizeUsed(leg:LegFitAudit|null|undefined):{used:number;legs:boolean}|null{
  if(!leg)return null;
  const used=sizeUsed(leg);
  return used===(leg.character_size??CHARACTER_SIZES.automatic)?null:{used,legs:leg.applied};
}
/** The size a conversion really gave the character, in percent (`worker.py size_used`). */
export function sizeUsed(leg:LegFitAudit):number{return Math.round((leg.body_scale??1)*(leg.character_size??CHARACTER_SIZES.automatic));}

/** The Leg joints choice that keeps hips, knees and ankles on the hero's joints at a size away from the automatic
 * one; null where they stay there already. `fittedLegs`: the hero's unusual proportions have their own fit, which
 * puts the legs on the joints with every choice. */
export function jointsChoice(options:PreparationOptions,fittedLegs:boolean):LegJointFit|null{
  const legs=options.fit_leg_joints??'pelvis';
  if(options.fit_mode!=='preserve_proportions'||savedSize(options)===CHARACTER_SIZES.automatic||fittedLegs||LEGS_ON_HERO_JOINTS.includes(legs))return null;
  return legs==='scaled'?'scaled_joints':'joints';
}

/** The Character size that alone put the eyes too far from the hero's (Rust `FaceReach::too_far_by_size`). */
export function eyesAwayBySize(reach:FaceReach|null|undefined):number|null{
  if(!reach?.character_size||typeof reach.eyes_inches_at_100!=='number'||!eyesAway(reach))return null;
  return eyesAway({...reach,eyes_inches:reach.eyes_inches_at_100})?null:reach.character_size;
}
/** The line that names the size as the cause, after the line that says where the eyes sit. */
export const eyesSizeLine=(size:number)=>t('Character size {size}% is the cause: at 100% they sit near enough.',{size});

/** What a conversion left out because of its Character size, one note each, for Prepared output. */
export function sizeNotes(result:PreparationResult,options:PreparationOptions,hero:string):string[]{
  const notes:string[]=[],arms=result.own_arms_fallback,eyes=eyesAwayBySize(result.face_reach),rows=faceRows(options);
  if(arms?.character_size)notes.push(ownArmsFallbackLine(arms.reason,hero,arms.character_size));
  if(eyes&&(rows.eyes||rows.blink))notes.push(nextSentence(t('Your character’s eyes sit about {inches} in from {hero}’s, so the eyes and the blink were left out.',{inches:Math.round(result.face_reach!.eyes_inches),hero}),eyesSizeLine(eyes)));
  return notes;
}
