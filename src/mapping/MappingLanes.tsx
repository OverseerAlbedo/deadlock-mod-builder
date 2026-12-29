// i18n-area: mapping
import { useRef, type KeyboardEvent, type ReactNode } from 'react';
import type { InspectionReport } from '../build/models';
import { ActionCards, builtMappings, effectiveMappings, gunPieceKept, GunPiecesBox, lodBase, mappedTargets, MeshTicks, OwnPartsFold, ownPartsNodes, pieceKept, PiecesBox, piecesNodes, type Mappings, type NodeState, type OwnPartChoices, type PieceChoices } from '../build/MeshMapping';
import { m, tc, useT } from '../i18n';
import { nameList } from '../build/words';
import { revealRow } from '../askedRow';
import type { PartLook } from './MappingScene';

/** One render node of the hero as the board shows it: a base part with the lower-detail levels that follow it. */
type HeroNode = InspectionReport['model']['meshes'][number];
export interface LaneCard { node: HeroNode; lods: HeroNode[] }
export type Lane = 'choice' | 'yours' | 'kept' | 'off';
type Mapping = string | string[];

/** The four lanes, in the order the board draws them (labels English; drawn with `t`). */
export const LANES: {key: Lane; label: string; look: PartLook}[] = [
  {key: 'choice', label: m('Needs a choice'), look: 'choice'},
  {key: 'yours', label: m('Your meshes'), look: 'yours'},
  {key: 'kept', label: m('Kept from {hero}'), look: 'kept'},
  {key: 'off', label: m('Switched off'), look: 'off'},
];

const special = (value: Mapping | undefined): value is string => typeof value === 'string' && value.startsWith('@');

/** The cards of the board: every base part, each with the lower-detail levels of the same name that have a choice. A
 * lower-detail level that still needs a choice, or has no base part, is a card of its own, so nothing that needs a
 * choice is folded away. */
export function laneCards(report: InspectionReport, states: Record<string, NodeState>): LaneCard[] {
  const base = report.model.meshes.filter(node => !node.lower_lod);
  const cards = new Map<string, LaneCard>(base.map(node => [node.name, {node, lods: []}]));
  const alone: LaneCard[] = [];
  for (const node of report.model.meshes.filter(node => node.lower_lod)) {
    const owner = cards.get(lodBase(node.name));
    if (owner && states[node.name] !== 'choice') owner.lods.push(node); else alone.push({node, lods: []});
  }
  return [...cards.values(), ...alone];
}
/** The lane a card lies in: its part's state (a part an older report resolved without a mesh lies with your meshes). */
export const laneOf = (states: Record<string, NodeState>, name: string): Lane => { const state = states[name]; return state === 'choice' || state === 'kept' || state === 'off' ? state : 'yours'; };
/** The part opened when the page opens: the first showing your meshes, else the first that needs a choice, else the first. */
export function firstOpened(cards: LaneCard[], states: Record<string, NodeState>): string | null {
  return (cards.find(card => laneOf(states, card.node.name) === 'yours') ?? cards.find(card => laneOf(states, card.node.name) === 'choice') ?? cards[0])?.node.name ?? null;
}

/** A part's Action as three small boxed buttons, one radio group: the same three values and handler as the choice cards. */
function ShortActions({node, value, busy, choose}: {node: string; value: Mapping | undefined; busy: boolean; choose: (value: string) => void}) {
  const t = useT();
  const current = special(value) ? value : value === undefined ? '' : 'map';
  const options = [{value: 'map', short: t('Yours'), title: t('Map replacement meshes'), tone: 'yours'}, {value: '@keep', short: t('Keep'), title: t('Keep original'), tone: 'kept'}, {value: '@disable', short: t('Off'), title: t('Disable'), tone: 'off'}];
  const buttons = useRef<(HTMLButtonElement | null)[]>([]);
  const focusable = Math.max(0, options.findIndex(option => option.value === current));
  const key = (event: KeyboardEvent, at: number) => {
    const to = event.key === 'ArrowRight' || event.key === 'ArrowDown' ? (at + 1) % 3 : event.key === 'ArrowLeft' || event.key === 'ArrowUp' ? (at + 2) % 3 : event.key === 'Home' ? 0 : event.key === 'End' ? 2 : -1;
    if (to < 0) return;
    event.preventDefault(); event.stopPropagation();
    buttons.current[to]?.focus();
    choose(options[to].value);
  };
  return <div className="mapping-lane-acts" role="radiogroup" aria-label={t('Action for {node}', {node})}>
    {options.map((option, at) => <button key={option.value} ref={element => { buttons.current[at] = element; }} type="button" role="radio" aria-checked={option.value === current} aria-label={option.title} title={option.title}
      tabIndex={at === focusable ? 0 : -1} disabled={busy} className={`mapping-lane-act ${option.tone}${option.value === current ? ' on' : ''}`}
      onClick={event => { event.stopPropagation(); choose(option.value); }} onKeyDown={event => key(event, at)}>{option.short}</button>)}
  </div>;
}

