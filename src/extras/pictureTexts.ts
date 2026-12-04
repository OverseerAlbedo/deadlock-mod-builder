// i18n-area: backend-extras
/** Extras → Icons and the Select screen: the names and places Rust gives the hero's pictures
 * (`icon_catalog.rs`: `HERO_PICTURE_FIELDS`, `WEAPON_PICTURE_FIELD`, `BACKGROUND`, the ability and
 * "Named by" places; `icons.rs` puts what tells two rows apart in brackets after a name), shown in
 * the interface language; an ability's name as the game's text has it in that language, by its record.
 * Display only: the saved and searched English stays as it came. */
import { m } from '../i18n';
import { backendTexts } from '../i18n/backendText';
import { shownAbility } from '../i18n/gameNames';

/** The names of the pictures the game's data names. */
const NAMES = [
  m('Roster picture'),
  m('Name picture'),
  m('Name picture, other languages'),
  m('Hero card'),
  m('Hero card, gloating'),
  m('Hero card, injured'),
  m('Small portrait'),
  m('Minimap icon'),
  m('Vote sticker'),
  m('Weapon picture'),
  m('Select screen background'),
];
/** A name with what tells it apart from a row of the same name (a folder, a size, the compiler's
 * hash or a format word), as `icons.rs` writes it. */
const TOLD_APART = m('{label} ({detail})');
/** Where the game shows each picture. */
const PLACES = [
  m("The hero's card in the hero grid of the select screen"),
  m("The lettering of the hero's name on the select screen"),
  m("The lettering of the hero's name on the select screen in other languages"),
  m("The hero's card in the bar at the top of a match"),
  m("The card's gloating look in the bar at the top of a match"),
  m("The card's injured look in the bar at the top of a match"),
  m('The small picture of the hero in menus and lists'),
  m("The hero's mark on the minimap"),
  m("A sticker of the game's event voting"),
  m("The hero's weapon in the shop's weapon stats"),
  m('The picture behind the hero on the select screen'),
  m('Ability {n} in the ability bar'),
  m("Named by the weapon's definition"),
  m("Named by the melee attack's definition"),
  m('Named by the definition of {name}'),
];

/** Every template (for the test against the Rust source). */
export const PICTURE_TEXTS: readonly string[] = [...NAMES, TOLD_APART, ...PLACES];

/** The record the name or place being shown names (`PictureUse.name_record` / `place_record`), for the hooks. */
let naming = '';
const showName = backendTexts(NAMES);
/** A name: one of `NAMES`, else the game's name of the record being shown (an ability's). */
const nameOrAbility = (label: string) => {
  const shown = showName(label);
  return shown !== label ? shown : shownAbility(naming, label);
};
const showApart = backendTexts([TOLD_APART], { values: { label: nameOrAbility } });
const showPlace = backendTexts(PLACES, { values: { name: (name) => shownAbility(naming, name) } });
/** Runs `show` with `record` as the record a label or `{name}` names. */
function withRecord(record: string | null | undefined, show: () => string): string {
  naming = record ?? '';
  try {
    return show();
  } finally {
    naming = '';
  }
}
/** A picture's name as Rust gave it, in the interface language. `record` (`PictureUse.name_record`):
 * the ability the name is the name of, shown as the game's text has it in that language. */
export function showPictureName(label: string, record?: string | null): string {
  return withRecord(record, () => {
    const apart = showApart(label);
    return apart !== label ? apart : nameOrAbility(label);
  });
}
/** Where the game shows a picture, in the interface language. `record` (`PictureUse.place_record`):
 * the definition "Named by the definition of {name}" names, shown as the game's text has it. */
export function showPicturePlace(place: string, record?: string | null): string {
  return withRecord(record, () => showPlace(place));
}
