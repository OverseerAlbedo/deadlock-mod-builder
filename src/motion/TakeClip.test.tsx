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
import { replacementStatus } from '../extras/models';
import { includedExtras } from '../build/includedExtras';
import { projectReadiness } from '../build/readiness';
import { changesSince } from '../build/changes';
import { MotionPage } from './MotionPage';
import { MIRROR_KEY, setLanguage } from '../i18n';
import { EFFECTS_UNREAD } from '../extras/effectTypes';
import { gameFileHeld, HELD_CHINESE, HELD_DETAILS } from '../extras/gameFileHeld';
import { forgetClipPackets } from './ClipPlayer';
import { forgetMadeState } from './MakeClip';
import { NO_SHARED_WAY, SAME_MOVE_LINE, TAKEN_INTRO, forgetTakenState } from './TakeClip';
import { withTaken } from './takenRows';
import type { MadeReport } from './makeTypes';
import { askHeroAnswersAgain } from '../selectscreen/heroAnswers';
import { TAKEN_BODY_NOT_CARRIED, TAKEN_CAMERA_UNREAD, TAKEN_OWN_BODY_NOT_CARRIED, TAKEN_PART_TOO_LONG, TAKEN_SOURCE_ADDITIVE, TAKEN_SOURCE_UNREADABLE, TAKEN_SUPERSEDED, TAKEN_TARGET_ADDITIVE, TAKEN_TURN_OFF, type SourceHero, type TakenReport, type TakenSources } from './takenTypes';
import reference from '../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json';

const native = vi.hoisted(() => ({
  motionCatalog: vi.fn(), clipFit: vi.fn(), clipPreview: vi.fn(), validateAssetPath: vi.fn(),
  madeClipCheck: vi.fn(), madeClipActions: vi.fn(), makeClip: vi.fn(), madeClipReport: vi.fn(), madeClipPreview: vi.fn(),
  takenClipCheck: vi.fn(), takenClipHeroes: vi.fn(), takenClipSources: vi.fn(), takenClipReport: vi.fn(), takenClipPreview: vi.fn(),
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
const OTHER = 'models/heroes_wip/other/other.vmdl';
const BLOCKY = 'models/heroes_wip/blocky/blocky.vmdl';
const target = (label: string) => `models/heroes_wip/sample/clips/${label}.vnmclip_c`;
const theirs = (label: string) => `models/heroes_wip/other/clips/${label}.vnmclip_c`;
const clip = (label: string, extra: Partial<AnimationEntry> = {}): AnimationEntry => ({
  path: target(label), target: target(label), label, supported: true,
  skeleton: 'models/heroes_wip/sample/sample.vnmskel', frames: 32, duration: 1.0333, tracks: 72, events: 2, additive: false,
  name: label.replace(/_/g, ' ').replace(/^./, c => c.toUpperCase()), group: 'movement', graph_named: true, ...extra,
});
const ENTRIES = [clip('dash_ground'), clip('dash_air_forward', { frames: 30, duration: 0.9667 }), clip('stand_idle'), clip('lean_forward', { additive: true, frames: 2, duration: 0.0333 })];
const base = { ...reference.cases[1].expected, original_model: HERO, hero_name: 'Sample', dmx: 'C:\\work\\prepared.dmx', preparation_source: 'C:\\models\\my_character.blend', animation_policy: 'preserve', ag2_mode: 'auto' } as unknown as Project;
const withRows = (rows: ResourceReplacement[]) => ({ ...base, customization: { ...base.customization, enabled: true, animations: rows } }) as Project;

const HEROES: SourceHero[] = [
  { hero: BLOCKY, name: 'Blocky', usable: false, reason: `${TAKEN_BODY_NOT_CARRIED} (its body bones are named differently).` },
  { hero: OTHER, name: 'Other', usable: true },
];
const SOURCES: TakenSources = {
  target: target('dash_ground'), hero: OTHER,
  clips: [
    { clip: theirs('dash_ground'), label: 'dash_ground', name: 'Dash ground', group: 'movement', seconds: 1.5333, frames: 47, rank: 0, usable: true },
    { clip: theirs('dash_air_forward'), label: 'dash_air_forward', name: 'Dash air forward', group: 'movement', seconds: 1.6667, frames: 51, rank: 1, usable: true },
    { clip: theirs('stand_idle'), label: 'stand_idle', name: 'Stand idle', group: 'movement', seconds: 2, frames: 61, rank: 2, usable: true },
    { clip: theirs('loco_lean_forward'), label: 'loco_lean_forward', name: 'Lean forward', group: 'movement', seconds: 1, frames: 29, rank: 3, usable: false, reason: TAKEN_SOURCE_ADDITIVE },
  ],
  set: { name: 'dash', members: [
    { label: 'dash_ground', target: target('dash_ground'), clip: theirs('dash_ground'), usable: true },
    { label: 'dash_air_forward', target: target('dash_air_forward'), clip: theirs('dash_air_forward'), usable: true },
    { label: 'dash_air_back', clip: theirs('dash_air_back'), usable: false },
  ] },
};
const MADE: MadeReport = {
  action: 'Dash ground', mode: 'as_it_looks', switches: null, clip_frames: 32, clip_seconds: 1.0333, action_seconds: 1.5333, plays_from: 0, plays_to: 1.5333, stretch: 1.484,
  follow: [], carried: ['arm_L_IKTARGET'], between: [], kept_count: 40, kept_kinds: { fingers: 30, cloth: 6, other: 4 }, kept_examples: {}, not_in_clip: [],
  still_made_moving: [], still_new_fixed_value: [], still_held: [], still_kept_game_value: [], ranges_refitted: [], ranges_clamped: [], words_per_frame: [70, 74],
  loop_gap_degrees: 0, loop_gap_inches: 0, loop_blend_seconds: null, drift_removed_inches: null, feet_lowest_inches: null, feet_highest_inches: null,
};
const REPORT: TakenReport = { made: MADE, source_name: 'Other', driven: ['pelvis', 'spine_0', 'neck_0', 'head', 'leg_upper_L'], own: [], not_matched: [], speed_percent: 48.4, size: 1 };
const takenRow = (taken: Record<string, unknown> = {}, label = 'dash_ground'): ResourceReplacement =>
  ({ enabled: true, target: target(label), allow_shared: false, taken: { hero: OTHER, clip: theirs(label), timing: 'stretched', arms: 'source', ...taken } as never });
function packet(name: string, which = 'game', frames = 4) {
  const header = new TextEncoder().encode(JSON.stringify({ bones: [{ name: 'root', parent: -1, position: [0, 0, 0] }], clips: [{ name, sources: [name], fps: 30, frames, segments: [frames], offset: 0, duration: (frames - 1) / 30, clip_frames: frames, additive: false, blend_may_differ: false, cut: false, which, marks: [] }] }));
  const start = Math.ceil((4 + header.length) / 4) * 4, out = new ArrayBuffer(start + frames * 48);
  new DataView(out).setUint32(0, header.length, true); new Uint8Array(out, 4, header.length).set(header);
  return out;
}
const scene = { metadata: { bounds: { min: [0, 0, 0], max: [1, 1, 2] }, meshes: [], bones: [] } } as unknown as PreviewScene;

/** The page with a history like the app's, and an Undo button that goes one step back. */
const events: string[] = [];
let history = new ProjectHistory();
function Page({ initial, preview = null }: { initial: Project; preview?: PreviewScene | null }) {
  const [project, setProject] = useState(initial);
  const ref = useRef(project);
  const controls: HistoryControls = { canUndo: false, canRedo: false, undo: () => undefined, redo: () => undefined, gesture: on => { events.push(`gesture:${on}`); history.gesture(on); }, fence: () => history.fence() };
  const update = (next: Project) => { events.push('write'); history.record(ref.current, next); ref.current = next; setProject(next); };
  const undo = () => { const step = history.nextUndo(); if (!step) return; history.undone(); ref.current = step.before; setProject(step.before); };
  const run = async <T,>(label: string, operation: () => Promise<T>) => { events.push(`operate:${label}`); return operation(); };
  return <HistoryContext.Provider value={controls}>
    <MotionPage project={project} update={update} disabled={false} fail={vi.fn()} preview={preview} load={vi.fn()} next={vi.fn()} operate={run}/>
    <button type="button" onClick={undo}>Test undo</button>
    <output data-testid="saved">{JSON.stringify(project)}</output>
  </HistoryContext.Provider>;
}
const saved = () => JSON.parse(screen.getByTestId('saved').textContent!) as Project;
const list = () => screen.getByRole('region', { name: 'Animations' });
const rowButton = (name: RegExp) => within(list()).getByRole('button', { name });
const card = (name = 'Dash ground') => screen.getByRole('region', { name: `Clip ${name}` });
const routeButton = (name: string) => within(card()).getByRole('button', { name });
const picker = (name: 'Hero' | 'Animation') => within(card()).getByRole('button', { name });
async function open(ui: ReactElement) {
  const view = render(ui);
  await waitFor(() => expect(list().querySelector('.clip-row')).not.toBeNull());
  return view;
}
/** Third way, Other chosen as the hero (nothing written). */
async function pickOther() {
  fireEvent.click(routeButton('A game animation'));
  fireEvent.click(await within(card()).findByRole('button', { name: 'Hero' }));
  fireEvent.click(await within(card()).findByRole('option', { name: 'Other' }));
  await waitFor(() => expect(picker('Animation')).not.toBeDisabled());
}
async function chooseAnimation(name: string) {
  fireEvent.click(picker('Animation'));
  fireEvent.click(within(card()).getByRole('option', { name }));
}

/** Opens a fold as a click does; the page hears of it by the fold's own event. */
async function openFold(fold: HTMLDetailsElement) {
  await act(async () => { fold.open = true; await new Promise(resolve => setTimeout(resolve, 0)); });
}

beforeEach(() => {
  vi.clearAllMocks(); forgetClipPackets(); forgetMadeState(); forgetTakenState(); probe.mounts = 0; probe.unmounts = 0; events.length = 0; history = new ProjectHistory();
  native.motionCatalog.mockImplementation(async () => ({ hero_path: HERO, animations: ENTRIES }));
  native.clipFit.mockResolvedValue({ kind: 'compiled', fits: true, checks: [] });
  native.clipPreview.mockImplementation(async (_p: Project, path: string) => packet(path.split('/').pop()!.replace('.vnmclip_c', '')));
  native.madeClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null, fit_error: null }));
  native.takenClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null }));
  native.takenClipHeroes.mockResolvedValue(HEROES);
  native.takenClipSources.mockResolvedValue(SOURCES);
  native.takenClipReport.mockResolvedValue(REPORT);
  native.takenClipPreview.mockImplementation(async () => packet('dash_ground', 'taken'));
});

describe('A game animation in Explanations Short', () => {
  it('folds its introduction into the first step’s “?”, and ends the state’s line with it while the check runs', async () => {
    localStorage.setItem('dmb.explanations', 'short');
    const answer = await native.takenClipCheck();
    let ready = (_: unknown) => {};
    native.takenClipCheck.mockReturnValue(new Promise(resolve => { ready = resolve; }));
    await open(<Page initial={withRows([])}/>);
    fireEvent.click(rowButton(/Dash ground/));
    fireEvent.click(routeButton('A game animation'));
    const waiting = within(card()).getAllByRole('button', { name: 'A game animation' }).find(button => button.textContent === '?')!;
    expect(waiting.closest('.made-state-line')).toHaveTextContent('Checking whether this clip can be replaced with a game animation…');
    await act(async () => { ready(answer); });
    const mark = (await within(card()).findAllByRole('button', { name: 'Animation' })).find(button => button.textContent === '?')!;
    expect(mark.closest('.made-step-line')).toHaveTextContent('Animation');
    fireEvent.focus(mark);
    expect(screen.getByRole('note')).toHaveTextContent(TAKEN_INTRO('Sample'));
  });
});

