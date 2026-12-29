// i18n-area: shell
import { version as APP_VERSION } from "../package.json";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { ask } from '@tauri-apps/plugin-dialog';
import { openFor, saveFor } from './dialogs';
import { logFileName } from './logFileName';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { api, basename, errorHelp, errorText, errorTranslations, isDesktop, type VpkSlots } from './api';
import { BrandMark } from './components/BrandMark';
import { applyTheme, isLightTheme, themeById } from './theme/themes';
import { ViewLookProvider } from './theme/ViewBackdrop';
import { viewBackdropOf, type ViewLook } from './theme/viewLook';
import { ThemeBackdrop } from './theme/ThemeBackdrop';
import { backdropChoices, backdropShown as backdropDrawn } from './theme/backdrop';
import type { ThemePreset } from './models';
import { defaultArms, defaultBreastMotion, defaultFit } from './models';
import { builtAsItIs, saveBuildRecord } from './build/changes';
import { nameList } from './build/words';
import { shownSetupLine } from './setup/setupLines';
import { runningText } from './operationText';
import type { Capabilities, FieldCheck, HeroRecord, LogEntry, ModelSummary, Project, ProjectDocument, Settings, SetupStatus, TimingEvent, TimingReport, TimingRun } from './models';
import { stepName } from './components/stepNames';
import { ProjectOverview } from './components/ProjectOverview';
import { ExtrasPage, openPhysicsTab, PhysicsPage } from './components/CustomizationPages';
import { openPageTab } from './helpPlaces';
import { PassingMessage } from './components/PassingMessage';
import { PreparedFilesNotice } from './components/PreparedFilesNotice';
import { askRow, failedRow, type AskedRow } from './askedRow';
import { MotionPage } from './motion/MotionPage';
import { SelectScreenPage } from './selectscreen/SelectScreenPage';
import { askHeroAnswersAgain } from './selectscreen/heroAnswers';
import { heroAssetsLoaded } from './extras/assetRound';
import { HeroTagsNotificationBody, markOneFileSeen, notificationTitle, OneFileBody, oneFileDue, oneFileSeen, oneFileTitle, outOfLine, refreshHeroTags, useHeroTags } from './build/heroTagsCheck';
import { ItemsFileNotificationBody, itemsNotificationTitle, itemsOutOfLine, refreshItemsFile, useItemsFile } from './build/itemsFileCheck';
import { MapTexturesNotificationBody, mapsNotificationTitle, mapsOutOfLine, refreshMapTexturesFile, useMapTexturesFile } from './build/mapTexturesCheck';
import { decodePreview, type PreviewScene } from './preview/packet';
import { withoutMeshes, withoutOffParts } from './mapping/pieces';
import { ToolDiagnostics } from './setup/ToolDiagnostics';
import { ClothAuthoringPanel } from './cloth/ClothAuthoringPanel';
import { SetupPage } from './setup/SetupPage';
import { SteamQrDialog } from './setup/SteamQrDialog';
import { OnboardingPage } from './setup/OnboardingPage';
import { PreparationPage } from './preparation/PreparationPage';
import { keepStep, type ProjectStep } from './preparation/projectStep';
import { useEarlierVersion } from './preparation/earlierVersion';
import { isSaidOnPage } from './preparation/checkMissing';
import { BarStopped, Drawn, PageBoundary } from './components/PageBoundary';
import { writeNotice } from './build/writeFailure';
import { ownLogText, pageErrorEntry, sendPageError, withoutTwice } from './pageErrorLog';
import { onWindowLost, takeWindowLost } from './windowLost';
import { EARLIER_VERSION } from './preparation/models';
import { samePath } from './preparation/WeaponPanel';
import { GUN_EXTENSIONS, isSourceModel, SOURCE_EXTENSIONS } from './preparation/sourceFormats';
import { WeaponsSection } from './preparation/WeaponsSection';
import { BuildPage } from './build/BuildPage';
import { buildRefused, keptAnalysis, mappingChanged, mappingEdited, modelEnabled, onlySaved, withFoundImages } from './build/readiness';
import { preparedEvent } from './components/preparedEvent';
import { nodesNeedingChoice, propsLeftOut } from './build/MeshMapping';
import { handoffRefusal, useHandoffCheck, useKnownRefused } from './build/handoffState';
import { meshesLeftOut } from './mapping/gameMeshes';
import { MappingPage } from './mapping/MappingPage';
import { STEP_NAMES } from './preparation/pageNames';
import type { BuildResult, ProjectInspection, OriginalValidation, PreparedModel } from './build/models';
import { Appearance } from './components/Appearance';
import { useGoneSteps } from './goneSteps';
import type { ComponentCatalog } from './components/AssetCatalog';
import { ToolLogs } from './components/ToolLogs';
import { LogView } from './components/LogView';
import { Disclosure, ErrorNotice, NavIcon, PageTitle } from './components/Primitives';
import { SettingsDoor } from './components/OpenSettings';
import { AboutBuild, SettingsPage } from './components/SettingsPage';
import { StorageSection } from './components/StorageSection';
import type { SettingsSectionId } from './components/settingsSections';
import { CharacterPreview } from './components/CharacterPreview';
import { failureDetail, failureLine, onTextureFailures, textureStore } from './preview/textures';
import { viewChoices } from './preview/viewChoices';
import { TimingsPage, type TimingsView } from './components/TimingsPage';
import { addEvent, alreadyListed, Badge, builtMessage, eventItems, shownDetails, shownHelp, topTitle, MoveToCsdk13, Notifications, readIgnored, usesCsdk12, writeIgnored, type AppEvent, type ErrorRecord, type NewEvent, type NotificationItem, type StateNotification } from './components/Notifications';
import { revealSection } from './components/workflowNavigation';
import { HistoryButtons, HistoryContext, useProjectHistory, useUndoKeys } from './history/useProjectHistory';
import { sameContent } from './history/projectHistory';
import { autosaveToOffer, declineAutosave, giveUpAutosaves, keepsAutosave, leftSaved } from './declinedAutosaves';
import { turnOf } from './preparation/modelTurn';
import { recordedTurnOf } from './preparation/recordedTurn';
import { withKeptChoices } from './preparation/heroChange';
import type { ChosenPlace } from './preparation/choicesChanged';
import { heldLine, heldNote, sameHeld, type HeldChoices } from './preparation/heldChoices';
import { copyMessages, HeroCopyNotice, type CopyNotice } from './components/HeroCopyNotice';
import { formatDateTime, getLanguage, m, setLanguage, t, tp, useLanguage, windowsLanguage, type Language } from './i18n';
import { askGameNamesAgain, shownHero, useGameNames, useGameNamesSource } from './i18n/gameNames';
import { decideLanguage, isFirstStart, launchFacts, markOfferSeen, offerSeen } from './i18n/startup';
import { LanguageOffer } from './i18n/LanguagePicker';
import { StudioModeProvider } from './studio/Explanations';

/** How often a project with unsaved changes is autosaved. */
export const AUTOSAVE_MS = 3 * 60 * 1000;
/** The saved project file is current again: its autosaves are not needed. */
const forgetAutosaves = (id: string) => { autosaved.delete(id); earlierAutosaves.delete(id); inTurn(() => api.clearAutosaves(id)); };
/** The projects autosaved since the app started and not forgotten since. */
const autosaved = new Set<string>();
/** The projects with an autosave of an earlier session on disk that was not restored: it may be the only copy of that work. */
const earlierAutosaves = new Set<string>();
/** Its changes were taken back: they are not offered again. The files go, unless one of an earlier session, or one that was given up, is among them. */
const passAutosaves = (id: string) => { if (earlierAutosaves.has(id) || keepsAutosave(id)) { autosaved.delete(id); inTurn(async () => giveUpAutosaves(id)); } else forgetAutosaves(id); };
/** Autosaves are written and removed one after the other: one being written is there to be removed. */
let autosaves: Promise<unknown> = Promise.resolve();
const inTurn = (task: () => Promise<unknown>) => { autosaves = autosaves.then(task).catch(() => undefined); };
const GUIDE_SEEN = 'dmb.setupGuideSeen', GUIDE_SHOWN = 'dmb.setupGuideShownThisSession', GUIDE_DONE = 'dmb.setupGuideDone', UI_MODE = 'dmb.uiMode';
/** Pages only Expert mode lists in the sidebar. */
// Extras (icons, sounds, colors) stays in both modes; Motion and timings are Expert only.
const EXPERT_PAGES: Page[] = ['motion', 'timings'];
/** Paths a build cannot do without; a problem in one of them opens the setup guide. */
const REQUIRED_FIELDS = ['workspace', 'deadlock', 'pak', 'source2viewer', 'resourcecompiler', 'csdk', 'cswin'];
/** The title, details and help of a failed operation (shown at the top and kept by its notification). */
function errorRecord(title: string, cause: unknown, ownDetails?: string): ErrorRecord {
  const backend=typeof cause==='object'&&cause!==null&&'message' in cause&&typeof cause.message==='string';
  const message=backend?(cause as {message:string}).message:title;
  const record: ErrorRecord = {title:message, details:errorText(cause), help:errorHelp(cause)};
  const row=failedRow(cause);
  if (row) record.row = row;
  // The backend's title and help in the other interface languages (drawn in place of the English).
  const translations=errorTranslations(cause);
  if (translations) record.translations = translations;
  // Without help the message can be general, and only the details say what stopped it: shown with it, not only under Technical details.
  const words=backend&&!record.help?(cause as {details?:unknown}).details:'',said=typeof words==='string'?words.trim():'',at=said.indexOf(message);
  const reason=(at<0?said:said.slice(at+message.length)).trim();
  if (reason) record.reason = reason;
  // Without a message of the backend's the title is the app's own label (and `ownDetails` its own
  // sentence): those are drawn translated; the backend's words are drawn as they came.
  if (!backend || ownDetails) record.own = {...(!backend ? {title:{text:title}} : {}), ...(ownDetails ? {details:{text:ownDetails}} : {})};
  return record;
}
/** A failure's message that is about the added garment, not about the tested cloth model on the same tab. */
const OF_THE_GARMENT = /\b(garment|clothing)\b/i;
const errorKind = (cause: unknown) => typeof cause === 'object' && cause !== null && 'kind' in cause ? cause.kind : undefined;
const isCancelled = (cause: unknown) => errorKind(cause) === 'cancelled';
/** How long a setting waits before it looks again whether its turn has come. */
const SAVE_TURN_MS = 250;
const pause = (ms: number) => new Promise<void>(resolve => { window.setTimeout(resolve, ms); });
/** The backend's "Another operation is running" guard: shown, never logged. */
const isBusy = (cause: unknown) => errorKind(cause) === 'busy';
/** Notification titles for the failures of the main operations (by the title `run` gives `fail`);
 * other failures keep that title. */
const FAILURE_TITLES: Record<string, string> = {
  'Build did not complete': m('Build failed'), 'Installation did not complete': m('Installation failed'),
  'Project analysis did not complete': m('Analysis failed'), 'Test my setup': m('Setup test failed'),
  'Your model could not be prepared': m('Model preparation failed'), 'Your model could not be prepared automatically': m('Model preparation failed'),
  'Model conversion did not complete': m('Model preparation failed'), 'Prepared model could not be accepted': m('Model preparation failed'),
  'Your object file could not be prepared': m('Object preparation failed'),
};
/** How long a running operation has left, from earlier runs of the same operation. */
export type TimeLeft = {kind: 'longer'} | {kind: 'almost'} | {kind: 'seconds'; count: number} | {kind: 'minutes'; count: number};
export function timeLeftParts(typical: number | undefined, startedUtc: string | undefined, now: number): TimeLeft | null {
  if (!typical || !startedUtc) return null;
  const elapsed = (now - Date.parse(startedUtc)) / 1000;
  if (!Number.isFinite(elapsed)) return null;
  const left = typical - elapsed;
  if (left < -Math.max(30, typical * 0.25)) return {kind: 'longer'};
  if (left <= 15) return {kind: 'almost'};
  return left < 90 ? {kind: 'seconds', count: Math.round(left / 10) * 10} : {kind: 'minutes', count: Math.round(left / 60)};
}
/** "about 2 minutes left" from earlier runs of the same operation (English). */
export function timeLeft(typical: number | undefined, startedUtc: string | undefined, now: number): string | null {
  const parts = timeLeftParts(typical, startedUtc, now);
  if (!parts) return null;
  return parts.kind === 'longer' ? 'taking longer than usual' : parts.kind === 'almost' ? 'almost done' : `about ${parts.count} ${parts.kind} left`;
}
/** The status bar's words for `timeLeftParts`, in the interface language. */
function timeLeftText(parts: TimeLeft): string {
  if (parts.kind === 'longer') return t('taking longer than usual');
  if (parts.kind === 'almost') return t('almost done');
  return parts.kind === 'seconds'
    ? tp(parts.count, {one: 'about {count} second left', other: 'about {count} seconds left'})
    : tp(parts.count, {one: 'about {count} minute left', other: 'about {count} minutes left'});
}
/** How far a running step is, from the typical time of the same step: 0–0.97 while it runs
 * (it never shows full before it ends), or null when there is no earlier run to go by. */
