// i18n-area: build
import { useEffect, useState } from 'react';
import type { Project } from '../models';
import type { HeroPiece, InspectionReport, OwnPart } from './models';
import { tc, tp, useT } from '../i18n';
import { T } from '../i18n/T';
import { nameList } from './words';
import { StudioOptionCards } from '../studio/StudioChoices';

type Mapping = string | string[];
export type Mappings = Record<string, Mapping>;

const special = (value: Mapping | undefined): value is string => typeof value === 'string' && value.startsWith('@');
export const mappedTargets = (value: Mapping | undefined): string[] =>
  value === undefined || special(value) ? [] : Array.isArray(value) ? value : [value];
const asMapping = (list: string[]): Mapping | undefined => list.length === 0 ? undefined : list.length === 1 ? list[0] : list;
export const lodBase = (name: string) => name.replace(/[_. -]?lod[_. -]?\d+$/i, '');

/** Saved choices win; otherwise the analysis suggestion is what the build will use. */
export function effectiveMappings(report: InspectionReport, saved: Mappings): Mappings {
  const result: Mappings = {};
  for (const node of report.model.meshes) {
    const value = saved[node.name] ?? report.project_mappings?.[node.name];
    if (value !== undefined) result[node.name] = value;
  }
  return result;
}

/** Whether a lower-detail level gets what its part shows, whatever its own row names (Rust `suggest_mappings`): with the
 * detail levels reused (`strategy`), once its part has a choice. */
const followsPart = (report: InspectionReport, effective: Mappings, node: { name: string; lower_lod: boolean }, strategy: string) =>
  node.lower_lod && strategy === 'reuse' && effective[lodBase(node.name)] !== undefined && report.model.meshes.some(part => !part.lower_lod && part.name === lodBase(node.name));
/** The rows as the build reads them: `effectiveMappings` with the levels that follow their part. */
export function builtMappings(report: InspectionReport, saved: Mappings, strategy: string): Mappings {
  const effective = effectiveMappings(report, saved), result = { ...effective };
  for (const node of report.model.meshes) if (followsPart(report, effective, node, strategy)) result[node.name] = effective[lodBase(node.name)];
  return result;
}
/** The meshes the game shows with these rows, a lower-detail level's too (it is seen from a distance). */
function shownMeshes(report: InspectionReport, saved: Mappings, strategy: string): Set<string> {
  return new Set(Object.values(builtMappings(report, saved, strategy)).flatMap(mappedTargets));
}
/** Source meshes that no part of the hero shows. They would be missing in game. */
export function unusedSourceMeshes(report: InspectionReport, saved: Mappings, strategy = 'reuse'): string[] {
  const used = shownMeshes(report, saved, strategy);
  return report.dmx.meshes.map(mesh => mesh.name).filter(name => !used.has(name));
}

/** The meshes of attached props that a build would refuse, as no part shows them. With a `fresh` analysis it is what that
 * found; after a change the rows tell (`shownMeshes`), and the accessories that are replaced. */
export function propsLeftOut(report: InspectionReport, project: Project, fresh: boolean): string[] {
  const found = report.attached_props_left_out ?? [], names = report.attached_props ?? found;
  if (fresh || !names.length) return found;
  const shown = shownMeshes(report, project.meshes as Mappings, project.lod_strategy);
  const {enabled, equipment} = project.customization;
  if (enabled && equipment?.enabled) for (const row of equipment.meshes ?? []) if (row.action === 'replace') row.sources?.forEach(name => shown.add(name));
  return names.filter(name => !shown.has(name));
}
/** What is said of attached props that no part shows. */
export const propsLeftOutText = (names: string[]) => tp(names.length, { one: 'No part of the hero shows your attached prop: {names}. Add it in Mesh mapping.', other: 'No part of the hero shows your attached props: {names}. Add them in Mesh mapping.' }, { names: nameList(names) });

/** What is said of meshes with moving parts that no part shows. */
export const movingLeftOutText = (names: string[]) => tp(names.length, { one: 'Moving-part bones kept from your rig are only in meshes left out of the build: {names}. Add it in Mesh mapping.', other: 'Moving-part bones kept from your rig are only in meshes left out of the build: {names}. Add them in Mesh mapping.' }, { names: nameList(names) });