/** Splits a part name so that its end (half of it, 12 characters at most) stays in sight when the name has to give way:
 * parts of one hero often differ only there ("…_lod1", "…_lod2"). A name of 8 characters or fewer stays one piece. */
export function nameEnds(name: string): [string, string] { const end = Math.min(12, Math.floor(name.length / 2)); return name.length > 8 ? [name.slice(0, -end), name.slice(-end)] : [name, '']; }

/** The board's part: name, its boxes (pieces kept, lower detail), the open mark, the three Actions, and in "Your meshes" the meshes it shows. */
export function LaneCardView({card, lane, report, meshes, pieces, busy, opened, marked, choose, open, point}: {
  card: LaneCard; lane: Lane; report: InspectionReport; meshes: Mappings; pieces: PieceChoices; busy: boolean; opened: boolean; marked: boolean;
  choose: (node: string, value: string) => void; open: () => void; point?: (node: string | null) => void;
}) {
  const t = useT();
  const {node} = card;
  const effective = effectiveMappings(report, meshes);
  const value = effective[node.name];
  const shows = mappedTargets(value);
  const own = piecesNodes(report, meshes).some(entry => entry.name === node.name) ? node.pieces ?? [] : [];
  const gun = !node.lower_lod && value === '@keep' ? node.gun_pieces ?? [] : [];
  const kept = own.length ? own.filter(piece => pieceKept(piece, pieces[node.name]?.[piece.id])).length : gun.filter(piece => gunPieceKept(pieces, node.name, piece.id)).length;
  const count = own.length || gun.length;
  const [start, end] = nameEnds(node.name);
  return <div data-node={node.name} className={`mapping-lane-card ${lane}${opened ? ' open' : ''}${marked ? ' marked' : ''}`}
    onMouseEnter={point && (() => point(node.name))} onMouseLeave={point && (() => point(null))} onClick={open}>
    <div className="mapping-lane-card-head">
      <span className={`mapping-swatch ${lane}`} aria-hidden="true"/>
      <strong className="mapping-lane-card-name" title={node.name}>{end ? <><span className="start">{start}</span><span className="end">{end}</span></> : <span className="start">{start}</span>}</strong>
      {count > 0 && <span className="mapping-lane-box" title={t('{kept} of {count} kept', {kept, count})}>{t('{kept} of {count} kept', {kept, count})}</span>}
      {card.lods.length > 0 && <span className="mapping-lane-box" title={t('Lower detail')}>{t('Lower detail')}</span>}
      <button type="button" className="mapping-lane-open" aria-expanded={opened} aria-label={`${t('Open')} ${node.name}`} title={t('Open')} onClick={event => { event.stopPropagation(); open(); }}>{opened ? <span aria-hidden="true">▾ {t('Open')}</span> : <span aria-hidden="true">▸</span>}</button>
    </div>
    <div className="mapping-lane-card-row" title={lane === 'yours' && shows.length > 0 ? shows.join(' + ') : undefined}>
      <ShortActions node={node.name} value={value} busy={busy} choose={next => choose(node.name, next)}/>
      {node.lower_lod && <span className="mapping-lane-box" title={t('Lower detail')}>{t('Lower detail')}</span>}
      {lane === 'yours' && shows.length > 0 && <span className="mapping-lane-meshes">{shows.map(mesh => <span key={mesh} className="mapping-lane-mesh">{mesh}</span>)}</span>}
    </div>
  </div>;
}


/** The lower-detail levels that follow a part, folded at the end of its row: each level's Action and meshes as on its own card before.
 * With the detail levels reused they are what the part shows, and there is nothing to choose: Analyze and the build overwrite it. */
function LowerDetailFold({report, meshes, part, strategy, lods, busy, set}: {report: InspectionReport; meshes: Mappings; part: string; strategy: string; lods: HeroNode[]; busy: boolean; set: (node: string, value: Mapping | undefined) => void}) {
  const t = useT();
  const follow = strategy === 'reuse' && effectiveMappings(report, meshes)[part] !== undefined, rows = follow ? builtMappings(report, meshes, strategy) : meshes;
  // Opened at the foot of a part that scrolls, it is brought into sight once the boxes have their new heights.
  const show = (open: boolean) => { if (open) requestAnimationFrame(() => requestAnimationFrame(() => revealRow('.mapping-lod-fold[open]', true))); };
  return <details className="mapping-lod-fold" onToggle={event => show(event.currentTarget.open)}>
    <summary><strong>{t('Lower detail')}</strong> <small className="muted">{nameList(lods.map(node => node.name))}</small></summary>
    <div className="mapping-lod-list">
      {follow && <p className="hint">{t('These levels show what {part} shows. To choose for each level, set LOD strategy to Use custom mesh mappings.', {part})}</p>}
      {lods.map(node => <div key={node.name} className="mapping-lod" data-lod={node.name}>
        <strong className="mapping-lod-name">{node.name}{!follow && meshes[node.name] === undefined && <small className="muted"> · {t('Suggested')}</small>}</strong>
        <ActionCards report={report} meshes={rows} node={node.name} busy={busy || follow} set={set} label={t('Action for {node}', {node: node.name})}/>
        <MeshTicks report={report} meshes={rows} node={node.name} busy={busy || follow} set={set}/>
      </div>)}
    </div>
  </details>;
}

