import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import type { TimingReport, TimingRun, TimingStep } from '../models';
import { Status } from './Primitives';
import { formatDateTime, m, t, tc, tp, useLanguage, useT } from '../i18n';
import { operationName, stepMatches, stepName, stepReason } from './stepNames';
import { Timings, TimingsBar, TimingsHead } from './Timings';
import { childrenOf, shortDuration, summarize, type Phase, type Piece, type RunSummary } from './timingPhases';
import './timingsSummary.css';
// i18n-area: common

/** Step timings shows a run as a summary (the default) or as the full list of every step. App holds the choice,
 * so it stays while the app is open and a new start opens the summary. */
export type TimingsView = 'summary' | 'full';
/** `report`: the latest run (or an opened report file). `runs`: the kept runs of the open project, newest first
 * (the back end keeps the last 10); `loadRun` reads one. */
type Props = { report: TimingReport | null; openReport: () => void; busy: boolean; view: TimingsView; onView: (view: TimingsView) => void;
  runs?: TimingRun[]; loadRun?: (runId: string) => Promise<TimingReport>; onLoadFailure?: (cause: unknown) => void };
/** A run as the Run picker names it: when it started (local time) and what kind of run it was. */
const runLabel = (run: { started_utc: string; operation: string }) => t('{time} · {operation}', {time: formatDateTime(run.started_utc), operation: operationName(run.operation)});

export function TimingsPage({ report, openReport, busy, view, onView, runs = [], loadRun, onLoadFailure }: Props) {
  const t = useT();
  useLanguage();
  // An earlier run chosen in the picker; none: the latest run (`report`), which follows a run as it goes.
  const [chosen, setChosen] = useState<TimingReport | null>(null);
  const asked = useRef(0);
  const choose = (runId: string) => {
    const ask = ++asked.current;
    if (!runId || !loadRun) { setChosen(null); return; }
    loadRun(runId).then(found => { if (ask === asked.current) setChosen(found); }).catch(cause => { if (ask === asked.current) onLoadFailure?.(cause); });
  };
  // With no latest run (a new start of the app), the project's newest kept run is shown.
  const newest = runs[0]?.run_id;
  useEffect(() => { if (!report && !chosen && newest) choose(newest); }, [report, newest]); // eslint-disable-line react-hooks/exhaustive-deps
  const shown = chosen ?? report;
  const open = () => { asked.current++; setChosen(null); openReport(); };
  const views: [TimingsView, string][] = [['summary', m('Summary')], ['full', m('Full list')]];
  const switcher = <div className="segmented timings-view" role="radiogroup" aria-label={t('Step timings view')}>
    {views.map(([value, label]) => <button key={value} type="button" role="radio" aria-checked={view === value} onClick={() => onView(value)}>{t(label)}</button>)}
  </div>;
  // The latest run first, then the kept runs (an opened report file is not kept: it shows only while it is open).
  const choices: { value: string; label: string }[] = [];
  if (report) choices.push({value: '', label: runLabel(report)});
  for (const run of runs) if (run.run_id !== report?.run_id) choices.push({value: run.run_id, label: runLabel(run)});
  if (chosen && chosen.run_id !== report?.run_id && !runs.some(run => run.run_id === chosen.run_id)) choices.push({value: chosen.run_id, label: runLabel(chosen)});
  const value = chosen && chosen.run_id !== report?.run_id ? chosen.run_id : '';
  const picker = choices.length > 0 && <label className="timings-run">
    <span className="eyebrow">{t('Run')}</span>
    <select aria-label={t('Run')} value={value} onChange={event => choose(event.target.value)}>
      {choices.map(choice => <option key={choice.value || 'latest'} value={choice.value}>{choice.label}</option>)}
    </select>
  </label>;
  if (view === 'full') return <Timings key={shown?.run_id} report={shown} openReport={open} busy={busy} switcher={switcher} picker={picker} />;
  return <TimingsSummary key={shown?.run_id} report={shown} openReport={open} busy={busy} switcher={switcher} picker={picker} />;
}

/** A step's name as Summary shows it: a resource path is shortened to its last part. */
const brief = (name: string) => stepName(name).replace(/[^\s:：]*\/([^/\s]+)/g, '$1');
const phaseName = (phase: Phase) => tc('timing phase', phase.name);
const Dot = ({ phase }: { phase: Phase }) => <i className={`timing-dot timing-phase-${phase.tone}`} aria-hidden="true" />;
const elapsed = (step: TimingStep) => step.status === 'skipped' ? '—' : t(shortDuration(step.inclusive_ns));

