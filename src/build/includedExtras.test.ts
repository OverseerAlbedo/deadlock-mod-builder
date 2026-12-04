import { describe, expect, it } from 'vitest';
import type { Project } from '../models';
import { includedExtras } from './includedExtras';
import { forceMapTextures } from './mapTexturesSwitch';

const project = (customization: Record<string, unknown>) => ({ customization } as unknown as Project);
const object = (target: string, enabled = true) => ({ target, enabled, source: 'C:\\Models\\block.gltf', fit: {} });

describe('the extras a build includes', () => {
  it('names the rows that are switched on', () => {
    const state = { enabled: true, ability_objects: [object('models/a.vmdl'), object('models/b.vmdl', false)], audio: [{ target: 'a' }, { target: 'b' }], icons: [{ target: 'c', enabled: false }] };
    expect(includedExtras(project(state), true)).toBe('2 sounds · 1 ability object');
  });

  it('leaves changes taken back on Installed mods out, as Beyond this hero does: an install leaves them out', () => {
    forceMapTextures(true);
    try {
      const state = { enabled: true, item_icons: [{ target: 'Panorama/A.vtex_c' }], item_names: [{ item: 'upgrade_x', enabled: true, name: 'X' }],
        map_textures: [{ picture: 'p/1', source: 'a.png' }, { picture: 'p/2', source: 'b.png' }, { picture: 'p/3', source: 'c.png' }] };
      expect(includedExtras(project(state), true)).toBe('1 item icon · 1 item name · 3 map pictures');
      expect(includedExtras(project(state), true, { items: ['panorama/a.vtex_c'], maps: ['p/2'] })).toBe('1 item name · 2 map pictures');
    } finally { forceMapTextures(null); }
  });

  it('is empty while extras are paused or there are none', () => {
    expect(includedExtras(project({ enabled: false, ability_objects: [object('models/a.vmdl')] }), true)).toBe('');
    expect(includedExtras(project({ enabled: true }), true)).toBe('');
  });

  it('counts the game hero\'s colors only without a replacement model', () => {
    const state = { enabled: true, hero_materials: { materials: [{ target: 'm' }] } };
    expect(includedExtras(project(state), false)).toBe('1 hero color');
    expect(includedExtras(project(state), true)).toBe('');
  });

  it('counts renamed items that are switched on, as item icons are counted', () => {
    const state = { enabled: true, item_icons: [{ target: 'a' }], item_names: [{ item: 'upgrade_close_range', enabled: true, name: 'Dome Shot' }, { item: 'upgrade_clip_size', enabled: false, name: 'Big Clip' }] };
    expect(includedExtras(project(state), true)).toBe('1 item icon · 1 item name');
    state.item_names[1].enabled = true;
    expect(includedExtras(project(state), true)).toBe('1 item icon · 2 item names');
  });

  it('counts the map pictures that are switched on, only while map textures are on', () => {
    const state = { enabled: true, map_textures: [{ picture: 'a/0', enabled: true, source: 'a.png' }, { picture: 'b/0', enabled: false, source: 'b.png' }] };
    try {
      forceMapTextures(true);
      expect(includedExtras(project(state), true)).toBe('1 map picture');
      state.map_textures[1].enabled = true;
      expect(includedExtras(project(state), true)).toBe('2 map pictures');
      forceMapTextures(false);
      expect(includedExtras(project(state), true)).toBe('');
    } finally { forceMapTextures(null); }
  });

  it('counts the hero tags that are switched on', () => {
    const state = { enabled: true, hero_tags: [{ slot: 1, enabled: true, text: 'Sample' }, { slot: 2, enabled: false, text: 'Other' }] };
    expect(includedExtras(project(state), true)).toBe('1 hero tag');
    state.hero_tags[1].enabled = true;
    expect(includedExtras(project(state), false)).toBe('2 hero tags');
  });
});
