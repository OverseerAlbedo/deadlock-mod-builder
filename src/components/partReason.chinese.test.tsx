import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import reference from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';
import type { Project } from '../models';
import { inspected } from '../build/testFixtures';
import { MIRROR_KEY, setLanguage } from '../i18n';

// A moving part's reason comes from the analysis (English) and is followed by the app's own sentence:
// the two read as two sentences in either language, and the English line stays as it was.
const native = vi.hoisted(() => ({physicsPresets: vi.fn(), savePhysicsPreset: vi.fn(), deletePhysicsPreset: vi.fn(), validateAssetPath: vi.fn(), motionPreview: vi.fn(), previewImage: vi.fn(), fileStamps: vi.fn(), previewCloth: vi.fn()}));
vi.mock('../api', () => ({api: native, basename: (s: string) => s}));
vi.mock('@tauri-apps/plugin-dialog', () => ({open: vi.fn()}));
vi.mock('../preview/Viewport', () => ({default: () => <div data-testid="still"/>}));
vi.mock('../preview/MovementViewport', () => ({default: () => <div data-testid="movement"/>}));
import { PhysicsPage } from './CustomizationPages';

const original = structuredClone(reference.cases[0].expected) as unknown as Project;
const project = {...original, preparation_options: {preserve_physics_bones: true, physics_roots: ['hair_a', 'tail_1', 'cape_1']}, customization: {enabled: true, secondary_motion: {enabled: true}}} as unknown as Project;
const part = (root: string, kind: string, reason: string, roll_locked: boolean, review_recommended: boolean) =>
  ({root, kind, reason, weighted_chain: [], chain_length_inches: 1, shape_radii_inches: [1, 1, 1], roll_locked, review_recommended});
const report = {...inspected, secondary_motion: {preset: 'automatic', source_sha256: 's', proxy_sha256: 'p', proxy_positions: 18, groups: [], parts: [
  part('tail_1', 'tail', 'Consistent tail names', true, false),
  part('hair_a', 'hair', 'Branching rig needs review', false, true),
  part('cape_1', 'cloth', 'Named cloth', false, false),
]}};
const reasonLine = (root: string) => document.querySelector(`[data-root="${root}"] p.hint`)?.textContent;
const show = () => {
  render(<PhysicsPage project={project} update={vi.fn()} disabled={false} fail={vi.fn()} summary={null} report={report as never} fresh/>);
  fireEvent.click(screen.getByRole('tab', {name: /^(Moving parts|活动部件)/}));
};

beforeEach(() => { vi.clearAllMocks(); native.physicsPresets.mockResolvedValue([]); });
afterEach(async () => { cleanup(); await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); });

describe('A moving part’s reason and the app’s sentence after it', () => {
  it('keep the English line exactly as it was', () => {
    show();
    expect(reasonLine('tail_1')).toBe('Consistent tail names. Twist protection planned.');
    expect(reasonLine('hair_a')).toBe('Branching rig needs review. Review this part.');
    expect(reasonLine('cape_1')).toBe('Named cloth. ');
  });
  it('read as two sentences in Chinese, the reason left as the analysis wrote it', async () => {
    await act(() => setLanguage('zh-CN'));
    show();
    expect(reasonLine('tail_1')).toBe('Consistent tail names. 已计划扭转保护。');
    expect(reasonLine('hair_a')).toBe('Branching rig needs review. 请检查此部件。');
    expect(reasonLine('cape_1')).toBe('Named cloth. ');
  });
});
