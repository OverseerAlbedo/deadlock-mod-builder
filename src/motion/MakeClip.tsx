// i18n-area: motion
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { shownClipName } from './clipNameTexts';
import { api } from '../api';
import { shownReason } from '../components/Notifications';
import { OpenSettings } from '../components/OpenSettings';
import { EFFECTS_UNREAD } from '../extras/effectTypes';
import { openFor } from '../dialogs';
import { m, mc, tc, tp, useT } from '../i18n';
import type { Project, ResourceReplacement } from '../models';
import type { AnimationEntry } from '../components/AssetCatalog';
import { useHistory } from '../history/useProjectHistory';
import { StudioOptionCards } from '../studio/StudioChoices';
import { FileName } from '../components/Paths';
import { fileIsThere, GONE_CHANGE_FILE_DOTS, isFileGone } from '../extras/goneFiles';
import { ANIMATION_FILE_SUFFIXES, NOT_MADE, SOURCE_MISSING,type ActionInfo, type ActionList, type ClipBones, type ClipMode, type MadeClipCheck, type MadeReport } from './makeTypes';
import {
  DEFAULT_LOOP_BLEND, MIN_LOOP_BLEND, TRACE_INCHES, actionLabel, gapWords, isAnimationFile, isMessage, latestPartStart, loopBlend, madeOf, madeRow,
  makesLines, messageOf, partStart, partTooShort, speedWords, ifChosen, withMade, type MadeChange, type Timing,
} from './madeRows';
import { clipName, forgetMakeAgain, madeAgain, madeName, markMakeAgain, markRefused, mustMakeAgain } from './madeChecks';
import { NewestQueue, isDropped, isReplaced, queueReason } from './madeQueue';
import { MAX_HEIGHT_OFFSET, MAX_LOOP_BLEND } from './makeTypes';
import { sentences } from '../build/words';
import { MenuStrip, MomentField } from './MenuStrip';
import { shownHero } from '../i18n/gameNames';
import { FIT, PART, PLACES, WAY_LIST, Way } from './TakeClip';
import { chosenWords } from './takenWords';
import { CardSwitch } from './ClipCard';
import { leadCut, showMotionReason } from './reasonTexts';
import { Explain } from '../studio/Explanations';
import { StudioNote, StudioStep, StudioValue } from '../studio/StudioGrammar';
import { useShortExplanations } from './ClipExplain';
import { useSavedDraft } from './savedDraft';
import { KeptLine, UNSEEN, useBefore } from './reportRoom';

/** The app's operation runner (busy state, Cancel, the one error line). */
/** `ONLY_ANIMATION_FILES` (the back end's title) as the page draws it (MakeClip.test.tsx keeps them equal). */
export const ONLY_ANIMATION_LINE = m('A clip is made from an animation in a Blender, FBX or glTF file (.blend, .fbx, .glb or .gltf).');
export type Operate = <T>(label: string, operation: () => Promise<T>, canCancel?: boolean, refreshTimings?: boolean, keepError?: boolean) => Promise<T | undefined>;

export const LIST_FAILED = m('Could not read the animations of the file');
export const MAKE_FAILED = m('Could not make the clip from your animation');
/** The switch that blends the animation's last part into its start (`loop_blend_seconds`); the way
 * to play "Loop" is another thing and keeps its own name. */
export const BLEND_SWITCH = m('Blend the end into the start');

// The options' words stay English here and are translated where they are drawn.
const MODES: { value: ClipMode; title: string; badge?: string; badgeTone?: 'ok'; help: string }[] = [
  { value: 'as_it_looks', title: m('As it looks'), badge: mc('option badge', 'default'), badgeTone: 'ok', help: m('Arms, legs and head point the way they do in your animation.') },
  { value: 'from_rest', title: m('Change from my rest pose'), help: m('For a rig that rests in the hero’s own pose: the change from your rest pose is added to the hero’s.') },
];
const BONES: { value: ClipBones; title: string; help: string }[] = [
  { value: 'all', title: m('Every matched bone'), help: m('The whole body. The hero’s own stance and footwork are replaced: feet may slide.') },
  { value: 'keyed', title: m('Only the bones my animation moves'), help: m('The rest keeps the game’s motion. Good for a wave or a head turn.') },
];

/** What the page remembers for this session (never saved): the file chosen before an animation
 * is, per project and clip, and the animations listed per file, so choosing another clip and
 * coming back does not start Blender again. */
const pendingFiles = new Map<string, string>();
const actionLists = new Map<string, ActionList>();
/** Forget the session's choices (tests). */
export function forgetMadeState() { pendingFiles.clear(); actionLists.clear(); forgetMakeAgain(); }
const fold = (value: string) => value.replace(/\\/g, '/').toLowerCase();
const listKey = (project: Project, source: string) => `${project.id}|${project.dmx}|${fold(source.trim())}`;

/** Said on the card when the engine answers NOT_MADE: the engine's own sentence ends by saying
 * where the clip is listed, which reads oddly on the clip's own card. */
