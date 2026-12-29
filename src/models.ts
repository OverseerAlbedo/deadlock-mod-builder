/** IPC contracts are snake_case to match the Serde domain types.
 * Legacy extension values are retained without frontend interpretation. */
export type JsonValue = null | boolean | number | string | JsonValue[] | { [key: string]: JsonValue };
export interface Material {
  preset?: string;
  color?: [number,number,number];
  confirmed?: boolean;
  roughness?: number | null;
  metalness?: number | null;
  mode?: string;
  textures?: Record<string, string>;
  existing?: boolean;
  ambiguous?: string[];
  candidates?: Record<string,string[]>;
  /** Set by preparation: a layer the source keeps fully transparent until an expression shows it. */
  face_layer?: FaceLayerKind;
  /** Set by preparation while its switch is on (`preview/sourceSurfaces.ts`): the model's file draws
   * the material from both sides, or takes its transparency from its colour picture's alpha. */
  two_sided?: boolean;
  color_alpha?: boolean;
  [key: string]: JsonValue | undefined;
}
export type FaceLayerKind = 'blush' | 'tears' | 'other';
export interface Project {
  schema: number;
  id: string;
  name: string;
  hero_name: string;
  original_model: string;
  dmx: string;
  textures: string;
  source_root: string;
  model_input_mode: string;
  preparation_source: string;
  preparation_blend: string;
  preparation_report: string;
  preparation_options: Record<string, JsonValue>;
  customization: Customization;
  imported_source: string;
  original_compiled: string;
  source_overlay: string;
  mesh_template: string;
  material_mapping: string;
  material_remap: string;
  skeleton_reference: string;
  expected_dmx_sha256: string;
  meshes: Record<string, string | string[]>;
  /** The hero's own pieces kept beside the replacement, as switched on Mesh mapping: render node to piece id to kept (absent when none was switched). */
  mesh_pieces?: Record<string, Record<string, boolean>>;
  /** The separate parts of your own meshes switched off on Mesh mapping: mesh name to part id to false (absent when none is off). */
  own_parts?: Record<string, Record<string, boolean>>;
  materials: Record<string, Material>;
  lod_strategy: string;
  ag2_mode: string;
  animation_policy: string;
  vpk_number: number;
  auto_decompile: boolean;
  auto_map: boolean;
  generate_materials: boolean;
  compile_model: boolean;
  build_vpk: boolean;
  install: boolean;
  review_lods: boolean;
  allow_unskinned: boolean;
  auto_split: boolean;
  split_target: number;
  /** A copy made for another hero: the original's preparation report, read once by the copy's first preparation (absent otherwise). */
  copied_report?: string;
}
export interface ProjectDocument { path: string | null; project: Project }
/** What Save as… saved: a copy with its own project id (`copy`), which must be prepared again (`prepare_again`). */
export interface SavedAs { document: ProjectDocument; copy: boolean; prepare_again: boolean;
  /** The copy left the gun project of the project it was saved from behind: its gun model is made again. */
  gun_again?: boolean }
