// Build & install in the studio design: the box row, which panel each link of the page opens, and
// the explanations that fold in Short.
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { BuildPage } from './BuildPage';
import { inspected, reviewedProject } from './testFixtures';
import { revealSection } from '../components/workflowNavigation';
import { StudioModeProvider } from '../studio/Explanations';
import { setLanguage } from '../i18n';
// The prepared model is checked already (preparedRefusal.test.tsx has the wait for that check).
vi.mock('./handoffState', async original => ({ ...await original<typeof import('./handoffState')>(), useHandoffAnswer: () => ({ check: { state: 'passes' }, waiting: false, unknown: false }) }));

const base = {project: reviewedProject, update: vi.fn(), report: inspected, fresh: true, prepared: null, original: null, busy: false, inspect: vi.fn(), prepare: vi.fn(), validateOriginal: vi.fn(), build: vi.fn(), result: null, install: vi.fn(), installed: null, go: vi.fn()};
const boxes = () => within(screen.getByRole('tablist', {name: 'Build & install sections'}));
const panel = (id: string) => document.getElementById(`build-panel-${id}`)!;

describe('The box row of Build & install', () => {
  it('opens on the Project checklist, in three groups, with the tools as the quiet last group', () => {
    render(<BuildPage {...base}/>);
    const names = boxes().getAllByRole('tab').map(tab => tab.querySelector('.studio-place-title')!.textContent);
    expect(names).toEqual(['Project checklist', 'Customize build', 'Analysis details', 'Installed mods', 'Developer / compiler tools']);
    expect(boxes().getByRole('tab', {name: /^Project checklist/})).toHaveAttribute('aria-selected', 'true');
    expect(panel('checklist')).toBeVisible();
    expect(panel('installed')).not.toBeVisible();
    expect(boxes().getByRole('tab', {name: /^Installed mods/})).toHaveClass('in-quiet');
    expect(boxes().getByRole('tab', {name: /^Developer/})).toHaveClass('in-quiet');
    expect(boxes().getByRole('tab', {name: /^Project checklist/})).toHaveTextContent('Nothing blocks the build');
    // The checklist's own line names its state once; the box does not repeat it.
    expect(screen.getAllByText('Current analysis')).toHaveLength(1);
  });
  it('shows no Analysis details box before an analysis and no developer tools in Simple, and falls back to the checklist', () => {
    const view = render(<BuildPage {...base}/>);
    fireEvent.click(boxes().getByRole('tab', {name: /^Developer/}));
    expect(panel('developer')).toBeVisible();
    view.rerender(<BuildPage {...base} expert={false} report={null} fresh={false}/>);
    expect(boxes().queryByRole('tab', {name: /^Developer/})).toBeNull();
    expect(boxes().queryByRole('tab', {name: /^Analysis details/})).toBeNull();
    expect(boxes().getByRole('tab', {name: /^Project checklist/})).toHaveAttribute('aria-selected', 'true');
    expect(boxes().getByRole('tab', {name: /^Project checklist/})).toHaveTextContent('1 issue blocking build');
  });
  it('keeps Build mod and Re-analyze in the bottom bar whichever box is open', () => {
    render(<BuildPage {...base}/>);
    fireEvent.click(boxes().getByRole('tab', {name: /^Installed mods/}));
    expect(screen.getByRole('button', {name: 'Build mod'})).toBeEnabled();
    expect(screen.getByRole('button', {name: 'Re-analyze project'})).toBeEnabled();
    expect(screen.getByText('Ready to build', {exact: true}).closest('.studio-action-bar')).not.toBeNull();
  });
  it('titles the bottom bar with the running build while one runs, and returns to the page state after', () => {
    const view = render(<BuildPage {...base} busy building/>);
    expect(screen.getByText('Building the mod…', {exact: true}).closest('.studio-action-bar')).not.toBeNull();
    expect(screen.queryByText('Ready to build', {exact: true})).toBeNull();
    view.rerender(<BuildPage {...base}/>);
    expect(screen.queryByText('Building the mod…', {exact: true})).toBeNull();
    expect(screen.getByText('Ready to build', {exact: true}).closest('.studio-action-bar')).not.toBeNull();
  });
});

