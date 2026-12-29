/** Select screen → Name picture → the name area: the ready-made areas first, the area dragged on the
 * drawing, and the numbers in a fold closed at first; all three set the same values. Nothing while the
 * app keeps the area switched off. */
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Project } from '../models';
import { NameAreaControl, forgetNameAreaStates } from './NameArea';
import { askHeroAnswersAgain } from './heroAnswers';
import { AREA_UNREAD, FIXED_SPACE, SAME_AREA, UNDER_TAGS, clampArea, nameSize, nameSizeMax, presetOf, presets, shownArea, sizedName, sliderEnds, withNameArea, type NameAreaState, type NameAreaValues } from './heroNameArea';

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
    // As far right as the game's box leaves beside the narrowest width (600 − 500).
    expect(saved(update)).toEqual({ bottom: -60, left: 100 });
    fireEvent.click(screen.getByRole('radio', { name: /Taller/ }));
    expect(saved(update)).toEqual({ height: 220 });
    fireEvent.click(screen.getByRole('radio', { name: /Game’s area/ }));
    expect('name_area' in (update.mock.calls.at(-1)?.[0] as Project).customization).toBe(false);
    expect(screen.getByText(SAME_AREA)).toBeInTheDocument();
    // The card's head carries "All your mods"; its sentence replaces the notice that said the same.
    expect(document.querySelector('.ss-area-head [data-reach="all-mods"]')).not.toBeNull();
    expect(screen.queryByText(/A mod file you give to someone else/)).toBeNull();
  });

  it('Explanations Short: each “?” ends a line: the head’s, the area size’s and the first slider’s', async () => {
    localStorage.setItem('dmb.explanations', 'short');
    native.nameAreaState.mockResolvedValue(open());
    render(<NameAreaControl project={project({ height: 200 })} update={vi.fn()} disabled={false}/>);
    fireEvent.click(await screen.findByText('Fine-tune the numbers'));
    expect([...document.querySelectorAll('.studio-explain')].map(mark => mark.parentElement?.className)).toEqual(['ss-area-head', 'ss-area-line', 'ss-area-game-value ss-area-line']);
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
    expect(screen.getByRole('slider', { name: 'To the right' })).toHaveAttribute('max', '100');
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

  it('a number slider with one value left cannot be moved', async () => {
    // Moved as far right as the box allows, the width has one value left: its slider is off, the others are not.
    native.nameAreaState.mockResolvedValue(open({ game: { ...GAME, space: 560 } }));
    render(<NameAreaControl project={project({ left: 60 })} update={vi.fn()} disabled={false}/>);
    fireEvent.click(await screen.findByText('Fine-tune the numbers'));
    const width = screen.getByRole('slider', { name: 'Width' });
    expect([width.getAttribute('min'), width.getAttribute('max')]).toEqual(['500', '500']);
    expect(width).toBeDisabled();
    expect(screen.getByRole('slider', { name: 'To the right' })).toBeEnabled();
    expect(screen.getByRole('slider', { name: 'Height' })).toBeEnabled();
  });
  it('fits the width and the move to the right into the game’s box together, and says the game squeezes at its edge', async () => {
    // A made-up box, so the page is seen to use the one read from the game.
    native.nameAreaState.mockResolvedValue(open({ game: { ...GAME, space: 560 } }));
    const update = vi.fn();
    render(<NameAreaControl project={project({ left: 40 })} update={update} disabled={false} picture="data:image/svg+xml,%3Csvg/%3E"/>);
    const line = FIXED_SPACE.replaceAll('{space}', '560');
    expect(await screen.findByText(line)).toBeInTheDocument();
    expect(line).toBe('The game draws the name in a box 560 wide, beside the hero badge when it shows one, so the width and the move to the right together end at 560. At that edge the game squeezes the name smaller; it does not cut it off.');
    // The drawing: the area centred over the tags and moved right by its move; the name in it, from the bottom.
    const drawing = screen.getByRole('group', { name: /Name area 500 × 160/ });
    const box = drawing.querySelector('[data-handle="move"]')!;
    expect([box.getAttribute('x'), box.getAttribute('width')]).toEqual(['220', '500']);
    const name = drawing.querySelector('image')!;
    expect([name.getAttribute('x'), name.getAttribute('width'), name.getAttribute('preserveAspectRatio')]).toEqual(['220', '500', 'xMidYMax meet']);
    expect(screen.queryByText(/Name up to/)).toBeNull();
    // The width ends where the box ends beside the move; the move, where the box leaves the narrowest width.
    fireEvent.click(screen.getByText('Fine-tune the numbers'));
    expect(screen.getByRole('slider', { name: 'Width' })).toHaveAttribute('max', '520');
    expect(screen.getByRole('slider', { name: 'To the right' })).toHaveAttribute('max', '60');
    fireEvent.click(screen.getByRole('radio', { name: /Larger/ }));
    expect(saved(update)).toEqual({ height: 300, width: 560 });
    expect(clampArea({ ...GAME, width: 600 }, LIMITS, { ...GAME, space: 560 }).width).toBe(560);
    // An area saved past the box (by an earlier version): the name is drawn squeezed, and said so.
    cleanup(); forgetNameAreaStates();
    native.nameAreaState.mockResolvedValue(open({ game: { ...GAME, space: 560 } }));
    render(<NameAreaControl project={project({ left: 100 })} update={vi.fn()} disabled={false} picture="data:image/svg+xml,%3Csvg/%3E"/>);
    const squeezed = (await screen.findByRole('group', { name: /Name area 500 × 160/ })).querySelector('image')!;
    expect([squeezed.getAttribute('x'), squeezed.getAttribute('width')]).toEqual(['280', '460']);
    expect(screen.getByText('Name up to 460 wide')).toBeInTheDocument();
    // Without a move the name has the whole area and no extra line is shown.
    cleanup(); forgetNameAreaStates();
    native.nameAreaState.mockResolvedValue(open());
    render(<NameAreaControl project={project({ width: 600 })} update={vi.fn()} disabled={false} picture="data:image/svg+xml,%3Csvg/%3E"/>);
    const whole = (await screen.findByRole('group', { name: /Name area 600 × 160/ })).querySelector('image')!;
    expect([whole.getAttribute('x'), whole.getAttribute('width')]).toEqual(['130', '600']);
    expect(screen.queryByText(/Name up to/)).toBeNull();
  });

  it('draws the game’s fade of a hero’s name across the picture as the game draws it, and says so', async () => {
    native.nameAreaState.mockResolvedValue(open({ game: { ...GAME, height: 140, fade: { start: 40, end: 100, opacity: 19 } } }));
    render(<NameAreaControl project={project({ width: 600, height: 311 })} update={vi.fn()} disabled={false} picture="data:image/svg+xml,%3Csvg/%3E" shape={[1200, 400]}/>);
    expect(await screen.findByText('The game fades this hero’s name toward its right end, to 19% at the end; the drawing shows the fade.')).toBeInTheDocument();
    const drawing = screen.getByRole('group', { name: /Name area 600 × 311/ });
    const name = drawing.querySelector('image')!;
    expect(name.getAttribute('mask')).toMatch(/^url\(#.+-mask\)$/);
    // The page 1200 × 400 fitted in 600 × 311 is 600 wide: the fade spans it, full to 40 %, 19 % at the end.
    const gradient = drawing.querySelector('linearGradient')!;
    expect(Number(gradient.getAttribute('x2')) - Number(gradient.getAttribute('x1'))).toBe(600);
    const stops = [...gradient.querySelectorAll('stop')].map(s => [s.getAttribute('offset'), s.getAttribute('stop-opacity')]);
    expect(stops).toEqual([['0.4', null], ['1', '0.19']]);
    // A hero the game does not fade: no fade, no line.
    cleanup(); forgetNameAreaStates();
    native.nameAreaState.mockResolvedValue(open());
    render(<NameAreaControl project={project()} update={vi.fn()} disabled={false} picture="data:image/svg+xml,%3Csvg/%3E"/>);
    expect((await screen.findByRole('group', { name: /Name area/ })).querySelector('image')!.getAttribute('mask')).toBeNull();
    expect(screen.queryByText(/fades this hero’s name/)).toBeNull();
  });

  it('draws the tags and ability icons under the game’s area at the game’s sizes, all inside the drawing', async () => {
    native.nameAreaState.mockResolvedValue(open());
    render(<NameAreaControl project={project()} update={vi.fn()} disabled={false}/>);
    const drawing = await screen.findByRole('group', { name: /Name area 500 × 160/ });
    const svg = drawing.querySelector('svg')!;
    const height = Number(svg.getAttribute('viewBox')!.split(' ')[3]);
    const box = drawing.querySelector('[data-handle="move"]')!;
    const bottom = Number(box.getAttribute('y')) + 160;
    const tags = [...drawing.querySelectorAll('.ss-area-tag')];
    const icons = [...drawing.querySelectorAll('.ss-area-icon')];
    expect(tags.map(tag => tag.getAttribute('width'))).toEqual(['180', '180', '180']);
    expect(tags.map(tag => Number(tag.getAttribute('y')) - bottom)).toEqual([6, 16, 6]);
    expect(icons.map(icon => icon.getAttribute('r'))).toEqual(['38', '38', '38', '38']);
    expect(Number(icons[0].getAttribute('cy')) + 38).toBeLessThanOrEqual(height);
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

  // The hero's own area could not be read: the usual one stands in for it (its height is what this project saved).
  const USUAL = { height: 160, width: 500, bottom: 0, left: 0, space: 600, read: false };
  it.each([['its classes are not known', { classes: [], game: USUAL, reason: 'No hero loads it.' }], ['only its stylesheets were not read', { game: USUAL }]])('writes nothing while the hero’s area is not known: %s', async (_, more) => {
    native.nameAreaState.mockResolvedValue(open(more));
    const update = vi.fn();
    render(<NameAreaControl project={project({ height: 160, width: 540 })} update={update} disabled={false}/>);
    expect(await screen.findByText(AREA_UNREAD)).toBeInTheDocument();
    const drawing = screen.getByRole('group', { name: 'Name area 540 × 160' });
    expect(drawing).toHaveAttribute('tabindex', '-1');
    expect(document.querySelectorAll('.ss-area-handle')).toHaveLength(0);
    for (const button of [...screen.getAllByRole('radio'), screen.getByRole('button', { name: 'Game’s area' })]) { expect(button).toBeDisabled(); fireEvent.click(button); }
    fireEvent.keyDown(drawing, { key: 'ArrowRight' });
    fireEvent.pointerDown(document.querySelector('.ss-area-box')!, { clientX: 100, clientY: 100 });
    fireEvent.pointerUp(drawing.querySelector('svg')!, { clientX: 160, clientY: 60 });
    const box = screen.getByRole('textbox', { name: 'Height value', hidden: true });
    expect(box).toBeDisabled();
    fireEvent.focus(box); fireEvent.change(box, { target: { value: '200' } }); fireEvent.keyDown(box, { key: 'Enter' });
    expect(update).not.toHaveBeenCalled();
  });

  it('says why nothing can be changed over the drawing at the top of the page’s card', async () => {
    native.nameAreaState.mockResolvedValue(open({ classes: [], game: USUAL, reason: 'No hero loads it.' }));
    const view = document.createElement('div'); document.body.append(view);
    render(<NameAreaControl project={project()} update={vi.fn()} disabled={false} view={view}/>);
    const lines = [await screen.findByText('No hero loads it.'), screen.getByText(AREA_UNREAD)], drawing = screen.getByRole('group', { name: 'Name area 500 × 160' });
    for (const line of lines) {
      expect(view).toContainElement(line);
      expect(line.compareDocumentPosition(drawing) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    }
    cleanup(); view.remove();
  });

  it('keeps no refusal: the card asks again when it opens next, and while it is open when the hero’s assets were read again', async () => {
    const mine = { ...GAME, height: 220 };
    native.nameAreaState.mockResolvedValue(open({ classes: [], game: USUAL, reason: 'No hero loads it.' }));
    const view = render(<NameAreaControl project={project()} update={vi.fn()} disabled={false}/>);
    expect(await screen.findByText('No hero loads it.')).toBeInTheDocument();
    view.unmount();
    const second = render(<NameAreaControl project={project()} update={vi.fn()} disabled={false}/>);
    expect(await screen.findByText('No hero loads it.')).toBeInTheDocument();
    expect(native.nameAreaState).toHaveBeenCalledTimes(2);
    native.nameAreaState.mockResolvedValue(open({ game: mine }));
    act(() => askHeroAnswersAgain());
    expect(await screen.findByRole('group', { name: 'Name area 500 × 220' })).toBeInTheDocument();
    expect(screen.queryByText('No hero loads it.')).toBeNull();
    expect(screen.queryByText(AREA_UNREAD)).toBeNull();
    // A good answer is kept, until the assets are read again.
    second.unmount();
    render(<NameAreaControl project={project()} update={vi.fn()} disabled={false}/>);
    expect(screen.getByRole('group', { name: 'Name area 500 × 220' })).toBeInTheDocument();
    expect(native.nameAreaState).toHaveBeenCalledTimes(3);
    native.nameAreaState.mockResolvedValue(open());
    act(() => askHeroAnswersAgain());
    expect(await screen.findByRole('group', { name: 'Name area 500 × 160' })).toBeInTheDocument();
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

describe('the name card’s Size past the game’s area', () => {
  // A hero whose name is 140 high, and a picture about 1.93 times as wide as it is high.
  const LOW = { ...GAME, height: 140 };
  const PICTURE = [1930, 1000] as const;

  it('reaches 600 wide in the box of 600 and comes back to the same number from what it saves', () => {
    const plain = shownArea({}, LOW);
    expect(nameSize(100, plain, PICTURE, LOW)).toBe(100);
    const max = nameSizeMax(plain, PICTURE, LOW, LIMITS);
    expect(max).toBe(222);
    expect(sizedName(max, plain, PICTURE, LOW, LIMITS)).toEqual({ size: 100, area: { ...plain, width: 600, height: 311 } });
    // Every number from 30 to the end saves an area and a size that read back as that number.
    for (let size = 30; size <= max; size++) {
      const out = sizedName(size, plain, PICTURE, LOW, LIMITS);
      expect(nameSize(out.size, out.area, PICTURE, LOW)).toBe(size);
      expect(out.area.width + out.area.left).toBeLessThanOrEqual(600);
    }
    // Up to 100 the area is the game’s; the place stays.
    const moved = { ...plain, bottom: -40, width: 560, height: 260 };
    expect(sizedName(80, moved, PICTURE, LOW, LIMITS)).toEqual({ size: 80, area: { ...plain, bottom: -40 } });
    expect(sizedName(500, moved, PICTURE, LOW, LIMITS)).toEqual({ size: 100, area: { ...plain, bottom: -40, width: 600, height: 311 } });
  });

  it('ends where the box ends: a move to the right leaves less width, and a tall picture ends at the height limit', () => {
    const right = { ...shownArea({}, LOW), left: 60 };
    expect(sizedName(999, right, PICTURE, LOW, LIMITS).area).toMatchObject({ left: 60, width: 540 });
    expect(nameSizeMax(right, PICTURE, LOW, LIMITS)).toBeLessThan(222);
    const tall = [1000, 1000] as const;
    expect(sizedName(999, shownArea({}, LOW), tall, LOW, LIMITS).area).toMatchObject({ height: 320 });
    // No larger area draws it larger: the Size ends at 100.
    expect(nameSizeMax(shownArea({}, LOW), PICTURE, { ...LOW, space: 500 }, { ...LIMITS, height: [140, 140] })).toBe(100);
  });

  it('fits the width and the move to the right into the box together', () => {
    expect(sliderEnds('width', LIMITS, GAME, { ...GAME, left: 40 })).toEqual([500, 560]);
    expect(sliderEnds('left', LIMITS, GAME)).toEqual([0, 100]);
    expect(clampArea({ ...GAME, width: 600, left: 120 }, LIMITS, GAME)).toMatchObject({ left: 100, width: 500 });
  });
});