export interface Settings {
  steam: string;
  deadlock: string;
  pak: string;
  csdk: string;
  resourcecompiler: string;
  cswin: string;
  cswin_resourcecompiler: string;
  model_backend: string;
  model_game: string;
  model_format: string;
  optional_cs2: string;
  source2viewer: string;
  vpk_tool: string;
  vpk_backend: string;
  ag2_adapter: string;
  workspace: string;
  last_project: string;
  blender: string;
  /** Replaced VPKs and original-source backups kept per file. */
  keep_backups?: number;
  keep_previous_preparation?: boolean;
  clear_build_data_after_build?: boolean;
  /** The app's look: "original", "violet", "mint" or a custom theme's id. Saved at once, not with the tool paths. */
  theme?: string;
  /** Themes made in Settings → Appearance → Customize (tokens by name). */
  custom_themes?: ThemePreset[];
  /** Model fitting a model checked for the first time in a project gets (absent: Preserve source proportions). Saved at once. */
  default_fit_mode?: string;
  /** Arms a model checked for the first time in a project gets: "own" (the model's own arms; also when absent) or "fitted" (arms fitted to the hero). Saved at once. */
  default_arms?: string;
  /** Breast motion a model checked for the first time in a project (or a new model file in a project without the choice) starts with: true starts it on where Prepare model finds a chest pair; false or absent starts it off. Saved at once. */
  default_breast_motion?: boolean;
  /** Load the 3D previews by themselves when their page is shown (absent: off). Saved at once. */
  auto_previews?: boolean;
  /** Settings → Appearance → Effect: a palette theme's pattern behind the pages (absent: on). Saved at once. */
  theme_effect?: boolean;
  /** The pattern's strength: "quiet", "medium" or "clear" (absent: quiet). Saved at once. */
  theme_effect_strength?: string;
  /** Let the pattern move slowly (absent: on; Windows' reduced motion keeps it still anyway). Saved at once. */
  theme_effect_motion?: boolean;
  /** Settings → Appearance → Gradient behind the page (absent: on). Saved at once. */
  theme_gradient?: boolean;
  /** The backdrop of the 3D views: "" follows the theme (dark in a dark theme, light in a light one), "dark" or "light" always. Saved at once. */
  view_backdrop?: string;
  /** The interface language ("en", "zh-CN"); absent or empty: not chosen yet (the first start follows Windows). Saved at once. */
  language?: string;
}
export type DefaultFit = 'preserve_proportions' | 'match_target';
/** Settings → Appearance → Default fit for new models, read like Rust `Settings::default_fit`. */
export const defaultFit = (settings: Pick<Settings, 'default_fit_mode'> | null | undefined): DefaultFit => settings?.default_fit_mode === 'match_target' ? 'match_target' : 'preserve_proportions';
export type DefaultArms = 'own' | 'fitted';
/** Settings → Appearance → Arms for new models, read like Rust `Settings::default_arms`. */
export const defaultArms = (settings: Pick<Settings, 'default_arms'> | null | undefined): DefaultArms => settings?.default_arms === 'fitted' ? 'fitted' : 'own';
/** Settings → General → Breast motion for new models (off unless saved on), read like Rust `Settings::default_breast_motion`. */
export const defaultBreastMotion = (settings: Pick<Settings, 'default_breast_motion'> | null | undefined): boolean => settings?.default_breast_motion === true;
export interface ThemePreset { id: string; name: string; icon?: string; base?: Record<string, string> | null; tokens: Record<string, string> }
export type StorageKind = 'preparation' | 'originals' | 'backups' | 'output' | 'build_data' | 'compiler' | 'temporary' | 'records';
export interface StorageUsage { kind: StorageKind; bytes: number; reclaimable: number }
export interface StorageProject { id: string; name: string; hero: string; project_file: string | null; open: boolean; locked: boolean; workspace: string | null; modified: number | null; saved: number | null; bytes: number; reclaimable: number; usage: StorageUsage[] }
export interface StorageShared { key: string; model: string; bytes: number; used_by: string[] }
export interface StorageReport { workspace: string; bytes: number; reclaimable: number; projects: StorageProject[]; shared: StorageShared[]; other_bytes: number }
/** `projects`: remove these projects whole in one operation, each as `remove_project` removes one. */
export interface StorageClearRequest { project?: string; kinds?: StorageKind[]; remove_project?: boolean; projects?: string[]; unused_shared?: boolean }
/** `projects_removed` / `projects_kept`: of the request's `projects`; `cancelled`: a cancel stopped between projects. */
export interface StorageClearResult { removed_bytes: number; removed: string[]; skipped: string[]; projects_removed?: string[]; projects_kept?: string[]; cancelled?: boolean }
export type OperationStatus = 'running' | 'succeeded' | 'failed' | 'cancelled' | 'skipped' | 'cached';
export type StepStatus = OperationStatus;
/** One Settings path field: right, wrong (with a one-click fix) or optional. */
export interface FieldCheck { field: string; state: 'ok'|'warning'|'problem'|'optional'; message: string; fix?: string|null;
  /** A model compiler backend offered as a button (setup_checks `backend`); never applied by Fix all. */ backend?: string;
  /** On the csdk check: the chosen SDK's layout (older = Reduced CSDK 12, current = 13 and later). */ layout?: 'older'|'current' }
