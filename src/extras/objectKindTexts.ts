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
  m("While its animation plays, the game changes the shape of its own object; your object keeps its own shape"),
];
/** A part kept as the game's own (`kept_part_line`), named by the game's file. */
const KEPT_PART = m("Its {part}, kept as the game's own");

/** Every template (for the test against the Rust source); the feature words are checked as words. */
export const OBJECT_KIND_TEXTS: readonly string[] = [...SUBJECTS, ...MOVING, WITH, MOVING_PARTS, ...KEPT, KEPT_PART];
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
export const showKeptItem = backendTexts([...KEPT, KEPT_PART]);
/** Why an object is not offered (the `REASON_` constants). */
export const OBJECT_REASONS: readonly string[] = [
  m("It has a skeleton; objects with bones cannot be replaced yet."),
  m("It has collision (a physics shape); objects with collision cannot be replaced yet."),
  m("It has hitboxes; objects that can be hit cannot be replaced yet."),
  m("It is animated; animated objects cannot be replaced yet."),
  m("It has attachment points that effects or code follow; such objects cannot be replaced yet."),
  m("It has several materials; only objects with one material can be replaced so far."),
  m("It has no material."),
  m("The game also places it as an object of its own, not only through an effect; such objects cannot be replaced yet."),
  m("The game archive does not hold this model."),
  m("The game's file of this model could not be read."),
  m("The game does not draw this model: it only blocks players, shots or sight, and what is seen there is an effect. A replacement would not show."),
  m("A rebuild of this object does not come out as the game has it, for a cause not yet found; it cannot be replaced yet."),
  m("Its collision is made of hull or mesh shapes; only spheres and capsules can be kept so far."),
  m("It has an outline drawn around it; objects with an outline cannot be replaced yet."),
  m("It has body groups (parts an effect switches between); such objects cannot be replaced yet."),
  m("Its animation is not played through an animation graph; such objects cannot be replaced yet."),
  m("It has several bones; objects with more than one bone cannot be replaced yet."),
  m("It breaks into pieces when destroyed; such objects cannot be replaced yet."),
  m("Its body groups are stored in an older form that a rebuild cannot keep; such objects cannot be replaced yet."),
  m("Its body groups' parts are bound to different bones; such objects cannot be replaced yet."),
  m("Its animations are arranged in folders, which a rebuild cannot keep in the game's order; such objects cannot be replaced yet."),
  m("Its animation data lists its bones in an order a rebuild cannot keep; such objects cannot be replaced yet."),
  m("It has cloth (parts the game simulates); objects with cloth cannot be replaced yet."),
  m("Its cloth moves bones whose names a rebuild writes otherwise, so the game's cloth could not find them; such objects cannot be replaced yet."),
  m("Its animation data lists its bones in another order than the object's skeleton; such objects cannot be replaced yet."),
  m("Its collision is made of hull or mesh shapes that move with its bones; such objects cannot be replaced yet."),
  m("Its collision is stored in a form the app cannot read, so what it is bound to cannot be checked; such objects cannot be replaced yet."),
  m("Its skeleton stores a bone's resting turn in a form a rebuild writes otherwise; such objects cannot be replaced yet."),
  m("Its skeleton stores a bone's resting size in a form a rebuild writes otherwise; such objects cannot be replaced yet."),
  m("The game changes this object's own shape while it plays, which a replacement cannot carry yet."),
  m("Its bone constraints are stored with a precision a rebuild does not keep; such objects cannot be replaced yet."),
  m("Its collision moves with its bones, and a rebuild lists those bones in another order than the game's; such objects cannot be replaced yet."),
  m("Its game data is stored in an order a rebuild cannot keep; such objects cannot be replaced yet."),
  m("It draws several meshes in one level of detail; such objects cannot be replaced yet."),
];
export const showObjectReason = backendTexts(OBJECT_REASONS);
/** An object found by its file name (`NAMED_AS_PLACED`, `FOUND_BY_FILE_NAME`): the name it takes from the listed
 * object beside it, and the line that says so. */
export const PLACED_TEXTS: readonly string[] = [
  m('{name}, as placed'),
  m('Found by its file name, next to “{name}”. No game data names it: the game places it itself, and the data does not say when it shows.'),
];
const showPlaced = backendTexts([PLACED_TEXTS[0]]);
export const shownObjectName = (entry: { name: string; found_by?: string }) => (entry.found_by ? showPlaced(entry.name) : entry.name);
export const showFoundBy = backendTexts([PLACED_TEXTS[1]]);
/** `GAME_LOOK_ALWAYS` and `GAME_LOOK_SOMETIMES`, and the two lines of `collision_fit`. */
export const OBJECT_LINES: readonly string[] = [
  m("The game's effects draw this object in one of the game's own looks of it, with the game's materials for that look. Your object's shape shows in game; its colors and images do not."),
  m("Some of the game's effects draw this object in one of the game's own looks of it, with the game's materials for that look. There your object's shape shows, but not its colors and images."),
  m("Your object fits the game's collision: it sticks out by up to {mine} in, the game's own object by {theirs} in."),
  m("Your object sticks out of the game's collision by up to {mine} in (the game's own object by {theirs} in): players would be blocked by, or walk through, something that does not match what they see."),
];
export const showObjectLine = backendTexts(OBJECT_LINES);
/** The player's note for an object whose animations the app cannot read (`object_motion.rs` NOT_READ). */
export const OBJECT_MOTION_TEXTS: readonly string[] = [m("The game animates this object in a way the app cannot show here, so the object is shown at rest.")];
export const showMotionNote = backendTexts(OBJECT_MOTION_TEXTS);
