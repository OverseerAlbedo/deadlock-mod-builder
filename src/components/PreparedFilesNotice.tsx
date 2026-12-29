// i18n-area: shell
import { useHandoffAnswer, handoffRefusal } from '../build/handoffState';
import { useT } from '../i18n';
import type { Project } from '../models';
import { usePreparedRefusal } from '../preparation/choicesChanged';

/** The start of what the saved-model check says of a changed or missing file of an attached prop or of the added garment. */
const OF_A_FILE = 'A file the model was prepared from';
/** Over Appearance & weapons: a file that went into the prepared model changed or is gone, so Prepare model is not done any more.
 * Changed choices are not said here: the page's own cards do. */
export function PreparedFilesNotice({project, busy, open}: {project: Project; busy: boolean; /** Opens Prepare model. */open: () => void}) {
  const t = useT(), answer = useHandoffAnswer(project, busy);
  // While a changed project is asked about, the last answer stays (`useHandoffAnswer`).
  const about = handoffRefusal(answer.check)?.message.includes(OF_A_FILE), refusal = usePreparedRefusal(about ? project : null, project.preparation_source, {...answer, waiting: false});
  if (!refusal) return null;
  return <div className="capability-notice" role="status"><strong>{t(refusal.title)}</strong><p>{refusal.text(t)}</p><button disabled={busy} onClick={open}>{t('Open Prepare model')}</button></div>;
}
