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
const list = () => screen.getByRole('tablist', {name: 'Settings sections'});
// A box's name is its title followed by its one line (how it saves, or the paths to fix).
const box = (name: string) => within(list()).getByRole('tab', {name: new RegExp('^' + name + '(\\s|$)')});
const open = (name: string) => fireEvent.click(box(name));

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
    const entries = within(list()).getAllByRole('tab');
    expect(entries.map(entry => entry.querySelector('.studio-place-title')?.textContent)).toEqual(['General', 'Appearance', 'Folders and tools', 'Storage', 'Advanced', 'Shortcuts and about']);
    expect(entries[0]).toHaveAttribute('aria-selected', 'true');
    expect(entries.slice(1).every(entry => entry.getAttribute('aria-selected') === 'false')).toBe(true);
    expect(box('General').querySelector('.studio-place-value')).toHaveTextContent(/^Saved at once$/);
    expect(box('Storage').querySelector('.studio-place-value')).toHaveTextContent(/^Needs Save settings$/);
    expect(box('Shortcuts and about').querySelector('.studio-place-value')).toHaveTextContent(/^Version 1.2.3$/);
    // Its description is the tooltip.
    expect(box('Storage').querySelector('.studio-place-value')).toHaveAttribute('title', 'What the builder keeps on disk, and clearing it');
  });
  it('shows each section’s own controls and hides the others', () => {
    page();
    for (const name of Object.keys(HOLDS)) {
      open(name);
      expect(box(name)).toHaveAttribute('aria-selected', 'true');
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
    expect(box('Folders and tools').querySelector('.studio-place-value')).toHaveTextContent(/^2 to fix · Needs Save settings$/);
    rerender(<SettingsPage sectioned settings={saved} status={status} fields={[problem('pak')]} update={vi.fn()} persist={vi.fn()} busy={false} dirty={false} fail={vi.fn()} detect={vi.fn()} check={vi.fn()}/>);
    expect(box('Folders and tools').querySelector('.studio-place-value')).toHaveTextContent(/^1 to fix · Needs Save settings$/);
    rerender(<SettingsPage sectioned settings={saved} status={status} fields={[ok('pak')]} update={vi.fn()} persist={vi.fn()} busy={false} dirty={false} fail={vi.fn()} detect={vi.fn()} check={vi.fn()}/>);
    expect(box('Folders and tools').querySelector('.studio-place-value')).toHaveTextContent(/^Needs Save settings$/);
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
    expect(within(screen.getByRole('tabpanel')).getByText(`Themes: ${BUILT_IN_THEMES.length} built in, ${PALETTE_THEMES.length} new, and yours`)).toBeVisible();
  });
  it('opens the section the app asks for', () => {
    const choose = vi.fn();
    render(<SettingsPage section="about" chooseSection={choose} settings={saved} status={status} fields={[]} update={vi.fn()} persist={vi.fn()} busy={false} dirty={false} fail={vi.fn()} detect={vi.fn()} check={vi.fn()} about={<AboutBuild version="1.2.3"/>}/>);
    expect(box('Shortcuts and about')).toHaveAttribute('aria-selected', 'true');
    expect(screen.getByText('About this build', {selector: 'summary *'})).toBeVisible();
    open('General');
    expect(choose).toHaveBeenCalledWith('general');
  });
});

