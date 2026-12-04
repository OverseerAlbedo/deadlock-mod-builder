// The items file's switch for the pages: the same value as the backend's
// `deadlock_components::items_file::ITEMS_FILE` (`itemsFileSwitch.test.ts` keeps the two equal).
// While it is off the pages show item changes as before and never ask the backend about the items file.

/** On: item pictures and names are applied on this PC in the app's items file, never in a hero mod. */
export const ITEMS_FILE = true;

let forced: boolean | null = null;
/** The switch in force (a test may set its own). */
export function itemsFileOn(): boolean { return forced ?? ITEMS_FILE; }
/** Tests: force the switch (null: back to `ITEMS_FILE`). */
export function forceItemsFile(on: boolean | null) { forced = on; }
