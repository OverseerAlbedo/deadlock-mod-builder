// Character & model when a build would refuse the prepared model: the Replacement model row says what Build & install says.
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { Project } from '../models';
const native = vi.hoisted(() => ({ preparationHandoffCheck: vi.fn(), heroProportions: vi.fn(), validateAssetPath: vi.fn() }));
vi.mock('../api', async original => ({ ...await original<typeof import('../api')>(), api: native }));
import { ProjectOverview } from './ProjectOverview';
import type { HandoffCheck } from '../build/handoffState';
import { inspected, reviewedProject } from '../build/testFixtures';
import { setLanguage } from '../i18n';

const FIT = 'Model fitting changed since this model was prepared. Open Prepare model and click Prepare model again before building or exporting a corrected scene.';
const help = { cause: 'A choice changed.', steps: [], action: { label: 'Open Prepare model', page: 'prepare' } };
const refused = (page = 'prepare'): HandoffCheck => ({ state: 'refused', error: { kind: 'validation', message: FIT, details: '', help: { ...help, action: { ...help.action, page } }, translations: { 'zh-CN': { help: { ...help, action: { label: '打开“准备模型”', page } } } } } });
const project = { ...reviewedProject, preparation_report: 'C:\\work\\report.json', preparation_source: 'C:\\Models\\Character.blend' } as unknown as Project;
const props = { report: inspected, fresh: true, disabled: false, update: vi.fn(), selectHero: vi.fn(), fail: vi.fn(), go: vi.fn(), openHelp: vi.fn(), loadOutfit: vi.fn(), saveOutfit: vi.fn(), chooseModel: vi.fn() };
const row = () => document.querySelectorAll<HTMLElement>('.readiness-row')[1];
const count = () => document.querySelector('.setup-progress .section-heading .muted')!.textContent!.match(/\d+/g)!.map(Number);
async function shown(check: HandoffCheck) {
  native.preparationHandoffCheck.mockResolvedValue(check);
  render(<ProjectOverview {...props} document={{ path: null, project }}/>);
  await waitFor(() => expect(native.preparationHandoffCheck).toHaveBeenCalledWith(project));
  await act(async () => { await Promise.resolve(); });
}
beforeEach(() => { vi.clearAllMocks(); native.heroProportions.mockResolvedValue(null); });
afterEach(async () => { cleanup(); await act(() => setLanguage('en')); });

it('reads ready, and counts, while a build would take the prepared model', async () => {
  await shown({ state: 'passes' });
  expect(row()).toHaveClass('tone-ready');
  expect(row()).toHaveTextContent('Collection.dmx');
  expect(row()).not.toHaveTextContent(FIT);
  expect(screen.getByText('Prepared and ready')).toBeInTheDocument();
  const [ready, all] = count();
  expect(ready).toBe(document.querySelectorAll('.readiness-row.tone-ready').length);
  cleanup();
  await shown(refused());
  expect(count()).toEqual([ready - 1, all]);
});
it('needs attention in the build\'s words when a build would refuse it, with the help\'s button', async () => {
  await shown(refused('physics:parts'));
  expect(row()).toHaveClass('tone-attention');
  expect(row()).toHaveTextContent(`Collection.dmx · ${FIT}`);
  expect(screen.queryByText('Prepared and ready')).toBeNull();
  expect(document.querySelector('.overview-model-state')).toHaveTextContent('Needs attention');
  expect(screen.queryByText('Your project is ready to build.')).toBeNull();
  expect(row()).toHaveClass('row-refused');
  fireEvent.click(screen.getByRole('button', { name: 'Open Prepare model replacement model' }));
  expect(props.openHelp).toHaveBeenCalledWith('physics:parts');
  expect(props.go).not.toHaveBeenCalled();
});
it('names Prepare model as the next step while it has to be prepared again', async () => {
  await shown(refused());
  const next = screen.getByRole('button', { name: 'Go to Prepare model →' });
  fireEvent.click(next);
  expect(props.go).toHaveBeenCalledWith('prepare', undefined);
});
it('says it in Chinese', async () => {
  await act(() => setLanguage('zh-CN'));
  await shown(refused());
  expect(row()).toHaveTextContent('Collection.dmx · 此模型准备后，模型适配的选择已更改。');
  expect(row().querySelector('button')).toHaveTextContent('打开“准备模型”');
  expect(document.querySelector('.overview-model-state')).toHaveTextContent('需要处理');
});
