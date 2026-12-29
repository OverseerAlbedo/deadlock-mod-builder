// i18n-area: backend-prepare
import { getLanguage, lookup, m, mc, tc } from '../i18n';
import { backendTexts } from '../i18n/backendText';
import { nameList, sentences } from '../build/words';
import { GUN_SHAPE_NOTES } from './gunShapeNotes';

/** The notes a preparation writes (Prepare model → Prepared output, and the source import notes of a
 * check), as Blender's scripts and `deadlock-preparation` write them, one sentence each: a note is
 * shown sentence by sentence. Shown in the interface language only where
 * a note is drawn; the report and the logs keep the English. */

/** Values that are a page path ("Fit & review → Feet → Feet on the floor"): each name as the page shows it. */
const pagePath = (path: string) => path.split(' → ').map(name => lookup(name, name)).join(' → ');
/** Words the scripts put into a note; each shown through its context. */
export const PREPARED_NOTE_WORDS = [
  mc('foot size', 'taller'), mc('foot size', 'shorter'),
  mc('length change', 'shortened'), mc('length change', 'lengthened'),
  mc('move direction', 'up'), mc('move direction', 'down'),
  mc('gun hand', 'right-hand'), mc('gun hand', 'left-hand'),
  mc('foot side', 'left'), mc('foot side', 'right'),
  mc('foot turn skipped', 'no foot role'), mc('foot turn skipped', 'the hero has no toe bone'),
  mc('foot turn skipped', 'too few sole vertices to measure'), mc('foot turn skipped', 'not measured'),
  mc('foot turn skipped', 'the turn would be over 45°'), mc('foot turn skipped', 'already within half a degree'),
  mc('rig list', 'none'),
  // What each chosen Smoother hips fix did (`service.rs HIP_NOTE_PARTS`, `HIP_NOTE_NO_SKELETON`).
  mc('hip fix', 'no hip helper joints in this model'),
  mc('hip fix', 'wider skin hand-over applied'), mc('hip fix', 'wider skin hand-over found no skin to change'),
  mc('hip fix', 'push-out helpers added'), mc('hip fix', "no push-out helpers (they need your model's own arm or ankle bones)"),
  mc('hip fix', "no push-out helpers (the hero's hip or leg bones have other names)"), mc('hip fix', 'not used (the model has no skeleton of its own)'),
];
const word = (context: string) => (value: string) => tc(context, value.trim());
/** The hip-helper part of the Smoother hips note names how many were found (`service.rs HIP_NOTE_PARTS`). */
export const HIP_HELPERS_FOUND = [m('hip helper joints follow the thighs ({count} found)')];
const helpersFound = backendTexts(HIP_HELPERS_FOUND);
/** One part of the Smoother hips note. */
const hipPart = (part: string) => (HIP_HELPERS_FOUND.some(t => part.startsWith(t.slice(0, t.indexOf('{')))) ? helpersFound(part.trim()) : word('hip fix')(part));
/** An English plural ending ("s", "es", "have"): Chinese has none. */
const noEnding = () => '';

const WHERE = [m('{size} in above the floor'), m('{size} in below the floor')];
const where = backendTexts(WHERE);
const DONE = [
  m('the legs were {change} to {percent}% below the hips'),
  m("the whole character was moved {direction} {size} in (the body and arms leave the hero's joints by that much)"),
  m("the shins were {change} by {size} in (the hips and knees stay where they were) and the feet turn about the model's own ankles"),
];
const done = backendTexts(DONE, { values: { change: word('length change'), direction: word('move direction') } });
const STRETCH = [m('(about {gap} in of stretch in a 90° bend)')];
const stretch = backendTexts(STRETCH);
const SCALED = [m("(at the character's size)")];
const scaled = backendTexts(SCALED);
const PALM = [m("; palm {model} in to the hero's {hero} in")];
const palm = backendTexts(PALM);
const WHAT = [m('a long or uneven arm'), m('short legs'), m('{first} and {second}')];
const what: (line: string) => string = backendTexts(WHAT, { values: { first: v => what(v), second: v => what(v) } });
const HIPS = [m("the hero's hips and shoulders"), m("{percent}% of the hero's hips and shoulders")];
const hips = backendTexts(HIPS);
const PARTS = [m('{names}, a copy of the right-hand gun'), m('{names} and {count} more parts')];
const parts: (line: string) => string = backendTexts(PARTS, { values: { names: v => parts(v) } });
const BONE = [m('the original weapon bones'), m('{bone}; its parts were joined into {count} mesh{plural}')];
const bone: (line: string) => string = backendTexts(BONE, { values: { bone: v => bone(v), plural: noEnding } });
const SKIPPED = [m('; not turned: {left}')];
const sideList = (list: string) => nameList(list.split(', ').map(item => side(item)));
const SIDE = [m('{side} ({why})'), m('{side} {degrees}°')];
const side = backendTexts(SIDE, { values: { side: word('foot side'), why: word('foot turn skipped') } });
const skipped = backendTexts(SKIPPED, { values: { left: v => sideList(v) } });
const WHY = [m('the model links no image to it'), m('the image the model links to it is missing')];
const why = backendTexts(WHY);
const USED = [m('the JPEG used for it')];
const used = backendTexts(USED);

