import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { ANALYSIS_NOTES, analysisNote } from './analysisNotes';

afterEach(async () => { await setLanguage('en'); });

describe('the notes of Analyze project', () => {
  it('match what the analysis writes', () => {
    expect(missingInRust(ANALYSIS_NOTES, ['src-tauri/crates/deadlock-pipeline/src/inspect.rs', 'src-tauri/crates/deadlock-dmx/src/limits.rs', 'src-tauri/crates/deadlock-components/src/hero_clips.rs', 'src-tauri/crates/deadlock-cloth-authoring/src/secondary.rs'])).toEqual([]);
  });
  it('read in Chinese, with the count and the names that stay as they are', async () => {
    const skeleton = 'Custom skeleton: 12 weighted or ancestor bones require source and compiled binding checks; motion needs an in-game check.';
    const carried = 'Automatic motion: the bone strand_b of the moving part strand_a has no length, so it moves with the bone above it.';
    const several = 'Automatic motion: 2 bones have no length, so each moves with the bone above it: strand_b (strand_a), strand_c (strand_a).';
    const unturned = "strand_a is saved with Towards the camera, but the app finds no camera for this hero's selection screen in the game's files: it is built as the animation is made.";
    const unread = 'strand_a is saved with Towards the camera, but the shoulders of its pose do not show which way it faces: it is built as the animation is made.';
    const lines = [skeleton, ...ANALYSIS_NOTES.slice(1).filter(note => !note.includes('{')), carried, several, unturned, unread];
    for (const line of lines) expect(analysisNote(line)).toBe(line);
    await setLanguage('zh-CN');
    expect(analysisNote(skeleton)).toBe('自定义骨架：12 根带权重或作为祖先的骨骼需要检查源文件和编译后的绑定；动作需要在游戏中检查。');
    expect(analysisNote(carried)).toBe('自动摆动：活动部件 strand_a 的骨骼 strand_b 没有长度，所以随上方的骨骼一起移动。');
    expect(analysisNote(several)).toBe('自动摆动：2 根骨骼没有长度，所以各自随上方的骨骼一起移动：strand_b (strand_a), strand_c (strand_a)。');
    // What stays Latin: the names of files, tools and formats, and the bones and parts of the model.
    const kept = /ModelDoc|AG2|SDK|Reduced CSDK 13|CSDK|LOD|DMX|Valve|strand_[abc]/g;
    for (const line of lines) expect(analysisNote(line).replace(kept, ''), line).not.toMatch(/[A-Za-z]/);
  });
});
