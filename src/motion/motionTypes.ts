/** Types of the Motion page's commands (Rust `motion::FitReport`, `clip_preview::Played`). */

/** One fit check (Rust `motion::FitCheck`). */
export interface FitCheck {
  id: string;
  label: string;
  /** `after_compile`: checked once compiled, at build. `not_checked`: an earlier check stopped it. */
  status: 'pass' | 'fail' | 'not_checked' | 'after_compile';
}
/** The replacement's own numbers (Rust `motion::Summary`). */
export interface ClipSummary { skeleton: string; frames: number; duration: number; tracks: number; events: number; additive: boolean }
/** Whether a replacement file fits the game's clip (Rust `motion::FitReport`): `fits` is false exactly when
 * the build refuses the file, and `reason` is then the build's own message. */
export interface FitReport {
  kind: 'compiled' | 'authored' | 'unreadable' | 'unsupported';
  fits: boolean;
  reason?: string;
  checks: FitCheck[];
  summary?: ClipSummary;
}

/** An event mark on the time bar (Rust `motion::EventMark`): `at` is a fraction of the clip. */
export interface ClipMark { at: number; kind: string; word: string }
/** The played clip of a clip packet (Rust `clip_preview::Played`). */
export interface PlayedClip {
  name: string; sources: string[];
  /** Frames per second of the clip's own frames. */
  fps: number;
  /** Frames in the packet (`clip_frames`, fewer when `cut`). */
  frames: number; segments: number[]; offset: number;
  /** The clip's own length and frame count. */
  duration: number; clip_frames: number;
  additive: boolean;
  /** The standing clip an additive clip is shown over. */
  over?: string;
  blend_may_differ: boolean;
  cut: boolean;
  which: 'game' | 'compiled' | 'authored' | 'made' | 'taken';
  marks: ClipMark[];
}
export interface ClipBone { name: string; parent: number; position: [number, number, number] }
/** `own_arms_at_rest`: the model’s own arms could not be posed and are shown at rest (absent otherwise). */
export interface ClipPacket { header: { bones: ClipBone[]; clips: PlayedClip[]; own_arms_at_rest?: boolean }; data: Float32Array }

/** The Motion page's list of the hero's clips (Rust `clips::MotionCatalog`). */
export interface MotionCatalog { hero_path: string;
  /** How many of the game's files could not be read for this list; 0 or absent: whole. */
  unread?: number;
  animations: import('../components/AssetCatalog').AnimationEntry[];
  /** The camera of the hero selection screen, when the game's maps give one for this hero. */
  select_view?: import('./selectView').SelectView;
  /** The game holds this hero's cloth still on its menu screens: the hero's own model has cloth and does not set it free there. */
  menu_cloth?: boolean;
  /** A build that keeps the hero's own model can then carry that model with its cloth set free (the app's switch for it is on). */
  menu_cloth_carry?: boolean;
  /** The app's switch is on, and the setting cannot be written into the hero's model as the game stores it now. */
  menu_cloth_refused?: boolean }
