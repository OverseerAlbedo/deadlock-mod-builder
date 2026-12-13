import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import type { TimingReport, TimingStep } from '../models';
import { TimingsPage, type TimingsView } from './TimingsPage';

const at = (seconds: number) => new Date(Date.UTC(2026, 11, 5, 14, 0, 0) + seconds * 1000).toISOString().replace('Z', '000Z');
function timed(id: string, name: string, from: number, length: number, extra: Partial<TimingStep> = {}): TimingStep {
  return {id, name, parent_id: null, status: 'succeeded', started_utc: at(from), finished_utc: at(from + length), inclusive_ns: length * 1e9, exclusive_ns: length * 1e9, error: null, reason: null, ...extra};
}
const run = (steps: TimingStep[], total: number, extra: Partial<TimingReport> = {}): TimingReport =>
  ({schema_version: 1, operation: 'Build project', run_id: 'run-1', started_utc: at(0), finished_utc: at(total), status: 'succeeded', total_ns: total * 1e9, steps, events: [], ...extra});
const build = run([
  timed('a', 'Save project before build', 0, 0.24),
  timed('b', 'Analyze replacement', 0.5, 53.1, {exclusive_ns: 28e9}),
  timed('b1', "Find the hero's own pieces", 25, 12.7, {parent_id: 'b'}),
  timed('b2', 'Split oversized meshes', 50, 0, {parent_id: 'b', status: 'skipped', reason: 'No selected mesh requires subdivision'}),
  timed('c', 'Prepare model and materials', 54, 29.8),
  timed('d', 'Build materials', 105, 145.6, {exclusive_ns: 0.06e9}),
  timed('d1', 'Build material: models/heroes_wip/my_mod/materials/prepared/body', 105, 12.3, {parent_id: 'd', exclusive_ns: 0.02e9}),
  timed('d1a', 'Run resource compiler', 106, 2, {parent_id: 'd1'}),
  timed('d2', 'Build material: models/heroes_wip/my_mod/materials/prepared/hair', 118, 4, {parent_id: 'd'}),
  timed('e', 'Compile model with selected toolset', 251, 34.3),
  timed('f', 'Freeze and verify package snapshot', 327, 26.2),
  timed('g', 'Install', 390, 0, {status: 'skipped', reason: 'Installation is disabled'}),
  timed('h', 'Save final project state', 420.9, 0.3),
], 421.2);

/** The page with its view held by the caller, as App holds it. */
function Page({report, start = 'summary'}: {report: TimingReport | null; start?: TimingsView}) {
  const [view, setView] = useState<TimingsView>(start);
  return <TimingsPage report={report} openReport={() => {}} busy={false} view={view} onView={setView} />;
}
afterEach(async () => { cleanup(); await act(() => setLanguage('en')); });

