// Build & install → the Installed mods box: its line follows the list once it is read, and the app's own
// files that are out of line (checked without a scan) mark the box before anything is read.
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { InstalledMod } from '../models';
import { BuildPage } from './BuildPage';
import { resetHeroTags } from './heroTagsCheck';
import { inspected, reviewedProject } from './testFixtures';

const api = vi.hoisted(() => ({
  scanInstalledMods: vi.fn(), updateInstalledMods: vi.fn(), setInstalledModLabel: vi.fn(), showInstalledMod: vi.fn(), showProjectFile: vi.fn(),
  checkHeroTags: vi.fn(), rebuildHeroTags: vi.fn(), resetHeroTags: vi.fn(), checkItemsFile: vi.fn(), checkMapTexturesFile: vi.fn(), validateAssetPath: vi.fn(),
  preparationHandoffCheck: vi.fn(async () => ({state: 'passes'})),
}));
vi.mock('../api', async original => ({...await original<typeof import('../api')>(), api}));
vi.mock('@tauri-apps/plugin-dialog', () => ({ask: vi.fn(), save: vi.fn(), open: vi.fn()}));

const ADDONS = 'G:\\Deadlock\\game\\citadel\\addons\\';
const MOD: InstalledMod = {path: `${ADDONS}pak30_dir.vpk`, file: 'pak30_dir.vpk', bytes: 1048576, status: 'needs_update', note: '', models: [], identity: 'mod'};
const base = {project: reviewedProject, update: vi.fn(), report: inspected, fresh: true, prepared: null, original: null, busy: false, inspect: vi.fn(), prepare: vi.fn(), validateOriginal: vi.fn(), build: vi.fn(), result: null, install: vi.fn(), installed: null, go: vi.fn()};
const box = () => screen.getByRole('tab', {name: /^Installed mods/});
const inline = {state: 'in_line', reasons: [], file: 'pak02_dir.vpk', hidden: [], doubt: null, older: [], room: true, in_force: 0, taken_back: [], holds: []};

beforeEach(() => {
  vi.clearAllMocks(); resetHeroTags();
  api.checkHeroTags.mockResolvedValue(inline);
  api.checkItemsFile.mockResolvedValue(null); api.checkMapTexturesFile.mockResolvedValue(null);
});

describe('The Installed mods box', () => {
  it('says Not checked until the list is read, then the list’s count line with an update marked', async () => {
    api.scanInstalledMods.mockResolvedValue([MOD]);
    render(<BuildPage {...base}/>);
    expect(box()).toHaveTextContent('Not checked');
    expect(api.scanInstalledMods).not.toHaveBeenCalled();
    fireEvent.click(box());
    fireEvent.click(within(document.getElementById('installed-mods')!).getByRole('button', {name: 'Check installed mods'}));
    await waitFor(() => expect(box()).toHaveTextContent('1 file · 1.0 MB · 1 needs an update'));
    expect(box()).toHaveClass('attention');
  });
  it('is marked when the hero tags file is out of line, before any scan', async () => {
    api.checkHeroTags.mockResolvedValue({...inline, state: 'out_of_line', reasons: [{kind: 'mod_removed', mods: [{source: 'Sample mod', heroes: ['Haze']}]}]});
    render(<BuildPage {...base}/>);
    await waitFor(() => expect(box()).toHaveClass('attention'));
    expect(box()).toHaveTextContent('Needs attention');
    expect(api.scanInstalledMods).not.toHaveBeenCalled();
  });
});
