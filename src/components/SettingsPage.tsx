// i18n-area: settings
import { openFor } from '../dialogs';
import { Fragment, useEffect, useState, type ReactNode } from 'react';
import type { FieldCheck, Settings, SetupStatus, SetupTest, ThemePreset } from '../models';
import { defaultArms, defaultBreastMotion, defaultFit } from '../models';
import { api, errorHelp, errorText, errorTranslations, isDesktop } from '../api';
import { Disclosure, ErrorNotice, PageTitle, Section, StateLabel } from './Primitives';
import { shownBackendMessage, shownHelp } from './Notifications';
import { CompactPathField } from './Paths';
import { useAskedRow } from '../askedRow';
import { shownSetupLine } from '../setup/setupLines';
import { Check } from './CustomizationPages';
import { BUILT_IN_THEMES, themeById, type Theme } from '../theme/themes';
import { PALETTE_THEMES } from '../theme/paletteThemes';
import { ThemeChooser, ThemeCustomizer } from '../theme/ThemeCustomizer';
import { backdropChoices } from '../theme/backdrop';
import { viewBackdropOf } from '../theme/viewLook';
import { ToolDownloads, ToolLink } from '../setup/ToolDownloads';
import type { ToolLinkId } from '../setup/toolLinks';
import { m, mc, tc, tp, useT, type Language } from '../i18n';
import { T } from '../i18n/T';
import { LanguageRow } from '../i18n/LanguagePicker';
import { SETTINGS_SECTIONS, type SettingsSection, type SettingsSectionId } from './settingsSections';
import { Switch } from './Switch';
import { AppVolumeRow } from './AppVolumeRow';
import { showNoticesAgain, useAcceptedNotices } from './reachNotices';
import { StudioActionBar, StudioPageHead, StudioTabPanel, type StudioTone } from '../studio/Studio';
import { StudioPlaces, type StudioPlace } from '../studio/StudioPlaces';
import { Explain, Explanations, useExplanations } from '../studio/Explanations';
import { StudioValue } from '../studio/StudioGrammar';
import './settings.css';
import './settingsStudio.css';

type PathKey = {[K in keyof Settings]-?: Settings[K] extends string ? K : never}[keyof Settings];
type PathField = {key: PathKey; label: string; directory: boolean; example: string; download?: ToolLinkId; hint?: string};
/** Each field says what to pick and shows a real example path. */
/** The names the backend's path check reports (`files_found` keys, kept English), shown in the words of the fields above. */
const PATH_CHECK_NAMES: Record<string, string> = {
  Deadlock: mc('path check', 'Deadlock'), 'Original VPK': mc('path check', 'Original VPK'), CSDK: mc('path check', 'CSDK'),
  'Resource compiler': mc('path check', 'Resource compiler'), 'Source 2 Viewer CLI': mc('path check', 'Source 2 Viewer CLI'),
};
export const pathCheckName = (name: string) => Object.prototype.hasOwnProperty.call(PATH_CHECK_NAMES, name) ? tc('path check', PATH_CHECK_NAMES[name]) : name;
const pathFields: PathField[] = [
  {key: 'workspace', label: m('Workspace folder'), directory: true, example: String.raw`C:\Users\<you>\AppData\Local\DeadlockModBuilder\workspaces`, hint: m('Where the app keeps project files and builds. Detect tools fills in a default.')},
  {key: 'deadlock', label: m('Deadlock installation'), directory: true, download: 'deadlock', example: String.raw`C:\Program Files (x86)\Steam\steamapps\common\Deadlock`, hint: m('The Deadlock folder itself (it contains a folder called game). In Steam: right-click Deadlock → Manage → Browse local files.')},
  {key: 'pak', label: m('Deadlock game archive'), directory: false, example: String.raw`...\steamapps\common\Deadlock\game\citadel\pak01_dir.vpk`, hint: m('The file pak01_dir.vpk inside game\\citadel. Not one of the numbered pak01_000.vpk files.')},
  {key: 'blender', label: m('Blender executable'), directory: false, download: 'blender', example: String.raw`C:\Program Files\Blender Foundation\Blender 5.2\blender.exe`, hint: m('Needed to prepare Blender, FBX, glTF and MMD models. Supported: Blender 4.2–4.5, 5.0, 5.2 LTS (recommended) and 5.3. MMD models (.pmx, .pmd) also need the MMD Tools add-on in this Blender.')},
  {key: 'source2viewer', label: 'Source 2 Viewer CLI', directory: false, download: 'source2viewer', example: String.raw`C:\Tools\Source2Viewer\Source2Viewer-CLI.exe`, hint: m('From the cli-windows-x64 download: Source2Viewer-CLI.exe. Source2Viewer.exe (the viewer app) does not work here.')},
  {key: 'csdk', label: m('Community SDK'), directory: true, download: 'csdk', example: String.raw`C:\CSDK13`, hint: m('The extracted Reduced_CSDK_13 folder, the one that directly contains game and content. It compiles the materials and the hero model. A short path such as C:\\CSDK13 avoids long-path errors.')},
  {key: 'resourcecompiler', label: m('Resource compiler'), directory: false, example: String.raw`C:\CSDK13\game\bin\win64\resourcecompiler.exe`, hint: m('The Community SDK’s own resourcecompiler.exe (in game\\bin\\win64, not the bin_server copy). Detect tools or the suggested path fills it in.')},
];
/** Settings → Folders and tools shows the same fields by importance: first what every build needs
 * (the game, the two compilers, the viewer tool, then the workspace, which Detect tools fills with
 * a default), then Blender (only models that are not a prepared DMX need it). Only the order on the
 * page changes; the Welcome flow keeps the order above. */
