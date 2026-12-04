// i18n-area: backend-motion
/** The menu screen clips' names (`clip_names.rs`: "Menu screen: hero select"), shown in the
 * interface language: the "Menu screen:" start, and the menu words of the clips the game has.
 * Every other clip name is made from its file name and comes as it is (it stays English).
 * Display only: what is saved, compared or searched stays English. */
import { m, mc, tc } from '../i18n';
import { backendTexts } from '../i18n/backendText';

/** Rust writes "menu screen: {name}" and capitalises the line's first letter. */
const MENU = m('Menu screen: {name}');
const WORDS: readonly string[] = [
  mc('menu clip', 'hero select'),
  mc('menu clip', 'main menu'),
  mc('menu clip', 'shop'),
  mc('menu clip', 'shop idle'),
  mc('menu clip', 'hero pose'),
  mc('menu clip', 'hero reveal'),
  mc('menu clip', 'hero info'),
  mc('menu clip', 'hero mvp'),
  mc('menu clip', 'matchmaking'),
];
/** For the test against the Rust source (which writes the start in lower case). */
export const MENU_CLIP_TEXT = MENU;

const word = (text: string) => (WORDS.includes(text) ? tc('menu clip', text) : text);
/** A clip's name as shown. */
export const shownClipName = backendTexts([MENU], { values: { name: word } });
