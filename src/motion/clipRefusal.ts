import { shownReason } from '../components/Notifications';
import type { Project } from '../models';
import { clipRefused } from './madeChecks';
import type { ClipItem, ClipState } from './motionCatalog';
import { showMotionReason } from './reasonTexts';

/** Why a build refuses the clip of a row that says Needs attention, in the interface language; undefined for every other row. */
export function clipReason(project: Project, item: ClipItem, state: ClipState): string | undefined {
  if (state !== 'refused') return undefined;
  const reason = clipRefused(project, item.row), shown = showMotionReason(reason);
  return shown === reason ? shownReason(reason) : shown;
}
