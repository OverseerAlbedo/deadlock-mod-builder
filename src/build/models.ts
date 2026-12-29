import type { Material, ModelSummary, Project } from '../models';
/** One of the hero's own separable pieces of a render node (Rust deadlock-model Piece): a weapon built into the body mesh is kept by default; a weapon the user's fitted gun stands in for (gun_replaced) is not; a piece held in a hand (held) is kept by default, a fitted gun or not. */
export interface HeroPiece { id: string; label: string; vertices: number; faces: number; materials: string[]; weapon?: boolean; gun_replaced?: boolean; held?: boolean; on_body?: boolean }
/** A prop the hero shows only at a reload (Doorman's little door): the render nodes (every detail
 * level) and the hero's own pieces of other nodes that Mesh mapping's choice sets (Rust
 * `reload_doors::Offer`). */
export interface ReloadDoorOffer { nodes: string[]; pieces: {node: string; id: string}[]; /** Your own object may be chosen (Rust `RELOAD_DOOR_SWAP`); absent while off. */ swap?: boolean }
/** A separate part of one of your meshes (Rust `own_parts::OwnPart`): pieces not connected to the
 * mesh's main body, grouped by the bone that holds them or by their own materials nearby. `id` is its
 * materials' names (stable from one Analyze to the next); `materials` the most used first. */
export interface OwnPart { id: string; materials: string[]; pieces: number; faces: number; vertices: number }
export interface InspectionReport {
  /** The separate parts of your meshes (mesh name to its parts, largest first); absent when there are none. */
  own_parts?: Record<string, OwnPart[]>;
  /** The reload prop's offer; absent while the app keeps that choice switched off. */
  reload_door?: ReloadDoorOffer;
  /** The movement preview's moving parts, also while mesh mapping is still open. */
  motion_preview_nodes?: {bone:string;root:string;kind:string;goal:number;drag:number;gravity:number;travel:number;max_travel?:number}[];
  /** Each moving bone's travel (inches) before the body shortened it, only where it did (the Fine-tune note on limits). */
  motion_travel_before_body?: Record<string,number>;
  /** Kept moving parts (source roots) the prepared model hangs from another hero bone than this version would: Prepare model again moves them. */
  moving_parts_prepared_earlier?: string[];
  /** Meshes left out of the build that carry the kept moving-part bones: automatic motion waits for Mesh mapping. */
  secondary_meshes_left_out?: string[];
  /** The meshes of the attached props; absent when there are none. */
  attached_props?: string[];
  /** Meshes of attached props that no part of the hero shows: the build refuses them until Mesh mapping shows them. */
  attached_props_left_out?: string[];
  /** Generated materials that face inward (the share of corners whose stored normal opposes the polygon): built without the outline. */
  inward_materials?: Record<string,number>;
  secondary_motion?: {preset:string;source_sha256:string;proxy_sha256:string;groups:{source_root:string;root:string;anchor:string;bones:string[];weighted_bones:string[]}[];proxy_positions:number;parts?:{root:string;kind:string;reason:string;roll_locked:boolean;review_recommended:boolean}[];/** Each moving bone's motion values before Fine-tune, for the movement preview. */preview_nodes?:{bone:string;root:string;kind:string;goal:number;drag:number;gravity:number;travel:number;max_travel?:number}[];hair_motion?:{policy:string;shared_profile_groups:string[];custom_profile_groups:string[];review_groups:string[];length_adjusted_groups?:{root:string;strand_length_inches:number;short_hair_limit_inches:number;goal_strength_multiplier:number;scale_reference:string}[];jump_protected_groups?:{root:string;anchor:string;stretch_tethers:boolean}[]};long_skirt?:{policy:string;groups:{root:string}[];links:{bones:[string,string];supporting_render_triangles:number}[];stretch_tethers:boolean;body_collisions_authored:boolean;stability?:{bones:string[];hinges:[string,string,string][];seams?:[string,string][]}};reused_accepted_reference?:boolean}|null;
  project: string; hero_root: string; needs_review: boolean; warnings: string[];
  model: {meshes:{name:string;filename:string|null;lower_lod:boolean;carried?:boolean;gun_part?:boolean;pieces?:HeroPiece[];gun_pieces?:HeroPiece[]}[];lod_groups:number;attachments:number;ag2:unknown[]};
  dmx: Omit<ModelSummary,'path'>;
  geometry:{meshes:{name:string;vertices:number;polygons:number;triangles:number;corners:number}[];source_triangles:number};
  mappings:Record<string,string|string[]>; project_mappings:Record<string,string|string[]>;
  source_mappings:Record<string,string|string[]>; unresolved_meshes:string[]; unskinned_meshes:string[];
  materials:Record<string,Material>;
  vertex_preflight:{errors:string[];warnings:string[];count_scope:string;automatic_subdivision:boolean};
  automatic_split:unknown|null; source_sha256:string; original:unknown;
  source_identity?: { blocked?: boolean; identity?: { required?: boolean; passed?: boolean; errors?: string[] }; extension?: unknown };
}
export interface InspectionResult {project:Project;report:ProjectInspection}
export interface PreparedModel {content:string;game:string;model:string;generated_materials:string[];mesh_sources:Record<string,string>;dmx_sha256:string;automatic_split:unknown|null;tested_physics:unknown|null}
export interface PrepareResult {project:Project;prepared:PreparedModel}
export interface OriginalValidation {compiled:boolean;compiled_model?:string;replacement_dmx_used:boolean;packaged:boolean;installed:boolean;compiler_plan:unknown;original:unknown;toolchain_evidence?:unknown;validation_evidence?:unknown}

export interface BuildResult {prepared:string|null;compiled:boolean;vpk:string|null;installed:string|null;manifest:string|null;/** How large the package is and what takes the space; absent without a package or when it could not be measured. */size?:import('../models').ModSize}
export interface BuildResponse {project:Project;result:BuildResult;path:string}
export interface ComponentInspection {model_enabled:false;icons:unknown[];/** Extras → Items: the game's item icons. */item_icons?:unknown[];/** Extras → Items: the renamed items applied (absent without any). */item_names?:{rows?:unknown[];unknown?:string[]};/** The hero's tags on the select screen applied (absent without any). */hero_tags?:{rows?:unknown[];unknown?:string};/** The hero's name picture written (absent without one). */name_pictures?:{rows?:unknown[];files?:unknown[]};animations:unknown[];effects:unknown[];audio:unknown[];/** Hero colors (recolored hero materials). */materials?:unknown[];/** Extras → Effects: the enabled effect edits, each part with its build outcome. */effect_edits?:import('../extras/effectTypes').EffectEditedTree[];/** Extras → Objects: the enabled ability objects the check found offered and prepared. */ability_objects?:string[];clothing:unknown|null;native_compile_required:boolean;warnings:string[];native_validated:false;in_game_validated:false}
export type ProjectInspection = InspectionReport | ComponentInspection;