/** The notes' sentences, as the scripts write them. */
export const PREPARED_NOTES = [
  // Feet on the floor
  m("The feet reach {where} (the hero's own soles stand at height 0): the fit lines up the ankles and these feet are {build} than the hero's."),
  m('{path} can stand them on the floor.'),
  m('Feet on the floor: the feet reach {where}, but they could not be corrected this way (the hips are too close to the floor).'),
  m("Feet on the floor: the feet reach {where}, but Shorten the shins found no knee: the model's knee joints carry no skin of their own."),
  m("Feet on the floor: the feet reach {where}, but Shorten the shins found no ankle: the model's ankle joints carry no skin of their own."),
  m('Feet on the floor: the feet reached {where}; {done}.'),
  m('Check the walk and the ankles in game.'),
  // Leg joints and Preserve source proportions
  m('Leg joints is not used for this hero (its unusual proportions have their own fit).'),
  // Smoother hips (one line of the chosen hip fixes, joined by "; ")
  m('Smoother hips: {hips}.'),
  m("Leg joints: the knees sit {size} in from the hero's knee joints{stretch}; character size {percent}%."),
  m('Source torso, head and leg proportions retained after overall scale and alignment.'),
  m('Source torso, head and leg proportions retained; the body was placed by its hip joints.'),
  m("Source proportions retained; the whole character was scaled to {size} so its legs are as long as the hero's."),
  m("Source torso and head proportions retained at {size}; the hips, knees and ankles were put on the hero's joints, so the thighs and shins changed length."),
  m("Source torso and head proportions retained; the hips, knees and ankles were put on the hero's joints, so the thighs and shins changed length."),
  m('Arms fitted to the hero shoulder, elbow and wrist pivots while retaining limb width{scaled}.'),
  m('Arm lengths can change.'),
  m('Arm lengths retained; source elbows and wrists can differ from hero animation pivots.'),
  m('Check joint movement, weapon grip and clothing clearance in game.'),
  m('This hero has unusual proportions ({what}).'),
  m("Preserve source proportions scaled the body to {body}, fitted the legs to the hero and spread the arm length over the whole arm."),
  m('Some stretching or clipping can remain; check the arms in game.'),
  m("Finger joints placed on the hero's finger joints (moved up to {size} in{palm})."),
  m("Feet turned toward the hero's foot direction ({turned}){skipped}."),
  m("Feet not turned toward the hero's{notTurned}."),
  // Bones
  m('{count} source bones follow mapped body joints with their rest offsets preserved.'),
  m('Their independent source twist, corrective, facial or physics motion is not transferred.'),
  m('Kept {bones} existing physics bones in {groups} groups with their skin weights.'),
  m('This preserves independent rigging only; Source 2 simulation, gravity, spring motion and collisions are not generated.'),
  m('Secondary-motion geometry may require manual setup.'),
  m('Existing hero cloth preservation is unchanged.'),
  m('Automatic pose probes do not establish artistic quality or in-game acceptance.'),
  m('{object}: movement probes found {count} severe edge-strain observations.'),
  m('Review the converted model before accepting; these are diagnostics, not proof of a broken mesh.'),
  m('Excluded non-deforming vertex groups from skeletal mapping and skin weights: {names}.'),
  m('These groups do not drive deform bones; the original source file is unchanged.'),
  m('Facial shapes were baked into the static rest shape.'),
  m('Runtime facial morphs/expressions are not exported; surface normals were recomputed.'),
  m('Shape keys were baked into one static rest shape using the reviewed setting.'),
  m('Animated morphs/expressions are not exported; the original source file retains its shape keys.'),
  m('Surface normals were recomputed.'),
  m('Kept the armature at its current placement and dropped controls that would move it: {names}.'),
  m('The source file is unchanged.'),
  m('Imported the source rest skeleton and undeformed geometry.'),
  m('{drivers} pose drivers and {constraints} pose constraints are authoring controls and will not be exported.'),
  m('Source animation is not transferred; inspect the converted rest pose.'),
  m('The source was not standing upright, so it was rotated {angles}° (X, Y, Z) before inspection.'),
  m('Check the mapping preview; set Model orientation yourself (under Model file & orientation) to override this.'),
  m('Breast motion: added two breast bones where the chest has breasts.'),
  m('Check the bounce in game.'),
  m('Breast motion: no breast bones were added.'),
  m('The chest shape could not be measured.'),
  // A copy's first preparation without the report it carries its choices from (`service.rs copied_report_note`).
  m("The material choices and Physics & preview settings of the project this copy was made from could not be carried over: that project's preparation report ({file}) is missing or cannot be read."),
  m("This happens when that project's stored data was cleared or the copy comes from another computer."),
  // The same after another hero was chosen for the project.
  m("The material choices and Physics & preview settings you made before choosing another hero could not be carried over: the earlier preparation report ({file}) is missing or cannot be read."),
  m("This happens when this project's stored data was cleared or the project comes from another computer."),
  m('Check Appearance & weapons → Materials and Physics & preview.'),
  // Gun
  m("The {hand}gun ({parts}) was fitted to the hero's {hand}gun and skinned to {bone}."),
  m('Check grip, aim and muzzle position in game.'),
  m('Only the gun ({parts}) is exported for this weapon model; the character is ignored here.'),
  m('Moving parts on the gun ({groups}) hang from {anchors} and keep their own bones for gun charm motion.'),
  m('Check how much they swing in game.'),
  m('The gun ({parts}) was left out of the converted character.'),
  m("Fingers bent to the hero's resting curl ({count} finger segments), so the hero's grip closes them around the gun."),
  m('Finger segments not bent because they point far from their hero finger (check the finger mapping): {bones}.'),
  m('The gun file has {count} scenes; the gun was taken from {scene}.'),
  m('Attached props follow existing bones rigidly.'),
  m('Their offsets are bone-local Source 2 model units; inspect fit before building.'),
  // Textures and materials
  m('{count} object(s) use their textures with another UV map than the first one; that UV map is exported first so the textures line up in game.'),
  m('{count} gun materials use the same textures and became one material, {kept} ({folded}).'),
  m('Skipped texture {image}: image sequences, movies, tiled (UDIM) and multiview textures are not imported.'),
  m('Choose an image for that material in Appearance & weapons.'),
  m('Skipped empty packed texture {image}.'),
  m('Skipped generated (unsaved) texture {image}.'),
  m('Save it as PNG to use it.'),
  m('Texture {image} has unsaved paint changes; the saved file on disk is used.'),
  m('Texture file {file} for {image} has a path too long for Blender ({count} characters; Blender can only open paths shorter than 260).'),
  m("Its material keeps a flat colour; move the model's folder to a shorter path and import again, or choose an image in Appearance & weapons."),
  m('Missing texture file {file} for {image}.'),
  m('Its material keeps a flat colour; choose an image in Appearance & weapons or restore the file and import again.'),
  m('{material}: the model asks for {asked} for its opacity; {used} has no transparency, so no opacity image was taken.'),
  m('The model asks for {asked}; {used} was used.'),
  m('{material}: the model asks for {asked}, which is missing; {count} files have its name with another extension ({names}).'),
  m('Choose one in Appearance & weapons → Materials.'),
  m('{material}: texture {asked} is missing or empty; choose an image for this material in Appearance & weapons.'),
  m('{material}: unsupported texture format {format}'),
  m('{material}: multiple {channel} images; choose the intended image in Appearance & weapons → Materials.'),
  m('{material}: fully transparent in the source (an expression layer); hidden in the game unless shown in Appearance & weapons → Face → Face details.'),
  m('{material}: recovered image references where available.'),
  m('Complex Blender shader mixing/toon effects are not baked; review the material appearance.'),
  m('{material}: the model links no image to it; {shown} beside the model has a matching file name and was picked.'),
  m('Check it in Appearance & weapons → Materials.'),
  m('{material}: {why}; {shown} beside the model {verb} a matching file name.'),
  m('Choose an image in Appearance & weapons → Materials.'),
  // The source file's scene
  m('Resolved character rigs from mesh bindings; ignored {ignored} unused armatures and combined {merged} equivalent rest rigs.'),
  m('All character meshes are retained.'),
  m('This Blender file has {count} scenes.'),
  m('Only the active scene ({scene}) is used.'),
  m('Recovered {count} disconnected links for rest conversion using surviving anatomical joints.'),
  m('Used {count} surviving helpers for missing body roles.'),
  m('Original rest matrices and skin weights are unchanged.'),
  m('Review shoulders, knees and head movement.'),
  m('Excluded {count} MMD collision helper meshes from character geometry.'),
  m('MMD physics is not converted to Deadlock cloth.'),
  m('Character rig: {name}.'),
  m('Set aside {count} object{plural} that are not part of the character: {names}.'),
  m('Ignored {count} camera/light/empty objects.'),
  m('Applied modifiers on {object}: {names}.'),
  m('Removed simulation/disabled modifiers on {object}: {names} (the rest shape is kept; Deadlock cloth is set up separately).'),
  m('Baked the mirrored (negative scale) transform of {object} into its geometry; its normals were recomputed.'),
  m('Dropped extra mesh data layers on {object} that are not exported: {names}.'),
  m('{object} had empty material slots; a placeholder material was assigned.'),
  m('Pick its look in Appearance & weapons.'),
  m('Made {count} objects from collection instances real so they can be exported.'),
  m('This file contains more than one character rig, so the most prominent character was kept.'),
  m('Choose another character rig in Scene objects if that is not the one you want.'),
  m('Removed a duplicate armature modifier on {object}.'),
  m('Removed a rigid-body simulation setting from {object}.'),
  m('Baked the constraints of {object} into its rest placement.'),
  m('Removed object animation/drivers from {object} (rest placement kept).'),
  // The gun file (`weapon_source.py`).
  m('The shape keys of {object} were baked into its saved shape.'),
  // An ability object's file (`ability_object.py`; Extras → Objects).
  m('Polygons without a material use a plain grey one.'),
  m('The file has several armatures; their bones are listed together.'),
  m('Combined attached part rigs: {rigs}.'),
  m('Excluded detached props from character preparation: {props}.'),
  m('Part rest positions and skin weights were preserved.'),
  m('The original source file is unchanged.'),
];
/** The same notes as written before the scripts named the page in full ("in Appearance", "in Materials",
 * "Appearance > Face details"): a model prepared earlier keeps them in its report. Not compared with the scripts. */
