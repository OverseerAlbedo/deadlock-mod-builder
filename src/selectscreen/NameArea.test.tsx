/** Select screen → Name picture → the name area: the ready-made areas first, the area dragged on the
 * drawing, and the numbers in a fold closed at first; all three set the same values. Nothing while the
 * app keeps the area switched off. */
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Project } from '../models';
import { NameAreaControl, forgetNameAreaStates } from './NameArea';
import { FIXED_SPACE, SAME_AREA, UNDER_TAGS, clampArea, presetOf, presets, shownArea, withNameArea, type NameAreaState, type NameAreaValues } from './heroNameArea';

const native = vi.hoisted(() => ({ nameAreaState: vi.fn() }));
vi.mock('../api', async (original) => ({ ...(await original<typeof import('../api')>()), api: native }));

const HERO = 'models/heroes/sample/sample.vmdl';
const GAME = { height: 160, width: 500, bottom: 0, left: 0, space: 600, read: true };
const LIMITS = { height: [140, 320], width: [500, 600], bottom: [-60, 20], left: [0, 120] } as NameAreaState['limits'];
function project(area?: NameAreaValues): Project {
  return { id: 'p1', name: 'Mine', original_model: HERO, customization: { enabled: true, ...(area ? { name_area: area } : {}) } } as unknown as Project;
}
const open = (more: Partial<NameAreaState> = {}): NameAreaState => ({ open: true, classes: ['hero_sample'], game: GAME, limits: LIMITS, ...more });
const saved = (update: ReturnType<typeof vi.fn>) => (update.mock.calls.at(-1)?.[0] as Project).customization.name_area;

beforeEach(() => { forgetNameAreaStates(); native.nameAreaState.mockReset(); });
afterEach(cleanup);

