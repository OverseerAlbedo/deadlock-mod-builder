import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { isRefusal, isUnread } from './writeFailure';
import { WHOLE_LINES } from './writeLines';

// The page knows a refused write and its reason by the back end's own words: these are read from its sources.
/** A Rust source without its tests. */
const rust = (path: string) => readFileSync(resolve(process.cwd(), 'src-tauri', path), 'utf8').split(/^#\[cfg\(test\)\]/m)[0];
const constant = (source: string, name: string) => {
  const found = new RegExp(`const ${name}: &str = "([^"\\\\]+)";`).exec(source);
  expect(found, name).not.toBeNull();
  return found![1];
};
const ITEMS = rust('src/items_file.rs'), MAPS = rust('src/map_textures_file.rs'), TAGS = rust('src/shared_tags.rs');
const WORKFLOWS = rust('src/workflows.rs'), PACKAGE = rust('crates/deadlock-pipeline/src/shared_package.rs');
const UNREAD = constant(rust('crates/deadlock-components/src/unread.rs'), 'UNREAD');
const FILES = [['items_file', ITEMS], ['map_textures_file', MAPS], ['shared_tags', TAGS]] as const;

describe('the back end’s lines about the app’s own files', () => {
  it.each(FILES)('a refusal of %s starts with the words the page knows, and its reason follows after ": "', (name, source) => {
    const start = constant(source, 'NOT_APPLIED');
    expect(isRefusal(`${start}: The disk is full.`)).toBe(true);
    // Every line the file makes with these words, and the one a build or an install makes.
    const uses = source.match(/\{NOT_APPLIED\}[^{]*/g) ?? [];
    expect(uses.length).toBeGreaterThan(0);
    for (const use of uses) expect(use).toBe('{NOT_APPLIED}: ');
    expect(WORKFLOWS).toContain(`format!("{}: {error}", crate::${name}::NOT_APPLIED)`);
  });

  it.each([['items_file', ITEMS], ['map_textures_file', MAPS]] as const)('the refusal of %s while game files cannot be read is known', (_name, source) => {
    expect(source).toContain('format!("{NOT_APPLIED}: {}. {LEFT_AS_IS_SENTENCE}", deadlock_components::unread::UNREAD)');
    expect(isUnread(`${constant(source, 'NOT_APPLIED')}: ${UNREAD}. ${constant(source, 'LEFT_AS_IS_SENTENCE')}`)).toBe(true);
  });

  it('the two hero tags sentences about unread game files are known, joined from their pieces', () => {
    // `doubt` joins what could not be read with LEFT_AS_IS, and `message` gives the check's own words without a prefix.
    expect(PACKAGE).toContain('invalid(format!("{what} {LEFT_AS_IS}."))');
    expect(TAGS).toMatch(/fn message\(error: CoreError\) -> String \{\s*match error \{\s*CoreError::Integrity\(message\) => message,/);
    expect(TAGS).toContain('format!("{NOT_APPLIED}: {}", message(error))');
    const start = constant(TAGS, 'NOT_APPLIED'), left = constant(PACKAGE, 'LEFT_AS_IS');
    const read = [...PACKAGE.matchAll(/doubt\("([^"]+)"\)/g)].map(found => found[1]);
    // Every sentence of this kind that names a game file: another one would need its place on the page.
    expect(read).toHaveLength(2);
    for (const what of read) expect(isUnread(`${start}: ${what} ${left}.`), what).toBe(true);
    // A mod in the addons folder is no game file.
    expect(isUnread(`${start}: pak05_dir.vpk in the addons folder ${left}.`)).toBe(false);
  });

  it('the whole sentences the page translates are the back end’s, word for word', () => {
    expect(WHOLE_LINES).toHaveLength(6);
    const start = { Items: ITEMS, 'Map textures': MAPS, 'Hero tags': PACKAGE };
    for (const line of WHOLE_LINES) expect(start[line.split(':')[0] as keyof typeof start], line).toContain(`"${line}".to_owned()`);
  });
});
