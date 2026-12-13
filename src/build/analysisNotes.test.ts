import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { ANALYSIS_NOTES, analysisNote } from './analysisNotes';

afterEach(async () => { await setLanguage('en'); });

describe('the notes of Analyze project', () => {
  it('match what the analysis writes', () => {
    expect(missingInRust(ANALYSIS_NOTES, ['src-tauri/crates/deadlock-pipeline/src/inspect.rs', 'src-tauri/crates/deadlock-dmx/src/limits.rs'])).toEqual([]);
  });
  it('read in Chinese, with the count and the names that stay as they are', async () => {
    const skeleton = 'Custom skeleton: 12 weighted or ancestor bones require source and compiled binding checks; motion needs an in-game check.';
    const lines = [skeleton, ...ANALYSIS_NOTES.slice(1)];
    for (const line of lines) expect(analysisNote(line)).toBe(line);
    await setLanguage('zh-CN');
    expect(analysisNote(skeleton)).toBe('自定义骨架：12 根带权重或作为祖先的骨骼需要检查源文件和编译后的绑定；动作需要在游戏中检查。');
    // What stays Latin: the names of files, tools and formats.
    const kept = /ModelDoc|AG2|SDK|Reduced CSDK 13|CSDK|LOD|DMX|Valve/g;
    for (const line of lines) expect(analysisNote(line).replace(kept, ''), line).not.toMatch(/[A-Za-z]/);
  });
});
