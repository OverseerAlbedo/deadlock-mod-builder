import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Project, Settings, StorageProject, StorageReport } from '../models';
import { setLanguage } from '../i18n';
import { forgetGameNames, loadGameNames } from '../i18n/gameNames';

const mocks = vi.hoisted(() => ({storageReport: vi.fn(), storageClear: vi.fn(), storageFindProjects: vi.fn(), gameNames: vi.fn(), ask: vi.fn(), open: vi.fn()}));
vi.mock('../api', async original => ({...await original<typeof import('../api')>(), api: mocks}));
vi.mock('@tauri-apps/plugin-dialog', () => ({ask: mocks.ask, open: mocks.open}));
import { StorageSection, formatBytes } from './StorageSection';

const settings = {workspace: 'C:\\Work', keep_backups: 1, keep_previous_preparation: true, clear_build_data_after_build: false} as Settings;
const open = {id: 'a'.repeat(32), name: 'Sample'} as Project;
const report: StorageReport = {
  workspace: 'C:\\Work', bytes: 3 * 1024 ** 3, reclaimable: 2 * 1024 ** 3, other_bytes: 0,
  projects: [
    {id: 'a'.repeat(32), name: 'Sample', hero: 'Lady Geist', project_file: 'C:\\Projects\\sample.dmb.json', open: true, locked: false, workspace: 'C:\\Work\\aaa', modified: null, saved: null, bytes: 2 * 1024 ** 3, reclaimable: 1024 ** 3,
      usage: [{kind: 'build_data', bytes: 1024 ** 3, reclaimable: 1024 ** 3}, {kind: 'output', bytes: 1024 ** 3, reclaimable: 0}]},
    {id: 'b'.repeat(32), name: '', hero: '', project_file: null, open: false, locked: false, workspace: 'C:\\Work\\bbb', modified: null, saved: null, bytes: 1024 ** 3, reclaimable: 1024 ** 3,
      usage: [{kind: 'preparation', bytes: 1024 ** 3, reclaimable: 1024 ** 3}]},
  ],
  shared: [{key: 'k', model: 'models/heroes/spectre/spectre.vmdl', bytes: 90 * 1024 ** 2, used_by: []}],
};
const operate = async <T,>(_label: string, operation: () => Promise<T>) => operation();

