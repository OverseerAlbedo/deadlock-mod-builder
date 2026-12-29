// i18n-area: prepare
import { useId, useState, type CSSProperties, type ReactNode } from 'react';
import { m, t, tc, tp, useT } from '../i18n';
import { T } from '../i18n/T';
import { Check } from '../components/CustomizationPages';
import { roleLabel } from './mapping';
import type { PreparationOptions, Role } from './models';
import { Explain } from '../studio/Explanations';

/** The movements of Try a movement, in their order: the role each moves, its axis and angle (`null`: Rest pose). */
export const MOVEMENTS: readonly {role: Role | null; label: string; axis: Axis; degrees: number}[] = [
  {role: null, label: m('Rest pose'), axis: 'Y', degrees: 30},
  {role: 'head', label: m('Turn head'), axis: 'Y', degrees: 35},
  {role: 'upperarm_L', label: m('Left arm'), axis: 'Z', degrees: 40},
  {role: 'upperarm_R', label: m('Right arm'), axis: 'Z', degrees: -40},
  {role: 'shin_L', label: m('Left knee'), axis: 'X', degrees: -45},
  {role: 'shin_R', label: m('Right knee'), axis: 'X', degrees: -45},
];
export type Axis = 'X' | 'Y' | 'Z';
/** The legend's short words, in the order of the legend sentence. */
const LEGEND_SHORT = [m('Selected role'), m('Left'), m('Right'), m('Torso'), m('Selected weighted bone')];
/** The colours of the view's markers, in the order the legend sentence names them (selected role,
 * left, right, torso, selected weighted bone). The view inks them for its backdrop. */
export const MARKER_COLOURS = ['#ffffff', '#64d5c2', '#f4b975', '#89adff', '#ff71d7'] as const;

/** A small figure for each movement tile (the moved limb drawn in the accent). */
function Figure({index}: {index: number}) {
  const limbs = ['M15 10l-8 4', 'M15 10l8 4', 'M15 18l-4 9', 'M15 18l4 9'];
  const bent: Record<number, [number, string]> = {2: [0, 'M15 10l-6-7'], 3: [1, 'M15 10l6-7'], 4: [2, 'M15 18l-6 4l2 5'], 5: [3, 'M15 18l6 4l-2 5']};
  const moved = bent[index];
  return <svg className="mapping-figure" viewBox="0 0 30 30" width="28" height="28" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <circle cx="15" cy="5" r="3"/><path d="M15 8v10"/>
    {limbs.map((d, at) => moved?.[0] === at ? null : <path key={d} d={d}/>)}
    {moved && <path className="moved" d={moved[1]}/>}
    {index === 1 && <path className="moved" d="M19 3a5 5 0 0 1 2 5"/>}
  </svg>;
}

/** The Show column at the right edge of the Joint check view: what is drawn on the model, Reset
 * view, the colour legend and how to move the view. `lit` undefined: the open tab selects no role
 * or bone, so Show what it moves is not offered. */