export const MAKE_AGAIN = m('This clip is not made yet, or your animation file, its animation or the prepared model changed since it was made.');
/** `last`: the last report, with the row it is of. `notMade`: the engine's NOT_MADE sentence, as it answered (the clip must be made again). */
type ReportState = { key: string; last: { row: ResourceReplacement; report: MadeReport } | null; notMade: string | null; error: unknown; loading: boolean };
/** `key`: what the answer is for; '' while none is there, so the card says that it checks and offers nothing of a half list. */
type CheckState = { key: string; check: MadeClipCheck | null; error: unknown };

/** "Make it from my animation" in the clip's card: the animation file (Blender, FBX or glTF), its animation, the options and
 * what the app makes. Choosing a file only lists its animations (an operation: Blender); choosing an
 * animation writes the row (one step) and THEN makes the clip (an operation); every other option
 * writes the row and asks the engine for the report again (no Blender). Nothing is written when
 * this panel opens or a file is chosen. */
export function MakeClip({ project, entry, row, disabled, running = false, revision, write, remove, operate, made, useCompiled, openPreparation, scrub }: {
  project: Project; entry: AnimationEntry; row: ResourceReplacement | null; disabled: boolean;
  /** Another operation runs: what needs Blender waits, also where the other choices do not (`disabled`). */
  running?: boolean;
  /** Another number after every make and every change of the animation file, so the report and the player ask again although the row is the same. */
  revision: number;
  /** Write the clip's row as one step; returns the project written, or null when it could not be. */
  write: (row: ResourceReplacement) => Project | null;
  remove: () => void; operate: Operate;
  /** Called after a make settled (the page bumps the revision). */
  made: () => void;
  useCompiled: () => void; openPreparation?: () => void;
  /** Stops the player at a second of the replacement (the strip of a way). */
  scrub?: (seconds: number) => void;
}) {
  const t = useT();
  const target = entry.target;
  const projectRef = useRef(project); projectRef.current = project;
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  const saved = madeOf(row);
  const madeRowNow = saved ? row : null;
  const history = useHistory();
  const historyRef = useRef(history); historyRef.current = history;
  const dragging = useRef(false);
  const drag = (on: boolean) => { if (dragging.current === on) return; dragging.current = on; historyRef.current?.gesture(on); };
  useEffect(() => () => { if (dragging.current) historyRef.current?.gesture(false); }, []);

  // Can this clip be made at all, and can the prepared model be used (instant, no operation)?
  const checkKey = `${project.dmx}|${project.preparation_report}|${target}`;
  const [check, setCheck] = useState<CheckState>({ key: '', check: null, error: null });
  const [checkAttempt, setCheckAttempt] = useState(0), [reportAttempt, setReportAttempt] = useState(0);
  useEffect(() => {
    let current = true;
    setCheck({ key: '', check: null, error: null });
    Promise.resolve().then(() => api.madeClipCheck(projectRef.current, target)).then(
      answer => { if (current && alive.current) setCheck({ key: checkKey, check: answer, error: null }); },
      error => { if (current && alive.current) setCheck({ key: checkKey, check: null, error: error ?? '' }); });
    return () => { current = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the key names the clip and the prepared model
  }, [checkKey, checkAttempt]);
  const checked = check.key === checkKey ? check : null;
  const cannot = checked?.check?.refusal ?? '', clip = clipName(project, row);
  useEffect(() => {
    if (cannot && clip && row) markRefused(projectRef.current, row, cannot);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the name holds what counts of the row
  }, [cannot, clip]);

  // The file: the one chosen this session (not saved yet), else the saved row's.
  const pendingKey = `${project.id}|${fold(target)}`;
  const [pending, setPending] = useState(() => pendingFiles.get(pendingKey) ?? '');
  const file = pending || (saved ? row?.source ?? '' : '');
  const [list, setList] = useState<ActionList | null>(() => (file ? actionLists.get(listKey(project, file)) ?? null : null));
  useEffect(() => { setList(file ? actionLists.get(listKey(projectRef.current, file)) ?? null : null); }, [file, project.dmx]);
  const [fileError, setFileError] = useState('');
  const [listing, setListing] = useState(false), [making, setMaking] = useState(false);

  // The report of the clip the saved row makes (instant, no Blender), newest request winning.
  const queue = useRef(new NewestQueue());
  const reportKey = madeRowNow ? `${project.dmx}|${JSON.stringify(madeRowNow)}|${revision}` : '';
  const [report, setReport] = useState<ReportState>({ key: '', last: null, notMade: null, error: null, loading: false });
  // The engine makes one report at a time for the whole app, the newest asked: a card that is closed asks for nothing more.
  useEffect(() => { const reports = queue.current; return () => reports.drop(); }, []);
  useEffect(() => {
    if (!reportKey || !madeRowNow) { queue.current.drop(); return; }
    const key = reportKey, asked = madeRowNow, asking = projectRef.current;
    setReport(old => ({ key, last: old.last, notMade: null, error: null, loading: true }));
    queue.current.ask(() => api.madeClipReport(asking, target, asked)).then(
      value => { markMakeAgain(asking, asked, false); if (alive.current) setReport({ key, last: value ? { row: asked, report: value } : null, notMade: null, error: null, loading: false }); },
      error => {
        if (!alive.current || isDropped(error)) return;
        if (isMessage(error, NOT_MADE)) { markMakeAgain(asking, asked, true); setReport(old => ({ key, last: old.last, notMade: messageOf(error), error: null, loading: false })); }
        else setReport(old => ({ key, last: old.last, notMade: null, error: error ?? '', loading: false }));
      });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the key holds the row and the revision
  }, [reportKey, reportAttempt]);
  const current = report.key === reportKey ? report : null;
  // Only the report of the row as it is saved is shown (also while the same clip must be made again):
  // the lines of another choice would read as if they were of this one.
  const last = madeRowNow ? report.last : null;
  const shown = last && JSON.stringify(last.row) === JSON.stringify(madeRowNow) ? last.report : null;
  const reading = Boolean(madeRowNow) && !shown && (!current || current.loading);
  // What stays true with other options: the animation's own length, and which bones it moves.
  const same = last && saved && fold(last.row.source ?? '') === fold(row?.source ?? '') && last.row.made?.action === saved.action ? last : null;
  const facts = same?.report ?? null;
  const moved = same && same.row.made?.bones === saved?.bones ? same.report.follow : null;
  const sourceMissing = Boolean(current && current.error !== null && messageOf(current.error) === SOURCE_MISSING);
  // The saved file is not there now (the page asks); its report is asked for again when it is back.
  const gone = Boolean(saved && !pending && isFileGone(file)), wasGone = useRef(gone);
  useEffect(() => { if (wasGone.current && !gone) setReportAttempt(value => value + 1); wasGone.current = gone; }, [gone]);
  // Also while the report is asked for once more: what was said last stays until the answer.
  const again = mustMakeAgain(project, madeRowNow) && (!current || current.loading || Boolean(current.notMade));
  // Only the bones the animation moves, and it does not move the hips: the held-pose move
  // (`clip_author`, about the pelvis) moves nothing, so the height rows do nothing.
  const hipsStill = saved?.bones === 'keyed' && !!moved && !moved.includes('pelvis');
  // Greyed whenever so; a saved height is kept and is live again with Every matched bone.
  const heightLocked = hipsStill;

  /** Make the clip in Blender from `next` (already written), as an operation. */
  async function makeFrom(projectNow: Project, next: ResourceReplacement) {
    setMaking(true);
    const name = madeName(projectNow, next) ?? '';
    madeAgain.hold(name);
    try { await operate(MAKE_FAILED, async () => { const answer = await api.makeClip(projectNow, target, next); markMakeAgain(projectNow, next, false); if (alive.current) setReport(old => ({ ...old, last: { row: next, report: answer.report }, notMade: null, error: null })); return answer; }, true); }
    finally { madeAgain.release(name); if (alive.current) setMaking(false); made(); }
  }
  async function listFile(path: string) {
    setFileError('');
    if (!isAnimationFile(path)) { setFileError(t(ONLY_ANIMATION_LINE)); return; }
    const projectNow = projectRef.current;
    // The saved file again: nothing is pending, the saved animation stays chosen.
    if (saved && fold((row?.source ?? '').trim()) === fold(path.trim())) { pendingFiles.delete(pendingKey); setPending(''); }
    else { pendingFiles.set(pendingKey, path); setPending(path); }
    const key = listKey(projectNow, path);
    setListing(true);
    try {
      await operate(LIST_FAILED, async () => {
        const answer = await api.madeClipActions(projectNow, path);
        actionLists.set(key, answer);
        fileIsThere(path);
        if (alive.current) setList(answer);
        return answer;
      }, true);
    } finally { if (alive.current) setListing(false); }
  }
  async function browse() {
    let picked: string | string[] | null = null;
    try { picked = await openFor('animation-blend', { title: t('File with your animation'), multiple: false, directory: false, filters: [{ name: t('Blender, FBX or glTF file'), extensions: [...ANIMATION_FILE_SUFFIXES] }] }); }
    catch (error) { setFileError(t('The file window could not be opened: {reason}', { reason: messageOf(error) })); return; }
    const path = Array.isArray(picked) ? picked[0] : picked;
    if (path) await listFile(path);
  }
  /** Choosing an animation: ONE step writes the row, then the clip is made as an operation. */
  function chooseAction(action: ActionInfo) {
    if (disabled || running || !list || !file) return;
    const next = madeRow(target, file, action, list, row);
    const projectNow = write(next);
    if (!projectNow) return;
    pendingFiles.delete(pendingKey); setPending('');
    void makeFrom(projectNow, next);
  }
  /** One option: a step, then the report and the player ask again; the mode needs Blender. */
  function option(change: MadeChange) {
    if (disabled || (running && change.mode) || !madeRowNow) return;
    const next = withMade(madeRowNow, change);
    if (JSON.stringify(next) === JSON.stringify(madeRowNow)) return;
    const projectNow = write(next);
    if (projectNow && change.mode && change.mode !== (saved?.mode ?? 'as_it_looks')) void makeFrom(projectNow, next);
  }

  const busy = disabled || running || listing || making;
  const model = project.preparation_source;
  const ownFile = isAnimationFile(model) && fold(model.trim()) !== fold(file.trim()) ? model : '';
  const introText = t('Animate your prepared character in Blender (or in another program, saved as FBX or glTF), choose the file and the animation here, and the app makes this clip from it. Its length, events and root motion stay the game’s, so it always fits.');
  const short = useShortExplanations();
  // The intro: whole in Full; in Short its "?" ends the first step's line, or the state's while the check runs or failed.
  const intro = <div className="hint made-intro">{introText}</div>;
  const introMark = <Explain label={t('Make it from my animation')}>{introText}</Explain>;
  const waiting = (state: string) => short ? <div className="made-state-line"><p className="hint" role="status">{state}</p>{introMark}</div> : <>{intro}<p className="hint" role="status">{state}</p></>;
  const shownOptions = <O extends { title: string; help: string; badge?: string }>(options: O[]): O[] =>
    options.map(option => ({ ...option, title: t(option.title), help: t(option.help), badge: option.badge && tc('option badge', option.badge) }));

  if (!checked) return <div className="made-panel">{waiting(t('Checking whether this clip can be made from an animation…'))}</div>;
  if (checked.error !== null) return <div className="made-panel">{waiting(t('Whether this clip can be made from an animation could not be checked here: {reason}', { reason: shownReason(checked.error) }))}<div className="made-actions"><button type="button" className="studio-action-box" onClick={() => setCheckAttempt(value => value + 1)}>{t('Try again')}</button><OpenSettings error={checked.error} className="studio-action-box"/></div></div>;
  const refusal = checked.check?.refusal, fitError = checked.check?.fit_error;
  if (refusal) return <div className="made-panel">
    <div className="made-plain" role="note"><Lead text={refusal}/></div>
    <div className="made-actions"><button type="button" className="studio-action-box" onClick={useCompiled}>{t('Use a compiled clip file instead')}</button></div>
    {saved && <SavedRemove disabled={disabled} remove={remove}/>}
  </div>;
  if (fitError) return <div className="made-panel">
    <div className="made-plain" role="note">{showMotionReason(fitError)}</div>
    {openPreparation && <div className="made-actions"><button type="button" className="studio-action-box" onClick={openPreparation}>{t('Open Prepare model')} <span aria-hidden="true">→</span></button></div>}
    {saved && <SavedRemove disabled={disabled} remove={remove}/>}
  </div>;

  const usable = list ? list.actions.filter(a => a.driving_keyed_bones > 0) : [];
  const chosenAction = saved && !pending ? saved.action : '';
  const stretched = saved ? saved.part_start_seconds === undefined : true;
  const clipSeconds = facts?.clip_seconds ?? entry.duration;
  const knownSeconds = facts?.action_seconds ?? list?.actions.find(a => a.name === chosenAction)?.length_seconds;
  const actionSeconds = knownSeconds ?? 0;
  const latest = latestPartStart(actionSeconds, clipSeconds);
  const start = saved?.part_start_seconds ?? 0;
  // The two lengths, known without a report once the file's animations are listed (the clip's is the game's).
  const lengths: Timing | null = knownSeconds === undefined ? null : { stretch: 1, clip_seconds: entry.duration, action_seconds: knownSeconds, plays_from: 0, plays_to: knownSeconds };
  /** The animation is shorter than the clip: no part of it can fill it, chosen or not. */
  const noPart = lengths && partTooShort(lengths.action_seconds, entry.duration);
  /** The line of a way of the game's length: from the report while it is chosen, else what choosing it would
   * do, from the lengths alone while there is no report (the chosen way was refused). */
  const wayLine = (whole: boolean, chosen: boolean) => {
    if (!whole && noPart) return noPart;
    const read = shown ?? lengths;
    const timing = chosen ? shown : read && ifChosen(read, whole, { clip: entry.duration, start });
    return timing ? speedWords(timing, whole) : null;
  };
  const blend = saved?.loop_blend_seconds;
  const heroName = shownHero(project.hero_name) || t('The hero');
  // The ways the engine offers for this clip's places (none while the app's switch is off).
  const offeredWays = checked.check?.ways ?? [];
  const blendMax = Math.max(MIN_LOOP_BLEND, Math.min(MAX_LOOP_BLEND, clipSeconds));
  const dragProps = { onPointerDown: () => drag(true), onPointerUp: () => drag(false), onPointerCancel: () => drag(false), onBlur: () => drag(false) };
  // The ways of the animation's own length are listed where one is offered, or one is saved; the
  // places come from the check.
  const hasWays = offeredWays.length > 0 || Boolean(saved?.way);
  const places = checked.check?.places ?? [];
  const secs = (value: number) => t('{value} s', { value: value.toFixed(2) });
  /** The blend of the end into the start: a control of the chosen way where the clip repeats (the
   * game's length, or Loop). */
  const blendControls = <>
    <CardSwitch label={t(BLEND_SWITCH)} value={blend !== undefined} disabled={disabled} onChange={on => option({ loop_blend_seconds: on ? loopBlend(DEFAULT_LOOP_BLEND, clipSeconds) : null })}/>
    {blend !== undefined && <label className="made-range">
      <span className="sr-only">{t('Blend length')}</span>
      <input type="range" aria-label={t('Blend length')} min={MIN_LOOP_BLEND} max={blendMax} step={0.05} value={Math.min(blend, blendMax)} disabled={disabled}
        onChange={event => option({ loop_blend_seconds: loopBlend(Number(event.target.value), clipSeconds) })} {...dragProps}/>
      <span className="mono made-range-value">{t('{value} s', { value: blend.toFixed(2) })}</span>
    </label>}
    <BlendWords lead={blend !== undefined ? t('The last {seconds} s blends into the start, so the loop has no jump.', { seconds: blend.toFixed(2) }) : t('Off: the clip plays as your animation ends.')} gap={shown ? gapWords(shown) : ''} reading={reading}/>
  </>;

  // The steps of the card, numbered in the order they are shown (some show only in some states).
  let step = 0;
  const nextStep = () => ++step;
  const chosenWay = saved && !pending ? saved.way ? t(WAY_LIST.find(([way]) => way === saved.way)?.[1] ?? '') : t(stretched ? FIT : PART) : '';
  const chosenMode = MODES.find(mode => mode.value === (saved?.mode ?? 'as_it_looks'));
  const chosenBones = BONES.find(bones => bones.value === (saved?.bones ?? 'all'));
  const heightText = t('{hero}’s menu scene may have the hero stand on something. If your pose floats or sinks, choose what stands where {hero}’s does, or move it higher or lower.', { hero: heroName });
  const travelRemoved = shown && typeof shown.drift_removed_inches === 'number' && shown.drift_removed_inches > TRACE_INCHES ? t('{amount} in of travel was removed.', { amount: shown.drift_removed_inches.toFixed(1) }) : '';

  return <div className="made-panel">
    {!short && intro}
    {row && !saved && <StudioNote>{row.taken ? t('Your clip taken from a game animation stays in use until you choose an animation here.') : t('Your compiled clip file stays in use until you choose an animation here.')}</StudioNote>}
    <div className="clip-cols">
      <div className="clip-col">
        <div className="made-step">
          <div className="made-step-line">
            <StudioStep number={nextStep()} title={t('Animation file')} value={saved && !pending && !gone && !again ? t('Made from your animation.') : undefined} valueTone="ok"/>
            {short && introMark}
          </div>
          <div className="made-file" role="group" aria-label={t('Animation file for {name}', { name: shownClipName(entry.name) })}>
            {file
              ? <span className="made-file-name mono" title={file}><FileName name={file.split(/[\\/]/).pop() ?? file}/></span>
              : <span className="hint">{t('No file chosen yet.')}</span>}
            <span className="clip-file-actions">
              <button type="button" className="studio-action-box" disabled={busy} onClick={() => void browse()}>{file ? t('Change file…') : t('Choose file…')}</button>
              {ownFile && <button type="button" className="studio-action-box" disabled={busy} onClick={() => void listFile(ownFile)}>{t('Use my model’s own file')}</button>}
              {saved && pending && <button type="button" className="studio-action-box" disabled={busy} onClick={() => { pendingFiles.delete(pendingKey); setPending(''); }}>{t('Keep the saved file')}</button>}
              {saved && <button type="button" className="studio-action-box clip-danger" disabled={disabled} onClick={remove}>{t('Remove')}</button>}
            </span>
          </div>
          {fileError && <p className="made-line attention" role="status">{fileError}</p>}
          {listing && <p className="hint" role="status">{t('Reading the animations in the file with Blender…')}</p>}
          {list && !listing && (list.skeleton_error
            ? <p className="made-line attention" role="status">{showMotionReason(list.skeleton_error)}</p>
            : <p className="made-line ok"><span aria-hidden="true">✓ </span>{tp(list.bones, { one: 'The same skeleton as your prepared character ({count} bones).', other: 'The same skeleton as your prepared character ({count} bones).' })}</p>)}
        </div>
        {file && !list?.skeleton_error && <div className="made-step">
          <StudioStep number={nextStep()} title={tc('made clip', 'Animation')} value={saved && !pending && facts ? secs(facts.action_seconds) : undefined}/>
          {list
            ? usable.length
              ? <select className="made-select" aria-label={tc('made clip', 'Animation')} disabled={busy} value={list.actions.some(a => a.name === chosenAction) ? chosenAction : ''}
                onChange={event => { const action = list.actions.find(a => a.name === event.target.value); if (action) chooseAction(action); }}>
                {!list.actions.some(a => a.name === chosenAction) && <option value="" disabled>{t('Choose an animation…')}</option>}
                {list.actions.map(a => <option key={a.name} value={a.name} disabled={a.driving_keyed_bones === 0}>{a.driving_keyed_bones === 0 ? t('{label} (moves none of your character’s bones)', { label: actionLabel(a) }) : actionLabel(a)}</option>)}
              </select>
              : <p className="made-line attention" role="status">{t('This file has no animation that moves your character’s bones.')}</p>
            : !list && saved && !pending
              ? <div className="made-file"><span className="made-action-name">{saved.action}{facts ? ` · ${t('{value} s', { value: facts.action_seconds.toFixed(2) })}` : ''}</span><span className="clip-file-actions"><button type="button" className="studio-action-box" disabled={busy} onClick={() => void listFile(file)}>{t('List the file’s animations')}</button></span></div>
              : !list && !listing ? <div className="made-actions"><button type="button" className="studio-action-box" disabled={busy} onClick={() => void listFile(file)}>{t('List the file’s animations')}</button></div> : null}
        </div>}
        {making && <p className="hint" role="status">{t('Making the clip with Blender…')}</p>}
        {gone && !making && <p className="made-line attention" role="status">{t(GONE_CHANGE_FILE_DOTS)}</p>}
        {saved && !pending && !gone && !making && (again || current?.notMade) && <div className="made-line attention made-again" role="status">
          <span>{t(MAKE_AGAIN)}</span>
          <button type="button" className="studio-action-box" disabled={busy} onClick={() => { if (madeRowNow) void makeFrom(projectRef.current, madeRowNow); }}>{t('Make it again')}</button>
        </div>}
        {saved && !pending && !gone && !making && sourceMissing && <div className="made-line attention made-again" role="status">
          <span>{t('Your animation file was not found: {file}', { file })}</span>
          <button type="button" className="studio-action-box" disabled={busy} onClick={() => { if (madeRowNow) void makeFrom(projectRef.current, madeRowNow); }}>{t('Make it again')}</button>
        </div>}
        {saved && !pending && !gone && current && current.error !== null && !sourceMissing && (isReplaced(current.error) || isMessage(current.error, EFFECTS_UNREAD)
          ? <div className="made-line attention made-again" role="status"><span>{queueReason(current.error)}</span><button type="button" className="studio-action-box" onClick={() => setReportAttempt(value => value + 1)}>{t('Try again')}</button></div>
          : <p className="made-line attention" role="status">{shownReason(current.error)}</p>)}
      </div>
      {saved && !pending && <div className="clip-col">
        <div className="clip-sect">
          <div className="made-step-line">
            <StudioStep number={nextStep()} title={t('How it plays')} value={chosenWay}/>
            {short && places.length > 0 && <Explain label={t('How it plays')}>{places.map(place => t(PLACES[place])).join(' · ')}</Explain>}
          </div>
          {!short && places.length > 0 && <div className="hint taken-dim">{places.map(place => t(PLACES[place])).join(' · ')}</div>}
          <div className="taken-ways" role="group" aria-label={t('How it plays')}>
            {hasWays && <p className="taken-way-group">{t('As the game plays it ({length})', { length: secs(entry.duration) })}</p>}
            <Way id="fit" title={t(FIT)} line={wayLine(true, !saved.way && stretched)} reading={reading} chosen={!saved.way && stretched} disabled={disabled} choose={() => option({ way: null, part_start_seconds: null })}>
              {blendControls}
            </Way>
            <Way id="part" title={t(PART)} line={wayLine(false, !saved.way && !stretched)} reading={reading && !noPart} reason={Boolean(noPart)} chosen={!saved.way && !stretched} disabled={disabled} choose={() => option({ way: null, part_start_seconds: partStart(start, actionSeconds, clipSeconds) })}>
              {actionSeconds > 0 && <Strip start={start} latest={latest} actionSeconds={actionSeconds} clipSeconds={clipSeconds} disabled={disabled}
                change={value => option({ part_start_seconds: partStart(value, actionSeconds, clipSeconds) })} drag={dragProps}/>}
              {blendControls}
            </Way>
            {hasWays && <>
              <p className="taken-way-group">{actionSeconds > 0 ? t('At its own length ({length}), on the menu screens', { length: secs(actionSeconds) }) : t('At its own length, on the menu screens')}</p>
              {WAY_LIST.filter(([way]) => offeredWays.includes(way)).map(([way, label]) =>
                <Way key={way} id={way} title={t(label)} line={chosenWords(null, heroName, true, way)} chosen={saved.way === way} disabled={disabled} choose={() => saved.way !== way && option({ way })}>
                  {actionSeconds > 0 && <MenuStrip length={actionSeconds} game={entry.duration} held={way === 'hold' ? saved.hold_seconds ?? 0 : null} repeats={way === 'loop'} hero={heroName} places={places} scrub={scrub}/>}
                  {way === 'hold' && <MomentField value={saved.hold_seconds ?? 0} length={actionSeconds > 0 ? actionSeconds : null} disabled={disabled} commit={value => option({ hold_seconds: value })}/>}
                  {way === 'loop' && blendControls}
                </Way>)}
            </>}
          </div>
        </div>
        <div className="clip-sect made-stay">
          <div className="made-step-line">
            <StudioStep number={nextStep()} title={t('Stay in place')}/>
            {short && saved.in_place !== false && <Explain label={t('Stay in place')}>{t('Travel across the floor is removed: the game moves the hero itself. Crouching and hopping stay.')}</Explain>}
            <Switch label={t('Stay in place')} checked={saved.in_place !== false} disabled={disabled} change={on => option({ in_place: on })}/>
          </div>
          {saved.in_place !== false
            ? <>
              {!short && <div className="hint">{t('Travel across the floor is removed: the game moves the hero itself. Crouching and hopping stay.')}</div>}
              <KeptLine line={travelRemoved} waiting={reading}>{line => <StudioNote>{line}</StudioNote>}</KeptLine>
            </>
            : <p className="hint">{t('Your animation’s travel across the floor stays in the clip.')}</p>}
        </div>
        {(checked.check?.pose_height || saved.pose_height !== undefined || saved.height_offset_inches !== undefined) && <div className="clip-sect made-height">
          <div className="made-step-line">
            <StudioStep number={nextStep()} title={t('Height of your pose')}/>
            {short && !hipsStill && <Explain label={t('Height of your pose')}>{heightText}</Explain>}
          </div>
          <span className="clip-choice-pair" role="group" aria-label={t('Height of your pose')}>
            <button type="button" aria-pressed={saved.pose_height !== 'feet'} disabled={disabled || heightLocked} onClick={() => option({ pose_height: 'head' })}>{t('Head where {hero}’s is', { hero: heroName })}</button>
            <button type="button" aria-pressed={saved.pose_height === 'feet'} disabled={disabled || heightLocked} onClick={() => option({ pose_height: 'feet' })}>{t('Feet where {hero}’s are', { hero: heroName })}</button>
          </span>
          <OffsetField value={saved.height_offset_inches ?? 0} disabled={disabled || heightLocked} commit={value => option({ height_offset_inches: value })}/>
          {hipsStill
            ? <StudioNote>{t('Only the bones your animation moves follow it, and it does not move the hips: the body stays where {hero}’s is, so the height changes nothing.', { hero: heroName })}</StudioNote>
            : !short && <div className="hint">{heightText}</div>}
        </div>}
      </div>}
    </div>
    {saved && !pending && <>
      <div className="clip-sect made-folds">
        <details className="clip-fold made-choice-fold">
          <summary><span>{t('How your pose is carried over')}</span>{chosenMode && <StudioValue>{t(chosenMode.title)}</StudioValue>}</summary>
          <StudioOptionCards explain label={t('How your pose is carried over')} name={`made-mode-${target}`} options={shownOptions(MODES)} value={saved.mode ?? 'as_it_looks'} onChange={mode => option({ mode })} disabled={busy}/>
        </details>
        <details className="clip-fold made-choice-fold">
          <summary><span>{t('Which bones follow your animation')}</span>{chosenBones && <StudioValue>{t(chosenBones.title)}</StudioValue>}</summary>
          <StudioOptionCards explain label={t('Which bones follow your animation')} name={`made-bones-${target}`} options={shownOptions(BONES)} value={saved.bones ?? 'all'} onChange={bones => option({ bones })} disabled={disabled}/>
        </details>
      </div>
      <div className="clip-sect">
        {/* Folded behind its count; a click opens the whole list. */}
        <Makes step={nextStep()} lines={shown ? makesLines(shown, heroName) : null} reading={reading}/>
      </div>
    </>}
  </div>;
}

/** "What the app makes": the count and, opened, the lines. While the report of another choice is read
 * the working line takes the count's place and the lines keep their room (`reportRoom`). Without a
 * report (a choice that was refused) the list goes, and comes back open or closed as it was. */
function Makes({ step, lines, reading }: { step: number; lines: ReturnType<typeof makesLines> | null; reading: boolean }) {
  const t = useT();
  const shown = useBefore(lines, reading);
  const [open, setOpen] = useState(false);
  if (!shown) return <><StudioStep number={step} title={t('What the app makes')}/>{reading ? <p className="hint" role="status">{t('Reading what the app makes…')}</p> : <p className="hint">{t('Shown once the clip is made.')}</p>}</>;
  return <details className="clip-fold made-makes-fold" open={open} onToggle={event => setOpen(event.currentTarget.open)}><summary><StudioStep number={step} title={t('What the app makes')}/><StudioValue>{reading ? <span role="status">{t('Reading what the app makes…')}</span> : shown.length}</StudioValue></summary><ul className="made-makes" aria-label={t('What the app makes')} style={reading ? UNSEEN : undefined}>
    {shown.map(line => <li key={line.id} className={line.mark}>
      <span className="made-mark" aria-hidden="true">{line.mark === 'note' ? '·' : '✓'}</span>
      <span className="made-text">{line.text}</span>
      {line.side ? <span className="made-side">{line.side}</span> : <span/>}
    </li>)}
  </ul></details>;
}
/** The line under the blend's switch; what the report says of the loop's gap keeps its room while the next report is read. */
function BlendWords({ lead, gap, reading }: { lead: string; gap: string; reading: boolean }) {
  const shown = useBefore(gap, reading);
  return <p className="hint">{lead}{shown && <span style={reading ? UNSEEN : undefined}>{sentences(lead, shown).slice(lead.length)}</span>}</p>;
}

/** The reason in the language shown, its first sentence in bold, the rest plain. */
function Lead({ text }: { text: string }): ReactNode {
  const shown = showMotionReason(text), parts = leadCut(shown);
  return !parts ? shown : <><strong>{parts[0]}</strong>{parts[0].endsWith('。') ? '' : ' '}{parts[1]}</>;
}
function SavedRemove({ disabled, remove }: { disabled: boolean; remove: () => void }) {
  const t = useT();
  return <p className="hint made-saved">{t('A clip made from your animation is saved for this clip.')} <button type="button" className="studio-action-box clip-danger" disabled={disabled} onClick={remove}>{t('Remove')}</button></p>;
}
function Switch({ label, checked, disabled, change }: { label: string; checked: boolean; disabled: boolean; change: (on: boolean) => void }) {
  return <label className="motion-switch made-switch"><input type="checkbox" role="switch" aria-label={label} checked={checked} disabled={disabled} onChange={event => change(event.target.checked)}/><span className="motion-switch-track" aria-hidden="true"/><span className="motion-switch-state" aria-hidden="true">{checked ? tc('switch', 'On') : tc('switch', 'Off')}</span></label>;
}
/** The strip of the animation's length with the part that plays on it; the start moves with the range under it. */
function Strip({ start, latest, actionSeconds, clipSeconds, disabled, change, drag }: {
  start: number; latest: number; actionSeconds: number; clipSeconds: number; disabled: boolean; change: (value: number) => void;
  drag: { onPointerDown: () => void; onPointerUp: () => void; onPointerCancel: () => void; onBlur: () => void };
}) {
  const t = useT();
  const total = Math.max(actionSeconds, clipSeconds, 0.001);
  const ticks = Math.max(0, Math.min(40, Math.floor(total * 4)));
  return <div className="made-strip-wrap">
    <div className="made-strip" aria-hidden="true">
      {Array.from({ length: ticks }, (_, i) => <i key={i} style={{ left: `${(i + 1) / (ticks + 1) * 100}%` }}/>)}
      <b style={{ left: `${Math.min(start, latest) / total * 100}%`, width: `${Math.min(clipSeconds, total) / total * 100}%` }}/>
    </div>
    {/* The thumb sits at the part's start on the strip's own scale; a start past the latest is held there. */}
    <input className="made-strip-range" type="range" aria-label={t('Where the part starts')} min={0} max={total} step={0.01} value={Math.min(start, latest)} disabled={disabled || latest <= 0}
      onChange={event => change(Number(event.target.value))} {...drag}/>
    <p className="hint mono">{latest <= 0 ? t('Starts at {start} s of {total} s (your animation is not longer than the clip)', { start: start.toFixed(2), total: actionSeconds.toFixed(2) }) : t('Starts at {start} s of {total} s', { start: start.toFixed(2), total: actionSeconds.toFixed(2) })}</p>
  </div>;
}

/** How much higher (or lower) a held menu pose stands, in inches: the slider moves freely and is
 * written once, when it is let go. */
function OffsetField({ value, disabled, commit }: { value: number; disabled: boolean; commit: (value: number) => void }) {
  const t = useT();
  const [draft, setDraft] = useSavedDraft(value, saved => saved);
  const done = () => { if (Math.abs(draft - value) >= 0.05) commit(draft); };
  return <label className="made-range">
    <span>{t('Higher or lower')}</span>
    <input type="range" aria-label={t('Higher or lower (inches)')} min={-MAX_HEIGHT_OFFSET} max={MAX_HEIGHT_OFFSET} step={0.5} value={draft} disabled={disabled}
      onChange={event => setDraft(Number(event.target.value))} onPointerUp={done} onKeyUp={done} onBlur={done}/>
    <span className="mono made-range-value">{t('{value} in', { value: draft.toFixed(1) })}</span>
  </label>;
}
