// i18n-area: backend-extras
/** Extras → Effects: the group headings and colour channel roles Rust writes (`effect_trees.rs`,
 * `effect_colors.rs`), shown in the interface language. Ability names as the game's text has them in that
 * language (`shownAbility`, by the group's record); file names stay as they
 * come. Display only: what is saved, searched and compared stays English. */
import { m, mc, tc } from '../i18n';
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

/** The names of the effects on a part of the hero (`resources/catalog/part_effects.json`): a new group or
 * effect there needs its name here and in the catalogs (the test reads the table). */
const PART_EFFECTS = [
  m('Jetpack effects'),
  m('Standing fire'),
  m('Thrust while flying'),
  m('Launch while cooling down'),
  m('Overheat fire'),
  m('Lockout smoke and sparks'),
];

/** What a part draws (`effect_trees.rs` `kind_of`; a mixed part joins them with " + "). */
const KINDS = [mc('part kind', 'Line'), mc('part kind', 'Glow sprites'), mc('part kind', 'Trail'), mc('part kind', '3D model'), mc('part kind', 'Light'), mc('part kind', 'Decal'), mc('part kind', 'Other')];
/** The kind notes, the reasons a part keeps its colors (`effect_trees.rs` `analyse`, with the reasons
 * `effect_edit.rs` gives) and why a slider leaves a part out. */
const NOTES = [
  m("A light on nearby surfaces. It takes the effect's colors."),
  m("Its light takes the effect's colors."),
  m("This part has no color of its own in the game's files."),
  m("a 3D model that takes the color through its material's settings"),
  m('a 3D model drawn without the particle color (its tint is switched off)'),
  m("takes its color from its parent part's particles; whether it then shows the parent's new color is not proven"),
  m('the game sets this color while the effect plays (a control point)'),
  m('the color comes from an input this editor does not change ({input})'),
  m('a color value written to another particle setting, not to its color'),
  m('the color is not a 0–255 integer array'),
  m('color set by a function this edit does not change'),
  m('a model drawn with its own materials'),
  m("a decal drawn with its material's texture"),
  m("drawn with the game's status-effect shader"),
  m("the texture {name} has a color of its own ({hex}): the part's color changes, but that tint stays mixed in"),
  m('the texture {name} {why}; if it is colored, that tint stays'),
  m('this part is left out of the edit'),
  m("this part lies outside the hero's own folders and is left out unless you choose it"),
];
/** The values some notes hold. */
const INPUT = [m('color from a {type} input')];
const TEXTURE_WHY = [m('is not in the game files, so its colors were not checked'), m('could not be decoded, so its colors were not checked')];

/** Every template, by the Rust file that writes it (for the test against the source). */
export const EFFECT_TEXTS = {
  kinds: KINDS as readonly string[],
  notes: NOTES as readonly string[],
  /** Values inside the notes. */
  noteValues: [...INPUT, ...TEXTURE_WHY] as readonly string[],
  trees: [...GROUPS] as readonly string[],
  colors: [...ROLES, ...DRIVEN] as readonly string[],
  /** Checked as quoted literals. */
  drivers: DRIVERS as readonly string[],
  /** Names from the table of effects on hero parts. */
  partEffects: PART_EFFECTS as readonly string[],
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
const showKind = (kind: string) => ((KINDS as readonly string[]).includes(kind) ? tc('part kind', kind) : kind);
/** What a part draws, in the interface language (a mixed part's kinds each). */
export const showPartKind = (label: string) => label.split(' + ').map(showKind).join(' + ');
/** A part's kind note, or a reason it keeps its colors, in the interface language; file names, colors and the
 * game's own type names as they came. */
export const showPartNote = backendTexts(NOTES, { values: { input: backendTexts(INPUT), why: backendTexts(TEXTURE_WHY) } });
/** A group or effect name of the effects on a part of the hero, in the interface language. */
export const showPartEffectText = backendTexts(PART_EFFECTS);
