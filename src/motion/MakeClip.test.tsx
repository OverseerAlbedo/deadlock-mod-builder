import { readFileSync } from 'node:fs';
import { useEffect, useRef, useState, type ReactElement } from 'react';
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Project, ResourceReplacement } from '../models';
import { ARCHIVE, archiveUnread, expectBeside, FAILURES } from '../components/archiveUnread';
import { SettingsDoor } from '../components/OpenSettings';
import type { AnimationEntry } from '../components/AssetCatalog';
import type { PreviewScene } from '../preview/packet';
import { HistoryContext, type HistoryControls } from '../history/useProjectHistory';
import { ProjectHistory } from '../history/projectHistory';
import { MotionPage } from './MotionPage';
import { MIRROR_KEY, setLanguage } from '../i18n';
import { EFFECTS_UNREAD } from '../extras/effectTypes';
import { gameFileHeld, HELD_CHINESE, HELD_DETAILS } from '../extras/gameFileHeld';
import { forgetClipPackets } from './ClipPlayer';
import { forgetGoneFiles } from '../extras/goneFiles';
import { AUTHORED_UNTRIED } from './ClipCard';
import { withMade } from './madeRows';
import { MakeClip, LIST_FAILED, MAKE_AGAIN, MAKE_FAILED, ONLY_ANIMATION_LINE, forgetMadeState } from './MakeClip';
import { ADDITIVE, MADE_SUPERSEDED, NEEDS_PREPARED, NOT_MADE, ONLY_ANIMATION_FILES, PART_TOO_LONG, SKELETON_ADVICE, SKELETON_DIFFERS, SOURCE_MISSING, type ActionList, type MadeReport } from './makeTypes';
import reference from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const native = vi.hoisted(() => ({
  filesGone: vi.fn(), rowStates: vi.fn(),
  motionCatalog: vi.fn(), clipFit: vi.fn(), clipPreview: vi.fn(), validateAssetPath: vi.fn(),
  madeClipCheck: vi.fn(), madeClipActions: vi.fn(), makeClip: vi.fn(), madeClipReport: vi.fn(), madeClipPreview: vi.fn(), fileStamps: vi.fn(),
}));
vi.mock('../api', async original => ({ ...await original<typeof import('../api')>(), api: native }));
const dialog = vi.hoisted(() => ({ open: vi.fn() }));
vi.mock('@tauri-apps/plugin-dialog', () => dialog);
const probe = vi.hoisted(() => ({ mounts: 0, unmounts: 0 }));
vi.mock('./ClipViewport', () => ({ default: function Probe({ main }: { main: { header: { clips: { name: string; which: string }[] } } }) {
  useEffect(() => { probe.mounts++; return () => { probe.unmounts++; }; }, []);
  return <div data-testid="clip-view">{main.header.clips[0].name}:{main.header.clips[0].which}</div>;
} }));

const HERO = 'models/heroes_wip/sample/sample.vmdl_c';
const clip = (label: string, extra: Partial<AnimationEntry> = {}): AnimationEntry => ({
  path: `models/heroes_wip/sample/clips/${label}.vnmclip_c`, target: `models/heroes_wip/sample/clips/${label}.vnmclip_c`, label, supported: true,
  skeleton: 'models/heroes_wip/sample/sample.vnmskel', frames: 56, duration: 1.8333, tracks: 72, events: 2, additive: false,
  name: label.replace(/_/g, ' ').replace(/^./, c => c.toUpperCase()), group: 'movement', graph_named: true, ...extra,
});
const ENTRIES = [clip('stand_idle'), clip('run_n', { name: 'Run, forward', frames: 25, duration: 0.8 }), clip('lean_forward', { additive: true, frames: 2, duration: 0.0333 })];
const RUST = readFileSync('src-tauri/crates/deadlock-components/src/made_clips.rs', 'utf8');
const rustSays = (pattern: RegExp) => pattern.exec(RUST)![1];
const WAY_REFUSED = `${rustSays(/WAY_NOT_HERE: &str = "([^"]+)"/)} ${rustSays(/WAY_ONCE_LOOPING => "([^"]+)"/)}`, HEIGHT_REFUSED = rustSays(/HEIGHT_NOT_HELD: &str = "([^"]+)"/);
const target = (label: string) => `models/heroes_wip/sample/clips/${label}.vnmclip_c`;
const FILE = 'C:\\anims\\my_character_moves.blend';
const MODEL = 'C:\\models\\my_character.blend';
const base = { ...reference.cases[1].expected, original_model: HERO, hero_name: 'Sample', dmx: 'C:\\work\\prepared.dmx', preparation_source: MODEL, animation_policy: 'preserve', ag2_mode: 'auto' } as unknown as Project;
const withRows = (rows: ResourceReplacement[]) => ({ ...base, customization: { ...base.customization, enabled: true, animations: rows } }) as Project;
const LIST: ActionList = { source: FILE, rig: 'Armature', bones: 40, driving_bones: 40, skeleton_error: null, actions: [
  { name: 'Wave', frame_start: 0, frame_end: 85, fps: 30, length_seconds: 2.8333, keyed_bones: ['Hips', 'Spine'], driving_keyed_bones: 14 },
  { name: 'Walk', frame_start: 0, frame_end: 30, fps: 30, length_seconds: 1, keyed_bones: [], driving_keyed_bones: 38 },
  { name: 'Camera', frame_start: 0, frame_end: 10, fps: 30, length_seconds: 0.3333, keyed_bones: [], driving_keyed_bones: 0 },
] };
const REPORT: MadeReport = {
  action: 'Wave', mode: 'as_it_looks', switches: { new_fixed_values: true, refit_ranges: true, still_to_moving: true },
  clip_frames: 56, clip_seconds: 1.8333, action_seconds: 2.8333, plays_from: 0, plays_to: 2.8333, stretch: 1.545,
  follow: ['pelvis', 'spine_1', 'neck_0', 'head', 'arm_upper_L'], carried: ['arm_L_IKTARGET'], between: [], kept_count: 74,
  kept_kinds: { fingers: 38, gun: 8, cloth: 12, other: 16 }, kept_examples: {}, not_in_clip: [], still_made_moving: ['pelvis'],
  still_new_fixed_value: [], still_held: [], still_kept_game_value: [], ranges_refitted: [], ranges_clamped: [], words_per_frame: [75, 78],
  loop_gap_degrees: 12.3, loop_gap_inches: 0.4, loop_blend_seconds: null, drift_removed_inches: 72.04, feet_lowest_inches: -0.79, feet_highest_inches: -0.78,
};
const madeRow = (made: Record<string, unknown> = {}): ResourceReplacement => ({ enabled: true, source: FILE, target: target('stand_idle'), allow_shared: false, made: { action: 'Wave', mode: 'as_it_looks', bones: 'keyed', ...made } as never });
function packet(name: string, which = 'game', frames = 4) {
  const header = new TextEncoder().encode(JSON.stringify({ bones: [{ name: 'root', parent: -1, position: [0, 0, 0] }], clips: [{ name, sources: [name], fps: 30, frames, segments: [frames], offset: 0, duration: (frames - 1) / 30, clip_frames: frames, additive: false, blend_may_differ: false, cut: false, which, marks: [] }] }));
  const start = Math.ceil((4 + header.length) / 4) * 4, out = new ArrayBuffer(start + frames * 48);
  new DataView(out).setUint32(0, header.length, true); new Uint8Array(out, 4, header.length).set(header);
  return out;
}
const scene = { metadata: { bounds: { min: [0, 0, 0], max: [1, 1, 2] }, meshes: [], bones: [] } } as unknown as PreviewScene;

/** The page with a history like the app's: every update is recorded, gestures go to it, and the
 * events (writes and operations) are logged in order. */
const events: string[] = [];
let history = new ProjectHistory();
function Page({ initial, preview = null, operate = true, reading = false }: { initial: Project; preview?: PreviewScene | null; operate?: boolean; reading?: boolean }) {
  const [project, setProject] = useState(initial);
  const ref = useRef(project);
  const controls: HistoryControls = { canUndo: false, canRedo: false, undo: () => undefined, redo: () => undefined, gesture: on => { events.push(`gesture:${on}`); history.gesture(on); }, fence: () => history.fence() };
  const update = (next: Project) => { events.push('write'); history.record(ref.current, next); ref.current = next; setProject(next); };
  const run = async <T,>(label: string, operation: () => Promise<T>) => { events.push(`operate:${label}`); return operation(); };
  return <HistoryContext.Provider value={controls}>
    <MotionPage project={project} update={update} disabled={reading} reading={reading} fail={vi.fn()} preview={preview} load={vi.fn()} next={vi.fn()} operate={operate ? run : undefined} openPreparation={() => events.push('open-preparation')}/>
    <output data-testid="saved">{JSON.stringify(project)}</output>
  </HistoryContext.Provider>;
}
const saved = () => JSON.parse(screen.getByTestId('saved').textContent!) as Project;
const list = () => screen.getByRole('region', { name: 'Animations' });
const rowButton = (name: RegExp) => within(list()).getByRole('button', { name });
const card = (name = 'Stand idle') => screen.getByRole('region', { name: `Clip ${name}` });
const routeButton = (name: string) => within(card()).getByRole('button', { name });
async function open(ui: ReactElement) {
  const view = render(ui);
  await waitFor(() => expect(list().querySelector('.clip-row')).not.toBeNull());
  return view;
}

