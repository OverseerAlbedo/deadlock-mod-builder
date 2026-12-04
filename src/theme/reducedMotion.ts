/** Windows "Animation effects" off reaches the page as `prefers-reduced-motion: reduce`. The
 * stylesheet's rule stops CSS animation only; a canvas loop must read the query itself. */
import { useEffect, useState } from 'react';

const REDUCE = '(prefers-reduced-motion: reduce)';
export const reducesMotion = () => typeof window !== 'undefined' && typeof window.matchMedia === 'function' && Boolean(window.matchMedia(REDUCE)?.matches);
export function useReducedMotion(): boolean {
  const [reduced, setReduced] = useState(reducesMotion);
  useEffect(() => {
    const query = typeof window.matchMedia === 'function' ? window.matchMedia(REDUCE) : null;
    const changed = () => setReduced(reducesMotion());
    query?.addEventListener?.('change', changed);
    return () => query?.removeEventListener?.('change', changed);
  }, []);
  return reduced;
}
