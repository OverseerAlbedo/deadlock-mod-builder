// i18n-area: build
import { Fragment, useEffect, useMemo, useRef, useState, type RefObject } from 'react';
import { ask } from '@tauri-apps/plugin-dialog';
import { api, errorTranslations } from '../api';
import type { ErrorHelp, InstalledMod, ModUpdateReport, TagsCheck } from '../models';
import { shownHelp, shownReason } from '../components/Notifications';
import { HeroTagsNotice, olderKeepText, outOfLine, ownState, rebuildHeroTags, refreshHeroTags, resetAllHeroTags, resetAllWhyNot, takenBackText, useHeroTags } from './heroTagsCheck';
import { Section, StateLabel } from '../components/Primitives';
import {
  contentsOf, contentsText, fromText, heroNames, heroText, hasItems, isOther, kindName, KIND_ORDER, matchesHero, matchesMade, matchesSearch,
  megabytes, readableStem, sharedText, stateOf, summary, type HeroFilter, type MadeFilter,
  AREA_FILES, HELD_LINES, HELD_TITLES, OWN_FILE, OWN_FILES, TAGS_FILE_NAME, heldKinds, heroesOf, modBadges, rebuildLines, sharedFact, noteText, unreadText,
} from './installedModsText';
import { tc, tp, useT } from '../i18n';
import { T } from '../i18n/T';
import { shownHero, useGameNames } from '../i18n/gameNames';
import { closed, nameList, sentences } from './words';
import { HelpSteps } from './writeFailure';
import './installedMods.css';
import { Explain, useExplanations } from '../studio/Explanations';
import { RowSize, SizeDetails } from './ModSize';
import { FileName } from '../components/Paths';
import { ReachBadge } from '../components/ReachBadge';
import { itemsFileOn } from './itemsFileSwitch';
import { ItemsFileNotice, refreshItemsFile, useItemsFile } from './itemsFileCheck';
import { ItemsDetails, ItemsOwnRow, ITEMS_FILE_NAME, RESET_ALL } from './ItemsFileRow';
import { mapTexturesOn } from './mapTexturesSwitch';
import { MapTexturesNotice, refreshMapTexturesFile, useMapTexturesFile } from './mapTexturesCheck';
import { MapsDetails, MapsOwnRow, MAP_FILE_NAME } from './MapTexturesRow';

function describe(error: unknown): string {
  if (error && typeof error === 'object' && 'message' in error) return String((error as {message: unknown}).message);
  return String(error);
}
/** An update that stopped: the first refusal ends it, and the mods before it are updated already. */
interface Refusal { cause: unknown; /** By the folder read again afterwards; null for one mod, or when that failed. */ mods: { updated: string[]; left: string[] } | null }
function Refused({ refusal }: { refusal: Refusal }) {
  const t = useT(), { cause, mods } = refusal;
  const help = shownHelp((cause as { help?: ErrorHelp | null } | null)?.help ?? null, errorTranslations(cause));
  return <div className="installed-refused">
    <p className="error-text" role="alert">{shownReason(cause)}</p>
    <HelpSteps help={help}/>
    {mods && <p role="status">{mods.updated.length > 0 && <>{t("Updated before it stopped: {list}. The previous files are in the app's backups folder.", { list: nameList(mods.updated) })}<br/></>}
      {t('Not updated: {list}.', { list: nameList(mods.left) })}</p>}
  </div>;
}
const sameFilter = (a: HeroFilter, b: HeroFilter) => a.kind === b.kind && (a.kind !== 'hero' || b.kind === 'hero' && a.name === b.name);

/** Installed mods: every VPK in the game's addons folder, named by what is inside it (heroes and
 * kinds of change read from the paths in its directory), whether this app made it, files that
 * change the same game files, a label of the user's own kept against the file's contents, and
 * the in-place update for hero models compiled before the game's October 16, 2026 attachment
 * change (camera pivots rotated by 90 degrees in a match). Nothing is read before Check is
 * pressed: the scan takes the operation lease. */