describe('Settings in the studio design', () => {
  const inputsOf = (root: ParentNode, labels: string[]) => labels.map(label => [...root.querySelectorAll('input')].indexOf(screen.getByLabelText(label) as HTMLInputElement));
  it('orders Folders and tools by importance, every field once', () => {
    page();
    open('Folders and tools');
    const panel = screen.getByRole('tabpanel', {name: /^Folders and tools/});
    const order = ['Deadlock installation', 'Deadlock game archive', 'Community SDK', 'Resource compiler', 'Source 2 Viewer CLI', 'Workspace folder', 'Blender executable'];
    expect(inputsOf(panel, order)).toEqual([0, 1, 2, 3, 4, 5, 6]);
    expect(panel.querySelectorAll('.settings-path-field')).toHaveLength(order.length);
    // The six every build needs come first, under their own label; Blender has its own.
    const [required, blender] = ['Every build needs these', 'Needed to prepare Blender, FBX, glTF and MMD models'].map(label => within(panel).getByText(label).closest('.settings-group')!);
    expect(required.querySelectorAll('.settings-path-field')).toHaveLength(6);
    expect(within(required as HTMLElement).getAllByText('Required')).toHaveLength(6);
    expect(within(blender as HTMLElement).queryByText('Required')).toBeNull();
    expect(within(blender as HTMLElement).getByLabelText('Blender executable')).toBeInTheDocument();
    expect(within(panel).getByRole('button', {name: 'Test my setup'}).closest('.settings-group')).toHaveTextContent(/^Model compiler/);
  });
  it('the embedded pieces of the Welcome flow keep their order and show every explanation', () => {
    localStorage.setItem('dmb.explanations', 'short');
    render(<SettingsPage embedded settings={saved} status={status} fields={[]} update={vi.fn()} persist={vi.fn()} busy={false} dirty={false} fail={vi.fn()} detect={vi.fn()} check={vi.fn()}/>);
    expect(screen.queryByRole('tablist')).toBeNull();
    const order = ['Workspace folder', 'Deadlock installation', 'Deadlock game archive', 'Blender executable', 'Source 2 Viewer CLI', 'Community SDK', 'Resource compiler'];
    expect(inputsOf(document.querySelector('.settings-fields')!, order)).toEqual([0, 1, 2, 3, 4, 5, 6]);
    expect(screen.getByText(/The extracted Reduced_CSDK_13 folder/)).toBeVisible();
    expect(screen.queryByRole('button', {name: 'Community SDK'})).toBeNull();
  });
  it('Short folds the explanations behind a “?” and keeps the checks, examples and links', () => {
    localStorage.setItem('dmb.explanations', 'short');
    page({fields: [problem('csdk'), ok('workspace')]});
    open('Folders and tools');
    expect(screen.queryByText(/The extracted Reduced_CSDK_13 folder/)).toBeNull();
    expect(screen.getByText('csdk is missing.')).toBeVisible();
    expect(screen.getByRole('button', {name: 'Community SDK'})).toHaveTextContent('?');
    // The "?" is beside the field's name, not in the line of its example.
    expect(screen.getByRole('button', {name: 'Community SDK'}).closest('.studio-explain')?.parentElement).toHaveClass('settings-path-field');
    expect(screen.getAllByText('Get Reduced CSDK 13').length).toBeGreaterThan(0);
    fireEvent.focus(screen.getByRole('button', {name: 'Community SDK'}));
    expect(screen.getByText(/The extracted Reduced_CSDK_13 folder/)).toBeVisible();
  });
  it('Appearance holds the Explanations row: the same choice as the box in the page head', () => {
    page();
    open('Appearance');
    const groups = screen.getAllByRole('radiogroup', {name: 'Explanations'});
    expect(groups).toHaveLength(2);
    const row = groups.find(group => group.closest('.settings-explanations-row'))!;
    fireEvent.click(within(row).getByRole('radio', {name: 'Short'}));
    expect(localStorage.getItem('dmb.explanations')).toBe('short');
    for (const group of screen.getAllByRole('radiogroup', {name: 'Explanations'})) expect(within(group).getByRole('radio', {name: 'Short'})).toHaveAttribute('aria-checked', 'true');
  });
  it('one green button, Save settings, in the bar at the foot with the save state', () => {
    const persist = vi.fn();
    render(<SettingsPage sectioned settings={saved} status={status} fields={[]} update={vi.fn()} persist={persist} busy={false} dirty fail={vi.fn()} detect={vi.fn()} check={vi.fn()} testSetup={async () => undefined}/>);
    const bar = document.querySelector('.studio-action-bar')!;
    expect(within(bar as HTMLElement).getByRole('status')).toHaveTextContent('Unsaved changes');
    expect(within(bar as HTMLElement).getByRole('button', {name: 'Save settings'})).toHaveClass('primary');
    fireEvent.click(within(bar as HTMLElement).getByRole('button', {name: 'Save settings'}));
    expect(persist).toHaveBeenCalledTimes(1);
    expect(screen.getAllByRole('button', {name: 'Save settings'})).toHaveLength(1);
    expect(box('Storage')).toHaveClass('ok');
    expect(box('General')).toHaveClass('ok');
  });
  it('the arrow keys move between the boxes and open each section', () => {
    page();
    fireEvent.keyDown(box('General'), {key: 'ArrowRight'});
    expect(box('Appearance')).toHaveAttribute('aria-selected', 'true');
    expect(box('Appearance')).toHaveFocus();
    fireEvent.keyDown(box('Appearance'), {key: 'End'});
    expect(box('Shortcuts and about')).toHaveAttribute('aria-selected', 'true');
    expect(screen.getByText('Keyboard shortcuts', {selector: 'summary'})).toBeVisible();
  });
  it('without settings: the head, the message and a Save settings that waits', () => {
    render(<SettingsPage sectioned settings={null} status={null} update={vi.fn()} persist={vi.fn()} busy={false} dirty={false} fail={vi.fn()} detect={vi.fn()} check={vi.fn()}/>);
    expect(screen.getByRole('heading', {name: 'Settings', level: 1})).toBeVisible();
    expect(screen.getByRole('status')).toHaveTextContent('Loading settings…');
    expect(screen.getByRole('button', {name: 'Save settings'})).toBeDisabled();
  });
});

describe('App volume follows the saved game archive', () => {
  // The voice line is read from the saved settings, so a typed but unsaved archive path changes nothing.
  const general = (settings: Settings, dirty: boolean) => <SettingsPage sectioned settings={settings} status={status} fields={[]} update={vi.fn()} persist={vi.fn()} busy={false} dirty={dirty} fail={vi.fn()}
    detect={vi.fn()} check={vi.fn()} onboarding={vi.fn()} modelSetup={vi.fn()} version="1.2.3"/>;
  const play = () => screen.getByRole('button', {name: 'Play a voice line'});
  const unset = /set the Deadlock game archive in Settings/;
  it('keeps the button on while the typed path is empty but a saved archive exists', () => {
    const withArchive = {...saved, pak: 'C:\\game\\pak01_dir.vpk'};
    const view = render(general(withArchive, false));
    expect(play()).toBeEnabled();
    view.rerender(general({...withArchive, pak: ''}, true));
    expect(play()).toBeEnabled();
    expect(screen.queryByText(unset)).toBeNull();
  });
  it('keeps the button off while a path is typed but no archive is saved, and follows the field once saved', () => {
    const view = render(general(saved, false));
    expect(play()).toBeDisabled();
    expect(screen.getByText(unset)).toBeInTheDocument();
    view.rerender(general({...saved, pak: 'C:\\nowhere\\pak01_dir.vpk'}, true));
    expect(play()).toBeDisabled();
    expect(screen.getByText(unset)).toBeInTheDocument();
    view.rerender(general({...saved, pak: 'C:\\nowhere\\pak01_dir.vpk'}, false));
    expect(play()).toBeEnabled();
  });
});
