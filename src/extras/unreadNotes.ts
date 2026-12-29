// i18n-area: backend-extras
/** The notes of the back end about game files it could not read, for example while the game is being updated, over
 * the lists of Extras and in the reason of a single entry, in the interface language. Rust writes them from
 * `deadlock_components::unread` (`UNREAD`, `note_of`, `warning`); unreadNotes.test.ts compares the words with its
 * sources. Display only: the answer's English stays as it came, and code that asks for a note reads that. */
import { nameList } from "../build/words";
import { m, t } from "../i18n";
import { backendTexts } from "../i18n/backendText";

/** The reason itself: alone in an entry, a clause in the notes below. */
export const UNREAD_REASON = m("Some of the game's files could not be read, for example because the game is being updated");
/** The notes that hold the reason of one part of the list. */
export const PART_NOTES = [
  m("Could not read heroes image references: {reason}. Name-based images are still shown."),
  m("Could not read abilities image references: {reason}. Name-based images are still shown."),
  m("effects discovery: {reason}"),
  m("audio discovery: {reason}"),
  m("hero colors discovery: {reason}"),
  m("The hero's model could not be read for the effects it names: {reason}"),
];
/** The note that a list lacks something, with or without the parts it lacks. */
export const LIST_NOTES = [
  m("Some of the game's files could not be read, so this list is not complete. The game may be updating. Click Reload assets when the update is done."),
  m("Some of the game's files could not be read, so this list is not complete ({parts}). The game may be updating. Click Reload assets when the update is done."),
];
/** What a page does without: a file of the game that holds it could not be read, or is not there. */
export const WITHOUT_NOTES = [
  m("The game's ability definitions could not be read, so effects are not grouped by ability."),
  m("The game's English names were not found beside the game files; internal names are shown."),
  m("The game's English item names were not found beside the game archive; internal names are shown."),
  m("The game's price per tier was not found (scripts/generic_data.vdata_c); prices are not shown."),
];
/** The parts of a hero's list, as `LIST_NOTES` names them. */
export const LIST_PARTS: Record<string, string> = { images: m("images"), animations: m("animations"), effects: m("effects"), sounds: m("sounds"), colors: m("colors") };
const part = (name: string) => (Object.prototype.hasOwnProperty.call(LIST_PARTS, name) ? t(LIST_PARTS[name]) : name);

const showReason = backendTexts([UNREAD_REASON]);
/** A note or a reason as it is drawn; one that is none of these comes back as it came. */
export const showUnreadNote: (note: string) => string = backendTexts([UNREAD_REASON, ...PART_NOTES, ...LIST_NOTES, ...WITHOUT_NOTES], {
  values: { reason: showReason, parts: (value) => nameList(value.split(", ").map(part)) },
});
