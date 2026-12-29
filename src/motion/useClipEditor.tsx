// i18n-area: motion
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { m } from '../i18n';
import { api } from '../api';
import type { Project, ResourceReplacement } from '../models';
import type { ComponentCatalog } from '../components/AssetCatalog';
import type { PreviewScene } from '../preview/packet';
import { changeCustomization } from '../components/customization';
import { shownReason } from '../components/Notifications';
import { ClipCard, type ReplacementRoute } from './ClipCard';
import { ClipPlayer, type MadePreview } from './ClipPlayer';
import { useHeroRound } from '../selectscreen/heroAnswers';
import { onSelectScreen } from './selectView';
import { MakeClip, type Operate } from './MakeClip';
import { TakeClip } from './TakeClip';
import { ClothNote, clothStaysBehind } from './menuCloth';
import { takenOf, withCompiledFile } from './takenRows';
import { madeOf } from './madeRows';
import { NewestQueue } from './madeQueue';
import { clipReason } from './clipRefusal';
import { useFileChanges, useMakeAgain } from './madeChecks';
import { useRowStates } from '../useRowStates';
import { clipState, fitKey, type ClipItem } from './motionCatalog';
import type { FitReport } from './motionTypes';

export type Fit = FitReport | 'checking' | Error;

/** The hero's clip list (`api.motionCatalog`: lease-free, kept per game archive and hero), read once
 * per project and hero while a page that shows it is open, also while another operation runs. A list
 * made while some of the game's files could not be read is read again when the hero's assets were. */
export function useMotionCatalog(project: Project, canDiscover: boolean) {
  const mounted = useRef(true);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  const [listed, setListed] = useState<{key: string; catalog: ComponentCatalog | null; error: unknown; loading: boolean}>({key: '', catalog: null, error: null, loading: false});
  const listKey = `${project.id}:${project.original_model}`;
  const attempted = useRef('');
  const loadList = useCallback((reload = false, quiet = false) => {
    const key = listKey, asked = project;
    attempted.current = key;
    // Quietly: the list on screen, and the clip being edited, stay until the new one is there.
    if (!quiet) setListed({key, catalog: null, error: null, loading: true});
    Promise.resolve().then(() => api.motionCatalog(asked, reload)).then(
      result => { if (mounted.current && attempted.current === key) setListed({key, loading: false, error: null, catalog: {hero_path: result.hero_path, unread: result.unread, animations: result.animations, icons: [], effects: [], audio: [], variants: [], animation_unavailable: null, warnings: [], includes_animations: true, select_view: result.select_view, menu_cloth: result.menu_cloth, menu_cloth_carry: result.menu_cloth_carry, menu_cloth_refused: result.menu_cloth_refused}}); },
      error => { if (mounted.current && attempted.current === key && !quiet) setListed({key, catalog: null, loading: false, error: error ?? ''}); });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the key names the project and hero
  }, [listKey]);
  useEffect(() => { if (canDiscover && attempted.current !== listKey) loadList(); }, [canDiscover, listKey, loadList]);
  const round = useHeroRound(), halfRead = useRef(false);
  halfRead.current = listed.key === listKey && Boolean(listed.catalog?.unread);
  useEffect(() => { if (canDiscover && halfRead.current) loadList(false, true); /* eslint-disable-next-line react-hooks/exhaustive-deps -- once per load of the assets */ }, [round]);
  const current = listed.key === listKey ? listed : null;
  const catalog = current?.catalog && current.catalog.hero_path === project.original_model ? current.catalog : null;
  return {catalog, error: current?.error == null ? null : shownReason(current.error), cause: current?.error, discovering: Boolean(current?.loading), discover: () => loadList(true), listKey};
}

export interface ClipEditorProps {
  project: Project; update: (project: Project) => void; disabled: boolean; fail: (title: string, error: unknown) => void;
  preview?: PreviewScene | null; load?: () => void; autoLoad?: () => Promise<boolean>; previewCurrent?: boolean;
  next?: () => void; operate?: Operate; openPreparation?: () => void;
  /** `disabled` only because the app reads the hero's assets now: the card's choices, which write the project alone, stay
   * on; what is an operation itself (Blender, loading the character) waits, as the app takes one at a time. */
  reading?: boolean;
}

/** One selected clip edited the Motion page's way: its fit check, the player and the card with the
 * three ways (a compiled clip file, made from the user's animation, a game animation). The
 * Motion page and the Select screen page both use it, so neither has a copy of this logic. The rows
 * stay `customization.animations`; nothing here writes on selection. */
