// i18n-area: backend-prepare
/** The items of Prepare model's check list that the review (Rust `service::review_issues`,
 * `algorithms::review_issues_for`, `fitting::mode`, the gun plan of `weapon.rs`, the body-following matches of
 * `following.rs`, the kept moving parts of `secondary_bones.rs`, `provenance.rs`) writes, shown in the interface
 * language where the list is drawn (`CheckResults`). The issue itself keeps the English: it is what is compared,
 * thrown and logged. An item without a template (an error of the source file itself) comes as it is. Bone and file names stay as they come; a body role is named as the role list names it. */
import { lookup, m, mc, t, tc } from '../i18n';
import { backendTexts } from '../i18n/backendText';
import { nameList } from '../build/words';

export const REVIEW_ISSUE_TEXTS = [
  m('This source has {count} shape keys. On the {tab} tab, choose Keep the saved shape (static), Use the base shape (static) or Choose an expression (static). Animated morphs are not exported; the original source keeps its shape keys.'),
  m("These bones carry the skin of the arms but follow another joint, so the arms would stay behind while the hands go with the hero's: {list}. Each starts at an arm joint beside the arm bone. On the {tab} tab, press {button} so they follow the arms."),
  m("Model fitting: Feet on the floor → Shorten the shins needs a model with its own skeleton, because the feet then turn about the model's own ankles. In Fit & review → Feet, choose another Feet on the floor option."),
  m("Model fitting: Feet on the floor → Shorten the shins works only with Preserve source proportions and a Leg joints choice that puts the legs on the hero's joints. In Fit & review → Legs, choose Hip joints, and legs on the hero's joints, or choose another Feet on the floor option, then prepare the model again."),
  m("Model fitting: Feet on the floor → Shorten or lengthen the legs and Move the whole character up or down cannot be used with a Leg joints choice that puts the legs on the hero's joints; they would take them off the joints again. In Fit & review → Feet, choose Line up the ankles or Shorten the shins, then prepare the model again."),
  // Input mode, body roles, weighted bones and leg joints (`algorithms.rs`).
  m('Switch to the suggested input mode before preparing.'),
  m('Choose {scope} bones for: {roles}.'),
  m('{side} roles: {error}'),
  m('Choose targets for weighted source bones: {bones}.'),
  m('{name} is a parallel leg joint of {primary}; re-detect body mapping so both skin chains use the same leg joint.'),
  m('{source} must map to {target} to match the reviewed {role} role.'),
  m('Keeping existing physics bones requires an already rigged source.'),
  m('Enter three finite coordinates for: {roles}.'),
  // Body-following matches (`following.rs`).
  m('The body-following match for {name} no longer fits your body roles. On the {tab} tab, press {button}, or choose a target for {name}.'),
  m('{count} body-following matches no longer fit your body roles ({list}). On the {tab} tab, press {button}, or choose targets for these bones.'),
  m('Invalid body-following mapping data.'),
  m('Review the {count} body-following mappings: their original independent twist, corrective, face or physics motion will not be reproduced.'),
  // Moving parts (`secondary_bones.rs`).
  m('Some saved moving parts are no longer found in your model. On the {tab} tab, press {button} (or {check} if you changed the model file).'),
  m('Keep existing physics bones must be on or off.'),
  m('Choose the detected physics groups to keep.'),
  m('The fitted gun has no weapon bone for its charms. Inspect the source again.'),
  m('Choose a valid target attachment for source physics bones.'),
  m('A preserved physics bone has a conflicting or unsupported name: {name}'),
  // The kept moving parts as a whole (`kept_bones_problem`, `too_many_groups_message`).
  m('The moving parts {first} and {second} share bones, so they cannot both be kept. On the {tab} tab, keep only one of them.'),
  m('The kept moving parts have {total} bones, more than the limit of {limit}. The largest, with their bone counts: {largest}. On the {tab} tab, leave some of them out until the total is {limit} or less; a part that is left out follows the body and stays still.'),
  m('Automatic motion can move at most {limit} moving-part groups, and {total} are kept. The largest families of groups (one body bone and one name), with their group counts: {families}. On the {tab} tab, untick whole families or other groups until {limit} or fewer are kept; a part that is left out follows the body and stays still.'),
  // Saved Model fitting values (`fitting.rs`).
  m('Choose a supported Arm skinning option in Fit & review.'),
  m('Model fitting: Align arms to hero joints must be enabled or disabled.'),
  m('Model fitting: Bend fingers like the hero must be enabled or disabled.'),
  m("Model fitting: Put finger joints on the hero's must be enabled or disabled."),
  m('Model fitting: the own-arms choice must be on or off.'),
  m("Model fitting: Turn the feet toward the hero's must be enabled or disabled."),
  m('Model fitting: Character size must be a whole number from 80 to 125 percent.'),
  m('Model fitting: choose a supported Feet on the floor option.'),
  m('Model fitting: choose a supported Leg joints option.'),
  m('Choose a supported Model fitting option in Fit & review.'),
  // The gun (`service.rs`, `weapon.rs`, `provenance.rs`).
  m('Choose the gun to use for this weapon model in the Gun tab.'),
  m('Choose a supported Shape key handling option on the {tab} tab.'),
  m('The gun has too little valid geometry to measure.'),
  m('The gun has no length to measure.'),
  m("This hero's skeleton has no weapon bone to fit a gun to. Choose 'Keep my gun in the hand as an accessory' or 'Keep the hero's gun' for the gun."),
  m("This hero has a weapon bone but no muzzle bone; the gun direction cannot be measured. Choose 'Keep my gun in the hand as an accessory'."),
  m("The hero's muzzle and grip bones coincide; the gun direction cannot be measured."),
  m('Invalid weapon choices. Reset the Gun tab.'),
  m("Choose what to do with the gun: fit it to the hero's gun, leave it out, or keep it on the hand."),
  m('Choose a supported weapon fit option.'),
  m('Weapon scale, roll, pitch, yaw and offset must be finite and within range.'),
  m('The weapon scale could not be computed.'),
  m('The chosen weapon bone is not in the hero skeleton: {bone}'),
  m("This hero's skeleton has no weapon bone to attach the gun to."),
  m('The chosen gun is no longer in the inspected source. Inspect the source again and choose the gun in the Gun tab.'),
  m('Choose which object in the source is the gun (Gun tab).'),
  m("The hero's original gun has not been measured. Inspect the source again."),
  m('Choose which object in the source is the gun.'),
  // What stops a conversion whose check is of another model file or of other props.
  m('The model file changed since the model was checked. On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.'),
  m('The attached props changed since the model was checked. On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.'),
  m('The gun file changed since the model was checked: {path}. On Prepare model, click Load and check only (under Model file & orientation), then prepare the model again.'),
  m('The gun file is not where it was when the model was checked: {path}. Put it back, or choose it again. If you choose it again, click Load and check only on Prepare model (under Model file & orientation), then prepare the model again.'),
  m('The gun file changed since the model was checked. On Prepare model, click Load and check only (under Model file & orientation), then prepare the model again.'),
];
/** Why a skeleton's body roles do not make a humanoid (`algorithms::identify`), after "{side} roles: ". */
export const ROLE_ERROR_TEXTS = [
  m('Assign humanoid roles: {roles}'),
  m('Hierarchy mismatch: {child} is not below {parent}.'),
  m('Orient the humanoid upright (Z up).'),
  m('Head/pelvis/leg positions are not upright humanoid landmarks.'),
  m('Review left/right spatial separation: {part}'),
  m('Implausible segment: {child} → {parent}'),
  m('Duplicate bone names.'),
  m('Bone references a missing parent.'),
  m('Invalid landmark/bone override.'),
];
/** The words Rust puts into an item. */
const WORDS: Record<string, string> = {
  target: mc('bone scope', 'target'), source: mc('bone scope', 'source'),
  Target: mc('role side', 'Target'), Source: mc('role side', 'Source'),
  thigh: mc('body part', 'thigh'), upperarm: mc('body part', 'upperarm'), hand: mc('body part', 'hand'), foot: mc('body part', 'foot'),
};
const word = (context: string) => (value: string) => (Object.prototype.hasOwnProperty.call(WORDS, value) ? tc(context, WORDS[value]) : value);
/** One kept group and one family of groups in the moving-part limits (Rust `KEPT_GROUP_SIZE`, `GROUP_FAMILY_SIZE`). */
export const GROUP_SIZE_TEXTS = [m('{root} ({count})'), m('{stem} on {anchor} ({count})')];
const groupSize = backendTexts(GROUP_SIZE_TEXTS);
/** "root (12), other (9)": each in the interface language, joined by the list mark. */
const sizeList = (value: string) => nameList(value.split(', ').map(groupSize));
/** "a → b, c → d and 2 more" (Rust `arm_twins_message`): the list mark and the rest in the interface language. */
const MORE = m('{list} and {count} more');
function boneList(value: string): string {
  const more = / and (\d+) more$/.exec(value);
  const list = nameList((more ? value.slice(0, more.index) : value).split(', '));
  return more ? t(MORE, { list, count: more[1] }) : list;
}
/** A body role id ("thigh_L") as the role list names it. */
const role = (id: string) => tc('role id', id);
const roleList = (value: string) => nameList(value.split(', ').map(role));
const pageName = (name: string) => lookup(name, name);
const roleError = backendTexts(ROLE_ERROR_TEXTS, { values: { roles: roleList, child: role, parent: role, part: word('body part') } });
/** A check-list item as shown. */
export const shownIssue = backendTexts(REVIEW_ISSUE_TEXTS, {
  values: {
    tab: pageName, button: pageName, check: pageName, list: boneList, bones: boneList, roles: roleList, role,
    scope: word('bone scope'), side: word('role side'), error: roleError,
    largest: sizeList, families: sizeList,
  },
});
