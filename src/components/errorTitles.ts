// i18n-area: backend-errors
/** The first line of an error the back end writes (the title of an error notice and of its notification), in the
 * interface language where it is drawn (`shownBackendMessage`). An error whose title the back end translates itself
 * (`troubleshooting.zh-CN.json`, the app's fixed titles) never comes here. A title the crates write from a check
 * (`CoreError::Integrity`, a project the app does not accept) is looked up here, then among the setup lines, the
 * check-list items and the Motion page's reasons, which the back end may also stop with; any other comes as it
 * is. Display only: Copy for support, the logs and the details keep the English. */
import { getLanguage, m, t } from '../i18n';
import { backendTexts } from '../i18n/backendText';
import { REFUSAL_REASONS, REFUSAL_TEXTS } from './refusalTexts';
import { shownSetupLine } from '../setup/setupLines';
import { shownIssue } from '../preparation/reviewIssueTexts';
import { showMotionReason } from '../motion/reasonTexts';

/** Clips taken from another hero (`hero_clips.rs`, `taken_clip.rs`; their words are `takenTypes.ts`). */
const TAKEN = [
  m("The other hero's clip or a hero's skeleton changed in the game since this build. Rebuild before installing."),
  m('A clip taken from another hero changed since this build. Rebuild before installing.'),
  m('A clip is either made from your animation or taken from another hero, not both. Choose one way for this clip.'),
  m('A clip taken from another hero has no file of its own. Remove the file, or choose A compiled clip file for this clip instead.'),
  m('Choose the other hero (its model, .vmdl) and one of its clips (.vnmclip_c) for the clip taken from another hero.'),
  m("The part of the other hero's clip that plays must start from 0 to 3600 seconds into it, and only when it plays at its own speed."),
  m('A taken animation on a menu screen plays in a loop, once, or held at one moment from 0 to 3600 seconds into it. A way plays the whole animation at its own speed, so it has no timing or start of its own.'),
  m('This version of the app cannot yet play a taken animation in a loop, once, or held at one moment. Remove that choice from the clip where it is listed: on the Motion page, or on the Select screen page for an animation of a menu screen.'),
  m("A taken animation can be played in a loop, once, or held at one moment only where the game shows the hero on the hero selection screen or in the shop during a match. This clip plays elsewhere, where the game moves on when an animation ends or nothing of it is seen, so it keeps the game's length."),
  m('On the hero selection screen the game plays this animation once and keeps its last pose, so a taken animation cannot loop there. Choose to play it once.'),
  m('At the moment the hero is picked on the hero selection screen the app cannot make a taken animation repeat. Choose to play it once.'),
  m('In the shop during a match the game repeats this animation, so a taken animation cannot play once and stop there. Choose to play it in a loop.'),
  m('Holding one moment is offered only for the animation of the hero hovered on the hero selection screen, not for the moment the hero is picked or the shop during a match. Choose another way for this clip.'),
  m("This animation plays in the shop during a match, where the game repeats it, and also on the hero selection screen, where the game plays it once, so no way of playing a taken animation suits every place it plays. It keeps the game's length."),
  m('This menu pose is a single frame in the game, so a taken animation cannot play on it once or in a loop yet. Hold one moment instead.'),
  m('A taken animation is turned towards the camera only when it plays once, plays in a loop or holds one moment on a menu screen. Choose again how it plays, or keep it as the animation is made.'),
  m('This version of the app cannot yet turn a taken animation towards the camera. Choose As the animation is made for this clip where it is listed: on the Motion page, or on the Select screen page for an animation of a menu screen.'),
  m('The camera of the hero selection screen could not be read, so the taken animation cannot be turned towards it'),
  m('A taken animation is turned towards the camera only while the hero is hovered on the hero selection screen. This clip plays elsewhere, so choose As the animation is made for it.'),
];
/** Clips taken from another hero: a sentence of `takenTypes.ts` with what Rust adds after it (`hero_clips.rs`). */
const TAKEN_COMPOSED = [
  m("The other hero's clip this clip is taken from is not in the game any more. Choose another of that hero's clips where this clip is listed: on the Motion page, or on the Select screen page for an animation of a menu screen: {clip}"),
  m("The part of the other hero's clip that plays does not fit: it starts too late for this clip's length (from {start} s this clip needs {need} s, the other hero's clip has {length} s)"),
  m('The moment to hold is past the end of the taken animation. Choose a moment within its length. (at {at} s, the animation has {length} s)'),
];
/** Clips made from an animation (`made_clips.rs`, `clip_making.rs`, `clip_author.rs`, `animation_export.py`). */
const MADE = [
  // Why the chosen way of playing does not suit the clip's place (`way_reason`), after its start.
  m("This way of playing a clip made from an animation does not suit where the game plays this clip: {reason}"),
  m("on the hero selection screen the game plays it once and keeps its last pose, so it cannot loop there. Choose to play it once."),
  m("at the moment the hero is picked on the hero selection screen the app cannot make it repeat. Choose to play it once."),
  m("in the shop during a match the game repeats it, so it cannot play once and stop there. Choose to play it in a loop."),
  m("holding one moment is offered only while the hero is hovered on the hero selection screen. Choose another way."),
  m("it plays in the shop, where the game repeats it, and on the hero selection screen, where the game plays it once, so no way suits every place. It keeps the game's length."),
  m("only the hero selection screen and the shop during a match play a clip to its end, so this clip keeps the game's length."),
  // A bone that changes size, by its name (`SCALED_BONE`).
  m("This clip cannot be made from an animation. A bone your animation moves changes size in the game's clip, or hangs below a bone that does, which the app does not write. A compiled clip file can still replace it ({bone})."),
  m("This clip cannot be made from an animation. A bone your animation moves changes size in the game's clip, or hangs below a bone that does, which the app does not write. A compiled clip file can still replace it ({bone} hangs below {parent})."),
  m('A clip made from an animation changed since this build. Rebuild before installing.'),
  m('This version of the app cannot yet play a clip made from an animation in a loop, once, or held at one moment. Remove that choice from the clip where it is listed: on the Motion page, or on the Select screen page for an animation of a menu screen.'),
  m('This version of the app cannot yet set the height of your pose on a menu screen. Remove the height choice from this clip where it is listed: on the Motion page, or on the Select screen page for an animation of a menu screen.'),
  m('The height of your pose is set only for a pose the hero holds on a menu screen, such as the hero selection screen. This clip is not one, so remove the height choice from it where it is listed: on the Motion page, or on the Select screen page for an animation of a menu screen.'),
  m('The moment to hold is past the end of the animation the clip is made from. Choose a moment within its length. (at {at} s, the animation has {length} s)'),
  m('The moment to hold is past the end of the animation (at {at} s, the action has {length} s)'),
  m("The part of the animation that plays does not fit: it starts too late for the clip's length (from {start} s the clip needs {need} s, the action has {length} s)"),
  m('This file has no armature with the bones of your prepared character.'),
  m('The file has no animation named {name}.'),
  m("This glTF file's path is too long for Blender to open ({count} characters; Blender opens paths shorter than 260), and the files beside it cannot be copied with it. Move it and the files beside it to a shorter folder, then choose it again."),
  m('The animation file or the prepared model changed while the clip was being made. Make the clip again.'),
];
/** Other builds and checks (`face_clips.rs`, `name_pictures.rs`, `ability_objects.rs`, `reload_door_build.rs`, `storage.rs`, `weapon.rs`; components' `service.rs`). */
const OTHER = [
  m('Add an icon, item icon, animation, effect or audio replacement, an effect edit or a hero color, or include a replacement model before building.'),
  m('Face in the game changed since this build. Rebuild before installing.'),
  m("The game's name picture changed after your picture was chosen (a game update). Click Reload assets in Extras, then Keep my replacement on the Select screen page, or choose your picture again."),
  m('Your name picture {path} could not be used: {reason}'),
  m('The model file cannot be opened: {path}: {reason}'),
  m('The gun file cannot be opened: {path}: {reason}'),
  m('The garment file cannot be opened: {path}: {reason}'),
  m('The file of attached prop {number} cannot be opened: {path}: {reason}'),
  m("No model file is chosen."),
  m("No gun file is chosen."),
  m("No file is chosen for the added garment."),
  m("No file is chosen for attached prop {number}."),
  m("The model file is a folder, not a file: {path}"),
  m("The model file is of a kind that cannot be used: {path}"),
  m("The gun file is a folder, not a file: {path}"),
  m("The gun file is of a kind that cannot be used: {path}"),
  m("The garment file is a folder, not a file: {path}"),
  m("The garment file is of a kind that cannot be used: {path}"),
  m("The file of attached prop {number} is a folder, not a file: {path}"),
  m("The file of attached prop {number} is of a kind that cannot be used: {path}"),
  m("Map prepared attached prop mesh before building: {mesh}"),
  m("New simulated cloth requires separately validated Source 2 simulation data. Choose clothing that follows the body."),
  m("The garment file is the same as the model file. Turn off Include an added garment if your model already has it."),
  m("The gun file is the character source itself. On Prepare model, clear Gun from another file (optional): the gun of your model is chosen once the model is checked."),
  m("Choose an existing target bone for attached prop {number}."),
  m("The file of attached prop {number} is the whole character. Choose a separate rigid prop file."),
  m("Attached prop {number} must be rigid geometry without its own skeleton or shape keys."),
  m('The tested cloth model cannot be opened: {path}: {reason}'),
  m('Could not load alternate-form project {path}: {reason}'),
  m('The texture chosen for {material} ({channel}) cannot be opened: {path}: {reason}'),
  m("The game's name picture changed since this mod was built: build the mod again before installing."),
  m('Ability objects are compiled only with Reduced CSDK 13 or later. Choose it as the Community SDK in Settings and keep the model compiler on Auto'),
  m('{reason}. Settings → Model compiler is set to the downloaded model toolset.'),
  m('Choose the file of your object for the reload door on Extras, Objects'),
  m("This hero's gun is a separate model, so it cannot be replaced from the character file. Use Equipment → Weapon model to create a weapon project for it, and choose 'Keep the hero's gun' here."),
  m("Nothing was removed: files in this project's stored data are still used by {projects}. Open that project and prepare its model again, so that it has files of its own, then remove this data."),
  m('Could not read the game archive'),
  m("Could not read the game's own archive in the Deadlock installation"),
];
/** A row of the extras that Analyze and the build refuse (`service.rs`, `icons.rs`, `resources.rs`, `item_icons.rs`,
 * `ability_objects.rs` of deadlock-components). */
