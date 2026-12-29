import { act, cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage, t } from '../i18n';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { ERROR_TITLE_TEXTS, shownErrorTitle } from './errorTitles';
import { shownBackendMessage, shownTitle } from './Notifications';
import { ErrorNotice } from './Primitives';
import { MOTION_REASON_TEXTS } from '../motion/reasonTexts';
import * as taken from '../motion/takenTypes';
import * as made from '../motion/makeTypes';
import { OBJECT_NEEDS_CURRENT_SDK } from '../extras/objectTypes';

const crate = (name: string, files: string[]) => files.map(file => `src-tauri/crates/${name}/src/${file}.rs`);
const RUST = {
  taken: [...crate('deadlock-components', ['hero_clips']), ...crate('deadlock-project', ['taken_clip'])],
  made: [...crate('deadlock-components', ['made_clips']), ...crate('deadlock-preparation', ['clip_making', 'clip_author']), 'src-tauri/crates/deadlock-preparation/resources/blender/animation_export.py'],
  other: [...crate('deadlock-components', ['face_clips', 'name_pictures', 'ability_objects', 'service', 'unread']), ...crate('deadlock-pipeline', ['ability_objects', 'reload_door_build', 'storage', 'motion', 'bundle', 'inspect']), ...crate('deadlock-preparation', ['weapon', 'source', 'service']), ...crate('deadlock-core', ['error'])],
  rows: [...crate('deadlock-components', ['service', 'icons', 'resources', 'item_icons', 'ability_objects', 'row_names', 'materials']), ...crate('deadlock-preparation', ['ability_object'])],
  prepared: crate('deadlock-preparation', ['choices', 'service', 'fitting', 'provenance', 'own_arms']),
  cloth: [...crate('deadlock-cloth-authoring', ['secondary']), ...crate('deadlock-preparation', ['page_names'])],
};

/** A source as its messages read: Rust's line continuations joined and escapes undone, `{NAME}` of a `pub const NAME: &str`
 * of the same file put in, else of another file of its group (a message written as `format!("{NAME} (at {at:.3} s …)")`,
 * or with a page name of `page_names.rs`), `{{` and `}}` single. */