describe('A game animation from another hero', () => {
  it('asks nothing on page open; opening the third way, the drop-downs and picking a hero write nothing', async () => {
    await open(<Page initial={withRows([])}/>);
    fireEvent.click(rowButton(/Dash ground/));
    expect(routeButton('A compiled clip file')).toHaveAttribute('aria-pressed', 'true');
    for (const call of [native.takenClipCheck, native.takenClipHeroes, native.takenClipSources, native.takenClipReport, native.takenClipPreview]) expect(call).not.toHaveBeenCalled();
    const before = screen.getByTestId('saved').textContent;
    fireEvent.click(routeButton('A game animation'));
    expect(routeButton('A game animation')).toHaveAttribute('aria-pressed', 'true');
    expect(card()).toHaveTextContent(TAKEN_INTRO('Sample'));
    fireEvent.click(await within(card()).findByRole('button', { name: 'Hero' }));
    // Both lists are asked for after the way opens; wait for the asks rather than assume a timing.
    await waitFor(() => expect(native.takenClipCheck).toHaveBeenCalledWith(expect.anything(), target('dash_ground')));
    await waitFor(() => expect(native.takenClipHeroes).toHaveBeenCalledTimes(1));
    expect(native.takenClipSources).not.toHaveBeenCalled();
    fireEvent.click(await within(card()).findByRole('option', { name: 'Other' }));
    await waitFor(() => expect(native.takenClipSources).toHaveBeenCalledWith(expect.anything(), target('dash_ground'), OTHER));
    await waitFor(() => expect(picker('Animation')).not.toBeDisabled());
    fireEvent.click(picker('Animation'));
    const choices = within(card()).getByRole('listbox', { name: 'Other’s animations' });
    expect(within(choices).getAllByRole('group').map(g => g.getAttribute('aria-label'))).toEqual(['Same move', 'Similar · the same kind of move', 'The same group', 'Cannot be used']);
    expect(within(choices).getByRole('option', { name: 'Dash ground' })).toHaveTextContent('same move');
    expect(within(choices).getByRole('option', { name: 'Dash ground' })).toHaveTextContent('dash_ground · 1.53 s · 47 frames');
    // A search narrows the list.
    fireEvent.change(within(card()).getByRole('searchbox'), { target: { value: 'air' } });
    expect(within(choices).getAllByRole('option').map(o => o.getAttribute('aria-label'))).toEqual(['Dash air forward']);
    fireEvent.keyDown(within(card()).getByRole('searchbox'), { key: 'Escape' });
    expect(within(card()).queryByRole('listbox')).not.toBeInTheDocument();
    expect(screen.getByTestId('saved').textContent).toBe(before);
    expect(events).toEqual([]);
    expect(native.takenClipReport).not.toHaveBeenCalled();
    expect(native.madeClipActions).not.toHaveBeenCalled();
    expect(native.makeClip).not.toHaveBeenCalled();
  });

  it('choosing the animation writes the row in one step, and each later choice is one step', async () => {
    await open(<Page initial={withRows([])}/>);
    fireEvent.click(rowButton(/Dash ground/));
    await pickOther();
    await chooseAnimation('Dash ground');
    expect(events).toEqual(['write']);
    expect(saved().customization.animations).toEqual([takenRow()]);
    expect(history.nextUndo()?.before.customization.animations).toEqual([]);
    expect(card()).toHaveTextContent(SAME_MOVE_LINE('Sample'));
    expect(picker('Animation')).toHaveTextContent('Dash ground · 1.53 s');
    expect(picker('Animation')).not.toHaveTextContent('frames');
    expect(picker('Animation')).not.toHaveTextContent('same move');
    const gets = await within(card()).findByRole('list', { name: 'What you get' });
    expect(native.takenClipReport).toHaveBeenCalledWith(expect.anything(), target('dash_ground'), takenRow());
    // Short chips, each with its whole sentence as the tooltip.
    const chip = (text: string) => within(gets).getAllByRole('listitem').find(item => item.classList.contains('taken-chip') && item.textContent?.includes(text));
    expect(chip('Body from Other')).toHaveAttribute('title', 'The body’s motion comes from Other: 5 bones (pelvis, spine 0, neck 0, head, …)');
    expect(chip('Travel stays Sample’s')).toHaveAttribute('title', 'How far and how fast the move goes stays Sample’s');
    expect(chip('Timing, sounds and effects stay Sample’s')).toHaveAttribute('title', 'Its timing, sounds and effects stay Sample’s (1.03 s, events at the same times)');
    expect(gets).toHaveTextContent('Played 1.5 times faster to fit: Other’s 1.53 s in Sample’s 1.03 s');
    // The bone counts behind one folded line, the whole sentences inside it.
    const bones = gets.querySelector('details')!;
    expect(bones.querySelector('summary')).toHaveTextContent('Bones 5 take the motion, 40 keep Sample’s own');
    expect(bones).toHaveTextContent('The body’s motion comes from Other: 5 bones (pelvis, spine 0, neck 0, head, …)');
    expect(bones).toHaveTextContent('40 bones keep Sample’s own motion (fingers, cloth, other)');
    // The chosen way says in one line how the animation fills the game's length.
    const fit = within(card()).getByRole('button', { name: 'Fit it to this animation’s length' });
    expect(fit).toHaveAttribute('aria-pressed', 'true');
    expect(fit).toHaveTextContent('All 1.53 s in Sample’s 1.03 s: 1.5 times faster.');
    // A screen reader hears the sentence too: it is the chosen way's description, the name stays the title.
    expect(fit).toHaveAccessibleDescription('All 1.53 s in Sample’s 1.03 s: 1.5 times faster.');
    expect(card()).toHaveTextContent('Other’s arms and hands pose as if holding their own weapon; keep Sample’s own for their grip.');
    expect(rowButton(/Dash ground/)).toHaveTextContent('Replaced');
    fireEvent.click(within(card()).getByRole('button', { name: 'Keep Sample’s own' }));
    expect(saved().customization.animations?.[0].taken).toEqual({ hero: OTHER, clip: theirs('dash_ground'), timing: 'stretched', arms: 'own' });
    fireEvent.click(within(card()).getByRole('button', { name: 'Play a part at its own speed' }));
    expect(saved().customization.animations?.[0].taken).toEqual({ hero: OTHER, clip: theirs('dash_ground'), timing: 'own_speed', arms: 'own' });
    const part = within(card()).getByRole('button', { name: 'Play a part at its own speed' });
    expect(part).toHaveAttribute('aria-pressed', 'true');
    expect(within(card()).getByRole('button', { name: 'Fit it to this animation’s length' })).toHaveAttribute('aria-pressed', 'false');
    await waitFor(() => expect(part).toHaveTextContent('0.00 s to 1.53 s of its 1.53 s, at its own speed.'));
    expect(part).toHaveAccessibleDescription('0.00 s to 1.53 s of its 1.53 s, at its own speed.');
    expect(within(card()).getByRole('button', { name: 'Fit it to this animation’s length' })).toHaveAccessibleDescription('');
    // The start of the part sits in the chosen way's box.
    const start = within(part.closest('.taken-way') as HTMLElement).getByRole('spinbutton', { name: 'Where the part starts (seconds)' });
    fireEvent.change(start, { target: { value: '0.3' } });
    expect(events).toEqual(['write', 'write', 'write']);
    fireEvent.blur(start);
    expect(saved().customization.animations?.[0].taken).toEqual({ hero: OTHER, clip: theirs('dash_ground'), timing: 'own_speed', start_seconds: 0.3, arms: 'own' });
    expect(events).toEqual(['write', 'write', 'write', 'write']);
    // The same choice again writes nothing.
    fireEvent.click(within(card()).getByRole('button', { name: 'Keep Sample’s own' }));
    expect(events).toHaveLength(4);
    // A start past the end of the other clip is held at the latest the report allows (1.53 − 1.03).
    const field = within(card()).getByRole('spinbutton', { name: 'Where the part starts (seconds)' });
    fireEvent.change(field, { target: { value: '9' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    expect(saved().customization.animations?.[0].taken?.start_seconds).toBe(0.5);
    // Back to the whole clip: the start goes.
    fireEvent.click(within(card()).getByRole('button', { name: 'Fit it to this animation’s length' }));
    expect(saved().customization.animations?.[0].taken).toEqual({ hero: OTHER, clip: theirs('dash_ground'), timing: 'stretched', arms: 'own' });
    expect(native.madeClipCheck).not.toHaveBeenCalled();
    expect(events.filter(e => e.startsWith('operate'))).toEqual([]);
  });

  it('greys out heroes and clips that cannot be used, with the engine’s reason, and they cannot be chosen', async () => {
    await open(<Page initial={withRows([])}/>);
    fireEvent.click(rowButton(/Dash ground/));
    fireEvent.click(routeButton('A game animation'));
    fireEvent.click(await within(card()).findByRole('button', { name: 'Hero' }));
    const blocky = await within(card()).findByRole('option', { name: 'Blocky' });
    expect(blocky).toHaveAttribute('aria-disabled', 'true');
    expect(blocky).toHaveTextContent(`${TAKEN_BODY_NOT_CARRIED} (its body bones are named differently).`);
    fireEvent.click(blocky);
    fireEvent.keyDown(blocky, { key: 'Enter' });
    expect(native.takenClipSources).not.toHaveBeenCalled();
    expect(picker('Hero')).toHaveTextContent('Choose a hero…');
    fireEvent.click(within(card()).getByRole('option', { name: 'Other' }));
    await waitFor(() => expect(picker('Animation')).not.toBeDisabled());
    fireEvent.click(picker('Animation'));
    const lean = within(card()).getByRole('option', { name: 'Lean forward' });
    expect(lean).toHaveAttribute('aria-disabled', 'true');
    expect(lean).toHaveTextContent(TAKEN_SOURCE_ADDITIVE);
    fireEvent.click(lean);
    expect(events).toEqual([]);
    expect(saved().customization.animations).toEqual([]);
  });

  it('says why a clip cannot be taken at all and asks for no list', async () => {
    native.takenClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: TAKEN_TARGET_ADDITIVE }));
    await open(<Page initial={withRows([])}/>);
    fireEvent.click(rowButton(/Lean forward/));
    fireEvent.click(within(card('Lean forward')).getByRole('button', { name: 'A game animation' }));
    const note = await within(card('Lean forward')).findByRole('note');
    expect(note).toHaveTextContent(TAKEN_TARGET_ADDITIVE);
    expect(note.querySelector('strong')).toHaveTextContent('This clip cannot be taken from another hero.');
    expect(native.takenClipHeroes).not.toHaveBeenCalled();
    fireEvent.click(within(card('Lean forward')).getByRole('button', { name: 'Use a compiled clip file instead' }));
    expect(within(card('Lean forward')).getByRole('button', { name: 'A compiled clip file' })).toHaveAttribute('aria-pressed', 'true');
    expect(events).toEqual([]);
  });

  it('Take all writes every row of the set in ONE step, and one undo removes them all', async () => {
    const kept = { enabled: true, source: 'C:\\clips\\stand.vnmclip_c', target: target('stand_idle'), allow_shared: false };
    await open(<Page initial={withRows([kept])}/>);
    fireEvent.click(rowButton(/Dash ground/));
    await pickOther();
    const set = within(card()).getByText(/Dash is 3 animations/).closest('.taken-set') as HTMLElement;
    expect(set).toHaveTextContent('Dash is 3 animations (Dash ground, Dash air forward, dash_air_back). 2 of them can be taken from Other.');
    fireEvent.click(within(set).getByRole('button', { name: 'Take all 2 from Other' }));
    expect(events).toEqual(['write']);
    expect(saved().customization.animations).toEqual([kept, takenRow(), takenRow({}, 'dash_air_forward')]);
    // The card now shows this clip's saved row with its options and report, not a pending hero.
    expect(await within(card()).findByRole('list', { name: 'What you get' })).toBeInTheDocument();
    expect(within(card()).getByRole('button', { name: 'Keep Sample’s own' })).toBeInTheDocument();
    expect(card()).not.toHaveTextContent('stays in use until you choose an animation of');
    // Taking them all again would change nothing, so it is not offered.
    const after = within(card()).getByText(/Dash is 3 animations/).closest('.taken-set') as HTMLElement;
    expect(within(after).queryByRole('button', { name: /^Take all/ })).toBeNull();
    expect(after).toHaveTextContent('All 2 are taken from Other.');
    fireEvent.click(screen.getByRole('button', { name: 'Test undo' }));
    expect(saved().customization.animations).toEqual([kept]);
  });

  describe('lists read while the game’s files could not be read', () => {
    /** Another clip and back: the card of the first clip opens anew. */
    const leaveAndReturn = async () => { fireEvent.click(rowButton(/Stand idle/)); await waitFor(() => expect(card('Stand idle')).toBeInTheDocument()); fireEvent.click(rowButton(/Dash ground/)); };
    const lines = () => within(card()).getByText(/Dash is 3 animations/).closest('.taken-set') as HTMLElement;

    it('Take all takes the whole set also while other files of the game cannot be read', async () => {
      // An answer always holds every clip and the whole set; `unread` counts failed reads for what else a list tells.
      native.takenClipSources.mockResolvedValue({ ...SOURCES, unread: 3 });
      await open(<Page initial={withRows([])}/>);
      fireEvent.click(rowButton(/Dash ground/));
      await pickOther();
      fireEvent.click(await within(card()).findByRole('button', { name: 'Take all 2 from Other' }));
      expect(within(card()).queryByRole('button', { name: 'Try again' })).toBeNull();
      expect(saved().customization.animations).toEqual([takenRow(), takenRow({}, 'dash_air_forward')]);
      expect(lines()).toHaveTextContent('All 2 are taken from Other.');
    });

    describe('the turn towards the camera', () => {
      const answer = (extra: Record<string, unknown>) => native.takenClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null, places: ['hover'], ways: ['once', 'hold'], ...extra }));
      const turn = () => within(card()).queryByRole('group', { name: 'Turn' });
      const held = (extra = {}) => withRows([takenRow({ way: 'hold', hold_seconds: 0.5, ...extra })]);

      it('says for a hero placed leaning that a pose left as it is made leans too, until the turn is chosen', async () => {
        answer({ turn: true, leans: true });
        await open(<Page initial={held()}/>);
        await waitFor(() => expect(turn()).not.toBeNull());
        const line = /stands leaning on the hero selection screen, and this pose leans as well\. Choose "Towards the camera" to stand it upright\./;
        expect(card()).toHaveTextContent(line);
        fireEvent.click(within(turn()!).getByRole('button', { name: 'Towards the camera' }));
        expect(card()).not.toHaveTextContent(line);
      });

      it('says nothing of it for a hero who stands upright there', async () => {
        answer({ turn: true });
        await open(<Page initial={held()}/>);
        await waitFor(() => expect(turn()).not.toBeNull());
        expect(card()).not.toHaveTextContent(/stands leaning/);
      });

      it('is not offered while the camera could not be read, which the card says, and Try again asks for it', async () => {
        answer({ unread: 1 });
        await open(<Page initial={held()}/>);
        expect(await within(card()).findByText(TAKEN_CAMERA_UNREAD)).toBeInTheDocument();
        expect(turn()).toBeNull();
        const shown = card();
        await act(() => setLanguage('zh-CN'));
        try { expect(shown).toHaveTextContent('无法读取英雄选择界面的镜头'); expect(shown).not.toHaveTextContent('The camera'); }
        finally { await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); }
        native.takenClipCheck.mockClear();
        answer({ turn: true, unread: 0 });
        fireEvent.click(within(card()).getByRole('button', { name: 'Try again' }));
        await waitFor(() => expect(turn()).not.toBeNull());
        expect(native.takenClipCheck).toHaveBeenCalledTimes(1);
        expect(within(card()).queryByText(TAKEN_CAMERA_UNREAD)).toBeNull();
        expect(events).toEqual([]);
      });

      it('is not offered while the hero’s selection map is gone, which the card says like a map that is held', async () => {
        // The whole answer of a check whose named map is not there: the clip can be replaced, `turn` is left out.
        native.takenClipCheck.mockResolvedValue({ target: 'dash', refusal: null, places: ['hover'], ways: ['once', 'hold'], unread: 1 });
        await open(<Page initial={held()}/>);
        const line = await within(card()).findByText(TAKEN_CAMERA_UNREAD);
        expect(line.closest('[role=status]')).toContainElement(within(card()).getByRole('button', { name: 'Try again' }));
        expect(turn()).toBeNull();
        // Still gone: the sentence stays, and so does the button.
        fireEvent.click(within(card()).getByRole('button', { name: 'Try again' }));
        await waitFor(() => expect(native.takenClipCheck.mock.calls.length).toBeGreaterThan(1));
        expect(await within(card()).findByText(TAKEN_CAMERA_UNREAD)).toBeInTheDocument();
        expect(events).toEqual([]);
      });

      it('is asked for again when the card opens next, and the answer without it is not kept', async () => {
        answer({ unread: 1 });
        await open(<Page initial={held()}/>);
        await within(card()).findByText(TAKEN_CAMERA_UNREAD);
        native.takenClipCheck.mockReturnValue(new Promise(() => undefined));
        await leaveAndReturn();
        expect(await within(card()).findByText('Checking whether this clip can be replaced with a game animation…')).toBeInTheDocument();
        answer({ turn: true, unread: 0 });
        await leaveAndReturn();
        await waitFor(() => expect(turn()).not.toBeNull());
      });

      it('stays as it is saved while the camera could not be read', async () => {
        answer({ unread: 1 });
        await open(<Page initial={held({ turn: 'camera' })}/>);
        await waitFor(() => expect(turn()).not.toBeNull());
        expect(within(turn()!).getByRole('button', { name: 'Towards the camera' })).toHaveAttribute('aria-pressed', 'true');
        expect(within(card()).queryByText(TAKEN_CAMERA_UNREAD)).toBeNull();
        expect(events).toEqual([]);
      });

      it('is not spoken of for a clip that is not shown while the hero is hovered', async () => {
        answer({ places: ['shop'], unread: 1 });
        await open(<Page initial={held()}/>);
        await within(card()).findByRole('list', { name: 'What you get' });
        expect(turn()).toBeNull();
        expect(within(card()).queryByText(TAKEN_CAMERA_UNREAD)).toBeNull();
      });
    });

    it('a hero whose animations cannot be read: the app’s sentence with Try again, which asks for the heroes and the animations', async () => {
      native.takenClipHeroes.mockResolvedValue(Object.assign([HEROES[1], { ...HEROES[1], hero: 'models/heroes_wip/third/third.vmdl', name: 'Third', usable: false, reason: `${TAKEN_SOURCE_UNREADABLE}: ${gameFileHeld().details}` }], { unread: 1 }));
      native.takenClipSources.mockRejectedValue(gameFileHeld());
      await open(<Page initial={withRows([])}/>);
      fireEvent.click(rowButton(/Dash ground/));
      fireEvent.click(routeButton('A game animation'));
      fireEvent.click(await within(card()).findByRole('button', { name: 'Hero' }));
      expect(await within(card()).findByRole('option', { name: 'Third' })).toHaveTextContent(TAKEN_SOURCE_UNREADABLE);
      expect(card()).not.toHaveTextContent(HELD_DETAILS);
      fireEvent.click(within(card()).getByRole('option', { name: 'Other' }));
      expect(await within(card()).findByText(EFFECTS_UNREAD)).toBeInTheDocument();
      expect(within(card()).getAllByRole('button', { name: 'Try again' })).toHaveLength(1);
      expect(card()).not.toHaveTextContent(HELD_DETAILS);
      const shown = card();
      await act(() => setLanguage('zh-CN'));
      try { expect(shown).toHaveTextContent(HELD_CHINESE); expect(shown).not.toHaveTextContent(EFFECTS_UNREAD); expect(shown).not.toHaveTextContent(HELD_DETAILS); }
      finally { await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); }
      native.takenClipHeroes.mockClear(); native.takenClipSources.mockClear();
      native.takenClipHeroes.mockResolvedValue([HEROES[1], { ...HEROES[1], hero: 'models/heroes_wip/third/third.vmdl', name: 'Third' }]);
      native.takenClipSources.mockResolvedValue(SOURCES);
      fireEvent.click(within(card()).getByRole('button', { name: 'Try again' }));
      expect(await within(card()).findByRole('button', { name: 'Take all 2 from Other' })).toBeInTheDocument();
      expect(within(card()).queryByRole('button', { name: 'Try again' })).toBeNull();
      expect(native.takenClipHeroes).toHaveBeenCalledTimes(1);
      expect(native.takenClipSources).toHaveBeenCalledTimes(1);
      fireEvent.click(picker('Hero'));
      expect(within(card()).getByRole('option', { name: 'Third' })).not.toHaveAttribute('aria-disabled', 'true');
    });

    it('a greyed hero is freed by Try again also before a hero is chosen, and the heroes stay listed meanwhile', async () => {
      const third = { ...HEROES[1], hero: 'models/heroes_wip/third/third.vmdl', name: 'Third' };
      native.takenClipHeroes.mockResolvedValue(Object.assign([HEROES[1], { ...third, usable: false, reason: `${TAKEN_SOURCE_UNREADABLE}.` }], { unread: 1 }));
      await open(<Page initial={withRows([])}/>);
      fireEvent.click(rowButton(/Dash ground/));
      fireEvent.click(routeButton('A game animation'));
      const note = 'Some of the game’s files could not be read, for example because the game is being updated, so some heroes may be greyed out for now.';
      expect(await within(card()).findByText(note)).toBeInTheDocument();
      let answer = (_: unknown) => {};
      native.takenClipHeroes.mockReturnValue(new Promise(resolve => { answer = resolve; }));
      fireEvent.click(within(card()).getByRole('button', { name: 'Try again' }));
      fireEvent.click(picker('Hero'));
      expect(within(card()).getByRole('option', { name: 'Third' })).toHaveAttribute('aria-disabled', 'true');
      await act(async () => { answer([HEROES[1], third]); });
      expect(within(card()).getByRole('option', { name: 'Third' })).not.toHaveAttribute('aria-disabled', 'true');
      expect(within(card()).queryByText(note)).toBeNull();
      expect(native.takenClipSources).not.toHaveBeenCalled();
    });

    it('the check of the clip and the saved animation say the same with Try again', async () => {
      native.takenClipCheck.mockRejectedValueOnce(gameFileHeld());
      native.takenClipReport.mockRejectedValueOnce(gameFileHeld());
      await open(<Page initial={withRows([takenRow()])}/>);
      expect(await within(card()).findByText(`Whether this clip can be replaced with a game animation could not be checked here: ${EFFECTS_UNREAD}`)).toBeInTheDocument();
      expect(card()).not.toHaveTextContent(HELD_DETAILS);
      fireEvent.click(within(card()).getByRole('button', { name: 'Try again' }));
      expect(await within(card()).findByText(EFFECTS_UNREAD)).toBeInTheDocument();
      expect(card()).not.toHaveTextContent(HELD_DETAILS);
      fireEvent.click(within(card()).getByRole('button', { name: 'Try again' }));
      expect(await within(card()).findByRole('list', { name: 'What you get' })).toBeInTheDocument();
      expect(within(card()).queryByText(EFFECTS_UNREAD)).toBeNull();
      expect(events).toEqual([]);
    });

    it('a hero that could not be read can be chosen after the hero’s assets were read again, with the card open', async () => {
      native.takenClipHeroes.mockResolvedValue([HEROES[0], { ...HEROES[1], usable: false, reason: `${TAKEN_SOURCE_UNREADABLE}.` }]);
      await open(<Page initial={withRows([])}/>);
      fireEvent.click(rowButton(/Dash ground/));
      fireEvent.click(routeButton('A game animation'));
      fireEvent.click(await within(card()).findByRole('button', { name: 'Hero' }));
      expect(await within(card()).findByRole('option', { name: 'Other' })).toHaveAttribute('aria-disabled', 'true');
      native.takenClipHeroes.mockResolvedValue(HEROES);
      act(() => askHeroAnswersAgain());
      await waitFor(() => expect(within(card()).getByRole('option', { name: 'Other' })).not.toHaveAttribute('aria-disabled', 'true'));
      expect(events).toEqual([]);
    });
  });

  it('offers Take all again as soon as one animation of the set differs from what it would write', async () => {
    const both = [takenRow({ arms: 'own' }), takenRow({ timing: 'own_speed' }, 'dash_air_forward')];
    const setOf = () => within(card()).getByText(/Dash is 3 animations/).closest('.taken-set') as HTMLElement;
    // Each row keeps its own choices under Take all, so rows that are already taken from Other stay as they are.
    const view = await open(<Page initial={withRows(both)}/>);
    fireEvent.click(rowButton(/Dash ground/));
    await waitFor(() => expect(setOf()).toHaveTextContent('All 2 are taken from Other.'));
    expect(within(setOf()).queryByRole('button', { name: /^Take all/ })).toBeNull();
    view.unmount(); forgetTakenState();
    // One of them switched off: the click would switch it on, so it is offered.
    await open(<Page initial={withRows([both[0], { ...both[1], enabled: false }])}/>);
    fireEvent.click(rowButton(/Dash ground/));
    const take = await within(card()).findByRole('button', { name: 'Take all 2 from Other' });
    expect(setOf()).not.toHaveTextContent('All 2 are taken');
    fireEvent.click(take);
    expect(saved().customization.animations).toEqual(both);
    expect(setOf()).toHaveTextContent('All 2 are taken from Other.');
  });

  it('a row has one way only: a compiled file or a made clip removes `taken`, and taking removes the file', async () => {
    native.validateAssetPath.mockImplementation(async (path: string) => path);
    await open(<Page initial={withRows([takenRow()])}/>);
    expect(routeButton('A game animation')).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByText('1 clip replaced')).toBeInTheDocument();
    fireEvent.click(routeButton('A compiled clip file'));
    expect(card()).toHaveTextContent('This clip is taken from a game animation now. A compiled clip file chosen here replaces that.');
    expect(native.clipFit).not.toHaveBeenCalled();
    const drop = card().querySelector('[data-native-drop="animation"]')!;
    await act(async () => { drop.dispatchEvent(new CustomEvent('dmb-file-drop', { detail: ['C:\\clips\\dash.vnmclip_c'] })); });
    await waitFor(() => expect(saved().customization.animations).toEqual([{ enabled: true, target: target('dash_ground'), allow_shared: false, source: 'C:\\clips\\dash.vnmclip_c' }]));
    // And back: choosing another hero's animation leaves no file.
    fireEvent.click(routeButton('A game animation'));
    expect(await within(card()).findByText('Your compiled clip file stays in use until you choose an animation here.')).toBeInTheDocument();
    fireEvent.click(await within(card()).findByRole('button', { name: 'Hero' }));
    fireEvent.click(await within(card()).findByRole('option', { name: 'Other' }));
    await waitFor(() => expect(picker('Animation')).not.toBeDisabled());
    await chooseAnimation('Dash air forward');
    expect(saved().customization.animations).toEqual([{ enabled: true, target: target('dash_ground'), allow_shared: false, taken: { hero: OTHER, clip: theirs('dash_air_forward'), timing: 'stretched', arms: 'source' } }]);
    // Make it from my animation: the made row has no `taken`.
    native.madeClipActions.mockResolvedValue({ source: 'C:\\models\\my_character.blend', rig: 'Armature', bones: 40, driving_bones: 40, skeleton_error: null, actions: [{ name: 'Wave', frame_start: 0, frame_end: 30, fps: 30, length_seconds: 1, keyed_bones: [], driving_keyed_bones: 40 }] });
    native.makeClip.mockImplementation(async (_p: Project, t: string) => ({ target: t, made: {}, report: MADE }));
    fireEvent.click(routeButton('Make it from my animation'));
    expect(await within(card()).findByText('Your clip taken from a game animation stays in use until you choose an animation here.')).toBeInTheDocument();
    fireEvent.click(within(card()).getByRole('button', { name: 'Use my model’s own file' }));
    fireEvent.change(await within(card()).findByRole('combobox', { name: 'Animation' }), { target: { value: 'Wave' } });
    await waitFor(() => expect(saved().customization.animations?.[0].made).toBeTruthy());
    expect(saved().customization.animations?.[0].taken).toBeUndefined();
  });

  it('treats a taken row as replaced in the list, the counts and the Extras status, and Remove takes it out', async () => {
    await open(<Page initial={withRows([takenRow()])}/>);
    expect(screen.queryByText('Other saved rows')).not.toBeInTheDocument();
    fireEvent.click(within(list()).getByRole('button', { name: /^Replaced/ }));
    expect(within(list()).getAllByRole('button', { name: /Dash ground/ })).toHaveLength(1);
    // Build & install and the undo toast count and name a taken row like any replaced clip.
    expect(includedExtras(saved(), true)).toBe('1 animation');
    expect(projectReadiness(saved(), null, false).rows.find(row => row.key === 'motion')?.value).toBe('1 animation replacement enabled');
    expect(changesSince(withRows([]), saved())).toEqual(['Animations']);
    expect(replacementStatus({ row: takenRow(), entry: { supported: true, shared: false }, missing: false } as never, true)).toBe('Replaced');
    await within(card()).findByRole('list', { name: 'What you get' });
    fireEvent.click(within(card()).getByLabelText('Include in build'));
    expect(saved().customization.animations?.[0]).toEqual({ ...takenRow(), enabled: false });
    // Include in build does not ask for the report again: it depends on `taken` only.
    expect(native.takenClipReport).toHaveBeenCalledTimes(1);
    fireEvent.click(within(card()).getByRole('button', { name: 'Remove' }));
    expect(saved().customization.animations).toEqual([]);
  });

  it('asks for the report one request at a time and shows only the newest answer', async () => {
    const answers: ((value: TakenReport) => void)[] = [];
    native.takenClipReport.mockImplementation(() => new Promise<TakenReport>(resolve => { answers.push(resolve); }));
    await open(<Page initial={withRows([takenRow()])}/>);
    await waitFor(() => expect(native.takenClipReport).toHaveBeenCalledTimes(1));
    expect(card()).toHaveTextContent('Reading what the app makes…');
    fireEvent.click(within(card()).getByRole('button', { name: 'Keep Sample’s own' }));
    fireEvent.click(within(card()).getByRole('button', { name: 'Play a part at its own speed' }));
    expect(native.takenClipReport).toHaveBeenCalledTimes(1);
    await act(async () => { answers[0]({ ...REPORT, driven: ['old'] }); });
    await waitFor(() => expect(native.takenClipReport).toHaveBeenCalledTimes(2));
    expect(native.takenClipReport.mock.calls[1][2].taken).toEqual({ hero: OTHER, clip: theirs('dash_ground'), timing: 'own_speed', arms: 'own' });
    expect(within(card()).queryByRole('list', { name: 'What you get' })).not.toBeInTheDocument();
    await act(async () => { answers[1]({ ...REPORT, driven: ['head'] }); });
    expect(within(card()).getByRole('list', { name: 'What you get' })).toHaveTextContent('The body’s motion comes from Other: 1 bone (head)');
  });

  describe('What you get while the report of another choice is read', () => {
    const gets = () => within(card()).queryByRole('list', { name: 'What you get' });
    /** The card with the first report in; every later report is answered by hand. */
    async function held(initial: Project) {
      await open(<Page initial={initial}/>);
      await within(card()).findByRole('list', { name: 'What you get' });
      const later: { resolve: (value: TakenReport) => void; reject: (error: unknown) => void }[] = [];
      native.takenClipReport.mockImplementation(() => new Promise<TakenReport>((resolve, reject) => { later.push({ resolve, reject }); }));
      return later;
    }

    it('shows its working line and none of the lines of the choice before, until the new report is in', async () => {
      const later = await held(withRows([takenRow()]));
      expect(gets()).toHaveTextContent('Played 1.5 times faster to fit');
      expect(card()).not.toHaveTextContent('Reading what the app makes…');
      fireEvent.click(within(card()).getByRole('button', { name: 'Play a part at its own speed' }));
      expect(within(card()).getByRole('button', { name: 'Play a part at its own speed' })).toHaveAttribute('aria-pressed', 'true');
      expect(gets()).toBeNull();
      expect(within(card()).getByText('Reading what the app makes…')).toHaveAttribute('role', 'status');
      // The sentences under the ways come from the report too; the field's limit is known from the lists, which arrive on their own.
      for (const line of within(card()).queryAllByText(/of its 1\.53 s, at its own speed|times faster\.$/)) expect(line).not.toBeVisible();
      await waitFor(() => expect(card()).toHaveTextContent('(0 to 0.50 s)'));
      await waitFor(() => expect(later).toHaveLength(1));
      await act(async () => { later[0].resolve({ ...REPORT, made: { ...MADE, plays_to: 1.0333, stretch: 1 } }); });
      expect(gets()).toHaveTextContent('Plays at its own speed: 0.00 s to 1.03 s');
      expect(card()).not.toHaveTextContent('Reading what the app makes…');
    });

    describe('an animation shorter than the clip', () => {
      // Theirs: 0.8 s, for a clip of 1.03 s.
      const SHORT = 'This animation (0.80 s) is shorter than the clip it replaces (1.03 s), so no part of it can fill the clip. Choose another way to play it.';
      const PART = 'Play a part at its own speed', FIT = 'Fit it to this animation’s length';
      const way = (name: string) => within(card()).getByRole('button', { name });
      const refused = `${TAKEN_PART_TOO_LONG} (from 0.000 s this clip needs 1.033 s, the other hero's clip has 0.800 s)`;
      beforeEach(() => {
        native.takenClipSources.mockResolvedValue({ ...SOURCES, clips: SOURCES.clips.map(c => ({ ...c, seconds: 0.8 })) });
        native.takenClipReport.mockImplementation(async (_p: Project, _t: string, row: ResourceReplacement) => {
          if (row.taken?.timing === 'own_speed') throw { message: refused };
          return { ...REPORT, made: { ...MADE, action_seconds: 0.8, plays_to: 0.8, stretch: 0.774 } };
        });
      });
      it('says that no part of it can fill the clip, before that way is chosen and while it is, and takes no start', async () => {
        await open(<Page initial={withRows([takenRow()])}/>);
        await waitFor(() => expect(way(PART)).toHaveTextContent(SHORT));
        expect(way(FIT)).not.toHaveTextContent(SHORT);
        fireEvent.click(way(PART));
        await waitFor(() => expect(card()).toHaveTextContent(TAKEN_PART_TOO_LONG));
        expect(way(PART)).toHaveAccessibleDescription(SHORT);
        expect(within(card()).getByRole('spinbutton', { name: 'Where the part starts (seconds)' })).toBeDisabled();
        expect(card()).not.toHaveTextContent('(0 to 0.00 s)');
      });
      it('says it in Explanations Short too before that way is chosen, and no other sentence of a way not chosen', async () => {
        localStorage.setItem('dmb.explanations', 'short');
        await open(<Page initial={withRows([takenRow({ way: 'hold' })])}/>);
        await waitFor(() => expect(way(PART)).toHaveTextContent(SHORT));
        expect(way(PART)).toHaveAttribute('aria-pressed', 'false');
        expect(way(PART)).toHaveAccessibleDescription(SHORT);
        await within(card()).findByText('40 bones keep Sample’s own motion (fingers, cloth, other)');
        expect(way(FIT)).toHaveTextContent(new RegExp(`^${FIT}$`));
      });
      it('lets a start that was saved before be taken back', async () => {
        await open(<Page initial={withRows([takenRow({ timing: 'own_speed', start_seconds: 0.3 })])}/>);
        const field = await within(card()).findByRole('spinbutton', { name: 'Where the part starts (seconds)' });
        await waitFor(() => expect(field).toBeEnabled());
        fireEvent.change(field, { target: { value: '0' } }); fireEvent.blur(field);
        expect(saved().customization.animations?.[0].taken?.start_seconds ?? 0).toBe(0);
        expect(field).toBeDisabled();
      });
    });

    it('takes a start only once the animation’s length is known, from the list or from its report', async () => {
      let list = (_: TakenSources) => {};
      native.takenClipSources.mockImplementation(() => new Promise(done => { list = done; }));
      const answers: ((value: TakenReport) => void)[] = [];
      native.takenClipReport.mockImplementation(() => new Promise<TakenReport>(done => { answers.push(done); }));
      await open(<Page initial={withRows([takenRow({ timing: 'own_speed' })])}/>);
      const field = await within(card()).findByRole('spinbutton', { name: 'Where the part starts (seconds)' });
      await waitFor(() => expect(answers).toHaveLength(1));
      expect(field).toBeDisabled();
      expect(field).toHaveValue(0);
      // The list alone tells it, while the report is still read.
      await act(async () => { list(SOURCES); });
      expect(field).toBeEnabled();
      expect(answers).toHaveLength(1);
      field.focus();
      fireEvent.change(field, { target: { value: '9' } });
      fireEvent.keyDown(field, { key: 'Enter' });
      expect(saved().customization.animations?.[0].taken?.start_seconds).toBe(0.5);
      expect(field).toHaveFocus();
    });

    it('knows the length from the last report while the next one is read, so the field stays on under the hand', async () => {
      native.takenClipSources.mockImplementation(() => new Promise(() => undefined));
      const later = await held(withRows([takenRow({ timing: 'own_speed' })]));
      const field = within(card()).getByRole('spinbutton', { name: 'Where the part starts (seconds)' });
      expect(field).toBeEnabled();
      field.focus();
      fireEvent.change(field, { target: { value: '0.2' } });
      fireEvent.keyDown(field, { key: 'Enter' });
      await waitFor(() => expect(later).toHaveLength(1));
      expect(gets()).toBeNull();
      expect(field).toBeEnabled();
      expect(field).toHaveFocus();
      fireEvent.change(field, { target: { value: '9' } });
      fireEvent.blur(field);
      expect(saved().customization.animations?.[0].taken?.start_seconds).toBe(0.5);
    });

    it('keeps the room of the lines it replaces, unseen, and the open list of bones, so that nothing below moves', async () => {
      const later = await held(withRows([takenRow()]));
      const list = gets()!, text = list.textContent, bones = list.querySelector('details')!;
      bones.open = true;
      const sentence = within(card()).getByText(/^All 1\.53 s in Sample’s 1\.03 s/);
      fireEvent.click(within(card()).getByRole('button', { name: 'Play a part at its own speed' }));
      // jsdom has no layout: the same elements with the same text, only invisible.
      expect(list).toBeInTheDocument();
      expect(list).not.toBeVisible();
      expect(list.textContent).toBe(text);
      expect(sentence).toBeInTheDocument();
      expect(sentence).not.toBeVisible();
      await waitFor(() => expect(later).toHaveLength(1));
      await act(async () => { later[0].resolve({ ...REPORT, made: { ...MADE, plays_to: 1.0333, stretch: 1 } }); });
      expect(gets()).toBe(list);
      expect(list).toBeVisible();
      expect(bones.open).toBe(true);
    });

    it('keeps the saved hero’s name when the hero list lacks the hero', async () => {
      native.takenClipHeroes.mockResolvedValue([HEROES[0]]);
      await held(withRows([takenRow()]));
      expect(card()).toHaveTextContent('Taken from Other.');
      fireEvent.click(within(card()).getByRole('button', { name: 'Keep Sample’s own' }));
      expect(card()).toHaveTextContent('Taken from Other.');
      expect(within(card()).getByRole('button', { name: 'From Other' })).toBeInTheDocument();
    });

    it('never names nobody: without any name yet it says the other hero', async () => {
      native.takenClipHeroes.mockResolvedValue([HEROES[0]]);
      native.takenClipReport.mockImplementation(() => new Promise<TakenReport>(() => undefined));
      await open(<Page initial={withRows([takenRow()])}/>);
      expect(await within(card()).findByText('Taken from the other hero.')).toBeInTheDocument();
    });

    it('says so in Chinese', async () => {
      await held(withRows([takenRow()]));
      await act(() => setLanguage('zh-CN'));
      try {
        expect(document.querySelector('.taken-gets')).not.toBeNull();
        fireEvent.click(document.querySelectorAll<HTMLButtonElement>('.taken-way > button[aria-pressed="false"]')[0]);
        expect(document.querySelector('.taken-gets')).not.toBeVisible();
        expect(screen.getByText('正在读取本应用制作的内容…')).toBeInTheDocument();
      } finally { await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); }
    });

    it('shows only the reason when the new report cannot be made', async () => {
      const later = await held(withRows([takenRow()]));
      fireEvent.click(within(card()).getByRole('button', { name: 'Keep Sample’s own' }));
      await waitFor(() => expect(later).toHaveLength(1));
      await act(async () => { later[0].reject({ message: 'It cannot be made.' }); });
      expect(card()).toHaveTextContent('It cannot be made.');
      expect(gets()).toBeNull();
      expect(card()).not.toHaveTextContent('Reading what the app makes…');
    });
  });

  it('says in the interface language why the saved animation cannot be made, a camera that could not be read and any reason the backend translates', async () => {
    const zh = '无法读取游戏的某些文件';
    native.takenClipReport.mockRejectedValue({ kind: 'validation', message: TAKEN_CAMERA_UNREAD, details: '' });
    native.takenClipSources.mockRejectedValue({ kind: 'validation', message: 'Some files could not be read', details: '', translations: { 'zh-CN': { message: zh } } });
    await open(<Page initial={withRows([takenRow()])}/>);
    expect(await within(card()).findByText(TAKEN_CAMERA_UNREAD)).toBeInTheDocument();
    const shown = card();
    await act(() => setLanguage('zh-CN'));
    try {
      expect(shown).toHaveTextContent('无法读取英雄选择界面的镜头');
      expect(shown).not.toHaveTextContent('The camera');
      expect(shown).toHaveTextContent(zh);
      expect(shown).not.toHaveTextContent('Some files');
    } finally { await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); }
  });

  it('drops a superseded answer quietly', async () => {
    native.takenClipReport.mockRejectedValueOnce({ message: TAKEN_SUPERSEDED });
    await open(<Page initial={withRows([takenRow()])}/>);
    // Asked again: the choice is still the card's own.
    expect(await within(card()).findByRole('list', { name: 'What you get' })).toBeInTheDocument();
    expect(native.takenClipReport).toHaveBeenCalledTimes(2);
    expect(card()).not.toHaveTextContent(TAKEN_SUPERSEDED);
  });

  it('a report that is replaced every time is not asked without end: the card says why, with Try again, in both languages', async () => {
    // Bounded here too, so that a card that asks without end fails this test and does not hang it.
    let asked = 0;
    native.takenClipReport.mockImplementation(() => (++asked > 40 ? new Promise(() => undefined) : Promise.reject({ kind: 'cancelled', message: 'superseded' })));
    await open(<Page initial={withRows([takenRow()])}/>);
    expect(await within(card()).findByText('Other requests kept taking the place of this one.')).toBeInTheDocument();
    expect(asked).toBeLessThan(6);
    expect(card()).not.toHaveTextContent('Reading what the app makes…');
    await act(() => setLanguage('zh-CN'));
    try { expect(document.body).toHaveTextContent('其他请求一再取代了此请求。'); }
    finally { await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); }
    native.takenClipReport.mockResolvedValue(REPORT);
    fireEvent.click(within(card()).getByRole('button', { name: 'Try again' }));
    expect(await within(card()).findByRole('list', { name: 'What you get' })).toBeInTheDocument();
  });

  it('the player asks a replaced clip again, a few times at most, then says why with Try again', async () => {
    let asked = 0;
    native.takenClipPreview.mockImplementation(() => (++asked > 40 ? new Promise(() => undefined) : Promise.reject({ kind: 'cancelled', message: 'superseded' })));
    await open(<Page initial={withRows([takenRow()])} preview={scene}/>);
    const player = screen.getByRole('region', { name: 'Clip player' });
    await screen.findByTestId('clip-view');
    fireEvent.click(within(player).getByRole('button', { name: 'Yours' }));
    expect(await within(player).findByText(/Other requests kept taking the place of this one\./)).toBeInTheDocument();
    expect(asked).toBeGreaterThan(1);
    expect(asked).toBeLessThan(6);
    native.takenClipPreview.mockImplementation(async () => packet('again', 'made'));
    fireEvent.click(within(player).getByRole('button', { name: 'Try again' }));
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('again:made'));
    expect(player).not.toHaveTextContent('Other requests');
  });

  it('a page that is closed asks for no further clip of its player', async () => {
    const answers: ((value: ArrayBuffer) => void)[] = [];
    native.takenClipPreview.mockImplementation(() => new Promise<ArrayBuffer>(resolve => { answers.push(resolve); }));
    const page = await open(<Page initial={withRows([takenRow()])} preview={scene}/>);
    await screen.findByTestId('clip-view');
    fireEvent.click(within(screen.getByRole('region', { name: 'Clip player' })).getByRole('button', { name: 'Yours' }));
    await waitFor(() => expect(answers).toHaveLength(1));
    fireEvent.click(within(card()).getByRole('button', { name: 'Keep Sample’s own' }));
    page.unmount();
    await act(async () => { answers[0](packet('late', 'made')); });
    expect(answers).toHaveLength(1);
  });

  it('a card that is closed asks for nothing more, so it does not take the place of the next card’s report', async () => {
    const answers: ((value: TakenReport) => void)[] = [];
    native.takenClipReport.mockImplementation(() => new Promise<TakenReport>(resolve => { answers.push(resolve); }));
    await open(<Page initial={withRows([takenRow(), takenRow({}, 'dash_air_forward')])}/>);
    await waitFor(() => expect(answers).toHaveLength(1));
    // One report runs and the next one waits; then the other clip is opened.
    fireEvent.click(within(card()).getByRole('button', { name: 'Keep Sample’s own' }));
    fireEvent.click(rowButton(/Dash air forward/));
    await waitFor(() => expect(answers).toHaveLength(2));
    await act(async () => { answers[0](REPORT); });
    expect(native.takenClipReport.mock.calls.map(call => call[1])).toEqual([target('dash_ground'), target('dash_air_forward')]);
  });

  it('plays the taken clip as Yours, one request at a time, keeping the one 3D view across the ways, an option and another clip', async () => {
    const packets: ((value: ArrayBuffer) => void)[] = [];
    await open(<Page initial={withRows([takenRow()])} preview={scene}/>);
    const player = screen.getByRole('region', { name: 'Clip player' });
    expect(await screen.findByTestId('clip-view')).toHaveTextContent('dash_ground:game');
    native.takenClipPreview.mockImplementation(() => new Promise<ArrayBuffer>(resolve => { packets.push(resolve); }));
    fireEvent.click(within(player).getByRole('button', { name: 'Yours' }));
    await waitFor(() => expect(native.takenClipPreview).toHaveBeenCalledTimes(1));
    expect(native.takenClipPreview).toHaveBeenCalledWith(expect.anything(), target('dash_ground'), takenRow());
    // Two options while the first packet is made: one runs, only the newest waits.
    fireEvent.click(within(card()).getByRole('button', { name: 'Keep Sample’s own' }));
    fireEvent.click(within(card()).getByRole('button', { name: 'Play a part at its own speed' }));
    expect(native.takenClipPreview).toHaveBeenCalledTimes(1);
    await act(async () => { packets[0](packet('dash_ground', 'taken')); });
    await waitFor(() => expect(native.takenClipPreview).toHaveBeenCalledTimes(2));
    expect(native.takenClipPreview.mock.calls[1][2].taken).toEqual({ hero: OTHER, clip: theirs('dash_ground'), timing: 'own_speed', arms: 'own' });
    await act(async () => { packets[1](packet('dash_ground', 'taken')); });
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('dash_ground:taken'));
    expect(player).toHaveTextContent('Other’s move played on your prepared character: the clip the build writes.');
    expect(native.clipPreview).not.toHaveBeenCalledWith(expect.anything(), expect.anything(), 'yours', expect.anything());
    native.takenClipPreview.mockImplementation(async () => packet('dash_ground', 'taken'));
    fireEvent.click(within(player).getByRole('button', { name: 'Both' }));
    await waitFor(() => expect(player).toHaveTextContent('Both: Other’s move on your character in full, Sample’s own clip as a see-through figure, in step.'));
    fireEvent.click(routeButton('A compiled clip file'));
    fireEvent.click(routeButton('Make it from my animation'));
    fireEvent.click(routeButton('A game animation'));
    fireEvent.click(rowButton(/Stand idle/));
    await waitFor(() => expect(screen.getByTestId('clip-view')).toHaveTextContent('stand_idle:game'));
    expect(screen.getByRole('region', { name: 'Clip player' })).toBe(player);
    expect(probe.mounts).toBe(1);
    expect(probe.unmounts).toBe(0);
  });

  it('a late list answer for a hero no longer picked does not replace the saved hero’s list', async () => {
    const third: SourceHero = { hero: 'models/heroes_wip/third/third.vmdl', name: 'Third', usable: true };
    native.takenClipHeroes.mockResolvedValue([...HEROES, third]);
    let late: ((value: TakenSources) => void) | null = null;
    native.takenClipSources.mockImplementation((_p: Project, _t: string, hero: string) => hero === third.hero ? new Promise<TakenSources>(resolve => { late = resolve; }) : Promise.resolve(SOURCES));
    await open(<Page initial={withRows([takenRow()])}/>);
    await waitFor(() => expect(picker('Animation')).toHaveTextContent('Dash ground · 1.53 s'));
    fireEvent.click(picker('Hero'));
    fireEvent.click(within(card()).getByRole('option', { name: 'Third' }));
    await waitFor(() => expect(late).not.toBeNull());
    fireEvent.click(within(card()).getByRole('button', { name: 'Keep the saved hero' }));
    await act(async () => { late!({ ...SOURCES, hero: third.hero, clips: [] }); });
    expect(picker('Animation')).toHaveTextContent('Dash ground · 1.53 s');
    expect(picker('Animation')).not.toBeDisabled();
  });

  it('a saved row keeps its hero until an animation of a newly picked hero is chosen', async () => {
    const third: SourceHero = { hero: 'models/heroes_wip/third/third.vmdl', name: 'Third', usable: true };
    native.takenClipHeroes.mockResolvedValue([...HEROES, third]);
    await open(<Page initial={withRows([takenRow()])}/>);
    await within(card()).findByRole('list', { name: 'What you get' });
    fireEvent.click(picker('Hero'));
    // The list of heroes may come after the report.
    fireEvent.click(await within(card()).findByRole('option', { name: 'Third' }));
    await waitFor(() => expect(native.takenClipSources).toHaveBeenLastCalledWith(expect.anything(), target('dash_ground'), third.hero));
    expect(card()).toHaveTextContent('Your saved clip from Other stays in use until you choose an animation of Third.');
    expect(events).toEqual([]);
    expect(saved().customization.animations).toEqual([takenRow()]);
    fireEvent.click(within(card()).getByRole('button', { name: 'Keep the saved hero' }));
    expect(picker('Hero')).toHaveTextContent('Other');
    expect(events).toEqual([]);
  });
});