const ROWS = [
  m("This ability object's file is not prepared, or changed since it was prepared. Prepare it again in Extras → Objects: {path}"),
  m("A file that this ability object's model uses is not there: {path}"),
  m('Add a source file for each enabled character replacement, or remove its empty row.'),
  m('Choose which hero asset to replace. Find character assets first.'),
  m('This game asset changed since selection (a game update). Open Extras, click Reload assets, then click Keep my replacement, or remove it.'),
  m("The game image changed after selection (a game update). Open Extras, click Reload assets, then click Keep my replacement, or remove it."),
  m("The game image changed after selection (a game update). Click Reload assets in Extras, then Keep my replacement on the Select screen page, or choose your picture again."),
  m('Choose an image discovered for the selected hero in the current game VPK: {path}'),
  m('Select a discovered audio target for the current hero: {path}'),
  m('Select a discovered effects target for the current hero: {path}'),
  m('Add a picture for each item icon you replace in Extras → Items, or remove its empty row.'),
  m('The game material {name} changed since you chose it (a game update). Open Extras, click Reload assets, check the color and click Keep my color, or remove it.'),
  m('Choose a file for each enabled ability object, or remove its empty row.'),
  m("The game's item icon changed after your picture was chosen (a game update). Open Extras → Items, click Reload assets, then click Keep my replacement, or remove it."),
];
/** A refusal with the row it is about in front of it (`row_names.rs`): its kind, then the game's file, the user's file or
 * its number. */
