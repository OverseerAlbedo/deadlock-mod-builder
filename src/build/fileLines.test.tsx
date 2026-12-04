import { act, cleanup, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ItemsLine, itemsWrite, refreshItemsFile, resetItemsFile } from './itemsFileCheck';
import { forceItemsFile } from './itemsFileSwitch';
import { MapsLine, mapWrite, refreshMapTexturesFile, resetMapTexturesFile } from './mapTexturesCheck';
import { forceMapTextures } from './mapTexturesSwitch';

// The line a write of the app's items file or map textures file leaves holds only while the file stays as
// the check after that write found it: an install that writes the file again makes a "removed" line untrue.
const api = vi.hoisted(() => ({ checkItemsFile: vi.fn(), checkMapTexturesFile: vi.fn() }));
vi.mock('../api', () => ({ api }));

const GONE = { state: 'none', file: null, reasons: [] };
const BACK = { state: 'in_line', file: 'pak98_dir.vpk', reasons: [] };

beforeEach(() => { vi.clearAllMocks(); resetItemsFile(); resetMapTexturesFile(); forceItemsFile(true); forceMapTextures(true); });
afterEach(() => { cleanup(); forceItemsFile(null); forceMapTextures(null); });

describe('the line of the last write of an app file', () => {
  for (const [name, check, write, refresh, Line] of [
    ['items file', api.checkItemsFile, itemsWrite, refreshItemsFile, ItemsLine],
    ['map textures file', api.checkMapTexturesFile, mapWrite, refreshMapTexturesFile, MapsLine],
  ] as const) {
    it(`goes when a later check finds the ${name} written again`, async () => {
      check.mockResolvedValue(GONE);
      render(<Line/>);
      await act(async () => { await write(async () => `The ${name} was removed.`); });
      expect(screen.getByText(`The ${name} was removed.`)).toBeVisible();
      await act(() => refresh());
      expect(screen.getByText(`The ${name} was removed.`)).toBeVisible();
      check.mockResolvedValue(BACK);
      await act(() => refresh());
      expect(screen.queryByText(`The ${name} was removed.`)).toBeNull();
    });
  }
});