const canonical = (name: string) => name.toLowerCase().replace(/[^a-z0-9]/g, '');
const weaponNode = (name: string) => /gun|weapon/.test(canonical(name));
/** The main body node: the first base node that is not a gun (by its name or `gun_part`),
 * whatever it shows, so a mesh the user put on another part never turns that part into the body. */
function mainNode(report: InspectionReport) {
  return report.model.meshes.find(node => !node.lower_lod && !weaponNode(node.name) && !node.gun_part) ?? null;
}

/** Adds meshes to the main render node and its lower-detail levels; Keep/Disable rows are untouched. */
export function addToMainNode(report: InspectionReport, saved: Mappings, meshes: string[]): { meshes: Mappings; node: string | null } {
  const effective = effectiveMappings(report, saved);
  // When the user set the main node to Keep or Disable, the first other body part that shows
  // meshes; never a gun.
  const first = mainNode(report);
  const main = first && !special(effective[first.name]) ? first
    : report.model.meshes.find(node => !node.lower_lod && !weaponNode(node.name) && !node.gun_part && mappedTargets(effective[node.name]).length > 0) ?? null;
  if (!main) return { meshes: saved, node: null };
  const next = { ...saved };
  for (const node of report.model.meshes) {
    if (node.name !== main.name && !(node.lower_lod && lodBase(node.name) === main.name)) continue;
    if (special(effective[node.name])) continue;
    // A detail level without a choice yet follows the main node, as the suggestion does.
    const current = effective[node.name] ?? effective[main.name];
    const list = [...new Set([...mappedTargets(current), ...meshes])];
    const value = asMapping(list);
    if (value !== undefined) next[node.name] = value;
  }
  return { meshes: next, node: main.name };
}

/**
 * A proposal for render nodes that have no mapping yet, applied only when you choose it.
 * Prepared characters name meshes after the source (Body, Face), not after the hero's render
 * nodes: every source mesh goes on the main body node, the original's other parts are hidden,
 * its gun and its carried objects (`carried`: parts the game shows only while the hero carries
 * something, decided at Analyze) stay, and lower detail levels follow the LOD strategy. Parts of
 * the hero's gun whose names do not say so (`gun_part`: nearly all of their skin weight on weapon
 * bones, decided at Analyze; ammunition, a bow's clips) follow the gun: kept while the hero's own
 * gun is kept, disabled once a gun node shows the user's meshes or the gun is disabled (a fitted gun from
 * Prepare model writes these rows itself: the user's gun meshes on the gun's main node and on the
 * nodes the game shows instead of it, Disable on the parts it shows beside it). When every source mesh is
 * named like a render node, the classic name matching is kept instead. When the main node and
 * its detail levels show meshes and other source meshes are left over, the suggestion adds them
 * there. Analyze saves its own matches as the project's rows (`project_mappings`), so a row the
 * analysis matched cannot be told from one the user set: the suggestion only ever adds unused
 * meshes to rows that show meshes, and never removes or replaces what a row shows. A mesh named in
 * `shells` (the game would draw it as a plain shell: no image and no UV map) is not added there; the
 * first fill of a main node without a choice still gets every mesh.
 */