const ROW_NAMES: Record<string, string> = {
  Icon: m('Icon {name}: {reason}'),
  'Roster picture': m('Roster picture {name}: {reason}'),
  'Ability picture': m('Ability picture {name}: {reason}'),
  'Item icon': m('Item icon {name}: {reason}'),
  Animation: m('Animation {name}: {reason}'),
  Effect: m('Effect {name}: {reason}'),
  Sound: m('Sound {name}: {reason}'),
  Object: m('Object {name}: {reason}'),
};
export const ROW_TITLE = /^(Icon|Roster picture|Ability picture|Item icon|Animation|Effect|Sound|Object) (\d+|.+?\.\w+): ([\s\S]+)$/;
/** Automatic secondary motion's stops at Analyze (`deadlock-cloth-authoring` `secondary.rs`, with the page names of
 * `deadlock-preparation` `page_names.rs`). */
const CLOTH = [
  m('Breast motion is off for this project, and every moving part it keeps is a chest part, which stays still while Breast motion is off, so automatic secondary motion has nothing to move. Turn on Breast motion on the Moving parts tab of Prepare model and click Prepare model again, or choose Preserve original physics on Physics & preview.'),
  m('The reference presets require the Haze conversion. Use Automatic for another hero.'),
];
/** Build's check of the saved model: the prepared model no longer fits the project, or it or its record cannot be read
 * (`deadlock-preparation` `service.rs`, `fitting.rs`, `choices.rs`, `provenance.rs`, `own_arms.rs`). A saved Fit & review value the app
 * does not offer and a changed gun file are check-list items (`shownIssue`). */