export const EARLIER_PREPARED_NOTES = [
  m('Choose an image for that material in Appearance.'),
  m("Its material keeps a flat colour; move the model's folder to a shorter path and import again, or choose an image in Appearance."),
  m('Its material keeps a flat colour; choose an image in Appearance or restore the file and import again.'),
  m('Choose one in Materials.'),
  m('{material}: texture {asked} is missing or empty; choose an image for this material in Appearance.'),
  m('{material}: multiple {channel} images; choose the intended image in Materials.'),
  m('{material}: fully transparent in the source (an expression layer); hidden in the game unless shown in Appearance > Face details.'),
  m('Check it in Materials.'),
  m('Choose an image in Materials.'),
  m('Pick its look in Appearance.'),
];
/** The value templates above, for the check against the scripts. */
export const PREPARED_NOTE_VALUES = [...WHERE, ...DONE, ...STRETCH, ...SCALED, ...PALM, ...WHAT, ...HIPS, ...PARTS, ...BONE, ...SKIPPED, ...SIDE, ...WHY, ...USED];

const sentence = backendTexts([...PREPARED_NOTES, ...EARLIER_PREPARED_NOTES], {
  values: {
    where, done, path: pagePath, build: word('foot size'), stretch: v => stretch(v.trim()), scaled: v => scaled(v.trim()), palm,
    what, parts, bone, hand: v => (v.trim() ? word('gun hand')(v) : ''), skipped,
    body: hips, hips: v => v.split('; ').map(hipPart).join('；'), turned: v => sideList(v), notTurned: v => sideList(v.replace(/^: /, '')), why, used, verb: noEnding, plural: noEnding, rigs: word('rig list'), props: word('rig list'),
  },
});
/** Where a note splits into sentences: after a full stop and a space, before a capital or a digit. */
const BREAK = /(?<=\.)\s+(?=[A-Z0-9])/;