export function suggestedMappings(report: InspectionReport, saved: Mappings, strategy: string, shells: readonly string[] = []): Mappings {
  const effective = effectiveMappings(report, saved);
  const nodes = report.model.meshes;
  const sources = report.dmx.meshes.map(mesh => mesh.name);
  const namedLikeNode = (source: string) => nodes.some(node => canonical(source) === canonical(node.name) || canonical(source) === canonical(lodBase(node.name)));
  const named = sources.length > 0 && sources.every(namedLikeNode);
  const added = unusedSourceMeshes(report, saved, strategy).filter(name => !shells.includes(name));

  // The hero's own gun is kept unless a gun node shows the user's meshes, or the gun node named
  // as such is disabled. A part disabled on its own decides nothing for the others.
  const gunKept = !nodes.some(node => !node.lower_lod && (weaponNode(node.name) || node.gun_part) && (
    mappedTargets(effective[node.name]).length > 0 || (effective[node.name] === '@disable' && weaponNode(node.name) && node.gun_part)));
  const main = mainNode(report);

  const result: Mappings = {};
  if (named || !main) return result;
  if (mappedTargets(effective[main.name]).length > 0 && added.length > 0) {
    for (const node of nodes) {
      if (node.name !== main.name && !(node.lower_lod && lodBase(node.name) === main.name)) continue;
      const targets = mappedTargets(effective[node.name]);
      if (targets.length === 0 || added.every(name => targets.includes(name))) continue;
      const value = asMapping([...new Set([...targets, ...added])]);
      if (value !== undefined) result[node.name] = value;
    }
  }
  for (const node of nodes.filter(node => !node.lower_lod && effective[node.name] === undefined)) {
    const value = node.name === main.name ? asMapping(unusedSourceMeshes(report, saved, strategy))
      : weaponNode(node.name) || node.carried || (node.gun_part && gunKept) ? '@keep' : '@disable';
    if (value !== undefined) result[node.name] = value;
  }
  for (const node of nodes.filter(node => node.lower_lod && effective[node.name] === undefined)) {
    const base = result[lodBase(node.name)] ?? effective[lodBase(node.name)];
    if (base === undefined) continue;
    result[node.name] = strategy === 'preserve' ? '@keep' : strategy === 'disable' || strategy === 'single' ? '@disable' : base;
  }
  return result;
}

/** The hero's own pieces as switched on Mesh mapping: render node to piece id to kept. */
export type PieceChoices = Record<string, Record<string, boolean>>;
/** Whether a build keeps a piece: the saved switch, else the analysis' default (a weapon built
 * into the body mesh that no fitted gun of yours stands in for, or a piece held in a hand). Rust
 * `Piece::kept_by_default` and `built_in::kept_ids`. */
export const pieceKept = (piece: HeroPiece, saved?: boolean) => saved ?? (Boolean(piece.held) || (Boolean(piece.weapon) && !piece.gun_replaced));
/** The render nodes whose own pieces can be kept: base nodes with pieces that show your meshes. */
export function piecesNodes(report: InspectionReport, saved: Mappings) {
  const effective = effectiveMappings(report, saved);
  return report.model.meshes.filter(node => !node.lower_lod && (node.pieces?.length ?? 0) > 0 && mappedTargets(effective[node.name]).length > 0);
}
/** The hero's own pieces a build keeps beside your meshes, with the render node they are in. */
export interface KeptPiece { node: string; piece: HeroPiece }
export function keptPieces(report: InspectionReport, saved: Mappings, choices: PieceChoices = {}): KeptPiece[] {
  return piecesNodes(report, saved).flatMap(node => (node.pieces ?? []).filter(piece => pieceKept(piece, choices[node.name]?.[piece.id])).map(piece => ({ node: node.name, piece })));
}
/** The choices with one piece switched: a value is saved only where it differs from the default. */
export function withPieceChoice(choices: PieceChoices, node: string, piece: HeroPiece, kept: boolean): PieceChoices {
  const row = { ...(choices[node] ?? {}) };
  if (kept === pieceKept(piece)) delete row[piece.id]; else row[piece.id] = kept;
  const next = { ...choices };
  if (Object.keys(row).length) next[node] = row; else delete next[node];
  return next;
}

/** Whether a build keeps a piece of a gun node kept whole: every piece is kept unless its switch
 * is off (Rust `built_in::gun_off_ids`). */
export const gunPieceKept = (choices: PieceChoices, node: string, id: string) => choices[node]?.[id] !== false;
/** The choices with one gun piece switched: only a piece switched off is saved. */
export function withGunPieceChoice(choices: PieceChoices, node: string, id: string, kept: boolean): PieceChoices {
  const row = { ...(choices[node] ?? {}) };
  if (kept) delete row[id]; else row[id] = false;
  const next = { ...choices };
  if (Object.keys(row).length) next[node] = row; else delete next[node];
  return next;
}