/** The opened part under the board: its Action as the three choice cards, the meshes it shows as tick chips, your
 * model's separate parts and its lower-detail levels as folds, and the hero's own pieces in it. Every control is the
 * one the part's card had, with the same handler. */
export function OpenedPart({card, report, meshes, strategy, update, busy, pieces, updatePieces, ownParts, updateOwnParts, pointPart, point, badge, lane, inView}: {
  card: LaneCard; report: InspectionReport; meshes: Mappings; /** The project's LOD strategy. */strategy: string; update: (meshes: Mappings) => void; busy: boolean;
  pieces: PieceChoices; updatePieces: (pieces: PieceChoices) => void; ownParts: OwnPartChoices; updateOwnParts: (parts: OwnPartChoices) => void;
  pointPart?: (key: string | null) => void; point?: (node: string | null) => void; badge: ReactNode; lane: Lane;
  /** Your model is drawn in the 3D view, where a separate part lights while the pointer is on its row. */inView: boolean;
}) {
  const t = useT();
  const {node} = card;
  const set = (name: string, value: Mapping | undefined) => {
    const next = {...meshes};
    if (value === undefined) delete next[name]; else next[name] = value;
    update(next);
  };
  const value = effectiveMappings(report, meshes)[node.name];
  const ownMeshes = ownPartsNodes(report, meshes)[node.name] ?? [];
  const withPieces = piecesNodes(report, meshes).some(entry => entry.name === node.name);
  const gun = !node.lower_lod && value === '@keep' && (node.gun_pieces?.length ?? 0) > 0;
  const fromAnalysis = meshes[node.name] === undefined && value !== undefined;
  const title = `mapping-drawer-title-${node.name}`;
  return <section className={`mapping-drawer ${lane}`} aria-labelledby={title} data-opened={node.name}
    onMouseEnter={point && (() => point(node.name))} onMouseLeave={point && (() => point(null))}>
    <div className="mapping-drawer-head">
      <span className={`mapping-swatch ${lane}`} aria-hidden="true"/>
      <h3 id={title}>{node.name}</h3>
      {node.lower_lod && <small className="muted">{t('Lower detail')}</small>}
      {fromAnalysis && <small className="muted">{t('Suggested')}</small>}
      {badge}
      {inView && ownMeshes.length > 0 && <small className="mapping-drawer-hint">{t('Point at a part to light it in the 3D view')}</small>}
    </div>
    <div className="mapping-drawer-row">
      <span className="mapping-drawer-label" id={`${title}-action`}>{tc('column', 'Action')}</span>
      <ActionCards report={report} meshes={meshes} node={node.name} busy={busy} set={set} label={tc('column', 'Action')}/>
    </div>
    <div className="mapping-drawer-row">
      <span className="mapping-drawer-label">{t('Your meshes it shows')}</span>
      <MeshTicks report={report} meshes={meshes} node={node.name} busy={busy} set={set}/>
    </div>
    {(ownMeshes.length > 0 || card.lods.length > 0) && <div className="mapping-drawer-row">
      <span className="mapping-drawer-label">{ownMeshes.length > 0 ? t('Your model’s separate parts') : ''}</span>
      <div className="mapping-drawer-folds" onMouseEnter={point && (() => point(null))} onMouseLeave={point && (() => point(node.name))}>
        {ownMeshes.map(mesh => <OwnPartsFold key={mesh} mesh={mesh} parts={report.own_parts?.[mesh] ?? []} choices={ownParts} busy={busy} update={updateOwnParts} point={pointPart}/>)}
        {card.lods.length > 0 && <LowerDetailFold report={report} meshes={meshes} part={node.name} strategy={strategy} lods={card.lods} busy={busy} set={set}/>}
      </div>
    </div>}
    {withPieces && <PiecesBox node={node.name} pieces={node.pieces ?? []} choices={pieces} busy={busy} update={updatePieces}/>}
    {gun && <GunPiecesBox node={node.name} pieces={node.gun_pieces ?? []} choices={pieces} busy={busy} update={updatePieces}/>}
  </section>;
}
