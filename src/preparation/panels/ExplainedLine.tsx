import type { ReactNode } from 'react';
import { Explain, useExplanations } from '../../studio/Explanations';

/** Something with its explanation after it. Full: `children` and the explanation as they are, one after the other. Short:
 * the "?" ends the line of `children` (`prep-line-mark`: one row; the "?" never stands on a line of its own). */
export function ExplainedLine({children, label, explanation}: {children: ReactNode; /** The name of the "?". */label?: string; explanation: ReactNode}) {
  const short = useExplanations()[0] === 'short';
  return short ? <div className="prep-line-mark">{children}<Explain label={label}>{explanation}</Explain></div> : <>{children}{explanation}</>;
}

/** The "?" after the last word of a text, for the end of a paragraph or a cell: nothing in Full (the text then has its
 * explanation elsewhere). The no-break space keeps the "?" beside the last word when the line wraps. */
export function EndMark({label, children}: {label?: string; children: ReactNode}) {
  const short = useExplanations()[0] === 'short';
  return short ? <span className="prep-end-mark">{'\u00a0'}<Explain label={label}>{children}</Explain></span> : null;
}
