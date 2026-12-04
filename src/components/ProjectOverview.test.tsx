import { act, cleanup, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ProjectOverview, ProportionNotice } from './ProjectOverview';
import { MIRROR_KEY, setLanguage, t } from '../i18n';
import { inspected, reviewedProject } from '../build/testFixtures';
import type { HeroProportions } from '../api';

const native = vi.hoisted(() => ({ heroes: vi.fn(), heroProportions: vi.fn(), validateAssetPath: vi.fn() }));
vi.mock('../api', async original => ({ ...await original<typeof import('../api')>(), api: native }));
beforeEach(() => { vi.clearAllMocks(); native.heroes.mockResolvedValue([]); native.heroProportions.mockResolvedValue(null); });

describe('Character & model with an analysis that is not current', () => {
  // Build & install keeps the last analysis as a working list; this page does not
  // and reads a report that is not current as no analysis, as before.
  it('shows the same next step and progress as without a report', () => {
    const props = { fresh: false, disabled: false, update: vi.fn(), selectHero: vi.fn(), fail: vi.fn(), go: vi.fn(), loadOutfit: vi.fn(), saveOutfit: vi.fn() };
    const project = { ...reviewedProject, name: 'Renamed', preparation_source: '' };
    const summary = () => ({ next: within(screen.getByRole('region', { name: 'Next step' })).getByRole('button').textContent, progress: screen.getByText(/areas ready/).textContent, rows: screen.getByRole('region', { name: 'Configuration progress' }).textContent });
    const view = render(<ProjectOverview {...props} document={{ path: null, project }} report={{ ...inspected, needs_review: true }} />);
    const stale = summary();
    expect(stale.next).toBe('Go to Appearance & weapons →');
    view.rerender(<ProjectOverview {...props} document={{ path: null, project }} report={null} />);
    expect(summary()).toEqual(stale);
  });
});

describe('the note on a hero with unusual proportions', () => {
  const longArm: HeroProportions = { extremes: ['arms'], arm_left: 1.0, arm_right: 1.2, legs: 1.6 };
  const shortLegs: HeroProportions = { extremes: ['legs'], arm_left: 0.9, arm_right: 0.9, legs: 1.3 };
  afterEach(async () => { cleanup(); await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); });

  it('for a long arm says the own arms cannot be kept, so the arms are fitted', () => {
    const note = render(<ProportionNotice hero="Hero" value={longArm}/>).getByRole('note').textContent ?? '';
    expect(note).toContain('a long right arm');
    expect(note).toContain('own arms are not ready for Hero');
    expect(note).toContain('spreads the difference over the whole arm');
  });

  it('for short legs names both Arms choices: the own arms keep their lengths, fitted arms take the difference', () => {
    const note = render(<ProportionNotice hero="Hero" value={shortLegs}/>).getByRole('note').textContent ?? '';
    expect(note).toContain('With Preserve source proportions, your model’s own arms keep their lengths');
    expect(note).toContain('with Arms fitted to the hero preparation fits your model’s body to Hero and spreads the difference over the whole arm');
  });

  it('in Chinese uses the Arms choices’ own labels', async () => {
    await act(() => setLanguage('zh-CN'));
    const note = render(<ProportionNotice hero="Hero" value={shortLegs}/>).getByRole('note').textContent ?? '';
    expect(note).toContain(t('Your model’s own arms'));
    expect(note).toContain(t('Arms fitted to the hero'));
    cleanup();
    expect(render(<ProportionNotice hero="Hero" value={longArm}/>).getByRole('note').textContent).toContain('暂不支持 Hero');
  });
});
