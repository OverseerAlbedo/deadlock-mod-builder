// i18n-area: selectscreen
import { useEffect, useRef, useState } from 'react';
import { api } from '../api';
import { m, tp, useT } from '../i18n';
import type { Project } from '../models';
import { cleanTag, heroTagOf, MAX_HERO_TAGS, MAX_TAG_CHARS, savedHeroTags, withHeroTag, withHeroTagRows, withoutHeroTag, type HeroTagRow, type HeroTagsState } from '../extras/heroTags';

/** Said under the tags (the engine's rules, in words). */
export const HERO_TAG_NOTES = [
  m('The same text is written for every language of the game.'),
  m('Another mod that changes hero text may not combine with this one: the game uses only one of them.'),
  m('After a game update, build the mod again.'),
];
export const USE_GAME_TEXT = m('Use the game’s text');

/** The answers of `api.heroTagsState` that allow tags, kept for the session per hero (read-only, no lease). */
const states = new Map<string, HeroTagsState>();
/** Forget the kept answers (tests). */
export function forgetHeroTagStates() { states.clear(); }

const SLOTS = Array.from({length: MAX_HERO_TAGS}, (_, i) => i + 1);
const same = (a: HeroTagRow[], b: HeroTagRow[]) => JSON.stringify([...a].sort((x, y) => x.slot - y.slot)) === JSON.stringify([...b].sort((x, y) => x.slot - y.slot));

/** The three tags under the hero's name: the game's text as the placeholder, a counter, "Use the
 * game's text" per tag, and Save / Cancel. Typing, Cancel and "Use the game's text" write nothing;
 * Save writes every changed tag as ONE step. The game's text and the limits come from the engine
 * (`hero_tags_state`), asked when this card first shows for a hero. */