function TimingsSummary({ report, openReport, busy, switcher, picker }: { report: TimingReport | null; openReport: () => void; busy: boolean; switcher: ReactNode; picker: ReactNode }) {
  const t = useT();
  useLanguage();
  const summary = useMemo(() => report ? summarize(report) : null, [report]);
  const title = <TimingsHead switcher={switcher} />;
  if (!report || !summary) return <div className="timings-studio">{title}{picker}<div className="empty-state"><h2>{t('No timing report open')}</h2><p>{t('Analyze a model or open a saved timing report. Older logs without timing records cannot provide durations for unmeasured steps.')}</p></div><TimingsBar report={null} total="" openReport={openReport} busy={busy} /></div>;
  const soFar = (text: string, going: boolean) => going ? t('{time} so far', {time: text}) : text;
  const skipped = report.steps.filter(step => step.status === 'skipped').length;
  return <div className="timings-studio">
    {title}
    {picker}
    <div className="timings-summary">
      <section className="timings-total-card">
        <div>
          <span className="eyebrow timings-total-heading" title={`${operationName(report.operation)} · ${t('Total elapsed')}`}>{operationName(report.operation)} · {t('Total elapsed')}</span>
          <strong className="timings-total" data-testid="summary-total">{soFar(t(shortDuration(report.total_ns)), summary.running)}</strong>
          <div className="timings-result"><Status status={report.status} /><span>{tp(report.steps.length, {one: '{count} recorded step, {skipped} skipped', other: '{count} recorded steps, {skipped} skipped'}, {skipped})}</span></div>
        </div>
        <div className="timings-where">
          <span className="eyebrow">{t('Where the time went')}</span>
          {!summary.top.length ? <p className="hint">{t('No steps were recorded in this report.')}</p>
            : !summary.timed ? <p className="hint">{t('This report has no start times, so the time of each phase cannot be shown.')}</p>
            : <RunBar summary={summary} soFar={soFar} />}
        </div>
      </section>
      <Stopped report={report} />
      <div className="timings-columns">
        <Slowest summary={summary} report={report} />
        <ByPhase summary={summary} report={report} soFar={soFar} />
      </div>
    </div>
    <details className="technical"><summary>{t('Report details')}</summary><dl><dt>{t('Run')}</dt><dd className="mono">{report.run_id}</dd><dt>{t('Started')}</dt><dd>{report.started_utc}</dd><dt>{t('Finished')}</dt><dd>{report.finished_utc ?? t('Still running at time of capture')}</dd><dt>{t('Timing schema')}</dt><dd>{report.schema_version}</dd></dl></details>
    <TimingsBar report={report} total={soFar(t(shortDuration(report.total_ns)), summary.running)} openReport={openReport} busy={busy} />
  </div>;
}

function RunBar({ summary, soFar }: { summary: RunSummary; soFar: (text: string, going: boolean) => string }) {
  const t = useT();
  const total = summary.total || 1;
  // Pieces under 1 % of the run are drawn into the piece before them (the legend keeps the exact times).
  const drawn: Piece[] = [];
  const small = (piece: Piece) => (piece.to - piece.from) / total < 0.01;
  for (const piece of summary.pieces) {
    const last = drawn[drawn.length - 1];
    if (last && (last.phase?.id === piece.phase?.id || small(piece))) last.to = piece.to;
    else if (last && small(last)) { last.to = piece.to; last.phase = piece.phase; }
    else drawn.push({...piece});
  }
  // A label that does not fit its piece is left out (the legend names every phase); measured after each drawing
  // and when the bar changes size.
  const bar = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const element = bar.current;
    if (!element) return;
    const fit = () => element.querySelectorAll<HTMLElement>(':scope > span').forEach(piece => {
      const label = piece.querySelector('b');
      if (!label) return;
      label.hidden = false;
      label.hidden = piece.scrollWidth > piece.clientWidth;
    });
    fit();
    if (typeof ResizeObserver === 'undefined') return;
    const watch = new ResizeObserver(fit);
    watch.observe(element);
    return () => watch.disconnect();
  });
  return <>
    <div className="timings-bar" aria-hidden="true" ref={bar}>
      {drawn.map(piece => <span key={piece.from} className={piece.phase ? `timing-phase-${piece.phase.tone}` : 'timings-unmeasured'} style={{width: `${(piece.to - piece.from) / total * 100}%`}} title={piece.phase ? phaseName(piece.phase) : t('Not measured')}>{piece.phase && <b>{phaseName(piece.phase)}</b>}</span>)}
    </div>
    <ul className="timings-legend" aria-label={t('Where the time went')}>
      {summary.phases.map(run => <li key={run.phase.id}><Dot phase={run.phase} />{phaseName(run.phase)}<b>{(run.share === null ? '—' : soFar(t(shortDuration(run.share)), run.running))}</b></li>)}
      {summary.notMeasured !== null && summary.notMeasured > 0 && <li><i className="timing-dot timings-unmeasured" aria-hidden="true" />{t('Not measured')}<b>{t(shortDuration(summary.notMeasured))}</b></li>}
    </ul>
  </>;
}

