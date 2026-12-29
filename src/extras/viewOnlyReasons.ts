// i18n-area: backend-extras
/** Why the game's own file of a sound, an effect or a hero material is view-only, why a part of the hero is hidden
 * in the color view, and the notes about the pictures the game's definitions name, as Rust writes them, in the
 * interface language. File, shader and class names stay as they come. Display only: what is saved, searched and
 * compared stays English. */
import { m, t } from "../i18n";
import { backendTexts } from "../i18n/backendText";
import { showUnreadNote } from "./unreadNotes";

/** `audio.rs`: why a sound cannot be read or replaced. */
export const SOUND_REASONS = [
  m("Sound offset overflow"),
  m("Truncated sound data"),
  m("Sound CTRL is missing required playback metadata."),
  m("Sound has an unsupported or malformed MP3 frame stream."),
  m("MP3 frame rate/channels disagree with the sound metadata."),
  m("Sound has a truncated MP3 frame."),
  m("Sound has a malformed MP3 Xing/Info header."),
  m("Sound contains no MP3 samples."),
  m("MP3 Xing/Info frame count disagrees with the audio stream."),
  m("Sound resource must be smaller than 128 MiB."),
  m("Sound contains ambiguous duplicate resource blocks."),
  m("Sound CTRL conflicts with a non-empty DATA block; this mixed layout is not supported."),
  m("Sound CTRL class is missing"),
  m("This procedural sound container cannot be replaced by one audio file."),
  m("Sound CTRL is missing playback metadata."),
  m("Sound format missing"),
  m("Sound duration missing"),
  m("Sound requires one unique DATA block."),
  m("Unsupported or truncated legacy sound DATA header."),
  m("Sound sentence metadata points outside DATA."),
  m("Sound codec header points outside DATA."),
  m("Sound DATA uses unknown playback or morph metadata."),
  m("Sound DATA is not immediately before its streaming samples."),
  m("Unsupported or invalid sound format, sample rate, channel count or duration."),
  m("Sound loop points exceed its sample timeline."),
  m("Sound duration disagrees with its rate and sample count."),
  m("Sound streaming payload is truncated or has unexpected trailing bytes."),
  m("PCM byte count disagrees with the sound sample count."),
  m("MP3 frame samples disagree with the sound timeline."),
];
/** `resources.rs`: why an effect file cannot be read. */
export const EFFECT_REASONS = [
  m("Particle definition has unsupported external or trailing data."),
  m("Particle definition requires unique resource blocks and one DATA block."),
  m("Resource DATA is not a supported particle-system definition."),
  m("Resource DATA has an incompatible particle-system class."),
  m("Particle definition has an invalid function collection: {key}"),
  m("Particle definition has an invalid particle allocation count."),
];
/** `materials.rs`: why a hero material takes no color. */
export const MATERIAL_REASONS = [
  m("{name} uses the {shader} shader. Hero colors support pbr.vfx materials only."),
  m("{name} has no tint, saturation or brightness setting to change."),
  m("{name} needs exactly one material DATA block."),
  m("{name} could not be read as a compiled material: {reason}"),
  m("{name} is not a compiled material."),
];
/** `catalogs.rs`: why the color view hides a part. */
export const HIDDEN_REASONS = [m("glow or effect layer drawn over the model ({feature})"), m("gun away from the hand (placed by animation)")];
/** `icon_catalog.rs`: the notes about the pictures the game's definitions name. */
export const IMAGE_NOTES = [
  m("Could not resolve this hero's image references: {error}. Name-based images are still shown."),
  m("The game definition references an image absent from this archive: {path}. No replacement destination was invented."),
];
/** `effect_trees.rs`: an effect file left out of the list. */
export const FILE_NOTES = [m("{file} could not be read: {error}")];
/** `map_pictures.rs`: why a map picture cannot be changed. */
export const MAP_REASONS = [
  m("The game changed this picture sheet. This version of the app does not know where its pictures are now."),
  m("This map picture is not in this version's list of map pictures"),
  m("This map picture is not in this version of the app, so it was left out"),
];

/** What Rust writes for a material without a shader name. */
const NO_SHADER = m("unknown");
const showOwn = backendTexts([...SOUND_REASONS, ...EFFECT_REASONS, ...MATERIAL_REASONS], { values: { shader: (name) => (name === NO_SHADER ? t(NO_SHADER) : name) } });
/** Why a file is view-only, as shown; one that is none of these comes back as it came. */
export const showViewOnlyReason = (reason: string) => showOwn(showUnreadNote(reason));
export const showHiddenReason = backendTexts(HIDDEN_REASONS);
export const showMapReason = backendTexts(MAP_REASONS);
const showNote = backendTexts([...IMAGE_NOTES, ...FILE_NOTES], { values: { error: showUnreadNote } });
/** A note over a list of Extras. */
export function showListNote(note: string): string {
  const shown = showUnreadNote(note);
  return shown === note ? showNote(note) : shown;
}
