// The note on a hero of unusual proportions wraps as one sentence (jsdom draws nothing, so this reads the stylesheet).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const styles = readFileSync(join(process.cwd(), 'src', 'styles.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
const declarations = (selector: string) => styles.match(new RegExp(`(^|[}\\s])${selector.replace(/[.*+?^${}()|[\]\\:]/g, '\\$&')}\\s*\\{([^}]*)\\}`))?.[2] ?? '';

describe('the note on a hero of unusual proportions', () => {
  it('is text, not a row of flex items, so no line starts with a comma', () => {
    expect(declarations('.field-check')).toMatch(/display:\s*flex/);
    expect(declarations('.hero-proportions')).toMatch(/display:\s*block/);
  });

  it('keeps a choice name whole where it fits', () => {
    expect(declarations('.hero-proportions strong')).toMatch(/white-space:\s*nowrap/);
  });
});
