// i18n-area: backend-motion
/** The fit checks of a replacement clip and why a file does not fit (Rust `motion.rs`), shown in the interface language.
 * Display only: the build, the log and what is copied keep the English. */
import { closed } from '../build/words';
import { getLanguage, m, tc } from '../i18n';
import { backendTexts } from '../i18n/backendText';
import { shownReason } from '../components/Notifications';
import { showMotionReason } from './reasonTexts';

/** The checks said whole, or with numbers or a name. */
const CHECKS = [
  m("Bone tracks differ: {here} here, {game} in the game's clip"),
  m('Made for another skeleton: {skeleton}'),
  m("The bones sampled in model space differ from the game's clip"),
  m('Same skeleton and bone tracks ({count})'),
  m('Same skeleton and bone tracks'),
  m('Same length: {seconds} s, {frames} frames'),
  m('Same length and frames'),
  m("Length differs: {seconds} s, {frames} frames here; the game's clip is {gameSeconds} s, {gameFrames} frames"),
  m('Same events, root motion and timing marks'),
  m('Nothing else in the file is changed'),
  m('The file could not be read as a compiled animation clip'),
  m('The file could not be read'),
  m('A .vnmclip that names an animation DMX'),
  m('The DMX holds an animation'),
  m("Made for this clip's skeleton"),
  m('No separate additive base file'),
  m('Every skeleton it names is in the game'),
  m('A compiled .vnmclip_c, or a .vnmclip that names an animation DMX'),
];
/** What differs of the events and the movement: Rust joins them with ", " and makes the first letter a capital. */
const EVENTS = [
  m('events differ from the original ({changed} of {count})'),
  m('root motion differs'),
  m('timing marks differ'),
];
const OTHER = m('Other parts of the file changed: {parts}');
/** The parts it can name; any other is a field's own name, which stays. */
const PARTS = [m('resource version'), m('its references could not be read'), m('resource references'), m('other data blocks')];
/** Every template (for the test against the source). */
export const FIT_TEXTS: readonly string[] = [...CHECKS, ...EVENTS, OTHER, ...PARTS];

const each = (show: (part: string) => string) => (parts: string) => parts.split(', ').map(show).join(tc('fit parts', ', '));
const showEvents = each(backendTexts(EVENTS));
const showCheck = backendTexts([...CHECKS, OTHER], { values: { parts: each(backendTexts(PARTS)) } });
/** A fit check's line in the interface language. */
export function shownCheck(label: string): string {
  if (getLanguage() === 'en') return label;
  const shown = showCheck(label);
  if (shown !== label) return shown;
  const lower = label.slice(0, 1).toLowerCase() + label.slice(1), events = showEvents(lower);
  return events === lower ? label : events;
}

const CHINESE = /[\u3000-\u9fff]/;
/** A reason as a sentence: closed with the stop of the language it is in (one the app has no words for stays as it came). */
export const asSentence = (reason: string) => CHINESE.test(reason) ? closed(reason, tc('sentence end', '.')) : closed(reason);
/** Why the build refuses the file, as a sentence. */
export const fitReason = (reason: string) => { const shown = showMotionReason(reason); return asSentence(shown === reason ? shownReason(reason) : shown); };
