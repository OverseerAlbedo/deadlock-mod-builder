// i18n-area: selectscreen
import { showHeroReason } from './heroReasons';
import { useEffect, useRef, useState } from 'react';
import { api } from '../api';
import { useT } from '../i18n';
import type { Project } from '../models';
import { ColorPicker } from '../extras/ColorPicker';
import { cssColor, parseHex, toHex } from '../extras/colorMath';
import { LOW_CONTRAST, TAG_COLOR_KEYS, TAG_COLOR_LABELS, UNKNOWN_GAME, lowContrast, savedTagColors, withTagColor, type HeroColorsState, type TagColorKey } from './heroTagColors';
import { ReachBadge } from '../components/ReachBadge';
import { kindBadge } from '../components/reach';

/** The reach badge of a colour row ("All your mods", from the reach table); its sentence says what
 * the one notice under the colours used to say. */
const COLORS_BADGE = kindBadge('hero_colors');

/** The answers of `api.heroColorsState`, kept for the session per hero and project (read-only, no lease). */
const states = new Map<string, HeroColorsState>();
/** Forget the kept answers (tests). */
export function forgetHeroColorStates() { states.clear(); }

/** The colours of the hero's tags and ability icons (variant A, inside the tags part): a row per
 * colour with the game's and yours side by side, the app's picker under the row (one at a time),
 * Game color, a plain notice when the words may be hard to read, the other installed mod whose
 * colours show, and the one notice for words and colours. Nothing while the app keeps the colours
 * switched off (`open: false`). */
export function TagColors({project, update, disabled}: {project: Project; update: (project: Project) => void; disabled: boolean}) {
  const t = useT();
  const hero = project.original_model;
  const key = `${hero}\n${project.id}`;
  const [state, setState] = useState<{key: string; value: HeroColorsState | null}>(() => ({key, value: states.get(key) ?? null}));
  const [open, setOpen] = useState<TagColorKey | ''>('');
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  useEffect(() => {
    if (!hero) return;
    const held = states.get(key);
    if (held) { setState({key, value: held}); return; }
    Promise.resolve().then(() => api.heroColorsState(hero, project.id)).then(
      value => { states.set(key, value); if (alive.current) setState(old => old.key === key || !old.value ? {key, value} : old); },
      () => { /* nothing shown: the colours stay as saved */ });
  }, [hero, key, project.id]);
  const info = state.key === key ? state.value : null;
  if (!info?.open) return null;
  const saved = savedTagColors(project);
  const settable = !info.reason && !disabled;
  return <div className="ss-colors" data-part="colors">
    <h4 className="ss-colors-head">{t('Colors')}</h4>
    {info.reason && <p className="ss-refusal" role="status">{showHeroReason(info.reason)}</p>}
    <div className="ss-color-rows">
      {TAG_COLOR_KEYS.map(k => {
        const game = parseHex(info.game[k] ?? '');
        const mine = parseHex(saved[k] ?? '');
        const shown = mine ?? game ?? UNKNOWN_GAME;
        const label = TAG_COLOR_LABELS[k];
        return <div key={k} className="ss-color-wrap">
          <div className={`ss-color-row ${open === k ? 'open' : ''}`}>
            <span className="ss-color-label">{t(label)}</span>
            {/* The swatch keeps its hex inside; a row too narrow for all of it puts the badge under the swatch. */}
            <div className="ss-color-controls">
            <button type="button" className="ss-color-swatch" aria-expanded={open === k} aria-label={t(label)} disabled={!settable}
              onClick={() => setOpen(open === k ? '' : k)}>
              <span className="ss-chip game" style={{background: cssColor(game ?? UNKNOWN_GAME)}}/>
              <span className="ss-chip" style={{background: cssColor(shown)}}/>
              <span className="mono ss-color-hex">{saved[k] ?? info.game[k] ?? '—'}</span>
              <span className="ss-color-caret" aria-hidden="true">{open === k ? '▴' : '▾'}</span>
            </button>
            <span className={`ss-color-state ${mine ? 'changed' : ''}`}>{mine ? t('Yours') : t('the game’s')}</span>
            <button type="button" className="tertiary ss-color-reset" disabled={!mine || disabled} onClick={() => { update(withTagColor(project, k, null)); }}>{t('Game color')}</button>
            {COLORS_BADGE && <ReachBadge kind={COLORS_BADGE}/>}
            </div>
          </div>
          {open === k && settable && <div className="ss-color-picker">
            <ColorPicker label={label} value={shown} original={game ?? UNKNOWN_GAME} originalLabel={t('Game')} changed={Boolean(mine)} disabled={disabled} quick={false} square
              onChange={color => update(withTagColor(project, k, toHex(color)))} onReset={() => update(withTagColor(project, k, null))}/>
          </div>}
        </div>;
      })}
    </div>
    {lowContrast(saved, info.game) && <p className="ss-color-note" role="status">{t(LOW_CONTRAST)}</p>}
    {info.other && <p className="ss-color-other">{t('{mod}’s colors show (installed later).', {mod: info.other})}</p>}
  </div>;
}