const REQUIRED_ORDER: PathKey[] = ['deadlock', 'pak', 'csdk', 'resourcecompiler', 'source2viewer', 'workspace'];
const requiredFields = REQUIRED_ORDER.map(key => pathFields.find(field => field.key === key)!);
const blenderFields = pathFields.filter(field => field.key === 'blender');
const advancedPathFields: PathField[] = [
  {key: 'steam', label: m('Steam installation'), directory: true, download: 'steam', example: String.raw`C:\Program Files (x86)\Steam`},
  {key: 'vpk_tool', label: m('External VPK tool'), directory: false, example: m('Leave empty'), hint: m('Leave blank with the included builtin packaging backend.')},
  {key: 'ag2_adapter', label: m('Animation graph adapter'), directory: false, example: m('Leave empty')},
];
/** Only for setups that still compile hero models with a toolset downloaded from Steam. */
const toolsetPathFields: PathField[] = [
  {key: 'cswin', label: m('Model compiler toolset'), directory: true, example: String.raw`C:\DeadlockModdingTools\DMBTools-1\toolset`, hint: m('The toolset folder from Set up model compiler…. Used only when no Reduced CSDK 13 is chosen as the Community SDK, or with the backend set to cswin. Never the Community SDK.')},
  {key: 'cswin_resourcecompiler', label: m('Model compiler executable'), directory: false, example: String.raw`C:\DeadlockModdingTools\DMBTools-1\toolset\game\bin\win64\resourcecompiler.exe`, hint: m('The compiler inside the toolset above.')},
  {key: 'model_game', label: m('Model compiler game folder'), directory: true, example: String.raw`C:\DeadlockModdingTools\DMBTools-1\toolset\game\csgo`, hint: m('Filled by Use this toolset in settings.')},
  {key: 'optional_cs2', label: m('Optional Counter-Strike 2 installation'), directory: true, download: 'cs2', example: String.raw`C:\Program Files (x86)\Steam\steamapps\common\Counter-Strike Global Offensive`},
];

/** Shortcuts handled in App.tsx. */
const SHORTCUTS: [string,string][] = [['Ctrl+S',m('Save the project')],['Ctrl+Shift+S',m('Save the project as…')],['Ctrl+O',m('Open a project')],['Ctrl+N',m('New project')],['Ctrl+B',m('Open Build & install and build when nothing blocks it')],['Ctrl+1 … Ctrl+6',m('Go to step 1 to 6')]];
/** The check under a path field, with a one-click fix when one is known. */
function FieldStatus({check, apply, busy}: {check?: FieldCheck; apply: (value: string) => void; busy: boolean}) {
  const t = useT();
  if (!check || check.state === 'optional') return null;
  return <div className={`field-check field-check-${check.state}`} role={check.state === 'problem' ? 'alert' : undefined}>
    <span className="field-check-mark" aria-hidden="true">{check.state === 'ok' ? '✓' : check.state === 'warning' ? '!' : '✕'}</span>
    <span>{shownSetupLine(check.message)}</span>
    {check.fix && <button className="tertiary" disabled={busy} onClick={() => apply(check.fix!)} title={check.fix}>{t('Use {path}', {path: check.fix.length > 64 ? '…' + check.fix.slice(-60) : check.fix})}</button>}
  </div>;
}

/** MMD Tools for the chosen Blender: a note under Blender (only MMD models
 * need it), never a warning or a problem. */
function MmdToolsNote({check, busy}: {check?: FieldCheck; busy: boolean}) {
  useT();
  if (!check) return null;
  // The add-on's page explains installing it; not one of the four installs.
  return <p className="hint mmd-tools-note" aria-label="MMD Tools">{check.state === 'ok' ? '✓ ' : ''}{shownSetupLine(check.message)}{check.state !== 'ok' && <> <ToolLink id="mmdtools" disabled={busy}/></>}</p>;
}

/** A failed step's first line: the backend's own translation when it sent one, else the setup line in the interface language. */
function shownStepTitle(step: SetupTest['steps'][number]): string {
  const backend = shownBackendMessage(step.detail, errorTranslations(step.error));
  return backend !== step.detail ? backend : shownSetupLine(step.detail);
}

