// i18n-area: motion
import { useEffect, useId, useRef, useState, type ReactNode } from 'react';
import { api } from '../api';
import { m, mc, t, tc, tp, useT } from '../i18n';
import { T } from '../i18n/T';
import { heroMatches, shownHero, useGameNames } from '../i18n/gameNames';
import { ShownHeroLabel } from '../components/HeroPicker';
import type { Project, ResourceReplacement } from '../models';
import type { AnimationEntry } from '../components/AssetCatalog';
import { isMessage, messageOf } from './madeRows';
import { shownClipName } from './clipNameTexts';
import { NewestQueue, isDropped } from './madeQueue';
import { heroModel, latestTakenStart, takenOf, takenRow, takenSetRows, takenSetUnchanged, withTaken, type TakenChange } from './takenRows';
import { MenuStrip, MomentField } from './MenuStrip';
import { TAKEN_SUPERSEDED, type MenuPlace, type SourceClip, type SourceHero, type TakenClipCheck, type TakenReport, type TakenSources, type TakenWay } from './takenTypes';
import { armsWords, chosenWords, clipSections, heldPoseWords, initials, isOneFrame, ownSource, setWords, takenLayout, takenLines } from './takenWords';
import { GROUPS } from './motionCatalog';
import { leadCut, showMotionReason } from './reasonTexts';

/** What the page remembers for this session (never saved): the hero picked before an animation
 * of it is chosen, per project and clip, and the lists already read, so coming back to a clip asks
 * nothing again. */
const pendingHeroes = new Map<string, string>();
const heroLists = new Map<string, SourceHero[]>();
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

type Load<Value> = { key: string; value: Value | null; error: string | null };
/** One read per key through its own queue (one request at a time, the newest waiting one wins);
 * kept for the session in `store`. Nothing is asked while `key` is empty. */
function useRead<Value>(key: string, store: Map<string, Value>, read: () => Promise<Value>): Load<Value> & { loading: boolean } {
  const queue = useRef(new NewestQueue());
  const [state, setState] = useState<Load<Value>>(() => ({ key, value: key ? store.get(key) ?? null : null, error: null }));
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  useEffect(() => {
    if (!key) { queue.current.drop(); return; }
    const held = store.get(key);
    // A read still running for another key: its late answer must not land here.
    if (held) { queue.current.drop(); setState({ key, value: held, error: null }); return; }
    setState({ key, value: null, error: null });
    queue.current.ask(read).then(
      value => { store.set(key, value); if (alive.current) setState(old => (old.key === key ? { key, value, error: null } : old)); },
      error => { if (alive.current && !isDropped(error) && !isMessage(error, TAKEN_SUPERSEDED)) setState(old => (old.key === key ? { key, value: null, error: messageOf(error) } : old)); });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the key names what is read
  }, [key]);
  const current = state.key === key ? state : { key, value: null, error: null };
  return { ...current, loading: Boolean(key) && !current.value && !current.error };
}

/** "A game animation" in the clip's card: whose animation (this hero's own, or another hero's) and
 * which, the arms and hands (another hero only), the set, how it plays as one list (the game's
 * length filled or a part of it, or a way of its own length on a menu screen), and what the app
 * makes (only from the engine's report). Opening this panel asks whether the clip can be taken and
 * the hero list (lease-free, no Blender); choosing a hero or the hero's own animations asks for the
 * clips and writes NOTHING; choosing an animation writes the row (one step); each later option is
 * one step; "Take all" writes every row of the set in one step. */
