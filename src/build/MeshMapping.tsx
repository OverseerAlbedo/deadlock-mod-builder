// i18n-area: build
import { useEffect, useRef, useState } from 'react';
import type { HeroPiece, InspectionReport, OwnPart } from './models';
import { tc, tp, useT } from '../i18n';
import { T } from '../i18n/T';
import { nameList } from './words';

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

/** Source meshes that no render node uses. They would be missing in game. */
export function unusedSourceMeshes(report: InspectionReport, saved: Mappings): string[] {
  const used = new Set(Object.values(effectiveMappings(report, saved)).flatMap(mappedTargets));
  return report.dmx.meshes.map(mesh => mesh.name).filter(name => !used.has(name));
}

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
 * meshes to rows that show meshes, and never removes or replaces what a row shows.
 */
export function suggestedMappings(report: InspectionReport, saved: Mappings, strategy: string): Mappings {
  const effective = effectiveMappings(report, saved);
  const nodes = report.model.meshes;
  const sources = report.dmx.meshes.map(mesh => mesh.name);
  const namedLikeNode = (source: string) => nodes.some(node => canonical(source) === canonical(node.name) || canonical(source) === canonical(lodBase(node.name)));
  const named = sources.length > 0 && sources.every(namedLikeNode);

  // The hero's own gun is kept unless a gun node shows the user's meshes, or the gun node named
  // as such is disabled. A part disabled on its own decides nothing for the others.
  const gunKept = !nodes.some(node => !node.lower_lod && (weaponNode(node.name) || node.gun_part) && (
    mappedTargets(effective[node.name]).length > 0 || (effective[node.name] === '@disable' && weaponNode(node.name) && node.gun_part)));
  const main = mainNode(report);

  const result: Mappings = {};
  if (named || !main) return result;
  const unused = unusedSourceMeshes(report, saved);
  if (mappedTargets(effective[main.name]).length > 0 && unused.length > 0) {
    for (const node of nodes) {
      if (node.name !== main.name && !(node.lower_lod && lodBase(node.name) === main.name)) continue;
      const targets = mappedTargets(effective[node.name]);
      if (targets.length === 0) continue;
      const value = asMapping([...new Set([...targets, ...unused])]);
      if (value !== undefined) result[node.name] = value;
    }
  }
  for (const node of nodes.filter(node => !node.lower_lod && effective[node.name] === undefined)) {
    const value = node.name === main.name ? asMapping(unused)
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
 * `missing` your meshes no render node uses, `choice` render nodes without a choice, `yours` your
 * meshes some render node shows, `kept` and `off` the hero's own parts kept or switched off
 * (lower-detail levels are left out of those two; they follow their part), and `shows` the meshes
 * each render node shows; `pieces` the hero's own pieces kept beside your meshes. */
export interface InGame { missing: string[]; choice: string[]; yours: string[]; kept: string[]; off: string[]; shows: Record<string, string[]>; pieces: KeptPiece[] }
export function inGame(report: InspectionReport, saved: Mappings, choices: PieceChoices = {}): InGame {
  const effective = effectiveMappings(report, saved);
  const shows: Record<string, string[]> = {};
  for (const node of report.model.meshes) shows[node.name] = mappedTargets(effective[node.name]);
  const used = new Set(Object.values(shows).flat());
  const base = report.model.meshes.filter(node => !node.lower_lod);
  return {
    missing: unusedSourceMeshes(report, saved),
    choice: nodesNeedingChoice(report, saved),
    yours: report.dmx.meshes.map(mesh => mesh.name).filter(name => used.has(name)),
    kept: base.filter(node => effective[node.name] === '@keep').map(node => node.name),
    off: base.filter(node => effective[node.name] === '@disable').map(node => node.name),
    shows,
    pieces: keptPieces(report, saved, choices),
  };
}

/** The suggestion's sentence: how many render nodes it sets and its first six rows ("node → what it shows"). */
export function SuggestionText({ report, meshes, strategy = 'choose', pieces = {} }: { report: InspectionReport; meshes: Mappings; strategy?: string; pieces?: PieceChoices }) {
  const t = useT();
  const effective = effectiveMappings(report, meshes);
  const suggestion = suggestedMappings(report, meshes, strategy);
  const suggested = Object.keys(suggestion);
  if (!suggested.length) return null;
  const shown = (name: string) => { const value = suggestion[name]; return value === undefined ? '' : special(value) ? (value === '@keep' ? t('keep original') : t('disable')) : mappedTargets(value).join(' + '); };
  // Node and mesh names stay as they come.
  const list = suggested.slice(0, 6).map(name => `${name} → ${shown(name)}`).join(tc('list separator', '; ')) + (suggested.length > 6 ? ' …' : '');
  const withoutChoice = suggested.every(name => effective[name] === undefined);
  // The hero's own pieces the mapping keeps beside your meshes once applied (piece labels stay as they come).
  const kept = keptPieces(report, { ...meshes, ...suggestion }, pieces);
  return <>
    <p>{suggested.length === 1
      ? withoutChoice ? <T text="<strong>Suggested mapping</strong> for {count} render node without a choice: {list}." values={{count: suggested.length, list}}/> : <T text="<strong>Suggested mapping</strong> for {count} render node: {list}." values={{count: suggested.length, list}}/>
      : withoutChoice ? <T text="<strong>Suggested mapping</strong> for {count} render nodes without a choice: {list}." values={{count: suggested.length, list}}/> : <T text="<strong>Suggested mapping</strong> for {count} render nodes: {list}." values={{count: suggested.length, list}}/>}</p>
    {kept.length > 0 && <p>{t('Kept from the hero beside your meshes: {pieces}.', { pieces: nameList(kept.map(k => k.piece.label)) })}</p>}
  </>;
}

/** The suggestion with its Apply button, as one callout (shown only while it has something to apply). */
export function MappingSuggestion({ report, meshes, busy, update, strategy = 'choose' }: { report: InspectionReport; meshes: Mappings; busy: boolean; update: (meshes: Mappings) => void; strategy?: string }) {
  const t = useT();
  const suggestion = suggestedMappings(report, meshes, strategy);
  if (!Object.keys(suggestion).length) return null;
  return <div className="callout mesh-suggestion" role="status">
    <SuggestionText report={report} meshes={meshes} strategy={strategy}/>
    <button disabled={busy} onClick={() => update({ ...meshes, ...suggestion })}>{t('Apply suggested mapping')}</button>
  </div>;
}

/** Your meshes no render node uses, with the button that adds them to the main node and its detail levels. */
export function UnusedMeshes({ report, meshes, busy, update }: { report: InspectionReport; meshes: Mappings; busy: boolean; update: (meshes: Mappings) => void }) {
  const unused = unusedSourceMeshes(report, meshes);
  if (!unused.length) return null;
  return <div className="callout warning mesh-unused" role="status">
    <p><T text="<strong>Not used by any render node, so missing in game:</strong> {names}" values={{names: nameList(unused)}}/></p>
    <AddUnused report={report} meshes={meshes} busy={busy} update={update}/>
  </div>;
}
/** The button that adds the unused meshes to the main node (none when there is no main node). */
export function AddUnused({ report, meshes, busy, update, className }: { report: InspectionReport; meshes: Mappings; busy: boolean; update: (meshes: Mappings) => void; className?: string }) {
  const unused = unusedSourceMeshes(report, meshes);
  const main = addToMainNode(report, meshes, unused).node;
  if (!unused.length || !main) return null;
  return <button className={className} disabled={busy} onClick={() => update(addToMainNode(report, meshes, unused).meshes)}>{tp(unused.length, { one: 'Add it to {node} and its lower-detail levels', other: 'Add them to {node} and its lower-detail levels' }, { node: main })}</button>;
}

/** The table: one row per render node of the hero, its Action and the meshes it shows.
 * `point`: the row the pointer is on (or null), for a preview to light; `marked`: a row to mark
 * (for example the part clicked in a preview), scrolled into view when it changes. */
export function MappingTable({ report, meshes, busy, update, point, marked, pieces, updatePieces, ownParts, updateOwnParts, pointPart }: {
  report: InspectionReport; meshes: Mappings; busy: boolean; update: (meshes: Mappings) => void; point?: (node: string | null) => void; marked?: string | null;
  /** The hero's own pieces as switched, and the edit of one switch (without it the pieces are not listed). */
  pieces?: PieceChoices; updatePieces?: (pieces: PieceChoices) => void;
  /** The separate parts of your meshes as switched, the edit of one switch (without it they are not
   * listed), and the part the pointer is on (`ownPartKey`, or null). */
  ownParts?: OwnPartChoices; updateOwnParts?: (parts: OwnPartChoices) => void; pointPart?: (key: string | null) => void;
}) {
  const t = useT();
  const effective = effectiveMappings(report, meshes);
  const withPieces = new Set(updatePieces ? piecesNodes(report, meshes).map(node => node.name) : []);
  const sources = report.dmx.meshes.map(mesh => mesh.name);
  const withParts = updateOwnParts ? ownPartsNodes(report, meshes) : {};
  const body = useRef<HTMLTableSectionElement>(null);
  useEffect(() => {
    if (!marked) return;
    [...body.current?.querySelectorAll<HTMLElement>('tr[data-node]') ?? []].find(row => row.dataset.node === marked)?.scrollIntoView?.({ block: 'nearest' });
  }, [marked]);
  const set = (name: string, value: Mapping | undefined) => {
    const next = { ...meshes };
    if (value === undefined) delete next[name]; else next[name] = value;
    update(next);
  };
  return <div className="table-scroll"><table className="mapping-table"><thead><tr><th>{t('Original render node')}</th><th>{tc('column', 'Action')}</th><th>{t('Replacement meshes')}</th></tr></thead><tbody ref={body}>
    {report.model.meshes.map(node => {
      const value = effective[node.name];
      const fromAnalysis = meshes[node.name] === undefined && value !== undefined;
      const selected = mappedTargets(value);
      const own = withPieces.has(node.name) && updatePieces ? <PiecesRow key={`${node.name} pieces`} node={node.name} pieces={node.pieces ?? []} choices={pieces ?? {}} busy={busy} update={updatePieces}/> : null;
      const gun = updatePieces && !node.lower_lod && value === '@keep' && (node.gun_pieces?.length ?? 0) > 0 ? <GunPiecesRow key={`${node.name} gun`} node={node.name} pieces={node.gun_pieces ?? []} choices={pieces ?? {}} busy={busy} update={updatePieces}/> : null;
      const parts = updateOwnParts ? (withParts[node.name] ?? []).map(mesh => <OwnPartsRow key={`${node.name} own ${mesh}`} mesh={mesh} parts={report.own_parts?.[mesh] ?? []} choices={ownParts ?? {}} busy={busy} update={updateOwnParts} point={pointPart}/>) : [];
      return [<tr key={node.name} data-node={node.name} className={marked === node.name ? 'marked' : undefined}
        onMouseEnter={point && (() => point(node.name))} onMouseLeave={point && (() => point(null))}>
        <td>{node.name}{node.lower_lod && <small className="muted"> · {t('Lower detail')}</small>}{fromAnalysis && <small className="muted"> · {t('Suggested')}</small>}</td>
        <td><select aria-label={t('Action for {node}', { node: node.name })} value={special(value) ? value : 'map'} disabled={busy}
          onChange={event => set(node.name, event.target.value === 'map' ? asMapping(selected.length ? selected : sources.slice(0, 1)) : event.target.value)}>
          <option value="map">{t('Map replacement meshes')}</option><option value="@keep">{t('Keep original')}</option><option value="@disable">{t('Disable')}</option>
        </select></td>
        <td>{special(value) ? <span className="muted">{value === '@keep' ? t('Original geometry retained') : t('Render node disabled')}</span>
          : <div className="mesh-choices" role="group" aria-label={t('Replacement meshes for {node}', { node: node.name })}>
            {sources.map(source => <label key={source} className="checkbox">
              <input type="checkbox" checked={selected.includes(source)} disabled={busy}
                onChange={event => set(node.name, asMapping(event.target.checked ? [...selected, source] : selected.filter(name => name !== source)))} />
              <span>{source}</span>
            </label>)}
          </div>}</td>
      </tr>, ...parts, own, gun];
    })}
  </tbody></table></div>;
}

/** Under a render node that shows your meshes: the hero's own pieces in it, each with a Keep switch
 * (weapons built into the body mesh and pieces held in a hand are kept by default). Labels are the game's bone and material
 * names and stay as they come. */
function PiecesRow({ node, pieces, choices, busy, update }: { node: string; pieces: HeroPiece[]; choices: PieceChoices; busy: boolean; update: (pieces: PieceChoices) => void }) {
  const t = useT();
  const kept = pieces.filter(piece => pieceKept(piece, choices[node]?.[piece.id])).length;
  return <tr className="mapping-pieces" data-pieces={node}><td colSpan={3}>
    <div className="mapping-pieces-head"><strong>{t('The hero’s own pieces in this part')}</strong> <small className="muted">{t('{kept} of {count} kept beside your meshes', { kept, count: pieces.length })}</small></div>
    <ul className="mapping-piece-list" aria-label={t('The hero’s own pieces in {node}', { node })}>
      {pieces.map(piece => {
        const on = pieceKept(piece, choices[node]?.[piece.id]);
        return <li key={piece.id} className="mapping-piece">
          <label className="motion-switch">
            <input type="checkbox" role="switch" checked={on} disabled={busy} aria-label={t('Keep {piece}', { piece: piece.label })}
              onChange={event => update(withPieceChoice(choices, node, piece, event.target.checked))}/>
            <span className="motion-switch-track" aria-hidden="true"/>
            <span className="mapping-piece-name">{piece.label}</span>
          </label>
          {piece.weapon && <span className="mapping-piece-tag">{t('weapon')}</span>}
          {piece.held && <span className="mapping-piece-tag">{t('held')}</span>}
          <small className="muted">{tp(piece.faces, { one: '{count} face', other: '{count} faces' })}</small>
          {piece.weapon && piece.gun_replaced && <small className="muted">{t('Off by default: your fitted gun follows the same bones.')}</small>}
        </li>;
      })}
    </ul>
  </td></tr>;
}

/** Under a gun node kept whole ("Keep original"): the connected pieces of the hero's gun, each with a
 * Keep switch, on by default, so one piece (a hose running to the back) can be left out alone. Folded
 * with its count while every piece is kept. Labels are the game's bone and material names. */
function GunPiecesRow({ node, pieces, choices, busy, update }: { node: string; pieces: HeroPiece[]; choices: PieceChoices; busy: boolean; update: (pieces: PieceChoices) => void }) {
  const t = useT();
  const kept = pieces.filter(piece => gunPieceKept(choices, node, piece.id)).length;
  const [open, setOpen] = useState(kept < pieces.length);
  useEffect(() => { if (kept < pieces.length) setOpen(true); }, [kept, pieces.length]);
  return <tr className="mapping-pieces mapping-gun-pieces" data-gun-pieces={node}><td colSpan={3}>
    <details open={open} onToggle={event => setOpen(event.currentTarget.open)}>
      <summary className="mapping-pieces-head"><strong>{t('The hero’s own pieces in this part')}</strong> <small className="muted">{t('{kept} of {count} kept', { kept, count: pieces.length })}</small></summary>
      <ul className="mapping-piece-list" aria-label={t('The hero’s own pieces in {node}', { node })}>
        {pieces.map(piece => <li key={piece.id} className="mapping-piece">
          <label className="motion-switch">
            <input type="checkbox" role="switch" checked={gunPieceKept(choices, node, piece.id)} disabled={busy} aria-label={t('Keep {piece}', { piece: piece.label })}
              onChange={event => update(withGunPieceChoice(choices, node, piece.id, event.target.checked))}/>
            <span className="motion-switch-track" aria-hidden="true"/>
            <span className="mapping-piece-name">{piece.label}</span>
          </label>
          {piece.on_body && <span className="mapping-piece-tag">{t('hangs on the body')}</span>}
          <small className="muted">{tp(piece.faces, { one: '{count} face', other: '{count} faces' })}</small>
        </li>)}
      </ul>
    </details>
  </td></tr>;
}

/** A part's name: its materials as the model names them (file names without the eight-digit mark
 * preparation adds), the most used first. */
const partName = (part: OwnPart) => nameList(part.materials.map(material => material.replace(/\\/g, '/').split('/').pop()!.replace(/\.vmat$/i, '').replace(/_[0-9a-f]{8}$/, '')));

/** Under the render node that shows one of your meshes: the mesh's separate parts (pieces not
 * connected to its main body), each with a Keep switch, on by default. Folded with its count while
 * every part is kept. Pointing at a part lights it in the preview. Names are the model's material
 * names and stay as they come. */
function OwnPartsRow({ mesh, parts, choices, busy, update, point }: { mesh: string; parts: OwnPart[]; choices: OwnPartChoices; busy: boolean; update: (parts: OwnPartChoices) => void; point?: (key: string | null) => void }) {
  const t = useT();
  const kept = parts.filter(part => ownPartKept(choices, mesh, part.id)).length;
  const [open, setOpen] = useState(kept < parts.length);
  useEffect(() => { if (kept < parts.length) setOpen(true); }, [kept, parts.length]);
  return <tr className="mapping-pieces mapping-own-parts" data-own-parts={mesh}><td colSpan={3}>
    <details open={open} onToggle={event => setOpen(event.currentTarget.open)}>
      <summary className="mapping-pieces-head"><strong>{t('Your model’s separate parts')}</strong> <small className="muted">{t('{mesh}: {kept} of {count} kept', { mesh, kept, count: parts.length })}</small></summary>
      <ul className="mapping-piece-list" aria-label={t('Separate parts of {mesh}', { mesh })}>
        {parts.map(part => {
          const name = partName(part);
          const on = ownPartKept(choices, mesh, part.id);
          const key = ownPartKey(mesh, part.id);
          return <li key={part.id} className="mapping-piece" onMouseEnter={point && (() => point(key))} onMouseLeave={point && (() => point(null))}>
            <label className="motion-switch">
              <input type="checkbox" role="switch" checked={on} disabled={busy} aria-label={t('Keep {part}', { part: name })}
                onFocus={point && (() => point(key))} onBlur={point && (() => point(null))}
                onChange={event => update(withOwnPartChoice(choices, mesh, part.id, event.target.checked))}/>
              <span className="motion-switch-track" aria-hidden="true"/>
              <span className="mapping-piece-name">{name}</span>
            </label>
            <small className="muted">{tp(part.faces, { one: '{count} face', other: '{count} faces' })}</small>
          </li>;
        })}
      </ul>
    </details>
  </td></tr>;
}

/** The whole editor in one place: the explanation, the suggestion, the unused meshes and the table. */
export function MeshMapping({ report, meshes, busy, update, strategy = 'choose' }: {
  report: InspectionReport; meshes: Mappings; busy: boolean; update: (meshes: Mappings) => void; strategy?: string;
}) {
  const t = useT();
  return <>
    <p className="hint">{t('Map source meshes to each original render node. A render node can use several source meshes; tick every mesh it should show. Saved mappings are rechecked during preparation.')}</p>
    <MappingSuggestion report={report} meshes={meshes} busy={busy} update={update} strategy={strategy}/>
    {/* Shown even while a suggestion is pending, so an unused mesh always has its button (issue #6). */}
    <UnusedMeshes report={report} meshes={meshes} busy={busy} update={update}/>
    <MappingTable report={report} meshes={meshes} busy={busy} update={update}/>
  </>;
}
