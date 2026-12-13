// i18n-area: backend-prepare
import { m } from '../i18n';
import { backendTexts } from '../i18n/backendText';

/** The line a check shows about a saved mapping preset (Rust `preparation_suggest`,
 * `mapping_presets::FEET_WAY_CHANGED`), shown in the interface language where it is drawn (the Notes menu). */
export const PRESET_NOTES = [
  m('Saved mapping for this rig pair loaded. Review the model before conversion.'),
  m('Saved mapping could not be used. Fresh suggestions were generated.'),
  m("Saved mapping for this rig pair loaded. It was saved with Move the whole character up or down and the legs on the hero's joints, which can no longer be chosen; this project keeps its own Feet on the floor choice. Review the model before conversion."),
] as const;

export const presetNote = backendTexts(PRESET_NOTES);
