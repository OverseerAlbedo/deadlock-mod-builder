/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const css = (path: string) => readFileSync(path, 'utf8').replace(/\/\*[\s\S]*?\*\//g, '').replace(/\s+/g, ' ');

/** A name from a model file can be long and have no blank. jsdom has no layout, so the rules are read. */
describe('a long name without a blank stays inside its card', () => {
  const appearance = css('src/components/appearance.css'), studio = css('src/studio/studio.css'), colors = css('src/extras/colors.css');
  it('breaks in the heading of a card', () => {
    expect(studio).toMatch(/\.studio-card-head h3 \{[^}]*min-width: 0;[^}]*overflow-wrap: anywhere;/);
  });
  it('does not widen the columns of the material card', () => {
    expect(appearance).toMatch(/\.material-inspector-head > div \{[^}]*min-width: 0;/);
    for (const name of ['material-channel-fields', 'material-value']) expect(appearance, name).toMatch(new RegExp(`\\.${name} \\{[^}]*grid-template-columns: minmax\\(0, 1fr\\)`));
  });
  it('leaves the number boxes of a saved change inside a narrow card', () => {
    expect(appearance).toMatch(/\.override-grid \.number-field \{[^}]*grid-template-columns: minmax\(0, 1fr\) minmax\(76px, 116px\)/);
  });
  it('is cut with dots in the line above the color view, with its full text on hover', () => {
    expect(colors).toMatch(/\.color-view-chip \{ display: inline-block;[^}]*text-overflow: ellipsis;/);
    expect(readFileSync('src/extras/HeroColors.tsx', 'utf8')).toMatch(/color-view-chip[^\n]*title=\{chip\}/);
  });
});
