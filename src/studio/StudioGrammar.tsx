import type { ButtonHTMLAttributes, ReactNode } from 'react';
import type { StudioTone } from './Studio';
import './studio.css';

/* The reading grammar of the studio pages: each kind of thing has one look, so a panel reads at a
   glance. A CHOICE is a choice card (StudioOptionCards); the rest are here. */

/** An ACTION: a boxed button (it always has a visible box). The page's main action is the bar's
 * `primary` button instead. */
export function StudioAction({className = '', type = 'button', ...props}: ButtonHTMLAttributes<HTMLButtonElement>) {
  return <button type={type} className={`studio-action-box ${className}`} {...props}/>;
}

/** A VALUE: a flat chip that shows a current value and cannot be clicked. */
export function StudioValue({tone, title, size = 'normal', children}: {tone?: StudioTone; title?: string; /** small: for a card head or a tight line. */size?: 'normal' | 'small'; children: ReactNode}) {
  return <span className={`studio-value${tone && tone !== 'quiet' ? ` ${tone}` : ''}${size === 'small' ? ' small' : ''}`} title={title}>{children}</span>;
}

/** An EXPLANATION line: quieter and smaller than the text around it. Wrap it in `<Explain>` so
 * Explanations Short can fold it. */
export function StudioExplanation({children}: {children: ReactNode}) {
  return <p className="studio-explanation">{children}</p>;
}

/** A NOTE: an info mark and its text; it always shows (never in `<Explain>`). `live`: the note
 * changes while the page is open and is announced (role status). */
export function StudioNote({live, children}: {live?: boolean; children: ReactNode}) {
  return <p className="studio-note-line" role={live ? 'status' : undefined}><i className="studio-note-mark" aria-hidden="true">i</i><span>{children}</span></p>;
}

/** A WARNING: keeps its colour, with a bar at its left; never folded, never in `<Explain>`.
 * `alert`: it appeared because of what the user just did (role alert). */
export function StudioWarning({alert, children}: {alert?: boolean; children: ReactNode}) {
  return <p className="studio-warning" role={alert ? 'alert' : undefined}><span className="studio-warning-mark" aria-hidden="true">!</span><span>{children}</span></p>;
}

/** A STEP header in a panel: its number (only where the steps are an order), its title (a heading
 * of `level`, 4 by default) and the step's current value at the right edge (a `StudioValue`). */
export function StudioStep({number, title, value, valueTone, level = 4, id}: {number?: number; title: ReactNode; value?: ReactNode; valueTone?: StudioTone; level?: 3 | 4 | 5; id?: string}) {
  const Heading = `h${level}` as 'h3' | 'h4' | 'h5';
  return <div className="studio-step">
    {number !== undefined && <span className="studio-step-number" aria-hidden="true">{number}</span>}
    <Heading className="studio-step-title" id={id}>{title}</Heading>
    {value !== undefined && value !== null && <span className="studio-step-value"><StudioValue tone={valueTone}>{value}</StudioValue></span>}
  </div>;
}
