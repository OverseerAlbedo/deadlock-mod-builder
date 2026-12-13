import { act, cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';
import { setLanguage, t } from '../i18n';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { ERROR_TITLE_TEXTS, shownErrorTitle } from './errorTitles';
import { shownBackendMessage, shownTitle } from './Notifications';
import { ErrorNotice } from './Primitives';
import * as taken from '../motion/takenTypes';
import * as made from '../motion/makeTypes';
import { OBJECT_NEEDS_CURRENT_SDK } from '../extras/objectTypes';

const crate = (name: string, files: string[]) => files.map(file => `src-tauri/crates/${name}/src/${file}.rs`);
const RUST = {
  taken: [...crate('deadlock-components', ['hero_clips']), ...crate('deadlock-project', ['taken_clip'])],
  made: [...crate('deadlock-components', ['made_clips']), ...crate('deadlock-preparation', ['clip_making', 'clip_author']), 'src-tauri/crates/deadlock-preparation/resources/blender/animation_export.py'],
  other: [...crate('deadlock-components', ['face_clips', 'name_pictures', 'ability_objects']), ...crate('deadlock-pipeline', ['ability_objects', 'reload_door_build']), ...crate('deadlock-preparation', ['weapon'])],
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
/** The templates whose fixed parts (six characters or more) are in none of `files`. */
const missingIn = (templates: readonly string[], files: readonly string[]) => {
  const raw = files.map(rustText);
  const group = raw.flatMap(constsOf);
  const texts = raw.map(text => sourceText(text, new Map([...group, ...constsOf(text)])));
  return templates.filter(template => template.split(/\{\w+\}/).map(part => part.trim()).filter(part => part.length >= 6).some(part => !texts.some(text => text.includes(part))));
};

afterEach(async () => { cleanup(); await act(() => setLanguage('en')); });

describe('error titles the back end writes', () => {
  it('follow the English the Rust code and the scripts write', () => {
    for (const [group, templates] of Object.entries(ERROR_TITLE_TEXTS)) expect(missingIn(templates, RUST[group as keyof typeof RUST]), group).toEqual([]);
  });

  it('read in Chinese, numbers, names and paths as they come', async () => {
    const lines = [
      taken.TAKEN_WAYS_OFF, taken.TAKEN_TURN_OFF, taken.TAKEN_TURN_NOT_HOVERED, taken.TAKEN_NOT_BOTH, taken.TAKEN_NO_FILE, taken.TAKEN_BAD_SOURCE, taken.TAKEN_BAD_START,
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
