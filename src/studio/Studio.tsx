import { useLayoutEffect, useRef, type KeyboardEvent, type ReactNode } from 'react';
import './studio.css';
import { ViewLookButton } from '../theme/ViewBackdrop';

/** The studio frame shared by the step pages (Physics & preview first; Prepare model and
 * Appearance & weapons use the same pieces): a top bar, a tab strip with a status word per tab,
 * a view card beside the tab panels and an action bar at the bottom. Colours come from the
 * theme tokens only. */
export function StudioFrame({label, className = '', children}: {/** The frame's accessible name. */label: string; className?: string; children: ReactNode}) {
  return <section className={`studio-frame ${className}`} aria-label={label}>{children}</section>;
}

/** The top bar: what is open (`title`), a badge (`badge`), a short status line, and the page's
 * tools on the right (`children`). `below` spans the whole bar under them (a confirmation, a message). */
export function StudioTopBar({title, badge, badgeTone, status, children, below}: {title: ReactNode; badge?: ReactNode; /** The badge's colour; the accent when unset. */badgeTone?: StudioTone; status?: ReactNode; children?: ReactNode; below?: ReactNode}) {
  return <div className="studio-topbar">
    <div className="studio-topbar-id"><strong className="studio-topbar-title">{title}</strong>{badge && <span className={badgeTone ? `studio-badge ${badgeTone}` : 'studio-badge'}>{badge}</span>}{status && <span className="studio-topbar-status">{status}</span>}</div>
    {children && <div className="studio-topbar-tools">{children}</div>}
    {below && <div className="studio-topbar-below">{below}</div>}
  </div>;
}

/** A status word's colour: `ok` (green, a state that is fine), `changed` (accent, something the
 * user changed), `attention` (amber, something to do), `quiet` (muted, not in use). */
export type StudioTone = 'ok' | 'changed' | 'attention' | 'quiet';
export interface StudioTab<T extends string> { id: T; label: string; status?: string; tone?: StudioTone; title?: string }
const tabId = (base: string, id: string) => `${base}-tab-${id}`;
const panelId = (base: string, id: string) => `${base}-panel-${id}`;

/** The tab strip (a tab list: arrow keys, Home and End move between the tabs). `base` makes the
 * ids that tie each tab to its `StudioTabPanel`. */
export function StudioTabs<T extends string>({label, base, tabs, active, onSelect}: {label: string; base: string; tabs: StudioTab<T>[]; active: T; onSelect: (id: T) => void}) {
  const refs = useRef(new Map<string, HTMLButtonElement>());
  function keys(event: KeyboardEvent<HTMLDivElement>) {
    const at = tabs.findIndex(tab => tab.id === active);
    const next = ({ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: tabs.length - 1} as Record<string, number>)[event.key];
    if (next === undefined) return;
    event.preventDefault();
    const tab = tabs[(next + tabs.length) % tabs.length];
    onSelect(tab.id); refs.current.get(tab.id)?.focus();
  }
  return <div className="studio-tabs" role="tablist" aria-label={label} onKeyDown={keys}>
    {tabs.map(tab => <button key={tab.id} type="button" role="tab" id={tabId(base, tab.id)} aria-controls={panelId(base, tab.id)} aria-selected={tab.id === active} tabIndex={tab.id === active ? 0 : -1} title={tab.title}
      ref={element => { if (element) refs.current.set(tab.id, element); else refs.current.delete(tab.id); }} className="studio-tab" onClick={() => onSelect(tab.id)}>
      <span>{tab.label}</span>{tab.status && <>{' '}<small className={`studio-tab-status ${tab.tone ?? 'quiet'}`}>{tab.status}</small></>}
    </button>)}
  </div>;
}

/** One tab's panel. Inactive panels stay mounted (hidden), so what they hold (a pending result,
 * a typed value) survives a tab switch. */
export function StudioTabPanel({base, id, active, className = '', children}: {base: string; id: string; active: boolean; className?: string; children: ReactNode}) {
  return <div role="tabpanel" id={panelId(base, id)} aria-labelledby={tabId(base, id)} hidden={!active} className={`studio-tab-panel ${className}`}>{children}</div>;
}

