import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { BONE_GROUPS, boneGroupName } from './boneGroups';

afterEach(() => setLanguage('en'));
describe('the groups of bones on Joint matches', () => {
  it('are the ones Rust names', () => {
    // The two hands are put together from a side and "hand", a group with an arrow from its kind and the hero bone.
    const whole = BONE_GROUPS.filter(name => !['Left hand', 'Right hand', 'Other bones'].includes(name)).map(name => name.replace(' → {target}', ''));
    const crate = 'src-tauri/crates/deadlock-preparation/src/';
    expect(missingInRust(whole, [`${crate}automap.rs`, `${crate}following.rs`])).toEqual([]);
  });
  it('all read in Chinese, with the hero bone kept', async () => {
    expect(boneGroupName('Extra deformation bones')).toBe('Extra deformation bones');
    await setLanguage('zh-CN');
    expect(boneGroupName('Extra deformation bones')).toBe('额外变形骨骼');
    expect(boneGroupName('Hair → head')).toBe('头发 → head');
    for (const name of BONE_GROUPS) expect(boneGroupName(name.replace('{target}', '1'))).not.toMatch(/[A-Za-z]/);
    expect(boneGroupName('A new group')).toBe('A new group');
  });
});