describe('Links of the page open the box that holds their place', () => {
  it('the analysis notes, Installed mods, Output settings and the last build', () => {
    const result = {prepared: null, compiled: true, vpk: 'C:\\Out\\pak09_dir.vpk', installed: null, manifest: null};
    render(<BuildPage {...base} report={{...inspected, needs_review: true, warnings: ['A note']}} result={result}/>);
    fireEvent.click(screen.getByRole('button', {name: 'View analysis notes'}));
    expect(panel('analysis')).toBeVisible();
    expect(document.getElementById('analysis-details')).toHaveAttribute('open');
    act(() => revealSection('installed-mods'));
    expect(panel('installed')).toBeVisible();
    act(() => revealSection('output-settings'));
    expect(panel('customize')).toBeVisible();
    // Check in game, in the head card, goes back to the last build on the checklist.
    fireEvent.click(within(screen.getByRole('status', {name: 'Last completed build'})).getByRole('button', {name: 'Check in game'}));
    expect(panel('checklist')).toBeVisible();
  });
});

describe('Explanations on Build & install', () => {
  it('repeats under the blocking items what to do about them', () => {
    render(<BuildPage {...base} report={null} fresh={false}/>);
    const note = document.querySelector('.build-blockers .build-blockers-note');
    expect(note).toHaveTextContent('Resolve the items above before building.');
  });
  it('folds the explanations behind a "?" in Short and keeps the decision line and the notes', () => {
    localStorage.setItem('dmb.explanations', 'short');
    try {
      render(<StudioModeProvider expert><BuildPage {...base} report={null} fresh={false}/></StudioModeProvider>);
      expect(screen.getByRole('radiogroup', {name: 'Explanations'})).toBeInTheDocument();
      expect(screen.queryByText(/The game’s addons folder is checked again every time the slot changes/)).toBeNull();
      expect(screen.queryByText(/Every VPK in the game's addons folder/)).toBeNull();
      expect(screen.getByText('Analyze the project to check compatibility, materials and mappings.')).toBeInTheDocument();
      expect(document.getElementById('build-explanation')).toHaveTextContent('Resolve the items above before building.');
    } finally { localStorage.setItem('dmb.explanations', 'full'); }
  });
  it('ends a line with its "?" in Short: the developer sections’ headings and the slot line', () => {
    localStorage.setItem('dmb.explanations', 'short');
    try {
      render(<StudioModeProvider expert><BuildPage {...base}/></StudioModeProvider>);
      for (const name of ['Compiler preparation', 'Original model test', 'Install an existing VPK']) {
        const heading = screen.getByRole('heading', {name, hidden: true}).closest('.section-heading') as HTMLElement;
        expect(within(heading).getByRole('button', {name, hidden: true})).toHaveClass('studio-explain-button');
      }
      expect(screen.getByRole('button', {name: 'VPK slot', hidden: true}).closest('.row')).toHaveTextContent(/pak\d\d_dir\.vpk/);
    } finally { localStorage.setItem('dmb.explanations', 'full'); }
  });
  it('keeps the developer sections’ explanations under their headings in Full', () => {
    render(<StudioModeProvider expert><BuildPage {...base}/></StudioModeProvider>);
    const text = screen.getByText('Preparation writes compiler sources without compiling, packaging or installing.');
    expect(text.closest('.section-heading')).toBeNull();
    expect(screen.queryByRole('button', {name: 'Compiler preparation', hidden: true})).toBeNull();
  });
  it('names the boxes and groups in Chinese', async () => {
    await act(() => setLanguage('zh-CN'));
    try {
      render(<BuildPage {...base}/>);
      const row = within(screen.getByRole('tablist', {name: '构建与安装的各部分'}));
      expect(row.getByRole('tab', {name: /^项目检查清单/})).toHaveTextContent('没有阻止构建的问题');
      expect(document.querySelector('.build-places')).toHaveTextContent('本次构建');
      expect(document.querySelector('.build-places')).toHaveTextContent('游戏与工具');
      expect(document.querySelector('.build-places')).toHaveTextContent('自动找到');
    } finally { await act(() => setLanguage('en')); }
  });
});
