// i18n-area: build
/** The lines the back end answers a build, an install or an apply with about the app's own files in the addons
 * folder (the items file, the map textures file, the hero tags file), in the interface language: what the file
 * holds now, then a sentence for each thing to know about it. Rust writes them in `items_file.rs` and
 * `map_textures_file.rs` (`summary`), `shared_package.rs` (`summary`) and `shared_tags.rs`; writeLines.test.ts
 * makes them from the format strings in those sources. Names, paths and the system's own words stay as they came.
 * Display only. */
import { getLanguage, m, t } from '../i18n';
import { backendTexts } from '../i18n/backendText';
import { sentences } from './words';

/** The sentences a write answers with that hold no name and no count. */
export const WHOLE_LINES = [
  m("Items: no item change is applied now, so the app's items file was removed."),
  m("Items: the app's items file is switched off in a mod manager, so the app leaves it alone and the item changes are not applied."),
  m("Map textures: no map texture change is applied now, so the app's map textures file was removed."),
  m("Map textures: the app's map textures file is switched off in a mod manager, so the app leaves it alone and the map texture changes are not applied."),
  m("Hero tags: no installed mod sets tag words or colors now, so the app's shared package was removed."),
  m("Hero tags: the app's shared package is switched off in a mod manager, so the app leaves it alone and the tag words and colors are not applied."),
];
/** What the file holds now. The two counted words are part of the sentence, so each form stands by itself. */
const HOLDS = [
  m("Items: the app's items file {file} now holds {pictures} item picture and {names} item name of {projects}."),
  m("Items: the app's items file {file} now holds {pictures} item picture and {names} item names of {projects}."),
  m("Items: the app's items file {file} now holds {pictures} item pictures and {names} item name of {projects}."),
  m("Items: the app's items file {file} now holds {pictures} item pictures and {names} item names of {projects}."),
  m("Map textures: the app's map textures file {file} now holds {pictures} map picture on {sheets} sheet of {projects}."),
  m("Map textures: the app's map textures file {file} now holds {pictures} map picture on {sheets} sheets of {projects}."),
  m("Map textures: the app's map textures file {file} now holds {pictures} map pictures on {sheets} sheet of {projects}."),
  m("Map textures: the app's map textures file {file} now holds {pictures} map pictures on {sheets} sheets of {projects}."),
  m("Hero tags: the app's shared package {file} now holds the {parts} of the installed mods."),
];
/** What the hero tags file holds (`{parts}`), as `summary` joins it. */
export const TAG_PARTS = [
  m('tag words'),
  m('tag and icon colors'),
  m('name area'),
  m('tag words and the tag and icon colors'),
  m('tag words and the name area'),
  m('tag and icon colors and the name area'),
  m('tag words, the tag and icon colors and the name area'),
];
/** Before the sentences below when the file itself did not change. */
const HEADS = [m('Items:'), m('Map textures:'), m('Hero tags:')];
/** The sentences that follow, each known by the words before its first name. */
const MORE = [
  m('An older copy of the items file could not be removed because the game holds it ({files}): close the game and apply the item changes again.'),
  m('An older copy of the map textures file could not be removed because the game holds it ({files}): close the game and apply the map texture changes again.'),
  m('An older copy could not be removed because the game holds it ({files}): close the game and install again.'),
  m('Items: a file could not go back to its name and stays at {path} (its name: {name}).'),
  m('Map textures: a file could not go back to its name and stays at {path} (its name: {name}).'),
  m('A file could not go back to its name and stays at {path} (its name: {name}).'),
  m("These loaded files hold the same item files as the app's items file: {files}."),
  m("These loaded files hold the same map pictures as the app's map textures file: {files}."),
  m("The game shows only one package's hero text, and the app's package now comes before the hero text of {files}."),
  m('Tag words read back from mods built by an older version of the app: {names}. Build them again to keep them as they are.'),
  m("The game changed this item's picture after the change was applied, so it was left out: {picture} ({project}). Apply that project's item changes again."),
  m("A stored item picture is missing from the app's state folder, so it was left out: {picture} ({project}). Apply that project's item changes again."),
  m('Item names: {file} was not written ({reason}).'),
  m('The app could not keep what it wrote into its items file ({path}): {error}.'),
  m('The app could not keep what it wrote into its map textures file ({path}): {error}.'),
  m('The app could not keep what it wrote ({path}): {error}.'),
  m('Left out: {what}'),
];
/** Why something was left out (`{what}` above). */
export const LEFT_OUT = [
  m("A renamed item is not in the game's item list now: {item}."),
  m('The app cannot rename seasonal items yet, only replace their pictures: {item}.'),
  m("A hero tag is not in the game's English hero text now: {item}."),
  m("{picture}: This map picture is not in this version's list of map pictures."),
  m('{picture}: This map picture is not in this version of the app, so it was left out.'),
  m('{picture}: The game changed this picture sheet. This version of the app does not know where its pictures are now.'),
  m("{picture}: A stored map picture is missing from the app's state folder, so it was left out."),
];
/** A sheet's own note begins with the sheet's path. */
const SHEET = m("{sheet}: Stored uncompressed, about four times the game's size: {cause}.");
/** Hero tags that were not applied: the line names the game file it needs. */
const TAGS_REFUSED = m('Hero tags are not applied: {why}');
export const TAGS_DOUBTS = [
  m("The game's hero definitions could not be read, so the app's shared package was left as it is."),
  m("The game's English hero text could not be read, so the app's shared package was left as it is."),
];

/** Why the hero tags file was left as it is; a reason that is none of these comes back as it came. */
export const showTagsDoubt = backendTexts(TAGS_DOUBTS);
const known = backendTexts([...WHOLE_LINES, ...HOLDS, ...HEADS, ...MORE, SHEET, TAGS_REFUSED], {
  values: { parts: backendTexts(TAG_PARTS), what: backendTexts(LEFT_OUT), why: showTagsDoubt },
});
/** A sentence this list does not know would be read as part of the last project's name: such a line stays as it came. */
const sentence = (text: string) => / now holds .*\. /.test(text) ? text : known(text);
const literal = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
/** Where a following sentence begins: a space before the fixed words it starts with. */
const NEXT = new RegExp(` (?=${[...MORE.map(text => literal(text.split('{')[0])), "\\S+: Stored uncompressed, about four times the game's size: "].join('|')})`);

/** A line as it is drawn. In English it stays as it came; a sentence that is none of these does too. */
export function shownWrite(line: string): string {
  if (getLanguage() === 'en') return line;
  const whole = t(line);
  return whole !== line ? whole : sentences(...line.split(NEXT).map(sentence));
}
