import { useEffect, useRef, useState, type ReactElement } from 'react';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cleanup, act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Project, ResourceReplacement } from '../models';
import { ARCHIVE, archiveUnread, expectBeside, FAILURES } from '../components/archiveUnread';
import { SettingsDoor } from '../components/OpenSettings';
import type { AnimationEntry, CatalogEntry, ComponentCatalog } from '../components/AssetCatalog';
import type { PreviewScene } from '../preview/packet';
import { HistoryContext, type HistoryControls } from '../history/useProjectHistory';
import { ProjectHistory } from '../history/projectHistory';
import { forgetClipPackets } from '../motion/ClipPlayer';
import { forgetTakenState } from '../motion/TakeClip';
import { forgetMadeState } from '../motion/MakeClip';
import { MotionPage } from '../motion/MotionPage';
import type { MadeReport } from '../motion/makeTypes';
import type { TakenReport, TakenSources } from '../motion/takenTypes';
import { ExtrasWorkspace } from '../extras/ExtrasPage';
import { TAG_TOO_LONG, type HeroTagsState } from '../extras/heroTags';
import { SelectScreenPage } from './SelectScreenPage';
import { clothStaysBehind, replacementMoves } from '../motion/menuCloth';
import { clearExtraMediaCache } from '../extras/media';
import { forgetGoneFiles } from '../extras/goneFiles';
import { forgetHeroTagStates, resetQuestion } from './HeroTagsEditor';
import { setLanguage, t } from '../i18n';
import { askRow } from '../askedRow';
import { NOT_MADE } from '../motion/makeTypes';
import { markPicture } from '../extras/pictureChecks';
import { resetHeroTags } from '../build/heroTagsCheck';
import { acceptNotice, forgetReachNotices, NOTICES_ACCEPTED } from '../components/reachNotices';
import reference from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const native = vi.hoisted(() => ({
  motionCatalog: vi.fn(), clipFit: vi.fn(), clipPreview: vi.fn(), validateAssetPath: vi.fn(), previewExtra: vi.fn(), heroTagsState: vi.fn(), extrasReadable: vi.fn(),
  madeClipCheck: vi.fn(), madeClipReport: vi.fn(), madeClipPreview: vi.fn(), takenClipCheck: vi.fn(), takenClipHeroes: vi.fn(), takenClipSources: vi.fn(), takenClipReport: vi.fn(), takenClipPreview: vi.fn(),
  checkHeroTags: vi.fn(), rebuildHeroTags: vi.fn(), filesGone: vi.fn(), fileStamps: vi.fn(), rowStates: vi.fn(),
}));
vi.mock('../api', async original => ({ ...await original<typeof import('../api')>(), api: native }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }));
const probe = vi.hoisted(() => ({ mounts: 0, unmounts: 0 }));
vi.mock('../motion/ClipViewport', () => ({ default: function Probe({ main, gameView }: { main: { header: { clips: { name: string; which: string }[] } }; gameView?: { fov: number } | null }) {
  useEffect(() => { probe.mounts++; return () => { probe.unmounts++; }; }, []);
  return <div data-testid="clip-view" data-game-view={gameView ? String(gameView.fov) : undefined}>{main.header.clips[0].name}:{main.header.clips[0].which}</div>;
} }));

const HERO = 'models/heroes_wip/sample/sample.vmdl_c';
const OTHER = 'models/heroes_wip/other/other.vmdl';
const target = (label: string) => `models/heroes_wip/sample/clips/${label}.vnmclip_c`;
const clip = (label: string, extra: Partial<AnimationEntry> = {}): AnimationEntry => ({
  path: target(label), target: target(label), label, supported: true, skeleton: 'models/heroes_wip/sample/sample.vnmskel', frames: 11, duration: 0.3333, tracks: 72, events: 0, additive: false,
  name: label.replace(/_/g, ' '), group: 'other', graph_named: true, ...extra,
});
const ENTRIES = [
  clip('run_n', { group: 'movement', name: 'Run, forward', frames: 25, duration: 0.8 }),
  clip('ui_hero_select', { name: 'Menu screen: hero select', menu_screen: 'held' }),
  clip('ui_hero_pose', { name: 'Menu screen: hero pose', menu_screen: 'held' }),
  clip('ui_shop', { name: 'Menu screen: shop', menu_screen: 'moving', frames: 61, duration: 2 }),
];
const ROSTER = 'panorama/images/heroes/sample_vertical_psd.vtex_c';
const icon = (path: string, extra: Partial<CatalogEntry> = {}): CatalogEntry => ({ path, target: path, label: path.split('/').pop()!.replace(/_psd\.vtex_c$|\.vsvg_c$/, '').replace(/_/g, ' '), supported: true, width: 120, height: 200, original_sha256: 'aa', ...extra });
// The ability pictures: each ability's own picture at its place 1 to 4, as the catalog labels it, and a
// buff picture that ability 3 reaches (same group and place, named by the ability's definition).
const ABILITY_NAMES = ['First Strike', 'Second Wind', 'Third Eye', 'Fourth Wall'];
const ABILITY = (slot: number) => `panorama/images/hud/abilities/sample/sample_ability${slot}_psd.vtex_c`;
const ability = (slot: number) => icon(ABILITY(slot), { label: ABILITY_NAMES[slot - 1], width: 128, height: 128, select_screen: 'ability', picture: { group: 'ability', slot, order: slot, place: `Ability ${slot} in the ability bar` } });
const BUFF = 'panorama/images/hud/modifiers/sample_buff_psd.vtex_c';
const ICONS = [icon('panorama/images/heroes/sample_card_psd.vtex_c'), icon(ROSTER, { select_screen: 'roster' }), icon('panorama/images/heroes/hero_names/sample.vsvg_c', { supported: false, select_screen: 'name' }),
  ability(1), ability(2), ability(3), ability(4), icon(BUFF, { label: 'Third Eye buff', picture: { group: 'ability', slot: 3, order: 3, place: 'Named by the definition of Third Eye' } })];
const assets: ComponentCatalog = { hero_path: HERO, icons: ICONS, animations: [], effects: [], audio: [], variants: [], animation_unavailable: null, warnings: [] };
const TAGS: HeroTagsState = { settable: true, keys: ['Citadel_Sample_HeroTag_1', 'Citadel_Sample_HeroTag_2', 'Citadel_Sample_HeroTag_3'], tags: ['Sniper', 'Soaring', 'One Shot Kill'], languages: ['english'], max_tags: 3, max_tag_chars: 24 };
const base = { ...reference.cases[1].expected, original_model: HERO, hero_name: 'Sample', dmx: 'C:\\work\\prepared.dmx', animation_policy: 'preserve', ag2_mode: 'auto' } as unknown as Project;
const withCustomization = (extra: Record<string, unknown> = {}) => ({ ...base, customization: { ...base.customization, enabled: true, animations: [], ...extra } }) as Project;
const MADE = { action: 'Select', mode: 'as_it_looks', switches: null, clip_frames: 11, clip_seconds: 0.3333, action_seconds: 0.3333, plays_from: 0, plays_to: 0.3333, stretch: 1, follow: [], carried: [], between: [], kept_count: 0, kept_kinds: {},
  kept_examples: {}, not_in_clip: [], still_made_moving: [], still_new_fixed_value: [], still_held: [], still_kept_game_value: [], ranges_refitted: [], ranges_clamped: [], words_per_frame: [0, 0],
  loop_gap_degrees: 0, loop_gap_inches: 0, loop_blend_seconds: null, drift_removed_inches: null, feet_lowest_inches: null, feet_highest_inches: null } as unknown as MadeReport;
const REPORT: TakenReport = { made: MADE, source_name: 'Other', driven: ['pelvis', 'head'], own: [], not_matched: [], speed_percent: 0, size: 1 };
const SOURCES: TakenSources = { target: target('ui_hero_select'), hero: OTHER, clips: [{ clip: 'models/heroes_wip/other/clips/ui_hero_select.vnmclip_c', label: 'ui_hero_select', name: 'Menu screen: hero select', group: 'other', seconds: 0.3333, frames: 11, rank: 0, usable: true }] };
function packet(name: string, which = 'game', frames = 4) {
  const header = new TextEncoder().encode(JSON.stringify({ bones: [{ name: 'root', parent: -1, position: [0, 0, 0] }], clips: [{ name, sources: [name], fps: 30, frames, segments: [frames], offset: 0, duration: frames > 1 ? (frames - 1) / 30 : 0, clip_frames: frames, additive: false, blend_may_differ: false, cut: false, which, marks: [] }] }));
  const start = Math.ceil((4 + header.length) / 4) * 4, out = new ArrayBuffer(start + frames * 48);
  new DataView(out).setUint32(0, header.length, true); new Uint8Array(out, 4, header.length).set(header);
  return out;
}
const scene = { metadata: { bounds: { min: [0, 0, 0], max: [1, 1, 2] }, meshes: [], bones: [] } } as unknown as PreviewScene;

