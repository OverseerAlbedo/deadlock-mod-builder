import { describe, expect, it } from 'vitest';
import type { ModSize } from '../models';
import { groupRows, hintFor, largerThanHero, oneLine, pixelsText, sizeText } from './modSizeText';

const MB = 1048576;
const size = (over: Partial<ModSize> = {}): ModSize => ({
  total: 507 * MB, groups: { textures: 486 * MB, model: 21 * MB, sounds: 0, animations: 0, other: 300_000 }, textures: 134,
  largest: [
    { path: 'models/heroes/x/materials/hair_color.vtex_c', kind: 'texture', bytes: 45 * MB, pixels: [8192, 4096] },
    { path: 'models/heroes/x/x.vmdl_c', kind: 'character_model', bytes: 21 * MB },
    { path: 'models/heroes/x/materials/face_color.vtex_c', kind: 'texture', bytes: 5 * MB, pixels: [2048, 2048] },
  ],
  hero: 'Vindicta', hero_side: 2048, hint: { count: 17, bytes: 403 * MB, hero_side: 2048, saving: 302 * MB }, ...over,
});

describe('the size of a mod in words', () => {
  it('says none, under 1 MB, or megabytes', () => {
    expect(sizeText(0)).toBe('none');
    expect(sizeText(300_000)).toBe('under 1 MB');
    expect(sizeText(21 * MB)).toBe('21 MB');
  });

  it('lists the five groups in a fixed order with their share', () => {
    const rows = groupRows(size());
    expect(rows.map(r => r.group)).toEqual(['textures', 'model', 'sounds', 'animations', 'other']);
    expect(rows.map(r => [r.name, r.text, r.percent])).toEqual([
      ['Textures', '486 MB', 96], ['Model', '21 MB', 4], ['Sounds', 'none', 0], ['Animations', 'none', 0], ['Other', 'under 1 MB', 0],
    ]);
  });

  it('puts the groups that hold something on one line', () => {
    expect(oneLine(size())).toBe('507 MB: textures 486 MB, model 21 MB, other under 1 MB');
  });

  it('writes a pixel size as width by height', () => {
    expect(pixelsText([4096, 2048])).toBe('4096 × 2048 px');
  });
});

describe('the textures hint', () => {
  it('shows for a mod made here whose textures are larger than the hero’s own', () => {
    const hint = hintFor(size(), true)!;
    expect(hint.title).toBe('Textures are 96% of this mod');
    expect(hint.lines).toEqual([
      '17 of its textures are larger than the hero’s own textures in the game (2048 px): 403 MB together.',
      'To make it smaller: save those images with their longer side at 2048 px in your model’s folder, then prepare the model again and build. That takes about 302 MB off the mod.',
    ]);
    expect(hint.short).toBe('17 textures are larger than the hero’s own (2048 px).');
  });

  it('names one texture in the singular', () => {
    const hint = hintFor(size({ hint: { count: 1, bytes: 45 * MB, hero_side: 4096, saving: 34 * MB } }), true)!;
    expect(hint.lines[0]).toBe('1 texture is larger than the hero’s own textures in the game (4096 px): 45 MB.');
    expect(hint.short).toBe('1 texture is larger than the hero’s own (4096 px).');
  });

  it('does not show without the backend’s hint, or for a mod made elsewhere', () => {
    expect(hintFor(size({ hint: undefined }), true)).toBeNull();
    expect(hintFor(size(), false)).toBeNull();
  });

  it('marks only the largest files whose longer side passes the hero’s, and only with a hint', () => {
    const s = size();
    expect(s.largest.map(f => largerThanHero(f, s))).toEqual([true, false, false]);
    const none = size({ hint: undefined });
    expect(none.largest.map(f => largerThanHero(f, none))).toEqual([false, false, false]);
  });
});
