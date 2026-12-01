/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

// A visually hidden label (.sr-only) is placed absolutely: without a positioned parent it is placed
// against the page and makes the page itself taller than the window (the top bar then scrolls away).
const css = readFileSync('src/preparation/prepStudio.css', 'utf8');
const rule = (selector: string) => css.split('\n').find(line => line.startsWith(`${selector} {`)) ?? '';

describe('Visually hidden labels on Prepare model', () => {
  it('stay inside the element that holds them', () => {
    for (const selector of ['.prep-match-group', '.prep-match-search', '.prep-group-row label'])
      expect(rule(selector), selector).toContain('position: relative;');
  });
});
