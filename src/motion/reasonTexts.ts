// i18n-area: backend-motion
/** Motion: the reasons Rust gives why a clip cannot be taken from another hero or made from an
 * animation (`hero_clips.rs`, `clip_making.rs`, the skeleton line of `animation_export.py`), shown
 * in the interface language. Display only: what is saved, logged or reported stays English. */
import { m, tc } from '../i18n';
import { backendTexts } from '../i18n/backendText';
import { shownHero } from '../i18n/gameNames';

/** The reasons said whole. */
const WHOLE = [
  // This hero's clip cannot be taken (`taken_clip_check`).
  m('This clip cannot be taken from another hero. The game adds it on top of other clips (a lean or a layer, not a full pose), and only full poses can be taken. A compiled clip file can still replace it.'),
  m('This clip cannot be taken from another hero. It holds a single pose, not a motion. A compiled clip file can still replace it.'),
  m('This clip cannot be taken from another hero. The game stores some of its bones measured from the model instead of from their parent bone, which the app does not write. A compiled clip file can still replace it.'),
  m('This clip cannot be taken from another hero. Some of its bones change size while it plays, or a bone of the body changes size or hangs below one that does, which the app does not write. A compiled clip file can still replace it.'),
  m('This clip cannot be taken from another hero. The game stores it in a way the app does not write. A compiled clip file can still replace it.'),
  // The other hero's clip cannot be used (the clip list).
  m("That clip of the other hero cannot be used. The game adds it on top of other clips (a lean or a layer, not a full pose): choose one of that hero's full-pose clips."),
  m("That clip of the other hero cannot be used. The game samples some of its bones in the model's space, which the app does not read: choose another of that hero's clips."),
  // This clip cannot be made from an animation (`made_clip_check`).
  m('This clip cannot be made from an animation. The game adds it on top of other clips (a lean, not a full pose), and the app can only make full poses. A compiled clip file can still replace it.'),
  m("This clip cannot be made from an animation. The game samples some of its bones in the model's space, which the app does not write. A compiled clip file can still replace it."),
  m('This clip cannot be made from an animation. It holds a single pose, not a motion. A compiled clip file can still replace it.'),
  m('This clip cannot be made from an animation. Some of its bones change size while it plays, which the app does not write. A compiled clip file can still replace it.'),
  // The prepared model cannot be used yet, or never (`fit_error`).
  m('Prepare the model first: a clip is made from an animation of the prepared character'),
  m('This character was prepared before clips could be made from an animation. Prepare the model again on Prepare model, then make the clip'),
  m('This project uses a ready-made DMX model. A clip is made from an animation of a rigged character that the app prepared: prepare your rigged character file on Prepare model, then make the clip'),
  m('This model was prepared without a skeleton of its own (Unrigged humanoid), so there is no animation of it to make a clip from. A clip is made from an animation of a rigged character that the app prepared: prepare a rigged character file on Prepare model, then make the clip'),
];
/** Why a clip file cannot replace the game's clip (`motion.rs`: the build's own checks of a compiled clip and of a `.vnmclip`). */
const FILES = [
  m('Animation resource version differs from the selected original clip.'),
  m('Animation bone track count differs from the original skeleton.'),
  m('Animation replacement changes protected clip metadata. Keep the original skeleton, timing, events, root motion, curves and graph contract.'),
  m('Animation replacement changes original resource dependencies.'),
  m('Animation replacement changes unsupported runtime blocks.'),
  m('Animation replacement needs a compiled .vnmclip_c or authored .vnmclip with animation DMX; the file was not packaged. An animation in a Blender, FBX or glTF file is made into a clip with Make it from my animation where the clip is listed: on the Motion page, or on the Select screen page for an animation of a menu screen.'),
  m('Animation DATA lacks required clip field: {key}'),
  m('Non-finite animation value'),
  m('Animation flags must be booleans.'),
  m('Secondary animation nesting exceeds its supported bound.'),
  m('Animation has no valid VNMSKEL skeleton reference.'),
  m('Animation has invalid frame count, duration or additive flag.'),
  m('Animation compressed pose layout is incomplete.'),
  m('Animation uses an unreviewed or incomplete track compression layout.'),
  m('Animation has invalid compression ranges.'),
  m('Animation compression range overflows native float32 transforms.'),
  m('Animation has an invalid constant rotation.'),
  m('Animation has unsupported track read offsets.'),
  m('Animation has an unsupported noncontiguous pose sample layout.'),
  m('Animation has invalid compressed quaternion bits.'),
  m('Animation has an invalid compressed quaternion: omitted component must be largest.'),
  m('Animation clip has unsupported external/trailing payloads.'),
  m('Animation clip requires exactly one DATA block.'),
  m('VNMCLIP must name an animation DMX.'),
  m('VNMCLIP source must name an animation DMX relative to its document folder.'),
  m('The referenced DMX contains no animation clip; export an animation, not only a mesh.'),
  m("VNMCLIP must use the selected clip's original animation skeleton: {skeleton}"),
  m('External additive-base authoring inputs require a separate reviewed import; use a compiled VNMCLIP replacement for now.'),
  m('Secondary animation skeletons must be an array.'),
  m('Animation skeleton is missing from the selected game: {skeleton}'),
];
/** Why a held menu pose was put on the floor, was not turned or went by the head (`clip_author.rs`, its `HELD_` texts). */
const HELD = [
  m('No pelvis bone: the pose was put on the floor instead'),
  m('No single head bone (named head, or one bone ending in _head): the pose was put on the floor instead'),
  m('No two shoulder bones (arm_upper_L and arm_upper_R)'),
  m("The shoulders stand one above the other in this pose or in the hero's own"),
  m("The camera of this screen was not found in the game's files"),
  m("No foot bones: the head was put at the height of the hero's own pose instead"),
];
/** The starts of a hero's reason, each followed by Rust's details. */
const HERO_REASONS = [
  m('The hero this clip is taken from is not in the game any more. Choose another hero for the clip where it is listed: on the Motion page, or on the Select screen page for an animation of a menu screen'),
  m("The other hero's clip could not be read"),
  m('These two heroes do not share the body a clip is carried on'),
  m("This hero's own animations cannot be carried onto its clips: its skeleton lacks the body a clip is carried on"),
];
const WITH_DETAIL = m('{reason}: {detail}');
const WITH_WHY = m('{reason} ({why}).');
/** Why two bodies differ (`body_mismatch`), several joined by "; "; the last for a hero's own body. */
const WHY = [m('{hero} has no {bones}'), m('{bone} hangs from {parent} on {hero} and from {other} on {otherHero}'), m('{bone} hangs from {parent} on {hero}')];
/** Another skeleton in the animation file (`animation_export.py`). */
const SKELETON = [
  m("This file's skeleton differs from your prepared character"),
  m('Animate the file you prepared, or a copy of it.'),
];
const SKELETON_LINES = [
  m('{start} (the bone {bone} is missing). {advice}'),
  m('{start} (the bone {bone} is not where it was when you prepared). {advice}'),
];

