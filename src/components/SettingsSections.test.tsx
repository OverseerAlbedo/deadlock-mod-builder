import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import type { FieldCheck, Settings, SetupStatus } from '../models';
vi.mock('@tauri-apps/plugin-dialog', () => ({open: vi.fn()}));
vi.mock('@tauri-apps/plugin-opener', () => ({openUrl: vi.fn()}));
import { AboutBuild, SettingsPage } from './SettingsPage';
import { StorageSection } from './StorageSection';
import { ToolDiagnostics } from '../setup/ToolDiagnostics';
import { Disclosure } from './Primitives';
import { BUILT_IN_THEMES } from '../theme/themes';
import { PALETTE_THEMES } from '../theme/paletteThemes';

// Settings, layout A: a section list at the left, one section shown at a time.
const saved: Settings = {steam:'',deadlock:'',pak:'',csdk:'',resourcecompiler:'',cswin:'',cswin_resourcecompiler:'',model_backend:'auto',model_game:'',model_format:'auto',optional_cs2:'',source2viewer:'',vpk_tool:'',vpk_backend:'builtin',ag2_adapter:'',workspace:'',last_project:'',blender:''};
const status: SetupStatus = {files_found:{Deadlock:true,'Original VPK':true,CSDK:true,'Resource compiler':true,'Source 2 Viewer CLI':true},model_status:'Ready.',model_files_found:true};
const ok = (field: string): FieldCheck => ({field, state: 'ok', message: `${field} found.`});
const problem = (field: string): FieldCheck => ({field, state: 'problem', message: `${field} is missing.`});

function page({expert = true, fields = [ok('workspace')] as FieldCheck[]} = {}) {
  const operate = vi.fn(), noop = vi.fn();
  return render(<SettingsPage sectioned expert={expert} settings={saved} status={status} fields={fields} update={noop} persist={noop} busy={false} dirty={false} fail={noop} detect={noop} check={noop}
    onboarding={noop} modelSetup={noop} chooseTheme={noop} savePreference={noop} chooseLanguage={noop} guideShown setGuideShown={noop} ignoredNotifications={2} showIgnoredNotifications={noop}
    testSetup={async () => undefined} version="1.2.3"
    storage={<StorageSection settings={saved} update={noop} project={null} busy={false} dirty={false} operate={operate}/>}
    diagnostics={expert ? <Disclosure title="Tool diagnostics"><ToolDiagnostics settings={saved} blenderSaved={noop} disabled={false} operate={operate}/></Disclosure> : undefined}
    about={<AboutBuild version="1.2.3"/>}/>);
}
const list = () => screen.getByRole('navigation', {name: 'Settings sections'});
const open = (name: string) => fireEvent.click(within(list()).getByRole('button', {name}));

/** What each section holds, by accessible name: a control is visible only in its own section.
 * Controls inside a closed fold are found by the fold's summary. */
const HOLDS: Record<string, {labels?: (string | RegExp)[]; buttons?: string[]; texts?: string[]}> = {
  General: {labels: [/^Language/, 'Show New-user setup in the sidebar (Getting started)', 'Default fit for new models', 'Breast motion for new models', 'Load 3D previews automatically'], buttons: ['Open new-user setup', 'Show ignored notifications again']},
  Appearance: {buttons: ['Original theme', 'Violet D theme', 'Mint D theme', '+ Customize…']},
  'Folders and tools': {labels: ['Workspace folder', 'Deadlock installation', 'Deadlock game archive', 'Blender executable', 'Source 2 Viewer CLI', 'Community SDK', 'Resource compiler'],
    buttons: ['Detect tools', 'Search a folder…', 'Check paths', 'Test my setup'], texts: ['Path check', 'Get programs and download links']},
  Storage: {labels: ['Backups kept per file'], buttons: ['Measure storage']},
  Advanced: {labels: ['Steam installation', 'External VPK tool', 'Animation graph adapter', 'Model compiler backend', 'ModelDoc format', 'Packaging backend'], texts: ['Downloaded model toolset (older setups)', 'Tool diagnostics']},
  'Shortcuts and about': {texts: ['Keyboard shortcuts', 'About this build']},
};
const found = (holds: typeof HOLDS[string]) => [
  ...(holds.labels ?? []).map(label => screen.getByLabelText(label)),
  ...(holds.buttons ?? []).map(name => screen.getAllByRole('button', {name, hidden: true})[0]),
  ...(holds.texts ?? []).map(text => screen.getByText(text, {selector: 'summary, summary *'})),
];

