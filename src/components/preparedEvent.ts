// i18n-area: shell
// The notification of a finished preparation (Prepare model's one click, which then opens Appearance & weapons).
import { m } from '../i18n';
import type { Message, NewEvent } from './Notifications';
import { PREPARED_NOTES } from '../preparation/preparedNotes';

/** A first preparation without the report it carries its choices from (Rust `service.rs` `copied_report_note`), of a copy and of a
 * project given another hero: what was not carried over, when that happens, and where to look. The words are Prepared output's own. */
const sentences = (start: string) => { const at = PREPARED_NOTES.findIndex(note => note.startsWith(start)); return PREPARED_NOTES.slice(at, at + 2); };
const NOT_CARRIED = [
  sentences('The material choices and Physics & preview settings of the project this copy was made from'),
  sentences('The material choices and Physics & preview settings you made before choosing another hero'),
];
const CHECK = PREPARED_NOTES.find(note => note.startsWith('Check Appearance & weapons → Materials and Physics & preview.'))!;

/** The lines of that note, when it is among a preparation's notes. */
export function notCarriedLines(notes: readonly string[]): Message[] {
  for (const [lost, reason] of NOT_CARRIED) {
    const [before, after] = lost.split('{file}');
    const note = notes.find(line => line.startsWith(before));
    const end = note?.indexOf(after) ?? -1;
    if (note && end > 0) return [{ text: lost, values: { file: note.slice(before.length, end) } }, { text: reason }, { text: CHECK }];
  }
  return [];
}
/** Model prepared; a warning with that note's lines when the choices were not carried over. */
export function preparedEvent(project: string | undefined, notes: readonly string[] = []): NewEvent {
  const lost = notCarriedLines(notes);
  return { kind: lost.length ? 'warning' : 'success', operation: 'prepare', title: m('Model prepared'), project, lines: [...lost, m('The model was prepared. Check the gun fit and the materials on Appearance & weapons.')], open: { label: m('Open Appearance & weapons'), page: 'appearance' } };
}