/** Every template, by the files that write it (for the test against the source). */
export const MOTION_REASON_TEXTS = {
  heroClips: [...WHOLE.slice(0, 7), ...HERO_REASONS, WITH_DETAIL, WITH_WHY, ...WHY] as readonly string[],
  clipMaking: [...WHOLE.slice(7), ...SKELETON] as readonly string[],
  heldPose: HELD as readonly string[],
  clipFile: FILES as readonly string[],
  exportScript: SKELETON_LINES as readonly string[],
};

const hero = (name: string) => shownHero(name);
const showWhy = backendTexts(WHY, { values: { hero, otherHero: hero } });
const why = (text: string) => text.split('; ').map(showWhy).join(tc('list separator', '; '));
const showWhole = backendTexts([...WHOLE, ...FILES, ...HELD, ...SKELETON_LINES], { values: { start: backendTexts(SKELETON), advice: backendTexts(SKELETON) } });
const showHeroReason = backendTexts([...HERO_REASONS, WITH_DETAIL, WITH_WHY], { values: { reason: backendTexts(HERO_REASONS), why } });
/** A reason Rust gave on the Motion page, in the interface language. The forms with details apply only
 * to a line that starts with a hero reason, so any other line with a colon or brackets comes as it came. */
export const showMotionReason = (line: string) =>
  HERO_REASONS.some((reason) => line.startsWith(reason)) ? showHeroReason(line) : showWhole(line);

/** A reason's first sentence and the rest (cut after its first ". " or "。"), or null for one
 * sentence: the page shows the first in bold. */
export function leadCut(text: string): [string, string] | null {
  const stop = /\. |。(?=.)/.exec(text);
  if (!stop) return null;
  const end = stop.index + 1;
  return [text.slice(0, end), text.slice(end).trimStart()];
}