/** The counts of the notes above as English says one of them. The notes are always written for several. */
const ONES: readonly (readonly [RegExp, string])[] = [
  [/^1 source bones follow mapped body joints with their rest offsets\b/, '1 source bone follows a mapped body joint with its rest offset'],
  [/^(Kept .+ in )1 groups\b/, '$11 group'],
  [/^Kept 1 existing physics bones in 1 group with their\b/, 'Kept 1 existing physics bone in 1 group with its'],
  [/\bfound 1 severe edge-strain observations\b/, 'found 1 severe edge-strain observation'],
  [/^1 pose drivers\b/, '1 pose driver'],
  [/^(\d+ pose drivers? and )1 pose constraints\b/, '$11 pose constraint'],
  [/\(1 finger segments\)/, '(1 finger segment)'],
  [/^1 object\(s\) use their\b/, '1 object uses its'],
  [/\bignored 1 unused armatures\b/, 'ignored 1 unused armature'],
  [/\bcombined 1 equivalent rest rigs\b/, 'combined 1 equivalent rest rig'],
  [/^Recovered 1 disconnected links\b/, 'Recovered 1 disconnected link'],
  [/^Used 1 surviving helpers for missing body roles\b/, 'Used 1 surviving helper for a missing body role'],
  [/^Excluded 1 MMD collision helper meshes\b/, 'Excluded 1 MMD collision helper mesh'],
  [/^Set aside 1 object that are\b/, 'Set aside 1 object that is'],
  [/^Ignored 1 camera\/light\/empty objects\b/, 'Ignored 1 camera/light/empty object'],
  [/^Made 1 objects from collection instances real so they can be\b/, 'Made 1 object from collection instances real so it can be'],
];
/** An English sentence of a note with its counts of one in the singular. */
const withOnes = (text: string) => ONES.reduce((shown, [several, one]) => shown.replace(several, one), text);
/** An English note's sentences with their counts of one in the singular, the sentence after such a bone too. */
const oneOf = (pieces: string[]) => pieces.map((piece, index) => /^1 source bones follow /.test(pieces[index - 1] ?? '') ? piece.replace(/^Their independent /, 'Its independent ') : withOnes(piece));