/** The separate parts of your own meshes as switched on Mesh mapping: mesh name to part id to
 * kept. Every part is kept by default, so only `false` is ever saved (Rust `own_parts::cut`). */
export type OwnPartChoices = Record<string, Record<string, boolean>>;
export const ownPartKept = (choices: OwnPartChoices, mesh: string, id: string) => choices[mesh]?.[id] !== false;
/** The key of a part of your mesh in the preview (a part id is unique only in its mesh). */
export const ownPartKey = (mesh: string, id: string) => `${mesh}\n${id}`;
/** The choices with one part switched: only a part switched off is saved. */
export function withOwnPartChoice(choices: OwnPartChoices, mesh: string, id: string, kept: boolean): OwnPartChoices {
  const row = { ...(choices[mesh] ?? {}) };
  if (kept) delete row[id]; else row[id] = false;
  const next = { ...choices };
  if (Object.keys(row).length) next[mesh] = row; else delete next[mesh];
  return next;
}
/** Your meshes with separate parts, each under the first render node (not a lower detail level) that shows it. */
export function ownPartsNodes(report: InspectionReport, saved: Mappings): Record<string, string[]> {
  const effective = effectiveMappings(report, saved);
  const out: Record<string, string[]> = {};
  for (const mesh of Object.keys(report.own_parts ?? {})) {
    if (!report.own_parts?.[mesh]?.length) continue;
    const node = report.model.meshes.find(node => !node.lower_lod && mappedTargets(effective[node.name]).includes(mesh));
    if (node) (out[node.name] ??= []).push(mesh);
  }
  return out;
}

/** Render nodes with no choice yet (no saved row and no match from the analysis): the build cannot
 * use the project until each has one. */
export function nodesNeedingChoice(report: InspectionReport, saved: Mappings): string[] {
  const effective = effectiveMappings(report, saved);
  // A report written before Analyze saved its own matches as rows (no `project_mappings`) names
  // what it resolved only in `mappings`.
  const older = report.project_mappings === undefined ? report.mappings ?? {} : {};
  return report.model.meshes.filter(node => effective[node.name] === undefined && older[node.name] === undefined).map(node => node.name);
}

/** What the game shows with a mapping, read from the same rows the table edits (no analysis):
 * `missing` your meshes no part shows, `choice` render nodes without a choice, `yours` your
 * meshes some part shows (`shownMeshes`), `kept` and `off` the hero's own parts kept or switched off
 * (lower-detail levels are left out of those two; they follow their part), and `shows` the meshes
 * each render node shows; `pieces` the hero's own pieces kept beside your meshes. */
export interface InGame { missing: string[]; choice: string[]; yours: string[]; kept: string[]; off: string[]; shows: Record<string, string[]>; pieces: KeptPiece[] }
export function inGame(report: InspectionReport, saved: Mappings, choices: PieceChoices = {}, strategy = 'reuse'): InGame {
  const effective = effectiveMappings(report, saved), built = builtMappings(report, saved, strategy);
  const shows: Record<string, string[]> = {};
  for (const node of report.model.meshes) shows[node.name] = mappedTargets(built[node.name]);
  const base = report.model.meshes.filter(node => !node.lower_lod);
  const used = shownMeshes(report, saved, strategy);
  return {
    missing: unusedSourceMeshes(report, saved, strategy),
    choice: nodesNeedingChoice(report, saved),
    yours: report.dmx.meshes.map(mesh => mesh.name).filter(name => used.has(name)),
    kept: base.filter(node => effective[node.name] === '@keep').map(node => node.name),
    off: base.filter(node => effective[node.name] === '@disable').map(node => node.name),
    shows,
    pieces: keptPieces(report, saved, choices),
  };
}

/** The suggestion's rows of one part that get the same put together: a part and its lower-detail levels. A row that
 * already shows meshes gets more of them (`added`: only those); a row without a choice gets its `value`. */
