import { useEffect, useRef } from 'react';
import { api } from './api';
import { objectFileName, unprepared } from './extras/preparedChecks';
import type { Project } from './models';
import { clipName, madeAgain, madeName } from './motion/madeChecks';
import type { RowState } from './rowStates';
import type { SessionMarks } from './sessionMarks';

const path = (value: string) => value.trim().replace(/\\/g, '/').toLowerCase();

/** One row's answer. The row's own file being gone is told by `useGoneFiles`. A row refused for another reason says
 * that reason: to prepare or make it again would not help. An unread file changes nothing, except that no file is missing and nothing is refused. */
function tell(marks: SessionMarks, name: string, source: string, row: RowState, moment: number) {
  if (row.state === 'missing') { if (path(row.file) !== path(source)) marks.tell(name, { said: row.file }, moment); }
  else if (row.state === 'unread') { if (marks.said(name) || marks.refused(name)) marks.tell(name, null, moment); }
  else if (row.state === 'refused') marks.tell(name, { refused: row.reason }, moment);
  else marks.tell(name, row.state === 'again' ? { said: '' } : null, moment);
}

/** A clip's answer. That it has to be made again holds for every clip made from the same animation, a refusal for this one alone. */
function tellClip(name: string, clip: string, source: string, row: RowState, moment: number) {
  madeAgain.tell(clip, row.state === 'refused' ? { refused: row.reason } : null, moment);
  if (row.state !== 'refused') tell(madeAgain, name, source, row, moment);
}

/** Asks which saved objects have to be prepared again and which clips made from an animation have to be made again, or are refused: when the
 * page opens, when their files or the prepared model are others, and when the window is back. One question for all rows, none
 * where the project has no row of the page's `kind`. An error tells nothing about the rows. */
export function useRowStates(project: Project, kind: 'objects' | 'clips') {
  const latest = useRef(project); latest.current = project;
  const { ability_objects: objects, animations } = project.customization;
  const objectNames = (objects ?? []).flatMap(row => row.source?.trim() ? objectFileName(project, row.target, row.source) : []);
  const clipNames = (animations ?? []).flatMap(row => madeName(project, row) ?? []);
  const wanted = (kind === 'objects' ? objectNames : clipNames).length ? JSON.stringify([project.preparation_report, objectNames, clipNames]) : '';
  useEffect(() => {
    if (!wanted) return;
    let live = true, newest = 0;
    const ask = () => {
      const mine = ++newest, asked = latest.current, moments = [unprepared.moment(), madeAgain.moment()];
      void Promise.resolve().then(() => api.rowStates(asked)).then(answer => {
        if (!live || mine !== newest) return;
        for (const row of answer.objects) tell(unprepared, objectFileName(asked, row.target, row.source), row.source, row, moments[0]);
        for (const row of answer.clips) {
          const saved = asked.customization.animations?.[row.index], name = madeName(asked, saved), clip = clipName(asked, saved);
          if (name && clip) tellClip(name, clip, row.source, row, moments[1]);
        }
      }).catch(() => undefined);
    };
    ask();
    window.addEventListener('focus', ask);
    return () => { live = false; window.removeEventListener('focus', ask); };
  }, [wanted]);
}