describe('Step timings: Summary and Full list', () => {
  it('opens in Summary; the switch shows the full list and back', () => {
    render(<Page report={build} />);
    const views = screen.getByRole('radiogroup', {name: 'Step timings view'});
    expect(within(views).getByRole('radio', {name: 'Summary'})).toHaveAttribute('aria-checked', 'true');
    expect(screen.queryByRole('table')).not.toBeInTheDocument();
    expect(screen.getByTestId('summary-total')).toHaveTextContent('7m 1.2s');
    fireEvent.click(within(views).getByRole('radio', {name: 'Full list'}));
    expect(screen.getByRole('columnheader', {name: 'Own work'})).toBeInTheDocument();
    expect(screen.getByTestId('total-duration')).toHaveTextContent('7m 1.2s');
    fireEvent.click(screen.getByRole('radio', {name: 'Summary'}));
    expect(screen.queryByRole('table')).not.toBeInTheDocument();
  });

  it('keeps the chosen view when the report refreshes', () => {
    const {rerender} = render(<Page report={build} start="full" />);
    rerender(<Page report={{...build, run_id: 'run-2'}} start="full" />);
    expect(screen.getByRole('radio', {name: 'Full list'})).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByRole('table')).toBeInTheDocument();
  });

  it('shows the phases with their times, the time not measured and the five slowest steps', () => {
    render(<Page report={build} />);
    const legend = screen.getByRole('list', {name: 'Where the time went'});
    expect(within(legend).getByText('Analyze').closest('li')).toHaveTextContent('53.3 s');
    expect(within(legend).getByText('Compile').closest('li')).toHaveTextContent('2m 59.9s');
    expect(within(legend).getByText('Not measured').closest('li')).toHaveTextContent(/\d/);
    const slowest = within(screen.getByRole('region', {name: 'Slowest steps'})).getAllByRole('listitem');
    expect(slowest).toHaveLength(5);
    expect(slowest[0]).toHaveTextContent('Build materials');
    expect(slowest[0]).toHaveTextContent('2m 25.6s');
    expect(slowest[0]).toHaveTextContent('Slowest inside: Build material: body 12.3 s');
    expect(slowest[1]).toHaveTextContent("Slowest inside: Find the hero's own pieces 12.7 s");
  });

  it('opens a folded step in place with its sub-steps, own work and skipped reason', () => {
    render(<Page report={build} />);
    const phases = screen.getByRole('region', {name: 'Every step, by phase'});
    fireEvent.click(within(phases).getByRole('button', {name: /Analyze/}));
    const step = within(phases).getByRole('button', {name: /Analyze replacement/});
    expect(step).toHaveAttribute('aria-expanded', 'false');
    fireEvent.click(step);
    expect(step).toHaveAttribute('aria-expanded', 'true');
    expect(within(phases).getByText('Own work 28.0 s')).toBeInTheDocument();
    expect(within(phases).getByText("Find the hero's own pieces")).toBeInTheDocument();
    expect(within(phases).getByText('No selected mesh requires subdivision')).toBeInTheDocument();
    expect(within(phases).getAllByText(/Skipped/).length).toBeGreaterThan(0);
  });

  it('keeps open steps open while a run refreshes, and says what is not final', () => {
    const going = run([timed('a', 'Build materials', 0, 3), timed('a1', 'Build material: …/body', 0, 3, {parent_id: 'a'}), timed('b', 'Compile model', 3, 1, {status: 'running', finished_utc: null})], 4, {status: 'running', finished_utc: null});
    const {rerender} = render(<Page report={going} />);
    expect(screen.getByTestId('summary-total')).toHaveTextContent('so far');
    const phases = screen.getByRole('region', {name: 'Every step, by phase'});
    fireEvent.click(within(phases).getByRole('button', {name: /Compile/}));
    fireEvent.click(within(phases).getByRole('button', {name: /Build materials/}));
    rerender(<Page report={{...going, total_ns: 5e9, steps: going.steps.map(step => step.id === 'b' ? {...step, inclusive_ns: 2e9} : step)}} />);
    expect(within(phases).getByRole('button', {name: /Build materials/})).toHaveAttribute('aria-expanded', 'true');
    expect(within(phases).getByText('Build material: body')).toBeInTheDocument();
    expect(screen.getByTestId('summary-total')).toHaveTextContent('5.0 s so far');
  });

  it('shows a failed step without opening anything, its error one click away', () => {
    const failed = run([timed('a', 'Build materials', 0, 3), timed('a1', 'Run resource compiler', 1, 2, {parent_id: 'a', status: 'failed', error: 'The compiler stopped: exit code 3'}), timed('a2', 'Compile model', 3, 1, {status: 'cancelled'})], 4, {status: 'failed'});
    render(<Page report={failed} />);
    const stopped = screen.getByRole('region', {name: 'Where it stopped'});
    expect(stopped).toHaveTextContent('Run resource compiler');
    expect(stopped).toHaveTextContent('Failed');
    expect(stopped).toHaveTextContent('Compile model');
    fireEvent.click(within(stopped).getAllByText('Error details')[0]);
    expect(within(stopped).getByText('The compiler stopped: exit code 3')).toBeVisible();
  });

  it('shows a cached step and a report with one phase only', () => {
    render(<Page report={run([timed('a', 'Read preview DMX', 0, 1), timed('b', 'Encode preview buffers', 1, 0.5, {status: 'cached', reason: 'Inputs unchanged'})], 1.5, {operation: 'Load model preview'})} />);
    const legend = screen.getByRole('list', {name: 'Where the time went'});
    expect(within(legend).getAllByRole('listitem').map(item => item.textContent)).toEqual(['Preview1.5 s']);
    const phases = screen.getByRole('region', {name: 'Every step, by phase'});
    fireEvent.click(within(phases).getByRole('button', {name: /Preview/}));
    expect(within(phases).getByText(/Cached/)).toBeInTheDocument();
    expect(within(phases).getByText('Inputs unchanged')).toBeInTheDocument();
  });

  it('says so for a report without steps, and for an old report without start times', () => {
    const {rerender} = render(<Page report={run([], 2)} />);
    expect(screen.getByText('No steps were recorded in this report.')).toBeInTheDocument();
    rerender(<Page report={run([{...timed('a', 'Compile model', 0, 4), started_utc: undefined as unknown as string, finished_utc: null}], 5)} />);
    expect(screen.getByText(/has no start times/)).toBeInTheDocument();
    expect(screen.queryByRole('list', {name: 'Where the time went'})).not.toBeInTheDocument();
    expect(within(screen.getByRole('region', {name: 'Slowest steps'})).getByText('4.0 s')).toBeInTheDocument();
  });

  it('a filter that matches only a sub-step shows it under its opened parent', () => {
    render(<Page report={build} />);
    const phases = screen.getByRole('region', {name: 'Every step, by phase'});
    fireEvent.change(within(phases).getByRole('textbox', {name: 'Filter timing steps'}), {target: {value: 'resource compiler'}});
    expect(within(phases).getByRole('button', {name: /Build materials/})).toHaveAttribute('aria-expanded', 'true');
    expect(within(phases).getByText('Run resource compiler')).toBeInTheDocument();
    expect(within(phases).queryByText('Analyze replacement')).not.toBeInTheDocument();
    expect(within(phases).queryByText(/hair/)).not.toBeInTheDocument();
    fireEvent.change(within(phases).getByRole('textbox', {name: 'Filter timing steps'}), {target: {value: 'nothing like this'}});
    expect(within(phases).getByText('No matching steps.')).toBeInTheDocument();
  });

  it('leaves out a bar label that does not fit its piece', () => {
    Object.defineProperty(HTMLElement.prototype, 'scrollWidth', {configurable: true, get() { return this.textContent?.includes('Package') ? 120 : 10; }});
    Object.defineProperty(HTMLElement.prototype, 'clientWidth', {configurable: true, get() { return 60; }});
    try {
      const {container} = render(<Page report={build} />);
      const label = (phase: string) => [...container.querySelectorAll<HTMLElement>('.timings-bar > span')].find(piece => piece.title === phase)!.querySelector('b');
      expect(label('Package & install')).not.toBeVisible();
      expect(label('Compile')).toBeVisible();
    } finally {
      // Measured sizes come from Element; these stand-ins on HTMLElement are taken away again.
      delete (HTMLElement.prototype as {scrollWidth?: number}).scrollWidth;
      delete (HTMLElement.prototype as {clientWidth?: number}).clientWidth;
    }
  });

  it('gives each phase in the legend and the phase rows the time the bar gives it, which adds up to the total', () => {
    render(<Page report={build} />);
    const legend = screen.getByRole('list', {name: 'Where the time went'});
    expect(within(legend).getByText('Analyze').closest('li')).toHaveTextContent('53.3 s');
    const phases = screen.getByRole('region', {name: 'Every step, by phase'});
    expect(within(phases).getByRole('button', {name: /Compile/})).toHaveTextContent('2m 59.9s');
  });

  it('says how many of a phase\'s steps a filter shows', () => {
    render(<Page report={build} />);
    const phases = screen.getByRole('region', {name: 'Every step, by phase'});
    fireEvent.change(within(phases).getByRole('textbox', {name: 'Filter timing steps'}), {target: {value: 'resource compiler'}});
    expect(within(phases).getByRole('button', {name: /Compile/})).toHaveTextContent('1 of 2 steps');
  });

  it('shows a cancelled chain once: the innermost step, its parents as its path, one Error details', () => {
    const cancelled = run([
      timed('a', 'Compile model with selected toolset', 0, 5, {status: 'cancelled', error: 'Operation cancelled.'}),
      timed('b', 'Prepare model compiler and ModelDoc', 0, 5, {parent_id: 'a', status: 'cancelled', error: 'Operation cancelled.'}),
      timed('c', 'Run ModelDoc format probe', 4, 1, {parent_id: 'b', status: 'cancelled', error: 'Operation cancelled.'}),
    ], 5, {status: 'cancelled'});
    render(<Page report={cancelled} />);
    const stopped = screen.getByRole('region', {name: 'Where it stopped'});
    expect(within(stopped).getAllByText('Error details')).toHaveLength(1);
    expect(within(stopped).getAllByText(/Cancelled/)).toHaveLength(1);
    expect(stopped).toHaveTextContent('Run ModelDoc format probe');
    expect(stopped).toHaveTextContent('Compile model with selected toolset › Prepare model compiler and ModelDoc');
  });

  it('lists ended steps among the slowest, whatever their result, and shows a result that is not success', () => {
    render(<Page report={run([timed('a', 'Build materials', 0, 3), timed('b', 'Compile model', 3, 9, {status: 'cancelled'})], 12, {status: 'cancelled'})} />);
    const slowest = within(screen.getByRole('region', {name: 'Slowest steps'})).getAllByRole('listitem');
    expect(slowest[0]).toHaveTextContent('Compile model');
    expect(slowest[0]).toHaveTextContent('Cancelled');
    expect(slowest[1]).not.toHaveTextContent('Succeeded');
  });

  it('does not offer to open a step with no steps inside, and counts one step as one', () => {
    render(<Page report={run([timed('a', 'Compile model', 0, 4)], 4)} />);
    expect(screen.getByText('1 recorded step, 0 skipped')).toBeInTheDocument();
    const phases = screen.getByRole('region', {name: 'Every step, by phase'});
    fireEvent.click(within(phases).getByRole('button', {name: /Compile/}));
    expect(within(phases).getByText('Compile model')).toBeInTheDocument();
    expect(within(phases).queryByRole('button', {name: /Compile model/})).not.toBeInTheDocument();
    expect(within(phases).queryByText(/Own work/)).not.toBeInTheDocument();
  });

  it('reads in Chinese', async () => {
    await act(() => setLanguage('zh-CN'));
    render(<Page report={build} />);
    expect(screen.getByRole('radio', {name: '摘要'})).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByRole('radio', {name: '完整列表'})).toBeInTheDocument();
    expect(screen.getByRole('region', {name: '最慢的步骤'})).toBeInTheDocument();
    expect(screen.getByRole('list', {name: '时间花在哪里'})).toHaveTextContent('分析');
  });
});

