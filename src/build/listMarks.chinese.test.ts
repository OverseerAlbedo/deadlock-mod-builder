import { readdirSync, readFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { MIRROR_KEY, setLanguage } from '../i18n';
import type { ModSize } from '../models';
import type { PreparationOptions } from '../preparation/models';
import { faceChipDetail } from '../preparation/panels/FacePanel';
import { oneLine } from './modSizeText';
import { closed } from './words';

// Lists the code joins inside a sentence take the Chinese list mark in Chinese and stay ", " in English.
afterEach(async () => { await setLanguage('en'); localStorage.removeItem(MIRROR_KEY); });

const MB = 1048576;
const size = { total: 507 * MB, groups: { textures: 486 * MB, model: 21 * MB, sounds: 0, animations: 0, other: 0 }, textures: 1, largest: [], hero: 'Hero', hero_side: 2048 } as unknown as ModSize;
const face = { face_follows_hero: true, face_blink: {} } as PreparationOptions;

describe('lists in a sentence', () => {
  it('Fit & review → Face in the game names its parts with the list mark', async () => {
    expect(faceChipDetail(face)).toBe('Jaw, Eyes, Blink');
    await setLanguage('zh-CN');
    expect(faceChipDetail(face)).toBe('下颌、眼睛、眨眼');
  });

  it('the one-line mod size separates its groups with a full-width comma', async () => {
    expect(oneLine(size)).toBe('507 MB: textures 486 MB, model 21 MB');
    await setLanguage('zh-CN');
    expect(oneLine(size)).not.toContain(', ');
    expect(oneLine(size)).toMatch(/^507 MB：\S+ 486 MB，\S+ 21 MB$/);
  });
});

describe('a sentence that may come without its final stop', () => {
  it('gets one only when it has none', () => {
    expect(closed('It stopped (os error 2)')).toBe('It stopped (os error 2).');
    expect(closed('It stopped.')).toBe('It stopped.');
    expect(closed('Is it there?')).toBe('Is it there?');
    expect(closed('(It stopped.)')).toBe('(It stopped.)');
    expect(closed('请重新打开“特效”。')).toBe('请重新打开“特效”。');
    expect(closed('无法运行：OpenGL 4.6', '。')).toBe('无法运行：OpenGL 4.6。');
    expect(closed('')).toBe('');
  });
});

// Every ", " join left in the code is one that is not a list inside a shown sentence.
const LEFT: Record<string, string[]> = {
  // CSS gradient stops.
  'src/extras/ColorEditor.tsx': ['%`).join'],
  'src/extras/ColorRangeCard.tsx': ['%`).join'],
  'src/extras/effectEdits.ts': ['%`).join', '(s.position)}`).join'],
  'src/extras/Effects.tsx': ['%`).join'],
  'src/theme/ThemeCustomizer.tsx': ['%`).join'],
  // An editable field the code splits again at ",".
  'src/components/Equipment.tsx': ['(row.sources??[]).join'],
  // Engine class names in a tooltip, as the files name them.
  'src/extras/AssetPreview.tsx': ['group.classes.join'],
  // English only (the shown label goes through the catalog).
  'src/history/useProjectHistory.tsx': ['labels.slice(0, 2).join', 'labels.join'],
  // A rotation as three numbers.
  'src/preparation/panels/ViewColumn.tsx': ['rotation.join'],
  // Object names as the file holds them, in a code-style line.
  'src/preparation/WeaponPanel.tsx': ['mono">{c.objects.join'],
};
const JOIN = /\.join\((['"]), \1\)/g;
function sources(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap(entry => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return sources(path);
    return /\.tsx?$/.test(entry.name) && !/\.test\.tsx?$/.test(entry.name) ? [path] : [];
  });
}

describe('the joins with ", " left in the code', () => {
  it('are only the ones that are not a list in a shown sentence', () => {
    const root = join(__dirname, '..', '..');
    const found: Record<string, string[]> = {};
    for (const file of sources(join(root, 'src'))) {
      const text = readFileSync(file, 'utf8');
      for (const match of text.matchAll(JOIN)) {
        const line = text.slice(Math.max(text.lastIndexOf('\n', match.index) + 1, match.index - 40), match.index + match[0].length);
        const rel = relative(root, file).split('\\').join('/');
        const known = (LEFT[rel] ?? []).find(snippet => line.includes(snippet));
        (found[rel] ??= []).push(known ?? line.trim().slice(-80));
      }
    }
    expect(found).toEqual(LEFT);
  });
});