interface SuggestedGroup { part: string; nodes: string[]; levels: number; value: Mapping; added: string[] }
function suggestedGroups(report: InspectionReport, saved: Mappings, suggestion: Mappings): SuggestedGroup[] {
  const effective = effectiveMappings(report, saved);
  const lower = new Set(report.model.meshes.filter(node => node.lower_lod).map(node => node.name));
  const groups = new Map<string, SuggestedGroup>();
  for (const [name, value] of Object.entries(suggestion)) {
    const part = lower.has(name) ? lodBase(name) : name, shown = mappedTargets(effective[name]);
    const added = shown.length ? mappedTargets(value).filter(mesh => !shown.includes(mesh)) : [];
    const key = JSON.stringify([part, added.length ? added : value, added.length > 0]);
    const group = groups.get(key) ?? { part, nodes: [], levels: 0, value, added };
    group.nodes.push(name); if (lower.has(name)) group.levels += 1;
    groups.set(key, group);
  }
  return [...groups.values()];
}
/** A group's name: the part, the part and its lower-detail levels, or only its lower-detail levels. */
const groupName = ({ part, nodes, levels }: SuggestedGroup) => levels === 0 ? part
  : levels < nodes.length ? tp(levels, { one: '{part} and its lower-detail level', other: '{part} and its {count} lower-detail levels' }, { part })
  : tp(levels, { one: '{count} lower-detail level of {part}', other: '{count} lower-detail levels of {part}' }, { part });

/** Parts the suggestion's sentence names one by one; the rest are counted. */
const NAMED_PARTS = 2;

/** The suggestion in one short sentence of counts, from the rows it writes: how many of your meshes it adds to rows
 * that already show some, and for the rows without a choice which part will show how many of your meshes, how many
 * rows keep the hero's original or are switched off; then how many of the hero's own pieces stay. The names are in
 * `SuggestionRows`. */
export function SuggestionText({ report, meshes, suggestion, pieces = {} }: { report: InspectionReport; meshes: Mappings; suggestion: Mappings; pieces?: PieceChoices }) {
  const t = useT();
  const groups = suggestedGroups(report, meshes, suggestion);
  if (!groups.length) return null;
  const adds = groups.filter(group => group.added.length > 0), fills = groups.filter(group => !group.added.length);
  const yours = fills.filter(group => !special(group.value));
  const count = (list: SuggestedGroup[]) => list.reduce((sum, group) => sum + group.nodes.length, 0);
  const kept = count(fills.filter(group => group.value === '@keep')), off = count(fills.filter(group => group.value === '@disable'));
  const more = count(yours.slice(NAMED_PARTS)), rows = count(fills), separator = tc('list separator', '; ');
  const added = adds.map(group => t('adds {count} of your meshes that no part shows to {part}', { count: group.added.length, part: groupName(group) })).join(separator);
  const list = [
    ...yours.slice(0, NAMED_PARTS).map(group => t('{part} will show {count} of your meshes', { part: groupName(group), count: mappedTargets(group.value).length })),
    ...more ? [t('{count} more will show your meshes', { count: more })] : [],
    ...kept ? [t('{count} will keep the hero’s original', { count: kept })] : [],
    ...off ? [t('{count} will be switched off', { count: off })] : [],
  ].join(separator);
  // The hero's own pieces the mapping keeps beside your meshes once applied.
  const own = keptPieces(report, { ...meshes, ...suggestion }, pieces).length;
  return <p>{adds.length > 0
    ? <><T text="<strong>Suggested mapping</strong>: {list}." values={{ list: added }}/>{rows > 0 && <> {tp(rows, { one: 'For {count} render node without a choice: {list}.', other: 'For {count} render nodes without a choice: {list}.' }, { list })}</>}</>
    : rows === 1 ? <T text="<strong>Suggested mapping</strong> for {count} render node without a choice: {list}." values={{count: rows, list}}/> : <T text="<strong>Suggested mapping</strong> for {count} render nodes without a choice: {list}." values={{count: rows, list}}/>}
    {own > 0 && <> {tp(own, { one: '{count} of the hero’s own pieces stays beside your meshes.', other: '{count} of the hero’s own pieces stay beside your meshes.' })}</>}</p>;
}

