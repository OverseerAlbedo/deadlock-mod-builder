/** Select screen → Hero tags → Colors (variant A): three rows, the app's picker one at a time,
 * Game color, the plain contrast notice, the other mod whose colours show, and nothing at all
 * while the app keeps the colours switched off. */
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { MIRROR_KEY, setLanguage } from '../i18n';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Project } from '../models';
import { TagColors, forgetHeroColorStates } from './TagColors';
import { askHeroAnswersAgain } from './heroAnswers';
import { LOW_CONTRAST, contrast, lowContrast, withTagColor, type HeroColorsState } from './heroTagColors';

const native = vi.hoisted(() => ({ heroColorsState: vi.fn() }));
vi.mock('../api', async (original) => ({ ...(await original<typeof import('../api')>()), api: native }));

const HERO = 'models/heroes/sample/sample.vmdl';
const GAME = { tag_background: '#a2c7e5', tag_words: '#ffefd7', ability_icons: '#a2c7e5' };
function project(colors?: Project['customization']['hero_colors']): Project {
  return { id: 'p1', name: 'Mine', original_model: HERO, customization: { enabled: true, ...(colors ? { hero_colors: colors } : {}) } } as unknown as Project;
}
const open = (more: Partial<HeroColorsState> = {}): HeroColorsState => ({ open: true, classes: ['hero_sample'], game: GAME, ...more });

beforeEach(() => { forgetHeroColorStates(); native.heroColorsState.mockReset(); });
afterEach(cleanup);

describe('tag colours', () => {
  it('shows nothing while the app keeps the colours switched off', async () => {
    native.heroColorsState.mockResolvedValue({ open: false, classes: [], game: {} });
    const { container } = render(<TagColors project={project()} update={vi.fn()} disabled={false}/>);
    await waitFor(() => expect(native.heroColorsState).toHaveBeenCalledWith(HERO, 'p1'));
    expect(container).toBeEmptyDOMElement();
  });

  it('keeps no refusal and no answer without the game’s colours: it asks again when it opens next and when the hero’s assets were read again', async () => {
    const show = () => render(<TagColors project={project()} update={vi.fn()} disabled={false}/>);
    native.heroColorsState.mockResolvedValue(open({ classes: [], game: {}, reason: 'No hero loads it.' }));
    const first = show();
    expect(await screen.findByText('No hero loads it.')).toBeInTheDocument();
    first.unmount();
    native.heroColorsState.mockResolvedValue(open({ game: { tag_words: GAME.tag_words } }));
    show();
    expect(await screen.findByText(GAME.tag_words)).toBeInTheDocument();
    expect(screen.queryByText('No hero loads it.')).toBeNull();
    native.heroColorsState.mockResolvedValue(open());
    act(() => askHeroAnswersAgain());
    expect(await screen.findAllByText(GAME.tag_background)).toHaveLength(2);
    cleanup(); show();
    expect(screen.getAllByText(GAME.tag_background)).toHaveLength(2);
    expect(native.heroColorsState).toHaveBeenCalledTimes(3);
  });

  it('lists the three colours, opens one picker at a time and puts the game colour back', async () => {
    native.heroColorsState.mockResolvedValue(open());
    const update = vi.fn();
    render(<TagColors project={project({ tag_words: '#112233' })} update={update} disabled={false}/>);
    expect(await screen.findByRole('heading', { name: 'Colors' })).toBeInTheDocument();
    for (const label of ['Tag background', 'Tag words', 'Ability icons']) expect(screen.getByText(label)).toBeInTheDocument();
    expect(screen.getAllByText('Yours')).toHaveLength(1);
    expect(screen.getAllByText('the game’s')).toHaveLength(2);
    expect(screen.getByText('#112233')).toBeInTheDocument();
    // Each colour row carries "All your mods"; its sentence replaces the notice that said the same.
    expect(document.querySelectorAll('.ss-color-row [data-reach="all-mods"]')).toHaveLength(3);
    expect(document.querySelectorAll('.ss-color-row > .ss-color-controls > .ss-color-swatch ~ [data-reach="all-mods"]')).toHaveLength(3);
    expect(screen.queryByText(/A mod file you give to someone else/)).toBeNull();
    // One picker at a time.
    fireEvent.click(screen.getByRole('button', { name: /Tag background/ }));
    expect(document.querySelectorAll('.color-picker')).toHaveLength(1);
    fireEvent.click(screen.getByRole('button', { name: /Ability icons/ }));
    expect(document.querySelectorAll('.color-picker')).toHaveLength(1);
    // Game color: only for a colour of yours; it removes the saved value.
    const resets = screen.getAllByRole('button', { name: 'Game color' });
    expect(resets.map(b => (b as HTMLButtonElement).disabled)).toEqual([true, false, true]);
    fireEvent.click(resets[1]);
    expect(update).toHaveBeenCalledWith(expect.objectContaining({ customization: { enabled: true } }));
  });

  it('says plainly when the words may be hard to read, and names the other mod whose colours show', async () => {
    native.heroColorsState.mockResolvedValue(open({ other: 'Frost' }));
    render(<TagColors project={project({ tag_background: '#fff0d8' })} update={vi.fn()} disabled={false}/>);
    expect(await screen.findByText(LOW_CONTRAST)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /dark/i })).toBeNull();
    expect(screen.getByText('Frost’s colors show (installed later).')).toBeInTheDocument();
  });

  it('says why the colours cannot be set and keeps the rows closed', async () => {
    native.heroColorsState.mockResolvedValue(open({ classes: [], game: {}, reason: 'No hero loads it.' }));
    render(<TagColors project={project()} update={vi.fn()} disabled={false}/>);
    expect(await screen.findByText('No hero loads it.')).toBeInTheDocument();
    expect(screen.getAllByRole('button', { name: 'Game color' }).every(b => (b as HTMLButtonElement).disabled)).toBe(true);
  });

  it('keeps the colours in lower case and drops the field when none is left', () => {
    const one = withTagColor(project(), 'tag_words', '#ABCDEF');
    expect(one.customization.hero_colors).toEqual({ tag_words: '#abcdef' });
    expect('hero_colors' in withTagColor(one, 'tag_words', null).customization).toBe(false);
    expect(contrast([1, 1, 1], [0, 0, 0])).toBeCloseTo(21);
    expect(lowContrast({}, GAME)).toBe(false);
    expect(lowContrast({ tag_words: '#a0c5e3' }, GAME)).toBe(true);
  });
});

