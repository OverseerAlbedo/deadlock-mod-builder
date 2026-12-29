// i18n-area: motion
import { useEffect, useId, useRef, useState, type ReactNode } from 'react';
import { api } from '../api';
import { m, mc, t, tc, tp, useT } from '../i18n';
import { T } from '../i18n/T';
import { useHeroRound } from '../selectscreen/heroAnswers';
import { heroMatches, shownHero, useGameNames } from '../i18n/gameNames';
import { ShownHeroLabel } from '../components/HeroPicker';
import type { Counted, Project, ResourceReplacement } from '../models';
import type { AnimationEntry } from '../components/AssetCatalog';
import { isMessage, partTooShort } from './madeRows';
import { shownReason } from '../components/Notifications';
import { OpenSettings } from '../components/OpenSettings';
import { shownClipName } from './clipNameTexts';
import { NewestQueue, isDropped, isReplaced, queueReason } from './madeQueue';
import { heroModel, latestTakenStart, takenOf, takenRow, takenSetRows, takenSetUnchanged, withTaken, type TakenChange } from './takenRows';
import { MenuStrip, MomentField } from './MenuStrip';
import { TAKEN_CAMERA_UNREAD, TAKEN_SOURCE_UNREADABLE, type MenuPlace, type SourceClip, type SourceHero, type TakenClipCheck, type TakenReport, type TakenSources, type TakenWay } from './takenTypes';
import { armsWords, chosenWords, clipSections, heldPoseWords, initials, isOneFrame, ownSource, setWords, takenLayout, takenLines } from './takenWords';
import { GROUPS } from './motionCatalog';
import { EFFECTS_UNREAD } from '../extras/effectTypes';
import { leadCut, showMotionReason } from './reasonTexts';
import { Explain } from '../studio/Explanations';
import { StudioNote, StudioStep } from '../studio/StudioGrammar';
import { LongExplain, useShortExplanations } from './ClipExplain';
import { useSavedDraft } from './savedDraft';
import { UNSEEN, useBefore } from './reportRoom';

/** What the page remembers for this session (never saved): the hero picked before an animation
 * of it is chosen, per project and clip, and the lists already read, so coming back to a clip shows
 * them at once. They are asked for again all the same: a list read while the game's files could not
 * be read holds less (a hero that cannot be used, a set with animations missing) and does not say so. */
const pendingHeroes = new Map<string, string>();
const heroLists = new Map<string, Counted<SourceHero>>();
const sourceLists = new Map<string, TakenSources>();
const checks = new Map<string, TakenClipCheck>();
/** Forget the session's choices and lists (tests). */
export function forgetTakenState() { pendingHeroes.clear(); heroLists.clear(); sourceLists.clear(); checks.clear(); }
const fold = (value: string) => value.replace(/\\/g, '/').toLowerCase();
/** A model path compared case-blind, `.vmdl` or `.vmdl_c` alike. */
const model = (value: string) => fold(value).replace(/_c$/, '');

export const TAKEN_INTRO = (hero: string) => t('Take the move from an animation already in the game: one of {hero}’s own, or another hero’s. {hero}’s length, events and travel stay the game’s, so it always fits.', { hero });
export const SAME_MOVE_LINE = (hero: string) => t('The same move as {hero}’s: suggested first.', { hero });
/** The ways a taken animation plays on a menu screen, in the card's order (shown only as offered). */
export const WAYS: readonly (readonly [TakenWay, string])[] = [['once', m('Play once, then stop at the end')], ['hold', m('Hold one moment')], ['loop', m('Loop')]];
/** Why no way of its own length is offered on a menu clip: an animation of the shop that also plays on
 * the hero selection screen (the backend's rules). A pose the game stores as one frame is offered them too. */
export const NO_SHARED_WAY = m('The game plays this animation in the shop, where it repeats it, and on the hero selection screen, where it plays it once: no one way suits both, so it plays as the game plays it.');
/** The places the game plays a menu clip on, in the player's words. */
export const PLACES: Record<MenuPlace, string> = { hover: m('While the hero is hovered on the hero selection screen'), click: m('The moment the hero is picked'), shop: m('In the shop during a match') };
/** The same ways in the order of the card's list. */
export const WAY_LIST = (['once', 'loop', 'hold'] as const).map(way => WAYS.find(([id]) => id === way)!);
/** Without a way the clip keeps the game's length: the whole animation fitted to it, or a part at its own speed. */
export const FIT = m('Fit it to this animation’s length'), PART = m('Play a part at its own speed');
/** The kinds of the hero's own animations, in the list's order: the menu screens, then the Motion
 * page's groups (English; shown with `tc('clip group', title)`). */
const KINDS: readonly { id: string; title: string }[] = [{ id: 'menu', title: mc('clip group', 'Menu screens') }, ...GROUPS];
const kindOf = (clip: SourceClip) => (clip.menu_screen ? 'menu' : clip.group);
const clipStem = (path: string) => path.replace(/\\/g, '/').split('/').pop()!.replace(/\.vnmclip(_c)?$/i, '');

const HEROES_UNREAD = m('Some of the game’s files could not be read, for example because the game is being updated, so some heroes may be greyed out for now.');

/** `error`: as the backend sent it; drawn with `shownReason`, in the interface language. */
type Load<Value> = { key: string; value: Value | null; error: unknown };
/** One read per key through its own queue (one request at a time, the newest waiting one wins), asked
 * each time the key comes up and after the hero's assets were read again. The last answer, kept for
 * the session in `store`, is shown until the new one is there; one made while some of the game's files
 * could not be read (`unread`) is shown and not kept. `again` asks anew, with the last answer still shown. Nothing is asked while `key` is empty. */
