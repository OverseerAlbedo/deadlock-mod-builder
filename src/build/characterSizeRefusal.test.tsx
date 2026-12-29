// A Character size changed after the conversion: Build & install and Character & model follow the saved-model check's answer.
import { act, cleanup, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { Project } from '../models';
const native = vi.hoisted(() => ({ preparationHandoffCheck: vi.fn(), heroProportions: vi.fn(), validateAssetPath: vi.fn() }));
vi.mock('../api', async original => ({ ...await original<typeof import('../api')>(), api: native }));
import { BuildPage } from './BuildPage';
import { ProjectOverview } from '../components/ProjectOverview';
import type { HandoffCheck } from './handoffState';
import { inspected, reviewedProject } from './testFixtures';

const FIT = 'Model fitting changed since this model was prepared. Open Prepare model and click Prepare model again before building or exporting a corrected scene.';
const prepared = { ...reviewedProject, id: 'p1', preparation_report: 'C:\\work\\report.json', preparation_source: 'C:\\Models\\Character.blend' } as unknown as Project;
const sized = (size?: number) => ({ ...prepared, preparation_options: { ...prepared.preparation_options, fit_mode: 'preserve_proportions', fit_character_size: size } }) as Project;
/** The backend's answer for a model prepared at the automatic size (absent and 100 are the same choice there). */
const answer = (project: Project): HandoffCheck => (project.preparation_options?.fit_character_size ?? 100) === 100 ? { state: 'passes' }
  : { state: 'refused', error: { kind: 'validation', message: FIT, details: '', help: { cause: 'A choice changed.', steps: [], action: { label: 'Open Prepare model', page: 'prepare' } } } };
const build = { update: vi.fn(), report: inspected, fresh: true, prepared: null, original: null, busy: false, inspect: vi.fn(), prepare: vi.fn(), validateOriginal: vi.fn(), build: vi.fn(), result: null, install: vi.fn(), installed: null, go: vi.fn(), openHelp: vi.fn() };
const overview = { report: inspected, fresh: true, disabled: false, update: vi.fn(), selectHero: vi.fn(), fail: vi.fn(), go: vi.fn(), openHelp: vi.fn(), loadOutfit: vi.fn(), saveOutfit: vi.fn(), chooseModel: vi.fn() };
beforeEach(() => { vi.clearAllMocks(); native.heroProportions.mockResolvedValue(null); native.preparationHandoffCheck.mockImplementation(async (project: Project) => answer(project)); });
afterEach(cleanup);

const pages: [string, (project: Project) => React.ReactElement, () => HTMLElement, (row: HTMLElement) => void, (row: HTMLElement) => void][] = [
  ['Build & install', project => <BuildPage {...build} project={project}/>, () => screen.getByRole('rowheader', { name: 'Replacement model' }).closest('tr')!,
    row => { expect(within(row).getByText('Ready')).toBeInTheDocument(); expect(screen.getByRole('button', { name: 'Build mod' })).toBeEnabled(); },
    row => { expect(within(row).getByText('Needs attention')).toBeInTheDocument(); expect(screen.getByRole('button', { name: 'Build mod' })).toBeDisabled(); }],
  ['Character & model', project => <ProjectOverview {...overview} document={{ path: null, project }}/>, () => document.querySelectorAll<HTMLElement>('.readiness-row')[1],
    row => expect(row).toHaveClass('tone-ready'), row => expect(row).toHaveClass('tone-attention')],
];
it.each(pages)('%s asks about the changed size, shows the refusal, and is ready again at the prepared size', async (_, page, row, ready, attention) => {
  const view = render(page(sized()));
  await waitFor(() => ready(row()));
  expect(row()).not.toHaveTextContent(FIT);
  view.rerender(page(sized(110)));
  await waitFor(() => attention(row()));
  expect(native.preparationHandoffCheck.mock.lastCall![0].preparation_options).toMatchObject({ fit_character_size: 110 });
  expect(row()).toHaveTextContent(FIT);
  await act(async () => view.rerender(page(sized(100))));
  await waitFor(() => ready(row()));
  expect(row()).not.toHaveTextContent(FIT);
});
