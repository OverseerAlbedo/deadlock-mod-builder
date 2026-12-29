// i18n-area: mapping
import { lazy, Suspense, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import type { Project } from '../models';
import type { InspectionReport, ProjectInspection } from '../build/models';
import { revealRow } from '../askedRow';
import { AddUnused, builtMappings, effectiveMappings, inGame, keptPieces, mappedTargets, nodeStates, ownPartKey, movingLeftOutText, propsLeftOut, propsLeftOutText, suggestedMappings, SuggestionRows, SuggestionText, lodBase, type InGame, type Mappings, type OwnPartChoices, type PieceChoices } from '../build/MeshMapping';
import { modelEnabled } from '../build/readiness';
import { Check, SelectField } from '../components/CustomizationPages';
import { Disclosure } from '../components/Primitives';
import { shownReason } from '../components/Notifications';
import { OpenSettings } from '../components/OpenSettings';
import { StudioActionBar, StudioPageHead, StudioView, type StudioTone } from '../studio/Studio';
import { StudioViewer } from '../studio/StudioViewer';
import { StudioValue } from '../studio/StudioGrammar';
import { Explain, Explanations, useExplanations } from '../studio/Explanations';
import type { PreviewScene } from '../preview/packet';
import { useAutoLoad } from '../preview/autoLoad';
import { forgetScene, heroSceneKey, loadHeroScene, useScene } from '../extras/colorScenes';
import { shownHero } from '../i18n/gameNames';
import { STEP_NAMES } from '../preparation/pageNames';
import { m, tp, useT } from '../i18n';
import { nameList } from '../build/words';
import type { MappingDraw, MappingPick, PartLook } from './MappingScene';
import { pieceKey, scenePieces } from './pieces';
import { shellsOf } from './gameMeshes';
import { doorChoice, withDoorChoice } from '../build/reloadDoor';
import { firstOpened, LaneCardView, laneCards, laneOf, LANES, OpenedPart, type Lane } from './MappingLanes';
import { fitNow, followLanes, keepSideFitted } from './sideRoom';
import './mapping.css';
import './mappingCards.css';
import './mappingLanes.css';
const MappingScene = lazy(() => import('./MappingScene'));

/** The colour key under the view, in the order of the lanes (labels English; drawn with `t`). */
const GROUPS: {key: keyof Omit<InGame, 'shows' | 'pieces'>; label: string}[] = [
  {key: 'missing', label: m('Not shown in game')},
  {key: 'choice', label: m('Needs a choice')},
  {key: 'yours', label: m('Your meshes')},
  {key: 'kept', label: m('Kept from {hero}')},
  {key: 'off', label: m('Switched off')},
];
const LOOKS: Record<keyof Omit<InGame, 'shows' | 'pieces'>, PartLook> = {missing: 'missing', choice: 'choice', yours: 'yours', kept: 'kept', off: 'off'};
/** The board's filter: every lane, or one lane (it only changes what is in sight). */
type Filter = 'all' | Lane;
const STATE_TONES: Record<Lane, StudioTone> = {choice: 'attention', yours: 'changed', kept: 'quiet', off: 'quiet'};

/** Scrolls the lanes' box, when it scrolls, just as far as a card needs to be whole in sight. */
function bringIntoBox(box: HTMLElement, card: HTMLElement) {
  if (!box.classList.contains('mapping-scrolls')) return;
  const outer = box.getBoundingClientRect(), inner = card.getBoundingClientRect();
  if (inner.top < outer.top) box.scrollTop -= outer.top - inner.top + 4;
  else if (inner.bottom > outer.bottom) box.scrollTop += inner.bottom - outer.bottom + 4;
}

/** Step 4: which of your meshes each render node of the hero shows. The live preview on the left, a square,
 * follows the mapping at once (no Analyze); on the right the suggestion, the parts in four lanes by what the game
 * shows of them, the opened part under them, the detail levels; the status and "Analyze and continue" in the bar at
 * the foot. Opening the page, pointing at a card or a part, and loading the preview write nothing and never start an
 * Analyze. */
export function MappingPage({project, update, report, fresh, busy, analyzing = false, analyze, next, preview, previewCurrent, load, autoLoad, autoPreviews = false, openPreparation, expert = true}: {
  project: Project; update: (project: Project) => void;
  /** The last model report while it is for this prepared model and hero (current or kept after edits); null before any. */report: InspectionReport | null;
  /** Whether that report saw the project as it is now. */fresh: boolean;
  busy: boolean; analyzing?: boolean;
  /** Analyze project; resolves to the new report (null when it did not finish). */analyze: () => Promise<ProjectInspection | null | undefined> | void;
  /** Goes on to Physics & preview. */next: () => void;
  /** The prepared model's preview (shared with Appearance and Physics); `previewCurrent` false when it belongs to an earlier model. */preview: PreviewScene | null; previewCurrent?: boolean;
  /** Loads the prepared model's preview (staying on this page). */load: () => unknown;
  /** Load 3D previews automatically: the prepared model (resolves to false when it did not start); `autoPreviews` also loads the hero's own parts. */autoLoad?: () => Promise<boolean>; autoPreviews?: boolean;
  openPreparation?: () => void; expert?: boolean;
}) {
  const t = useT();
  const hero = shownHero(project.hero_name) || t('the hero');
  // While Analyze runs the report is gone for a moment: keep showing the last one.
  const held = useRef(report);
  if (report) held.current = report;
  const shown = report ?? (analyzing ? held.current : null);
  const meshes = project.meshes as Mappings;
  const setMeshes = (next: Mappings) => update({...project, meshes: next});
  const pieces = useMemo(() => project.mesh_pieces ?? {}, [project.mesh_pieces]);
  // One switch is one step; the key is left out of the project when nothing is switched.
  const setPieces = (next: PieceChoices) => {
    const {mesh_pieces: _old, ...rest} = project; update(Object.keys(next).length ? {...rest, mesh_pieces: next} : rest);
    // A piece is drawn from the hero's own parts: a switch that keeps one loads them (as the button does).
    if (shown && keptPieces(shown, meshes, next).length > 0) setHeroWanted(true);
  };
  const ownParts = useMemo(() => project.own_parts ?? {}, [project.own_parts]);
  // Only a part switched off is saved; the key is left out of the project when every part is kept.
  const setOwnParts = (next: OwnPartChoices) => {
    const {own_parts: _old, ...rest} = project; update(Object.keys(next).length ? {...rest, own_parts: next} : rest);
  };
  const listed = useMemo(() => shown ? inGame(shown, meshes, pieces, project.lod_strategy) : null, [shown, meshes, pieces, project.lod_strategy]);
  const changed = Boolean(shown) && !fresh;
  // Meshes with moving parts the last Analyze found left out, while no part shows them.
  const moving = useMemo(() => (shown?.secondary_meshes_left_out ?? []).filter(name => listed?.missing.includes(name)), [shown, listed]);
  // Attached props no part shows: the build waits for them.
  const props = useMemo(() => shown ? propsLeftOut(shown, project, fresh) : [], [shown, project, fresh]);
  // The parts as cards in lanes; the filter and the search box only change what is in sight.
  const states = useMemo(() => shown ? nodeStates(shown, meshes) : {}, [shown, meshes]);
  const cards = useMemo(() => shown ? laneCards(shown, states) : [], [shown, states]);
  const [filter, setFilter] = useState<Filter>('all');
  const [query, setQuery] = useState('');
  // Every mesh no part shows, also where the page's fit (sideRoom.ts) would fold them to two lines.
  const [allMissing, setAllMissing] = useState(false);
  const needle = query.trim().toLowerCase();
  // The search finds a part by its own name and by the names its card shows: your meshes ticked for it, their separate parts and the hero's pieces under it.
  const searched = useMemo(() => {
    if (!shown) return {} as Record<string, string[]>;
    const effective = builtMappings(shown, meshes, project.lod_strategy);
    return Object.fromEntries(shown.model.meshes.map(node => [node.name, [node.name, ...mappedTargets(effective[node.name]).flatMap(mesh => [mesh, ...(shown.own_parts?.[mesh] ?? []).map(part => part.id)]), ...(node.pieces ?? []).map(piece => piece.label), ...(node.gun_pieces ?? []).map(piece => piece.label)].map(name => name.toLowerCase())]));
  }, [shown, meshes, project.lod_strategy]);
  const found = (name: string) => !needle || (searched[name] ?? [name.toLowerCase()]).some(text => text.includes(needle));
  const cardOf = (name: string | null) => name ? cards.find(card => card.node.name === name || card.lods.some(lod => lod.name === name)) ?? null : null;
  const visible = (name: string) => { const card = cardOf(name); return !card || ((filter === 'all' || laneOf(states, card.node.name) === filter) && [card.node, ...card.lods].some(node => found(node.name))); };
  const laneCount = (lane: Lane) => cards.filter(card => laneOf(states, card.node.name) === lane).length;
  // A lane chosen as the filter that loses its last part gives way to All.
  const filterLeft = filter === 'all' ? cards.length : laneCount(filter);
  useEffect(() => { if (filterLeft === 0) setFilter('all'); }, [filterLeft]);

  // The prepared model, and the hero's own parts (once per hero: on a click, by Load 3D previews
  // automatically, or by themselves while one of the hero's pieces is kept, since a kept piece is
  // drawn from them). Once asked for they are not asked for again by themselves, also after a
  // failed load (Try again is the way).
  const yours = preview && previewCurrent !== false ? preview : null;
  // Your meshes the game draws as a plain shell (no image, no UV map): often a helper mesh. The model report tells
  // them, so loading the 3D view changes nothing here (but for a report from an earlier version).
  const plain = useMemo(() => {
    const names = shown?.dmx.meshes.map(mesh => mesh.name) ?? [];
    return shown ? shellsOf(shown, yours, project.materials, names) : {shells: [], unmapped: []};
  }, [shown, yours, project.materials]);
  const suggestion = useMemo(() => shown ? suggestedMappings(shown, meshes, project.lod_strategy, plain.shells) : {}, [shown, meshes, project.lod_strategy, plain]);
  const pending = Object.keys(suggestion).length > 0;
  // The ones it would add were they not plain shells.
  const leftOut = useMemo(() => {
    if (!shown || !plain.shells.length) return [];
    const all = Object.values(suggestedMappings(shown, meshes, project.lod_strategy)).flatMap(mappedTargets), given = Object.values(suggestion).flatMap(mappedTargets);
    return plain.shells.filter(name => all.includes(name) && !given.includes(name));
  }, [shown, meshes, project.lod_strategy, plain, suggestion]);
  useAutoLoad({on: Boolean(autoLoad), key: project.dmx && !yours ? `dmx:${project.dmx}` : null, busy, load: () => autoLoad?.() ?? false});
  const [heroWanted, setHeroWanted] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const heroKey = shown && project.original_model ? heroSceneKey(project) : null;
  const heroScene = useScene(heroKey, () => loadHeroScene(project), heroWanted, attempt);
  const piecesKept = (listed?.pieces.length ?? 0) > 0;
  useAutoLoad({on: (autoPreviews || piecesKept) && Boolean(yours), key: heroKey && !heroWanted ? heroKey : null, busy, load: () => { setHeroWanted(true); return true; }});
  const heroLoading = heroScene.status === 'loading';
  // The hero's parts load through the backend too: Analyze waits until they are in.
  const blocked = busy || heroLoading;

  // Pointing at a card or a name lights its parts; a click on a part (or a name) marks its card and opens it.
  const [pointed, setPointed] = useState<MappingPick | null>(null);
  const [pointedPart, setPointedPart] = useState<string | null>(null);
  const [marked, setMarked] = useState<string | null>(null);
  // One part is always open under the board: the first showing your meshes when the page opens, else the first that
  // needs a choice, else the first; opening another card replaces it.
  const [opened, setOpened] = useState<string | null>(null);
  const openedCard = cardOf(opened) ?? cardOf(firstOpened(cards, states));
  const openedName = openedCard?.node.name ?? null;
  // A part opened before this effect runs keeps its place.
  useEffect(() => { if (!opened && openedName) setOpened(now => now || openedName); }, [opened, openedName]);
  const [showOff, setShowOff] = useState(false);
  const [reset, setReset] = useState(0);
  const firstShowing = (mesh: string) => shown?.model.meshes.find(node => !node.lower_lod && listed?.shows[node.name]?.includes(mesh))?.name ?? null;
  // A part marked from elsewhere (the 3D view, a name, Analyze and continue) is opened and brought into sight.
  const mark = (name: string | null) => {
    setMarked(name); setSought(null);
    if (!name) return;
    const card = cardOf(name);
    if (card) setOpened(card.node.name);
    if (!visible(name)) { setFilter('all'); setQuery(''); }
  };
  // A mesh the page stays for (an attached prop no part shows, one with moving parts), brought into sight by Analyze and continue (each press anew).
  const [sought, setSought] = useState<{name: string} | null>(null);
  const seek = (name: string) => { setMarked(null); setFilter('all'); setSought({name}); };
  useEffect(() => {
    if (sought) revealRow('.mapping-lane.missing .mapping-chip.marked', true);
  }, [sought]);
  // A search or a lane chosen as the filter that changes which cards are in sight starts the lanes' box at its top
  // (before a marked part is brought into sight, below); a card that has the focus is brought back into sight.
  const inSight = cards.filter(card => visible(card.node.name)).map(card => card.node.name).join('\n');
  const filtered = useRef({needle, filter, inSight});
  useLayoutEffect(() => {
    const before = filtered.current;
    filtered.current = {needle, filter, inSight};
    if (before.needle === needle && before.filter === filter || before.inSight === inSight) return;
    const box = document.querySelector<HTMLElement>('.mapping-lanes');
    if (!box) return;
    box.scrollTop = 0; followLanes(box);
    const card = document.activeElement?.closest<HTMLElement>('.mapping-lanes [data-node]');
    if (card) bringIntoBox(box, card);
  }, [needle, filter, inSight]);
  useEffect(() => {
    if (!marked) return;
    const name = cardOf(marked)?.node.name ?? marked;
    [...document.querySelectorAll<HTMLElement>('.mapping-step [data-node]')].find(card => card.dataset.node === name)?.scrollIntoView?.({block: 'nearest'});
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [marked]);
  // A card's Action chosen on the card: the card may move to another lane (a new element), so the focus is put back
  // on its chosen button after the render, scrolling only the lanes' box when it scrolls.
  const refocus = useRef<string | null>(null);
  useLayoutEffect(() => {
    const name = refocus.current;
    if (!name) return;
    refocus.current = null;
    const card = [...document.querySelectorAll<HTMLElement>('.mapping-lanes [data-node]')].find(item => item.dataset.node === name);
    const button = card?.querySelector<HTMLElement>('.mapping-lane-acts [role="radio"][aria-checked="true"]');
    if (!card || !button) return;
    if (document.activeElement !== button) button.focus({preventScroll: true});
    const box = card.closest<HTMLElement>('.mapping-lanes');
    if (box) bringIntoBox(box, card);
  });
  const chooseOnCard = (name: string, value: string) => { refocus.current = name; choose(name, value); };
  const pick = (picked: MappingPick) => { mark(picked.kind === 'node' ? picked.name : firstShowing(picked.name)); };
  const draw = useMemo<MappingDraw>(() => {
    const own: Record<string, PartLook> = {};
    for (const mesh of yours?.metadata.meshes ?? []) own[mesh.source_name] = !listed ? 'yours' : listed.missing.includes(mesh.source_name) ? 'missing' : listed.yours.includes(mesh.source_name) ? 'yours' : 'hidden';
    const theirs: Record<string, PartLook> = {};
    if (shown) {
      const effective = effectiveMappings(shown, meshes);
      for (const node of shown.model.meshes) { const value = effective[node.name]; theirs[node.name] = value === undefined ? 'choice' : value === '@keep' ? 'kept' : value === '@disable' ? 'off' : 'hidden'; }
    }
    const light = pointed ?? (sought && listed?.missing.includes(sought.name) ? {kind: 'mesh' as const, name: sought.name} : marked ? {kind: 'node' as const, name: marked} : null);
    const litNodes = light?.kind === 'node' ? [light.name] : [];
    const litMeshes = light?.kind === 'mesh' ? [light.name] : light && listed ? listed.shows[light.name] ?? [] : [];
    // The hero's own pieces kept beside your meshes are drawn as kept; a piece switched off has no look.
    const kept = Object.fromEntries((listed?.pieces ?? []).map(piece => [pieceKey(piece.node, piece.piece.id), 'kept' as PartLook]));
    // A separate part of your mesh switched off is drawn as switched off; a kept one as its mesh.
    const parts: Record<string, PartLook> = {};
    for (const [mesh, row] of Object.entries(ownParts)) for (const [id, kept] of Object.entries(row)) if (kept === false) parts[ownPartKey(mesh, id)] = 'off';
    return {yours: own, hero: theirs, pieces: kept, parts, litMeshes, litNodes, litParts: pointedPart ? [pointedPart] : []};
  }, [yours, listed, shown, meshes, pointed, marked, sought, ownParts, pointedPart]);
  const drawnPieces = useMemo(() => new Set(scenePieces(heroScene.scene).map(piece => pieceKey(piece.node, piece.id))), [heroScene.scene]);
  const drawnNodes = useMemo(() => new Set((heroScene.scene?.metadata.meshes ?? []).flatMap(mesh => { const part = mesh as typeof mesh & {node?: string; default_hidden?: boolean}; return part.node && !part.default_hidden ? [part.node] : []; })), [heroScene.scene]);

  async function analyzeAndContinue() {
    // Current: goes on, unless a part still needs a choice (then its card is marked and opened) or no part shows an attached
    // prop (then its mesh is brought into sight). Meshes with moving parts that are left out do not hold it: the next page
    // says so too, and there the motion can be changed.
    if (report && fresh) { if (listed?.choice.length) { mark(listed.choice[0]); return; } if (props.length) { seek(props[0]); return; } next(); return; }
    const value = await analyze();
    // Goes on only when the analysis finished with nothing left to choose here.
    if (!value || !('dmx' in value) || value.unresolved_meshes.length) return;
    const [left] = [...value.attached_props_left_out ?? [], ...value.secondary_meshes_left_out ?? []];
    if (left) seek(left); else next();
  }

  // The head's note on where the list comes from, while the mapping changed since.
  const source = expert && shown && !fresh && !analyzing ? <span className="mapping-source">{t('The parts and the suggestion come from the last Analyze. What each part shows, here and in the 3D view, follows your changes at once.')}</span> : undefined;
  const model = modelEnabled(project);
  const unshown = props.length > 0 && <> · {tp(props.length, {one: '{count} attached prop not shown', other: '{count} attached props not shown'})}</>;
  const status = analyzing ? <span className="mapping-status working">{t('Analyzing…')}</span>
    : !shown ? <span className="mapping-status attention">{t('Not analyzed yet')}</span>
    : changed ? <span className="mapping-status attention">{t('Changed since the last analysis')}{unshown}</span>
    : <span className={`mapping-status ${props.length ? 'attention' : 'ok'}`}>{listed?.choice.length ? tp(listed.choice.length, {one: 'Analysis is current · {count} part needs a choice', other: 'Analysis is current · {count} parts need a choice'}) : t('Analysis is current')}{unshown}</span>;
  const statusTone: StudioTone = analyzing ? 'changed' : !shown || changed || listed?.choice.length || props.length ? 'attention' : 'ok';
  const main = shown && model && project.dmx ? <button type="button" className={changed ? 'primary mapping-continue' : 'studio-action-box mapping-continue'} disabled={blocked} onClick={() => void analyzeAndContinue()}>{analyzing ? t('Analyzing…') : t('Analyze and continue')} <span aria-hidden="true">→</span></button> : null;
  // The bar's left part: what the game shows with this mapping, in one line of counts.
  const summary = listed && <span className="mapping-summary">{[
    tp(listed.yours.length, {one: '{count} of your meshes shown', other: '{count} of your meshes shown'}),
    ...listed.choice.length ? [tp(listed.choice.length, {one: '{count} part needs a choice', other: '{count} parts need a choice'})] : [],
    ...listed.off.length ? [tp(listed.off.length, {one: '{count} switched off', other: '{count} switched off'})] : [],
  ].join(' · ')}</span>;
  const lead = summary ? <><span className="studio-eyebrow mapping-lead-label">{t('In game')}</span>{summary}</> : undefined;

  // The view: your model and the hero's parts, as the game would show them with this mapping, in a square.
  // It is always drawn from the mapping; "before Analyze" only while the mapping changed since the last one.
  const viewBar = <><strong className="mapping-view-title">{t('How your model looks in game')}</strong><span className="muted mapping-view-sub">{!shown ? t('your prepared model') : changed ? t('from this mapping, before Analyze') : t('from this mapping')}</span></>;
  const viewEnd = <>
    {yours && <button type="button" onClick={() => setReset(value => value + 1)}>{t('Reset view')}</button>}
    {/* A long hero name gives way in the bar (mapping.css): the whole text stays its tooltip. */}
    {shown && yours && heroKey && heroScene.status === 'idle' && <button type="button" className="mapping-hero-parts" title={t('Show {hero}’s own parts', {hero})} disabled={busy} onClick={() => setHeroWanted(true)}>{t('Show {hero}’s own parts', {hero})}</button>}
    {project.dmx && !yours && <button type="button" className="primary" disabled={busy} onClick={() => void load()}>{t('Show my model')}</button>}
  </>;
  const kept = listed ? [...listed.kept, ...listed.choice.filter(name => !shown?.model.meshes.find(node => node.name === name)?.lower_lod)] : [];
  const carried = kept.filter(name => shown?.model.meshes.find(node => node.name === name)?.carried);
  const notDrawn = heroScene.status === 'ready' ? kept.filter(name => !drawnNodes.has(name) && !carried.includes(name)) : [];
  // A kept piece the loaded hero's parts hold no faces for is said not to be drawn.
  const piecesNotDrawn = heroScene.status === 'ready' && listed ? listed.pieces.filter(piece => !drawnPieces.has(pieceKey(piece.node, piece.piece.id))) : [];
  // Of the plain shells, those your mapping shows. A mesh counts as shown while any row shows it, a lower-detail level's too (one that is reused shows what its part does).
  const inRows = [...new Set(Object.values(listed?.shows ?? {}).flat())];
  const shells = inRows.filter(name => plain.shells.includes(name)), unmapped = inRows.filter(name => plain.unmapped.includes(name));
  // The ones only lower-detail levels still show, and the rows that do.
  const inParts = (shown?.model.meshes ?? []).filter(node => !node.lower_lod).flatMap(node => listed?.shows[node.name] ?? []);
  const lowerOnly = [...shells, ...unmapped].filter(name => !inParts.includes(name));
  const lowerRows = (shown?.model.meshes ?? []).filter(node => node.lower_lod && listed?.shows[node.name]?.some(name => lowerOnly.includes(name))).map(node => node.name);
  const count = (key: keyof Omit<InGame, 'shows' | 'pieces'>) => !listed ? 0 : key === 'kept' ? listed.kept.length + listed.pieces.length : listed[key].length;
  // Under the square: the switched-off tick and the colour key with its counts on one strip, then the notes.
  const strip = shown && <div className="mapping-view-strip">
    <label className="checkbox checkbox-line"><input type="checkbox" checked={showOff} onChange={event => setShowOff(event.target.checked)}/>{t('Show switched-off parts')}</label>
    {listed && <ul className="mapping-legend" aria-label={t('What the colours mean')}>
      {GROUPS.filter(group => (group.key !== 'off' || showOff) && (group.key !== 'missing' || count('missing') > 0)).map(group => <li key={group.key}><span className={`mapping-swatch ${LOOKS[group.key]}`} aria-hidden="true"/>{t(group.label, {hero})}<span className="mapping-count">{count(group.key)}</span></li>)}
    </ul>}
  </div>;
  // (Once the mapping changed, the head's note says that the preview follows at once.)
  const footer = <>
    {strip}
    <div className="mapping-view-notes">{yours && <p className="hint">{source ? t('Lower detail levels are not drawn.') : t('Changes show here at once when you tick a mesh or change an Action. Lower detail levels are not drawn.')}</p>}
    {shown && yours && heroScene.status === 'loading' && <p className="hint" role="status">{t('Loading {hero}’s own parts…', {hero})}</p>}
    {shown && yours && heroScene.status === 'failed' && <p className="hint" role="status">{t('{hero}’s own parts could not be loaded: {reason}', {hero, reason: shownReason(heroScene.error)})} <span className="again-or-settings"><button type="button" className="tertiary" disabled={busy} onClick={() => { if (heroKey) forgetScene(heroKey); setHeroWanted(true); setAttempt(value => value + 1); }}>{t('Try again')}</button><OpenSettings error={heroScene.error} className="tertiary"/></span></p>}
    {shown && yours && heroScene.status !== 'ready' && heroScene.status !== 'loading' && heroScene.status !== 'failed' && (kept.length > 0 || (listed?.pieces.length ?? 0) > 0) && <p className="hint">{t('{hero}’s own parts (kept, or still needing a choice) are drawn once they are loaded.', {hero})}</p>}
    {carried.length > 0 && <p className="hint">{t('Not drawn here: {parts}. {hero} shows them only while carrying them (another body-group choice).', {parts: nameList(carried), hero})}</p>}
    {notDrawn.length > 0 && <p className="hint">{t('Not drawn here: {parts}. The hero’s 3D view does not show them at first (a gun the game places by animation, or a glow layer).', {parts: nameList(notDrawn)})}</p>}
    {piecesNotDrawn.length > 0 && <p className="hint">{t('Not drawn here: the hero’s own pieces kept beside your meshes ({pieces}). The game draws them with {hero}’s bones and materials.', {pieces: nameList(piecesNotDrawn.map(kept => kept.piece.label)), hero})}</p>}</div>
  </>;
  const view = <StudioView title={t('How your model looks in game')} className="mapping-view" bar={viewBar} barEnd={viewEnd} footer={footer} footShown={Boolean(shown)}>
    <StudioViewer>
      {yours ? <Suspense fallback={<p className="hint studio-view-wait">{t('Loading the 3D view…')}</p>}><div className="mapping-canvas"><MappingScene yours={yours} hero={heroScene.scene} draw={draw} showOff={showOff} reset={reset} onPick={pick}/></div>{shown && <p className="mapping-view-pill">{t('Point at a card to light its parts · Click a part to find its card')}</p>}</Suspense>
        : <p className="hint studio-view-wait">{project.dmx ? t('See your prepared model as the game will show it with this mapping. Nothing is loaded until you click Show my model.') : t('Prepare your model first (step 2).')}</p>}
    </StudioViewer>
  </StudioView>;
  // Under the view: what is worth a look before going on (never folded).
  const worth = shells.length + unmapped.length > 0 && <section className="mapping-worth" aria-label={t('Worth a look')}>
    <h2><span className="mapping-worth-mark" aria-hidden="true">!</span>{t('Worth a look')}<span className="mapping-count">{Number(shells.length > 0) + Number(unmapped.length > 0)}</span></h2>
    {shells.length > 0 && <p className="hint mapping-plain-shells" role="note">{shells.length === 1
      ? t('Drawn in the game as a plain shell: {meshes}. It has no image and no UV map. If it is a helper mesh (such as a shadow or outline shell), untick it in every part that shows it (click a part to open it).', {meshes: shells[0]})
      : t('Drawn in the game as plain shells: {meshes}. They have no image and no UV map. If one is a helper mesh (such as a shadow or outline shell), untick it in every part that shows it (click a part to open it).', {meshes: nameList(shells)})}</p>}
    {unmapped.length > 0 && <p className="hint mapping-plain-shells" role="note">{unmapped.length === 1
      ? t('Drawn in the game as a plain shell: {meshes}. It has no UV map, so no image can be laid on it. If it is a helper mesh (such as a shadow or outline shell), untick it in every part that shows it (click a part to open it).', {meshes: unmapped[0]})
      : t('Drawn in the game as plain shells: {meshes}. They have no UV map, so no image can be laid on them. If one is a helper mesh (such as a shadow or outline shell), untick it in every part that shows it (click a part to open it).', {meshes: nameList(unmapped)})}</p>}
    {lowerRows.length > 0 && <p className="hint mapping-plain-shells" role="note">{tp(lowerRows.length, {one: '{meshes}: still shown in {count} lower-detail row, under Lower detail of {parts}.', other: '{meshes}: still shown in {count} lower-detail rows, under Lower detail of {parts}.'}, {meshes: nameList(lowerOnly), parts: nameList([...new Set(lowerRows.map(lodBase))])})}</p>}
  </section>;

  // The right column.
  const point = (picked: MappingPick | null) => setPointed(picked);
  const chip = (kind: 'mesh' | 'node', name: string, extra?: ReactNode, key: string = name, title?: string) => <button key={key} type="button" title={title} data-mesh={kind === 'mesh' ? name : undefined} className={`mapping-chip ${kind === 'mesh' ? 'mesh' : ''} ${kind === 'node' && marked === name || kind === 'mesh' && sought?.name === name ? 'marked' : ''}`}
    onMouseEnter={() => point({kind, name})} onMouseLeave={() => point(null)} onFocus={() => point({kind, name})} onBlur={() => point(null)}
    onClick={() => mark(kind === 'node' ? name : firstShowing(name))}>{name}{extra}</button>;
  // Among the meshes not shown: the attached props first, then those with moving parts, then the plain shells.
  const missingRank = (name: string) => props.includes(name) ? 0 : moving.includes(name) ? 1 : plain.shells.includes(name) ? 2 : 3;
  // The suggestion on top, its sentence beside it and what it does folded at the row's end.
  const apply = shown && <div className="mapping-apply">
    <div className="mapping-apply-line">
      <button type="button" className={pending ? 'accept-all' : 'studio-action-box'} disabled={busy || !pending} onClick={() => setMeshes({...meshes, ...suggestion})}>{t('Apply suggested mapping')}</button>
      <div className="mapping-apply-text">{pending ? <SuggestionText report={shown} meshes={meshes} suggestion={suggestion} pieces={pieces}/> : <p className="hint">{t('Nothing left to suggest: every part of {hero} has a choice.', {hero})}</p>}</div>
    </div>
    <Disclosure title={t('What the suggestion does')} hint={t('Your meshes on the body, the hero’s other parts off, its gun and carried objects kept')}>
      {leftOut.length > 0 && <p>{t('Not added (no image and no UV map): {meshes}.', {meshes: nameList(leftOut)})}</p>}
      {pending && <SuggestionRows report={shown} meshes={meshes} suggestion={suggestion} pieces={pieces}/>}
      <p className="hint">{t('Rows without a choice are filled: every mesh of your model goes on the hero’s main body part and its lower detail levels, and the hero’s other parts are switched off, except its gun and the objects it carries, which are kept. Lower detail levels follow the detail-level strategy. Where the main body part and its lower detail levels already show your meshes, the meshes no part shows are added to them. The suggestion never removes or replaces what a row shows.')}</p>
      <p className="hint">{t('Some heroes carry a weapon that is part of their body mesh (a crossbow on the back, a gun in the hand). Under a part that shows your meshes, the hero’s own pieces of that part are listed: the weapons are kept beside your meshes, each with its own Keep switch, and a gun file you fitted switches off the built-in gun it stands in for.')}</p>
    </Disclosure>
  </div>;
  // A prop the hero shows only at a reload (Doorman's little door): ONE stored choice (Rust
  // reload_doors), the same one Extras → Objects shows. This line writes it too: the game's door
  // or left out (an own object chosen there is named here and can be swapped for the game's door).
  // Analyze writes the door's rows below from it. One click is one update.
  const offer = shown?.reload_door;
  const choice = doorChoice(project);
  const door = offer && <section className="mapping-door" aria-label={t('The little door at a reload')}>
    <h2>{t('The little door at a reload')}</h2>
    <p className="hint">{choice === 'game_door' ? t('The game’s door shows at a reload and at a parry, whole and with its glowing outline.')
      : choice === 'own' ? t('Your own object takes the door’s place at a reload and at a parry (Extras, Objects). The glowing outline is left out.')
      : t('{hero} opens a little door at a reload and at a parry. Your model leaves it out, and its glowing outline too.', {hero})}</p>
    <button type="button" className="studio-action-box" disabled={busy} onClick={() => update(withDoorChoice(project, offer, choice === 'game_door' ? 'left_out' : 'game_door'))}>{choice === 'game_door' ? t('Leave the door out') : t('Show the game’s door')}</button>
    <p className="hint">{t('The door’s rows below follow this choice: Analyze sets them from it again, also after a change by hand.')}</p>
  </section>;
  const badge = (name: string) => {
    const lane = laneOf(states, name);
    const entry = LANES.find(item => item.key === lane)!;
    return <StudioValue tone={STATE_TONES[lane]}><span className={`mapping-swatch ${entry.look}`} aria-hidden="true"/>{t(entry.label, {hero})}</StudioValue>;
  };
  const choose = (name: string, value: string) => {
    const effective = shown ? effectiveMappings(shown, meshes) : {};
    const selected = mappedTargets(effective[name]);
    const sources = shown?.dmx.meshes.map(mesh => mesh.name) ?? [];
    const next = {...meshes};
    const set = value === 'map' ? (selected.length ? selected : sources.slice(0, 1)) : value;
    const stored = Array.isArray(set) ? (set.length === 0 ? undefined : set.length === 1 ? set[0] : set) : set;
    if (stored === undefined) delete next[name]; else next[name] = stored;
    setMeshes(next);
  };
  // The board: the parts in four lanes by what the game shows of them, each lane as tall as its cards; under them the
  // meshes of yours that show nowhere, outside the lanes' box (that box may scroll; the strip stays at the board's foot).
  // The lanes' names share one column width: the longest name's (the one naming the hero, or another in some languages).
  const widest = [...LANES.map(lane => t(lane.label, {hero})), t('Not shown in game')].reduce((longest, name) => name.length > longest.length ? name : longest);
  const lanes = shown && listed && <div className="mapping-lanes">
    {cards.length > 0 && !cards.some(card => visible(card.node.name)) && <p className="hint mapping-none">{needle ? t('No part matches “{query}”.', {query: query.trim()}) : t('No part matches.')}</p>}
    {LANES.filter(lane => filter === 'all' || filter === lane.key).map(lane => {
      const inLane = cards.filter(card => laneOf(states, card.node.name) === lane.key);
      const seen = inLane.filter(card => visible(card.node.name));
      const extra = lane.key === 'kept' && listed.pieces.length > 0;
      return <div key={lane.key} className={`mapping-lane ${lane.key}${lane.key === 'choice' && inLane.length ? ' attention' : ''}${seen.length === 0 && !extra ? ' slim' : ''}`} data-lane={lane.key} data-widest={widest}>
        <button type="button" className={`mapping-lane-head${filter === lane.key ? ' on' : ''}`} aria-pressed={filter === lane.key} onClick={() => setFilter(filter === lane.key ? 'all' : lane.key)}>
          <span className={`mapping-swatch ${lane.look}`} aria-hidden="true"/><span className="mapping-lane-label">{t(lane.label, {hero})}</span><span className="mapping-count">{inLane.length}</span>
        </button>
        <div className="mapping-lane-cards">
          {seen.map(card => <LaneCardView key={card.node.name} card={card} lane={lane.key} report={shown} meshes={meshes} pieces={pieces} busy={busy}
            opened={openedName === card.node.name} marked={marked === card.node.name || card.lods.some(lod => lod.name === marked)} choose={chooseOnCard} open={() => setOpened(card.node.name)} point={node => point(node ? {kind: 'node', name: node} : null)}/>)}
          {extra && <div className="mapping-chips mapping-kept-pieces" role="group" aria-label={t('The hero’s own pieces kept beside your meshes')}>{listed.pieces.map(kept => chip('node', kept.node, <small className="muted"> · {kept.piece.label}</small>, `${kept.node} ${kept.piece.id}`))}</div>}
        </div>
      </div>;
    })}
    {cards.length === 0 && <p className="hint">{t('Nothing to show yet.')}</p>}
  </div>;
  const board = shown && <section className="mapping-board" aria-label={t('Parts of {hero}', {hero})}>
    <div className="mapping-parts-head">
      <h2>{t('Parts of {hero}', {hero})}</h2>
      <span className="muted mapping-board-sub">{t('from this mapping')}</span>
      <Explain label={t('Parts of {hero}', {hero})}><p className="hint mapping-board-hint">{t('Map source meshes to each original render node. A render node can use several source meshes; tick every mesh it should show. Saved mappings are rechecked during preparation.')}</p></Explain>
      <button type="button" className={`mapping-all${filter === 'all' ? ' on' : ''}`} aria-pressed={filter === 'all'} onClick={() => setFilter('all')}>{t('All')} <b>{cards.length}</b></button>
      <input type="search" className="mapping-find" value={query} placeholder={t('Find a part…')} aria-label={t('Find a part…')} title={t('Searches part names, the meshes ticked for them and the hero’s pieces')} onChange={event => setQuery(event.target.value)}/>
    </div>
    {lanes}
    {shown && listed && filter === 'all' && listed.missing.length > 0 && <div className={`mapping-lane missing slim${props.length ? ' attention' : ''}`} data-lane="missing" data-all={allMissing || undefined} data-widest={widest}>
      <span className="mapping-lane-head"><span className="mapping-swatch missing" aria-hidden="true"/><span className="mapping-lane-label">{t('Not shown in game')}</span><span className="mapping-count">{listed.missing.length}</span></span>
      <div className="mapping-lane-cards">
        <div className="mapping-missing-chips">{[...listed.missing].sort((a, b) => missingRank(a) - missingRank(b)).map(name => props.includes(name)
          ? chip('mesh', name, <small className="mapping-chip-mark" aria-hidden="true">{t('attached prop')}</small>, name, propsLeftOutText([name])) : moving.includes(name)
          ? chip('mesh', name, <small className="mapping-chip-mark" aria-hidden="true">{t('moving parts')}</small>, name, movingLeftOutText([name])) : plain.shells.includes(name)
          ? chip('mesh', name, <small className="mapping-chip-mark" aria-hidden="true">{t('plain shell')}</small>, name, t('The game draws this mesh as a plain shell: it has no image and no UV map. The suggestion does not add it.')) : chip('mesh', name))}</div>
        <button type="button" className="mapping-more" aria-expanded={allMissing} title={allMissing ? undefined : t('Show every mesh not shown in game')} onClick={() => setAllMissing(!allMissing)}>{allMissing ? t('Show fewer') : null}</button>
        <AddUnused shells={plain.shells} strategy={project.lod_strategy} report={shown} meshes={meshes} busy={busy} update={setMeshes} className="studio-action-box"/>
      </div>
    </div>}
  </section>;
  const drawer = shown && openedCard && <OpenedPart card={openedCard} report={shown} meshes={meshes} strategy={project.lod_strategy} update={setMeshes} busy={busy} pieces={pieces} updatePieces={setPieces} ownParts={ownParts} updateOwnParts={setOwnParts}
    pointPart={setPointedPart} point={node => point(node ? {kind: 'node', name: node} : null)} badge={badge(openedCard.node.name)} lane={laneOf(states, openedCard.node.name)} inView={Boolean(yours)}/>;
  // In Short the detail levels' "?" ends their heading's line.
  const short = useExplanations()[0] === 'short';
  const levelsHint = <Explain label={t('Detail levels')}><p className="hint">{t('No simplified geometry is generated by changing this strategy. Original lower-detail meshes can restore the original appearance at a distance.')}</p></Explain>;
  const levels = shown && <section className="mapping-levels" id="build-settings" aria-label={t('Detail levels')}>
    <div className="mapping-levels-line">
      <h2>{t('Detail levels')}</h2>{short&&levelsHint}
      <SelectField label={t('LOD strategy')} value={project.lod_strategy} values={[['choose', t('Choose a strategy…')], ['reuse', t('Reuse replacement at original levels')], ['preserve', t('Preserve original lower-detail meshes')], ['single', t('Single level')], ['disable', t('Disable additional levels')], ['custom', t('Use custom mesh mappings')]]} onChange={lod_strategy => update({...project, lod_strategy: lod_strategy as Project['lod_strategy'], review_lods: false})} disabled={busy}/>
      <Check id="lod-review" label={t('I have reviewed the detail levels')} value={project.review_lods} onChange={review_lods => update({...project, review_lods})} disabled={busy}/>
      {!short&&levelsHint}
    </div>
  </section>;
  const start = !shown && <section className="mapping-start" aria-label={t('Parts of {hero}', {hero})}>
    <h2>{t('Parts of {hero}', {hero})}</h2>
    {!model ? <><p>{t('This project keeps {hero}’s own model (extras only), so there is nothing to map.', {hero})}</p><button type="button" className="studio-action-box" onClick={next}>{t('Continue to Physics & preview')} <span aria-hidden="true">→</span></button></>
      : !project.dmx ? <><p>{t('Prepare your model first (step 2). The list of {hero}’s parts comes from Analyze, which compares your prepared model with the hero’s model.', {hero})}</p>{openPreparation && <button type="button" className="studio-action-box" onClick={openPreparation}>{t('Open Prepare model')}</button>}</>
      : <><p>{t('The list of {hero}’s parts and the suggested mapping come from Analyze, which compares your prepared model with the hero’s model.', {hero})}</p>
        <button type="button" className="primary" disabled={blocked} onClick={() => void analyze()}>{analyzing ? t('Analyzing…') : t('Analyze')} <span aria-hidden="true">→</span></button>
        <p className="hint">{t('Nothing runs until you click. You come back to this page after it.')}</p></>}
  </section>;

  // The head: the step, the title with the hero (not part of the heading's name: the sentence names it),
  // the page's sentence, and `source`.
  const heroName = shownHero(project.hero_name);
  // A tall, wide window: the lanes and the opened part share the column's room by need (see sideRoom).
  const side = useRef<HTMLDivElement>(null);
  // Fitted before the browser paints, so what comes in or changes never shows at a size that makes the page scroll.
  useLayoutEffect(() => fitNow(side.current));
  useEffect(() => side.current ? keepSideFitted(side.current) : undefined);
  return <div className="mapping-step mapping-lanes-page">
    <StudioPageHead step={t('Step {step} of {total}', {step: 4, total: 6})} title={t(STEP_NAMES.meshMapping)} hero={heroName ? <span aria-hidden="true">{heroName}</span> : undefined}
      text={t('Which of your meshes each part of {hero} shows. Physics & preview needs it before your moving parts can swing.', {hero})} card={source} sideTogether explanations={<Explanations/>}/>
    <div className="mapping-grid">
      <div className="mapping-view-slot">{view}{worth}</div>
      <div className="mapping-side" id="mesh-mapping" ref={side}>
        {start}{apply}{door}{board}{drawer}{levels}
      </div>
    </div>
    <StudioActionBar atFoot tone={statusTone} title={status} lead={lead}>{main}</StudioActionBar>
  </div>;
}
