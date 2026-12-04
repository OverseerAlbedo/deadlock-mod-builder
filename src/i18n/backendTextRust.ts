/** For tests only: checks that the templates of `backendTexts` still match the English the Rust code writes. */
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const ROOT = join(__dirname, '..', '..');
const MIN_PART = 6;

/** The Rust source as its string literals read: line continuations joined, `\u{2192}`, `\"`, `\\`, `{{` and `}}`
 * unescaped. */
function rustText(path: string): string {
  return readFileSync(resolve(ROOT, path), 'utf8')
    .replace(/\\\r?\n[ \t]*/g, '')
    .replace(/\\u\{([0-9a-fA-F]{1,6})\}/g, (_, hex: string) => String.fromCodePoint(parseInt(hex, 16)))
    .replace(/\\(["\\])/g, '$1')
    .replace(/\{\{/g, '{')
    .replace(/\}\}/g, '}');
}

/** The templates whose fixed parts (the text between placeholders, trimmed, at least six characters) do not
 * occur in one of `rustFiles` (paths from the repository root, or absolute). Rust's own holes (`{}`, `{name}`,
 * `{name:.1}`) stand where a template has a placeholder, so they never sit inside a fixed part. */
export function missingInRust(templates: readonly string[], rustFiles: readonly string[]): string[] {
  const texts = rustFiles.map(rustText);
  return templates.filter(template =>
    template.split(/\{\w+\}/)
      .map(part => part.trim())
      .filter(part => part.length >= MIN_PART)
      .some(part => !texts.some(text => text.includes(part))));
}