let history = new ProjectHistory();
let writes = 0;
function Page({ initial, expert = true, catalog = assets, preview = scene, motion = false, next }: { initial: Project; expert?: boolean; catalog?: ComponentCatalog | null; preview?: PreviewScene | null; motion?: boolean; next?: () => void }) {
  const [project, setProject] = useState(initial);
  const ref = useRef(project);
  const controls: HistoryControls = { canUndo: false, canRedo: false, undo: () => undefined, redo: () => undefined, gesture: on => history.gesture(on), fence: () => history.fence() };
  const update = (next: Project) => { writes++; history.record(ref.current, next); ref.current = next; setProject(next); };
  const undo = () => { const step = history.nextUndo(); if (!step) return; history.undone(); ref.current = step.before; setProject(step.before); };
  return <HistoryContext.Provider value={controls}>
    {motion ? <MotionPage project={project} update={update} disabled={false} fail={vi.fn()} preview={preview} load={vi.fn()} openSelectScreen={vi.fn()}/>
      : <SelectScreenPage next={next} project={project} update={update} disabled={false} fail={vi.fn()} preview={preview} load={vi.fn()} catalog={catalog} discover={vi.fn()} expert={expert}/>}
    <button type="button" onClick={undo}>Test undo</button>
    <output data-testid="saved">{JSON.stringify(project)}</output>
  </HistoryContext.Provider>;
}
const saved = () => JSON.parse(screen.getByTestId('saved').textContent!) as Project;
const menuList = () => screen.getByRole('region', { name: 'Menu animations' });
const lit = () => document.querySelector('.ss-map')!.getAttribute('data-lit');
/** A numbered box of the page (a tab: its title, then its value). */
const box = (title: string) => screen.getByRole('tab', { name: new RegExp(`^${title}`) });
/** Opens the page; `part` opens that box's panel too (the others stay mounted, hidden). */
async function open(ui: ReactElement, part?: string) {
  const view = render(ui);
  await waitFor(() => expect(menuList().querySelector('.ss-row')).not.toBeNull());
  if (part) fireEvent.click(box(part));
  return view;
}

beforeEach(() => {
  vi.clearAllMocks(); native.rowStates.mockRejectedValue({ message: 'Choose a workspace' }); forgetGoneFiles(); forgetClipPackets(); forgetMadeState(); forgetTakenState(); forgetHeroTagStates(); resetHeroTags(); native.checkHeroTags.mockReset(); probe.mounts = 0; probe.unmounts = 0; history = new ProjectHistory(); writes = 0;
  native.motionCatalog.mockImplementation(async () => ({ hero_path: HERO, animations: ENTRIES }));
  native.clipFit.mockResolvedValue({ kind: 'compiled', fits: true, checks: [] });
  native.clipPreview.mockImplementation(async (_p: Project, path: string) => packet(path.split('/').pop()!.replace('.vnmclip_c', '')));
  native.previewExtra.mockRejectedValue(new Error('Preview unavailable'));
  native.heroTagsState.mockResolvedValue(TAGS);
  native.takenClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null }));
  native.takenClipHeroes.mockResolvedValue([{ hero: OTHER, name: 'Other', usable: true }]);
  native.takenClipSources.mockResolvedValue(SOURCES);
  native.takenClipReport.mockResolvedValue(REPORT);
  native.takenClipPreview.mockImplementation(async () => packet('ui_hero_select', 'taken'));
});

