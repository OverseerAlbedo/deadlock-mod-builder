import { useEffect, useId, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import type { StudioTone } from './Studio';
import { Explain, useExplanations } from './Explanations';
import './studioChoices.css';

/** One chip of a chip strip: its name, its current choice and a tone for that choice. */
export interface StudioChip<T extends string> { id: T; label: string; detail?: string; tone?: StudioTone }
export const chipId = (base: string, id: string) => `${base}-chip-${id}`;
/** The one panel all chips control (only the open group is rendered in it). */
export const chipPanelId = (base: string) => `${base}-chip-panel`;

/** A chip strip that opens one group at a time (a tab list: arrow keys, Home and End move between
 * the chips). Each chip shows its group's current choice. */
export function StudioChips<T extends string>({label, base, chips, active, onSelect}: {label: string; base: string; chips: StudioChip<T>[]; active: T; onSelect: (id: T) => void}) {
  const refs = useRef(new Map<string, HTMLButtonElement>());
  function keys(event: KeyboardEvent<HTMLDivElement>) {
    const at = chips.findIndex(chip => chip.id === active);
    const next = ({ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: chips.length - 1} as Record<string, number>)[event.key];
    if (next === undefined) return;
    event.preventDefault(); event.stopPropagation();
    const chip = chips[(next + chips.length) % chips.length];
    onSelect(chip.id); refs.current.get(chip.id)?.focus();
  }
  return <div className="studio-chips" role="tablist" aria-label={label} onKeyDown={keys}>
    {chips.map(chip => <button key={chip.id} type="button" role="tab" id={chipId(base, chip.id)} aria-controls={chipPanelId(base)} aria-selected={chip.id === active} tabIndex={chip.id === active ? 0 : -1}
      ref={element => { if (element) refs.current.set(chip.id, element); else refs.current.delete(chip.id); }} className={`studio-chip ${chip.tone ?? ''}`} onClick={() => onSelect(chip.id)}>
      {chip.tone === 'attention' && <span className="studio-chip-mark" aria-hidden="true"/>}<span>{chip.label}</span>{chip.detail && <>{' '}<small>{chip.detail}</small></>}
    </button>)}
  </div>;
}

/** The open group of a chip strip. Only the open group is rendered. */
export function StudioChipPanel({base, id, children, className = ''}: {base: string; id: string; children: ReactNode; className?: string}) {
  return <div role="tabpanel" id={chipPanelId(base)} aria-labelledby={chipId(base, id)} className={`studio-chip-panel ${className}`}>{children}</div>;
}

/** One option card: a title, an optional badge (`default`, `recommended…`, a caution) and a line
 * of help. `disabled` with `reason`: this one card cannot be chosen (the reason is shown on it); the
 * others stay as they are. */
export interface StudioOption<T extends string> { value: T; title: string; badge?: string; badgeTone?: 'ok' | 'quiet' | 'attention' | 'accent'; help?: ReactNode; disabled?: boolean; reason?: ReactNode;
  /** Controls of the card's own (for example a choice inside it), drawn inside the card below its text, outside the card's label. */ extra?: ReactNode }

/** Option cards instead of a drop-down: a radio group with the drop-down's name (`label`). With
 * no value chosen, no card is checked. `fold` (optional): the cards of these values sit in a closed
 * fold at the end of the group, still in the same radio group; the fold is open while the value is one
 * of them. `layout="row"`: the cards side by side, three across (fewer in a narrow panel).
 * `explain`: each card's `help` is an explanation: Explanations Short folds it behind a "?" beside
 * the card's title (a `reason` always shows). */
export function StudioOptionCards<T extends string>({label, name, options, value, onChange, disabled, fold, layout = 'list', size = 'normal', explain = false}: {/** small: smaller cards; with layout="row" they stay three across in a narrow panel. */size?: 'normal' | 'small'; label: string; name: string; options: StudioOption<T>[]; value: T | ''; onChange: (value: T) => void; disabled?: boolean; fold?: {label: ReactNode; values: readonly T[]}; layout?: 'list' | 'row'; explain?: boolean}) {
  const [level] = useExplanations();
  const short = explain && level === 'short';
  const inFold = Boolean(fold && value && fold.values.includes(value));
  const [open, setOpen] = useState(inFold);
  const foldRef = useRef<HTMLDetailsElement>(null);
  // A value inside the fold (saved, or brought back by Undo) opens it, also after it was closed by hand.
  useEffect(() => { if (!inFold) return; setOpen(true); if (foldRef.current) foldRef.current.open = true; }, [inFold, value]);
  const folded = fold ? options.filter(option => fold.values.includes(option.value)) : [];
  const shown = folded.length ? options.filter(option => !folded.includes(option)) : options;
  const list = `studio-options${layout === 'row' ? ' row' : ''}${size === 'small' ? ' small' : ''}`;
  // Every group has a name of its own: two groups given the same name (the same panel twice on a page, a hidden copy)
  // would uncheck each other in the browser, unseen by React.
  const group = `${name}-${useId()}`;
  const groupRef = useRef<HTMLDivElement>(null);
  // After every render the drawn radios follow the value: a click the page turns back, or a value set again, leaves
  // the browser's own state otherwise, and the mark would differ from the highlighted card. Only this group's radios:
  // a card's own controls (`extra`) may hold radios of another group.
  useLayoutEffect(() => { groupRef.current?.querySelectorAll<HTMLInputElement>('input[type=radio]').forEach(input => { if (input.name !== group) return; const on = input.value === value; if (input.checked !== on) input.checked = on; }); });
  return <div ref={groupRef} className={list} role="radiogroup" aria-label={label}>
    {shown.map(card)}
    {folded.length > 0 && <details ref={foldRef} className="studio-options-fold" open={open} onToggle={event => setOpen(event.currentTarget.open)}>
      <summary><span>{fold!.label}</span><small>{folded.length}</small></summary>
      <div className={list}>{folded.map(card)}</div>
    </details>}
  </div>;
  function card(option: StudioOption<T>) {
    const state = `${option.value === value ? 'selected' : ''} ${disabled || option.disabled ? 'disabled' : ''}`;
    const body = <>
      <input type="radio" name={group} value={option.value} checked={option.value === value} disabled={disabled || option.disabled} onChange={() => onChange(option.value)}/>
      <span className="studio-option-text">
        <span className="studio-option-title"><strong>{option.title}</strong>{option.badge && <small className={`studio-option-badge ${option.badgeTone ?? 'accent'}`}>{option.badge}</small>}</span>
        {option.help && !short && <span className="studio-option-help">{option.help}</span>}
        {option.disabled && option.reason && <span className="studio-option-reason">{option.reason}</span>}
      </span>
    </>;
    // Controls cannot sit inside the card's label: the card is then a box holding the label and them.
    // Short: the help sits beside the label, never inside it (where it would join the radio's name).
    const why = short && option.help ? <span className="studio-option-explain"><Explain label={option.title}>{option.help}</Explain></span> : null;
    return option.extra || why ? <div key={option.value} className={`studio-option studio-option-boxed${why ? ' studio-option-explained' : ''} ${state}`}>
      <label className="studio-option-main">{body}</label>{why}
      {option.extra && <div className="studio-option-extra">{option.extra}</div>}
    </div> : <label key={option.value} className={`studio-option ${state}`}>{body}</label>;
  }
}
