import { renderHook, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { forgetGoneFiles, useGoneFiles } from '../extras/goneFiles';
import { MIRROR_KEY, setLanguage } from '../i18n';
import type { Project } from '../models';
import { forgetMakeAgain, clipName, madeAgain, markMakeAgain } from './madeChecks';
import type { FitReport } from './motionTypes';
import { fitKey, type ClipItem } from './motionCatalog';
import { stopLine } from './stopLine';

const project = { id: 'p', dmx: 'C:/mod/model.dmx', customization: { enabled: true } } as unknown as Project;
const item = (name: string, made: boolean, index: number): ClipItem => ({
  entry: { name, label: name, target: `clips/${name}.vnmclip_c`, group: 'other' } as never, index, derived: null, unnamed: false,
  row: { enabled: true, source: made ? `C:/art/${name}.blend` : `C:/art/${name}.vnmclip_c`, target: `clips/${name}.vnmclip_c`, allow_shared: false, ...(made ? { made: { action: name, mode: 'as_it_looks' } } : {}) } as never,
});
const made = [item('Wave', true, 0), item('Bow', true, 1)], file = item('Jump', false, 2);
const bad = new Map<string, FitReport | 'checking' | Error>([[fitKey(file.entry.target, file.row!.source!), { kind: 'compiled', fits: false, checks: [] } as never]]);
const native = vi.hoisted(() => ({ filesGone: vi.fn() }));
vi.mock('../api', async original => ({ ...await original<object>(), api: native }));
afterEach(async () => { forgetMakeAgain(); forgetGoneFiles(); await setLanguage('en'); localStorage.removeItem(MIRROR_KEY); });

describe('the bar’s line about the clips a build stops at', () => {
  it('names one clip, counts several, and says how many of another kind there are', () => {
    expect(stopLine(project, [...made, file], new Map())).toBe('');
    expect(stopLine(project, [...made, file], bad)).toBe('“Jump” does not fit the game’s clip. The clip’s card says what differs.');
    markMakeAgain(project, made[0].row!, true);
    expect(stopLine(project, made, bad)).toBe('“Wave” has to be made again. Click Make it again in the clip’s card.');
    expect(stopLine(project, [...made, file], bad)).toBe('“Wave” has to be made again. Click Make it again in the clip’s card. 1 more clip is marked.');
    markMakeAgain(project, made[1].row!, true);
    expect(stopLine(project, made, bad)).toBe('2 clips have to be made again. Click Make it again in each clip’s card.');
  });
  it('says where to put back or choose again a file that is gone, before every other mark', async () => {
    const gone = async (rows: ClipItem[]) => {
      forgetGoneFiles();
      native.filesGone.mockImplementation(async (paths: string[]) => paths.map(path => rows.some(row => row.row!.source === path)));
      const { unmount } = renderHook(() => useGoneFiles([...made, file].map(row => row.row!.source)));
      await waitFor(() => expect(stopLine(project, rows.slice(0, 1), new Map())).toContain('Put '));
      unmount();
    };
    markMakeAgain(project, made[0].row!, true);
    await gone([file]);
    expect(stopLine(project, [...made, file], bad)).toBe('“Jump”: its file is not where it was. Put it back, or choose it again in the clip’s card. 1 more clip is marked.');
    await gone(made);
    expect(stopLine(project, made, bad)).toBe('2 clips: their files are not where they were. Put them back, or choose them again in the clips’ cards.');
  });
  it('gives the reason of one refused clip, and sends several to their cards', async () => {
    const refuse = (row: ClipItem, reason: string) => madeAgain.tell(clipName(project, row.row)!, { refused: reason }, madeAgain.moment());
    refuse(made[0], 'A reason nobody translated');
    expect(stopLine(project, made, new Map())).toBe('“Wave”: A reason nobody translated.');
    await setLanguage('zh-CN');
    // A reason the app has no Chinese for keeps the stop of its own language.
    expect(stopLine(project, made, new Map())).toBe('“Wave”：A reason nobody translated.');
    await setLanguage('en');
    refuse(made[1], 'Another one');
    expect(stopLine(project, made, new Map())).toBe('2 clips cannot be built as they are. Each clip’s card says why.');
  });
  it('names the clip in Chinese too', async () => {
    markMakeAgain(project, made[0].row!, true);
    await setLanguage('zh-CN');
    expect(stopLine(project, [...made, file], bad)).toMatch(/^“Wave”需要重新制作。请在该片段的卡片中点击“重新制作”。另有 1 个动画片段带有标记。$/);
  });
});