/** An autosave of a project (state/autosave/<id>/<saved_ms>.json). */
export interface Autosave { file: string; id: string; name: string; path: string | null; saved_ms: number }
/** Whether the last session crashed (`memory_refused`: a failed request for memory was its last sign of life), and the newest autosave of each project. */
export interface SessionRecovery { unclean: boolean; memory_refused?: boolean; autosaves: Autosave[] }
/** Test my setup: every path, one material compile and the model compiler probe. */
export interface SetupTestStep { name: string; passed: boolean; detail: string; error?: unknown }
/** `notes`: optional tools that are not set, and what cannot be done until they are (the test may still pass). */
export interface SetupTest { passed: boolean; steps: SetupTestStep[]; notes?: string[] }
/** What this copy of the app was built with (backend get_capabilities). */
export interface Capabilities { reference_presets: boolean; vindicta_reference: boolean }
/** Installed mods after a game update (backend mod_update.rs): a VPK in the game's addons folder and its hero models. */
export type AttachmentConvention = 'current' | 'previous' | 'unknown' | 'no_attachments';
export interface ModModel { path: string; hero?: string | null; convention: AttachmentConvention }
/** The kind of change a file in a VPK makes, from its path (backend vpk_contents.rs `Kind`). */
export type VpkKind = 'character_model' | 'gun' | 'ability_object' | 'other_model' | 'model_data' | 'material' | 'texture' | 'sound' | 'sound_event' | 'icon' | 'item_icon' | 'item_names' | 'hero_text' | 'effect' | 'animation' | 'game_data' | 'map' | 'menu' | 'text' | 'other';
export interface VpkContents {
  files: number; kinds: Partial<Record<VpkKind, number>>; heroes: { name: string; files: number }[];
  every_hero: number; unattributed: number;
  ability_objects: { path: string; heroes: string[]; every_hero: boolean; known: boolean }[];
  samples: Partial<Record<VpkKind, string[]>>;
}
/** How large a built or installed mod is and what takes the space (backend mod_size.rs `ModSize`; sizes in bytes). */
export type ModSizeGroup = 'textures' | 'model' | 'sounds' | 'animations' | 'other';
export interface ModSize {
  total: number; groups: Record<ModSizeGroup, number>;
  /** How many model textures it holds (Panorama pictures are not counted). */
  textures: number;
  /** The largest files, largest first; `pixels` = width and height of a compiled texture whose header was read. */
  largest: { path: string; kind: VpkKind; bytes: number; pixels?: [number, number] }[];
  /** The hero the textures were compared with, and the longer side of its largest texture in the game (absent when not read). */
  hero?: string; hero_side?: number;
  /** Present only when textures larger than the hero's own take at least a quarter of the mod (backend `texture_hint`). */
  hint?: { count: number; bytes: number; hero_side: number; saving: number };
}
/** Game files another scanned VPK also holds with other contents (which one the game uses is not decided). */
export interface VpkSharedFiles { file: string; path: string; count: number; paths: string[] }
/** The project of this app that made the file, only when certain (install record or output-folder match). */
export interface VpkMadeHere { project_id: string; project_name: string; hero: string; project_file?: string | null; source: 'install' | 'output'; several?: boolean }
export interface InstalledMod {
  path: string; file: string; bytes: number; models: ModModel[]; status: 'up_to_date' | 'needs_update' | 'no_hero_model' | 'unknown' | 'cannot_update'; note: string;
  /** Content identity of the VPK's directory; empty when unreadable. Labels are kept against it. */
  identity?: string; unreadable?: string | null; contents?: VpkContents; shared?: VpkSharedFiles[];
  /** The game's own copy of one of its hero models could not be read, so the mod was not (all) checked: `note` says so,
   * and `status` is `unknown` unless another of its models needs the update. */
  unread?: boolean;
  label?: string | null; made?: VpkMadeHere | null;
  /** The app's own shared hero tags file (backend `shared_package::is_own`). */
  own_package?: boolean;
  /** The app's own items file (backend `items_package::is_own`). */
  items_file?: boolean;
  /** The app's own map textures file (backend `map_package::is_own`). */
  map_file?: boolean;
  /** How large it is and what takes the space; absent when it could not be read. */
  size?: ModSize;
  /** What the app's own record of the build says of a file made here, only when that record is of this very file
   * (backend `installed_mods::BuildFacts`): the hero's own models it carries only for their cloth, and the carried
   * menu files and models whose game original a game update changed since. */
  build?: { cloth_models?: string[]; old_menu_files?: string[]; old_models?: string[] } | null;
}
/** A mod named in a reason of the hero tags check: its name and heroes. */
export interface TagsNamedMod { source: string; heroes: string[] }
/** Why the shared hero tags file is out of line (backend `shared_tags::Reason`). */
export type TagsReason =
  | { kind: 'game_updated' }
  | { kind: 'mod_removed'; mods: TagsNamedMod[] }
  | { kind: 'missing_or_changed' }
  | { kind: 'install_stopped'; mods: TagsNamedMod[] }
  /** The file still holds words or colors of mods Reset all to default took back (its write did not finish). */
  | { kind: 'taken_back'; mods: TagsNamedMod[] };
