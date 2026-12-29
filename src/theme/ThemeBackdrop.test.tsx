import { act, render } from '@testing-library/react';
import { readFileSync } from 'node:fs';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { STRENGTH_ALPHA, backdropChoices, gradientAlpha } from './backdrop';
import { QUIET_AREAS, ThemeBackdrop, drawGradient, maskPattern, patternArea } from './ThemeBackdrop';
import { recordingPen, type Call } from './recordingPen.testkit';
import { themeById } from './themes';

const choices = backdropChoices(null);
let pens: Call[][] = [];
let frames: FrameRequestCallback[] = [];
const box = (x: number, y: number, w: number, h: number) => ({left: x, top: y, width: w, height: h, right: x + w, bottom: y + h, x, y, toJSON: () => ({})}) as DOMRect;
function motion(reduce: boolean) {
  vi.stubGlobal('matchMedia', (query: string) => ({matches: reduce && query.includes('reduce'), addEventListener: vi.fn(), removeEventListener: vi.fn()}));
}
beforeEach(() => {
  pens = []; frames = [];
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(() => { const {pen, calls} = recordingPen(); pens.push(calls); return pen as unknown as CanvasRenderingContext2D; });
  vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => { frames.push(callback); return frames.length; });
  vi.stubGlobal('cancelAnimationFrame', vi.fn());
  motion(false);
});
afterEach(() => { vi.unstubAllGlobals(); Object.defineProperty(document, 'hidden', {configurable: true, value: false}); });
const names = (calls: Call[]) => calls.map(call => call.name);

describe('The layer behind the pages', () => {
  it('draws nothing for a theme without a gradient, or with both switches off', () => {
    const {container, rerender} = render(<ThemeBackdrop theme={themeById('original')} choices={choices} busy={false}/>);
    expect(container.querySelector('.theme-backdrop')).toBeNull();
    rerender(<ThemeBackdrop theme={themeById('indigo-hour')} choices={{...choices, effect: false, gradient: false}} busy={false}/>);
    expect(container.querySelector('.theme-backdrop')).toBeNull();
    expect(pens).toHaveLength(0);
  });
  it('draws the gradient under the pattern, the pattern at its strength, and moves it in a frame loop', () => {
    const {container} = render(<ThemeBackdrop theme={themeById('indigo-hour')} choices={choices} busy={false}/>);
    const canvases = container.querySelectorAll('canvas');
    expect(canvases).toHaveLength(2);
    expect((canvases[1] as HTMLCanvasElement).style.opacity).toBe(String(STRENGTH_ALPHA.quiet));
    expect(container.querySelector('.theme-backdrop')).toHaveAttribute('aria-hidden', 'true');
    expect(names(pens[0])).toContain('createLinearGradient');
    expect(pens[0].find(call => call.name === 'set globalAlpha')?.args[0]).toBe(gradientAlpha(themeById('indigo-hour')));
    expect(frames.length).toBe(1);
  });
  it('stands still when Windows asks for less motion: one picture, no frame loop', () => {
    motion(true);
    render(<ThemeBackdrop theme={themeById('indigo-hour')} choices={choices} busy={false}/>);
    expect(frames).toHaveLength(0);
    expect(pens.some(calls => names(calls).includes('drawImage'))).toBe(true);
  });
  it('stands still when the user turned motion off', () => {
    render(<ThemeBackdrop theme={themeById('indigo-hour')} choices={{...choices, motion: false}} busy={false}/>);
    expect(frames).toHaveLength(0);
  });
  it('stops while an operation runs and while the window is hidden, and goes on afterwards', () => {
    const {rerender} = render(<ThemeBackdrop theme={themeById('indigo-hour')} choices={choices} busy={true}/>);
    expect(frames).toHaveLength(0);
    rerender(<ThemeBackdrop theme={themeById('indigo-hour')} choices={choices} busy={false}/>);
    expect(frames).toHaveLength(1);
    Object.defineProperty(document, 'hidden', {configurable: true, value: true});
    act(() => { document.dispatchEvent(new Event('visibilitychange')); });
    expect(window.cancelAnimationFrame).toHaveBeenCalled();
    const before = frames.length;
    act(() => { frames[frames.length - 1](1000); });
    // The cancelled loop is not asked again while hidden (the stubbed frame ran once by hand).
    expect(frames.length).toBeLessThanOrEqual(before + 1);
  });
  it('draws at most 20 frames a second', () => {
    render(<ThemeBackdrop theme={themeById('indigo-hour')} choices={choices} busy={false}/>);
    const drawsBefore = pens.flat().filter(call => call.name === 'drawImage').length;
    act(() => { frames[frames.length - 1](100); });
    act(() => { frames[frames.length - 1](120); });
    act(() => { frames[frames.length - 1](140); });
    const drawn = pens.flat().filter(call => call.name === 'drawImage').length - drawsBefore;
    expect(drawn).toBe(1);
  });
});