export function ViewTools({markers, setMarkers, lit, setLit, wireframe, setWireframe, reset, labelled, ink}: {markers: boolean; setMarkers: (value: boolean) => void; lit?: boolean; setLit: (value: boolean) => void; wireframe: boolean; setWireframe: (value: boolean) => void; reset: () => void;
  /** Labels are shown on the model (the hint then says a label can be clicked). */labelled: boolean;
  /** The view's colour for a marker colour (its backdrop's ink). */ink: (colour: string) => string}) {
  const t = useT();
  // The legend and the hint are the view's own sentences, one entry per part.
  const legend = t('White: selected role · Green: left · Orange: right · Blue: torso · Pink: selected weighted bone').split(' · ');
  // Short words (the dot shows the colour); the whole sentence's part is the hover text and the name.
  const short = LEGEND_SHORT.map(word => t(word));
  const hint = (labelled ? t('Click a label or a marker · Drag to orbit · Scroll to zoom') : t('Click a marker · Drag to orbit · Scroll to zoom')).split(' · ');
  // In a narrow view the legend folds behind Colors (the button and the fold are drawn only there).
  const [colours, setColours] = useState(false), legendId = useId();
  return <div className="mapping-tools">
    <div className="mapping-tools-show">
      <span className="mapping-tools-label">{t('Show')}</span>
      <Check label={t('Role markers')} value={markers} onChange={setMarkers} disabled={false}/>
      {lit !== undefined && <Check label={t('Show what it moves')} value={lit} onChange={setLit} disabled={false}/>}
      <Check label={t('Wireframe')} value={wireframe} onChange={setWireframe} disabled={false}/>
      <button type="button" className="mapping-tools-reset" onClick={reset}>{t('Reset view')}</button>
    </div>
    <button type="button" className="mapping-legend-toggle" aria-expanded={colours} aria-controls={legendId} onClick={() => setColours(open => !open)}>{t('Colors')}</button>
    <span className="mapping-tools-label mapping-legend-label" aria-hidden="true">{t('Colors')}</span>
    <ul id={legendId} className={`mapping-legend${colours ? ' open' : ''}`}>{legend.map((entry, at) => <li key={entry} title={entry} aria-label={entry}><i style={{background: ink(MARKER_COLOURS[at] ?? MARKER_COLOURS[0])}} aria-hidden="true"/><span aria-hidden="true">{short[at] ?? entry}</span></li>)}</ul>
    <p className="hint mapping-tools-hint">{hint.map((line, at) => <span key={line}>{line}{at < hint.length - 1 && <span className="sr-only"> · </span>}</span>)}</p>
  </div>;
}

/** The strip over the Joint check view: what is selected in the open place and what it is matched to, then what the lit
 * bone moves. Both places name the selected role; Joint matches (no `roleLine`) adds the selected weighted bone with its
 * target on a second line, once a bone is selected. */
export function SelectionStrip({options, selected, selectedBone, roleLine, kept, lit}: {options: PreparationOptions; selected: Role; selectedBone: string; roleLine: boolean;
  /** The selected bone is kept as an independent bone. */kept: boolean; /** What is lit in the view, once it is. */lit?: {text: string; moved: boolean} | null}) {
  const t = useT();
  const source = options.source_roles?.[selected] || t('Unassigned'), destination = options.target_roles?.[selected] || t('Unassigned');
  const target = kept ? t('Kept as an independent bone') : options.mapping?.[selectedBone] || t('Needs a target');
  const anchor = kept ? undefined : options.mapping_anchors?.[selectedBone];
  return <div className="mapping-head">
    <p className="mapping-selection" title={`${roleLabel(selected)} · ${source} → ${destination}`}><strong>{roleLabel(selected)}</strong> · {source} → {destination}</p>
    {!roleLine && selectedBone && <p className="mapping-selection mapping-bone" title={`${selectedBone} → ${target}`}><T text="Selected weighted bone: <strong>{bone}</strong> → {target}" values={{bone: selectedBone, target}}/>{anchor && <>{' · '}{t('follows {anchor}, keeping its offset', {anchor})}</>}</p>}
    {lit && <p className={`mapping-lit${lit.moved ? '' : ' none'}`} role="status">{lit.text}</p>}
  </div>;
}

/** The angle's filled part, from 0° to the thumb, as shares of the thumb's travel (the track less the
 * thumb's width): where it starts and how long it is. 0° is the middle of the travel. */
export function angleFill(degrees: number, min = -80, max = 80): {start: number; width: number} {
  const at = (Math.min(max, Math.max(min, degrees)) - min) / (max - min), zero = -min / (max - min);
  return {start: Math.min(at, zero), width: Math.abs(at - zero)};
}

/** The direction the Joint check view looks from (from the model's centre toward the camera). */
export const VIEW_FROM = [.35, .2, .9] as const;
/** Shares of the view the model takes: its height (head to feet) about 82 %, its box never more than
 * 96 % of the height nor 94 % of the width (a T-pose with a gun is often wider than tall). */