beforeEach(() => {
  vi.clearAllMocks(); native.rowStates.mockRejectedValue({ message: 'Choose a workspace' }); forgetGoneFiles(); forgetClipPackets(); forgetMadeState(); probe.mounts = 0; probe.unmounts = 0; events.length = 0; history = new ProjectHistory();
  native.motionCatalog.mockImplementation(async () => ({ hero_path: HERO, animations: ENTRIES }));
  native.clipFit.mockResolvedValue({ kind: 'compiled', fits: true, checks: [] });
  native.clipPreview.mockImplementation(async (_p: Project, path: string) => packet(path.split('/').pop()!.replace('.vnmclip_c', '')));
  native.madeClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null, fit_error: null }));
  native.madeClipActions.mockResolvedValue(LIST);
  native.makeClip.mockImplementation(async (_p: Project, t: string) => ({ target: t, made: {}, report: REPORT }));
  native.madeClipReport.mockResolvedValue(REPORT);
  native.fileStamps.mockImplementation(async (paths: string[]) => paths.map(() => ({ len: 10, modified_ms: 1 })));
  native.madeClipPreview.mockImplementation(async () => packet('stand_idle', 'made'));
});

describe('Make it from my animation', () => {
  it('asks for the check and for the saved clip’s report again with Try again', async () => {
    native.madeClipCheck.mockRejectedValueOnce(gameFileHeld());
    native.madeClipReport.mockRejectedValueOnce(gameFileHeld());
    await open(<Page initial={withRows([madeRow()])}/>);
    await screen.findByText(`Whether this clip can be made from an animation could not be checked here: ${EFFECTS_UNREAD}`);
    fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
    expect(await screen.findByText(EFFECTS_UNREAD)).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Try again' }));
    await waitFor(() => expect(screen.queryByText(EFFECTS_UNREAD)).toBeNull());
    expect(screen.queryByRole('button', { name: 'Try again' })).toBeNull();
    expect(native.madeClipCheck).toHaveBeenCalledTimes(2);
    expect(native.madeClipReport).toHaveBeenCalledTimes(2);
  });
  it('says that the game’s files could not be read, for the check and for the saved clip, without the file', async () => {
    native.madeClipCheck.mockRejectedValueOnce(gameFileHeld());
    native.madeClipReport.mockRejectedValue(gameFileHeld());
    const first = await open(<Page initial={withRows([madeRow()])}/>);
    expect(await screen.findByText(`Whether this clip can be made from an animation could not be checked here: ${EFFECTS_UNREAD}`)).toBeInTheDocument();
    expect(document.body).not.toHaveTextContent(HELD_DETAILS);
    first.unmount();
    await open(<Page initial={withRows([madeRow()])}/>);
    expect(await screen.findByText(EFFECTS_UNREAD)).toBeInTheDocument();
    await act(() => setLanguage('zh-CN'));
    try { expect(document.body).toHaveTextContent(HELD_CHINESE); expect(document.body).not.toHaveTextContent(EFFECTS_UNREAD); expect(document.body).not.toHaveTextContent(HELD_DETAILS); }
    finally { await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); }
  });
  it('flipping the switch writes nothing, and the compiled route is unchanged', async () => {
    await open(<Page initial={withRows([])}/>);
    fireEvent.click(rowButton(/Stand idle/));
    const before = screen.getByTestId('saved').textContent;
    expect(routeButton('A compiled clip file')).toHaveAttribute('aria-pressed', 'true');
    expect(card()).not.toHaveTextContent('does not convert');
    fireEvent.click(routeButton('Make it from my animation'));
    expect(await within(card()).findByRole('button', { name: 'Choose file…' })).toBeInTheDocument();
    expect(native.madeClipCheck).toHaveBeenCalledWith(expect.anything(), target('stand_idle'));
    fireEvent.click(routeButton('A compiled clip file'));
    expect(within(card()).getByRole('button', { name: 'Choose a file…' })).toBeInTheDocument();
    expect(screen.getByTestId('saved').textContent).toBe(before);
    expect(events).toEqual([]);
    expect(native.madeClipActions).not.toHaveBeenCalled();
    expect(native.makeClip).not.toHaveBeenCalled();
  });
  it('says plainly when the clip cannot be made, and offers the compiled file instead', async () => {
    native.madeClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: ADDITIVE, fit_error: null }));
    await open(<Page initial={withRows([])}/>);
    fireEvent.click(rowButton(/Lean forward/));
    fireEvent.click(within(card('Lean forward')).getByRole('button', { name: 'Make it from my animation' }));
    const note = await within(card('Lean forward')).findByRole('note');
    expect(note).toHaveTextContent(ADDITIVE);
    expect(note.querySelector('strong')).toHaveTextContent('This clip cannot be made from an animation.');
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(within(card('Lean forward')).queryByRole('button', { name: 'Choose file…' })).not.toBeInTheDocument();
    fireEvent.click(within(card('Lean forward')).getByRole('button', { name: 'Use a compiled clip file instead' }));
    expect(within(card('Lean forward')).getByRole('button', { name: 'A compiled clip file' })).toHaveAttribute('aria-pressed', 'true');
    expect(events).toEqual([]);
  });
  it('asks to prepare the model again with a link to Prepare model', async () => {
    native.madeClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null, fit_error: NEEDS_PREPARED }));
    await open(<Page initial={withRows([])}/>);
    fireEvent.click(rowButton(/Stand idle/));
    fireEvent.click(routeButton('Make it from my animation'));
    expect(await within(card()).findByRole('note')).toHaveTextContent(NEEDS_PREPARED);
    fireEvent.click(within(card()).getByRole('button', { name: /Open Prepare model/ }));
    expect(events).toEqual(['open-preparation']);
  });
  it('lists a chosen file’s animations as an operation without writing, then choosing one writes ONE step before making the clip', async () => {
    dialog.open.mockResolvedValueOnce(FILE);
    await open(<Page initial={withRows([])}/>);
    fireEvent.click(rowButton(/Stand idle/));
    fireEvent.click(routeButton('Make it from my animation'));
    fireEvent.click(await within(card()).findByRole('button', { name: 'Choose file…' }));
    await within(card()).findByText(/The same skeleton as your prepared character \(40 bones\)/);
    expect(dialog.open).toHaveBeenCalledWith(expect.objectContaining({ filters: [{ name: 'Blender, FBX or glTF file', extensions: ['blend', 'fbx', 'glb', 'gltf'] }] }));
    expect(native.madeClipActions).toHaveBeenCalledWith(expect.anything(), FILE);
    // Its name breaks only after a separator, the end stays with the extension.
    const name = card().querySelector('.made-file-name')!;
    expect(name).toHaveTextContent('my_character_moves.blend');
    expect(name.querySelector('.file-name-end')).toHaveTextContent('ves.blend');
    expect(events).toEqual([`operate:${LIST_FAILED}`]);
    expect(saved().customization.animations).toEqual([]);
    const select = within(card()).getByRole('combobox', { name: 'Animation' });
    expect(within(select).getAllByRole('option').map(o => o.textContent)).toEqual(['Choose an animation…', 'Wave · 2.83 s · 86 frames', 'Walk · 1.00 s · 31 frames', 'Camera · 0.33 s · 11 frames (moves none of your character’s bones)']);
    let atMake: Project | null = null;
    native.makeClip.mockImplementationOnce(async (p: Project, t: string) => { atMake = p; return { target: t, made: {}, report: REPORT }; });
    fireEvent.change(select, { target: { value: 'Wave' } });
    await waitFor(() => expect(native.makeClip).toHaveBeenCalledTimes(1));
    // The write came first (one step), then the operation; the operation got the written project.
    expect(events).toEqual([`operate:${LIST_FAILED}`, 'write', `operate:${MAKE_FAILED}`]);
    const row = { enabled: true, source: FILE, target: target('stand_idle'), allow_shared: false, made: { action: 'Wave', mode: 'as_it_looks', bones: 'keyed' } };
    expect(saved().customization.animations).toEqual([row]);
    expect(atMake!.customization.animations).toEqual([row]);
    expect(native.makeClip).toHaveBeenCalledWith(expect.anything(), target('stand_idle'), row);
    expect(history.nextUndo()?.before.customization.animations).toEqual([]);
    // The answer is shown, never saved.
    expect(await within(card()).findByRole('list', { name: 'What the app makes' })).toHaveTextContent('5 bones follow your animation (pelvis, spine 1, neck 0, head, …)');
    expect(saved().customization.animations).toEqual([row]);
    expect(card()).toHaveTextContent('In this clip the feet end 0.8 in below the floor');
    expect(card()).toHaveTextContent('72.0 in of travel was removed.');
    expect(card()).toHaveTextContent('The game fixes this clip’s length at 1.83 s. Your 2.83 s animation plays 1.5 times as fast to fit it.');
    expect(card()).not.toHaveTextContent(AUTHORED_UNTRIED);
    expect(rowButton(/Stand idle/)).toHaveTextContent('Replaced');
  });
  it('offers the model’s own Blender file and names the bone of a skeleton that differs', async () => {
    const differs = `${SKELETON_DIFFERS} (the bone spine_02 is missing). ${SKELETON_ADVICE}`;
    native.madeClipActions.mockResolvedValueOnce({ ...LIST, source: MODEL, skeleton_error: differs });
    await open(<Page initial={withRows([])}/>);
    fireEvent.click(rowButton(/Stand idle/));
    fireEvent.click(routeButton('Make it from my animation'));
    fireEvent.click(await within(card()).findByRole('button', { name: 'Use my model’s own file' }));
    expect(await within(card()).findByText(differs)).toBeInTheDocument();
    expect(native.madeClipActions).toHaveBeenCalledWith(expect.anything(), MODEL);
    expect(within(card()).queryByRole('combobox', { name: 'Animation' })).not.toBeInTheDocument();
    expect(saved().customization.animations).toEqual([]);
  });
  it('says so in one line when a file has no animation that moves the character', async () => {
    native.madeClipActions.mockResolvedValueOnce({ ...LIST, actions: [LIST.actions[2]] });
    await open(<Page initial={withRows([])}/>);
    fireEvent.click(rowButton(/Stand idle/));
    fireEvent.click(routeButton('Make it from my animation'));
    fireEvent.click(await within(card()).findByRole('button', { name: 'Use my model’s own file' }));
    expect(await within(card()).findByText('This file has no animation that moves your character’s bones.')).toBeInTheDocument();
  });
  it('opens a made clip on the make route with its report, writes each option as a step without Blender, and the mode with Blender', async () => {
    await open(<Page initial={withRows([madeRow()])}/>);
    expect(routeButton('Make it from my animation')).toHaveAttribute('aria-pressed', 'true');
    expect(await within(card()).findByRole('list', { name: 'What the app makes' })).toBeInTheDocument();
    expect(native.clipFit).not.toHaveBeenCalled();
    expect(native.madeClipActions).not.toHaveBeenCalled();
    expect(within(card()).getByText('Made from your animation.')).toBeInTheDocument();
    fireEvent.click(within(card()).getByRole('radio', { name: /Every matched bone/ }));
    expect(saved().customization.animations?.[0].made).toEqual({ action: 'Wave', mode: 'as_it_looks', bones: 'all' });
    fireEvent.click(within(card()).getByRole('switch', { name: 'Stay in place' }));
    expect(saved().customization.animations?.[0].made).toEqual({ action: 'Wave', mode: 'as_it_looks', in_place: false, bones: 'all' });
    fireEvent.click(within(card()).getByRole('switch', { name: 'Blend the end into the start' }));
    expect(saved().customization.animations?.[0].made).toEqual({ action: 'Wave', mode: 'as_it_looks', loop_blend_seconds: 0.25, in_place: false, bones: 'all' });
    expect(card()).toHaveTextContent('Before the blend, its last frame is 12° and 0.4 in away from its first.');
    await waitFor(() => expect(native.madeClipReport).toHaveBeenLastCalledWith(expect.anything(), target('stand_idle'), expect.objectContaining({ made: { action: 'Wave', mode: 'as_it_looks', loop_blend_seconds: 0.25, in_place: false, bones: 'all' } })));
    expect(native.makeClip).not.toHaveBeenCalled();
    expect(events).toEqual(['write', 'write', 'write']);
    fireEvent.click(within(card()).getByRole('radio', { name: /Change from my rest pose/ }));
    await waitFor(() => expect(native.makeClip).toHaveBeenCalledTimes(1));
    expect(events).toEqual(['write', 'write', 'write', 'write', `operate:${MAKE_FAILED}`]);
  });
  it('offers no way to play on a menu screen while the app offers none: How it plays lists the game’s length only, without a heading', async () => {
    await open(<Page initial={withRows([madeRow()])}/>);
    await within(card()).findByRole('list', { name: 'What the app makes' });
    const ways = within(card()).getByRole('group', { name: 'How it plays' });
    expect(within(ways).getAllByRole('button').map(b => b.getAttribute('aria-label'))).toEqual(['Fit it to this animation’s length', 'Play a part at its own speed']);
    expect(within(ways).getByRole('button', { name: 'Fit it to this animation’s length' })).toHaveAttribute('aria-pressed', 'true');
    // The chosen way says what it means in one sentence and holds its own controls.
    expect(within(ways).getByRole('button', { name: 'Fit it to this animation’s length' })).toHaveTextContent('Your 2.83 s animation plays 1.5 times as fast to fit it.');
    // A screen reader hears the sentence too: it is the chosen way's description, the name stays the title.
    expect(within(ways).getByRole('button', { name: 'Fit it to this animation’s length' })).toHaveAccessibleDescription('The game fixes this clip’s length at 1.83 s. Your 2.83 s animation plays 1.5 times as fast to fit it.');
    expect(within(ways).getByRole('button', { name: 'Play a part at its own speed' })).toHaveAccessibleDescription('');
    expect(within(ways).getByRole('switch', { name: 'Blend the end into the start' })).not.toBeChecked();
    expect(ways).not.toHaveTextContent('As the game plays it');
    expect(ways).not.toHaveTextContent('At its own length');
    expect(within(card()).queryByRole('group', { name: 'Height of your pose' })).toBeNull();
    // A part at its own speed is one write, with its strip in its own box.
    events.length = 0;
    fireEvent.click(within(ways).getByRole('button', { name: 'Play a part at its own speed' }));
    expect(events).toEqual(['write']);
    expect(saved().customization.animations?.[0].made).toEqual({ action: 'Wave', mode: 'as_it_looks', part_start_seconds: 0, bones: 'keyed' });
    await waitFor(() => expect(within(ways).getByRole('button', { name: 'Play a part at its own speed' })).toHaveAccessibleDescription('The game fixes this clip’s length at 1.83 s. Your animation plays at its own speed, from 0.00 s to 2.83 s.'));
    expect(within(ways).getByRole('button', { name: 'Fit it to this animation’s length' })).toHaveAccessibleDescription('');
    expect(within(ways).getByRole('slider', { name: 'Where the part starts' })).toBeInTheDocument();
    // Choosing the chosen way again writes nothing.
    fireEvent.click(within(ways).getByRole('button', { name: 'Play a part at its own speed' }));
    expect(events).toEqual(['write']);
    fireEvent.click(within(ways).getByRole('button', { name: 'Fit it to this animation’s length' }));
    expect(saved().customization.animations?.[0].made).toEqual({ action: 'Wave', mode: 'as_it_looks', bones: 'keyed' });
    expect(within(ways).queryByRole('slider', { name: 'Where the part starts' })).toBeNull();
    expect(native.makeClip).not.toHaveBeenCalled();
  });
  it('keeps the choices on while the hero’s assets are read, and only what needs Blender waits', async () => {
    await open(<Page initial={withRows([madeRow()])} reading/>);
    const part = await within(card()).findByRole('button', { name: 'Play a part at its own speed' });
    expect(part).toBeEnabled();
    expect(within(card()).getByRole('button', { name: 'Change file…' })).toBeDisabled();
    expect(within(card()).getByRole('button', { name: 'List the file’s animations' })).toBeDisabled();
    for (const mode of within(card()).getAllByRole('radio').filter(r => r.getAttribute('name')?.startsWith('made-mode'))) expect(mode).toBeDisabled();
    events.length = 0;
    fireEvent.click(part);
    expect(events).toEqual(['write']);
    expect(saved().customization.animations?.[0].made?.part_start_seconds).toBe(0);
    expect(native.makeClip).not.toHaveBeenCalled();
  });
  describe('an animation shorter than the clip', () => {
    // Walk: 1 s, for a clip of 1.83 s.
    const SHORT = 'Your animation (1.00 s) is shorter than this clip (1.83 s), so no part of it can fill the clip. Choose another way to play it.';
    const FITTED = 'The game fixes this clip’s length at 1.83 s. Your 1.00 s animation plays at 55% of its speed to fit it.';
    const REFUSED = `${PART_TOO_LONG} (from 0.000 s the clip needs 1.833 s, the action has 1.000 s)`;
    const walk = { ...REPORT, action: 'Walk', action_seconds: 1, plays_to: 1, stretch: 0.545 };
    const way = (name: string) => within(card()).getByRole('button', { name });
    const FIT = 'Fit it to this animation’s length', PART = 'Play a part at its own speed';
    beforeEach(() => {
      native.madeClipReport.mockImplementation(async (_p: Project, _t: string, row: ResourceReplacement) => { if (row.made?.part_start_seconds !== undefined) throw { message: REFUSED }; return walk; });
    });
    it('says that no part of it can fill the clip, before that way is chosen and while it is', async () => {
      await open(<Page initial={withRows([madeRow({ action: 'Walk' })])}/>);
      await within(card()).findByRole('list', { name: 'What the app makes' });
      expect(way(FIT)).toHaveTextContent(FITTED);
      expect(way(PART)).toHaveTextContent(SHORT);
      // As the other ways that are refused after a choice: it can be chosen.
      expect(way(PART)).toBeEnabled();
      fireEvent.click(way(PART));
      await waitFor(() => expect(card()).toHaveTextContent(REFUSED));
      expect(way(PART)).toHaveAttribute('aria-pressed', 'true');
      expect(way(PART)).toHaveAccessibleDescription(SHORT);
      expect(way(FIT)).toHaveTextContent(FITTED);
    });
    it('says it in Explanations Short too before that way is chosen, and no other sentence of a way not chosen', async () => {
      localStorage.setItem('dmb.explanations', 'short');
      await open(<Page initial={withRows([madeRow({ action: 'Walk', way: 'hold', hold_seconds: 0.5 })])}/>);
      await within(card()).findByRole('list', { name: 'What the app makes' });
      expect(way(PART)).toHaveAttribute('aria-pressed', 'false');
      expect(way(PART)).toHaveTextContent(SHORT);
      expect(way(PART)).toHaveAccessibleDescription(SHORT);
      expect(way(FIT)).toHaveTextContent(new RegExp(`^${FIT}$`));
    });
    it('says both from the lengths alone, without a report', async () => {
      native.madeClipReport.mockRejectedValue({ message: REFUSED });
      await open(<Page initial={withRows([madeRow({ action: 'Walk', part_start_seconds: 0 })])}/>);
      await waitFor(() => expect(card()).toHaveTextContent(REFUSED));
      // The animation's length is not known until the file's animations are listed.
      expect(way(PART)).toHaveTextContent(/^Play a part at its own speed$/);
      fireEvent.click(within(card()).getByRole('button', { name: 'List the file’s animations' }));
      await waitFor(() => expect(way(PART)).toHaveAccessibleDescription(SHORT));
      expect(way(FIT)).toHaveTextContent(FITTED);
      expect(card()).toHaveTextContent(REFUSED);
    });
    it('says it in Chinese', async () => {
      await open(<Page initial={withRows([madeRow({ action: 'Walk' })])}/>);
      await within(card()).findByRole('list', { name: 'What the app makes' });
      try {
        await act(() => setLanguage('zh-CN'));
        expect(document.body).toHaveTextContent('你的动画（1.00 秒）比此动画片段（1.83 秒）短，它的任何一部分都无法填满此动画片段。请选择其他播放方式。');
      } finally { await act(() => setLanguage('en')); }
    });
  });
  it('sets the height of a held menu pose where the app offers it: the head or the feet, then higher or lower', async () => {
    native.madeClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null, fit_error: null, pose_height: true }));
    await open(<Page initial={withRows([madeRow()])}/>);
    await within(card()).findByRole('list', { name: 'What the app makes' });
    const height = within(card()).getByRole('group', { name: 'Height of your pose' });
    expect(within(height).getAllByRole('button').map(b => b.textContent)).toEqual(['Head where Sample’s is', 'Feet where Sample’s are']);
    expect(within(height).getByRole('button', { name: 'Head where Sample’s is' })).toHaveAttribute('aria-pressed', 'true');
    events.length = 0;
    fireEvent.click(within(height).getByRole('button', { name: 'Feet where Sample’s are' }));
    expect(events).toEqual(['write']);
    expect(saved().customization.animations?.[0].made).toEqual({ action: 'Wave', mode: 'as_it_looks', bones: 'keyed', pose_height: 'feet' });
    const offset = within(card()).getByRole('slider', { name: 'Higher or lower (inches)' });
    expect(offset).toHaveAttribute('min', '-48');
    expect(offset).toHaveAttribute('max', '48');
    fireEvent.change(offset, { target: { value: '2.5' } });
    expect(saved().customization.animations?.[0].made).not.toHaveProperty('height_offset_inches');
    fireEvent.pointerUp(offset);
    expect(saved().customization.animations?.[0].made).toEqual({ action: 'Wave', mode: 'as_it_looks', bones: 'keyed', pose_height: 'feet', height_offset_inches: 2.5 });
    expect(card()).toHaveTextContent('2.5 in');
    expect(card()).toHaveTextContent('If your pose floats or sinks');
    expect(native.makeClip).not.toHaveBeenCalled();
  });
  it('greys the height with one line why when only the bones the animation moves follow it and it does not move the hips', async () => {
    native.madeClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null, fit_error: null, pose_height: true }));
    native.madeClipReport.mockResolvedValue({ ...REPORT, follow: ['spine_1', 'neck_0', 'head', 'arm_upper_L'] });
    const view = await open(<Page initial={withRows([madeRow()])}/>);
    await within(card()).findByRole('list', { name: 'What the app makes' });
    const height = within(card()).getByRole('group', { name: 'Height of your pose' });
    for (const button of within(height).getAllByRole('button')) expect(button).toBeDisabled();
    expect(within(card()).getByRole('slider', { name: 'Higher or lower (inches)' })).toBeDisabled();
    expect(card()).toHaveTextContent('Only the bones your animation moves follow it, and it does not move the hips: the body stays where Sample’s is, so the height changes nothing.');
    expect(card()).not.toHaveTextContent('If your pose floats or sinks');
    view.unmount(); forgetMadeState();
    // Every bone follows: the height works as before.
    await open(<Page initial={withRows([madeRow({ bones: 'all' })])}/>);
    await within(card()).findByRole('list', { name: 'What the app makes' });
    for (const button of within(within(card()).getByRole('group', { name: 'Height of your pose' })).getAllByRole('button')) expect(button).toBeEnabled();
    expect(card()).toHaveTextContent('If your pose floats or sinks');
  });
  it('greys a saved height too where it changes nothing, keeps it, and gives it back live with Every matched bone', async () => {
    native.madeClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null, fit_error: null, pose_height: true }));
    native.madeClipReport.mockResolvedValue({ ...REPORT, follow: ['spine_1', 'neck_0', 'head', 'arm_upper_L'] });
    await open(<Page initial={withRows([madeRow({ pose_height: 'feet', height_offset_inches: 11 })])}/>);
    await within(card()).findByRole('list', { name: 'What the app makes' });
    const height = () => within(card()).getByRole('group', { name: 'Height of your pose' });
    for (const button of within(height()).getAllByRole('button')) expect(button).toBeDisabled();
    expect(within(height()).getByRole('button', { name: 'Feet where Sample’s are' })).toHaveAttribute('aria-pressed', 'true');
    expect(within(card()).getByRole('slider', { name: 'Higher or lower (inches)' })).toBeDisabled();
    fireEvent.click(within(height()).getByRole('button', { name: 'Head where Sample’s is' }));
    expect(saved().customization.animations?.[0].made).toEqual({ action: 'Wave', mode: 'as_it_looks', bones: 'keyed', pose_height: 'feet', height_offset_inches: 11 });
    fireEvent.click(within(card()).getByRole('radio', { name: /Every matched bone/ }));
    expect(saved().customization.animations?.[0].made).toEqual({ action: 'Wave', mode: 'as_it_looks', bones: 'all', pose_height: 'feet', height_offset_inches: 11 });
    await waitFor(() => expect(within(height()).getByRole('button', { name: 'Head where Sample’s is' })).toBeEnabled());
    expect(within(card()).getByRole('slider', { name: 'Higher or lower (inches)' })).toBeEnabled();
  });
  it('a saved height the app does not offer can always be taken back', async () => {
    await open(<Page initial={withRows([madeRow({ pose_height: 'feet', height_offset_inches: 3 })])}/>);
    await within(card()).findByRole('list', { name: 'What the app makes' });
    fireEvent.click(within(within(card()).getByRole('group', { name: 'Height of your pose' })).getByRole('button', { name: 'Head where Sample’s is' }));
    const offset = within(card()).getByRole('slider', { name: 'Higher or lower (inches)' });
    fireEvent.change(offset, { target: { value: '0' } });
    fireEvent.pointerUp(offset);
    expect(saved().customization.animations?.[0].made).toEqual({ action: 'Wave', mode: 'as_it_looks', bones: 'keyed' });
    expect(within(card()).queryByRole('group', { name: 'Height of your pose' })).toBeNull();
  });
  it('shows no way of playing until it knows which ways the clip has, so a press cannot replace the saved one', async () => {
    let answer = (_: unknown) => {};
    native.madeClipCheck.mockImplementation(() => new Promise(done => { answer = done; }));
    await open(<Page initial={withRows([madeRow({ way: 'hold', hold_seconds: 0.5 })])}/>);
    await waitFor(() => expect(native.madeClipCheck).toHaveBeenCalled());
    await act(async () => undefined);
    expect(within(card()).queryByRole('button', { name: 'Fit it to this animation’s length' })).toBeNull();
    expect(card()).toHaveTextContent('Checking whether this clip can be made from an animation…');
    await act(async () => { answer({ target: target('stand_idle'), refusal: null, fit_error: null, places: ['hover'], ways: ['once', 'hold'] }); });
    expect(within(card()).getByRole('button', { name: 'Hold one moment' })).toHaveAttribute('aria-pressed', 'true');
    expect(within(card()).getByRole('button', { name: 'Fit it to this animation’s length' })).toBeInTheDocument();
    expect(card()).not.toHaveTextContent('Checking whether');
  });
  it('offers the ways of the clip’s places: the strip of the whole animation, the held moment, and no part or blend that does not fit', async () => {
    native.madeClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null, fit_error: null, places: ['hover'], ways: ['once', 'hold'] }));
    await open(<Page initial={withRows([madeRow()])}/>);
    await within(card()).findByRole('list', { name: 'What the app makes' });
    const ways = within(card()).getByRole('group', { name: 'How it plays' });
    expect(within(ways).getAllByRole('button').map(b => b.getAttribute('aria-label'))).toEqual(['Fit it to this animation’s length', 'Play a part at its own speed', 'Play once, then stop at the end', 'Hold one moment']);
    expect([...ways.querySelectorAll('.taken-way-group')].map(p => p.textContent)).toEqual(['As the game plays it (1.83 s)', 'At its own length (2.83 s), on the menu screens']);
    expect(card()).toHaveTextContent('While the hero is hovered on the hero selection screen');
    fireEvent.click(within(ways).getByRole('button', { name: 'Play once, then stop at the end' }));
    expect(saved().customization.animations?.[0].made).toEqual({ action: 'Wave', mode: 'as_it_looks', bones: 'keyed', way: 'once' });
    expect(within(ways).getByRole('button', { name: 'Play once, then stop at the end' })).toHaveTextContent('The whole animation, then the last pose stays.');
    // The ways that are not chosen say what choosing them would do.
    await waitFor(() => expect(within(ways).getByRole('button', { name: 'Fit it to this animation’s length' })).toHaveTextContent('Your 2.83 s animation plays 1.5 times as fast to fit it.'));
    expect(within(ways).getByRole('button', { name: 'Play a part at its own speed' })).toHaveTextContent('Your animation plays at its own speed, from 0.00 s to 1.83 s.');
    expect(within(card()).queryByRole('slider', { name: 'Where the part starts' })).toBeNull();
    expect(within(card()).queryByRole('switch', { name: 'Blend the end into the start' })).toBeNull();
    expect(within(card()).getByRole('slider', { name: 'Where in the animation (seconds)' })).toBeInTheDocument();
    expect(card()).toHaveTextContent('While the hero is hovered the game plays it once and keeps the last pose: it never loops there.');
    fireEvent.click(within(card()).getByRole('button', { name: 'Hold one moment' }));
    expect(saved().customization.animations?.[0].made).toEqual({ action: 'Wave', mode: 'as_it_looks', bones: 'keyed', way: 'hold', hold_seconds: 0 });
    const moment = within(card()).getByRole('slider', { name: 'The moment held (seconds)' });
    fireEvent.change(moment, { target: { value: '0.5' } });
    fireEvent.pointerUp(moment);
    expect(saved().customization.animations?.[0].made).toMatchObject({ way: 'hold', hold_seconds: 0.5 });
    // Leaving a way for a part at its own speed is one write.
    events.length = 0;
    fireEvent.click(within(card()).getByRole('button', { name: 'Play a part at its own speed' }));
    expect(events).toEqual(['write']);
    expect(saved().customization.animations?.[0].made).toEqual({ action: 'Wave', mode: 'as_it_looks', part_start_seconds: 0, bones: 'keyed' });
    fireEvent.click(within(card()).getByRole('button', { name: 'Hold one moment' }));
    fireEvent.click(within(card()).getByRole('button', { name: 'Fit it to this animation’s length' }));
    expect(saved().customization.animations?.[0].made).toEqual({ action: 'Wave', mode: 'as_it_looks', bones: 'keyed' });
    expect(native.makeClip).not.toHaveBeenCalled();
  });
  it.each([
    ['Play a part at its own speed', 'before its length is known', { part_start_seconds: 0.5 }, false],
    ['Play a part at its own speed', 'at a start between two steps of its strip', { part_start_seconds: 0.333 }, true],
    ['Play a part at its own speed', 'at the start', { part_start_seconds: 0 }, true],
    ['Fit it to this animation’s length', 'as made', {}, true],
    ['Fit it to this animation’s length', 'before its length is known', {}, false],
    ['Play once, then stop at the end', 'as made', { way: 'once' }, true],
    ['Hold one moment', 'at its moment', { way: 'hold', hold_seconds: 0.333 }, true],
    ['Loop', 'with a blend', { way: 'loop', loop_blend_seconds: 0.5 }, true],
  ])('a way that is chosen already changes nothing when it is pressed again: %s, %s', async (name, _state, made, known) => {
    native.madeClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null, fit_error: null, places: ['hover'], ways: ['loop', 'once', 'hold'] }));
    if (!known) native.madeClipReport.mockImplementation(() => new Promise(() => undefined));
    // (`withMade`: the keys in the order of a saved file.)
    await open(<Page initial={withRows([withMade(madeRow(made), {})])}/>);
    if (known) await within(card()).findByRole('list', { name: 'What the app makes' });
    const way = await within(card()).findByRole('button', { name });
    expect(way).toHaveAttribute('aria-pressed', 'true');
    const before = saved(); events.length = 0;
    fireEvent.click(way);
    expect(saved()).toEqual(before);
    expect(events).toEqual([]);
    expect(history.nextUndo()).toBeFalsy();
  });
  it('moves the moment held only once the animation’s length is known', async () => {
    native.madeClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null, fit_error: null, places: ['hover'], ways: ['once', 'hold'] }));
    let answer = (_: MadeReport) => {};
    native.madeClipReport.mockImplementation(() => new Promise(done => { answer = done; }));
    await open(<Page initial={withRows([madeRow({ way: 'hold', hold_seconds: 0 })])}/>);
    const slider = await within(card()).findByRole('slider', { name: 'The moment held (seconds)' });
    await waitFor(() => expect(native.madeClipReport).toHaveBeenCalled());
    expect(slider).toBeDisabled();
    await act(async () => { answer(REPORT); });
    expect(slider).toBeEnabled();
  });
  it.each([
    ['The moment held (seconds)', 'hold_seconds', [0.01, 0.02, 0.03]],
    ['Higher or lower (inches)', 'height_offset_inches', [0.5, 1, 1.5]],
  ] as const)('keeps the keyboard on the slider “%s”: one write a step', async (name, key, steps) => {
    native.madeClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null, fit_error: null, pose_height: true, places: ['hover'], ways: ['once', 'hold'] }));
    await open(<Page initial={withRows([madeRow({ way: 'hold', hold_seconds: 0 })])}/>);
    await within(card()).findByRole('list', { name: 'What the app makes' });
    const slider = within(card()).getByRole('slider', { name });
    slider.focus(); events.length = 0;
    for (const at of steps) {
      fireEvent.change(slider, { target: { value: String(at) } });
      fireEvent.keyUp(slider, { key: 'ArrowRight' });
      expect(slider).toHaveFocus();
      expect(saved().customization.animations?.[0].made).toMatchObject({ [key]: at });
    }
    fireEvent.blur(slider);
    expect(events).toEqual(['write', 'write', 'write']);
  });
  it('gives the list of what the app makes back as it was after a choice that was refused', async () => {
    await open(<Page initial={withRows([madeRow()])}/>);
    const fold = () => card().querySelector<HTMLDetailsElement>('.made-makes-fold');
    await waitFor(() => expect(fold()).not.toBeNull());
    const refuse = async () => {
      native.madeClipReport.mockRejectedValueOnce({ message: 'The animation is too short.' });
      fireEvent.click(within(card()).getByRole('button', { name: 'Play a part at its own speed' }));
      await within(card()).findByText('The animation is too short.');
      expect(fold()).toBeNull();
      fireEvent.click(within(card()).getByRole('button', { name: 'Fit it to this animation’s length' }));
      await waitFor(() => expect(fold()).not.toBeNull());
    };
    await refuse();
    expect(fold()!.open).toBe(false);
    await act(async () => { fold()!.open = true; await new Promise(resolve => setTimeout(resolve, 0)); });
    await refuse();
    expect(fold()!.open).toBe(true);
  });
  it('the way Loop and the switch that blends the end into the start are two things with two names', async () => {
    native.madeClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null, fit_error: null, places: ['hover'], ways: ['loop', 'once', 'hold'] }));
    await open(<Page initial={withRows([madeRow({ loop_blend_seconds: 0.3 })])}/>);
    await within(card()).findByRole('list', { name: 'What the app makes' });
    const ways = within(card()).getByRole('group', { name: 'How it plays' });
    // The card's order: once, loop, hold.
    expect(within(ways).getAllByRole('button').map(b => b.getAttribute('aria-label'))).toEqual(['Fit it to this animation’s length', 'Play a part at its own speed', 'Play once, then stop at the end', 'Loop', 'Hold one moment']);
    expect(within(card()).queryByRole('switch', { name: 'Loop' })).toBeNull();
    events.length = 0;
    fireEvent.click(within(ways).getByRole('button', { name: 'Loop' }));
    expect(events).toEqual(['write']);
    expect(saved().customization.animations?.[0].made).toEqual({ action: 'Wave', mode: 'as_it_looks', loop_blend_seconds: 0.3, bones: 'keyed', way: 'loop' });
    const blend = within(ways).getByRole('switch', { name: 'Blend the end into the start' });
    expect(blend).toBeChecked();
    expect(within(ways).getByRole('slider', { name: 'Blend length' })).toHaveValue('0.3');
    expect(card()).toHaveTextContent('The last 0.30 s blends into the start, so the loop has no jump.');
    expect(card()).toHaveTextContent('While the hero is hovered it plays again and again.');
    fireEvent.click(blend);
    expect(saved().customization.animations?.[0].made).toEqual({ action: 'Wave', mode: 'as_it_looks', bones: 'keyed', way: 'loop' });
    // Once and Hold have no blend.
    fireEvent.click(within(ways).getByRole('button', { name: 'Hold one moment' }));
    expect(within(card()).queryByRole('switch', { name: 'Blend the end into the start' })).toBeNull();
    expect(native.makeClip).not.toHaveBeenCalled();
  });
  it('a drag of the part’s start is one undo step', async () => {
    const now = vi.spyOn(Date, 'now');
    let clock = 1_000_000; now.mockImplementation(() => (clock += 5000));
    try {
      await open(<Page initial={withRows([madeRow({ part_start_seconds: 0 })])}/>);
      const strip = await within(card()).findByRole('slider', { name: 'Where the part starts' });
      const beforeDrag = saved();
      fireEvent.pointerDown(strip);
      for (const value of ['0.2', '0.5', '0.8']) fireEvent.change(strip, { target: { value } });
      fireEvent.pointerUp(strip);
      expect(saved().customization.animations?.[0].made?.part_start_seconds).toBe(0.8);
      expect(events).toEqual(['gesture:true', 'write', 'write', 'write', 'gesture:false']);
      const step = history.nextUndo()!;
      expect(step.before.customization.animations).toEqual(beforeDrag.customization.animations);
      expect(step.after.customization.animations?.[0].made?.part_start_seconds).toBe(0.8);
      expect(within(card()).getByRole('button', { name: 'Play a part at its own speed' })).toHaveAttribute('aria-pressed', 'true');
      expect(card()).toHaveTextContent('Starts at 0.80 s of 2.83 s');
    } finally { now.mockRestore(); }
  });
  it('asks for the report one request at a time and shows only the newest answer', async () => {
    const answers: ((value: MadeReport) => void)[] = [];
    native.madeClipReport.mockImplementation(() => new Promise<MadeReport>(resolve => { answers.push(resolve); }));
    await open(<Page initial={withRows([madeRow()])}/>);
    await waitFor(() => expect(native.madeClipReport).toHaveBeenCalledTimes(1));
    fireEvent.click(within(card()).getByRole('switch', { name: 'Stay in place' }));
    fireEvent.click(within(card()).getByRole('switch', { name: 'Blend the end into the start' }));
    // One running, the newest waiting: nothing else was sent.
    expect(native.madeClipReport).toHaveBeenCalledTimes(1);
    await act(async () => { answers[0]({ ...REPORT, follow: ['old'] }); });
    await waitFor(() => expect(native.madeClipReport).toHaveBeenCalledTimes(2));
    expect(native.madeClipReport.mock.calls[1][2].made).toEqual({ action: 'Wave', mode: 'as_it_looks', loop_blend_seconds: 0.25, in_place: false, bones: 'keyed' });
    expect(within(card()).queryByRole('list', { name: 'What the app makes' })).not.toBeInTheDocument();
    await act(async () => { answers[1]({ ...REPORT, follow: ['head'] }); });
    expect(within(card()).getByRole('list', { name: 'What the app makes' })).toHaveTextContent('1 bone follows your animation (head)');
  });
  it('drops a superseded answer quietly', async () => {
    native.madeClipReport.mockRejectedValueOnce({ message: MADE_SUPERSEDED });
    await open(<Page initial={withRows([madeRow()])}/>);
    // Asked again: the choice is still the card's own.
    expect(await within(card()).findByRole('list', { name: 'What the app makes' })).toBeInTheDocument();
    expect(native.madeClipReport).toHaveBeenCalledTimes(2);
    expect(card()).not.toHaveTextContent(MADE_SUPERSEDED);
  });
  it('a report that is replaced every time is not asked without end: the card says why, with Try again, in both languages', async () => {
    // Bounded here too, so that a card that asks without end fails this test and does not hang it.
    let asked = 0;
    native.madeClipReport.mockImplementation(() => (++asked > 40 ? new Promise(() => undefined) : Promise.reject({ kind: 'cancelled', message: 'superseded' })));
    await open(<Page initial={withRows([madeRow()])}/>);
    expect(await within(card()).findByText('Other requests kept taking the place of this one.')).toBeInTheDocument();
    expect(asked).toBeLessThan(6);
    expect(card()).not.toHaveTextContent('Reading what the app makes…');
    await act(() => setLanguage('zh-CN'));
    try { expect(document.body).toHaveTextContent('其他请求一再取代了此请求。'); }
    finally { await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); }
    native.madeClipReport.mockResolvedValue(REPORT);
    fireEvent.click(within(card()).getByRole('button', { name: 'Try again' }));
    expect(await within(card()).findByRole('list', { name: 'What the app makes' })).toBeInTheDocument();
  });

  it('the player asks a replaced clip again, a few times at most, then says why with Try again', async () => {
    let asked = 0;
    native.madeClipPreview.mockImplementation(() => (++asked > 40 ? new Promise(() => undefined) : Promise.reject({ kind: 'cancelled', message: 'superseded' })));
    await open(<Page initial={withRows([madeRow()])} preview={scene}/>);
    const player = screen.getByRole('region', { name: 'Clip player' });
    await screen.findByTestId('clip-view');
    fireEvent.click(within(player).getByRole('button', { name: 'Your animation' }));
    expect(await within(player).findByText(/Other requests kept taking the place of this one\./)).toBeInTheDocument();
    expect(asked).toBeGreaterThan(1);
    expect(asked).toBeLessThan(6);
    native.madeClipPreview.mockImplementation(async () => packet('again', 'made'));
    fireEvent.click(within(player).getByRole('button', { name: 'Try again' }));
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('again:made'));
    expect(player).not.toHaveTextContent('Other requests');
  });

  it('a page that is closed asks for no further clip of its player', async () => {
    const answers: ((value: ArrayBuffer) => void)[] = [];
    native.madeClipPreview.mockImplementation(() => new Promise<ArrayBuffer>(resolve => { answers.push(resolve); }));
    const page = await open(<Page initial={withRows([madeRow()])} preview={scene}/>);
    await screen.findByTestId('clip-view');
    fireEvent.click(within(screen.getByRole('region', { name: 'Clip player' })).getByRole('button', { name: 'Your animation' }));
    await waitFor(() => expect(answers).toHaveLength(1));
    fireEvent.click(within(card()).getByRole('switch', { name: 'Stay in place' }));
    page.unmount();
    await act(async () => { answers[0](packet('late', 'made')); });
    expect(answers).toHaveLength(1);
  });

  it('a card that is closed asks for nothing more, so it does not take the place of the next card’s report', async () => {
    const answers: ((value: MadeReport) => void)[] = [];
    native.madeClipReport.mockImplementation(() => new Promise<MadeReport>(resolve => { answers.push(resolve); }));
    await open(<Page initial={withRows([madeRow(), { ...madeRow(), target: target('run_n') }])}/>);
    await waitFor(() => expect(answers).toHaveLength(1));
    fireEvent.click(within(card()).getByRole('switch', { name: 'Stay in place' }));
    fireEvent.click(rowButton(/Run, forward/));
    await waitFor(() => expect(answers).toHaveLength(2));
    await act(async () => { answers[0](REPORT); });
    expect(native.madeClipReport.mock.calls.map(call => call[1])).toEqual([target('stand_idle'), target('run_n')]);
  });

  describe('What the app makes while the report of another choice is read', () => {
    const makes = () => within(card()).queryByRole('list', { name: 'What the app makes' });
    async function held(initial: Project) {
      await open(<Page initial={initial}/>);
      await within(card()).findByRole('list', { name: 'What the app makes' });
      const later: { resolve: (value: MadeReport) => void; reject: (error: unknown) => void }[] = [];
      native.madeClipReport.mockImplementation(() => new Promise<MadeReport>((resolve, reject) => { later.push({ resolve, reject }); }));
      return later;
    }
    it('shows its working line and none of the lines of the choice before; their room stays', async () => {
      const later = await held(withRows([madeRow()]));
      const list = makes()!, fold = list.closest('details')!;
      fold.open = true;
      expect(list).toHaveTextContent('5 bones follow your animation');
      const gap = 'its last frame is 12° and 0.4 in away from its first', travel = '72.0 in of travel was removed.';
      expect(card()).toHaveTextContent(gap);
      fireEvent.click(within(card()).getByRole('radio', { name: /Every matched bone/ }));
      expect(makes()).toBeNull();
      expect(within(card()).getByText('Reading what the app makes…')).toHaveAttribute('role', 'status');
      for (const line of [list, within(card()).getByText(new RegExp(gap)), within(card()).getByText(travel), within(card()).getByText(/animation plays 1\.5 times as fast/)]) {
        expect(line).toBeInTheDocument();
        expect(line).not.toBeVisible();
      }
      await waitFor(() => expect(later).toHaveLength(1));
      await act(async () => { later[0].resolve({ ...REPORT, follow: ['head'] }); });
      expect(makes()).toBe(list);
      expect(list).toBeVisible();
      expect(list).toHaveTextContent('1 bone follows your animation (head)');
      expect(fold.open).toBe(true);
      expect(card()).not.toHaveTextContent('Reading what the app makes…');
    });
    it('says so in Chinese', async () => {
      await held(withRows([madeRow()]));
      await act(() => setLanguage('zh-CN'));
      try {
        fireEvent.click(document.querySelector('.made-stay [role="switch"]')!);
        expect(document.querySelector('.made-makes')).not.toBeVisible();
        expect(screen.getByText('正在读取本应用制作的内容…')).toBeVisible();
      } finally { await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); }
    });
    it('keeps what is true of the animation itself: its length and the strip that is dragged', async () => {
      await held(withRows([madeRow({ part_start_seconds: 0 })]));
      const strip = within(card()).getByRole('slider', { name: 'Where the part starts' });
      for (const value of ['0.2', '0.5']) fireEvent.change(strip, { target: { value } });
      expect(strip).toBeInTheDocument();
      expect(card()).toHaveTextContent('Starts at 0.50 s of 2.83 s');
    });
    it('shows no lines of the choice before while the clip of the new one is being made', async () => {
      const later = await held(withRows([madeRow()]));
      native.makeClip.mockImplementation(() => new Promise(() => undefined));
      fireEvent.click(within(card()).getByRole('radio', { name: /Change from my rest pose/ }));
      await waitFor(() => expect(later).toHaveLength(1));
      await act(async () => { later[0].reject({ message: `${NOT_MADE}.` }); });
      expect(card()).toHaveTextContent('Making the clip with Blender…');
      expect(makes()).toBeNull();
      expect(card()).toHaveTextContent('Shown once the clip is made.');
    });
    it('keeps the lines of the clip made last while the same choice has to be made again, under the line that says so', async () => {
      const props = { project: base, entry: ENTRIES[0], row: madeRow(), disabled: false, write: vi.fn(), remove: vi.fn(), operate: vi.fn(), made: vi.fn(), useCompiled: vi.fn() };
      const view = render(<MakeClip {...props} revision={0}/>);
      const list = await screen.findByRole('list', { name: 'What the app makes' });
      list.closest('details')!.open = true;
      native.madeClipReport.mockRejectedValue({ message: `${NOT_MADE}.` });
      view.rerender(<MakeClip {...props} revision={1}/>);
      expect(await screen.findByText(MAKE_AGAIN)).toBeInTheDocument();
      expect(list).toBeVisible();
    });
  });
  it('says in one line when the clip must be made again, and Make it again makes it without clearing anything', async () => {
    native.madeClipReport.mockRejectedValueOnce({ message: `${NOT_MADE}.` });
    const initial = withRows([madeRow({ loop_blend_seconds: 0.3 })]);
    await open(<Page initial={initial}/>);
    expect(await within(card()).findByText(MAKE_AGAIN)).toBeInTheDocument();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    fireEvent.click(within(card()).getByRole('button', { name: 'Make it again' }));
    await waitFor(() => expect(native.makeClip).toHaveBeenCalledWith(expect.anything(), target('stand_idle'), initial.customization.animations![0]));
    expect(events).toEqual([`operate:${MAKE_FAILED}`]);
    expect(saved().customization.animations).toEqual(initial.customization.animations);
    // Made again: the report is asked again for the same row and the line goes.
    await waitFor(() => expect(within(card()).queryByText(MAKE_AGAIN)).not.toBeInTheDocument());
    expect(native.madeClipReport).toHaveBeenCalledTimes(2);
  });
  it('a missing animation file is called that on the card, with the file; put back, Make it again makes it', async () => {
    native.madeClipReport.mockRejectedValueOnce({ message: SOURCE_MISSING, details: FILE });
    const initial = withRows([madeRow()]);
    await open(<Page initial={initial}/>);
    expect(await within(card()).findByText(`Your animation file was not found: ${FILE}`)).toBeInTheDocument();
    expect(within(card()).queryByText(MAKE_AGAIN)).not.toBeInTheDocument();
    fireEvent.click(within(card()).getByRole('button', { name: 'Make it again' }));
    await waitFor(() => expect(native.makeClip).toHaveBeenCalledWith(expect.anything(), target('stand_idle'), initial.customization.animations![0]));
    await waitFor(() => expect(within(card()).queryByText(`Your animation file was not found: ${FILE}`)).not.toBeInTheDocument());
  });
  it('says on the row and the card that the animation file is gone, also while its report is known, and asks for the report again when it is back', async () => {
    let gone = true;
    native.filesGone.mockImplementation(async (paths: string[]) => paths.map(() => gone));
    await open(<Page initial={withRows([madeRow()])}/>);
    expect(await screen.findByRole('button', { name: /Stand idle.*File not found/ })).toBeInTheDocument();
    expect(native.filesGone).toHaveBeenCalledWith([FILE]);
    expect(card()).toHaveTextContent('Put it back, or click Change file… and choose it where it is now.');
    expect(within(card()).getByRole('button', { name: 'Change file…' })).toBeInTheDocument();
    expect(card().querySelector('.studio-badge.attention')).toHaveTextContent('File not found');
    const asked = native.madeClipReport.mock.calls.length;
    gone = false;
    fireEvent.focus(window);
    await waitFor(() => expect(card()).not.toHaveTextContent('Put it back'));
    await waitFor(() => expect(native.madeClipReport.mock.calls.length).toBeGreaterThan(asked));
    expect(screen.queryByText('File not found')).toBeNull();
  });
  it('notices an animation file changed since the clip was made when the window is back, and marks the row, the card and the bar until it is made again', async () => {
    let time = 1, made = 1;
    native.fileStamps.mockImplementation(async (paths: string[]) => paths.map(() => ({ len: 10, modified_ms: time })));
    native.madeClipReport.mockImplementation(async () => { if (time !== made) throw { message: `${NOT_MADE}: Wave (${FILE})` }; return REPORT; });
    native.makeClip.mockImplementation(async (_p: Project, t: string) => { made = time; return { target: t, made: {}, report: REPORT }; });
    const back = async () => { fireEvent.focus(window); await act(async () => { for (let i = 0; i < 8; i++) await Promise.resolve(); }); };
    const bar = () => document.querySelector('.studio-action-bar')!;
    await open(<Page initial={withRows([madeRow()])}/>);
    expect(await within(card()).findByText('Made from your animation.')).toBeInTheDocument();
    await screen.findByRole('list', { name: 'What the app makes', hidden: true });
    const asked = native.madeClipReport.mock.calls.length;
    await back(); await back();
    expect(native.madeClipReport).toHaveBeenCalledTimes(asked);
    expect(native.fileStamps.mock.calls.at(-1)).toEqual([[FILE], 'prop']);
    expect(bar()).toHaveClass('changed');
    time = 2;
    await back();
    expect(await within(card()).findByText(MAKE_AGAIN)).toBeInTheDocument();
    expect(native.madeClipReport).toHaveBeenCalledTimes(asked + 1);
    expect(within(card()).queryByText('Made from your animation.')).toBeNull();
    expect(rowButton(/^Stand idle/).querySelector('.clip-row-badge.not_made')).toHaveTextContent('Make again');
    expect(card().querySelector('.studio-badge.attention')).toHaveTextContent('Make again');
    expect(bar()).toHaveClass('attention');
    expect(bar()).toHaveTextContent(/“Stand idle.*” has to be made again\. Click Make it again in the clip’s card\./);
    // Known also while another clip is chosen, and never written.
    fireEvent.click(rowButton(/^Run, forward/));
    expect(rowButton(/^Stand idle/)).toHaveTextContent('Make again');
    fireEvent.click(rowButton(/^Stand idle/));
    fireEvent.click(await within(card()).findByRole('button', { name: 'Make it again' }));
    await waitFor(() => expect(rowButton(/^Stand idle/)).toHaveTextContent('Replaced'));
    expect(await within(card()).findByText('Made from your animation.')).toBeInTheDocument();
    expect(within(card()).queryByText(MAKE_AGAIN)).toBeNull();
    expect(bar()).toHaveClass('changed');
    expect(events).toEqual([`operate:${MAKE_FAILED}`]);
  });
  describe('what the app says of the saved clips before one is chosen', () => {
    const other = () => ({ enabled: true, source: 'C:/art/run.vnmclip_c', target: 'models/heroes/other.vnmclip_c', allow_shared: false });
    const says = (state: () => object, index = 0) => native.rowStates.mockImplementation(async () => ({ objects: [], clips: [{ index, target: 'told', source: FILE, ...state() }] }));
    const badge = () => rowButton(/^Stand idle/);
    const settle = () => act(async () => { for (let i = 0; i < 8; i++) await Promise.resolve(); });
    // Its card stays closed: another clip is chosen, so no report was asked for.
    const quiet = async (rows: ReturnType<typeof madeRow>[]) => {
      native.madeClipReport.mockImplementation(() => new Promise(() => undefined));
      await open(<Page initial={withRows(rows)}/>);
      fireEvent.click(rowButton(/^Run, forward/));
    };
    it('marks the row and the bar without the card’s report, and takes the mark away when the window is back', async () => {
      let state: object = { state: 'again' };
      says(() => state, 1);
      await quiet([other() as never, madeRow()]);
      await waitFor(() => expect(badge()).toHaveTextContent('Make again'));
      expect(document.querySelector('.studio-action-bar')).toHaveClass('attention');
      expect(native.rowStates).toHaveBeenCalledTimes(1);
      state = { state: 'fine' };
      fireEvent.focus(window);
      await waitFor(() => expect(badge()).toHaveTextContent('Replaced'));
      expect(native.rowStates).toHaveBeenCalledTimes(2);
      expect(events).toEqual([]);
    });
    it.each([['unread', { state: 'unread' }], ['missing by its own file', { state: 'missing', file: FILE }]])('marks nothing for a clip that is %s', async (_name, state) => {
      says(() => state);
      await quiet([madeRow()]);
      await settle();
      expect(native.rowStates).toHaveBeenCalledTimes(1);
      expect(badge()).toHaveTextContent('Replaced');
    });
    it('says in the row, the bar and the head of the card why a clip is refused where making it again would not help, in both languages', async () => {
      const reason = 'Prepare the model first: a clip is made from an animation of the prepared character';
      says(() => ({ state: 'refused', reason }));
      await quiet([madeRow()]);
      await waitFor(() => expect(badge()).toHaveTextContent('Needs attention'));
      expect(badge().querySelector('.clip-row-badge')).toHaveClass('refused');
      expect(badge()).toHaveAttribute('title', reason);
      expect(document.querySelector('.studio-action-text p')).toHaveTextContent(`”: ${reason}.`);
      expect(document.querySelector('.studio-action-bar')).toHaveClass('attention');
      fireEvent.click(badge());
      expect(card().querySelector('.studio-badge.attention')).toHaveTextContent('Needs attention');
      expect(card().querySelector('.studio-badge.attention')).toHaveAttribute('title', reason);
      await act(async () => { await setLanguage('zh-CN'); });
      try {
        expect(document.querySelector('.clip-row-badge.refused')).toHaveTextContent('需要处理');
        expect(document.querySelector('.clip-row-badge.refused')!.closest('button')!.title).toMatch(/^[^a-z]*[\u4e00-\u9fff][^a-z]*$/i);
      } finally { await act(async () => { await setLanguage('en'); }); localStorage.removeItem(MIRROR_KEY); }
    });
    it.each([['a way of playing', WAY_REFUSED], ['a height', HEIGHT_REFUSED]])('says in Chinese in the row, the bar and the card that %s does not suit the clip', async (_, reason) => {
      says(() => ({ state: 'refused', reason }));
      native.madeClipReport.mockRejectedValue({ message: reason });
      await open(<Page initial={withRows([madeRow()])}/>);
      await waitFor(() => expect(card().querySelector('p.made-line.attention')).toHaveTextContent(reason));
      expect(badge()).toHaveAttribute('title', reason);
      const row = badge(), panel = card();
      await act(async () => { await setLanguage('zh-CN'); });
      try {
        const shown = { row: row.title, bar: document.querySelector('.studio-action-text p')!.textContent!.replace('Stand idle', ''), badge: panel.querySelector<HTMLElement>('.studio-badge.attention')!.title, card: panel.querySelector('p.made-line.attention')!.textContent! };
        for (const [place, text] of Object.entries(shown)) expect(text, place).toMatch(/^[^a-z]*[\u4e00-\u9fff][^a-z]*$/i);
      } finally { await act(async () => { await setLanguage('en'); }); localStorage.removeItem(MIRROR_KEY); }
    });
    describe('for two clips made from one animation, one of which the game adds on top of others', () => {
      const other = () => ({ ...madeRow(), target: target('run_n') });
      const refused = () => rowButton(/^Run, forward/);
      const answers = (state = 'fine') => {
        native.rowStates.mockImplementation(async () => ({ objects: [], clips: [{ index: 0, target: 'told', source: FILE, state }, { index: 1, target: 'told', source: FILE, state: 'refused', reason: ADDITIVE }] }));
        native.madeClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: t === target('run_n') ? ADDITIVE : null, fit_error: null }));
        native.madeClipReport.mockImplementation(async (_p: Project, t: string) => { if (t === target('run_n')) throw { message: ADDITIVE }; if (state === 'again') throw { message: `${NOT_MADE}.` }; return REPORT; });
      };
      it('marks that one alone, when the page opens, after a click on either and when the window is back', async () => {
        answers();
        await open(<Page initial={withRows([madeRow(), other()])}/>);
        const both = async () => {
          await waitFor(() => expect(refused()).toHaveTextContent('Needs attention'));
          await settle();
          expect(refused()).toHaveTextContent('Needs attention');
          expect(refused()).toHaveAttribute('title', ADDITIVE);
          expect(badge()).toHaveTextContent('Replaced');
          expect(document.querySelector('.studio-action-text p')).toHaveTextContent(/^“Run, forward”: This clip cannot be made from an animation\./);
        };
        await both();
        fireEvent.click(refused());
        await both();
        fireEvent.click(badge());
        await both();
        fireEvent.focus(window);
        await both();
      });
      it('keeps its reason where the animation has to be made again for the other', async () => {
        answers('again');
        await open(<Page initial={withRows([madeRow(), other()])}/>);
        await waitFor(() => expect(badge()).toHaveTextContent('Make again'));
        await waitFor(() => expect(refused()).toHaveTextContent('Needs attention'));
      });
      it('is marked by its own card before all clips were asked about', async () => {
        answers();
        native.rowStates.mockImplementation(() => new Promise(() => undefined));
        await open(<Page initial={withRows([madeRow(), other()])}/>);
        fireEvent.click(refused());
        await waitFor(() => expect(refused()).toHaveTextContent('Needs attention'));
        expect(badge()).toHaveTextContent('Replaced');
      });
    });
    it('the card of a refused clip says the reason in words too', async () => {
      const reason = 'Prepare the model first: a clip is made from an animation of the prepared character';
      says(() => ({ state: 'refused', reason }));
      native.madeClipReport.mockRejectedValue({ message: reason });
      await open(<Page initial={withRows([madeRow()])}/>);
      await waitFor(() => expect(card().querySelector('p.made-line.attention')).toHaveTextContent(reason));
      expect(badge()).toHaveTextContent('Needs attention');
    });
    it('a report that says the clip has to be made again wins over an earlier refusal', async () => {
      says(() => ({ state: 'refused', reason: 'No.' }));
      let refuse = (_: unknown) => {};
      native.madeClipReport.mockImplementation(() => new Promise((_resolve, reject) => { refuse = reject; }));
      await open(<Page initial={withRows([madeRow()])}/>);
      await waitFor(() => expect(badge()).toHaveTextContent('Needs attention'));
      await act(async () => { refuse({ message: `${NOT_MADE}.` }); });
      expect(badge()).toHaveTextContent('Make again');
      expect(badge()).not.toHaveAttribute('title');
    });
    it('asks nothing in a project without a clip made from an animation', async () => {
      await open(<Page initial={withRows([other() as never])}/>);
      await settle();
      expect(native.rowStates).not.toHaveBeenCalled();
    });
    it('an answer asked for before Make it again ended does not mark the clip again', async () => {
      const answers: ((state: string) => void)[] = [];
      native.rowStates.mockImplementation(() => new Promise(resolve => answers.push(state => resolve({ objects: [], clips: [{ index: 0, target: 'told', source: FILE, state }] }))));
      let done = false, finish = () => {};
      native.madeClipReport.mockImplementation(async () => { if (!done) throw { message: `${NOT_MADE}.` }; return REPORT; });
      native.makeClip.mockImplementation((_p: Project, t: string) => new Promise(resolve => { finish = () => { done = true; resolve({ target: t, made: {}, report: REPORT }); }; }));
      await open(<Page initial={withRows([madeRow()])}/>);
      fireEvent.click(await within(card()).findByRole('button', { name: 'Make it again' }));
      fireEvent.focus(window);
      await act(async () => { finish(); });
      await waitFor(() => expect(badge()).toHaveTextContent('Replaced'));
      await act(async () => { answers.at(-1)!('again'); });
      expect(badge()).toHaveTextContent('Replaced');
    });
  });
  it('asks for the report again when a file beside the animation file is back as it was', async () => {
    let there = false;
    native.fileStamps.mockImplementation(async (paths: string[]) => paths.map(() => (there ? { len: 10, modified_ms: 1 } : null)));
    native.madeClipReport.mockImplementation(async () => { if (!there) throw { message: `${NOT_MADE}.` }; return REPORT; });
    await open(<Page initial={withRows([madeRow()])}/>);
    expect(await within(card()).findByText(MAKE_AGAIN)).toBeInTheDocument();
    there = true;
    fireEvent.focus(window);
    expect(await within(card()).findByText('Made from your animation.')).toBeInTheDocument();
  });
  it('asks the engine when the window is back where the size and time of the file cannot be told', async () => {
    native.fileStamps.mockRejectedValue(new Error('busy'));
    await open(<Page initial={withRows([madeRow()])}/>);
    await waitFor(() => expect(native.madeClipReport).toHaveBeenCalledTimes(1));
    native.madeClipReport.mockRejectedValue({ message: `${NOT_MADE}.` });
    fireEvent.focus(window);
    expect(await within(card()).findByText(MAKE_AGAIN)).toBeInTheDocument();
  });
  it('gives the same word in the player while the animation file is gone, and plays the made clip by itself when it is back', async () => {
    let gone = true;
    native.filesGone.mockImplementation(async (paths: string[]) => paths.map(() => gone));
    native.madeClipPreview.mockImplementation(async () => { if (gone) throw { message: SOURCE_MISSING }; return packet('stand_idle', 'made'); });
    await open(<Page initial={withRows([madeRow()])} preview={scene}/>);
    const player = screen.getByRole('region', { name: 'Clip player' });
    await screen.findByTestId('clip-view');
    fireEvent.click(within(player).getByRole('button', { name: 'Your animation' }));
    const line = await within(player).findByText('Your animation is not shown: its file was not found.');
    expect(line).toHaveClass('attention');
    expect(player.querySelector('.clip-overlay')).toBeNull();
    expect(native.madeClipPreview).not.toHaveBeenCalled();
    gone = false;
    fireEvent.focus(window);
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('stand_idle:made'));
    expect(player).not.toHaveTextContent('is not shown');
  });
  it('a compiled file chosen for a made clip takes its place', async () => {
    native.validateAssetPath.mockImplementation(async (path: string) => path);
    await open(<Page initial={withRows([madeRow()])}/>);
    fireEvent.click(routeButton('A compiled clip file'));
    expect(card()).toHaveTextContent('This clip is made from your animation now.');
    const drop = card().querySelector('[data-native-drop="animation"]')!;
    await act(async () => { drop.dispatchEvent(new CustomEvent('dmb-file-drop', { detail: ['C:\\clips\\stand.vnmclip_c'] })); });
    await waitFor(() => expect(saved().customization.animations).toEqual([{ enabled: true, source: 'C:\\clips\\stand.vnmclip_c', target: target('stand_idle'), allow_shared: false }]));
  });
  it('treats a made row like any replaced clip: include, switch all off and remove', async () => {
    await open(<Page initial={withRows([madeRow()])}/>);
    expect(screen.getByText('1 clip replaced')).toBeInTheDocument();
    fireEvent.click(within(card()).getByLabelText('Include in build'));
    expect(saved().customization.animations?.[0]).toEqual({ ...madeRow(), enabled: false });
    fireEvent.click(within(card()).getByLabelText('Include in build'));
    fireEvent.click(screen.getByRole('button', { name: 'Switch all replacements off' }));
    expect(saved().customization.animations).toEqual([{ ...madeRow(), enabled: false }]);
    fireEvent.click(within(card()).getByRole('button', { name: 'Remove' }));
    expect(saved().customization.animations).toEqual([]);
  });
  it('plays the made clip as Your animation, keeping the one 3D view across the switch, an option and another clip', async () => {
    await open(<Page initial={withRows([madeRow()])} preview={scene}/>);
    const player = screen.getByRole('region', { name: 'Clip player' });
    expect(await screen.findByTestId('clip-view')).toHaveTextContent('stand_idle:game');
    fireEvent.click(within(player).getByRole('button', { name: 'Your animation' }));
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('stand_idle:made'));
    expect(native.madeClipPreview).toHaveBeenCalledWith(expect.anything(), target('stand_idle'), madeRow());
    expect(native.clipPreview).not.toHaveBeenCalledWith(expect.anything(), expect.anything(), 'yours', expect.anything());
    expect(player).toHaveTextContent('Your animation played on your prepared character: the clip the build writes.');
    // An option: the packet is asked again for the new row; the view stays.
    fireEvent.click(within(card()).getByRole('switch', { name: 'Stay in place' }));
    await waitFor(() => expect(native.madeClipPreview).toHaveBeenLastCalledWith(expect.anything(), target('stand_idle'), expect.objectContaining({ made: expect.objectContaining({ in_place: false }) })));
    fireEvent.click(routeButton('A compiled clip file'));
    fireEvent.click(routeButton('Make it from my animation'));
    fireEvent.click(rowButton(/Run, forward/));
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('run_n:game'));
    expect(screen.getByRole('region', { name: 'Clip player' })).toBe(player);
    expect(probe.mounts).toBe(1);
    expect(probe.unmounts).toBe(0);
  });
  it('works without the app’s runner, and names nothing outside its own clip', async () => {
    await open(<Page initial={withRows([])} operate={false}/>);
    fireEvent.click(rowButton(/Stand idle/));
    fireEvent.click(routeButton('Make it from my animation'));
    fireEvent.click(await within(card()).findByRole('button', { name: 'Use my model’s own file' }));
    const select = await within(card()).findByRole('combobox', { name: 'Animation' });
    fireEvent.change(select, { target: { value: 'Walk' } });
    await waitFor(() => expect(native.makeClip).toHaveBeenCalledTimes(1));
    expect(saved().customization.animations?.[0].made).toEqual({ action: 'Walk', mode: 'as_it_looks', bones: 'all' });
  });
});

describe('Make it from my animation: a file that holds no animation', () => {
  it('is refused with the back end\'s own sentence', () => {
    expect(ONLY_ANIMATION_LINE).toBe(`${ONLY_ANIMATION_FILES}.`);
  });
});

it.each(FAILURES)('the check of the clip that failed offers Settings beside Try again where the help %s', async (_, page, there) => {
  native.madeClipCheck.mockRejectedValue(archiveUnread(page));
  const go = vi.fn();
  await open(<SettingsDoor value={go}><Page initial={withRows([madeRow()])}/></SettingsDoor>);
  const line = await screen.findByText(`Whether this clip can be made from an animation could not be checked here: ${ARCHIVE}`), button = expectBeside(line.closest<HTMLElement>('.made-panel')!, there);
  if (button) { fireEvent.click(button); expect(go).toHaveBeenCalledTimes(1); }
});