describe('A picture or clip of the page whose own file is not on the disk', () => {
  const GONE = 'File not found', GAME = 'Changed by a game update';
  const picture = (target: string, source: string, extra = {}): ResourceReplacement => ({ enabled: true, source, target, allow_shared: false, original_sha256: 'aa', ...extra });
  let gone: string[] = [];
  beforeEach(() => { gone = []; native.filesGone.mockImplementation(async (paths: string[]) => paths.map(path => gone.includes(path))); });
  const back = async () => { fireEvent.focus(window); await act(async () => {}); };
  const region = (name: string) => screen.getByRole('region', { name });

  it('chooses the menu animation or the ability picture a failure names', async () => {
    await open(<Page initial={withCustomization({ icons: [picture(ABILITY(1), 'C:/art/one.png'), picture(ABILITY(3), 'C:/art/three.png')], animations: [{ enabled: true, source: 'C:/art/own.vnmclip_c', target: target('ui_hero_select'), allow_shared: false }, { enabled: true, source: 'C:/art/own.vnmclip_c', target: target('ui_shop'), allow_shared: false }] })}/>, 'Ability pictures');
    act(() => askRow(`Animation ${target('ui_shop')}: This game asset changed.`));
    await waitFor(() => expect(document.querySelector('.ss-row.selected')).toHaveTextContent('shop'));
    act(() => askRow(`Ability picture ${ABILITY(3)}: This game asset changed.`));
    await waitFor(() => expect(document.querySelector('.ss-ab.selected')).toHaveTextContent('Third Eye'));
  });
  it('says so on the box, the tile and the editor of the pictures, and still counts it', async () => {
    gone = ['C:/art/card.png', 'C:/art/two.png'];
    native.previewExtra.mockImplementation((request: { source?: string }) => request.source ? Promise.reject({ message: 'Unsupported replacement file' }) : Promise.reject({ message: 'busy' }));
    await open(<Page initial={withCustomization({ icons: [picture(ROSTER, 'C:/art/card.png'), picture(ABILITY(1), 'C:/art/one.png'), picture(ABILITY(2), 'C:/art/two.png')] })}/>, 'Roster picture');
    await waitFor(() => expect(box('Roster picture')).toHaveTextContent(GONE));
    expect(native.filesGone.mock.calls[0]).toEqual([['C:/art/card.png', 'C:/art/one.png', 'C:/art/two.png']]);
    expect(box('Roster picture')).toHaveClass('attention');
    expect(region('Roster picture')).toHaveTextContent('Put it back, or click Change file and choose it where it is now.');
    expect(region('Roster picture')).not.toHaveTextContent('Unsupported replacement file');
    expect(region('Roster picture').querySelector('.extra-pill')).toHaveTextContent(GONE);
    expect(region('Roster picture').querySelector('.extra-pill')).toHaveClass('attention');
    fireEvent.click(box('Ability pictures'));
    // A box that counts keeps its count, here and in the bar at the foot; the word is the whole box's tooltip.
    expect(box('Ability pictures')).toHaveClass('attention');
    expect(box('Ability pictures')).toHaveTextContent('2 of 4 replaced');
    expect(box('Ability pictures')).not.toHaveTextContent(GONE);
    expect(box('Ability pictures')).toHaveAttribute('title', GONE);
    expect(box('Roster picture')).toHaveAttribute('title', GONE);
    expect(document.querySelector('.studio-action-bar')).toHaveClass('attention');
    expect(document.querySelector('.studio-action-text')).toHaveTextContent(`Roster picture ${GONE} · Ability pictures 2 of 4 replaced`);
    expect(document.querySelector('.studio-action-text p')).toHaveTextContent(`Look at what is marked in Roster picture (${GONE}), Ability pictures (${GONE}).`);
    const part = region('Ability pictures');
    expect(part).toHaveTextContent('2 of 4 replaced');
    const tiles = [...part.querySelectorAll('.ss-ab-state')];
    expect(tiles.map(tile => tile.textContent)).toEqual(['Replaced', GONE, 'the game’s picture', 'the game’s picture']);
    expect(tiles[1]).toHaveClass('attention');
    fireEvent.click(tiles[1].closest('button')!);
    await act(async () => {});
    expect(part).toHaveTextContent('Put it back, or click Change file and choose it where it is now.');
    gone = [];
    await back();
    expect(box('Roster picture')).toHaveTextContent('Replaced');
    expect(box('Ability pictures')).toHaveTextContent('2 of 4 replaced');
    expect(box('Ability pictures')).toHaveClass('changed');
    expect(document.querySelector('.studio-action-bar')).toHaveClass('changed');
    expect(box('Ability pictures')).not.toHaveAttribute('title');
    expect(part).not.toHaveTextContent(GONE);
    expect(writes).toBe(0);
  });

  it('keeps Paused, and says a game update only once the file is back', async () => {
    gone = ['C:/art/card.png', 'C:/art/one.png'];
    await open(<Page initial={withCustomization({ icons: [picture(ROSTER, 'C:/art/card.png', { enabled: false }), picture(ABILITY(1), 'C:/art/one.png', { original_sha256: 'bb' })] })}/>, 'Ability pictures');
    await waitFor(() => expect(box('Ability pictures')).toHaveAttribute('title', GONE));
    expect(box('Roster picture')).toHaveTextContent('Paused');
    expect(box('Roster picture')).not.toHaveClass('attention');
    expect(screen.queryByRole('button', { name: 'Keep my replacement' })).toBeNull();
    gone = [];
    await back();
    expect(box('Ability pictures')).toHaveClass('attention');
    expect(box('Ability pictures')).toHaveTextContent('1 of 4 replaced');
    expect(box('Ability pictures')).toHaveAttribute('title', GAME);
    expect(screen.getByRole('button', { name: 'Keep my replacement' })).toBeInTheDocument();
  });

  it('marks the box of a menu animation that has to be made again when the page opens, before its card has an answer', async () => {
    native.madeClipReport.mockImplementation(() => new Promise(() => undefined));
    native.rowStates.mockImplementation(async () => ({ objects: [], clips: [{ index: 0, target: target('ui_hero_pose'), source: 'C:/art/moves.blend', state: 'again' }] }));
    await open(<Page initial={withCustomization({ animations: [{ enabled: true, source: 'C:/art/moves.blend', target: target('ui_hero_pose'), allow_shared: false, made: { action: 'Wave', mode: 'as_it_looks', bones: 'all' } }] })}/>, 'Roster picture');
    await waitFor(() => expect(box('Menu animations')).toHaveAttribute('title', 'Make again'));
    expect(box('Menu animations')).toHaveClass('attention');
  });

  it('marks a refused menu animation with its reason, and names it on the box before one that has to be made again', async () => {
    native.madeClipReport.mockImplementation(() => new Promise(() => undefined));
    const row = (name: string, action: string) => ({ enabled: true, source: 'C:/art/moves.blend', target: target(name), allow_shared: false, made: { action, mode: 'as_it_looks', bones: 'all' } });
    native.rowStates.mockImplementation(async () => ({ objects: [], clips: [{ index: 0, target: 'told', source: 'C:/art/moves.blend', state: 'again' }, { index: 1, target: 'told', source: 'C:/art/moves.blend', state: 'refused', reason: 'No.' }] }));
    await open(<Page initial={withCustomization({ animations: [row('ui_hero_pose', 'Wave'), row('ui_hero_select', 'Bow')] })}/>);
    await waitFor(() => expect(box('Menu animations')).toHaveAttribute('title', 'Needs attention'));
    const badge = menuList().querySelector('.clip-row-badge.refused')!;
    expect(badge).toHaveTextContent('Needs attention');
    expect(badge.closest('button')).toHaveAttribute('title', 'No.');
    expect(menuList().querySelector('.clip-row-badge.not_made')).toHaveTextContent('Make again');
    expect(document.querySelector('.studio-action-text p')).toHaveTextContent(/^“.+”: No\. 1 more clip is marked\.$/);
  });

  it('marks a refused menu animation alone where another is made from the same animation, also after a click on that one', async () => {
    const row = (name: string) => ({ enabled: true, source: 'C:/art/moves.blend', target: target(name), allow_shared: false, made: { action: 'Wave', mode: 'as_it_looks', bones: 'all' } });
    native.madeClipReport.mockImplementation(() => new Promise(() => undefined));
    native.rowStates.mockImplementation(async () => ({ objects: [], clips: [{ index: 0, target: 'told', source: 'C:/art/moves.blend', state: 'fine' }, { index: 1, target: 'told', source: 'C:/art/moves.blend', state: 'refused', reason: 'No.' }] }));
    await open(<Page initial={withCustomization({ animations: [row('ui_hero_pose'), row('ui_hero_select')] })}/>);
    const rows = () => [...menuList().querySelectorAll('.clip-row-badge')].map(badge => badge.textContent).filter(text => text === 'Needs attention' || text === 'Replaced').sort();
    await waitFor(() => expect(rows()).toEqual(['Needs attention', 'Replaced']));
    fireEvent.click([...menuList().querySelectorAll('.clip-row-badge')].find(badge => badge.textContent === 'Replaced')!.closest('button')!);
    await back();
    expect(rows()).toEqual(['Needs attention', 'Replaced']);
    expect(document.querySelector('.studio-action-text p')).toHaveTextContent(/^“.+”: No\.$/);
  });

  it('marks a menu animation made from an animation file that changed since, in its row and its box, once the window is back', async () => {
    let time = 1;
    const made = { action: 'Wave', mode: 'as_it_looks', switches: { new_fixed_values: true, refit_ranges: true, still_to_moving: true }, clip_frames: 11, clip_seconds: 0.33, action_seconds: 0.33, plays_from: 0, plays_to: 0.33, stretch: 1, follow: [], carried: [], between: [], kept_count: 0, kept_kinds: {}, kept_examples: {}, not_in_clip: [], still_made_moving: [], still_new_fixed_value: [], still_held: [], still_kept_game_value: [], ranges_refitted: [], ranges_clamped: [], words_per_frame: [75, 78], loop_gap_degrees: 0, loop_gap_inches: 0, loop_blend_seconds: null, drift_removed_inches: 0, feet_lowest_inches: 0, feet_highest_inches: 0 };
    native.madeClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null, fit_error: null }));
    native.fileStamps.mockImplementation(async (paths: string[]) => paths.map(() => ({ len: 10, modified_ms: time })));
    native.madeClipReport.mockImplementation(async () => { if (time > 1) throw { message: NOT_MADE }; return made; });
    native.madeClipPreview.mockRejectedValue({ message: 'busy' });
    await open(<Page initial={withCustomization({ animations: [{ enabled: true, source: 'C:/art/moves.blend', target: target('ui_hero_pose'), allow_shared: false, made: { action: 'Wave', mode: 'as_it_looks', bones: 'all' } as never }] })}/>);
    await act(async () => {});
    expect(box('Menu animations')).toHaveClass('changed');
    time = 2;
    await back();
    await waitFor(() => expect(menuList().querySelector('.clip-row-badge.not_made')).toHaveTextContent('Make again'));
    expect(box('Menu animations')).toHaveClass('attention');
    expect(box('Menu animations')).toHaveAttribute('title', 'Make again');
    expect(box('Menu animations')).toHaveTextContent('1 of 3 changed');
    expect(document.querySelector('.studio-action-bar')).toHaveClass('attention');
    native.madeClipReport.mockReset(); native.fileStamps.mockReset();
  });
  it('says so of a menu animation’s clip file in its row, its box and its card, and keeps the count', async () => {
    gone = ['C:/clips/pose.vnmclip_c'];
    native.clipFit.mockRejectedValue({ message: 'Unsupported replacement file' });
    await open(<Page initial={withCustomization({ animations: [{ enabled: true, source: 'C:/clips/pose.vnmclip_c', target: target('ui_hero_pose'), allow_shared: false }] })}/>);
    await waitFor(() => expect(menuList().querySelector('.clip-row-badge')).toHaveTextContent(GONE));
    expect(menuList().querySelector('.clip-row-badge')).toHaveClass('gone');
    expect(menuList()).toHaveTextContent('1 of 3 changed');
    expect(box('Menu animations')).toHaveClass('attention');
    expect(box('Menu animations')).toHaveTextContent('1 of 3 changed');
    expect(box('Menu animations')).toHaveAttribute('title', GONE);
    expect(document.querySelector('.studio-action-text')).toHaveTextContent('Menu animations 1 of 3 changed');
    const card = region('Clip Menu screen: hero pose');
    expect(card).toHaveTextContent('Put it back, or click Replace… and choose it where it is now.');
    expect(card).not.toHaveTextContent('Unsupported');
    expect(within(card).getByRole('button', { name: 'Replace…' })).toBeEnabled();
    gone = [];
    await back();
    expect(menuList().querySelector('.clip-row-badge')).toHaveTextContent('Replaced');
    expect(box('Menu animations')).toHaveTextContent('1 of 3 changed');
  });

  it('marks a picture that is none, on its box, its tile and the bar, and still counts it', async () => {
    await open(<Page initial={withCustomization({ icons: [picture(ROSTER, 'C:/art/card.png'), picture(ABILITY(1), 'C:/art/one.png')] })}/>, 'Ability pictures');
    act(() => { markPicture('C:/art/card.png', false); markPicture('C:/art/one.png', false); });
    expect(box('Roster picture')).toHaveClass('attention');
    expect(box('Roster picture')).toHaveTextContent('Not a picture');
    expect(box('Ability pictures')).toHaveClass('attention');
    expect(box('Ability pictures')).toHaveTextContent('1 of 4 replaced');
    expect(box('Ability pictures')).toHaveAttribute('title', 'Not a picture');
    expect(region('Ability pictures').querySelector('.ss-ab-state')).toHaveClass('attention');
    expect(document.querySelector('.studio-action-bar')).toHaveClass('attention');
    expect(document.querySelector('.studio-action-text')).toHaveTextContent('Roster picture Not a picture · Ability pictures 1 of 4 replaced');
    act(() => { markPicture('C:/art/card.png', true); markPicture('C:/art/one.png', true); });
    expect(document.querySelector('.studio-action-bar')).toHaveClass('changed');
  });

  it('marks the box and the bar for a menu animation that does not fit', async () => {
    native.clipFit.mockResolvedValue({ kind: 'compiled', fits: false, reason: 'Animation replacement changes protected clip metadata.', checks: [] });
    await open(<Page initial={withCustomization({ animations: [{ enabled: true, source: 'C:/clips/pose.vnmclip_c', target: target('ui_hero_pose'), allow_shared: false }] })}/>);
    await waitFor(() => expect(menuList().querySelector('.clip-row-badge')).toHaveTextContent('Does not fit'));
    expect(box('Menu animations')).toHaveClass('attention');
    expect(box('Menu animations')).toHaveTextContent('1 of 3 changed');
    expect(box('Menu animations')).toHaveAttribute('title', 'Does not fit');
    expect(document.querySelector('.studio-action-bar')).toHaveClass('attention');
  });

  it('keeps the four ability tiles at one height: the word is no longer than one they had, in both languages', async () => {
    try {
      for (const language of ['en', 'zh-CN'] as const) {
        await act(() => setLanguage(language));
        expect(t(GONE).length).toBeLessThan(t(GAME).length);
      }
    } finally { await act(() => setLanguage('en')); }
  });
});

