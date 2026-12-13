import { render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { NotesPanel } from './panels/InspectionCard';
import type { PreparationAnalysis } from './models';
import { PRESET_NOTES, presetNote } from './presetNotes';

const RUST = ['src-tauri/src/preparation.rs', 'src-tauri/crates/deadlock-preparation/src/mapping_presets.rs'];
const FEET_WAY = PRESET_NOTES[2];

const analysis = (preset: string) => ({
  analysis: { bones: [], weighted_bones: [] },
  suggestions: { target: { roles: {} }, mapping: {}, assistance: { policy: 'p', entries: [], labels: {}, warnings: [], preset } },
}) as unknown as PreparationAnalysis;

const shownNote = (preset: string) => {
  render(<NotesPanel details={false} busy={false} suggestions={async () => {}} unmapped={0} analysis={analysis(preset)}/>);
  return screen.getByRole('status').textContent;
};

afterEach(async () => { await setLanguage('en'); });

describe('saved mapping preset notes', () => {
  it('match what the check writes', () => {
    expect(missingInRust(PRESET_NOTES, RUST)).toEqual([]);
  });

  it("say on one line that the preset's pair can no longer be chosen and the project keeps its own Feet on the floor way", () => {
    expect(FEET_WAY).toContain("Move the whole character up or down and the legs on the hero's joints, which can no longer be chosen");
    expect(FEET_WAY).toContain('this project keeps its own Feet on the floor choice');
    expect(FEET_WAY).not.toContain('another Feet on the floor way');
    expect(FEET_WAY).not.toContain('\n');
    expect(shownNote(FEET_WAY)).toBe(FEET_WAY);
  });

  it('read in Chinese', async () => {
    await setLanguage('zh-CN');
    for (const note of PRESET_NOTES) {
      expect(presetNote(note), note).not.toBe(note);
      expect(presetNote(note), note).not.toMatch(/[A-Za-z]{3}/);
    }
    expect(presetNote(FEET_WAY)).toContain('“整体上移或下移角色”');
    expect(shownNote(FEET_WAY)).toBe(presetNote(FEET_WAY));
    // A line the check did not write comes as it came.
    expect(presetNote('Something else.')).toBe('Something else.');
  });
});
