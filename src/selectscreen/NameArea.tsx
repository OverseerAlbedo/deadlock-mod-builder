// i18n-area: selectscreen
import { showHeroReason } from './heroReasons';
import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent as ReactPointerEvent } from 'react';
import { api } from '../api';
import { useT } from '../i18n';
import type { Project } from '../models';
import { GradientSlider, wholeUnit } from '../extras/GradientSlider';
import { FIXED_SPACE, SAME_AREA, UNDER_TAGS, clampArea, nameRoom, presetOf, presets, savedNameArea, shownArea, sliderEnds, withNameArea, type AreaKey, type FullArea, type NameAreaState } from './heroNameArea';
import { ReachBadge } from '../components/ReachBadge';
import { kindBadge } from '../components/reach';

/** The reach badge of the name area ("All your mods", from the reach table); its sentence says what the
 * notice at the card's end used to say. */
const AREA_BADGE = kindBadge('name_area');

/** The answers of `api.nameAreaState`, kept for the session per hero and project (read-only, no lease). */
const states = new Map<string, NameAreaState>();
/** Forget the kept answers (tests). */
export function forgetNameAreaStates() { states.clear(); }

/** What the page knows about the hero's name area (null until the backend answers or without a hero). */
export function useNameAreaState(project: Project): NameAreaState | null {
  const hero = project.original_model;
  const key = `${hero}\n${project.id}`;
  const [state, setState] = useState<{key: string; value: NameAreaState | null}>(() => ({key, value: states.get(key) ?? null}));
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  useEffect(() => {
    if (!hero) return;
    const held = states.get(key);
    if (held) { setState({key, value: held}); return; }
    Promise.resolve().then(() => api.nameAreaState(hero, project.id)).then(
      value => { states.set(key, value); if (alive.current) setState(old => old.key === key || !old.value ? {key, value} : old); },
      () => { /* nothing shown: the area stays as saved */ });
  }, [hero, key, project.id]);
  return state.key === key ? state.value : null;
}

/** The drawing's view, in the game's layout units: wider than the widest area, high enough for the
 * tallest area raised and the lowest one under the tags. */
const VIEW = {width: 860, height: 470, base: 360};
type Mode = 'move' | 'top' | 'top-left' | 'top-right';
const MOVES: Record<string, [AreaKey, number]> = {ArrowRight: ['left', 10], ArrowLeft: ['left', -10], ArrowUp: ['bottom', 10], ArrowDown: ['bottom', -10]};
const SIZES: Record<string, [AreaKey, number]> = {ArrowRight: ['width', 10], ArrowLeft: ['width', -10], ArrowUp: ['height', 10], ArrowDown: ['height', -10]};

/** The hero's name area made larger or moved, in three layers that set the same values: the
 * ready-made areas first (one click each), the area dragged on the drawing (saved once when it is
 * let go; arrow keys move it, with Shift they size it), and at the bottom a fold closed at first with
 * a slider per value and the game's value under each. The game's limits are said where they bite:
 * moved down, the tags are drawn over the name; the same area is used before and after a match;
 * the slider ends go only as far as the game is known to show the name, the width no wider than the
 * game's space; one line says the game fits the name into that space. Nothing while the app keeps
 * the area switched off (`open: false`). `picture` is the written name picture, drawn where the game
 * draws it: the area stays centred over the tags, a move to the right is a space at the name's left
 * inside it, and the name is fitted from the bottom of what is left. */
