// i18n-area: common
import { m, mc } from '../i18n';
import type { TimingReport, TimingStep } from '../models';

/** A stage of an operation on Step timings → Summary. A timing report has no phases: the interface puts each
 * top-level step in one by its name (`PHASE_OF`). `tone` picks the colour (`.timing-phase-<tone>`). */
export interface Phase { id: string; name: string; tone: number }
export const PHASES: Phase[] = [
  {id: 'analyze', name: mc('timing phase', 'Analyze'), tone: 1},
  {id: 'prepare', name: mc('timing phase', 'Prepare'), tone: 2},
  {id: 'compile', name: mc('timing phase', 'Compile'), tone: 3},
  {id: 'package', name: mc('timing phase', 'Package & install'), tone: 4},
  {id: 'preview', name: mc('timing phase', 'Preview'), tone: 5},
  {id: 'files', name: mc('timing phase', 'Files and tools'), tone: 6},
  {id: 'other', name: mc('timing phase', 'Other'), tone: 0},
];
const phase = (id: string) => PHASES.find(item => item.id === id)!;
const names = (id: string, list: string[]) => list.map(name => [name, id] as const);

/** The phase of every top-level step name the back end records, for every operation (Build project, Analyze
 * project, Prepare character model, Import and analyze preparation source, the previews, the game reads, the
 * stored-data and tool operations). A name that is not here is "Other". */
export const PHASE_OF: Record<string, string> = Object.fromEntries([
  ...names('analyze', ['Save project before build', 'Check replacement pictures', 'Analyze character components', 'Analyze replacement',
    'Prepare original hero sources', 'Analyze original model', 'Audit native runtime motion', 'Read original target skeleton',
    'Measure the original gun', 'Validate preparation source', 'Verify reviewed target against current game', "Read the hero's arm movement",
    'Validate humanoid review', 'Verify preparation input provenance', 'Read VPK directory', 'List game models',
    'Read hero model choices of the game', 'Read DMX', 'Parse DMX', 'Inspect meshes, materials and bones',
    'Read replacement material identities', 'Discover character components', 'Read and resolve project assets',
    'Resolve saved preparation and review', "Read the game's ability definitions and effects", "Read the hero's effects",
    "Read the hero's meshes", "Decompile the game's ability object", 'Read the animations of the file', 'Search the game models for weapons',
    'Analyze skirt physics', 'Read cloth source DMX', 'Verify selected custom cloth bone source', 'Analyze skirt bone chains and leg collision',
    'Inventory original cloth solver', 'Scan addon and project output filenames', 'Find game and compiler paths',
    'Check selected compiler and model game', 'Hash accepted Vindicta reference', 'Launch Blender and inspect version', 'Verify Blender launch',
    'Validate thumbnail image input']),
  ...names('prepare', ['Prepare model and materials', 'Author secondary motion', 'Stage compiler dependencies',
    'Check that the pictures fit in one mod file', 'Stage gun file and dependencies', 'Stage character source and dependencies',
    'Derive exact target binds', 'Add breast bones in Blender', 'Inspect source geometry in Blender', 'Add the gun file in Blender',
    'Save preparation analysis', 'Prepare geometry in Blender', "Add the model's own ankle bones", "Add the model's own arm bones",
    'Export and validate prepared DMX', 'Assemble and verify preparation handoff', 'Save preparation provenance', 'Verify and accept prepared model',
    'Apply source overlay', 'Recover textures from prepared Blender materials', 'Plan texture and material mappings',
    "Prepare the object's file with Blender", 'Sample the animation in Blender', 'Decode, orient and resize thumbnail',
    "Stage the game object's references"]),
  ...names('compile', ['Build materials', 'Compile model', 'Build ability objects', 'Compile model with selected toolset',
    'Prepare model compiler and ModelDoc', "Take attachments from the game's compiled model", 'Validate generated secondary motion',
    'Detect ModelDoc compiler format', 'Restore or import runtime cloth', 'Preserve native compiler output']),
  ...names('package', ['Build optional character components', 'Build optional components', 'Freeze and verify package snapshot',
    'Wait for owned compiler processes', 'Verify frozen character components', 'Validate frozen models and components',
    'Validate all packaged dependencies', 'Save hero tag values', 'Write VPK payload', 'Verify packaged CRC and content hashes',
    'Verify VPK footer hashes', 'Publish verified VPK', 'Clean package snapshot', 'Save verified build manifest',
    'Copy private installation snapshot', 'Verify installation archive integrity', 'Validate current-game installation contracts',
    'Apply hero tags', 'Install', 'Validate installed character components', 'Release build workspace', 'Atomically copy installed VPK',
    'Clean installation snapshot', 'Save final project state', 'Choose free addon VPK slot']),
  ...names('preview', ['Read preview DMX', 'Parse preview DMX', 'Assemble bind and rest preview', 'Encode preview buffers',
    'Snapshot authoring preview input', 'Export Blender preview snapshot', 'Verify Blender preview receipt', 'Read and decode glTF preview',
    'Validate preview geometry, skins and animations', 'Embed preview textures and buffers', 'Verify preview source dependencies']),
  ...names('files', ['Validate and save project', 'Remove selected data', 'Measure workspace and compiler folders', 'Acquire model tools',
    'Generate literal setup commands', 'Save validated Blender path']),
]);
/** Steps that run in more than one phase (a build checks the compiled model after compiling it and again after
 * freezing the package): they belong to the phase of the top-level step before them; these phases when first. */
