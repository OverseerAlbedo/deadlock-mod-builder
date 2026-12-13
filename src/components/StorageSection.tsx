import { ask } from '@tauri-apps/plugin-dialog';
import { openFor } from '../dialogs';
import { Fragment, useState } from 'react';
import { api, basename } from '../api';
import type { Project, Settings, StorageClearRequest, StorageClearResult, StorageKind, StorageProject, StorageReport } from '../models';
import { Section, StateLabel } from './Primitives';
import { formatDateTime, m, t, tp, useT, type Values } from '../i18n';
import { T } from '../i18n/T';
import { shownHero, useGameNames } from '../i18n/gameNames';
// i18n-area: settings

export function formatBytes(bytes: number): string {
  if (bytes < 1024 * 1024) return `${Math.max(0, Math.round(bytes / 1024))} KB`;
  if (bytes < 1024 ** 3) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
  return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
}

/** Each kind's name and line of help, in English (drawn translated). */
const kinds: Record<StorageKind, {label: string; hint: (settings: Settings) => {text: string; values?: Values}}> = {
  preparation: {label: m('Model preparation'), hint: s => ({text: s.keep_previous_preparation === false ? m('Imported sources and converted models. Clear keeps the run the project uses.') : m('Imported sources and converted models. Clear keeps the run the project uses and the previous one.')})},
  originals: {label: m('Original hero files'), hint: () => ({text: m('Extracted from the game. Extracted again when needed.')})},
  backups: {label: m('Backups'), hint: s => ({text: m('Replaced VPKs and earlier original files. Clear keeps the newest {count} per file.'), values: {count: s.keep_backups ?? 1}})},
  output: {label: m('Built VPK'), hint: () => ({text: m('The finished mod. Kept until you remove the project data.')})},
  build_data: {label: m('Build caches and staging'), hint: () => ({text: m('Recreated by the next Analyze or Build.')})},
  compiler: {label: m('Compiler working folders'), hint: () => ({text: m('Copies in the Community SDK (material and, with Reduced CSDK 13, model folders) and in the model toolset when one is used. Recreated by the next build.')})},
  temporary: {label: m('Leftovers'), hint: () => ({text: m('From interrupted operations.')})},
  records: {label: m('Records and analysis'), hint: () => ({text: m('Project snapshots, build records and texture analysis.')})},
};
/** What the last removal or search did (drawn in the interface language). `projects`: Remove selected. */
type Outcome = {kind: 'removed'; bytes: number; skipped: number} | {kind: 'found'; count: number}
  | {kind: 'projects'; removed: number; kept: number; total: number; bytes: number; cancelled: boolean};
function outcomeText(outcome: Outcome): string {
  if (outcome.kind === 'found') return outcome.count ? tp(outcome.count, {other: 'Found {count} project file(s).'}) : t('No project files were found in that folder.');
  if (outcome.kind === 'projects') {
    const values = {removed: outcome.removed, total: outcome.total, size: formatBytes(outcome.bytes), failed: outcome.kept};
    if (outcome.cancelled) return outcome.kept
      ? t('Stopped by the cancel: removed {removed} of {total} projects ({size}); {failed} could not be removed (see Logs).', values)
      : t('Stopped by the cancel: removed {removed} of {total} projects ({size}).', values);
    if (outcome.kept) return t('Removed {removed} of {total} projects ({size}); {failed} could not be removed (see Logs).', values);
    return tp(outcome.removed, {one: 'Removed {count} project ({size}).', other: 'Removed {count} projects ({size}).'}, {size: values.size});
  }
  return outcome.skipped ? tp(outcome.skipped, {other: 'Removed {size}; {count} item(s) could not be removed (see Logs).'}, {size: formatBytes(outcome.bytes)}) : t('Removed {size}.', {size: formatBytes(outcome.bytes)});
}
/** How many project names the Remove selected question lists before "and N more". */
const NAMES_SHOWN = 5;
/** The open project and one with a build lock are never removed (the backend refuses them too). */
const removable = (entry: StorageProject) => !entry.open && !entry.locked;
/** Why a row cannot be ticked or removed. */
const notRemovable = (entry: StorageProject) => entry.open ? t('Open another project first') : entry.locked ? t('Close any running build first') : undefined;
/** The one question for Remove selected: count and size, the names, the projects without a known saved file, what stays. */
function removeSelectedQuestion(chosen: StorageProject[]): string {
  const size = formatBytes(chosen.reduce((sum, entry) => sum + entry.bytes, 0));
  const names = chosen.slice(0, NAMES_SHOWN).map(projectChoice);
  if (chosen.length > NAMES_SHOWN) names.push(tp(chosen.length - NAMES_SHOWN, {one: 'and {count} more', other: 'and {count} more'}));
  const unsaved = chosen.filter(entry => !entry.project_file).length;
  const lines = [tp(chosen.length, {one: 'Remove all stored data of {count} project ({size}), including its built VPK and compiler folders?', other: 'Remove all stored data of {count} projects ({size}), including their built VPKs and compiler folders?'}, {size}), names.join('\n')];
  if (unsaved) lines.push(unsaved === chosen.length ? tp(unsaved, {one: 'No saved project file is known for it.', other: 'No saved project file is known for any of them.'}) : tp(unsaved, {other: 'No saved project file is known for {count} of them.'}));
  const stays = unsaved < chosen.length ? [chosen.length === 1 ? t('Its saved project file stays, but it must be prepared and built again.') : t('Saved project files stay, but these projects must be prepared and built again.')] : [];
  lines.push([...stays, t('Installed mods in Deadlock are not touched.')].join('\n'));
  return lines.join('\n\n');
}
const clearable: StorageKind[] = ['preparation', 'originals', 'backups', 'build_data', 'compiler', 'temporary'];
const cleanup: StorageKind[] = ['preparation', 'backups', 'build_data', 'compiler', 'temporary'];

