import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import type { ModSize } from '../models';
import { RowSize, SizeDetails } from './ModSize';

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

describe('The size of a mod on the page', () => {
  it('shows the total, the bar split by group and a legend with each group', () => {
    render(<SizeDetails size={size({ hint: undefined })} madeHere/>);
    expect(screen.getByText('507 MB', { selector: 'b' })).toBeVisible();
    expect(screen.getByText('134 textures')).toBeVisible();
    const bar = screen.getByTestId('mod-size-bar');
    expect([...bar.children].map(part => [part.className, (part as HTMLElement).style.width])).toEqual([
      ['mod-size-part textures', `${(486 / 507) * 100}%`], ['mod-size-part model', `${(21 / 507) * 100}%`], ['mod-size-part other', `${(300_000 / (507 * MB)) * 100}%`],
    ]);
    const legend = within(screen.getByRole('list', { name: 'What takes the space' }));
    expect(legend.getAllByRole('listitem').map(item => item.textContent)).toEqual([
      'Textures 486 MB (96%)', 'Model 21 MB (4%)', 'Sounds none', 'Animations none', 'Other under 1 MB',
    ]);
    expect(screen.queryByRole('note')).toBeNull();
  });

  it('shows the textures hint for a mod made here, with its large textures on request', () => {
    render(<SizeDetails size={size()} madeHere/>);
    const hint = within(screen.getByRole('note'));
    expect(hint.getByText('Textures are 96% of this mod')).toBeVisible();
    expect(hint.getByText(/^17 of its textures are larger than the hero’s own textures in the game \(2048 px\)/)).toBeVisible();
    expect(hint.getByText(/That takes about 302 MB off the mod\.$/)).toBeVisible();
    expect(screen.queryByRole('table')).toBeNull();
    fireEvent.click(hint.getByRole('button', { name: 'Show the large textures' }));
    const rows = within(screen.getByRole('table', { name: 'Largest files' })).getAllByRole('row').slice(1);
    expect(rows.map(r => [...r.querySelectorAll('td')].map(c => c.textContent))).toEqual([
      ['hair_color.vtex_c', '8192 × 4096 px', '45 MB'], ['x.vmdl_c', '', '21 MB'], ['face_color.vtex_c', '2048 × 2048 px', '5.0 MB'],
    ]);
    expect(rows.map(r => r.classList.contains('larger'))).toEqual([true, false, false]);
    fireEvent.click(hint.getByRole('button', { name: 'Hide the large textures' }));
    expect(screen.queryByRole('table')).toBeNull();
  });

  it('gives a mod from elsewhere the size and the bar but no hint', () => {
    render(<SizeDetails size={size()} madeHere={false}/>);
    expect(screen.getByTestId('mod-size-bar')).toBeInTheDocument();
    expect(screen.queryByRole('note')).toBeNull();
    expect(screen.queryByText(/larger than the hero/)).toBeNull();
  });

  it('puts the size, a thin bar and "Large textures" in an installed row', () => {
    const { rerender } = render(<RowSize size={size()} bytes={510 * MB} madeHere/>);
    expect(screen.getByText('507 MB')).toBeVisible();
    expect(screen.getByTestId('mod-size-bar')).toHaveClass('thin');
    expect(screen.getByText('Large textures')).toHaveAttribute('title', '17 textures are larger than the hero’s own (2048 px).');
    rerender(<RowSize size={size()} bytes={510 * MB} madeHere={false}/>);
    expect(screen.queryByText('Large textures')).toBeNull();
    rerender(<RowSize bytes={510 * MB} madeHere/>);
    expect(screen.getByText('510 MB')).toBeVisible();
    expect(screen.queryByTestId('mod-size-bar')).toBeNull();
  });
});