export const SHARED_STEPS: Record<string, string> = {
  'Independently verify native cloth values': 'analyze', 'Qualify tested cloth reference': 'analyze',
  'Validate compiled skeleton and meshes': 'compile', 'Compile and verify resource': 'compile', 'Validate compiled runtime motion': 'compile',
};
/** Marked for the catalogs: the phase names are shown through `tc('timing phase', …)`. */
export const PHASE_WORDS = [m('Not measured')];

/** A UTC time of the report (nanoseconds after 1970), or null when absent or unreadable. */
export function utcNs(value: string | null | undefined): number | null {
  const found = /^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)(?:\.(\d+))?Z$/.exec(value ?? '');
  if (!found) return null;
  const seconds = Date.parse(`${found[1]}Z`);
  return Number.isFinite(seconds) ? seconds * 1e6 + Number((found[2] ?? '').padEnd(9, '0').slice(0, 9)) : null;
}

/** The shorter duration of Summary: "240 ms", "53.6 s", "2m 25.7s" (Full list keeps `duration`). */
export function shortDuration(ns: number): string {
  if (!Number.isFinite(ns) || ns < 0) return m('Unavailable');
  if (ns === 0) return '0 ms';
  if (ns < 1e6) return '<1 ms';
  if (ns < 1e9) return `${Math.round(ns / 1e6)} ms`;
  const tenths = Math.round(ns / 1e8);
  if (tenths < 600) return `${(tenths / 10).toFixed(1)} s`;
  return `${Math.floor(tenths / 600)}m ${((tenths % 600) / 10).toFixed(1)}s`;
}

export interface PhaseRun {
  phase: Phase;
  steps: TimingStep[];
  /** First start to last finish, ns after the run's start; null without start times. */
  start: number | null; end: number | null; span: number | null;
  /** The time the bar gives the phase (the moments it is the earliest-started step's phase); with "Not measured"
   * the shares add up to the total. null without start times. */
  share: number | null;
  running: boolean; stopped: boolean;
}
/** A piece of the run's bar: the time a phase's steps cover, or none (not measured). */
export interface Piece { phase: Phase | null; from: number; to: number }
export interface RunSummary {
  top: TimingStep[];
  phaseOf: Map<string, Phase>;
  phases: PhaseRun[];
  pieces: Piece[];
  /** The part of the total no top-level step covers; null without start times. */
  notMeasured: number | null;
  timed: boolean;
  running: boolean;
  total: number;
}