describe('Step timings: earlier runs', () => {
  const prepare = run([timed('p', 'Prepare model and materials', 0, 80)], 80, {operation: 'Prepare character model', run_id: 'run-0', started_utc: at(-600), finished_utc: at(-520)});
  const failed = run([timed('x', 'Compile model with selected toolset', 0, 5, {status: 'failed', error: 'compiler stopped'})], 5, {run_id: 'run-old', started_utc: at(-1200), finished_utc: at(-1195), status: 'failed'});
  const kept = (report: TimingReport) => ({run_id: report.run_id, operation: report.operation, started_utc: report.started_utc, status: report.status, total_ns: report.total_ns});
  const saved = new Map([prepare, failed, build].map(report => [report.run_id, report]));
  const loadRun = (id: string) => saved.has(id) ? Promise.resolve(saved.get(id)!) : Promise.reject(new Error('gone'));
  function Runs({report, runs, failures = []}: {report: TimingReport | null; runs: TimingReport[]; failures?: unknown[]}) {
    const [view, setView] = useState<TimingsView>('summary');
    return <TimingsPage report={report} openReport={() => {}} busy={false} view={view} onView={setView} runs={runs.map(kept)} loadRun={loadRun} onLoadFailure={cause => failures.push(cause)} />;
  }
  const label = (report: TimingReport) => `${new Date(report.started_utc).toLocaleString('en-US')} · ${report.operation}`;
  const picker = () => screen.getByRole('combobox', {name: 'Run'});

  it('lists the latest run first, then the kept runs newest first, by date, time and kind of run', () => {
    render(<Runs report={build} runs={[build, prepare, failed]} />);
    expect([...picker().querySelectorAll('option')].map(option => option.textContent)).toEqual([label(build), label(prepare), label(failed)]);
    expect(picker()).toHaveValue('');
  });

  it('shows a chosen run in Summary and in the full list, and keeps it while the latest run refreshes', async () => {
    const {rerender} = render(<Runs report={build} runs={[build, prepare]} />);
    await act(async () => { fireEvent.change(picker(), {target: {value: 'run-0'}}); });
    expect(screen.getByText('Prepare character model · Total elapsed')).toBeInTheDocument();
    expect(screen.getByTestId('summary-total')).toHaveTextContent('1m 20.0s');
    rerender(<Runs report={{...build, total_ns: 422e9}} runs={[build, prepare]} />);
    expect(picker()).toHaveValue('run-0');
    fireEvent.click(screen.getByRole('radio', {name: 'Full list'}));
    expect(screen.getByText('Prepare character model')).toBeInTheDocument();
    expect(picker()).toHaveValue('run-0');
    fireEvent.change(picker(), {target: {value: ''}});
    expect(screen.getByText('Build project')).toBeInTheDocument();
  });

  it('opens a chosen run with its own steps folded, and shows its failure', async () => {
    render(<Runs report={build} runs={[build, failed]} />);
    fireEvent.click(screen.getByRole('button', {name: /Compile/}));
    await act(async () => { fireEvent.change(picker(), {target: {value: 'run-old'}}); });
    expect(screen.getByRole('region', {name: 'Where it stopped'})).toHaveTextContent('Compile model with selected toolset');
    expect(screen.getByRole('button', {name: /Compile/})).toHaveAttribute('aria-expanded', 'false');
  });

  it('shows the newest kept run when there is no latest run, also when it is the only one', async () => {
    await act(async () => { render(<Runs report={null} runs={[prepare]} />); });
    expect(screen.getByText('Prepare character model · Total elapsed')).toBeInTheDocument();
    expect([...picker().querySelectorAll('option')].map(option => option.textContent)).toEqual([label(prepare)]);
  });

  it('shows an opened report file first, without a kept run of its own, and says when a kept run cannot be read', async () => {
    const opened = {...build, run_id: 'from-a-file'};
    const failures: unknown[] = [];
    const {rerender} = render(<Runs report={opened} runs={[prepare]} failures={failures} />);
    expect([...picker().querySelectorAll('option')].map(option => option.value)).toEqual(['', 'run-0']);
    rerender(<Runs report={opened} runs={[prepare, {...failed, run_id: 'run-gone'}]} failures={failures} />);
    await act(async () => { fireEvent.change(picker(), {target: {value: 'run-gone'}}); });
    expect(failures).toHaveLength(1);
    expect(screen.getByText('Build project · Total elapsed')).toBeInTheDocument();
  });

  it('has no picker without a run', () => {
    render(<Runs report={null} runs={[]} />);
    expect(screen.queryByRole('combobox', {name: 'Run'})).not.toBeInTheDocument();
  });

  it('reads the picker in Chinese', async () => {
    await act(() => setLanguage('zh-CN'));
    render(<Runs report={build} runs={[build, prepare]} />);
    expect(screen.getByRole('combobox', {name: '运行'}).querySelectorAll('option')[0]).toHaveTextContent(`${new Date(build.started_utc).toLocaleString('zh-CN')} · 构建项目`);
    expect(screen.getByRole('combobox', {name: '运行'}).querySelectorAll('option')[1]).toHaveTextContent(`${new Date(prepare.started_utc).toLocaleString('zh-CN')} · 准备角色模型`);
    await act(async () => { fireEvent.change(screen.getByRole('combobox', {name: '运行'}), {target: {value: 'run-0'}}); });
    expect(screen.getByText('准备角色模型 · 总耗时')).toBeInTheDocument();
  });
});
