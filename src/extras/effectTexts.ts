// i18n-area: backend-extras
/** Extras → Effects: the group headings and colour channel roles Rust writes (`effect_trees.rs`,
 * `effect_colors.rs`), shown in the interface language. Ability names as the game's text has them in that
 * language (`shownAbility`, by the group's record); file names stay as they
 * come. Display only: what is saved, searched and compared stays English. */
import { nameList } from '../build/words';
import { getLanguage, m, mc, t, tc } from '../i18n';
import { backendTexts } from '../i18n/backendText';
import { shownAbility, shownHero, shownItem } from '../i18n/gameNames';
import type { EffectAlsoUsed, EffectRecordUse } from './effectTypes';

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

/** The notes of the groups the page explains (`unlinked_note`, `elsewhere_note`, `empty_ability_note`). */
const GROUP_NOTES = [
  m("Nothing in the game's definitions, the hero's model or its animations names these files. The game may still play some of them, or none."),
  m('No ability of {hero} names these, but other game effects or definitions do (see Also used by).'),
  m("The game's definitions link none of {hero}'s own effect files to this ability. If it has any, they are under Other files."),
];
/** Who else uses an effect (`also_used_by.note`): at most `ALSO_USED_NAMES` users by name (`NOTE_NAMES`), the
 * rest counted. */
export const ALSO_USED_NAMES = 6;
const USED_BY = m('Also used by: {names}');
const USED_BY_MORE = m('Also used by: {names} and {count} more');
/** A user as the note names it (`User::text`, and an effect by its label). */
const USER = {
  hero: m('{name} ({heroes})'),
  every_hero: m('{name} (every hero)'),
  item: m('{name} (item)'),
  other: m('{name} (game {file})'),
  effect: m('{name} (effect)'),
} as const;

/** The names of the effects on a part of the hero (`resources/catalog/part_effects.json`): a new group or
 * effect there needs its name here and in the catalogs (the test reads the table). */
