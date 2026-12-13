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
/** The starts of a hero's reason, each followed by Rust's details. */
const HERO_REASONS = [
  m('The hero this clip is taken from is not in the game any more. Choose another hero for the clip on the Motion page'),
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
  exportScript: SKELETON_LINES as readonly string[],
};

const hero = (name: string) => shownHero(name);
const showWhy = backendTexts(WHY, { values: { hero, otherHero: hero } });
const why = (text: string) => text.split('; ').map(showWhy).join(tc('list separator', '; '));
const showWhole = backendTexts([...WHOLE, ...SKELETON_LINES], { values: { start: backendTexts(SKELETON), advice: backendTexts(SKELETON) } });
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
