import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { FIT_TEXTS, fitReason, shownCheck } from './fitTexts';
import { MOTION_REASON_TEXTS } from './reasonTexts';

const MOTION = 'src-tauri/crates/deadlock-components/src/motion.rs';
afterEach(() => setLanguage('en'));
describe('What a clip file differs in and why it does not fit', () => {
  it('every template still matches the English the back end writes', () => {
    expect(missingInRust(FIT_TEXTS, [MOTION])).toEqual([]);
    expect(missingInRust(MOTION_REASON_TEXTS.clipFile, [MOTION])).toEqual([]);
  });
  it('shows the checks in Chinese with their numbers, and the names of fields as they came', async () => {
    const events = 'Events differ from the original (2 of 3), root motion differs';
    expect(shownCheck(events)).toBe(events);
    await setLanguage('zh-CN');
    expect(shownCheck("Length differs: 0.50 s, 12 frames here; the game's clip is 0.80 s, 20 frames")).toBe('长度不同：此文件为 0.50 秒、12 帧；游戏的片段为 0.80 秒、20 帧');
    expect(shownCheck(events)).toBe('事件与原版不同（3 个中的 2 个），根运动不同');
    expect(shownCheck('Timing marks differ')).toBe('时间标记不同');
    expect(shownCheck('Other parts of the file changed: resource version, bIsAdditive, resource references')).toBe('文件的其他部分有改动：资源版本，bIsAdditive，资源引用');
    expect(shownCheck('Same skeleton and bone tracks (98)')).toBe('骨架和骨骼轨道相同（98）');
    expect(shownCheck('Same skeleton and bone tracks')).toBe('骨架和骨骼轨道相同');
    expect(shownCheck('A line nobody knows')).toBe('A line nobody knows');
  });
  it('shows every reason in Chinese as a sentence', async () => {
    expect(fitReason('Non-finite animation value')).toBe('Non-finite animation value.');
    await setLanguage('zh-CN');
    for (const text of MOTION_REASON_TEXTS.clipFile) expect(fitReason(text.replace(/\{\w+\}/, 'x')), text).toMatch(/[\u4e00-\u9fff].*。$/);
    expect(fitReason('A reason nobody translated')).toBe('A reason nobody translated.');
  });
});