export function InstalledMods({busy = false, expert = true, onOpenProject, onSummary}: {busy?: boolean; /** Expert shows the game files of the app's own file. */ expert?: boolean; onOpenProject?: (path: string) => void;
  /** Told the list's count line once the folder was read (null before): Build & install shows it on the box that opens this section. */ onSummary?: (summary: {text: string; attention: boolean} | null) => void}) {
  const t = useT();
  // In Short the list's "?" ends the line of its buttons.
  const short = useExplanations()[0] === 'short';
  const listHint = <Explain><p className="hint">{t("Every VPK in the game's addons folder, named by what is inside it: the heroes and the kind of change are read from the paths in each file, so the list stays right when a mod loader renames or renumbers files. Mods built before the game update of October 16, 2026 show the camera 90 degrees off in a match; those can be updated in place here, whichever tool made them, and the previous files are kept as backups.")}</p></Explain>;
  useGameNames();
  const [mods, setMods] = useState<InstalledMod[] | null>(null);
  const [working, setWorking] = useState<'scan' | 'update' | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [reports, setReports] = useState<ModUpdateReport[]>([]);
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  const [query, setQuery] = useState('');
  const [hero, setHero] = useState<HeroFilter>({kind: 'all'});
  const [made, setMade] = useState<MadeFilter>('all');
  const [open, setOpen] = useState<string | null>(null);
  const [draft, setDraft] = useState('');
  const [labelState, setLabelState] = useState<'idle' | 'saving' | 'saved' | 'error'>('idle');
  const detailsRef = useRef<HTMLDivElement>(null);
  const labelRef = useRef<HTMLInputElement>(null);
  const openRef = useRef<string | null>(null);
  const affected = (mods ?? []).filter(mod => mod.status === 'needs_update');
  // While a hero model of the game cannot be read, the app refuses the update of a mod that has it, and with it the rest of the list.
  const updatable = affected.filter(mod => !mod.unread);
  const disabled = busy || working !== null;
  const tags = useHeroTags();
  // The shared hero tags file is checked when the page opens and whenever an operation ends
  // (never during one: between an install's copy and its tags the file is out of line).
  useEffect(() => { if (!busy) { void refreshHeroTags(); void refreshItemsFile(); void refreshMapTexturesFile(); } }, [busy]);
  // The app's items file (only while it is switched on): its own row after the hero tags file's.
  const itemsOn = itemsFileOn();
  const items = useItemsFile();
  const [pack, setPack] = useState(false);
  // The app's map textures file (only while map textures are switched on): its own row after the items file's.
  const mapsOn = mapTexturesOn();
  const maps = useMapTexturesFile();
  const [mapPack, setMapPack] = useState(false);
  // After each of the app's own writes (Apply, a take back, Reset, the fix) the list is read again by itself,
  // once it was read: a removed or written file must not keep its old row until Scan again.
  const listed = useRef(false);
  listed.current = mods !== null;
  const writes = items.writes + maps.writes + tags.writes;
  const seenWrites = useRef(writes);
  useEffect(() => {
    if (seenWrites.current === writes) return;
    seenWrites.current = writes;
    if (!listed.current) return;
    void Promise.resolve().then(() => api.scanInstalledMods()).then(setMods, cause => setError(describe(cause)));
  }, [writes]);

  // A mod whose hero models could not all be compared: asked again when the window comes back, the list staying meanwhile.
  const waiting = (mods ?? []).some(mod => mod.unread) && !disabled;
  const asking = useRef(false);
  const shownMods = useRef(mods);
  shownMods.current = mods;
  useEffect(() => {
    if (!waiting) return;
    const back = () => {
      if (asking.current) return;
      asking.current = true;
      const before = shownMods.current;
      // A list read or changed meanwhile (Scan again, an update, a label) stays.
      void Promise.resolve().then(() => api.scanInstalledMods()).then(found => { if (shownMods.current === before) setMods(found); }).catch(() => undefined).finally(() => { asking.current = false; });
    };
    window.addEventListener('focus', back);
    return () => window.removeEventListener('focus', back);
  }, [waiting]);

  async function scan() {
    setWorking('scan'); setError(null); setReports([]); setRefusal(null);
    try { setMods(await api.scanInstalledMods()); } catch (cause) { setError(describe(cause)); } finally { setWorking(null); }
    await refreshHeroTags();
    await refreshItemsFile();
    await refreshMapTexturesFile();
  }
  async function update(targets: InstalledMod[]) {
    const names = targets.map(mod => mod.file);
    let confirmed = true;
    try {
      confirmed = await ask(names.length === 1
        ? t("Update {file} in the game's addons folder? The hero models inside take the game's current attachment values; the previous files are kept as backups.", {file: names[0]})
        : tp(names.length, {one: "Update {count} mod in the game's addons folder? The hero models inside take the game's current attachment values; the previous files are kept as backups.", other: "Update {count} mods in the game's addons folder? The hero models inside take the game's current attachment values; the previous files are kept as backups."}), {title: t('Update installed mods'), kind: 'warning'});
    } catch { /* no dialog outside the desktop app */ }
    if (!confirmed) return;
    setWorking('update'); setError(null); setReports([]); setRefusal(null);
    let done: ModUpdateReport[] | null = null;
    try { done = await api.updateInstalledMods(targets.map(mod => mod.path)); setReports(done); }
    catch (cause) { setRefusal({cause, mods: null}); }
    try {
      const found = await api.scanInstalledMods();
      setMods(found);
      if (!done && targets.length > 1) {
        const updated = (mod: InstalledMod) => found.some(row => row.path === mod.path && row.status === 'up_to_date');
        setRefusal(now => now && {...now, mods: {updated: targets.filter(updated).map(mod => mod.file), left: targets.filter(mod => !updated(mod)).map(mod => mod.file)}});
      }
    } catch (cause) { if (done) setError(describe(cause)); } finally { setWorking(null); }
    await refreshHeroTags();
  }
  async function reveal(path?: string) {
    setError(null);
    try { await api.showInstalledMod(path); } catch (cause) { setError(describe(cause)); }
  }
  async function revealProject(path: string) {
    setError(null);
    try { await api.showProjectFile(path); } catch (cause) { setError(describe(cause)); }
  }
  function toggle(mod: InstalledMod, focusLabel = false) {
    const next = open === mod.path && !focusLabel ? null : mod.path;
    openRef.current = next;
    setOpen(next); setDraft(mod.label ?? ''); setLabelState('idle');
    if (next) requestAnimationFrame(() => {
      detailsRef.current?.scrollIntoView?.({block: 'nearest'});
      if (focusLabel) labelRef.current?.focus();
    });
  }
  async function saveLabel(mod: InstalledMod) {
    if (!mod.identity || (mod.label ?? '') === draft.trim()) return;
    setLabelState('saving');
    try {
      const kept = await api.setInstalledModLabel(mod.identity, mod.file, draft);
      // Every file with the same contents shares the label.
      setMods(current => current?.map(row => row.identity === mod.identity ? {...row, label: kept} : row) ?? null);
      // Another file may have been opened meanwhile: its input is left alone.
      if (openRef.current === mod.path) { setDraft(kept ?? ''); setLabelState('saved'); }
    } catch (cause) {
      if (openRef.current === mod.path) setLabelState('error');
      setError(describe(cause));
    }
  }

  const heroes = useMemo(() => {
    const counts = new Map<string, number>();
    for (const mod of mods ?? []) for (const name of heroNames(mod)) counts.set(name, (counts.get(name) ?? 0) + 1);
    return [...counts].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
  }, [mods]);
  // The app's own shared hero tags file goes first, as its own; from the check alone when the
  // scan does not list it (missing, or switched off under a name that is not a VPK).
  const check = tags.check;
  const ownFound = (mods ?? []).find(mod => mod.own_package && mod.file === check?.file) ?? (mods ?? []).find(mod => mod.own_package) ?? null;
  const ownFile = ownFound?.file ?? (check && (check.state === 'out_of_line' || check.state === 'switched_off') ? check.file : null);
  const ownPath = ownFound?.path ?? (ownFile ? `own:${ownFile}` : null);
  const ownShown = Boolean(ownFile) && hero.kind === 'all' && made !== 'elsewhere' && (!query.trim() || [ownFile ?? '', t(OWN_FILE), t(TAGS_FILE_NAME)].some(text => text.toLowerCase().includes(query.trim().toLowerCase())));
  const itemsCheck = itemsOn ? items.check : null;
  const itemsFound = itemsOn ? (mods ?? []).find(mod => mod.items_file && mod.file === itemsCheck?.file) ?? (mods ?? []).find(mod => mod.items_file) ?? null : null;
  const itemsName = itemsFound?.file ?? (itemsCheck && (itemsCheck.state === 'out_of_line' || itemsCheck.state === 'switched_off' || itemsCheck.rows.length > 0) ? itemsCheck.file : null);
  const itemsPath = itemsFound?.path ?? (itemsName ? `items:${itemsName}` : null);
  const itemsShown = Boolean(itemsName) && hero.kind !== 'hero' && made !== 'elsewhere' && (!query.trim() || [itemsName ?? '', t(ITEMS_FILE_NAME)].some(text => text.toLowerCase().includes(query.trim().toLowerCase())));
  const openItems = (next: string | null) => { openRef.current = next; setOpen(next); if (next) requestAnimationFrame(() => detailsRef.current?.scrollIntoView?.({block: 'nearest'})); };
  const mapsCheck = mapsOn ? maps.check : null;
  const mapsFound = mapsOn ? (mods ?? []).find(mod => mod.map_file && mod.file === mapsCheck?.file) ?? (mods ?? []).find(mod => mod.map_file) ?? null : null;
  const mapsName = mapsFound?.file ?? (mapsCheck && (mapsCheck.state === 'out_of_line' || mapsCheck.state === 'switched_off' || mapsCheck.rows.length > 0) ? mapsCheck.file : null);
  const mapsPath = mapsFound?.path ?? (mapsName ? `maps:${mapsName}` : null);
  const mapsShown = Boolean(mapsName) && hero.kind !== 'hero' && made !== 'elsewhere' && (!query.trim() || [mapsName ?? '', t(MAP_FILE_NAME)].some(text => text.toLowerCase().includes(query.trim().toLowerCase())));
  const shown = (mods ?? []).filter(mod => !mod.own_package && !(itemsOn && mod.items_file) && !(mapsOn && mod.map_file) && matchesHero(mod, hero) && matchesMade(mod, made) && matchesSearch(mod, query));
  const selected = (mods ?? []).find(mod => mod.path === open && !mod.own_package) ?? null;
  const total = (mods ?? []).reduce((sum, mod) => sum + mod.bytes, 0);
  const overlapping = (mods ?? []).filter(mod => (mod.shared ?? []).length > 0).length;
  const countLine = mods ? [tp(mods.length, {one: '{count} file · {size}', other: '{count} files · {size}'}, {size: megabytes(total)}), affected.length > 0 ? tp(affected.length, {one: '{count} needs an update', other: '{count} need an update'}) : ''].filter(Boolean).join(' · ') : null;
  // The app's own files are checked without a scan: one that is out of line (or could not be checked) shows its notice here, so the box says it too.
  const offLine = (state?: string) => Boolean(state) && state !== 'none' && state !== 'in_line';
  const noticeShown = offLine(check?.state) || (itemsOn && offLine(itemsCheck?.state)) || (mapsOn && offLine(mapsCheck?.state));
  const boxLine = countLine ?? (noticeShown ? t('Needs attention') : null);
  useEffect(() => { onSummary?.(boxLine === null ? null : {text: boxLine, attention: affected.length > 0 || noticeShown}); }, [boxLine, affected.length > 0, noticeShown]); // eslint-disable-line react-hooks/exhaustive-deps
  // The chip's key is the filter, never its shown label.
  const chip = (filter: HeroFilter, label: string, n: number) =>
    <button type="button" key={filter.kind === 'hero' ? `hero:${filter.name}` : filter.kind} className="installed-chip" aria-pressed={sameFilter(hero, filter)} onClick={() => setHero(filter)}>{label} <small>{n}</small></button>;
  const madeChoices = [['all', tc('filter', 'All')], ['here', t('Made here')], ['elsewhere', t('From elsewhere')]] as const;

  return <Section title={t('Installed mods')} id="installed-mods" className="installed-section" actions={<div className="row">
      <button disabled={disabled} onClick={() => void scan()}>{working === 'scan' ? t('Checking…') : mods ? t('Scan again') : t('Check installed mods')}</button>
      <button type="button" onClick={() => void reveal()}>{t('Open the addons folder')}</button>
      {updatable.length > 0 && <button className="primary" disabled={disabled} onClick={() => void update(updatable)}>{working === 'update' ? t('Updating…') : tp(updatable.length, {one: 'Update {count} mod', other: 'Update {count} mods'})}</button>}
      {short && listHint}
    </div>}>
    {!short&&listHint}
    {error && <p className="error-text" role="alert">{error}</p>}
    {refusal && <Refused refusal={refusal}/>}
    <HeroTagsNotice busy={disabled}/>
    {itemsOn && <ItemsFileNotice busy={disabled}/>}
    {mapsOn && <MapTexturesNotice busy={disabled}/>}
    {reports.length > 0 && <p role="status" className="ok-text">{t("Updated {list}. Start the game and check the camera in a match; the previous files are in the app's backups folder.", {list: nameList(reports.map(report => tp(report.updated.length, {one: '{file} ({count} model)', other: '{file} ({count} models)'}, {file: report.file})))})}</p>}
    {mods && mods.length === 0 && <p role="status">{t("No mods are installed in the game's addons folder.")}</p>}
    {mods && mods.length > 0 && <div className="installed-mods">
      <p className="installed-summary"><span className="installed-count">{tp(mods.length, {one: '{count} file · {size}', other: '{count} files · {size}'}, {size: megabytes(total)})}</span> {t('Read from the files themselves just now')}{affected.length > 0 && ` · ${tp(affected.length, {one: '{count} needs an update', other: '{count} need an update'})}`}{overlapping > 0 && ` · ${tp(overlapping, {one: '{count} change the same game files', other: '{count} change the same game files'})}`}</p>
      <div className="installed-filters">
        <input type="search" className="installed-search" aria-label={t('Search hero, file or label')} placeholder={t('Search hero, file or label…')} value={query} onChange={event => setQuery(event.target.value)}/>
        <div className="installed-chips" role="group" aria-label={t('Hero')}>
          {chip({kind: 'all'}, tc('filter', 'All'), mods.length)}
          {heroes.map(([name, n]) => chip({kind: 'hero', name}, shownHero(name), n))}
          {mods.some(hasItems) && chip({kind: 'items'}, tc('filter', 'Items'), mods.filter(hasItems).length)}
          {mods.some(isOther) && chip({kind: 'other'}, tc('filter', 'Other'), mods.filter(isOther).length)}
        </div>
        <div className="installed-seg" role="group" aria-label={t('Made by')}>
          {madeChoices.map(([value, label]) =>
            <button type="button" key={value} aria-pressed={made === value} onClick={() => setMade(value)}>{label}</button>)}
        </div>
      </div>
      <div className="installed-head" aria-hidden="true"><span>{t('File')}</span><span>{t('Hero and your label')}</span><span>{t('What it changes')}</span><span>{tc('column', 'State')}</span><span/></div>
      {shown.length === 0 && !ownShown && !itemsShown && !mapsShown && <p role="status" className="muted">{t('No installed file matches these filters.')}</p>}
      <ul className="installed-list" aria-label={t('Installed mods')}>
        {ownShown && ownFile && ownPath && <OwnRow file={ownFile} mod={ownFound} check={check} open={open === ownPath} disabled={disabled || tags.working}
          toggle={() => { const next = open === ownPath ? null : ownPath; openRef.current = next; setOpen(next); if (next) requestAnimationFrame(() => detailsRef.current?.scrollIntoView?.({block: 'nearest'})); }}/>}
        {ownShown && ownFile && ownPath && open === ownPath && <li className="installed-details-slot"><OwnDetails file={ownFile} check={check} expert={expert} detailsRef={detailsRef} disabled={disabled || tags.working}
        reveal={ownFound ? () => void reveal(ownFound.path) : undefined} close={() => { openRef.current = null; setOpen(null); }}/></li>}
        {itemsShown && itemsName && itemsPath && <ItemsOwnRow file={itemsName} mod={itemsFound} check={itemsCheck} open={open === itemsPath} disabled={disabled || items.working}
          toggle={() => openItems(open === itemsPath ? null : itemsPath)} pack={() => { setPack(true); openItems(itemsPath); }}/>}
        {itemsShown && itemsName && itemsPath && open === itemsPath && <li className="installed-details-slot"><ItemsDetails file={itemsName} check={itemsCheck} expert={expert} detailsRef={detailsRef}
          disabled={disabled || items.working} pack={pack} setPack={setPack}
          reveal={itemsFound ? () => void reveal(itemsFound.path) : undefined} close={() => { setPack(false); openItems(null); }}/></li>}
        {mapsShown && mapsName && mapsPath && <MapsOwnRow file={mapsName} mod={mapsFound} check={mapsCheck} open={open === mapsPath} disabled={disabled || maps.working}
          toggle={() => openItems(open === mapsPath ? null : mapsPath)} pack={() => { setMapPack(true); openItems(mapsPath); }}/>}
        {mapsShown && mapsName && mapsPath && open === mapsPath && <li className="installed-details-slot"><MapsDetails file={mapsName} check={mapsCheck} expert={expert} detailsRef={detailsRef}
          disabled={disabled || maps.working} pack={mapPack} setPack={setMapPack}
          reveal={mapsFound ? () => void reveal(mapsFound.path) : undefined} close={() => { setMapPack(false); openItems(null); }}/></li>}
        {shown.map(mod => {
          const state = stateOf(mod), shared = sharedText(mod), isOpen = open === mod.path, hides = check?.hidden.includes(mod.file), takesArea = check?.area_lost_to?.includes(mod.file), takesText = check?.text_lost_to?.includes(mod.file);
          // A file of nothing but files for every hero: the badge says it in place of the words "Every hero".
          const badges = modBadges(mod), onlyEvery = badges.includes('every-hero') && !heroNames(mod).length;
          return <Fragment key={mod.path}><li className={`installed-row${isOpen ? ' open' : ''}`}>
            <div className="installed-file"><b className="mono"><FileName name={mod.file}/></b><RowSize size={mod.size} bytes={mod.bytes} madeHere={!!mod.made}/></div>
            <div className="installed-hero">{!onlyEvery && <b>{heroText(mod)}</b>}
              {badges.length > 0 && <span className="installed-reach">{badges.map(kind => <ReachBadge key={kind} kind={kind}/>)}</span>}
              {mod.identity ? <button type="button" className="installed-label-link" aria-label={mod.label ? t('Label of {file}: {label}. Edit', {file: mod.file, label: mod.label}) : t('Add a label to {file}', {file: mod.file})} onClick={() => toggle(mod, true)}>
                {mod.label ? <T text="Label: <name>{label}</name>" tags={{name: chunk => <span className="installed-label-text">{chunk}</span>}} values={{label: mod.label}}/> : t('Add a label')} <span aria-hidden="true">✎</span>
              </button> : <small>{t('No label without a readable file')}</small>}
            </div>
            <div className="installed-what"><span>{summary(mod)}</span><small>{fromText(mod)}</small>{shared && <small className="installed-shared">{shared}</small>}
              {hides && <small className="installed-shared">{t('Its hero text does not show while this app’s hero tags file is installed (both change the same game file; the app’s file comes first).')}</small>}
              {takesArea && <small className="installed-shared">{t('It changes the game’s style files for the hero’s name and has a lower number than this app’s hero tags file, so the name area of your mods does not show while it is installed.')}</small>}
              {mod.unread && <small className="installed-shared">{unreadText()}</small>}
              {rebuildLines(mod).map(line => <small key={line} className="installed-shared">{line}</small>)}
              {takesText && <small className="installed-shared">{t('It changes the game’s hero text and has a lower number than this app’s hero tags file, so the tag words of your mods do not show while it is installed.')}</small>}</div>
            <div className="installed-state">{state.label && <StateLabel tone={state.tone}>{state.label}</StateLabel>}</div>
            <div className="installed-actions">
              {mod.status === 'needs_update' && !mod.unread && <button type="button" className="primary" disabled={disabled} onClick={() => void update([mod])} aria-label={t('Update {file}', {file: mod.file})}>{t('Update')}</button>}
              <button type="button" className="installed-details-button" aria-expanded={isOpen} aria-controls="installed-details" onClick={() => toggle(mod)}>{t('Details')} <span aria-hidden="true">{isOpen ? '▴' : '▾'}</span></button>
            </div>
          </li>
          {isOpen && selected && <li className="installed-details-slot"><Details mod={selected} refs={{details: detailsRef, label: labelRef}} draft={draft} setDraft={value => { setDraft(value); setLabelState('idle'); }}
        labelState={labelState} save={() => void saveLabel(selected)} reset={() => { setDraft(selected.label ?? ''); setLabelState('idle'); }}
        reveal={() => void reveal(selected.path)} revealProject={path => void revealProject(path)} onOpenProject={onOpenProject} close={() => { openRef.current = null; setOpen(null); }}/></li>}</Fragment>;
        })}
      </ul>
    </div>}
  </Section>;
}

