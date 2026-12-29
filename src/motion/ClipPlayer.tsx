// i18n-area: motion
import { lazy, Suspense, useEffect, useRef, useState } from 'react';
import { shownClipName } from './clipNameTexts';
import { tc, tp, useT } from '../i18n';
import { shownHero } from '../i18n/gameNames';
import { nameList, sentences } from '../build/words';
import { api } from '../api';
import { isFileGone } from '../extras/goneFiles';
import type { Project } from '../models';
import type { PreviewScene } from '../preview/packet';
import { useAutoLoad } from '../preview/autoLoad';
import { StudioView } from '../studio/Studio';
import { Explain, useExplanations } from '../studio/Explanations';
import type { AnimationEntry } from '../components/AssetCatalog';
import { decodeClipPacket, readout, shownLength } from './clipPacket';
import { isDropped, isReplaced, queueReason } from './madeQueue';
import type { PlayerClock } from './ClipViewport';
import type { ClipMark, ClipPacket } from './motionTypes';
import type { SelectView } from './selectView';
const ClipViewport = lazy(() => import('./ClipViewport'));

export type PlayMode = 'game' | 'yours' | 'both';
/** The packet of a clip made from the user's animation, and the key that names what it depends on. */
export interface MadePreview { key: string; fetch: () => Promise<ArrayBuffer>;
  /** For a clip taken from another hero: that hero's name ("Yours" then plays it; the notes name it). */
  from?: string }
const SPEEDS: readonly [number, string][] = [[1, '1×'], [.5, '½×'], [.25, '¼×']];
/** Event kinds marked on the time bar (tags and transition rules are graph details). */
const MARKED = new Set(['sound', 'foot', 'effect', 'game']);

/** Decoded packets of this session, newest last (a few clips, so going back is instant). */
const kept = new Map<string, Promise<ClipPacket>>();
const KEEP = 8;
// A file may be saved again under the same name in another program: what was read of the user's files is not kept over that.
if (typeof window !== 'undefined') window.addEventListener('focus', () => { for (const key of [...kept.keys()]) if (key.includes('|yours|')) kept.delete(key); });
const samePacket = (a: ClipPacket, b: ClipPacket) => a.data.length === b.data.length && JSON.stringify(a.header) === JSON.stringify(b.header) && a.data.every((value, i) => Object.is(value, b.data[i]));
function packet(project: Project, target: string, which: 'game' | 'yours', source: string): Promise<ClipPacket> {
  const key = `${project.dmx}|${target}|${which}|${source}`;
  const held = kept.get(key);
  if (held) { kept.delete(key); kept.set(key, held); return held; }
  const loading = api.clipPreview(project, target, which, which === 'yours' ? source : undefined).then(decodeClipPacket);
  kept.set(key, loading);
  loading.catch(() => { if (kept.get(key) === loading) kept.delete(key); });
  while (kept.size > KEEP) kept.delete(kept.keys().next().value as string);
  return loading;
}
/** Forget kept packets (tests). */
export function forgetClipPackets() { kept.clear(); }

/** The packets last shown (kept on screen while the next clip loads, so the 3D view stays mounted). */
type Shown = {key: string; mode: PlayMode; game: ClipPacket | null; yours: ClipPacket | null};
type Request = {key: string; loading: boolean; error: unknown};

/** The selected clip played on the prepared character: the game's clip, yours, or both (yours in
 * full, the game's as a see-through figure, in step). The character loads on a click (or by
 * itself with Settings → Load 3D previews automatically); a clip's packet loads when the clip is
 * selected and the character is shown, the newest request winning. This card never remounts when
 * the selection changes: only what it shows does. */
