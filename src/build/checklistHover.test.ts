/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

// Build & install's check list: the item of a row is a header cell (th), the other cells are td.
// The studio's table rule colours the td of a hovered row; the item cell takes the same colour.
const workspace = readFileSync('src/workspace.css', 'utf8');
const background = (selector: string) => workspace.split('\n').find(line => line.startsWith(`${selector} {`))?.match(/background: ([^;]+);/)?.[1];

describe('A hovered row of the check list', () => {
  it('tints whole: the item cell takes the colour of the other cells', () => {
    const cells = background('.studio-workspace tr:hover td');
    expect(cells).toBeTruthy();
    expect(background('.studio-workspace .validation-table tbody tr:hover th')).toBe(cells);
  });
});
