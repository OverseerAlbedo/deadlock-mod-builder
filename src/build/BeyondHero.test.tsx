import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import type { Project } from '../models';
import { BeyondHero, ITEMS_NOT_IN_MOD, TAKEN_NOT_APPLIED, beyondHero } from './BeyondHero';

const project = (customization: Record<string, unknown>) => ({ customization } as unknown as Project);

describe('Build & install: Beyond this hero', () => {
  it('groups what reaches beyond the hero by its badge, from the rows switched on', () => {
    const state = {
      enabled: true,
      hero_tags: [{ slot: 1, text: 'A' }, { slot: 2, text: 'B', enabled: false }],
      hero_colors: { tag_background: '#112233' },
      item_icons: [{ target: 'a' }],
      item_names: [{ item: 'upgrade_close_range', enabled: true, name: 'Dome Shot' }],
      audio: [{ target: 'sounds/hero/a.vsnd_c' }],
    };
    const groups = beyondHero(project(state));
    expect(groups.map(g => [g.kind, g.line])).toEqual([['all-mods', '1 hero tag · 1 tag or icon color'], ['every-hero', '1 item icon · 1 item name']]);
    expect(groups[1].note).toBe(ITEMS_NOT_IN_MOD);
  });

  it('lists hero colors recolored everywhere they are used under Also used, and nothing for objects or effects', () => {
    const state = {
      enabled: true,
      hero_materials: { materials: [
        { target: 'models/a.vmat_c', allow_shared: true, color: [1, 0, 0] },
        { target: 'models/b.vmat_c', color: [1, 0, 0] },
        { target: 'models/c.vmat_c', allow_shared: true, enabled: false },
      ] },
      ability_objects: [{ target: 'models/abilities/x.vmdl' }],
      effect_edits: [{ target: 'particles/x.vpcf_c', edit: { hue: 30 } }],
    };
    const groups = beyondHero(project(state));
    expect(groups.map(g => [g.kind, g.line, g.files])).toEqual([['also-used', '1 material recolored where other models use it', ['models/a.vmat_c']]]);
    expect(beyondHero(project({ ...state, hero_materials: { ...state.hero_materials, enabled: false } }))).toEqual([]);
  });

  it('shows nothing while extras are paused or nothing reaches beyond the hero', () => {
    expect(beyondHero(project({ enabled: false, item_icons: [{ target: 'a' }] }))).toEqual([]);
    expect(beyondHero(project({ enabled: true, audio: [{ target: 'a' }] }))).toEqual([]);
    const { container } = render(<BeyondHero project={project({ enabled: true, audio: [{ target: 'a' }] })} expert/>);
    expect(container).toBeEmptyDOMElement();
  });

  it('leaves item changes taken back on Installed mods out of the count: an install leaves them out', () => {
    const state = { enabled: true, item_icons: [{ target: 'Panorama/A.vtex_c' }, { target: 'b' }], item_names: [{ item: 'upgrade_x', enabled: true, name: 'X' }] };
    expect(beyondHero(project(state), { items: ['panorama/a.vtex_c'] })[0].line).toBe('1 item icon · 1 item name');
    const all = beyondHero(project(state), { items: ['panorama/a.vtex_c', 'b', 'upgrade_x'] });
    expect(all[0].line).toBe('3 item changes taken back on Installed mods');
    expect(all[0].note).toBe(TAKEN_NOT_APPLIED);
    expect(beyondHero(project({ ...state, item_names: [] }), { items: ['panorama/a.vtex_c', 'b'] })[0].line).toBe('2 item changes taken back on Installed mods');
  });

  it('Simple shows the lines; Expert adds the game files', () => {
    const state = project({ enabled: true, item_icons: [{ target: 'a' }] });
    const { rerender } = render(<BeyondHero project={state} expert={false}/>);
    const list = screen.getByRole('region', { name: 'Beyond this hero' });
    expect(list.querySelector('[data-reach="every-hero"]')).not.toBeNull();
    expect(screen.getByText('1 item icon')).toBeVisible();
    expect(screen.getByText(ITEMS_NOT_IN_MOD)).toBeVisible();
    expect(screen.queryByText(/panorama\/images\/items/)).toBeNull();
    rerender(<BeyondHero project={state} expert/>);
    expect(screen.getByText(/^panorama\/images\/items\/… · .* → the app’s items file$/)).toBeVisible();
  });
});