/** The suggestion in full: a row per part (its lower-detail levels with it where they get the same) with the names of
 * the meshes it will show, or of those added to what it shows, and the hero's own pieces that stay. Names and labels stay as they come. */
export function SuggestionRows({ report, meshes, suggestion, pieces = {} }: { report: InspectionReport; meshes: Mappings; suggestion: Mappings; pieces?: PieceChoices }) {
  const t = useT();
  const groups = suggestedGroups(report, meshes, suggestion);
  if (!groups.length) return null;
  const kept = keptPieces(report, { ...meshes, ...suggestion }, pieces);
  return <>
    <dl className="mapping-suggested" aria-label={t('What each part gets')}>
      {groups.map(group => <div key={group.nodes[0]} title={group.nodes.join('\n')}><dt>{groupName(group)}</dt><dd>{group.added.length ? t('adds {meshes}', { meshes: nameList(group.added) }) : group.value === '@keep' ? t('keep original') : group.value === '@disable' ? t('disable') : nameList(mappedTargets(group.value))}</dd></div>)}
    </dl>
    {kept.length > 0 && <p>{t('Kept from the hero beside your meshes: {pieces}.', { pieces: nameList(kept.map(k => k.piece.label)) })}</p>}
  </>;
}

/** The button that adds the unused meshes to the main node (none when there is no main node). Those named in `shells`
 * (drawn as a plain shell) are added only when no other mesh is left. */
export function AddUnused({ report, meshes, busy, update, className, shells = [], strategy }: { report: InspectionReport; meshes: Mappings; strategy?: string; busy: boolean; update: (meshes: Mappings) => void; className?: string; shells?: readonly string[] }) {
  const unused = unusedSourceMeshes(report, meshes, strategy), others = unused.filter(name => !shells.includes(name));
  const some = others.length > 0 && others.length < unused.length, added = addToMainNode(report, meshes, some ? others : unused), main = added.node;
  if (!unused.length || !main) return null;
  return <button className={className} disabled={busy} onClick={() => update(added.meshes)}>{some
    ? tp(others.length, { one: 'Add the other mesh to {node} and its lower-detail levels', other: 'Add the other {count} to {node} and its lower-detail levels' }, { node: main })
    : tp(unused.length, { one: 'Add it to {node} and its lower-detail levels', other: 'Add them to {node} and its lower-detail levels' }, { node: main })}</button>;
}

/** A render node's state as the mapping leaves it (the same rows the table edits): `choice` (no
 * choice yet: `nodesNeedingChoice`), `yours` (it shows meshes of yours), `kept` (Keep original),
 * `off` (Disable), or `none` (a row an older report resolved by itself, showing no mesh). */
export type NodeState = 'choice' | 'yours' | 'kept' | 'off' | 'none';
export function nodeStates(report: InspectionReport, saved: Mappings): Record<string, NodeState> {
  const effective = effectiveMappings(report, saved);
  const choice = new Set(nodesNeedingChoice(report, saved));
  return Object.fromEntries(report.model.meshes.map(node => {
    const value = effective[node.name];
    const state: NodeState = choice.has(node.name) ? 'choice' : value === '@keep' ? 'kept' : value === '@disable' ? 'off' : mappedTargets(value).length > 0 ? 'yours' : 'none';
    return [node.name, state];
  }));
}

/* A part's rows, as the opened part on Mesh mapping shows them. */

/** The meshes a part shows as tick chips: the same ticks and handler as before ("Replacement meshes for <node>"). */
export function MeshTicks({report, meshes, node, busy, set}: {report: InspectionReport; meshes: Mappings; node: string; busy: boolean; set: (node: string, value: Mapping | undefined) => void}) {
  const t = useT();
  const value = effectiveMappings(report, meshes)[node];
  const selected = mappedTargets(value);
  if (special(value)) return <span className="muted mapping-drawer-none">{value === '@keep' ? t('Original geometry retained') : t('Render node disabled')}</span>;
  return <div className="mesh-choices mapping-mesh-chips" role="group" aria-label={t('Replacement meshes for {node}', {node})}>
    {report.dmx.meshes.map(mesh => mesh.name).map(source => <label key={source} className="mapping-mesh-chip">
      <input type="checkbox" checked={selected.includes(source)} disabled={busy}
        onChange={event => set(node, asMapping(event.target.checked ? [...selected, source] : selected.filter(name => name !== source)))}/>
      <span>{source}</span>
    </label>)}
  </div>;
}

