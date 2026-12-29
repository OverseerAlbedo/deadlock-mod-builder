// i18n-area: common
import { Fragment, useId, useRef, type CSSProperties, type KeyboardEvent, type ReactNode } from 'react';
import type { StudioTone } from './Studio';
import './studioPlaces.css';

/** One box of a row: its name (`label`), the one line under it (`value`: the current value or the
 * state word), its state (`tone`, drawn as the mark at its right), an optional tooltip for the whole
 * box (`title`; when unset the value line's is the value itself) and an optional small control of its own (`control`,
 * for example a switch: drawn in the box where the mark would be, outside the tab). */
export interface StudioPlace<T extends string> { id: T; label: string; value: string; tone: StudioTone; title?: string; control?: ReactNode;
  /** An optional third line, smaller: for example what part of the screen the box changes. */detail?: string }

/** A labelled group of boxes. `numbered`: the boxes are steps in an order (1, 2, 3…; the numbers
 * are not read out). `quiet`: a section a normal user rarely opens (smaller and dimmer). `summary`:
 * shown in place of the group's boxes (pass no places then); it spans `summarySpan` columns (2). A
 * group with no places and no summary is not drawn, nor is its label. */
export interface StudioPlaceGroup<T extends string> { id: string; label?: ReactNode; numbered?: boolean; quiet?: boolean; places: StudioPlace<T>[]; summary?: ReactNode; summarySpan?: number }

const MARKS: Record<StudioTone, string> = {ok: '✓', changed: '●', attention: '!', quiet: '—'};

/** The page's places as a row of boxes in labelled groups: one tab list across all groups (arrow
 * keys, Home and End move between every box). Ids come from `base`: `<base>-tab-<id>` and
 * `<base>-panel-<id>` (the ids of `StudioTabPanel` with the same base); `ids` replaces them (for
 * example one panel for every box). `size="small"`: the second level inside a panel (one plain
 * group, title over value, no number and no mark but a dot for `attention`). */
export function StudioPlaces<T extends string>({label, base, groups, active, onSelect, size = 'large', ids, wrapWords = false, narrow, className = ''}: {
  /** Titles break only between words, never inside one. */wrapWords?: boolean;
  /** In a narrow row: `columns` boxes a row, or boxes at least `minWidth` px wide (as many as fit). */narrow?: {columns?: number; minWidth?: number};
  /** The tab list's name. */label: string; base: string; groups: StudioPlaceGroup<T>[]; active: T; onSelect: (id: T) => void;
  size?: 'large' | 'small'; ids?: {tab: (id: T) => string; panel: (id: T) => string}; className?: string}) {
  const refs = useRef(new Map<string, HTMLButtonElement>());
  const prefix = useId().replace(/:/g, '');
  const shown = groups.filter(group => group.places.length > 0 || group.summary);
  const places = shown.flatMap(group => group.summary ? [] : group.places);
  const tabId = ids?.tab ?? ((id: T) => `${base}-tab-${id}`);
  const panelId = ids?.panel ?? ((id: T) => `${base}-panel-${id}`);
  function keys(event: KeyboardEvent<HTMLDivElement>) {
    const at = places.findIndex(place => place.id === active);
    const next = ({ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: places.length - 1} as Record<string, number>)[event.key];
    if (next === undefined || !places.length) return;
    event.preventDefault();
    // A second-level row sits inside a panel: its keys do not reach a row around it.
    if (size === 'small') event.stopPropagation();
    const place = places[(next + places.length) % places.length];
    onSelect(place.id); refs.current.get(place.id)?.focus();
  }
  const span = (group: StudioPlaceGroup<T>) => group.summary ? group.summarySpan ?? 2 : group.places.length;
  // The grid: one column per box (a summary takes its span); each label spans its group. In a
  // narrow row every group takes rows of its own, as many columns as the first group has boxes.
  const style = {'--studio-places': shown.reduce((sum, group) => sum + span(group), 0), '--studio-places-narrow': narrow?.columns ?? Math.max(shown[0] ? span(shown[0]) : 1, 1), ...(narrow?.minWidth ? {'--studio-places-min': `${narrow.minWidth}px`} : {})} as CSSProperties;
  const order = (at: number, box: boolean) => ({order: at * 2 + (box ? 1 : 0)});
  function box(place: StudioPlace<T>, group: StudioPlaceGroup<T>, at: number, step: number, first: boolean) {
    const tab = <button key={place.id} type="button" role="tab" id={tabId(place.id)} aria-controls={panelId(place.id)} aria-selected={place.id === active} aria-describedby={group.label ? `${prefix}-${group.id}` : undefined} tabIndex={place.id === active ? 0 : -1} title={place.title}
      ref={element => { if (element) refs.current.set(place.id, element); else refs.current.delete(place.id); }}
      className={`studio-place ${place.tone}${group.numbered ? ' numbered' : ''}${group.quiet ? ' in-quiet' : ''}${first && !place.control ? ' first' : ''}`} data-step={group.numbered ? step : undefined}
      style={place.control ? undefined : order(at, true)} onClick={() => onSelect(place.id)}>
      {size === 'small' && place.tone === 'attention' && <span className="studio-place-dot" aria-hidden="true"/>}
      <span className="studio-place-title">{place.label}</span>{' '}
      <small className="studio-place-value" title={size === 'small' ? place.title : place.title ?? place.value}>{place.value}</small>
      {place.detail && <>{' '}<small className="studio-place-detail">{place.detail}</small></>}
      {size === 'large' && !place.control && <span className="studio-place-mark" aria-hidden="true">{MARKS[place.tone]}</span>}
    </button>;
    return place.control ? <div key={place.id} role="presentation" className={`studio-place-boxed ${place.tone}${group.quiet ? ' in-quiet' : ''}${first ? ' first' : ''}`} style={order(at, true)}>{tab}<span className="studio-place-control">{place.control}</span></div> : tab;
  }
  return <div className={`studio-places-box ${size}${wrapWords ? ' words' : ''}${narrow?.minWidth ? ' fit' : ''} ${className}`}>
    <div className={`studio-places ${size}`} style={style}>
      {/* The group names reach a screen reader as each box's description. */}
      {shown.map((group, at) => group.label && <span key={group.id} className={`studio-places-label${at > 0 ? ' later' : ''}${group.quiet ? ' quiet' : ''}`} id={`${prefix}-${group.id}`} aria-hidden="true" style={{...order(at, false), '--studio-span': span(group)} as CSSProperties}>{group.label}</span>)}
      <div className="studio-places-tabs" role="tablist" aria-label={label} onKeyDown={keys}>
        {shown.map((group, at) => <Fragment key={group.id}>{!group.summary && group.places.map((place, index) => box(place, group, at, index + 1, at > 0 && index === 0))}</Fragment>)}
      </div>
      {shown.map((group, at) => group.summary && <div key={group.id} className={`studio-place-summary${at > 0 ? ' first' : ''}`} role="group" aria-labelledby={group.label ? `${prefix}-${group.id}` : undefined} style={{...order(at, true), '--studio-span': span(group)} as CSSProperties}>{group.summary}</div>)}
    </div>
  </div>;
}
