// i18n-area: backend-extras
/** Extras → Objects: the kind line and the kept items Rust writes for an object it offers
 * (`ability_objects.rs`: `object_kind`'s label, the `KEPT_` items), shown in the interface language.
 * Display only: the catalog's English stays as it came. */
import { m, mc, tc } from '../i18n';
import { backendTexts } from '../i18n/backendText';
import { nameList } from '../build/words';

/** What the object is, before what it has. */
const SUBJECTS = [m('An object the game places'), m('An object an effect draws')];
/** What an object has, in Rust's words (`with`), joined by ", " and " and ". */
const FEATURES: readonly string[] = [
  mc('object feature', 'collision'),
  mc('object feature', 'one bone'),
  mc('object feature', 'attachment points'),
  mc('object feature', 'hit areas'),
  mc('object feature', 'several materials'),
  mc('object feature', 'an outline'),
  mc('object feature', 'body groups'),
  mc('object feature', 'an animation'),
];
/** An object with several bones. */
const MOVING = [m('Animated object'), m('Object with bones')];
const WITH = m('{subject}, with {features}');
const MOVING_PARTS = m('{kind} · {count} moving parts');
/** What stays the game's (`ObjectKind::kept`). */
const KEPT = [
  m('Its collision: what players bump into, stand on and shoot'),
  m('When it appears and how long it stays'),
  m('The points the game attaches effects to'),
  m('Its hit areas'),
  m("Its bone: your object moves as the game's does"),
  m('Its animations, and when the game plays them'),
  m('Its bones: each part of yours moves and turns with the bone it follows'),
  m('Its body groups: whichever part an effect picks shows your object'),
  m("Its body groups: your object shows where the game's object normally shows"),
  m("The pieces it breaks into when destroyed: the game's own pieces, not pieces of your object"),
  m("Its collision, kept unchanged from the game's own object: what players bump into, stand on and shoot"),
  m("Its animations, kept unchanged from the game's own object, and when the game plays them"),
  m("Its cloth, kept unchanged from the game's own object: only the parts of your object that follow the bones the cloth moves swing like cloth; the rest of it does not"),
  m("Its animation, kept unchanged from the game's own object. While it appears, the game makes the surface of its own object shake. Your object does not shake: it keeps its shape"),
  m("Its animation, kept unchanged from the game's own object. It only changes a setting of the game's own material, so your object does not show that change"),
];

/** Every template (for the test against the Rust source); the feature words are checked as words. */
export const OBJECT_KIND_TEXTS: readonly string[] = [...SUBJECTS, ...MOVING, WITH, MOVING_PARTS, ...KEPT];
export const OBJECT_FEATURES: readonly string[] = FEATURES;

/** "collision, one bone and an outline", each word in the interface language, as a list. */
function features(list: string): string {
  const words = list.split(/, | and /);
  if (!words.every((word) => FEATURES.includes(word))) return list;
  return nameList(words.map((word) => tc('object feature', word)));
}
/** An offered object's kind line (`kind.label`) in the interface language. */
export const showObjectKind = backendTexts([...SUBJECTS, ...MOVING, WITH, MOVING_PARTS], {
  values: { subject: backendTexts(SUBJECTS), kind: backendTexts(MOVING), features },
});
/** An item of what stays the game's (`kind.kept`) in the interface language. */
export const showKeptItem = backendTexts(KEPT);
/** The player's note for an object whose animations the app cannot read (`object_motion.rs` NOT_READ). */
export const OBJECT_MOTION_TEXTS: readonly string[] = [m("The game animates this object in a way the app cannot show here, so the object is shown at rest.")];
export const showMotionNote = backendTexts(OBJECT_MOTION_TEXTS);
