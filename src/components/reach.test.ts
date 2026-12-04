import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { NOT_CONTROLS, REACH, badgeOf, kindBadge, reachOf, rowBadge } from './reach';

/** The fields of a `choices!(Name { … })` block of the Rust project file (the kinds a project saves). */
function rustFields(name: string): string[] {
  const text = readFileSync(join(process.cwd(), 'src-tauri/crates/deadlock-project/src/customization.rs'), 'utf8');
  const block = new RegExp(`choices!\\(${name} \\{([\\s\\S]*?)\\}\\);`).exec(text)?.[1];
  if (!block) throw new Error(`no choices!(${name}) block`);
  return [...block.matchAll(/(?<![:\w])(\w+):(?!:)/g)].map(match => match[1]);
}
/** The named fields of `interface Customization` in `models.ts`. */
function typeFields(): string[] {
  const text = readFileSync(join(process.cwd(), 'src/models.ts'), 'utf8');
  const block = /export interface Customization \{([\s\S]*?)\n\}/.exec(text)?.[1];
  if (!block) throw new Error('no interface Customization');
  // Only the top level: the fields of nested object types are not kinds.
  let top = block.replace(/\/\*\*[\s\S]*?\*\//g, '');
  while (/\{[^{}]*\}/.test(top)) top = top.replace(/\{[^{}]*\}/g, '');
  return [...top.matchAll(/(\w+)\?:/g)].map(match => match[1]);
}

describe('the reach table', () => {
  it('has an entry for every kind of customization the project saves, in Rust and in TypeScript', () => {
    const covered = new Set<string>([...NOT_CONTROLS, ...REACH.flatMap(row => row.kind ? [row.kind] : [])]);
    const rust = rustFields('Customization');
    expect(rust.length).toBeGreaterThan(20);
    expect(rust.filter(kind => !covered.has(kind))).toEqual([]);
    expect(typeFields().length).toBeGreaterThan(20);
    expect(typeFields().filter(kind => !covered.has(kind))).toEqual([]);
    // Nothing in the table that the project no longer saves.
    expect([...covered].filter(kind => !rust.includes(kind))).toEqual([]);
  });

  it('gives "Also used" only to a reach the game data proves, never to a path rule', () => {
    expect(badgeOf('proven')).toBe('also-used');
    expect(badgeOf('path-rule')).toBeNull();
    expect(badgeOf('hero')).toBeNull();
    for (const kind of ['icons', 'audio', 'effects'] as const) {
      expect(reachOf(kind)).toContain('path-rule');
      expect(reachOf(kind)).not.toContain('proven');
    }
  });

  it('marks item pictures and item names every hero, and the hero tags all your mods', () => {
    expect(kindBadge('item_icons')).toBe('every-hero');
    expect(kindBadge('item_names')).toBe('every-hero');
    expect(kindBadge('hero_tags')).toBe('all-mods');
    expect(kindBadge('hero_colors')).toBe('all-mods');
    expect(kindBadge('name_area')).toBe('all-mods');
    expect(kindBadge('animations')).toBeNull();
    expect(kindBadge('effect_edits')).toBeNull();
  });

  it('marks map textures "Every match", a fourth badge no other kind gets', () => {
    expect(badgeOf('every-match')).toBe('every-match');
    expect(kindBadge('map_textures')).toBe('every-match');
    expect(REACH.filter(row => row.reach.includes('every-match')).map(row => row.kind)).toEqual(['map_textures']);
  });

  it('gives a row only a badge its kind allows', () => {
    expect(rowBadge('ability_objects', 'proven')).toBe('also-used');
    expect(rowBadge('hero_materials', 'proven')).toBe('also-used');
    expect(rowBadge('animations', 'proven')).toBe('also-used');
    expect(rowBadge('effect_edits', 'every-hero')).toBe('every-hero');
    expect(rowBadge('effect_edits', 'proven')).toBe('also-used');
    // A path rule proves nothing, and a kind that is this hero's only never gets a badge.
    expect(rowBadge('effects', 'proven')).toBeNull();
    expect(rowBadge('icons', 'path-rule')).toBeNull();
    expect(rowBadge('reload_door', 'proven')).toBeNull();
  });
});
