// i18n-area: settings
/** The sections of the Settings page, in the order of its section list. `saves` says
 * how a section's choices are kept: at once, with Save settings, or not at all. */
import { m } from '../i18n';

export type SettingsSectionId = 'general' | 'appearance' | 'tools' | 'storage' | 'advanced' | 'about';
export interface SettingsSection { id: SettingsSectionId; name: string; sub: string; saves: 'now' | 'save' | null }

export const SETTINGS_SECTIONS: SettingsSection[] = [
  {id: 'general', name: m('General'), sub: m('Language, getting started and defaults for new work'), saves: 'now'},
  {id: 'appearance', name: m('Appearance'), sub: m('Themes: {builtIn} built in, {new} new, and yours'), saves: 'now'},
  {id: 'tools', name: m('Folders and tools'), sub: m('Where the programs are; checked as you type'), saves: 'save'},
  {id: 'storage', name: m('Storage'), sub: m('What the builder keeps on disk, and clearing it'), saves: 'save'},
  {id: 'advanced', name: m('Advanced'), sub: m('Rarely needed paths, older toolsets, compiler choices'), saves: 'save'},
  {id: 'about', name: m('Shortcuts and about'), sub: m('Keyboard shortcuts, version and license'), saves: null},
];
