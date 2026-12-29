// i18n-area: motion
import { useState } from 'react';
import { useT } from '../i18n';
import { useSavedDraft } from './savedDraft';
import { MAX_TAKEN_START, type MenuPlace } from './takenTypes';

/** The strip of an animation that plays on a menu screen at its own speed (layout A): a bar for the
 * whole animation, the game's own length marked on it, the held moment on the same bar, and a
 * slider that scrubs the player to a second of the animation. Under it, what the game cannot do at
 * the clip's places, in the page's own words. Nothing here writes the project. */
export function MenuStrip({ length, game, held, repeats, hero, places, scrub }: {
  /** The animation's length (seconds). */length: number;
  /** The game's own clip's length (seconds). */game: number;
  /** The held moment (seconds), or null. */held: number | null;
  /** The row plays in a loop: where the hero is hovered the build makes the game repeat it. */repeats?: boolean;
  hero: string; places: readonly MenuPlace[];
  scrub?: (seconds: number) => void;
}) {
  const t = useT();
  const [at, setAt] = useState(0);
  const whole = Math.max(length, game, 0.001);
  const left = (seconds: number) => `${Math.min(100, Math.max(0, seconds / whole * 100))}%`;
  const limits = [
    // A held moment is every frame of the clip, so that moment is what stays.
    ...(places.includes('hover') ? [held !== null
      ? t('While the hero is hovered the game holds the pose at {at} s: it never loops there.', { at: held.toFixed(2) })
      : repeats ? t('While the hero is hovered it plays again and again. For that the mod carries a copy of this hero’s menu file from the game: if a game update changes that file, build the mod again.')
        : t('While the hero is hovered the game plays it once and keeps the last pose: it never loops there.')] : []),
    ...(places.includes('click') ? [t('At the pick it plays once, then the game’s own animation goes on.')] : []),
    ...(places.includes('shop') ? [t('The shop repeats the animation by itself, so playing once cannot be promised there.')] : []),
    t('In a match nothing plays longer or shorter: there the game moves on when an animation ends.'),
  ];
  return <div className="menu-strip">
    <div className="menu-strip-bar" aria-hidden="true">
      <span className="menu-strip-part" style={{ width: left(length) }}/>
      <span className="menu-strip-game" style={{ left: left(game) }}/>
      {held !== null && <span className="menu-strip-held" style={{ left: left(held) }}/>}
    </div>
    <input type="range" aria-label={t('Where in the animation (seconds)')} min={0} max={length} step={0.01} value={at}
      onChange={event => { const seconds = Number(event.target.value); setAt(seconds); scrub?.(seconds); }}/>
    <div className="menu-strip-scale mono">
      <span>{t('{value} s', { value: at.toFixed(2) })}</span>
      <span>{t('{hero}’s own ends at {at} s', { hero, at: game.toFixed(2) })}</span>
      <span>{t('{value} s', { value: length.toFixed(2) })}</span>
    </div>
    <ul className="menu-strip-limits hint">{limits.map(line => <li key={line}>{line}</li>)}</ul>
  </div>;
}

/** The moment held, in seconds into the animation: the slider moves freely and is written once,
 * when it is let go; never past the last whole millisecond inside the animation (a moment past
 * its end is refused). Off until the animation's length (`length`) is known. */
export function MomentField({ value, length, disabled, commit }: { value: number; length: number | null; disabled: boolean; commit: (value: number) => void }) {
  const t = useT();
  const [draft, setDraft] = useSavedDraft(value, saved => saved);
  const top = length !== null ? Math.min(MAX_TAKEN_START, Math.floor(length * 1000) / 1000) : null;
  const done = () => { if (Math.abs(draft - value) >= 0.0005) commit(Number(draft.toFixed(3))); };
  return <label className="taken-start taken-moment">
    <span>{t('The moment')}</span>
    <input type="range" aria-label={t('The moment held (seconds)')} min={0} max={top ?? Math.max(value, 1)} step={0.01} value={draft} disabled={disabled || length === null}
      onChange={event => setDraft(Number(event.target.value))} onPointerUp={done} onKeyUp={done} onBlur={done}/>
    <span className="mono">{length !== null ? t('{at} s of {length} s', { at: draft.toFixed(2), length: length.toFixed(2) }) : t('{value} s', { value: draft.toFixed(2) })}</span>
  </label>;
}
