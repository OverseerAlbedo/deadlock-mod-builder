import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { MAP_TEXTURES } from './mapTexturesSwitch';

describe('The map textures switch', () => {
  it('is the backend’s value', () => {
    const rust = readFileSync('src-tauri/crates/deadlock-components/src/map_pictures.rs', 'utf8');
    const value = /pub const MAP_TEXTURES: bool = (true|false);/.exec(rust)?.[1];
    expect(value).toBeDefined();
    expect(MAP_TEXTURES).toBe(value === 'true');
  });
});
