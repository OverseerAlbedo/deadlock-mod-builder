// The one table of how far each control of a mod reaches: this hero only, other heroes, every hero, or all the
// user's mods from this app. The pages take the badge of a row from here (`ReachBadge`), so a new control cannot
// ship without its reach: `reach.test.ts` fails when a kind of customization has no entry.
import type { Customization } from '../models';

/** How far a control's change reaches.
 * - `hero`: this hero only (no badge).
 * - `proven`: other heroes too, as the game's own data shows; the row names them ("Also used").
 * - `path-rule`: other heroes perhaps, judged only from the file's path or name; nothing proves another hero
 *   uses it, so it never gets "Also used" (the page keeps its own words).
 * - `every-hero`: the game uses one file for every hero ("Every hero").
 * - `all-mods`: kept in the app's own file for all the user's mods, merged by the app ("All your mods").
 * - `every-match`: a picture of the map itself, the same in every match and in the hideout ("Every match"). */
export type Reach = 'hero' | 'proven' | 'path-rule' | 'every-hero' | 'all-mods' | 'every-match';

/** The four badges. */
export type BadgeKind = 'all-mods' | 'every-hero' | 'also-used' | 'every-match';

/** The badge a reach gets; `null` for none. A path rule proves nothing, so it gets none. */
export function badgeOf(reach: Reach): BadgeKind | null {
  switch (reach) {
    case 'all-mods': return 'all-mods';
    case 'every-hero': return 'every-hero';
    case 'every-match': return 'every-match';
    case 'proven': return 'also-used';
    default: return null;
  }
}

/** The fields of `Customization` that are not controls (the file's version, the main switches, the hero). */
export const NOT_CONTROLS = ['schema', 'enabled', 'model_enabled', 'hero_path'] as const;
type ControlKind = Exclude<keyof { [K in keyof Customization as string extends K ? never : K]: unknown }, typeof NOT_CONTROLS[number]>;

export interface ReachRow {
  /** The control, as the page shows it (page → tab → row). */
  control: string;
  /** The kind of customization the control saves; absent for a control saved elsewhere (the model). */
  kind?: ControlKind;
  /** Every reach a row of this control can have; a page decides per row when there are several. */
  reach: readonly Reach[];
}

/** Control → reach. Several rows may save into one kind (`icons`); several reaches mean the page decides per row. */
export const REACH: readonly ReachRow[] = [
  { control: 'Character & model → replacement model, alternate forms, Prepare model', reach: ['hero'] },
  { control: 'Appearance & weapons → materials, equipment, props, weapons', kind: 'appearance', reach: ['hero'] },
  { control: 'Appearance & weapons → equipment meshes, props, weapon models', kind: 'equipment', reach: ['hero'] },
  { control: 'Physics & preview → moving parts', kind: 'secondary_motion', reach: ['hero'] },
  { control: 'Physics & preview → physics', kind: 'physics', reach: ['hero'] },
  { control: 'Physics & preview → clothing', kind: 'clothing', reach: ['hero'] },
  { control: 'Physics & preview → cloth', kind: 'cloth_setup', reach: ['hero'] },
  { control: 'Prepare model → in-game expression', kind: 'face', reach: ['hero'] },
  { control: 'Prepare model → face layers', kind: 'face_layers', reach: ['hero'] },
  { control: 'Motion → a clip; Select screen → Menu animations', kind: 'animations', reach: ['hero', 'proven'] },
  { control: 'Select screen → Menu animations → keep the hero’s cloth moving on the menu screens (the mod carries the hero’s model)', kind: 'menu_cloth_model', reach: ['hero'] },
  { control: 'Select screen → Name picture', kind: 'name_pictures', reach: ['hero'] },
  { control: 'Select screen → Roster picture, Ability pictures; Extras → Icons', kind: 'icons', reach: ['hero', 'path-rule'] },
  { control: 'Select screen → Hero tags', kind: 'hero_tags', reach: ['all-mods'] },
  { control: 'Select screen → Hero tags → Colors', kind: 'hero_colors', reach: ['all-mods'] },
  { control: 'Select screen → Name area', kind: 'name_area', reach: ['all-mods'] },
  { control: 'Extras → Sounds', kind: 'audio', reach: ['hero', 'path-rule'] },
  { control: 'Extras → Effects → an effect edit, an ambient part', kind: 'effect_edits', reach: ['hero', 'proven', 'every-hero'] },
  { control: 'Extras → Effects → Jetpack effects (effects on a part of the hero)', kind: 'part_effects', reach: ['hero'] },
  { control: 'Extras → Effects → a file replacement', kind: 'effects', reach: ['hero', 'path-rule'] },
  { control: 'Extras → Colors → a hero material', kind: 'hero_materials', reach: ['hero', 'proven'] },
  { control: 'Extras → Objects → an ability object', kind: 'ability_objects', reach: ['hero', 'proven'] },
  { control: 'Extras → Objects → Reload door; Mesh mapping → the little door at a reload', kind: 'reload_door', reach: ['hero'] },
  { control: 'Extras → Items → an item picture', kind: 'item_icons', reach: ['every-hero'] },
  { control: 'Extras → Items → an item name', kind: 'item_names', reach: ['every-hero'] },
  { control: 'Extras → Map textures → a map picture', kind: 'map_textures', reach: ['every-match'] },
];

/** The reaches of a kind of customization (every row saving into it). */
export function reachOf(kind: ControlKind): Reach[] {
  return [...new Set(REACH.filter(row => row.kind === kind).flatMap(row => row.reach))];
}

/** The badge of one row of a kind whose rows reach differently, the page having found the row's reach; `null`
 * when the table does not allow that reach for the kind (so a page cannot give a badge the table does not). */
export function rowBadge(kind: ControlKind, reach: Reach): BadgeKind | null {
  return reachOf(kind).includes(reach) ? badgeOf(reach) : null;
}

/** The one badge of a kind whose rows all reach alike; `null` when it has none or the page decides per row. */
export function kindBadge(kind: ControlKind): BadgeKind | null {
  const reaches = reachOf(kind);
  return reaches.length === 1 ? badgeOf(reaches[0]) : null;
}
