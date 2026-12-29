import { describe, expect, it } from 'vitest';
import { chipsShown, countMeshes } from './meshRoom';

describe('the meshes a lane card names', () => {
  it('shows every chip that fits, and leaves room for the count when some do not', () => {
    expect(chipsShown([50, 50, 50], 160, 5, 39)).toEqual({shown: 3, used: 160});
    expect(chipsShown([50, 50, 50], 159, 5, 39)).toEqual({shown: 2, used: 105});
    expect(chipsShown([50, 50, 50], 143, 5, 39)).toEqual({shown: 1, used: 50});
    expect(chipsShown([], 100, 5, 39)).toEqual({shown: 0, used: 0});
  });

  it('names the only mesh of a card however long, and leaves the count alone when no mesh fits beside it', () => {
    expect(chipsShown([400], 200, 5, 39)).toEqual({shown: 1, used: 200});
    expect(chipsShown([400, 50], 200, 5, 39)).toEqual({shown: 0, used: 0});
  });

  it('writes the count on the card\'s row, and takes it away when every chip fits', () => {
    const box = (left: number, width: number) => ({left, width, right: left + width}) as DOMRect;
    const root = document.createElement('div');
    root.innerHTML = '<div class="mapping-lane-card-row"><span class="mapping-lane-meshes"><i></i><i></i><i></i></span></div>';
    const row = root.firstElementChild as HTMLElement, list = row.firstElementChild as HTMLElement;
    let width = 150;
    Object.defineProperty(row, 'clientWidth', {get: () => width});
    row.getBoundingClientRect = () => box(0, width);
    list.getBoundingClientRect = () => box(0, width);
    for (const chip of list.children) chip.getBoundingClientRect = () => box(0, 50);
    countMeshes(root);
    expect(row.dataset.more).toBe('+1');
    width = 60; countMeshes(root);
    expect(row.dataset.more).toBe('+3');
    expect(row).toHaveAttribute('data-none');
    width = 300; countMeshes(root);
    expect(row).not.toHaveAttribute('data-none');
    expect(row.dataset.more).toBeUndefined();
    expect(row.getAttribute('style') ?? '').toBe('');
  });
});
