// i18n-area: common
import { createContext, useContext, useId, useLayoutEffect, useRef, useState, useSyncExternalStore, type CSSProperties, type KeyboardEvent, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { useT } from '../i18n';
import './explanations.css';

/** How much explanation the pages show: `full` (every explanation as it is) or `short` (each
 * explanation folded behind a "?"). One app-wide, interface-only preference kept on this PC, as
 * Simple/Expert is (`dmb.uiMode`). Until the user chooses, it follows the mode: Full in Simple,
 * Short in Expert; once chosen, the choice sticks in both modes. */
export type ExplanationsLevel = 'full' | 'short';
export const EXPLANATIONS_KEY = 'dmb.explanations';

const listeners = new Set<() => void>();
function stored(): ExplanationsLevel | null {
  try { const value = localStorage.getItem(EXPLANATIONS_KEY); return value === 'full' || value === 'short' ? value : null; } catch { return null; }
}
function subscribe(listener: () => void) { listeners.add(listener); return () => { listeners.delete(listener); }; }
/** Saves the user's choice; every box and every `<Explain>` on screen follows at once. */
export function setExplanations(level: ExplanationsLevel) {
  try { localStorage.setItem(EXPLANATIONS_KEY, level); } catch { /* storage unavailable: kept for this session only */ session = level; }
  listeners.forEach(listener => listener());
}
let session: ExplanationsLevel | null = null;

/** The interface mode for the parts below it (App passes the real mode once). Without it a part
 * counts as Simple, so `<Explain>` shows its content as it is. */
const ModeContext = createContext<{expert: boolean}>({expert: false});
export function StudioModeProvider({expert, children}: {expert: boolean; children: ReactNode}) {
  return <ModeContext.Provider value={{expert}}>{children}</ModeContext.Provider>;
}

/** The current level and a setter: the stored choice, else Full in Simple and Short in Expert. */
export function useExplanations(): [ExplanationsLevel, (level: ExplanationsLevel) => void] {
  const {expert} = useContext(ModeContext);
  const chosen = useSyncExternalStore(subscribe, () => stored() ?? session, () => null);
  return [chosen ?? (expert ? 'short' : 'full'), setExplanations];
}

/** The Explanations box for the page head: "Explanations" with Full and Short (a radio group).
 * Place it only on a page whose explanations are wrapped in `<Explain>`: elsewhere it does nothing. */
export function Explanations({className = ''}: {className?: string}) {
  const t = useT();
  const [level, set] = useExplanations();
  const label = useId();
  return <div className={`studio-explanations ${className}`}>
    <span className="studio-explanations-label" id={label}>{t('Explanations')}</span>
    <div className="studio-explanations-choice" role="radiogroup" aria-labelledby={label}>
      {(['full', 'short'] as const).map(value => <button key={value} type="button" role="radio" aria-checked={level === value}
        title={value === 'full' ? t('Show every explanation') : t('Fold explanations behind a “?”')} onClick={() => set(value)}>{value === 'full' ? t('Full') : t('Short')}</button>)}
    </div>
  </div>;
}

/** An explanation: what a choice or a section does, in more words. In Full it renders its children
 * exactly as they are (no element is added). In Short it renders a small "?" button (named
 * `label`, "Explanation" when unset) that shows the same content on hover, on focus and on a
 * click; Escape closes it and leaves the focus on the "?". The box is drawn over the page (in
 * a layer of the page body), so a parent that clips or scrolls never cuts it.
 *
 * NEVER wrap an error, a warning or a note in `<Explain>`: they always show. Do not place it inside
 * a `<label>` (the "?" would join the control's name); for an option card's help, use
 * `StudioOptionCards`' `explain`. */
export function Explain({children, label, className = ''}: {children: ReactNode; label?: string; className?: string}) {
  const [level] = useExplanations();
  if (level === 'full') return <>{children}</>;
  return <ExplainButton label={label} className={className}>{children}</ExplainButton>;
}

/** The "?" box open now, if any (see ExplainButton). */
let openBox: {id: string; close: () => void} | null = null;

function ExplainButton({children, label, className}: {children: ReactNode; label?: string; className: string}) {
  const t = useT();
  const [pinned, setPinned] = useState(false);
  const [hover, setHover] = useState(false);
  const [focus, setFocus] = useState(false);
  // Closed by a click or Escape while the pointer or the focus still holds it open; a new hover or focus clears it.
  const [shut, setShut] = useState(false);
  const [place, setPlace] = useState<CSSProperties>({});
  const button = useRef<HTMLButtonElement>(null);
  const pop = useRef<HTMLSpanElement>(null);
  const pressed = useRef(false);
  const id = useId();
  const open = !shut && (pinned || hover || focus);
  // One box at a time: whenever this one opens (by pointing, a click or focus), the one open before closes.
  useLayoutEffect(() => {
    if (!open) return;
    if (openBox && openBox.id !== id) openBox.close();
    openBox = {id, close: () => { setPinned(false); setHover(false); setFocus(false); setShut(true); }};
    return () => { if (openBox?.id === id) openBox = null; };
  }, [open, id]);
  // The box is fixed to the window, under the "?", kept inside the window; it follows a scroll or a resize.
  useLayoutEffect(() => {
    if (!open) return;
    function measure() {
      const at = button.current?.getBoundingClientRect(), box = pop.current?.getBoundingClientRect();
      if (!at) return;
      const width = box?.width ?? 0, height = box?.height ?? 0;
      // Inside the page's own content area: clear of its scroll bar, 8 px from either side.
      const area = button.current?.closest('main');
      const room = area ? area.getBoundingClientRect() : null;
      const page = document.documentElement.clientWidth || window.innerWidth;
      const from = Math.max(0, room?.left ?? 0) + 8, to = Math.min(page, room && area && area.clientWidth > 0 ? room.left + area.clientLeft + area.clientWidth : page) - 8;
      const left = Math.max(from, Math.min(at.left - 8, to - width));
      const below = at.bottom + 6;
      const top = below + height > window.innerHeight - 8 && at.top - 6 - height > 8 ? at.top - 6 - height : below;
      setPlace(current => current.left === left && current.top === top ? current : {left, top});
    }
    measure();
    window.addEventListener('scroll', measure, true); window.addEventListener('resize', measure);
    return () => { window.removeEventListener('scroll', measure, true); window.removeEventListener('resize', measure); };
  }, [open]);
  function keys(event: KeyboardEvent<HTMLElement>) {
    if (event.key !== 'Escape' || !open) return;
    // Handled here: a menu panel around it closes only on an Escape nobody handled.
    event.preventDefault(); event.stopPropagation();
    button.current?.focus(); setPinned(false); setShut(true);
  }
  return <span className={`studio-explain ${className}`} onMouseEnter={() => { setHover(true); setShut(false); }} onMouseLeave={() => { setHover(false); setShut(false); }} onKeyDown={keys}>
    <button ref={button} type="button" className="studio-explain-button" aria-label={label ?? t('Explanation')} aria-expanded={open} aria-controls={open ? id : undefined}
      onClick={() => {
        pressed.current = false;
        // Open only because the pointer is on it: the click pins it (it stays when the pointer leaves).
        if (open && hover && !pinned) setPinned(true);
        else if (open) { setPinned(false); setShut(true); } else { setPinned(true); setShut(false); }
      }}
      onMouseDown={() => { pressed.current = true; }}
      // Focus opens it from the keyboard only: a mouse press focuses the button too, and the box then follows the pointer and the click.
      onFocus={() => { if (!pressed.current) { setFocus(true); setShut(false); } pressed.current = false; }} onBlur={() => { setFocus(false); setPinned(false); setShut(false); }}>?</button>
    {open && createPortal(<span ref={pop} className="studio-explain-pop" id={id} role="note" style={place} onKeyDown={keys}>{children}</span>, document.body)}
  </span>;
}
