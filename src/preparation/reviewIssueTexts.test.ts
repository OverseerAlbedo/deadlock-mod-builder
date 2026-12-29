import { afterEach, describe, expect, it } from 'vitest';
import { MIRROR_KEY, setLanguage, t } from '../i18n';
import { missingInRust } from '../i18n/backendTextRust';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { GROUP_SIZE_TEXTS, REVIEW_ISSUE_TEXTS, ROLE_ERROR_TEXTS, shownIssue } from './reviewIssueTexts';

const RUST = [
  'src-tauri/crates/deadlock-preparation/src/service.rs',
  'src-tauri/crates/deadlock-preparation/src/fitting.rs',
  'src-tauri/crates/deadlock-preparation/src/leg_chains.rs',
  'src-tauri/crates/deadlock-preparation/src/algorithms.rs',
  'src-tauri/crates/deadlock-preparation/src/following.rs',
  'src-tauri/crates/deadlock-preparation/src/secondary_bones.rs',
  'src-tauri/crates/deadlock-preparation/src/weapon.rs',
  'src-tauri/crates/deadlock-preparation/src/provenance.rs',
];
/** The older items, as the review writes them. */
const OLDER = [
  'Switch to the suggested input mode before preparing.',
  'Choose target bones for: pelvis, thigh_L.',
  'Source roles: Hierarchy mismatch: hand_L is not below forearm_L.',
  'Target roles: Review left/right spatial separation: thigh',
  'Choose targets for weighted source bones: Hair_01, Skirt_02.',
  'Leg_L_twin is a parallel leg joint of Leg_L; re-detect body mapping so both skin chains use the same leg joint.',
  'Hips must map to bone_07 to match the reviewed pelvis role.',
  'Keeping existing physics bones requires an already rigged source.',
  'Enter three finite coordinates for: head, foot_R.',
  'The body-following match for Cheek_L no longer fits your body roles. On the Joint matches tab, press Refresh suggestions using my roles, or choose a target for Cheek_L.',
  '7 body-following matches no longer fit your body roles (A, B, C, D, E and 2 more). On the Joint matches tab, press Refresh suggestions using my roles, or choose targets for these bones.',
  'Review the 3 body-following mappings: their original independent twist, corrective, face or physics motion will not be reproduced.',
  'Some saved moving parts are no longer found in your model. On the Moving parts tab, press Use the detected groups (or Load and check only if you changed the model file).',
  'Choose a supported Model fitting option in Fit & review.',
  "Choose what to do with the gun: fit it to the hero's gun, leave it out, or keep it on the hand.",
  'The chosen weapon bone is not in the hero skeleton: weapon_hand_R',
  'The model file changed since the model was checked. On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.',
  'The attached props changed since the model was checked. On Prepare model, click Load and check only (under Model file & orientation), then click Prepare model.',
  'The gun file changed since the model was checked. On Prepare model, click Load and check only (under Model file & orientation), then prepare the model again.',
];
const SHAPES = 'This source has 70 shape keys. On the Shape keys tab, choose Keep the saved shape (static), Use the base shape (static) or Choose an expression (static). Animated morphs are not exported; the original source keeps its shape keys.';
const TWINS = "These bones carry the skin of the arms but follow another joint, so the arms would stay behind while the hands go with the hero's: ArmTwist_L → spine_2, ArmTwist_R → spine_2, Elbow_L → spine_2, Elbow_R → spine_2 and 2 more. Each starts at an arm joint beside the arm bone. On the Joint matches tab, press Refresh suggestions using my roles so they follow the arms.";
const SHINS = "Model fitting: Feet on the floor → Shorten the shins needs a model with its own skeleton, because the feet then turn about the model's own ankles. In Fit & review → Feet, choose another Feet on the floor option.";

afterEach(async () => { await setLanguage('en'); localStorage.removeItem(MIRROR_KEY); });

