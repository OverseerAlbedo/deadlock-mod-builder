// The stylesheets paint only with theme variables, so a light theme can turn every page light.
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { describe, expect, it } from 'vitest';
import { MODE_VARIABLES } from './themes';

const SRC = join(process.cwd(), 'src');
function stylesheets(dir = SRC): string[] {
  return readdirSync(dir).flatMap(name => {
    const path = join(dir, name);
    return statSync(path).isDirectory() ? stylesheets(path) : name.endsWith('.css') ? [path] : [];
  });
}
const name = (path: string) => relative(process.cwd(), path).replace(/\\/g, '/');
/** Rules drawn over a picture, a colour or the effect player's dark backdrop keep their colours on either side. */
const OVER_A_PICTURE = /\.effects-player|\.hero-color-blank|\.gradient-track|\.gradient-band|\.gradient-span/;
/** The text that paints: comments, the :root token definitions, other custom-property definitions
 * (named colours such as an item kind's) and the rules over a picture left out. */
const painted = (css: string) => css.replace(/\/\*[\s\S]*?\*\//g, '').replace(/:root\s*\{[^}]*\}/g, '')
  .replace(/([^{}]*)\{([^{}]*)\}/g, (rule, selector: string) => OVER_A_PICTURE.test(selector) ? '' : rule)
  .replace(/--[\w-]+\s*:[^;{}]*;?/g, '');

/** A tinted shade or a grey: its lightness follows the theme's side (exactly the written value on a dark theme). */
const SHADE = /hsl\((calc\(var\(--hue\)[^)]*\) [\d.]+%|var\(--hue\) [\d.]+%|0 0%) calc\(var\(--shade-flip\) \+ var\(--shade-sign\) \* [\d.]+%\)( \/ [\d.]+%?)?\)/g;
/** A fixed colour whose lightness follows the theme's side the same way. */
const FOLLOWS = /hsl\(from #[0-9a-fA-F]{3,8} h s calc\(var\(--shade-flip-n\) \+ var\(--shade-sign\) \* l\)\)/g;
/** Colours that stay as written in every theme: shadows, the unthemed success / warning / problem
 * tints and a var() fallback. */
const ALLOWED = [
  /rgba\(\s*0\s*,\s*0\s*,\s*0\s*,[^)]*\)/g, /rgb\(0 0 0 \/[^)]*\)/g, /hsl\(0 0% 0% \/[^)]*\)/g, /#000(000)?[0-9a-fA-F]{0,2}\b/g,
  /rgba?\(\s*var\(--(warn|problem)-rgb\)[^)]*\)/g, /var\(--[\w-]+,\s*rgba?\([^)]*\)\)/g,
  // A faint tint (at most 20 %) over whatever is under it reads the same on either side.
  /rgba\(\s*\d+\s*,\s*\d+\s*,\s*\d+\s*,\s*(0?\.[01]\d*|0?\.2)\s*\)/g,
  /rgba\(\s*var\(--(warn|problem)-rgb\)[^)]*\)/g,
  /rgba\(\s*(72\s*,\s*192\s*,\s*138|76\s*,\s*160\s*,\s*104|214\s*,\s*170\s*,\s*64|214\s*,\s*84\s*,\s*96|224\s*,\s*92\s*,\s*92|220\s*,\s*80\s*,\s*80)\s*,[^)]*\)/g,
  /var\(--[\w-]+,\s*#[0-9a-fA-F]{3,8}\)/g,
];

function handPainted(css: string): string[] {
  let text = painted(css).replace(SHADE, 'SHADE').replace(FOLLOWS, 'FOLLOWS');
  for (const pattern of ALLOWED) text = text.replace(pattern, 'ALLOWED');
  // Declarations only (a selector such as #app-about is not a colour).
  return (text.match(/:[^;{}]*[;}]/g) ?? []).flatMap(declaration => declaration.match(/#[0-9a-fA-F]{3,8}\b|rgba?\([^)]*\)|hsla?\([^)]*\)|color-scheme:\s*\w+/g) ?? []);
}

describe('The stylesheets', () => {
  it('paint with theme variables, not hand-picked colours', () => {
    const found: Record<string, string[]> = {};
    for (const path of stylesheets()) {
      const colours = handPainted(readFileSync(path, 'utf8'));
      if (colours.length) found[name(path)] = colours;
    }
    expect(found).toEqual({});
  });
  it('define every theme-side variable they read on the root, with the dark side as written', () => {
    const root = readFileSync(join(SRC, 'styles.css'), 'utf8').match(/:root\s*\{[^}]*\}/)![0];
    for (const [variable, value] of Object.entries(MODE_VARIABLES.dark)) {
      if (!variable.startsWith('--')) continue;
      expect(root, variable).toMatch(new RegExp(`${variable}:\\s*${value.replace(/[().*+]/g, '\\$&')}\\s*;`));
    }
    expect(MODE_VARIABLES.dark).toMatchObject({'--shade-flip': '0%', '--shade-flip-n': '0', '--shade-sign': '1'});
  });
  it('read only variables that are defined somewhere', () => {
    const defined = new Set<string>();
    const sources = (dir: string): string[] => readdirSync(dir).flatMap(entry => { const path = join(dir, entry); return statSync(path).isDirectory() ? sources(path) : /\.(css|tsx?)$/.test(entry) ? [path] : []; });
    for (const path of sources(SRC)) for (const match of readFileSync(path, 'utf8').matchAll(/(--[\w-]+)['"]?\s*[:,]/g)) defined.add(match[1]);
    for (const variable of Object.keys(MODE_VARIABLES.light)) defined.add(variable);
    const missing: string[] = [];
    for (const path of stylesheets()) for (const match of painted(readFileSync(path, 'utf8')).matchAll(/var\((--[\w-]+)(\s*,)?/g)) {
      if (!match[2] && !defined.has(match[1])) missing.push(`${name(path)}: ${match[1]}`);
    }
    expect([...new Set(missing)]).toEqual([]);
  });
});
