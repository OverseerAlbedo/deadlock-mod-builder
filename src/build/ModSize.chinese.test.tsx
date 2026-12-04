import { act, cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import type { ModSize } from '../models';
import { SizeDetails } from './ModSize';
import { MIRROR_KEY, setLanguage } from '../i18n';

const MB = 1048576;
const size: ModSize = { total: 507 * MB, groups: { textures: 486 * MB, model: 21 * MB, sounds: 0, animations: 0, other: 0 }, textures: 134, largest: [] };

describe('The size legend in Chinese', () => {
  afterEach(async () => { cleanup(); await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); });
  it('puts no space before the full-width bracket of the share', async () => {
    await act(() => setLanguage('zh-CN'));
    render(<SizeDetails size={size} madeHere/>);
    const legend = screen.getByRole('list');
    expect(legend.textContent).toMatch(/MB（96%）/);
    expect(legend.textContent).not.toMatch(/ （/);
  });
  it('keeps the space before the bracket in English', () => {
    render(<SizeDetails size={size} madeHere/>);
    expect(screen.getByRole('list').textContent).toMatch(/MB \(96%\)/);
  });
});