/** A card in a tab panel, with an optional title row (`title`, a badge, actions on the right). */
export function StudioCard({title, badge, actions, sub, className = '', children}: {title?: ReactNode; badge?: ReactNode; actions?: ReactNode; sub?: ReactNode; className?: string; children?: ReactNode}) {
  return <div className={`studio-card ${className}`}>
    {(title || actions) && <div className="studio-card-head">{title && <h3>{title}</h3>}{badge && <span className="studio-badge">{badge}</span>}{actions && <span className="studio-card-actions">{actions}</span>}</div>}
    {sub && <p className="studio-card-sub">{sub}</p>}
    {children}
  </div>;
}

/** The view card: a bar on top (view choices; `barEnd` sits at its right end), the 3D view, and a
 * footer line; the bar ends with the Light backdrop button. `barRef`/`footRef` give a view rendered inside the stage a place to put its own
 * toolbar and notes (through a portal), so they read as one bar. */
export function StudioView({title, bar, barEnd, barRef, note, footer, footRef, footShown = false, className = '', children}: {/** The foot shows also when it holds only controls (it hides while it holds no text). */footShown?: boolean; title: string; /** One line between the bar and the view, in sight wherever the bar is: why the view is not what was asked for. */note?: ReactNode; bar?: ReactNode; barEnd?: ReactNode; barRef?: (element: HTMLElement | null) => void; footer?: ReactNode; footRef?: (element: HTMLElement | null) => void; className?: string; children: ReactNode}) {
  return <section className={`studio-view ${className}`} aria-label={title}>
    <div className="studio-view-bar">{bar}<span className="studio-view-slot" ref={barRef}/><span className="studio-view-bar-end">{barEnd}<ViewLookButton/></span></div>
    {note && <p className="studio-view-note attention" role="status">{note}</p>}
    <div className="studio-view-stage">{children}</div>
    <div className={footShown ? 'studio-view-foot shown' : 'studio-view-foot'}>{footer}<div className="studio-view-foot-slot" ref={footRef}/></div>
  </section>;
}

/** The page head of the studio design: the step line (`step`, the page's own words, for example
 * "Step 3 of 6"; none on a page that is no step), the title with the hero chip (`hero`), one
 * sentence (`text`), and on the right a compact card for the file or state the page works on
 * (`card`) and the Explanations box (`explanations`: pass `<Explanations/>` only once the page's
 * explanations are wrapped in `<Explain>`). Opt-in: pages that do not use it keep their head. The hero chip
 * sits beside the heading, not in it, so the heading's name is the title alone. `cardWide`: the card may grow
 * past its usual 420 px. `sideTogether`: the card and the Explanations box stay on one line beside the title
 * (the title's sentence wraps instead) until the window is narrow. */
export function StudioPageHead({step, title, hero, text, card, explanations, cardWide = false, sideTogether = false, className = ''}: {step?: ReactNode; title: ReactNode; hero?: ReactNode; text?: ReactNode; card?: ReactNode; explanations?: ReactNode; cardWide?: boolean; sideTogether?: boolean; className?: string}) {
  return <header className={`page-title studio-head${sideTogether ? ' side-together' : ''} ${className}`}>
    <div className="studio-head-main">
      {step && <span className="studio-eyebrow studio-head-step">{step}</span>}
      <div className="studio-head-title"><h1>{title}</h1>{hero && <span className="studio-hero-chip">{hero}</span>}</div>
      {text && <p>{text}</p>}
    </div>
    {(card || explanations) && <div className="studio-head-side">{card && <div className={cardWide ? 'studio-head-card wide' : 'studio-head-card'}>{card}</div>}{explanations}</div>}
  </header>;
}

/** The action bar at the bottom of the frame: a state mark, a headline and a line of text, and
 * the page's actions on the right. Not a live region (the page's own messages are). `lead`
 * (optional) sits at the bar's left edge, before the mark. `atFoot`: the bar ends the page; in a window at least
 * 1000 px tall it stays at the bottom edge of the page's scroll area while the page scrolls (lower: it scrolls with
 * the page). While it sticks, the page's scroll area carries the room it takes as `--studio-foot-h` (its measured
 * height; 0px otherwise), for page rules that size a view from the window's height. The page's main action is its last button, a
 * `primary` with the app's own text and no mark added. */