describe('Select screen page', () => {
  it('opens without writing, lists only the hero’s menu clips and shows in Simple mode', async () => {
    await open(<Page initial={withCustomization()} expert={false}/>);
    expect(screen.getByRole('heading', { level: 1, name: /^Select screen/ })).toBeInTheDocument();
    const rows = within(menuList()).getAllByRole('button').map(b => b.textContent);
    expect(rows).toEqual([expect.stringContaining('hero select'), expect.stringContaining('hero pose'), expect.stringContaining('shop')]);
    expect(within(menuList()).queryByRole('button', { name: /Run, forward/ })).not.toBeInTheDocument();
    // A hero without a clip has no row for it (no hero reveal here).
    expect(within(menuList()).queryByRole('button', { name: /reveal/ })).not.toBeInTheDocument();
    await waitFor(() => expect(native.heroTagsState).toHaveBeenCalledWith(HERO));
    fireEvent.click(within(menuList()).getByRole('button', { name: /hero pose/ }));
    fireEvent.click(box('Hero tags'));
    expect(writes).toBe(0);
    for (const call of [native.takenClipCheck, native.takenClipHeroes, native.takenClipReport]) expect(call).not.toHaveBeenCalled();
  });

  it('leaves out the menu clips the game is not known to show, unless a row replaces one; they can still be taken from', async () => {
    const unshown = [...ENTRIES, clip('ui_main_menu', { name: 'Menu screen: main menu', menu_screen: 'held' }), clip('UI_Matchmaking', { name: 'Menu screen: matchmaking', menu_screen: 'held' })];
    native.motionCatalog.mockImplementation(async () => ({ hero_path: HERO, animations: unshown }));
    const first = await open(<Page initial={withCustomization()}/>);
    expect(within(menuList()).getAllByRole('button').map(b => b.textContent)).toEqual([expect.stringContaining('hero select'), expect.stringContaining('hero pose'), expect.stringContaining('shop')]);
    expect(menuList()).toHaveTextContent('0 of 3 changed');
    expect(menuList()).not.toHaveTextContent(/main menu|matchmaking|not known to show/);
    expect(screen.getByRole('region', { name: 'What changes on the hero select screen' })).not.toHaveTextContent(/main menu|matchmaking/);
    // They are among the hero's own animations a clip can be taken from.
    native.takenClipSources.mockImplementation(async () => ({ target: target('ui_hero_select'), hero: HERO, clips: [{ clip: target('ui_main_menu'), label: 'ui_main_menu', name: 'Menu screen: main menu', group: 'other', seconds: 0.3333, frames: 11, rank: 3, usable: true, menu_screen: 'held' }] }));
    fireEvent.click(within(menuList()).getByRole('button', { name: /hero select/ }));
    fireEvent.click(screen.getByRole('button', { name: 'A game animation' }));
    fireEvent.click(await screen.findByRole('button', { name: 'Hero' }));
    fireEvent.click(await screen.findByRole('option', { name: 'Sample’s own' }));
    await waitFor(() => expect(screen.getByRole('button', { name: 'Animation' })).not.toBeDisabled());
    fireEvent.click(screen.getByRole('button', { name: 'Animation' }));
    expect(await screen.findByRole('option', { name: 'Menu screen: main menu' })).toBeInTheDocument();
    first.unmount();
    // A saved row keeps its clip in the list, with a line that says so.
    const row: ResourceReplacement = { enabled: true, source: 'C:\\clips\\menu.vnmclip_c', target: target('UI_Matchmaking'), allow_shared: false };
    await open(<Page initial={withCustomization({ animations: [row] })}/>);
    const kept = within(menuList()).getByRole('button', { name: /matchmaking/ });
    expect(kept).toHaveTextContent('The game is not known to show this animation on any screen.');
    expect(within(menuList()).queryByRole('button', { name: /main menu/ })).not.toBeInTheDocument();
    expect(within(menuList()).getByRole('button', { name: /hero select/ })).not.toHaveTextContent('not known to show');
    expect(menuList()).toHaveTextContent('1 of 4 changed');
  });

  it('ends with Open Build & install in the bar at the foot, which goes to Build & install', async () => {
    const next = vi.fn();
    const view = await open(<Page initial={withCustomization()} next={next}/>);
    const bar = document.querySelector<HTMLElement>('.studio-action-bar')!;
    expect(bar).toHaveTextContent('As the game has it');
    fireEvent.click(within(bar).getByRole('button', { name: 'Open Build & install' }));
    expect(next).toHaveBeenCalledTimes(1);
    view.unmount();
    // Without the way on (no next step), the bar has no button.
    await open(<Page initial={withCustomization()}/>);
    expect(within(document.querySelector<HTMLElement>('.studio-action-bar')!).queryByRole('button')).not.toBeInTheDocument();
  });
  it('lights the selected part’s box in the drawing: from the legend, the drawing and the sections', async () => {
    const scrolled: string[] = [];
    Element.prototype.scrollIntoView = function (this: Element) { scrolled.push(this.getAttribute('data-section') ?? this.tagName); };
    await open(<Page initial={withCustomization()}/>);
    expect(lit()).toBe('pose');
    fireEvent.click(box('Roster picture'));
    expect(lit()).toBe('roster');
    expect(box('Roster picture')).toHaveAttribute('aria-selected', 'true');
    expect(scrolled).toEqual(['roster']);
    fireEvent.click(document.querySelector('.ss-map-part[data-part="name"]')!);
    expect(lit()).toBe('name');
    fireEvent.focus(screen.getByLabelText('Tag 1'));
    expect(lit()).toBe('tags');
    // The menu animations' list, used while another panel is open (the panels stay mounted).
    fireEvent.pointerDown([...document.querySelectorAll('[data-section="pose"] .ss-row')].find(row => /shop/.test(row.textContent ?? ''))!);
    expect(lit()).toBe('pose');
  });

  it('shows its sections in the order of the numbers on the drawing, the legend and the headings', async () => {
    await open(<Page initial={withCustomization()}/>);
    const drawn = [...document.querySelectorAll('.ss-map-part[data-part]')].map(g => ({ id: g.getAttribute('data-part')!, mark: g.querySelector('.ss-map-mark text')!.textContent! }));
    const byNumber = [...drawn].sort((a, b) => Number(a.mark) - Number(b.mark));
    expect(byNumber.map(p => p.mark)).toEqual(['1', '2', '3', '4', '5']);
    expect(byNumber.map(p => p.id)).toEqual(['pose', 'roster', 'name', 'tags', 'abilities']);
    const boxes = screen.getAllByRole('tab');
    expect(boxes.map(tab => tab.getAttribute('data-step'))).toEqual(['1', '2', '3', '4', '5']);
    expect(boxes.map(tab => tab.getAttribute('aria-controls'))).toEqual(byNumber.map(p => `ss-panel-${p.id}`));
    const sections = [...document.querySelectorAll<HTMLElement>('[data-section]')];
    expect(sections.map(s => s.getAttribute('data-section'))).toEqual(byNumber.map(p => p.id));
    for (const section of sections) {
      const own = drawn.find(p => p.id === section.getAttribute('data-section'))!;
      expect(section.querySelector('h3 .ss-mark')!.textContent).toBe(own.mark);
    }
  });

  it('keeps the 3D player mounted when another clip, part or section is chosen', async () => {
    await open(<Page initial={withCustomization()}/>);
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('ui_hero_select'));
    fireEvent.click(within(menuList()).getByRole('button', { name: /shop/ }));
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('ui_shop'));
    fireEvent.click(box('Name picture'));
    fireEvent.click(box('Hero tags'));
    fireEvent.click(box('Menu animations'));
    fireEvent.click(within(menuList()).getByRole('button', { name: /hero select/ }));
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('ui_hero_select'));
    expect(probe.mounts).toBe(1);
    expect(probe.unmounts).toBe(0);
  });

  it('offers the hero selection screen’s point of view for the clips of that screen, and keeps the player mounted', async () => {
    const view = { position: [100, 0, 70], forward: [-1, 0, 0], up: [0, 0, 1], fov: 65, near: 4, far: 300 };
    native.motionCatalog.mockImplementation(async () => ({ hero_path: HERO, select_view: view, animations: [
      clip('ui_hero_select', { name: 'Menu screen: hero select', menu_screen: 'held', menu_places: ['hover'] }),
      clip('ui_shop', { name: 'Menu screen: shop', menu_screen: 'moving', frames: 61, duration: 2, menu_places: ['shop'] }),
    ] }));
    await open(<Page initial={withCustomization()}/>);
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('ui_hero_select'));
    const points = () => screen.getByRole('group', { name: 'Point of view' });
    // Free view first; Game view hands the screen's camera to the 3D view and says what it shows.
    expect(within(points()).getByRole('button', { name: 'Free view' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByTestId('clip-view')).not.toHaveAttribute('data-game-view');
    fireEvent.click(within(points()).getByRole('button', { name: 'Game view' }));
    expect(screen.getByTestId('clip-view')).toHaveAttribute('data-game-view', '65');
    expect(within(points()).getByRole('button', { name: 'Game view' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByText(/Game view: the camera of the hero selection screen/)).toBeInTheDocument();
    // The shop has another camera: no point of view is offered there, and the view is free again.
    fireEvent.click(within(menuList()).getByRole('button', { name: /shop/ }));
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('ui_shop'));
    expect(screen.queryByRole('group', { name: 'Point of view' })).not.toBeInTheDocument();
    expect(screen.getByTestId('clip-view')).not.toHaveAttribute('data-game-view');
    expect(screen.queryByText(/Game view: the camera/)).not.toBeInTheDocument();
    // Back on the hovered clip the chosen point of view is still the game's; Free view turns it off.
    fireEvent.click(within(menuList()).getByRole('button', { name: /hero select/ }));
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveAttribute('data-game-view', '65'));
    fireEvent.click(within(points()).getByRole('button', { name: 'Free view' }));
    expect(screen.getByTestId('clip-view')).not.toHaveAttribute('data-game-view');
    expect(probe.mounts).toBe(1);
    expect(probe.unmounts).toBe(0);
    expect(writes).toBe(0);
  });

  it('says so when the game’s files give no camera for the hero, and leaves the view free', async () => {
    native.motionCatalog.mockImplementation(async () => ({ hero_path: HERO, animations: [clip('ui_hero_select', { name: 'Menu screen: hero select', menu_screen: 'held', menu_places: ['hover', 'click'] })] }));
    await open(<Page initial={withCustomization()}/>);
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('ui_hero_select'));
    const game = within(screen.getByRole('group', { name: 'Point of view' })).getByRole('button', { name: 'Game view' });
    expect(game).toBeDisabled();
    expect(game).toHaveAttribute('title', 'The camera of this screen was not found in the game’s files');
    expect(screen.getByTestId('clip-view')).not.toHaveAttribute('data-game-view');
  });

  it('takes a pose with the Motion page’s own card: one step per choice', async () => {
    await open(<Page initial={withCustomization()}/>);
    const card = () => screen.getByRole('region', { name: 'Clip Menu screen: hero select' });
    fireEvent.click(within(card()).getByRole('button', { name: 'A game animation' }));
    fireEvent.click(await within(card()).findByRole('button', { name: 'Hero' }));
    fireEvent.click(await within(card()).findByRole('option', { name: 'Other' }));
    await waitFor(() => expect(within(card()).getByRole('button', { name: 'Animation' })).not.toBeDisabled());
    expect(writes).toBe(0);
    fireEvent.click(within(card()).getByRole('button', { name: 'Animation' }));
    fireEvent.click(within(card()).getByRole('option', { name: 'Menu screen: hero select' }));
    expect(writes).toBe(1);
    expect(saved().customization.animations).toEqual([expect.objectContaining({ target: target('ui_hero_select'), taken: expect.objectContaining({ hero: OTHER }) })]);
    await waitFor(() => expect(box('Menu animations')).toHaveTextContent('1 of 3 changed'));
    expect(screen.getByText('1 change')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Test undo' }));
    expect(saved().customization.animations).toEqual([]);
  });

  it('counts changed tag and icon colors as changes of the hero tags', async () => {
    await open(<Page initial={withCustomization({ hero_colors: { tag_background: '#2a7f3f', ability_icons: '#3a5fcd' } })}/>, 'Hero tags');
    const tags = box('Hero tags');
    expect(tags).toHaveTextContent('2 changed');
    expect(tags).not.toHaveTextContent('the game’s text');
    expect(screen.getByText('2 changes')).toBeInTheDocument();
    // The card counts as its overview row does: its Reset to default… takes the colors back too.
    expect(within(screen.getByRole('region', { name: 'Hero tags' })).getByText('2 changed')).toBeInTheDocument();
  });

  it('edits the roster picture with Extras’ editor and shows the name picture as the game’s', async () => {
    const row: ResourceReplacement = { enabled: true, source: 'C:\\pictures\\roster.png', target: ROSTER, allow_shared: false, fit: 'contain' };
    await open(<Page initial={withCustomization({ icons: [row] })}/>, 'Roster picture');
    const picture = screen.getByRole('region', { name: 'Roster picture' });
    expect(within(picture).getByRole('heading', { name: 'sample vertical' })).toBeInTheDocument();
    expect(box('Roster picture')).toHaveTextContent('Replaced');
    fireEvent.click(within(picture).getByRole('button', { name: /Fill & crop/ }));
    expect(saved().customization.icons).toEqual([{ ...row, fit: 'cover' }]);
    expect(writes).toBe(1);
    fireEvent.click(box('Name picture'));
    const name = screen.getByRole('region', { name: 'Name picture' });
    expect(name).toHaveTextContent('Cannot be replaced yet');
    await waitFor(() => expect(native.previewExtra).toHaveBeenCalledWith(expect.objectContaining({ target: 'panorama/images/heroes/hero_names/sample.vsvg_c', kind: 'icons' })));
  });

  it('shows the ability pictures as part 5 and opens the chosen one in the picture editor without writing', async () => {
    await open(<Page initial={withCustomization()}/>, 'Ability pictures');
    const part = screen.getByRole('region', { name: 'Ability pictures' });
    expect(part.querySelector('h3 .ss-mark')).toHaveTextContent('5');
    const abilities = within(within(part).getByRole('list', { name: 'Abilities' })).getAllByRole('button');
    expect(abilities.map(b => b.textContent)).toEqual(ABILITY_NAMES.map(name => expect.stringContaining(name)));
    expect(part).not.toHaveTextContent('Third Eye buff');
    expect(part).toHaveTextContent('0 of 4 replaced');
    expect(box('Ability pictures')).toHaveTextContent('the game’s pictures');
    fireEvent.pointerDown(abilities[1]);
    fireEvent.click(abilities[1]);
    expect(abilities[1]).toHaveAttribute('aria-pressed', 'true');
    expect(lit()).toBe('abilities');
    expect(within(part).getByRole('heading', { name: 'Second Wind' })).toBeInTheDocument();
    fireEvent.click(box('Roster picture'));
    fireEvent.click(document.querySelector('.ss-map-part[data-part="abilities"]')!);
    expect(lit()).toBe('abilities');
    expect(writes).toBe(0);
  });

  it('writes an ordinary icons row for the chosen ability’s picture', async () => {
    native.validateAssetPath.mockImplementation(async (path: string) => path);
    await open(<Page initial={withCustomization()}/>, 'Ability pictures');
    const part = screen.getByRole('region', { name: 'Ability pictures' });
    fireEvent.click(within(part).getByRole('button', { name: /Third Eye/ }));
    act(() => { part.querySelector('.extra-dropzone')!.dispatchEvent(new CustomEvent('dmb-file-drop', { detail: ['C:\\pictures\\third.png'] })); });
    await waitFor(() => expect(saved().customization.icons).toEqual([expect.objectContaining({ enabled: true, target: ABILITY(3), source: 'C:\\pictures\\third.png' })]));
    expect(writes).toBe(1);
    await waitFor(() => expect(part).toHaveTextContent('1 of 4 replaced'));
    expect(box('Ability pictures')).toHaveTextContent('1 of 4 replaced');
  });

  it('shows an ability picture replaced in Extras → Icons as replaced and leaves its row as it is', async () => {
    const row: ResourceReplacement = { enabled: true, source: 'C:\\pictures\\second.png', target: ABILITY(2), allow_shared: false, fit: 'contain' };
    await open(<Page initial={withCustomization({ icons: [row] })}/>, 'Ability pictures');
    const part = screen.getByRole('region', { name: 'Ability pictures' });
    const second = within(part).getByRole('button', { name: /Second Wind/ });
    expect(second).toHaveTextContent('Replaced');
    expect(second).toHaveAttribute('aria-pressed', 'true');
    expect(part).toHaveTextContent('1 of 4 replaced');
    await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)); });
    expect(writes).toBe(0);
    expect(saved().customization.icons).toEqual([row]);
  });

  it('shows only the ability pictures the hero’s data labels', async () => {
    const fewer = { ...assets, icons: ICONS.filter(entry => entry.target !== ABILITY(2) && entry.target !== ABILITY(4)) };
    await open(<Page initial={withCustomization()} catalog={fewer}/>, 'Ability pictures');
    const part = screen.getByRole('region', { name: 'Ability pictures' });
    const abilities = within(within(part).getByRole('list', { name: 'Abilities' })).getAllByRole('button');
    expect(abilities.map(b => b.textContent)).toEqual([expect.stringContaining('First Strike'), expect.stringContaining('Third Eye')]);
    expect(part).toHaveTextContent('0 of 2 replaced');
  });
});

