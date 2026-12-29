// i18n-area: shell
import { createContext, useContext } from 'react';
import { errorHelp } from '../api';
import { askRow } from '../askedRow';
import { useT } from '../i18n';

/** What opens Settings at Folders and tools, for the pages under it. */
const Door = createContext<(() => void) | undefined>(undefined);
export const SettingsDoor = Door.Provider;

/** Does the help of `error` (as the backend sent it) lead to Settings? */
export const helpedInSettings = (error: unknown) => errorHelp(error)?.action?.page === 'settings';

/** "Open Settings" at the line of a failure, only where that is what helps: its help leads there, or the page knows it
 * (`known`). The field the message names is asked for. `open`: the page's own way there, else the door around it. */
export function OpenSettings({ error, known = false, open, className }: { error: unknown; known?: boolean; open?: () => void; className?: string }) {
  const t = useT(), door = useContext(Door), go = open ?? door;
  if (!go || !(known || helpedInSettings(error))) return null;
  const message = error && typeof error === 'object' && 'message' in error ? String(error.message) : String(error ?? '');
  return <button type="button" className={className} onClick={() => { go(); askRow(message); }}>{t('Open Settings')}</button>;
}
