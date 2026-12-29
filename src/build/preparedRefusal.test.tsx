// Build & install when a build would refuse the prepared model: the Replacement model row and the list of what blocks Build.
import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { ErrorHelp, Project } from '../models';
const native = vi.hoisted(() => ({ preparationHandoffCheck: vi.fn(), validateAssetPath: vi.fn() }));
vi.mock('../api', async original => ({ ...await original<typeof import('../api')>(), api: native }));
import { BuildPage } from './BuildPage';
import type { HandoffCheck } from './handoffState';
import { inspected, reviewedProject } from './testFixtures';
import { setLanguage } from '../i18n';

const FIT = 'Model fitting changed since this model was prepared. Open Prepare model and click Prepare model again before building or exporting a corrected scene.';
const PARTS = 'The moving-part choices changed since this model was prepared. Open Prepare model and click Prepare model again before building.';
const prepareHelp: ErrorHelp = { cause: 'A choice changed.', steps: ['Open Prepare model and click Prepare model again.'], action: { label: 'Open Prepare model', page: 'prepare' } };
const chineseHelp = { ...prepareHelp, action: { label: '打开“准备模型”', page: 'prepare' } };
const refused = (message: string, help: ErrorHelp | null = prepareHelp): HandoffCheck => ({ state: 'refused', error: { kind: 'validation', message, details: `Integrity check failed: ${message}`, help, translations: { 'zh-CN': { help: chineseHelp } } } });
const project = { ...reviewedProject, id: 'p1', preparation_report: 'C:\\work\\report.json', preparation_source: 'C:\\Models\\Character.blend' } as unknown as Project;
const changed = { ...project, vpk_number: 9 } as Project;
const base = { project, update: vi.fn(), report: inspected, fresh: true, prepared: null, original: null, busy: false, inspect: vi.fn(), prepare: vi.fn(), validateOriginal: vi.fn(), build: vi.fn(), result: null, install: vi.fn(), installed: null, go: vi.fn(), openHelp: vi.fn() };
const kept = { fresh: false, previous: { analyzed: project }, project: changed };
type Props = Partial<Parameters<typeof BuildPage>[0]>;
const row = (name = 'Replacement model') => screen.getByRole('rowheader', { name }).closest('tr')!;
const buildButton = () => screen.getByRole('button', { name: 'Build mod' });
/** The page with the check's answer in. */
async function shown(answer: HandoffCheck | Promise<HandoffCheck>, props: Props = {}) {
  native.preparationHandoffCheck.mockReturnValue(Promise.resolve(answer));
  const view = render(<BuildPage {...base} {...props}/>);
  await waitFor(() => expect(native.preparationHandoffCheck).toHaveBeenCalled());
  await act(async () => { await Promise.resolve(); });
  return view;
}
beforeEach(() => { vi.clearAllMocks(); });
afterEach(async () => { cleanup(); await act(() => setLanguage('en')); });

