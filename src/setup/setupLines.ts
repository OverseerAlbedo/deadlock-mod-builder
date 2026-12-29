// i18n-area: backend-setup
/** The back end's lines about the setup, shown in the interface language: the path check under each
 * tool field (Settings → Folders and tools and New-user setup step 2) and the steps of Test my setup
 * (their names, what each found, and why one failed). The lines themselves stay English wherever they
 * are kept, compared or copied for support; only the drawn text goes through `shownSetupLine`. */
import { m, mc, tc } from '../i18n';
import { backendTexts } from '../i18n/backendText';

/** The path check lines (`deadlock-tools` setup_checks.rs, and toolchain.rs for the model compiler). */
export const FIELD_LINES = [
  // Workspace folder
  m('Choose a folder where the app can keep project files, for example C:\\DeadlockModBuilder\\workspaces. Click Detect tools to use the default folder.'),
  m('This is a file. Choose a folder instead.'),
  m('This folder is inside OneDrive. Syncing can lock files during a build; a folder outside OneDrive is safer.'),
  m('Folder found.'),
  m('The folder will be created on the first build.'),
  // Deadlock installation
  m('Choose the Deadlock game folder (the one that contains the game folder), for example {example}. Click Detect tools to find it through Steam.'),
  m('Deadlock installation found.'),
  m('game\\citadel\\pak01_dir.vpk in this folder is not a readable game archive. Let Steam verify the game files, or choose the folder that Steam runs the game from.'),
  m('This is not the main Deadlock folder. The right folder is {path}.'),
  m('No game\\citadel\\pak01_dir.vpk in this folder. Choose the Deadlock folder from Steam, for example {example}.'),
  m('This folder does not exist. Click Detect tools, or in Steam right-click Deadlock → Manage → Browse local files and copy that folder.'),
  // Deadlock game archive
  m('Choose pak01_dir.vpk from the game, for example {example}.'),
  m('Game archive found.'),
  m('This file is not a readable game archive: choose pak01_dir.vpk in game\\citadel, or let Steam verify the game files.'),
  m('This is a folder. Choose the file pak01_dir.vpk itself.'),
  m('This is one of the numbered archive parts. Choose pak01_dir.vpk, the index file next to it.'),
  m('The file does not exist. Choose pak01_dir.vpk, for example {example}.'),
  // Blender and MMD Tools (blender_check.rs too; its "This is not Blender." is `This is not {name}.` below)
  m('This program could not be started.'),
  m('This is Blender {version}, which the app does not support. Supported: {supported}.'),
  m('Blender is not set. It is needed to prepare Blender, FBX, glTF and MMD models; Detect tools finds an installed Blender.'),
  m('MMD Tools found for Blender {version}: MMD models (.pmx, .pmd) can be prepared.'),
  m('MMD Tools is not installed for Blender {version}. Only MMD models (.pmx, .pmd) need it: in Blender {version}, open Edit → Preferences → Get Extensions, search for MMD Tools and click Install.'),
  // Community SDK
  m('Choose the extracted Reduced_CSDK_13 folder (it contains the folders game and content), for example {example}.'),
  m('This is the downloaded ZIP. Extract it first (right-click → Extract All), then choose the extracted Reduced_CSDK_13 folder.'),
  m('This is not a complete Community SDK: game\\citadel\\gameinfo.gi or game\\bin\\win64\\resourcecompiler.exe is missing. Extract the whole Reduced CSDK 13 ZIP again into a new, empty folder such as C:\\CSDK13.'),
  m('This folder does not exist. Choose the extracted Reduced_CSDK_13 folder, for example C:\\CSDK13.'),
  m('{why} The SDK itself is {path}.'),
  m('The SDK was extracted inside another folder of the same name.'),
  m('This is a folder inside the SDK.'),
  m('The SDK is inside the Deadlock game folder. Extract it to its own folder, for example {example}.'),
  m('{name} found, but the folder path is long ({count} characters). Long paths can make material compiles fail; move the folder to {example} if they do.'),
  m('{name} found, but it is inside OneDrive. Syncing can lock compiler files; {example} is safer.'),
  m('Reduced CSDK 12 found. Reduced CSDK 13 replaces it and also compiles hero models.'),
  m('Reduced CSDK 13 found. It compiles materials and hero models.'),
  // Resource compiler
  m('Choose resourcecompiler.exe in the SDK\'s {folder} folder, for example {example}.'),
  m('This is a folder. Choose the file resourcecompiler.exe itself.'),
  m('This is not resourcecompiler.exe.'),
  m('This file does not exist.'),
  m('Material compiler found (bin_cs2, the tested copy).'),
  m('Material compiler found (game\\bin\\win64, the tested copy).'),
  m('This is one of the SDK\'s other compiler copies. Use the one in {folder}, the copy the app is tested with.'),
  m('This is the model compiler from the model toolset. The material compiler must be the one inside the Community SDK; the model compiler goes under Settings → Advanced → Downloaded model toolset (older setups).'),
  m('This compiler is not inside the Community SDK folder above. Use the SDK\'s own compiler.'),
  m('Found. Set the Community SDK folder too, so the app can confirm this compiler belongs to it.'),
  // Source 2 Viewer CLI
  m('Choose Source2Viewer-CLI.exe from the Windows x64 command-line download (cli-windows-x64.zip), for example {example}.'),
  m('Source 2 Viewer command-line tool found.'),
  m('This is the downloaded ZIP. Extract it first, then choose Source2Viewer-CLI.exe inside it.'),
  m('This is the Source 2 Viewer app. The builder needs its command-line tool, Source2Viewer-CLI.exe, from the cli-windows-x64 download.'),
  m('This is a folder. Choose the file Source2Viewer-CLI.exe itself.'),
  m('This is not Source2Viewer-CLI.exe.'),
  // Model compiler
  m('Models are compiled with Reduced CSDK 13 (model compiler backend: csdk); no separate model toolset is needed.'),
  m('Model compiler backend is set to CSDK, but this Community SDK cannot compile hero models (Reduced CSDK 12 stops with a schema mismatch). Set the backend to auto, then use Reduced CSDK 13 or set up the model toolset.'),
  m('Models are compiled with Reduced CSDK 13; no separate model toolset is needed.'),
  m('Hero models are compiled by your downloaded model toolset. Reduced CSDK 13 compiles them too, so the toolset is no longer needed.'),
  m('The model compiler is not set up. Reduced CSDK 12 cannot compile hero models; Reduced CSDK 13 replaces it and compiles materials and the hero model, so choose it as the Community SDK. An already downloaded model toolset can still be chosen under Settings → Advanced → Downloaded model toolset (older setups).'),
  m('The model compiler is not set up. The backend is set to cswin, but no model toolset is chosen; Reduced CSDK 13 compiles the hero model, so the backend can go back to auto.'),
  m('The model compiler is not set up. Choose Reduced CSDK 13 as the Community SDK in Settings: it compiles the hero model too, so nothing else needs installing.'),
  m('This is the Community SDK (Reduced CSDK 13), not the model toolset. It compiles models itself: choose it under Community SDK and leave Model compiler toolset empty.'),
  m('This is the Community SDK, not the model toolset. Choose the toolset folder you downloaded with Set up model compiler… (it contains game\\csgo).'),
  m('This folder is part of the Community SDK (Reduced CSDK 12), which only compiles materials. The model compiler is a separate toolset from Counter-Strike 2\'s Workshop Tools: on Set up model compiler…, click Fetch manifests and plan, then Download; the app selects the toolset folder for you. Reduced CSDK 13 compiles models too, without a separate toolset.'),
  m('This folder is part of the Community SDK (Reduced CSDK 13), which compiles hero models itself. Choose it under Community SDK, leave Model compiler toolset empty and keep the model compiler backend on auto.'),
  m('This is Deadlock\'s game content (game\\citadel), not the model toolset. The toolset comes from Counter-Strike 2\'s Workshop Tools (app 730); the app downloads only the files it needs with Fetch manifests and plan, then Download on Set up model compiler….'),
  m('No model toolset here: game\\bin\\win64\\resourcecompiler.exe or game\\csgo\\gameinfo.gi is missing. The downloaded toolset is the toolset folder inside your acquisition folder, for example {example}.'),
  m('The toolset itself is {path}.'),
  m('Model toolset found.'),
  m('Choose the toolset\'s own compiler.'),
  m('The model compiler must be the toolset\'s own compiler, not another copy.'),
  m('Model compiler found.'),
  m('The model compiler game folder must be the toolset\'s game\\csgo folder.'),
  m('Model game folder found.'),
  // Optional tools (Steam, Counter-Strike 2, VPK tool)
  m('Optional; empty.'),
  m('{what} found.'),
  m('This is a folder. Choose {name} itself.'),
  m('This is not {name}.'),
  m('This folder does not exist.'),
] as const;