/** The check of the app's shared hero tags file (backend `shared_tags::check`). */
export interface TagsCheck {
  state: 'none' | 'in_line' | 'out_of_line' | 'switched_off' | 'unknown';
  reasons: TagsReason[];
  file: string | null;
  /** Per hero and mod, what the app's file holds from it: tag words, tag and icon colors, the name area (Rust `shared_tags::Held`). */
  holds: { model: string; hero: string; source: string; words?: boolean; colors?: boolean; area?: boolean }[];
  hidden: string[];
  /** Loaded files with a lower number that also carry the name's two style files while the app's file holds a name area:
   * the game reads their copy, so the name area does not show (Rust `TagsCheck::area_lost_to`). */
  area_lost_to?: string[];
  /** Loaded files of other makers with a lower number that also carry the game's hero text while the app's file holds tag
   * words: the game reads their copy, so those tag words do not show (Rust `TagsCheck::text_lost_to`). */
  text_lost_to?: string[];
  doubt: string | null;
  /** Loaded mods built by an earlier version of the app, which carry the hero text themselves
   * (their tag words are read back from it); `shows`: their words show in the game now. */
  older?: TagsOlderMod[];
  /** The one of `older` in front of the app's file with no number below it: only a new build of it
   * lets the file go in front (Rebuild cannot help). */
  build_again?: TagsOlderMod | null;
  /** A free number lies in front of every loaded file with the hero text, so the file can be written there. */
  room?: boolean;
  /** How many loaded mods of the app have tag words or colors in force (what Reset all to default takes back). */
  in_force?: number;
  /** The loaded mods whose tags and colors Reset all to default took back (they come back when installed again). */
  taken_back?: TagsTakenMod[];
}
/** Backend `shared_tags::TakenMod`: a taken-back mod and the project it was built from. */
export interface TagsTakenMod extends TagsNamedMod { project_id: string }
/** Backend `shared_tags::ResetDone`: how many mods were taken back now, and the line. */
export interface TagsResetDone { marked: number; line: string | null }
/** Backend `shared_tags::OlderMod`. */
export interface TagsOlderMod extends TagsNamedMod { file: string; shows: boolean }
/** The app's items file (backend `items_file`). A project named in a reason or a row. */
export interface ItemsNamedProject { project: string; name: string }
export type ItemsReason =
  | { kind: 'game_updated' }
  | { kind: 'mod_removed'; mods: ItemsNamedProject[] }
  | { kind: 'missing_or_changed' }
  | { kind: 'install_stopped'; mods: ItemsNamedProject[] };
