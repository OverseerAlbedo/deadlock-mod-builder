// i18n-area: motion
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { shownClipName } from './clipNameTexts';
import { m, mc, t, tc, tp, useT } from '../i18n';
import { T } from '../i18n/T';
import { sentences } from '../build/words';
import { openFor } from '../dialogs';
import { api } from '../api';
import { shownReason } from '../components/Notifications';
import { extensions } from '../components/FilePathInput';
import type { FitReport } from './motionTypes';
import { fitReason, shownCheck } from './fitTexts';
import { fileIsThere, GONE_REPLACE, isFileGone } from '../extras/goneFiles';
import { seconds, shortPath, STATE_WORDS, STOPS, type ClipItem, type ClipState } from './motionCatalog';
import { ReachBadge } from '../components/ReachBadge';
import { rowBadge } from '../components/reach';
import { nameList } from '../build/words';
import { shownHero, useGameNames } from '../i18n/gameNames';
import { StudioNote, StudioStep, StudioValue } from '../studio/StudioGrammar';
import { LongExplain, useShortExplanations } from './ClipExplain';

/** A fit check's status (English; shown with `tc('fit status', word)`). */
const STATUS_WORDS = {pass: mc('fit status', 'checked'), fail: mc('fit status', 'does not fit'), not_checked: mc('fit status', 'not checked'), after_compile: mc('fit status', 'checked at build')} as const;
const MARKS = {pass: '✓', fail: '!', not_checked: '–', after_compile: '…'} as const;
/** The quiet line for a clip compiled from the user's own animation (a .vnmclip with its DMX), the one
 * kind of replacement not yet tried in game; replaced compiled clips play in game as expected. */
export const AUTHORED_UNTRIED = m('Your animation is compiled into this clip at build: check it in a match.');
/** A saved replacement that names an animation document (.vnmclip), compiled at build. */
/** Under the clip's name when other heroes play it too ({heroes}: their names). */
export const ALSO_USED_BY = m('Also used by: {heroes}.');
/** The badge of a clip other heroes' graphs play (reach table, `animations`). */
const CLIP_BADGE = rowBadge('animations', 'proven');
export const authoredSource =(source: string | undefined) => /\.vnmclip$/i.test(source?.trim() ?? '');

/** Taking a clip file: a drop on `node` or the file dialog, checked by the app's intake. */
function useClipFile(disabled: boolean, choose: (path: string) => void, fail: (title: string, error: unknown) => void) {
  const node = useRef<HTMLDivElement>(null);
  const [checking, setChecking] = useState(false);
  const latest = useRef({disabled, choose, fail, checking});
  latest.current = {disabled, choose, fail, checking};
  async function commit(path: string) {
    if (latest.current.disabled || latest.current.checking) return;
    setChecking(true);
    try { const taken = await api.validateAssetPath(path.trim(), 'animation'); fileIsThere(taken); latest.current.choose(taken); }
    catch (error) { latest.current.fail(m('Could not use this file as a clip'), error); }
    finally { setChecking(false); }
  }
  const commitRef = useRef(commit); commitRef.current = commit;
  useEffect(() => {
    const element = node.current;
    const drop = (event: Event) => { const paths = (event as CustomEvent<string[]>).detail; if (paths.length === 1) void commitRef.current(paths[0]); else latest.current.fail(m('Choose one clip'), 'Drop one clip file here.'); };
    element?.addEventListener('dmb-file-drop', drop);
    return () => element?.removeEventListener('dmb-file-drop', drop);
  }, []);
  async function browse() {
    try {
      const path = await openFor('animation-clip', {title: t('Replacement clip'), multiple: false, filters: [{name: t('Animation clip'), extensions: extensions.animation}]});
      if (typeof path === 'string') await commit(path);
    } catch (error) { latest.current.fail(m('Could not choose a clip'), error); }
  }
  return {node, checking, commit: (path: string) => commitRef.current(path), browse};
}

/** The drop target and file button for a clip that is not replaced yet. */
function ReplaceDrop({disabled, choose, fail}: {disabled: boolean; choose: (path: string) => void; fail: (title: string, error: unknown) => void}) {
  const t = useT();
  const file = useClipFile(disabled, choose, fail);
  return <div className="clip-drop" ref={file.node} data-native-drop={disabled ? undefined : 'animation'}>
    <p>{t('Drop a compiled clip (.vnmclip_c) here, or a .vnmclip that names your animation DMX')}</p>
    <button type="button" className="studio-action-box" disabled={disabled || file.checking} onClick={() => void file.browse()}>{file.checking ? t('Checking…') : t('Choose a file…')}</button>
  </div>;
}