/** The project's name as saved (data) and its hero as the game names it in the interface language. */
function projectLabel(entry: StorageProject) {
  if (entry.name) return entry.hero ? `${entry.name} · ${shownHero(entry.hero)}` : entry.name;
  return t('Project {id}', {id: entry.id.slice(0, 8)});
}
/** A project as a removal question names it: two projects of one name differ by their saved file and its time. */
function projectChoice(entry: StorageProject) {
  if (!entry.project_file) return projectLabel(entry);
  const values = {project: projectLabel(entry), file: basename(entry.project_file)};
  return entry.saved ? t('{project} · {file} · saved {time}', {...values, time: formatDateTime(entry.saved * 1000)}) : t('{project} · {file}', values);
}
function projectState(entry: StorageProject) {
  if (entry.locked) return <StateLabel tone="attention">{t('Build lock present')}</StateLabel>;
  if (entry.open) return <StateLabel tone="ready">{t('Open now')}</StateLabel>;
  if (entry.project_file) {
    // The file name is its own element: it may break anywhere (styles.css), the state words only between words.
    const file = basename(entry.project_file);
    return <StateLabel tone="ready" title={t('Saved · {file}', {file})}>
      <T text="Saved · {file}" values={{file: <span className="storage-file">{file}</span>}}/></StateLabel>;
  }
  if (!entry.workspace) return <StateLabel tone="neutral">{t('Only compiler folders remain')}</StateLabel>;
  return <StateLabel tone="neutral">{t('No saved project file known')}</StateLabel>;
}

