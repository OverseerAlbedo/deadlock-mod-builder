// i18n-area: motion
import { useCallback, useEffect, useId, useRef, type CSSProperties, type ReactNode } from 'react';
import { shownClipName } from './clipNameTexts';
import { tc, tp, tpc, useT } from '../i18n';
import type { ClipGroup } from '../components/AssetCatalog';
import type { Project } from '../models';
import type { FitReport } from './motionTypes';
import { Explain, useExplanations } from '../studio/Explanations';
import { useRoomToBar } from '../extras/roomToBar';
import { clipReason } from './clipRefusal';
import { clipState, GROUPS, groupCounts, groupTitle, matches, seconds, STATE_WORDS, type ClipItem } from './motionCatalog';

/** The height of the list without the rows of its groups: what has to fit above the foot bar beside them. */
export function aroundRows(list: HTMLElement): number {
  const height = (element: Element) => element.getBoundingClientRect().height;
  return Math.ceil([...list.querySelectorAll('.clip-group > .clip-rows')].reduce((left, rows) => left - height(rows), height(list)) - .05);
}

export type ListFilter = 'all' | 'replaced';

function Row({item, selected, select, state, reason}: {item: ClipItem; selected: boolean; select: () => void; state: ReturnType<typeof clipState>; /** Why it is refused. */ reason?: string}) {
  // Drawn again by the list (which follows the language) whenever it changes.
  return <li><button type="button" className={`clip-row ${selected ? 'selected' : ''}`} aria-pressed={selected} title={reason} onClick={select}>
    <span className="clip-row-text"><span className="clip-row-head"><strong title={shownClipName(item.entry.name)}>{shownClipName(item.entry.name)}</strong>{state !== 'original' && <span className={`clip-row-badge ${state}`}>{tc('clip state', STATE_WORDS[state])}</span>}</span><span className="mono clip-row-meta"><span className="clip-row-label" title={item.entry.label}>{item.entry.label}</span>{' '}<span className="clip-row-length">· {seconds(item.entry.duration)} · {tpc('clip row', item.entry.frames, {one: '{count} frame', other: '{count} frames'})}</span></span></span>
  </button></li>;
}

/** The hero's animations: a search, group chips with counts, All / Replaced, and the rows. With a
 * search or Replaced, matches of every group show under their group's heading. Clips no animation
 * graph of the hero names are folded at the end (shown with a search). */