export function StudioActionBar({tone = 'quiet', title, text, lead, atFoot = false, mark: showMark = true, label, children}: {tone?: StudioTone; title: ReactNode; text?: ReactNode; lead?: ReactNode; atFoot?: boolean;
  /** false: no state mark is drawn. */mark?: boolean; /** The bar's accessible name (it is then a named region). */label?: string; children?: ReactNode}) {
  const mark = {ok: '✓', changed: '●', attention: '!', quiet: '—'}[tone];
  const bar = useRef<HTMLElement>(null);
  useFootRoom(bar, atFoot);
  return <footer ref={bar} className={`studio-action-bar ${tone}${atFoot ? ' at-foot' : ''}`} role={label ? 'region' : undefined} aria-label={label}>
    {lead && <div className="studio-action-lead">{lead}</div>}
    {showMark && <span className="studio-action-mark" aria-hidden="true">{mark}</span>}
    <div className="studio-action-text"><strong>{title}</strong>{text && <p>{text}</p>}</div>
    {children && <div className="studio-action-buttons">{children}</div>}
  </footer>;
}

/** Places the bar again whenever the page, the scroll area or the window changes size. The first placement runs in a
 * layout effect (before the page is painted, so the bar does not jump on arriving); later ones are coalesced to one
 * per animation frame: a ResizeObserver delivery only asks for a frame and writes nothing itself, so no write inside
 * a delivery resizes what the observer watches. */
function useFootRoom(bar: { current: HTMLElement | null }, atFoot: boolean) {
  useLayoutEffect(() => {
    const element = bar.current;
    const area = element?.closest('main');
    if (!atFoot || !element || !area) return;
    return followFootBar(element, area);
  }, [bar, atFoot]);
}

/** Places a foot bar now and follows size changes (see useFootRoom); returns the function that stops and puts the
 * page's own margins back. */
export function followFootBar(element: HTMLElement, area: HTMLElement): () => void {
  const owner = String(Math.random());
  const update = (): boolean => {
    if (!element.getClientRects().length) return false; // a bar on a page not shown: leaves the shown page's values alone
    const sticks = typeof getComputedStyle === 'function' && getComputedStyle(element).position === 'sticky';
    if (sticks) {
      const height = `${Math.ceil(element.getBoundingClientRect().height)}px`;
      if (area.style.getPropertyValue('--studio-foot-h') !== height) area.style.setProperty('--studio-foot-h', height);
      if (area.dataset.studioFoot !== owner) area.dataset.studioFoot = owner;
    } else if (area.dataset.studioFoot === owner) { area.style.removeProperty('--studio-foot-h'); delete area.dataset.studioFoot; }
    return placeFootBar(element, area, sticks);
  };
  // A placement that wrote something is checked once more in the next frame (the first one, on arriving, may have
  // read the page with a scroll bar the placed page does not have); after two such passes in a row one is skipped.
  // Whatever a pass did, a quiet check follows (footQuiet), so a skipped or missed pass is never the last word.
  const quiet = footQuiet(update);
  const settle = footSettle(update, () => frame.ask(), 2, quiet.arm);
  const frame = footFrames(settle);
  if (update()) frame.ask();
  const resize = typeof ResizeObserver === 'function' ? new ResizeObserver(frame.ask) : null;
  resize?.observe(element);
  resize?.observe(area);
  for (const child of Array.from(area.children)) resize?.observe(child);
  const tall = typeof window.matchMedia === 'function' ? window.matchMedia('(min-height: 1000px)') : null;
  tall?.addEventListener?.('change', frame.ask);
  window.addEventListener('resize', frame.ask);
  return () => { frame.cancel(); quiet.cancel(); resize?.disconnect(); tall?.removeEventListener?.('change', frame.ask); window.removeEventListener('resize', frame.ask); if (area.dataset.studioFoot === owner) { area.style.removeProperty('--studio-foot-h'); delete area.dataset.studioFoot; } placeFootBar(element, area, false); };
}

/** One placement in a frame (see followFootBar): when it writes, asks for one more frame; after `limit` writing
 * passes in a row it skips one, so a placement that keeps changing the page (a scroll bar that comes and goes) stops. */