export function progressFraction(typical: number | undefined, startedUtc: string | undefined, now: number): number | null {
  if (!typical || !startedUtc) return null;
  const elapsed = (now - Date.parse(startedUtc)) / 1000;
  if (!Number.isFinite(elapsed)) return null;
  return Math.min(0.97, Math.max(0, elapsed / typical));
}
type Page = 'project' | 'appearance' | 'mapping' | 'physics' | 'motion' | 'select' | 'extras' | 'timings' | 'logs' | 'settings' | 'build' | 'prepare' | 'setup' | 'onboarding';
/** The six steps of making a mod, in order; then optional extras and tools. */
const navigation: {id: Page; label: string; icon: 'project' | 'model' | 'time' | 'log' | 'settings'; step?: number}[] = [
  {id:'onboarding',label:m('New-user setup'),icon:'settings'},
  {id:'project',label:m('Character & model'),icon:'project',step:1},
  {id:'prepare',label:m('Prepare model'),icon:'model',step:2},
  {id:'appearance',label:m('Appearance & weapons'),icon:'model',step:3},
  {id:'mapping',label:STEP_NAMES.meshMapping,icon:'model',step:4},
  {id:'physics',label:m('Physics & preview'),icon:'model',step:5},
  {id:'build',label:m('Build & install'),icon:'project',step:6},
  {id:'motion',label:m('Motion'),icon:'model'}, {id:'select',label:m('Select screen'),icon:'project'}, {id:'extras',label:m('Extras'),icon:'project'},
  {id:'timings',label:m('Step timings'),icon:'time'}, {id:'logs',label:m('Logs'),icon:'log'},
  {id:'settings',label:m('Settings'),icon:'settings'},
];
/** Ctrl+1 to Ctrl+6 open the six steps. */
const STEP_PAGES: Page[] = ['project', 'prepare', 'appearance', 'mapping', 'physics', 'build'];
const NAV_GROUPS: {label: string; pages: Page[]}[] = [
  // The guide stays here until Done on its last step, so a new user who follows
  // one of its buttons into a step can come back to it.
  {label:m('Getting started'),pages:['onboarding']},
  {label:m('Make your mod'),pages:['project','prepare','appearance','mapping','physics','build']},
  {label:m('More customization'),pages:['motion','select','extras']},
  {label:m('Tools'),pages:['timings','logs','settings']},
];
/** Steps that are done, shown with a check mark in the sidebar. */
function stepsDone(project: Project | undefined, built: boolean, mapped: boolean, refused: boolean, gone: ReturnType<typeof useGoneSteps>): Set<Page> {
  const done = new Set<Page>();
  if (!project) return done;
  if (project.original_model && (project.dmx || project.preparation_source)) done.add('project');
  if (project.dmx && !refused && !gone.prepare) done.add('prepare');
  if (project.dmx && Object.keys(project.materials).length && !gone.appearance) done.add('appearance');
  if (mapped) done.add('mapping');
  if ((project.customization.secondary_motion?.enabled || project.customization.physics?.enabled) && !gone.physics) done.add('physics');
  if (built) done.add('build');
  return done;
}
/** The Notifications row of a save that did not keep what waits on Prepare model for a check. */
const SAVED_WITHOUT = 'saved-without';
/** The Notifications rows of a missing check of the model file, which the page says itself (`saidOnPage`). */
const CHECK_GONE = 'check-gone';
export function App() {
  const [page, setPage] = useState<Page>('project');
  const [document, setDocument] = useState<ProjectDocument | null>(null);
  const documentRef=useRef(document);documentRef.current=document;
  const [settings, setSettings] = useState<Settings | null>(null);
  const [projectDirty, setProjectDirty] = useState(false);
  // The project as it was last opened, started or saved (as sent and as saved: equal in content but for what saving fills in).
  // It has unsaved changes while it differs from these, whichever way it came to be as it is; none are kept where no file holds it.
  const savedProjects = useRef<readonly Project[]>([]);
  const dirtyRef = useRef(projectDirty); dirtyRef.current = projectDirty;
  const markSaved = (...projects: Project[]) => { savedProjects.current = projects; setProjectDirty(false); };
  const markNeverSaved = () => { savedProjects.current = []; setProjectDirty(true); };
  // What Prepare model holds for the next check of a model file, outside the project: it counts as unsaved, also right after saving.
  // `preparePage`: another number makes the page anew.
  const [held, setHeld] = useState<HeldChoices | null>(null), [preparePage, setPreparePage] = useState(0);
  const heldRef = useRef(held); heldRef.current = held;
  const hold = useCallback((next: HeldChoices | null) => setHeld(before => sameHeld(before, next) ? before : next), []);
  /** Where a project takes the open one's place: Prepare model starts from it, also where it is the same project read again. What the
   * page shows of a check of another file, and what it holds, belong to the project as it was. */
  const newPreparePage = () => { setHeld(null); setPreparePage(count => count + 1); };
  const markAgainstSaved = (project: Project) => {
    const dirty = !savedProjects.current.some(saved => sameContent(saved, project));
    setProjectDirty(dirty); dirtyRef.current = dirty;
    // Back at the saved project: what was autosaved of the changes on the way is no unsaved work any more.
    if (!dirty && autosaved.has(project.id)) passAutosaves(project.id);
  };
  /** Before another project takes this one's place, or the app closes: what is still unsaved was given up in the question before. */
  const leaveProject = () => {
    const id = documentRef.current?.project.id; if (!id) return;
    if (dirtyRef.current) { giveUpAutosaves(id); autosaved.delete(id); } else leftSaved(id);
  };
  const [savedSettings, setSavedSettings] = useState<Settings | null>(null);
  const savedRef=useRef(savedSettings);savedRef.current=savedSettings;
  const settingsDirty = settings !== null && (savedSettings === null || Object.keys(settings).some(key => settings[key as keyof Settings] !== savedSettings[key as keyof Settings]));
  /** Whether saving `next` changes a tool or folder the project analysis read (the same path
   * written with other slashes or letter case is no change, so the analysis stays). */
  const toolsChanged = (next: Settings) => savedSettings === null || Object.keys(next).some(key => {
    const a = next[key as keyof Settings], b = savedSettings[key as keyof Settings];
    return typeof a === 'string' && typeof b === 'string' ? !samePath(a, b) : a !== b;
  });
  const [setupStatus,setSetupStatus]=useState<SetupStatus|null>(null);
  /** What this build includes (null until the backend answers; every choice is shown meanwhile). */
  const [capabilities,setCapabilities]=useState<Capabilities|null>(null);
  const [catalog,setCatalog]=useState<ComponentCatalog|null>(null);
  useEffect(()=>setCatalog(null),[document?.project.id,document?.project.original_model,settings?.pak]);
  // The preview's textures are kept across page changes; free them when the project closes or another opens.
  // The preview's remembered view choices (look, Still or Movement, the last motion packet) go with them.
  useEffect(()=>()=>{textureStore.clear();viewChoices.clear();},[document?.project.id]);
  // `built`: the project a successful build checked after the analysis (that build ran its own analysis).
  // `refused`: a build since refused because something still needs a choice (cleared by the next Analyze).
  const [inspection,setInspection]=useState<{report:ProjectInspection;project:Project;built?:Project;refused?:boolean}|null>(null);
  // Whether the last Analyze saw the project as it is now, in whatever order its entries came back (compared once per change, not per render).
  const fresh=useMemo(()=>Boolean(document&&inspection&&sameContent(inspection.project,document.project)),[document,inspection]);
  // Build & install keeps the last analysis as a working list after project edits (readiness keptAnalysis).
  const analyzedProject=inspection?.project??null;
  const previousAnalysis=useMemo(()=>analyzedProject&&document&&!fresh?{analyzed:analyzedProject,verified:Boolean(inspection?.built)&&sameContent(inspection?.built,document.project),refused:Boolean(inspection?.refused)}:null,[analyzedProject,document,inspection,fresh]);
  // The last model report while it is for the project's prepared model and hero (current, or kept
  // after edits): Mesh mapping edits it, and Physics & preview reads its part counts and whether
  // the mapping changed since.
  const mappingReport=useMemo(()=>{const value=inspection?.report;if(!document||!value||!('dmx' in value))return null;return fresh||keptAnalysis(document.project,analyzedProject)?value:null;},[document,inspection,fresh,analyzedProject]);
  // Physics & preview reached while the mapping still needs a choice, or changed since the last Analyze.
  // `inputs`: only the customization switch changed (a physics choice turns it on), which Analyze's mapping decision reads too.
  const mappingState=useMemo<'choice'|'changed'|'inputs'|null>(()=>!document||!mappingReport||!analyzedProject||!modelEnabled(document.project)?null:nodesNeedingChoice(mappingReport,document.project.meshes).length?'choice':mappingChanged(document.project,analyzedProject)?mappingEdited(document.project,analyzedProject)?'changed':'inputs':null,[document,mappingReport,analyzedProject]);
  /** After a save of `sent`: an analysis (or a build's check) of exactly that project is one of the saved project. */
  const keepAnalyzed=useCallback((sent:Project,saved:Project)=>{if(!onlySaved(sent,saved))return;setInspection(prev=>prev&&{...prev,project:sameContent(prev.project,sent)?saved:prev.project,...(prev.built&&sameContent(prev.built,sent)?{built:saved}:{})});},[]);
  const [buildResult,setBuildResult]=useState<BuildResult|null>(null);
  const [installed,setInstalled]=useState<string|null>(null);
  const [prepared,setPrepared]=useState<PreparedModel|null>(null);
  const [originalValidation,setOriginalValidation]=useState<OriginalValidation|null>(null);
  const [preview, setPreview] = useState<PreviewScene|null>(null);
  /** The prepared model (`project.dmx`) when the preview was loaded: a later one makes it stale for Load 3D previews automatically. */
  const [previewModel, setPreviewModel] = useState('');
  const [summary, setSummary] = useState<ModelSummary | null>(null);
  const [report, setReport] = useState<TimingReport | null>(null);
  /** Step timings: Summary or Full list; held here so it stays while the app is open (a new start opens Summary). */
  const [timingsView, setTimingsView] = useState<TimingsView>('summary');
  const [backendRunning,setBackendRunning]=useState(false);
  const [logs, setLogs] = useState<LogEntry[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const [cancellable, setCancellable] = useState(false);
  // Undo and Redo of the project's choices (one history; fences start it fresh after operations).
  const writeProject = (project: Project) => { const current = documentRef.current; if (!current) return false; const next = {...current, project}; documentRef.current = next; setDocument(next); markAgainstSaved(project); return true; };
  const projectHistory = useProjectHistory({read: () => documentRef.current?.project, write: writeProject, notify: message => setToast(message), blocked: Boolean(busy) || backendRunning});
  const history = projectHistory.controls;
  useUndoKeys(history);
  /** The failure at the top of the page: one line, or the whole error (`full`) when asked for. */
  const [error, setError] = useState<{record: ErrorRecord; logged: boolean; full: boolean; step?: string} | null>(null);
  // Notifications: this session's events (newest first) and the failure to open in the list.
  const [events, setEvents] = useState<AppEvent[]>([]);
  const eventId = useRef(0);
  const [focusEvent, setFocusEvent] = useState<string | null>(null);
  const pushEvent = useCallback((event: NewEvent) => { const id = `event-${++eventId.current}`; setEvents(current => addEvent(current, {...event, id, at: Date.now()})); return id; }, []);
  /** Takes away the rows of something that is no longer so. */
  const dropEvents = useCallback((operation: string) => setEvents(current => current.some(event => event.operation === operation) ? current.filter(event => event.operation !== operation) : current), []);
  const checkBack = useCallback(() => dropEvents(CHECK_GONE), [dropEvents]);
  // The rows go with the notice on the page: where the check is there again, and for another project.
  useEffect(() => { checkBack(); }, [document?.project.id, document?.project.original_model, preparePage, checkBack]);
  /** An event that is not added again while the same one is still listed. */
  const pushOnce = useCallback((event: NewEvent) => { const id = `event-${++eventId.current}`, at = Date.now(); setEvents(current => alreadyListed(current, event) ? current : addEvent(current, {...event, id, at})); }, []);
  // A picture the 3D preview could not load: the hint under the view is replaced at the next load, so
  // the failure is also kept in Notifications until it is dismissed.
  // A short line per picture; the loaders' own lines only behind Details.
  useEffect(() => onTextureFailures(failures => pushOnce({kind: 'warning', operation: 'preview-textures', title: m('Pictures did not load in the 3D preview'), project: documentRef.current?.project.name, lines: failures.map(failureLine), details: failures.map(failureDetail), open: {label: m('Open Appearance & weapons'), page: 'appearance'}})), [pushOnce]);
  const [toast, setToast] = useState('');
  const [guideStep, setGuideStep] = useState<number|undefined>(undefined);
  // Done on the guide's last step takes it out of the sidebar; Settings brings it back. Kept on this PC.
  const [guideDone, setGuideDoneState] = useState(() => { try { return localStorage.getItem(GUIDE_DONE) === '1'; } catch { return false; } });
  const setGuideDone = (value: boolean) => { setGuideDoneState(value); try { localStorage.setItem(GUIDE_DONE, value ? '1' : '0'); } catch { /* storage unavailable */ } };
  // The VPK slot scan, refreshed at every Analyze and from Build & install.
  const [slots, setSlots] = useState<VpkSlots|null>(null);
  /** Only the latest slot scan may set `slots` (scans run in parallel and can finish out of order). */
  const slotScan = useRef(0);
  // The look (Settings → Appearance): colors by data-theme on <html>, the sidebar mark, the window icon.
  const theme = settings?.theme || 'original';
  /** The Settings section shown (layout A); the sidebar's About link selects Shortcuts and about. */
  const [settingsSection, setSettingsSection] = useState<SettingsSectionId>('general');
  const customThemes = settings?.custom_themes ?? [];
  useEffect(() => { applyTheme(theme, customThemes); }, [theme, customThemes]);
  // The palette theme's gradient and pattern behind the pages (Settings → Appearance → Effect, Gradient).
  const shownTheme = useMemo(() => themeById(theme, customThemes), [theme, customThemes]);
  const backdrop = useMemo(() => backdropChoices(settings), [settings?.theme_effect, settings?.theme_effect_strength, settings?.theme_effect_motion, settings?.theme_gradient]);
  const backdropShown = backdropDrawn(shownTheme, backdrop);
  // The 3D views' backdrop: follows the theme until the user turns them dark or light (the button in each view's bar).
  const chooseViewLook = useRef<(look: ViewLook) => void>(() => {});
  const chooseView = useCallback((look: ViewLook) => chooseViewLook.current(look), []);
  async function chooseTheme(next: string) {
    if (!settings || next === theme) return;
    try {
      if (desktop) await api.setTheme(next, themeById(next, customThemes).icon);
      setSettings(current => current ? {...current, theme: next} : current);
      setSavedSettings(current => current ? {...current, theme: next} : current);
    } catch (cause) { fail(m('The theme could not be saved'), cause); }
  }
  async function saveCustomThemes(presets: ThemePreset[]) {
    if (!settings) return;
    try {
      if (desktop) await api.saveThemePresets(presets);
      // The same array in both, so the tool-path "unsaved changes" check stays quiet.
      setSettings(current => current ? {...current, custom_themes: presets} : current);
      setSavedSettings(current => current ? {...current, custom_themes: presets} : current);
    } catch (cause) { fail(m('The theme could not be saved'), cause); }
  }
  // Simple (the default) hides expert pages and tools; Expert shows everything. Kept on this PC.
  const [expert, setExpertState] = useState(() => { try { return localStorage.getItem(UI_MODE) === 'expert'; } catch { return false; } });
  const setExpert = (value: boolean) => { setExpertState(value); try { localStorage.setItem(UI_MODE, value ? 'expert' : 'simple'); } catch { /* storage unavailable */ } };
  const [durations, setDurations] = useState<Record<string,number>>({});
  const [now, setNow] = useState(() => Date.now());
  /** The file name of a DMX dragged over the window (its sentence is made where it is drawn). */
  const [drag, setDrag] = useState<string | null>(null);
  const active = useRef(false);
  const nativeActive=useRef(false);nativeActive.current=backendRunning;
  const alive = useRef(true);
  const desktop = isDesktop();
  /** A failure: one line at the top and (when logged) an error notification with its own copy. */
  /** A failure was shown since the current run began (the status bar's result when the run started no backend operation). */
  const failedDuringRun = useRef(false);
  /** `own`: the cause is a sentence of the app's own (drawn translated). */
  const showFailure = useCallback((title: string, cause: unknown, log: boolean, own = false) => {
    failedDuringRun.current = true;
    const record = errorRecord(title, cause, own && typeof cause === 'string' ? cause : undefined);
    // The step its notification names, also in front of the message at the top (not for the busy guard).
    const step = log ? FAILURE_TITLES[title] : undefined;
    // Where the page says it with its button, the notification is enough beside it.
    if (!log || !isSaidOnPage(cause)) setError({record, logged: log, full: false, step});
    if (log) setFocusEvent(pushEvent({kind: 'error', title: step ?? title, error: record, step, ...(isSaidOnPage(cause) ? {operation: CHECK_GONE} : {})}));
  }, [pushEvent]);
  const fail = useCallback((title: string, cause: unknown) => showFailure(title, cause, !isBusy(cause) && !isCancelled(cause)), [showFailure]);
  const notify = useCallback((message: string) => setToast(message), []);
  /** A passing notice about a problem: the toast, and a row in Notifications that stays until it is
   * dismissed (`line` English, `m()`). Confirmations, cancellations and the busy guard stay toasts only.
   * `ofProject` false: it is about the app, so the open project's name is not over the line. */
  const notifyProblem = useCallback((title: string, line: string, ofProject = true) => { setToast(t(line)); pushOnce({kind: 'warning', title, project: ofProject ? documentRef.current?.project.name : undefined, lines: [line]}); }, [pushOnce]);
  /** `keepError`: an automatic preview load keeps the failure line of the operation before it. */
  const run = useCallback(async <T,>(label: string, operation: () => Promise<T>, canCancel = false, refreshTimings=true, keepError=false): Promise<T | undefined> => {
    if (active.current) return undefined;
    active.current = true;
    setBusy(label); setCancellable(canCancel); if (!keepError) setError(null);
    try { return await operation(); }
    catch (cause) {
      if (isCancelled(cause)) notify(t('Operation cancelled'));
      else fail(label, cause);
    } finally { try{if(refreshTimings){const latest=await api.latestTimings();if(alive.current){setBackendRunning(latest?.status==='running');if(latest)setReport(latest);}}}catch{/* Preserve the original operation error if its receipt cannot be read. */} active.current = false; if (alive.current) { setBusy(null); setCancellable(false); } }
    return undefined;
  }, [fail, notify]);
  // Live checks of the draft settings (files only; cheap). The one caller: Settings,
  // the guide and the Notifications use these.
  const [fieldChecks, setFieldChecks] = useState<FieldCheck[] | null>(null);
  // Settings that were asked about already are asked about again at once (`askFields`): what a step has learned of a program
  // since then is in the answer. An answer for other settings, or an older one for these, is not used.
  const [fieldsAsked, setFieldsAsked] = useState(0), askedAbout = useRef<Settings | null>(null);
  const askFields = () => setFieldsAsked(count => count + 1);
  useEffect(() => {
    if (!settings || !desktop) return;
    let current = true;
    const timer = window.setTimeout(() => { askedAbout.current = settings; void Promise.resolve().then(() => api.checkSettingFields(settings)).then(result => { if (current) setFieldChecks(result ?? null); }).catch(() => { if (current) setFieldChecks(null); }); }, askedAbout.current === settings ? 0 : 300);
    return () => { current = false; window.clearTimeout(timer); };
  }, [settings, desktop, fieldsAsked]);
  const toolsShown = page === 'settings' && settingsSection === 'tools';
  useEffect(() => { if (toolsShown) askFields(); }, [toolsShown]);
  // Notifications: states cleared for this session
  // (until their condition goes away), and states ignored for good (kept on this PC).
  const [clearedStates, setClearedStates] = useState<Set<StateNotification>>(() => new Set());
  const [ignoredStates, setIgnoredStates] = useState<StateNotification[]>(readIgnored);
  const setIgnored = (kinds: StateNotification[]) => { setIgnoredStates(kinds); writeIgnored(kinds); };
  const [csdkFound, setCsdkFound] = useState<string | null>(null);
  const csdk12 = usesCsdk12(fieldChecks);
  useEffect(() => { if (!csdk12) { setClearedStates(current => { if (!current.has('csdk12')) return current; const next = new Set(current); next.delete('csdk12'); return next; }); setCsdkFound(null); } }, [csdk12]);
  const heroTags = useHeroTags();
  const tagsDue = outOfLine(heroTags.check);
  // The first start that finds mods of an earlier version with hero tags: one notice, once on this PC.
  const [oneFile, setOneFile] = useState<'unseen' | 'showing' | 'done'>(() => oneFileSeen() ? 'done' : 'unseen');
  useEffect(() => { if (oneFile === 'unseen' && oneFileDue(heroTags.check)) { markOneFileSeen(); setOneFile('showing'); } }, [oneFile, heroTags.check]);
  useEffect(() => { if (!tagsDue) setClearedStates(current => { if (!current.has('hero-tags')) return current; const next = new Set(current); next.delete('hero-tags'); return next; }); }, [tagsDue]);
  // The app's items file out of date (only while it is switched on; checked at start and after installs).
  const itemsFile = useItemsFile();
  const itemsDue = itemsOutOfLine(itemsFile.check);
  const mapsFile = useMapTexturesFile();
  const mapsDue = mapsOutOfLine(mapsFile.check);
  useEffect(() => { if (!itemsDue) setClearedStates(current => { if (!current.has('items-file')) return current; const next = new Set(current); next.delete('items-file'); return next; }); }, [itemsDue]);
  useEffect(() => { if (!mapsDue) setClearedStates(current => { if (!current.has('map-textures-file')) return current; const next = new Set(current); next.delete('map-textures-file'); return next; }); }, [mapsDue]);
  useEffect(() => {
    alive.current = true;
    if (!desktop) return;
    let disposed = false;
    let releaseLogs: UnlistenFn | undefined; let releaseTimings: UnlistenFn | undefined;
    let timingPending=false, timingReading=false, timingRunning=false;
    const queued: LogEntry[] = [];
    const merge = (incoming: LogEntry[]) => setLogs(current => withoutTwice([...new Map([...current, ...incoming].map(entry => [entry.sequence, entry])).values()].sort((a,b) => a.sequence-b.sequence)).slice(-20000));
    const timer = window.setInterval(() => { if (queued.length) merge(queued.splice(0)); }, 50);
    const timingTimer=window.setInterval(()=>{if((timingPending||timingRunning)&&!timingReading){timingPending=false;timingReading=true;void api.latestTimings().then(value=>{if(!disposed&&value){timingRunning=value.status==='running';setBackendRunning(timingRunning);setReport(value);}}).catch(cause=>{if(!disposed)showFailure(m('Could not refresh step timings'),cause,false);}).finally(()=>{timingReading=false;});}},200);
    void (async () => {
      try {
        const unlisten = await listen<LogEntry>('build-log', event => queued.push(event.payload));
        if (disposed) { unlisten(); return; }
        releaseLogs = unlisten;
        const unlistenTimings=await listen<TimingEvent>('timing-event',()=>{timingPending=true;});
        if(disposed){unlistenTimings();return;}releaseTimings=unlistenTimings;
        // Fire and forget: an older or faked backend without the command leaves every choice shown.
        Promise.resolve().then(() => api.capabilities()).then(found => { if (!disposed) setCapabilities(found); }).catch(() => undefined);
        const [loadedSettings, loadedProject, retainedLogs, latestReport] = await Promise.all([api.settings(), api.newProject(), api.logs(), api.latestTimings()]);
        if (!disposed) { setSettings(loadedSettings); setSavedSettings(loadedSettings); setDocument(loadedProject); markSaved(loadedProject.project); projectHistory.controls.fence(); merge(retainedLogs); setReport(latestReport);setBackendRunning(latestReport?.status==='running');timingRunning=latestReport?.status==='running';
        // After a crash, offer the newest autosave (not one declined before whose project was left saved since).
        const recovery = await Promise.resolve().then(() => api.sessionRecovery()).catch(() => null);
        for (const {id} of recovery?.autosaves ?? []) earlierAutosaves.add(id);
        if (!disposed && recovery && (takeWindowLost() || recovery.unclean)) {
          const latest = autosaveToOffer(recovery.autosaves);
          if (latest) {
            let restore = false;
            try { const words = {name: latest.name || t('Untitled project'), time: formatDateTime(latest.saved_ms)}; restore = await ask(recovery.memory_refused ? t('Deadlock Mod Builder did not close normally. A request for memory failed before that; the PC may have been out of memory. Restore the unsaved changes to “{name}” from {time}?', words) : t('Deadlock Mod Builder did not close normally. Restore the unsaved changes to “{name}” from {time}?', words), {title:t('Restore unsaved changes'), kind:'warning', okLabel:t('Restore'), cancelLabel:t('Not now')}); if (!restore) declineAutosave(latest); } catch { restore = false; }
            if (restore && !disposed) {
              try { const restored = await api.restoreAutosave(latest.id, latest.file); earlierAutosaves.delete(latest.id); documentRef.current = restored; newPreparePage(); setDocument(restored); markNeverSaved(); projectHistory.controls.fence(); notify(t('Unsaved changes restored. Save the project to keep them.')); }
              catch (cause) { fail(m('The autosave could not be restored'), cause); }
            }
          } else if (recovery.memory_refused) notifyProblem(m('The app did not close normally'), m('A request for memory failed in the last session, and nothing was recorded after it. The PC may have been out of memory.'), false);
          void Promise.resolve().then(() => api.dismissRecovery()).catch(() => undefined);
        } }
        // The setup guide opens by itself on first start, and once per session
        // when a required tool path is wrong.
        if (!disposed) {
          let seen = true; try { seen = localStorage.getItem(GUIDE_SEEN) === '1'; if (!seen) localStorage.setItem(GUIDE_SEEN, '1'); } catch { /* storage unavailable */ }
          if (!seen) { setGuideStep(0); setPage('onboarding'); }
          else {
            const fields = await Promise.resolve().then(() => api.checkSettingFields(loadedSettings)).catch(() => null);
            let shown = false; try { shown = sessionStorage.getItem(GUIDE_SHOWN) === '1'; } catch { /* storage unavailable */ }
            if (!disposed && fields?.some(check => check.state === 'problem' && REQUIRED_FIELDS.includes(check.field)) && !shown) {
              try { sessionStorage.setItem(GUIDE_SHOWN, '1'); } catch { /* storage unavailable */ }
              setGuideStep(1); setPage('onboarding'); notifyProblem(m('Tool paths need fixing'), m('Some tool paths need fixing. The setup guide shows which.'));
            }
          }
          // Fire and forget: the shared hero tags file's check (reads only; the app never rewrites it by itself).
          void refreshHeroTags();
          void refreshItemsFile();
          void refreshMapTexturesFile();
        }
      } catch (cause) { if (!disposed) fail(m('Could not initialize the workspace'), cause); }
    })();
    return () => { disposed = true; alive.current = false; releaseLogs?.();releaseTimings?.(); window.clearInterval(timer);window.clearInterval(timingTimer); };
  }, [desktop, fail, showFailure]);
  /** Autosaves the project where it has unsaved changes; whether it had. */
  const autosaveNow = useCallback(() => {
    const current = documentRef.current; if (!desktop || !current || !dirtyRef.current) return false;
    autosaved.add(current.project.id); inTurn(() => api.autosaveProject(current)); return true;
  }, [desktop]);
  /** A page or a bar stopped with an error (`PageBoundary`): what is unsaved is autosaved at once, and Notifications and Logs keep the error. */
  const pageStopped = useCallback((page: string, cause: unknown, where: string) => {
    autosaveNow();
    setLogs(current => { const entry = pageErrorEntry(current, page, cause, where); return entry ? [...current, entry] : current; });
    if (desktop) sendPageError(api.logPageError, page, cause, where);
    const title = page === 'sidebar' ? m('The sidebar stopped because of an error') : page === 'topbar' ? m('The top bar stopped because of an error') : m('A page stopped because of an error'), said = cause instanceof Error ? cause.message : String(cause), stack = cause instanceof Error ? cause.stack ?? '' : '';
    setFocusEvent(pushEvent({kind: 'error', title, project: documentRef.current?.project.name, error: {title, own: {title: {text: title}}, reason: said, details: [`Page: ${page}`, said, stack, where.trim()].filter(Boolean).join('\n'), help: null}}));
  }, [autosaveNow, desktop, pushEvent]);
  // Autosave every few minutes while the project has unsaved changes.
  useEffect(() => {
    if (!desktop) return;
    const timer = window.setInterval(() => {
      autosaveNow();
    }, AUTOSAVE_MS);
    onWindowLost(autosaveNow);
    return () => window.clearInterval(timer);
  }, [desktop, autosaveNow]);
  useEffect(() => { if (!toast) return; const timer = window.setTimeout(() => setToast(''), 4000); return () => window.clearTimeout(timer); }, [toast]);

  const askDiscard = (...lines: string[]) => ask(lines.filter(Boolean).join('\n\n'), {title:t('Unsaved project'),kind:'warning',okLabel:t('Discard changes'),cancelLabel:t('Keep editing')});
  const discardProject = useCallback(async () => !projectDirty && !held || await askDiscard(heldNote(held), projectDirty ? t('This project has unsaved changes. Discard them and continue?') : t('Discard this and continue?')), [projectDirty, held]);
  /** Before Prepare model goes back to the project's own model file. */
  const discardHeld = useCallback(async () => !heldRef.current || await askDiscard(heldNote(heldRef.current), t('Discard this and continue?')), []);
  const saveProject = useCallback(async (saveAs = false) => {
    if (!document || active.current) return;
    await run(m('Could not save the project'), async () => {
      const path = !saveAs && document.path ? document.path : await saveFor('project',{title:t('Save project'),defaultPath:document.path ?? `${document.project.name}.dmb.json`,filters:[{name:t('Deadlock Mod Builder project'),extensions:['json']}]});
      if (!path) return;
      // Save as… of a saved project: to another file the backend saves a copy with its own id that
      // does not share this project's prepared files (to the same file it is a plain save).
      const value = saveAs && document.path ? await api.saveProjectAs(path, document.project, document.path) : {document:await api.saveProject(path, document.project),copy:false,prepare_again:false};
      // The file leaves out the pictures Analyze found; the page keeps offering them.
      const saved = {...value.document, project: withFoundImages(document.project, value.document.project)};
      if (!value.copy) keepAnalyzed(document.project, saved.project);
      setDocument(saved); markSaved(value.document.project, document.project, saved.project); forgetAutosaves(saved.project.id);
      // The message goes after a few seconds; what was not saved stays to read in Notifications, opened there.
      const waiting = heldRef.current, tellWaiting = () => { if (waiting) setFocusEvent(pushEvent({kind: 'warning', operation: SAVED_WITHOUT, title: m('Project saved'), project: saved.project.name, lines: [heldLine(waiting)]})); };
      if (!value.copy) { notify(waiting ? t('Project saved. {note}', {note: heldNote(waiting)}) : t('Project saved')); tellWaiting(); return; }
      // The first project's file stays as it was saved; its unsaved changes are in the copy now.
      forgetAutosaves(document.project.id); history.fence();
      setSummary(null);setPreview(null);setInspection(null);setPrepared(null);setOriginalValidation(null);setBuildResult(null);setInstalled(null);
      // The gun project of the project it was saved from stays that project's (`save_copy::leave_gun_projects`).
      const gun=m("Make its gun model again on Prepare model → Gun: the copy does not use the gun project of the project it was saved from, and until then it is built with the hero's own gun.");
      if (value.prepare_again || value.gun_again) {
        const lines=[...(value.prepare_again?[m('The copy has its own files: prepare the model again for it, and its ability objects, reload door and clips made from your animation if it has them. The project it was saved from is unchanged.')]:[]),...(value.gun_again?[gun]:[])];
        pushEvent({kind:'success',operation:'save-as',title:m('Saved as a copy'),project:saved.project.name,lines,open:{label:m('Open Prepare model'),page:'prepare'}});
        notify(!value.gun_again?t('Saved as a copy. Prepare the model again for it, and its ability objects, reload door and clips made from your animation, if any.')
          :value.prepare_again?t('Saved as a copy. Prepare the model and its gun model again for it, and its ability objects, reload door and clips made from your animation, if any.')
          :t('Saved as a copy. Make its gun model again on Prepare model → Gun.'));
      } else notify(waiting ? t('Project saved. {note}', {note: heldNote(waiting)}) : t('Project saved'));
      tellWaiting();
    });
  }, [document, run, notify, pushEvent]);
  // Once nothing waits for a check any more, the row that says so is no longer true.
  useEffect(() => { if (!held) dropEvents(SAVED_WITHOUT); }, [held, dropEvents]);
  /** Save inside an operation that is already running (no second busy state); resolves to the saved path. */
  const saveDuringOperation = useCallback(async () => {
    const current = documentRef.current;
    if (!current) return undefined;
    const path = current.path ?? await saveFor('project',{title:t('Save project'),defaultPath:`${current.project.name}.dmb.json`,filters:[{name:t('Deadlock Mod Builder project'),extensions:['json']}]});
    if (!path) return undefined;
    const written = await api.saveProject(path, current.project), saved = {...written, project: withFoundImages(current.project, written.project)};
    keepAnalyzed(current.project, saved.project);
    setDocument(saved); markSaved(written.project, current.project, saved.project); forgetAutosaves(saved.project.id);
    return saved.path ?? path;
  }, []);
  /** Open… (a file window), or a known project file such as one Installed mods names. */
  const openProject = useCallback(async (chosen?: string) => {
    if (active.current) return;
    await run(m('Could not open the project'), async () => {
      if (!await discardProject()) return;
      const path = chosen ?? await openFor('project',{title:t('Open project'),multiple:false,filters:[{name:t('Deadlock Mod Builder project'),extensions:['json']}]});
      if (typeof path !== 'string') return;
      const loaded = await api.openProject(path);
      leaveProject(); newPreparePage(); setDocument(loaded); history.fence(); markSaved(loaded.project); setSummary(null);setPreview(null);setInspection(null);setPrepared(null);setOriginalValidation(null);setBuildResult(null);setInstalled(null); setPage('project'); notify(t('Project opened'));
    });
  }, [run, discardProject, notify]);
  const newProject = useCallback(async () => {
    if (active.current) return;
    await run(m('Could not create a project'), async () => {
      if (!await discardProject()) return;
      const fresh = await api.newProject(); leaveProject(); newPreparePage(); setDocument(fresh); history.fence(); markSaved(fresh.project); setSummary(null);setPreview(null);setInspection(null);setPrepared(null);setOriginalValidation(null);setBuildResult(null);setInstalled(null); setPage('project');
    });
  }, [run, discardProject]);
  const analyze = useCallback(async (path: string) => {
    if (!document || active.current) return;
    await run(m('Model analysis did not complete'), async () => {
      try {
        const result = await api.analyze(path);
        void scanSlots();
        setSummary(result.summary);setPreview(null);setInspection(null); setReport(result.timings);
        setDocument(current => current ? {...current,project:{...current.project,dmx:result.summary.path}} : current); history.fence();
        if (document.project.dmx !== result.summary.path) setProjectDirty(true);
        setPage('appearance'); notify(t('Model analysis complete'));
      } finally { try { const latest = await api.latestTimings(); if (latest) setReport(latest); } catch (cause) { fail(m('Could not retrieve the timing report'), cause); } }
    }, true);
  }, [document, run, notify, fail]);
  /** Automatic preparation of a Blender, FBX, glTF or MMD model. A gun in a separate file is asked
   * for first: the fields are locked while preparation runs. */
  const startPreparation = useCallback(async (path: string) => {
    const current = documentRef.current;
    if (current && !current.project.preparation_options.weapon_source) {
      let wants = false;
      try { wants = await ask([
        t('Gun in the same file as your character? Click “Continue”: the app finds it by itself.'),
        t('Gun in a file of its own? Click “Choose gun file…” and it is prepared together with your character.'),
        t('You can check, add or change the gun later on the Gun tab.'),
      ].join('\n\n'), {title:t('Your gun'), kind:'info', okLabel:t('Choose gun file…'), cancelLabel:t('Continue')}); } catch { wants = false; }
      if (wants) {
        try {
          const gun = await openFor('gun-file',{title:t('Choose the gun file'), multiple:false, filters:[{name:t('Gun file'), extensions:[...GUN_EXTENSIONS]}]});
          if (typeof gun === 'string') {
            const checked = await api.validateAssetPath(gun, 'weapon');
            const latest = documentRef.current;
            if (latest) {
              const next = {...latest, project:{...latest.project, preparation_options:JSON.parse(JSON.stringify({...latest.project.preparation_options, weapon_source:checked, weapon:undefined, reviewed:false}))}};
              documentRef.current = next; setDocument(next); setProjectDirty(true); projectHistory.record(latest.project, next.project);
            }
          }
        } catch (cause) { fail(m('The gun file could not be used'), cause); }
      }
    }
    setPage('prepare');
    window.dispatchEvent(new CustomEvent('dmb-model-source', {detail:{path, auto:true}}));
  }, [fail]);
  // Choose model file… runs one at a time: further clicks while its file window or the gun question is open do nothing.
  const choosingModel = useRef(false);
  const chooseModel = useCallback(async () => {
    if (active.current || !document || choosingModel.current) return;
    choosingModel.current = true;
    try {
      const path = await openFor('model-source',{title:t('Select replacement model'),multiple:false,filters:[{name:t('Models'),extensions:['dmx',...SOURCE_EXTENSIONS]}]});
      // Blender, FBX, glTF and MMD models are inspected and prepared automatically (step 2).
      if (typeof path === 'string') {if(/\.dmx$/i.test(path))await analyze(path);else await startPreparation(path);}
    } catch (cause) { fail(m('Could not choose a model'), cause); }
    finally { choosingModel.current = false; }
  }, [analyze, document, fail, startPreparation]);
  /** Prepare the current model again from the start (for example with a new gun file). */
  const prepareAgain = useCallback(() => {
    setPage('prepare');
    const path = documentRef.current?.project.preparation_source;
    if (path) window.dispatchEvent(new CustomEvent('dmb-model-source', {detail:{path,auto:true}}));
  }, []);
  const startPreparationRef = useRef(startPreparation);
  useEffect(() => { startPreparationRef.current = startPreparation; }, [startPreparation]);
  const analyzeRef = useRef(analyze);
  useEffect(() => { analyzeRef.current = analyze; }, [analyze]);
  useEffect(() => {
    if (!desktop) return;
    let disposed = false; let release: UnlistenFn | undefined;
    void getCurrentWindow().onDragDropEvent(event => {
      const payload = event.payload;
      const target='position' in payload?window.document.elementFromPoint(payload.position.x/window.devicePixelRatio,payload.position.y/window.devicePixelRatio)?.closest('[data-native-drop]'):null;
      if (payload.type === 'enter') {
        // Enter usually happens outside the intended drop zone. Navigating here
        // unmounts that zone before the user can reach it (including Extras).
        // Keep the current page; an accepted model drop handles navigation.
        setDrag(!target && payload.paths.length === 1 && /\.dmx$/i.test(payload.paths[0]) ? basename(payload.paths[0]) : null);
      } else if (payload.type === 'leave') setDrag(null);
      else if (payload.type === 'drop') {
        setDrag(null);
        if(target){target.dispatchEvent(new CustomEvent('dmb-file-drop',{detail:payload.paths}));return;}
        if(payload.paths.length===1&&isSourceModel(payload.paths[0])&&!active.current){void startPreparationRef.current(payload.paths[0]);}
        else if (payload.paths.length !== 1 || !/\.dmx$/i.test(payload.paths[0])) showFailure(m('Could not import the dropped file'), m('Drop one local file with the .dmx extension, or a Blender, GLB, glTF, FBX or MMD (.pmx, .pmd) source.'), true, true);
        else if (active.current) showFailure(m('An operation is already running'), m('Wait for the current operation to finish or cancel it, then drop the model again.'), false, true);
        else void analyzeRef.current(payload.paths[0]);
      }
    }).then(unlisten => { if (disposed) unlisten(); else release = unlisten; }).catch(cause => fail(m('Drag and drop could not be enabled'), cause));
    return () => { disposed = true; release?.(); };
  }, [desktop, fail, showFailure]);
  useEffect(() => {
    if (!desktop) return;
    let disposed = false; let release: UnlistenFn | undefined;
    void getCurrentWindow().onCloseRequested(async event => {
      if (active.current||nativeActive.current) { event.preventDefault(); notify(t('Finish or cancel the current operation before closing.')); return; }
      if (projectDirty || settingsDirty || held) {
        event.preventDefault();
        if (await ask([heldNote(held), projectDirty || settingsDirty ? t('There are unsaved changes. Close without saving?') : t('Close anyway?')].filter(Boolean).join('\n\n'),{title:t('Unsaved changes'),kind:'warning',okLabel:projectDirty||settingsDirty?t('Close without saving'):t('Close'),cancelLabel:t('Keep editing')})) { leaveProject(); await getCurrentWindow().destroy(); }
      } else leaveProject();
    }).then(unlisten => { if (disposed) unlisten(); else release = unlisten; }).catch(cause => fail(m('Could not register close protection'), cause));
    return () => { disposed = true; release?.(); };
  }, [desktop, projectDirty, settingsDirty, held, notify, fail]);
  useEffect(() => {
    const keydown = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || !desktop) return;
      if (event.key.toLowerCase() === 's') { event.preventDefault(); void saveProject(event.shiftKey); }
      if (event.key.toLowerCase() === 'o') { event.preventDefault(); void openProject(); }
      if (event.key.toLowerCase() === 'n') { event.preventDefault(); void newProject(); }
      if (event.key.toLowerCase() === 'b' && !event.shiftKey) { event.preventDefault(); setPage('build'); window.setTimeout(() => window.dispatchEvent(new CustomEvent('dmb-build-shortcut')), 0); }
      const step = ['1','2','3','4','5','6'].indexOf(event.key);
      if (step >= 0 && !event.shiftKey && !event.altKey) { event.preventDefault(); setPage(STEP_PAGES[step]); }
    };
    window.addEventListener('keydown', keydown);
    return () => window.removeEventListener('keydown', keydown);
  }, [desktop, saveProject, openProject, newProject]);

  async function discoverComponents(extrasOnly=false){if(!document)return;const requested=document.project;await run(m('Character asset discovery did not complete'),async()=>{const next=await (extrasOnly?api.discoverExtras(requested):api.discoverComponents(requested));if(documentRef.current?.project.id===requested.id&&documentRef.current.project.original_model===requested.original_model)setCatalog(next);heroAssetsLoaded(next,settings?.pak??'',catalog!==null);askHeroAnswersAgain();askGameNamesAgain();notify(t('Character assets loaded.'));},true);}
  async function saveOutfit(){if(!document)return;await run(m('Outfit could not be saved'),async()=>{const path=await saveFor('outfit-preset',{title:t('Save outfit preset'),defaultPath:`${document.project.name}.outfit.json`,filters:[{name:t('Outfit preset'),extensions:['json']}]});if(path){await api.outfitSave(document.project,path,document.project.name);notify(t('Outfit preset saved.'));}});}
  async function loadOutfit(){if(!document)return;await run(m('Outfit could not be loaded'),async()=>{const path=await openFor('outfit-preset',{title:t('Load outfit preset'),multiple:false,filters:[{name:t('Outfit preset'),extensions:['json']}]});if(typeof path==='string'){updateProject(await api.outfitLoad(document.project,path));setSummary(null);setPreview(null);notify(t('Outfit preset loaded. Review its choices.'));}});}
  // The slot status (which Build checks) is read again for the chosen slot: choosing the slot it already had (pak09
  // deleted from the addons folder, Find free slot picks 9 again) changes nothing else that would rescan.
  async function chooseFreeSlot(){if(!document)return;await run(m('Could not choose a free VPK slot'),async()=>{const value=await api.chooseFreeSlot(document.project);const project={...document.project,vpk_number:value.slot};updateProject(project);await scanSlots(project);notify(t('Selected available slot: {file}', {file: value.filename}));});}
  async function buildProject(overwriteOutput:boolean,overwriteInstall:boolean){if(!document||active.current)return;
    // Common causes of failed builds, before a long build starts; the user may build anyway.
    // A build installs only when it packages a VPK with Install ticked (the running game matters only then).
    const installs=document.project.build_vpk&&document.project.install;
    let warnings:string[]=[];try{warnings=(await api.prebuildWarnings(installs))??[];}catch{warnings=[];}
    // The warnings come from the backend as they are; only the question is the app's own.
    if(warnings.length&&!await ask(`${warnings.map(w=>`• ${w}`).join('\n\n')}\n\n${t('Build anyway?')}`,{title:t('Before building'),kind:'warning',okLabel:t('Build anyway'),cancelLabel:t('Cancel')}))return;
    const name=document.project.name;
    await run(m('Build did not complete'),async()=>{setBuildResult(null);
      // The build's own check refused what still needs a choice (readiness BUILD_REFUSALS): the kept list no longer allows Build until Analyze.
      const value=await api.buildProject(document.project,overwriteOutput,overwriteInstall,document.path).catch(cause=>{if(buildRefused(cause))setInspection(prev=>prev?{...prev,refused:true,built:undefined}:prev);throw cause;});const analyzed=document.project;
      // The build saves the project before and after building: into the user's own file when it has one, else into
      // the workspace. Only the user's own file makes the project saved; a project never saved by the user stays unsaved.
      const ownFile=document.path!==null;
      const built=withFoundImages(document.project,value.project);
      setDocument({project:built,path:ownFile?value.path:null});history.fence();
      if(ownFile)markSaved(value.project,built);else if(!sameContent(analyzed,built))setProjectDirty(true);
      // The build checked exactly the analyzed inputs; what it records in the project is not a change to analyze again.
      // From a kept analysis (Build & install) the build's own analysis passed: record what it checked.
      setInspection(prev=>prev&&sameContent(prev.project,analyzed)?{...prev,project:built}:prev?{...prev,built}:prev);if(ownFile)forgetAutosaves(value.project.id);setBuildResult(value.result);if(value.result.installed){void refreshHeroTags();void refreshItemsFile();void refreshMapTexturesFile();}if(value.result.compiled||value.result.vpk)saveBuildRecord(value.project);notify(value.result.installed?t('Verified VPK installed.'):value.result.vpk?t('Verified VPK published.'):value.result.compiled?t('Compilation completed; no VPK was requested.'):t('Source preparation completed; no compilation was requested.'));
      const {kind,lines:ownLines,...ownMore}=writeNotice(value);
      pushEvent({kind,operation:'build',title:m('Build completed'),project:value.project.name||name,lines:[builtMessage(value.result),...ownLines],...ownMore,paths:value.result.vpk?[{label:m('Output'),path:value.result.vpk}]:value.result.prepared?[{label:m('Files'),path:value.result.prepared}]:[],open:{label:m('Open Build & install'),page:'build'}});},true);}
  async function installProject(selected:string|null,overwrite:boolean){if(!document)return;await run(m('Installation did not complete'),async()=>{const path=selected??await openFor('vpk',{title:t('Select VPK to validate and install'),multiple:false,filters:[{name:t('VPK archive'),extensions:['vpk']}]});if(typeof path!=='string')return;setInstalled(null);const value=await api.installProject(document.project,path,overwrite);setInstalled(value.path);
    // The last build's own VPK, installed now: its card and summary read installed.
    setBuildResult(last=>last&&last.vpk===path?{...last,installed:value.path}:last);notify(t('VPK validated and installed.'));void refreshHeroTags();void refreshItemsFile();void refreshMapTexturesFile();
    const {kind,lines:ownLines,...ownMore}=writeNotice(value);
    pushEvent({kind,operation:'install',title:m('Mod installed'),project:document.project.name,lines:[{text:m('The VPK was validated and installed as {file}.'),values:{file:basename(value.path)}},...ownLines],...ownMore,paths:[{label:m('Installed'),path:value.path}],open:{label:m('Open Build & install'),page:'build'}});},true);}
  /** The game's addons folder and the output folder, read again (Analyze, Build & install). */
  async function scanSlots(project=documentRef.current?.project){if(!project)return;const scan=++slotScan.current;try{const value=await api.vpkSlots(project);if(scan===slotScan.current)setSlots(value);}catch{if(scan===slotScan.current)setSlots(null);}}
  /** Analyze project; resolves to the new report, or null when it did not run or did not finish. */
  async function inspectProject():Promise<ProjectInspection|null>{if(!document)return null;let finished:ProjectInspection|null=null;await run(m('Project analysis did not complete'),async()=>{
    setInspection(null);const value=await api.inspectProject(document.project);finished=value.report;updateProject(value.project);setInspection({report:value.report,project:value.project});if('dmx' in value.report)setSummary({...value.report.dmx,path:value.project.dmx});await scanSlots();const review='needs_review' in value.report&&value.report.needs_review;notify(review?t('Review the analysis before building.'):t('Project analysis complete.'));
    // A report that waits for the user's choice is a warning (the same flag the Build page reads).
    pushEvent({kind:review?'warning':'success',operation:'analyze',title:m('Analysis finished'),project:value.project.name,lines:[review?m('Some items need your choice before building. Review them on Build & install.'):m('Project analysis complete.')],open:{label:m('Open Build & install'),page:'build'}});
  },true);return finished;}
  async function prepareProject(offline:boolean){if(!document)return;await run(m('Source preparation did not complete'),async()=>{const value=await api.prepareProject(document.project,offline);updateProject(value.project);setPrepared(value.prepared);notify(t('Compiler source files prepared.'));},true);}
  async function validateOriginal(compile:boolean){if(!document)return;await run(m('Original model test did not complete'),async()=>{setOriginalValidation(await api.validateOriginal(document.project,compile));notify(compile?t('Original test completed. Review the native receipt.'):t('Original compiler plan inspected.'));},true);}
  async function importSourcePackage(){
    if(!document)return;
    await run(m('Source package import did not complete'),async()=>{
      const path=await openFor('source-package',{title:t('Import source package'),multiple:false,filters:[{name:t('Verified source package'),extensions:['zip']}]});
      if(typeof path!=='string')return;
      const project=await api.importSourcePackage(path,document.project);
      updateProject(project);setSummary(null);setPreview(null);notify(t('Source package imported and verified'));
    },true);
  }
  async function analyzeMaterials(){
    if(!document)return;
    await run(m('Material analysis did not complete'),async()=>{updateProject(await api.analyzeMaterials(document.project));notify(t('Material analysis complete. Review assignments before building.'));},true);
  }
  async function detectSettings(extraRoot=false){
    if(!settings)return;
    await run(m('Tool detection did not complete'),async()=>{
      const roots:string[]=[];
      if(extraRoot){const selected=await openFor('tools-folder',{title:t('Search for installed tools'),directory:true,multiple:false});if(typeof selected!=='string')return;roots.push(selected);}
      const detected=await api.detectSettings(settings,roots);setSettings(detected);setSetupStatus(null);setSetupStatus(await api.setupStatus(detected));notify(t('Detection complete. Review and save settings.'));
    },true);
    askFields();
  }
  async function checkSetup(){if(settings)await run(m('Could not check tool paths'),async()=>{setSetupStatus(null);setSetupStatus(await api.setupStatus(settings));});askFields();}
  async function verifySetup(){if(settings)await run(m('Could not save and check tools'),async()=>{setSetupStatus(null);const changed=toolsChanged(settings);await api.saveSettings(settings);setSavedSettings(settings);if(changed)setInspection(null);setSetupStatus(await api.setupStatus(settings));notify(t('Settings saved and tool locations checked.'));});askFields();}
  /** Test my setup with the paths on screen (saved or not). */
  async function testSetup(){
    if(!settings)return undefined;
    const value=await run(m('Test my setup'),()=>api.testSetup(settings));
    askFields();
    if(value?.passed)pushEvent({kind:'success',operation:'setup-test',title:m('Setup test passed'),lines:[m('Every check of Test my setup passed.'),...(value.notes??[])],open:{label:m('Open Settings'),page:'settings'}});
    else if(value){
      // The panel shows each failed step in place; the notification names them and keeps their details.
      // The step names come from the backend in English: the shown title lists them in the interface
      // language with its list mark, the English title (Copy for support) with ", ". A passed test
      // keeps the notes on optional tools that are not set (drawn in the interface language).
      const failed=value.steps.filter(step=>!step.passed),steps=failed.map(step=>step.name);
      const own={title:steps.length?{text:m('Failed: {steps}.'),values:{steps:nameList(steps.map(shownSetupLine))}}:{text:m('Failed: a check.')}};
      const english=new Intl.ListFormat('en',{type:'unit',style:'short'}).format(steps);
      const record:ErrorRecord={own,title:`Failed: ${english||'a check'}.`,details:failed.map(step=>[`${step.name}: ${step.detail}`,step.error?errorText(step.error):''].filter(Boolean).join('\n')).join('\n\n'),help:failed.map(step=>errorHelp(step.error)).find(Boolean)??null};
      // The help's translations come from the same step (the title is the app's own).
      const translations=errorTranslations(failed.find(step=>errorHelp(step.error))?.error);
      if(translations)record.translations=translations;
      setFocusEvent(pushEvent({kind:'error',title:m('Setup test failed'),error:record}));
    }
    return value;
  }
  /** Loads the 3D preview (the prepared model, or another mesh to inspect). Resolves to whether it
   * started (false while another operation runs). `quiet`: loaded by Load 3D previews
   * automatically, so no "Preview loaded" toast. */
  async function loadPreview(path=document?.project.dmx,stay=false,quiet=false){if(!path)return false;let started=false,loaded=false;const model=document?.project.dmx??'';await run(m('Preview could not be loaded'),async()=>{started=true;const buffer=await api.preview(path);setPreview(decodePreview(buffer));setPreviewModel(model);loaded=true;if(!stay)setPage('appearance');if(!quiet)notify(t('Preview loaded'));},true,true,quiet);if(started&&!loaded&&quiet)autoFailed.current.add(`${document?.project.id}:${path}`);return started;}
  // Load 3D previews automatically (Settings → Appearance): the pages load their view by themselves.
  // A prepared model whose automatic load failed is not loaded by itself again this session, on
  // either page (Appearance & weapons and Physics & preview share the one preview).
  const autoFailed=useRef(new Set<string>());
  const autoPreviews=Boolean(savedSettings?.auto_previews);
  const autoLoadPreview=autoPreviews?async()=>autoFailed.current.has(`${document?.project.id}:${document?.project.dmx}`)?true:loadPreview(undefined,true,true):undefined;
  const previewCurrent=!preview||previewModel===(document?.project.dmx??'');
  // Appearance & weapons and Physics & preview draw your model without the separate parts
  // switched off on Mesh mapping (Mesh mapping itself draws them faint on request).
  const ownParts=document?.project.own_parts;
  const shownPreview=useMemo(()=>withoutOffParts(preview,ownParts),[preview,ownParts]);
  // Physics & preview (Still and Movement) also leaves out your meshes no render node uses, as the
  // game does (`meshesLeftOut`: only with a model report and a finished mapping). Kept as one string
  // so the scene stays the same object while that list does not change.
  const leftOut=document?meshesLeftOut(shownPreview,mappingReport,document.project.meshes,document.project.lod_strategy).join('\n'):'';
  const physicsPreview=useMemo(()=>withoutMeshes(shownPreview,leftOut?leftOut.split('\n'):[]),[shownPreview,leftOut]);
  // `runningShown`: what the page shows as running (with the settings an operation wrote already in place).
  const waitingChoices=useRef<Partial<Settings>>({}),runningShown=useRef(false);
  chooseViewLook.current=look=>{void savePreference({view_backdrop:look});};
  /** Saves one Appearance preference at once (not with the tool paths), as the theme is. Resolves to whether it was saved.
   * While an operation runs the choice is shown and waits: the backend refuses a save beside one. It is written with
   * the settings as they are by then; of several choices of one kind only the last is. */
  async function savePreference(values:Pick<Settings,'default_fit_mode'|'default_arms'|'default_breast_motion'|'auto_previews'|'language'|'theme_effect'|'theme_effect_strength'|'theme_effect_motion'|'theme_gradient'|'view_backdrop'>){
    if(!savedRef.current||!settings)return false;
    // The saved settings plus this choice (never the unsaved tool paths); the ref keeps two quick changes.
    // Shown at once; set back when it could not be saved.
    const saved=savedRef.current;
    const before={default_fit_mode:saved.default_fit_mode,default_arms:saved.default_arms,default_breast_motion:saved.default_breast_motion,auto_previews:saved.auto_previews,language:saved.language,theme_effect:saved.theme_effect,theme_effect_strength:saved.theme_effect_strength,theme_effect_motion:saved.theme_effect_motion,theme_gradient:saved.theme_gradient,view_backdrop:saved.view_backdrop};
    const back=Object.fromEntries(Object.keys(values).map(key=>[key,before[key as keyof typeof before]]));
    savedRef.current={...savedRef.current,...values};
    setSettings(current=>current?{...current,...values}:current);
    setSavedSettings(current=>current?{...current,...values}:current);
    const waiting=waitingChoices.current;Object.assign(waiting,values);
    const kinds=Object.keys(values) as (keyof typeof values)[];
    for(let waited=false;;waited=true){
      while(active.current||runningShown.current){waited=true;await pause(SAVE_TURN_MS);}
      if(!alive.current)return false;
      // Written together with a later choice.
      if(!kinds.some(kind=>kind in waiting))return true;
      const sent={...waiting};
      if(waited){
        // What ran may have saved the settings without this choice.
        savedRef.current={...savedRef.current,...sent};
        setSettings(current=>current?{...current,...sent}:current);
        setSavedSettings(current=>current?{...current,...sent}:current);
      }
      const settle=()=>{for(const kind of Object.keys(sent) as (keyof typeof sent)[])if(waiting[kind]===sent[kind])delete waiting[kind];};
      try{if(desktop)await api.saveSettings(savedRef.current);settle();return true;}
      catch(cause){
        if(isBusy(cause)){await pause(SAVE_TURN_MS);continue;}
        settle();giveBack(cause);return false;
      }
    }
    function giveBack(cause:unknown){
      if(savedRef.current)savedRef.current={...savedRef.current,...back};
      setSettings(current=>current?{...current,...back}:current);
      setSavedSettings(current=>current?{...current,...back}:current);
      fail(m('The setting could not be saved'),cause);
    }
  }
  // The interface language (Settings → General → Language, the guide's first card, the offer):
  // applied at once and saved like the other Appearance preferences; set back when it could not be saved.
  useLanguage();
  // The game's own hero and item names in the interface language (shown only; asked when the
  // language is not English, again when it or the saved game archive changes).
  useGameNamesSource(savedSettings!==null,savedSettings?.pak??'');
  useGameNames();
  const [languageOffer,setLanguageOffer]=useState(false);
  async function chooseLanguage(next:Language){
    const before=getLanguage();
    setLanguageOffer(false);
    await setLanguage(next);
    if(!await savePreference({language:next}))await setLanguage(before);
  }
  // Once the settings are read: the saved language wins; without one, a first start follows
  // Windows (and saves it), and an existing user on Chinese Windows is offered Chinese once.
  const [launch]=useState(launchFacts);
  const languageSettled=useRef(false);
  useEffect(()=>{
    if(!savedSettings||languageSettled.current)return;
    languageSettled.current=true;
    const decision=decideLanguage(savedSettings.language,isFirstStart(launch,savedSettings),windowsLanguage());
    if(decision.language!==getLanguage())void setLanguage(decision.language);
    if(decision.persist)void savePreference({language:decision.language});
    if(decision.offer&&!offerSeen()){markOfferSeen();setLanguageOffer(true);}
  },[savedSettings]);
  /** A change of the project. A hand edit is a step of the undo history; a change an operation
   * makes (while `run` is active: preparing, Analyze, a loaded outfit …) is a fence, unless the page
   * says that it only changes choices (`step`, see `keepStep`). Choosing another hero is applied after its operation, as a
   * step (`selectHero`). */
  function updateProject(project:Project,step?:ProjectStep){const current=documentRef.current;if(!current)return;if(current.project!==document?.project){notifyProblem(m('Selection not applied'),m('Project changed while the selection was being checked. Please select it again.'));return;}const next={...current,project};documentRef.current=next;setDocument(next);markAgainstSaved(project);keepStep(projectHistory,current.project,project,active.current,step);}
  // Make a copy for another hero: what it carried (shown above Prepare model), and the source
  // to check once the copy's Prepare model page has mounted (it is keyed by the project id).
  // `model` is the hero the copy was made for: the notice shows only while the project still has that hero.
  const [copyNotice,setCopyNotice]=useState<(CopyNotice&{id:string;model:string})|null>(null);
  const [pendingSource,setPendingSource]=useState<{id:string;path:string}|null>(null);
  useEffect(()=>{if(!pendingSource||document?.project.id!==pendingSource.id)return;setPendingSource(null);window.dispatchEvent(new CustomEvent('dmb-model-source',{detail:{path:pendingSource.path,auto:true}}));},[pendingSource,document?.project.id]);
  useEffect(()=>{if(copyNotice&&document?.project.id!==copyNotice.id)setCopyNotice(null);},[copyNotice,document?.project.id]);
  /** A new, unsaved project for `hero` with this character's choices; this project is not changed. */
  async function copyForHero(hero:HeroRecord){if(!document||active.current)return;const original=document.project;await run(m('The copy for another hero could not be made'),async()=>{
    if((projectDirty||held)&&!await ask([held&&`${heldNote(held)} ${t('The copy does not get this either.')}`,projectDirty?t('This project has unsaved changes. The copy includes them, but the project file keeps only what was last saved. Make the copy anyway?'):t('Make the copy anyway?')].filter(Boolean).join('\n\n'),{title:t('Unsaved project'),kind:'warning',okLabel:t('Make the copy'),cancelLabel:t('Keep editing')}))return;
    // The orientation that Prepare model shows for a project that holds none itself (`asked_turn`): the copy has no preparation to tell it.
    let from=original;
    if(original.preparation_report&&!turnOf(original.preparation_options)){
      const turn=await recordedTurnOf(original);
      if(turn)from={...original,preparation_options:{...original.preparation_options,source_rotation:turn}};
    }
    const value=await api.copyProjectForHero(from,hero.path);
    let project=value.project;
    // A free VPK slot for the copy (the original keeps its own); Build & install checks it again.
    try{const slot=await api.chooseFreeSlot(project);if(slot?.slot)project={...project,vpk_number:slot.slot};}catch{/* the default slot stays */}
    const next={path:null,project};newPreparePage();documentRef.current=next;setDocument(next);history.fence();markNeverSaved();
    setSummary(null);setPreview(null);setInspection(null);setPrepared(null);setOriginalValidation(null);setBuildResult(null);setInstalled(null);setSlots(null);
    const notice:CopyNotice={...value.report,to:project.hero_name};setCopyNotice({...notice,id:project.id,model:project.original_model});
    pushEvent({kind:'success',operation:'hero-copy',title:m('Copy made for {hero}'),titleValues:{hero:project.hero_name},project:project.name,lines:copyMessages(notice),open:{label:m('Open Prepare model'),page:'prepare'}});
    setPage('prepare');
    if(project.preparation_source)setPendingSource({id:project.id,path:project.preparation_source});
    notify(t('Copy made for {hero}. Save it as a new project.', {hero: shownHero(project.hero_name)}));
  });}
  /** Another hero for this project. Choosing it writes no file, so it is a step of the undo
   * history (applied after the operation, not as a fence): Undo brings the old hero back with
   * its prepared model. */
  async function selectHero(hero:HeroRecord){if(!document)return;const project=await run(m('Could not select the character'),()=>api.selectHero(document.project,hero.path));if(!project)return;updateProject(withKeptChoices(document.project,project));projectHistory.history.seal();setSummary(null);setPreview(null);notify(t('Character selected'));}
  async function openReport() {
    await run(m('Could not open the timing report'), async () => {
      const path = await openFor('timing-report',{title:t('Open step timing report'),multiple:false,filters:[{name:t('Timing report'),extensions:['json']}]});
      if (typeof path === 'string') { setReport(await api.timings(path)); notify(t('Timing report opened')); }
    },false,false);
  }
  async function copyLog() { await run(m('Could not copy the log'), async () => { const text = await api.logText(); await navigator.clipboard.writeText(text+ownLogText(logs, text)); notify(t('Session log copied')); }); }
  async function saveLog() { await run(m('Could not save the log'), async () => { const path = await saveFor('log',{title:t('Save complete log'),defaultPath:logFileName(new Date())}); if (path) { await api.saveLog(path); notify(t('Full log saved')); } }); }
  async function persistSettings() { if (settings) await run(m('Could not save settings'), async () => { const changed = toolsChanged(settings); await api.saveSettings(settings); setSavedSettings(settings); if (changed) setInspection(null); notify(t('Settings saved')); }); }
  async function cancel() { try { await api.cancel(); notify(t('Cancellation requested')); } catch (cause) { fail(m('Could not cancel the operation'), cause); } }
  const backendBusy=backendRunning;
  const running=Boolean(busy)||backendBusy;runningShown.current=running;
  // Step timings → Run: the back end keeps the runs of the open project; the page lists them, read again when a
  // run ends, the project changes or the page opens.
  const timingProjectId=document?.project.id??null;
  useEffect(()=>{if(!desktop)return;Promise.resolve().then(()=>api.timingProject(timingProjectId)).catch(()=>undefined);},[desktop,timingProjectId]);
  const [timingRuns,setTimingRuns]=useState<TimingRun[]>([]);
  const endedRun=report&&report.status!=='running'?report.run_id:null;
  const onTimings=page==='timings';
  useEffect(()=>{if(!desktop||!timingProjectId){setTimingRuns([]);return;}let current=true;Promise.resolve().then(()=>api.timingRuns(timingProjectId)).then(value=>{if(current)setTimingRuns(Array.isArray(value)?value:[]);}).catch(()=>undefined);return()=>{current=false;};},[desktop,timingProjectId,endedRun,onTimings]);
  useEffect(()=>{if(!running||!desktop)return;let current=true;Promise.resolve().then(()=>api.operationDurations()).then(value=>{if(current&&value)setDurations(value);}).catch(()=>undefined);const timer=window.setInterval(()=>setNow(Date.now()),1000);return()=>{current=false;window.clearInterval(timer);};},[running,desktop]);
  const remaining=running&&report?.status==='running'?timeLeftParts(durations[report.operation],report.started_utc,now):null;
  const progress=running&&report?.status==='running'?progressFraction(durations[report.operation],report.started_utc,now):null;
  // A finished operation fills the bar for a moment: green when it worked.
  const [finished,setFinished]=useState<'succeeded'|'failed'|null>(null);
  const wasRunning=useRef(false);
  // The report that was current when the run began, unless that one was still running (then it is
  // this run's own): a run that starts no backend operation must not show an earlier one's result.
  const reportAtStart=useRef<string|null>(null);
  const reportKey=(value:TimingReport|null)=>value?`${value.operation}\u0000${value.run_id}\u0000${value.started_utc}`:null;
  useEffect(()=>{
    if(running){if(!wasRunning.current){wasRunning.current=true;failedDuringRun.current=false;reportAtStart.current=report?.status==='running'?null:reportKey(report);}setFinished(null);return;}
    if(!wasRunning.current)return;
    wasRunning.current=false;
    const own=report!==null&&reportKey(report)!==reportAtStart.current;
    setFinished(own?(report?.status==='succeeded'?'succeeded':report?.status==='failed'?'failed':null):failedDuringRun.current?'failed':'succeeded');
    const timer=window.setTimeout(()=>setFinished(null),2500);
    return()=>window.clearTimeout(timer);
  },[running,report?.status]);
  const runningName=backendBusy?[...(report?.steps??[])].reverse().find(step=>step.status==='running')?.name:undefined;
  // Shown in the interface language; the timing record keeps the name as it came.
  const runningStep=runningName===undefined?undefined:stepName(runningName);
  /** Opens a page from a message, a notification or an error's fix: Settings opens at Folders and tools, where every path is. */
  function showPage(page:Page){if(page==='settings'){setSettingsSection('tools');if(toolsShown)askFields();}setPage(page);}
  function navigate(page:Page, section?:string){showPage(page);if(section)requestAnimationFrame(()=>revealSection(section));}
  const unavailable = Boolean(busy) || backendBusy || !desktop;
  // The hero's assets are being read (Select screen starts it when it opens): it writes nothing and needs nothing of the
  // project but its hero, so a clip's card keeps its choices meanwhile, each an ordinary step of the history.
  const readingAssets = desktop && busy==='Character asset discovery did not complete';
  const updateClips = (project:Project)=>updateProject(project,readingAssets?'edit':undefined);
  /** The notification of a finished preparation. */
  const tellPrepared = (notes?: readonly string[]) => { const event = preparedEvent(documentRef.current?.project.name, notes), id = pushEvent(event); if (event.kind === 'warning') setFocusEvent(id); };
  // A model prepared with an earlier version of the app: the card on Prepare model and a dot on its step.
  const earlier = useEarlierVersion(document?.project);
  // Build & install is done while the last build kept on this PC is of the project as it is now (without one, after a build
  // or an install in this session), unless a build would now refuse the prepared model.
  const kept = useMemo(() => document && builtAsItIs(document.project), [document?.project, buildResult]); // eslint-disable-line react-hooks/exhaustive-deps
  const built = kept ?? Boolean(buildResult?.vpk || installed), handoff = useHandoffCheck(built ? document?.project : null, unavailable);
  const goneSteps = useGoneSteps(document?.project);
  // Prepare model is not done while the model in use has to be prepared again. Nothing is asked for the tick: it goes by the answer
  // that a page (Character & model, Prepare model, Build & install) got last.
  const refused = useKnownRefused(document?.project);
  const done = stepsDone(document?.project, built && !handoffRefusal(handoff), Boolean(document && mappingReport && !nodesNeedingChoice(mappingReport, document.project.meshes).length && !propsLeftOut(mappingReport, document.project, fresh).length), refused, goneSteps);
  // A help button opens a page, a tab of it (`physics:parts`: Physics & preview → Moving parts) or a view of the tab (`extras:effects:replace`).
  // It shows the page from its top, whatever it was scrolled to before, or the place on it; `title`: the failure's message, whose row is chosen there.
  const pageTop = () => { const area = window.document.querySelector('.workspace'); if (area) area.scrollTop = 0; };
  // Every page opens at its top, whichever button led to it; a place on it is brought into sight after that.
  useLayoutEffect(() => { pageTop(); }, [page]);
  const goPage = (target: string, title?: string, row?: AskedRow) => { const [page, tab, view] = target.split(':'); showPage(page as Page); pageTop(); askRow(title, row); if (!tab) return; if (page === 'physics') { if (OF_THE_GARMENT.test(title ?? '')) openPhysicsTab(tab, 'garment'); else openPhysicsTab(tab); } else openPageTab(page, tab, view); };
  /** Where a prop (`prop`: its number), the expression or the added garment is chosen (Prepare model's card names a change of them). */
  const openPlace = (place: ChosenPlace, prop?: string) => {
    askRow(prop && `attached prop ${prop}`);
    if (place === 'garment') { goPage('physics:cloth'); openPhysicsTab('cloth', 'garment'); return; }
    setPage('appearance'); pageTop(); requestAnimationFrame(() => window.document.querySelector<HTMLElement>(`.appearance-places [id$="-tab-${place === 'props' ? 'accessories' : 'face'}"]`)?.click());
  };
  const clearState = (kind: StateNotification) => setClearedStates(current => new Set(current).add(kind));
  const stateItems: NotificationItem[] = settings && csdk12 && !clearedStates.has('csdk12') && !ignoredStates.includes('csdk12') ? [{id:'csdk12', kind:'warning', title:t('Reduced CSDK 12 in use'), dismiss:()=>clearState('csdk12'),
    body:<MoveToCsdk13 settings={settings} busy={unavailable} update={value=>{setSettings(value);setSetupStatus(null);}} go={goPage} notify={notify} fail={fail} found={csdkFound} setFound={setCsdkFound} ignore={()=>setIgnored([...ignoredStates.filter(kind=>kind!=='csdk12'),'csdk12'])}/>}] : [];
  // The shared hero tags file out of date (checked at start and after operations; never rewritten by itself).
  if (tagsDue && heroTags.check && !clearedStates.has('hero-tags')) stateItems.push({id:'hero-tags', kind:'warning', title:notificationTitle(heroTags.check), dismiss:()=>clearState('hero-tags'),
    body:<HeroTagsNotificationBody busy={unavailable} go={target=>navigate(target as Page,'installed-mods')}/>});
  if (itemsDue && itemsFile.check && !clearedStates.has('items-file')) stateItems.push({id:'items-file', kind:'warning', title:itemsNotificationTitle(itemsFile.check), dismiss:()=>clearState('items-file'),
    body:<ItemsFileNotificationBody busy={unavailable} go={target=>navigate(target as Page,'installed-mods')}/>});
  if (mapsDue && mapsFile.check && !clearedStates.has('map-textures-file')) stateItems.push({id:'map-textures-file', kind:'warning', title:mapsNotificationTitle(mapsFile.check), dismiss:()=>clearState('map-textures-file'),
    body:<MapTexturesNotificationBody busy={unavailable} go={target=>navigate(target as Page,'installed-mods')}/>});
  if (oneFile === 'showing' && !clearedStates.has('hero-tags-one-file')) stateItems.push({id:'hero-tags-one-file', kind:'info', title:oneFileTitle(), dismiss:()=>clearState('hero-tags-one-file'),
    body:<OneFileBody busy={unavailable} go={target=>navigate(target as Page,'installed-mods')}/>});
  const showDetails = (event: AppEvent) => { if (!event.error) return; setError({record: event.error, logged: true, full: true, step: event.step}); window.document.querySelector('.workspace')?.scrollTo?.({top: 0}); };
  const notifications = [...stateItems, ...eventItems(events, {go: goPage, showDetails, dismiss: id => setEvents(current => current.filter(event => event.id !== id))})];
  const clearNotifications = () => { setEvents([]); setClearedStates(current => { const next = new Set(current); for (const item of stateItems) next.add(item.id as StateNotification); return next; }); };
  /** One page in its place under `<main>`; `content` is nothing while the page is not made. */
  const pageArea = (id: Page, content: ReactNode) => <PageBoundary page={id} shown={page === id} project={document?.project.id} unsaved={projectDirty || Boolean(held)} stopped={pageStopped}>{content}</PageBoundary>;
  /** The sidebar or the top bar: `draw` makes it inside its own net, so an error in it leaves `plain` in its place. */
  const barArea = (id: 'sidebar' | 'topbar', draw: () => ReactNode, plain: (again: () => void) => ReactNode) => <PageBoundary page={id} shown project={document?.project.id} unsaved={projectDirty || Boolean(held)} stopped={pageStopped} instead={plain}><Drawn draw={draw}/></PageBoundary>;
  const saveButton = () => <button className="topbar-button" disabled={unavailable || !document} onClick={() => void saveProject()}>{t('Save')}</button>;
  return <HistoryContext.Provider value={history}><SettingsDoor value={() => showPage('settings')}><ViewLookProvider theme={shownTheme} choice={viewBackdropOf(settings?.view_backdrop)} choose={settings?chooseView:undefined}><ThemeBackdrop theme={shownTheme} choices={backdrop} busy={Boolean(busy)||backendRunning}/><div className={`app-shell${backdropShown?' backdrop-on':''}`}>
    {barArea('sidebar', () => <aside className="sidebar"><div className="brand"><span className="brand-mark" aria-hidden="true"><BrandMark theme={shownTheme.icon} light={isLightTheme(shownTheme)}/></span><div>Deadlock<span>Mod Builder</span></div></div><nav aria-label={t('Main navigation')}>{NAV_GROUPS.map(group=>({group,items:navigation.filter(item=>group.pages.includes(item.id)&&(expert||!EXPERT_PAGES.includes(item.id))&&(item.id!=='onboarding'||!guideDone))})).filter(({items})=>items.length>0).map(({group,items})=><div className="nav-group" key={group.label}><div className="nav-group-label">{t(group.label)}</div>{items.map(item=>{const current=page===item.id||(page==='setup'&&item.id==='settings')||(page==='onboarding'&&item.id==='settings'&&guideDone);const finished=done.has(item.id);return <button key={item.id} className={`nav-item ${item.step?'nav-step':''} ${finished?'nav-done':''} ${current?'selected':''}`} aria-current={current?'page':undefined} onClick={()=>setPage(item.id)}>{item.step?<span className="nav-step-number" aria-hidden="true">{finished?'✓':item.step}</span>:<NavIcon type={item.icon}/>}{t(item.label)}{item.id==='prepare'&&earlier.mark&&<span className="nav-dot" role="img" title={t(EARLIER_VERSION.dot)} aria-label={t(EARLIER_VERSION.dot)}/>}</button>;})}</div>)}</nav><Notifications items={notifications} clear={clearNotifications} focus={focusEvent}/><div className="sidebar-bottom"><span className="version">{APP_VERSION}</span><button className="tertiary about-link" onClick={()=>{setSettingsSection('about');setPage('settings');requestAnimationFrame(()=>{const details=window.document.getElementById('app-about');if(details instanceof HTMLDetailsElement)details.open=true;details?.scrollIntoView?.({block:'start'});});}}>{t('About this build')}</button></div></aside>, again => <aside className="sidebar"><BarStopped text={t('The sidebar stopped because of an error')} again={again}/><nav aria-label={t('Main navigation')}>{navigation.filter(item=>expert||!EXPERT_PAGES.includes(item.id)).map(item=><button key={item.id} className={`nav-item ${page===item.id?'selected':''}`} aria-current={page===item.id?'page':undefined} onClick={()=>setPage(item.id)}>{t(item.label)}</button>)}</nav></aside>)}
    <div className="workspace-shell">{barArea('topbar', () => <header className="topbar"><div className="project-identity"><span>{document?.project.name ?? t('Project workspace')}</span>{(projectDirty || held) && <span className="dirty-indicator" aria-label={t('Unsaved project changes')} title={heldNote(held) || undefined}>●</span>}{document && <HistoryButtons controls={history}/>}<span className="muted">/ {page==='setup'?t('Model tool setup'):page==='onboarding'?t('New-user setup'):t(navigation.find(item => item.id === page)?.label ?? '')}</span></div><div className="row project-controls"><div className="segmented topbar-mode" role="radiogroup" aria-label={t('Interface mode')}>{([[false,m('Simple')],[true,m('Expert')]] as const).map(([value,label])=><button key={label} type="button" role="radio" aria-checked={expert===value} title={value?t('Every page, table and tool'):t('The six steps with recommended settings')} onClick={()=>setExpert(value)}>{t(label)}</button>)}</div><button className="topbar-button" disabled={unavailable} onClick={() => void newProject()}>{t('New')}</button><button className="topbar-button" disabled={unavailable} onClick={() => void openProject()}>{t('Open…')}</button>{saveButton()}<button className="topbar-button" disabled={unavailable || !document} onClick={() => void saveProject(true)}>{t('Save as…')}</button></div></header>, again => <header className="topbar"><BarStopped text={t('The top bar stopped because of an error')} again={again}/><div className="row project-controls">{saveButton()}</div></header>)}
      <main className={`workspace page-${page} ${['project','appearance','mapping','physics','motion','select','build','timings','logs','settings'].includes(page)?'studio-workspace':''}`}><StudioModeProvider expert={expert}>
        {languageOffer && <LanguageOffer choose={next=>void chooseLanguage(next)} disabled={unavailable}/>}
        {!desktop && <div className="capability-notice"><strong>{t('Desktop connection required')}</strong><p>{t('This browser cannot access the Rust backend. Run the Tauri desktop application to open projects and analyze models.')}</p></div>}
        {settingsDirty && !['settings','onboarding','setup'].includes(page) && <div className="capability-notice"><strong>{t('Tool settings have unsaved changes')}</strong><p>{t('Save settings to use the tool paths you selected.')}</p><button disabled={unavailable} onClick={()=>void persistSettings()}>{t('Save settings')}</button></div>}
        {error && (error.full
          ? <ErrorNotice {...error.record} shownTitle={topTitle(error.record, error.step)} shownDetails={shownDetails(error.record)} shownHelp={shownHelp(error.record.help, error.record.translations)} dismiss={() => setError(null)} go={target => { setError(null); goPage(target, error.record.title, error.record.row); }} />
          : <div className="error-line" role="alert"><Badge kind="error"/><strong>{topTitle(error.record, error.step)}</strong>{error.logged && <span className="error-line-hint">{t('Details in Notifications.')}</span>}<button className="tertiary" onClick={() => setError({...error, full: true})}>{t('Show details')}</button><button className="tertiary error-line-close" aria-label={t('Close')} title={t('Close')} onClick={() => setError(null)}>×</button></div>)}
        {page === 'appearance' && document?.project.dmx && <PreparedFilesNotice key={document.project.id} project={document.project} busy={unavailable} open={() => navigate('prepare')}/>}
        {copyNotice && document?.project.original_model===copyNotice.model && (page==='prepare'||page==='project') && <HeroCopyNotice notice={copyNotice} dismiss={()=>setCopyNotice(null)}/>}
        {pageArea('project', page === 'project' && (document ? <ProjectOverview openHelp={goPage} document={document} report={inspection?.report??null} fresh={fresh} disabled={unavailable} update={updateProject} selectHero={hero=>void selectHero(hero)} copyForHero={hero=>void copyForHero(hero)} fail={fail} go={navigate} loadOutfit={()=>void loadOutfit()} saveOutfit={()=>void saveOutfit()} chooseModel={()=>void chooseModel()} prepareAgain={prepareAgain}/> : <><PageTitle title={t('Character & model')} subtitle={t('Choose the hero your mod replaces and the model you want to use.')}/><div className="empty-state"><h2>{desktop?t('Loading workspace…'):t('Open the desktop application')}</h2><p>{t('Project data comes from the Rust backend. No sample project is loaded.')}</p></div></>))}
        {pageArea('appearance', page === 'appearance' && <Appearance expert={expert} next={()=>navigate('physics')} openColors={()=>{setPage('extras');requestAnimationFrame(()=>window.document.getElementById('extras-tab-colors')?.click());}} autoLoad={autoLoadPreview} previewCurrent={previewCurrent} weapons={document?<WeaponsSection project={document.project} update={updateProject} busy={unavailable} operate={run} refreshPreview={()=>void loadPreview(undefined,true)} openPreparation={prepareAgain} separate={{projectPath:document.path,saveProject:saveDuringOperation}}/>:undefined} report={inspection?.report??null} fresh={fresh} openPreparation={()=>setPage('prepare')} document={document} summary={summary} choose={() => void chooseModel()} analyze={path => void analyze(path)} busy={unavailable} drag={drag ? t('Release to analyze {file}', {file: drag}) : null} update={updateProject} fail={fail} preview={shownPreview} loadPreview={()=>void loadPreview()} importPackage={()=>void importSourcePackage()} analyzeMaterials={()=>void analyzeMaterials()} />)}
        {pageArea('mapping', page==='mapping'&&document&&<MappingPage key={document.project.id} expert={expert} project={document.project} update={updateProject} report={mappingReport} fresh={fresh} busy={unavailable} analyzing={busy==='Project analysis did not complete'} analyze={inspectProject} next={()=>navigate('physics')} preview={preview} previewCurrent={previewCurrent} load={()=>loadPreview(undefined,true)} autoLoad={autoLoadPreview} autoPreviews={autoPreviews} openPreparation={()=>setPage('prepare')}/>)}
        {pageArea('physics', document&&<div hidden={page!=='physics'}><PhysicsPage expert={expert} referencePresets={capabilities?.reference_presets??true} vindictaReference={capabilities?.vindicta_reference??true} preview={page==='physics'?<CharacterPreview project={document.project} preview={physicsPreview} load={()=>loadPreview(undefined,true)} autoLoad={autoLoadPreview} previewCurrent={previewCurrent} busy={unavailable} report={inspection?.report??null} fail={fail} analyze={()=>inspectProject()} analyzing={busy==='Project analysis did not complete'} mapping={mappingState} openMapping={()=>navigate('mapping','mesh-mapping')}/>:null} openPreparation={()=>setPage('prepare')} openMapping={()=>navigate('mapping','mesh-mapping')} lastReport={mappingReport} next={()=>navigate('build')} report={inspection?.report??null} fresh={fresh} key={document.project.id} project={document.project} update={updateProject} disabled={unavailable} fail={fail} summary={summary}><ClothAuthoringPanel project={document.project} update={updateProject} busy={unavailable} operate={run} onPreview={path=>{void loadPreview(path);}}/></PhysicsPage></div>)}
        {pageArea('motion', page==='motion'&&document&&<MotionPage canDiscover={Boolean(settings?.pak)&&!settingsDirty} expert={expert} operate={run} openPreparation={()=>setPage('prepare')} openSelectScreen={()=>setPage('select')} preview={preview} load={()=>void loadPreview(undefined,true)} autoLoad={autoLoadPreview} previewCurrent={previewCurrent} next={()=>navigate('build')} key={document.project.id} project={document.project} update={updateClips} disabled={unavailable} reading={readingAssets} fail={fail}/>)}
        {pageArea('select', page==='select'&&document&&<SelectScreenPage canDiscover={Boolean(settings?.pak)&&!settingsDirty} expert={expert} operate={run} openPreparation={()=>setPage('prepare')} catalog={catalog} discover={()=>discoverComponents(true)} discovering={busy==='Character asset discovery did not complete'} preview={preview} load={()=>void loadPreview(undefined,true)} autoLoad={autoLoadPreview} previewCurrent={previewCurrent} next={()=>navigate('build')} key={`${document.project.id}:${document.project.original_model}`} project={document.project} update={updateClips} disabled={unavailable} reading={readingAssets} fail={fail}/>)}
        {pageArea('extras', page==='extras'&&document&&<ExtrasPage expert={expert} catalog={catalog} discover={()=>discoverComponents(true)} discovering={busy==='Character asset discovery did not complete'} canDiscover={Boolean(settings?.pak)&&!settingsDirty} openSetup={()=>showPage('settings')} openPreparation={()=>setPage('prepare')} openSelectScreen={()=>setPage('select')} reviewBuild={()=>navigate('build')} operate={run} autoPreviews={autoPreviews} key={`${document.project.id}:${document.project.original_model}`} project={document.project} update={updateProject} disabled={unavailable} fail={fail}/>)}
        {pageArea('prepare', document&&<div hidden={page!=='prepare'}><PreparationPage checkBack={checkBack} held={held} hold={hold} discardHeld={discardHeld} openPlace={openPlace} earlier={earlier.mark} keepEarlier={earlier.keep} expert={expert} defaultFit={defaultFit(savedSettings)} defaultArms={defaultArms(savedSettings)} defaultBreastMotion={defaultBreastMotion(savedSettings)} active={page==='prepare'} autoPreviews={autoPreviews} key={`${document.project.id}:${document.project.original_model}:${preparePage}`} project={document.project} update={updateProject} busy={unavailable} operate={run} projectPath={document.path} saveProject={saveDuringOperation} tell={tellPrepared} next={(notes?:readonly string[])=>{tellPrepared(notes);setPage('appearance');}}/></div>)}
        {pageArea('build', page==='build'&&document&&<BuildPage expert={expert} analyzing={busy==='Project analysis did not complete'} building={busy==='Build did not complete'} go={navigate} openHelp={goPage} project={document.project} update={updateProject} report={inspection?.report??null} fresh={fresh} previous={previousAnalysis} slots={slots} scanSlots={()=>void scanSlots()} prepared={prepared} original={originalValidation} busy={unavailable} inspect={()=>void inspectProject()} prepare={offline=>void prepareProject(offline)} validateOriginal={compile=>void validateOriginal(compile)} build={(output,install)=>void buildProject(output,install)} result={buildResult} install={(path,overwrite)=>void installProject(path,overwrite)} installed={installed} chooseFreeSlot={()=>void chooseFreeSlot()} openOutput={()=>void run(m('Output folder could not be opened'),async()=>{await api.openOutput(document.project);})} openProjectFile={path=>void openProject(path)}/>)}
        {pageArea('timings', page === 'timings' && <TimingsPage report={report} openReport={() => void openReport()} busy={unavailable} view={timingsView} onView={setTimingsView} runs={timingRuns} loadRun={runId => api.timingRun(runId)} onLoadFailure={cause => fail(m('Could not open the timing report'), cause)} />)}
        {pageArea('logs', page === 'logs' && <LogView entries={logs} copy={() => void copyLog()} save={() => void saveLog()} busy={unavailable}><ToolLogs busy={!desktop} fail={fail}/></LogView>)}
        {pageArea('settings', page === 'settings' && <><SettingsPage fields={fieldChecks} savePreference={values=>void savePreference(values)} chooseLanguage={next=>void chooseLanguage(next)} ignoredNotifications={ignoredStates.length} showIgnoredNotifications={()=>setIgnored([])} expert={expert} theme={theme} chooseTheme={next=>void chooseTheme(next)} customThemes={customThemes} saveCustomThemes={presets=>void saveCustomThemes(presets)} guideShown={!guideDone} setGuideShown={shown=>setGuideDone(!shown)} go={page=>showPage(page as Page)} testSetup={testSetup} onboarding={()=>{setGuideDone(false);setPage('onboarding');}} modelSetup={()=>setPage('setup')} settings={settings} update={value => {setSettings(value);setSetupStatus(null);}} persist={() => void persistSettings()} busy={unavailable} dirty={settingsDirty} fail={fail} detect={extra=>void detectSettings(extra)} status={setupStatus} check={()=>void checkSetup()} section={settingsSection} chooseSection={setSettingsSection} version={APP_VERSION} storage={settings&&desktop&&<StorageSection settings={settings} update={value=>setSettings(value)} project={document?.project??null} busy={unavailable} dirty={settingsDirty} operate={run}/>} diagnostics={settings&&expert&&<Disclosure title={t('Tool diagnostics')} hint={t('Compiler candidates, configuration audits and Blender validation')}><ToolDiagnostics settings={settings} blenderSaved={path=>{setSettings(current=>current?{...current,blender:path}:current);setSavedSettings(current=>current?{...current,blender:path}:current);setSetupStatus(null);setInspection(null);}} disabled={unavailable} operate={run}/></Disclosure>} about={<AboutBuild version={APP_VERSION}/>}/></>)}
        {pageArea('onboarding', settings&&document&&<div hidden={page!=='onboarding'}><OnboardingPage fields={fieldChecks} chooseLanguage={next=>void chooseLanguage(next)} expert={expert} startStep={guideStep} active={page==='onboarding'} project={document.project} settings={settings} busy={unavailable} dirty={settingsDirty} status={setupStatus} updateSettings={value=>{setSettings(value);setSetupStatus(null);}} saveSettings={()=>void persistSettings()} testSetup={testSetup} verify={()=>void verifySetup()} detect={extra=>void detectSettings(extra)} check={()=>void checkSetup()} fail={fail} go={setPage} openFix={showPage} openProject={()=>void openProject()} chooseModel={()=>void chooseModel()} analyze={()=>{setPage('mapping');void inspectProject();}} finish={()=>{setGuideDone(true);setPage('project');}}/></div>)}
        {pageArea('setup', settings&&document&&<div hidden={page!=='setup'}><button className="tertiary" disabled={unavailable} onClick={()=>setPage('settings')}>{t('← Back to settings')}</button><SetupPage settings={settings} project={document.project} updateSettings={value=>{setSettings(value);setSetupStatus(null);}} saveSettings={async next=>{const changed=toolsChanged(next);await api.saveSettings(next);setSettings(next);setSavedSettings(next);setSetupStatus(null);if(changed)setInspection(null);}} busy={unavailable} operate={run}/></div>)}
      </StudioModeProvider></main><footer className={`statusbar ${busy||backendBusy||finished?'statusbar-working':'statusbar-idle'}`}>{busy||backendBusy||finished?<div className={`statusbar-progress ${progress===null&&!finished?'indeterminate':''} ${finished??''}`} role="progressbar" aria-label={t('Progress')} aria-valuemin={0} aria-valuemax={100} aria-valuenow={finished?100:progress===null?undefined:Math.round(progress*100)}><div className="statusbar-progress-fill" style={finished?{width:'100%'}:progress===null?undefined:{width:`${Math.max(2,progress*100)}%`}}/></div>:null}<span className="statusbar-text" aria-live="polite">{finished?(finished==='succeeded'?t('Done'):t('Stopped with an error')):busy||backendBusy?`${progress===null?'':`${Math.round(progress*100)}% · `}${runningStep??t(runningText(busy))}${remaining?` · ${timeLeftText(remaining)}`:''}`:desktop?t('Ready'):t('Desktop backend unavailable')}</span><div className="row">{settingsDirty && <span className="muted">{t('Settings unsaved')}</span>}{((busy&&cancellable)||(!busy&&backendBusy)) && <button onClick={() => void cancel()}>{t('Cancel')}</button>}</div></footer>
    </div>{toast && <PassingMessage text={toast}/>}<SteamQrDialog/>
  </div></ViewLookProvider></SettingsDoor></HistoryContext.Provider>;
}