const PART_EFFECTS = [
  m('Jetpack effects'),
  m('Standing fire'),
  m('Thrust while flying'),
  m('Launch while cooling down'),
  m('Overheat fire'),
  m('Lockout smoke and sparks'),
  m('Burst on an air dash and a wall jump'),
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
/** Why a part's own setting (Hide, Size, Opacity, Tint, Light brightness) is not offered or does not reach a
 * value (`effect_trees.rs` `offers` and `site_status`, `effect_edit.rs` `LIGHT_*` and `TINT_*`). */
const REASONS = [
  m('it draws nothing itself'),
  m("the game's file already switches it off"),
  m('only 3D model parts have {what} of their own'),
  m('the game sets its {what} while the effect plays'),
  m('this kind of part (a model) has no {what} setting to change'),
  m('the game sets {setting} while the effect plays ({input})'),
  m('no light in this part'),
  m("the game sets this light's brightness while it plays"),
  m('this light has no brightness value in its file'),
  m('this kind of light cannot be changed yet'),
  m('only a 3D model part takes a tint of its own'),
  m('it also draws other things, which would take the color too'),
  m('its model does not take the particle color (its tint is switched off)'),
  m("its model takes the color through its material's settings"),
  m("its file has colors of its own: the effect's color controls change them"),
  m("the game sets this part's color in another way"),
];
/** A light part's kind note with why its brightness stays (`light_note`). */
const KEPT_BRIGHTNESS = m('{note} Its brightness stays as it is: {reason}.');
/** Some of a part's lights stay as they are (`kept_lights`). */
const KEPT_LIGHTS = [m('1 of its {total} lights stays as it is: {reasons}'), m('{kept} of its {total} lights stay as they are: {reasons}')];
/** Why the main color cannot be reached, and the warning for black (`effect_colors.rs` `pick`). */
const PICK = [
  m("The effect's main color is too grey to take this color; choose a more colorful swatch as the main color, or change single colors instead."),
  m("This color cannot be reached exactly from the effect's main color."),
  m('Black makes glowing (additive) parts invisible.'),
];
/** What the moving preview cannot show, and how the two halves of a comparison play
 * (`tools/effect-player/Serve.cs`). */
const PLAYER = [
  m('This effect draws nothing itself; it only starts or steers other effects in the game.'),
  m('This effect only gives off light, and the preview has no surfaces for it to light.'),
  m('This effect is drawn as decals projected onto surfaces, and with the floor switched off the preview has none for them to land on.'),
  m('Parts of this effect are placed on a character model ({model}), and the preview has no model to place them on.'),
  m("This is a screen effect: in the game it covers the player's view, so it fills the preview frame."),
  m("The game's version (left) and yours (right) share the camera and the playback clock and restart together from the same random seed, so they match particle for particle; only an edit that changes how many particles a part makes can make them drift apart."),
  m("The game's version (left) and yours (right) share the camera and the playback clock and restart together, but their random numbers are not tied: they play in step in time, not particle for particle."),
];
/** The setting a reason names, as Rust writes it, to the page's own word for it. */
const SETTING_WORDS: Record<string, string> = { 'a size': 'Size', size: 'Size', 'an opacity': 'Opacity', opacity: 'Opacity', brightness: 'Brightness' };
const settingWord = (value: string) => (Object.prototype.hasOwnProperty.call(SETTING_WORDS, value) ? t(SETTING_WORDS[value]) : value);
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
  /** The notes of groups. */
  groupNotes: GROUP_NOTES as readonly string[],
  /** Checked as quoted literals. */
  drivers: DRIVERS as readonly string[],
  /** Names from the table of effects on hero parts. */
  partEffects: PART_EFFECTS as readonly string[],
  /** Why a part's own setting is not offered or does not reach a value, and the light notes. */
  reasons: [...REASONS, KEPT_BRIGHTNESS, ...KEPT_LIGHTS] as readonly string[],
  /** The main color pick's reason and warning. */
  pick: PICK as readonly string[],
  /** The moving preview helper's notes (C#). */
  player: PLAYER as readonly string[],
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
/** A group's note in the interface language. */
export const showGroupNote = backendTexts(GROUP_NOTES, { values: { hero: shownHero } });
function shownUser(user: EffectRecordUse): string {
  const name = user.kind === 'item' ? shownItem(user.record, user.name) : shownAbility(user.record, user.name);
  if (user.kind === 'hero') return user.heroes?.length ? t(USER.hero, { name, heroes: nameList(user.heroes.map(shownHero)) }) : name;
  if (user.kind === 'other') return t(USER.other, { name, file: (user.file || 'data').replace(/_/g, ' ') });
  return Object.prototype.hasOwnProperty.call(USER, user.kind) ? t(USER[user.kind], { name }) : user.text;
}
/** Who else uses an effect, as the note names them: in English the note itself, in another language made from
 * the same users, abilities and heroes by the game's names for them. */
export function showAlsoUsed(used: EffectAlsoUsed): string {
  if (getLanguage() === 'en') return used.note;
  const names = [...used.records.map(shownUser), ...used.effects.map((effect) => t(USER.effect, { name: effect.label }))];
  if (!names.length) return used.note;
  const shown = nameList(names.slice(0, ALSO_USED_NAMES));
  return names.length > ALSO_USED_NAMES ? t(USED_BY_MORE, { names: shown, count: names.length - ALSO_USED_NAMES }) : t(USED_BY, { names: shown });
}
/** Weapon groups, named "Weapon", "Second weapon" or "Melee" by Rust. */
const WEAPON_GROUP = /^(weapon|melee):/;
/** An effect's full name as shown (`name`, else `label`): a name that starts with its ability or weapon
 * group's name ("{group} · {part}", as Rust tells trees apart) starts with the group's name as shown. */
export function shownTreeName(tree: { name: string; label: string; group: string; group_name: string }): string {
  const name = tree.name || tree.label;
  const head = `${tree.group_name} · `;
  if (!tree.group_name || !name.startsWith(head)) return name;
  const rest = name.slice(tree.group_name.length);
  if (NAMED_BY_RECORD.test(tree.group)) return `${showEffectGroup({ key: tree.group, name: tree.group_name })}${rest}`;
  if (WEAPON_GROUP.test(tree.group)) return `${showGroupName(tree.group_name)}${rest}`;
  return name;
}
/** A colour channel's role in the interface language. */
export const showStripRole = backendTexts([...ROLES, ...DRIVEN], { values: { driver: backendTexts(DRIVERS) } });
const showKind = (kind: string) => ((KINDS as readonly string[]).includes(kind) ? tc('part kind', kind) : kind);
/** What a part draws, in the interface language (a mixed part's kinds each). */
export const showPartKind = (label: string) => label.split(' + ').map(showKind).join(' + ');
/** A part's kind note, or a reason it keeps its colors, in the interface language; file names, colors and the
 * game's own type names as they came. */
const showNote = backendTexts([...NOTES, ...REASONS], { values: { input: backendTexts(INPUT), why: backendTexts(TEXTURE_WHY), what: settingWord } });
const showReasonList = (list: string) => list.split('; ').map(showNote).join('; ');
export const showPartNote = backendTexts([...NOTES, ...REASONS, KEPT_BRIGHTNESS, ...KEPT_LIGHTS], {
  values: { input: backendTexts(INPUT), why: backendTexts(TEXTURE_WHY), what: settingWord, note: showNote, reason: showNote, reasons: showReasonList },
});
/** The main color pick's reason or warning, in the interface language. */
export const showPickText = backendTexts(PICK);
/** A note of the moving preview helper, in the interface language; the model's path as it came. */
export const showPlayerText = backendTexts(PLAYER);
/** A group or effect name of the effects on a part of the hero, in the interface language. */
export const showPartEffectText = backendTexts(PART_EFFECTS);