export function footSettle(place: () => boolean, again: () => void, limit = 2, after?: () => void): () => void {
  let streak = 0;
  return () => {
    if (streak >= limit) streak = 0;
    else if (place()) { streak += 1; again(); } else streak = 0;
    after?.();
  };
}

/** The check after a burst of placements: `arm` (called after every frame pass, skipped or not) places once more two
 * frames later and again about 150 ms later, when the page's own scripts have fitted it. A check that writes arms the
 * next ones; after `limit` writing checks in a row (within a second) no more are armed, so two layouts that truly
 * alternate still stop. A check that writes nothing ends the run. */
export function footQuiet(place: () => boolean, limit = 3): {arm: () => void; cancel: () => void} {
  const request = typeof requestAnimationFrame === 'function' ? requestAnimationFrame : (callback: () => void) => window.setTimeout(callback, 16);
  const stop = typeof cancelAnimationFrame === 'function' ? cancelAnimationFrame : (id: number) => window.clearTimeout(id);
  let frame = 0, timer = 0, writes = 0, last = 0;
  const cancel = () => { if (frame) stop(frame); if (timer) window.clearTimeout(timer); frame = 0; timer = 0; };
  const check = () => { if (place()) { writes += 1; last = Date.now(); arm(); } else writes = 0; };
  const arm = () => {
    cancel();
    if (writes >= limit) { if (Date.now() - last < 1000) return; writes = 0; }
    frame = request(() => { frame = request(() => { frame = 0; check(); }); });
    timer = window.setTimeout(() => { timer = 0; check(); }, 150);
  };
  return {arm, cancel};
}

/** Runs `run` at most once per animation frame however often `ask` is called before it. */
export function footFrames(run: () => void): {ask: () => void; cancel: () => void} {
  const request = typeof requestAnimationFrame === 'function' ? requestAnimationFrame : (callback: () => void) => window.setTimeout(callback, 16);
  const stop = typeof cancelAnimationFrame === 'function' ? cancelAnimationFrame : (id: number) => window.clearTimeout(id);
  let pending: number | null = null;
  return {
    ask: () => { if (pending === null) pending = request(() => { pending = null; run(); }); },
    cancel: () => { if (pending !== null) stop(pending); pending = null; },
  };
}

/** What a foot bar's margins must be so that its bottom meets the scroll area's bottom at every scroll position,
 * from the bar's place in the FLOW (not where it sticks). All lengths in px, in the scroll area's own coordinates.
 * - `trailing`: what follows the bar in the layout (its ancestors' bottom paddings, borders and collapsing margins,
 *   and the area's bottom padding): taken up by a negative bottom margin, so the page ends where the bar ends.
 * - a page whose content and bar fit gets the room left added above the bar (it rests at the foot); one that is over
 *   by no more than the bar's own top margin takes it from that margin, so it does not start to scroll.
 * - `flowBottom` is read with the margin the bar has now (`currentTop`; `marginTop` is the page's own), so the read
 *   needs no change to the page.
 * - `previousMargin`: the bottom margin of the block before the bar when the two collapse (0 when they do not): the
 *   room is added to the gap between them, the larger of the two margins.
 * `fits`: the page can end at the area's bottom (the caller then gives back a part of a pixel of scroll).
 * Pure (tested with given numbers). */
export function footMargins({flowBottom, clientHeight, trailing, marginTop, marginBottom, currentTop = marginTop, previousMargin = 0}: {flowBottom: number; clientHeight: number; trailing: number; marginTop: number; marginBottom: number; currentTop?: number; previousMargin?: number}): {top: number; bottom: number; fits: boolean} {
  const gap = (margin: number) => Math.max(previousMargin, margin);
  const bottomAtOwn = flowBottom - (gap(currentTop) - gap(marginTop));
  const room = clientHeight - bottomAtOwn;
  const wanted = gap(marginTop) + room;
  const fits = room >= 0 || wanted >= previousMargin;
  return {top: room !== 0 && fits ? wanted : marginTop, bottom: marginBottom - Math.max(0, trailing), fits};
}

/** What follows a bar in the layout up to the end of the scroll area's content: walking up from the bar, each
 * ancestor's bottom padding and border, the bottom margin that comes out of it (margins collapse through a plain
 * block ancestor with no bottom padding or border), and the area's bottom padding. From computed styles only, so content after
 * the bar elsewhere (or where the bar sticks) never counts. */