function useRead<Value extends { unread?: number }>(key: string, store: Map<string, Value>, read: () => Promise<Value>): Load<Value> & { error: string | null; /** The error as it came. */ cause: unknown; loading: boolean; again: () => void } {
  const queue = useRef(new NewestQueue());
  const round = useHeroRound();
  const [attempt, setAttempt] = useState(0);
  const [state, setState] = useState<Load<Value>>(() => ({ key, value: key ? store.get(key) ?? null : null, error: null }));
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  useEffect(() => {
    if (!key) { queue.current.drop(); return; }
    // A read still running for another key: its late answer must not land here.
    queue.current.drop();
    setState(old => ({ key, value: store.get(key) ?? (old.key === key ? old.value : null), error: null }));
    queue.current.ask(read).then(
      value => { if (!value.unread) store.set(key, value); if (alive.current) setState(old => (old.key === key ? { key, value, error: null } : old)); },
      error => {
        if (isDropped(error)) return;
        store.delete(key);
        if (alive.current) setState(old => (old.key === key ? { key, value: null, error: error ?? '' } : old));
      });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the key and the round stand for the question
  }, [key, round, attempt]);
  const current = state.key === key ? state : { key, value: null, error: null };
  return { ...current, cause: current.error, error: current.error === null ? null : queueReason(current.error), loading: Boolean(key) && !current.value && current.error === null, again: () => setAttempt(value => value + 1) };
}

/** "A game animation" in the clip's card: whose animation (this hero's own, or another hero's) and
 * which, the arms and hands (another hero only), the set, how it plays as one list (the game's
 * length filled or a part of it, or a way of its own length on a menu screen), and what the app
 * makes (only from the engine's report). Opening this panel asks whether the clip can be taken and
 * the hero list (lease-free, no Blender); choosing a hero or the hero's own animations asks for the
 * clips and writes NOTHING; choosing an animation writes the row (one step); each later option is
 * one step; "Take all" writes every row of the set in one step. */
