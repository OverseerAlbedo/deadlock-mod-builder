import { useEffect, useRef, useState, useSyncExternalStore } from 'react';
import { api } from '../api';
import type { ErrorHelp, ErrorTranslations, Project } from '../models';
import { shownBackendMessage, shownHelp } from '../components/Notifications';
import type { Vec3 } from '../preparation/models';
import { modelEnabled, type PreparedRefusal } from './readiness';

/** The error a build would stop with, as the backend sends it (Rust `AppError`). */
export interface HandoffError { kind: string; message: string; details: string; help?: ErrorHelp | null; translations?: ErrorTranslations }
/** What Build's check of the saved model says about a project now (Rust `preparation::HandoffCheck`).
 * `nothing`: no model replacement, no model file for it yet, or a build stops before this check.
 * `own_model_file_changed`: the full path of the user's own model file, where its content is proven to be another than the one
 * prepared (also after saving it again without an edit). Absent does not say that the model is up to date.
 * `own_images_changed`: the same of the user's images outside that file which the project's materials use from the preparation:
 * full paths, sorted, of the first ones, and how many there are. Only a new check of the user's model file takes them in.
 * `unread`: nothing that was read refuses the model, but these files were left unread because they are only online (full paths,
 * sorted, of the first ones, and how many there are). It proves nothing about them: neither a change nor that there is none.
 * `asked_turn`: the orientation (degrees X, Y, Z) that the preparation's check was asked for, where the project holds none of its
 * own. Absent for no turn, where the records do not tell, and where the project names another model file. */
export interface UnreadCheck { state: 'unread'; asked_turn?: Vec3; files: string[]; count: number; own_model_file_changed?: string; own_images_changed?: { files: string[]; count: number } }
export type HandoffCheck = { state: 'nothing' } | { state: 'passes'; asked_turn?: Vec3; own_model_file_changed?: string; own_images_changed?: { files: string[]; count: number } } | UnreadCheck | { state: 'refused'; error: HandoffError; asked_turn?: Vec3 };

/** What the checklist's Replacement model row needs of a refusal. */
export interface HandoffRefusal {
  /** The refusal in English, as Build says it; `shownBackendMessage(message, translations)` where it is drawn. */
  message: string;
  help: ErrorHelp | null;
  translations?: ErrorTranslations;
  /** The page the app's help sends the user to for this refusal; null when the help names none. */
  page: string | null;
}
/** The refusal in an answer. Null when the check passes, has nothing to say, or has not answered (yet). */
export function handoffRefusal(check: HandoffCheck | null | undefined): HandoffRefusal | null {
  if (check?.state !== 'refused' || !check.error?.message) return null;
  const { message, help = null, translations } = check.error;
  return { message, help, ...translations && { translations }, page: help?.action?.page ?? null };
}

/** A refusal as the checklist draws it, in the interface language. Null when there is none. The help's button
 * is left out when it would only open Build & install, where the checklist is. */
export function shownRefusal(refusal: HandoffRefusal | null): PreparedRefusal | null {
  if (!refusal) return null;
  const label = shownHelp(refusal.help, refusal.translations)?.action?.label ?? refusal.help?.action?.label;
  return { text: shownBackendMessage(refusal.message, refusal.translations), action: refusal.page && label && refusal.page !== 'build' ? { label, page: refusal.page } : null };
}

/** How long the project must stay unchanged before the check is asked again (ms). */
export const HANDOFF_DELAY_MS = 300;
/** How long an answer is waited for before the call counts as failed (ms). */
export const HANDOFF_WAIT_MS = 15_000;
/** The check's last answer about the saved model, and whether it is about the project as it is now. */
export interface HandoffAnswer {
  check: HandoffCheck | null;
  /** The project as it is now is not checked yet: `check` is from before its last change, or there is none. A build waits. */
  waiting: boolean;
  /** Waiting, and nothing is known of this saved model yet. */
  unknown: boolean;
}
/** The saved model an answer is about. Which choices matter to it only the backend knows. */
const subjectOf = (project: Project) => JSON.stringify([project.id, project.dmx, project.preparation_report, modelEnabled(project)]);

/** The saved model that the check refused the last time it was asked (`subjectOf`); empty where it did not. */
let refusedModel = '';
const refusedListeners = new Set<() => void>();
function noteRefused(subject: string) { if (subject === refusedModel) return; refusedModel = subject; refusedListeners.forEach(listener => listener()); }
/** The model was prepared again: what was said of the one before it is over, also where it has the same name. */
export const forgetRefused = () => noteRefused('');
/** Whether the check refused this saved model the last time one of the pages asked it. Asks nothing itself. */
export function useKnownRefused(project: Project | null | undefined): boolean {
  const known = useSyncExternalStore(listener => { refusedListeners.add(listener); return () => { refusedListeners.delete(listener); }; }, () => refusedModel);
  return Boolean(known && project && known === subjectOf(project));
}