describe('Settings sections', () => {
  it('lists six sections, General first and selected', () => {
    page();
    const entries = within(list()).getAllByRole('button');
    expect(entries.map(entry => entry.querySelector('.settings-nav-name')?.textContent)).toEqual(['General', 'Appearance', 'Folders and tools', 'Storage', 'Advanced', 'Shortcuts and about']);
    expect(entries[0]).toHaveAttribute('aria-current', 'true');
    expect(entries.slice(1).every(entry => entry.getAttribute('aria-current') === 'false')).toBe(true);
    expect(within(list()).getByRole('button', {name: 'General'})).toHaveAccessibleDescription('Saved at once');
    expect(within(list()).getByRole('button', {name: 'Storage'})).toHaveAccessibleDescription('Needs Save settings');
  });
  it('shows each section’s own controls and hides the others', () => {
    page();
    for (const name of Object.keys(HOLDS)) {
      open(name);
      expect(within(list()).getByRole('button', {name})).toHaveAttribute('aria-current', 'true');
      for (const [other, holds] of Object.entries(HOLDS)) for (const element of found(holds)) {
        if (other === name) expect(element).toBeVisible(); else expect(element).not.toBeVisible();
      }
    }
  });
  it('keeps the page title and Save settings above the sections', () => {
    page();
    open('Storage');
    expect(screen.getByRole('heading', {name: 'Settings', level: 1})).toBeVisible();
    expect(screen.getByRole('button', {name: 'Save settings'})).toBeVisible();
  });
  it('Simple hides the three compiler selects and Tool diagnostics, and nothing else', () => {
    page({expert: false});
    for (const name of Object.keys(HOLDS)) {
      open(name);
      const holds = HOLDS[name];
      const kept = name === 'Advanced' ? {labels: holds.labels!.filter(label => !['Model compiler backend', 'ModelDoc format', 'Packaging backend'].includes(label as string)), texts: ['Downloaded model toolset (older setups)']} : holds;
      for (const element of found(kept)) expect(element).toBeVisible();
    }
    for (const label of ['Model compiler backend', 'ModelDoc format', 'Packaging backend']) expect(screen.queryByLabelText(label)).toBeNull();
    expect(screen.queryByText('Tool diagnostics')).toBeNull();
  });
  it('marks Folders and tools with the number of paths to fix', () => {
    const {rerender} = page({fields: [problem('deadlock'), problem('pak'), ok('workspace')]});
    expect(within(list()).getByRole('button', {name: 'Folders and tools'})).toHaveAccessibleDescription('Needs Save settings 2 to fix');
    rerender(<SettingsPage sectioned settings={saved} status={status} fields={[problem('pak')]} update={vi.fn()} persist={vi.fn()} busy={false} dirty={false} fail={vi.fn()} detect={vi.fn()} check={vi.fn()}/>);
    expect(within(list()).getByRole('button', {name: 'Folders and tools'})).toHaveAccessibleDescription('Needs Save settings 1 to fix');
    rerender(<SettingsPage sectioned settings={saved} status={status} fields={[ok('pak')]} update={vi.fn()} persist={vi.fn()} busy={false} dirty={false} fail={vi.fn()} detect={vi.fn()} check={vi.fn()}/>);
    expect(within(list()).getByRole('button', {name: 'Folders and tools'})).toHaveAccessibleDescription('Needs Save settings');
  });
  it('Path check is a closed fold that says how many tools the last check found', () => {
    const {rerender} = page();
    open('Folders and tools');
    const fold = screen.getByText('Path check', {selector: 'summary *'}).closest('details')!;
    expect(fold).not.toHaveAttribute('open');
    expect(within(fold.querySelector('summary')!).getByText('Found 6 of 6 · from the last Check paths')).toBeVisible();
    const partly: SetupStatus = {...status, files_found: {...status.files_found, 'Resource compiler': false}, model_files_found: false};
    rerender(<SettingsPage sectioned section="tools" settings={saved} status={partly} fields={[]} update={vi.fn()} persist={vi.fn()} busy={false} dirty={false} fail={vi.fn()} detect={vi.fn()} check={vi.fn()}/>);
    expect(screen.getByText('Found 4 of 6 · from the last Check paths')).toBeVisible();
  });
  it('Appearance counts its themes under its name', () => {
    page();
    open('Appearance');
    expect(screen.getByText(`Themes: ${BUILT_IN_THEMES.length} built in, ${PALETTE_THEMES.length} new, and yours`)).toBeVisible();
  });
  it('opens the section the app asks for', () => {
    const choose = vi.fn();
    render(<SettingsPage section="about" chooseSection={choose} settings={saved} status={status} fields={[]} update={vi.fn()} persist={vi.fn()} busy={false} dirty={false} fail={vi.fn()} detect={vi.fn()} check={vi.fn()} about={<AboutBuild version="1.2.3"/>}/>);
    expect(within(list()).getByRole('button', {name: 'Shortcuts and about'})).toHaveAttribute('aria-current', 'true');
    expect(screen.getByText('About this build', {selector: 'summary *'})).toBeVisible();
    open('General');
    expect(choose).toHaveBeenCalledWith('general');
  });
});
