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

describe("Select screen's ability tiles", () => {
  it('keep their words inside the tile, on as many lines as they need', () => {
    const styles = css('selectscreen/selectScreen.css');
    expect(rule(styles, '.ss-ab-text')).toMatch(/max-width: 100%; white-space: normal/);
    for (const words of ['.ss-ab-name', '.ss-ab-state']) expect(rule(styles, words)).toMatch(/overflow-wrap: anywhere/);
  });
});

describe("The sidebar", () => {
  const styles = css('styles.css');
  it('keeps the Notifications a few rows tall and lets the navigation give way instead', () => {
    expect(px(rule(styles, '.sidebar-notifications'), 'min-height')).toBeGreaterThanOrEqual(140);
    const nav = rule(styles, '.sidebar > nav');
    expect(nav).toMatch(/flex:\s*0 1 auto/);
    expect(nav).toMatch(/overflow-y:\s*auto/);
    expect(rule(styles, '.sidebar')).toMatch(/overflow-x:\s*hidden/);
    // The nav box reaches the sidebar's edges, so a label running a little past its button is not cut by the nav.
    expect(nav).toMatch(/padding:\s*0 8px/);
    expect(nav).toMatch(/margin:\s*0 -8px/);
    expect(rule(styles, '.sidebar')).toMatch(/padding:\s*24px 8px 16px/);
  });
  it('fits the longest label, Appearance & weapons, inside its button at the 200 px sidebar', () => {
    const sidebar = rule(styles, '.sidebar'), item = rule(styles, '.nav-item');
    const button = px(sidebar, 'width') - 2 * Number(sidebar.match(/padding:\s*\d+px (\d+)px/)![1]);
    const [, padding] = item.match(/padding:\s*\d+px (\d+)px/)!.map(Number);
    const font = Number(item.match(/font-size:\s*([\d.]+)px/)![1]);
    // The label measures about 142 px in 13.5 px Segoe UI; a step's number is 22 px, then the gap. 2 px more for the
    // open page's heavier letters.
    const text = 142.1 * font / 13.5;
    expect(padding + 22 + px(item, 'gap') + text + 2).toBeLessThanOrEqual(button);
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

describe('The color square', () => {
  it('is drawn wherever the picker is, not only inside the Colors page', () => {
    // The Select screen loads extras.css but not colors.css, and its picker has no .colors-studio around it.
    const extras = css('extras/extras.css');
    expect(px(rule(extras, '.color-square'), 'height')).toBeGreaterThan(0);
    expect(rule(extras, '.color-square-handle')).toMatch(/position:\s*absolute/);
    expect(rule(extras, '.color-picker.with-square .hue-only .gradient-label')).toMatch(/display:\s*none/);
    expect(rule(extras, '.color-picker-exact > summary')).toMatch(/cursor:\s*pointer/);
    expect(css('extras/colors.css')).not.toMatch(/\.color-square|\.color-picker-exact|with-square/);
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
  it('align the line why Reset all is greyed with the rest of the details panel', () => {
    const why = rule(css('build/installedMods.css'), '.installed-reset-why');
    expect(why).toMatch(/text-align:\s*start/);
    expect(why).not.toMatch(/auto/);
  });
});

describe('Mesh mapping view bar', () => {
  const mapping = css('mapping/mapping.css');
  it('keeps its buttons and the Light backdrop mark on one row whatever the hero is called', () => {
    // The group never wraps, by a rule more specific than the bar's own (studio.css), whichever stylesheet loads last.
    const group = rule(mapping, '.mapping-view .studio-view-bar > .studio-view-bar-end');
    expect(group).toMatch(/flex-wrap:\s*nowrap/);
    expect(group).toMatch(/min-width:\s*0/);
    expect(group).toMatch(/max-width:\s*100%/);
    // The tick, Reset view and the mark keep their size and their words on one line.
    const fixed = rule(mapping, '.mapping-view .studio-view-bar-end > *');
    expect(fixed).toMatch(/flex:\s*none/);
    expect(fixed).toMatch(/white-space:\s*nowrap/);
    expect(rule(mapping, '.mapping-view .studio-view-bar-end .studio-view-check')).toMatch(/margin:\s*0;/);
    // Only the button naming the hero gives way: a long name ends in "…", the whole text is its tooltip.
    const hero = rule(mapping, '.studio-workspace .mapping-view .studio-view-bar-end button.mapping-hero-parts');
    expect(hero).toMatch(/flex:\s*0 1 auto/);
    expect(hero).toMatch(/min-width:\s*0/);
    expect(hero).toMatch(/overflow:\s*hidden/);
    expect(hero).toMatch(/text-overflow:\s*ellipsis/);
    expect(readFileSync(join(process.cwd(), 'src/mapping/MappingPage.tsx'), 'utf8')).toMatch(/className="mapping-hero-parts" title=\{t\('Show \{hero\}’s own parts', \{hero\}\)\}/);
  });
  it('leaves the hero’s button room beside the tick, Reset view and the mark at 1280 × 820, in English and in Chinese', () => {
    const gap = px(rule(mapping, '.mapping-view .studio-view-bar > .studio-view-bar-end'), 'gap');
    const font = px(rule(mapping, '.mapping-view .studio-view-bar-end .studio-view-check'), 'font-size');
    const pad = px(rule(mapping, '.studio-workspace .mapping-view .studio-view-bar-end button'), 'padding-inline');
    expect(rule(mapping, '.mapping-grid')).toMatch(/grid-template-columns:\s*minmax\(0, 1fr\) minmax\(0, 1\.08fr\);\s*gap:\s*24px/);
    // The page at 1280 px: − the 200 px sidebar − 32 px page padding on each side − a scroll bar; the view takes 1 of
    // the grid's 2.08 parts after its 24 px gap; then the card's border and the bar's 10 px padding on each side.
    const bar = (1280 - 200 - 64 - 15 - 24) / 2.08 - 2 - 2 * 10;
    const zh = JSON.parse(readFileSync(join(process.cwd(), 'src/i18n/locales/zh-CN/mapping.json'), 'utf8')) as Record<string, string>;
    expect(zh['Show switched-off parts'] && zh['Reset view'] && zh['Show {hero}’s own parts']).toBeTruthy();
    // Wide estimates at 12 px: 0.54 em a Latin letter, 1 em a Chinese character; the tick box 16 px and its 6 px gap;
    // a button its padding and 1 px border on each side; the mark 11 px.
    for (const words of [(key: string) => key.length * font * 0.54, (key: string) => [...zh[key]].length * font]) {
      const tick = 16 + 6 + words('Show switched-off parts');
      const reset = 2 * pad + 2 + words('Reset view');
      const mark = 2 * pad + 2 + 11;
      // The hero's button keeps at least its padding, border and about five letters in sight.
      const least = 2 * pad + 2 + 5 * font * 0.54;
      expect(tick + reset + mark + least + 3 * gap).toBeLessThanOrEqual(bar);
    }
  });
});

describe('Settings → Storage', () => {
  it('breaks a project state only between words, never inside a Chinese word', () => {
    const state = rule(css('styles.css'), '.storage-table td.storage-state');
    expect(state).toMatch(/word-break:\s*keep-all/);
    expect(state).not.toMatch(/anywhere|break-all/);
  });
  it('keeps that rule for the state text itself in every language, over the studio rule that breaks a label anywhere', () => {
    // The studio lets a state label's text break anywhere; inside the Storage cell that would split 没有已知的项目文件.
    const studio = '.studio-workspace .state-label > span:last-child';
    expect(rule(css('workspace.css'), studio)).toMatch(/overflow-wrap:\s*anywhere/);
    expect(css('styles.css')).not.toMatch(/:lang\([^)]*\)\s*\.storage-table td\.storage-state/);
    const own = '.storage-table td.storage-state .state-label > span:last-child';
    const text = rule(css('styles.css'), own);
    expect(text).toMatch(/word-break:\s*keep-all/);
    expect(text).toMatch(/overflow-wrap:\s*break-word/);
    expect(text).not.toMatch(/anywhere|break-all/);
    // Classes and pseudo-classes, then elements: the cell's rule must outrank the studio's.
    const weight = (selector: string) => [(selector.match(/[.:][\w-]+/g) ?? []).length, (selector.match(/(^|[\s>])[a-z]+/g) ?? []).length];
    const [ownClasses] = weight(own), [studioClasses] = weight(studio);
    expect(ownClasses).toBeGreaterThan(studioClasses);
  });
  it('lets a saved file name break anywhere, so a long name never widens the table past its frame', () => {
    // The name is its own element inside the state text (StorageSection.tsx). It may break inside itself, so its
    // least width is one character; the space before it stays the first place to break, and it keeps the cell's
    // keep-all (inherited), so a Chinese name moves to its own line before it breaks.
    const name = rule(css('styles.css'), '.storage-table td.storage-state .storage-file');
    expect(name).toMatch(/overflow-wrap:\s*anywhere/);
    expect(name).not.toMatch(/word-break/);
    expect(name).not.toMatch(/white-space:\s*(nowrap|pre)/);
    expect(css('styles.css')).not.toMatch(/:lang\([^)]*\)[^{]*\.storage-file/);
    expect(readFileSync(join(process.cwd(), 'src/components/StorageSection.tsx'), 'utf8'))
      .toMatch(/text="Saved · \{file\}" values=\{\{file: <span className="storage-file">/);
  });
});

describe('Prepare model → a suggestion with its button', () => {
  const prep = css('preparation/preparation.css');
  it('keeps the text a readable width and puts the button under it when the two do not fit side by side', () => {
    const box = rule(prep, '.prep-check-suggestion');
    expect(box).toMatch(/display:\s*flex/);
    expect(box).toMatch(/flex-wrap:\s*wrap/);
    // The text takes the row and never shrinks below about 300 px beside the button (about 40 Latin letters or
    // 23 Chinese characters at 13 px); a narrower card gives it the whole row instead.
    const text = rule(prep, '.prep-check-suggestion p');
    const basis = Number(text.match(/flex:\s*1 1 (\d+)px/)?.[1]);
    expect(basis).toBeGreaterThanOrEqual(280);
    expect(text).toMatch(/min-width:\s*0/);
    // The button row may not hold its width against the text, and a long label wraps inside the card.
    const row = rule(prep, '.prep-check-suggestion > .row');
    expect(row).not.toMatch(/nowrap|flex-shrink:\s*0/);
    expect(row).toMatch(/max-width:\s*100%/);
    const button = rule(prep, '.prep-check-suggestion button');
    expect(button).toMatch(/white-space:\s*normal/);
    expect(button).toMatch(/max-width:\s*100%/);
  });
  it('is the text first and the button row second in every use', () => {
    const uses = ['preparation/panels/FitPanel.tsx', 'preparation/panels/CheckResults.tsx']
      .flatMap(file => readFileSync(join(process.cwd(), 'src', file), 'utf8').split('className="prep-check-suggestion"').slice(1));
    expect(uses.length).toBe(3);
    for (const use of uses) expect(use).toMatch(/^ role="note"><p>\{[\s\S]*?<\/p><div className="row">/);
  });
});

describe('The status line at the foot of the window', () => {
  const styles = css('styles.css');
  it('has one height while working and idle, so the page above does not move', () => {
    const line = rule(styles, '.statusbar');
    expect(px(line, 'height')).toBe(26);
    expect(px(line, 'min-height')).toBe(26);
    // No other rule for the line itself sets a height, padding above or below, or wider border.
    for (const [, selector, declarations] of styles.matchAll(/([^{}]*)\{([^{}]*)\}/g)) {
      if (!selector.split(',').some(part => /\.statusbar(-working|-idle)?$/.test(part.trim())) || declarations === line) continue;
      expect(declarations, selector.trim()).not.toMatch(/(^|[;\s])((min-|max-)?height|padding(-top|-bottom|-block)?|border(-top|-bottom)?(-width)?|flex(-basis|-wrap)?)\s*:/);
    }
  });
  it('holds Cancel and what it shows on one row', () => {
    const line = px(rule(styles, '.statusbar'), 'height'), button = rule(styles, '.statusbar button');
    expect(px(button, 'min-height')).toBeLessThan(line);
    expect(px(button, 'height')).toBeLessThan(line);
    expect(rule(styles, '.statusbar > .row')).toMatch(/flex-wrap:\s*nowrap/);
  });
});