/** One change of the list: the same change from several projects is one row naming them all. */
export interface ItemsListRow {
  kind: 'picture' | 'name';
  /** The picture's path or the item's token. */
  key: string;
  /** The written picture's SHA-256, or the new name. */
  value: string;
  projects: { project: string; name: string; found: boolean }[];
  shows: boolean;
  shown_by?: string | null;
}
export interface ItemsCounts { pictures: number; names: number; projects: number }
/** A loaded file that holds the same files as the items file (`older`: a mod of this app, its project). */
export interface ItemsHolder { file: string; older?: string | null; pictures: boolean; names: boolean }
export interface ItemsCheck {
  state: 'none' | 'in_line' | 'out_of_line' | 'switched_off' | 'unknown';
  reasons: ItemsReason[];
  file: string | null;
  holders: ItemsHolder[];
  doubt: string | null;
  room: boolean;
  rows: ItemsListRow[];
  counts: ItemsCounts;
}
/** A project's item rows against what is applied on this PC. */
export interface ItemsProjectState { applied: string[]; taken_back: string[]; not_applied: number; older_build?: string | null }
/** A project's map picture (Rust `deadlock_project::map_textures::MapTextureRow`). */
export interface MapTextureRow { picture: string; source?: string | null; fit?: MapFit; enabled?: boolean }
/** How the user's picture fills its frame (Rust `map_pictures::Fit`). */
export type MapFit = 'fill' | 'fit' | 'stretch';
/** The app's list of map pictures (Rust `map_pictures::Catalog`) with each sheet's state and the game's size. */
export interface MapPicturePlace { where_en: string; where_zh: string; count: number }
export interface MapPicture { id: string; label_en: string; label_zh: string; rect: [number, number, number, number]; turn?: number; mirror?: boolean; places: MapPicturePlace[]; notes: string[] }
export interface MapCompanion { input: string; texture: string; note_en: string; note_zh: string }
export interface MapSheet { texture: string; material: string; group: 'hideout' | 'match_map'; width: number; height: number; crc32: string; other_crc32?: string[]; companions: MapCompanion[]; pictures: MapPicture[] }
export type MapSheetState = { state: 'ready' } | { state: 'locked'; reason: string };
export interface MapPictureList { version: number; sheets: MapSheet[]; states: Record<string, MapSheetState>; sizes: Record<string, number> }
/** The app's map textures file (backend `map_textures_file`). */
export type MapReason =
  | { kind: 'game_updated'; sheets: string[] }
  | { kind: 'sheets_ready'; sheets: string[] }
  | { kind: 'mod_removed'; mods: ItemsNamedProject[] }
  | { kind: 'missing_or_changed' }
  | { kind: 'install_stopped'; mods: ItemsNamedProject[] };
/** One row of the list: one picture with one content and fit, naming every project that applied it. */
export interface MapListRow {
  picture: string; sha256: string; fit: MapFit; texture: string;
  projects: { project: string; name: string; found: boolean }[];
  shows: boolean; shown_by?: string | null;
  /** Why it cannot show (a sheet the game changed, a picture not in this version). */
  locked?: string | null;
}
export interface MapCounts { pictures: number; projects: number }
export interface MapSheetLine { texture: string; bytes: number; game_bytes: number; compressed: boolean; note?: string | null }
export interface MapCheck {
  state: 'none' | 'in_line' | 'out_of_line' | 'switched_off' | 'unknown';
  reasons: MapReason[];
  file: string | null;
  size: number;
  holders: { file: string }[];
  doubt: string | null;
  room: boolean;
  rows: MapListRow[];
  counts: MapCounts;
  sheets: MapSheetLine[];
}
export interface MapProjectState { applied: string[]; taken_back: string[]; not_applied: number }
export interface MapPack { path: string; size: number; sha256: string; entries: string[] }
/** Backend `items_package::PackKind`. */
export type ItemPackKind = 'pictures_and_names' | 'pictures_only';
export interface ModUpdateReport { path: string; file: string; updated: string[]; converted: string[]; backup: string }
export interface SetupStatus { files_found: Record<string,boolean>; model_status: string; model_files_found?: boolean; fields?: FieldCheck[] }
/** What went wrong and what to do (backend troubleshooting.rs). */
export interface ErrorHelp { cause: string; steps: string[]; action?: { label: string; page: string } | null }
/** An error's title and help in another interface language (backend troubleshooting.rs `Shown`);
 * a title the backend has no translation for is absent. */