/** Test my setup (src-tauri setup_test.rs): the step names, what a step found, and why it failed
 * (the Community SDK and model compiler checks of toolchain.rs). */
export const TEST_LINES = [
  m('Paths in Settings'),
  m('Material compiler (Community SDK)'),
  m('Model compiler (Reduced CSDK 13 or model toolset)'),
  m('Every path in Settings points at the right file or folder.'),
  m('Every required path in Settings points at the right file or folder. {notes}'),
  m('Blender is not set: Blender, FBX, glTF and MMD models cannot be prepared until it is.'),
  m('Blender is not found at its path in Settings: Blender, FBX, glTF and MMD models cannot be prepared until it is.'),
  m('The program chosen as Blender in Settings could not be started: Blender, FBX, glTF and MMD models cannot be prepared until it can.'),
  m('The program chosen as Blender in Settings is not Blender: Blender, FBX, glTF and MMD models cannot be prepared until blender.exe is chosen there.'),
  m('The file chosen as Blender in Settings is not blender.exe: Blender, FBX, glTF and MMD models cannot be prepared until blender.exe is chosen there.'),
  m('The program chosen as Blender in Settings is of a version that the app does not support: Blender, FBX, glTF and MMD models cannot be prepared with it.'),
  m('Settings has a wrong path. Fix the paths marked in red in Settings (Fix all marked paths can help).'),
  m('Compiled a test material with {path}.'),
  m('The Community SDK compiles the models: its compiler answers and reads {format}. No separate model toolset is needed. Compile your hero once to be sure it builds.'),
  m('The {backend} model compiler answers and reads {format}. Compile your hero once to be sure it builds.'),
  m('Choose the Community SDK folder in Settings.'),
  m('Settings → Resource compiler is empty. Choose the Community SDK\'s own material compiler: {path}.'),
  m('Select the material compiler in Settings → Resource compiler: {path}.'),
  m('Settings → Resource compiler points outside the Community SDK ({path}). Use the SDK\'s own compiler, {expected}. The model toolset\'s compiler belongs only under Settings → Advanced → Downloaded model toolset (older setups).'),
  m('Community SDK must be separate from the original Deadlock installation.'),
  m('Settings → Community SDK points to the folder around the SDK. Choose {path} instead (the SDK was extracted inside a folder of the same name).'),
  m('The Community SDK is incomplete: {path} is missing. Extract the whole Reduced CSDK 13 ZIP into a new, empty folder such as C:\\CSDK13 and select that folder in Settings → Community SDK.'),
  m('Model compiler backend is set to {backend}, which the app does not know. Switch the top bar to Expert, open Settings → Advanced and set Model compiler backend back to auto.'),
  m('Model game directory must be a named target directly under the selected toolset\'s game folder (for example game/citadel or game/csgo).'),
  m('Settings → Model compiler executable must be the compiler inside Model compiler toolset (game\\bin\\win64\\resourcecompiler.exe). Click Use this toolset in settings in Set up model compiler… to fill both.'),
  m('Model toolset must be separate from the original Deadlock installation.'),
  // `select` when the toolset's files are missing: a path, then why (one of the lines above, or the toolset's own folder).
  m('Model compiler is missing: {path}. {why} Open Settings → Advanced → Downloaded model toolset (older setups) → Set up model compiler…, download or verify the toolset, then click Use this toolset in settings and save.'),
  m('Model game configuration is missing: {path}. {why}'),
  m('The toolset is incomplete; run Verify existing acquisition in Set up model compiler… and download again if files are missing.'),
  m('The toolset itself is {path}; choose that folder.'),
] as const;

