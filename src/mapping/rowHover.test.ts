/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

// On Mesh mapping a table row is laid out as one block (a grid), and the row itself carries the
// hover colour. The studio's table rule colours each cell of a hovered row; left in force, the
// cells show as bands of another colour across the hovered row.
const mapping = readFileSync('src/mapping/mapping.css', 'utf8');
const workspace = readFileSync('src/workspace.css', 'utf8');
const rule = (css: string, selector: string) => css.split('\n').find(line => line.startsWith(`${selector} {`)) ?? '';

describe('A hovered row on Mesh mapping', () => {
  it('has one colour: the row\'s, with no colour of the cells over it', () => {
    // The rule this page has to override.
    expect(rule(workspace, '.studio-workspace tr:hover td')).toContain('background:');
    expect(rule(mapping, '.mapping-side .mapping-table tbody tr:hover')).toContain('background: var(--hover);');
    expect(rule(mapping, '.mapping-side .mapping-table tbody tr:hover td')).toContain('background: none;');
  });
});