export function TakeClip({ project, entry, entries, heroName, row, disabled, write, writeRows, remove, useCompiled, fail, named, scrub, after, link, about }: {
  project: Project; entry: AnimationEntry; entries: AnimationEntry[]; heroName: string; row: ResourceReplacement | null; disabled: boolean;
  /** Write the clip's row as one step; returns the project written, or null when it could not be. */
  write: (row: ResourceReplacement) => Project | null;
  /** Write all animation rows as one step. */
  writeRows: (rows: ResourceReplacement[]) => void;
  remove: () => void; useCompiled: () => void; fail: (title: string, error: unknown) => void;
  /** Told the saved row's other hero's name once an answer holds it (the player's words). */
  named?: (name: string) => void;
  /** Stops the player at a second of the replacement (the strip of a way). */
  scrub?: (seconds: number) => void;
  /** The card's own note shown under this panel's content, above its last line. */
  after?: ReactNode;
  /** The card's way on (Build & install), at the end of the panel's last line. */
  link?: ReactNode;
  /** The card's About this clip: at the end of the right column (above the last line without one). */
  about?: ReactNode;
}) {
  const t = useT();
  useGameNames();
  const target = entry.target;
  const projectRef = useRef(project); projectRef.current = project;
  const saved = takenOf(row);

  const check = useRead(`${project.original_model}|${fold(target)}`, checks, () => api.takenClipCheck(projectRef.current, target));
  const refusal = check.value?.refusal ?? null;
  const open = Boolean(check.value && !refusal);
  // The hero's own animations cannot be carried onto its clips (its skeleton lacks the body): its entry is greyed with why.
  const ownRefusal = check.value?.own_refusal ?? null;
  const heroes = useRead(open ? fold(project.original_model) : '', heroLists, () => api.takenClipHeroes(projectRef.current));
  const pendingKey = `${project.id}|${fold(target)}`;
  const [picked, setPending] = useState(() => pendingHeroes.get(pendingKey) ?? '');
  const isOwn = (path: string) => Boolean(path) && model(path) === model(project.original_model);
  const savedOwn = Boolean(saved && isOwn(saved.hero));
  // A hero picked that the saved row now names (Take all, undo or redo wrote it) is no longer pending.
  const pending = picked && !(saved && model(saved.hero) === model(picked)) ? picked : '';
  const hero = pending || saved?.hero || '';
  // The source is this hero's own animations (the first entry of the hero list).
  const own = isOwn(hero);
  const sources = useRead(open && hero ? `${project.original_model}|${fold(target)}|${fold(hero)}` : '', sourceLists, () => api.takenClipSources(projectRef.current, target, hero));
  /** Asks the check anew when some of the game's files could not be read for it (then it can lack the turn towards the camera). */
  const checkAgain = () => { if (check.value?.unread) check.again(); };
  // All: a file that is back can also free a hero who was greyed out.
  const tryAgain = (cause: unknown) => <div className="again-or-settings"><button type="button" className="studio-action-box" onClick={() => { checkAgain(); heroes.again(); sources.again(); }}>{t('Try again')}</button><OpenSettings error={cause} className="studio-action-box"/></div>;
  /** Why a hero is greyed out; while files cannot be read, without the file's path that the backend adds. */
  const heroReason = (reason: string) => showMotionReason(heroes.value?.unread && reason.startsWith(TAKEN_SOURCE_UNREADABLE) ? TAKEN_SOURCE_UNREADABLE : reason);
  const heroInfo: SourceHero | null = own ? { hero, name: heroName, usable: !ownRefusal, reason: ownRefusal ?? undefined } : heroes.value?.find(h => fold(h.hero) === fold(hero)) ?? null;
  const [kind, setKind] = useState('all');

  // The report of the saved row (no Blender, no lease), asked again only when `taken` changes. The
  // report of another choice is never shown: its lines would read as if they were of this one. Only
  // the name of its hero (`source`) stays true while the hero is the same.
  const reportQueue = useRef(new NewestQueue());
  const [reportAttempt, setReportAttempt] = useState(0);
  const reportKey = saved ? `${fold(target)}|${JSON.stringify(saved)}` : '';
  const [report, setReport] = useState<{ key: string; value: TakenReport | null; error: unknown; loading: boolean; source: { hero: string; name: string; clip: string; seconds: number } | null }>({ key: '', value: null, error: null, loading: false, source: null });
  const alive = useRef(true);
  // The engine makes one report at a time for the whole app, the newest asked: a card that is closed asks for nothing more.
  useEffect(() => { const queue = reportQueue.current; alive.current = true; return () => { alive.current = false; queue.drop(); }; }, []);
  useEffect(() => {
    if (!reportKey || !row) { reportQueue.current.drop(); return; }
    const key = reportKey, asked = row, from = saved?.hero ?? '', clip = saved?.clip ?? '';
    setReport(old => ({ key, value: old.key === key ? old.value : null, error: null, loading: true, source: old.source }));
    reportQueue.current.ask(() => api.takenClipReport(projectRef.current, target, asked)).then(
      value => { if (alive.current) setReport({ key, value, error: null, loading: false, source: { hero: from, name: value.source_name, clip, seconds: value.made.action_seconds } }); },
      error => {
        if (!alive.current || isDropped(error)) return;
        setReport(old => ({ key, value: old.key === key ? old.value : null, error: error ?? '', loading: false, source: old.source }));
      });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the key holds the clip and `taken`
  }, [reportKey, reportAttempt]);
  const current = report.key === reportKey ? report : null;
  const shown = saved ? current?.value ?? null : null;
  const reading = Boolean(saved) && !shown && (!current || current.loading);
  const sourceName = saved && report.source && model(report.source.hero) === model(saved.hero) ? report.source.name : '';

  const otherName = own ? heroName : shownHero(heroInfo?.name ?? sourceName);
  const savedName = shownHero(saved ? heroes.value?.find(h => fold(h.hero) === fold(saved.hero))?.name ?? sourceName : '');
  useEffect(() => { if (savedName) named?.(savedName); }, [savedName, named]);
  const chosenClip = saved && fold(saved.hero) === fold(hero) ? sources.value?.clips.find(c => fold(c.clip) === fold(saved.clip)) ?? null : null;
  // The chosen animation's length: the list's, else its last report's (true with every other option too). Until it is
  // known, a start or a held moment cannot be kept inside the animation, so their fields are off.
  const chosenSeconds = chosenClip?.seconds ?? (saved && report.source && model(report.source.hero) === model(saved.hero) && fold(report.source.clip) === fold(saved.clip) ? report.source.seconds : null);
  /** The animation is shorter than the clip: no part of it can fill it, chosen or not. */
  const noPart = chosenSeconds === null ? null : partTooShort(chosenSeconds, entry.duration, true);
  // The saved row's own animation by its name (the list's, else its file name), for the words.
  const savedOwnName = saved && savedOwn ? (chosenClip ? shownClipName(chosenClip.name) : clipStem(saved.clip)) : undefined;

  function pickHero(info: SourceHero) {
    if (!info.usable) return;
    if (saved && model(saved.hero) === model(info.hero)) { pendingHeroes.delete(pendingKey); setPending(''); }
    else { pendingHeroes.set(pendingKey, info.hero); setPending(info.hero); }
  }
  /** This hero's own animations, by the hero's model as a row saves it (the project names its hero by
   * the compiled model). It needs no answer of the hero list. */
  const pickOwn = () => pickHero({ hero: heroModel(project.original_model), name: heroName, usable: !ownRefusal });
  function pickClip(clip: SourceClip) {
    if (disabled || !clip.usable || !hero) return;
    // The same choice again writes nothing, unless the row still names the compiled model (an
    // older own row the saved format refuses): then it is written again with the model.
    if (saved && fold(saved.hero) === fold(hero) && fold(saved.clip) === fold(clip.clip) && saved.hero === heroModel(saved.hero)) return;
    const next = takenRow(target, hero, clip.clip, row);
    // The hero's own animation has no arms and hands choice: the whole body follows it.
    if (!write(own ? withTaken(next, { arms: 'source' }) : next)) return;
    pendingHeroes.delete(pendingKey); setPending('');
  }
  function option(change: TakenChange) {
    if (disabled || !row || !saved) return;
    const next = withTaken(row, change);
    if (JSON.stringify(next) !== JSON.stringify(row)) write(next);
  }
  function takeAll() {
    const set = sources.value?.set;
    if (disabled || !set || !hero || own || !heroInfo?.usable) return;
    const rows = projectRef.current.customization.animations ?? [];
    const next = takenSetRows(rows, set, hero);
    const wanted = set.members.filter(m => m.usable && m.target && m.clip);
    const written = wanted.filter(m => next.some(r => fold(r.target ?? '') === fold(m.target!) && takenOf(r) && fold(takenOf(r)!.clip) === fold(m.clip!)));
    writeRows(next);
    if (written.length < wanted.length) fail(m('Too many clip replacements'), `A project holds at most 128 clip replacements: ${wanted.length - written.length} of the ${wanted.length} could not be added.`);
  }

  const short = useShortExplanations();
  // The intro: in Full its first line, opening the rest; in Short a "?" at the end of the state's line while the check
  // runs or failed, else in the first step's own "?".
  const intro = <div className="hint made-intro"><LongExplain label={t('A game animation')}>{TAKEN_INTRO(heroName)}</LongExplain></div>;
  const waiting = (state: string) => short ? <div className="made-state-line"><p className="hint" role="status">{state}</p><Explain label={t('A game animation')}>{TAKEN_INTRO(heroName)}</Explain></div> : <>{intro}<p className="hint" role="status">{state}</p></>;
  /** The card's note, then the panel's last line: what is saved (with Remove) and the way on. */
  const end = (savedLine: ReactNode) => <>
    {after}
    {(savedLine || link) && <div className="clip-foot">{savedLine}<span className="clip-foot-grow"/>{link}</div>}
  </>;
  if (check.error) return <div className="made-panel taken-panel">{waiting(t('Whether this clip can be replaced with a game animation could not be checked here: {reason}', { reason: check.error }))}<div className="made-actions"><button type="button" className="studio-action-box" onClick={check.again}>{t('Try again')}</button><OpenSettings error={check.cause} className="studio-action-box"/></div>{end(null)}</div>;
  if (!check.value) return <div className="made-panel taken-panel">{waiting(t('Checking whether this clip can be replaced with a game animation…'))}{end(null)}</div>;
  if (refusal) return <div className="made-panel taken-panel">
    <div className="made-plain" role="note"><Lead text={refusal}/></div>
    <div className="made-actions"><button type="button" className="studio-action-box" onClick={useCompiled}>{t('Use a compiled clip file instead')}</button></div>
    {end(saved && <p className="clip-foot-saved">{t('A clip taken from a game animation is saved for this clip.')} <button type="button" className="studio-action-box clip-danger" disabled={disabled} onClick={remove}>{t('Remove')}</button></p>)}
  </div>;

  const stretched = saved?.timing !== 'own_speed';
  const offeredWays = check.value.ways ?? [];
  // Where the game plays the clip: the check's places, else the catalog's (sent with the entry).
  const entryPlaces = (entry as AnimationEntry & { menu_places?: MenuPlace[] }).menu_places ?? [];
  const places = check.value.places?.length ? check.value.places : entryPlaces;
  const wayNote = places.includes('shop') && places.some(place => place !== 'shop') && !offeredWays.length ? NO_SHARED_WAY : null;
  const oneFrame = isOneFrame(entry.frames);
  // The ways of the clip's own length are listed where one is offered, or one is saved.
  const hasWays = offeredWays.length > 0 || Boolean(saved?.way);
  const ownLabel = t('{hero}’s own', { hero: heroName });
  const set = sources.value?.set;
  const setUsable = set ? set.members.filter(m => m.usable && m.target && m.clip).length : 0;
  const setText = set ? setWords(set, entries) : null;
  // "Take all" is offered only while the click would change something.
  const setTaken = Boolean(set && hero && takenSetUnchanged(project.customization.animations ?? [], set, hero));
  const savedSource = savedOwnName !== undefined ? ownSource(heroName, savedOwnName) : savedName || t('the other hero');
  /** The hero's own animations (never the replaced one), by kind, narrowed by the search and a kind. */
  const ownClips = own ? (sources.value?.clips ?? []).filter(c => c.usable && fold(c.clip) !== fold(target)) : [];
  const ownMatches = (query: string) => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    return ownClips.filter(c => words.every(w => `${c.name} ${c.label}`.toLowerCase().includes(w)));
  };
  const clipOption = (c: SourceClip, close: () => void) => <Option key={c.clip} selected={Boolean(chosenClip && fold(chosenClip.clip) === fold(c.clip))} disabled={!c.usable || disabled} pick={() => { pickClip(c); close(); }} label={shownClipName(c.name)}>
    <span className="taken-option-text">
      <span className="taken-option-head"><strong>{shownClipName(c.name)}</strong>{!own && c.rank === 0 && c.usable && <SameTag/>}</span>
      <small className="mono">{c.label} · {t('{value} s', { value: c.seconds.toFixed(2) })} · {tp(c.frames, { one: '{count} frame', other: '{count} frames' })}</small>
      {c.reason && <small className="taken-reason">{showMotionReason(c.reason)}</small>}
    </span>
  </Option>;
  const ownList = (query: string, close: () => void) => {
    const matches = ownMatches(query);
    const count = (id: string) => (id === 'all' ? matches.length : matches.filter(c => kindOf(c) === id).length);
    const listed = matches.filter(c => kind === 'all' || kindOf(c) === kind);
    const total = ownClips.length;
    return <>
      <div className="taken-kinds" role="group" aria-label={t('Kind of animation')}>
        {[{ id: 'all', title: m('All') }, ...KINDS].filter(k => k.id === 'all' || k.id === kind || count(k.id) > 0).map(k =>
          <button key={k.id} type="button" aria-pressed={kind === k.id} onClick={() => setKind(k.id)}>{k.id === 'all' ? t(k.title) : tc('clip group', k.title)} <span className="muted">{count(k.id)}</span></button>)}
      </div>
      <p className="hint taken-count">{query.trim()
        ? tp(total, { one: '{shown} of {count} animation match “{query}”', other: '{shown} of {count} animations match “{query}”' }, { shown: listed.length, query: query.trim() })
        : kind !== 'all' ? tp(total, { one: '{shown} of {count} animation', other: '{shown} of {count} animations' }, { shown: listed.length })
          : tp(total, { one: '{count} animation of {hero}', other: '{count} animations of {hero}' }, { hero: heroName })}</p>
      <ul className="taken-list" role="listbox" aria-label={t('{hero}’s animations', { hero: heroName })}>
        {KINDS.map(k => ({ ...k, clips: listed.filter(c => kindOf(c) === k.id) })).filter(k => k.clips.length).map(k => {
          const title = `${tc('clip group', k.title)} · ${k.clips.length}`;
          return <li key={k.id} role="presentation" className="taken-section">
            <span className="taken-sep" aria-hidden="true">{title}</span>
            <ul role="group" aria-label={title}>{k.clips.map(c => clipOption(c, close))}</ul>
          </li>;
        })}
      </ul>
    </>;
  };
  const lines = saved && shown ? takenLines(shown, heroName, stretched, savedOwnName, saved.way ? { way: saved.way, at: saved.hold_seconds } : undefined, Boolean(chosenClip?.menu_screen)) : [];
  const gets = saved && shown ? takenLayout(lines, shown, heroName, savedOwnName, saved.way) : null;
  const gameLength = t('{value} s', { value: entry.duration.toFixed(2) });
  // The steps of the card, numbered in the order they are shown (some show only in some states).
  let step = 0;
  const nextStep = () => ++step;
  const chosenWay = saved && !pending ? saved.way ? t(WAY_LIST.find(([way]) => way === saved.way)?.[1] ?? '') : oneFrame ? t('As the game plays it') : t(stretched ? FIT : PART) : '';
  const showTurn = Boolean(saved && !pending && ((check.value.turn && Boolean(saved.way)) || saved.turn === 'camera'));
  // A clip shown while the hero is hovered, and the camera could not be read: why no turn is offered, with Try again.
  const turnUnread = Boolean(saved?.way && !pending && !showTurn && check.value.unread && places.includes('hover'));
  return <div className="made-panel taken-panel">
    {!saved && !short && intro}
    {row && !saved && <StudioNote>{row.made ? t('Your clip made from your animation stays in use until you choose an animation here.') : t('Your compiled clip file stays in use until you choose an animation here.')}</StudioNote>}
    <div className="clip-cols">
      <div className="clip-col">
        <div className="taken-step">
          <div className="made-step-line">
            <StudioStep number={nextStep()} title={tc('made clip', 'Animation')} value={chosenClip ? `${shownClipName(chosenClip.name)} · ${t('{value} s', { value: chosenClip.seconds.toFixed(2) })}` : undefined}/>
            {short && <Explain label={tc('made clip', 'Animation')}>{!saved && <span className="made-explain-part">{TAKEN_INTRO(heroName)}</span>}<span className="made-explain-part">{t('from the game: {hero}’s own or another hero’s', { hero: heroName })}</span></Explain>}
          </div>
          {!short && <div className="hint taken-lab">{t('from the game: {hero}’s own or another hero’s', { hero: heroName })}</div>}
          <div className="taken-two">
            <Picker label={t('Hero')} search={t('Search heroes…')} disabled={disabled} empty={!hero} button={hero
              ? <><Mark name={own ? heroName : otherName || hero}/><span className="taken-picker-text"><strong>{own ? ownLabel : otherName || hero}</strong></span></>
              : <span className="taken-picker-text muted">{t('Choose a hero…')}</span>}>
              {(query, close) => <ul className="taken-list" role="listbox" aria-label={t('Heroes')}>
                {(!query.trim() || heroMatches(heroName, query)) && <Option selected={own} disabled={Boolean(ownRefusal)} pick={() => { pickOwn(); close(); }} label={ownLabel}>
                  <Mark name={heroName}/>
                  <span className="taken-option-text"><strong>{ownLabel}</strong>{ownRefusal && <small>{showMotionReason(ownRefusal)}</small>}</span>
                </Option>}
                {heroes.error ? <li role="presentation"><p className="hint" role="status">{t('The heroes could not be read: {reason}', { reason: heroes.error })}</p></li>
                  : !heroes.value ? <li role="presentation"><p className="hint" role="status">{t('Loading the heroes…')}</p></li>
                    : heroes.value.filter(h => heroMatches(h.name, query)).map(h =>
                      <Option key={h.hero} selected={fold(h.hero) === fold(hero)} disabled={!h.usable} pick={() => { pickHero(h); close(); }} label={shownHero(h.name)}>
                        <Mark name={shownHero(h.name)}/>
                        <span className="taken-option-text"><strong><ShownHeroLabel label={h.name}/></strong>{h.reason && <small>{heroReason(h.reason)}</small>}</span>
                      </Option>)}
              </ul>}
            </Picker>
            {sources.error ? <div className="made-line attention taken-set" role="status"><span>{sources.error}</span>{tryAgain(sources.cause)}</div>
              : <Picker label={tc('made clip', 'Animation')} disabled={disabled || !sources.value} empty={!chosenClip} search={own ? tp(ownClips.length, { one: 'Search {hero}’s {count} animation…', other: 'Search {hero}’s {count} animations…' }, { hero: heroName }) : otherName ? t('Search {hero}’s animations…', { hero: otherName }) : t('Search the hero’s animations…')} button={chosenClip
                ? <span className="taken-picker-text"><strong>{shownClipName(chosenClip.name)}</strong><span className="muted"> · {t('{value} s', { value: chosenClip.seconds.toFixed(2) })}</span></span>
                : <span className="taken-picker-text muted">{sources.loading ? otherName ? t('Loading {hero}’s animations…', { hero: otherName }) : t('Loading the hero’s animations…') : t('Choose an animation…')}</span>}>
                {(query, close) => !sources.value ? <p className="hint" role="status">{t('Loading the animations…')}</p>
                  : own ? ownList(query, close)
                  : <ul className="taken-list" role="listbox" aria-label={t('{hero}’s animations', { hero: otherName || t('The hero') })}>
                    {clipSections(sources.value.clips, query).map(section => <li key={section.title} role="presentation" className="taken-section">
                      <span className="taken-sep" aria-hidden="true">{tc('taken section', section.title)}</span>
                      <ul role="group" aria-label={tc('taken section', section.title)}>
                        {section.clips.map(c => clipOption(c, close))}
                      </ul>
                    </li>)}
                  </ul>}
              </Picker>}
          </div>
          {!own && heroInfo && !heroInfo.usable && <p className="made-line attention" role="status">{heroInfo.reason && heroReason(heroInfo.reason)}</p>}
          {!own && chosenClip?.rank === 0 && <p className="made-line ok taken-same"><span aria-hidden="true">✓ </span>{SAME_MOVE_LINE(heroName)}</p>}
          {pending && saved && <p className="hint taken-pending">{t('Your saved clip from {source} stays in use until you choose an animation of {hero}.', { source: savedSource, hero: otherName || t('this hero') })} <button type="button" className="studio-action-box" onClick={() => { pendingHeroes.delete(pendingKey); setPending(''); }}>{t('Keep the saved hero')}</button></p>}
          {saved && !pending && !own && <>
            <div className="taken-inline">
              <span className="taken-inline-key">{t('Arms and hands')}{short && <Explain label={t('Arms and hands')}>{armsWords(otherName || t('The other hero'), heroName)}</Explain>}</span>
              <span className="clip-choice-pair" role="group" aria-label={t('Arms and hands')}>
                <button type="button" aria-pressed={(saved.arms ?? 'source') === 'source'} disabled={disabled} onClick={() => option({ arms: 'source' })}>{t('From {hero}', { hero: otherName || t('the other hero') })}</button>
                <button type="button" aria-pressed={saved.arms === 'own'} disabled={disabled} onClick={() => option({ arms: 'own' })}>{t('Keep {hero}’s own', { hero: heroName })}</button>
              </span>
            </div>
            {!short && <div className="hint taken-dim">{armsWords(otherName || t('The other hero'), heroName)}</div>}
          </>}
          {!sources.error && Boolean(heroes.value?.unread || heroes.error) && <div className="made-plain taken-set" role="status">
            <span>{heroes.error ? t('The heroes could not be read: {reason}', { reason: heroes.error }) : t(HEROES_UNREAD)}</span>
            {tryAgain(heroes.cause)}
          </div>}
          {set && setText && !own && heroInfo?.usable && <div className="made-plain taken-set">
            <span>{setUsable < set.members.length
              ? <T text="<strong>{lead}</strong> ({members}). {usable}" values={{ lead: setText.lead, members: setText.members, usable: tp(setUsable, { one: '{count} of them can be taken from {hero}.', other: '{count} of them can be taken from {hero}.' }, { hero: otherName }) }}/>
              : <T text="<strong>{lead}</strong> ({members})." values={{ lead: setText.lead, members: setText.members }}/>}</span>
            {setUsable > 0 && (setTaken
              ? <span className="hint">{tp(setUsable, { one: 'All {count} are taken from {hero}.', other: 'All {count} are taken from {hero}.' }, { hero: otherName })}</span>
              : <button type="button" className="studio-action-box" disabled={disabled} onClick={takeAll}>{tp(setUsable, { one: 'Take all {count} from {hero}', other: 'Take all {count} from {hero}' }, { hero: otherName })}</button>)}
          </div>}
        </div>
        {saved && !pending && <div className="clip-sect">
          <div className="made-step-line">
            <StudioStep number={nextStep()} title={t('How it plays')} value={chosenWay}/>
            {short && places.length > 0 && <Explain label={t('How it plays')}>{places.map(place => t(PLACES[place])).join(' · ')}</Explain>}
          </div>
          {!short && places.length > 0 && <div className="hint taken-dim">{places.map(place => t(PLACES[place])).join(' · ')}</div>}
          {wayNote && <StudioNote>{t(wayNote)}</StudioNote>}
          {oneFrame && !hasWays
            ? <p className="hint taken-held">{heldPoseWords(otherName || t('the other hero'), heroName, savedOwnName)}</p>
            : <div className="taken-ways" role="group" aria-label={t('How it plays')}>
              {hasWays && <p className="taken-way-group">{t('As the game plays it ({length})', { length: gameLength })}</p>}
              {oneFrame
                ? <Way id="game" title={t('As the game plays it')} line={heldPoseWords(otherName || t('the other hero'), heroName, savedOwnName)} chosen={!saved.way} disabled={disabled} choose={() => option({ way: null })}/>
                : <>
                  <Way id="fit" title={t(FIT)} line={chosenWords(shown, heroName, true, undefined, !saved.way && stretched ? null : { clip: entry.duration, start: 0 })} reading={reading} chosen={!saved.way && stretched} disabled={disabled} choose={() => option({ way: null, timing: 'stretched', start_seconds: null })}/>
                  <Way id="part" title={t(PART)} line={noPart ?? chosenWords(shown, heroName, false, undefined, !saved.way && !stretched ? null : { clip: entry.duration, start: saved.start_seconds ?? 0 })} reading={reading && !noPart} reason={Boolean(noPart)} chosen={!saved.way && !stretched} disabled={disabled} choose={() => option({ way: null, timing: 'own_speed' })}>
                    <StartField value={saved.start_seconds ?? 0} latest={chosenSeconds !== null ? latestTakenStart(chosenSeconds, entry.duration) : null} disabled={disabled}
                      commit={value => option({ start_seconds: value })}/>
                  </Way>
                </>}
              {hasWays && <>
                <p className="taken-way-group">{chosenClip ? t('At its own length ({length}), on the menu screens', { length: t('{value} s', { value: chosenClip.seconds.toFixed(2) }) }) : t('At its own length, on the menu screens')}</p>
                {WAY_LIST.filter(([way]) => offeredWays.includes(way)).map(([way, label]) =>
                  <Way key={way} id={way} title={t(label)} line={chosenWords(shown, heroName, true, way)} chosen={saved.way === way} disabled={disabled} choose={() => saved.way !== way && option({ way })}>
                    {chosenClip && <MenuStrip length={chosenClip.seconds} game={entry.duration} held={way === 'hold' ? saved.hold_seconds ?? 0 : null} repeats={way === 'loop'} hero={heroName} places={check.value?.places ?? []} scrub={scrub}/>}
                    {way === 'hold' && <MomentField value={saved.hold_seconds ?? 0} length={chosenSeconds} disabled={disabled} commit={value => option({ hold_seconds: value })}/>}
                  </Way>)}
              </>}
            </div>}
        </div>}
      </div>
      {saved && !pending && <div className="clip-col">
        {showTurn && <div className="clip-sect">
          <StudioStep number={nextStep()} title={t('Turn')} value={saved.turn === 'camera' ? t('Towards the camera') : t('As the animation is made')}/>
          <span className="clip-choice-pair" role="group" aria-label={t('Turn')}>
            <button type="button" aria-pressed={saved.turn !== 'camera'} disabled={disabled} onClick={() => option({ turn: null })}>{t('As the animation is made')}</button>
            <button type="button" aria-pressed={saved.turn === 'camera'} disabled={disabled} onClick={() => option({ turn: 'camera' })}>{t('Towards the camera')}</button>
          </span>
          {check.value.leans && saved.turn !== 'camera' && <p className="hint">{t('{hero} stands leaning on the hero selection screen, and this pose leans as well. Choose "Towards the camera" to stand it upright.', { hero: heroName })}</p>}
        </div>}
        {turnUnread && <div className="made-line attention taken-set" role="status"><span>{shownReason(TAKEN_CAMERA_UNREAD)}</span><button type="button" className="studio-action-box" onClick={check.again}>{t('Try again')}</button></div>}
        <div className="clip-sect">
          <StudioStep number={nextStep()} title={t('What you get')}/>
          {current && current.error !== null && (isReplaced(current.error) || isMessage(current.error, EFFECTS_UNREAD) || isMessage(current.error, TAKEN_CAMERA_UNREAD)
            ? <div className="made-line attention taken-set" role="status"><span>{queueReason(current.error)}</span><button type="button" className="studio-action-box" onClick={() => { checkAgain(); setReportAttempt(value => value + 1); }}>{t('Try again')}</button></div>
            : <p className="made-line attention" role="status">{shownReason(current.error)}</p>)}
          <Gets gets={gets} reading={reading}/>
        </div>
        {about && <div className="clip-sect clip-about-sect">{about}</div>}
      </div>}
    </div>
    {!(saved && !pending) && about}
    {end(saved && !pending && <p className="clip-foot-saved"><span className="clip-foot-state">{savedOwnName !== undefined ? t('Taken from {source}.', { source: ownSource(heroName, savedOwnName) }) : t('Taken from {hero}.', { hero: savedSource })}</span> <button type="button" className="studio-action-box clip-danger" disabled={disabled} onClick={remove}>{t('Remove')}</button></p>)}
  </div>;
}

