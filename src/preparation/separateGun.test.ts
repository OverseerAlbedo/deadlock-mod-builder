import { describe, expect, it } from 'vitest';
import { gunProjectFile, gunProjectOfAnother, gunProjectPath } from './SeparateGun';

describe('the gun project of a separate gun model', () => {
  const model = 'models/weapons/sample_gun.vmdl';
  it('is made beside the project file', () => {
    expect(gunProjectPath('C:\\Projects\\Copy.dmb.json', model)).toBe('C:\\Projects\\Copy.gun-sample_gun.dmb.json');
  });
  it('of another project (a copy saved before it was left behind) is never this project\'s own', () => {
    const first = gunProjectPath('C:\\Projects\\First.dmb.json', model);
    expect(gunProjectOfAnother(first, 'C:\\Projects\\Copy.dmb.json')).toBe(true);
    expect(gunProjectOfAnother(first, 'D:\\Elsewhere\\First.dmb.json')).toBe(true);
    // Its own, in any letter case and with either slash.
    expect(gunProjectOfAnother(first, 'C:\\Projects\\First.dmb.json')).toBe(false);
    expect(gunProjectOfAnother(first.toLowerCase(), 'C:/Projects/FIRST.dmb.json')).toBe(false);
    // Its own, chosen in a file field: the long Windows spelling, on a drive and on a network share.
    expect(gunProjectOfAnother(`\\\\?\\${first}`, 'C:\\Projects\\First.dmb.json')).toBe(false);
    expect(gunProjectOfAnother(gunProjectPath('\\\\?\\UNC\\server\\share\\First.dmb.json', model), '\\\\server\\share\\First.dmb.json')).toBe(false);
    // A weapon project the user named and chose (Weapon model) is not a gun project of another project.
    expect(gunProjectOfAnother('C:\\Projects\\my weapon.dmb.json', 'C:\\Projects\\Copy.dmb.json')).toBe(false);
  });

  it('is written only where no other project uses the file', async () => {
    const copy = 'C:\\Projects\\Copy.dmb.json', named = 'C:\\Projects\\my weapon.dmb.json', beside = gunProjectPath(copy, model);
    const used = (...files: string[]) => async (file: string) => files.includes(file) ? ['First'] : [];
    // Nothing linked, its own, and a file of the user's own name that only this project links.
    expect(await gunProjectFile(undefined, copy, model, used())).toEqual({ file: beside, own: false, from: undefined });
    expect(await gunProjectFile(beside, copy, model, used(beside))).toEqual({ file: beside, own: true });
    expect(await gunProjectFile(named, copy, model, used())).toEqual({ file: named, own: true });
    // One that another project links too stays as it is: this project goes on with a copy of it.
    expect(await gunProjectFile(named, copy, model, used(named))).toEqual({ file: beside, own: false, from: named });
    // One made beside another project is not written either, nor a file of the wanted name that another project uses.
    const first = gunProjectPath('C:\\Projects\\First.dmb.json', model);
    expect(await gunProjectFile(first, copy, model, used())).toEqual({ file: beside, own: false, from: undefined });
    expect(await gunProjectFile(named, copy, model, used(named, beside))).toEqual({ file: 'C:\\Projects\\Copy.gun-sample_gun-2.dmb.json', own: false, from: named });
    expect(gunProjectOfAnother('C:\\Projects\\Copy.gun-sample_gun-2.dmb.json', copy)).toBe(false);
  });
});