const BODY_SHARE = .82, BOX_HEIGHT = .96, BOX_WIDTH = .94;
/** How far the Joint check camera stands from the model's centre: the model's box `size` (x across, y
 * up, z deep) seen from `VIEW_FROM`, a vertical field of view of `fov` degrees and the view's
 * width / height. The width is counted at the box's corners as the camera sees them (a corner nearer
 * the camera looks wider), so what the model holds out to the side (a gun) stays in the view; the
 * height keeps the box's share in its middle. */
export function frameDistance(size: {x: number; y: number; z: number}, fov: number, aspect: number): number {
  const [vx, vy, vz] = VIEW_FROM, across = Math.hypot(vx, vz), length = Math.hypot(vx, vy, vz);
  const sinA = vx / across, cosA = vz / across, sinE = vy / length, cosE = across / length;
  const tanV = Math.tan(fov * Math.PI / 360), tanH = tanV * Math.max(aspect, .01);
  // The camera's directions: towards the camera, to its right (level) and up on the screen.
  const back = [vx / length, vy / length, vz / length], right = [vz / across, 0, -vx / across];
  const dot = (a: number[], b: number[]) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  const height = size.y * cosE + (size.x * sinA + size.z * cosA) * sinE;
  let distance = Math.max(size.y * cosE / (2 * BODY_SHARE * tanV), height / (2 * BOX_HEIGHT * tanV), 1e-4);
  for (const sx of [-.5, .5]) for (const sy of [-.5, .5]) for (const sz of [-.5, .5]) {
    const corner = [sx * size.x, sy * size.y, sz * size.z];
    distance = Math.max(distance, Math.abs(dot(corner, right)) / (BOX_WIDTH * tanH) + dot(corner, back));
  }
  return distance;
}

/** What Try a movement shows of the automatic movement checks. */
export interface DockChecks { cases: {label: string; role: Role; axis: Axis; degrees: number; moved: number; finite: boolean; severeEdges: number}[]; sampledVertices: number; sampledEdges: number }

/** Try a movement, docked at the foot of the Joint check view: the six movements as tiles, Test
 * preserved joint (only with kept moving parts), the angle and the axis (only while a movement is
 * chosen), what the pose did, and the automatic movement checks with their two buttons. Every
 * control is the view's own; this only draws them. Nothing here can be used while the checks run. */
