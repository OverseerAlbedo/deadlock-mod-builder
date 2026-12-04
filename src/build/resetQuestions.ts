// i18n-area: build
// Installed mods → Reset all to default… of the app's items file, map textures file and hero tags file: the two questions.
// Only a plain yes to both goes on; a no, a closed dialog, any other answer and a dialog that cannot be
// shown cancel (the dialog plugin answers a failed or closed box as "not yes"). Against a press that
// carries over (the box's default button is Yes, so a second press or Enter meets the next box's Yes): the
// second question has its own title and opens no sooner than RESET_GAP_MS after the first was answered.
// Each question asked and answered is a line in the session log. One reset asks at a time.
import { ask } from '@tauri-apps/plugin-dialog';
import { api } from '../api';
import { t } from '../i18n';

export type ResetFile = 'items' | 'map' | 'tags';
type Event = 'asked' | 'yes' | 'no' | 'not_shown';
/** The least time between the first answer and the second question. */
export const RESET_GAP_MS = 700;
let gap = RESET_GAP_MS;
/** Tests: another wait (null: the real one). */
export function setResetGap(ms: number | null) { gap = ms ?? RESET_GAP_MS; }
let asking = false;

const log = (file: ResetFile, question: 'first' | 'second', event: Event) =>
  Promise.resolve().then(() => api.logResetQuestion(file, question, event)).catch(() => undefined);
async function question(file: ResetFile, which: 'first' | 'second', words: string, title: string): Promise<boolean> {
  await log(file, which, 'asked');
  const answer: Event = await ask(words, { title, kind: 'warning' }).then(value => value === true ? 'yes' : 'no', () => 'not_shown');
  await log(file, which, answer);
  return answer === 'yes';
}

/** The first question, then (its words from `second`, counted just now) the second; true only on two yeses. */
export async function askResetTwice(file: ResetFile, first: string, second: () => Promise<string | null>): Promise<boolean> {
  if (asking) return false;
  asking = true;
  try {
    if (!await question(file, 'first', first, t('Reset all to default'))) return false;
    const answered = Date.now();
    const words = await second().catch(() => null);
    if (!words) return false;
    const rest = gap - (Date.now() - answered);
    if (rest > 0) await new Promise(resolve => setTimeout(resolve, rest));
    return await question(file, 'second', words, t('Reset all to default: are you sure?'));
  } finally {
    asking = false;
  }
}