describe('name area', () => {
  it('shows nothing while the app keeps the name area switched off', async () => {
    native.nameAreaState.mockResolvedValue({ ...open(), open: false });
    const { container } = render(<NameAreaControl project={project()} update={vi.fn()} disabled={false}/>);
    await waitFor(() => expect(native.nameAreaState).toHaveBeenCalledWith(HERO, 'p1'));
    expect(container).toBeEmptyDOMElement();
  });

  it('offers the ready-made areas first, one click each, and the game’s area takes the values away', async () => {
    native.nameAreaState.mockResolvedValue(open());
    const update = vi.fn();
    render(<NameAreaControl project={project({ height: 300, width: 600 })} update={update} disabled={false}/>);
    const choices = await screen.findAllByRole('radio');
    expect(choices.map(c => c.querySelector('strong')?.textContent)).toEqual(['Game’s area', 'Taller', 'Larger', 'Lower, to the right']);
    expect(screen.getByRole('radio', { name: /Larger/ })).toHaveAttribute('aria-checked', 'true');
    fireEvent.click(screen.getByRole('radio', { name: /Lower, to the right/ }));
    expect(saved(update)).toEqual({ bottom: -60, left: 120 });
    fireEvent.click(screen.getByRole('radio', { name: /Taller/ }));
    expect(saved(update)).toEqual({ height: 220 });
    fireEvent.click(screen.getByRole('radio', { name: /Game’s area/ }));
    expect('name_area' in (update.mock.calls.at(-1)?.[0] as Project).customization).toBe(false);
    expect(screen.getByText(SAME_AREA)).toBeInTheDocument();
    // The card's head carries "All your mods"; its sentence replaces the notice that said the same.
    expect(document.querySelector('.ss-area-head [data-reach="all-mods"]')).not.toBeNull();
    expect(screen.queryByText(/A mod file you give to someone else/)).toBeNull();
  });

  it('keeps the numbers in a fold closed at first, with the game’s value under each and ends as far as measured', async () => {
    native.nameAreaState.mockResolvedValue(open());
    const update = vi.fn();
    render(<NameAreaControl project={project({ height: 200 })} update={update} disabled={false}/>);
    const fold = (await screen.findByText('Fine-tune the numbers')).closest('details')!;
    expect(fold.open).toBe(false);
    fireEvent.click(screen.getByText('Fine-tune the numbers'));
    const height = screen.getByRole('slider', { name: 'Height' });
    expect(height).toHaveAttribute('min', '140');
    expect(height).toHaveAttribute('max', '320');
    expect(screen.getByRole('slider', { name: 'Width' })).toHaveAttribute('max', '600');
    expect(screen.getByRole('slider', { name: 'Up or down' })).toHaveAttribute('min', '-60');
    expect(screen.getByRole('slider', { name: 'To the right' })).toHaveAttribute('max', '120');
    expect(screen.getByText('Game value 160')).toBeInTheDocument();
    fireEvent.change(screen.getByRole('textbox', { name: 'Width value' }), { target: { value: '560' } });
    fireEvent.keyDown(screen.getByRole('textbox', { name: 'Width value' }), { key: 'Enter' });
    expect(saved(update)).toEqual({ height: 200, width: 560 });
  });

  it('moves and sizes the area on the drawing, saving once when it is let go, and by the arrow keys', async () => {
    native.nameAreaState.mockResolvedValue(open());
    const update = vi.fn();
    render(<NameAreaControl project={project()} update={update} disabled={false}/>);
    const drawing = await screen.findByRole('group', { name: /Name area 500 × 160/ });
    const svg = drawing.querySelector('svg')!;
    // One layout unit per pixel in the test (the drawing's box is as wide as its view).
    svg.getBoundingClientRect = () => ({ width: 860, height: 470, left: 0, top: 0, right: 860, bottom: 470, x: 0, y: 0, toJSON: () => ({}) });
    const top = drawing.querySelector('[data-handle="top"]')!;
    fireEvent.pointerDown(top, { clientX: 100, clientY: 100, pointerId: 1 });
    fireEvent.pointerMove(svg, { clientX: 100, clientY: 40, pointerId: 1 });
    fireEvent.pointerMove(svg, { clientX: 100, clientY: 20, pointerId: 1 });
    expect(update).not.toHaveBeenCalled();
    fireEvent.pointerUp(svg, { clientX: 100, clientY: 20, pointerId: 1 });
    expect(update).toHaveBeenCalledTimes(1);
    expect(saved(update)).toEqual({ height: 240 });
    // Inside the area: moved; a pull past the ends stops at them.
    const inside = drawing.querySelector('[data-handle="move"]')!;
    fireEvent.pointerDown(inside, { clientX: 300, clientY: 300, pointerId: 2 });
    fireEvent.pointerMove(svg, { clientX: 340, clientY: 500, pointerId: 2 });
    fireEvent.pointerUp(svg, { clientX: 340, clientY: 500, pointerId: 2 });
    expect(saved(update)).toEqual({ left: 40, bottom: -60 });
    // Arrow keys move by 10; with Shift they size.
    fireEvent.keyDown(drawing, { key: 'ArrowRight' });
    expect(saved(update)).toEqual({ left: 10 });
    fireEvent.keyDown(drawing, { key: 'ArrowUp', shiftKey: true });
    expect(saved(update)).toEqual({ height: 170 });
  });

  it('fits the name into the game’s space: the width ends at it and a move to the right comes off the name, said in one line', async () => {
    // A made-up space, so the page is seen to use the one read from the game.
    native.nameAreaState.mockResolvedValue(open({ game: { ...GAME, space: 560 } }));
    const update = vi.fn();
    render(<NameAreaControl project={project({ left: 100 })} update={update} disabled={false} picture="data:image/svg+xml,%3Csvg/%3E"/>);
    const line = FIXED_SPACE.replace('{space}', '560');
    expect(await screen.findByText(line)).toBeInTheDocument();
    expect(line).toBe('The game fits the name into a fixed space 560 wide, so the largest sizes can show smaller than their numbers: a move to the right comes off the name’s width, and the hero badge, when the game shows it, takes room beside the name.');
    // The drawing: the area stays at its place, the name is drawn in what the move leaves of it, from the bottom.
    const drawing = screen.getByRole('group', { name: /Name area 500 × 160/ });
    const box = drawing.querySelector('[data-handle="move"]')!;
    expect(box.getAttribute('x')).toBe('180');
    expect(box.getAttribute('width')).toBe('500');
    const name = drawing.querySelector('image')!;
    expect([name.getAttribute('x'), name.getAttribute('width'), name.getAttribute('preserveAspectRatio')]).toEqual(['280', '400', 'xMidYMax meet']);
    expect(screen.getByText('Name up to 400 wide')).toBeInTheDocument();
    // The width ends at the space; Larger is as wide as it.
    fireEvent.click(screen.getByText('Fine-tune the numbers'));
    expect(screen.getByRole('slider', { name: 'Width' })).toHaveAttribute('max', '560');
    expect(screen.getByRole('slider', { name: 'To the right' })).toHaveAttribute('max', '120');
    fireEvent.click(screen.getByRole('radio', { name: /Larger/ }));
    expect(saved(update)).toEqual({ height: 300, width: 560 });
    expect(clampArea({ ...GAME, width: 600 }, LIMITS, { ...GAME, space: 560 }).width).toBe(560);
    // Without a move the name has the whole area and no extra line is shown.
    cleanup(); forgetNameAreaStates();
    native.nameAreaState.mockResolvedValue(open());
    render(<NameAreaControl project={project({ width: 600 })} update={vi.fn()} disabled={false} picture="data:image/svg+xml,%3Csvg/%3E"/>);
    const whole = (await screen.findByRole('group', { name: /Name area 600 × 160/ })).querySelector('image')!;
    expect([whole.getAttribute('x'), whole.getAttribute('width')]).toEqual(['130', '600']);
    expect(screen.queryByText(/Name up to/)).toBeNull();
  });

  it('says the tags are drawn over a name moved down, names another mod whose area shows and why it cannot be set', async () => {
    native.nameAreaState.mockResolvedValue(open({ other: 'Frost' }));
    render(<NameAreaControl project={project({ bottom: -40 })} update={vi.fn()} disabled={false}/>);
    expect(await screen.findByText(UNDER_TAGS)).toBeInTheDocument();
    expect(screen.getByText('Frost’s name area shows (installed later).')).toBeInTheDocument();
    cleanup(); forgetNameAreaStates();
    native.nameAreaState.mockResolvedValue(open({ reason: 'No hero loads it.' }));
    render(<NameAreaControl project={project()} update={vi.fn()} disabled={false}/>);
    expect(await screen.findByText('No hero loads it.')).toBeInTheDocument();
    expect(screen.getAllByRole('radio').every(b => (b as HTMLButtonElement).disabled)).toBe(true);
  });

  it('keeps only the values that differ from the game’s, within the limits', () => {
    expect(withNameArea(project(), { ...GAME, height: 200 }, GAME).customization.name_area).toEqual({ height: 200 });
    expect('name_area' in withNameArea(project({ height: 200 }), null, GAME).customization).toBe(false);
    expect(clampArea({ height: 999, width: 100, bottom: 5.4, left: -3 }, LIMITS, GAME)).toEqual({ height: 320, width: 500, bottom: 5, left: 0 });
    // A game value outside the limits stays as it is.
    const high = { ...GAME, bottom: 40 };
    expect(clampArea({ ...high }, LIMITS, high).bottom).toBe(40);
    expect(clampArea({ ...high, bottom: 30 }, LIMITS, high).bottom).toBe(20);
    const list = presets(GAME, LIMITS);
    expect(presetOf(shownArea({}, GAME), list)).toBe('game');
    expect(presetOf(shownArea({ height: 201 }, GAME), list)).toBeNull();
    // A hero already tall: Taller still grows it.
    expect(presets({ ...GAME, height: 270 }, LIMITS).find(p => p.id === 'taller')?.area.height).toBe(320);
  });
});