/** A file name cut in the middle, the extension and the last letters kept. */
export function fileNameParts(path: string): [string, string] {
  const name = path.split(/[\\/]/).pop() ?? path;
  const ext = /\.[^.]+$/.exec(name)?.[0] ?? '';
  const stem = name.slice(0, name.length - ext.length), cut = Math.max(0, stem.length - 4);
  return [stem.slice(0, cut), stem.slice(cut) + ext];
}

/** The saved replacement file: its name over the card's width (full path as the tooltip), then Edit
 * path, Replace… and Remove. A file dropped on it replaces it. */
function ReplacementFile({path, label, disabled, choose, remove, fail}: {path: string; label: string; disabled: boolean; choose: (path: string) => void; remove: () => void; fail: (title: string, error: unknown) => void}) {
  const t = useT();
  const file = useClipFile(disabled, choose, fail);
  const [editing, setEditing] = useState(false), [draft, setDraft] = useState(path);
  useEffect(() => { setDraft(path); }, [path]);
  const [start, end] = fileNameParts(path);
  const commit = () => { setEditing(false); if (draft.trim() && draft.trim() !== path) void file.commit(draft); else setDraft(path); };
  return <div className="clip-file" ref={file.node} data-native-drop={disabled ? undefined : 'animation'} role="group" aria-label={label}>
    {editing
      ? <input className="clip-file-input mono" aria-label={label} value={draft} autoFocus onChange={event => setDraft(event.target.value)} onBlur={commit} onKeyDown={event => { if (event.key === 'Enter') { event.preventDefault(); commit(); } else if (event.key === 'Escape') { setDraft(path); setEditing(false); } }}/>
      : <span className="clip-file-name mono" title={path}><span className="clip-file-start">{start}</span><span className="clip-file-end">{end}</span></span>}
    <span className="clip-file-actions">
      <button type="button" className="studio-action-box" disabled={disabled || file.checking} onClick={() => setEditing(!editing)}>{editing ? t('Done') : t('Edit path')}</button>
      <button type="button" className="studio-action-box" disabled={disabled || file.checking} onClick={() => void file.browse()}>{file.checking ? t('Checking…') : t('Replace…')}</button>
      <button type="button" className="studio-action-box clip-danger" disabled={disabled} onClick={remove}>{t('Remove')}</button>
    </span>
  </div>;
}

function FitList({fit}: {fit: FitReport | 'checking' | Error | undefined}) {
  const t = useT();
  if (fit === undefined || fit === 'checking') return <p className="hint" role="status">{t('Checking the file against the game’s clip…')}</p>;
  if (fit instanceof Error) return <p className="hint" role="status">{t('The fit could not be checked here: {reason} The build checks it again.', {reason: shownReason(fit.cause)})}</p>;
  return <>
    <ul className="clip-checks" aria-label={t('Fit checks')}>
      {fit.checks.map(check => <li key={check.id} className={check.status}>
        <span className="clip-check-mark" aria-hidden="true">{MARKS[check.status]}</span>
        <span className="clip-check-label">{shownCheck(check.label)}</span>
        <span className="clip-check-status">{tc('fit status', STATUS_WORDS[check.status])}</span>
      </li>)}
    </ul>
    {fit.fits
      ? fit.kind === 'authored'
        ? <div className="clip-verdict quiet" role="status"><T text="<strong>Checked after compiling, at build.</strong> The steps before compiling pass; the build compiles your clip and refuses it if it does not fit."/></div>
        : <div className="clip-verdict ok" role="status"><T text="<strong>Fits:</strong> only the poses differ from the game’s clip."/></div>
      : <div className="clip-verdict attention" role="status"><T text="<strong>The build stops on a clip that does not fit.</strong> {reason} The game reads sounds, effects and movement from these values, so only the poses may differ. Make the clip again, or switch it off above." values={{reason: fit.reason && fitReason(fit.reason)}}/></div>}
  </>;
}