describe('A game animation: the hero’s own animations', () => {
  const mine = (label: string) => target(label);
  // The engine's answer for the hero itself; the replaced clip is listed here too, to prove the page
  // never offers it as its own source.
  const OWN_SOURCES: TakenSources = {
    target: target('dash_ground'), hero: HERO,
    clips: [
      { clip: mine('dash_ground'), label: 'dash_ground', name: 'Dash ground', group: 'movement', seconds: 1.0333, frames: 32, rank: 0, usable: true },
      { clip: mine('dash_air_forward'), label: 'dash_air_forward', name: 'Dash air forward', group: 'movement', seconds: 0.9667, frames: 30, rank: 1, usable: true },
      { clip: mine('stand_idle'), label: 'stand_idle', name: 'Stand idle', group: 'movement', seconds: 1.0333, frames: 32, rank: 2, usable: true },
      { clip: mine('melee_hit'), label: 'melee_hit', name: 'Melee hit', group: 'weapon', seconds: 0.7, frames: 22, rank: 3, usable: true },
      { clip: mine('ui_hero_select'), label: 'ui_hero_select', name: 'Menu screen: hero select', group: 'other', seconds: 0.1333, frames: 5, rank: 3, usable: true, menu_screen: 'held' },
    ],
  };
  // The project's hero is its compiled model (HERO, .vmdl_c); a row saves the model (.vmdl), the
  // only form the saved format accepts.
  const OWN = HERO.replace(/_c$/, '');
  const ownRow = (taken: Record<string, unknown> = {}, hero = OWN): ResourceReplacement =>
    ({ enabled: true, target: target('dash_ground'), allow_shared: false, taken: { hero, clip: mine('melee_hit'), timing: 'stretched', arms: 'source', ...taken } as never });
  const OWN_REPORT: TakenReport = { ...REPORT, source_name: 'Sample', made: { ...MADE, action: 'Sample melee_hit', action_seconds: 0.7, plays_to: 0.7, stretch: 0.677 } };
  /** Opens the one hero drop-down and picks `name` (the hero’s own animations are its first option). */
  async function chooseHero(name: string) {
    fireEvent.click(picker('Hero'));
    fireEvent.click(await within(card()).findByRole('option', { name }));
  }
  /** The hero drop-down shows the hero’s own animations, and its list marks that option as chosen. */
  function expectOwnSide() {
    expect(picker('Hero')).toHaveTextContent('Sample’s own');
    fireEvent.click(picker('Hero'));
    const heroes = within(card()).getByRole('listbox', { name: 'Heroes' });
    expect(within(heroes).getAllByRole('option')[0]).toHaveAccessibleName('Sample’s own');
    expect(within(heroes).getByRole('option', { name: 'Sample’s own' })).toHaveAttribute('aria-selected', 'true');
    fireEvent.click(picker('Hero'));
    expect(within(card()).queryByRole('listbox', { name: 'Heroes' })).not.toBeInTheDocument();
  }
  beforeEach(() => {
    native.takenClipSources.mockImplementation(async (_p: Project, _t: string, hero: string) => hero.replace(/_c$/, '') === OWN ? OWN_SOURCES : SOURCES);
  });

  it('switches between another hero and the hero’s own animations, listed by kind without the replaced one, writing nothing', async () => {
    // The other heroes are read only when the test says so.
    let release: (value: SourceHero[]) => void = () => undefined;
    native.takenClipHeroes.mockImplementation(() => new Promise<SourceHero[]>(resolve => { release = resolve; }));
    await open(<Page initial={withRows([])}/>);
    fireEvent.click(rowButton(/Dash ground/));
    fireEvent.click(routeButton('A game animation'));
    expect(card()).toHaveTextContent('Take the move from an animation already in the game: one of Sample’s own, or another hero’s. Sample’s length, events and travel stay the game’s, so it always fits.');
    // One hero drop-down, nothing chosen yet; the animation drop-down waits for a hero.
    expect(await within(card()).findByRole('button', { name: 'Hero' })).toHaveTextContent('Choose a hero…');
    expect(picker('Animation')).toBeDisabled();
    expect(picker('Animation')).toHaveTextContent('Choose an animation…');
    // The hero’s own animations are the first option, there before the other heroes are read.
    await waitFor(() => expect(native.takenClipHeroes).toHaveBeenCalledTimes(1));
    fireEvent.click(picker('Hero'));
    const heroes = within(card()).getByRole('listbox', { name: 'Heroes' });
    expect(within(heroes).getAllByRole('option').map(o => o.getAttribute('aria-label'))).toEqual(['Sample’s own']);
    expect(heroes).toHaveTextContent('Loading the heroes…');
    await act(async () => { release(HEROES); });
    expect(within(heroes).getAllByRole('option').map(o => o.getAttribute('aria-label'))).toEqual(['Sample’s own', 'Blocky', 'Other']);
    expect(within(heroes).getByRole('option', { name: 'Sample’s own' })).toHaveAttribute('aria-selected', 'false');
    fireEvent.click(within(heroes).getByRole('option', { name: 'Sample’s own' }));
    expectOwnSide();
    await waitFor(() => expect(native.takenClipSources).toHaveBeenCalledWith(expect.anything(), target('dash_ground'), OWN));
    await waitFor(() => expect(picker('Animation')).not.toBeDisabled());
    fireEvent.click(picker('Animation'));
    expect(within(card()).getByRole('searchbox')).toHaveAttribute('placeholder', 'Search Sample’s 4 animations…');
    const kinds = within(card()).getByRole('group', { name: 'Kind of animation' });
    expect(within(kinds).getAllByRole('button').map(b => b.textContent)).toEqual(['All 4', 'Menu screens 1', 'Movement 2', 'Weapon 1']);
    const choices = within(card()).getByRole('listbox', { name: 'Sample’s animations' });
    expect(within(choices).getAllByRole('group').map(g => g.getAttribute('aria-label'))).toEqual(['Menu screens · 1', 'Movement · 2', 'Weapon · 1']);
    // The replaced animation is not offered as its own source, and nothing is tagged "same move".
    expect(within(choices).getAllByRole('option').map(o => o.getAttribute('aria-label'))).toEqual(['Menu screen: hero select', 'Dash air forward', 'Stand idle', 'Melee hit']);
    expect(choices).not.toHaveTextContent('same move');
    expect(within(choices).getByRole('option', { name: 'Melee hit' })).toHaveTextContent('melee_hit · 0.70 s · 22 frames');
    // A kind button and the search (by name and file name) narrow the list.
    fireEvent.click(within(kinds).getByRole('button', { name: 'Movement 2' }));
    expect(within(kinds).getByRole('button', { name: 'Movement 2' })).toHaveAttribute('aria-pressed', 'true');
    expect(within(choices).getAllByRole('option').map(o => o.getAttribute('aria-label'))).toEqual(['Dash air forward', 'Stand idle']);
    expect(card()).toHaveTextContent('2 of 4 animations');
    fireEvent.click(within(kinds).getByRole('button', { name: 'All 4' }));
    fireEvent.change(within(card()).getByRole('searchbox'), { target: { value: 'melee_' } });
    expect(within(choices).getAllByRole('option').map(o => o.getAttribute('aria-label'))).toEqual(['Melee hit']);
    expect(card()).toHaveTextContent('1 of 4 animations match “melee_”');
    fireEvent.keyDown(within(card()).getByRole('searchbox'), { key: 'Escape' });
    expect(within(card()).queryByRole('listbox')).not.toBeInTheDocument();
    // Back to another hero in the same drop-down: its list is asked for, still nothing written.
    await chooseHero('Other');
    expect(picker('Hero')).toHaveTextContent('Other');
    expect(picker('Hero')).not.toHaveTextContent('Sample’s own');
    await waitFor(() => expect(native.takenClipSources).toHaveBeenLastCalledWith(expect.anything(), target('dash_ground'), OTHER));
    await waitFor(() => expect(picker('Animation')).not.toBeDisabled());
    fireEvent.click(picker('Animation'));
    expect(within(card()).getByRole('listbox', { name: 'Other’s animations' })).toBeInTheDocument();
    expect(events).toEqual([]);
    expect(saved().customization.animations).toEqual([]);
  });

  it('choosing one of the hero’s own animations writes the row in one step; the card speaks of the hero’s own animation', async () => {
    native.takenClipReport.mockResolvedValue(OWN_REPORT);
    await open(<Page initial={withRows([])}/>);
    fireEvent.click(rowButton(/Dash ground/));
    fireEvent.click(routeButton('A game animation'));
    await within(card()).findByRole('button', { name: 'Hero' });
    await chooseHero('Sample’s own');
    await waitFor(() => expect(picker('Animation')).not.toBeDisabled());
    await chooseAnimation('Melee hit');
    expect(events).toEqual(['write']);
    expect(saved().customization.animations).toEqual([ownRow()]);
    expect(picker('Animation')).toHaveTextContent('Melee hit · 0.70 s');
    expect(picker('Animation')).not.toHaveTextContent('frames');
    expect(picker('Animation')).not.toHaveTextContent('same move');
    const gets = await within(card()).findByRole('list', { name: 'What you get' });
    expect(gets.querySelector('details')).toHaveTextContent('The body’s motion comes from Sample’s own Melee hit: 5 bones (pelvis, spine 0, neck 0, head, …)');
    expect(within(gets).getByText('Body from Sample’s own Melee hit').closest('li')).toHaveAttribute('title', 'The body’s motion comes from Sample’s own Melee hit: 5 bones (pelvis, spine 0, neck 0, head, …)');
    expect(gets).toHaveTextContent('Played 1.5 times slower to fit: Sample’s own Melee hit (0.70 s) in Sample’s 1.03 s');
    expect(within(card()).getByRole('button', { name: 'Fit it to this animation’s length' })).toHaveTextContent('All 0.70 s in Sample’s 1.03 s: 1.5 times slower.');
    expect(card().querySelector('.clip-foot-saved')).toHaveTextContent('Taken from Sample’s own Melee hit.');
    // No arms and hands row (they are the hero's own), no set to take.
    expect(within(card()).queryByRole('group', { name: 'Arms and hands' })).not.toBeInTheDocument();
    expect(card()).not.toHaveTextContent('Arms and hands');
    expect(within(card()).queryByRole('button', { name: /^Take all/ })).toBeNull();
    expectOwnSide();
    // Timing still applies: one step.
    fireEvent.click(within(card()).getByRole('button', { name: 'Play a part at its own speed' }));
    expect(saved().customization.animations).toEqual([ownRow({ timing: 'own_speed' })]);
    expect(events).toEqual(['write', 'write']);
  });

  it('a saved row of another hero loads with its choices unchanged and writes nothing', async () => {
    const old = takenRow({ arms: 'own' });
    await open(<Page initial={withRows([old])}/>);
    await within(card()).findByRole('list', { name: 'What you get' });
    expect(picker('Hero')).toHaveTextContent('Other');
    expect(picker('Hero')).not.toHaveTextContent('Sample’s own');
    expect(within(card()).getByRole('button', { name: 'Keep Sample’s own' })).toHaveAttribute('aria-pressed', 'true');
    expect(card().querySelector('.clip-foot-saved')).toHaveTextContent('Taken from Other.');
    expect(events).toEqual([]);
    expect(saved().customization.animations).toEqual([old]);
    // Looking at the hero's own animations keeps the saved row in use until one is chosen.
    await chooseHero('Sample’s own');
    expect(picker('Hero')).toHaveTextContent('Sample’s own');
    expect(card()).toHaveTextContent('Your saved clip from Other stays in use until you choose an animation of Sample.');
    expect(within(card()).getByRole('button', { name: 'Keep the saved hero' })).toBeInTheDocument();
    expect(events).toEqual([]);
    expect(saved().customization.animations).toEqual([old]);
    // The hero's own animation has no arms and hands choice: the whole body follows it.
    await waitFor(() => expect(picker('Animation')).not.toBeDisabled());
    await chooseAnimation('Melee hit');
    expect(saved().customization.animations).toEqual([ownRow()]);
  });

  it('a saved row of the hero’s own animation shows the own side; looking at another hero keeps it until one is chosen', async () => {
    native.takenClipReport.mockResolvedValue(OWN_REPORT);
    await open(<Page initial={withRows([ownRow()])}/>);
    await within(card()).findByRole('list', { name: 'What you get' });
    expectOwnSide();
    await waitFor(() => expect(picker('Animation')).toHaveTextContent('Melee hit'));
    // Another hero picked in the same drop-down is pending: the saved row stays in use.
    await chooseHero('Other');
    expect(picker('Hero')).toHaveTextContent('Other');
    // The own list is no longer read for the pending hero, so the saved animation is named by its file name.
    expect(card()).toHaveTextContent('Your saved clip from Sample’s own melee_hit stays in use until you choose an animation of Other.');
    expect(within(card()).getByRole('button', { name: 'Keep the saved hero' })).toBeInTheDocument();
    await waitFor(() => expect(picker('Animation')).not.toBeDisabled());
    expect(events).toEqual([]);
    expect(saved().customization.animations).toEqual([ownRow()]);
    await chooseAnimation('Stand idle');
    expect(saved().customization.animations?.[0].taken).toEqual({ hero: OTHER, clip: theirs('stand_idle'), timing: 'stretched', arms: 'source' });
  });

  it('an own row saved with the compiled model (.vmdl_c) still shows the own side, and the next change saves the model', async () => {
    native.takenClipReport.mockResolvedValue(OWN_REPORT);
    await open(<Page initial={withRows([ownRow({}, HERO)])}/>);
    await within(card()).findByRole('list', { name: 'What you get' });
    expectOwnSide();
    await waitFor(() => expect(picker('Animation')).toHaveTextContent('Melee hit'));
    expect(events).toEqual([]);
    fireEvent.click(within(card()).getByRole('button', { name: 'Play a part at its own speed' }));
    expect(saved().customization.animations).toEqual([ownRow({ timing: 'own_speed' })]);
  });

  it('greys out the hero’s own animations when its skeleton lacks the body, naming the hero once, and they cannot be chosen', async () => {
    const why = `${TAKEN_OWN_BODY_NOT_CARRIED} (Sample has no pelvis, spine_1, spine_2).`;
    native.takenClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null, own_refusal: why }));
    await open(<Page initial={withRows([])}/>);
    fireEvent.click(rowButton(/Dash ground/));
    fireEvent.click(routeButton('A game animation'));
    fireEvent.click(await within(card()).findByRole('button', { name: 'Hero' }));
    const own = within(card()).getByRole('option', { name: 'Sample’s own' });
    expect(own).toHaveAttribute('aria-disabled', 'true');
    expect(own).toHaveTextContent(why);
    expect(own.textContent!.split('Sample has no')).toHaveLength(2);
    fireEvent.click(own);
    fireEvent.keyDown(own, { key: 'Enter' });
    expect(native.takenClipSources).not.toHaveBeenCalled();
    expect(picker('Hero')).toHaveTextContent('Choose a hero…');
    // Another hero is still offered.
    fireEvent.click(await within(card()).findByRole('option', { name: 'Other' }));
    await waitFor(() => expect(native.takenClipSources).toHaveBeenCalledWith(expect.anything(), target('dash_ground'), OTHER));
    expect(events).toEqual([]);
  });

  it('a saved own row on a hero whose own animations cannot be carried still shows, with Remove', async () => {
    native.takenClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null, own_refusal: `${TAKEN_OWN_BODY_NOT_CARRIED} (Sample has no pelvis).` }));
    native.takenClipReport.mockRejectedValue(new Error(`Integrity check failed: ${TAKEN_OWN_BODY_NOT_CARRIED} (Sample has no pelvis).`));
    await open(<Page initial={withRows([ownRow()])}/>);
    expect(await within(card()).findByRole('button', { name: 'Remove' })).toBeInTheDocument();
    expect(picker('Hero')).toHaveTextContent('Sample’s own');
    fireEvent.click(within(card()).getByRole('button', { name: 'Remove' }));
    await waitFor(() => expect(saved().customization.animations).toEqual([]));
  });

  it('an own row saved with the compiled model is rewritten when the same animation is chosen again', async () => {
    native.takenClipReport.mockResolvedValue(OWN_REPORT);
    await open(<Page initial={withRows([ownRow({}, HERO)])}/>);
    await within(card()).findByRole('list', { name: 'What you get' });
    await waitFor(() => expect(picker('Animation')).not.toBeDisabled());
    await chooseAnimation('Melee hit');
    expect(events).toEqual(['write']);
    expect(saved().customization.animations).toEqual([ownRow()]);
  });
});

