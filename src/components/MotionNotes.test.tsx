import { cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { MotionFineTune, MovingParts, lastPiece } from './SecondaryMotion';
import reference from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
import type { Project } from '../models';
import { inspected } from '../build/testFixtures';
vi.mock('../api', () => ({ api: { validateAssetPath: vi.fn() }, basename: (s: string) => s }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }));
const original = structuredClone(reference.cases[0].expected) as unknown as Project;

const group = (root: string, bones: number) => ({ source_root: root, root, anchor: 'head', bones: Array.from({ length: bones }, (_, i) => `${root}_${i}`), weighted_bones: [] });
const part = (root: string, kind: string) => ({ root, kind, reason: 'Named like this', weighted_chain: [root], chain_length_inches: 4, shape_radii_inches: [1, 1, 1], roll_locked: false, review_recommended: false });
function setup(groups: ReturnType<typeof group>[], parts: ReturnType<typeof part>[], kinds: Record<string, string> = {}) {
  const roots = groups.map(g => g.root);
  const project = { ...original, preparation_options: { preserve_physics_bones: true, physics_roots: roots }, customization: { enabled: true, secondary_motion: { enabled: true, part_kinds: kinds } } } as unknown as Project;
  const report = { ...inspected, secondary_motion: { preset: 'automatic', source_sha256: 's', proxy_sha256: 'p', proxy_positions: 3, groups, parts } } as never;
  return render(<MovingParts project={project} update={vi.fn()} disabled={false} report={report} fresh />);
}

describe('Fine-tune: the limit that holds a part type back', () => {
  const nodes = [
    { bone: 'panel_1', root: 'panel', kind: 'long_skirt', goal: 0.1, drag: 0.1, gravity: 0, travel: 0.3 },
    { bone: 'panel_2', root: 'panel', kind: 'long_skirt', goal: 0.1, drag: 0.1, gravity: 0, travel: 0.6 },
    { bone: 'strand1', root: 'strand', kind: 'hair', goal: 0.5, drag: 0, gravity: 0, travel: 0.03, max_travel: 0.03 },
    { bone: 'strand2', root: 'strand', kind: 'hair', goal: 0.9, drag: 0, gravity: 0, travel: 1, max_travel: 1 },
  ];
  function show(kind: string, fresh = true, tuning: Record<string, Record<string, number>> = {}) {
    const project = { ...original, preparation_options: { preserve_physics_bones: true, physics_roots: ['panel', 'strand'] }, customization: { enabled: true, secondary_motion: { enabled: true, tuning } } } as unknown as Project;
    const report = { ...inspected, motion_travel_before_body: { panel_1: 1, panel_2: 2 }, secondary_motion: { preset: 'automatic', source_sha256: 's', proxy_sha256: 'p', proxy_positions: 3, groups: [group('panel', 2), group('strand', 2)], parts: [part('panel', 'long_skirt'), part('strand', 'hair')], preview_nodes: nodes } } as never;
    const view = render(<MotionFineTune project={project} update={vi.fn()} disabled={false} report={report} fresh={fresh} />);
    fireEvent.click(screen.getByRole('tab', { name: new RegExp(`^${kind}`) }));
    return view;
  }
  it('names Swing range for a type the body caps', () => {
    show('Long skirts');
    expect(screen.getByText(/Most joints of long skirts are held by their travel limit, which keeps them off the body/)).toBeVisible();
    expect(screen.getByText(/Swing range widens that limit/)).toBeVisible();
  });
  it('says no slider widens a fixed limit', () => {
    show('Hair');
    expect(screen.getByText(/Most joints of hair are held by a fixed travel limit/)).toBeVisible();
  });
  it('says nothing once Swing range has widened the body cap, or without a current analysis', () => {
    show('Long skirts', true, { long_skirt: { swing: 1 } });
    expect(screen.queryByText(/Most joints of/)).toBeNull();
    cleanup();
    show('Long skirts', false);
    expect(screen.queryByText(/Most joints of/)).toBeNull();
  });
});

describe('Moving parts: parts that are not simulated', () => {
  it('tags a Rigid part, filters by it and says how many parts stay still when a long one is among them', () => {
    setup([group('hair', 4), group('ornament', 4), group('pin', 1)], [part('hair', 'hair'), part('ornament', 'rigid'), part('pin', 'rigid')]);
    const row = (root: string) => document.querySelector<HTMLElement>(`[data-root="${root}"]`)!;
    expect(within(row('ornament')).getByText('Not simulated')).toBeVisible();
    expect(within(row('pin')).getByText('Not simulated')).toBeVisible();
    expect(within(row('hair')).queryByText('Not simulated')).toBeNull();
    expect(screen.getByText(/2 parts are not simulated: they are typed Rigid/)).toBeVisible();
    // The filter keeps its two old choices and adds the third.
    expect(screen.getByRole('radio', { name: 'All 3' })).toBeInTheDocument();
    expect(screen.getByRole('radio', { name: 'Changed 0' })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('radio', { name: 'Not simulated 2' }));
    expect(document.querySelector('[data-root="hair"]')).toBeNull();
    expect(row('ornament')).toBeInTheDocument();
    expect(row('pin')).toBeInTheDocument();
  });
  it('tags a part the user typed Rigid but says nothing above the list when every Rigid part is short', () => {
    setup([group('hair', 4), group('pin', 2)], [part('hair', 'hair'), part('pin', 'accessory')], { pin: 'rigid' });
    expect(within(document.querySelector<HTMLElement>('[data-root="pin"]')!).getByText('Not simulated')).toBeVisible();
    expect(screen.queryByText(/not simulated:/)).toBeNull();
    expect(screen.getByRole('radio', { name: 'Not simulated 1' })).toBeInTheDocument();
  });
  it('offers no third filter when every part is simulated', () => {
    setup([group('hair', 4)], [part('hair', 'hair')]);
    expect(screen.queryByRole('radio', { name: /Not simulated/ })).toBeNull();
    expect(screen.queryByText('Not simulated')).toBeNull();
  });
});

describe('Where a note ends', () => {
  it('keeps the last word, or the last two characters of a text without spaces, with the "?"', () => {
    const last = (text: string) => text.slice(lastPiece(text));
    expect(last('Nothing is analyzed when this page opens.')).toBe('opens.');
    expect(last('打开此页面时不会进行分析。')).toBe('析。');
    expect(last('来自 VRM 的设置会在下一次分析和构建时应用到这些部件上。')).toBe('上。');
  });
});
