import type { Project } from "../models";
import { SessionMarks } from "../sessionMarks";

/** The saved files of ability objects that are not prepared, or changed since, with the path of a file their model uses that is
 * not there, if that is why: a build stops there. Told by `useRowStates`, by a preparation and by the object's view. */
export const unprepared = new SessionMarks();
export const useUnpreparedObjects = unprepared.use;
type Row = { target: string; source?: string };
export const objectFileName = (project: Project, target: string, source: string) => `${project.id}\n${target.toLowerCase()}\n${source}`;
export const isUnprepared = (project: Project, row: Row | null | undefined) => Boolean(row?.source && unprepared.has(objectFileName(project, row.target, row.source)));
/** The reason a build refuses the object for where preparing it again would not help; '' without one. */
export const objectRefused = (project: Project, row: Row | null | undefined) => row?.source ? unprepared.refused(objectFileName(project, row.target, row.source)) : "";
/** The path of the file its model uses that is not there; '' where that is not what is wrong. */
export const modelFileGone = (project: Project, row: Row | null | undefined) => row?.source ? unprepared.said(objectFileName(project, row.target, row.source)) : "";
