// i18n-area: motion
import { sentences } from '../build/words';
import { t, tp } from '../i18n';
import type { Project } from '../models';
import { shownClipName } from './clipNameTexts';
import { clipReason } from './clipRefusal';
import { asSentence } from './fitTexts';
import { clipState, STOPS, type ClipItem } from './motionCatalog';

/** The foot bar's line about the clips a build stops at: the first kind (`STOPS`) with what to do, and how many more there are. '' without one. */
export function stopLine(project: Project, items: readonly ClipItem[], fits: Parameters<typeof clipState>[2]): string {
  const marked = items.map(item => ({ item, state: clipState(project, item, fits) })).filter(({ state }) => STOPS.includes(state));
  const first = STOPS.find(state => marked.some(row => row.state === state));
  if (!first) return '';
  const rows = marked.filter(row => row.state === first), more = marked.length - rows.length, clip = shownClipName(rows[0].item.entry.name);
  // One clip by its name (in every language), several by their number.
  const line = rows.length === 1
    ? first === 'gone' ? t('“{clip}”: its file is not where it was. Put it back, or choose it again in the clip’s card.', { clip })
      : first === 'refused' ? t('“{clip}”: {reason}', { clip, reason: asSentence(clipReason(project, rows[0].item, first) ?? '') })
        : first === 'not_made' ? t('“{clip}” has to be made again. Click Make it again in the clip’s card.', { clip })
          : t('“{clip}” does not fit the game’s clip. The clip’s card says what differs.', { clip })
    : first === 'gone' ? tp(rows.length, { other: '{count} clips: their files are not where they were. Put them back, or choose them again in the clips’ cards.' })
      : first === 'refused' ? tp(rows.length, { other: '{count} clips cannot be built as they are. Each clip’s card says why.' })
        : first === 'not_made' ? tp(rows.length, { other: '{count} clips have to be made again. Click Make it again in each clip’s card.' })
          : tp(rows.length, { other: '{count} clips do not fit the game’s clips. Each clip’s card says what differs.' });
  return more ? sentences(line, tp(more, { one: '{count} more clip is marked.', other: '{count} more clips are marked.' })) : line;
}
