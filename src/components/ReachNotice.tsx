// The notice before changes that reach beyond the hero: until it is accepted on this PC, the section
// is greyed and cannot be used, with the notice laid over it; one button opens it for good (no pop-up
// on later visits); Settings → "Show these notices again" shows it once more. A project that already
// holds such changes counts as accepted: the section is never greyed, keeps its changes and builds.
// One component for every such section: the caller gives the sentences (marked with `m`).
// i18n-area: common
import type { ReactNode } from 'react';
import { m, useT } from '../i18n';
import { ReachBadge } from './ReachBadge';
import type { BadgeKind } from './reach';
import { acceptNotice, useAcceptedNotices } from './reachNotices';
import './reachNotice.css';

export const ASKED_ONCE = m('Asked once on this PC. Settings can show it again.');
export const ACCEPTED_HERE = m('Accepted on this PC.');

export function ReachNotice({kind, title, sentences, accept, held, files, disabled, contentClassName, items, children}: {
  /** The reach the notice is about (its badge; one accept per kind on this PC). */kind: BadgeKind;
  /** The notice's title and its sentences (English, marked with `m`; translated here). */title: string; sentences: readonly string[];
  /** The accept button's words. */accept: string;
  /** The project already holds such changes: this sentence shows instead of the notice (null: it holds none). */held: string | null;
  /** The game files it writes (Expert only; not translated). */files?: string;
  disabled?: boolean;
  /** The section's own layout class: the children are wrapped in one element with it (greyed or not), so a
   * grid section keeps its columns. */contentClassName?: string;
  /** The section is about item pictures and names: its badge says the app applies them (see ReachBadge). */items?: boolean;
  children: ReactNode;
}) {
  const t = useT();
  const accepted = useAcceptedNotices().includes(kind);
  const body = contentClassName ? <div className={contentClassName}>{children}</div> : children;
  if (accepted) return <>
    <p className="reach-notice-line"><ReachBadge kind={kind} items={items}/><span>{t(ACCEPTED_HERE)}</span></p>
    {body}
  </>;
  if (held) return <>
    <p className="reach-notice-held" role="note">{t(held)}</p>
    {body}
  </>;
  return <div className="reach-gate">
    <div className={`reach-gate-content${contentClassName ? ` ${contentClassName}` : ''}`} inert aria-hidden="true">{children}</div>
    <div className={`reach-notice ${kind === 'all-mods' ? 'reach-all-mods-notice' : ''}`} role="region" aria-label={t(title)}>
      <h4><ReachBadge kind={kind} items={items}/><span>{t(title)}</span></h4>
      <ul>{sentences.map(sentence => <li key={sentence}>{t(sentence)}</li>)}</ul>
      {files && <p className="reach-notice-files">{files}</p>}
      <div className="reach-notice-act">
        <button type="button" className="primary" disabled={disabled} onClick={() => acceptNotice(kind)}>{t(accept)}</button>
        <small>{t(ASKED_ONCE)}</small>
      </div>
    </div>
  </div>;
}