export interface ErrorTranslation { message?: string; help?: ErrorHelp | null }
/** By interface language id ('zh-CN'), as the backend sends them beside the English. */
export type ErrorTranslations = Partial<Record<string, ErrorTranslation>>;
export interface TimingStep {
  id: string;
  parent_id: string | null;
  name: string;
  started_utc: string;
  finished_utc: string | null;
  status: StepStatus;
  inclusive_ns: number;
  exclusive_ns: number;
  error: string | null;
  reason: string | null;
}
export interface TimingEvent {
  sequence: number;
  event: 'started' | 'finished';
  step_id: string;
  parent_id: string | null;
  name: string;
  timestamp_utc: string;
  offset_ns: number;
  status: StepStatus;
  error: string | null;
  reason: string | null;
}
export interface TimingReport {
  schema_version: number;
  operation: string;
  run_id: string;
  started_utc: string;
  finished_utc: string | null;
  status: OperationStatus;
  total_ns: number;
  steps: TimingStep[];
  events: TimingEvent[];
}
/** Step timings → Run: one kept run of the open project (the last 10 runs a person started on it). */
export interface TimingRun { run_id: string; operation: string; started_utc: string; status: OperationStatus; total_ns: number }
export interface LogEntry {
  sequence: number;
  timestamp_utc: string;
  level: 'info' | 'warning' | 'error';
  message: string;
}
export interface MeshSummary {
  name: string;
  element: number;
  vertices: number;
  indexed_vertices: number;
  weight_values: number;
  joint_index_values: number;
  has_skin_weights: boolean;
  vertex_attributes: string[];
  /** The materials its faces use; absent in a report from an earlier version. */
  materials?: string[];
}
export interface ModelSummary {
  path: string;
  encoding: string;
  format: string;
  format_version: number;
  meshes: MeshSummary[];
  materials: string[];
  material_identities: { name: string; uuid: string; path: string }[];
  bones: string[];
  elements: number;
}
export interface AnalysisResult { summary: ModelSummary; timings: TimingReport }

/** What the installed game does with a model, from its hero definitions (m_strModelName). */
export type GameTarget = {state:'active';heroes:string[]}|{state:'pre_release';heroes:string[]}|{state:'unused';model:string}|{state:'ambiguous';models:string[]}|{state:'disabled';heroes:string[]};
/** What "Make a copy for another hero" carried over, did not carry and makes again. */
export interface CopyReport { carried: string[]; not_carried: string[]; remade: string[]; from_hero: string }
export interface HeroCopy { project: Project; report: CopyReport }
/** A list with how many of the game's files could not be read for it (0 or absent: whole). One that
 * is not whole is shown and not kept: the next asking reads it again. */
export type Counted<T> = T[] & { unread?: number };
export interface HeroRecord { name: string; path: string; likely_hero: boolean; hero?: string; game?: GameTarget }
export type AssetKind = 'icons' | 'animations' | 'effects' | 'audio';
export type PathKind = 'texture_directory' | 'texture' | 'physics' | 'garment' | 'icon' | 'animation' | 'effect' | 'audio' | 'prop' | 'variant_project' | 'weapon' | 'vector_picture';
export interface ResourceReplacement {
  enabled?: boolean; source?: string; target?: string; allow_shared?: boolean;
  original_sha256?: string; fit?: 'contain' | 'cover' | 'stretch';
  volume_percent?: number; audio_fit?: 'exact' | 'pad' | 'trim';
  /** Sounds only: the game plays nothing for `target`; the row has no source. */
  silence?: boolean;
  /** Sound edit (sounds with a file only; absent unless set): where in the file the
   * game's fixed length starts (s), volume in dB, fade in and fade out (s). */
  start_seconds?: number; volume_db?: number; fade_in_seconds?: number; fade_out_seconds?: number;
  /** A clip made from an animation (animation rows only; `source` is the .blend; absent unless set). */
  made?: import('./motion/makeTypes').MadeClip;
  /** A clip taken from another hero's clip (animation rows only; no `source`; never beside `made`; absent unless set). */
  taken?: import('./motion/takenTypes').TakenClip;
  [key: string]: JsonValue | undefined;
}
/** The saved keys of the two reference presets (Physics & preview → Preset, shown as "Reference hair and cloth" and
 * "Tuned Haze conversion"). Projects have always saved these words, so they stay as they are. */