export function TakeClip({ project, entry, entries, heroName, row, disabled, write, writeRows, remove, useCompiled, fail, named, scrub, after, link }: {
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
  const heroInfo: SourceHero | null = own ? { hero, name: heroName, usable: !ownRefusal, reason: ownRefusal ?? undefined } : heroes.value?.find(h => fold(h.hero) === fold(hero)) ?? null;
  const [kind, setKind] = useState('all');

  // The report of the saved row (no Blender, no lease), asked again only when `taken` changes.
  const reportQueue = useRef(new NewestQueue());
  const reportKey = saved ? `${fold(target)}|${JSON.stringify(saved)}` : '';
  const [report, setReport] = useState<{ key: string; value: TakenReport | null; error: string | null; loading: boolean }>({ key: '', value: null, error: null, loading: false });
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  useEffect(() => {
    if (!reportKey || !row) { reportQueue.current.drop(); return; }
    const key = reportKey, asked = row;
    setReport(old => ({ key, value: old.value, error: null, loading: true }));
    reportQueue.current.ask(() => api.takenClipReport(projectRef.current, target, asked)).then(
      value => { if (alive.current) setReport({ key, value, error: null, loading: false }); },
      error => { if (alive.current && !isDropped(error) && !isMessage(error, TAKEN_SUPERSEDED)) setReport(old => ({ key, value: old.value, error: messageOf(error), loading: false })); });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the key holds the clip and `taken`
  }, [reportKey]);
  const shown = saved ? report.value : null;
  const current = report.key === reportKey ? report : null;

  const otherName = own ? heroName : shownHero(heroInfo?.name ?? shown?.source_name ?? '');
  const savedName = shownHero(saved ? heroes.value?.find(h => fold(h.hero) === fold(saved.hero))?.name ?? shown?.source_name ?? '' : '');
  useEffect(() => { if (savedName) named?.(savedName); }, [savedName, named]);
  const chosenClip = saved && fold(saved.hero) === fold(hero) ? sources.value?.clips.find(c => fold(c.clip) === fold(saved.clip)) ?? null : null;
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

  const intro = <p className="hint made-intro">{TAKEN_INTRO(heroName)}</p>;
  /** The card's note, then the panel's last line: what is saved (with Remove) and the way on. */
  const end = (savedLine: ReactNode) => <>
    {after}
    {(savedLine || link) && <div className="clip-foot">{savedLine}<span className="clip-foot-grow"/>{link}</div>}
  </>;
  if (check.error) return <div className="made-panel taken-panel">{intro}<p className="hint" role="status">{t('Whether this clip can be replaced with a game animation could not be checked here: {reason}', { reason: check.error })}</p>{end(null)}</div>;
  if (!check.value) return <div className="made-panel taken-panel">{intro}<p className="hint" role="status">{t('Checking whether this clip can be replaced with a game animation…')}</p>{end(null)}</div>;
  if (refusal) return <div className="made-panel taken-panel">
    <div className="made-plain" role="note"><Lead text={refusal}/></div>
    <div className="made-actions"><button type="button" onClick={useCompiled}>{t('Use a compiled clip file instead')}</button></div>
    {end(saved && <p className="clip-foot-saved">{t('A clip taken from a game animation is saved for this clip.')} <button type="button" className="tertiary" disabled={disabled} onClick={remove}>{t('Remove')}</button></p>)}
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
  const savedSource = savedOwnName !== undefined ? ownSource(heroName, savedOwnName) : shown?.source_name ? shownHero(shown.source_name) : t('the other hero');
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
  const lines = saved && shown ? takenLines(shown, heroName, stretched, savedOwnName, saved.way ? { way: saved.way, at: saved.hold_seconds } : undefined) : [];
  const gets = saved && shown ? takenLayout(lines, shown, heroName, savedOwnName, saved.way) : null;
  const gameLength = t('{value} s', { value: entry.duration.toFixed(2) });
  return <div className="made-panel taken-panel">
    {!saved && intro}
    {row && !saved && <p className="hint">{row.made ? t('Your clip made from your animation stays in use until you choose an animation here.') : t('Your compiled clip file stays in use until you choose an animation here.')}</p>}
    <p className="taken-lab">{tc('made clip', 'Animation')} <small>{t('from the game: {hero}’s own or another hero’s', { hero: heroName })}</small></p>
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
                  <span className="taken-option-text"><strong><ShownHeroLabel label={h.name}/></strong>{h.reason && <small>{showMotionReason(h.reason)}</small>}</span>
                </Option>)}
        </ul>}
      </Picker>
      {sources.error ? <p className="made-line attention" role="status">{sources.error}</p>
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
    {!own && heroInfo && !heroInfo.usable && <p className="made-line attention" role="status">{heroInfo.reason && showMotionReason(heroInfo.reason)}</p>}
    {!own && chosenClip?.rank === 0 && <p className="made-line ok taken-same"><span aria-hidden="true">✓ </span>{SAME_MOVE_LINE(heroName)}</p>}
    {pending && saved && <p className="hint taken-pending">{t('Your saved clip from {source} stays in use until you choose an animation of {hero}.', { source: savedSource, hero: otherName || t('this hero') })} <button type="button" className="tertiary" onClick={() => { pendingHeroes.delete(pendingKey); setPending(''); }}>{t('Keep the saved hero')}</button></p>}
    {saved && !pending && !own && <>
      <div className="taken-inline">
        <span className="taken-inline-key">{t('Arms and hands')}</span>
        <span className="studio-view-group taken-eq" role="group" aria-label={t('Arms and hands')}>
          <button type="button" aria-pressed={(saved.arms ?? 'source') === 'source'} disabled={disabled} onClick={() => option({ arms: 'source' })}>{t('From {hero}', { hero: otherName || t('the other hero') })}</button>
          <button type="button" aria-pressed={saved.arms === 'own'} disabled={disabled} onClick={() => option({ arms: 'own' })}>{t('Keep {hero}’s own', { hero: heroName })}</button>
        </span>
      </div>
      <p className="hint taken-dim">{armsWords(otherName || t('The other hero'), heroName)}</p>
    </>}
    {set && setText && !own && heroInfo?.usable && <div className="made-plain taken-set">
      <span>{setUsable < set.members.length
        ? <T text="<strong>{lead}</strong> ({members}). {usable}" values={{ lead: setText.lead, members: setText.members, usable: tp(setUsable, { one: '{count} of them can be taken from {hero}.', other: '{count} of them can be taken from {hero}.' }, { hero: otherName }) }}/>
        : <T text="<strong>{lead}</strong> ({members})." values={{ lead: setText.lead, members: setText.members }}/>}</span>
      {setUsable > 0 && (setTaken
        ? <span className="hint">{tp(setUsable, { one: 'All {count} are taken from {hero}.', other: 'All {count} are taken from {hero}.' }, { hero: otherName })}</span>
        : <button type="button" disabled={disabled} onClick={takeAll}>{tp(setUsable, { one: 'Take all {count} from {hero}', other: 'Take all {count} from {hero}' }, { hero: otherName })}</button>)}
    </div>}
    {saved && !pending && <>
      <div className="clip-sect">
        <h4>{t('How it plays')}</h4>
        {places.length > 0 && <p className="hint taken-dim">{places.map(place => t(PLACES[place])).join(' · ')}</p>}
        {wayNote && <p className="hint">{t(wayNote)}</p>}
        {oneFrame && !hasWays
          ? <p className="hint taken-held">{heldPoseWords(otherName || t('the other hero'), heroName, savedOwnName)}</p>
          : <div className="taken-ways" role="group" aria-label={t('How it plays')}>
            {hasWays && <p className="taken-way-group">{t('As the game plays it ({length})', { length: gameLength })}</p>}
            {oneFrame
              ? <Way id="game" title={t('As the game plays it')} line={heldPoseWords(otherName || t('the other hero'), heroName, savedOwnName)} chosen={!saved.way} disabled={disabled} choose={() => option({ way: null })}/>
              : <>
                <Way id="fit" title={t(FIT)} line={chosenWords(shown, heroName, true)} chosen={!saved.way && stretched} disabled={disabled} choose={() => option({ way: null, timing: 'stretched', start_seconds: null })}/>
                <Way id="part" title={t(PART)} line={chosenWords(shown, heroName, false)} chosen={!saved.way && !stretched} disabled={disabled} choose={() => option({ way: null, timing: 'own_speed' })}>
                  <StartField key={`${saved.start_seconds ?? 0}`} value={saved.start_seconds ?? 0} latest={shown ? latestTakenStart(shown.made.action_seconds, shown.made.clip_seconds) : null} disabled={disabled}
                    commit={value => option({ start_seconds: value })}/>
                </Way>
              </>}
            {hasWays && <>
              <p className="taken-way-group">{chosenClip ? t('At its own length ({length}), on the menu screens', { length: t('{value} s', { value: chosenClip.seconds.toFixed(2) }) }) : t('At its own length, on the menu screens')}</p>
              {WAY_LIST.filter(([way]) => offeredWays.includes(way)).map(([way, label]) =>
                <Way key={way} id={way} title={t(label)} line={chosenWords(shown, heroName, true, way)} chosen={saved.way === way} disabled={disabled} choose={() => saved.way !== way && option({ way })}>
                  {chosenClip && <MenuStrip length={chosenClip.seconds} game={entry.duration} held={way === 'hold' ? saved.hold_seconds ?? 0 : null} repeats={way === 'loop'} hero={heroName} places={check.value?.places ?? []} scrub={scrub}/>}
                  {way === 'hold' && <MomentField key={String(saved.hold_seconds ?? 0)} value={saved.hold_seconds ?? 0} length={chosenClip?.seconds ?? null} disabled={disabled} commit={value => option({ hold_seconds: value })}/>}
                </Way>)}
            </>}
          </div>}
        {((check.value.turn && Boolean(saved.way)) || saved.turn === 'camera') && <div className="taken-inline">
          <span className="taken-inline-key">{t('Turn')}</span>
          <span className="studio-view-group taken-eq" role="group" aria-label={t('Turn')}>
            <button type="button" aria-pressed={saved.turn !== 'camera'} disabled={disabled} onClick={() => option({ turn: null })}>{t('As the animation is made')}</button>
            <button type="button" aria-pressed={saved.turn === 'camera'} disabled={disabled} onClick={() => option({ turn: 'camera' })}>{t('Towards the camera')}</button>
          </span>
        </div>}
      </div>
      <div className="clip-sect">
        <h4>{t('What you get')}</h4>
        {current?.error && <p className="made-line attention" role="status">{current.error}</p>}
        {gets ? <ul className="taken-gets" aria-label={t('What you get')}>
          {gets.chips.map(chip => <li key={chip.id} className="taken-chip" title={chip.full}><span aria-hidden="true">✓</span>{chip.text}</li>)}
          {gets.notes.map((line, index) => <li key={`${line.id}-${index}`} className={`taken-note${line.warn ? ' warn' : line.mark === 'note' ? '' : ' ok'}`}>
            <span className="taken-note-mark" aria-hidden="true">{line.warn ? '!' : line.mark === 'note' ? '·' : '✓'}</span>
            <span className="made-text">{line.text}</span>
          </li>)}
          <li className="taken-bones"><details className="clip-fold">
            <summary><span>{t('Bones')}</span> <small>{gets.bonesLead}</small></summary>
            <ul>{gets.bones.map(line => <li key={line.id}>{line.text}</li>)}</ul>
          </details></li>
        </ul> : current?.loading ? <p className="hint" role="status">{t('Reading what the app makes…')}</p> : null}
      </div>
    </>}
    {end(saved && !pending && <p className="clip-foot-saved">{savedOwnName !== undefined ? t('Taken from {source}.', { source: ownSource(heroName, savedOwnName) }) : t('Taken from {hero}.', { hero: shown?.source_name ? shownHero(shown.source_name) : otherName })} <button type="button" className="tertiary" disabled={disabled} onClick={remove}>{t('Remove')}</button></p>)}
  </div>;
}