export function StorageSection({ settings, update, project, busy, dirty, operate }: {
  settings: Settings; update: (settings: Settings) => void; project: Project | null;
  busy: boolean; dirty: boolean;
  operate: <T,>(label: string, operation: () => Promise<T>, canCancel?: boolean) => Promise<T | undefined>;
}) {
  useT();
  useGameNames();
  const [report, setReport] = useState<StorageReport | null>(null);
  const [message, setMessage] = useState<Outcome | null>(null);
  const [expanded, setExpanded] = useState<string | null>(null);
  /** Ticked projects (Remove selected); only ids of removable rows of the shown report count. */
  const [ticked, setTicked] = useState<ReadonlySet<string>>(() => new Set());
  /** Shows a report; a tick whose project is gone or no longer removable is dropped. */
  const show = (next: StorageReport) => {
    setReport(next);
    setTicked(current => new Set([...current].filter(id => next.projects.some(entry => entry.id === id && removable(entry)))));
  };
  /** `keepMessage`: the measure that follows a removal keeps the line about it. */
  const measure = (keepMessage = false) => operate(m('Could not measure stored data'), async () => { show(await api.storageReport(project)); if (!keepMessage) setMessage(null); }, true);
  /** `question`: the question as it is shown (in the interface language). One backend operation; when it
   * comes back without a report (stopped by a cancel), the table is measured afterwards, awaited. */
  const clear = async (request: StorageClearRequest, question: string, outcome: (result: StorageClearResult) => Outcome = result => ({kind: 'removed', bytes: result.removed_bytes, skipped: result.skipped.length})) => {
    if (!await ask(question, {title: t('Clear stored data'), kind: 'warning', okLabel: t('Remove'), cancelLabel: t('Keep')})) return;
    const after = {measure: false};
    await operate(m('Could not clear stored data'), async () => {
      const {result, report} = await api.storageClear(request, project);
      setMessage(outcome(result));
      if (request.projects) setTicked(new Set());
      if (report) show(report); else after.measure = true;
    }, true);
    if (after.measure) await measure(true);
  };
  const choosable = report?.projects.filter(removable) ?? [];
  const chosen = choosable.filter(entry => ticked.has(entry.id));
  const tick = (id: string, on: boolean) => setTicked(current => { const next = new Set(current); if (on) next.add(id); else next.delete(id); return next; });
  const removeSelected = () => void clear({projects: chosen.map(entry => entry.id)}, removeSelectedQuestion(chosen), result => ({
    kind: 'projects', removed: result.projects_removed?.length ?? 0, kept: result.projects_kept?.length ?? 0, total: chosen.length, bytes: result.removed_bytes, cancelled: result.cancelled ?? false}));
  const find = async () => {
    const folder = await openFor('project', {title: t('Folder with saved projects'), directory: true, multiple: false});
    if (typeof folder !== 'string') return;
    await operate(m('Could not search for projects'), async () => {
      const found = await api.storageFindProjects(folder);
      show(await api.storageReport(project));
      setMessage({kind: 'found', count: found});
    }, true);
  };
  const unusedShared = report?.shared.filter(entry => !entry.used_by.length) ?? [];
  return <Section title={t('Storage')} actions={<div className="row">
    <button className="primary" disabled={busy} onClick={() => void measure()}>{report ? t('Measure again') : t('Measure storage')}</button>
    {report && <button className="primary" disabled={busy || !report.reclaimable} onClick={() => void clear({kinds: cleanup, unused_shared: true}, t('Remove data the builder can recreate in every project (about {size})? Built VPKs, the data each project uses and the newest backups stay.', {size: formatBytes(report.reclaimable)}))}>{t('Clean up all projects…')}</button>}
  </div>}>
    <p className="hint"><T text="Projects are built in <code>{folder}</code>. The builder also keeps working copies per project in the Community SDK folder (and in the model toolset folder when one is used)." values={{folder: settings.workspace || t('the workspace folder')}}/></p>
    <div className="settings-fields storage-retention">
      <div className="field"><label htmlFor="storage-keep-backups">{t('Backups kept per file')}</label>
        <select id="storage-keep-backups" disabled={busy} value={settings.keep_backups ?? 1} onChange={event => update({...settings, keep_backups: Number(event.target.value)})}>
          {[0, 1, 2, 3, 5].map(value => <option key={value} value={value}>{value === 0 ? t('None') : value}</option>)}
        </select></div>
      <label className="checkbox checkbox-line"><input type="checkbox" disabled={busy} checked={settings.keep_previous_preparation ?? true} onChange={event => update({...settings, keep_previous_preparation: event.target.checked})} /> {t('Keep the previous model preparation')}</label>
      <label className="checkbox checkbox-line"><input type="checkbox" disabled={busy} checked={settings.clear_build_data_after_build ?? false} onChange={event => update({...settings, clear_build_data_after_build: event.target.checked})} /> {t('Clear build caches and compiler folders after each successful build')}</label>
      {dirty && <p className="hint">{t('Save settings to apply these choices.')}</p>}
    </div>
    {message && <p role="status">{outcomeText(message)}</p>}
    {report && <>
      <dl className="summary-list">
        <dt>{t('Total')}</dt><dd>{formatBytes(report.bytes)}</dd>
        <dt>{t('Can be cleared')}</dt><dd>{formatBytes(report.reclaimable)}</dd>
      </dl>
      <div className="row storage-selection">
        <button className="storage-remove-selected" disabled={busy || !chosen.length} onClick={removeSelected}>
          {chosen.length ? tp(chosen.length, {other: 'Remove selected: {count} ({size})…'}, {size: formatBytes(chosen.reduce((sum, entry) => sum + entry.bytes, 0))}) : t('Remove selected…')}</button>
      </div>
      <div className="table-scroll"><table className="storage-table">
        <thead><tr>
          <th className="storage-tick"><input type="checkbox" aria-label={t('Select all projects that can be removed')} disabled={busy || !choosable.length}
            checked={choosable.length > 0 && chosen.length === choosable.length}
            ref={element => { if (element) element.indeterminate = chosen.length > 0 && chosen.length < choosable.length; }}
            onChange={() => setTicked(chosen.length === choosable.length ? new Set() : new Set(choosable.map(entry => entry.id)))}/></th>
          <th>{t('Project')}</th><th>{t('State')}</th><th>{t('Size')}</th><th>{t('Can clear')}</th><th><span className="sr-only">{t('Actions')}</span></th></tr></thead>
        <tbody>{report.projects.map(entry => <Fragment key={entry.id}>
          <tr>
            <td className="storage-tick"><input type="checkbox" aria-label={t('Select “{project}”', {project: projectLabel(entry)})} title={notRemovable(entry)}
              disabled={busy || !removable(entry)} checked={removable(entry) && ticked.has(entry.id)} onChange={event => tick(entry.id, event.target.checked)}/></td>
            <th scope="row" title={entry.workspace ?? entry.id}>{projectLabel(entry)}</th>
            <td className="storage-state">{projectState(entry)}</td>
            <td className="storage-size">{formatBytes(entry.bytes)}</td>
            <td className="storage-size">{formatBytes(entry.reclaimable)}</td>
            <td className="row">
              <button className="tertiary" aria-expanded={expanded === entry.id} onClick={() => setExpanded(expanded === entry.id ? null : entry.id)}>{t('Details')}</button>
              <button className="tertiary" disabled={busy || entry.open || entry.locked} title={entry.open ? t('Open another project first') : undefined}
                onClick={() => void clear({project: entry.id, remove_project: true}, entry.project_file
                  ? t('Remove all stored data of “{project}” ({size}), including its built VPK and compiler folders? Its saved project file stays, but it must be prepared and built again. Installed mods in Deadlock are not touched.', {project: projectChoice(entry), size: formatBytes(entry.bytes)})
                  : t('Remove all stored data of “{project}” ({size}), including its built VPK and compiler folders? No saved project file is known for it. Installed mods in Deadlock are not touched.', {project: projectLabel(entry), size: formatBytes(entry.bytes)}))}>{t('Remove…')}</button>
            </td>
          </tr>
          {expanded === entry.id && <tr className="storage-details"><td colSpan={6}><table>
            <tbody>{entry.usage.map(usage => <tr key={usage.kind}>
              <th scope="row">{t(kinds[usage.kind].label)}<p className="hint">{(hint => t(hint.text, hint.values))(kinds[usage.kind].hint(settings))}</p></th>
              <td className="storage-size">{formatBytes(usage.bytes)}</td>
              <td>{clearable.includes(usage.kind) ? <button disabled={busy || entry.locked || !usage.reclaimable}
                onClick={() => void clear({project: entry.id, kinds: [usage.kind]}, t('Remove {size} of {what} from “{project}”?', {size: formatBytes(usage.reclaimable), what: t(kinds[usage.kind].label).toLowerCase(), project: projectLabel(entry)}))}>
                {t('Clear {size}', {size: formatBytes(usage.reclaimable)})}</button> : <span className="muted">{t('Kept')}</span>}</td>
            </tr>)}</tbody>
          </table></td></tr>}
        </Fragment>)}</tbody>
      </table></div>
      {report.shared.length > 0 && <>
        <h3>{t('Shared original hero files')}</h3>
        <p className="hint">{t('Extracted once per hero and game version and used by every project of that hero.')}</p>
        <div className="table-scroll"><table className="storage-table"><tbody>{report.shared.map(entry => <tr key={entry.key}>
          <th scope="row">{entry.model ? basename(entry.model) : entry.key}</th>
          <td>{entry.used_by.length ? tp(entry.used_by.length, {other: '{count} project(s)'}) : t('Not used')}</td>
          <td className="storage-size">{formatBytes(entry.bytes)}</td>
        </tr>)}</tbody></table></div>
        {unusedShared.length > 0 && <button disabled={busy} onClick={() => void clear({unused_shared: true}, tp(unusedShared.length, {other: 'Remove {count} unused original hero file set(s) ({size})?'}, {size: formatBytes(unusedShared.reduce((sum, entry) => sum + entry.bytes, 0))}))}>{t('Remove unused')}</button>}
      </>}
      <p className="hint">{t('Projects saved before this version are recognised once you open or save them.')} <button className="tertiary" disabled={busy} onClick={() => void find()}>{t('Find saved projects in a folder…')}</button></p>
    </>}
  </Section>;
}