export function useClipEditor(props: ClipEditorProps & {item: ClipItem | null; catalog: ComponentCatalog | null; heroName: string; nothingReplaced: boolean}) {
  const {project, update, disabled, reading = false, fail, preview = null, load, autoLoad, previewCurrent = true, next, operate, openPreparation, item, catalog, heroName, nothingReplaced} = props;
  const rows = useMemo(() => project.customization.animations ?? [], [project.customization.animations]);
  const projectRef = useRef(project); projectRef.current = project;
  const mounted = useRef(true);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  // Fit checks, by clip and file (read-only, no lease): for the selected clip's saved file.
  const [fits, setFits] = useState<Map<string, Fit>>(() => new Map());
  useEffect(() => { setFits(new Map()); }, [project.original_model]);
  const source = item?.row?.source ?? '';
  // A clip made from an animation has no file to check (its source is the .blend): the engine's report says what it makes.
  const madeRow = madeOf(item?.row) ? item!.row : null;
  const key = item && source && !madeRow ? fitKey(item.entry.target, source) : '';
  // A check that failed (a file that could not be read at that moment) is made again when the clip is selected next.
  // It is asked again when that file changed (`useFileChanges`).
  const fileChanges = useFileChanges(madeRow ? source : '');
  useMakeAgain();
  useRowStates(project, 'clips');
  // When the window is back, a file may have been saved again under its name: it is checked again when it is selected (the selected
  // one now), and the earlier answer stays until then.
  const old = useRef(new Set<string>()), fitsNow = useRef(fits); fitsNow.current = fits;
  const [backs, setBacks] = useState(0);
  useEffect(() => {
    const back = () => { for (const [name, fit] of fitsNow.current) if (fit !== 'checking') old.current.add(name); setBacks(value => value + 1); };
    window.addEventListener('focus', back);
    return () => window.removeEventListener('focus', back);
  }, []);
  useEffect(() => {
    const again = fits.has(key) && old.current.delete(key);
    if (!key || !item || (!again && fits.has(key) && !(fits.get(key) instanceof Error))) return;
    if (!again) setFits(current => new Map(current).set(key, 'checking'));
    const asked = project;
    api.clipFit(asked, item.entry.target, source)
      .then(report => { if (mounted.current) setFits(current => new Map(current).set(key, report)); })
      .catch(error => { if (mounted.current && !again) setFits(current => new Map(current).set(key, new Error('', {cause: error}))); });
    // eslint-disable-next-line react-hooks/exhaustive-deps -- one check per clip and file, and one more after the window was away
  }, [key, backs]);
  const change = (nextRows: ResourceReplacement[], activate = true) => update(changeCustomization(project, {animations: nextRows}, activate));
  // Replace: the row the old destination picker wrote (target from the list, not shared). A
  // compiled file chosen for a clip made from an animation takes the place of that.
  function choose(path: string) {
    if (!item) return;
    if (item.row && item.index >= 0) change(rows.map((row, i) => i === item.index ? withCompiledFile(row, path) : row));
    else if (rows.length < 128) change([...rows, {enabled: true, source: path, target: item.entry.target, allow_shared: false}]);
    else fail(m('Too many clip replacements'), 'A project holds at most 128 clip replacements.');
  }
  const edit = (values: Partial<ResourceReplacement>) => { if (item?.row) change(rows.map((row, i) => i === item.index ? {...row, ...values} : row)); };
  const remove = () => { if (item?.row) change(rows.filter((_, i) => i !== item.index)); };
  // The route is page state only (flipping it writes nothing): a clip made from an animation opens
  // on it, a clip taken from another hero on that, every other clip on the compiled file.
  const [routes, setRoutes] = useState<Map<string, ReplacementRoute>>(() => new Map());
  const routeKey = item ? item.entry.target.toLowerCase() : '';
  const takenRow = takenOf(item?.row) ? item!.row : null;
  const route: ReplacementRoute = routes.get(routeKey) ?? (madeRow ? 'make' : takenRow ? 'taken' : 'file');
  const setRoute = (value: ReplacementRoute) => setRoutes(current => new Map(current).set(routeKey, value));
  /** Another number after every make and every change of the animation file, so the report and the player ask again for the same row. */
  const [makes, setMakes] = useState(0), revision = makes + fileChanges;
  /** The clip's row written as ONE step (replaced in place, or added); returns the project written. */
  function writeRow(row: ResourceReplacement): Project | null {
    const now = projectRef.current, current = now.customization.animations ?? [];
    const at = item ? current.findIndex((r, i) => i === item.index && (r.target ?? '').toLowerCase() === (item.entry.target ?? '').toLowerCase()) : -1;
    if (at < 0 && current.length >= 128) { fail(m('Too many clip replacements'), 'A project holds at most 128 clip replacements.'); return null; }
    const nextRows = at >= 0 ? current.map((r, i) => i === at ? row : r) : [...current, row];
    const written = changeCustomization(now, {animations: nextRows}, true);
    projectRef.current = written;
    update(written);
    return written;
  }
  // The runner for Blender work: the app's (busy state, Cancel, the error line), or a local stand-in.
  const [localBusy, setLocalBusy] = useState(false);
  const localRunning = useRef(false);
  const run: Operate = operate ?? (async (label, operation) => {
    if (localRunning.current) return undefined;
    localRunning.current = true; setLocalBusy(true);
    try { return await operation(); } catch (error) { fail(label, error); return undefined; }
    finally { localRunning.current = false; if (mounted.current) setLocalBusy(false); }
  });
  // The made clip's packet for the player: one request at a time, the newest waiting one wins.
  const previews = useRef(new NewestQueue());
  const madePreview: MadePreview | null = useMemo(() => {
    if (!madeRow || !item) return null;
    const target = item.entry.target, row = madeRow;
    return {key: `${JSON.stringify(row)}|${revision}`, fetch: () => previews.current.ask(() => api.madeClipPreview(projectRef.current, target, row))};
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the row's text and the revision name the packet
  }, [madeRow && JSON.stringify(madeRow), item?.entry.target, revision]);
  // A clip taken from another hero: its packet, asked through its own queue (newest wins).
  const takenPreviews = useRef(new NewestQueue());
  // The engine makes one clip at a time for a player, the newest asked: a page that is closed asks for nothing more.
  useEffect(() => { const queues = [previews.current, takenPreviews.current]; return () => { for (const queue of queues) queue.drop(); }; }, []);
  /** The other hero's name, as the panel learns it from the engine's answers (for the player's words). */
  const [takenName, setTakenName] = useState('');
  const takenPreview: MadePreview | null = useMemo(() => {
    if (!takenRow || !item) return null;
    const target = item.entry.target, row = takenRow;
    return {key: `taken:${JSON.stringify(row.taken)}`, from: takenName, fetch: () => takenPreviews.current.ask(() => api.takenClipPreview(projectRef.current, target, row))};
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `taken` and the clip name the packet
  }, [takenRow && JSON.stringify(takenRow.taken), item?.entry.target, takenName]);
  /** All animation rows written as ONE step (Take all of a set). */
  function writeRows(nextRows: ResourceReplacement[]) {
    const written = changeCustomization(projectRef.current, {animations: nextRows}, true);
    projectRef.current = written;
    update(written);
  }
  const busy = disabled || localBusy, held = (disabled && !reading) || localBusy;
  // A card's strip scrubs the player (`ClipPlayer` fills it).
  const seekTo = useRef<((seconds: number) => void) | null>(null);
  const scrub = useCallback((seconds: number) => seekTo.current?.(seconds), []);
  const player: ReactNode = <ClipPlayer project={project} entry={item?.entry ?? null} source={source} made={madePreview ?? takenPreview} preview={preview} load={load} autoLoad={autoLoad} previewCurrent={previewCurrent} busy={busy} seekTo={seekTo}
    selectClip={onSelectScreen(item?.entry.menu_places)} selectView={catalog?.select_view ?? null}/>;
  const fit = key ? fits.get(key) : undefined;
  const state = item ? clipState(project, item, fits) : 'original';
  const card: ReactNode = <ClipCard item={item} state={state} reason={item ? clipReason(project, item, state) : undefined} fit={fit} nothingReplaced={nothingReplaced} disabled={held} fail={fail}
    choose={choose} remove={remove} include={enabled => edit({enabled})} next={next}
    route={route} setRoute={setRoute}
    clothNote={clothStaysBehind(project, catalog, item) ? <ClothNote project={project} update={update} hero={heroName} carry={Boolean(catalog?.menu_cloth_carry)} refused={Boolean(catalog?.menu_cloth_refused)} disabled={held}/> : null}
    takenPanel={item && route === 'taken' ? slots => <TakeClip key={item.entry.target} project={project} entry={item.entry} entries={catalog?.animations ?? []} heroName={heroName} row={item.row} disabled={held}
      write={writeRow} writeRows={writeRows} remove={remove} useCompiled={() => setRoute('file')} fail={fail} named={setTakenName} scrub={scrub} after={slots.after} link={slots.link} about={slots.about}/> : undefined}
    makePanel={item && route === 'make' ? <MakeClip key={item.entry.target} project={project} entry={item.entry} row={item.row} disabled={held} running={busy} revision={revision}
      write={writeRow} remove={remove} operate={run} made={() => { if (mounted.current) setMakes(r => r + 1); }} useCompiled={() => setRoute('file')} openPreparation={openPreparation} scrub={scrub}/> : null}/>;
  return {fits, busy, player, card};
}
