import { useState } from 'react';

/** What a field shows while it is changed, before it is written: `shown` of the saved value until the
 * user changes it, and again whenever the saved value changes (its own write, an undo, a write from
 * elsewhere). The field itself stays the same one, so it keeps the keyboard after a write. */
export function useSavedDraft<Draft>(value: number, shown: (value: number) => Draft): [Draft, (draft: Draft) => void] {
  const [draft, setDraft] = useState(() => shown(value));
  const [seen, setSeen] = useState(value);
  if (seen !== value) { setSeen(value); setDraft(() => shown(value)); }
  return [draft, next => setDraft(() => next)];
}
