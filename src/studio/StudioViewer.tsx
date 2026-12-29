import { useRef, type CSSProperties, type KeyboardEvent, type ReactNode } from 'react';
import './studioViewer.css';

/* The viewer frame of the studio design: the view (left of the page, square where it fits), a
   "Show" column inside its right edge (what is drawn, the legend, how to move the view) and a dock
   at its foot for what one tries in the view (tiles, scrubbers, a small card with buttons). Put it
   inside `StudioView` (its bar on top) or use it on its own. */

/** The view with its Show column (`show`, optional) and its dock (`dock`, optional). `children`
 * is the 3D view or picture; it fills the stage. */
export function StudioViewer({show, dock, children, className = ''}: {show?: ReactNode; dock?: ReactNode; children: ReactNode; className?: string}) {
  return <div className={`studio-viewer ${className}`}>
    <div className={`studio-viewer-mid${show ? ' with-show' : ''}`}>
      <div className="studio-viewer-stage">{children}</div>
      {show}
    </div>
    {dock}
  </div>;
}

/** The Show column: a small heading (`label`, the page's own word, for example t('Show')), its
 * checks and buttons (`children`), then optional `legend` entries (colour and text) and a `hint`
 * (how to move the view; one entry a line). */
export function ViewerShow({label, children, legend, hint}: {label: ReactNode; children?: ReactNode; legend?: {colour: string; text: ReactNode}[]; hint?: ReactNode[]}) {
  return <div className="studio-viewer-show">
    <div className="studio-viewer-show-list"><span className="studio-viewer-label">{label}</span>{children}</div>
    {legend && legend.length > 0 && <ul className="studio-viewer-legend">{legend.map((entry, at) => <li key={at}><i style={{background: entry.colour}} aria-hidden="true"/>{entry.text}</li>)}</ul>}
    {hint && hint.length > 0 && <p className="studio-viewer-hint">{hint.map((line, at) => <span key={at}>{line}{at < hint.length - 1 && <span className="sr-only"> · </span>}</span>)}</p>}
  </div>;
}

/** The dock at the view's foot: a main part (`children`: a head line, tiles, scrubbers) and an
 * optional card at its right (`aside`, usually a `DockCard`). */
export function ViewerDock({title, status, children, aside}: {title?: ReactNode; status?: ReactNode; children: ReactNode; aside?: ReactNode}) {
  return <div className={`studio-dock${aside ? ' with-aside' : ''}`}>
    <div className="studio-dock-main">
      {(title || status) && <div className="studio-dock-head">{title && <strong>{title}</strong>}{status && <span className="studio-dock-status" role="status">{status}</span>}</div>}
      {children}
    </div>
    {aside}
  </div>;
}

/** The small card of the dock: a title, its text and its (boxed) buttons. */
export function DockCard({title, children}: {title: ReactNode; children?: ReactNode}) {
  return <div className="studio-dock-card"><strong>{title}</strong>{children}</div>;
}

/** One dock tile: an icon (a small drawing, about 28 px) and a label. */
export interface DockTile<T extends string> { id: T; label: string; icon?: ReactNode; disabled?: boolean; /** A second, smaller line under the label. */detail?: string; /** A tooltip. */title?: string }

/** Dock tiles with radio behaviour: one is chosen; arrow keys move and choose, Home and End go to
 * the ends (a radio group named `label`). */
export function DockTiles<T extends string>({label, tiles, value, onChange, disabled}: {label: string; tiles: DockTile<T>[]; value: T | null; onChange: (value: T) => void; disabled?: boolean}) {
  const refs = useRef(new Map<string, HTMLButtonElement>());
  const usable = tiles.filter(tile => !tile.disabled);
  function keys(event: KeyboardEvent<HTMLDivElement>) {
    const at = usable.findIndex(tile => tile.id === value);
    const next = ({ArrowRight: at + 1, ArrowDown: at + 1, ArrowLeft: at - 1, ArrowUp: at - 1, Home: 0, End: usable.length - 1} as Record<string, number>)[event.key];
    if (next === undefined || disabled || !usable.length) return;
    event.preventDefault();
    const tile = usable[(next + usable.length) % usable.length];
    onChange(tile.id); refs.current.get(tile.id)?.focus();
  }
  const focusable = usable.some(tile => tile.id === value) ? value : usable[0]?.id;
  return <div className="studio-dock-tiles" role="radiogroup" aria-label={label} onKeyDown={keys}>
    {tiles.map(tile => <button key={tile.id} type="button" role="radio" aria-checked={tile.id === value} disabled={disabled || tile.disabled} tabIndex={tile.id === focusable ? 0 : -1}
      ref={element => { if (element) refs.current.set(tile.id, element); else refs.current.delete(tile.id); }} className="studio-dock-tile" title={tile.title} onClick={() => onChange(tile.id)}>
      {tile.icon}<span>{tile.label}</span>{tile.detail && <small className="studio-dock-tile-detail">{tile.detail}</small>}
    </button>)}
  </div>;
}

/** The scrubber's filled part, from 0 (or the start, when 0 is not inside the range) to the thumb, as shares of
 * the thumb's travel (the track less the thumb's width, so the fill ends at the thumb's centre): where it starts,
 * how long it is, and where 0 lies. */
export function scrubFill(value: number, min: number, max: number): {start: number; width: number; zero: number} {
  const range = max - min || 1;
  const at = (Math.min(Math.max(value, min), max) - min) / range, zero = min < 0 && max > 0 ? -min / range : 0;
  return {start: Math.min(at, zero), width: Math.abs(at - zero), zero};
}

/** A scrubber: a slider in the studio look (the track marked in tenths, the value filled from 0
 * where 0 lies inside the range, else from the start), its label and value on top and optional
 * marks under it (`ends`, for example the minimum, 0 and the maximum). */
export function Scrubber({label, value, min, max, step = 1, onChange, shown, ends, disabled}: {label: string; value: number; min: number; max: number; step?: number; onChange: (value: number) => void; /** The value as shown (with its unit); the number when unset. */shown?: ReactNode; ends?: ReactNode[]; disabled?: boolean}) {
  const range = max - min || 1;
  const zero = min < 0 && max > 0 ? (0 - min) / range * 100 : 0;
  const at = (Math.min(Math.max(value, min), max) - min) / range * 100;
  const fill = scrubFill(value, min, max);
  const style = {'--from': `${Math.min(zero, at)}%`, '--fill': `${Math.abs(at - zero)}%`, '--zero': `${zero}%`, '--fill-start': fill.start, '--fill-width': fill.width, '--zero-at': fill.zero} as CSSProperties;
  return <label className={`studio-scrub${zero > 0 ? ' centred' : ''}`}>
    <span className="studio-scrub-top"><span>{label}</span><output>{shown ?? value}</output></span>
    <span className="studio-scrub-bar" style={style}>{zero > 0 && <span className="studio-scrub-zero" aria-hidden="true"/>}<span className="studio-scrub-fill" aria-hidden="true"/><input type="range" aria-label={label} min={min} max={max} step={step} value={value} disabled={disabled} onChange={event => onChange(Number(event.target.value))}/></span>
    {ends && ends.length > 0 && <span className="studio-scrub-ends" aria-hidden="true">{ends.map((end, index) => <span key={index}>{end}</span>)}</span>}
  </label>;
}