const rustText = (path: string) => readFileSync(join(process.cwd(), path), 'utf8').replace(/\\\r?\n[ \t]*/g, '').replace(/\\(["\\])/g, '$1');
const constsOf = (text: string) => [...text.matchAll(/pub const ([A-Z_0-9]+): &str = "([^"]*)";/g)].map(match => [match[1], match[2]] as const);
function sourceText(text: string, consts: Map<string, string>): string {
  return text.replace(/\{([A-Z][A-Z_0-9]+)\}/g, (all, name: string) => consts.get(name) ?? all).replace(/\{\{/g, '{').replace(/\}\}/g, '}');
}
/** The templates whose fixed parts (six characters or more, without the colon or bracket in front of a value) are in none of `files`. */
const missingIn = (templates: readonly string[], files: readonly string[]) => {
  const raw = files.map(rustText);
  const group = raw.flatMap(constsOf);
  const texts = raw.map(text => sourceText(text, new Map([...group, ...constsOf(text)])));
  return templates.filter(template => template.split(/:? ?\(?\{\w+\}/).map(part => part.trim()).filter(part => part.length >= 6).some(part => !texts.some(text => text.includes(part))));
};

/** The titles the back end sends with their Chinese (`troubleshooting.zh-CN.json`). */
const shownByRust = new Set(Object.keys(JSON.parse(readFileSync(join(process.cwd(), 'src-tauri/src/troubleshooting.zh-CN.json'), 'utf8')) as object));

afterEach(async () => { cleanup(); await act(() => setLanguage('en')); });

describe('error titles the back end writes', () => {
  it('follow the English the Rust code and the scripts write', () => {
    for (const [group, templates] of Object.entries(ERROR_TITLE_TEXTS)) expect(missingIn(templates, RUST[group as keyof typeof RUST]), group).toEqual([]);
  });

  it('read in Chinese, numbers, names and paths as they come', async () => {
    const lines = [
      taken.TAKEN_WAYS_OFF, taken.TAKEN_TURN_OFF, taken.TAKEN_TURN_NOT_HOVERED, taken.TAKEN_CAMERA_UNREAD, taken.TAKEN_NOT_BOTH, taken.TAKEN_NO_FILE, taken.TAKEN_BAD_SOURCE, taken.TAKEN_BAD_START,
      taken.TAKEN_BAD_WAY, taken.TAKEN_WAY_NOT_MENU, taken.TAKEN_WAY_LOOP_HELD, taken.TAKEN_WAY_LOOP_PICKED, taken.TAKEN_WAY_ONCE_LOOPING, taken.TAKEN_WAY_HOLD_NOT_OFFERED,
      taken.TAKEN_WAY_NO_SHARED, taken.TAKEN_WAY_ONE_FRAME, taken.TAKEN_BAD_TURN, taken.TAKEN_GAME_CHANGED, taken.TAKEN_CHANGED_SINCE_BUILD,
      made.NO_RIG, made.CHANGED_WHILE_MAKING, made.MADE_CHANGED_SINCE_BUILD, OBJECT_NEEDS_CURRENT_SDK, ...ERROR_TITLE_TEXTS.cloth,
      `${OBJECT_NEEDS_CURRENT_SDK}. Settings → Model compiler is set to the downloaded model toolset.`,
    ];
    const composed = [
      `${taken.TAKEN_NO_SOURCE_CLIP}: models/heroes/other/clips/dash.vnmclip`,
      `${taken.TAKEN_PART_TOO_LONG} (from 1.500 s this clip needs 2.000 s, the other hero's clip has 3.000 s)`,
      `${taken.TAKEN_HOLD_PAST_END} (at 4.000 s, the animation has 3.000 s)`,
      `${made.PART_TOO_LONG} (from 1.500 s the clip needs 2.000 s, the action has 3.000 s)`,
      `${made.NO_ACTION}Walk.`,
      `${made.GLTF_TOO_LONG} (270 characters; Blender opens paths shorter than 260), and the files beside it cannot be copied with it. Move it and the files beside it to a shorter folder, then choose it again.`,
    ];
    for (const line of [...lines, ...composed]) expect(shownErrorTitle(line)).toBe(line);
    await act(() => setLanguage('zh-CN'));
    const kept = /models\/heroes\/other\/clips\/dash\.vnmclip|\.vmdl|\.vnmclip_c|Walk|Blender|glTF|Reduced CSDK 13|SDK|Haze/g;
    for (const line of [...lines, ...composed]) expect(shownErrorTitle(line).replace(kept, ''), line).not.toMatch(/[A-Za-z]/);
    expect(shownErrorTitle(composed[1])).toContain('从 1.500 秒起');
    expect(shownErrorTitle(composed[4])).toBe('此文件中没有名为 Walk 的动画。');
    expect(shownErrorTitle(taken.TAKEN_TURN_OFF)).toContain(`“${t('As the animation is made')}”`);
  });

  it('say in Chinese every sentence of a clip that is refused, also the ones Rust puts together', async () => {
    const files = { made: rustText(crate('deadlock-components', ['made_clips'])[0]), taken: rustText(crate('deadlock-components', ['hero_clips'])[0]), making: rustText(crate('deadlock-preparation', ['clip_making'])[0]) };
    // Why a way of playing does not suit the clip's place: the start and one of the endings of `way_reason`.
    expect(files.made).toContain('format!("{WAY_NOT_HERE} {}", way_reason(reason))');
    const arms = /fn way_reason\([\s\S]*?\n\}/.exec(files.made.replace(/\r/g, ''))![0], endings = [...arms.matchAll(/=> "([^"]+)"/g)].map(match => match[1]);
    expect(endings.length).toBeGreaterThan(5);
    expect(endings).toHaveLength(arms.split('=>').length - 1);
    const start = new Map(constsOf(files.made)).get('WAY_NOT_HERE')!;
    const composed = endings.map(ending => `${start} ${ending}`);
    // A sentence that a value or a reason follows is the start of a template.
    const templates = [...ERROR_TITLE_TEXTS.taken, ...ERROR_TITLE_TEXTS.made, ...Object.values(MOTION_REASON_TEXTS).flat()];
    const said = Object.values(files).flatMap(constsOf).map(([, text]) => text.trim()).filter(text => text.split(' ').length > 3 && /^[A-Z]/.test(text)).map(text => shownByRust.has(text) ? null : templates.find(template => template.startsWith(text)) ?? text);
    const bone = new Map(constsOf(files.making)).get('SCALED_BONE')!;
    const lines = [...composed, `${bone} (hand_R).`, `${bone} (hand_R hangs below prop_scale).`, ...composed.map(line => `Animation models/heroes/a/idle.vnmclip_c: ${line}`), ...said.filter(line => line !== null)];
    for (const line of lines) expect(shownErrorTitle(line)).toBe(line);
    await act(() => setLanguage('zh-CN'));
    const kept = /hand_R|prop_scale|models\/heroes\/a\/idle\.vnmclip_c|\{\w+\}|\.\w+|Blender|FBX|glTF|DMX/g;
    const english = lines.filter(line => { const title = shownErrorTitle(line), shown = (title === line ? t(line) : title).replace(kept, ''); return !/[\u4e00-\u9fff]/.test(shown) || /[A-Za-z]/.test(shown); });
    expect(english).toEqual([]);
  });

  it('name the row of the extras they are about, whose reason reads in Chinese', async () => {
    const [noFile, , changed] = ERROR_TITLE_TEXTS.rows;
    const heads = {'Icon 2': '图标 2', 'Item icon a/b.vtex_c': '物品图标 a/b.vtex_c', 'Animation my walk.glb': '动画 my walk.glb', 'Effect a/b.vpcf_c': '特效 a/b.vpcf_c', 'Sound a/b.vsnd_c': '声音 a/b.vsnd_c', 'Object a/b.vmdl': '技能物体 a/b.vmdl'};
    for (const head of Object.keys(heads)) expect(shownErrorTitle(`${head}: ${changed}`)).toBe(`${head}: ${changed}`);
    await act(() => setLanguage('zh-CN'));
    for (const [head, shown] of Object.entries(heads)) {
      expect(shownErrorTitle(`${head}: ${changed}`)).toBe(`${shown}：${t(changed)}`);
      expect(shownErrorTitle(`${head}: ${noFile}`)).toBe(`${shown}：${t(noFile)}`);
      expect(shownErrorTitle(`${head}: Something else.`)).toBe(`${head}: Something else.`);
    }
    expect(t(changed)).not.toMatch(/[A-Za-z]/);
    const other = ERROR_TITLE_TEXTS.rows.find(text => text.includes('audio target'))!.replace('{path}', 'a/b.vsnd_c');
    expect(shownErrorTitle(other)).toMatch(/[：:]\s?a\/b\.vsnd_c$/);
    expect(shownErrorTitle(other)).not.toContain('Select');
  });

  it('name what stops a build of a prepared model that no longer fits, its file as it comes', async () => {
    const file = 'C:\\models\\textures\\Face.png';
    await act(() => setLanguage('zh-CN'));
    for (const line of ERROR_TITLE_TEXTS.prepared) {
      const shown = shownErrorTitle(line.replace('{path}', file).replace('{number}', '2'));
      // The app's own file keeps its name too.
      expect(shown.replace(file, '').replace('analysis.json', ''), line).not.toMatch(/[A-Za-z]/);
      expect(shown.includes(file)).toBe(line.includes('{path}'));
      if (line.includes('Load and check only')) expect(shown).toContain(`“${t('Load and check only')}”`);
    }
  });

  it('name a file whose path in the workspace is too long for Blender, with both numbers', async () => {
    const end = ' is too long for Blender: it would have 261 characters in the workspace, and Blender opens only paths shorter than 260.';
    const files = { 'the model file': '模型文件', 'a file of the gun': '枪械所用的文件', 'a file of attached prop 2': '附加的道具 2 所用的文件', "the object's file": '技能物体的文件' };
    for (const file of Object.keys(files)) expect(shownErrorTitle(`The path of ${file} (my hero.fbx)${end}`)).toBe(`The path of ${file} (my hero.fbx)${end}`);
    await act(() => setLanguage('zh-CN'));
    for (const [file, shown] of Object.entries(files)) expect(shownErrorTitle(`The path of ${file} (my hero.fbx)${end}`)).toBe(`${shown}（my hero.fbx）的路径对 Blender 来说太长：它在工作区中将有 261 个字符，而 Blender 只能打开短于 260 个字符的路径。`);
    expect(shownErrorTitle('The path of the gun file (gun.pmx) is too long for Blender: it has 260 characters, and Blender opens only paths shorter than 260.')).toBe('枪械文件（gun.pmx）的路径对 Blender 来说太长：它有 260 个字符，而 Blender 只能打开短于 260 个字符的路径。');
    expect(shownErrorTitle("The path of hazev2_head.vmat is too long for the game's tools: it has 266 characters, and they open only paths shorter than 260.")).toBe('hazev2_head.vmat 的路径对游戏工具来说太长：它有 266 个字符，而这些工具只能打开短于 260 个字符的路径。');
    for (const [folder, shown] of [['Community SDK', '社区 SDK '], ['Model compiler toolset', '模型编译器工具集']]) expect(shownErrorTitle(`The ${folder} folder is too deep for the game's tools: the path of walk.vnmclip_c there has 270 characters, and they open only paths shorter than 260.`)).toBe(`${shown}文件夹对游戏工具来说太深：其中 walk.vnmclip_c 的路径有 270 个字符，而这些工具只能打开短于 260 个字符的路径。`);
    expect(shownErrorTitle('The Workspace folder is too long for Blender: a file the app puts there would have a path of 260 characters, and Blender opens only paths shorter than 260.')).toContain('将有 260 个字符');
  });

  it('says which archive of the game could not be read', async () => {
    const lines = { 'Could not read the game archive': '无法读取游戏资源包', "Could not read the game's own archive in the Deadlock installation": '无法读取“Deadlock 安装位置”中的游戏资源包' };
    for (const line of Object.keys(lines)) expect(shownErrorTitle(line)).toBe(line);
    await act(() => setLanguage('zh-CN'));
    for (const [line, shown] of Object.entries(lines)) expect(shownErrorTitle(line)).toBe(shown);
  });

  it('names the name picture whose file cannot be opened, with the file and the reason as they come', async () => {
    const line = 'Your name picture C:\\art\\name.svg could not be used: The system cannot find the file specified. (os error 2)';
    expect(shownErrorTitle(line)).toBe(line);
    await act(() => setLanguage('zh-CN'));
    expect(shownErrorTitle(line)).toBe('无法使用你的名称图片 C:\\art\\name.svg：The system cannot find the file specified. (os error 2)');
  });

  it('names any other file of the project that is gone, with the file and the reason as they come', async () => {
    const why = 'The system cannot find the file specified. (os error 2)', file = 'C:\\art\\own file.glb';
    const lines = {
      'The model file cannot be opened': '无法打开模型文件', 'The gun file cannot be opened': '无法打开枪械文件', 'The garment file cannot be opened': '无法打开服装文件',
      'The file of attached prop 2 cannot be opened': '无法打开附加的道具 2 的文件', 'The tested cloth model cannot be opened': '无法打开已验证的布料模型',
      'The texture chosen for materials/skin.vmat (color) cannot be opened': '无法打开为 materials/skin.vmat（color）选择的贴图',
    };
    for (const line of Object.keys(lines)) expect(shownErrorTitle(`${line}: ${file}: ${why}`)).toBe(`${line}: ${file}: ${why}`);
    await act(() => setLanguage('zh-CN'));
    for (const [line, shown] of Object.entries(lines)) expect(shownErrorTitle(`${line}: ${file}: ${why}`)).toBe(`${shown}：${file}：${why}`);
    expect(shownErrorTitle(`Could not load alternate-form project ${file}: ${why}`)).toBe(`无法加载其他形态的项目 ${file}：${why}`);
  });

  it('says what does not fit in a garment that Blender refuses, with its names as they come', async () => {
    const line = 'Clothing has unweighted vertices: Cone. Weight the fitted garment to the same source rig in Blender before importing.';
    expect(shownErrorTitle(line)).toBe(line);
    await act(() => setLanguage('zh-CN'));
    expect(shownErrorTitle(line)).toBe('服装有未加权的顶点：Cone。导入前，请在 Blender 中把适配好的服装按同一源骨架加权。');
    for (const other of ['Clothing references an armature outside its imported scene. Include its matching rest rig in the clothing source: Cone', 'Clothing weights reference bones outside the character rig: a, b', 'Clothing uses a different rest skeleton. Fit and weight the garment on the same character rig before importing.', 'Clothing rest transform differs from the character at spine. Export both in the same rest pose, coordinates and scale.'])
      expect(shownErrorTitle(other), other).toMatch(/^服装/);
  });

  it('says in Chinese that a project without a replacement model has nothing to build', async () => {
    const line = ERROR_TITLE_TEXTS.other[0];
    expect(line).toContain('or include a replacement model before building.');
    await act(() => setLanguage('zh-CN'));
    expect(shownBackendMessage(line, undefined)).not.toMatch(/[A-Za-z]/);
  });

  it('take a setup line, a check-list item or a Motion reason the back end stopped with, and leave any other as it came', async () => {
    await act(() => setLanguage('zh-CN'));
    expect(shownErrorTitle('Model toolset must be separate from the original Deadlock installation.')).toBe('模型工具集必须与原始 Deadlock 安装位置分开。');
    expect(shownErrorTitle('Choose a supported Model fitting option in Fit & review.')).not.toMatch(/[A-Za-z]{3}/);
    expect(shownErrorTitle(taken.TAKEN_TARGET_SINGLE_POSE)).not.toMatch(/[A-Za-z]/);
    expect(shownErrorTitle('Something the app does not know')).toBe('Something the app does not know');
  });

  it('is what an error notice and its notification draw, and the back end’s own translation still wins', async () => {
    await act(() => setLanguage('zh-CN'));
    expect(shownBackendMessage(made.NO_RIG, undefined)).toBe('此文件中没有带有你准备好的角色骨骼的骨架。');
    expect(shownBackendMessage(made.NO_RIG, { 'zh-CN': { message: '后端的译文' } })).toBe('后端的译文');
    expect(shownTitle({ title: made.NO_RIG, details: '' } as Parameters<typeof shownTitle>[0])).toBe('此文件中没有带有你准备好的角色骨骼的骨架。');
    render(<ErrorNotice title={made.NO_RIG} details="detail" shownTitle={shownBackendMessage(made.NO_RIG, undefined)} />);
    expect(screen.getByText('此文件中没有带有你准备好的角色骨骼的骨架。')).toBeInTheDocument();
  });
});