/** The app's own shared hero tags file as the first row: no label, no Update, never "not made by this app". */
function OwnRow({file, mod, check, open, disabled, toggle}: {file: string; mod: InstalledMod | null; check: TagsCheck | null; open: boolean; disabled: boolean; toggle: () => void}) {
  const t = useT();
  useGameNames();
  const state = ownState(check);
  const held = heldKinds(check);
  const where = !mod ? check?.state === 'switched_off' ? t('Switched off by a mod manager') : t('Not found in the addons folder') : megabytes(mod.bytes);
  return <li className={`installed-row own-row${outOfLine(check) ? ' stale' : ''}${open ? ' open' : ''}`}>
    <div className="installed-file"><b className="mono">{file}</b><small>{where}</small></div>
    {/* Named by what it is, as the items file and the map textures file are, with the same own-file chip. */}
    <div className="installed-hero"><b>{t(TAGS_FILE_NAME)}</b><ReachBadge kind="all-mods"/><span className="installed-badge">{t(OWN_FILE)}</span></div>
    <div className="installed-what"><span>{held.length ? held.map(([kind, holds]) => t(HELD_LINES[kind], {heroes: nameList(heroesOf(holds))})).join(' · ') : t('Nothing from your mods now')}</span><small>{t('Written by this app at every install')}</small>
      {(check?.text_lost_to?.length ?? 0) > 0 && <small className="installed-shared">{t('The tag words do not show: {files} has a lower number and also changes the game’s hero text, so the game reads its copy first.', {files: nameList(check?.text_lost_to ?? [])})}</small>}
      {(check?.area_lost_to?.length ?? 0) > 0 && <small className="installed-shared">{t('The name area does not show: {files} has a lower number and also changes the game’s style files for the hero’s name, so the game reads its copy first.', {files: nameList(check?.area_lost_to ?? [])})}</small>}</div>
    <div className="installed-state"><StateLabel tone={state.tone}>{state.label}</StateLabel></div>
    <div className="installed-actions">
      {check?.state === 'in_line' && <button type="button" disabled={disabled} onClick={() => void rebuildHeroTags()}>{tc('hero tags file', 'Rebuild')}</button>}
      <button type="button" className="installed-details-button" aria-expanded={open} aria-controls="installed-details" onClick={toggle}>{t('Details')} <span aria-hidden="true">{open ? '▴' : '▾'}</span></button>
    </div>
  </li>;
}