/** The lines of "What you get". While the report of another choice is read, its working line stands in
 * their place and they keep their room (`reportRoom`). Without a report (a choice that was refused)
 * they go, and the list of bones comes back open or closed as it was. */
function Gets({ gets, reading }: { gets: ReturnType<typeof takenLayout> | null; reading: boolean }) {
  const t = useT();
  const shown = useBefore(gets, reading);
  const [open, setOpen] = useState(false);
  if (!shown && !reading) return null;
  return <div className="report-room">
    {shown && <ul className="taken-gets" aria-label={t('What you get')} style={reading ? UNSEEN : undefined}>
      {shown.chips.map(chip => <li key={chip.id} className="taken-chip" title={chip.full}><span aria-hidden="true">✓</span>{chip.text}</li>)}
      {shown.notes.map((line, index) => <li key={`${line.id}-${index}`} className={`taken-note${line.warn ? ' warn' : line.mark === 'note' ? '' : ' ok'}`}>
        <span className="taken-note-mark" aria-hidden="true">{line.warn ? '!' : line.mark === 'note' ? '·' : '✓'}</span>
        <span className="made-text">{line.text}</span>
      </li>)}
      <li className="taken-bones"><details className="clip-fold" open={open} onToggle={event => setOpen(event.currentTarget.open)}>
        <summary><span>{t('Bones')}</span> <small>{shown.bonesLead}</small></summary>
        <ul>{shown.bones.map(line => <li key={line.id}>{line.text}</li>)}</ul>
      </details></li>
    </ul>}
    {reading && <p className="hint" role="status">{t('Reading what the app makes…')}</p>}
  </div>;
}