export function NameAreaControl({project, update, disabled, picture, state}: {
  project: Project; update: (project: Project) => void; disabled: boolean; picture?: string;
  /** The page's answer when the caller already asked (else asked here). */
  state?: NameAreaState | null;
}) {
  const asked = useNameAreaState(project);
  const info = state === undefined ? asked : state;
  const t = useT();
  const [draft, setDraft] = useState<FullArea | null>(null);
  const drag = useRef<{mode: Mode; x: number; y: number; start: FullArea; scale: number; last: FullArea} | null>(null);
  const svg = useRef<SVGSVGElement>(null);
  // A slider being dragged: the area follows it and is saved once when it is let go.
  const sliding = useRef(false);
  if (!info?.open) return null;
  const game = info.game;
  const saved = savedNameArea(project);
  const area = draft ?? shownArea(saved, game);
  const settable = !info.reason && !disabled;
  const list = presets(game, info.limits);
  const chosen = presetOf(area, list);
  const save = (next: FullArea | null) => {
    const exact = next && clampArea(next, info.limits, game);
    const before = shownArea(saved, game);
    const after = exact ?? game;
    if (Object.keys(before).some(k => before[k as AreaKey] !== after[k as AreaKey])) update(withNameArea(project, exact, game));
  };
  const set = (key: AreaKey, value: number) => save({...shownArea(savedNameArea(project), game), [key]: value});

  // The drawing: the game's area dotted, yours with handles, the tags and icons under the game's place.
  // An area is centred over the tags; the name is drawn in its room, right of the move.
  const box = (a: FullArea) => ({x: VIEW.width / 2 - a.width / 2, y: VIEW.base - a.bottom - a.height, width: a.width, height: a.height});
  const mine = box(area), theirs = box(game);
  const room = nameRoom(area, game.space);
  const name = {x: mine.x + area.left, y: mine.y, width: room, height: mine.height};
  const changed = Object.keys(saved).length > 0 || draft !== null;
  const start = (mode: Mode) => (event: ReactPointerEvent<SVGElement>) => {
    if (!settable) return;
    event.preventDefault(); event.stopPropagation();
    const rect = svg.current?.getBoundingClientRect();
    const scale = rect && rect.width > 0 ? VIEW.width / rect.width : 1;
    const from = shownArea(savedNameArea(project), game);
    drag.current = {mode, x: event.clientX, y: event.clientY, start: from, scale, last: from};
    svg.current?.setPointerCapture?.(event.pointerId);
  };
  const moved = (event: ReactPointerEvent<SVGSVGElement>) => {
    const d = drag.current;
    if (!d) return;
    const dx = (event.clientX - d.x) * d.scale, dy = (event.clientY - d.y) * d.scale;
    const s = d.start;
    const next: FullArea = d.mode === 'move' ? {...s, left: s.left + dx, bottom: s.bottom - dy}
      : {...s, height: s.height - dy, width: d.mode === 'top-right' ? s.width + 2 * dx : d.mode === 'top-left' ? s.width - 2 * dx : s.width};
    d.last = clampArea(next, info.limits, game);
    setDraft(d.last);
  };
  const ended = (event: ReactPointerEvent<SVGSVGElement>) => {
    const d = drag.current;
    if (!d) return;
    moved(event);
    drag.current = null;
    setDraft(null);
    save(d.last);
  };
  const keys = (event: KeyboardEvent<HTMLDivElement>) => {
    const step = (event.shiftKey ? SIZES : MOVES)[event.key];
    if (!step || !settable) return;
    event.preventDefault();
    const [key, by] = step;
    set(key, area[key] + by);
  };
  const handle = (mode: Mode, x: number, y: number) =>
    <rect data-handle={mode} className={`ss-area-handle ${mode}`} x={x - 9} y={y - 9} width={18} height={18} rx={3} onPointerDown={start(mode)}/>;
  const tags = [0, 1, 2].map(i => <rect key={i} className="ss-area-tag" x={VIEW.width / 2 - 177 + i * 122} y={VIEW.base + 10} width={110} height={24} rx={2}/>);
  const icons = [0, 1, 2, 3].map(i => <circle key={i} className="ss-area-icon" cx={VIEW.width / 2 - 99 + i * 66} cy={VIEW.base + 74} r={22}/>);
  const label = t('Name area {width} × {height}', {width: area.width, height: area.height});
  const sliders: [AreaKey, string][] = [['height', t('Height')], ['width', t('Width')], ['bottom', t('Up or down')], ['left', t('To the right')]];
  return <div className="ss-area" data-part="name-area">
    <div className="ss-area-head">
      <h4 className="ss-name-options-title">{t('Name area')}</h4>
      {AREA_BADGE && <ReachBadge kind={AREA_BADGE}/>}
      {changed && <span className="studio-badge">{t('changed')}</span>}
    </div>
    <p className="hint">{t('Make the name area larger or move it. A larger area grows upward over the hero; the tags and ability icons stay where they are.')}</p>
    {info.reason && <p className="ss-refusal" role="status">{showHeroReason(info.reason)}</p>}
    <div className="ss-area-presets" role="radiogroup" aria-label={t('Ready-made areas')}>
      {list.map(p => <button key={p.id} type="button" role="radio" aria-checked={chosen === p.id} disabled={!settable}
        className={`ss-area-preset ${chosen === p.id ? 'selected' : ''}`} onClick={() => save(p.id === 'game' ? null : p.area)}>
        <PresetMini area={p.area} game={game}/>
        <strong>{t(p.label)}</strong>
        <small>{p.id === 'game' ? `${game.width} × ${game.height}` : t(p.what)}</small>
      </button>)}
    </div>
    <div className="ss-area-drawing" role="group" tabIndex={settable ? 0 : -1} aria-label={label} onKeyDown={keys}>
      <svg ref={svg} viewBox={`0 0 ${VIEW.width} ${VIEW.height}`} onPointerMove={moved} onPointerUp={ended} onPointerCancel={ended}>
        <g className={`ss-area-mine ${settable ? '' : 'off'}`}>
          {picture ? <image href={picture} {...name} preserveAspectRatio="xMidYMax meet"/> : <rect className="ss-area-fill" {...name}/>}
          <rect data-handle="move" className="ss-area-box" x={mine.x} y={mine.y} width={mine.width} height={mine.height} onPointerDown={start('move')}/>
          <text className="ss-area-size" x={mine.x + mine.width - 6} y={mine.y + 22} textAnchor="end">{`${area.width} × ${area.height}`}</text>
        </g>
        {changed && <g className="ss-area-game">
          <rect x={theirs.x} y={theirs.y} width={theirs.width} height={theirs.height}/>
          <text x={theirs.x + 6} y={theirs.y - 8}>{t('game’s area')}</text>
        </g>}
        {tags}{icons}
        {settable && <g>{handle('top-left', mine.x, mine.y)}{handle('top', mine.x + mine.width / 2, mine.y)}{handle('top-right', mine.x + mine.width, mine.y)}</g>}
      </svg>
    </div>
    <p className="hint">{t('Drag the top edge or a top corner of the area to make it larger; drag inside it to move the name in it. Arrow keys move by 10; with Shift they make the area larger or smaller.')}</p>
    <div className="ss-area-readout">
      <span>{t('Area {width} × {height}', {width: area.width, height: area.height})}</span>
      <span>{area.bottom < 0 ? t('{right} to the right, {down} down', {right: area.left, down: -area.bottom}) : t('{right} to the right, {up} up', {right: area.left, up: area.bottom})}</span>
      {room < area.width && <span>{t('Name up to {room} wide', {room})}</span>}
      <button type="button" className="tertiary ss-area-reset" disabled={!settable || !Object.keys(saved).length} onClick={() => save(null)}>{t('Game’s area')}</button>
    </div>
    <p className="hint">{t(FIXED_SPACE, {space: game.space})}</p>
    {area.bottom < 0 && <p className="ss-color-note" role="status">{t(UNDER_TAGS)}</p>}
    {info.other && <p className="ss-color-other">{t('{mod}’s name area shows (installed later).', {mod: info.other})}</p>}
    <details className="ss-area-fold">
      <summary>{t('Fine-tune the numbers')}</summary>
      <p className="hint">{t('Each slider ends as far as the game is known to show the name.')}</p>
      <div className="ss-area-sliders">
        {sliders.map(([key, name]) => {
          const [min, max] = sliderEnds(key, info.limits, game);
          return <div key={key} className="ss-area-slider">
            <GradientSlider label={name} value={area[key]} min={min} max={max} step={1} fine={1} unit={wholeUnit} disabled={!settable}
              track="linear-gradient(90deg, hsl(calc(var(--hue) + 4) 10% 20%), hsl(calc(var(--hue) + 4) 8% 48%))"
              onDrag={active => { sliding.current = active ? true : false; if (!active && draft) { const last = draft; setDraft(null); save(last); } }}
              onChange={value => { const next = clampArea({...area, [key]: value}, info.limits, game); if (sliding.current) setDraft(next); else { setDraft(null); save(next); } }}/>
            <small className="ss-area-game-value">{t('Game value {value}', {value: game[key]})}</small>
          </div>;
        })}
      </div>
    </details>
    <p className="hint">{t(SAME_AREA)}</p>
  </div>;
}

/** A ready-made area drawn small: the game's area dotted, the room the name has in the ready-made
 * one filled, the tags under. */
function PresetMini({area, game}: {area: FullArea; game: FullArea}) {
  const k = 0.13, w = 112, base = 50;
  const rect = (a: FullArea) => ({x: (w - a.width * k) / 2 + a.left * k, y: base - a.height * k - a.bottom * k, width: nameRoom(a) * k, height: a.height * k});
  const g = rect(game), a = rect(area);
  return <svg className="ss-area-mini" width={w} height={64} viewBox={`0 0 ${w} 64`} aria-hidden="true">
    <rect className="ss-area-mini-game" {...g}/>
    <rect className="ss-area-mini-area" {...a}/>
    {[0, 1, 2].map(i => <rect key={i} className="ss-area-mini-tag" x={w / 2 - 24 + i * 17} y={base + 3} width={14} height={4}/>)}
  </svg>;
}