describe('A game animation on a menu screen', () => {
  const group = (name: string) => within(card()).queryByRole('group', { name });
  const offered = (extra: Record<string, unknown>) => native.takenClipCheck.mockImplementation(async (_p: Project, t: string) => ({ target: t, refusal: null, ...extra }));
  const takenNow = () => saved().customization.animations?.[0].taken as unknown as Record<string, unknown>;
  const FIT = 'Fit it to this animation’s length', PART = 'Play a part at its own speed';
  /** The choices of "How it plays" by their accessible names (the pressed one also holds its sentence). */
  const ways = () => within(group('How it plays')!).getAllByRole('button').map(b => b.getAttribute('aria-label'));
  const way = (name: string) => within(group('How it plays')!).getByRole('button', { name });

  it('offers no way to play while the app offers none, as today', async () => {
    await open(<Page initial={withRows([takenRow()])}/>);
    await within(card()).findByRole('list', { name: 'What you get' });
    // Only the two ways of the game's length: no way of its own length, no captions, no turn.
    expect(ways()).toEqual([FIT, PART]);
    expect(way(FIT)).toHaveAttribute('aria-pressed', 'true');
    expect(card()).not.toHaveTextContent('As the game plays it');
    expect(card()).not.toHaveTextContent('At its own length');
    expect(group('Turn')).toBeNull();
    expect(group('Timing')).toBeNull();
  });

  it('offers the ways of the clip’s places, one step each; holding shows the moment, and the turn when it is offered', async () => {
    offered({ places: ['hover'], ways: ['once', 'hold'], turn: true });
    await open(<Page initial={withRows([takenRow()])}/>);
    await within(card()).findByRole('list', { name: 'What you get' });
    expect(ways()).toEqual([FIT, PART, 'Play once, then stop at the end', 'Hold one moment']);
    expect(way(FIT)).toHaveAttribute('aria-pressed', 'true');
    for (const name of [PART, 'Play once, then stop at the end', 'Hold one moment']) expect(way(name)).toHaveAttribute('aria-pressed', 'false');
    // The places above the list, and a caption over each half of it.
    expect(card().querySelector('.clip-sect')).toHaveTextContent('While the hero is hovered on the hero selection screen');
    expect(group('How it plays')).toHaveTextContent('As the game plays it (1.03 s)');
    await waitFor(() => expect(group('How it plays')).toHaveTextContent('At its own length (1.53 s), on the menu screens'));
    expect(group('Turn')).toBeNull();
    events.length = 0;
    fireEvent.click(way('Hold one moment'));
    expect(events).toEqual(['write']);
    expect(takenNow()).toEqual({ hero: OTHER, clip: theirs('dash_ground'), timing: 'stretched', arms: 'source', way: 'hold', hold_seconds: 0 });
    // Holding is the one pressed choice now, with its sentence; the ways of the game's length are not.
    expect(way('Hold one moment')).toHaveAttribute('aria-pressed', 'true');
    expect(way('Hold one moment')).toHaveTextContent('One moment of the animation is held still.');
    expect(way('Hold one moment')).toHaveAccessibleDescription(/^One moment of the animation is held still\./);
    expect(way(FIT)).toHaveAccessibleDescription('');
    expect(way(FIT)).toHaveAttribute('aria-pressed', 'false');
    // The ways that are not chosen say what choosing them would do, not what the report of the chosen one holds.
    await waitFor(() => expect(way(FIT)).toHaveTextContent('All 1.53 s in Sample’s 1.03 s: 1.5 times faster.'));
    expect(way(PART)).toHaveTextContent('0.00 s to 1.03 s of its 1.53 s, at its own speed.');
    expect(way(PART)).toHaveAttribute('aria-pressed', 'false');
    // The moment: written once, when the slider is let go.
    const slider = within(way('Hold one moment').closest('.taken-way') as HTMLElement).getByRole('slider', { name: 'The moment held (seconds)' });
    // Never past the animation's end: the last whole millisecond inside it (1.5333 s long).
    expect(slider).toHaveAttribute('max', '1.533');
    fireEvent.change(slider, { target: { value: '0.5' } });
    expect(takenNow().hold_seconds).toBe(0);
    fireEvent.pointerUp(slider);
    expect(takenNow().hold_seconds).toBe(0.5);
    expect(card()).toHaveTextContent('0.50 s of 1.53 s');
    // The turn: as the animation is made first.
    const turn = group('Turn')!;
    expect(within(turn).getAllByRole('button').map(b => b.textContent)).toEqual(['As the animation is made', 'Towards the camera']);
    expect(within(turn).getByRole('button', { name: 'As the animation is made' })).toHaveAttribute('aria-pressed', 'true');
    events.length = 0;
    fireEvent.click(within(turn).getByRole('button', { name: 'Towards the camera' }));
    expect(events).toEqual(['write']);
    expect(takenNow()).toMatchObject({ way: 'hold', hold_seconds: 0.5, turn: 'camera' });
    // Back to the game's length: no way, no moment, no turn, in one step.
    events.length = 0;
    fireEvent.click(way(FIT));
    expect(events).toEqual(['write']);
    expect(takenNow()).toEqual({ hero: OTHER, clip: theirs('dash_ground'), timing: 'stretched', arms: 'source' });
    expect(way(FIT)).toHaveAttribute('aria-pressed', 'true');
    expect(way('Hold one moment')).toHaveAttribute('aria-pressed', 'false');
    expect(within(card()).queryByRole('slider', { name: 'The moment held (seconds)' })).toBeNull();
    expect(group('Turn')).toBeNull();
  });

  it.each([
    [PART, { timing: 'own_speed', start_seconds: 0.333 }, true, 32],
    [PART, { timing: 'own_speed', start_seconds: 0.333 }, false, 32],
    [PART, { timing: 'own_speed' }, true, 32],
    [FIT, {}, true, 32],
    [FIT, {}, false, 32],
    ['Play once, then stop at the end', { way: 'once', turn: 'camera' }, true, 32],
    ['Hold one moment', { way: 'hold', hold_seconds: 0.333 }, true, 32],
    ['Loop', { way: 'loop' }, true, 32],
    ['As the game plays it', {}, true, 1],
  ])('a way that is chosen already changes nothing when it is pressed again: %s, %o (length known: %s, frames %i)', async (name, taken, known, frames) => {
    if (frames === 1) native.motionCatalog.mockImplementation(async () => ({ hero_path: HERO, animations: [clip('dash_ground', { frames: 1, duration: 0 }), ...ENTRIES.slice(1)] }));
    offered({ places: ['hover'], ways: ['loop', 'once', 'hold'], turn: true });
    if (!known) for (const read of [native.takenClipReport, native.takenClipSources]) read.mockImplementation(() => new Promise(() => undefined));
    // (`withTaken`: the keys in the order of a saved file.)
    await open(<Page initial={withRows([withTaken(takenRow(taken), {})])}/>);
    await waitFor(() => expect(group('How it plays')).not.toBeNull());
    if (known) await within(card()).findByRole('list', { name: 'What you get' });
    expect(way(name)).toHaveAttribute('aria-pressed', 'true');
    const before = saved(); events.length = 0;
    fireEvent.click(way(name));
    expect(saved()).toEqual(before);
    expect(events).toEqual([]);
    expect(history.nextUndo()).toBeFalsy();
  });

  it('moves the moment held only once the animation’s length is known', async () => {
    offered({ places: ['hover'], ways: ['once', 'hold'] });
    let list = (_: TakenSources) => {};
    native.takenClipSources.mockImplementation(() => new Promise(done => { list = done; }));
    native.takenClipReport.mockImplementation(() => new Promise<TakenReport>(() => undefined));
    await open(<Page initial={withRows([takenRow({ way: 'hold', hold_seconds: 0.2 })])}/>);
    const slider = await within(card()).findByRole('slider', { name: 'The moment held (seconds)' });
    expect(slider).toBeDisabled();
    expect(slider).toHaveValue('0.2');
    await act(async () => { list(SOURCES); });
    expect(slider).toBeEnabled();
    expect(slider).toHaveValue('0.2');
    expect(slider).toHaveAttribute('max', '1.533');
  });

  it('keeps the keyboard on the moment held: one write a step, one a drag, and it follows an undo', async () => {
    offered({ places: ['hover'], ways: ['once', 'hold'] });
    await open(<Page initial={withRows([takenRow({ way: 'hold', hold_seconds: 0 })])}/>);
    await within(card()).findByRole('list', { name: 'What you get' });
    const slider = within(card()).getByRole('slider', { name: 'The moment held (seconds)' });
    slider.focus(); events.length = 0;
    for (const at of [0.01, 0.02, 0.03]) {
      fireEvent.keyDown(slider, { key: 'ArrowRight' });
      fireEvent.change(slider, { target: { value: String(at) } });
      fireEvent.keyUp(slider, { key: 'ArrowRight' });
      expect(slider).toHaveFocus();
      expect(takenNow().hold_seconds).toBe(at);
    }
    expect(events).toEqual(['write', 'write', 'write']);
    fireEvent.click(screen.getByRole('button', { name: 'Test undo' }));
    // The history takes quick steps together: the slider shows whatever moment is saved now.
    expect(takenNow().hold_seconds).toBe(0);
    expect(slider).toHaveValue('0');
    // The animation's length comes from the list of animations, which arrives on its own.
    await waitFor(() => expect(card()).toHaveTextContent('0.00 s of 1.53 s'));
    events.length = 0;
    for (const at of [0.2, 0.3, 0.4]) fireEvent.change(slider, { target: { value: String(at) } });
    expect(events).toEqual([]);
    fireEvent.pointerUp(slider);
    fireEvent.blur(slider);
    expect(events).toEqual(['write']);
    expect(takenNow().hold_seconds).toBe(0.4);
  });

  it('keeps the keyboard on the start of the part after Enter, writes it as typed and once, and follows an undo', async () => {
    await open(<Page initial={withRows([takenRow({ timing: 'own_speed' })])}/>);
    await within(card()).findByRole('list', { name: 'What you get' });
    const field = within(card()).getByRole('spinbutton', { name: 'Where the part starts (seconds)' });
    field.focus(); events.length = 0;
    fireEvent.change(field, { target: { value: '0.123' } });
    fireEvent.keyDown(field, { key: 'Enter' });
    expect(field).toHaveFocus();
    expect(field).toHaveValue(0.12);
    // Leaving the field afterwards does not write the shown, shorter number.
    fireEvent.blur(field);
    expect(events).toEqual(['write']);
    expect(takenNow().start_seconds).toBe(0.123);
    fireEvent.click(screen.getByRole('button', { name: 'Test undo' }));
    expect(field).toHaveValue(0);
  });

  it('gives the list of bones back open after a choice that was refused', async () => {
    await open(<Page initial={withRows([takenRow()])}/>);
    const bones = () => card().querySelector<HTMLDetailsElement>('.taken-bones details');
    await waitFor(() => expect(bones()).not.toBeNull());
    expect(bones()!.open).toBe(false);
    await openFold(bones()!);
    native.takenClipReport.mockRejectedValueOnce({ message: 'It starts too late.' });
    fireEvent.click(way(PART));
    await within(card()).findByText('It starts too late.');
    expect(bones()).toBeNull();
    fireEvent.click(way(FIT));
    await waitFor(() => expect(bones()).not.toBeNull());
    expect(bones()!.open).toBe(true);
  });

  it('gives the other hero’s menu scene as the reason for high feet only for an animation of its menu screens', async () => {
    native.takenClipReport.mockResolvedValue({ ...REPORT, made: { ...MADE, held_pose: { moved_inches: [0, 0, 0], head_bone: 'head', feet_inches: 20 } } });
    const plain = 'The feet end 20 in above where Sample’s own pose has them: the pose may look seated or floating', scene = ', because Other’s own menu scene has something to sit or stand on';
    const feet = () => card().querySelector('.taken-note.warn .made-text')?.textContent;
    const first = await open(<Page initial={withRows([takenRow()])}/>);
    await waitFor(() => expect(picker('Animation')).toHaveTextContent('Dash ground'));
    await waitFor(() => expect(feet()).toBe(plain));
    first.unmount(); forgetTakenState();
    native.takenClipSources.mockResolvedValue({ ...SOURCES, clips: SOURCES.clips.map(c => (c.rank === 0 ? { ...c, menu_screen: 'held' as const } : c)) });
    await open(<Page initial={withRows([takenRow()])}/>);
    await waitFor(() => expect(feet()).toBe(plain + scene));
  });

  it('offers no turn where the app offers none', async () => {
    offered({ places: ['hover'], ways: ['once', 'hold'] });
    await open(<Page initial={withRows([takenRow({ way: 'once' })])}/>);
    await within(card()).findByRole('list', { name: 'What you get' });
    expect(within(group('How it plays')!).getByRole('button', { name: 'Play once, then stop at the end' })).toHaveAttribute('aria-pressed', 'true');
    expect(group('Turn')).toBeNull();
  });

  it('a saved way and turn the app does not offer (refused at build) can always be taken back', async () => {
    // As today: the check offers nothing, the saved row asks for both (its build stops with TAKEN_TURN_OFF).
    expect(TAKEN_TURN_OFF).toMatch(/As the animation is made/);
    await open(<Page initial={withRows([takenRow({ way: 'hold', hold_seconds: 0.5, turn: 'camera' })])}/>);
    await within(card()).findByRole('group', { name: 'Arms and hands' });
    fireEvent.click(within(group('Turn')!).getByRole('button', { name: 'As the animation is made' }));
    expect(takenNow()).toEqual({ hero: OTHER, clip: theirs('dash_ground'), timing: 'stretched', arms: 'source', way: 'hold', hold_seconds: 0.5 });
    expect(group('Turn')).toBeNull();
    // The saved way is not offered, so it is not listed: neither way of the game's length is pressed, and either takes it back.
    expect(ways()).toEqual([FIT, PART]);
    expect(way(FIT)).toHaveAttribute('aria-pressed', 'false');
    expect(way(PART)).toHaveAttribute('aria-pressed', 'false');
    fireEvent.click(way(FIT));
    expect(takenNow()).toEqual({ hero: OTHER, clip: theirs('dash_ground'), timing: 'stretched', arms: 'source' });
    expect(way(FIT)).toHaveAttribute('aria-pressed', 'true');
    // With no way saved nor offered, the captions of the ways go.
    expect(group('How it plays')).not.toHaveTextContent('As the game plays it');
    expect(group('How it plays')).not.toHaveTextContent('At its own length');
  });

  it('a way shows the strip of the whole animation with the game’s length marked and the game’s limits', async () => {
    offered({ places: ['hover'], ways: ['once', 'hold'] });
    await open(<Page initial={withRows([takenRow({ way: 'once' })])}/>);
    await within(card()).findByRole('list', { name: 'What you get' });
    // The strip needs the chosen animation's length, which arrives on its own (the list of animations): wait for it.
    const strip = await within(card()).findByRole('slider', { name: 'Where in the animation (seconds)' });
    expect(strip).toHaveAttribute('max', '1.5333');
    expect(card()).toHaveTextContent('own ends at');
    expect(card()).toHaveTextContent('While the hero is hovered the game plays it once and keeps the last pose: it never loops there.');
    expect(card()).toHaveTextContent('In a match nothing plays longer or shorter: there the game moves on when an animation ends.');
  });

  it('offers Play once and Loop on a pose of one frame, after the game’s way', async () => {
    native.motionCatalog.mockImplementation(async () => ({ hero_path: HERO, animations: [clip('dash_ground', { frames: 1, duration: 0, menu_places: ['hover'] } as Partial<AnimationEntry>), ...ENTRIES.slice(1)] }));
    offered({ places: ['hover'], ways: ['loop', 'once', 'hold'] });
    await open(<Page initial={withRows([takenRow()])}/>);
    await within(card()).findByRole('list', { name: 'What you get' });
    // A pose of one frame has no length to fit or part to play: the game's way, then the offered ones.
    expect(ways()).toEqual(['As the game plays it', 'Play once, then stop at the end', 'Loop', 'Hold one moment']);
    expect(way('As the game plays it')).toHaveAttribute('aria-pressed', 'true');
    expect(way('As the game plays it')).toHaveTextContent('Sample’s menu pose is a single frame: the game holds it, so it shows the last pose of Other’s animation. There is no timing to choose.');
    expect(card()).not.toHaveTextContent('cannot play on it once or in a loop');
  });

  it('a loop chosen on a pose of one frame shows the whole animation on its strip', async () => {
    native.motionCatalog.mockImplementation(async () => ({ hero_path: HERO, animations: [clip('dash_ground', { frames: 1, duration: 0, menu_places: ['hover'] } as Partial<AnimationEntry>), ...ENTRIES.slice(1)] }));
    offered({ places: ['hover'], ways: ['loop', 'once', 'hold'] });
    await open(<Page initial={withRows([takenRow({ way: 'loop' })])}/>);
    await within(card()).findByRole('list', { name: 'What you get' });
    expect(way('Loop')).toHaveAttribute('aria-pressed', 'true');
    expect(way('As the game plays it')).toHaveAttribute('aria-pressed', 'false');
    const strip = await within(card()).findByRole('slider', { name: 'Where in the animation (seconds)' });
    expect(strip).toHaveAttribute('max', '1.5333');
    expect(card().textContent).not.toMatch(/NaN|Infinity/);
  });

  it('says why no way is offered for an animation of the shop that also plays at the pick', async () => {
    native.motionCatalog.mockImplementation(async () => ({ hero_path: HERO, animations: [clip('dash_ground', { menu_places: ['click', 'shop'] } as Partial<AnimationEntry>), ...ENTRIES.slice(1)] }));
    await open(<Page initial={withRows([takenRow()])}/>);
    await within(card()).findByRole('list', { name: 'What you get' });
    // No way of its own length is listed: only the ways of the game's length, with the reason.
    expect(ways()).toEqual([FIT, PART]);
    expect(way(FIT)).toHaveAttribute('aria-pressed', 'true');
    expect(card()).not.toHaveTextContent('At its own length');
    expect(card()).toHaveTextContent('The moment the hero is picked · In the shop during a match');
    expect(card()).toHaveTextContent(NO_SHARED_WAY);
  });

  it('says nothing of the ways for a clip off the menu screens', async () => {
    await open(<Page initial={withRows([takenRow()])}/>);
    await within(card()).findByRole('list', { name: 'What you get' });
    expect(card()).not.toHaveTextContent(NO_SHARED_WAY);
  });

  it('the shop offers its loop', async () => {
    offered({ places: ['shop'], ways: ['loop'] });
    await open(<Page initial={withRows([takenRow()])}/>);
    await within(card()).findByRole('list', { name: 'What you get' });
    expect(ways()).toEqual([FIT, PART, 'Loop']);
    expect(way(FIT)).toHaveAttribute('aria-pressed', 'true');
    expect(card()).toHaveTextContent('In the shop during a match');
    fireEvent.click(way('Loop'));
    expect(takenNow()).toEqual({ hero: OTHER, clip: theirs('dash_ground'), timing: 'stretched', arms: 'source', way: 'loop' });
    expect(way('Loop')).toHaveAttribute('aria-pressed', 'true');
    expect(way('Loop')).toHaveTextContent('The whole animation, again and again.');
    // Played whole at its own length, the timing is no longer the hero's: the chip says sounds and effects only.
    const gets = await within(card()).findByRole('list', { name: 'What you get' });
    await waitFor(() => expect(gets).toHaveTextContent('Sounds and effects stay Sample’s'));
    expect(gets).not.toHaveTextContent('Timing, sounds and effects stay Sample’s');
    // No turn in the shop: the check offers it only where the hero is hovered.
    expect(group('Turn')).toBeNull();
  });

  it('where the check offers a loop for the hovered hero, the strip says what the mod carries for it and the turn stays', async () => {
    offered({ places: ['hover'], ways: ['loop', 'once', 'hold'], turn: true });
    await open(<Page initial={withRows([takenRow({ way: 'once', turn: 'camera' })])}/>);
    await within(card()).findByRole('list', { name: 'What you get' });
    expect(ways()).toEqual([FIT, PART, 'Play once, then stop at the end', 'Loop', 'Hold one moment']);
    expect(way('Play once, then stop at the end')).toHaveAttribute('aria-pressed', 'true');
    expect(way('Play once, then stop at the end')).toHaveTextContent('The whole animation, then the last pose stays.');
    // The strip needs the chosen animation's length, which arrives on its own: wait for it. It sits in the chosen way's box.
    const strip = await within(card()).findByRole('slider', { name: 'Where in the animation (seconds)' });
    expect(way('Play once, then stop at the end').closest('.taken-way')).toContainElement(strip);
    expect(card()).toHaveTextContent(/never loops there/);
    fireEvent.click(way('Loop'));
    expect(takenNow()).toEqual({ hero: OTHER, clip: theirs('dash_ground'), timing: 'stretched', arms: 'source', way: 'loop', turn: 'camera' });
    expect(way('Loop').closest('.taken-way')).toContainElement(await within(card()).findByRole('slider', { name: 'Where in the animation (seconds)' }));
    expect(card()).toHaveTextContent('While the hero is hovered it plays again and again. For that the mod carries a copy of this hero’s menu file from the game: if a game update changes that file, build the mod again.');
    expect(card()).not.toHaveTextContent(/never loops there/);
    expect(within(group('Turn')!).getByRole('button', { name: 'Towards the camera' })).toHaveAttribute('aria-pressed', 'true');
  });
});