/** One way of the list "How it plays": its small drawing, its name and, while it is the chosen one,
 * its one sentence and its own controls. Choosing the chosen one again writes nothing. The sentence is
 * the button's description while the way is chosen or cannot work (`reason`); its name stays the title. */
export function Way({ id, title, line, reading = false, reason = false, chosen, disabled, choose, children }: {
  id: GlyphKind; title: string; line: string | null; /** Its sentence comes from a report that is being read: the last one keeps its room. */ reading?: boolean; /** Its sentence says why the way cannot work here: shown before it is chosen too, also in Short. */ reason?: boolean; chosen: boolean; disabled: boolean; choose: () => void; children?: ReactNode;
}) {
  const extra = chosen && children;
  const lineId = useId();
  // Full shows every way's sentence (quieter on the ways not chosen); Short only the chosen one's and a reason.
  const short = useShortExplanations();
  const before = useBefore(line, reading);
  const shownLine = (chosen || reason || !short) && before;
  return <div className={`taken-way${chosen ? ' on' : ''}`}>
    <button type="button" aria-label={title} aria-describedby={(chosen || reason) && line && !reading ? lineId : undefined} aria-pressed={chosen} disabled={disabled} onClick={() => { if (!chosen) choose(); }}>
      <Glyph kind={id}/>
      <span className="taken-way-text"><span className="taken-way-title">{title}</span>{shownLine && <span id={lineId} className="taken-way-line" style={reading ? UNSEEN : undefined}>{shownLine}</span>}</span>
      <span className="taken-way-dot" aria-hidden="true"/>
    </button>
    {extra && <div className="taken-way-extra">{extra}</div>}
  </div>;
}
export type GlyphKind = 'game' | 'fit' | 'part' | TakenWay;
/** The small drawing of a way: the frame is the game's length, the filled part the animation. */
function Glyph({ kind }: { kind: GlyphKind }) {
  const frame = <rect className="taken-glyph-frame" x="1" y="6" width="54" height="10" rx="3"/>;
  const fill = (x: number, width: number) => <rect className="taken-glyph-fill" x={x} y="6" width={width} height="10" rx="3"/>;
  return <svg className="taken-glyph" width="58" height="24" viewBox="0 -2 58 26" aria-hidden="true">
    {kind === 'game' && <>{frame}{fill(1, 12)}</>}
    {kind === 'fit' && <>{frame}{fill(1, 12)}<path className="taken-glyph-line" d="M52 2 L18 2 M22 -1 L17 2 L22 5"/></>}
    {kind === 'part' && <>{frame}{fill(17, 12)}</>}
    {kind === 'once' && <>{fill(1, 54)}<rect className="taken-glyph-end" x="50" y="3" width="3" height="16" rx="1"/></>}
    {kind === 'loop' && <>{fill(1, 54)}<path className="taken-glyph-line" d="M40 2 H12 M16 -1 L11 2 L16 5"/><path className="taken-glyph-line" d="M12 20 H42 M38 17 L43 20 L38 23"/></>}
    {kind === 'hold' && <>{frame}<rect className="taken-glyph-fill" x="20" y="2" width="3" height="18" rx="1"/></>}
  </svg>;
}

