// Character & model, Step timings and Logs in the studio frame: where the pieces sit, Short folding only
// explanations, and the new card label in Chinese.
import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { setLanguage } from '../i18n';
import { EXPLANATIONS_KEY, StudioModeProvider } from '../studio/Explanations';
import { ProjectOverview } from './ProjectOverview';
import { TimingsPage } from './TimingsPage';
import { LogView } from './LogView';
import { reviewedProject } from '../build/testFixtures';
import type { Project, TimingReport } from '../models';

const native = vi.hoisted(() => ({ heroes: vi.fn(), heroProportions: vi.fn(), validateAssetPath: vi.fn() }));
vi.mock('../api', async original => ({ ...await original<typeof import('../api')>(), api: native }));
beforeEach(() => { native.heroes.mockResolvedValue([]); native.heroProportions.mockResolvedValue(null); });
afterEach(async () => { cleanup(); localStorage.setItem(EXPLANATIONS_KEY, 'full'); await act(() => setLanguage('en')); });

const props = { report: null, fresh: false, disabled: false, update: vi.fn(), selectHero: vi.fn(), fail: vi.fn(), go: vi.fn(), loadOutfit: vi.fn(), saveOutfit: vi.fn(), chooseModel: vi.fn() };
const noHero = { ...reviewedProject, original_model: '', dmx: '', preparation_source: '' } as unknown as Project;
const gunHint = 'Only if your gun is in a separate file. A file with two guns gives one for each hand.';

describe('Character & model in the studio frame', () => {
  it('numbers the three cards and puts the next step in the bar at the foot, a child of the page root', () => {
    const { container } = render(<ProjectOverview {...props} document={{ path: null, project: noHero }} />);
    expect([...container.querySelectorAll('.overview-identity > div > .eyebrow')].map(label => label.textContent)).toEqual(['1Hero to replace', '2Your model', '3Project']);
    const next = screen.getByRole('region', { name: 'Next step' });
    // The bar itself is the root's last child (no section around it), so it can stick along the whole page.
    expect(next).toHaveClass('studio-action-bar', 'at-foot');
    expect(next.parentElement).toBe(container.querySelector('.project-studio'));
    expect(container.querySelector('.project-studio')!.lastElementChild).toBe(next);
  });

  it('in Short folds the gun explanation but never the note to choose the hero first', () => {
    localStorage.setItem(EXPLANATIONS_KEY, 'short');
    render(<StudioModeProvider expert><ProjectOverview {...props} document={{ path: null, project: noHero }} /></StudioModeProvider>);
    expect(screen.getByText('Choose the hero first.')).toBeVisible();
    expect(screen.queryByText(gunHint)).toBeNull();
    expect(screen.getByRole('button', { name: 'Gun from another file (optional)' })).toBeInTheDocument();
  });

  it('in Short ends the presets title with its "?", which opens the explanation and not the fold', () => {
    localStorage.setItem(EXPLANATIONS_KEY, 'short');
    const { container } = render(<StudioModeProvider expert><ProjectOverview {...props} document={{ path: null, project: noHero }} /></StudioModeProvider>);
    const fold = container.querySelector<HTMLDetailsElement>('.preset-menu')!, mark = within(fold).getByText('?');
    expect(mark.closest('summary')).toBe(fold.querySelector('summary'));
    fireEvent.click(mark);
    expect(screen.getByRole('note')).toHaveTextContent('Reuse saved customization choices.');
    expect(fold.open).toBe(false);
  });

  it('shows the gun explanation in Full', () => {
    render(<StudioModeProvider expert={false}><ProjectOverview {...props} document={{ path: null, project: noHero }} /></StudioModeProvider>);
    expect(screen.getByText(gunHint)).toBeVisible();
  });

  it('names the third card in Chinese', async () => {
    await act(() => setLanguage('zh-CN'));
    const { container } = render(<ProjectOverview {...props} document={{ path: null, project: noHero }} />);
    expect(container.querySelectorAll('.overview-identity > div > .eyebrow')[2]).toHaveTextContent('3项目');
  });
});

describe('Step timings and Logs in the studio frame', () => {
  const report: TimingReport = { schema_version: 1, operation: 'Build project', run_id: 'run-1', started_utc: '2026-01-01T14:00:00Z', finished_utc: '2026-01-01T14:00:02Z', status: 'succeeded', total_ns: 2e9, steps: [], events: [] };
  it('keeps the Summary / Full list switch in the head card and Open timing report… in the bar', () => {
    const { container } = render(<TimingsPage report={report} openReport={() => {}} busy={false} view="summary" onView={() => {}} />);
    expect(container.querySelector('.studio-head-card')).toContainElement(screen.getByRole('radiogroup', { name: 'Step timings view' }));
    expect(within(container.querySelector<HTMLElement>('.studio-action-bar')!).getByRole('button', { name: 'Open timing report…' })).toHaveClass('primary');
  });

  it('puts Copy session log (boxed) and Save complete log… (main) in the bar under the log', () => {
    const { container } = render(<LogView entries={[]} copy={() => {}} save={() => {}} busy={false} />);
    const bar = within(container.querySelector<HTMLElement>('.studio-action-bar')!);
    expect(bar.getByRole('button', { name: 'Copy session log' })).toHaveClass('studio-action-box');
    expect(bar.getByRole('button', { name: 'Save complete log…' })).toHaveClass('primary');
    expect(container.querySelector('.log-panel')!.compareDocumentPosition(container.querySelector('.studio-action-bar')!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it('draws the bar’s state mark only where it says something', () => {
    const logs = render(<LogView entries={[]} copy={() => {}} save={() => {}} busy={false} />);
    expect(logs.container.querySelector('.studio-action-mark')).toBeNull();
    logs.unmount();
    const empty = render(<TimingsPage report={null} openReport={() => {}} busy={false} view="summary" onView={() => {}} />);
    expect(empty.container.querySelector('.studio-action-mark')).toBeNull();
    empty.unmount();
    const done = render(<TimingsPage report={report} openReport={() => {}} busy={false} view="summary" onView={() => {}} />);
    expect(done.container.querySelector('.studio-action-mark')).toHaveTextContent('✓');
  });
});