export function ClipList({project, items, folded, fits, selected, select, group, setGroup, filter, setFilter, query, setQuery, status, note}: {
  project: Project; items: ClipItem[]; folded: ClipItem[]; fits: Map<string, FitReport | 'checking' | Error>;
  selected: string; select: (target: string) => void; group: ClipGroup; setGroup: (group: ClipGroup) => void;
  filter: ListFilter; setFilter: (filter: ListFilter) => void; query: string; setQuery: (query: string) => void;
  /** Shown instead of the rows (not loaded, loading, failed). */status?: ReactNode;
  /** One line under the heading (where clips this list leaves out are). */note?: ReactNode;
}) {
  const t = useT();
  const search = useId();
  const replaced = items.filter(item => item.row);
  const pool = (filter === 'replaced' ? replaced : items).filter(item => matches(item, query));
  const across = Boolean(query.trim()) || filter === 'replaced';
  const shown = across ? pool : pool.filter(item => item.entry.group === group);
  const foldedShown = folded.filter(item => (across || item.entry.group === group) && matches(item, query) && filter === 'all');
  // A search shows the clips no animation graph names among the others: they are counted with them.
  const counts = groupCounts(across ? [...pool, ...foldedShown] : pool);
  const groups = across ? GROUPS.filter(g => counts[g.id]) : GROUPS.filter(g => g.id === group);
  // The selected row in view when the page set the selection or the shown rows changed (opening on a
  // replaced clip, a search, a filter): only its own list scrolls, never the page, and focus stays.
  const root = useRef<HTMLElement>(null), clicked = useRef(false);
  // The list's box ends above the page's foot bar while its rows have a height worth scrolling there (a message open above
  // the page leaves less): the rows take the room, so what stands under them is never drawn over them.
  useRoomToBar(root, {below: aroundRows});
  // Also when the list's box changes size (the window, or the foot bar starting or ending to stick), until the
  // user scrolls the list by hand. Choosing a clip, by mouse or keyboard, follows it again from that moment,
  // as does a new selection, filter or search. Only the user's own scrolling counts as by hand (the wheel, a
  // touch, the scroll bar, the scroll keys): the browser moving a box that grew is not the user's.
  const byHand = useRef(false), watcher = useRef<ResizeObserver | null>(null);
  const reveal = useCallback(() => {
    const element = root.current?.querySelector<HTMLElement>('.clip-row.selected');
    const box = element?.closest<HTMLElement>('.clip-rows');
    if (!element || !box) return;
    const top = element.getBoundingClientRect().top - box.getBoundingClientRect().top + box.scrollTop, bottom = top + element.offsetHeight;
    const next = top < box.scrollTop ? top : bottom > box.scrollTop + box.clientHeight ? bottom - box.clientHeight : box.scrollTop;
    if (next !== box.scrollTop) box.scrollTop = next;
  }, []);
  useEffect(() => {
    byHand.current = false;
    if (clicked.current) { clicked.current = false; return; }
    reveal();
  }, [selected, filter, query, group, shown.length, reveal]);
  useEffect(() => {
    const list = root.current;
    if (!list) return;
    const inRows = (target: EventTarget | null) => target instanceof Element && Boolean(target.closest('.clip-rows'));
    const wheel = (event: Event) => { if (inRows(event.target)) byHand.current = true; };
    // A press on the box itself is its scroll bar; the middle button starts the browser's own scrolling.
    const press = (event: PointerEvent) => { if (event.target instanceof Element && (event.target.classList.contains('clip-rows') || (event.button === 1 && inRows(event.target)))) byHand.current = true; };
    const keys = (event: KeyboardEvent) => { if (inRows(event.target) && ['PageUp', 'PageDown', 'Home', 'End', 'ArrowUp', 'ArrowDown'].includes(event.key)) byHand.current = true; };
    list.addEventListener('wheel', wheel, {capture: true, passive: true});
    list.addEventListener('touchmove', wheel, {capture: true, passive: true});
    list.addEventListener('pointerdown', press, true);
    list.addEventListener('keydown', keys, true);
    const follow = () => { if (!byHand.current) reveal(); };
    const resize = typeof ResizeObserver === 'function' ? new ResizeObserver(follow) : null;
    watcher.current = resize;
    resize?.observe(list);
    window.addEventListener('resize', follow);
    return () => {
      list.removeEventListener('wheel', wheel, true); list.removeEventListener('touchmove', wheel, true);
      list.removeEventListener('pointerdown', press, true); list.removeEventListener('keydown', keys, true);
      window.removeEventListener('resize', follow); resize?.disconnect(); watcher.current = null;
    };
  }, [reveal]);
  // Every list box on screen is watched, also one that came in later (a group opened, the layout changed).
  useEffect(() => { root.current?.querySelectorAll('.clip-rows').forEach(box => watcher.current?.observe(box)); });
  const row = (item: ClipItem) => <Row key={item.entry.target} item={item} selected={selected === item.entry.target} select={() => { byHand.current = false; if (item.entry.target !== selected) clicked.current = true; select(item.entry.target); }} state={clipState(project, item, fits)} reason={clipReason(project, item, clipState(project, item, fits))}/>;
  // How the names are made: in Full the line under the list; in Short its "?" ends the list's title line.
  const short = useExplanations()[0] === 'short';
  const namesNote = <Explain label={t('Animations')}>{t('Names are made from the game’s clip names; the clip name is shown under each.')}</Explain>;
  return <section ref={root} className="studio-card clip-list" style={{'--clip-groups': groups.length} as CSSProperties} aria-label={t('Animations')}>
    <div className="clip-list-head">
      {short ? <span className="clip-list-title"><h3>{t('Animations')}</h3>{namesNote}</span> : <h3>{t('Animations')}</h3>}
      <span className="studio-view-group" role="group" aria-label={tc('filter', 'Show')}>
        <button type="button" aria-pressed={filter === 'all'} onClick={() => setFilter('all')}>{t('All {count}', {count: items.length})}</button>
        <button type="button" aria-pressed={filter === 'replaced'} onClick={() => setFilter('replaced')}>{t('Replaced {count}', {count: replaced.length})}</button>
      </span>
    </div>
    {note}
    <label className="sr-only" htmlFor={search}>{t('Search animations')}</label>
    <input id={search} className="clip-search" type="search" placeholder={t('Search animations…')} value={query} onChange={event => setQuery(event.target.value)}/>
    {/* No hero chosen: no groups to show (the list says to choose the hero). */}
    {project.original_model && <div className="clip-chips" role="group" aria-label={t('Groups')}>
      {GROUPS.map(g => <button key={g.id} type="button" className="clip-chip" aria-pressed={!across && group === g.id} onClick={() => { setGroup(g.id); if (filter === 'replaced') setFilter('all'); if (query) setQuery(''); }}>{tc('clip group', g.title)} <small>{counts[g.id]}</small></button>)}
    </div>}
    {status ?? <>
      {across
        ? groups.map(g => <div key={g.id} className="clip-group">
          <h4>{tc('clip group', g.title)} · {counts[g.id]}</h4>
          <ul className="clip-rows">{shown.filter(item => item.entry.group === g.id).map(row)}{foldedShown.filter(item => item.entry.group === g.id).map(row)}</ul>
        </div>)
        : <div className="clip-group"><h4>{tc('clip group', groupTitle(group))} · {counts[group]}</h4><ul className="clip-rows">{shown.map(row)}</ul></div>}
      {across && !shown.length && !foldedShown.length && <p className="hint">{filter === 'replaced' && !query ? t('No clip is replaced yet.') : t('No clip matches the search.')}</p>}
      {!across && foldedShown.length > 0 && <details className="clip-folded">
        <summary>{tp(foldedShown.length, {one: '{count} more · No animation graph of this hero names these', other: '{count} more · No animation graph of this hero names these'})}</summary>
        <ul className="clip-rows">{foldedShown.map(row)}</ul>
      </details>}
      {!short && <div className="hint clip-list-note">{namesNote}</div>}
    </>}
  </section>;
}
