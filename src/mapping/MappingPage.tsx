// i18n-area: mapping
import { lazy, Suspense, useMemo, useRef, useState, type ReactNode } from 'react';
import type { Project } from '../models';
import type { InspectionReport, ProjectInspection } from '../build/models';
import { AddUnused, effectiveMappings, inGame, keptPieces, MappingTable, ownPartKey, suggestedMappings, SuggestionText, type InGame, type Mappings, type OwnPartChoices, type PieceChoices } from '../build/MeshMapping';
import { modelEnabled } from '../build/readiness';
import { Check, SelectField } from '../components/CustomizationPages';
import { Disclosure, PageTitle } from '../components/Primitives';
import { StudioView } from '../studio/Studio';
import type { PreviewScene } from '../preview/packet';
import { useAutoLoad } from '../preview/autoLoad';
import { forgetScene, heroSceneKey, loadHeroScene, useScene } from '../extras/colorScenes';
import { shownHero } from '../i18n/gameNames';
import { STEP_NAMES } from '../preparation/pageNames';
import { m, tp, useT } from '../i18n';
import { nameList } from '../build/words';
import type { MappingDraw, MappingPick, PartLook } from './MappingScene';
import { pieceKey, scenePieces } from './pieces';
import { plainShells } from './gameMeshes';
import { doorChoice, withDoorChoice } from '../build/reloadDoor';
import './mapping.css';
const MappingScene = lazy(() => import('./MappingScene'));

/** The "In game" groups, in the order the page lists them (labels English; drawn with `t`). */
const GROUPS: {key: keyof Omit<InGame, 'shows' | 'pieces'>; label: string; kind: 'mesh' | 'node'}[] = [
  {key: 'missing', label: m('Not shown in game'), kind: 'mesh'},
  {key: 'choice', label: m('Needs a choice'), kind: 'node'},
  {key: 'yours', label: m('Your meshes'), kind: 'mesh'},
  {key: 'kept', label: m('Kept from {hero}'), kind: 'node'},
  {key: 'off', label: m('Switched off'), kind: 'node'},
];
const LOOKS: Record<keyof Omit<InGame, 'shows' | 'pieces'>, PartLook> = {missing: 'missing', choice: 'choice', yours: 'yours', kept: 'kept', off: 'off'};