export function ClipPlayer({project, entry, source, made = null, preview, load, autoLoad, previewCurrent = true, busy, seekTo, selectClip = false, selectView = null}: {
  project: Project; entry: AnimationEntry | null; /** The saved replacement's file, when there is one. */source: string;
  /** Filled with a function that stops the player at a second of the replacement (a card's strip scrubs it). */
  seekTo?: { current: ((seconds: number) => void) | null };
  /** A clip made from the user's animation: its packet (`madeClipPreview`, asked one at a time) and
   * what it depends on. "Your animation" then plays it instead of the saved file. */
  made?: MadePreview | null;
  preview: PreviewScene | null; load?: () => void; autoLoad?: () => Promise<boolean>; previewCurrent?: boolean; busy: boolean;
  /** The game plays this clip on the hero selection screen: the player offers that screen's point of view. */
  selectClip?: boolean; /** That screen's camera for this hero, when the game's files give one. */selectView?: SelectView | null;
}) {
  const t = useT();
  const [level] = useExplanations();
  const [mode, setMode] = useState<PlayMode>('game');
  // The point of view: turned freely, or the hero selection screen's own (kept while other clips of that screen are chosen).
  const [gameViewOn, setGameViewOn] = useState(false);
  const gameView = selectClip && gameViewOn ? selectView : null;
  const [playing, setPlaying] = useState(true), [speed, setSpeed] = useState(1), [loop, setLoop] = useState(true);
  const hasYours = Boolean(source || made);
  const shownMode: PlayMode = hasYours ? mode : 'game';
  // The user's own file (a clip's, or the animation a clip is made from) is not there now (the page asks): it is not asked
  // for, the game's clip plays with that reason, and yours by itself once the file is back.
  const gone = shownMode !== 'game' && isFileGone(source);
  const playMode: PlayMode = gone ? 'game' : shownMode;
  const wantGame = playMode !== 'yours', wantYours = playMode !== 'game';
  const key = entry && preview && previewCurrent ? `${project.dmx}|${entry.target}|${playMode}|${made ? `made:${made.key}` : source}` : '';
  const [shown, setShown] = useState<Shown | null>(null);
  const [request, setRequest] = useState<Request>({key: '', loading: false, error: null});
  const [attempt, setAttempt] = useState(0);
  const latest = useRef(0);
  useEffect(() => {
    if (!key || !entry) return;
    const asking = ++latest.current, mode = playMode;
    setRequest({key, loading: true, error: null});
    const asked = {...project};
    const yours = !wantYours ? null : made ? made.fetch().then(decodeClipPacket) : packet(asked, entry.target, 'yours', source);
    Promise.all([wantGame ? packet(asked, entry.target, 'game', '') : null, yours])
      .then(([game, yours]) => { if (asking === latest.current) { setShown({key, mode, game, yours}); setRequest({key, loading: false, error: null}); } })
      .catch(error => { if (asking === latest.current && !isDropped(error)) setRequest({key, loading: false, error: error ?? ''}); });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the key holds what the packets depend on
  }, [key, attempt]);
  // The window is back: the file on screen is read again. The clip shown stays, with its view, unless the file holds another one now.
  const readAgain = useRef(() => {});
  readAgain.current = () => {
    if (!entry || made || !wantYours || shown?.key !== key) return;
    const asking = latest.current;
    packet({...project}, entry.target, 'yours', source).then(yours => {
      if (asking === latest.current) setShown(now => now?.key === key && now.yours && !samePacket(now.yours, yours) ? {...now, yours} : now);
    }, () => undefined);
  };
  useEffect(() => {
    const back = () => readAgain.current();
    window.addEventListener('focus', back);
    return () => window.removeEventListener('focus', back);
  }, []);
  // Load 3D previews automatically: the character once per prepared model while this page is shown.
  useAutoLoad({on: Boolean(autoLoad), key: project.dmx && (!preview || !previewCurrent) ? `dmx:${project.dmx}` : null, busy, load: () => autoLoad?.() ?? false});
  const visible = key ? shown : null;
  const main = visible ? (visible.mode === 'game' ? visible.game : visible.yours) : null;
  const ghost = visible?.mode === 'both' ? visible.game : null;
  const pending = request.key === key && request.loading && visible?.key !== key;
  // What could not be read covers the view (nothing plays then). A file that is gone does not: the game's clip plays, and
  // the reason stands between the player's head and the view, in sight beside the button that was pressed.
  const failed = request.key === key && request.error !== null ? queueReason(request.error) : null;
  const again = failed && isReplaced(request.error) && <button type="button" className="studio-action-box" onClick={() => setAttempt(value => value + 1)}>{t('Try again')}</button>;
  const clip = main?.header.clips[0] ?? null;
  // The shared clock: the render loop moves it; the controls read it without a React render per frame.
  const clock = useRef<PlayerClock>({time: 0, length: 0, playing: true, speed: 1, loop: true, dirty: true});
  clock.current.playing = playing; clock.current.speed = speed; clock.current.loop = loop;
  clock.current.ended = () => setPlaying(false);
  const length = clip ? shownLength(clip) : 0;
  useEffect(() => { clock.current.length = length; clock.current.time = Math.min(clock.current.time, length); clock.current.dirty = true; }, [length]);
  useEffect(() => { clock.current.time = 0; clock.current.dirty = true; }, [entry?.target]);
  const bar = useRef<HTMLInputElement>(null), text = useRef<HTMLSpanElement>(null);
  clock.current.tick = () => {
    if (!clip) return;
    if (bar.current) bar.current.value = String(length ? clock.current.time / length * 1000 : 0);
    if (text.current) text.current.textContent = readout(clip, clock.current.time);
  };
  useEffect(() => { clock.current.tick?.(); });
  function seek(value: number) { clock.current.time = value / 1000 * length; clock.current.dirty = true; clock.current.tick?.(); }
  // A card's strip: show the replacement, stopped at that second.
  if (seekTo) seekTo.current = (seconds: number) => {
    if (hasYours && mode === 'game') setMode('yours');
    setPlaying(false);
    clock.current.time = Math.max(0, Math.min(seconds, length || seconds)); clock.current.dirty = true; clock.current.tick?.();
  };
  function toggle() {
    if (!playing && clock.current.time >= length && length > 0) clock.current.time = 0;
    setPlaying(!playing);
  }
  const marks: ClipMark[] = (clip?.marks ?? []).filter(m => MARKED.has(m.kind));
  const words = [...new Set(marks.map(m => m.word.toLowerCase()))];
  const switcher = <span className="studio-view-group" role="group" aria-label={t('Clip to play')}>
    {([['game', t('The game’s clip')], ['yours', made?.from !== undefined ? tc('clip to play', 'Yours') : made ? t('Your animation') : t('Your clip')], ['both', t('Both')]] as const).map(([id, label]) =>
      <button key={id} type="button" aria-pressed={shownMode === id} disabled={id !== 'game' && !hasYours} title={id !== 'game' && !hasYours ? t('Choose your replacement first') : undefined} onClick={() => setMode(id)}>{label}</button>)}
  </span>;
  const viewer = selectClip && <span className="studio-view-group" role="group" aria-label={t('Point of view')}>
    <button type="button" aria-pressed={!gameView} onClick={() => setGameViewOn(false)}>{t('Free view')}</button>
    <button type="button" aria-pressed={Boolean(gameView)} disabled={!selectView} title={selectView ? t('See the hero as the hero selection screen frames it') : t('The camera of this screen was not found in the game’s files')} onClick={() => setGameViewOn(true)}>{t('Game view')}</button>
  </span>;
  const title = <span className="clip-view-title"><strong>{entry ? shownClipName(entry.name) : t('No clip selected')}</strong> <span className="muted">{t('on your character')}</span></span>;
  const notPlayed = (reason: string) => t('This clip could not be played here: {reason}', {reason});
  let stage;
  // No hero chosen: the same sentence as the list.
  if (!project.original_model) stage = <p className="hint studio-view-wait">{t('Choose the hero your mod replaces in Character & model first.')}</p>;
  else if (!project.dmx) stage = <p className="hint studio-view-wait">{t('Prepare your model first (step 2): the clip plays on your prepared character. The list, replacing and the fit checks work without it.')}</p>;
  else if (!preview || !previewCurrent) stage = <div className="studio-view-wait clip-wait"><p className="hint">{t('See the selected clip played on your prepared character.')}</p><button type="button" className="primary" disabled={busy || !load} onClick={load}>{t('Show my character')}</button></div>;
  else if (!entry) stage = <p className="hint studio-view-wait">{t('Choose a clip from the list.')}</p>;
  else if (!main) stage = failed ? <div className="studio-view-wait clip-wait" role="status"><p className="hint">{notPlayed(failed)}</p>{again}</div> : <p className="hint studio-view-wait" role="status">{t('Loading the clip…')}</p>;
  else stage = <>
    <Suspense fallback={<p className="hint studio-view-wait">{t('Loading the 3D view…')}</p>}><ClipViewport scene={preview} main={main} ghost={ghost} clock={clock} gameView={gameView}/></Suspense>
    {pending && <p className="clip-overlay-note" role="status">{t('Loading the clip…')}</p>}
    {failed && <div className="clip-overlay" role="status"><p className="hint">{notPlayed(failed)}</p>{again}</div>}
  </>;
  // What the player shows, in more words (explanations: Explanations Short folds them), and what is
  // true of this clip only (notes: always shown).
  const notes: string[] = [], facts: string[] = [];
  const at = (mark: ClipMark) => t('{event} at {time} s', {event: mark.word, time: (mark.at * length).toFixed(2)});
  if (clip) {
    const hero = shownHero(project.hero_name) || t('this hero');
    notes.push(made?.from !== undefined
      ? playMode === 'both' ? t('Both: {other}’s move on your character in full, {hero}’s own clip as a see-through figure, in step. This is the clip the build writes.', {other: made.from || t('the other hero'), hero}) : playMode === 'yours' ? t('{other}’s move played on your prepared character: the clip the build writes.', {other: made.from || t('The other hero')}) : t('The game’s clip played on your prepared character.')
      : made
      ? playMode === 'both' ? t('Both: your animation in full, the game’s clip as a see-through figure, in step. This is the clip the build writes.') : playMode === 'yours' ? t('Your animation played on your prepared character: the clip the build writes.') : t('The game’s clip played on your prepared character.')
      : playMode === 'both' ? t('Both: your clip in full, the game’s clip as a see-through figure, in step.') : playMode === 'yours' ? t('Your clip played on your prepared character.') : t('The game’s clip played on your prepared character.'));
    if (clip.clip_frames <= 1) facts.push(t('A held pose of one frame: the game shows it still, and so does the player.'));
    else notes.push(t('It plays in place; hair and cloth are not simulated here (see Physics & preview).'));
    if (gameView) notes.push(t('Game view: the camera of the hero selection screen, where the game’s files put it, on a 16:9 screen. The game fades the left side, where the hero grid lies. It also sways the view a little with the mouse, and a screen of another shape shows more or less at the sides.'));
    if (marks.length) notes.push(t('Marks on the time bar are the clip’s events ({events}).', {events: `${nameList(words.slice(0, 3))}${words.length > 3 ? '…' : ''}`}));
    if (clip.additive) facts.push(clip.over
      ? clip.blend_may_differ ? t('An additive clip, shown over the standing pose ({over}); the game’s blend may differ.', {over: clip.over}) : t('An additive clip, shown over the standing pose ({over}).', {over: clip.over})
      : clip.blend_may_differ ? t('An additive clip, shown over the standing pose; the game’s blend may differ.') : t('An additive clip, shown over the standing pose.'));
    if (main?.header.own_arms_at_rest) facts.push(t('Your model’s own arms are shown at rest here: how they follow the hero’s hands could not be read. Prepare the model again to see them move.'));
    if (clip.cut) facts.push(t('Only the first {shown} of its {total} frames are shown.', {shown: clip.frames, total: clip.clip_frames}));
  }
  // Short: the explanation sits behind a "?" in the bar (the foot is cut at the card's edge); Full: under the controls.
  const short = level === 'short';
  return <StudioView title={t('Clip player')} className="clip-player" note={gone && key ? made ? t('Your animation is not shown: its file was not found.') : t('Your clip is not shown: its file was not found.') : undefined} footShown={Boolean(clip && clip.clip_frames > 1)} bar={<>{title}{short && notes.length > 0 && <Explain label={t('Clip player')}>{sentences(...notes)}</Explain>}<span className="studio-view-push"/>{switcher}</>} barEnd={viewer || undefined} footer={<>
    {/* A held pose of one frame has no time to play through: no transport, only its readout. */}
    {clip && clip.clip_frames <= 1 && <p className="clip-readout mono">{readout(clip, 0)}</p>}
    {clip && clip.clip_frames > 1 && <div className="clip-controls" role="group" aria-label={t('Playback')}>
      <button type="button" className="clip-play" aria-pressed={!playing} onClick={toggle}>{playing ? t('Pause') : t('Play')}</button>
      <span className="studio-view-group" role="group" aria-label={t('Speed')}>{SPEEDS.map(([value, label]) => <button key={value} type="button" aria-pressed={speed === value} aria-label={t('Speed {speed}', {speed: label})} onClick={() => setSpeed(value)}>{label}</button>)}</span>
      <span className="clip-timebar">
        <input ref={bar} type="range" min={0} max={1000} step={1} defaultValue={0} aria-label={t('Time in the clip')} onChange={event => seek(Number(event.target.value))}/>
        {marks.map((mark, i) => <span key={i} className={`clip-mark ${mark.kind}`} style={{left: `${mark.at * 100}%`}} title={at(mark)} aria-hidden="true"/>)}
      </span>
      <span ref={text} className="clip-readout mono" aria-live="off">{readout(clip, 0)}</span>
      <button type="button" className="clip-loop" aria-pressed={loop} onClick={() => setLoop(!loop)}>{t('Repeat preview')}</button>
    </div>}
    {!short && notes.length > 0 && <p className="hint clip-player-explain">{sentences(...notes)}</p>}
    {facts.length > 0 && <p className="hint clip-player-notes">{sentences(...facts)}</p>}
    {clip && marks.length > 0 && <p className="sr-only">{tp(marks.length, {one: '{count} events: {list}', other: '{count} events: {list}'}, {list: nameList(marks.map(at))})}</p>}
  </>}>
    {stage}
  </StudioView>;
}
