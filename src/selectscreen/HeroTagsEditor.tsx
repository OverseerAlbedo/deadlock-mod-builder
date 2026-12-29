// i18n-area: selectscreen
import { useEffect, useRef, useState } from 'react';
import { api } from '../api';
import { m, t, tp, useT } from '../i18n';
import { shownHeroTag, useGameNames } from '../i18n/gameNames';
import type { Project } from '../models';
import { HeroTagsLine, refreshHeroTags } from '../build/heroTagsCheck';
import { TagColors } from './TagColors';
import { showHeroReason } from './heroReasons';
import { keptAnswers, useHeroRound } from './heroAnswers';
import { tagColorCount, withoutTagColors } from './heroTagColors';
import { ReachNotice } from '../components/ReachNotice';
import { Explain, useExplanations } from '../studio/Explanations';
import { ReachBadge } from '../components/ReachBadge';
import { kindBadge } from '../components/reach';
import { cleanTag, heroTagOf, MAX_HERO_TAGS, MAX_TAG_CHARS, savedHeroTags, withHeroTag, withHeroTagRows, withoutHeroTag, type HeroTagRow, type HeroTagsState } from '../extras/heroTags';

/** Said under the tags (the engine's rules, in words). */
export const HERO_TAG_NOTES = [
  m('The same text is written for every language of the game.'),
  m('Tag words of all your mods from this app show together, from one shared hero tags file (for the same hero, the last installed wins). A mod from elsewhere that changes hero text does not show its hero text while that file is installed.'),
  m('After a game update, build the mod again.'),
];
export const USE_GAME_TEXT = m('Use the game’s text');
/** The notice before the card is used on this PC (ReachNotice): the sentences that are true today. */
export const TAGS_NOTICE = {
  title: m('Changes here go into a file of the app’s own'),
  sentences: [
    m('Tag words and these colors are not put into this mod’s file. At every install the app writes them, with those of all your mods from this app, into one file of its own in the game’s addons folder.'),
    m('Tag words and these colors are applied by the app on this PC, for you. A mod file you give to someone else does not carry them.'),
    m('To undo: switch the rows off and install again; when no installed mod sets them, the app removes its file.'),
  ],
  accept: m('Turn on hero tags'),
  held: m('This project already has tag words or colors, so it counts as accepted: they stay, keep building and can be changed. Other projects show the notice until it is accepted on this PC.'),
  /** Expert: the game files it writes; only “(the app’s own)” changes with the language. */
  files: m('pakNN_dir.vpk (the app’s own) · resource/localization/citadel_heroes/citadel_heroes_*.txt · panorama/styles/citadel_hero_tags.vcss_c · citadel_hero_abilities.vcss_c'),
};
/** The reach badge of a tag row ("All your mods", from the reach table). */
const TAGS_BADGE = kindBadge('hero_tags');

/** The answers of `api.heroTagsState` that allow tags, kept for the session per hero (read-only, no lease). */
const states = keptAnswers<HeroTagsState>();
/** Forget the kept answers (tests). */
export function forgetHeroTagStates() { states.clear(); }

/** The question of Reset to default…, counted: what goes back to the game's. */
export function resetQuestion(tags: number, colors: number): string {
  const words = tp(tags, {one: '{count} tag word', other: '{count} tag words'});
  const shades = tp(colors, {one: '{count} color', other: '{count} colors'});
  if (tags && colors) return t('{tags} and {colors} of this project go back to the game’s.', {tags: words, colors: shades});
  return tp(tags || colors, {one: '{what} of this project goes back to the game’s.', other: '{what} of this project go back to the game’s.'}, {what: tags ? words : shades});
}
/** Says when the game shows the reset (the shared file follows at the next install). */
export const RESET_WHEN = m('After a reset, the next install of this mod makes the game show its own words and colors again.');

const SLOTS = Array.from({length: MAX_HERO_TAGS}, (_, i) => i + 1);
const same = (a: HeroTagRow[], b: HeroTagRow[]) => JSON.stringify([...a].sort((x, y) => x.slot - y.slot)) === JSON.stringify([...b].sort((x, y) => x.slot - y.slot));