describe('Storage settings', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mocks.storageReport.mockResolvedValue(report);
    mocks.ask.mockResolvedValue(true);
    mocks.storageClear.mockResolvedValue({result: {removed_bytes: 1024 ** 3, removed: ['x'], skipped: []}, report});
  });
  it('formats sizes', () => {
    expect(formatBytes(512 * 1024)).toBe('512 KB');
    expect(formatBytes(5.5 * 1024 ** 2)).toBe('5.5 MB');
    expect(formatBytes(21.3 * 1024 ** 3)).toBe('21.30 GB');
  });
  it('measures, clears one kind and protects the open project', async () => {
    const update = vi.fn();
    render(<StorageSection settings={settings} update={update} project={open} busy={false} dirty={false} operate={operate}/>);
    fireEvent.change(screen.getByLabelText('Backups kept per file'), {target: {value: '2'}});
    expect(update).toHaveBeenCalledWith(expect.objectContaining({keep_backups: 2}));
    fireEvent.click(screen.getByRole('button', {name: 'Measure storage'}));
    await screen.findByText('Sample · Lady Geist');
    expect(mocks.storageReport).toHaveBeenCalledWith(open);
    expect(screen.getByText('Open now')).toBeInTheDocument();
    expect(screen.getByText('No saved project file known')).toBeInTheDocument();
    const rows = screen.getAllByRole('row');
    const openRow = rows.find(row => within(row).queryByText('Sample · Lady Geist'))!;
    expect(within(openRow).getByRole('button', {name: 'Remove…'})).toBeDisabled();
    fireEvent.click(within(openRow).getByRole('button', {name: 'Details'}));
    expect(screen.getByText('Kept')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', {name: 'Clear 1.00 GB'}));
    await waitFor(() => expect(mocks.storageClear).toHaveBeenCalledWith({project: 'a'.repeat(32), kinds: ['build_data']}, open));
    await screen.findByText('Removed 1.00 GB.');
    fireEvent.click(screen.getByRole('button', {name: 'Remove unused'}));
    await waitFor(() => expect(mocks.storageClear).toHaveBeenLastCalledWith({unused_shared: true}, open));
  });
  it('names the hero as the game does in the interface language; the project name stays as it is', async () => {
    mocks.gameNames.mockResolvedValue({language: 'zh-CN', heroes: {'Lady Geist': '盖斯特夫人'}, items: {}, missing: []});
    await act(() => setLanguage('zh-CN'));
    await act(() => loadGameNames('zh-CN'));
    try {
      render(<StorageSection settings={settings} update={vi.fn()} project={open} busy={false} dirty={false} operate={operate}/>);
      fireEvent.click(screen.getByRole('button', {name: '统计存储空间'}));
      expect(await screen.findByText('Sample · 盖斯特夫人')).toBeVisible();
      expect(screen.getByRole('checkbox', {name: '选中“Sample · 盖斯特夫人”'})).toBeInTheDocument();
    } finally {
      await act(() => setLanguage('en'));
      forgetGameNames();
    }
  });
  it('draws a saved project’s file name as its own element after the state words, in English and in Chinese', async () => {
    const saved = (file: string): StorageProject => ({...report.projects[1], id: 'c'.repeat(32), name: 'Sample', project_file: `C:\\Projects\\${file}`});
    const cases = [
      {language: 'en', file: 'sample.dmb.json', words: 'Saved · ', measure: 'Measure storage'},
      {language: 'zh-CN', file: 'sample.dmb.json', words: '已保存 · ', measure: '统计存储空间'},
      {language: 'zh-CN', file: '我的模组第二版.dmb.json', words: '已保存 · ', measure: '统计存储空间'},
    ];
    try {
      for (const {language, file, words, measure} of cases) {
        await act(() => setLanguage(language));
        mocks.storageReport.mockResolvedValue({...report, shared: [], projects: [saved(file)]});
        const {container, unmount} = render(<StorageSection settings={settings} update={vi.fn()} project={null} busy={false} dirty={false} operate={operate}/>);
        fireEvent.click(screen.getByRole('button', {name: measure}));
        await screen.findByText(file);
        const label = container.querySelector('td.storage-state > .state-label')!;
        const text = label.querySelector(':scope > span:last-child')!;
        // The state words are the label's own text; the file name is one element after them, nothing else.
        expect(text.childNodes).toHaveLength(2);
        expect(text.childNodes[0].nodeType).toBe(Node.TEXT_NODE);
        expect(text.childNodes[0].textContent).toBe(words);
        const name = text.childNodes[1] as HTMLElement;
        expect(name.tagName).toBe('SPAN');
        expect(name).toHaveClass('storage-file');
        expect(name).toHaveTextContent(file);
        // The line reads as before, and so does its tooltip.
        expect(text.textContent).toBe(words + file);
        expect(label).toHaveAttribute('title', words + file);
        unmount();
      }
    } finally {
      await act(() => setLanguage('en'));
    }
  });
  describe('removing several projects', () => {
    const GB = 1024 ** 3;
    const entry = (letter: string, extra: Partial<StorageProject> = {}): StorageProject => ({id: letter.repeat(32), name: '', hero: '', project_file: `C:\\Projects\\${letter}.dmb.json`, open: false, locked: false,
      workspace: `C:\\Work\\${letter}`, modified: null, saved: null, bytes: GB, reclaimable: 0, usage: [], ...extra});
    const many = (projects: StorageProject[]): StorageReport => ({...report, shared: [], projects});
    const mixed = many([entry('a', {open: true}), entry('b', {project_file: null}), entry('c', {locked: true}), entry('d', {bytes: 2 * GB})]);
    const box = (name: string) => screen.getByRole('checkbox', {name: `Select “${name}”`});
    const all = () => screen.getByRole('checkbox', {name: 'Select all projects that can be removed'});
    const measured = async (operation = operate) => {
      render(<StorageSection settings={settings} update={vi.fn()} project={null} busy={false} dirty={false} operate={operation}/>);
      fireEvent.click(screen.getByRole('button', {name: 'Measure storage'}));
      await screen.findByText('Project dddddddd');
    };
    beforeEach(() => mocks.storageReport.mockResolvedValue(mixed));

    it('ticks rows by name, ticks all that can be removed from the head, and never the open or locked project', async () => {
      await measured();
      expect(box('Project aaaaaaaa')).toBeDisabled();
      expect(box('Project aaaaaaaa')).toHaveAttribute('title', 'Open another project first');
      expect(box('Project cccccccc')).toBeDisabled();
      expect(box('Project cccccccc')).toHaveAttribute('title', 'Close any running build first');
      expect(screen.getByRole('button', {name: 'Remove selected…'})).toBeDisabled();
      fireEvent.click(box('Project dddddddd'));
      expect(box('Project dddddddd')).toBeChecked();
      expect(screen.getByRole('button', {name: 'Remove selected: 1 (2.00 GB)…'})).toBeEnabled();
      expect(all()).not.toBeChecked();
      expect((all() as HTMLInputElement).indeterminate).toBe(true);
      fireEvent.click(all());
      expect(box('Project bbbbbbbb')).toBeChecked();
      expect(box('Project aaaaaaaa')).not.toBeChecked();
      expect(box('Project cccccccc')).not.toBeChecked();
      expect(all()).toBeChecked();
      expect(screen.getByRole('button', {name: 'Remove selected: 2 (3.00 GB)…'})).toBeEnabled();
      fireEvent.click(all());
      expect(box('Project bbbbbbbb')).not.toBeChecked();
      expect(box('Project dddddddd')).not.toBeChecked();
    });

    it('asks one counted question and removes every ticked project in one operation', async () => {
      const labels: string[] = [];
      const operation = async <T,>(label: string, work: () => Promise<T>) => { labels.push(label); return work(); };
      const after = many([entry('a', {open: true}), entry('c', {locked: true})]);
      mocks.storageClear.mockResolvedValue({result: {removed_bytes: 3 * GB, removed: ['x', 'y'], skipped: [], projects_removed: ['b'.repeat(32), 'd'.repeat(32)], projects_kept: [], cancelled: false}, report: after});
      await measured(operation);
      fireEvent.click(all());
      fireEvent.click(screen.getByRole('button', {name: 'Remove selected: 2 (3.00 GB)…'}));
      await waitFor(() => expect(mocks.storageClear).toHaveBeenCalledTimes(1));
      expect(mocks.ask).toHaveBeenCalledTimes(1);
      const question = mocks.ask.mock.calls[0][0] as string;
      expect(question).toContain('Remove all stored data of 2 projects (3.00 GB), including their built VPKs and compiler folders?');
      expect(question).toContain('Project bbbbbbbb\nProject dddddddd · d.dmb.json');
      expect(question).toContain('No saved project file is known for 1 of them.');
      expect(question).toContain('Saved project files stay, but these projects must be prepared and built again.\nInstalled mods in Deadlock are not touched.');
      expect(mocks.storageClear).toHaveBeenCalledWith({projects: ['b'.repeat(32), 'd'.repeat(32)]}, null);
      expect(labels.filter(label => label === 'Could not clear stored data')).toHaveLength(1);
      await screen.findByText('Removed 2 projects (3.00 GB).');
      expect(screen.queryByText('Project dddddddd')).not.toBeInTheDocument();
      expect(screen.getByRole('button', {name: 'Remove selected…'})).toBeDisabled();
    });

    it('cuts a long list of names in the question', async () => {
      mocks.storageReport.mockResolvedValue(many(['d', 'e', 'f', 'g', 'h', 'i', 'j'].map(letter => entry(letter))));
      mocks.ask.mockResolvedValue(false);
      await measured();
      fireEvent.click(all());
      fireEvent.click(screen.getByRole('button', {name: 'Remove selected: 7 (7.00 GB)…'}));
      await waitFor(() => expect(mocks.ask).toHaveBeenCalled());
      const question = mocks.ask.mock.calls[0][0] as string;
      expect(question).toContain('Project hhhhhhhh · h.dmb.json\nand 2 more');
      expect(question).not.toContain('Project iiiiiiii');
      expect(question).not.toContain('No saved project file');
      expect(mocks.storageClear).not.toHaveBeenCalled();
    });

    it('tells two projects of one name apart in the question by their saved file and when it was saved', async () => {
      const saved = Date.UTC(2026, 10, 3, 9, 30) / 1000;
      mocks.storageReport.mockResolvedValue(many([
        entry('d', {name: 'Sample', hero: 'Lady Geist', saved}),
        entry('e', {name: 'Sample', hero: 'Lady Geist', project_file: 'C:\\Copies\\sample copy.dmb.json'}),
      ]));
      mocks.ask.mockResolvedValue(false);
      render(<StorageSection settings={settings} update={vi.fn()} project={null} busy={false} dirty={false} operate={operate}/>);
      fireEvent.click(screen.getByRole('button', {name: 'Measure storage'}));
      await waitFor(() => expect(screen.getAllByText('Sample · Lady Geist')).toHaveLength(2));
      fireEvent.click(all());
      fireEvent.click(screen.getByRole('button', {name: 'Remove selected: 2 (2.00 GB)…'}));
      await waitFor(() => expect(mocks.ask).toHaveBeenCalled());
      const question = mocks.ask.mock.calls[0][0] as string;
      expect(question).toContain(`Sample · Lady Geist · d.dmb.json · saved ${new Date(saved * 1000).toLocaleString('en-US')}\nSample · Lady Geist · sample copy.dmb.json\n`);
      expect(mocks.storageClear).not.toHaveBeenCalled();
    });

    it('says truly how many were removed after a partial removal', async () => {
      mocks.storageClear.mockResolvedValue({result: {removed_bytes: GB, removed: ['x'], skipped: ['d: in use'], projects_removed: ['b'.repeat(32)], projects_kept: ['d'.repeat(32)], cancelled: false}, report: mixed});
      await measured();
      fireEvent.click(all());
      fireEvent.click(screen.getByRole('button', {name: 'Remove selected: 2 (3.00 GB)…'}));
      await screen.findByText('Removed 1 of 2 projects (1.00 GB); 1 could not be removed (see Logs).');
      expect(box('Project dddddddd')).not.toBeChecked();
    });

    it('after a cancel keeps what was removed in the line and measures again', async () => {
      const after = many([entry('a', {open: true}), entry('c', {locked: true}), entry('d', {bytes: 2 * GB})]);
      mocks.storageClear.mockResolvedValue({result: {removed_bytes: GB, removed: ['x'], skipped: [], projects_removed: ['b'.repeat(32)], projects_kept: [], cancelled: true}, report: null});
      await measured();
      mocks.storageReport.mockResolvedValue(after);
      fireEvent.click(all());
      fireEvent.click(screen.getByRole('button', {name: 'Remove selected: 2 (3.00 GB)…'}));
      await screen.findByText('Stopped by the cancel: removed 1 of 2 projects (1.00 GB).');
      await waitFor(() => expect(screen.queryByText('Project bbbbbbbb')).not.toBeInTheDocument());
      expect(mocks.storageReport).toHaveBeenCalledTimes(2);
      expect(screen.getByText('Stopped by the cancel: removed 1 of 2 projects (1.00 GB).')).toBeInTheDocument();
    });

    it('drops the tick of a project that is gone after Measure again', async () => {
      await measured();
      fireEvent.click(box('Project dddddddd'));
      mocks.storageReport.mockResolvedValue(many([entry('a', {open: true}), entry('b', {project_file: null})]));
      fireEvent.click(screen.getByRole('button', {name: 'Measure again'}));
      await waitFor(() => expect(screen.queryByText('Project dddddddd')).not.toBeInTheDocument());
      expect(screen.getByRole('button', {name: 'Remove selected…'})).toBeDisabled();
      mocks.storageReport.mockResolvedValue(mixed);
      fireEvent.click(screen.getByRole('button', {name: 'Measure again'}));
      await screen.findByText('Project dddddddd');
      expect(box('Project dddddddd')).not.toBeChecked();
    });

    it('marks Measure and Clean up as main actions and Remove selected as a removing one', async () => {
      mocks.storageReport.mockResolvedValue({...mixed, reclaimable: GB});
      await measured();
      expect(screen.getByRole('button', {name: 'Measure again'})).toHaveClass('primary');
      expect(screen.getByRole('button', {name: 'Clean up all projects…'})).toHaveClass('primary');
      const remove = screen.getByRole('button', {name: 'Remove selected…'});
      expect(remove).not.toHaveClass('primary');
      expect(remove).toHaveClass('storage-remove-selected');
    });
  });
  it('does nothing when a removal is not confirmed', async () => {
    mocks.ask.mockResolvedValue(false);
    render(<StorageSection settings={settings} update={vi.fn()} project={null} busy={false} dirty={true} operate={operate}/>);
    expect(screen.getByText('Save settings to apply these choices.')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', {name: 'Measure storage'}));
    await screen.findByText('Project bbbbbbbb');
    const row = screen.getAllByRole('row').find(item => within(item).queryByText('Project bbbbbbbb'))!;
    fireEvent.click(within(row).getByRole('button', {name: 'Remove…'}));
    await waitFor(() => expect(mocks.ask).toHaveBeenCalled());
    expect(mocks.storageClear).not.toHaveBeenCalled();
  });
});