/** Whether an answer is asked for again when the user comes back to the app. */
const renewed = (check: HandoffCheck | null) => check?.state === 'refused' || check?.state === 'passes' || check?.state === 'unread';

/** Build's check of the saved model, asked when the caller opens and again whenever the project changes.
 * While a changed project is checked, the last answer stays as long as it is about the same saved model, so
 * the row does not flicker at every edit; for another saved model it is null at once. An answer for an
 * earlier project is dropped. A call that fails, or gives no answer in `HANDOFF_WAIT_MS`, is null: never a
 * refusal, and no longer waited for (the build checks the model itself). A refusal, a pass and an answer with unread files are asked again when the user comes back to the app: a file put back or edited outside it changes the answer without an edit here. So is one that was still being made when the user came back.
 * `paused`: an operation runs; coming back is then answered with one ask when it has ended. */
export function useHandoffAnswer(project: Project | null | undefined, paused = false): HandoffAnswer {
  const [answer, setAnswer] = useState<{ project: Project; subject: string; check: HandoffCheck | null } | null>(null);
  const [returned, setReturned] = useState(0);
  const asked = useRef('');
  const held = useRef(paused), missed = useRef(false), running = useRef(false), early = useRef(false);
  held.current = paused;
  const subject = project ? subjectOf(project) : '';
  useEffect(() => {
    missed.current = false;
    running.current = early.current = false;
    if (!project) { asked.current = ''; return; }
    let live = true, limit = 0;
    const settle = (check: HandoffCheck | null) => {
      window.clearTimeout(limit);
      if (!live) return;
      setAnswer({ project, subject, check }); noteRefused(handoffRefusal(check) ? subject : '');
      if (early.current && renewed(check)) setReturned(count => count + 1);
      running.current = early.current = false;
    };
    const timer = window.setTimeout(() => {
      asked.current = subject; running.current = true;
      Promise.resolve().then(() => api.preparationHandoffCheck(project)).then(
        check => settle(check ?? null), () => settle(null));
      limit = window.setTimeout(() => settle(null), HANDOFF_WAIT_MS);
    }, asked.current === subject ? HANDOFF_DELAY_MS : 0);
    return () => { live = false; window.clearTimeout(timer); window.clearTimeout(limit); };
  }, [project, returned]); // eslint-disable-line react-hooks/exhaustive-deps
  const check = project && answer?.subject === subject ? answer.check : null;
  // Written while drawing and heard from the start: a return right after an answer is drawn is not missed.
  const changesOutside = useRef(false); changesOutside.current = renewed(check);
  useEffect(() => {
    const again = () => {
      if (running.current) early.current = true;
      else if (!changesOutside.current) return;
      else if (held.current) missed.current = true;
      else setReturned(count => count + 1);
    };
    window.addEventListener('focus', again);
    return () => window.removeEventListener('focus', again);
  }, []);
  useEffect(() => { if (!paused && missed.current) { missed.current = false; setReturned(count => count + 1); } }, [paused]);
  // Without a model to replace, or a file for it, there is nothing to check.
  const waiting = Boolean(project && project.dmx && modelEnabled(project) && answer?.project !== project);
  return { check, waiting, unknown: waiting && answer?.subject !== subject };
}
/** The check's last answer about the saved model (`useHandoffAnswer`, `paused` as there). */
export function useHandoffCheck(project: Project | null | undefined, paused = false): HandoffCheck | null { return useHandoffAnswer(project, paused).check; }
/** Asks that check once for `answered`. An answer with unread files, and none, is asked again when the user comes back to the app (they may have
 * been downloaded since), until another one comes. Returns what ends the asking. */
export function askHandoff(project: Project, answered: (check: HandoffCheck | null) => void): () => void {
  let live = true, last = 0;
  const end = () => { live = false; window.removeEventListener('focus', ask); };
  function ask() {
    const turn = ++last;
    void Promise.resolve().then(() => api.preparationHandoffCheck(project)).catch(() => null).then(check => {
      if (!live || turn !== last) return;
      if (check && check.state !== 'unread') end();
      answered(check ?? null);
    });
  }
  window.addEventListener('focus', ask); ask();
  return end;
}
/** The unread answer read the file `path` all the same. */
export const wasRead = (check: UnreadCheck, path: string, same: (a: string, b: string) => boolean) => check.count <= check.files.length && !check.files.some(file => same(file, path));