describe('The strip of a menu animation (layout A)', () => {
  it('draws the whole animation, the game’s length and the held moment, and scrubs the player', async () => {
    const { MenuStrip } = await import('./MenuStrip');
    const scrub = vi.fn();
    render(<MenuStrip length={4.2} game={0.23} held={2.6} hero="Hero" places={['hover']} scrub={scrub}/>);
    expect(screen.getByText('Hero’s own ends at 0.23 s')).toBeInTheDocument();
    expect(screen.getByText('4.20 s')).toBeInTheDocument();
    expect(document.querySelector('.menu-strip-game')).toHaveStyle({ left: `${0.23 / 4.2 * 100}%` });
    expect(document.querySelector('.menu-strip-held')).toHaveStyle({ left: `${2.6 / 4.2 * 100}%` });
    fireEvent.change(screen.getByRole('slider', { name: 'Where in the animation (seconds)' }), { target: { value: '1.5' } });
    expect(scrub).toHaveBeenCalledWith(1.5);
    expect(screen.getByText('1.50 s')).toBeInTheDocument();
  });

  it('says a held moment stays while the hero is hovered, not the last pose', async () => {
    const { MenuStrip } = await import('./MenuStrip');
    render(<MenuStrip length={5.13} game={0} held={2.5} hero="Hero" places={['hover']}/>);
    expect(screen.getByText('While the hero is hovered the game holds the pose at 2.50 s: it never loops there.')).toBeInTheDocument();
    expect(screen.queryByText(/keeps the last pose/)).toBeNull();
  });

  it('says what the game cannot do at each place, in the page’s own words', async () => {
    const { MenuStrip } = await import('./MenuStrip');
    render(<MenuStrip length={6} game={4} held={null} hero="Hero" places={['shop']}/>);
    expect(screen.getByText('The shop repeats the animation by itself, so playing once cannot be promised there.')).toBeInTheDocument();
    expect(screen.getByText('In a match nothing plays longer or shorter: there the game moves on when an animation ends.')).toBeInTheDocument();
    expect(document.querySelector('.menu-strip-held')).toBeNull();
    expect(screen.queryByText(/never loops there/)).toBeNull();
  });

  it('says a loop repeats while the hero is hovered, and that the mod carries the hero’s menu file for it', async () => {
    const { MenuStrip } = await import('./MenuStrip');
    render(<MenuStrip length={5.5} game={0.33} held={null} repeats hero="Hero" places={['hover']}/>);
    expect(screen.getByText(/While the hero is hovered it plays again and again\. For that the mod carries a copy of this hero’s menu file from the game/)).toBeInTheDocument();
    expect(screen.queryByText(/never loops there/)).toBeNull();
    // A shop loop says nothing of it.
    render(<MenuStrip length={6} game={4} held={null} repeats hero="Hero" places={['shop']}/>);
    expect(screen.getAllByText(/again and again/)).toHaveLength(1);
  });

  it('says of a loop hovered and picked that it repeats while hovered and plays once at the pick', async () => {
    const { MenuStrip } = await import('./MenuStrip');
    render(<MenuStrip length={5.5} game={0.33} held={null} repeats hero="Hero" places={['hover', 'click']}/>);
    expect(screen.getByText(/While the hero is hovered it plays again and again/)).toBeInTheDocument();
    expect(screen.getByText('At the pick it plays once, then the game’s own animation goes on.')).toBeInTheDocument();
    expect(screen.queryByText(/never loops there/)).toBeNull();
  });
});