describe('the check list items the review writes', () => {
  it('follow the English the Rust code writes', () => {
    expect(missingInRust(REVIEW_ISSUE_TEXTS, RUST)).toEqual([]);
  });

  it('name the gun file that changed or is gone, as it comes', async () => {
    const line = 'The gun file changed since the model was checked: C:\\files\\my gun.fbx. On Prepare model, click Load and check only (under Model file & orientation), then prepare the model again.';
    expect(shownIssue(line)).toBe(line);
    await setLanguage('zh-CN');
    expect(shownIssue(line)).toContain('枪械文件已更改：C:\\files\\my gun.fbx。');
    expect(shownIssue(line).replace('C:\\files\\my gun.fbx', '')).not.toMatch(/[A-Za-z]/);
    const gone = 'The gun file is not where it was when the model was checked: C:\\files\\my gun.fbx. Put it back, or choose it again. If you choose it again, click Load and check only on Prepare model (under Model file & orientation), then prepare the model again.';
    expect(shownIssue(gone)).toContain('枪械文件已不在检查模型时的位置：C:\\files\\my gun.fbx。');
    expect(shownIssue(gone).replace('C:\\files\\my gun.fbx', '')).not.toMatch(/[A-Za-z]/);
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

  it('the older items read in Chinese too: bone and file names as they come, body roles as the role list names them', async () => {
    expect(missingInRust(ROLE_ERROR_TEXTS, ['src-tauri/crates/deadlock-preparation/src/algorithms.rs'])).toEqual([]);
    await setLanguage('zh-CN');
    for (const line of OLDER) expect(shownIssue(line), line).not.toBe(line);
    const names = /bone_07|Hair_01|Skirt_02|Leg_L_twin|Leg_L|Hips|Cheek_L|weapon_hand_R|[A-E]\b|\((pelvis|thigh_L|head|foot_R|hand_L|forearm_L)\)/g;
    for (const line of OLDER) expect(shownIssue(line).replace(names, ''), line).not.toMatch(/[A-Za-z]{3}/);
    expect(shownIssue('Choose target bones for: pelvis, thigh_L.')).toBe(`请为以下部位选择目标骨骼：${t('role id|pelvis')}、${t('role id|thigh_L')}。`);
    expect(shownIssue('Hips must map to bone_07 to match the reviewed pelvis role.')).toContain('Hips');
    expect(shownIssue(OLDER[10])).toContain('A、B、C、D、E，另有 2 根');
  });

  it('read the moving-part limits in Chinese, the groups and families with the list mark', async () => {
    const rust = readFileSync(join(process.cwd(), 'src-tauri/crates/deadlock-preparation/src/secondary_bones.rs'), 'utf8');
    for (const size of GROUP_SIZE_TEXTS) expect(rust).toContain(`"${size}"`);
    const shared = 'The moving parts Hair_01 and Hair_02 share bones, so they cannot both be kept. On the Moving parts tab, keep only one of them.';
    const bones = 'The kept moving parts have 1100 bones, more than the limit of 1024. The largest, with their bone counts: Skirt_F (300), Hair_01 (200). On the Moving parts tab, leave some of them out until the total is 1024 or less; a part that is left out follows the body and stays still.';
    const groups = 'Automatic motion can move at most 128 moving-part groups, and 200 are kept. The largest families of groups (one body bone and one name), with their group counts: Strand on head (150), Ribbon on spine_2 (50). On the Moving parts tab, untick whole families or other groups until 128 or fewer are kept; a part that is left out follows the body and stays still.';
    await setLanguage('zh-CN');
    expect(shownIssue(shared)).toBe(`活动部件 Hair_01 和 Hair_02 共用骨骼，不能同时保留。请在“${t('Moving parts')}”选项卡中只保留其中一个。`);
    expect(shownIssue(bones)).toContain('Skirt_F（300）、Hair_01（200）');
    expect(shownIssue(bones)).toContain('1100');
    expect(shownIssue(groups)).toContain('head 上的 Strand（150）、spine_2 上的 Ribbon（50）');
    const names = /Hair_0\d|Skirt_F|Strand|Ribbon|head|spine_2/g;
    for (const line of [shared, bones, groups]) expect(shownIssue(line).replace(names, ''), line).not.toMatch(/[A-Za-z]/);
  });

  it('name the gun choices as the Gun tab names them in Chinese', async () => {
    await setLanguage('zh-CN');
    const noBone = shownIssue(`This hero's skeleton has no weapon bone to fit a gun to. Choose 'Keep my gun in the hand as an accessory' or 'Keep the hero's gun' for the gun.`);
    const noMuzzle = shownIssue(`This hero has a weapon bone but no muzzle bone; the gun direction cannot be measured. Choose 'Keep my gun in the hand as an accessory'.`);
    const keep = `“${t('Keep my gun in the hand as an accessory')}”`;
    expect(noBone).toContain(keep);
    expect(noBone).toContain(`“${t("Keep {hero}'s gun", {hero: '英雄'}).replace(' 英雄 ', '英雄')}”`);
    expect(noMuzzle).toContain(keep);
    for (const line of [noBone, noMuzzle]) expect(line).not.toMatch(/[A-Za-z]/);
  });

  it('stay as they come in English, and an item without a template stays as it comes', async () => {
    expect(shownIssue(SHAPES)).toBe(SHAPES);
    for (const line of OLDER) expect(shownIssue(line)).toBe(line);
    await setLanguage('zh-CN');
    expect(shownIssue('Some unknown item: a, b.')).toBe('Some unknown item: a, b.');
  });
});
