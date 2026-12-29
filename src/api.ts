import type { ComponentCatalog } from './components/AssetCatalog';
import type { ExtraPreviewRequest } from './extras/models';
import type { FitReport, MotionCatalog } from './motion/motionTypes';
import type { AmbientPart, EffectEdit, EffectPickRequest, EffectPreview, EffectTrees } from './extras/effectTypes';
import type { PlayerAnswer, PlayerControl, PlayerState, PlayerView } from './extras/effectPlayerTypes';
import type { PartBones } from './components/partBones';
import type { EarlierLegWay, PreparationAnalysis, PreparationOptions, PreparationResult, ResumedPreparation, ReviewIssue, Suggestions, Vec3, WeaponPreview } from './preparation/models';
import type { BuildResponse, InspectionResult, OriginalValidation, PrepareResult } from './build/models';
import type { HandoffCheck } from './build/handoffState';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { withoutTranslations } from './errorDetails';
import type { HeroCopy, SavedAs } from './models';
import type { ItemPackKind, ItemsCheck, ItemsCounts, ItemsListRow, ItemsProjectState } from './models';
import type { MapCheck, MapCounts, MapFit, MapPack, MapPictureList, MapProjectState } from './models';
import type { Capabilities, Counted, InstalledMod, ModUpdateReport, TagsCheck, TagsResetDone, ThemePreset, AnalysisResult, Autosave, ErrorHelp, ErrorTranslations, FieldCheck, HeroRecord, LogEntry, PathKind, PhysicsChoices, PhysicsPreset, Project, ProjectDocument, Settings, SessionRecovery, SetupStatus, SetupTest, StorageClearRequest, StorageClearResult, StorageReport, TimingReport, TimingRun } from './models';

export const isDesktop = () => isTauri();
/** An install: the installed file, and the line about the hero tags (the app's shared package) when there is one;
 * `items`: the line about the app's items file (only while it is switched on). */
