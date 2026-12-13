// i18n-area: backend-errors
/** The first line of an error the back end writes (the title of an error notice and of its notification), in the
 * interface language where it is drawn (`shownBackendMessage`). An error whose title the back end translates itself
 * (`troubleshooting.zh-CN.json`, the app's fixed titles) never comes here. A title the crates write from a check
 * (`CoreError::Integrity`, a project the app does not accept) is looked up here, then among the setup lines, the
 * check-list items and the Motion page's reasons, which the back end may also stop with; any other comes as it
 * is. Display only: Copy for support, the logs and the details keep the English. */
import { getLanguage, m } from '../i18n';
import { backendTexts } from '../i18n/backendText';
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
  m('This version of the app cannot yet play a taken animation in a loop, once, or held at one moment. Remove that choice from the clip on the Motion page.'),
  m("A taken animation can be played in a loop, once, or held at one moment only where the game shows the hero on the hero selection screen or in the shop during a match. This clip plays elsewhere, where the game moves on when an animation ends or nothing of it is seen, so it keeps the game's length."),
  m('On the hero selection screen the game plays this animation once and keeps its last pose, so a taken animation cannot loop there. Choose to play it once.'),
  m('At the moment the hero is picked on the hero selection screen the app cannot make a taken animation repeat. Choose to play it once.'),
  m('In the shop during a match the game repeats this animation, so a taken animation cannot play once and stop there. Choose to play it in a loop.'),
  m('Holding one moment is offered only for the animation of the hero hovered on the hero selection screen, not for the moment the hero is picked or the shop during a match. Choose another way for this clip.'),
  m("This animation plays in the shop during a match, where the game repeats it, and also on the hero selection screen, where the game plays it once, so no way of playing a taken animation suits every place it plays. It keeps the game's length."),
  m('This menu pose is a single frame in the game, so a taken animation cannot play on it once or in a loop yet. Hold one moment instead.'),
  m('A taken animation is turned towards the camera only when it plays once, plays in a loop or holds one moment on a menu screen. Choose again how it plays, or keep it as the animation is made.'),
  m('This version of the app cannot yet turn a taken animation towards the camera. Choose As the animation is made for this clip on the Motion page.'),
  m('A taken animation is turned towards the camera only while the hero is hovered on the hero selection screen. This clip plays elsewhere, so choose As the animation is made for it.'),
];
/** Clips taken from another hero: a sentence of `takenTypes.ts` with what Rust adds after it (`hero_clips.rs`). */
const TAKEN_COMPOSED = [
  m("The other hero's clip this clip is taken from is not in the game any more. Choose another of that hero's clips on the Motion page: {clip}"),
  m("The part of the other hero's clip that plays does not fit: it starts too late for this clip's length (from {start} s this clip needs {need} s, the other hero's clip has {length} s)"),
  m('The moment to hold is past the end of the taken animation. Choose a moment within its length. (at {at} s, the animation has {length} s)'),
];
/** Clips made from an animation (`made_clips.rs`, `clip_making.rs`, `clip_author.rs`, `animation_export.py`). */
const MADE = [
  m('A clip made from an animation changed since this build. Rebuild before installing.'),
  m('This version of the app cannot yet play a clip made from an animation in a loop, once, or held at one moment. Remove that choice from the clip on the Motion page.'),
  m('This version of the app cannot yet set the height of your pose on a menu screen. Remove the height choice from this clip on the Motion page.'),
  m('The height of your pose is set only for a pose the hero holds on a menu screen, such as the hero selection screen. This clip is not one, so remove the height choice from it on the Motion page.'),
  m('The moment to hold is past the end of the animation the clip is made from. Choose a moment within its length. (at {at} s, the animation has {length} s)'),
  m('The moment to hold is past the end of the animation (at {at} s, the action has {length} s)'),
  m("The part of the animation that plays does not fit: it starts too late for the clip's length (from {start} s the clip needs {need} s, the action has {length} s)"),
  m('This file has no armature with the bones of your prepared character.'),
  m('The file has no animation named {name}.'),
  m("This glTF file's path is too long for Blender to open ({count} characters; Blender opens paths shorter than 260), and the files beside it cannot be copied with it. Move it and the files beside it to a shorter folder, then choose it again."),
  m('The animation file or the prepared model changed while the clip was being made. Make the clip again.'),
];
/** Other builds and checks (`face_clips.rs`, `name_pictures.rs`, `ability_objects.rs`, `reload_door_build.rs`, `weapon.rs`). */
const OTHER = [
  m('Face in the game changed since this build. Rebuild before installing.'),
  m("The game's name picture changed since this mod was built: build the mod again before installing."),
  m('Ability objects are compiled only with Reduced CSDK 13 or later. Choose it as the Community SDK in Settings and keep the model compiler on Auto'),
  m('{reason}. Settings → Model compiler is set to the downloaded model toolset.'),
  m('Choose the file of your object for the reload door on Extras, Objects'),
  m("This hero's gun is a separate model, so it cannot be replaced from the character file. Use Equipment → Weapon model to create a weapon project for it, and choose 'Keep the hero's gun' here."),
];
/** Automatic secondary motion's stops at Analyze (`deadlock-cloth-authoring` `secondary.rs`, with the page names of
 * `deadlock-preparation` `page_names.rs`). */
const CLOTH = [
  m('Breast motion is off for this project, and every moving part it keeps is a chest part, which stays still while Breast motion is off, so automatic secondary motion has nothing to move. Turn on Breast motion on the Moving parts tab of Prepare model and click Prepare model again, or choose Preserve original physics on Physics & preview.'),
  m('The reference presets require the Haze conversion. Use Automatic for another hero.'),
];
/** Every template, by the files that write it (for the test against the source). */
export const ERROR_TITLE_TEXTS = { taken: [...TAKEN, ...TAKEN_COMPOSED], made: MADE, other: OTHER, cloth: CLOTH } as const;

const plain = backendTexts([...TAKEN, ...TAKEN_COMPOSED, ...MADE, ...OTHER, ...CLOTH]);
const own = backendTexts([...TAKEN, ...TAKEN_COMPOSED, ...MADE, ...OTHER, ...CLOTH], { values: { reason: plain } });
const others = [shownSetupLine, shownIssue, showMotionReason];

/** A back-end error title in the interface language (as it came when it is none of the known lines). */
export function shownErrorTitle(title: string): string {
  if (getLanguage() === 'en') return title;
  const shown = own(title);
  if (shown !== title) return shown;
  for (const show of others) {
    const line = show(title);
    if (line !== title) return line;
  }
  return title;
}