/** A part's Action as the three choice cards with their real labels and second lines. */
export function ActionCards({report, meshes, node, busy, set, label}: {report: InspectionReport; meshes: Mappings; node: string; busy: boolean; set: (node: string, value: Mapping | undefined) => void; label?: string}) {
  const t = useT();
  const value = effectiveMappings(report, meshes)[node];
  const selected = mappedTargets(value);
  const sources = report.dmx.meshes.map(mesh => mesh.name);
  const actions = [{value: 'map', title: t('Map replacement meshes')}, {value: '@keep', title: t('Keep original'), help: t('Original geometry retained')}, {value: '@disable', title: t('Disable'), help: t('Render node disabled')}];
  return <StudioOptionCards layout="row" size="small" label={label ?? t('Action for {node}', {node})} name={`mapping-drawer-${node}`} disabled={busy}
    value={special(value) ? value : value === undefined ? '' : 'map'} options={actions}
    onChange={choice => set(node, choice === 'map' ? asMapping(selected.length ? selected : sources.slice(0, 1)) : choice)}/>;
}

/** A piece's label split into its name and the hero's part names in brackets (labels stay as they come). */
function PieceName({label}: {label: string}) {
  const at = label.indexOf(' (');
  return at > 0 ? <span className="mapping-piece-name mono">{label.slice(0, at)}<small className="muted"> {label.slice(at + 1)}</small></span> : <span className="mapping-piece-name mono">{label}</span>;
}

/** The hero's own pieces in a part that shows your meshes, each with its Keep switch (weapons and held pieces kept by default). */
export function PiecesBox({node, pieces, choices, busy, update}: {node: string; pieces: HeroPiece[]; choices: PieceChoices; busy: boolean; update: (pieces: PieceChoices) => void}) {
  const t = useT();
  const kept = pieces.filter(piece => pieceKept(piece, choices[node]?.[piece.id])).length;
  return <div className="mapping-pieces mapping-drawer-own" data-pieces={node}>
    <div className="mapping-pieces-head"><strong>{t('The hero’s own pieces in this part')}</strong> <small className="muted">{t('{kept} of {count} kept beside your meshes', {kept, count: pieces.length})}</small></div>
    <ul className="mapping-piece-list" aria-label={t('The hero’s own pieces in {node}', {node})}>
      {pieces.map(piece => {
        const on = pieceKept(piece, choices[node]?.[piece.id]);
        return <li key={piece.id} className={`mapping-piece${piece.weapon && piece.gun_replaced ? ' wide' : ''}`}>
          <label className="motion-switch">
            <input type="checkbox" role="switch" checked={on} disabled={busy} aria-label={t('Keep {piece}', {piece: piece.label})}
              onChange={event => update(withPieceChoice(choices, node, piece, event.target.checked))}/>
            <span className="motion-switch-track" aria-hidden="true"/>
            <PieceName label={piece.label}/>
          </label>
          {piece.weapon && <span className="mapping-piece-tag">{t('weapon')}</span>}
          {piece.held && <span className="mapping-piece-tag">{t('held')}</span>}
          {piece.weapon && piece.gun_replaced && <small className="muted mapping-piece-note">{t('Off by default: your fitted gun follows the same bones.')}</small>}
          <small className="muted mapping-piece-faces">{tp(piece.faces, {one: '{count} face', other: '{count} faces'})}</small>
        </li>;
      })}
    </ul>
  </div>;
}