/** The selected clip's card: its name with Include in build, the three ways to replace it as tabs,
 * the shown way's own part, the way on to Build & install, and what the clip is behind a fold.
 * Writes only through `choose`, `remove` and `include` (the saved row format). */
/** How the replacement is made: a compiled clip file, made from the user's animation, or taken from an animation already in the game (this hero's own or another hero's). */
export type ReplacementRoute = 'file' | 'make' | 'taken';
const ROUTES: readonly [ReplacementRoute, string][] = [['file', m('A compiled clip file')], ['make', m('Make it from my animation')], ['taken', m('A game animation')]];

export function ClipCard({item, state, reason, fit, nothingReplaced, disabled, fail, choose, remove, include, next, route = 'file', setRoute, makePanel, takenPanel, clothNote}: {
  item: ClipItem | null; state: ClipState; /** Why it is refused (the badge's tooltip). */ reason?: string; fit: FitReport | 'checking' | Error | undefined; nothingReplaced: boolean; disabled: boolean;
  fail: (title: string, error: unknown) => void; choose: (path: string) => void; remove: () => void; include: (on: boolean) => void;
  next?: () => void;
  /** The shown route; flipping it writes nothing. Without `setRoute` the switch is not shown. */
  route?: ReplacementRoute; setRoute?: (route: ReplacementRoute) => void;
  /** "Make it from my animation", shown on the make route. */
  makePanel?: ReactNode;
  /** "A game animation", shown on the taken route: given the card's note and its way on, which it
   * shows at its own end (the note above its last line, the way on at that line's end). */
  takenPanel?: (slots: {after: ReactNode; link: ReactNode; about: ReactNode}) => ReactNode;
  /** The note that the hero's cloth can stay behind under this replacement (`ClothNote`), when it can. */
  clothNote?: ReactNode;
}) {
  const t = useT();
  const short = useShortExplanations();
  useGameNames();
  if (!item) return <section className="studio-card clip-card" aria-label={t('Clip')}><p className="hint">{t('Choose a clip from the list to see it, replace it or check a replacement.')}</p></section>;
  const {entry, row} = item;
  // Other heroes whose own graphs play this clip (read from the game): the game uses one file for them all.
  const users = entry.also_used_by ?? [];
  const made =Boolean(row?.made), taken = Boolean(row?.taken);
  const shownRoute: ReplacementRoute = setRoute ? route : 'file';
  const elsewhere = t('An animation in a Blender, FBX or glTF file can be made into this clip instead (Make it from my animation), or the move taken from an animation already in the game (A game animation).');
  const tone = state === 'replaced' ? 'changed' : STOPS.includes(state) ? 'attention' : state === 'off' ? 'quiet' : 'ok';
  // The file way's explanation: in Short its "?" ends the tabs' line (never a line of its own); in Full the line under the file box.
  const fileText = sentences(row && !made && !taken
    ? t('A compiled clip (.vnmclip_c), or a .vnmclip that names your animation DMX, made for this hero’s skeleton.')
    : t('The clip must be made for this hero’s skeleton, with the same length, events and root motion as the original: only the poses may differ.'), setRoute ? elsewhere : '');
  const fileExplain = <LongExplain label={t('A compiled clip file')}>{fileText}</LongExplain>;
  const fileOnTabs = short && Boolean(setRoute) && shownRoute === 'file';
  const fileLine = fileOnTabs ? null : <div className="hint clip-explain-line">{fileExplain}</div>;
  const tabs = setRoute && <div className="clip-tabs" role="group" aria-label={t('How the replacement is made')}>
    {ROUTES.map(([id, label]) => <button key={id} type="button" aria-pressed={shownRoute === id} onClick={() => setRoute(id)}>{t(label)}</button>)}{fileOnTabs && fileExplain}
  </div>;
  // A saved row is used by the next build: the way on to Build & install ends the card's last line.
  const link = row && next ? <button type="button" className="studio-action-box clip-build-link" onClick={next}>{t('Open Build & install')} <span aria-hidden="true">→</span></button> : null;
  const foot = <>{clothNote}{link && <div className="clip-foot"><span className="clip-foot-grow"/>{link}</div>}</>;
  // About this clip: in the right column of a taken animation, above the last line of a made one, else at the end.
  const about = <details className="clip-fold clip-about-fold">
    <summary><span>{t('About this clip')}</span> <span className="clip-fold-values"><StudioValue>{seconds(entry.duration)}</StudioValue><StudioValue>{tp(entry.frames, {one: '{count} frame', other: '{count} frames'})}</StudioValue><StudioValue>{tp(entry.tracks, {one: '{count} bone track', other: '{count} bone tracks'})}</StudioValue></span></summary>
    <dl className="clip-about">
      <dt>{t('Length')}</dt><dd>{seconds(entry.duration)} · {tp(entry.frames, {one: '{count} frame', other: '{count} frames'})}</dd>
      <dt>{t('Bone tracks')}</dt><dd>{entry.tracks}</dd>
      <dt>{t('Events')}</dt><dd>{entry.events}</dd>
      {entry.additive && <><dt>{tc('clip about', 'Kind')}</dt><dd>{t('An additive layer (the game plays it over another pose)')}</dd></>}
      {entry.ends_where_starts && <><dt>{t('Ends')}</dt><dd>{t('Ends where it starts')}</dd></>}
      <dt>{t('Clip name')}</dt><dd className="mono">{entry.label}</dd>
    </dl>
  </details>;
  return <section className="studio-card clip-card" aria-label={t('Clip {name}', {name: shownClipName(entry.name)})}>
    <div className="clip-card-head">
      <h3>{shownClipName(entry.name)}</h3>
      <span className="clip-card-marks">{users.length > 0 && CLIP_BADGE && <ReachBadge kind={CLIP_BADGE}/>}<span className={`studio-badge ${tone}`} title={reason}>{tc('clip state', STATE_WORDS[state])}</span></span>
      {row && <CardSwitch label={t('Include in build')} value={row.enabled ?? true} onChange={include} disabled={disabled}/>}
    </div>
    <p className="mono clip-path" title={entry.target}><span dir="ltr">{shortPath(entry.target)}</span></p>
    {users.length > 0 && <p className="hint clip-also-used">{t(ALSO_USED_BY, {heroes: nameList(users.map(shownHero))})}</p>}
    {tabs}
    {!row && nothingReplaced && <div className="clip-verdict ok"><T text="<strong>Original movement, ready to keep.</strong> Your character uses the hero’s own animations; nothing needs to be done on this page."/></div>}
    {shownRoute === 'taken' ? takenPanel?.({after: clothNote, link, about}) : shownRoute === 'make' ? <>
      {makePanel}
      {about}
      {foot}
    </> : row && !made && !taken ? <>
      <ReplacementFile path={row.source ?? ''} label={t('Replacement clip for {name}', {name: shownClipName(entry.name)})} disabled={disabled} choose={choose} remove={remove} fail={fail}/>
      {fileLine}
      <StudioStep title={t('Does it fit the original?')}/>
      {isFileGone(row.source) ? <p className="made-line attention" role="status">{t(GONE_REPLACE)}</p> : <FitList fit={fit}/>}
      {authoredSource(row.source) && <StudioNote>{t(AUTHORED_UNTRIED)}</StudioNote>}
      {foot}
    </> : <>
      {!row && <StudioStep title={t('Replace this clip')}/>}
      {made && <StudioNote>{t('This clip is made from your animation now. A compiled clip file chosen here replaces that.')}</StudioNote>}
      {taken && <StudioNote>{t('This clip is taken from a game animation now. A compiled clip file chosen here replaces that.')}</StudioNote>}
      <ReplaceDrop disabled={disabled} choose={choose} fail={fail}/>
      {fileLine}
      {foot}
    </>}
    {item.derived && <StudioNote>{t('The game also keeps a full-pose copy of this clip that its compiler derived from it; that copy stays the game’s.')}</StudioNote>}
    {item.unnamed && <StudioNote>{t('No animation graph of this hero names this clip.')}</StudioNote>}
    {shownRoute !== 'taken' && shownRoute !== 'make' && about}
  </section>;
}

/** A switch of the card with its name before it: a real tick box announced as a switch, named by
 * its visible label (the look is this card's own). */
export function CardSwitch({label, value, onChange, disabled}: {label: string; value: boolean; onChange: (value: boolean) => void; disabled: boolean}) {
  return <label className="motion-switch clip-switch"><span className="clip-switch-label">{label}</span><input type="checkbox" role="switch" checked={value} disabled={disabled} onChange={event => onChange(event.target.checked)}/><span className="motion-switch-track" aria-hidden="true"/></label>;
}
