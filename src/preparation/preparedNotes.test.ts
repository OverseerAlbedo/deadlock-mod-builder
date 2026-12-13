import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { lookup, setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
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

  it('show a composed note sentence by sentence, and keep what matches nothing', async () => {
    await setLanguage('zh-CN');
    const fit = preparedNote('Source torso, head and leg proportions retained after overall scale and alignment. Arm lengths retained; source elbows and wrists can differ from hero animation pivots. Check joint movement, weapon grip and clothing clearance in game.');
    expect(fit).not.toMatch(/[A-Za-z]{3}/);
    expect(fit).not.toMatch(/。 /);
    expect(preparedNote('Something new. Another thing.')).toBe('Something new. Another thing.');
  });

  it('leave every note as it came in English', () => {
    const note = "The feet reach 4.5 in above the floor (the hero's own soles stand at height 0): the fit lines up the ankles and these feet are shorter than the hero's. Fit & review → Feet → Feet on the floor can stand them on the floor.";
    expect(preparedNote(note)).toBe(note);
  });
});

describe('the notes of a gun\'s fit', () => {
  it('match what weapon.rs writes', () => {
    expect(missingInRust(GUN_FIT_NOTES, ['src-tauri/crates/deadlock-preparation/src/weapon.rs'])).toEqual([]);
  });
  it('read in Chinese, with the distance and the hand', async () => {
    const muzzle = 'The muzzle ends 223 mm from the original muzzle. Shots and muzzle flashes still come from the original position.';
    expect(gunFitNote(muzzle)).toBe(muzzle);
    await setLanguage('zh-CN');
    expect(gunFitNote(muzzle)).toBe('枪口末端距原枪口 223 毫米。子弹和枪口火焰仍从原来的位置发出。');
    expect(gunFitNote("Measured from the hero's original gun meshes.")).toBe('按英雄原枪的网格测量。');
    expect(gunFitNote("Measured from the hero's original left-hand gun.")).toBe('按英雄原来的左手枪测量。');
    expect(gunFitNote("Measured from the hero's original right-hand gun.")).toBe('按英雄原来的右手枪测量。');
  });
});
