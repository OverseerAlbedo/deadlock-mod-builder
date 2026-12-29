// How a change of the project that a page makes while an operation runs enters the undo history. An operation that writes
// files the project points at starts the history afresh; one that only reads the model and changes choices need not.
import type { Project } from '../models';
import type { ProjectHistory } from '../history/projectHistory';

/** `step`: a step of its own. `join`: part of the step that led to the project as it was, which one Undo then takes back
 * together with it (a step of its own where there is none). `edit`: as a change while nothing runs, for an operation that only
 * reads the game's files. Without any, a change during an operation starts afresh. */
export type ProjectStep='step'|'join'|'edit';
/** The app's history, as `useProjectHistory` gives it. */
interface Kept {history:ProjectHistory;record:(before:Project,after:Project)=>void;controls:{fence:()=>void}}
/** Enters the change from `before` to `after`. `running`: an operation is running. */
export function keepStep({history,record,controls}:Kept,before:Project,after:Project,running:boolean,step?:ProjectStep){
  const top=history.nextUndo();
  if(step==='join'&&top?.after===before){top.after=after;top.sealed=true;}
  else if(running&&!step)controls.fence();
  else{record(before,after);if(step&&step!=='edit')history.seal();}
}
