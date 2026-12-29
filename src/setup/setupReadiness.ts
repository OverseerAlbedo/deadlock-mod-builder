// i18n-area: guide
import type { Settings, SetupStatus } from '../models';
import { m } from '../i18n';

const requiredFiles = ['Deadlock', 'Original VPK', 'CSDK', 'Resource compiler', 'Source 2 Viewer CLI'];
/** The Community SDK as "Still needed" names it; it brings the resource and model compilers. */
const SDK_ITEM = m('Reduced CSDK 13 (Community SDK)');
/** Settings fields that come with the Community SDK (its compiler, the model compiler). */
const SDK_PARTS = ['csdk', 'resourcecompiler', 'cswin', 'cswin_resourcecompiler', 'model_game'];
/** Settings field names as the Settings page labels them. */
export const fieldLabels: Record<string, string> = {
  workspace: m('Workspace folder'), deadlock: m('Deadlock installation'), pak: m('Deadlock game archive'), source2viewer: m('Source 2 Viewer CLI'),
  resourcecompiler: m('Resource compiler'), csdk: m('Community SDK'), cswin: m('Model compiler'), cswin_resourcecompiler: m('Model compiler executable'),
  model_game: m('Model compiler game folder'), blender: m('Blender executable'), vpk_tool: m('External VPK tool'), steam: m('Steam installation'), optional_cs2: m('Counter-Strike 2 installation'),
};
/** What "Still needed" lists: a tool or a path, by its English name; `wrong`: something is there, but not the right thing. */
export interface Needed { name: string; wrong: boolean }
/** The path is right, but not the version of the Blender there (blender_check.rs; FIELD_LINES in setupLines.ts). */
const OTHER_VERSION = /^This is Blender [\d.]+, which the app does not support\./;
export function setupReadiness(settings: Settings, status: SetupStatus | null, dirty: boolean) {
  // A missing SDK is listed once: its compiler and the model compiler come with it.
  const sdkMissing = Boolean(status && status.files_found.CSDK !== true);
  const missing = status ? requiredFiles.filter(name => status.files_found[name] !== true && !(sdkMissing && name === 'Resource compiler')).map(name => name === 'CSDK' ? SDK_ITEM : name) : [];
  if (status && !sdkMissing && status.model_files_found !== true) missing.push('Model compiler');
  if (!settings.workspace.trim()) missing.push('Workspace folder');
  // A path that exists can still be the wrong one (the SDK's outer folder,
  // the model toolset's compiler in the material field): the field checks say so.
  const wrong = (status?.fields ?? []).filter(check => check.state === 'problem' && check.field !== 'blender' && !(sdkMissing && SDK_PARTS.includes(check.field))).map(check => fieldLabels[check.field] ?? check.field)
    .filter(label => !missing.includes(label) && !(label.startsWith('Model compiler') && missing.includes('Model compiler')));
  const needed: Needed[] = [...missing.map(name => ({name, wrong: false})), ...wrong.map(name => ({name, wrong: true}))];
  const ready = Boolean(status && !dirty && needed.length === 0);
  // Blender never blocks setup (a prepared DMX builds without it), but most models need it.
  const wrongBlender = status?.fields?.find(check => check.field === 'blender' && check.state === 'problem')?.message;
  const blenderNote = !settings.blender?.trim() ? m('Blender is not set yet: it is needed to prepare Blender, FBX, glTF and MMD models.')
    : wrongBlender !== undefined ? OTHER_VERSION.test(wrongBlender) ? m('The app does not support the version of the chosen Blender: a supported one is needed to prepare Blender, FBX, glTF and MMD models.')
    : m('The path under Blender executable needs fixing: Blender is needed to prepare Blender, FBX, glTF and MMD models.') : '';
  const sentence = ready ? m('App setup is finished. You can stop here or follow the optional first-project guide. Each project still runs its compiler and compatibility checks.') : dirty ? m('Save and check tools before finishing. Your current project will be kept.') : !status ? m('Save and check tools to see what is available. You can also finish for now and return to Settings later.') : m('Fix the fields marked in red (each says what is wrong and offers the right path when it can find it). You can finish for now and return to Settings later.');
  return {
    ready, needed,
    title: dirty ? m('Save your settings to finish this stage') : !status ? m('Check your tool locations') : ready ? m('Tool locations checked · settings saved') : m('Some tools still need attention'),
    description: sentence + (blenderNote ? ` ${blenderNote}` : ''),
    /** `description` in its two parts, each translated where it is shown. */
    sentence, blenderNote,
  };
}
