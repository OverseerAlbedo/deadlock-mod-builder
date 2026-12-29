/** What `row_states` answers of one saved row (`src-tauri/src/row_states.rs`). `again`: not prepared (or made), or a file changed
 * since. `missing`: `file` is not there, the row's own file or one that its model uses. `unread`: nothing speaks against it, but a
 * file that is only online was not read. `refused`: another reason, in the engine's words (a clip whose prepared model is missing). */
export type RowState = { state: 'fine' | 'again' | 'unread' } | { state: 'missing'; file: string } | { state: 'refused'; reason: string };
/** `index`: the row's place in `customization.ability_objects` or `customization.animations`. Rows switched off are told too; one without a file is left out. */
export type SavedRow = { index: number; target: string; source: string } & RowState;
/** `clips`: the rows of `animations` that are made from an animation. */
export interface RowStates { objects: SavedRow[]; clips: SavedRow[] }