/** The reason in the language shown, its first sentence in bold, the rest plain. */
function Lead({ text }: { text: string }): ReactNode {
  const shown = showMotionReason(text), parts = leadCut(shown);
  return !parts ? shown : <><strong>{parts[0]}</strong>{parts[0].endsWith('。') ? '' : ' '}{parts[1]}</>;
}
const SameTag = () => <span className="taken-tag">{t('same move')}</span>;
const Mark = ({ name }: { name: string }) => <span className="taken-mark" aria-hidden="true">{initials(name)}</span>;

/** A searchable drop-down: the button shows the choice; the list opens under it, with a search
 * field, and closes on a choice, Escape, the button or a click outside. Opening it writes nothing. */
function Picker({ label, disabled, empty, button, search, children }: {
  /** The shown label, also its accessible name; `search` names its search field. */
  label: string; disabled: boolean; empty: boolean; button: ReactNode; search: string;
  children: (query: string, close: () => void) => ReactNode;
}) {
  const [open, setOpen] = useState(false), [query, setQuery] = useState('');
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const outside = (event: MouseEvent) => { if (box.current && !box.current.contains(event.target as Node)) setOpen(false); };
    document.addEventListener('mousedown', outside);
    return () => document.removeEventListener('mousedown', outside);
  }, [open]);
  const close = () => { setOpen(false); setQuery(''); };
  return <div className="taken-anchor" ref={box} onKeyDown={event => { if (event.key === 'Escape' && open) { event.stopPropagation(); close(); } }}>
    <button type="button" className={`taken-picker${empty ? ' empty' : ''}`} aria-label={label} aria-haspopup="listbox" aria-expanded={open} disabled={disabled && !open} onClick={() => (open ? close() : setOpen(true))}>
      {button}<span className="taken-caret" aria-hidden="true">▾</span>
    </button>
    {open && <div className="taken-pop" role="dialog" aria-label={t('Choose: {label}', { label })}>
      <input className="taken-search" type="search" aria-label={search} placeholder={search} value={query} autoFocus onChange={event => setQuery(event.target.value)}/>
      {children(query, close)}
    </div>}
  </div>;
}
function Option({ selected, disabled, pick, label, children }: { selected: boolean; disabled: boolean; pick: () => void; label: string; children: ReactNode }) {
  const choose = () => { if (!disabled) pick(); };
  return <li role="option" aria-label={label} aria-selected={selected} aria-disabled={disabled} tabIndex={disabled ? -1 : 0} className={`taken-option${selected ? ' selected' : ''}${disabled ? ' refused' : ''}`}
    onClick={choose} onKeyDown={event => { if (event.key === 'Enter' || event.key === ' ') { event.preventDefault(); choose(); } }}>{children}</li>;
}
/** The start of the part that plays, in seconds: written once, on Enter or when the field is left. Off while the animation's
 * length is not known, and where the part can only start at the beginning (a later saved start can still be taken back). */