function OwnDetails({file, check, expert, detailsRef, disabled = false, reveal, close}: {file: string; check: TagsCheck | null; expert: boolean; detailsRef: RefObject<HTMLDivElement | null>; disabled?: boolean; reveal?: () => void; close: () => void}) {
  const t = useT();
  useGameNames();
  const off = check?.state === 'switched_off';
  const held = heldKinds(check);
  const taken = check?.taken_back ?? [];
  const older = check?.older?.length ?? 0;
  // Why Reset all is greyed: the button's hover, and the same words as a line under the head.
  const whyNot = resetAllWhyNot(check, disabled);
  return <div className="installed-details" id="installed-details" ref={detailsRef} role="region" aria-label={t('Details of {file}', {file})}>
    <div className="installed-details-head">
      <h3 className="mono">{file}</h3><ReachBadge kind="all-mods"/><span className="installed-badge">{t(OWN_FILE)}</span>
      <span className="installed-spacer"/>
      {/* Enabled while at least one loaded mod's tags or colors are in force (mods of an earlier version are not reset). */}
      <button type="button" disabled={disabled || !check?.in_force} title={whyNot} onClick={() => void resetAllHeroTags()}>{t(RESET_ALL)}</button>
      {reveal && <button type="button" onClick={reveal}>{t('Show in folder')}</button>}
      <button type="button" className="ghost" onClick={close}>{t('Close')}</button>
    </div>
    {whyNot && <p className="hint installed-reset-why">{whyNot}</p>}
    <dl className="installed-kv">
      <dt>{t('What it holds')}</dt><dd>{sentences(t('What all your mods from this app change in the files every hero shares.'), held.length ? '' : closed(t('Nothing from your mods now'), tc('sentence end', '.')))}</dd>
      {held.map(([kind, holds]) => <Fragment key={kind}><dt>{t(HELD_TITLES[kind])}</dt><dd>
        <ul className="own-holds">{holds.map(h => <li key={`${h.model}|${h.source}`}><span>{shownHero(h.hero)}</span><span className="muted">{h.source}</span></li>)}</ul>
      </dd></Fragment>)}
      {taken.length > 0 && <><dt>{t('Taken back')}</dt><dd>{takenBackText(taken)}{older > 0 && ` ${olderKeepText(older)}`}</dd></>}
      {expert && <><dt>{t('Game files')}</dt><dd className="mono">{OWN_FILES.concat(held.some(([kind]) => kind === 'area') ? AREA_FILES : []).join(' · ')}</dd></>}
      <dt>{t('Number')}</dt><dd>{t('{file}: the lowest free number, so the game reads it before any other mod that changes hero text.', {file})}</dd>
      <dt>{t('Good to know')}</dt><dd><ul className="own-facts">
        <li>{sharedFact(held.map(([kind]) => kind))}</li>
        <li>{off ? t('While it is switched off, the app does not write it, not even at an install.') : t('The app writes it again at every install. Rebuild writes it now, from your installed mods and the game’s current text.')}</li>
        <li>{t('No Update: it holds no hero model. Deleting it by hand is harmless: your tag words stop showing until the next install or Rebuild writes it again.')}</li>
      </ul></dd>
    </dl>
  </div>;
}