export function MovementDock({movement, choose, preserved, joint, chooseJoint, degrees, setDegrees, axis, setAxis, checking, status, checks, checkError, runChecks, probe, moveHelp, checksHelp}: {
  /** The chosen movement: a role, 'secondary' for a preserved joint, null for Rest pose. */movement: Role | 'secondary' | null;
  /** Chooses one of `MOVEMENTS` (by its index). */choose: (index: number) => void;
  /** The kept moving parts and their bones (the joints that can be bent). */preserved: {root: string; bones: string[]}[];joint: string; chooseJoint: (bone: string) => void;
  degrees: number; setDegrees: (value: number) => void; axis: Axis; setAxis: (value: Axis) => void; checking: boolean;
  /** What the shown pose did (the view's line), or nothing. */status?: ReactNode;
  checks: DockChecks | null; checkError: string; runChecks: () => void; probe: (role: Role, axis: Axis, degrees: number) => void;
  /** Optional (Short): the "?" of the movement test, at the end of Try a movement's line, and of the checks' samples, at the end of the checks' line. */
  moveHelp?: ReactNode; checksHelp?: ReactNode}) {
  const t = useT();
  const review = checks ? checks.cases.filter(c => !c.finite || c.severeEdges > 0 || c.moved === 0).length : 0;
  const fill = angleFill(degrees);
  return <div className="mapping-dock">
    <div className="mapping-dock-moves">
      <div className="mapping-dock-head"><strong>{t('Try a movement')}</strong>{status && <span className="mapping-dock-status" role="status">{status}</span>}{moveHelp}</div>
      <fieldset className="mapping-probes" aria-label={t('Mapping movement tests')} disabled={checking}>
        {MOVEMENTS.map((move, index) => <button key={move.label} type="button" className="mapping-probe" aria-pressed={move.role === null ? !movement : movement === move.role} onClick={() => choose(index)}><Figure index={index}/><span>{t(move.label)}</span></button>)}
      </fieldset>
      {(preserved.length > 0 || movement) && <div className="mapping-dock-row">
        {preserved.length > 0 && <div className="mapping-joint-pick">
          <label>{t('Test preserved joint')}<select aria-label={t('Test preserved joint')} title={joint || undefined} disabled={checking} value={joint} onChange={event => chooseJoint(event.target.value)}><option value="">{t('Choose a joint to bend…')}</option>{preserved.map(group => <optgroup key={group.root} label={group.root}>{group.bones.map(name => <option key={name} value={name}>{name}</option>)}</optgroup>)}</select></label>
          <Explain label={t('Test preserved joint')}><p className="hint">{t('Moves the selected joint and its children using the existing skin weights. Source-space diagnostic only; no physics simulation.')}</p></Explain>
        </div>}
        {movement && <div className="mapping-angle">
          <label className="mapping-scrub"><span className="mapping-scrub-top"><span>{t('Movement angle')}</span><output>{degrees}°</output></span>
            <span className="mapping-scrub-bar" style={{'--fill-start': fill.start, '--fill-width': fill.width} as CSSProperties}><span className="mapping-scrub-fill" aria-hidden="true"/><input disabled={checking} aria-label={t('Movement angle')} type="range" min={-80} max={80} step={1} value={degrees} onChange={event => setDegrees(Number(event.target.value))}/></span>
            <span className="mapping-scrub-ends" aria-hidden="true"><span>−80°</span><span>0°</span><span>80°</span></span></label>
          <div className="mapping-axis"><span aria-hidden="true">{t('Preview axis')}</span><div role="radiogroup" aria-label={t('Preview axis')}>{(['X', 'Y', 'Z'] as const).map(value => <button key={value} type="button" role="radio" aria-checked={axis === value} disabled={checking} onClick={() => setAxis(value)}>{value}</button>)}</div></div>
        </div>}
      </div>}
    </div>
    <div className="mapping-checks">
      <strong>{t('Automatic movement checks')}</strong>
      {checking ? <p role="status">{t('Checking head, torso, arms and legs…')}</p>
        : checks && <p className={`mapping-checks-sum${review ? ' review' : ''}`}><i aria-hidden="true">{review ? '!' : '✓'}</i><span>{tp(checks.cases.length, {other: '{count} poses checked · {review} need visual review.'}, {review})}{checksHelp && <span className="prep-end-mark">{'\u00a0'}{checksHelp}</span>}</span></p>}
      {checkError && <p role="alert">{t(checkError)}</p>}
      {!checking && <button type="button" onClick={runChecks}>{t('Run movement checks again')}</button>}
      {checks && <details className="mapping-checks-table"><summary>{t('Show checked movements')}</summary><div className="table-scroll"><table><thead><tr><th>{tc('pose test', 'Movement')}</th><th>{t('Moved samples')}</th><th>{t('Severe edge strain')}</th></tr></thead><tbody>{checks.cases.map((c, i) => <tr key={i}><td><button disabled={checking} onClick={() => probe(c.role, c.axis, c.degrees)}>{t(c.label)}</button></td><td>{c.moved.toLocaleString()}</td><td>{c.finite ? c.severeEdges.toLocaleString() : t('Non-finite geometry')}</td></tr>)}</tbody></table></div></details>}
    </div>
  </div>;
}

/** The line under the dock about the checks' samples (shown once they ran). */
export function checksSampleLine(checks: DockChecks): string {
  return t('{vertices} vertex samples and {edges} edge samples per pose. Severe strain means over 4× extension or below 0.1× rest length. These checks flag likely distortion; they do not test collisions, final bind conversion or game physics.', {vertices: checks.sampledVertices.toLocaleString(), edges: checks.sampledEdges.toLocaleString()});
}