describe('The notice before hero tags', () => {
  beforeEach(() => { localStorage.removeItem(NOTICES_ACCEPTED); forgetReachNotices(); });

  it('greys the card under the notice until it is accepted once on this PC', async () => {
    const view = await open(<Page initial={withCustomization()}/>, 'Hero tags');
    const notice = await screen.findByRole('region', { name: 'Changes here go into a file of the app’s own' });
    expect(notice).toHaveTextContent('A mod file you give to someone else does not carry them.');
    expect(notice).toHaveTextContent('citadel_hero_tags.vcss_c');
    // Greyed and out of reach: the tag fields cannot be found or used.
    expect(screen.queryByRole('textbox', { name: 'Tag 1' })).not.toBeInTheDocument();
    expect(document.querySelector('.ss-tags .reach-gate-content')).toHaveAttribute('inert');
    fireEvent.click(within(notice).getByRole('button', { name: 'Turn on hero tags' }));
    expect(await screen.findByRole('textbox', { name: 'Tag 1' })).toBeInTheDocument();
    expect(screen.queryByRole('region', { name: 'Changes here go into a file of the app’s own' })).not.toBeInTheDocument();
    expect(screen.getByText('Accepted on this PC.')).toBeInTheDocument();
    expect(localStorage.getItem(NOTICES_ACCEPTED)).toBe('["all-mods"]');
    expect(writes).toBe(0);
    // Not asked again on a later visit.
    view.unmount();
    await open(<Page initial={withCustomization()}/>, 'Hero tags');
    expect(await screen.findByRole('textbox', { name: 'Tag 1' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Turn on hero tags' })).not.toBeInTheDocument();
  });

  it('names the app’s own file in the interface language, the game files as they are', async () => {
    await open(<Page initial={withCustomization()}/>, 'Hero tags');
    await act(() => setLanguage('zh-CN'));
    try {
      const notice = await screen.findByRole('region', { name: '这里的更改写入本应用自己的文件' });
      expect(notice).toHaveTextContent('pakNN_dir.vpk（本应用自己的）· resource/localization/citadel_heroes/citadel_heroes_*.txt');
      expect(notice).toHaveTextContent('citadel_hero_tags.vcss_c');
      expect(notice).not.toHaveTextContent('the app’s own');
    } finally {
      await act(() => setLanguage('en'));
    }
  });

  it('names no game files in Simple mode', async () => {
    await open(<Page initial={withCustomization()} expert={false}/>, 'Hero tags');
    const notice = await screen.findByRole('region', { name: 'Changes here go into a file of the app’s own' });
    expect(notice).not.toHaveTextContent('citadel_hero_tags.vcss_c');
  });

  it('counts a project that already has tag words as accepted: nothing greyed, nothing lost', async () => {
    const tags = [{ slot: 1, enabled: true, text: 'Silent Blade' }];
    await open(<Page initial={withCustomization({ hero_tags: tags })}/>, 'Hero tags');
    expect(await screen.findByText(/already has tag words or colors, so it counts as accepted/)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Turn on hero tags' })).not.toBeInTheDocument();
    const tag1 = screen.getByLabelText('Tag 1');
    expect(tag1).toHaveValue('Silent Blade');
    // Removing its last tag does not grey the card while it is open.
    fireEvent.change(tag1, { target: { value: '' } });
    await waitFor(() => expect(screen.getByRole('button', { name: 'Save' })).toBeEnabled());
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    expect(saved().customization.hero_tags ?? []).toEqual([]);
    expect(screen.getByRole('textbox', { name: 'Tag 1' })).toBeInTheDocument();
    expect(localStorage.getItem(NOTICES_ACCEPTED)).toBeNull();
  });
});

describe('Hero tags editor', () => {
  beforeEach(() => { acceptNotice('all-mods'); });

  it('shows the game’s text as placeholders, counts to 24 and writes nothing before Save', async () => {
    await open(<Page initial={withCustomization()}/>, 'Hero tags');
    const tag1 = await screen.findByLabelText('Tag 1');
    await waitFor(() => expect(tag1).toHaveAttribute('placeholder', 'Sniper'));
    expect(tag1.parentElement).toHaveTextContent('game’s');
    // Every tag row carries "All your mods" (the app's own file for all your mods).
    expect(document.querySelectorAll('.ss-tag-row [data-reach="all-mods"]')).toHaveLength(3);
    // With the field and its button, so a narrow row wraps the badge under the field.
    expect(document.querySelectorAll('.ss-tag-row > .ss-tag-controls > .ss-tag-input + .ss-tag-reset + [data-reach="all-mods"]')).toHaveLength(3);
    fireEvent.change(tag1, { target: { value: 'Silent Blade' } });
    expect(tag1.parentElement).toHaveTextContent('12 / 24');
    fireEvent.change(screen.getByLabelText('Tag 3'), { target: { value: 'x'.repeat(25) } });
    expect(screen.getByRole('alert')).toHaveTextContent(TAG_TOO_LONG);
    expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
    fireEvent.click(screen.getAllByRole('button', { name: 'Use the game’s text' })[2]);
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(writes).toBe(0);
    fireEvent.change(screen.getByLabelText('Tag 2'), { target: { value: '  Quiet  ' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    expect(writes).toBe(1);
    expect(saved().customization.hero_tags).toEqual([{ slot: 1, enabled: true, text: 'Silent Blade' }, { slot: 2, enabled: true, text: 'Quiet' }]);
    expect(box('Hero tags')).toHaveTextContent('2 changed');
    // Use the game's text on a saved tag, then Save: the row goes (one more step); Cancel drops a draft.
    fireEvent.click(screen.getAllByRole('button', { name: 'Use the game’s text' })[0]);
    fireEvent.change(screen.getByLabelText('Tag 3'), { target: { value: 'Draft' } });
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(screen.getByLabelText('Tag 1')).toHaveValue('Silent Blade');
    expect(screen.getByLabelText('Tag 3')).toHaveValue('');
    fireEvent.click(screen.getAllByRole('button', { name: 'Use the game’s text' })[0]);
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    expect(writes).toBe(2);
    expect(saved().customization.hero_tags).toEqual([{ slot: 2, enabled: true, text: 'Quiet' }]);
    fireEvent.click(screen.getByRole('button', { name: 'Test undo' }));
    expect(saved().customization.hero_tags).toHaveLength(2);
  });

  it('Reset to default… asks once, then puts every tag word and color back to the game’s in one step', async () => {
    const view = await open(<Page initial={withCustomization()}/>, 'Hero tags');
    expect(await screen.findByRole('button', { name: 'Reset to default…' })).toBeDisabled();
    view.unmount();
    const tags = [{ slot: 1, enabled: true, text: 'Silent Blade' }, { slot: 2, enabled: true, text: 'Quiet' }, { slot: 3, enabled: false, text: 'Cold' }];
    const colors = { tag_background: '#2a7f3f', ability_icons: '#3a5fcd' };
    await open(<Page initial={withCustomization({ hero_tags: tags, hero_colors: colors })}/>, 'Hero tags');
    const reset = await screen.findByRole('button', { name: 'Reset to default…' });
    expect(reset).toBeEnabled();
    expect(screen.getByText('After a reset, the next install of this mod makes the game show its own words and colors again.')).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText('Tag 1'), { target: { value: 'Draft' } });
    // No: nothing changes, the draft stays.
    fireEvent.click(reset);
    const question = screen.getByRole('group', { name: 'Reset the hero tags and colors' });
    expect(question).toHaveTextContent('3 tag words and 2 colors of this project go back to the game’s.');
    // Reset and Keep sit together after the sentence, one row that never splits between them.
    const [yes, keep] = [within(question).getByRole('button', { name: 'Reset' }), within(question).getByRole('button', { name: 'Keep' })];
    expect(yes.parentElement).toBe(keep.parentElement);
    expect(yes.parentElement).toHaveClass('ss-confirm-buttons');
    expect(question.textContent!.indexOf('go back to the game’s.')).toBeLessThan(question.textContent!.indexOf('Reset'));
    const styles = readFileSync(join(process.cwd(), 'src', 'selectscreen', 'selectScreen.css'), 'utf8');
    // The ability tiles of a row are as tall as the tallest: their list items stretch, and each tile fills its own.
    expect(styles).toMatch(/\.ss-ab-list > li\s*\{[^}]*display:\s*grid/);
    expect(styles).toMatch(/\.ss-confirm-buttons\s*\{[^}]*display:\s*inline-flex[^}]*white-space:\s*nowrap/);
    fireEvent.click(within(question).getByRole('button', { name: 'Keep' }));
    expect(writes).toBe(0);
    expect(screen.getByLabelText('Tag 1')).toHaveValue('Draft');
    // Yes: one step, no tag and no color row left, the drafts gone.
    fireEvent.click(screen.getByRole('button', { name: 'Reset to default…' }));
    fireEvent.click(within(screen.getByRole('group', { name: 'Reset the hero tags and colors' })).getByRole('button', { name: 'Reset' }));
    expect(writes).toBe(1);
    expect(saved().customization.hero_tags).toBeUndefined();
    expect(saved().customization.hero_colors).toBeUndefined();
    expect(screen.getByLabelText('Tag 1')).toHaveValue('');
    expect(screen.getByRole('button', { name: 'Reset to default…' })).toBeDisabled();
    fireEvent.click(screen.getByRole('button', { name: 'Test undo' }));
    expect(saved().customization.hero_tags).toEqual(tags);
    expect(saved().customization.hero_colors).toEqual(colors);
  });

  it('asks the reset question with counts, in Chinese too', async () => {
    expect(resetQuestion(1, 0)).toBe('1 tag word of this project goes back to the game’s.');
    expect(resetQuestion(0, 2)).toBe('2 colors of this project go back to the game’s.');
    await act(() => setLanguage('zh-CN'));
    try {
      expect(resetQuestion(3, 2)).toBe('此项目的 3 个标签文字和 2 种颜色将恢复为游戏原版。');
      expect(t('Reset to default…')).toBe('重置为默认…');
    } finally { await act(() => setLanguage('en')); }
  });

  it('says why the tags cannot be set and offers nothing to type', async () => {
    native.heroTagsState.mockResolvedValue({ ...TAGS, settable: false, reason: 'The game’s data does not give this hero three tags.', keys: [], tags: [] });
    await open(<Page initial={withCustomization()}/>, 'Hero tags');
    expect(await screen.findByText('The game’s data does not give this hero three tags.')).toBeInTheDocument();
    expect(screen.getByLabelText('Tag 1')).toBeDisabled();
  });

  it('says in one line when the shared hero tags file is out of date, with the button that rebuilds it', async () => {
    native.checkHeroTags.mockResolvedValueOnce({ state: 'out_of_line', reasons: [{ kind: 'game_updated' }], file: 'pak02_dir.vpk', holds: [], hidden: [], doubt: null })
      .mockResolvedValue({ state: 'in_line', reasons: [], file: 'pak02_dir.vpk', holds: [], hidden: [], doubt: null });
    native.rebuildHeroTags.mockResolvedValue("Hero tags: the app's shared package pak02_dir.vpk now holds the tag words of the installed mods.");
    await open(<Page initial={withCustomization()}/>, 'Hero tags');
    expect(await screen.findByText('The hero tags file is out of date: the game was updated.')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Rebuild the tags file' }));
    expect(await screen.findByText(/now holds the tag words of the installed mods/)).toBeInTheDocument();
    expect(native.rebuildHeroTags).toHaveBeenCalledTimes(1);
    expect(screen.queryByText('The hero tags file is out of date: the game was updated.')).not.toBeInTheDocument();
    // The note says that the tags of this app's mods combine, and what another maker's hero text does.
    expect(screen.queryByText(/may not combine with this one/)).not.toBeInTheDocument();
    expect(screen.getByText(/Tag words of all your mods from this app show together/)).toBeInTheDocument();
    expect(writes).toBe(0);
  });

  it('says in one line when the shared hero tags file is switched off, without a button', async () => {
    native.checkHeroTags.mockResolvedValue({ state: 'switched_off', reasons: [], file: 'pak02_dir_off.vpk', holds: [], hidden: [], doubt: null });
    await open(<Page initial={withCustomization()}/>, 'Hero tags');
    expect(await screen.findByText(/The hero tags file is switched off in your mod manager/)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Rebuild the tags file' })).not.toBeInTheDocument();
  });
});

describe('Around the page', () => {
  it('Motion lists no menu clip and says where they are', async () => {
    render(<Page initial={withCustomization()} motion/>);
    const list = () => screen.getByRole('region', { name: 'Animations' });
    await waitFor(() => expect(list().querySelector('.clip-row')).not.toBeNull());
    fireEvent.click(within(list()).getByRole('button', { name: /Emotes and other/ }));
    expect(within(list()).queryByRole('button', { name: /Menu screen/ })).not.toBeInTheDocument();
    expect(screen.getByRole('note')).toHaveTextContent('The 3 animations of the hero’s menu screens');
    expect(screen.getByRole('button', { name: 'Open Select screen' })).toBeInTheDocument();
  });

  it('Motion counts only the menu clips the Select screen lists, and names no main menu', async () => {
    native.motionCatalog.mockImplementation(async () => ({ hero_path: HERO, animations: [...ENTRIES, clip('ui_main_menu', { name: 'Menu screen: main menu', menu_screen: 'held' })] }));
    render(<Page initial={withCustomization()} motion/>);
    await waitFor(() => expect(screen.getByRole('note')).toHaveTextContent('The 3 animations of the hero’s menu screens (the hero selection screen and the shop) are on the Select screen page.'));
  });

  it('Motion’s Switch all off and Remove all leave the menu clips’ rows to the Select screen page', async () => {
    const menu: ResourceReplacement = { enabled: true, target: target('ui_hero_select'), allow_shared: false, taken: { hero: OTHER, clip: 'models/heroes_wip/other/clips/ui_hero_select.vnmclip_c', timing: 'stretched', arms: 'source' } as never };
    const run: ResourceReplacement = { enabled: true, source: 'C:\\clips\\run.vnmclip_c', target: target('run_n'), allow_shared: false };
    render(<Page initial={withCustomization({ animations: [menu, run] })} motion/>);
    await waitFor(() => expect(screen.getByText('1 clip replaced')).toBeInTheDocument());
    fireEvent.click(screen.getByRole('button', { name: 'Switch all replacements off' }));
    expect(saved().customization.animations).toEqual([menu, { ...run, enabled: false }]);
    fireEvent.click(screen.getByRole('button', { name: 'Remove all replacements…' }));
    expect(screen.getByRole('alertdialog')).toHaveTextContent('Remove your saved clip replacement?');
    fireEvent.click(within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Remove all' }));
    expect(saved().customization.animations).toEqual([menu]);
  });

  it('Extras → Icons lists every picture but the roster and ability pictures, and says where they went', async () => {
    const row: ResourceReplacement = { enabled: true, source: 'C:\\pictures\\roster.png', target: ROSTER, allow_shared: false };
    const abilityRow: ResourceReplacement = { enabled: true, source: 'C:\\pictures\\first.png', target: ABILITY(1), allow_shared: false };
    render(<ExtrasWorkspace project={withCustomization({ icons: [row, abilityRow] })} update={vi.fn()} disabled={false} fail={vi.fn()} catalog={assets} discover={vi.fn()} openSelectScreen={vi.fn()}/>);
    const library = screen.getByRole('region', { name: 'Icons assets' });
    expect(within(library).getByRole('button', { name: /sample card/ })).toBeInTheDocument();
    expect(within(library).queryByRole('button', { name: /sample vertical/ })).not.toBeInTheDocument();
    for (const name of ABILITY_NAMES) expect(within(library).queryByRole('button', { name: new RegExp(`^${name}\d`) })).not.toBeInTheDocument();
    // A picture an ability reaches besides its own stays in Icons.
    expect(within(library).getByRole('button', { name: /Third Eye buff/ })).toBeInTheDocument();
    expect(within(library).getByRole('button', { name: 'Changed (0)' })).toBeInTheDocument();
    const tab = screen.getByRole('tab', { name: /Icons/ });
    expect(tab).toHaveTextContent('Icons 3 found');
    expect(tab.querySelector('i')).toBeNull();
    expect(screen.getByRole('note')).toHaveTextContent('Sample’s roster picture (sample vertical) is on the Select screen page');
    expect(screen.getByRole('note')).toHaveTextContent('The ability pictures are there too.');
  });

  it('Extras → Icons says where the ability pictures went when the hero has no roster picture', async () => {
    const noRoster = { ...assets, icons: ICONS.filter(entry => entry.select_screen !== 'roster') };
    render(<ExtrasWorkspace project={withCustomization()} update={vi.fn()} disabled={false} fail={vi.fn()} catalog={noRoster} discover={vi.fn()} openSelectScreen={vi.fn()}/>);
    expect(screen.getByRole('note')).toHaveTextContent('Sample’s ability pictures are on the Select screen page');
    expect(within(screen.getByRole('note')).getByRole('button', { name: 'Open Select screen' })).toBeInTheDocument();
  });
});

describe('One-frame menu poses', () => {
  it('play as a held pose and take no timing choice', async () => {
    native.motionCatalog.mockImplementation(async () => ({ hero_path: HERO, animations: [clip('ui_hero_pose', { name: 'Menu screen: hero pose', menu_screen: 'held', frames: 1, duration: 0 })] }));
    native.clipPreview.mockImplementation(async () => packet('ui_hero_pose', 'game', 1));
    native.takenClipReport.mockResolvedValue({ ...REPORT, // The numbers the engine gives for a one-frame menu pose (measured on the game's clip).
    made: { ...MADE, clip_frames: 1, clip_seconds: 0, action_seconds: 0, plays_from: 0, plays_to: 0, stretch: 1 } });
    const row: ResourceReplacement = { enabled: true, target: target('ui_hero_pose'), allow_shared: false, taken: { hero: OTHER, clip: 'models/heroes_wip/other/clips/ui_hero_select.vnmclip_c', timing: 'stretched', arms: 'source' } as never };
    await open(<Page initial={withCustomization({ animations: [row] })}/>);
    expect(menuList()).toHaveTextContent('a held pose, 1 frame');
    await waitFor(() => expect(screen.getByTestId('clip-view')).toBeInTheDocument());
    const player = screen.getByRole('region', { name: 'Clip player' });
    expect(player).toHaveTextContent('0.00 / 0.00 s · frame 1 of 1');
    expect(player).toHaveTextContent('A held pose of one frame');
    for (const name of ['Play', 'Pause', 'Time in the clip']) expect(within(player).queryByRole(name === 'Time in the clip' ? 'slider' : 'button', { name })).not.toBeInTheDocument();
    expect(player.textContent).not.toMatch(/NaN|Infinity/);
    const card = screen.getByRole('region', { name: 'Clip Menu screen: hero pose' });
    await waitFor(() => expect(card).toHaveTextContent('menu pose is a single frame'));
    expect(within(card).queryByRole('group', { name: 'How it plays' })).not.toBeInTheDocument();
    expect(within(card).queryByRole('button', { name: 'Fit it to this animation’s length' })).not.toBeInTheDocument();
    await waitFor(() => expect(card).toHaveTextContent('A held pose of one frame, as Sample’s own'));
    expect(card.textContent).not.toMatch(/NaN|Infinity|times faster|times slower/);
    await act(async () => { await new Promise(resolve => setTimeout(resolve, 50)); });
    expect(writes).toBe(0);
  });
});

describe('Select screen previews after the game’s files changed', () => {
  // The backend's refusal when the game's files changed since the hero's assets were loaded.
  const STALE = { message: 'Reload character assets', details: 'Package input changed: pak01_dir.vpk', help: { cause: 'The game files changed.', steps: ['Reload assets.'], action: null } };
  const picturePacket = () => {
    const head = new TextEncoder().encode(JSON.stringify({ mime_type: 'image/png', details: {} }));
    const out = new ArrayBuffer(4 + head.length + 8);
    new DataView(out).setUint32(0, head.length, true); new Uint8Array(out, 4, head.length).set(head);
    return out;
  };
  const ROW: ResourceReplacement = { enabled: true, source: 'C:\\pictures\\roster.png', target: ROSTER, allow_shared: false, fit: 'contain' };
  /** The page as the app holds it: loading the assets greys the page until it finishes. */
  function Reloading({ discover, unread = 0 }: { discover: () => Promise<void>; unread?: number }) {
    const [project, setProject] = useState(withCustomization({ icons: [ROW] }));
    const [loading, setLoading] = useState(false), [lists] = useState(() => unread ? { ...assets, unread } : assets);
    const controls: HistoryControls = { canUndo: false, canRedo: false, undo: () => undefined, redo: () => undefined, gesture: on => history.gesture(on), fence: () => history.fence() };
    const load = async () => { setLoading(true); try { await discover(); } finally { setLoading(false); } };
    return <HistoryContext.Provider value={controls}>
      <SelectScreenPage project={project} update={setProject} disabled={loading} fail={vi.fn()} preview={scene} load={vi.fn()} catalog={lists} discover={load} discovering={loading}/>
    </HistoryContext.Provider>;
  }
  const rosterCalls = () => native.previewExtra.mock.calls.filter(([request]) => request.target === ROSTER && !request.source).length;
  beforeEach(() => {
    clearExtraMediaCache();
    vi.stubGlobal('URL', Object.assign(URL, { createObjectURL: vi.fn(() => 'blob:test'), revokeObjectURL: vi.fn() }));
  });

  it('loads the hero’s assets again once by itself, then asks for the pictures again and shows them', async () => {
    let fresh = false, finish = () => undefined as void;
    const discover = vi.fn(() => new Promise<void>(resolve => { finish = () => { fresh = true; resolve(); }; }));
    native.previewExtra.mockImplementation(async () => { if (!fresh) throw STALE; return picturePacket(); });
    await open(<Reloading discover={discover}/>, 'Roster picture');
    const picture = screen.getByRole('region', { name: 'Roster picture' });
    await waitFor(() => expect(discover).toHaveBeenCalledTimes(1));
    // Every box failed at once (roster, replacement, name, ability pictures): one load for all, and the boxes wait for it.
    await waitFor(() => expect(within(picture).getAllByText('Loading assets…').length).toBeGreaterThan(0));
    const asked = rosterCalls();
    await act(async () => { finish(); await Promise.resolve(); });
    await waitFor(() => expect(within(picture).getByAltText('Original icon preview')).toBeInTheDocument());
    expect(within(picture).getByAltText('Replacement icon preview')).toBeInTheDocument();
    expect(rosterCalls()).toBeGreaterThan(asked);
    expect(within(picture).queryByText('Preview unavailable')).not.toBeInTheDocument();
    expect(discover).toHaveBeenCalledTimes(1);
  });

  it('does not load the assets a second time when they are still stale, and offers Reload assets in the box', async () => {
    const discover = vi.fn(async () => undefined);
    native.previewExtra.mockRejectedValue({ ...STALE, message: 'This game asset changed. Reload character assets.' });
    await open(<Reloading discover={discover}/>, 'Roster picture');
    const picture = screen.getByRole('region', { name: 'Roster picture' });
    await waitFor(() => expect(within(picture).getAllByText('The game’s files changed since this hero’s assets were loaded, usually by a game update.')).toHaveLength(2));
    await act(async () => { await new Promise(resolve => setTimeout(resolve, 50)); });
    expect(discover).toHaveBeenCalledTimes(1);
    expect(within(picture).queryByText('Preview unavailable')).not.toBeInTheDocument();
    // The box's own button loads them again by hand.
    fireEvent.click(within(picture).getAllByRole('button', { name: 'Reload assets' })[0]);
    await waitFor(() => expect(discover).toHaveBeenCalledTimes(2));
  });

  it('loads the pictures again once when they were listed while the game’s files could not be read, and only when they can be now', async () => {
    const discover = vi.fn(async () => undefined);
    native.previewExtra.mockImplementation(async () => picturePacket());
    native.extrasReadable.mockResolvedValue(false);
    await open(<Reloading discover={discover} unread={3}/>, 'Roster picture');
    await waitFor(() => expect(native.extrasReadable).toHaveBeenCalled());
    await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)); });
    expect(discover).not.toHaveBeenCalled();
    cleanup();
    native.extrasReadable.mockResolvedValue(true);
    await open(<Reloading discover={discover} unread={3}/>, 'Roster picture');
    await waitFor(() => expect(discover).toHaveBeenCalledTimes(1));
    await act(async () => { await new Promise(resolve => setTimeout(resolve, 20)); });
    expect(discover).toHaveBeenCalledTimes(1);
  });

  it('loads nothing again for an unrelated preview error', async () => {
    const discover = vi.fn(async () => undefined);
    native.previewExtra.mockRejectedValue({ message: 'This asset is too large to preview', details: ROSTER });
    await open(<Reloading discover={discover}/>, 'Roster picture');
    const picture = screen.getByRole('region', { name: 'Roster picture' });
    await waitFor(() => expect(within(picture).getAllByText('Preview unavailable').length).toBeGreaterThan(0));
    await act(async () => { await new Promise(resolve => setTimeout(resolve, 50)); });
    expect(discover).not.toHaveBeenCalled();
    expect(within(picture).queryByRole('button', { name: 'Reload assets' })).not.toBeInTheDocument();
  });
});

describe('The hero’s cloth under a moving menu animation', () => {
  const moving: ResourceReplacement = { enabled: true, source: 'C:\\clips\\select.vnmclip_c', target: target('ui_hero_select'), allow_shared: false };
  const listed = (extra: Record<string, unknown>) => native.motionCatalog.mockImplementation(async () => ({ hero_path: HERO, animations: ENTRIES, ...extra }));
  const extrasOnly = (extra: Record<string, unknown> = {}) => withCustomization({ model_enabled: false, animations: [moving], ...extra });
  const note = () => document.querySelector<HTMLElement>('.clip-cloth-note');
  async function shown(project: Project) {
    await open(<Page initial={project}/>);
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('ui_hero_select'));
    await waitFor(() => expect(native.clipFit).toHaveBeenCalled());
  }

  it('only warns on the card of a moving replacement when the app carries no model, and offers nothing more', async () => {
    listed({ menu_cloth: true });
    await shown(extrasOnly());
    await waitFor(() => expect(note()).not.toBeNull());
    expect(note()).toHaveTextContent('Sample’s cloth can stay behind on the menu screens.');
    expect(note()).toHaveTextContent('In a match the cloth moves as usual.');
    expect(note()).toHaveClass('attention');
    expect(within(note()!).queryByRole('switch')).not.toBeInTheDocument();
    expect(writes).toBe(0);
    // A clip that is not replaced has no note.
    fireEvent.click(within(menuList()).getByRole('button', { name: /hero pose/ }));
    await waitFor(() => expect(note()).toBeNull());
  });

  it('says nothing when the game does not hold the hero’s cloth, when the project has a model of its own, and for a row that is switched off', async () => {
    listed({});
    const first = render(<Page initial={extrasOnly()}/>);
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('ui_hero_select'));
    await waitFor(() => expect(native.clipFit).toHaveBeenCalled());
    expect(note()).toBeNull();
    first.unmount();
    listed({ menu_cloth: true, menu_cloth_carry: true });
    const second = render(<Page initial={withCustomization({ animations: [moving] })}/>);
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('ui_hero_select'));
    expect(note()).toBeNull();
    second.unmount();
    render(<Page initial={extrasOnly({ animations: [{ ...moving, enabled: false }] })}/>);
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('ui_hero_select'));
    expect(note()).toBeNull();
  });

  it('keeps the cloth moving by itself, says calmly what that means, and lets the project switch it off', async () => {
    listed({ menu_cloth: true, menu_cloth_carry: true });
    await shown(extrasOnly());
    await waitFor(() => expect(note()).not.toBeNull());
    const box = () => within(note()!).getByRole('switch', { name: 'Keep Sample’s cloth moving on the menu screens' });
    const why = 'The game holds a hero’s cloth still there, which would leave loose parts such as straps, hair or coat tails behind while this animation moves the body.';
    // Nothing chosen is on: a calm note, not a warning, and nothing is written for it.
    expect(box()).toBeChecked();
    expect(note()).toHaveClass('quiet');
    expect(note()).not.toHaveClass('attention');
    // One paragraph: why the mod carries the model, then what that costs.
    expect(note()!.querySelectorAll('p')).toHaveLength(1);
    expect(note()!.querySelector('p')).toHaveTextContent(why);
    expect(note()).not.toHaveTextContent('can stay behind');
    expect(note()).toHaveTextContent('a few megabytes bigger');
    expect(note()).toHaveTextContent('Build it again after a game update that changes Sample');
    expect(note()).toHaveTextContent('do not use it together with another mod that replaces Sample’s model');
    expect(writes).toBe(0);
    // Switched off, the project says so, and the note says what that leaves; the switch and the cost stay.
    fireEvent.click(box());
    expect(saved().customization.menu_cloth_model).toBe(false);
    expect(box()).not.toBeChecked();
    expect(note()).toHaveClass('attention');
    expect(note()).toHaveTextContent('Sample’s cloth can stay behind on the menu screens.');
    expect(note()).not.toHaveTextContent(why);
    expect(note()).toHaveTextContent('a few megabytes bigger');
    // Switched on again, the project is as it was.
    fireEvent.click(box());
    expect('menu_cloth_model' in saved().customization).toBe(false);
    expect(box()).toBeChecked();
    expect(note()).toHaveClass('quiet');
    expect(note()).toHaveTextContent(why);
    expect(note()).not.toHaveTextContent('can stay behind');
  });

  it('reads a choice saved as on like no choice', async () => {
    listed({ menu_cloth: true, menu_cloth_carry: true });
    await shown(extrasOnly({ menu_cloth_model: true }));
    await waitFor(() => expect(note()).not.toBeNull());
    expect(within(note()!).getByRole('switch', { name: 'Keep Sample’s cloth moving on the menu screens' })).toBeChecked();
    expect(note()).toHaveClass('quiet');
    expect(note()).not.toHaveTextContent('can stay behind');
  });

  it('says that the cloth can stay behind, with no switch, for a hero whose model the app cannot change', async () => {
    listed({ menu_cloth: true, menu_cloth_refused: true });
    await shown(extrasOnly());
    await waitFor(() => expect(note()).not.toBeNull());
    expect(note()).toHaveClass('attention');
    expect(note()).toHaveTextContent('Sample’s cloth can stay behind on the menu screens.');
    expect(note()).toHaveTextContent('The app cannot change this for Sample as the game stores the model now');
    expect(within(note()!).queryByRole('switch')).not.toBeInTheDocument();
    expect(writes).toBe(0);
  });

  // The build's table is the same (Rust `motion::replacement_moves`, tests/hero_clips.rs).
  it('counts a replacement as moving by its way, or without one by the game’s clip', () => {
    const entry = (frames: number) => clip('ui_hero_select', { menu_screen: 'held', frames });
    const item = (row: ResourceReplacement | null, frames = 11) => ({ entry: entry(frames), row, index: row ? 0 : -1, derived: null, unnamed: false });
    const taken = (way?: 'loop' | 'once' | 'hold') => ({ enabled: true, target: target('ui_hero_select'), allow_shared: false, taken: { hero: OTHER, clip: 'models/heroes_wip/other/clips/wave.vnmclip_c', ...(way ? { way } : {}) } }) as unknown as ResourceReplacement;
    expect(replacementMoves(item(null))).toBe(false);
    expect(replacementMoves(item(taken('loop'), 1))).toBe(true);
    expect(replacementMoves(item(taken('once'), 1))).toBe(true);
    expect(replacementMoves(item(taken('hold'), 60))).toBe(false);
    expect(replacementMoves(item(taken(), 11))).toBe(true);
    expect(replacementMoves(item(taken(), 1))).toBe(false);
    const made = (way?: 'loop' | 'once' | 'hold') => ({ enabled: true, source: 'C:\\clips\\wave.blend', target: target('ui_hero_select'), allow_shared: false, made: { action: 'wave', ...(way ? { way } : {}) } }) as unknown as ResourceReplacement;
    expect(replacementMoves(item(made('loop'), 1))).toBe(true);
    expect(replacementMoves(item(made('hold'), 60))).toBe(false);
    expect(replacementMoves(item(made(), 11))).toBe(true);
    expect(replacementMoves(item(made(), 1))).toBe(false);
    // A clip file keeps the game's frames, or it does not build.
    expect(replacementMoves(item(moving, 11))).toBe(true);
    expect(replacementMoves(item(moving, 1))).toBe(false);
    // Only a menu animation, only with the hero's own model, only where the game holds the cloth.
    const held = { ...assets, menu_cloth: true };
    expect(clothStaysBehind(extrasOnly(), held, item(moving))).toBe(true);
    expect(clothStaysBehind(extrasOnly(), assets, item(moving))).toBe(false);
    expect(clothStaysBehind(extrasOnly(), held, { ...item(moving), entry: clip('run_n', { frames: 25 }) })).toBe(false);
    expect(clothStaysBehind(withCustomization({ animations: [moving] }), held, item(moving))).toBe(false);
  });
});

it.each(FAILURES)('the list that failed offers Settings beside Try again where the help %s', async (_, page, there) => {
  native.motionCatalog.mockRejectedValue(archiveUnread(page));
  const go = vi.fn();
  render(<SettingsDoor value={go}><Page initial={withCustomization({})}/></SettingsDoor>);
  const line = await within(menuList()).findByText(new RegExp(ARCHIVE)), button = expectBeside(line.parentElement!, there);
  if (button) { fireEvent.click(button); expect(go).toHaveBeenCalledTimes(1); }
});