/** One way of the list "How it plays": its small drawing, its name and, while it is the chosen one,
 * its one sentence and its own controls. Choosing the chosen one again writes nothing. The sentence is
 * the button's description while the way is chosen; its name stays the title. */
export function Way({ id, title, line, chosen, disabled, choose, children }: {
  id: GlyphKind; title: string; line: string | null; chosen: boolean; disabled: boolean; choose: () => void; children?: ReactNode;
}) {
  const extra = chosen && children;
  const lineId = useId();
  const shownLine = chosen && line;
  return <div className={`taken-way${chosen ? ' on' : ''}`}>
    <button type="button" aria-label={title} aria-describedby={shownLine ? lineId : undefined} aria-pressed={chosen} disabled={disabled} onClick={choose}>
      <Glyph kind={id}/>
      <span className="taken-way-text"><span className="taken-way-title">{title}</span>{shownLine && <span id={lineId} className="taken-way-line">{line}</span>}</span>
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
/** The start of the part that plays, in seconds: written once, on Enter or when the field is left. */
function StartField({ value, latest, disabled, commit }: { value: number; latest: number | null; disabled: boolean; commit: (value: number) => void }) {
  const [draft, setDraft] = useState(value.toFixed(2));
  const done = () => {
    const number = Number(draft);
    if (!Number.isFinite(number) || draft.trim() === '') { setDraft(value.toFixed(2)); return; }
    const held = Math.max(0, latest === null ? number : Math.min(latest, number));
    if (Math.abs(held - value) < 0.0005) { setDraft(value.toFixed(2)); return; }
    commit(held);
  };
  return <label className="taken-start">
    <span>{t('Starts at')}</span>
    <input type="number" aria-label={t('Where the part starts (seconds)')} min={0} max={latest ?? undefined} step={0.01} value={draft} disabled={disabled}
      onChange={event => setDraft(event.target.value)} onBlur={done} onKeyDown={event => { if (event.key === 'Enter') { event.preventDefault(); done(); } }}/>
    <span className="muted">s{latest !== null ? ` ${t('(0 to {latest} s)', { latest: latest.toFixed(2) })}` : ''}</span>
  </label>;
}
