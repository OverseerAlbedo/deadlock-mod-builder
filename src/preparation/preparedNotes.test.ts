import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { lookup, setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { GUN_SHAPE_NOTES } from './gunShapeNotes';
import { EARLIER_PREPARED_NOTES, GUN_FIT_NOTES, gunFitNote, PREPARED_NOTES, PREPARED_NOTE_VALUES, preparedNote } from './preparedNotes';
import { FIT_NAMES, TAB_NAMES } from './pageNames';

const BLENDER = join(__dirname, '..', '..', 'src-tauri', 'crates', 'deadlock-preparation', 'resources', 'blender');
const SCRIPTS = ['worker.py', 'material_textures.py', 'blend_source.py', 'scene_isolation.py', 'source_compatibility.py', 'source_helpers.py', 'source_rigs.py', 'weapon_source.py', 'ability_object.py']
  .map(name => readFileSync(join(BLENDER, name), 'utf8')
    // Adjacent string literals read as one, then the escapes as the string holds them.
    .replace(/(['"])\s*\n\s*f?\1/g, '')
    .replace(/\\(['"\\])/g, '$1')
    .replace(/\{\{/g, '{').replace(/\}\}/g, '}'));
/** The templates whose fixed parts (six characters or more) are not in the Blender scripts. */
const missingInScripts = (templates: readonly string[]) => templates.filter(template =>
  template.split(/\{\w+\}/).map(part => part.trim()).filter(part => part.length >= 6)
    .some(part => !SCRIPTS.some(text => text.includes(part))));
const RUST = ['src-tauri/crates/deadlock-preparation/src/service.rs'];

afterEach(async () => { await setLanguage('en'); });

describe('preparation notes', () => {
  it('match what the scripts and the preparation write', () => {
    const fromRust = missingInScripts([...PREPARED_NOTES, ...PREPARED_NOTE_VALUES]);
    expect(missingInRust(fromRust, RUST)).toEqual([]);
  });

  it('say one of a thing in the singular, in English, and several as they come', () => {
    const singular: [string, string][] = [
      ['Kept 5 existing physics bones in 1 groups with their skin weights. This preserves independent rigging only; Source 2 simulation, gravity, spring motion and collisions are not generated.', 'Kept 5 existing physics bones in 1 group with their skin weights. This preserves independent rigging only; Source 2 simulation, gravity, spring motion and collisions are not generated.'],
      ['Kept 1 existing physics bones in 1 groups with their skin weights.', 'Kept 1 existing physics bone in 1 group with its skin weights.'],
      ['1 source bones follow mapped body joints with their rest offsets preserved. Their independent source twist, corrective, facial or physics motion is not transferred.', '1 source bone follows a mapped body joint with its rest offset preserved. Its independent source twist, corrective, facial or physics motion is not transferred.'],
      ['Body: movement probes found 1 severe edge-strain observations.', 'Body: movement probes found 1 severe edge-strain observation.'],
      ['Imported the source rest skeleton and undeformed geometry. 1 pose drivers and 1 pose constraints are authoring controls and will not be exported.', 'Imported the source rest skeleton and undeformed geometry. 1 pose driver and 1 pose constraint are authoring controls and will not be exported.'],
      ["Fingers bent to the hero's resting curl (1 finger segments), so the hero's grip closes them around the gun.", "Fingers bent to the hero's resting curl (1 finger segment), so the hero's grip closes them around the gun."],
      ['1 object(s) use their textures with another UV map than the first one; that UV map is exported first so the textures line up in game.', '1 object uses its textures with another UV map than the first one; that UV map is exported first so the textures line up in game.'],
      ['Resolved character rigs from mesh bindings; ignored 1 unused armatures and combined 1 equivalent rest rigs.', 'Resolved character rigs from mesh bindings; ignored 1 unused armature and combined 1 equivalent rest rig.'],
      ['Recovered 1 disconnected links for rest conversion using surviving anatomical joints.', 'Recovered 1 disconnected link for rest conversion using surviving anatomical joints.'],
      ['Used 1 surviving helpers for missing body roles.', 'Used 1 surviving helper for a missing body role.'],
      ['Excluded 1 MMD collision helper meshes from character geometry.', 'Excluded 1 MMD collision helper mesh from character geometry.'],
      ['Character rig: Armature. Set aside 1 object that are not part of the character: Lamp.', 'Character rig: Armature. Set aside 1 object that is not part of the character: Lamp.'],
      ['Ignored 1 camera/light/empty objects.', 'Ignored 1 camera/light/empty object.'],
      ['Made 1 objects from collection instances real so they can be exported.', 'Made 1 object from collection instances real so it can be exported.'],
    ];
    for (const [written, shown] of singular) {
      expect(preparedNote(written)).toBe(shown);
      const several = written.replace(/\b1 (?!object that)/g, '12 ');
      expect(preparedNote(several)).toBe(several.replace('object that are', 'object that is'));
    }
  });

  it('read in Chinese and name the page as the interface does', async () => {
    await setLanguage('zh-CN');
    const path = [TAB_NAMES.review, FIT_NAMES.feet, FIT_NAMES.feetOnTheFloor].map(name => lookup(name, name)).join(' → ');
    expect(path).toBe('适配与检查 → 双脚 → 双脚贴地');
    const feet = preparedNote("The feet reach 4.5 in above the floor (the hero's own soles stand at height 0): the fit lines up the ankles and these feet are shorter than the hero's. Fit & review → Feet → Feet on the floor can stand them on the floor.");
    expect(feet).toContain(`“${path}”`);
    expect(feet).toContain('4.5 英寸');
    expect(feet).not.toMatch(/[A-Za-z]{3}/);
  });

  it('name Appearance & weapons and its tabs in full, and read a note saved before that alike', async () => {
    for (const note of PREPARED_NOTES.filter(n => /Appearance|Materials/.test(n))) expect(note, note).toMatch(/Appearance & weapons/);
    await setLanguage('zh-CN');
    const now = preparedNote('Body: fully transparent in the source (an expression layer); hidden in the game unless shown in Appearance & weapons → Face → Face details.');
    const before = preparedNote('Body: fully transparent in the source (an expression layer); hidden in the game unless shown in Appearance > Face details.');
    expect(now).toBe(before);
    expect(now).toContain('外观与武器 → 面部 → 面部细节');
    for (const note of EARLIER_PREPARED_NOTES.filter(n => !n.includes('{'))) {
      const shown = preparedNote(note.replace(/in Appearance\b/, 'in Appearance & weapons').replace('in Materials', 'in Appearance & weapons → Materials'));
      expect(shown, note).toBe(preparedNote(note));
      expect(shown, note).not.toMatch(/[A-Za-z]{3}/);
    }
  });

  it('fill the values a script puts in', async () => {
    await setLanguage('zh-CN');
    const gun = preparedNote("The gun (Rifle) was fitted to the hero's gun and skinned to weapon_hand_L. Check grip, aim and muzzle position in game.");
    expect(gun).toContain('Rifle');
    expect(gun).toContain('weapon_hand_L');
    expect(gun).not.toMatch(/fitted|Check/);
    const left = preparedNote("The left-hand gun (Pistol, a copy of the right-hand gun) was fitted to the hero's left-hand gun and skinned to the original weapon bones; its parts were joined into 2 meshes. Check grip, aim and muzzle position in game.");
    expect(left).not.toMatch(/left-hand|copy|original weapon|joined|meshes/);
    expect(preparedNote('Feet turned toward the hero\'s foot direction (left 4.3°); not turned: right (no foot role).')).not.toMatch(/left|right|turned|role/);
    expect(preparedNote('Feet on the floor: the feet reached 2.0 in below the floor; the shins were shortened by 2.0 in (the hips and knees stay where they were) and the feet turn about the model\'s own ankles. Check the walk and the ankles in game.'))
      .not.toMatch(/[A-Za-z]{3}/);
  });

  it('say in Chinese that a copy could not keep its carried choices, with the report it looked for', async () => {
    await setLanguage('zh-CN');
    const file = 'D:\\Work\\0123\\humanoid_preparation\\run\\prepared-1\\preparation-report.json';
    const note = preparedNote(`The material choices and Physics & preview settings of the project this copy was made from could not be carried over: that project's preparation report (${file}) is missing or cannot be read. This happens when that project's stored data was cleared or the copy comes from another computer. Check Appearance & weapons → Materials and Physics & preview.`);
    expect(note).toContain(file);
    expect(note).toContain('外观与武器 → 材质');
    expect(note.replace(file, '')).not.toMatch(/[A-Za-z]{3}/);
    const changed = preparedNote(`The material choices and Physics & preview settings you made before choosing another hero could not be carried over: the earlier preparation report (${file}) is missing or cannot be read. This happens when this project's stored data was cleared or the project comes from another computer. Check Appearance & weapons → Materials and Physics & preview.`);
    expect(changed).toContain(file);
    expect(changed.replace(file, '')).not.toMatch(/[A-Za-z]{3}/);
  });

  it('show a composed note sentence by sentence, and keep what matches nothing', async () => {
    await setLanguage('zh-CN');
    const fit = preparedNote('Source torso, head and leg proportions retained after overall scale and alignment. Arm lengths retained; source elbows and wrists can differ from hero animation pivots. Check joint movement, weapon grip and clothing clearance in game.');
    expect(fit).not.toMatch(/[A-Za-z]{3}/);
    expect(fit).not.toMatch(/。 /);
    expect(preparedNote('Something new. Another thing.')).toBe('Something new. Another thing.');
  });

  it('say in Chinese what the body of a hero with unusual proportions was scaled to, at the automatic size and at another one', async () => {
    await setLanguage('zh-CN');
    const note = (body: string) => preparedNote(`This hero has unusual proportions (short legs). Preserve source proportions scaled the body to ${body}, fitted the legs to the hero and spread the arm length over the whole arm. Some stretching or clipping can remain; check the arms in game.`);
    expect(note("the hero's hips and shoulders")).toContain('已按英雄的髋部和肩部缩放身体');
    expect(note("110% of the hero's hips and shoulders")).toContain('已按英雄髋部和肩部的 110%缩放身体');
    expect(note("110% of the hero's hips and shoulders")).not.toMatch(/[A-Za-z]{3}/);
  });

  it('leave every note as it came in English', () => {
    const note = "The feet reach 4.5 in above the floor (the hero's own soles stand at height 0): the fit lines up the ankles and these feet are shorter than the hero's. Fit & review → Feet → Feet on the floor can stand them on the floor.";
    expect(preparedNote(note)).toBe(note);
  });
});

describe('the notes of a gun\'s fit', () => {
  it('match what weapon.rs writes', () => {
    expect(missingInRust([...GUN_FIT_NOTES, ...GUN_SHAPE_NOTES], ['src-tauri/crates/deadlock-preparation/src/weapon.rs'])).toEqual([]);
  });
  it('read in Chinese, with the distance and the hand', async () => {
    const muzzle = 'The muzzle ends 223 mm from the original muzzle. Shots and muzzle flashes still come from the original position.';
    expect(gunFitNote(muzzle)).toBe(muzzle);
    await setLanguage('zh-CN');
    expect(gunFitNote(muzzle)).toBe('枪口末端距原枪口 223 毫米。子弹和枪口火焰仍从原来的位置发出。');
    for(const note of GUN_SHAPE_NOTES)expect(gunFitNote(note)).not.toMatch(/[A-Za-z]{3}/);
    expect(gunFitNote('The barrel direction was read from the part names (front and rear parts).')).toBe('枪管方向是从部件名称（前部和后部部件）读取的。');
    expect(gunFitNote("Measured from the hero's original gun meshes.")).toBe('按英雄原枪的网格测量。');
    expect(gunFitNote("Measured from the hero's original left-hand gun.")).toBe('按英雄原来的左手枪测量。');
    expect(gunFitNote("Measured from the hero's original right-hand gun.")).toBe('按英雄原来的右手枪测量。');
  });
});