export const REFERENCE_PRESET = 'tangtang_reference' as const;
export const TUNED_HAZE_PRESET = 'tangtang_r2' as const;
/** Whether a saved preset is one of the two reference presets (they move every kept group with their own tuning). */
export const isReferencePreset = (preset: string | null | undefined): boolean => preset === REFERENCE_PRESET || preset === TUNED_HAZE_PRESET;
export interface SecondaryMotionChoices { enabled?: boolean; preset?: 'automatic'|typeof TUNED_HAZE_PRESET|typeof REFERENCE_PRESET; roots?: string[]; profiles?: Record<string,'automatic'|'balanced'|'stiff'|'soft'>; part_kinds?:Record<string,'hair'|'streamer'|'tail'|'ear'|'cloth'|'long_skirt'|'sheet'|'accessory'|'breast'|'butt'|'charm'|'rigid'>; /** Fine-tuning per part type (hair, tail …): stiffness, damping, gravity, swing from -1 to 1, 0 = automatic. */tuning?:Record<string,Record<string,number>>;/** Start each moving part from the source rig's own MMD/VRM spring settings (preparation_options.physics_springs). */use_source_springs?:boolean;/** Bones left out of a part, by its root (named as in the model): each moves with the bone above it. Absent when none is left out. */left_out_bones?:Record<string,string[]>; [key:string]: JsonValue|undefined }
export type MotionTuning = Partial<Record<'stiffness'|'damping'|'gravity'|'swing', number>>;
/** A named set of fine-tuning values saved on this PC. */
export interface PhysicsPreset { name: string; tuning: Record<string, Record<string, number>> }
export interface PhysicsChoices { enabled?: boolean; source?: string; hero_path?: string; [key: string]: JsonValue | undefined }
export interface ClothingChoices { enabled?: boolean; mode?: 'weighted' | 'simulated'; source?: string; [key: string]: JsonValue | undefined }
export interface ClothSetupChoices { meshes?: string[]; attachment?: 'top' | 'bottom'; collision?: 'legs' | 'none'; [key: string]: JsonValue | undefined }
export interface AppearanceMaterial {
  enabled?: boolean; target?: string; color?: [number,number,number]; roughness?: number;
  metalness?: number; opacity?: number; emission?: number;
  /** Experimental color editor: hue shift in degrees (-180–180); saturation and brightness factors (0–2, 1 keeps the original). */
  hue?: number; saturation?: number; brightness?: number;
  /** Color ranges (at most 8, like a hero color's), applied to the base color before hue, saturation and brightness. */
  ranges?: HeroColorRange[];
  [key: string]: unknown;
}
/** Hero colors: one of the hero's own compiled game materials (target `.vmat_c`) recolored in place, without a replacement model. */
export interface HeroMaterial {
  enabled?: boolean; target?: string;
  /** Replaces the game's tint (0–1 per channel). */
  color?: [number,number,number];
  /** Factors (0–2, 1 keeps the game's value) of the material's own albedo saturation and brightness. */
  saturation?: number; brightness?: number;
  /** Also recolor the other game models that use this material. */
  allow_shared?: boolean; original_sha256?: string;
  /** Color ranges: recolor only the base-color pixels they select (a recolored copy of the texture). */
  ranges?: HeroColorRange[];
  [key: string]: unknown;
}
/** One color range of a hero color (`src/extras/heroColorRanges.ts`, Rust `color_ranges`): selects by
 * hue centre (0–360) and half width (0–180, 180 = every hue), saturation and brightness ranges (0–1)
 * and softness (0–1); changes by a hue shift (-180–180) and saturation and brightness factors (0–2). */
