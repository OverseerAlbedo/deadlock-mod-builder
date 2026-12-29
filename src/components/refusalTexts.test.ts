import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { shownErrorTitle } from './errorTitles';
import { REFUSAL_REASONS, REFUSAL_TEXTS } from './refusalTexts';

const FOLDER = join(process.cwd(), 'src-tauri/crates/deadlock-preparation/resources/blender');
const scripts = new Map(readdirSync(FOLDER).filter(file => file.endsWith('.py')).map(file => [file.slice(0, -3), readFileSync(join(FOLDER, file), 'utf8').replace(/\r/g, '')]));
/** The Python expression from `from` to the bracket that closes it, and its strings joined: a name of a constant is replaced by its text,
 * any other piece by a word of its own. `oneLine`: a constant without brackets ends with its line. */
function said(module: string, from: number, oneLine = false): string {
  const text = scripts.get(module)!;
  let out = '', piece = '', depth = 0, at = from;
  const other = () => { const name = piece.replace(/[()\s+]/g, ''); if (name) out += constant(module, piece.trim()) ?? 'NAME'; piece = ''; };
  for (; at < text.length; at++) {
    const quote = text[at];
    if (oneLine && quote === '\n') break;
    if (depth === 0 && (quote === "'" || quote === '"')) {
      other();
      for (at++; text[at] !== quote; at++) out += text[at] === '\\' ? text[++at] : text[at];
    } else if (quote === '(' || quote === '[') { depth++; piece += quote; }
    else if (quote === ')' || quote === ']') { if (depth-- === 0) break; piece += quote; }
    else if (quote === '+' && depth === 0) other();
    else piece += quote;
  }
  other();
  return out;
}
function constant(module: string, name: string): string | undefined {
  // The words of the blink stand in for those a caller hands to `made_lids.capture`.
  const [of, own] = name.includes('.') ? name.split('.') : [module, name.toUpperCase()];
  if (!/^[A-Z_]+$/.test(own) || (name !== name.toUpperCase() && !name.includes('.') && !['cannot', 'way_out'].includes(name))) return undefined;
  for (const [file, text] of [[of, scripts.get(of) ?? ''] as const, ...scripts]) {
    const found = new RegExp(`^${own}\\s*=\\s*(\\(?)`, 'm').exec(text);
    if (found) return said(file, found.index + found[0].length, !found[1]);
  }
  return undefined;
}
const refused = [...scripts].flatMap(([module, text]) => [...text.matchAll(/raise Refused\(/g)].map(found => ({ module, line: said(module, found.index + found[0].length) })));

afterEach(async () => { await setLanguage('en'); });

describe("what Blender's scripts refuse", () => {
  it('has Chinese for every sentence, with its names as they come', async () => {
    expect(refused.length).toBeGreaterThan(80);
    for (const { line } of refused) expect(shownErrorTitle(line)).toBe(line);
    await setLanguage('zh-CN');
    for (const { module, line } of refused) {
      const shown = shownErrorTitle(line);
      expect(shown, `${module}: ${line}`).toMatch(/[\u4e00-\u9fff]/);
      expect(shown, line).not.toMatch(/On Prepare model|Fit & review|shape key|[a-z]{4,} [a-z]{3,} [a-z]{2,}/);
      expect(shown.split('NAME').length, line).toBe(line.split('NAME').length);
    }
  });

  it('holds no sentence that the scripts no longer say', () => {
    const fits = (template: string) => new RegExp(`^${template.replace(/[.*+?^$()|[\]\\/-]/g, '\\$&').replace(/\{\w+\}/g, '[\\s\\S]*')}$`);
    for (const text of REFUSAL_TEXTS) expect(refused.some(({ line }) => fits(text).test(line)), text).toBe(true);
    for (const text of REFUSAL_REASONS) expect(refused.some(({ line }) => line.includes(text)), text).toBe(true);
  });

  it('is the only kind of error the worker marks for the user', () => {
    expect(scripts.get('worker')).toContain("'refused':isinstance(ex,Refused)");
    for (const [module, text] of scripts) if (text.includes('raise Refused(')) expect(text, module).toContain('\nfrom refusals import Refused\n');
  });
});