export function footTrailing(chain: {paddingBottom: number; borderBottom: number; marginBottom: number; /** a plain block box (margins collapse through it) */ block: boolean}[], barMarginBottom: number, areaPaddingBottom: number): number {
  let total = 0, margin = barMarginBottom;
  for (const box of chain) {
    if (box.block && box.paddingBottom === 0 && box.borderBottom === 0) margin = Math.max(margin, box.marginBottom);
    else { total += margin + box.paddingBottom + box.borderBottom; margin = box.marginBottom; }
  }
  return total + margin + areaPaddingBottom;
}

/** Puts a sticking foot bar's bottom on the scroll area's bottom at every scroll position (see footMargins), for a
 * bar that is the page's last content; otherwise (not sticking, content after the bar) puts back the page's own
 * margins. The page is read as it stands, with the margins already placed (so the read never makes a scroll bar
 * appear that the placed page does not have): only the stickiness is switched off for the read and put back at
 * once, and the page's own margins are taken from the computed style with the inline ones off (a style read, no
 * layout). A margin, align-self or data-foot-* value is written only when it really changes; returns whether
 * anything was written. data-foot-top: px added to the bar's own top margin (negative: taken from it so a page
 * that fits does not scroll); data-foot-bottom: px taken up below it. So the computed margin minus data-foot-top is
 * always the page's own margin. */
export function placeFootBar(bar: HTMLElement, area: HTMLElement, sticks: boolean): boolean {
  let want = {top: '', bottom: '', align: '', footTop: undefined as string | undefined, footBottom: undefined as string | undefined};
  if (sticks && lastContent(bar, area)) {
    const saved = {top: bar.style.marginTop, bottom: bar.style.marginBottom, align: bar.style.alignSelf, position: bar.style.position, overflow: area.style.overflowY};
    try { want = readFootBar(bar, area, saved); }
    finally { bar.style.marginTop = saved.top; bar.style.marginBottom = saved.bottom; bar.style.alignSelf = saved.align; bar.style.position = saved.position; area.style.overflowY = saved.overflow; }
  }
  let changed = false;
  const same = (now: string, next: string) => now === next || (now !== '' && next !== '' && Math.abs(parseFloat(now) - parseFloat(next)) < 0.02);
  if (!same(bar.style.marginTop, want.top)) { bar.style.marginTop = want.top; changed = true; }
  if (!same(bar.style.marginBottom, want.bottom)) { bar.style.marginBottom = want.bottom; changed = true; }
  if (bar.style.alignSelf !== want.align) { bar.style.alignSelf = want.align; changed = true; }
  if (want.footTop === undefined) { if ('footTop' in bar.dataset) delete bar.dataset.footTop; }
  else if (bar.dataset.footTop !== want.footTop) bar.dataset.footTop = want.footTop;
  if (want.footBottom === undefined) { if ('footBottom' in bar.dataset) delete bar.dataset.footBottom; }
  else if (bar.dataset.footBottom !== want.footBottom) bar.dataset.footBottom = want.footBottom;
  return changed;
}

