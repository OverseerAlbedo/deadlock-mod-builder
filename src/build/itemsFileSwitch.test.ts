import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { ITEMS_FILE } from './itemsFileSwitch';

describe('The items file switch', () => {
  it('is the backend’s value', () => {
    const rust = readFileSync('src-tauri/crates/deadlock-components/src/items_file.rs', 'utf8');
    const value = /pub const ITEMS_FILE: bool = (true|false);/.exec(rust)?.[1];
    expect(value).toBeDefined();
    expect(ITEMS_FILE).toBe(value === 'true');
  });
});