export interface HeroColorRange {
  enabled?: boolean; hue?: number; hue_width?: number;
  saturation_range?: [number, number]; brightness_range?: [number, number]; softness?: number;
  hue_shift?: number; saturation?: number; brightness?: number;
  /** Behind the color switches: a new hue (0–360) and saturation (0–1) instead of the shift, a
   * brightness lift (-1–1), and the spot of the one part it changes. Absent unless set. */
  set_hue?: number; set_saturation?: number; lift?: number; part?: { u: number; v: number };
  [key: string]: unknown;
}
export interface EquipmentMesh {
  target?: string; action?: 'keep' | 'hide' | 'replace'; sources?: string[]; include_lods?: boolean;
  [key: string]: JsonValue | undefined;
}
export interface PropChoices { enabled?: boolean; source?: string; bone?: string; translation?: [number,number,number]; rotation?: [number,number,number]; scale?: number; [key: string]: JsonValue | undefined }
export interface VariantChoices { enabled?: boolean; model?: string; project?: string; [key: string]: JsonValue | undefined }
export interface Customization {
  schema?: number; enabled?: boolean; model_enabled?: boolean; hero_path?: string;
  icons?: ResourceReplacement[]; animations?: ResourceReplacement[]; effects?: ResourceReplacement[]; audio?: ResourceReplacement[];
  /** Extras → Items: the game's item icons, the same for every hero (kept when the hero changes). */
  item_icons?: ResourceReplacement[];
  secondary_motion?: SecondaryMotionChoices; physics?: PhysicsChoices; clothing?: ClothingChoices; cloth_setup?: ClothSetupChoices;
  appearance?: { enabled?: boolean; materials?: AppearanceMaterial[]; [key: string]: unknown };
  equipment?: { enabled?: boolean; meshes?: EquipmentMesh[]; props?: PropChoices[]; variants?: VariantChoices[]; [key: string]: unknown };
  face?: { enabled?: boolean; mode?: string; weights?: Record<string,number>; [key: string]: unknown };
  /** Shown face layers; unset or false keeps a kind hidden. */
  face_layers?: { blush?: boolean; tears?: boolean; other?: boolean; [key: string]: unknown };
  hero_materials?: { enabled?: boolean; materials?: HeroMaterial[]; [key: string]: unknown };
  effect_edits?: import('./extras/effectTypes').EffectEditRow[];
  /** Extras → Objects: replaced ability objects (absent unless set; cleared when the hero changes). */
  ability_objects?: import('./extras/objectTypes').AbilityObjectRow[];
  /** Extras → Items: renamed shop items, the same for every hero (absent unless set; kept when the hero changes). */
  item_names?: import('./extras/itemNames').ItemNameRow[];
  /** Carry the hero's own model, so that its cloth keeps moving on the game's menu screens under a replaced menu
   * animation (absent unless set; dropped when the hero changes; read only by a project that keeps the hero's model). */
  menu_cloth_model?: boolean;
  /** The hero's tags on the select screen (absent unless set; emptied when the hero changes). */
  hero_tags?: import('./extras/heroTags').HeroTagRow[];
  /** The hero's name picture on the select screen (absent unless set; emptied when the hero changes). */
  name_pictures?: import('./extras/namePicture').NamePictureRow[];
  /** The colors of the hero's tags and ability icons on the select screen (absent unless set; emptied when the hero changes). */
  hero_colors?: HeroTagColors;
  /** The hero's name area on the select screen made larger or moved (absent unless set; emptied when the hero changes). */
  name_area?: import('./selectscreen/heroNameArea').NameAreaValues;
  /** The hero's reload prop: ONE choice (Rust `deadlock_project::reload_door`); absent = left out. */
  reload_door?: import('./build/reloadDoor').ReloadDoorChoice;
  /** Extras → Effects: the effects on a part of the hero turned on (Rust `deadlock_project::part_effects`);
   * absent = every one hidden with a replacement model, or every one shown when Mesh mapping keeps the hero's
   * part (then `{}` saves "all off"). Cleared when the hero changes. */
  part_effects?: { shown?: string[] };
  /** Extras → Map textures: pictures of the map itself (absent unless set; kept when the hero changes). */
  map_textures?: MapTextureRow[];
  [key: string]: unknown;
}
/** Backend `deadlock-project hero_colors::HeroColors`: each `#rrggbb` (saved in lower case), absent = the game's color. */
export interface HeroTagColors { tag_background?: string; tag_words?: string; ability_icons?: string }