/** The read for placeFootBar. */
function readFootBar(bar: HTMLElement, area: HTMLElement, placed: {top: string; bottom: string; align: string}) {
  const px = (value: string | undefined) => parseFloat(value ?? '') || 0;
  // Margins go down to the layout's step (1/64 px), so the bar's end never passes the area's end, not even by a part
  // of a pixel (that would give the area a scroll bar with nothing to scroll).
  const step = (value: number) => Math.floor(value * 64) / 64;
  const exact = (value: number) => String(Math.round(value * 1e6) / 1e6);
  // The page's own margins, with the inline ones off for the read. The typed style map gives computed values without
  // a layout (getComputedStyle's margins are used values: a layout with the margins off, and a scroll bar it may bring
  // back); the fallback is for engines without one.
  bar.style.marginTop = ''; bar.style.marginBottom = '';
  const map = typeof bar.computedStyleMap === 'function' ? bar.computedStyleMap() : null;
  const typed = (name: string) => { const value = map?.get(name); return typeof CSSUnitValue === 'function' && value instanceof CSSUnitValue && value.unit === 'px' ? value.value : null; };
  let marginTop = typed('margin-top'), marginBottom = typed('margin-bottom');
  if (marginTop === null || marginBottom === null) { const own = getComputedStyle(bar); marginTop = px(own.marginTop); marginBottom = px(own.marginBottom); }
  bar.style.marginTop = placed.top; bar.style.marginBottom = placed.bottom;
  const currentTop = placed.top ? px(placed.top) : marginTop;
  const parent = bar.parentElement;
  const parentDisplay = parent ? getComputedStyle(parent).display ?? '' : '';
  // The bar's top margin collapses with the bottom margin of the block before it in a plain block parent.
  let previousMargin = 0;
  if (/^(block|flow-root|list-item)$/.test(parentDisplay)) {
    let previous = bar.previousElementSibling as HTMLElement | null;
    while (previous && (!previous.getClientRects().length || /^(absolute|fixed)$/.test(getComputedStyle(previous).position ?? ''))) previous = previous.previousElementSibling as HTMLElement | null;
    const box = previous ? getComputedStyle(previous) : null;
    if (box && !/^inline/.test(box.display ?? '') && (box.float ?? 'none') === 'none') previousMargin = Math.max(0, px(box.marginBottom));
  }
  const chain: Parameters<typeof footTrailing>[0] = [];
  for (let element = parent; element && element !== area; element = element.parentElement) {
    const box = getComputedStyle(element);
    chain.push({paddingBottom: px(box.paddingBottom), borderBottom: px(box.borderBottomWidth), marginBottom: px(box.marginBottom), block: box.display === 'block' && box.overflowY === 'visible'});
  }
  const trailing = footTrailing(chain, marginBottom, px(getComputedStyle(area).paddingBottom));
  // Read as the page lays out without a vertical scroll bar, always at that one width: the bar is pushed down only
  // when the flow then fits, and a page whose flow fits gets no scroll bar from it (one read with the scroll bar could
  // leave one the page keeps only because the bar fills the room it leaves: a column sized by the width grows when it
  // goes). A scroll bar that comes for something out of the flow (an open pop-up) changes nothing in this read, so the
  // bar stays where it was and cannot flip with it.
  bar.style.position = 'static';
  area.style.overflowY = 'hidden';
  const top = area.getBoundingClientRect().top + area.clientTop - area.scrollTop;
  const flowBottom = bar.getBoundingClientRect().bottom - top;
  // The area's inner height as laid out (clientHeight is rounded and can be a part of a pixel taller).
  const inner = Math.min(area.clientHeight, area.getBoundingClientRect().height - (area.offsetHeight - area.clientHeight));
  const margins = footMargins({flowBottom, clientHeight: inner, trailing, marginTop, marginBottom, currentTop, previousMargin});
  // In a grid the bar keeps its own height (a negative margin would stretch it).
  const align = parentDisplay.includes('grid') ? 'start' : '';
  // A page whose flow fits must not end past the area for a part of a pixel left over: with the new margins in place
  // the bar's end in the flow is read again and any excess is given back from above. Only the flow counts here, never
  // the scroll height: a pop-up hanging out of the flow below the window lets the page scroll for its sake but never
  // moves the bar.
  let topMargin = step(margins.top);
  const bottomMargin = step(margins.bottom);
  if (margins.fits) {
    bar.style.marginTop = `${topMargin}px`; bar.style.marginBottom = `${bottomMargin}px`; bar.style.alignSelf = align;
    const over = bar.getBoundingClientRect().bottom - top - inner;
    if (over > 0) topMargin = step(topMargin - over);
  }
  return {
    top: topMargin !== marginTop ? `${topMargin}px` : '',
    bottom: bottomMargin !== marginBottom ? `${bottomMargin}px` : '',
    align,
    footTop: topMargin !== marginTop ? exact(topMargin - marginTop) : undefined,
    footBottom: bottomMargin !== marginBottom ? exact(marginBottom - bottomMargin) : undefined,
  };
}

/** Nothing shown comes after the bar in the page (up to the scroll area). */
function lastContent(bar: HTMLElement, area: HTMLElement): boolean {
  for (let element: HTMLElement | null = bar; element && element !== area; element = element.parentElement) {
    for (let next = element.nextElementSibling; next; next = next.nextElementSibling) if (next.getClientRects().length) return false;
  }
  return true;
}