export function HeroTagsEditor({project, update, disabled, heroName, onFocus}: {
  project: Project; update: (project: Project) => void; disabled: boolean; heroName: string;
  /** Told when the card is used (the page lights its part). */onFocus?: () => void;
}) {
  const t = useT();
  const hero = project.original_model;
  const [state, setState] = useState<{hero: string; value: HeroTagsState | null; error: string}>(() => ({hero, value: states.get(hero) ?? null, error: ''}));
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  useEffect(() => {
    if (!hero) return;
    const held = states.get(hero);
    if (held) { setState({hero, value: held, error: ''}); return; }
    setState({hero, value: null, error: ''});
    Promise.resolve().then(() => api.heroTagsState(hero)).then(
      // Only an answer that allows tags is kept: a refusal (the game's text not found, say) is asked again next time.
      value => { if (value.settable) states.set(hero, value); if (alive.current) setState(old => old.hero === hero ? {hero, value, error: ''} : old); },
      error => { if (alive.current) setState(old => old.hero === hero ? {hero, value: null, error: error && typeof error === 'object' && 'message' in error ? String(error.message) : String(error)} : old); });
  }, [hero]);
  const current = state.hero === hero ? state : {hero, value: null, error: ''};
  const info = current.value;
  const saved = savedHeroTags(project);
  // The unsaved drafts (null: the field shows the saved text). An outside change of the saved rows
  // (an undo, a redo, Pause all) drops the drafts.
  const [drafts, setDrafts] = useState<(string | null)[]>(() => SLOTS.map(() => null));
  const savedKey = JSON.stringify(saved);
  const [base, setBase] = useState(savedKey);
  if (base !== savedKey) { setBase(savedKey); setDrafts(SLOTS.map(() => null)); }
  const max = info?.max_tag_chars ?? MAX_TAG_CHARS;
  const value = (slot: number) => drafts[slot - 1] ?? heroTagOf(saved, slot)?.text ?? '';
  const settable = Boolean(info?.settable);
  const errors = SLOTS.map(slot => { const v = value(slot); if (!v.trim()) return ''; const clean = cleanTag(v); return 'error' in clean ? clean.error : ''; });
  // The rows Save would write.
  let next: HeroTagRow[] = saved;
  for (const slot of SLOTS) {
    const v = value(slot).trim();
    if (!v) next = withoutHeroTag(next, slot);
    else if (v !== heroTagOf(next, slot)?.text) next = withHeroTag(next, slot, v).rows;
  }
  const changed = !same(next, saved);
  const canSave = settable && !disabled && changed && errors.every(e => !e);
  const canCancel = drafts.some((d, i) => d !== null && d !== (heroTagOf(saved, i + 1)?.text ?? ''));
  const setDraft = (slot: number, text: string) => { setDrafts(old => old.map((d, i) => i === slot - 1 ? text : d)); };
  const cancel = () => { setDrafts(SLOTS.map(() => null)); };
  function save() {
    if (!canSave) return;
    update(withHeroTagRows(project, next, next.length > 0));
    setDrafts(SLOTS.map(() => null));
  }
  const count = saved.length;
  const paused = saved.some(r => r.enabled === false);
  return <section className="studio-card ss-section ss-tags" aria-label={t('Hero tags')} data-section="tags" onFocusCapture={onFocus} onPointerDownCapture={onFocus}>
    <div className="ss-section-head">
      <div><h3><span className="ss-mark" aria-hidden="true">4</span>{t('Hero tags')}</h3><p className="hint">{t('The three short words under {hero}’s name on the hero select screen.', {hero: heroName})}</p></div>
      {count > 0 && <span className="studio-badge changed">{tp(count, {one: '{count} changed', other: '{count} changed'})}</span>}
    </div>
    {!hero ? <p className="hint">{t('Choose the hero your mod replaces in Character & model first.')}</p>
      : current.error ? <p className="hint" role="status">{t('The hero’s tags could not be read here: {reason}', {reason: current.error})}</p>
      : !info ? <p className="hint" role="status">{t('Reading the hero’s tags…')}</p>
        : !settable ? <p className="ss-refusal" role="status">{info.reason ?? ''}</p> : null}
    <div className="ss-tag-rows">
      {SLOTS.map(slot => {
        const v = value(slot), length = [...v.trim()].length, id = `ss-tag-${slot}`;
        return <div className="ss-tag-row" key={slot}>
          <label htmlFor={id}>{t('Tag {number}', {number: slot})}</label>
          <div className="ss-tag-input">
            <input id={id} value={v} placeholder={info?.tags[slot - 1] ?? ''} spellCheck={false} disabled={disabled || !settable}
              aria-invalid={Boolean(errors[slot - 1])} aria-describedby={`${id}-count${errors[slot - 1] ? ` ${id}-error` : ''}`}
              onChange={event => setDraft(slot, event.target.value)}
              onKeyDown={event => { if (event.key === 'Enter') { event.preventDefault(); save(); } else if (event.key === 'Escape' && canCancel) { event.preventDefault(); event.stopPropagation(); cancel(); } }}/>
            <span id={`${id}-count`} className={`ss-tag-count ${length > max ? 'over' : ''}`}>{v.trim() ? `${length} / ${max}` : t('game’s')}</span>
          </div>
          <button type="button" className="tertiary ss-tag-reset" disabled={disabled || !settable || !v} onClick={() => setDraft(slot, '')}>{t(USE_GAME_TEXT)}</button>
          {errors[slot - 1] && <p id={`${id}-error`} className="ss-tag-error" role="alert">{errors[slot - 1]}</p>}
        </div>;
      })}
    </div>
    <div className="ss-tag-actions">
      <button type="button" className="primary" disabled={!canSave} onClick={save}>{t('Save')}</button>
      <button type="button" disabled={!canCancel} onClick={cancel}>{t('Cancel')}</button>
      <span className="hint">{t('Empty keeps the game’s text (shown faded). Nothing is written until Save.')}</span>
    </div>
    {paused && <p className="hint">{t('Some tags are paused (Extras → Pause all extras): they are not in the next build.')}</p>}
    {!settable && count > 0 && <p className="hint">{t('Your saved tags stay in the project but cannot be built now.')} <button type="button" className="tertiary" disabled={disabled} onClick={() => update(withHeroTagRows(project, [], false))}>{t('Remove the saved tags')}</button></p>}
    <ul className="ss-notes">{HERO_TAG_NOTES.map(note => <li key={note}>{t(note)}</li>)}</ul>
  </section>;
}
