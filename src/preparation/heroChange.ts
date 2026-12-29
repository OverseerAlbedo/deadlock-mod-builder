// Another hero for a project: Rust `Project::change_hero` clears the preparation choices, which are made anew for the hero. The ones
// that say something about the user's model, not about the hero, stay, as Make a copy for another hero carries them.
import type { Project } from '../models';

/** `Carried` in Rust `hero_copy.rs PREPARATION_KEYS`. The body roles are on the model's own bones; the joint matches and the gun fit
 * are not here: they are of the hero's skeleton and gun. */
export const KEPT_FOR_ANOTHER_HERO:readonly string[]=['source_roles','landmarks','source_rotation','scene','weapon_source','physics_roots','physics_offered','physics_kinds','physics_springs',
  'preserve_physics_bones','automatic_secondary_motion','breast_motion','butt_motion','shape_key_mode','fit_mode','fit_arm_joints','fit_finger_curl','fit_finger_joints','fit_foot_turn','fit_own_arms',
  'face_follows_hero','face_bones','fit_floor','fit_leg_joints','fit_character_size','fit_hip_helpers','fit_hip_blend','fit_hip_push','arm_skinning','influence_limit'];
/** `changed`, the project with its new hero, with the choices of `before` that stay. What it already holds is newer (the turn read
 * from the record). Kept body roles come with empty ones on the hero: the first check then makes those and the joint matches from them. */
export function withKeptChoices(before:Project,changed:Project):Project{
  if(before.original_model===changed.original_model)return changed;
  const kept=Object.fromEntries(Object.entries(before.preparation_options).filter(([key])=>KEPT_FOR_ANOTHER_HERO.includes(key)));
  return {...changed,preparation_options:{...kept,...kept.source_roles?{target_roles:{}}:{},...changed.preparation_options}};
}
