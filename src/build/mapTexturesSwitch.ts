// The map textures switch for the pages: the same value as the backend's
// `deadlock_components::map_pictures::MAP_TEXTURES` (`mapTexturesSwitch.test.ts` keeps the two equal).
// While it is off no page shows map textures and none asks the backend about them.

/** On: Extras → Map textures, the app's map textures file on Installed mods, its check at app start. */
export const MAP_TEXTURES = true;

let forced: boolean | null = null;
/** The switch in force (a test may set its own). */
export function mapTexturesOn(): boolean { return forced ?? MAP_TEXTURES; }
/** Tests: force the switch (null: back to `MAP_TEXTURES`). */
export function forceMapTextures(on: boolean | null) { forced = on; }