describe('A prepared model a build would refuse', () => {
  for (const [name, message] of [['a changed fit choice', FIT], ['changed moving parts', PARTS]]) {
    it(`blocks Build for ${name}, in the build's own words, in the row and in the list`, async () => {
      await shown(refused(message));
      expect(row()).toHaveClass('build-row-attention');
      expect(within(row()).getByText('Needs attention')).toBeInTheDocument();
      expect(within(row()).getByText(`Collection.dmx · ${message}`)).toHaveClass('validation-detail');
      const list = screen.getByRole('region', { name: 'Build decision' });
      expect(within(list).getByRole('heading', { name: '1 issue blocking build' })).toBeInTheDocument();
      expect(within(list).getByText(message)).toBeInTheDocument();
      expect(screen.getByRole('tab', { name: /^Project checklist/ })).toHaveTextContent('1 issue blocking build');
      expect(document.querySelector('.studio-action-bar')).toHaveTextContent('1 issue blocking build');
      expect(document.querySelector('#build-explanation')).toHaveTextContent('Resolve the items above before building.');
      expect(buildButton()).toBeDisabled();
      window.dispatchEvent(new Event('dmb-build-shortcut'));
      expect(base.build).not.toHaveBeenCalled();
      // Both buttons are the help's.
      const buttons = [within(list).getByRole('button', { name: 'Open Prepare model' }), within(row()).getByRole('button', { name: 'Open Prepare model replacement model' })];
      for (const button of buttons) { expect(button).toHaveClass('review-action'); expect(button).toHaveTextContent(/^Open Prepare model$/); fireEvent.click(button); }
      expect(base.openHelp.mock.calls).toEqual([['prepare'], ['prepare']]);
      expect(base.go).not.toHaveBeenCalled();
    });
  }
  it('blocks a project that changed since its analysis too, beside what is open on that list', async () => {
    await shown(refused(FIT), kept);
    expect(screen.getAllByRole('heading', { name: '1 of 1 left on the list from the last analysis' })).toHaveLength(1);
    const item = within(screen.getByRole('region', { name: 'Build decision' })).getByText(FIT).closest('li')!;
    expect(item).toHaveClass('review-item-open');
    expect(buildButton()).toBeDisabled();
    fireEvent.click(within(item).getByRole('button', { name: 'Open Prepare model' }));
    expect(base.openHelp).toHaveBeenCalledWith('prepare');
    cleanup();
    await shown(refused(FIT), { slots: { configured_slot: project.vpk_number, configured_slot_occupied: true, available_slot: 4, previous_outputs: [], occupied_slots: [], scanned_folders: [] } as Props['slots'] });
    expect(screen.getByRole('heading', { name: '2 issues blocking build' })).toBeInTheDocument();
  });
  it('counts beside Analyze for a project without an analysis', async () => {
    await shown(refused(FIT), { report: null, fresh: false });
    expect(screen.getByRole('heading', { name: '2 issues blocking build' })).toBeInTheDocument();
  });
  it('follows a help that opens another page, a tab of it included', async () => {
    await shown(refused(FIT, { ...prepareHelp, action: { label: 'Open Moving parts', page: 'physics:parts' } }));
    fireEvent.click(within(row()).getByRole('button', { name: 'Open Moving parts replacement model' }));
    fireEvent.click(screen.getByRole('button', { name: 'Open Moving parts' }));
    expect(base.openHelp.mock.calls).toEqual([['physics:parts'], ['physics:parts']]);
  });
  it('opens Prepare model when there is no help, or when the help opens the page it is on', async () => {
    for (const help of [null, { ...prepareHelp, action: null }, { ...prepareHelp, action: { label: 'Open Build & install', page: 'build' } }] as (ErrorHelp | null)[]) {
      await shown(refused('Something else.', help));
      expect(screen.queryByRole('button', { name: /^Open Build & install/ })).toBeNull();
      fireEvent.click(within(row()).getByRole('button', { name: 'Open Prepare model replacement model' }));
      expect(base.go).toHaveBeenLastCalledWith('prepare', undefined);
      fireEvent.click(screen.getByRole('button', { name: 'Open Prepare model' }));
      expect(base.go).toHaveBeenCalledTimes(2);
      cleanup(); vi.clearAllMocks();
    }
  });
  it('is drawn in Chinese, message and button', async () => {
    await act(() => setLanguage('zh-CN'));
    await shown(refused(FIT));
    const list = screen.getByRole('region', { name: '构建决定' });
    expect(within(list).getByText(/^此模型准备后，模型适配的选择已更改。/)).toBeInTheDocument();
    expect(within(list).getByRole('button', { name: '打开“准备模型”' })).toBeInTheDocument();
    expect(row('替换模型').querySelector('.validation-detail')!.textContent).toMatch(/^Collection\.dmx · 此模型准备后/);
    expect(document.body.textContent).not.toContain('Model fitting changed');
  });
});

describe('Coming back to the window while a build runs', () => {
  const entered = () => act(async () => { for (let i = 0; i < 2; i++) window.dispatchEvent(new Event('focus')); await new Promise(resolve => setTimeout(resolve, 400)); });
  it('asks nothing and changes nothing on Build & install; the answer is asked for once when the build has ended', async () => {
    const view = await shown({ state: 'passes' });
    expect(within(row()).getByText('Ready')).toBeInTheDocument();
    view.rerender(<BuildPage {...base} busy building/>);
    const page = view.container.innerHTML;
    native.preparationHandoffCheck.mockResolvedValue(refused(FIT));
    await entered();
    expect(native.preparationHandoffCheck).toHaveBeenCalledOnce();
    expect(view.container.innerHTML).toBe(page);
    expect(base.build).not.toHaveBeenCalled();
    view.rerender(<BuildPage {...base}/>);
    await waitFor(() => expect(within(row()).getByText('Needs attention')).toBeInTheDocument());
    await entered();
    expect(native.preparationHandoffCheck).toHaveBeenCalledTimes(3);
  });
});