describe('Where the pattern shows', () => {
  it('is the workspace below its page title, minus every 3D view', () => {
    document.body.innerHTML = '<main class="workspace"><header class="page-title">Title</header><div class="viewport"><canvas></canvas></div></main><div id="own"><canvas></canvas></div>';
    vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
      if (this.classList.contains('workspace')) return box(200, 60, 800, 600);
      if (this.classList.contains('page-title')) return box(230, 90, 700, 50);
      if (this.classList.contains('viewport') || this.parentElement?.classList.contains('viewport')) return box(500, 300, 300, 200);
      return box(0, 0, 1000, 700);
    });
    const area = patternArea(document, document.getElementById('own'));
    expect(area.workspace).toEqual({x: 200, y: 60, w: 800, h: 600});
    expect(area.fadeFrom).toBe(140);
    expect(area.cutouts).toEqual([{x: 500, y: 300, w: 300, h: 200}, {x: 500, y: 300, w: 300, h: 200}]);
    const {pen, calls} = recordingPen();
    maskPattern(pen, area, 1000, 700);
    const clears = calls.filter(call => call.name === 'clearRect').map(call => call.args);
    // Outside the workspace: above, below, left, right; then the 3D views.
    expect(clears).toContainEqual([0, 0, 1000, 60]);
    expect(clears).toContainEqual([0, 0, 200, 600].map((v, i) => i === 1 ? 60 : v));
    expect(clears).toContainEqual([498, 298, 304, 204]);
    expect(calls.find(call => call.name === 'createLinearGradient')?.args).toEqual([0, 130, 0, 260]);
    document.body.innerHTML = '';
  });
  it('draws the gradient from the top stop to the bottom stop over the surface', () => {
    const {pen, calls} = recordingPen(), theme = themeById('kyoto-dusk');
    drawGradient(pen, theme, 1000, 700, true);
    expect(calls.filter(call => call.name === 'addColorStop').map(call => call.args)).toEqual(theme.stops!.map((stop, i) => [i / 4, stop]));
    const off = recordingPen();
    drawGradient(off.pen, theme, 1000, 700, false);
    expect(off.calls.some(call => call.name === 'createLinearGradient')).toBe(false);
  });
});

describe('Text that sits straight on the workspace', () => {
  it('fades the pattern in below a page heading that is not a page title, and keeps it from behind the section list and the bottom bars', () => {
    document.body.innerHTML = '<main class="workspace"><div class="prep-workspace"><header class="prep-heading">Prepare model</header><div class="settings-places">General</div><footer class="extras-bottom-bar">0 active changes</footer></div></main>';
    vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
      if (this.classList.contains('workspace')) return box(200, 60, 800, 600);
      if (this.classList.contains('prep-heading')) return box(230, 90, 700, 80);
      if (this.classList.contains('settings-places')) return box(230, 200, 200, 300);
      if (this.classList.contains('extras-bottom-bar')) return box(230, 600, 700, 50);
      return box(0, 0, 0, 0);
    });
    const area = patternArea(document);
    expect(area.fadeFrom).toBe(170);
    expect(area.cutouts).toEqual([{x: 230, y: 200, w: 200, h: 300}, {x: 230, y: 600, w: 700, h: 50}]);
    document.body.innerHTML = '';
  });
  it('keeps the pattern from behind Settings\' head as well as its row of section boxes (the page has no studio frame)', () => {
    document.body.innerHTML = '<main class="workspace"><div class="settings-studio"><header class="page-title studio-head">Settings</header><div class="settings-places">General</div></div></main>';
    vi.spyOn(Element.prototype, 'getBoundingClientRect').mockImplementation(function (this: Element) {
      if (this.classList.contains('workspace')) return box(200, 60, 800, 600);
      if (this.classList.contains('studio-head')) return box(230, 90, 700, 100);
      if (this.classList.contains('settings-places')) return box(230, 200, 700, 90);
      return box(0, 0, 0, 0);
    });
    expect(patternArea(document).cutouts).toEqual([{x: 230, y: 90, w: 700, h: 100}, {x: 230, y: 200, w: 700, h: 90}]);
    document.body.innerHTML = '';
  });
  it('gives those places the studio frame\'s fill, so their text reads as the frame\'s text does', () => {
    const css = readFileSync('src/theme/themeBackdrop.css', 'utf8');
    const rule = css.match(/[^}]*\{[^}]*\}/g)!.find(block => block.includes('.app-shell.backdrop-on .settings-places'))!;
    for (const area of QUIET_AREAS.split(', ')) expect(rule).toContain(`.app-shell.backdrop-on ${area}`);
    expect(rule).toContain('72%');
  });
});
