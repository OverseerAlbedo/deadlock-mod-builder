import { act, cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { setLanguage } from '../../i18n';
import { reviewedProject } from '../../build/testFixtures';
import { PreparedOutput } from './PreparedOutput';
import type { PreparationResult } from '../models';

// The prepared output's notes are drawn in the interface language; the result keeps the English.
const FEET = "The feet reach 4.5 in above the floor (the hero's own soles stand at height 0): the fit lines up the ankles and these feet are shorter than the hero's. Fit & review → Feet → Feet on the floor can stand them on the floor.";
const result: PreparationResult = {dmx:'C:\\work\\model.dmx',blend:'C:\\work\\model.blend',report:'C:\\work\\report.json',textures:'C:\\work\\textures',target_model:'models/hero.vmdl',warnings:[FEET,'A note the app does not know.']};
const draw = () => render(<PreparedOutput result={result} busy={false} setView={vi.fn()} jump={vi.fn()} preparedPreview={null} previewPrepared={vi.fn()} project={structuredClone(reviewedProject)} operate={vi.fn()} analysis={null} convert={vi.fn()} usedResult/>);

afterEach(async () => { cleanup(); await act(() => setLanguage('en')); });

describe('PreparedOutput notes', () => {
  it('reads in Chinese and keeps the English result', async () => {
    await act(() => setLanguage('zh-CN'));
    draw();
    expect(screen.getByText(/适配与检查 → 双脚 → 双脚贴地/)).toBeTruthy();
    expect(screen.getByText('A note the app does not know.')).toBeTruthy();
    expect(result.warnings[0]).toBe(FEET);
  });

  it('reads as it came in English', () => {
    draw();
    expect(screen.getByText(FEET)).toBeTruthy();
  });
});