function Details({mod, refs, draft, setDraft, labelState, save, reset, reveal, revealProject, onOpenProject, close}: {
  mod: InstalledMod; refs: {details: RefObject<HTMLDivElement | null>; label: RefObject<HTMLInputElement | null>};
  draft: string; setDraft: (value: string) => void; labelState: 'idle' | 'saving' | 'saved' | 'error';
  save: () => void; reset: () => void; reveal: () => void; revealProject: (path: string) => void; onOpenProject?: (path: string) => void; close: () => void;
}) {
  const t = useT();
  useGameNames();
  const c = contentsOf(mod), made = mod.made, file = made?.project_file ?? null;
  const heroLine = c.heroes.length ? nameList(c.heroes.map(h => tp(h.files, {one: '{name} ({count} file)', other: '{name} ({count} files)'}, {name: shownHero(h.name)}))) : heroText(mod);
  const more = (n: number) => tp(n, {one: 'and {count} more', other: 'and {count} more'});
  // Who made it: the project, the hero it was built for, then what is not known or certain.
  const builtBy = !made || made.several ? '' : made.project_name
    ? made.hero ? t('by this app from the project {name} for {hero}', {name: made.project_name, hero: shownHero(made.hero)}) : t('by this app from the project {name}', {name: made.project_name})
    : made.hero ? t('by this app from the project whose name is no longer recorded for {hero}', {hero: shownHero(made.hero)}) : t('by this app from the project whose name is no longer recorded');
  const notHere = file ? builtBy : t('{built}; the project is not on this PC', {built: builtBy});
  const built = made?.source === 'output' ? t("{built} (the same files as a VPK in that project's output folder)", {built: notHere}) : notHere;
  return <div className="installed-details" id="installed-details" ref={refs.details} role="region" aria-label={t('Details of {file}', {file: mod.file})}>
    <div className="installed-details-head">
      <h3 className="mono">{mod.file}</h3>
      {made ? <span className="installed-badge">{t('Made here')}</span> : <span className="installed-badge quiet">{t('From elsewhere')}</span>}
      <span className="installed-spacer"/>
      {file && onOpenProject && <button type="button" onClick={() => onOpenProject(file)}>{t('Open its project')}</button>}
      {file && <button type="button" onClick={() => revealProject(file)}>{t('Show its project file')}</button>}
      <button type="button" onClick={reveal}>{t('Show in folder')}</button>
      <button type="button" className="ghost" onClick={close}>{t('Close')}</button>
    </div>
    <dl className="installed-kv">
      <dt>{t('Hero')}</dt><dd>{heroLine}{c.every_hero > 0 && c.heroes.length > 0 && ` · ${tp(c.every_hero, {one: '{count} file for every hero', other: '{count} files for every hero'})}`}{c.unattributed > 0 && c.heroes.length > 0 && ` · ${tp(c.unattributed, {one: '{count} without a hero', other: '{count} without a hero'})}`}</dd>
      <dt>{t('Contents')}</dt><dd>{mod.unreadable ? t('Not readable as a VPK: {reason}', {reason: mod.unreadable}) : contentsText(mod)}</dd>
      {mod.size && <><dt>{t('Size')}</dt><dd><SizeDetails size={mod.size} madeHere={!!mod.made}/></dd></>}
      {c.ability_objects.length > 0 && <><dt>{t('Ability objects')}</dt><dd>{c.ability_objects.map(o => t('{name} ({users})', {name: readableStem(o.path), users: o.every_hero ? t('every hero') : o.heroes.length ? nameList(o.heroes.map(shownHero)) : t('no hero the game data names')})).join(tc('list separator', '; '))}</dd></>}
      <dt>{t('Built')}</dt><dd>{made?.several
        ? t('by this app: VPKs in the output folders of several projects hold these same files, so no one project is named')
        : made
        ? built
        : t('Not made by this app, or installed by it before it kept a record of installs')}</dd>
      <dt>{tc('column', 'State')}</dt><dd>{stateOf(mod).label}{mod.note && ` · ${noteText(mod)}`}{rebuildLines(mod).map(line => ` · ${line}`).join('')}</dd>
      <dt><label htmlFor="installed-label-input">{t('Your label')}</label></dt><dd className="installed-label-field">
        {mod.identity ? <>
          <input id="installed-label-input" ref={refs.label} value={draft} maxLength={80} placeholder={t('For example: main skin')} onChange={event => setDraft(event.target.value)}
            onBlur={save} onKeyDown={event => { if (event.key === 'Enter') save(); if (event.key === 'Escape') reset(); }} aria-describedby="installed-label-note"/>
          <span id="installed-label-note" className="installed-note" role={labelState === 'saved' ? 'status' : undefined}>{labelState === 'saving' ? t('Saving…') : ''}{labelState === 'saved' ? sentences(t('Saved.'), t("Kept with the file's contents, so it stays when the file is renumbered or renamed.")) : t("Kept with the file's contents, so it stays when the file is renumbered or renamed.")}</span>
        </> : <span className="installed-note">{t('A file that cannot be read cannot be labelled.')}</span>}
      </dd>
      {(mod.shared ?? []).length > 0 && <><dt>{t('Same game files')}</dt><dd>
        <p className="installed-note">{t('These files are also in other VPKs, with other contents. Which version a match uses is not decided here.')}</p>
        {(mod.shared ?? []).map(s => <details key={s.path} className="installed-paths"><summary>{tp(s.count, {one: '{count} file also in {file}', other: '{count} files also in {file}'}, {file: s.file})}</summary>
          <ul>{s.paths.map(p => <li key={p} className="mono">{p}</li>)}{s.count > s.paths.length && <li className="muted">{more(s.count - s.paths.length)}</li>}</ul></details>)}
      </dd></>}
      {!mod.unreadable && c.files > 0 && <><dt>{t('Files by kind')}</dt><dd>
        {KIND_ORDER.filter(k => (c.kinds[k] ?? 0) > 0).map(k => <details key={k} className="installed-paths"><summary>{kindName(k, c.kinds[k] ?? 0)}</summary>
          <ul>{(c.samples[k] ?? []).map(p => <li key={p} className="mono">{p}</li>)}{(c.kinds[k] ?? 0) > (c.samples[k] ?? []).length && <li className="muted">{more((c.kinds[k] ?? 0) - (c.samples[k] ?? []).length)}</li>}</ul></details>)}
      </dd></>}
    </dl>
  </div>;
}