export interface InstalledProject {path:string;tags:string|null;items?:string|null;maps?:string|null}
export interface ToolLogFile {path:string;bytes:number;kind:string}
/** `name_trace::NamePictureSource`: the SVG a name picture row names, and for a traced PNG its sizes. */
export interface NamePictureSource {source:string;traced:boolean;size?:[number,number];shrunk_from?:[number,number]}
export interface WeaponModel {path:string;target:string;label:string;hero:string;supported:boolean;requires_model_project:boolean;kind?:string}
export interface ToolLogPage {text:string;next_offset:number;eof:boolean}
/** A list the backend sends as `{rows, unread}` (Rust `unread::Listed`), as the array itself with the number on it. */
const counted = <T>(command:string,args:Record<string,unknown>):Promise<Counted<T>> => invoke<{rows:T[];unread:number}>(command,args).then(({rows,unread}) => Object.assign(rows,{unread}));
let imageQueue:Promise<unknown>=Promise.resolve();
export interface VpkSlots {configured_slot:number;configured_slot_occupied:boolean;configured_slot_own_install?:boolean;available_slot:number|null;occupied_slots:number[];previous_outputs:number[];scanned_folders:string[]}
export const api = {
  previewImage: (path:string,maxDimension=1024) => {const result=imageQueue.then(()=>invoke<ArrayBuffer>('preview_image',{path,maxDimension}));imageQueue=result.catch(()=>undefined);return result;},
  /** Size and modification time of each image (null where preview_image could not read it), or of each model file with "prop": tells which changed. */
  fileStamps: (paths:string[], kind?:'prop') => invoke<({len:number;modified_ms:number}|null)[]>('file_stamps',{paths,kind}),
  previewSource: (path:string) => invoke<ArrayBuffer>('preview_source',{path}),
  chooseFreeSlot: (project:Project) => invoke<{slot:number;filename:string;occupied_slots:number[];previous_outputs:number[];scanned_folders:string[]}>('choose_free_vpk_slot',{project}),
  /** Scan the game's addons folder and the project's output folder for VPK slots (fresh every call). */
  vpkSlots: (project:Project) => invoke<VpkSlots>('get_vpk_slots',{project}),
  /** Save the theme in settings.json at once and switch the window icon to its D (`icon`: original, violet or mint). */
  setTheme: (theme:string,icon?:string) => invoke<Settings>('set_theme',{theme,icon}),
  /** Save the custom themes (Settings → Appearance → Customize) in settings.json at once. */
  saveThemePresets: (presets:ThemePreset[]) => invoke<Settings>('save_theme_presets',{presets}),
  openOutput: (project:Project) => invoke<string>('open_output_folder',{project}),
  discoverComponents: (project:Project) => invoke<ComponentCatalog>('discover_components',{project}),
  discoverExtras: (project:Project) => invoke<ComponentCatalog>('discover_extras',{project}),
  /** Whether lists with `unread` above zero can be read more fully now (asked when a tab is opened; no lease). */
  extrasReadable: (project:Project) => invoke<boolean>('extras_readable',{project}),
  previewExtra: (request:ExtraPreviewRequest) => invoke<ArrayBuffer>('preview_extra',{request}),
  /** Settings → App volume's test sound: one of Mina's voice lines from the game archive in Settings, as `previewExtra` gives a game sound (`audio/wav`). No lease, no project or Extras catalog needed; refused without a game archive. */
  appVolumeSample: () => invoke<ArrayBuffer>('app_volume_sample'),
  /** Extras → Sounds editor: a replacement row rendered exactly as the build writes it (WAV body) with waveform peaks of the file, the result and the game's sound (`src/extras/soundEdit.ts`). No lease; the newest call wins (older ones fail with `superseded`). Needs `discoverExtras` first. */
  soundEditPreview: (request:import('./extras/soundEdit').SoundEditRequest) => invoke<ArrayBuffer>('sound_edit_preview',{request}),
  /** The game's items for Extras → Items, read when that tab opens and kept per game archive; `reload` reads them again. Pictures come from `previewExtra` with kind `items`. */
  itemCatalog: (reload = false) => invoke<import('./extras/itemCatalog').ItemCatalog>('item_catalog',{reload}),
  /** Extras → Items, renamed items: the game's item names (token → English name), the languages a build writes, and each saved row's state (`src/extras/itemNames.ts`). No lease; kept per game names folder. */
  itemNamesState: (rows: import('./extras/itemNames').ItemNameRow[]) => invoke<import('./extras/itemNames').ItemNamesState>('item_names_state',{rows}),
  /** The hero's tags on the select screen for the hero whose model is `hero` (the project's `original_model`): whether they can be set and why not, the game's English tags (placeholders), the languages a build writes and the limits (`src/extras/heroTags.ts`). No lease; kept per game archive, hero and text folder. */
  heroTagsState: (hero: string) => invoke<import('./extras/heroTags').HeroTagsState>('hero_tags_state',{hero}),
  heroColorsState: (hero: string, project: string) => invoke<import('./selectscreen/heroTagColors').HeroColorsState>('hero_colors_state',{hero,project}),
  /** The hero's name area for project project: whether this version applies it, the game's area, the limits and another mod's area that shows (src/selectscreen/nameArea.ts). No lease. */
  nameAreaState: (hero: string, project: string) => invoke<import('./selectscreen/heroNameArea').NameAreaState>('name_area_state',{hero,project}),
  /** Hero and item names as the game writes them in an interface language (`src/i18n/gameNames.ts`), for display only. Lease-free and never an error: English, an unknown language or a game that is not set up give empty maps. Never called while the interface is English. */
  gameNames: (language: string) => invoke<import('./i18n/gameNames').GameNames>('game_names',{language}),
  /** Extras → Objects: the hero's ability objects (`src/extras/objectTypes.ts`), read when the page opens and kept per game archive and hero; no lease. `reload` reads them again. */
  abilityObjectCatalog: (project:Project, reload = false) => invoke<import('./extras/objectTypes').ObjectCatalog>('ability_object_catalog',{project,reload}),
  /** Prepares the user's file for one offered ability object (stages it and runs Blender; takes the operation lease). A current preparation of the same file is reused at once. */
  prepareAbilityObject: (project:Project, target:string, source:string) => invoke<import('./extras/objectTypes').PreparedObject>('prepare_ability_object',{project,target,source}),
  prepareReloadDoor: (project:Project, source:string) => invoke<import('./extras/objectTypes').PreparedObject>('prepare_reload_door',{project,source}),
  /** The fit view: `[u32 header length][{mime_type, details: ObjectFitView}][data]` with the game object's meshes and (with `source`) the user's prepared preview mesh as preview packets in the game object's frame, plus the fit's transform. The first call per game object decompiles it (operation lease); later calls take no lease. */
  abilityObjectFit: (project:Project, target:string, source:string|null, fit:import('./extras/objectTypes').ObjectFit) => invoke<ArrayBuffer>('ability_object_fit',{project,target,source,fit}),
  abilityObjectMotion: (project:Project, target:string, clip:string|null) => invoke<ArrayBuffer>('ability_object_motion',{project,target,clip}),
  /** For a page that opens: whether Analyze and a build take what was prepared or made for each saved ability object and each clip made from an animation. Files only, no lease. An error (no workspace yet) tells nothing about the rows. */
  rowStates: (project:Project) => invoke<import('./rowStates').RowStates>('row_states',{project}),
  /** The game's own hero as a preview packet (`src/preview/packet.ts`) for Extras → Colors: LOD 0 meshes without skin, bones or vertex colours; each mesh adds `target` (its Colors row's `.vmat_c` or null), `node`, `body_group`, `default_hidden`, `hidden_reason` and `weapon` (true only for parts of the hero's weapon); the metadata adds `material_groups`, `rows_without_mesh` and `materials_without_row`. Needs `discoverExtras` first. */
  heroScene: (project:Project) => invoke<ArrayBuffer>('hero_scene',{project}),
  /** The prepared replacement model (`project.dmx`) for Extras → Colors: the ordinary preview packet, with `weapon: true` on the meshes of the fitted gun the preparation receipt names. */
  replacementColorScene: (project:Project) => invoke<ArrayBuffer>('replacement_color_scene',{project}),
  /** The hero's effect trees for Extras → Effects (groups, parts, color strips, palette, main color, "Also used by"). Needs `discoverExtras` first; takes the operation lease and is slow only the first time per loaded catalog. */
  effectTrees: (project:Project) => invoke<EffectTrees>('effect_trees',{project}),
  /** The parts of the hero's ambient effects that hang from hero parts the replacement model removes (no lease, never decompiles; empty when it cannot tell). Needs `discoverExtras` first. */
  ambientEffects: (project:Project) => invoke<AmbientPart[]>('ambient_effects',{project}),
  /** One effect before and after an edit (fast, no lease; call while a slider moves). `main`: the main color the user chose (the answer's `main` and a pick use it). With `pick`, the edit's hue, saturation and brightness become the shift that maps the main color (`pick.main`, else `main`, else the detected one) onto `pick.color`. Needs `effectTrees` first. */
  effectPreview: (project:Project,target:string,edit:EffectEdit,pick?:EffectPickRequest|null,main?:[number,number,number]|null) => invoke<EffectPreview>('effect_preview',{project,target,edit,pick:pick??null,main:main??null}),
  /** Extras → Effects player: plays `target` with the page's current edit (saved or not); starts the helper when needed. Never takes the operation lease. */
  effectPlayerPlay: (project:Project,target:string,edit:EffectEdit,view:PlayerView|null) => invoke<PlayerAnswer>('effect_player_play',{project,target,edit,view}),
  /** Updates "yours" while the user edits (the newest call wins; older ones answer `superseded`). */
  effectPlayerEdit: (project:Project,target:string,edit:EffectEdit) => invoke<PlayerAnswer>('effect_player_edit',{project,target,edit}),
  effectPlayerControl: (control:PlayerControl) => invoke<PlayerAnswer>('effect_player_control',{control}),
  effectPlayerStop: () => invoke<void>('effect_player_stop'),
  effectPlayerState: () => invoke<PlayerState>('effect_player_state'),
  /** The newest frame after `after` as raw bytes (`effectPlayerTypes.parseFrame`); an empty buffer when none came within `waitMs`. */
  effectPlayerFrame: (after:number,waitMs=500) => invoke<ArrayBuffer>('effect_player_frame',{after,waitMs}),
  toolLogs: () => invoke<ToolLogFile[]>('list_tool_logs'),
  toolLog: (path:string,offset=0,limit=65536) => invoke<ToolLogPage>('read_tool_log',{path,offset,limit}),
  buildProject: (project:Project,overwriteOutput=false,overwriteInstall=false,projectPath:string|null=null) => invoke<BuildResponse&{tags?:string|null;items?:string|null;maps?:string|null}>('build_project',{project,overwriteOutput,overwriteInstall,projectPath}),
  installProject: (project:Project,path:string,overwrite=false) => invoke<InstalledProject>('install_project',{project,path,overwrite}),
  preparationInspect: (project:Project,source:string,rotation:Vec3) => invoke<PreparationAnalysis>('preparation_inspect',{project,source,rotation}),
  preparationSuggest: (analysis:PreparationAnalysis,options:PreparationOptions) => invoke<Suggestions>('preparation_suggest',{analysis,options}),
  preparationSaveMappingPreset: (analysis:PreparationAnalysis,options:PreparationOptions) => invoke<void>('preparation_save_mapping_preset',{analysis,options}),
  /** A project prepared with another Feet on the floor way than a new preparation would use, or null (`earlierVersion.ts`). */
  preparationEarlierLegWay: (project:Project) => invoke<EarlierLegWay|null>('preparation_earlier_leg_way',{project}),
  /** Whether Build's check of the saved model would pass now, and the error it would stop with. Reads only; never waits for a running operation. */
  preparationHandoffCheck: (project:Project) => invoke<HandoffCheck>('preparation_handoff_check',{project}),
  /** `correction`: the review before a corrected scene is exported (Rust `service::correction_review_issues`). */
  preparationReview: (project:Project,analysis:PreparationAnalysis,options:PreparationOptions,correction?:boolean) => invoke<ReviewIssue[]>('preparation_review',correction?{project,analysis,options,correction}:{project,analysis,options}),
  preparationWeaponPreview: (project:Project,analysis:PreparationAnalysis,options:PreparationOptions) => invoke<WeaponPreview>('preparation_weapon_preview',{project,analysis,options}),
  discoverWeaponModels: (project:Project) => invoke<WeaponModel[]>('discover_weapon_models',{project}),
  preparationConvert: (project:Project,analysis:PreparationAnalysis,options:PreparationOptions,correction=false,correctionBlend?:string) => invoke<PreparationResult>('preparation_convert',{project,analysis,options,correction,correctionBlend}),
  preparationAccept: (project:Project,result:PreparationResult) => invoke<Project>('preparation_accept',{project,result}),
  preparationResume: (project:Project) => invoke<ResumedPreparation>('preparation_resume',{project}),
  /** The bones of each kept moving part, read from the saved preparation (empty when it cannot be read). */
  movingPartBones: (project:Project) => invoke<PartBones[]>('moving_part_bones',{project}),
  /** Whether the prepared model's check found a chest pair (none: not prepared, or not readable). */
  chestPairFound: (project:Project) => invoke<boolean|null>('chest_pair_found',{project}),
  /** Whether that chest pair would move with Breast motion on (none: not prepared, or not readable). */
  chestPairMoves: (project:Project) => invoke<boolean|null>('chest_pair_moves',{project}),
  preparationOpenBlend: (project:Project) => invoke<void>('preparation_open_blend',{project}),
  outfitSave: (project:Project,path:string,name:string) => invoke<void>('outfit_save',{project,path,name}),
  outfitLoad: (project:Project,path:string) => invoke<Project>('outfit_load',{project,path}),
  inspectProject: (project: Project) => invoke<InspectionResult>('inspect_project', { project }),
  prepareProject: (project: Project, offline:boolean) => invoke<PrepareResult>('prepare_project', { project, offline }),
  validateOriginal: (project: Project, compile:boolean) => invoke<OriginalValidation>('validate_original', { project, compile }),
  analyzeMaterials: (project: Project) => invoke<Project>('analyze_materials', { project }),
  importSourcePackage: (path: string, project: Project) => invoke<Project>('import_source_package', { path, project }),
  detectSettings: (settings: Settings, extraRoots: string[] = []) => invoke<Settings>('detect_settings', { settings, extraRoots }),
  setupStatus: (settings: Settings) => invoke<SetupStatus>('get_setup_status', { settings }),
  /** What this build includes; the Physics page hides the reference presets when they are not compiled in. */
  capabilities: () => invoke<Capabilities>('get_capabilities'),
  /** Every VPK in the game's addons folder with the state of its hero models (game update of October 16, 2026). */
  scanInstalledMods: () => invoke<InstalledMod[]>('scan_installed_mods'),
  /** Rewrite the hero models of these installed VPKs to the game's current attachment convention (backups kept). */
  updateInstalledMods: (paths: string[]) => invoke<ModUpdateReport[]>('update_installed_mods', { paths }),
  /** Keep a label for the installed VPK with this content identity (app state only; empty removes it). */
  setInstalledModLabel: (identity: string, file: string, label: string) => invoke<string | null>('set_installed_mod_label', { identity, file, label }),
  /** Whether the app's shared hero tags file is in line with the installed mods (reads only, no operation lease). */
  checkHeroTags: () => invoke<TagsCheck>('check_hero_tags'),
  /** Rebuild the shared hero tags file now (an operation); the line about it, or null when nothing was done. */
  rebuildHeroTags: () => invoke<string | null>('rebuild_hero_tags'),
  resetHeroTags: () => invoke<TagsResetDone>('reset_hero_tags'),
  /** The app's items file (only while it is switched on): its check with the list (reads only, no lease). */
  checkItemsFile: () => invoke<ItemsCheck>('check_items_file'),
  /** Write the items file again from the applied changes and the game's current names (an operation); its line. */
  rewriteItemsFile: () => invoke<string | null>('rewrite_items_file'),
  /** Apply a project's item changes (and the taken-back ones `again` names) on this PC (an operation); its line. */
  applyProjectItems: (project: Project, again: string[] = []) => invoke<string | null>('apply_project_items', { project, projectPath: null, again }),
  /** A project's item rows against what is applied on this PC (reads only). */
  projectItemsState: (project: Project) => invoke<ItemsProjectState>('project_items_state', { project }),
  /** "Back to the game's own" for one row of the list, for every project it names (an operation); its line. */
  takeBackItem: (projects: string[], kind: ItemsListRow['kind'], key: string) => invoke<string | null>('take_back_item', { projects, kind, key }),
  /** How many item changes are applied (Reset all to default's second warning). */
  itemsCounts: () => invoke<ItemsCounts>('items_counts'),
  /** Reset all to default (an operation): what was taken back, and the line. */
  resetItems: () => invoke<[ItemsCounts, string | null]>('reset_items'),
  /** Make an item pack at `dest` (an operation): the pack and the lines about what was left out. */
  makeItemPack: (dest: string, kind: ItemPackKind) => invoke<[{ path: string; size: number; entries: string[] }, string[]]>('make_item_pack', { dest, kind }),
  /** The app's map textures file (only while map textures are switched on): its check with the list (reads only, no lease). */
  checkMapTexturesFile: () => invoke<MapCheck>('check_map_textures_file'),
  /** Write the map textures file again from the applied changes and the game as it is now (an operation); its line. */
  rewriteMapTexturesFile: () => invoke<string | null>('rewrite_map_textures_file'),
  /** Apply a project's map texture changes (and the taken-back ones `again` names) on this PC (an operation); its line. */
  applyProjectMapTextures: (project: Project, again: string[] = []) => invoke<string | null>('apply_project_map_textures', { project, projectPath: null, again }),
  /** A project's map rows against what is applied on this PC (reads only). */
  projectMapTexturesState: (project: Project) => invoke<MapProjectState>('project_map_textures_state', { project }),
  /** "Use the game's own" for one row of the list, for every project it names (an operation); its line. */
  takeBackMapTexture: (projects: string[], picture: string) => invoke<string | null>('take_back_map_texture', { projects, picture }),
  /** How many map texture changes are applied (Reset all to default's second question). */
  mapTexturesCounts: () => invoke<MapCounts>('map_textures_counts'),
  /** Reset all to default (an operation): what was taken back, and the line. */
  resetMapTextures: () => invoke<[MapCounts, string | null]>('reset_map_textures'),
  /** Make a map texture pack at `dest` (an operation). */
  makeMapTexturePack: (dest: string) => invoke<MapPack>('make_map_texture_pack', { dest }),
  /** The app's list of map pictures with each sheet's state and the game's size per sheet (no lease; kept per game archive). */
  mapPictureList: (reload = false) => invoke<MapPictureList>('map_picture_list', { reload }),
  /** One entry's game picture, or with `source` the user's picture as it fills that frame (PNG; no lease). */
  mapPicturePreview: (id: string, source: string | null, fit: MapFit, maxDimension = 256) => invoke<ArrayBuffer>('map_picture_preview', { id, source, fit, maxDimension }),
  /** Every game picture of one sheet in one answer (no lease): per picture id length, id, PNG length, PNG (u32 little-endian). */
  mapSheetThumbnails: (texture: string, maxDimension = 64) => invoke<ArrayBuffer>('map_sheet_thumbnails', { texture, maxDimension }),
  /** The width and height of the user's picture (no lease). */
  mapSourceSize: (source: string) => invoke<[number, number]>('map_source_size', { source }),
  /** Reset all to default…: one session-log line per question asked and answered (fixed words only). */
  logResetQuestion: (file: 'items' | 'map' | 'tags', question: 'first' | 'second', event: 'asked' | 'yes' | 'no' | 'not_shown') => invoke<void>('log_reset_question', { file, question, event }),
  /** Open the game's addons folder, or show one of its files selected in Explorer. */
  showInstalledMod:(path?: string) => invoke<void>('show_installed_mod', { path: path ?? null }),
  /** Show a saved project file this app knows, selected in Explorer. */
  showProjectFile: (path: string) => invoke<void>('show_project_file', { path }),
  checkSettingFields: (settings: Settings) => invoke<FieldCheck[]>('check_setting_fields', { settings }),
  heroProportions: (path: string) => invoke<HeroProportions | null>('hero_proportions', { path }),
  /** Warnings before Build; the running game is named only for a build that installs its VPK. */
  prebuildWarnings: (installs:boolean) => invoke<string[]>('prebuild_warnings',{installs}),
  operationDurations: () => invoke<Record<string, number>>('operation_durations'),
  fixSettingFields: (settings: Settings) => invoke<Settings>('fix_setting_fields', { settings }),
  /** Autosave and recovery (plain file writes; never blocks other work). */
  autosaveProject: (document: ProjectDocument) => invoke<Autosave>('autosave_project', { document }),
  clearAutosaves: (id: string) => invoke<void>('clear_autosaves', { id }),
  sessionRecovery: () => invoke<SessionRecovery>('session_recovery'),
  dismissRecovery: () => invoke<void>('dismiss_recovery'),
  restoreAutosave: (id: string, file: string) => invoke<ProjectDocument>('restore_autosave', { id, file }),
  /** Saved physics presets (fine-tuning per part type, on this PC). */
  physicsPresets: () => invoke<PhysicsPreset[]>('physics_presets'),
  savePhysicsPreset: (name: string, tuning: Record<string, Record<string, number>>) => invoke<PhysicsPreset[]>('save_physics_preset', { name, tuning }),
  deletePhysicsPreset: (name: string) => invoke<PhysicsPreset[]>('delete_physics_preset', { name }),
  /** Compiles one test material and asks the model compiler for its format (about 10 seconds). */
  testSetup: (settings: Settings) => invoke<SetupTest>('test_setup', { settings }),
  /** Movement preview packet: prepared skeleton and the hero's stand, run and jump clips. */
  motionPreview: (project: Project) => invoke<ArrayBuffer>('motion_preview', { project }),
  /** The movement preview's cloth packet the last Analyze wrote for this proxy (JSON text, `src/preview/clothPacket.ts`), or null when there is none (an older Analyze, a preset, another mode). Reads one file; no operation lease. */
  previewCloth: (project: Project, proxySha256: string) => invoke<string | null>('preview_cloth', { project, proxySha256 }),
  /** Motion page: the hero's clips (lease-free, kept per game archive and hero). */
  motionCatalog: (project: Project, reload = false) => invoke<MotionCatalog>('motion_catalog', { project, reload }),
  /** Motion page: whether a replacement file fits the hero's clip, as the build's checks (read-only, no lease). */
  clipFit: (project: Project, target: string, source: string) => invoke<FitReport>('clip_fit', { project, target, source }),
  /** Motion page: one clip on the prepared character (`which` game, or yours with `source`), binary. */
  clipPreview: (project: Project, target: string, which: 'game' | 'yours', source?: string) => invoke<ArrayBuffer>('clip_preview', { project, target, which, source: source ?? null }),
  /** Motion → Make it from my animation: whether this clip can be made from an animation and whether the prepared model can be used (read-only, no lease). */
  madeClipCheck: (project: Project, target: string) => invoke<import('./motion/makeTypes').MadeClipCheck>('made_clip_check', { project, target }),
  /** The actions of a Blender file and whether its skeleton is the prepared one (runs Blender; operation lease). */
  madeClipActions: (project: Project, source: string) => invoke<import('./motion/makeTypes').ActionList>('made_clip_actions', { project, source }),
  /** Samples the row's action in Blender (operation lease; reused while the file, action, mode and prepared model are unchanged) and makes the clip once as the build does. `row` is the animation row with `made`. */
  makeClip: (project: Project, target: string, row: import('./models').ResourceReplacement) => invoke<import('./motion/makeTypes').MadeClipAnswer>('make_clip', { project, target, row }),
  /** The report of the clip a row makes (no Blender, no lease; the newest request wins, an older one fails with MADE_SUPERSEDED). */
  madeClipReport: (project: Project, target: string, row: import('./models').ResourceReplacement) => invoke<import('./motion/makeTypes').MadeReport>('made_clip_report', { project, target, row }),
  /** The clip a row makes, played on the prepared character: the same binary packet as `clipPreview` (`which` "made"). No Blender, no lease; newest wins. */
  madeClipPreview: (project: Project, target: string, row: import('./models').ResourceReplacement) => invoke<ArrayBuffer>('made_clip_preview', { project, target, row }),
  /** Motion → Take it from another hero's animation: every roster hero but this one, each with whether its body can be carried onto this hero (lease-free, kept per game archive). */
  takenClipHeroes: (project: Project) => counted<import('./motion/takenTypes').SourceHero>('taken_clip_heroes', { project }),
  /** Whether this hero's clip `target` can be taken from another hero at all: `refusal` is the engine's sentence when it cannot (a layer, or a clip stored in a form the app does not write). Lease-free. */
  takenClipCheck: (project: Project, target: string) => invoke<import('./motion/takenTypes').TakenClipCheck>('taken_clip_check', { project, target }),
  /** The other hero's clips for this hero's clip `target` (same name first, then group and direction) and the set it belongs to (lease-free). `hero` is the other hero's model path. */
  takenClipSources: (project: Project, target: string, hero: string) => invoke<import('./motion/takenTypes').TakenSources>('taken_clip_sources', { project, target, hero }),
  /** The report of the clip a taken row makes, as the build makes it (no lease; the newest request wins, an older one fails with TAKEN_SUPERSEDED). `row` is the animation row with `taken`. */
  takenClipReport: (project: Project, target: string, row: import('./models').ResourceReplacement) => invoke<import('./motion/takenTypes').TakenReport>('taken_clip_report', { project, target, row }),
  /** The clip a taken row makes, played on the prepared character: the same binary packet as `madeClipPreview` (`which` "taken"). No lease; newest wins. */
  takenClipPreview: (project: Project, target: string, row: import('./models').ResourceReplacement) => invoke<ArrayBuffer>('taken_clip_preview', { project, target, row }),
  preview: (path: string) => invoke<ArrayBuffer>('preview_dmx', { path }),
  heroes: (allModels = false) => counted<HeroRecord>('get_heroes', { allModels }),
  selectHero: (project: Project, path: string) => invoke<Project>('select_hero', { project, path }),
  /** Make a copy for another hero: a new, unsaved project (`deadlock_project::hero_copy`). */
  copyProjectForHero: (project: Project, path: string) => invoke<HeroCopy>('copy_project_for_hero', { project, path }),
  includedPhysics: (heroPath: string) => invoke<PhysicsChoices>('included_physics', { heroPath }),
  validateAssetPath: (path: string, kind: PathKind) => invoke<string>('validate_asset_path', { path, kind }),
  /** For each path, whether nothing is there now (`src/extras/goneFiles.ts`): false for a file that is there, whatever its ending, and for one that cannot be read. No lease. */
  filesGone: (paths: string[]) => invoke<boolean[]>('files_gone', { paths }),
  /** The SVG a name picture row names for a chosen file: an SVG as it is; a PNG traced once into an SVG the app keeps (takes the lease, waiting its turn). */
  namePictureSource: (path: string) => invoke<NamePictureSource>('name_picture_source', { path }),
  settings: () => invoke<Settings>('get_settings'),
  saveSettings: (settings: Settings) => invoke<void>('save_settings', { settings }),
  newProject: () => invoke<ProjectDocument>('new_project'),
  openProject: (path: string) => invoke<ProjectDocument>('open_project', { path }),
  saveProject: (path: string, project: Project) => invoke<ProjectDocument>('save_project', { path, project }),
  /** Save as…: `current` is the project's own file; to another file a copy with its own id is saved (prepared again). */
  saveProjectAs: (path: string, project: Project, current: string | null) => invoke<SavedAs>('save_project_as', { path, project, current }),
  analyze: (path: string) => invoke<AnalysisResult>('analyze_dmx', { path }),
  cancel: () => invoke<void>('cancel_operation'),
  latestTimings: () => invoke<TimingReport | null>('get_timing_report'),
  timings: (path: string) => invoke<TimingReport>('read_timing_report', { path }),
  /** Step timings → Run: the open project, whose runs the back end keeps from now on. */
  timingProject: (project: string | null) => invoke<void>('set_timing_project', { project }),
  /** The kept runs of a project, newest first. */
  timingRuns: (project: string) => invoke<TimingRun[]>('get_timing_runs', { project }),
  /** The saved report of a kept run. */
  timingRun: (runId: string) => invoke<TimingReport>('read_timing_run', { runId }),
  logs: () => invoke<LogEntry[]>('get_log_entries'),
  logText: () => invoke<string>('get_log_text'),
  /** Writes the error of a page or a bar that stopped into the session log, as an error. */
  logPageError: (message: string) => invoke<void>('log_page_error', { message }),
  saveLog: (path: string) => invoke<void>('save_log', { path }),
  storageReport: (project: Project | null) => invoke<StorageReport>('storage_report', { project }),
  storageClear: (request: StorageClearRequest, project: Project | null) => invoke<{result: StorageClearResult; report: StorageReport | null}>('storage_clear', { request, project }),
  /** The names of the other known projects that link this project file (`projectFile` is the project that asks). */
  projectLinkedBy: (file: string, projectFile: string) => invoke<string[]>('project_linked_by', { file, projectFile }),
  storageFindProjects: (folder: string) => invoke<number>('storage_find_projects', { folder }),
};