/** A preparation note in the interface language, sentence by sentence (a sentence that matches nothing stays
 * as it came); a note none of whose sentences match comes back exactly as it came. */
export function preparedNote(note: string): string {
  const pieces = note.split(BREAK);
  if (getLanguage() === 'en') { const ones = oneOf(pieces); return ones.some((piece, index) => piece !== pieces[index]) ? ones.join(' ') : note; }
  const shown = pieces.map(sentence);
  return shown.some((piece, index) => piece !== pieces[index]) ? sentences(...shown) : note;
}

/** Notes of a gun's fit on Prepare model → Gun, as `weapon.rs` writes them (where the muzzle ends, what the
 * hero's gun was measured from). */
export const GUN_FIT_NOTES = [
  m('The muzzle ends {mm} mm from the original muzzle. Shots and muzzle flashes still come from the original position.'),
  m("Measured from the hero's original gun meshes."),
  m("Measured from the hero's original {hand} gun."),
];
/** A note of a gun's fit in the interface language (a note that matches none comes back as it came). */
export const gunFitNote = backendTexts([...GUN_FIT_NOTES, ...GUN_SHAPE_NOTES], { values: { hand: word('gun hand') } });

/** The notes that tell what the preparation did and need nothing of the reader ("What was done" under
 * Prepared output). Every other note, and every note none of the templates knows, is worth a look. */