/** `select`'s missing compiler without a reason: Rust writes the path and the reason as `{}.{}`, so this form is not
 * found word for word in toolchain.rs (setupLines.chinese.test.tsx shows it whole). */
const SELECT_LINES = [
  m('Model compiler is missing: {path}. Open Settings → Advanced → Downloaded model toolset (older setups) → Set up model compiler…, download or verify the toolset, then click Use this toolset in settings and save.'),
] as const;

/** The format a model compiler reads, as setup_test.rs names it inside its line. */
const FORMAT_LINES = [m('an unknown format'), m('ModelDoc format {number}')] as const;
/** The Blender versions the app supports (`SUPPORTED_DESCRIPTION`; blender_check.rs holds this line to it). */
const SUPPORTED_LINES = [m('Blender 4.2–4.5, 5.0, 5.2 LTS or 5.3')] as const;
/** The optional tools `{what} found.` names (setup_checks.rs `optional_file`); Blender keeps its name. */
const TOOL_NAMES: Record<string, string> = { 'VPK tool': mc('setup tool', 'VPK tool') };

const shownFormat = backendTexts(FORMAT_LINES);
const shownTool = (name: string) => Object.prototype.hasOwnProperty.call(TOOL_NAMES, name) ? tc('setup tool', TOOL_NAMES[name]) : name;
const show = backendTexts([...FIELD_LINES, ...TEST_LINES, ...SELECT_LINES], {
  values: { why: why => show(why), notes: notes => show(notes), format: shownFormat, supported: backendTexts(SUPPORTED_LINES), what: shownTool },
});

/** A setup line of the back end (a path check, a Test my setup step name or result) as it is drawn:
 * in the interface language when it is one of the lines above, otherwise as it came. */
export function shownSetupLine(line: string): string {
  return show(line);
}