const PREPARED = [
  m('Model fitting changed since this model was prepared. Open Prepare model and click Prepare model again before building or exporting a corrected scene.'),
  m('The moving-part choices changed since this model was prepared. Open Prepare model and click Prepare model again before building.'),
  m('The gun choices changed since this model was prepared.'),
  m("The gun's placement changed since this model was prepared."),
  m('The model file or its preparation mode changed since this model was prepared.'),
  m("The model's orientation changed since this model was prepared."),
  m('The scene objects changed since this model was prepared.'),
  m('The shape key handling changed since this model was prepared.'),
  m('The face choices changed since this model was prepared.'),
  m('The hair, cloth, breast or butt motion choices changed since this model was prepared.'),
  m('The body roles or joint matches changed since this model was prepared.'),
  m('The landmarks changed since this model was prepared.'),
  m('The finger bend or the maximum skin influences changed since this model was prepared.'),
  m('The prepared model does not match the Model fitting choice of this project. Open Prepare model and click Prepare model again.'),
  m('The own arms or own ankles of this prepared model are missing or changed since it was prepared. Open Prepare model and click Prepare model again, then click Analyze project.'),
  m('This model was prepared by an older version of the app, which turned or sized its bones another way. Open Prepare model and click Prepare model again.'),
  m('The prepared model file changed after it was prepared (another program wrote it, or it was copied over). Open Prepare model and click Prepare model again.'),
  m('The prepared model file is missing or cannot be read (it was moved, renamed or deleted). Open Prepare model and click Prepare model again.'),
  m("The record of this model's preparation is missing or cannot be read (it was moved, renamed or deleted). On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model."),
  m("The record of this model's preparation is damaged, or another version of the app wrote it, so it cannot be used. On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model."),
  m("The check of this model's file is missing or cannot be read (its analysis.json was moved, renamed, deleted or damaged). On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model."),
  m('Prepare this humanoid and accept its review before Analyze / Build.'),
  m('The attached props or the expression changed since the model was prepared. Open Prepare model; if you changed the attached props, click Load and check only (under Model file & orientation) first; then click Prepare model.'),
  m('The hero changed since this model was checked and prepared. On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.'),
  m('A file the model was prepared from is no longer chosen, or is now another kind of file (the file of the added garment). On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.'),
  m('A file the model was prepared from is no longer chosen, or is now another kind of file (the file of attached prop {number}). On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.'),
  m('A file the model was prepared from changed since the model was checked: {path} (a file of the added garment). On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.'),
  m('A file the model was prepared from is not where it was when the model was checked: {path} (a file of the added garment). Put it back, or choose it again. If you choose it again, click Load and check only on Prepare model (under Model file & orientation), then click Prepare model.'),
  m('A file the model was prepared from changed since the model was checked: {path} (a file of attached prop {number}). On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.'),
  m('A file the model was prepared from is not where it was when the model was checked: {path} (a file of attached prop {number}). Put it back, or choose it again. If you choose it again, click Load and check only on Prepare model (under Model file & orientation), then click Prepare model.'),
  m('The attached props were checked by an older version of the app, which kept no record of their files. On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.'),
  m('Clothing selection changed. Import and prepare the garment again.'),
  m("Face in the game changed since this model was prepared: the blink or the mouth made from your model's shape key was made for another angle than the one chosen now. Open Prepare model and click Prepare model again."),
];
/** A path in the workspace that Blender could not open (source.rs `TooLong::refusal`), and the file it names. */
const LONG_PATHS = [
  m('The path of {chosen} ({name}) is too long for Blender: it has {count} characters, and Blender opens only paths shorter than 260.'),
  // Any other tool (error.rs `native_path_title`).
  m("The path of {name} is too long for the game's tools: it has {count} characters, and they open only paths shorter than 260."),
  m("The Community SDK folder is too deep for the game's tools: the path of {name} there has {count} characters, and they open only paths shorter than 260."),
  m("The Model compiler toolset folder is too deep for the game's tools: the path of {name} there has {count} characters, and they open only paths shorter than 260."),
  m('The path of {chosen} ({name}) is too long for Blender: it would have {count} characters in the workspace, and Blender opens only paths shorter than 260.'),
  m('The Workspace folder is too long for Blender: a file the app puts there would have a path of {count} characters, and Blender opens only paths shorter than 260.'),
];
const LONG_FILES = [
  m('the model file'),
  m('a file of the model'),
  m('the gun file'),
  m('a file of the gun'),
  m('the garment file'),
  m('a file of the added garment'),
  m('the file of attached prop {number}'),
  m('a file of attached prop {number}'),
  m("the object's file"),
  m('a file of the object'),
];
/** Every template, by the files that write it (for the test against the source). */
export const ERROR_TITLE_TEXTS = { taken: [...TAKEN, ...TAKEN_COMPOSED], made: MADE, other: [...OTHER, ...LONG_PATHS, ...LONG_FILES], rows: [...ROWS, ...Object.values(ROW_NAMES)], cloth: CLOTH, prepared: PREPARED } as const;

const plain = backendTexts([...TAKEN, ...TAKEN_COMPOSED, ...MADE, ...OTHER, ...ROWS, ...CLOTH, ...PREPARED]);
const own = backendTexts([...TAKEN, ...TAKEN_COMPOSED, ...MADE, ...OTHER, ...ROWS, ...CLOTH, ...PREPARED], { values: { reason: plain } });
const refusals = backendTexts(REFUSAL_TEXTS, { values: { why: backendTexts(REFUSAL_REASONS) } });
const longPaths = backendTexts(LONG_PATHS, { values: { chosen: backendTexts(LONG_FILES) } });
const others = [longPaths, refusals, shownSetupLine, shownIssue, showMotionReason];

/** A back-end error title in the interface language (as it came when it is none of the known lines). */
export function shownErrorTitle(title: string): string {
  if (getLanguage() === 'en') return title;
  const shown = own(title);
  if (shown !== title) return shown;
  for (const show of others) {
    const line = show(title);
    if (line !== title) return line;
  }
  const row = ROW_TITLE.exec(title);
  if (row) {
    const reason = shownErrorTitle(row[3]);
    if (reason !== row[3]) return t(ROW_NAMES[row[1]], {name: row[2], reason});
  }
  return title;
}