describe.each(FAILURES)('a failure whose help %s', (_, page, there) => {
  const go = vi.fn();
  const press = (button: HTMLElement | null) => { go.mockClear(); if (button) { fireEvent.click(button); expect(go).toHaveBeenCalledTimes(1); } };
  const show = (rows: ResourceReplacement[]) => open(<SettingsDoor value={go}><Page initial={withRows(rows)}/></SettingsDoor>);
  it('has Settings beside Try again, or not, at the check of the clip', async () => {
    native.takenClipCheck.mockRejectedValue(archiveUnread(page));
    await show([takenRow()]);
    const line = await within(card()).findByText(`Whether this clip can be replaced with a game animation could not be checked here: ${ARCHIVE}`);
    press(expectBeside(line.closest<HTMLElement>('.made-panel')!, there));
  });
  it('has it, or not, at the animations of the chosen hero', async () => {
    native.takenClipSources.mockRejectedValue(archiveUnread(page));
    await show([]); fireEvent.click(rowButton(/Dash ground/)); fireEvent.click(routeButton('A game animation'));
    fireEvent.click(await within(card()).findByRole('button', { name: 'Hero' })); fireEvent.click(await within(card()).findByRole('option', { name: 'Other' }));
    press(expectBeside((await within(card()).findByText(ARCHIVE)).parentElement!, there));
  });
  it('has it, or not, at the list of the heroes', async () => {
    native.takenClipHeroes.mockRejectedValue(archiveUnread(page));
    await show([]); fireEvent.click(rowButton(/Dash ground/)); fireEvent.click(routeButton('A game animation'));
    press(expectBeside((await within(card()).findByText(new RegExp(ARCHIVE))).closest<HTMLElement>('.taken-set')!, there));
  });
});
