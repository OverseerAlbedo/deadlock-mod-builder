import type { ReactNode } from 'react';
import { Explain, useExplanations } from '../studio/Explanations';

/** Explanations Short is chosen: a step then carries the "?" of its explanation on its own line. */
export function useShortExplanations() { return useExplanations()[0] === 'short'; }

/** A long explanation of the clip card: in Explanations Full its first line shows and the rest opens
 * under it (the whole text stays in the page); in Short it folds behind a "?" like every
 * explanation. Inline content only (it sits in a summary). Never for a note, a warning or a value. */
export function LongExplain({label, className = '', children}: {label: string; className?: string; children: ReactNode}) {
  const [level] = useExplanations();
  if (level === 'short') return <span className={`clip-explain-short ${className}`}><Explain label={label}>{children}</Explain></span>;
  return <details className={`clip-long-explain ${className}`}><summary><span className="clip-long-explain-text">{children}</span></summary></details>;
}