export const DONE_PREPARED_NOTES: readonly string[] = [
  'Feet on the floor: the feet reached {where}; {done}.',
  'Smoother hips: {hips}.',
  'Source torso, head and leg proportions retained after overall scale and alignment.',
  'Source torso, head and leg proportions retained; the body was placed by its hip joints.',
  "Source proportions retained; the whole character was scaled to {size} so its legs are as long as the hero's.",
  "Source torso and head proportions retained at {size}; the hips, knees and ankles were put on the hero's joints, so the thighs and shins changed length.",
  "Source torso and head proportions retained; the hips, knees and ankles were put on the hero's joints, so the thighs and shins changed length.",
  'Arms fitted to the hero shoulder, elbow and wrist pivots while retaining limb width{scaled}.',
  'Arm lengths retained; source elbows and wrists can differ from hero animation pivots.',
  "Preserve source proportions scaled the body to {body}, fitted the legs to the hero and spread the arm length over the whole arm.",
  "Finger joints placed on the hero's finger joints (moved up to {size} in{palm}).",
  "Feet turned toward the hero's foot direction ({turned}){skipped}.",
  '{count} source bones follow mapped body joints with their rest offsets preserved.',
  'Kept {bones} existing physics bones in {groups} groups with their skin weights.',
  'Existing hero cloth preservation is unchanged.',
  'Automatic pose probes do not establish artistic quality or in-game acceptance.',
  'Excluded non-deforming vertex groups from skeletal mapping and skin weights: {names}.',
  'Facial shapes were baked into the static rest shape.',
  'Shape keys were baked into one static rest shape using the reviewed setting.',
  'Surface normals were recomputed.',
  'Kept the armature at its current placement and dropped controls that would move it: {names}.',
  'Imported the source rest skeleton and undeformed geometry.',
  '{drivers} pose drivers and {constraints} pose constraints are authoring controls and will not be exported.',
  'Breast motion: added two breast bones where the chest has breasts.',
  "The {hand}gun ({parts}) was fitted to the hero's {hand}gun and skinned to {bone}.",
  'Only the gun ({parts}) is exported for this weapon model; the character is ignored here.',
  'Moving parts on the gun ({groups}) hang from {anchors} and keep their own bones for gun charm motion.',
  'The gun ({parts}) was left out of the converted character.',
  "Fingers bent to the hero's resting curl ({count} finger segments), so the hero's grip closes them around the gun.",
  'The gun file has {count} scenes; the gun was taken from {scene}.',
  'Attached props follow existing bones rigidly.',
  '{count} object(s) use their textures with another UV map than the first one; that UV map is exported first so the textures line up in game.',
  '{count} gun materials use the same textures and became one material, {kept} ({folded}).',
  '{material}: recovered image references where available.',
  'Resolved character rigs from mesh bindings; ignored {ignored} unused armatures and combined {merged} equivalent rest rigs.',
  'This Blender file has {count} scenes.',
  'Recovered {count} disconnected links for rest conversion using surviving anatomical joints.',
  'Used {count} surviving helpers for missing body roles.',
  'Excluded {count} MMD collision helper meshes from character geometry.',
  'Character rig: {name}.',
  'Set aside {count} object{plural} that are not part of the character: {names}.',
  'Ignored {count} camera/light/empty objects.',
  'Applied modifiers on {object}: {names}.',
  'Removed simulation/disabled modifiers on {object}: {names} (the rest shape is kept; Deadlock cloth is set up separately).',
  'Baked the mirrored (negative scale) transform of {object} into its geometry; its normals were recomputed.',
  'Dropped extra mesh data layers on {object} that are not exported: {names}.',
  'Made {count} objects from collection instances real so they can be exported.',
  'Removed a duplicate armature modifier on {object}.',
  'Removed a rigid-body simulation setting from {object}.',
  'Baked the constraints of {object} into its rest placement.',
  'Removed object animation/drivers from {object} (rest placement kept).',
  'The shape keys of {object} were baked into its saved shape.',
  'Polygons without a material use a plain grey one.',
  'The file has several armatures; their bones are listed together.',
  'Combined attached part rigs: {rigs}.',
  'Excluded detached props from character preparation: {props}.',
];
/** Sentences the scripts write after a done sentence that only say what was kept or left as it was: a note
 * of done sentences and these is still done. Advice ("Check … in game", "inspect …") is not among them. */