/** The three tags under the hero's name: the game's text as the placeholder, a counter, "Use the
 * game's text" per tag, and Save / Cancel. Typing, Cancel and "Use the game's text" write nothing;
 * Save writes every changed tag as ONE step. The game's text and the limits come from the engine
 * (`hero_tags_state`), asked when this card first shows for a hero. */
export function HeroTagsEditor({project, update, disabled, heroName, onFocus, expert}: {
  project: Project; update: (project: Project) => void; disabled: boolean; heroName: string;
  /** Told when the card is used (the page lights its part). */onFocus?: () => void;
  /** Expert: the notice names the game files too. */expert?: boolean;
}) {
  const t = useT();
  const short = useExplanations()[0] === 'short';
  // A project that held tag words or colors when it was opened counts as accepted (decided once per
  // project, so removing its last tag does not grey the card while it is used).
  const holds = savedHeroTags(project).length + tagColorCount(project) > 0;
  const [held, setHeld] = useState(() => ({id: project.id, holds}));
  if (held.id !== project.id) setHeld({id: project.id, holds});
  // The game's tags in the interface language (as the game writes them) for the placeholders.
  useGameNames();
  const hero = project.original_model;
  const [state, setState] = useState<{hero: string; value: HeroTagsState | null; error: string}>(() => ({hero, value: states.get(hero) ?? null, error: ''}));
  const round = useHeroRound();
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  // The shared hero tags file's check (reads only), again whenever an operation ends.
  useEffect(() => { if (!disabled) void refreshHeroTags(); }, [disabled]);
  useEffect(() => {
    if (!hero) return;
    const held = states.get(hero);
    if (held) { setState({hero, value: held, error: ''}); return; }
    // Asked again for the same hero, the card stays as it is until the answer comes.
    setState(old => old.hero === hero && old.value ? old : {hero, value: null, error: ''});
    Promise.resolve().then(() => api.heroTagsState(hero)).then(
      // Only an answer that allows tags is kept: a refusal (the game's text not found, say) is asked again next time.
      value => { if (value.settable) states.set(hero, value); if (alive.current) setState(old => old.hero === hero ? {hero, value, error: ''} : old); },
      error => { if (alive.current) setState(old => old.hero === hero ? {hero, value: null, error: error && typeof error === 'object' && 'message' in error ? String(error.message) : String(error)} : old); });
  }, [hero, round]);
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
  // Reset to default…: every tag word and color of this project back to the game's, asked once, one step.
  const colorCount = tagColorCount(project);
  const canReset = !disabled && Boolean(hero) && count + colorCount > 0;
  const [asking, setAsking] = useState(false);
  if (asking && !canReset) setAsking(false);
  function resetAll() {
    update(withoutTagColors(withHeroTagRows(project, [], false)));
    setDrafts(SLOTS.map(() => null));
    setAsking(false);
  }
  return <section className="studio-card ss-section ss-tags" aria-label={t('Hero tags')} data-section="tags" onFocusCapture={onFocus} onPointerDownCapture={onFocus}>
    <div className="ss-section-head">
      <div>{(() => {
        // In Full the line under the title; in Short its "?" ends the title's line.
        const head = <h3><span className="ss-mark" aria-hidden="true">4</span>{t('Hero tags')}<span className="ss-what" aria-hidden="true">{t('the three words under it')}</span></h3>;
        const line = <p className="hint">{t('The three short words under {hero}’s name on the hero select screen.', {hero: heroName})}</p>;
        return short ? <span className="ss-head-line">{head}<Explain label={t('Hero tags')}>{line}</Explain></span> : <>{head}{line}</>;
      })()}</div>
      {/* Words and colors, as the overview row counts them (Reset to default… takes both back). */}
      {count + colorCount > 0 && <span className="studio-badge changed">{tp(count + colorCount, {one: '{count} changed', other: '{count} changed'})}</span>}
    </div>
    <ReachNotice kind="all-mods" title={TAGS_NOTICE.title} sentences={TAGS_NOTICE.sentences} accept={TAGS_NOTICE.accept}
      held={held.id === project.id && held.holds ? TAGS_NOTICE.held : null} files={expert ? t(TAGS_NOTICE.files) : undefined}>
    {!hero ? <p className="hint">{t('Choose the hero your mod replaces in Character & model first.')}</p>
      : current.error ? <p className="hint" role="status">{t('The hero’s tags could not be read here: {reason}', {reason: current.error})}</p>
      : !info ? <p className="hint" role="status">{t('Reading the hero’s tags…')}</p>
        : !settable ? <p className="ss-refusal" role="status">{showHeroReason(info.reason ?? '')}</p> : null}
    <HeroTagsLine busy={disabled} project={project.id}/>
    {/* The words on the left, their colors beside them where the card is wide. */}
    <div className="ss-tags-body"><div className="ss-tags-words">
    <div className="ss-tag-rows">
      {SLOTS.map(slot => {
        const v = value(slot), length = [...v.trim()].length, id = `ss-tag-${slot}`;
        return <div className="ss-tag-row" key={slot}>
          <label htmlFor={id}>{t('Tag {number}', {number: slot})}</label>
          {/* Field, button and badge wrap: a row too narrow for all three puts the badge under the field. */}
          <div className="ss-tag-controls">
          <div className="ss-tag-input">
            <input id={id} value={v} placeholder={shownHeroTag(info?.keys[slot - 1], info?.tags[slot - 1] ?? '')} spellCheck={false} disabled={disabled || !settable}
              aria-invalid={Boolean(errors[slot - 1])} aria-describedby={`${id}-count${errors[slot - 1] ? ` ${id}-error` : ''}`}
              onChange={event => setDraft(slot, event.target.value)}
              onKeyDown={event => { if (event.key === 'Enter') { event.preventDefault(); save(); } else if (event.key === 'Escape' && canCancel) { event.preventDefault(); event.stopPropagation(); cancel(); } }}/>
            <span id={`${id}-count`} className={`ss-tag-count ${length > max ? 'over' : ''}`}>{v.trim() ? `${length} / ${max}` : t('game’s')}</span>
          </div>
          <button type="button" className="tertiary ss-tag-reset" disabled={disabled || !settable || !v} onClick={() => setDraft(slot, '')}>{t(USE_GAME_TEXT)}</button>
          {TAGS_BADGE && <ReachBadge kind={TAGS_BADGE}/>}
          </div>
          {errors[slot - 1] && <p id={`${id}-error`} className="ss-tag-error" role="alert">{errors[slot - 1]}</p>}
        </div>;
      })}
    </div>
    <div className="ss-tag-actions">
      <button type="button" className="primary" disabled={!canSave} onClick={save}>{t('Save')}</button>
      <button type="button" disabled={!canCancel} onClick={cancel}>{t('Cancel')}</button>
      <Explain label={t('Hero tags')}><span className="hint">{t('Empty keeps the game’s text (shown faded). Nothing is written until Save.')}</span></Explain>
    </div>
    {paused && <p className="hint">{t('Some tags are paused (Extras → Pause all extras): they are not in the next build.')}</p>}
    {!settable && count > 0 && <p className="hint">{t('Your saved tags stay in the project but cannot be built now.')} <button type="button" className="tertiary" disabled={disabled} onClick={() => update(withHeroTagRows(project, [], false))}>{t('Remove the saved tags')}</button></p>}
    </div>
    <TagColors project={project} update={update} disabled={disabled}/>
    </div>
    <div className="ss-tag-reset-all">
      {asking ? <span className="ss-confirm" role="group" aria-label={t('Reset the hero tags and colors')}>
        <span>{resetQuestion(count, colorCount)}</span>
        <span className="ss-confirm-buttons">
          <button type="button" className="tertiary ss-confirm-yes" disabled={!canReset} onClick={resetAll}>{t('Reset')}</button>
          <button type="button" className="tertiary" onClick={() => setAsking(false)}>{t('Keep')}</button>
        </span>
      </span> :<button type="button" className="tertiary" disabled={!canReset} onClick={() => setAsking(true)}>{t('Reset to default…')}</button>}
      <span className="hint">{t(RESET_WHEN)}</span>
    </div>
    <ul className="ss-notes">{HERO_TAG_NOTES.map(note => <li key={note}>{t(note)}</li>)}</ul>
    </ReachNotice>
  </section>;
}
