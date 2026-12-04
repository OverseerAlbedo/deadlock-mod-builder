// A disabled select looks disabled, as a disabled button does (jsdom draws nothing, so this reads the stylesheet).
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const styles = readFileSync(join(process.cwd(), 'src', 'styles.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
const declarations = (selector: string) => styles.match(new RegExp(`(^|[}\\s])${selector.replace(/[.*+?^${}()|[\]\\:]/g, '\\$&')}\\s*\\{([^}]*)\\}`))?.[2] ?? '';
const opacity = (text: string) => Number(text.match(/opacity:\s*([\d.]+)/)?.[1]);

describe('a disabled select (the eye-bone pickers of a far fit, and every other)', () => {
  it('is drawn as faint as a disabled button, not the browser’s 70 %', () => {
    const select = declarations('select:disabled');
    expect(opacity(select)).toBeLessThanOrEqual(0.5);
    expect(opacity(select)).toBe(opacity(declarations('button:disabled')));
    expect(select).toMatch(/cursor:\s*default/);
  });
});