export const QUIET_PREPARED_SENTENCES: readonly string[] = [
  'Arm lengths can change.',
  'Their independent source twist, corrective, facial or physics motion is not transferred.',
  'This preserves independent rigging only; Source 2 simulation, gravity, spring motion and collisions are not generated.',
  'These groups do not drive deform bones; the original source file is unchanged.',
  'Runtime facial morphs/expressions are not exported; surface normals were recomputed.',
  'Animated morphs/expressions are not exported; the original source file retains its shape keys.',
  'The source file is unchanged.',
  'All character meshes are retained.',
  'Only the active scene ({scene}) is used.',
  'Original rest matrices and skin weights are unchanged.',
  'MMD physics is not converted to Deadlock cloth.',
  'Part rest positions and skin weights were preserved.',
  'The original source file is unchanged.',
];
const escapeRegExp = (text: string) => text.replace(/[.*+?^$()|[\]\\]/g, '\\$&');
/** A template as an English pattern; `{material}` is caught. */
const templatePattern = (text: string) => new RegExp(`^${escapeRegExp(text).replace(/\{material\}/g, '(.+?)').replace(/\{[a-zA-Z]+\}/g, '[\\s\\S]*?')}$`);
// Each sentence of a note is known by its template; a note is done only when every sentence is a done or a
// quiet one (a sentence of advice, a warning or an unknown sentence makes the note worth a look).
const KNOWN = [...PREPARED_NOTES, ...EARLIER_PREPARED_NOTES].map(template => ({ pattern: templatePattern(template), done: DONE_PREPARED_NOTES.includes(template) || QUIET_PREPARED_SENTENCES.includes(template), material: template.startsWith('{material}: ') }));
const knownSentence = (sentence: string) => KNOWN.find(entry => entry.pattern.test(sentence));

export type PreparedNoteGroup = 'look' | 'done';
/** A row of Prepared output: one note, or one note said alike of several materials. */
export interface PreparedNoteRow { note: string; group: PreparedNoteGroup; materials: string[] }

/** The notes of a preparation in rows, as Prepared output lists them: each note once (a note written twice
 * shows once), the notes that say the very same of several materials ("{material}: …" with the same words
 * after the name) as one row naming the materials, in the order they came. A note no template knows is
 * worth a look. */
export function preparedNoteRows(notes: readonly string[]): PreparedNoteRow[] {
  const rows: PreparedNoteRow[] = [];
  const byKey = new Map<string, PreparedNoteRow>();
  for (const note of notes) {
    const pieces = note.split(BREAK), first = pieces[0];
    const known = knownSentence(first);
    const group: PreparedNoteGroup = pieces.every(piece => knownSentence(piece)?.done) ? 'done' : 'look';
    const material = known?.material ? known.pattern.exec(first)?.[1] : undefined;
    const rest = material !== undefined ? note.slice(material.length + 2) : undefined;
    const key = rest !== undefined ? `material\u0000${rest}` : `note\u0000${note}`;
    const row = byKey.get(key);
    if (row) { if (material !== undefined && !row.materials.includes(material)) row.materials.push(material); continue; }
    const added: PreparedNoteRow = { note: rest ?? note, group, materials: material !== undefined ? [material] : [] };
    byKey.set(key, added); rows.push(added);
  }
  return rows;
}
/** A row's note in the interface language, the materials named in front. */
export const preparedNoteRowText = (row: PreparedNoteRow) => preparedNote(row.materials.length ? `${nameList(row.materials)}: ${row.note}` : row.note);
