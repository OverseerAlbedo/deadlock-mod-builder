import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { OBJECT_FEATURES, OBJECT_KIND_TEXTS, OBJECT_MOTION_TEXTS, showKeptItem, showMotionNote, showObjectKind } from './objectKindTexts';
import { kindText } from './objectCatalog';
import { OBJECT_MOTION_NOT_READ, type ObjectRow } from './objectTypes';

const RUST = ['src-tauri/crates/deadlock-components/src/ability_objects.rs', 'src-tauri/crates/deadlock-components/src/object_morphs.rs'];

afterEach(() => setLanguage('en'));

describe('Extras → Objects: the kind line and kept items Rust writes', () => {
  it('every template and feature word still matches the English the Rust code writes', () => {
    expect(missingInRust(OBJECT_KIND_TEXTS, RUST)).toEqual([]);
    expect(missingInRust(OBJECT_FEATURES.map((word) => `"${word}"`), RUST)).toEqual([]);
  });

  it('shows the kind lines in Chinese', async () => {
    await setLanguage('zh-CN');
    expect(showObjectKind('An object an effect draws, with body groups')).toBe('特效绘制的物体，带身体组');
    expect(showObjectKind('Animated object · 30 moving parts')).toBe('动画物体 · 30 个活动部件');
    expect(showObjectKind('An object the game places')).not.toMatch(/[A-Za-z]/);
    expect(showObjectKind('An object an effect draws, with collision, one bone and an outline')).not.toMatch(/[A-Za-z]/);
    expect(showKeptItem('Its hit areas')).not.toMatch(/[A-Za-z]/);
  });

  it('shows the offered object\'s kind line through kindText, the catalog row unchanged', async () => {
    await setLanguage('zh-CN');
    const row = { offered: true, kind: { label: 'Object with bones · 2 moving parts' } } as unknown as ObjectRow;
    expect(kindText(row)).toBe('带骨骼的物体 · 2 个活动部件');
    expect(row.kind!.label).toBe('Object with bones · 2 moving parts');
  });

  it('leaves a list with an unknown word, and English, as it came', async () => {
    await setLanguage('zh-CN');
    expect(showObjectKind('An object an effect draws, with wings')).toContain('wings');
    await setLanguage('en');
    expect(showObjectKind('An object an effect draws, with body groups')).toBe('An object an effect draws, with body groups');
  });
});

describe('Extras → Objects: the player note Rust writes', () => {
  const NOTE = "The game animates this object in a way the app cannot show here, so the object is shown at rest.";
  it('still matches the English of object_motion.rs, and the page copy is the same text', () => {
    expect(missingInRust(OBJECT_MOTION_TEXTS, ['src-tauri/crates/deadlock-pipeline/src/object_motion.rs'])).toEqual([]);
    expect(OBJECT_MOTION_TEXTS).toEqual([NOTE]);
    expect(OBJECT_MOTION_NOT_READ).toBe(NOTE);
  });
  it('shows the note in Chinese', async () => {
    await setLanguage('zh-CN');
    expect(showMotionNote(NOTE)).not.toMatch(/[A-Za-z]/);
  });
});
