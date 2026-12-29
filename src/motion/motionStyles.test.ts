import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { aroundRows } from './ClipList';

const read = (...path: string[]) => readFileSync(join(process.cwd(), 'src', ...path), 'utf8');

describe('Window-height views', () => {
  it('Motion\'s player goes down to 220 px in a low window and ends above a bar that sticks at the foot', () => {
    const rule = read('motion', 'motion.css').match(/\.motion-studio \.clip-player \.clip-canvas \{[^}]*\}/)![0];
    expect(rule).toContain('min-height: 220px');
    expect(rule).toContain('max-height: max(220px, calc(100dvh - 520px - var(--note-h, 0px) - var(--studio-foot-h, 0px)))');
    // A line over the view is one line of 12.5px at 1.45 with 5px above and below, and its border.
    expect(read('motion', 'motion.css')).toContain('.clip-player:has(> .studio-view-note) { --note-h: 30px; }');
    expect(read('studio', 'studio.css')).toContain('.studio-view-note { margin: 0; padding: 5px 12px; font-size: 12.5px; line-height: 1.45;');
  });

  it('Select screen\'s player leaves the bar its room', () => {
    expect(read('motion', 'motion.css')).toContain('--clip-height: clamp(320px, calc(100vh - 360px - var(--note-h, 0px) - var(--studio-foot-h, 0px)), 680px)');
  });

  it('Extras\' window-height views leave the bar its room', () => {
    expect(read('extras', 'objects.css')).toContain('height: clamp(320px, calc(62vh - var(--note-h, 0px) - var(--studio-foot-h, 0px)), 780px)');
    expect(read('extras', 'extrasStudio.css')).not.toMatch(/calc\(100dvh - 330px\)/);
  });
});

describe('The select screen sketch', () => {
  it('draws an unlit mark as a text-ink digit on a plain ringed disc, the lit one in the accent', () => {
    const styles = read('selectscreen', 'selectScreen.css');
    expect(styles).toMatch(/\.ss-map-part:not\(\.lit\) \.ss-map-mark circle \{ fill: var\(--surface\); stroke: var\(--border\);/);
    expect(styles).toMatch(/\.ss-map-part:not\(\.lit\) \.ss-map-mark text \{ fill: var\(--text\); \}/);
    expect(styles).not.toMatch(/\.ss-map-part\.dim \.ss-map-mark \{ opacity/);
  });
});

describe('Settings path fields', () => {
  it('keep Browse… inside an empty field and wrap a long suggested path inside its box', () => {
    const styles = read('components', 'settingsStudio.css');
    expect(styles).toMatch(/\.settings-path-field \.path-editor > \.row > input \{ flex: 1 1 auto; width: auto; min-width: 0; \}/);
    expect(styles).toMatch(/\.settings-path-field \.field-check > button \{[^}]*max-width: 100%; white-space: normal; overflow-wrap: anywhere;/);
  });
});

describe('Effects\' strength sliders', () => {
  it('when switched off, fill the track only up to the thumb', () => {
    expect(read('extras', 'extrasStudio.css')).toContain('.effects-multiplier .gradient-slider.disabled .gradient-track::before { background: linear-gradient(90deg, transparent calc(10px + var(--at, 0) * (100% - 20px)), var(--surface-secondary) 0), var(--track); }');
  });
});

describe('Extras\' colour stage', () => {
  it('takes its height from the window less what stands above it and the bar at the foot', () => {
    expect(read('extras', 'extras.css')).toContain('--colors-view: clamp(440px, calc(100dvh - 470px - var(--studio-foot-h, 0px)), 1100px);');
  });
});

describe('The select screen sketch\'s marks', () => {
  it('keep every disc (radius 10, ringed) a few pixels inside the drawing\'s 320 x 180 frame', async () => {
    const { SCREEN_PARTS } = await import('../selectscreen/ScreenMap');
    for (const part of SCREEN_PARTS) {
      const [x, y] = part.at;
      expect(x - 11).toBeGreaterThanOrEqual(3);
      expect(y - 11).toBeGreaterThanOrEqual(3);
      expect(x + 11).toBeLessThanOrEqual(317);
      expect(y + 11).toBeLessThanOrEqual(177);
    }
  });
});

describe('The Animations list', () => {
  it('gives the room above the foot bar to its rows, which keep a height worth scrolling; the list itself is never cut', () => {
    const css = read('motion', 'motion.css');
    expect(css).toMatch(/\.clip-list\.clip-list\[data-room\] > \.clip-group > \.clip-rows \{ max-height: max\(220px, calc\(var\(--room-to-bar\) \/ var\(--clip-groups, 1\)\)\); \}/);
    // A list with a height of its own squeezed its rows under the notes below them.
    expect(css).not.toMatch(/\.clip-list\[data-room\] \{/);
  });
  it('counts what stands around the rows by the rows of its groups only', () => {
    const list = document.createElement('section');
    list.innerHTML = '<header></header><div class="clip-group"><h4></h4><ul class="clip-rows"></ul></div><div class="clip-group"><ul class="clip-rows"></ul></div><details><ul class="clip-rows"></ul></details>';
    const tall = (element: Element, height: number) => { element.getBoundingClientRect = () => ({ height }) as DOMRect; };
    tall(list, 900);
    const [first, second, folded] = list.querySelectorAll('.clip-rows');
    tall(first, 300); tall(second, 120); tall(folded, 180);
    expect(aroundRows(list)).toBe(480);
  });
  it('keeps a chosen row in its own color under the pointer, and the focus ring inside the row', () => {
    const css = read('motion', 'motion.css');
    expect(css).toMatch(/button\.clip-row\.selected, \.studio-workspace button\.clip-row\.selected:hover:not\(:disabled\) \{ background: var\(--accent-soft\)/);
    expect(css).toContain('.studio-workspace button.clip-row:focus-visible { outline-offset: -2px; }');
  });
});

describe('The box that asks before a reset', () => {
  it('opens towards the page from a button that stands at the end of its row, wrapped or not', () => {
    const css = read('extras', 'extras.css');
    expect(css).toMatch(/\.color-reset-all \{[^}]*position: relative;[^}]*margin-left: auto;/);
    expect(css).toMatch(/\.color-confirm \{[^}]*position: absolute; right: 0;/);
  });
});