/** Test my setup: runs the three checks and shows each result with its fix. */
export function SetupTestPanel({ test, busy, go, inSettings = false }: { test: () => Promise<SetupTest | undefined>; busy: boolean; go?: (page: string) => void; /** Drawn on Settings itself, at the paths: a fix that only opens Settings has no button there. */ inSettings?: boolean }) {
  const t = useT();
  const [result, setResult] = useState<SetupTest | null>(null);
  const [running, setRunning] = useState(false);
  async function start() {
    setRunning(true);
    try { const value = await test(); if (value) setResult(value); } finally { setRunning(false); }
  }
  return <div className="setup-test" aria-label={t('Test my setup')}>
    <div className="setup-test-head"><div><h3>{t('Test my setup')}</h3><p className="hint">{t('Checks every path, compiles one small test material with the Community SDK and asks the model compiler which format it reads (about 10 seconds). Nothing is kept.')}</p></div><button className="primary" disabled={busy || running} onClick={() => void start()}>{running ? t('Testing…') : result ? t('Test again') : t('Test my setup')}</button></div>
    {result && <><p className={`settings-check-summary ${result.passed ? 'all-good' : 'has-problems'}`} role="status">{result.passed ? t('Your setup works. Build your hero once to be sure the model compiles.') : t('Something needs fixing before the first build. See below.')}</p>
      {result.notes?.map(note => <p className="hint setup-test-note" key={note}>{shownSetupLine(note)}</p>)}
      <ol className="setup-test-steps">{result.steps.map(step => <li key={step.name} className={step.passed ? 'passed' : 'failed'}><strong>{step.passed ? '✓' : '✕'} {shownSetupLine(step.name)}</strong>{step.passed && <span>{shownSetupLine(step.detail)}</span>}{!step.passed && (step.error ? <ErrorNotice title={step.detail} shownTitle={shownStepTitle(step)} details={errorText(step.error)} help={errorHelp(step.error)} shownHelp={shownHelp(errorHelp(step.error), errorTranslations(step.error))} go={inSettings && errorHelp(step.error)?.action?.page === 'settings' ? undefined : go}/> : <span>{shownSetupLine(step.detail)}</span>)}</li>)}</ol></>}
  </div>;
}

/** Settings → About this build (both modes; the sidebar's link opens it): version, licence and where the source is. */
export function AboutBuild({ version }: { version: string }) {
  const t = useT();
  return <Disclosure title={t('About this build')} hint={t('Version, license and source code')} id="app-about"><p>Deadlock Mod Builder {version}</p><p className="hint"><T text="Licensed under the GNU Affero General Public License v3.0 or later. Source code of this version: <code>{url}</code>, tag <code>v{version}</code>. Third-party notices are in the <code>licenses</code> folder beside the app." tags={{code: chunk => <code>{chunk}</code>}} values={{url: 'https://github.com/OverseerAlbedo/deadlock-mod-builder', version}}/></p></Disclosure>;
}

