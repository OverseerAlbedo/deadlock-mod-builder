import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { PART_REASONS, partReason, partReasonSentence } from './partReasons';

const RUST = ['parts', 'long_skirt', 'sheets', 'hair_fork'].map(file => `src-tauri/crates/deadlock-cloth-authoring/src/${file}.rs`);

afterEach(async () => { await setLanguage('en'); });

describe('moving-part reasons', () => {
  it('match the reasons the detection writes', () => {
    expect(missingInRust(PART_REASONS, RUST)).toEqual([]);
  });

  it('read in Chinese, with the notes added after a reason', async () => {
    const reason = 'Part name checked against its weighted mesh and attachment hierarchy';
    expect(partReasonSentence(reason)).toBe(`${reason}.`);
    await setLanguage('zh-CN');
    expect(partReasonSentence(reason)).toBe('已按部件名称核对其加权网格和挂接层级。');
    const strips = partReason('Weighted mesh joins adjacent moving groups into one cloth panel; 2 long hanging strips move like streamers; straight, level tail in the rest pose: it hangs under gravity');
    expect(strips).not.toMatch(/[A-Za-z]{3}/);
    expect(strips).toContain('2');
    expect(partReason('A longer part hangs from this breast bone (reaching 12 in); it moves with that part, not as a breast')).toContain('胸部');
    expect(partReason('Same type as its mirror twin hem_L_01, a cloth panel')).toContain('hem_L_01');
    const fork = partReason('Unnamed strand on the head; hair motion; forks into 2 strands, each moving as hair of its own length');
    expect(fork).not.toMatch(/[A-Za-z]{3}/);
    expect(fork).toContain('分叉成 2 股');
    expect(partReasonSentence('Something the app does not know')).toBe('Something the app does not know.');
  });

  it('show the reference preset\'s reason in plain words, in either language', async () => {
    // The analysis keeps the reason it has always written (the motion plan a build checks holds it).
    const kept = 'Complete accepted TangTang rig and streamer reference';
    expect(partReasonSentence(kept)).toBe('Complete accepted reference rig and streamers.');
    await setLanguage('zh-CN');
    expect(partReasonSentence(kept)).toBe('完整的已认可参考骨架和飘带。');
  });
});
