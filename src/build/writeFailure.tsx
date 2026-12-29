// i18n-area: build
// What a write of one of the app's own files (the items file, the map textures file, the hero tags file) says when it did not write:
// the backend answers such a write with a line, and a pack with an error.
import { errorTranslations } from '../api';
import { shownBackendMessage, shownHelp, shownReason } from '../components/Notifications';
import { EFFECTS_UNREAD } from '../extras/effectTypes';
import { m, t, useT } from '../i18n';
import type { ErrorHelp } from '../models';
import { sentences } from './words';
import { shownWrite } from './writeLines';

/** The file a sentence speaks of. */
export type OwnWrite = 'items' | 'maps' | 'tags';
/** A line that says the file was not written is no result (backend `NOT_APPLIED`). */
export const isRefusal = (line: string | null | undefined) => /^(Item changes|Map texture changes|Hero tags) are not applied/.test(line ?? '');
/** The reason is that game files could not be read. */
export const isUnread = (text: string | null | undefined) => Boolean(text?.includes(EFFECTS_UNREAD) || text && TAGS_UNREAD.test(text));
/** The hero tags file names the game file it needs (backend `shared_package::plan`). */
const TAGS_UNREAD = /^Hero tags are not applied: The game's (hero definitions|English hero text) could not be read/;

const unread = () => t('Some of the game’s files could not be read, for example because the game is being updated.');
const kept = (file: OwnWrite) => file === 'items' ? t('The app’s items file was left as it is.') : file === 'maps' ? t('The app’s map textures file was left as it is.') : t('The app’s hero tags file was left as it is.');
const notApplied = (file: OwnWrite) => file === 'items' ? t('The item changes are not applied yet.') : file === 'maps' ? t('The map texture changes are not applied yet.') : t('The hero tags are not applied yet.');
/** Why the file could not be checked (`doubt` of the check): the app's own words where it knows the reason. */
export const doubtText = (file: OwnWrite, doubt: string | null) => isUnread(doubt) ? sentences(unread(), kept(file)) : doubt ?? '';
/** A refusal's line as it is shown; a reason the app has no words for stands as it came. */
export const refusalText = (file: OwnWrite, line: string) => isUnread(line) ? sentences(notApplied(file), unread(), kept(file))
  : sentences(notApplied(file), shownBackendMessage(line.replace(/^[^:]* are not applied:? ?/, ''), undefined));
/** What to do about it: the line carries no help of its own. */
const unreadHelp = (): ErrorHelp => ({
  cause: t('One of the game’s files is missing, or another program has it open. Both happen while Steam updates the game.'),
  steps: [t('Wait until Steam has finished updating the game.'), t('Then apply the changes again.'), t('If it still happens, let Steam verify the game files.')],
});

/** The cause and the steps under a failure. */
export function HelpSteps({ help }: { help: ErrorHelp | null }) {
  const t = useT();
  return help && <div className="error-help"><p className="error-cause">{help.cause}</p>
    {help.steps.length > 0 && <><p className="error-help-title">{t('What to do')}</p><ol>{help.steps.map((step, index) => <li key={index}>{step}</li>)}</ol></>}</div>;
}
/** Under a write: its result (not while the file is out of line again, `stale`), the refusal in its line, or its error. */
export function WriteLine({ file, line, stale, error }: { file: OwnWrite; line: string | null; stale: boolean; error: unknown }) {
  useT();
  const refused = isRefusal(line);
  return <>
    {line && !refused && !stale && <p role="status" className="ok-text tags-line">{shownWrite(line)}</p>}
    {line && refused && <div className="installed-refused"><p role="alert" className="error-text tags-line">{refusalText(file, line)}</p>{isUnread(line) && <HelpSteps help={unreadHelp()}/>}</div>}
    {error != null && <div className="installed-refused"><p role="alert" className="error-text tags-line">{shownReason(error)}</p>
      <HelpSteps help={shownHelp((error as { help?: ErrorHelp | null }).help ?? null, errorTranslations(error))}/></div>}
  </>;
}

const applyLater = (file: OwnWrite) => file === 'items' ? t('Apply them again on Extras → Items.') : file === 'maps' ? t('Apply them again on Extras → Map textures.')
  : t('When the reason is gone, rebuild the tags file under Installed mods on Build & install, or install the mod again.');
/** The refused writes after a build or an install, in its notification: which, why, where to apply it, and what to do once. */
export function RefusedWrites({ refused }: { refused: { file: OwnWrite; line: string }[] }) {
  useT();
  return <>{refused.map(({ file, line }) => <p key={file}>{sentences(refusalText(file, line), applyLater(file))}</p>)}
    {refused.some(({ line }) => isUnread(line)) && <HelpSteps help={unreadHelp()}/>}</>;
}
/** What a build's or an install's lines about the app's own files make of its notification: a refused one is a warning. */
export function writeNotice(answer: { tags?: string | null; items?: string | null; maps?: string | null }) {
  const all = (['tags', 'items', 'maps'] as const).flatMap(file => answer[file] ? [{ file, line: answer[file] }] : []);
  const refused = all.filter(({ line }) => isRefusal(line));
  // The first refused file that Extras applies: its button opens that tab.
  const place = refused.find(({ file }) => file !== 'tags')?.file;
  return {
    kind: refused.length ? 'warning' as const : 'success' as const,
    lines: all.filter(({ line }) => !isRefusal(line)).map(({ line }) => line),
    ...(refused.length ? { more: <RefusedWrites refused={refused}/> } : {}),
    ...(place ? { also: { label: m('Open Extras'), page: `extras:${place}` } } : {}),
  };
}