describe('Before the check has answered', () => {
  const press = () => act(() => { window.dispatchEvent(new Event('dmb-build-shortcut')); });
  /** The page with its first check not answered yet, and the way to answer it. */
  function waiting(props: Props = {}) {
    const answers: ((check: HandoffCheck) => void)[] = [];
    native.preparationHandoffCheck.mockImplementation(() => new Promise<HandoffCheck>(resolve => { answers.push(resolve); }));
    const view = render(<BuildPage {...base} {...props}/>);
    return { view, answers, asked: (count: number) => waitFor(() => expect(answers).toHaveLength(count)), reply: (index: number, check: HandoffCheck) => act(async () => { answers[index](check); await Promise.resolve(); }) };
  }
  it('says Checking…, never Ready, and a click on Build mod does nothing', async () => {
    const page = waiting();
    for (let turn = 0; turn < 2; turn++) {
      expect(within(row()).getByText('Checking…')).toBeInTheDocument();
      expect(within(row()).queryByText('Ready')).toBeNull();
      expect(screen.getByRole('tab', { name: /^Project checklist/ })).toHaveTextContent('Checking…');
      expect(document.querySelector('.studio-action-bar')).toHaveTextContent('Checking…');
      expect(screen.queryByText('Ready to build')).toBeNull();
      expect(buildButton()).toBeDisabled();
      fireEvent.click(buildButton());
      await page.asked(1);
    }
    await page.reply(0, { state: 'passes' });
    expect(within(row()).getByText('Ready')).toBeInTheDocument();
    expect(buildButton()).toBeEnabled();
    expect(base.build).not.toHaveBeenCalled();
  });
  it('holds Ctrl+B until the answer: a refusal starts no build, then or later', async () => {
    const page = waiting(); press(); await page.asked(1);
    expect(base.build).not.toHaveBeenCalled();
    await page.reply(0, refused(FIT));
    expect(within(row()).getByText('Needs attention')).toBeInTheDocument();
    page.view.rerender(<BuildPage {...base} project={{ ...project }}/>);
    await page.asked(2); await page.reply(1, { state: 'passes' });
    expect(buildButton()).toBeEnabled();
    expect(base.build).not.toHaveBeenCalled();
  });
  it('holds Ctrl+B until the answer: a pass starts one build, also when it was pressed twice', async () => {
    const page = waiting(); press(); press(); await page.asked(1);
    expect(base.build).not.toHaveBeenCalled();
    await page.reply(0, { state: 'passes' });
    expect(base.build).toHaveBeenCalledOnce();
  });
  it('takes no answer about the project before its last change', async () => {
    const page = waiting(); await page.asked(1);
    page.view.rerender(<BuildPage {...base} project={{ ...project }}/>);
    press(); await page.reply(0, { state: 'passes' });
    expect(buildButton()).toBeDisabled();
    expect(base.build).not.toHaveBeenCalled();
    await page.asked(2); await page.reply(1, refused(FIT));
    expect(buildButton()).toBeDisabled();
    expect(base.build).not.toHaveBeenCalled();
  });
  it('keeps the last answer on the row while a change is checked, with Build mod off', async () => {
    const page = waiting(); await page.asked(1); await page.reply(0, { state: 'passes' });
    page.view.rerender(<BuildPage {...base} project={{ ...project }}/>);
    expect(within(row()).getByText('Ready')).toBeInTheDocument();
    expect(buildButton()).toBeDisabled();
    await page.asked(2); await page.reply(1, { state: 'passes' });
    expect(buildButton()).toBeEnabled();
  });
  it('leaves Build to its own check when this one fails', async () => {
    native.preparationHandoffCheck.mockRejectedValue(new Error('no answer'));
    render(<BuildPage {...base}/>); press();
    await waitFor(() => expect(base.build).toHaveBeenCalledOnce());
    expect(buildButton()).toBeEnabled();
  });
});

describe('A prepared model nothing is said about', () => {
  for (const [state, props] of [['a current analysis', {}], ['a project changed since', kept], ['no analysis', { report: null, fresh: false }]] as [string, Props][]) {
    it(`leaves the page as it is when the check passes or has nothing to say: ${state}`, async () => {
      native.preparationHandoffCheck.mockRejectedValue(new Error('no answer'));
      const failed = render(<BuildPage {...base} {...props}/>);
      await waitFor(() => expect(within(row()).queryByText('Checking…')).toBeNull());
      const before = failed.container.innerHTML.replace(/_r_\w+_/g, '');
      expect(row()).not.toHaveClass('build-row-attention');
      expect(within(row()).getByText('Collection.dmx')).toBeInTheDocument();
      expect(within(row()).getByRole('button')).toHaveTextContent('Change');
      cleanup();
      for (const answer of [{ state: 'passes' }, { state: 'nothing' }] as HandoffCheck[]) {
        const view = await shown(answer, props);
        expect(view.container.innerHTML.replace(/_r_\w+_/g, '')).toBe(before);
        cleanup();
      }
    });
  }
  it('builds when the check passes, and a refusal goes when a later answer passes', async () => {
    const view = await shown(refused(FIT));
    expect(buildButton()).toBeDisabled();
    native.preparationHandoffCheck.mockResolvedValue({ state: 'passes' });
    view.rerender(<BuildPage {...base} project={{ ...project, preparation_options: { ...project.preparation_options } }}/>);
    await waitFor(() => expect(buildButton()).toBeEnabled());
    expect(row()).not.toHaveClass('build-row-attention');
    fireEvent.click(buildButton());
    expect(base.build).toHaveBeenCalledOnce();
  });
  it('keeps the rows of a model not prepared yet and of an extras-only project', async () => {
    await shown({ state: 'nothing' }, { project: { ...project, dmx: '' } as Project, report: null, fresh: false });
    expect(within(row()).getByText('Character.blend · prepare it first')).toBeInTheDocument();
    expect(within(row()).getByRole('button')).toHaveTextContent('Prepare model');
    cleanup();
    await shown({ state: 'nothing' }, { project: { ...project, customization: { enabled: true, model_enabled: false } } as Project, report: null, fresh: false });
    expect(within(row()).getByText('Original model kept · extras only')).toBeInTheDocument();
    expect(within(row()).getByText('Not applicable')).toBeInTheDocument();
  });
});