const isTop = (step: TimingStep, ids: Set<string>) => !step.parent_id || !ids.has(step.parent_id);

/** Each top-level step's phase, the phases in the order they first ran, and the run's bar. Overlapping steps are
 * never added up: the bar gives each moment to one phase (or to "Not measured"), and a phase's share is its part of
 * the bar; its span is its first start to its last finish. */
export function summarize(report: TimingReport): RunSummary {
  const ids = new Set(report.steps.map(step => step.id));
  const top = report.steps.filter(step => isTop(step, ids));
  const total = Number.isFinite(report.total_ns) && report.total_ns > 0 ? report.total_ns : 0;
  const running = report.status === 'running';
  const phaseOf = new Map<string, Phase>();
  let previous: Phase | undefined;
  for (const step of top) {
    const known = PHASE_OF[step.name];
    const chosen = known ? phase(known) : SHARED_STEPS[step.name] ? previous ?? phase(SHARED_STEPS[step.name]) : phase('other');
    phaseOf.set(step.id, chosen); previous = chosen;
  }
  const origin = utcNs(report.started_utc);
  const spans = new Map<string, [number, number]>();
  const timed = origin !== null && top.length > 0 && top.every(step => utcNs(step.started_utc) !== null);
  if (timed) for (const step of top) {
    const from = Math.min(total, Math.max(0, utcNs(step.started_utc)! - origin!));
    const length = Number.isFinite(step.inclusive_ns) && step.inclusive_ns > 0 ? step.inclusive_ns : 0;
    const open = step.status === 'running' && !step.finished_utc;
    spans.set(step.id, [from, open ? total : Math.min(total, Math.max(from, from + length))]);
  }
  const phases: PhaseRun[] = [];
  for (const step of top) {
    const chosen = phaseOf.get(step.id)!;
    let run = phases.find(item => item.phase.id === chosen.id);
    if (!run) phases.push(run = {phase: chosen, steps: [], start: null, end: null, span: null, share: null, running: false, stopped: false});
    run.steps.push(step);
    if (step.status === 'running') run.running = true;
    if (step.status === 'failed' || step.status === 'cancelled') run.stopped = true;
    const span = spans.get(step.id);
    if (span) { run.start = Math.min(run.start ?? span[0], span[0]); run.end = Math.max(run.end ?? span[1], span[1]); run.span = run.end - run.start; }
  }
  // The bar: at each moment, the phase of the earliest-started step running then; nothing = not measured.
  const pieces: Piece[] = [];
  let notMeasured: number | null = null;
  if (timed && total > 0) {
    const cuts = [...new Set([0, total, ...[...spans.values()].flat()])].sort((a, b) => a - b);
    notMeasured = 0;
    for (let i = 0; i + 1 < cuts.length; i++) {
      const [from, to] = [cuts[i], cuts[i + 1]];
      if (to <= from) continue;
      const cover = top.find(step => { const span = spans.get(step.id)!; return span[0] <= from && span[1] >= to && span[1] > span[0]; });
      const owner = cover ? phaseOf.get(cover.id)! : null;
      if (!owner) notMeasured += to - from;
      const last = pieces[pieces.length - 1];
      if (last && last.phase?.id === owner?.id) last.to = to; else pieces.push({phase: owner, from, to});
    }
  }
  if (timed && total > 0) for (const run of phases) run.share = pieces.filter(piece => piece.phase?.id === run.phase.id).reduce((sum, piece) => sum + piece.to - piece.from, 0);
  return {top, phaseOf, phases, pieces, notMeasured, timed, running, total};
}

/** Every step under a step (by `parent_id`), as a tree. */
export function childrenOf(steps: TimingStep[]): Map<string, TimingStep[]> {
  const ids = new Set(steps.map(step => step.id));
  const children = new Map<string, TimingStep[]>();
  for (const step of steps) if (step.parent_id && ids.has(step.parent_id) && step.parent_id !== step.id) {
    const list = children.get(step.parent_id) ?? []; list.push(step); children.set(step.parent_id, list);
  }
  return children;
}