describe('the drawing of the screen', () => {
  it('paints the tags, their words and the ability circles in the project colours', async () => {
    const { ScreenMap } = await import('./ScreenMap');
    const { container } = render(<ScreenMap lit={null} colors={{ background: '#112233', words: '#445566', icons: '#778899' }}/>);
    expect([...container.querySelectorAll<SVGElement>('.ss-map-tag')].map(r => r.style.fill)).toEqual(Array(3).fill('#112233'));
    expect(container.querySelectorAll<SVGElement>('.ss-map-tag-words')).toHaveLength(3);
    expect([...container.querySelectorAll<SVGElement>('.ss-map-shape.ss-map-ability')].every(c => c.style.stroke === '#778899')).toBe(true);
  });
});

describe('tag colours in the color square', () => {
  it('chooses a colour in the square with the hue strip, the sliders under Exact values, and saves it as hex', async () => {
    native.heroColorsState.mockResolvedValue(open());
    const update = vi.fn();
    render(<TagColors project={project()} update={update} disabled={false}/>);
    fireEvent.click(await screen.findByRole('button', { name: /Tag background/ }));
    const square = screen.getByRole('slider', { name: 'Tag background saturation and brightness' });
    expect(square).toHaveClass('color-square');
    expect(screen.getByRole('slider', { name: 'Tag background hue' }).closest('.color-picker-sliders')).toHaveClass('hue-only');
    expect(screen.getByText('Exact values').closest('details')!.open).toBe(false);
    // The game's #a2c7e5 without saturation: the grey of its brightness, saved in lower case as before.
    fireEvent.keyDown(square, { key: 'Home' });
    expect(update).toHaveBeenLastCalledWith(withTagColor(project(), 'tag_background', '#e5e5e5'));
    expect(update.mock.lastCall![0].customization.hero_colors).toEqual({ tag_background: '#e5e5e5' });
  });

  it('names the square and Exact values in Chinese', async () => {
    await act(() => setLanguage('zh-CN'));
    try {
      native.heroColorsState.mockResolvedValue(open());
      render(<TagColors project={project()} update={vi.fn()} disabled={false}/>);
      fireEvent.click(await screen.findByRole('button', { name: /标签背景/ }));
      expect(screen.getByRole('slider', { name: '标签背景饱和度和亮度' })).toHaveClass('color-square');
      expect(screen.getByText('精确数值')).toBeInTheDocument();
    } finally {
      cleanup();
      await act(() => setLanguage('en'));
      localStorage.removeItem(MIRROR_KEY);
    }
  });
});
