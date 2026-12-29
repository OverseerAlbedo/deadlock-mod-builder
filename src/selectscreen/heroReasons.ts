// i18n-area: selectscreen
/** Select screen: why a hero's tags, colors or name area cannot be set, as Rust writes it (`hero_tags.rs`
 * `KEYS_*`, `TEXT_MISSING`, `CLASSES_UNKNOWN`, `AREA_CLASSES_UNKNOWN`; `unread.rs` `GAME_ARCHIVE`), shown in the interface language.
 * Display only: the answer's English stays as it came. */
import { m } from '../i18n';
import { backendTexts } from '../i18n/backendText';

export const HERO_REASONS = [
  m("The game's hero definitions could not be read, so this hero's tags are not known."),
  m("No hero of the installed game loads this project's hero model, so its tags are not known."),
  m('The installed game has this hero switched off, so it shows no tags for it.'),
  m("The game's data does not give this hero three tags."),
  m("The game's definitions for this hero name different tags."),
  m("The game's hero text was not found beside the game archive (resource/localization/citadel_heroes, with an English file that holds the hero tags). Check the Deadlock folder in Settings."),
  m('Could not read the game archive'),
  m("The colors of this project's hero cannot be set: no enabled hero of the installed game loads its model, or the game's hero definitions could not be read."),
  m("The name area of this project's hero cannot be set: no enabled hero of the installed game loads its model, or the game's hero definitions could not be read."),
] as const;

/** A reason from the back end in the interface language (one that matches none comes back as it came). */
export const showHeroReason: (reason: string) => string = backendTexts(HERO_REASONS);