/** Failed and cancelled steps, shown without opening anything. */
function Stopped({ report }: { report: TimingReport }) {
  const t = useT();
  const stopped = report.steps.filter(step => step.status === 'failed' || step.status === 'cancelled');
  if (!stopped.length) return null;
  // A stop passes up through the steps around it: show the innermost stopped step once, the stopped steps
  // around it as its path, and one error (its own, or the nearest one above it).
  const byId = new Map(report.steps.map(step => [step.id, step]));
  const stoppedIds = new Set(stopped.map(step => step.id));
  const inner = stopped.filter(step => !stopped.some(other => other.parent_id === step.id));
  const above = (step: TimingStep) => { const path: TimingStep[] = []; let current = step.parent_id ? byId.get(step.parent_id) : undefined;
    for (let guard = 0; current && stoppedIds.has(current.id) && guard < 64; guard++) { path.unshift(current); current = current.parent_id ? byId.get(current.parent_id) : undefined; }
    return path; };
  return <section className="timings-stopped" aria-label={t('Where it stopped')}>
    <span className="eyebrow">{t('Where it stopped')}</span>
    {inner.map(step => { const path = above(step); const error = step.error ?? [...path].reverse().find(item => item.error)?.error;
      return <div key={step.id} className="timings-stopped-step"><div className="timings-row-line"><span>{stepName(step.name)}{path.length > 0 && <small className="timings-path">{path.map(item => stepName(item.name)).join(' › ')}</small>}</span><Status status={step.status} /><span className="numeric">{elapsed(step)}</span></div>
        {error && <details className="step-error"><summary>{t('Error details')}</summary><pre>{error}</pre></details>}</div>; })}
  </section>;
}

function Slowest({ summary, report }: { summary: RunSummary; report: TimingReport }) {
  const t = useT();
  const children = useMemo(() => childrenOf(report.steps), [report]);
  // Ended steps only, whatever their result (a step that did not succeed shows it): their times no longer change,
  // so the list does not jump while a run goes on.
  const done = summary.top.filter(step => step.status !== 'skipped' && step.status !== 'running' && Number.isFinite(step.inclusive_ns));
  const slowest = [...done].sort((a, b) => b.inclusive_ns - a.inclusive_ns).slice(0, 5);
  const longest = slowest[0]?.inclusive_ns || 1;
  return <section className="timings-card" aria-label={t('Slowest steps')}>
    <span className="eyebrow">{t('Slowest steps')}</span>
    <ol className="timings-slowest">
      {slowest.map(step => { const inside = [...(children.get(step.id) ?? [])].sort((a, b) => b.inclusive_ns - a.inclusive_ns)[0]; const phase = summary.phaseOf.get(step.id)!;
        return <li key={step.id}><span className="timings-slow-name">{stepName(step.name)}{inside && <small>{t('Slowest inside: {name} {time}', {name: brief(inside.name), time: t(shortDuration(inside.inclusive_ns))})}</small>}</span>
          <span className="timings-slow-phase">{step.status === 'succeeded' ? <><Dot phase={phase} />{phaseName(phase)}</> : <Status status={step.status} />}</span><span className="numeric">{elapsed(step)}</span>
          <span className="timings-slow-bar" aria-hidden="true" style={{width: `${step.inclusive_ns / longest * 100}%`}} /></li>; })}
    </ol>
  </section>;
}

