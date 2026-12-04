// Layout rules the page relies on at low and narrow windows. jsdom draws nothing, so these read the stylesheets.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const css = (file: string) => readFileSync(join(process.cwd(), 'src', file), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
/** The declarations of the first rule whose selector is exactly `selector`. */
function rule(text: string, selector: string): string {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const found = text.match(new RegExp(`(^|[}\\s])${escaped}\\s*\\{([^}]*)\\}`));
  expect(found, selector).not.toBeNull();
  return found![2];
}
const px = (declarations: string, property: string) => Number(declarations.match(new RegExp(`(^|;|\\s)${property}:\\s*(\\d+)px`))?.[2]);

describe("The sidebar", () => {
  const styles = css('styles.css');
  it('keeps the Notifications a few rows tall and lets the navigation give way instead', () => {
    expect(px(rule(styles, '.sidebar-notifications'), 'min-height')).toBeGreaterThanOrEqual(140);
    const nav = rule(styles, '.sidebar > nav');
    expect(nav).toMatch(/flex:\s*0 1 auto/);
    expect(nav).toMatch(/overflow-y:\s*auto/);
    expect(rule(styles, '.sidebar')).toMatch(/overflow-x:\s*hidden/);
    // The nav box reaches the sidebar's edges, so a label running a little past its button is not cut by the nav.
    expect(nav).toMatch(/padding:\s*0 12px/);
    expect(nav).toMatch(/margin:\s*0 -12px/);
    expect(rule(styles, '.sidebar')).toMatch(/padding:\s*24px 12px 16px/);
  });
  it('keeps every navigation label on one line, except in a window low enough for the navigation to scroll', () => {
    expect(rule(styles, '.nav-item')).not.toMatch(/white-space/);
    expect(styles).toMatch(/@media \(max-height: 760px\) \{ \.sidebar > nav \.nav-item \{ white-space: normal;/);
  });
  it('holds the hidden text of a notification inside the list, so the page itself never scrolls', () => {
    expect(rule(styles, '.notice-list')).toMatch(/position:\s*relative/);
  });
  it('keeps hidden text at the corner of its box, so it cannot reach below the window from a scrolled page', () => {
    const hidden = rule(styles, '.sr-only');
    expect(hidden).toMatch(/position:\s*absolute/);
    expect(hidden).toMatch(/top:\s*0/);
    expect(hidden).toMatch(/left:\s*0/);
  });
  it('never squeezes the navigation in a window taller than the dense layout, so no scroll bar of its own cuts a label there', () => {
    expect(styles).toMatch(/@media \(min-height: 890px\) \{ \.sidebar > nav \{ flex-shrink: 0; overflow: visible; \} \.sidebar-notifications \{ min-height: 88px; \} \}/);
    expect(styles).toMatch(/@media \(max-height: 889px\) \{\s*\.sidebar \{ padding-top: 16px;/);
  });
  it('uses each spacing only where the longest navigation fits it, so the sidebar itself never scrolls there', () => {
    // Expert with Getting started needs 966 px at the roomiest spacing and 878 px at the middle one.
    const limit = (first: string) => Number(styles.match(new RegExp(`@media \\(max-height: (\\d+)px\\) \\{\\s*${first}`))?.[1]);
    expect(limit('\\.brand \\{ padding-bottom: 18px;')).toBeGreaterThanOrEqual(966 + 8);
    expect(limit('\\.sidebar \\{ padding-top: 16px;')).toBeGreaterThanOrEqual(878 + 8);
  });
  it('gives a notification title two lines before it is cut', () => {
    const title = rule(styles, '.notice-title');
    expect(title).toMatch(/white-space:\s*normal/);
    expect(title).toMatch(/line-clamp:\s*2/);
  });
});

describe('Moving parts', () => {
  const workspace = css('workspace.css');
  it('puts the two choices below the name in a narrow card, and keeps the left-out count together', () => {
    expect(rule(workspace, '.moving-parts')).toMatch(/container:\s*moving-parts \/ inline-size/);
    expect(workspace).toMatch(/@container moving-parts \(max-width: 560px\)\s*\{[^@]*\.moving-parts-row > \.moving-parts-name\s*\{\s*grid-column:\s*1 \/ -1/);
    expect(rule(workspace, '.moving-parts-bones-count')).toMatch(/white-space:\s*nowrap/);
    expect(rule(workspace, '.moving-parts-row')).toMatch(/position:\s*relative/);
  });
});

describe('Cards, lists and names at 1280 px', () => {
  it('holds the Name picture way cards and the Place cells against the page button rules', () => {
    const select = css('selectscreen/selectScreen.css');
    const way = rule(select, '.studio-workspace button.ss-name-way');
    expect(way).toMatch(/display:\s*grid/);
    expect(way).toMatch(/white-space:\s*normal/);
    expect(way).toMatch(/min-height:\s*0/);
    const cell = rule(select, '.studio-workspace .ss-name-place-grid button');
    expect(cell).toMatch(/display:\s*grid/);
    expect(cell).toMatch(/min-height:\s*0/);
    expect(cell).toMatch(/padding:\s*0/);
  });
  it('keeps the end of a file name and a picture size whole', () => {
    expect(rule(css('styles.css'), '.file-name-end')).toMatch(/white-space:\s*nowrap/);
    expect(rule(css('build/modSize.css'), '.mod-size-largest td.px')).toMatch(/white-space:\s*nowrap/);
  });
  it('moves the effect pills under the name in a narrow list, and lets a clip file name wrap', () => {
    expect(css('extras/effects.css')).toMatch(/@container color-list \(max-width: 360px\)\s*\{\s*\.color-row\.effects-row \{ display: grid;[^@]*\.effects-row \.color-pill\s*\{\s*justify-self:\s*start/);
    expect(rule(css('motion/motion.css'), '.clip-row-meta')).toMatch(/flex-wrap:\s*wrap/);
    expect(rule(css('motion/motion.css'), '.clip-row-label')).toMatch(/white-space:\s*normal/);
  });
  it('puts the gun selects under their labels in a narrow settings column, and tightens the setup step bar', () => {
    const parts = css('preparation/prepParts.css');
    expect(parts).toMatch(/(^|\n)\.prep-gun-settings \{ container: prep-gun-settings \/ inline-size; \}/);
    expect(parts).toMatch(/@container prep-gun-settings \(max-width: 600px\)\s*\{\s*\.prep-gun-selects \.field\s*\{\s*grid-template-columns:\s*minmax\(0, 1fr\)/);
    expect(css('styles.css')).toMatch(/@container setup-steps \(max-width: 1100px\)/);
  });
});

describe('The colour picker', () => {
  it('lays each Hue, Saturation and Brightness slider over its gradient wherever the picker is shown', () => {
    // Not scoped to one page: the Select screen's hero tag colours use the same picker.
    const track = rule(css('extras/extras.css'), '.gradient-slider .gradient-track input[type="range"]');
    expect(track).toMatch(/position:\s*absolute/);
    expect(track).toMatch(/inset:\s*0/);
    expect(track).toMatch(/appearance:\s*none/);
  });
});

describe('Hero tags rows', () => {
  const select = css('selectscreen/selectScreen.css');
  it('keep the field wide enough for the widest game tag and send the badge under the field, never the field narrower', () => {
    // The widest game tag, about 7.3 em of 14 px italic, plus the field's 74 px of padding and some room.
    expect(rule(select, '.ss-tag-row')).toMatch(/grid-template-columns:\s*56px minmax\(0, 1fr\);/);
    const controls = rule(select, '.ss-tag-controls');
    expect(controls).toMatch(/display:\s*flex/);
    expect(controls).toMatch(/flex-wrap:\s*wrap/);
    const field = rule(select, '.ss-tag-input');
    expect(px(field, 'min-width')).toBeGreaterThanOrEqual(190);
    expect(field).toMatch(/flex:\s*1 1 \d+px/);
    expect(rule(select, '.ss-tag-reset')).toMatch(/flex:\s*none/);
    expect(rule(css('components/reachBadge.css'), '.reach-badge')).toMatch(/flex:\s*none/);
  });
  it('keep a colour row\'s hex inside its button, the badge wrapping under it', () => {
    expect(rule(select, '.ss-color-row')).toMatch(/grid-template-columns:\s*112px minmax\(0, 1fr\);/);
    const controls = rule(select, '.ss-color-controls');
    expect(controls).toMatch(/display:\s*flex/);
    expect(controls).toMatch(/flex-wrap:\s*wrap/);
    const swatch = rule(select, '.ss-color-swatch');
    expect(swatch).not.toMatch(/min-width:\s*0/);
    expect(swatch).toMatch(/flex:\s*1 0 auto/);
    expect(select).toMatch(/@media \(max-width: 1320px\) \{ \.ss-color-row \{ grid-template-columns: 92px minmax\(0, 1fr\);/);
  });
});

describe('The reload door card', () => {
  const objects = css('extras/objects.css');
  it('draws the chosen option of a one-of-several choice like a pressed one', () => {
    expect(objects).toMatch(/\.objects-studio \.objects-seg > button\[aria-pressed=true\],\s*\.objects-studio \.objects-seg > button\[aria-checked=true\]\s*\{[^}]*background:\s*var\(--accent-soft\)/);
    expect(objects).toMatch(/\.objects-studio \.objects-seg > button:hover:not\(:disabled\):not\(\[aria-pressed=true\]\):not\(\[aria-checked=true\]\)/);
  });
  it('stacks its options inside a narrow column', () => {
    expect(rule(objects, '.objects-door')).toMatch(/container:\s*objects-door \/ inline-size/);
    expect(rule(objects, '.objects-door .objects-seg')).toMatch(/max-width:\s*100%/);
    expect(objects).toMatch(/@container objects-door \(max-width: \d+px\)\s*\{\s*\.objects-door \.objects-seg \{ display: flex; flex-direction: column;/);
  });
});

describe('The Colors list', () => {
  it('gives the second line of a material row room for the Also used badge', () => {
    const extras = css('extras/extras.css');
    const line = rule(extras, '.color-row-line');
    expect(line).toMatch(/display:\s*flex/);
    expect(line).toMatch(/flex-wrap:\s*wrap/);
    expect(rule(extras, '.color-row-line small')).toMatch(/min-width:\s*0/);
  });
});

describe('Installed mods filters', () => {
  it('give the hero chips a row of their own below the search and the switch', () => {
    const chips = rule(css('build/installedMods.css'), '.installed-chips');
    expect(chips).toMatch(/flex:\s*1 1 100%/);
    expect(chips).toMatch(/order:\s*3/);
  });
});

describe('Extras → Map textures and the Extras tabs at 1280 px', () => {
  const maps = css('extras/mapTextures.css');
  it('lays an entry out as drawn: a fixed picture column, the words left-aligned beside it, size and buttons in their own column', () => {
    expect(rule(maps, '.map-row')).toMatch(/grid-template-columns:\s*\d+px minmax\(0, 1fr\) auto;/);
    // The row's button holds the words: stronger than the page's button rules, and wrapping.
    const pick = rule(maps, '.map-row .map-row-pick');
    expect(pick).toMatch(/white-space:\s*normal/);
    expect(pick).toMatch(/text-align:\s*left/);
    expect(pick).toMatch(/justify-content:\s*start/);
    expect(pick).toMatch(/min-height:\s*0/);
    expect(pick).toMatch(/font-weight:\s*400/);
    expect(rule(maps, '.map-row .map-thumbs')).toMatch(/width:\s*\d+px/);
    // The note: a quiet box of its own under the place line, wrapping inside the row.
    const note = rule(maps, '.map-entry-note');
    expect(note).toMatch(/overflow-wrap:\s*anywhere/);
    expect(note).toMatch(/border:/);
    expect(note).toMatch(/grid-column:\s*2/);
    expect(rule(maps, '.map-row-side')).toMatch(/grid-column:\s*3/);
  });
  it('keeps both previews of the chosen entry inside their two equal boxes, the picture scaled down, never the box widened', () => {
    expect(rule(maps, '.map-pair')).toMatch(/grid-template-columns:\s*minmax\(0, 1fr\) minmax\(0, 1fr\)/);
    expect(rule(maps, '.map-pair figure')).toMatch(/min-width:\s*0/);
    const frame = rule(maps, '.map-frame');
    expect(frame).toMatch(/min-width:\s*0/);
    expect(frame).toMatch(/overflow:\s*hidden/);
    const img = rule(maps, '.map-frame img');
    expect(img).toMatch(/max-width:\s*100%/);
    expect(img).toMatch(/max-height:\s*100%/);
    expect(img).toMatch(/object-fit:\s*contain/);
    // A picture's own size never sets the column: the image has no width of its own in the layout.
    expect(img).toMatch(/min-width:\s*0/);
  });
  it('holds the words of Fit, Fill and Stretch at 1280 px in both languages: the drawing above the words, no word broken inside', () => {
    expect(rule(maps, '.map-inspector')).toMatch(/container:\s*map-inspector \/ inline-size/);
    const stacked = maps.match(/@container map-inspector \(max-width: (\d+)px\) \{\s*\.map-fits label \{([^}]*)\}/);
    expect(stacked).not.toBeNull();
    expect(stacked![2]).toMatch(/flex-direction:\s*column/);
    const single = maps.match(/@container map-inspector \(max-width: (\d+)px\) \{\s*\.map-fits \{([^}]*)\}/);
    expect(single).not.toBeNull();
    expect(single![2]).toMatch(/grid-template-columns:\s*minmax\(0, 1fr\);/);
    // No word breaks inside itself (English); Chinese wraps between characters by itself.
    for (const selector of ['.map-fits b', '.map-fits small']) {
      const words = rule(maps, selector);
      expect(words, selector).not.toMatch(/overflow-wrap:\s*anywhere|word-break:\s*break-all/);
    }
    // At 1280 x 820 the inspector is about 395 px wide (the page's 1001 px of room, minus the 14 px gap, times 1 / 2.5):
    // it must be in the stacked range, and the stacked card's text width must hold the longest word.
    const inspector = Math.round((1001 - 14) / 2.5);
    expect(inspector).toBeLessThanOrEqual(Number(stacked![1]));
    expect(inspector).toBeGreaterThan(Number(single![1]));
    const fits = inspector - 2 * 12 - 2 * 9 - 2;               // inspector and box padding, borders
    const card = (fits - 2 * 6) / 3 - 2 * 7 - 2;                // three cards, their gaps, padding and border
    const words = ['All of it shows; black bars above and below', 'Fills the frame; the top and bottom are cut off', 'Fills the frame; squeezed to its shape', '(default)', 'Stretch'];
    const longest = Math.max(...words.flatMap(w => w.split(/\s+/)).map(w => w.length));
    expect(longest * 0.6 * 12.5).toBeLessThan(card);
    const single1280 = Number(single![1]);
    expect(single1280).toBeGreaterThanOrEqual(260);
  });
  it('fits all seven tabs with their counts into the page at 1280 px, in English and in Chinese', () => {
    const extras = css('extras/extras.css');
    // From 781 px (the narrow rule's own sizes below that) to 1440 px, so it holds at 1280.
    const narrow = extras.match(/@media \(min-width: 781px\) and \(max-width: 1440px\) \{\s*\.extras-shell \.extras-tabs > button \{([^}]*)\}/);
    expect(narrow).not.toBeNull();
    const pad = px(narrow![1], 'padding-inline'), gap = px(narrow![1], 'gap'), font = px(narrow![1], 'font-size');
    expect(narrow![1]).toMatch(/min-width:\s*0/);
    // The page's width for the strip at 1280 px: 1280 − the 200 px sidebar − the 32 px page padding on each side − a scroll bar.
    const room = 1280 - 200 - 64 - 15;
    // A tab: padding, the 18 px icon, the label, the count (min 24 px, 6 px a digit + 10), the change dot; 5 px between tabs.
    const digits = [3, 4, 3, 3, 3, 2, 3];
    const tab = (label: number, d: number, dot: boolean) => 2 * pad + 18 + gap + label + gap + Math.max(24, 10 + 6 * d) + (dot ? gap + 4 : 0);
    const keys = ['Icons', 'Sounds', 'Effects', 'Colors', 'Items', 'Objects', 'Map textures'];
    const zh = JSON.parse(readFileSync(join(process.cwd(), 'src/i18n/locales/zh-CN/extras.json'), 'utf8')) as Record<string, string>;
    const width = (label: (key: string) => number) => keys.reduce((sum, key, i) => sum + tab(label(key), digits[i], i >= 4), 0) + 6 * 5;
    // Wide estimates: 0.54 em a Latin letter, 1 em a Chinese character.
    expect(width(key => key.length * font * 0.54)).toBeLessThanOrEqual(room);
    expect(width(key => [...zh[key]].length * font)).toBeLessThanOrEqual(room);
    expect(keys.every(key => zh[key])).toBe(true);
  });
});

describe('Installed mods rows', () => {
  it('wrap the buttons of a row inside their column, so three buttons never cover the state', () => {
    const styles = css('build/installedMods.css');
    const actions = rule(styles, '.installed-actions');
    expect(actions).toMatch(/flex-wrap:\s*wrap/);
    expect(actions).toMatch(/min-width:\s*0/);
    const button = rule(styles, '.installed-actions button');
    expect(button).toMatch(/max-width:\s*100%/);
    expect(button).toMatch(/white-space:\s*normal/);
  });
});