/** Arm and leg lengths of a hero as shares of its pelvis-to-head length (backend hero_fit.rs). */
export interface HeroProportions { extremes: ('arms'|'legs')[]; arm_left: number; arm_right: number; legs: number }
/** Hide the Windows user name in text people copy for support (C:\Users\name becomes C:\Users\<you>). */
export function scrubUser(text: string): string {
  return text.replace(/([A-Za-z]:[\\/]+Users[\\/]+)(?!<you>)[^\\/\s"':;,]+/gi, '$1<you>');
}
/** The troubleshooting help the backend attached to an error, if any. */
export function errorHelp(error: unknown): ErrorHelp | null {
  if (typeof error !== 'object' || error === null || !('help' in error)) return null;
  const help = (error as {help?: unknown}).help;
  return help && typeof help === 'object' && Array.isArray((help as ErrorHelp).steps) ? help as ErrorHelp : null;
}
/** The error's title and help in the other interface languages, as the backend sent them
 * beside the English (`translations`, by language id), if any. */
export function errorTranslations(error: unknown): ErrorTranslations | undefined {
  if (typeof error !== 'object' || error === null || !('translations' in error)) return undefined;
  const translations = (error as {translations?: unknown}).translations;
  return translations && typeof translations === 'object' ? translations as ErrorTranslations : undefined;
}
export { withoutTranslations };
export function errorText(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === 'string') return error;
  return JSON.stringify(withoutTranslations(error), null, 2) ?? 'Unknown error';
}
export function basename(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
}