/** Every step folded per phase; a row opens in place. Open rows and phases are kept by id across refreshes. */
function ByPhase({ summary, report, soFar }: { summary: RunSummary; report: TimingReport; soFar: (text: string, going: boolean) => string }) {
  const t = useT();
  const language = useLanguage();
  const [query, setQuery] = useState('');
  const [open, setOpen] = useState<Set<string>>(new Set());
  const toggle = (id: string) => setOpen(current => { const next = new Set(current); if (next.has(id)) next.delete(id); else next.add(id); return next; });
  const children = useMemo(() => childrenOf(report.steps), [report]);
  // With a filter: the steps that match, and every step above one (shown opened).
  const shown = useMemo(() => {
    if (!query) return null;
    const keep = new Set<string>();
    const byId = new Map(report.steps.map(step => [step.id, step]));
    for (const step of report.steps) if (stepMatches(step.name, query)) {
      let current: TimingStep | undefined = step;
      for (let guard = 0; current && !keep.has(current.id) && guard < 64; guard++) { keep.add(current.id); current = current.parent_id ? byId.get(current.parent_id) : undefined; }
    }
    return keep;
  }, [report, query, language]);
  const isOpen = (id: string) => shown ? shown.has(id) : open.has(id);
  const row = (step: TimingStep, depth: number, seen: Set<string>): ReactNode => {
    if (shown && !shown.has(step.id)) return null;
    const kids = (children.get(step.id) ?? []).filter(kid => !seen.has(kid.id));
    const expanded = isOpen(`step:${step.id}`) || (!!shown && kids.some(kid => shown.has(kid.id)));
    const inner = new Set(seen).add(step.id);
    // Only a step with steps inside opens: its reason and error already show in the row, and its own work would
    // equal its time.
    const line = <>
      <span className="timings-caret" aria-hidden="true">{kids.length ? expanded ? '▾' : '▸' : ''}</span>
      <span className="timings-step-name" title={stepName(step.name)}>{brief(step.name)}{kids.length > 0 && <span className="count">{kids.length}</span>}</span>
      {step.status !== 'succeeded' && <Status status={step.status} />}
      <span className="numeric">{elapsed(step)}</span>
    </>;
    return <li key={step.id} className={`timings-step status-row-${step.status}`}>
      {kids.length ? <button type="button" className="timings-row-line" aria-expanded={expanded} onClick={() => toggle(`step:${step.id}`)} style={{paddingLeft: 8 + depth * 16}}>{line}</button>
        : <div className="timings-row-line" style={{paddingLeft: 8 + depth * 16}}>{line}</div>}
      {step.reason && <small className="step-reason" style={{paddingLeft: 30 + depth * 16}}>{stepReason(step.reason)}</small>}
      {step.error && <details className="step-error" style={{marginLeft: 30 + depth * 16}}><summary>{t('Error details')}</summary><pre>{step.error}</pre></details>}
      {expanded && kids.length > 0 && <div className="timings-opened" style={{paddingLeft: 30 + depth * 16}}><span>{t('Own work {time}', {time: step.status === 'skipped' ? '—' : t(shortDuration(step.exclusive_ns))})}</span></div>}
      {expanded && kids.length > 0 && <ul>{kids.map(kid => row(kid, depth + 1, inner))}</ul>}
    </li>;
  };
  const anything = summary.phases.some(run => run.steps.some(step => !shown || shown.has(step.id)));
  return <section className="timings-card" aria-label={t('Every step, by phase')}>
    <span className="eyebrow">{t('Every step, by phase')}</span>
    <input aria-label={t('Filter timing steps')} placeholder={t('Filter steps…')} value={query} onChange={event => setQuery(event.target.value)} />
    {summary.phases.map(run => {
      if (shown && !run.steps.some(step => shown.has(step.id))) return null;
      const opened = shown ? true : open.has(`phase:${run.phase.id}`);
      return <div key={run.phase.id} className="timings-fold">
        <button type="button" className="timings-fold-head" aria-expanded={opened} onClick={() => toggle(`phase:${run.phase.id}`)}>
          <span className="timings-caret" aria-hidden="true">{opened ? '▾' : '▸'}</span><Dot phase={run.phase} /><b>{phaseName(run.phase)}</b>
          <small>{shown ? tp(run.steps.length, {one: '{shown} of {count} step', other: '{shown} of {count} steps'}, {shown: run.steps.filter(step => shown.has(step.id)).length}) : tp(run.steps.length, {one: '{count} step', other: '{count} steps'})}</small>
          {run.stopped && <Status status={run.steps.find(step => step.status === 'failed') ? 'failed' : 'cancelled'} />}
          <span className="numeric">{(run.share === null ? '—' : soFar(t(shortDuration(run.share)), run.running))}</span>
        </button>
        {opened && <ul className="timings-steps">{run.steps.map(step => row(step, 0, new Set()))}</ul>}
      </div>;
    })}
    {!anything && query && <p className="empty-state">{t('No matching steps.')}</p>}
  </section>;
}