/** Step 4: which of your meshes each render node of the hero shows. The live preview on the left
 * follows the table at once (no Analyze); on the right the status and "Analyze and continue", the
 * suggestion's button, the "In game" list, the table, the detail levels. Opening the page, pointing
 * at a row or a part, and loading the preview write nothing and never start an Analyze. */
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
  const listed = useMemo(() => shown ? inGame(shown, meshes, pieces) : null, [shown, meshes, pieces]);
  const suggestion = useMemo(() => shown ? suggestedMappings(shown, meshes, project.lod_strategy) : {}, [shown, meshes, project.lod_strategy]);
  const pending = Object.keys(suggestion).length > 0;
  const changed = Boolean(shown) && !fresh;

  // The prepared model, and the hero's own parts (once per hero: on a click, by Load 3D previews
  // automatically, or by themselves while one of the hero's pieces is kept, since a kept piece is
  // drawn from them). Once asked for they are not asked for again by themselves, also after a
  // failed load (Try again is the way).
  const yours = preview && previewCurrent !== false ? preview : null;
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

  // Pointing at a row or a name lights its parts; a click on a part (or a name) marks its row.
  const [pointed, setPointed] = useState<MappingPick | null>(null);
  const [pointedPart, setPointedPart] = useState<string | null>(null);
  const [marked, setMarked] = useState<string | null>(null);
  const [showOff, setShowOff] = useState(false);
  const [reset, setReset] = useState(0);
  const firstShowing = (mesh: string) => shown?.model.meshes.find(node => !node.lower_lod && listed?.shows[node.name]?.includes(mesh))?.name ?? null;
  const pick = (picked: MappingPick) => { setMarked(picked.kind === 'node' ? picked.name : firstShowing(picked.name)); };
  const draw = useMemo<MappingDraw>(() => {
    const own: Record<string, PartLook> = {};
    for (const mesh of yours?.metadata.meshes ?? []) own[mesh.source_name] = !listed ? 'yours' : listed.missing.includes(mesh.source_name) ? 'missing' : listed.yours.includes(mesh.source_name) ? 'yours' : 'hidden';
    const theirs: Record<string, PartLook> = {};
    if (shown) {
      const effective = effectiveMappings(shown, meshes);
      for (const node of shown.model.meshes) { const value = effective[node.name]; theirs[node.name] = value === undefined ? 'choice' : value === '@keep' ? 'kept' : value === '@disable' ? 'off' : 'hidden'; }
    }
    const light = pointed ?? (marked ? {kind: 'node' as const, name: marked} : null);
    const litNodes = light?.kind === 'node' ? [light.name] : [];
    const litMeshes = light?.kind === 'mesh' ? [light.name] : light && listed ? listed.shows[light.name] ?? [] : [];
    // The hero's own pieces kept beside your meshes are drawn as kept; a piece switched off has no look.
    const kept = Object.fromEntries((listed?.pieces ?? []).map(piece => [pieceKey(piece.node, piece.piece.id), 'kept' as PartLook]));
    // A separate part of your mesh switched off is drawn as switched off; a kept one as its mesh.
    const parts: Record<string, PartLook> = {};
    for (const [mesh, row] of Object.entries(ownParts)) for (const [id, kept] of Object.entries(row)) if (kept === false) parts[ownPartKey(mesh, id)] = 'off';
    return {yours: own, hero: theirs, pieces: kept, parts, litMeshes, litNodes, litParts: pointedPart ? [pointedPart] : []};
  }, [yours, listed, shown, meshes, pointed, marked, ownParts, pointedPart]);
  const drawnPieces = useMemo(() => new Set(scenePieces(heroScene.scene).map(piece => pieceKey(piece.node, piece.id))), [heroScene.scene]);
  const drawnNodes = useMemo(() => new Set((heroScene.scene?.metadata.meshes ?? []).flatMap(mesh => { const part = mesh as typeof mesh & {node?: string; default_hidden?: boolean}; return part.node && !part.default_hidden ? [part.node] : []; })), [heroScene.scene]);

  async function analyzeAndContinue() {
    // Current: goes on, unless a part still needs a choice (then its row is marked).
    if (report && fresh) { if (listed?.choice.length) { setMarked(listed.choice[0]); return; } next(); return; }
    const value = await analyze();
    // Goes on only when the analysis finished with nothing left to choose here.
    if (value && 'dmx' in value && !value.unresolved_meshes.length && !(value.secondary_meshes_left_out ?? []).length) next();
  }

  const model = modelEnabled(project);
  const status = analyzing ? <span className="mapping-status working">{t('Analyzing…')}</span>
    : !shown ? <span className="mapping-status attention">{t('Not analyzed yet')}</span>
    : changed ? <span className="mapping-status attention">{t('Changed since the last analysis')}</span>
    : <span className="mapping-status ok">{listed?.choice.length ? tp(listed.choice.length, {one: 'Analysis is current · {count} part needs a choice', other: 'Analysis is current · {count} parts need a choice'}) : t('Analysis is current')}</span>;
  const main = shown && model && project.dmx ? <button type="button" className={changed ? 'primary mapping-continue' : 'mapping-continue'} disabled={blocked} onClick={() => void analyzeAndContinue()}>{analyzing ? t('Analyzing…') : t('Analyze and continue')} <span aria-hidden="true">→</span></button> : null;

  // The view: your model and the hero's parts, as the game would show them with this mapping.
  // It is always drawn from the mapping; "before Analyze" only while the mapping changed since the last one.
  const viewBar = <><strong className="mapping-view-title">{t('How your model looks in game')}</strong><span className="muted mapping-view-sub">{!shown ? t('your prepared model') : changed ? t('from this mapping, before Analyze') : t('from this mapping')}</span></>;
  const viewEnd = <>
    {shown && <label className="studio-view-check"><input type="checkbox" checked={showOff} onChange={event => setShowOff(event.target.checked)}/>{t('Show switched-off parts')}</label>}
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
  // Kept nodes, plus the hero's own pieces kept beside your meshes in the "Kept" group.
  // Your shown meshes the game draws as a plain shell (no picture, no UV map): often a helper mesh.
  const shells = listed && yours ? plainShells(yours, project.materials, listed.yours) : [];
  const count = (key: keyof Omit<InGame, 'shows' | 'pieces'>) => !listed ? 0 : key === 'kept' ? listed.kept.length + listed.pieces.length : listed[key].length;
  const legend = listed && <ul className="mapping-legend" aria-label={t('What the colours mean')}>
    {GROUPS.filter(group => group.key !== 'off' || showOff).map(group => <li key={group.key}><span className={`mapping-swatch ${LOOKS[group.key]}`} aria-hidden="true"/>{t(group.label, {hero})}<span className="mapping-count">{count(group.key)}</span></li>)}
  </ul>;
  const footer = <>
    {legend}
    {yours && <p className="hint">{t('Changes show here at once when you tick a mesh or change an Action. Point at a row to light its parts; click a part to find its row. Lower detail levels are not drawn.')}</p>}
    {shown && yours && heroScene.status === 'loading' && <p className="hint" role="status">{t('Loading {hero}’s own parts…', {hero})}</p>}
    {shown && yours && heroScene.status === 'failed' && <p className="hint" role="status">{t('{hero}’s own parts could not be loaded: {reason}', {hero, reason: heroScene.message})} <button type="button" className="tertiary" disabled={busy} onClick={() => { if (heroKey) forgetScene(heroKey); setHeroWanted(true); setAttempt(value => value + 1); }}>{t('Try again')}</button></p>}
    {shown && yours && heroScene.status !== 'ready' && heroScene.status !== 'loading' && heroScene.status !== 'failed' && (kept.length > 0 || (listed?.pieces.length ?? 0) > 0) && <p className="hint">{t('{hero}’s own parts (kept, or still needing a choice) are drawn once they are loaded.', {hero})}</p>}
    {carried.length > 0 && <p className="hint">{t('Not drawn here: {parts}. {hero} shows them only while carrying them (another body-group choice).', {parts: nameList(carried), hero})}</p>}
    {notDrawn.length > 0 && <p className="hint">{t('Not drawn here: {parts}. The hero’s 3D view does not show them at first (a gun the game places by animation, or a glow layer).', {parts: nameList(notDrawn)})}</p>}
    {shells.length > 0 && <p className="hint mapping-plain-shells" role="note">{tp(shells.length, {one: 'Drawn in the game as a plain shell: {meshes}. It has no image and no UV map. If it is a helper mesh (such as a shadow or outline shell), untick it in every row that shows it.', other: 'Drawn in the game as plain shells: {meshes}. They have no image and no UV map. If one is a helper mesh (such as a shadow or outline shell), untick it in every row that shows it.'}, {meshes: nameList(shells)})}</p>}
    {piecesNotDrawn.length > 0 && <p className="hint">{t('Not drawn here: the hero’s own pieces kept beside your meshes ({pieces}). The game draws them with {hero}’s bones and materials.', {pieces: nameList(piecesNotDrawn.map(kept => kept.piece.label)), hero})}</p>}
  </>;
  const view = <StudioView title={t('How your model looks in game')} className="mapping-view" bar={viewBar} barEnd={viewEnd} footer={footer}>
    {yours ? <Suspense fallback={<p className="hint studio-view-wait">{t('Loading the 3D view…')}</p>}><div className="mapping-canvas"><MappingScene yours={yours} hero={heroScene.scene} draw={draw} showOff={showOff} reset={reset} onPick={pick}/></div></Suspense>
      : <p className="hint studio-view-wait">{project.dmx ? t('See your prepared model as the game will show it with this mapping. Nothing is loaded until you click Show my model.') : t('Prepare your model first (step 2).')}</p>}
  </StudioView>;

  // The right column.
  const point = (picked: MappingPick | null) => setPointed(picked);
  const chip = (kind: 'mesh' | 'node', name: string, extra?: ReactNode, key: string = name) => <button key={key} type="button" className={`mapping-chip ${kind === 'node' && marked === name ? 'marked' : ''}`}
    onMouseEnter={() => point({kind, name})} onMouseLeave={() => point(null)} onFocus={() => point({kind, name})} onBlur={() => point(null)}
    onClick={() => setMarked(kind === 'node' ? name : firstShowing(name))}>{name}{extra}</button>;
  const ingame = listed && shown && <section className="mapping-ingame" aria-label={t('In game')}>
    <h2>{t('In game')} <small className="muted">{t('from this mapping')}</small></h2>
    {GROUPS.filter(group => count(group.key) > 0).map(group => <div key={group.key} className={`mapping-group ${group.key}`}>
      <div className="mapping-group-head"><span className={`mapping-swatch ${LOOKS[group.key]}`} aria-hidden="true"/><strong>{t(group.label, {hero})}</strong><span className="mapping-count">{count(group.key)}</span></div>
      <div className="mapping-chips">{listed[group.key].map(name => chip(group.kind, name, group.kind === 'node' && shown.model.meshes.find(node => node.name === name)?.lower_lod ? <small className="muted"> · {t('lower detail')}</small> : undefined))}</div>
      {group.key === 'kept' && listed.pieces.length > 0 && <div className="mapping-chips" role="group" aria-label={t('The hero’s own pieces kept beside your meshes')}>{listed.pieces.map(kept => chip('node', kept.node, <small className="muted"> · {kept.piece.label}</small>, `${kept.node} ${kept.piece.id}`))}</div>}
      {group.key === 'missing' && <AddUnused report={shown} meshes={meshes} busy={busy} update={setMeshes}/>}
    </div>)}
    {!GROUPS.some(group => count(group.key) > 0) && <p className="hint">{t('Nothing to show yet.')}</p>}
  </section>;
  const apply = shown && <div className="mapping-apply">
    <button type="button" className={pending ? 'accept-all' : undefined} disabled={busy || !pending} onClick={() => setMeshes({...meshes, ...suggestion})}>{t('Apply suggested mapping')}</button>
    {pending ? <SuggestionText report={shown} meshes={meshes} strategy={project.lod_strategy} pieces={pieces}/> : <p className="hint">{t('Nothing left to suggest: every part of {hero} has a choice.', {hero})}</p>}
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
    <button type="button" disabled={busy} onClick={() => update(withDoorChoice(project, offer, choice === 'game_door' ? 'left_out' : 'game_door'))}>{choice === 'game_door' ? t('Leave the door out') : t('Show the game’s door')}</button>
    <p className="hint">{t('The door’s rows below follow this choice: Analyze sets them from it again, also after a change by hand.')}</p>
  </section>;
  const table = shown && <section className="mapping-table-section" aria-label={t('Parts of {hero}', {hero})}>
    <h2>{t('Parts of {hero}', {hero})}</h2>
    <p className="hint">{t('Map source meshes to each original render node. A render node can use several source meshes; tick every mesh it should show. Saved mappings are rechecked during preparation.')}</p>
    <MappingTable report={shown} meshes={meshes} busy={busy} update={setMeshes} point={node => point(node ? {kind: 'node', name: node} : null)} marked={marked} pieces={pieces} updatePieces={setPieces} ownParts={ownParts} updateOwnParts={setOwnParts} pointPart={setPointedPart}/>
  </section>;
  const levels = shown && <section className="mapping-levels" id="build-settings" aria-label={t('Detail levels')}>
    <h2>{t('Detail levels')}</h2>
    <SelectField label={t('LOD strategy')} value={project.lod_strategy} values={[['choose', t('Choose a strategy…')], ['reuse', t('Reuse replacement at original levels')], ['preserve', t('Preserve original lower-detail meshes')], ['single', t('Single level')], ['disable', t('Disable additional levels')], ['custom', t('Use custom mesh mappings')]]} onChange={lod_strategy => update({...project, lod_strategy: lod_strategy as Project['lod_strategy'], review_lods: false})} disabled={busy}/>
    <Check id="lod-review" label={t('I have reviewed the detail levels')} value={project.review_lods} onChange={review_lods => update({...project, review_lods})} disabled={busy}/>
    <p className="hint">{t('No simplified geometry is generated by changing this strategy. Original lower-detail meshes can restore the original appearance at a distance.')}</p>
  </section>;
  const explain = shown && <Disclosure title={t('What the suggestion does')} hint={t('Your meshes on the body, the hero’s other parts off, its gun and carried objects kept')}>
    <p className="hint">{t('Every mesh of your model goes on the hero’s main body part and its lower detail levels. The hero’s other parts are switched off, except its gun and the objects it carries, which are kept. Lower detail levels follow the detail-level strategy. A row you set is never changed: the suggestion only fills rows without a choice and adds meshes no part shows.')}</p>
    <p className="hint">{t('Some heroes carry a weapon that is part of their body mesh (a crossbow on the back, a gun in the hand). Under a part that shows your meshes, the hero’s own pieces of that part are listed: the weapons are kept beside your meshes, each with its own Keep switch, and a gun file you fitted switches off the built-in gun it stands in for.')}</p>
  </Disclosure>;
  const start = !shown && <section className="mapping-start" aria-label={t('Parts of {hero}', {hero})}>
    <h2>{t('Parts of {hero}', {hero})}</h2>
    {!model ? <><p>{t('This project keeps {hero}’s own model (extras only), so there is nothing to map.', {hero})}</p><button type="button" onClick={next}>{t('Continue to Physics & preview')} <span aria-hidden="true">→</span></button></>
      : !project.dmx ? <><p>{t('Prepare your model first (step 2). The list of {hero}’s parts comes from Analyze, which compares your prepared model with the hero’s model.', {hero})}</p>{openPreparation && <button type="button" onClick={openPreparation}>{t('Open Prepare model')}</button>}</>
      : <><p>{t('The list of {hero}’s parts and the suggested mapping come from Analyze, which compares your prepared model with the hero’s model.', {hero})}</p>
        <button type="button" className="primary" disabled={blocked} onClick={() => void analyze()}>{analyzing ? t('Analyzing…') : t('Analyze')} <span aria-hidden="true">→</span></button>
        <p className="hint">{t('Nothing runs until you click. You come back to this page after it.')}</p></>}
  </section>;

  return <div className="mapping-step">
    <PageTitle eyebrow={t('Step {step} of {total}', {step: 4, total: 6})} title={t(STEP_NAMES.meshMapping)} subtitle={t('Which of your meshes each part of {hero} shows. Physics & preview needs it before your moving parts can swing.', {hero})}
      action={<div className="mapping-title-action">{status}{main}</div>}/>
    <div className="mapping-grid">
      <div className="mapping-view-slot">{view}</div>
      <div className="mapping-side" id="mesh-mapping">
        {start}{apply}{door}{ingame}{table}{levels}{explain}
        {expert && shown && !fresh && !analyzing && <p className="hint">{t('The list and the suggestion come from the last Analyze; the In game list and the preview follow your changes at once.')}</p>}
      </div>
    </div>
  </div>;
}