export function SettingsPage({ settings, update, persist, busy, dirty, fail, detect, status, check, onboarding, modelSetup, embedded = false, verify, expert = true, testSetup, go, theme = 'original', chooseTheme, guideShown, setGuideShown, customThemes = [], saveCustomThemes, fields: liftedFields, ignoredNotifications = 0, showIgnoredNotifications, savePreference, chooseLanguage, sectioned = false, section: liftedSection, chooseSection, storage, diagnostics, about, version }: {
  /** Applies and saves the interface language at once (the Language row is shown when given). */ chooseLanguage?: (language: Language) => void;
  /** Saves Default fit for new models or Load 3D previews automatically at once (shown when given). */ savePreference?: (values: Pick<Settings, 'default_fit_mode' | 'default_arms' | 'default_breast_motion' | 'auto_previews' | 'theme_effect' | 'theme_effect_strength' | 'theme_effect_motion' | 'theme_gradient' | 'view_backdrop'>) => void;
  /** The live field checks when the app runs them (undefined: this page runs its own; null: not read yet). */ fields?: FieldCheck[] | null;
  /** How many sidebar notifications are ignored for good, and how to show them again. */ ignoredNotifications?: number; showIgnoredNotifications?: () => void;
  /** Opens a page from an error's fix button. */ go?: (page: string) => void;
  /** The look (Appearance): saved at once, not with the tool paths. */ theme?: string; chooseTheme?: (theme: string) => void;
  /** Whether New-user setup is listed in the sidebar (hidden after Done, or here). */ guideShown?: boolean; setGuideShown?: (shown: boolean) => void;
  /** The custom themes (saved at once) and how to save the list. */ customThemes?: ThemePreset[]; saveCustomThemes?: (presets: ThemePreset[]) => void;
  /** Expert shows the compiler backend and format choices. */ expert?: boolean;
  /** Runs Test my setup with these settings (shown when given). */ testSetup?: () => Promise<SetupTest | undefined>;
  /** The section list (layout A): one section at a time. On with `sectioned`, or when the app holds the shown `section`. */ sectioned?: boolean; section?: SettingsSectionId; chooseSection?: (section: SettingsSectionId) => void;
  /** Parts the app renders into the section list: Storage, Tool diagnostics (Expert), About this build; and the version under Shortcuts and about. */ storage?: ReactNode; diagnostics?: ReactNode; about?: ReactNode; version?: string;
  settings: Settings | null; update: (settings: Settings) => void; persist: () => void;
  detect: (extraRoot?:boolean)=>void; status: SetupStatus|null; check: ()=>void;
  busy: boolean; dirty: boolean; fail: (title: string, error: unknown) => void;
  onboarding?: () => void; modelSetup?: () => void;
  embedded?: boolean; verify?: () => void;
}) {
  const t = useT();
  const idPrefix = 'settings-section';
  const [fields, setFields] = useState<FieldCheck[] | null>(null);
  const [ownSection, setOwnSection] = useState<SettingsSectionId>('general');
  const acceptedNotices = useAcceptedNotices();
  const shownSection = liftedSection ?? ownSection;
  const showSection = (id: SettingsSectionId) => { setOwnSection(id); chooseSection?.(id); };
  const withSections = !embedded && (sectioned || liftedSection !== undefined);
  /** The path field that an error's help led to: marked until its path is another one. */
  const [asked, setAsked] = useState<{key: string; path: string} | null>(null);
  useAskedRow(withSections && settings ? 'Setting' : null, '.settings-path-field.asked', name => {
    const field = [...requiredFields, ...blenderFields].find(one => one.key === name);
    if (!field || !settings) return false;
    showSection('tools');
    setAsked({key: field.key, path: settings[field.key] ?? ''});
    return true;
  });
  /** The theme editor, when open: the theme it starts from and the custom theme it edits. */
  const [editor, setEditor] = useState<{start: Theme; editing?: ThemePreset} | null>(null);
  // Live checks while typing or after choosing a path (files only; cheap), unless the app passes its own.
  const ownChecks = liftedFields === undefined;
  useEffect(() => {
    if (!ownChecks || !settings || !isDesktop()) return;
    let active = true;
    const timer = window.setTimeout(() => { void Promise.resolve().then(() => api.checkSettingFields(settings)).then(result => { if (active) setFields(result ?? null); }).catch(() => { if (active) setFields(null); }); }, 300);
    return () => { active = false; window.clearTimeout(timer); };
  }, [settings, ownChecks]);
  // App volume's voice line is read from the SAVED game archive, so its button follows that one, not the
  // typed field: with nothing unsaved the two are the same; with unsaved changes the last saved value
  // counts (read from the saved settings when the page opens with changes not saved yet).
  const [savedPak, setSavedPak] = useState<string | null>(null);
  useEffect(() => { if (settings && !dirty) setSavedPak(settings.pak); }, [settings, dirty]);
  useEffect(() => {
    if (!dirty || savedPak !== null || !isDesktop()) return;
    let active = true;
    void Promise.resolve().then(() => api.settings()).then(saved => { if (active) setSavedPak(current => current ?? saved.pak); }).catch(() => undefined);
    return () => { active = false; };
  }, [dirty, savedPak]);
  const checks = (ownChecks ? fields : liftedFields) ?? status?.fields ?? null;
  const checkFor = (key: string) => checks?.find(item => item.field === key);
  const fixable = (checks ?? []).filter(item => item.fix && item.state !== 'ok');
  const problems = (checks ?? []).filter(item => item.state === 'problem');
  async function choose(field: PathField) {
    try {
      const path = await openFor('tools-folder', {title: t(field.label), directory: field.directory, multiple: false});
      if (typeof path === 'string' && settings) update({...settings, [field.key]: path});
    } catch (error) { fail(m('Could not choose a path'), error); }
  }
  async function fixAll() {
    if (!settings) return;
    try { update(await api.fixSettingFields(settings)); } catch (error) { fail(m('Could not apply the suggested paths'), error); }
  }
  /** An explanation on the sectioned page folds with Explanations Short; the embedded pieces (the
   * Welcome flow, which has no Explanations box) show it as it is. */
  const explain = (node: ReactNode, label?: string) => withSections ? <Explain label={label}>{node}</Explain> : node;
  // Short: a "?" that explains a field or a button ends that line (the field's name, the button's row).
  const [explanationLevel] = useExplanations();
  const short = withSections && explanationLevel === 'short';
  const renderPaths = (list: PathField[], required = false) => list.map(field => <div key={field.key} className={`settings-path-field${asked?.key === field.key && asked.path === (settings?.[field.key] ?? '') ? ' asked' : ''}`}>
    {required && <span className="studio-value settings-required">{t('Required')}</span>}
    {/* Short: the "?" ends the field's name line. */}
    {short && field.hint && explain(<span>{t(field.hint)}</span>, t(field.label))}
    <CompactPathField fullPath label={t(field.label)} value={settings?.[field.key] ?? ''} disabled={busy} update={value => settings && update({...settings, [field.key]: value})} browse={() => choose(field)} placeholder={t('Example: {example}', {example: t(field.example)})} />
    <FieldStatus check={checkFor(field.key)} busy={busy} apply={value => settings && update({...settings, [field.key]: value})}/>
    {(field.download || field.hint) && <p className="hint tool-field-help">{!short && field.hint && explain(<span>{t(field.hint)} </span>, t(field.label))}<span className="field-example"><T text="Example: <code>{example}</code>" tags={{code: chunk => <code>{chunk}</code>}} values={{example: t(field.example)}}/> </span>{field.download && <ToolLink id={field.download} disabled={busy}/>}</p>}
    {field.key === 'blender' && <MmdToolsNote check={checkFor('mmd_tools')} busy={busy}/>}
  </div>);
  const modelCheck = checkFor('cswin');
  const pageTitle = !embedded && <PageTitle eyebrow={t('Preferences & tools')} title={t('Settings')} subtitle={t('Set up your tools and choose where projects are built.')} action={<div className="settings-save-action"><span className="muted" role="status">{!settings?t('Loading settings…'):dirty?t('Unsaved changes'):t('Settings saved')}</span><button className="primary" disabled={busy || !settings || !dirty} onClick={persist}>{t('Save settings')}</button></div>} />;
  // The sectioned page's head and bottom bar (the studio design); `state` is the save state word.
  const studioHead = <StudioPageHead step={t('Preferences & tools')} title={t('Settings')} text={t('Set up your tools and choose where projects are built.')}
    card={<span className="settings-head-saves"><T text="General and Appearance save at once. Paths and storage choices wait for <strong>Save settings</strong>." tags={{strong: chunk => <strong>{chunk}</strong>}}/></span>}
    explanations={<Explanations/>}/>;
  const studioBar = (state: string, tone: StudioTone) => <StudioActionBar atFoot tone={tone} title={<span role="status">{state}</span>}>
    <button className="primary" disabled={busy || !settings || !dirty} onClick={persist}>{t('Save settings')}</button>
  </StudioActionBar>;
  if (!settings && withSections) return <div className="settings-studio">{studioHead}<p className="empty-state">{t('Settings are not available. Open the desktop application to load your configuration.')}</p>{studioBar(t('Loading settings…'), 'quiet')}</div>;
  if (!settings) return <>{pageTitle}<p className="empty-state">{t('Settings are not available. Open the desktop application to load your configuration.')}</p></>;
  const themes = chooseTheme && <>
    <ThemeChooser active={theme} customs={customThemes} disabled={busy} effects={savePreference && settings ? {choices: backdropChoices(settings), view: viewBackdropOf(settings.view_backdrop), save: savePreference} : undefined} onChoose={chooseTheme} onCustomize={() => setEditor({start: themeById(theme, customThemes)})} onEdit={preset => setEditor({start: themeById(preset.id, customThemes), editing: preset})} onDelete={id => { if (saveCustomThemes) { saveCustomThemes(customThemes.filter(custom => custom.id !== id)); if (id === theme) chooseTheme('original'); } }}/>
    {editor && <ThemeCustomizer start={editor.start} editing={editor.editing} customs={customThemes} disabled={busy} onCancel={() => setEditor(null)} onSave={preset => { saveCustomThemes?.([...customThemes.filter(custom => custom.id !== preset.id), preset]); chooseTheme(preset.id); setEditor(null); }}/>}
    <p className="hint">{t('A theme changes at once and is kept with your settings, so it survives restarts and reinstalls. The mark in the sidebar and the window icon (title bar and taskbar) follow it. Customize… makes your own from any theme: a color picker or a hex code for each color, with a live preview.')}</p>
  </>;
  const languageRow = chooseLanguage && <LanguageRow choose={chooseLanguage} disabled={busy}/>;
  /** Defaults for new work: each saved at once. */
  const defaults = savePreference ? [
    {id: 'settings-default-fit', label: t('Default fit for new models'), value: defaultFit(settings), change: (value: string) => savePreference({default_fit_mode: value}),
      options: [['preserve_proportions', t('Preserve source proportions')], ['match_target', t('Match hero proportions')]],
      hint: t('Model fitting for a model checked for the first time in a project (Prepare model → Fit & review, where you can still change it). Projects checked before keep their own fit.')},
    {id: 'settings-default-arms', label: t('Arms for new models'), value: defaultArms(settings), change: (value: string) => savePreference({default_arms: value}),
      options: [['own', t('Your model’s own arms')], ['fitted', t('Arms fitted to the hero')]],
      hint: t('The arms of Preserve source proportions for a model checked for the first time in a project. Your model’s own arms keep its shoulders and arm lengths; where they cannot be made, the arms are fitted to the hero and Prepare model says why. Projects checked before keep their own arms.')},
    {id: 'settings-default-breast-motion', label: t('Breast motion for new models'), value: defaultBreastMotion(settings) ? 'on' : 'off', change: (value: string) => savePreference({default_breast_motion: value === 'on'}),
      options: [['off', t('Off (default)')], ['on', t('On')]],
      hint: t('On: a new model starts with Breast motion on when Prepare model finds a chest pair. Off: it starts off. Projects that have the choice keep their own.')},
  ] : [];
  const defaultSelect = (entry: typeof defaults[number]) => <select id={entry.id} disabled={busy} value={entry.value} onChange={event => entry.change(event.target.value)}>
    {entry.options.map(([value, label]) => <option key={value} value={value}>{label}</option>)}
  </select>;
  const defaultFitField = savePreference && <>{defaults.map(entry => <Fragment key={entry.id}><div className="field"><label htmlFor={entry.id}>{entry.label}</label>{defaultSelect(entry)}</div>
    <p className="hint">{entry.hint}</p></Fragment>)}</>;
  const autoPreviewsHint = <p className="hint">{t('Prepare model, Appearance & weapons and Physics & preview then load their 3D view by themselves when the page is shown: once per model, and only when nothing else is running. Previews of Blender, FBX and MMD files start Blender, which takes a while on slower PCs. Off: each view loads with its button.')}</p>;
  // How loud the app plays sounds (this PC only; never a project value), shown with the page's own preferences.
  const appVolumeRow = !embedded && <AppVolumeRow gameSet={!!(dirty ? savedPak ?? '' : settings.pak).trim()}/>;
  const ignored = ignoredNotifications > 0 && showIgnoredNotifications && <div className="row"><button disabled={busy} onClick={showIgnoredNotifications}>{t('Show ignored notifications again')}</button><span className="hint">{tp(ignoredNotifications, {one: "One notification is ignored in the sidebar's Notifications.", other: "{count} notifications are ignored in the sidebar's Notifications."})}</span></div>;
  // The notices before changes that reach beyond the hero (ReachNotice), once they were accepted on this PC.
  const notices = acceptedNotices.length > 0 && <div className="row"><button onClick={showNoticesAgain}>{t('Show these notices again')}</button><span className="hint">{acceptedNotices.includes('every-hero') && acceptedNotices.includes('all-mods')
    ? t('The notices before changes for every hero and for all your mods were accepted on this PC.')
    : acceptedNotices.includes('every-hero') ? t('The notice before changes for every hero was accepted on this PC.') : t('The notices before changes for all your mods were accepted on this PC.')}</span></div>;
  const folderActions = <div className="row"><button disabled={busy} onClick={()=>detect()}>{t('Detect tools')}</button><button disabled={busy} onClick={()=>detect(true)}>{t('Search a folder…')}</button>{fixable.length > 0 && <button disabled={busy} onClick={() => void fixAll()}>{tp(fixable.length, {one: 'Fix the marked path', other: 'Fix all {count} marked paths'})}</button>}{embedded && verify ? <button className="primary" disabled={busy} onClick={verify}>{t('Save and check tools')}</button> : <button disabled={busy} onClick={check}>{t('Check paths')}</button>}</div>;
  const checkSummary = checks && <p className={`settings-check-summary ${problems.length ? 'has-problems' : 'all-good'}`} role="status">{problems.length === 0 ? t('All required paths look right.') : fixable.length
          ? tp(problems.length, {one: '{count} path needs fixing. Each one says what is wrong; use the suggested path where offered.', other: '{count} paths need fixing. Each one says what is wrong; use the suggested path where offered.'})
          : tp(problems.length, {one: '{count} path needs fixing. Each one says what is wrong.', other: '{count} paths need fixing. Each one says what is wrong.'})}</p>;
  const folderBody = <>
        {checkSummary}
        <div className="settings-fields">{renderPaths(pathFields)}</div>
        {modelCheck && <div className="settings-model-check"><strong>{t('Model compiler')}</strong><FieldStatus check={modelCheck} busy={busy} apply={value => settings && update({...settings, cswin: value})}/>{modelCheck.backend && settings.model_backend !== modelCheck.backend && <button className="primary" disabled={busy} onClick={() => update({...settings, model_backend: modelCheck.backend!})}>{t('Compile models with Reduced CSDK 13')}</button>}</div>}
        {testSetup && <SetupTestPanel test={testSetup} busy={busy} go={go} inSettings={!embedded}/>}
  </>;
  const pathCheck = status && <><dl className="summary-list">{Object.entries(status.files_found).map(([name,found])=><Fragment key={name}><dt>{pathCheckName(name)}</dt><dd><StateLabel tone={found?'ready':'attention'}>{found?t('Found'):t('Not found')}</StateLabel></dd></Fragment>)}<dt>{t('Model compiler')}</dt><dd><StateLabel tone={status.model_files_found?'ready':'attention'}>{status.model_files_found?t('Found'):t('Not set up')}</StateLabel></dd></dl><p className="hint">{status.model_status}</p></>;
  // The tools the path check lists, the model compiler included: how many it found.
  const checked = status ? [...Object.values(status.files_found), status.model_files_found] : [];
  const pathsFound = checked.filter(Boolean).length, pathsChecked = checked.length;
  const toolsetExplain = explain(<p className="hint">{t('Not needed with Reduced CSDK 13. Only for setups that still compile hero models with a toolset downloaded from Steam.')}</p>, t('Downloaded model toolset (older setups)'));
  const backendExplain = explain(<p className="hint">{t('Leave the backend on auto: Reduced CSDK 13 compiles the models; without it, a downloaded model toolset is used. cswin forces the toolset, csdk forces the Community SDK.')}</p>, t('Model compiler backend'));
  const advancedBody = <>{renderPaths(advancedPathFields)}
        <details className="disclosure settings-toolset"><summary>{t('Downloaded model toolset (older setups)')}</summary><div className="disclosure-content">
          {!(short && modelSetup) && toolsetExplain}
          {modelSetup && <div className="row"><button disabled={busy} onClick={modelSetup}>{t('Set up model compiler…')}</button>{short && toolsetExplain}</div>}
          <div className="settings-fields">{renderPaths(toolsetPathFields)}</div>
        </div></details>
        {expert&&([{key:'model_backend', label:m('Model compiler backend'), values:['auto','cswin','csdk']},{key:'model_format',label:m('ModelDoc format'),values:['auto','40','41']},{key:'vpk_backend',label:m('Packaging backend'),values:['builtin','valve']}] as const).map(field => <div className="field" key={field.key}>{short && field.key === 'model_backend' ? <span className="settings-label-line"><label htmlFor={`settings-${field.key}`}>{t(field.label)}</label>{backendExplain}</span> : <label htmlFor={`settings-${field.key}`}>{t(field.label)}</label>}<select id={`settings-${field.key}`} disabled={busy} value={settings[field.key]} onChange={event => update({...settings, [field.key]: event.target.value})}>{[...new Set([...field.values, settings[field.key]])].map(value => <option key={value} value={value}>{value}</option>)}</select></div>)}
        {expert&&!short&&backendExplain}
  </>;
  const shortcuts = <details className="disclosure"><summary>{t('Keyboard shortcuts')}</summary><div className="disclosure-content"><dl className="summary-list shortcut-list">{SHORTCUTS.map(([keys,what])=><Fragment key={keys}><dt><kbd>{keys}</kbd></dt><dd>{t(what)}</dd></Fragment>)}</dl></div></details>;

  if (withSections) {
    const savesText = (saves: SettingsSection['saves']) => saves === 'now' ? t('Saved at once') : saves === 'save' ? t('Needs Save settings') : version ? t('Version {version}', {version}) : '';
    // The page's groups: each a plain label over its rows (only drawn when it holds something).
    const group = (label: string, rows: ReactNode, className = '') => rows && <div className={`settings-group ${className}`}><div className="settings-group-label">{label}</div>{rows}</div>;
    const has = (...parts: unknown[]) => parts.some(Boolean);
    const generalRows = {
      onboarding: onboarding && <div className="settings-row"><div><div className="settings-row-label">{t('New-user setup')}</div>{explain(<p className="hint">{t('Reopen the setup guide.')}</p>, t('New-user setup'))}</div><button disabled={busy} onClick={onboarding}>{t('Open new-user setup')}</button></div>,
      guide: setGuideShown && <div className="settings-row"><div><Switch label={t('Show New-user setup in the sidebar (Getting started)')} value={guideShown !== false} onChange={setGuideShown} disabled={busy}/>{explain(<p className="hint">{t("Hide it once you know the six steps; Done on the guide's last step hides it as well. It stays available from Open new-user setup above.")}</p>)}</div></div>,
      previews: savePreference && <div className="settings-row"><div><Switch label={t('Load 3D previews automatically')} value={settings.auto_previews ?? false} onChange={auto_previews => savePreference({auto_previews})} disabled={busy}/>{explain(autoPreviewsHint)}</div></div>,
    };
    const general = <div className="settings-general">
      <div className="settings-general-column">
        {group(t('Language'), has(languageRow, appVolumeRow) && <>{languageRow && <div className="settings-row settings-language-row">{languageRow}</div>}{appVolumeRow}</>)}
        {group(t('Getting started'), has(generalRows.onboarding, generalRows.guide, generalRows.previews) && <>{generalRows.onboarding}{generalRows.guide}{generalRows.previews}</>)}
        {(ignored || notices) && <div className="settings-group settings-general-notices">{ignored}{notices}</div>}
      </div>
      {defaults.length > 0 && <div className="settings-general-column">
        {group(t('Defaults for new work'), <div className="settings-preferences">{defaults.map(entry => <div className="settings-row settings-default-row" key={entry.id}>
          <div><label className="settings-row-label" htmlFor={entry.id}>{entry.label}</label>{explain(<p className="hint">{entry.hint}</p>, entry.label)}</div>{defaultSelect(entry)}</div>)}</div>)}
      </div>}
    </div>;
    // The same preference as the Explanations box in each page head (one store, the kit's own box).
    const explanationsRow = <div className="settings-row settings-explanations-row"><div><Explanations/>{explain(<p className="hint">{t('The same choice as the Explanations box in each page’s head: Full or Short. Errors, warnings and notes always show.')}</p>)}</div></div>;
    const appearance = chooseTheme && <>
      <ThemeChooser columns aside={explanationsRow} foot={explain(<p className="hint">{t('A theme changes at once and is kept with your settings, so it survives restarts and reinstalls. The mark in the sidebar and the window icon (title bar and taskbar) follow it. Customize… makes your own from any theme: a color picker or a hex code for each color, with a live preview.')}</p>)}
        active={theme} customs={customThemes} disabled={busy} effects={savePreference && settings ? {choices: backdropChoices(settings), view: viewBackdropOf(settings.view_backdrop), save: savePreference} : undefined} onChoose={chooseTheme} onCustomize={() => setEditor({start: themeById(theme, customThemes)})} onEdit={preset => setEditor({start: themeById(preset.id, customThemes), editing: preset})} onDelete={id => { if (saveCustomThemes) { saveCustomThemes(customThemes.filter(custom => custom.id !== id)); if (id === theme) chooseTheme('original'); } }}/>
      {editor && <ThemeCustomizer start={editor.start} editing={editor.editing} customs={customThemes} disabled={busy} onCancel={() => setEditor(null)} onSave={preset => { saveCustomThemes?.([...customThemes.filter(custom => custom.id !== preset.id), preset]); chooseTheme(preset.id); setEditor(null); }}/>}
    </>;
    // Folders and tools by importance: what every build needs, then Blender beside the model compiler and its test.
    const modelBox = (modelCheck || testSetup) && <>
      {modelCheck && <div className="settings-model-check"><strong>{t('Model compiler')}</strong><FieldStatus check={modelCheck} busy={busy} apply={value => settings && update({...settings, cswin: value})}/>{modelCheck.backend && settings.model_backend !== modelCheck.backend && <button className="primary" disabled={busy} onClick={() => update({...settings, model_backend: modelCheck.backend!})}>{t('Compile models with Reduced CSDK 13')}</button>}</div>}
      {testSetup && <SetupTestPanel test={testSetup} busy={busy} go={go} inSettings={!embedded}/>}
    </>;
    const tools = <>
      {checkSummary}
      {group(t('Every build needs these'), <div className="settings-fields settings-tools-grid">{renderPaths(requiredFields, true)}</div>, 'settings-tools-required')}
      <div className="settings-tools-pair">
        {group(t('Needed to prepare Blender, FBX, glTF and MMD models'), <div className="settings-fields settings-tools-grid">{renderPaths(blenderFields)}</div>, 'settings-tools-blender')}
        {group(t('Model compiler'), modelBox, 'settings-tools-model')}
      </div>
      <div className="settings-tools-folds">
        {pathCheck && <details className="disclosure settings-path-check"><summary><h3>{t('Path check')}</h3> <small>{t('Found {found} of {count} · from the last Check paths', {found: pathsFound, count: pathsChecked})}</small></summary><div className="disclosure-content">{pathCheck}</div></details>}
        <ToolDownloads busy={busy}/>
      </div>
    </>;
    const body: Record<SettingsSectionId, ReactNode> = {
      general,
      appearance,
      tools,
      storage,
      advanced: <><div className="settings-fields">{advancedBody}</div>{expert && diagnostics}</>,
      about: <>{shortcuts}{about}</>,
    };
    // Each box: its name, how it saves (or the paths to fix) as its value (up to two lines), its description as the tooltip.
    const toneOf = (entry: SettingsSection): StudioTone => entry.saves === null ? 'quiet'
      : entry.id === 'tools' && problems.length ? 'attention'
      : entry.id === 'tools' && !checks ? 'quiet' : 'ok';
    const places: StudioPlace<SettingsSectionId>[] = SETTINGS_SECTIONS.map(entry => {
      const saves = savesText(entry.saves), sub = t(entry.sub, {builtIn: BUILT_IN_THEMES.length, new: PALETTE_THEMES.length}), toFix = entry.id === 'tools' && problems.length > 0 ? tp(problems.length, {other: '{count} to fix'}) : '';
      return {id: entry.id, label: t(entry.name), value: toFix ? `${toFix} · ${saves}` : saves, title: sub, detail: sub, tone: toneOf(entry)};
    });
    return <div className="settings-studio">
      {studioHead}
      <StudioPlaces className="settings-places" wrapWords narrow={{minWidth: 180}} label={t('Settings sections')} base={idPrefix} active={shownSection} onSelect={showSection} groups={[{id: 'sections', label: t('Settings sections'), places}]}/>
      {SETTINGS_SECTIONS.map(entry => <StudioTabPanel key={entry.id} base={idPrefix} id={entry.id} active={entry.id === shownSection} className={`settings-card settings-card-${entry.id}`}>
        <div className="settings-card-head"><div className="settings-card-name">{entry.id === 'storage'
          // Storage brings its own heading (kept for screen readers); the card shows the name without a second one.
          ? <div className="settings-card-title" id={`${idPrefix}-${entry.id}-title`}>{t(entry.name)}</div>
          : <h2 className="settings-card-title" id={`${idPrefix}-${entry.id}-title`}>{t(entry.name)}</h2>}<p className="hint">{t(entry.sub, {builtIn: BUILT_IN_THEMES.length, new: PALETTE_THEMES.length})}</p>{entry.saves && <StudioValue tone={entry.saves === 'now' ? 'ok' : undefined}>{savesText(entry.saves)}</StudioValue>}</div>
          {entry.id === 'tools' && <div className="settings-card-actions">{folderActions}</div>}</div>
        {body[entry.id]}
      </StudioTabPanel>)}
      {studioBar(dirty ? t('Unsaved changes') : t('Settings saved'), dirty ? 'changed' : 'ok')}
    </div>;
  }

  return <>
    {pageTitle}
    <>
      {!embedded && onboarding && <div className="setup-entry"><div><h2>{t('Getting started')}</h2><p>{t('Reopen the setup guide.')}</p></div><div className="row"><button disabled={busy} onClick={onboarding}>{t('Open new-user setup')}</button></div></div>}
      <ToolDownloads busy={busy} expanded={embedded}/>
      {!embedded && chooseTheme && <Section title={t('Appearance')} id="appearance">
        {languageRow}
        {themes}
        {setGuideShown && <><Check label={t('Show New-user setup in the sidebar (Getting started)')} value={guideShown !== false} onChange={setGuideShown} disabled={busy}/><p className="hint">{t("Hide it once you know the six steps; Done on the guide's last step hides it as well. It stays available from Open new-user setup below.")}</p></>}
        {savePreference && <div className="settings-preferences">
          {defaultFitField}
          <Check label={t('Load 3D previews automatically')} value={settings.auto_previews ?? false} onChange={auto_previews => savePreference({auto_previews})} disabled={busy}/>
          {autoPreviewsHint}
        </div>}
        {appVolumeRow}
        {ignored}
        {notices}
      </Section>}
      <Section title={t('Folders and tools')} actions={folderActions}>
        {folderBody}
      </Section>
      {pathCheck&&<Section title={t('Path check')}>{pathCheck}</Section>}
      <details className="disclosure"><summary>{t('Advanced configuration')}</summary><div className="disclosure-content settings-fields">{advancedBody}</div></details>
      {!embedded&&shortcuts}
    </>
  </>;
}
