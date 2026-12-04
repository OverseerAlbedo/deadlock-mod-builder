// Boxes that hold text straight on the workspace. With a theme backdrop the workspace is see-through
// (themeBackdrop.css), so a box that paints no surface of its own shows the pattern through its text.
// jsdom draws nothing, so these read the stylesheets.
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
/** The background a rule paints: a theme token, never a fixed colour. */
const surface = (declarations: string) => declarations.match(/(?:^|;|\s)background:\s*(var\(--[a-z-]+\))/)?.[1];

describe('Boxes on the workspace paint a surface of their own', () => {
  it('paints the parts table on Mesh mapping as one card: rows and header on the same surface', () => {
    const mapping = css('mapping/mapping.css');
    expect(surface(rule(mapping, '.mapping-side .table-scroll'))).toBe('var(--surface-secondary)');
    // The header cells take the card's surface instead of a bar of their own.
    expect(rule(mapping, '.mapping-side .mapping-table th')).toMatch(/background:\s*none/);
    // The last row follows the card's rounded corners, so its hover and mark are not drawn past them.
    expect(rule(mapping, '.mapping-side .mapping-table tbody tr:last-child')).toMatch(/border-radius:\s*0 0 8px 8px/);
  });
  it('paints the Mesh mapping line on Build & install like the cards beside it', () => {
    expect(surface(rule(css('styles.css'), '.mapping-link'))).toBe('var(--surface-secondary)');
  });
  it('paints the line about kinds not in this version on Map textures like the rows above it', () => {
    expect(surface(rule(css('extras/mapTextures.css'), '.map-more'))).toBe('var(--surface)');
  });
  it('paints the line that points from Icons to Select screen like the library card under it', () => {
    expect(surface(rule(css('extras/extras.css'), '.extras-moved'))).toBe('var(--surface-secondary)');
  });
  it('sets the greyed content of a notice not yet accepted on a painted surface, greyed as before', () => {
    const reach = css('components/reachNotice.css');
    expect(surface(rule(reach, '.app-shell.backdrop-on .reach-gate'))).toBe('var(--surface-secondary)');
    expect(rule(reach, '.reach-gate-content')).toMatch(/opacity:\s*\.28;\s*filter:\s*grayscale\(1\)/);
  });
  it('paints the list of changes since the last build on Build & install like the output card under it', () => {
    expect(surface(rule(css('styles.css'), '.build-changes'))).toBe('var(--studio-card)');
  });
});

describe('Boxes on the workspace with only a faint status tint keep the tint over a painted surface', () => {
  const backdrop = css('theme/themeBackdrop.css');
  // Each box: its rule over a backdrop, and the tint it keeps from its own stylesheet.
  const tinted: [string, string, string, string][] = [
    ['the failure line at the top of a page', '.error-line', 'styles.css', 'rgba(var(--problem-rgb), .1)'],
    ['the items or map textures file notice on Extras', '.items-file-panel > .tags-notice', 'build/installedMods.css', 'rgba(var(--warn-rgb), .07)'],
    ['the line about an earlier build on Extras → Items', '.items-older-build', 'extras/items.css', 'rgba(var(--warn-rgb), 0.08)'],
    ['the large map textures line on Extras → Map textures', '.map-large', 'extras/mapTextures.css', 'rgba(var(--warn-rgb), .08)'],
  ];
  it.each(tinted)('%s', (_, selector, file, tint) => {
    const own = selector.split(' > ').pop()!;
    expect(rule(css(file), own)).toContain(`background: ${tint}`);
    const over = rule(backdrop, `.app-shell.backdrop-on ${selector}`);
    expect(over).toContain(`background: linear-gradient(${tint}, ${tint}), var(--surface-secondary)`);
  });
});
