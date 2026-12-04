// i18n-area: backend-extras
/** Extras → Effects: the group headings and colour channel roles Rust writes (`effect_trees.rs`,
 * `effect_colors.rs`), shown in the interface language. Ability names as the game's text has them in that
 * language (`shownAbility`, by the group's record); file names stay as they
 * come. Display only: what is saved, searched and compared stays English. */
import { m } from '../i18n';
import { backendTexts } from '../i18n/backendText';
import { shownAbility, shownHero } from '../i18n/gameNames';

/** The headings of the weapon groups and the two groups without a definition. */
const GROUPS = [m('Weapon'), m('Second weapon'), m('Melee'), m('Used elsewhere in the game'), m("Other files in {hero}'s folders")];
/** A weapon group with its definition's name (`groupTrees`). */
const WITH_RECORD = m('{group} · {record}');
/** What a colour channel is (`Strip::role`). */
const ROLES = [
  m("the part's own color"),
  m('color set to this'),
  m('outline color'),
  m('blend color when drawn'),
  m("tint at the trail's head"),
  m("tint at the trail's tail"),
  m('tint applied when drawn'),
  m('fades to this color over its life'),
  m('fades to a random color between these'),
  m('lighting tint, random between these'),
  m('starting color, random between these'),
  m('texture replaced by a gradient of these colors'),
  m('color over its life'),
];
/** A gradient's role: a base, then what drives it (`with_driver`). */
const DRIVEN = [m('color {driver}'), m('tint applied when drawn, changing {driver}')];
const DRIVERS = [
  m('over its life'),
  m('across its particles'),
  m('picked at random along it'),
  m("over the effect's time"),
  m('changing with noise'),
  m('chosen by the game while it plays'),
];

/** Every template, by the Rust file that writes it (for the test against the source). */
export const EFFECT_TEXTS = {
  trees: [...GROUPS] as readonly string[],
  colors: [...ROLES, ...DRIVEN] as readonly string[],
  /** Checked as quoted literals. */
  drivers: DRIVERS as readonly string[],
};

/** The record a group key names (`ability:<record>`, `innate:…`, `weapon:…`, `melee:…`), else ''. */
const recordOf = (key: string) => (key.includes(':') ? key.slice(key.indexOf(':') + 1) : '');
/** Groups whose name is the name of their record (an ability's). */
const NAMED_BY_RECORD = /^(ability|innate):/;
/** The record of the group being shown, for the `{record}` hook. */
let naming = '';
const showGroupName = backendTexts(GROUPS, { values: { hero: shownHero } });
const showGroup = backendTexts([...GROUPS, WITH_RECORD], { values: { hero: shownHero, group: showGroupName, record: (name) => shownAbility(naming, name) } });
/** A group heading of Effects: the hero's own group by the name the interface shows for the hero, an
 * ability's by the game's name for its record (`shownAbility`), a weapon's record name likewise. */
export function showEffectGroup(group: { key: string; name: string }): string {
  if (group.key.startsWith('hero:')) return shownHero(group.name);
  if (NAMED_BY_RECORD.test(group.key)) return shownAbility(recordOf(group.key), group.name);
  naming = recordOf(group.key);
  try {
    return showGroup(group.name);
  } finally {
    naming = '';
  }
}
/** An effect's full name as shown (`name`, else `label`): a name that starts with its ability group's
 * name ("{group} · {part}", as Rust tells trees apart) starts with the group's name as shown. */
export function shownTreeName(tree: { name: string; label: string; group: string; group_name: string }): string {
  const name = tree.name || tree.label;
  const head = `${tree.group_name} · `;
  if (!tree.group_name || !NAMED_BY_RECORD.test(tree.group) || !name.startsWith(head)) return name;
  return `${showEffectGroup({ key: tree.group, name: tree.group_name })}${name.slice(tree.group_name.length)}`;
}
/** A colour channel's role in the interface language. */
export const showStripRole = backendTexts([...ROLES, ...DRIVEN], { values: { driver: backendTexts(DRIVERS) } });