function StartField({ value, latest, disabled, commit }: { value: number; latest: number | null; disabled: boolean; commit: (value: number) => void }) {
  const [draft, setDraft] = useSavedDraft(value, saved => saved.toFixed(2));
  const done = () => {
    // Not changed: the field shows two decimals of a value that can have more.
    if (draft === value.toFixed(2)) return;
    const number = Number(draft);
    if (!Number.isFinite(number) || draft.trim() === '') { setDraft(value.toFixed(2)); return; }
    const held = Math.max(0, Math.min(latest ?? value, number));
    if (Math.abs(held - value) < 0.0005) { setDraft(value.toFixed(2)); return; }
    commit(held);
  };
  return <label className="taken-start">
    <span>{t('Starts at')}</span>
    <input type="number" aria-label={t('Where the part starts (seconds)')} min={0} max={latest ?? undefined} step={0.01} value={draft} disabled={disabled || latest === null || (latest <= 0 && value <= 0)}
      onChange={event => setDraft(event.target.value)} onBlur={done} onKeyDown={event => { if (event.key === 'Enter') { event.preventDefault(); done(); } }}/>
    <span className="muted">s{latest !== null && (latest > 0 || value > 0) ? ` ${t('(0 to {latest} s)', { latest: latest.toFixed(2) })}` : ''}</span>
  </label>;
}
