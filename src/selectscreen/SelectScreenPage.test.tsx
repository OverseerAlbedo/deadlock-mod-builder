import { useEffect, useRef, useState, type ReactElement } from 'react';
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Project, ResourceReplacement } from '../models';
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
import { forgetHeroTagStates } from './HeroTagsEditor';
import reference from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const native = vi.hoisted(() => ({
  motionCatalog: vi.fn(), clipFit: vi.fn(), clipPreview: vi.fn(), validateAssetPath: vi.fn(), previewExtra: vi.fn(), heroTagsState: vi.fn(),
  madeClipCheck: vi.fn(), takenClipCheck: vi.fn(), takenClipHeroes: vi.fn(), takenClipSources: vi.fn(), takenClipReport: vi.fn(), takenClipPreview: vi.fn(),
}));
vi.mock('../api', async original => ({ ...await original<typeof import('../api')>(), api: native }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn() }));
const probe = vi.hoisted(() => ({ mounts: 0, unmounts: 0 }));
vi.mock('../motion/ClipViewport', () => ({ default: function Probe({ main }: { main: { header: { clips: { name: string; which: string }[] } } }) {
  useEffect(() => { probe.mounts++; return () => { probe.unmounts++; }; }, []);
  return <div data-testid="clip-view">{main.header.clips[0].name}:{main.header.clips[0].which}</div>;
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
  clip('ui_matchmaking', { name: 'Menu screen: matchmaking', menu_screen: 'held' }),
  clip('ui_shop', { name: 'Menu screen: shop', menu_screen: 'moving', frames: 61, duration: 2 }),
];
const ROSTER = 'panorama/images/heroes/sample_vertical_psd.vtex_c';
const icon = (path: string, extra: Partial<CatalogEntry> = {}): CatalogEntry => ({ path, target: path, label: path.split('/').pop()!.replace(/_psd\.vtex_c$|\.vsvg_c$/, '').replace(/_/g, ' '), supported: true, width: 120, height: 200, original_sha256: 'aa', ...extra });
const ICONS = [icon('panorama/images/heroes/sample_card_psd.vtex_c'), icon(ROSTER, { select_screen: 'roster' }), icon('panorama/images/heroes/hero_names/sample.vsvg_c', { supported: false, select_screen: 'name' })];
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
function Page({ initial, expert = true, catalog = assets, preview = scene, motion = false }: { initial: Project; expert?: boolean; catalog?: ComponentCatalog | null; preview?: PreviewScene | null; motion?: boolean }) {
  const [project, setProject] = useState(initial);
  const ref = useRef(project);
  const controls: HistoryControls = { canUndo: false, canRedo: false, undo: () => undefined, redo: () => undefined, gesture: on => history.gesture(on), fence: () => history.fence() };
  const update = (next: Project) => { writes++; history.record(ref.current, next); ref.current = next; setProject(next); };
  const undo = () => { const step = history.nextUndo(); if (!step) return; history.undone(); ref.current = step.before; setProject(step.before); };
  return <HistoryContext.Provider value={controls}>
    {motion ? <MotionPage project={project} update={update} disabled={false} fail={vi.fn()} preview={preview} load={vi.fn()} openSelectScreen={vi.fn()}/>
      : <SelectScreenPage project={project} update={update} disabled={false} fail={vi.fn()} preview={preview} load={vi.fn()} catalog={catalog} discover={vi.fn()} expert={expert}/>}
    <button type="button" onClick={undo}>Test undo</button>
    <output data-testid="saved">{JSON.stringify(project)}</output>
  </HistoryContext.Provider>;
}
const saved = () => JSON.parse(screen.getByTestId('saved').textContent!) as Project;
const menuList = () => screen.getByRole('region', { name: 'Menu animations' });
const lit = () => document.querySelector('.ss-map')!.getAttribute('data-lit');
async function open(ui: ReactElement) {
  const view = render(ui);
  await waitFor(() => expect(menuList().querySelector('.ss-row')).not.toBeNull());
  return view;
}

beforeEach(() => {
  vi.clearAllMocks(); forgetClipPackets(); forgetMadeState(); forgetTakenState(); forgetHeroTagStates(); probe.mounts = 0; probe.unmounts = 0; history = new ProjectHistory(); writes = 0;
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

describe('Select screen page', () => {
  it('opens without writing, lists only the hero’s menu clips and shows in Simple mode', async () => {
    await open(<Page initial={withCustomization()} expert={false}/>);
    expect(screen.getByRole('heading', { level: 1, name: 'Select screen' })).toBeInTheDocument();
    const rows = within(menuList()).getAllByRole('button').map(b => b.textContent);
    expect(rows).toEqual([expect.stringContaining('hero select'), expect.stringContaining('matchmaking'), expect.stringContaining('shop')]);
    expect(within(menuList()).queryByRole('button', { name: /Run, forward/ })).not.toBeInTheDocument();
    // A hero without a clip has no row for it (no main menu, no hero reveal here).
    expect(within(menuList()).queryByRole('button', { name: /main menu|reveal/ })).not.toBeInTheDocument();
    await waitFor(() => expect(native.heroTagsState).toHaveBeenCalledWith(HERO));
    fireEvent.click(within(menuList()).getByRole('button', { name: /matchmaking/ }));
    fireEvent.click(screen.getByRole('button', { name: /Hero tags · the three words/ }));
    expect(writes).toBe(0);
    for (const call of [native.takenClipCheck, native.takenClipHeroes, native.takenClipReport]) expect(call).not.toHaveBeenCalled();
  });

  it('lights the selected part’s box in the drawing: from the legend, the drawing and the sections', async () => {
    const scrolled: string[] = [];
    Element.prototype.scrollIntoView = function (this: Element) { scrolled.push(this.getAttribute('data-section') ?? this.tagName); };
    await open(<Page initial={withCustomization()}/>);
    expect(lit()).toBe('pose');
    fireEvent.click(screen.getByRole('button', { name: /Roster picture · the card/ }));
    expect(lit()).toBe('roster');
    expect(screen.getByRole('button', { name: /Roster picture · the card/ })).toHaveAttribute('aria-pressed', 'true');
    expect(scrolled).toEqual(['roster']);
    fireEvent.click(document.querySelector('.ss-map-part[data-part="name"]')!);
    expect(lit()).toBe('name');
    fireEvent.focus(screen.getByLabelText('Tag 1'));
    expect(lit()).toBe('tags');
    fireEvent.pointerDown(within(menuList()).getByRole('button', { name: /shop/ }));
    expect(lit()).toBe('pose');
  });

  it('keeps the 3D player mounted when another clip, part or section is chosen', async () => {
    await open(<Page initial={withCustomization()}/>);
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('ui_hero_select'));
    fireEvent.click(within(menuList()).getByRole('button', { name: /shop/ }));
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('ui_shop'));
    fireEvent.click(screen.getByRole('button', { name: /Name picture · the lettering/ }));
    fireEvent.click(screen.getByRole('button', { name: /Hero tags · the three words/ }));
    fireEvent.click(within(menuList()).getByRole('button', { name: /hero select/ }));
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('ui_hero_select'));
    expect(probe.mounts).toBe(1);
    expect(probe.unmounts).toBe(0);
  });

  it('takes a pose with the Motion page’s own card: one step per choice', async () => {
    await open(<Page initial={withCustomization()}/>);
    const card = () => screen.getByRole('region', { name: 'Clip Menu screen: hero select' });
    fireEvent.click(within(card()).getByRole('button', { name: 'Another hero’s animation' }));
    fireEvent.click(await within(card()).findByRole('button', { name: 'Hero' }));
    fireEvent.click(await within(card()).findByRole('option', { name: 'Other' }));
    await waitFor(() => expect(within(card()).getByRole('button', { name: 'Animation' })).not.toBeDisabled());
    expect(writes).toBe(0);
    fireEvent.click(within(card()).getByRole('button', { name: 'Animation' }));
    fireEvent.click(within(card()).getByRole('option', { name: 'Menu screen: hero select' }));
    expect(writes).toBe(1);
    expect(saved().customization.animations).toEqual([expect.objectContaining({ target: target('ui_hero_select'), taken: expect.objectContaining({ hero: OTHER }) })]);
    await waitFor(() => expect(screen.getByRole('button', { name: /Menu animations · the hero/ })).toHaveTextContent('1 of 3 changed'));
    expect(screen.getByText('1 change')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Test undo' }));
    expect(saved().customization.animations).toEqual([]);
  });

  it('edits the roster picture with Extras’ editor and shows the name picture as the game’s', async () => {
    const row: ResourceReplacement = { enabled: true, source: 'C:\\pictures\\roster.png', target: ROSTER, allow_shared: false, fit: 'contain' };
    await open(<Page initial={withCustomization({ icons: [row] })}/>);
    const picture = screen.getByRole('region', { name: 'Roster picture' });
    expect(within(picture).getByRole('heading', { name: 'sample vertical' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Roster picture · the card/ })).toHaveTextContent('Replaced');
    fireEvent.click(within(picture).getByRole('button', { name: /Fill & crop/ }));
    expect(saved().customization.icons).toEqual([{ ...row, fit: 'cover' }]);
    expect(writes).toBe(1);
    const name = screen.getByRole('region', { name: 'Name picture' });
    expect(name).toHaveTextContent('Cannot be replaced yet');
    await waitFor(() => expect(native.previewExtra).toHaveBeenCalledWith(expect.objectContaining({ target: 'panorama/images/heroes/hero_names/sample.vsvg_c', kind: 'icons' })));
  });
});

describe('Hero tags editor', () => {
  it('shows the game’s text as placeholders, counts to 24 and writes nothing before Save', async () => {
    await open(<Page initial={withCustomization()}/>);
    const tag1 = await screen.findByLabelText('Tag 1');
    await waitFor(() => expect(tag1).toHaveAttribute('placeholder', 'Sniper'));
    expect(tag1.parentElement).toHaveTextContent('game’s');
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
    expect(screen.getByRole('button', { name: /Hero tags · the three words/ })).toHaveTextContent('2 changed');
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

  it('says why the tags cannot be set and offers nothing to type', async () => {
    native.heroTagsState.mockResolvedValue({ ...TAGS, settable: false, reason: 'The game’s data does not give this hero three tags.', keys: [], tags: [] });
    await open(<Page initial={withCustomization()}/>);
    expect(await screen.findByText('The game’s data does not give this hero three tags.')).toBeInTheDocument();
    expect(screen.getByLabelText('Tag 1')).toBeDisabled();
  });
});

describe('Around the page', () => {
  it('Motion lists no menu clip and says where they are', async () => {
    render(<Page initial={withCustomization()} motion/>);
    const list = () => screen.getByRole('region', { name: 'Animations' });
    await waitFor(() => expect(list().querySelector('.clip-row')).not.toBeNull());
    fireEvent.click(within(list()).getByRole('button', { name: /Emotes and other/ }));
    expect(within(list()).queryByRole('button', { name: /Menu screen/ })).not.toBeInTheDocument();
    expect(within(list()).getByRole('note')).toHaveTextContent('The 3 animations of the hero’s menu screens');
    expect(within(list()).getByRole('button', { name: 'Open Select screen' })).toBeInTheDocument();
  });

  it('Motion’s Switch all off and Remove all leave the menu clips’ rows to the Select screen page', async () => {
    const menu: ResourceReplacement = { enabled: true, target: target('ui_hero_select'), allow_shared: false, taken: { hero: OTHER, clip: 'models/heroes_wip/other/clips/ui_hero_select.vnmclip_c', timing: 'stretched', arms: 'source' } as never };
    const run: ResourceReplacement = { enabled: true, source: 'C:\\clips\\run.vnmclip_c', target: target('run_n'), allow_shared: false };
    render(<Page initial={withCustomization({ animations: [menu, run] })} motion/>);
    await waitFor(() => expect(screen.getByText('1 clip replaced')).toBeInTheDocument());
    fireEvent.click(screen.getByRole('button', { name: 'Switch all replacements off' }));
    expect(saved().customization.animations).toEqual([menu, { ...run, enabled: false }]);
    fireEvent.click(screen.getByRole('button', { name: 'Remove all replacements…' }));
    expect(screen.getByRole('alertdialog')).toHaveTextContent('Remove all 1 saved clip replacement?');
    fireEvent.click(within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Remove all' }));
    expect(saved().customization.animations).toEqual([menu]);
  });

  it('Extras → Icons lists every picture but the roster picture, and says where it went', async () => {
    const row: ResourceReplacement = { enabled: true, source: 'C:\\pictures\\roster.png', target: ROSTER, allow_shared: false };
    render(<ExtrasWorkspace project={withCustomization({ icons: [row] })} update={vi.fn()} disabled={false} fail={vi.fn()} catalog={assets} discover={vi.fn()} openSelectScreen={vi.fn()}/>);
    const library = screen.getByRole('region', { name: 'Icons assets' });
    expect(within(library).getByRole('button', { name: /sample card/ })).toBeInTheDocument();
    expect(within(library).queryByRole('button', { name: /sample vertical/ })).not.toBeInTheDocument();
    expect(within(library).getByRole('button', { name: 'Changed (0)' })).toBeInTheDocument();
    const tab = screen.getByRole('tab', { name: /Icons/ });
    expect(tab).toHaveTextContent('Icons2');
    expect(tab.querySelector('i')).toBeNull();
    expect(screen.getByRole('note')).toHaveTextContent('Sample’s roster picture (sample vertical) is on the Select screen page');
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
    expect(within(card).queryByRole('group', { name: 'Timing' })).not.toBeInTheDocument();
    await waitFor(() => expect(card).toHaveTextContent('A held pose of one frame, as Sample’s own'));
    expect(card.textContent).not.toMatch(/NaN|Infinity|times faster|times slower/);
    await act(async () => { await new Promise(resolve => setTimeout(resolve, 50)); });
    expect(writes).toBe(0);
  });
});
