import { afterEach, describe, expect, it } from 'vitest';
import { MIRROR_KEY, setLanguage, t } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { REVIEW_ISSUE_TEXTS, shownIssue } from './reviewIssueTexts';

const RUST = [
  'src-tauri/crates/deadlock-preparation/src/service.rs',
  'src-tauri/crates/deadlock-preparation/src/fitting.rs',
  'src-tauri/crates/deadlock-preparation/src/leg_chains.rs',
];
const SHAPES = 'This source has 70 shape keys. On the Shape keys tab, choose Keep the saved shape (static), Use the base shape (static) or Choose an expression (static). Animated morphs are not exported; the original source keeps its shape keys.';
const TWINS = "These bones carry the skin of the arms but follow another joint, so the arms would stay behind while the hands go with the hero's: ArmTwist_L → spine_2, ArmTwist_R → spine_2, Elbow_L → spine_2, Elbow_R → spine_2 and 2 more. Each starts at an arm joint beside the arm bone. On the Joint matches tab, press Refresh suggestions using my roles so they follow the arms.";
const SHINS = "Model fitting: Feet on the floor → Shorten the shins needs a model with its own skeleton, because the feet then turn about the model's own ankles. In Fit & review → Feet, choose another Feet on the floor option.";

afterEach(async () => { await setLanguage('en'); localStorage.removeItem(MIRROR_KEY); });

describe('the check list items the review writes', () => {
  it('follow the English the Rust code writes', () => {
    expect(missingInRust(REVIEW_ISSUE_TEXTS, RUST)).toEqual([]);
  });

  it('read in Chinese, the choices named as the Shape keys tab names them', async () => {
    await setLanguage('zh-CN');
    const shapes = shownIssue(SHAPES);
    expect(shapes).toBe('此模型有 70 个形态键。请在“形态键”选项卡中选择“保留保存时的形状（静态）”“使用基础形状（静态）”或“选择表情（静态）”。动画表情不会导出；原文件保留它的形态键。');
    for (const choice of ['Keep the saved shape (static)', 'Use the base shape (static)', 'Choose an expression (static)']) expect(shapes).toContain(`“${t(choice)}”`);
    const twins = shownIssue(TWINS);
    expect(twins).toContain('ArmTwist_L → spine_2、ArmTwist_R → spine_2');
    expect(twins).toContain('“关节匹配”');
    expect(twins).toContain('“按我的部位刷新建议”');
    expect(twins).not.toMatch(/ and \d+ more|tab|press/);
    expect(shownIssue(SHINS)).toMatch(/^模型适配：“双脚贴地 → 缩短小腿”/);
    for (const line of [SHAPES, TWINS, SHINS]) expect(shownIssue(line)).not.toMatch(/[a-z]{4,} [a-z]{4,}/);
  });

  it('stay as they come in English, and an item without a template stays as it comes', async () => {
    expect(shownIssue(SHAPES)).toBe(SHAPES);
    await setLanguage('zh-CN');
    expect(shownIssue('Choose targets for weighted source bones: a, b.')).toBe('Choose targets for weighted source bones: a, b.');
  });
});
