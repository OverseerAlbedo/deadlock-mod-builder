/** Back-end lines in the interface language.
 *
 * How an area uses it:
 * 1. In a file with `// i18n-area: <name>`, list the English texts exactly as the back end writes them, each in
 *    `m('…')`, with `{name}` where a value stands: `const TEXTS = [m('Folder found.'), m('Copy {source} to {target}.')]`.
 * 2. `const showLine = backendTexts(TEXTS)` once; call `showLine(line)` only where the line is shown, never on
 *    what is saved, logged, timed, compared or copied for support.
 * 3. Add a test `expect(missingInRust(TEXTS, ['src-tauri/…/file.rs'])).toEqual([])` (./backendTextRust), so a
 *    changed English text in Rust fails until its template and translations follow.
 *
 * A line that matches no template, or whose template has no translation, comes back exactly as it came; in
 * English every line does. Captured values are shown as they came unless `values` names a hook for them. */
import { fill, getLanguage, lookup } from './index';

export type BackendTextOptions = {
  /** Per placeholder name: shows a captured value (a page name, a hero name) in the interface language. */
  values?: Record<string, (value: string) => string>;
};

type Compiled = { template: string; pattern: RegExp; names: string[]; fixed: number };

const PLACEHOLDER = /\{(\w+)\}/g;
const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\/-]/g, '\\$&');

function compile(template: string): Compiled {
  const names: string[] = [];
  let source = '';
  let fixed = 0;
  let last = 0;
  for (const match of template.matchAll(PLACEHOLDER)) {
    const literal = template.slice(last, match.index);
    source += escape(literal) + '([\\s\\S]*?)';
    fixed += literal.length;
    names.push(match[1]);
    last = match.index + match[0].length;
  }
  const tail = template.slice(last);
  source += escape(tail);
  fixed += tail.length;
  return { template, pattern: new RegExp(`^${source}$`), names, fixed };
}

/** A function that shows a back-end line in the interface language (see the head comment). */
export function backendTexts(templates: readonly string[], options: BackendTextOptions = {}): (line: string) => string {
  // Most fixed characters first; the sort is stable, so equal ones keep the given order.
  const compiled = templates.map(compile).sort((a, b) => b.fixed - a.fixed);
  const hooks = options.values ?? {};
  return (line: string) => {
    try {
      if (getLanguage() === 'en') return line;
      for (const { template, pattern, names } of compiled) {
        const match = pattern.exec(line);
        if (!match) continue;
        const own = lookup(template, '');
        if (!own) return line;
        const values: Record<string, string> = {};
        names.forEach((name, index) => {
          if (name in values) return;
          const value = match[index + 1];
          const hook = Object.prototype.hasOwnProperty.call(hooks, name) ? hooks[name] : undefined;
          values[name] = hook ? hook(value) : value;
        });
        return fill(own, values);
      }
      return line;
    } catch {
      return line;
    }
  };
}