/** The connected pieces of a gun part kept whole, each with a Keep switch on by default; folded while every one is kept. */
export function GunPiecesBox({node, pieces, choices, busy, update}: {node: string; pieces: HeroPiece[]; choices: PieceChoices; busy: boolean; update: (pieces: PieceChoices) => void}) {
  const t = useT();
  const kept = pieces.filter(piece => gunPieceKept(choices, node, piece.id)).length;
  const [open, setOpen] = useState(kept < pieces.length);
  useEffect(() => { if (kept < pieces.length) setOpen(true); }, [kept, pieces.length]);
  return <div className="mapping-pieces mapping-gun-pieces mapping-drawer-own" data-gun-pieces={node}>
    <details open={open} onToggle={event => setOpen(event.currentTarget.open)}>
      <summary className="mapping-pieces-head"><strong>{t('The hero’s own pieces in this part')}</strong> <small className="muted">{t('{kept} of {count} kept', {kept, count: pieces.length})}</small></summary>
      <ul className="mapping-piece-list" aria-label={t('The hero’s own pieces in {node}', {node})}>
        {pieces.map(piece => <li key={piece.id} className="mapping-piece">
          <label className="motion-switch">
            <input type="checkbox" role="switch" checked={gunPieceKept(choices, node, piece.id)} disabled={busy} aria-label={t('Keep {piece}', {piece: piece.label})}
              onChange={event => update(withGunPieceChoice(choices, node, piece.id, event.target.checked))}/>
            <span className="motion-switch-track" aria-hidden="true"/>
            <PieceName label={piece.label}/>
          </label>
          {piece.on_body && <span className="mapping-piece-tag">{t('hangs on the body')}</span>}
          <small className="muted mapping-piece-faces">{tp(piece.faces, {one: '{count} face', other: '{count} faces'})}</small>
        </li>)}
      </ul>
    </details>
  </div>;
}

/** A part's name: its materials as the model names them (file names without the eight-digit mark preparation adds). */
const partName = (part: OwnPart) => nameList(part.materials.map(material => material.replace(/\\/g, '/').split('/').pop()!.replace(/\.vmat$/i, '').replace(/_[0-9a-f]{8}$/, '')));

/** One of your meshes' separate parts as a boxed fold ("Body: 20 of 20 kept"), each part with its Keep switch; folded while every one is kept. */
export function OwnPartsFold({mesh, parts, choices, busy, update, point}: {mesh: string; parts: OwnPart[]; choices: OwnPartChoices; busy: boolean; update: (parts: OwnPartChoices) => void; point?: (key: string | null) => void}) {
  const t = useT();
  const kept = parts.filter(part => ownPartKept(choices, mesh, part.id)).length;
  const [open, setOpen] = useState(kept < parts.length);
  useEffect(() => { if (kept < parts.length) setOpen(true); }, [kept, parts.length]);
  return <div className="mapping-pieces mapping-own-parts" data-own-parts={mesh}>
    <details open={open} onToggle={event => setOpen(event.currentTarget.open)}>
      <summary className="mapping-pieces-head"><strong className="sr-only">{t('Your model’s separate parts')} </strong><span>{t('{mesh}: {kept} of {count} kept', {mesh, kept, count: parts.length})}</span></summary>
      <ul className="mapping-piece-list" aria-label={t('Separate parts of {mesh}', {mesh})}>
        {parts.map(part => {
          const name = partName(part);
          const key = ownPartKey(mesh, part.id);
          return <li key={part.id} className="mapping-piece" onMouseEnter={point && (() => point(key))} onMouseLeave={point && (() => point(null))}>
            <label className="motion-switch">
              <input type="checkbox" role="switch" checked={ownPartKept(choices, mesh, part.id)} disabled={busy} aria-label={t('Keep {part}', {part: name})}
                onFocus={point && (() => point(key))} onBlur={point && (() => point(null))}
                onChange={event => update(withOwnPartChoice(choices, mesh, part.id, event.target.checked))}/>
              <span className="motion-switch-track" aria-hidden="true"/>
              <span className="mapping-piece-name">{name}</span>
            </label>
            <small className="muted mapping-piece-faces">{tp(part.faces, {one: '{count} face', other: '{count} faces'})}</small>
          </li>;
        })}
      </ul>
    </details>
  </div>;
}
