import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { MOTION_REASON_TEXTS, leadCut, showMotionReason } from './reasonTexts';

const HERO_CLIPS = 'src-tauri/crates/deadlock-components/src/hero_clips.rs';
const CLIP_MAKING = 'src-tauri/crates/deadlock-preparation/src/clip_making.rs';
const EXPORT_SCRIPT = 'src-tauri/crates/deadlock-preparation/resources/blender/animation_export.py';

const LEAN = 'This clip cannot be taken from another hero. The game adds it on top of other clips (a lean or a layer, not a full pose), and only full poses can be taken. A compiled clip file can still replace it.';

afterEach(() => setLanguage('en'));

describe('Motion: the reasons a clip cannot be taken or made', () => {
  it('every template still matches the English the back end writes', () => {
    expect(missingInRust(MOTION_REASON_TEXTS.heroClips, [HERO_CLIPS])).toEqual([]);
    expect(missingInRust(MOTION_REASON_TEXTS.clipMaking, [CLIP_MAKING])).toEqual([]);
    expect(missingInRust(MOTION_REASON_TEXTS.exportScript, [EXPORT_SCRIPT])).toEqual([]);
  });

  it('shows a whole reason in Chinese', async () => {
    await setLanguage('zh-CN');
    expect(showMotionReason(LEAN)).toBe('此动画片段不能从其他英雄取用。游戏会把它叠加在其他动画片段上（倾斜或叠加层，而不是完整姿势），只有完整姿势才能取用。仍可以用编译好的动画片段文件替换它。');
    expect(showMotionReason('Prepare the model first: a clip is made from an animation of the prepared character')).not.toMatch(/[A-Za-z]/);
  });

  it('shows a hero reason with its details, the bone and path kept', async () => {
    await setLanguage('zh-CN');
    const body = showMotionReason('These two heroes do not share the body a clip is carried on (Sample has no pelvis, spine_1; Other has no neck_0).');
    expect(body).toContain('pelvis, spine_1');
    expect(body).toContain('neck_0');
    expect(body).not.toMatch(/has no|do not share/);
    const read = showMotionReason("The other hero's clip could not be read: unexpected end of data");
    expect(read).toContain('unexpected end of data');
    expect(read).not.toContain('could not be read');
  });

  it('shows the skeleton line of the animation file with its bone', async () => {
    await setLanguage('zh-CN');
    const line = showMotionReason("This file's skeleton differs from your prepared character (the bone hand_L is missing). Animate the file you prepared, or a copy of it.");
    expect(line).toContain('hand_L');
    expect(line).not.toMatch(/skeleton|Animate/);
  });

  it('shows English, and a line it does not know, as it came', async () => {
    await setLanguage('zh-CN');
    expect(showMotionReason('Something else happened.')).toBe('Something else happened.');
    expect(showMotionReason('Something failed: access denied')).toBe('Something failed: access denied');
    expect(showMotionReason('Something failed (x).')).toBe('Something failed (x).');
    expect(showMotionReason('These two heroes do not share the body a clip is carried on')).not.toMatch(/[A-Za-z]/);
    await setLanguage('en');
    expect(showMotionReason(LEAN)).toBe(LEAN);
  });

  it('cuts the first sentence after ". " or "。"', () => {
    expect(leadCut('First. Second.')).toEqual(['First.', 'Second.']);
    expect(leadCut('第一句。第二句。')).toEqual(['第一句。', '第二句。']);
    expect(leadCut('Only one.')).toBeNull();
    expect(leadCut('只有一句。')).toBeNull();
  });
});
