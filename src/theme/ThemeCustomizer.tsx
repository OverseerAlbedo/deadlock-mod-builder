// i18n-area: settings
/** Settings → Appearance: the theme chooser (built in, new and yours) and the theme
 * editor: three base colors (or every token under Advanced), a color picker
 * with a hex field for each, and a live preview of the whole interface. */
import { useMemo, useState, type ReactNode } from 'react';
import { BrandMark } from '../components/BrandMark';
import { Switch } from '../components/Switch';
import { isHex } from './colors';
import { BUILT_IN_THEMES, TOKEN_KEYS, tokensAreLight, allThemes, themeStops, deriveTokens, iconOf, newPresetId, themeById, tokensStyle, tokensToMap, type BaseColors, type Theme, type ThemeIcon, type ThemePreset, type ThemeTokens } from './themes';
import { m, mc, tc, tp, useT } from '../i18n';
import { BACKDROP_THEMES, STRENGTHS, hasBackdrop, type BackdropChoices, type Strength } from './backdrop';
import { useReducedMotion } from './reducedMotion';
import type { ViewBackdrop } from './viewLook';
import type { Settings } from '../models';
import { T } from '../i18n/T';
import { sentences } from '../build/words';
import { Explain, useExplanations } from '../studio/Explanations';

/** A theme's name as shown: a built-in theme's name is translated, a custom theme's is the user's own.
 * The English name stays the value everywhere else (ids, the name check, saved presets). */
export function shownThemeName(theme: Pick<Theme, 'name' | 'custom'>): string {
  return theme.custom ? theme.name : tc('theme name', theme.name);
}

/** A theme's five colours as a left-to-right gradient (drawn plain, without the theme's effect). */
export const themeGradient = (theme: Theme) => `linear-gradient(90deg, ${themeStops(theme).map((stop, index) => `${stop} ${index * 25}%`).join(', ')})`;
const ICON_NAMES: Record<ThemeIcon, string> = {original: mc('theme name', 'Grey D'), violet: mc('theme name', 'Violet D'), mint: mc('theme name', 'Mint D')};
const Sun = () => <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden="true"><circle cx="8" cy="8" r="3"/><path d="M8 1.5v1.8M8 12.7v1.8M1.5 8h1.8M12.7 8h1.8M3.4 3.4l1.3 1.3M11.3 11.3l1.3 1.3M3.4 12.6l1.3-1.3M11.3 4.7l1.3-1.3"/></svg>;
const Moon = () => <svg width="12" height="12" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden="true"><path d="M13 9.5A5.5 5.5 0 0 1 6.5 3a5.5 5.5 0 1 0 6.5 6.5Z"/></svg>;
type Filter = 'all' | 'dark' | 'light' | 'yours';
const FILTERS: [Filter, string][] = [['all', m('All')], ['dark', m('Dark')], ['light', m('Light')], ['yours', m('Yours')]];

/** The current theme: its gradient, name, description, and whether it is light or dark. */
function CurrentTheme({theme}: {theme: Theme}) {
  const t = useT();
  return <div className="theme-now">
    <span className="theme-now-strip" style={{background: themeGradient(theme)}} aria-hidden="true"/>
    <div className="theme-now-meta">
      <span className="studio-eyebrow">{t('Current theme')}</span>
      <strong>{shownThemeName(theme)}</strong>
      <span className="hint">{t(theme.description)}</span>
      <span className="theme-now-chips"><span className="theme-chip">{theme.light ? t('Light') : t('Dark')}</span><span className="theme-chip">{t('Window icon: {icon}', {icon: tc('theme name', ICON_NAMES[theme.icon])})}</span>{BACKDROP_THEMES[theme.id] && <span className="theme-chip">{t(BACKDROP_THEMES[theme.id].short)}</span>}</span>
    </div>
  </div>;
}

/** The saved choices of the layer behind the pages and how to save one at once. */
export type ThemeEffectValues = Pick<Settings, 'theme_effect' | 'theme_effect_strength' | 'theme_effect_motion' | 'theme_gradient' | 'view_backdrop'>;
/** `view` is the 3D views' backdrop as saved (`''` follows the theme). */
export interface ThemeEffectControls { choices: BackdropChoices; view?: ViewBackdrop; save: (values: ThemeEffectValues) => void }
// Read in their own context: “Clear” is a strength here (clearly visible), not “clear a list”.
const STRENGTH_NAMES: Record<Strength, string> = {quiet: mc('effect strength', 'Quiet'), medium: mc('effect strength', 'Medium'), clear: mc('effect strength', 'Clear')};
const VIEW_BACKDROPS: [ViewBackdrop, string][] = [['', m('Follow the theme')], ['dark', m('Always dark')], ['light', m('Always light')]];

/** The theme's pattern (with its strength and slow motion) and its gradient behind the pages, saved
 * at once. Without saved settings yet the controls wait, greyed out. */
function ThemeEffects({theme, controls, disabled}: {theme: Theme; controls?: ThemeEffectControls; disabled: boolean}) {
  const t = useT();
  const reduced = useReducedMotion();
  const choices = controls?.choices, off = disabled || !controls, save = (values: ThemeEffectValues) => controls?.save(values);
  const pattern = BACKDROP_THEMES[theme.id];
  // Two sentences, the first in bold: `sentences` gives the gap between them (none in Chinese).
  const views = t('3D views never show the effect or the gradient.');
  const rest = sentences(views, hasBackdrop(theme) ? t('Built-in themes and your own themes have none: the switches keep your choice for the themes that have them.') : t('This theme has no effect and no gradient: the switches keep your choice for the new themes, which have them.')).slice(views.length);
  return <div className="theme-effects" role="group" aria-label={t('Theme effects')}>
    <div className="settings-row theme-effects-row"><div>
      <Switch label={t('Effect')} value={Boolean(choices?.effect)} onChange={value => save({theme_effect: value})} disabled={off}/>
      <Explain label={t('Effect')}><p className="hint">{pattern ? t('The theme’s pattern, drawn faintly behind the pages: {pattern}.', {pattern: t(pattern.short).toLowerCase()}) : t('The pattern of the new themes: lines, dots or grain.')}</p></Explain>
    </div><span className="segmented theme-effect-strength" role="radiogroup" aria-label={t('Strength')}>{STRENGTHS.map(value => <button key={value} type="button" role="radio" aria-checked={choices?.strength === value} disabled={off || !choices?.effect} onClick={() => save({theme_effect_strength: value})}>{tc('effect strength', STRENGTH_NAMES[value])}</button>)}</span></div>
    <div className="settings-row"><div>
      <Switch label={t('Let the effect move slowly')} value={Boolean(choices?.motion) && !reduced} onChange={value => save({theme_effect_motion: value})} disabled={off || !choices?.effect || reduced}/>
      {reduced
        ? <p className="hint">{t('Windows asks for less motion (Animation effects is off), so the effect stands still. Turn Animation effects on in Windows to let it move.')}</p>
        : <Explain label={t('Let the effect move slowly')}><p className="hint">{t('A slow drift. It stops while a build runs and while the window is hidden.')}</p></Explain>}
    </div></div>
    <div className="settings-row"><div>
      <Switch label={t('Gradient behind the page')} value={Boolean(choices?.gradient)} onChange={value => save({theme_gradient: value})} disabled={off}/>
      <Explain label={t('Gradient behind the page')}><p className="hint">{t('The theme’s gradient faintly behind the pages.')}</p></Explain>
    </div></div>
    <p className="theme-effects-note"><span aria-hidden="true">ⓘ </span><strong>{views}</strong>{rest}</p>
  </div>;
}

/** The 3D views' backdrop (follow the theme, always dark, always light), saved at once. */
function ViewBackdropRow({controls, disabled}: {controls?: ThemeEffectControls; disabled: boolean}) {
  const t = useT();
  const off = disabled || !controls, save = (values: ThemeEffectValues) => controls?.save(values);
  return <div className="theme-effects theme-view-backdrop-row">
    <div className="settings-row theme-effects-row"><div>
      <strong>{t('3D view backdrop')}</strong>
      <Explain label={t('3D view backdrop')}><p className="hint">{t('Follow the theme shows the 3D views dark in a dark theme and light in a light one. The Light backdrop button in each 3D view switches every view at once.')}</p></Explain>
    </div><span className="segmented theme-view-backdrop" role="radiogroup" aria-label={t('3D view backdrop')}>{VIEW_BACKDROPS.map(([value, label]) => <button key={value || 'theme'} type="button" role="radio" aria-checked={(controls?.view ?? '') === value} disabled={off} onClick={() => save({view_backdrop: value})}>{t(label)}</button>)}</span></div>
  </div>;
}

/** Settings → Appearance: the current theme, a filter (All, Dark, Light, Yours) with a search,
 * and the theme cards in groups (built in, new, yours); custom cards can be edited or deleted. */
export function ThemeChooser({active, customs, disabled, onChoose, onEdit, onDelete, onCustomize, effects, columns = false, aside, foot}: {active: string; customs: ThemePreset[]; disabled: boolean; onChoose: (id: string) => void; onEdit: (preset: ThemePreset) => void; onDelete: (id: string) => void; onCustomize: () => void; effects?: ThemeEffectControls;
  /** Two columns (Settings' studio page): the current theme, its effects, the 3D view backdrop and `aside` at the left, the gallery and `foot` at the right. */
  columns?: boolean; aside?: ReactNode; foot?: ReactNode}) {
  const t = useT();
  // Short: the gallery's explanation is a "?" that ends the gallery's toolbar line (never a line of its own).
  const shortFoot = useExplanations()[0] === 'short';
  const [filter, setFilter] = useState<Filter>('all');
  const [query, setQuery] = useState('');
  const themes = allThemes(customs);
  const counts: Record<Filter, number> = {all: themes.length, dark: themes.filter(theme => !theme.light).length, light: themes.filter(theme => theme.light).length, yours: themes.filter(theme => theme.custom).length};
  const words = query.trim().toLowerCase();
  const shown = themes.filter(theme => (filter === 'all' || (filter === 'dark' && !theme.light) || (filter === 'light' && theme.light) || (filter === 'yours' && theme.custom))
    && (!words || shownThemeName(theme).toLowerCase().includes(words) || theme.name.toLowerCase().includes(words)));
  const card = (theme: Theme) => {
    const chosen = theme.id === active;
    return <div key={theme.id} role="listitem" className={`theme-card ${chosen ? 'active' : ''}`}>
      <button type="button" className="theme-card-pick" disabled={disabled} aria-pressed={chosen} aria-label={t('{name} theme', {name: shownThemeName(theme)})} onClick={() => onChoose(theme.id)}>
        <span className="theme-card-strip" style={{background: themeGradient(theme)}} aria-hidden="true">
          {theme.number !== undefined && <span className="theme-card-number">{String(theme.number).padStart(2, '0')}</span>}
          {chosen && <span className="theme-card-check">✓</span>}
        </span>
        <span className="theme-card-foot"><span className="theme-card-name">{shownThemeName(theme)}</span><span className="theme-card-mode">{theme.light ? <><Sun/>{t('Light')}</> : <><Moon/>{t('Dark')}</>}</span></span>
      </button>
      {theme.custom && <span className="theme-card-tools"><button type="button" className="tertiary" disabled={disabled} aria-label={t('Edit {name}', {name: theme.name})} onClick={() => onEdit(customs.find(c => c.id === theme.id)!)}>{t('Edit')}</button><button type="button" className="tertiary" disabled={disabled} aria-label={t('Delete {name}', {name: theme.name})} onClick={() => onDelete(theme.id)}>{t('Delete')}</button></span>}
    </div>;
  };
  const customize = <button type="button" className="theme-card theme-card-new" disabled={disabled} onClick={onCustomize}>{t('+ Customize…')}</button>;
  // Group names are read in their own context: “New” is a new theme here, not “create new”.
  const groups: [string, Theme[]][] = [[mc('theme group', 'Built in'), shown.filter(theme => !theme.custom && theme.number === undefined)], [mc('theme group', 'New'), shown.filter(theme => theme.number !== undefined)], [mc('theme group', 'Yours'), shown.filter(theme => theme.custom)]];
  const side = <>
    <CurrentTheme theme={themeById(active, customs)}/>
    <ThemeEffects theme={themeById(active, customs)} controls={effects} disabled={disabled}/>
    <ViewBackdropRow controls={effects} disabled={disabled}/>
    {aside}
  </>;
  const gallery = <>
    <div className="theme-chooser-tools">
      <span className="segmented theme-filter" role="radiogroup" aria-label={t('Show')}>{FILTERS.map(([id, label]) => <button key={id} type="button" role="radio" aria-checked={filter === id} onClick={() => setFilter(id)}>{t(label)} <span className="muted">{counts[id]}</span></button>)}</span>
      <input type="search" className="theme-search" value={query} placeholder={t('Search themes')} aria-label={t('Search themes')} onChange={event => setQuery(event.target.value)}/>
      <span className="muted theme-chooser-count" role="status">{tp(counts.all, {other: '{shown} of {count} themes'}, {shown: shown.length})}</span>{shortFoot && foot}
    </div>
    {filter === 'all' && !words
      ? groups.filter(([, items]) => items.length > 0).map(([label, items], index, list) => <div key={label} className="theme-group">
          <div className="theme-group-label" id={`theme-group-${index}`}>{t('{group} · {count}', {group: tc('theme group', label), count: items.length})}</div>
          <div className="theme-cards" role="list" aria-labelledby={`theme-group-${index}`}>{items.map(card)}{index === list.length - 1 && customize}</div>
        </div>)
      : <div className="theme-cards" role="list" aria-label={t('Themes')}>{shown.map(card)}{customize}</div>}
    {!shown.length && <p className="hint">{t('No theme matches.')}</p>}
    {!shortFoot && foot}
  </>;
  return columns
    ? <div className="theme-chooser theme-chooser-columns"><div className="theme-chooser-side">{side}</div><div className="theme-chooser-gallery">{gallery}</div></div>
    : <div className="theme-chooser">{side}{gallery}</div>;
}

/** A color: the picker and the hex code side by side; the hex applies once it is valid. */
function ColorField({label, value, onChange, disabled}: {label: string; value: string; onChange: (hex: string) => void; disabled: boolean}) {
  const t = useT();
  const [text, setText] = useState(value);
  const [last, setLast] = useState(value);
  if (last !== value) { setLast(value); setText(value); }
  const valid = isHex(text);
  return <label className="color-field">
    <span>{label}</span>
    <input type="color" value={isHex(value) ? value : '#000000'} disabled={disabled} aria-label={t('{label} picker', {label})} onChange={event => { setText(event.target.value); onChange(event.target.value); }}/>
    <input type="text" value={text} disabled={disabled} className={valid ? '' : 'invalid'} aria-label={t('{label} hex', {label})} spellCheck={false} maxLength={7}
      onChange={event => { const next = event.target.value.trim(); setText(next); if (isHex(next)) onChange(next.toLowerCase()); }}
      onBlur={() => { if (!valid) setText(value); }}/>
  </label>;
}

const GROUPS: [string, (keyof ThemeTokens)[]][] = [
  [m('Surfaces'), ['background', 'surface', 'surfaceSecondary', 'elevated', 'selected', 'hover', 'studioCard']],
  [m('Borders'), ['border', 'borderSubtle', 'studioBorder']],
  [m('Text'), ['text', 'secondary', 'muted']],
  [m('Chrome'), ['sidebarBg', 'topbarBg']],
  [m('Buttons'), ['primaryBg', 'primaryText', 'primaryHover', 'focus']],
  [m('Accent'), ['accent', 'accentStrong', 'accentText', 'accentDim', 'accentSoft', 'accentSoftBorder', 'accentPanel', 'accentPanelBorder', 'accentSelected', 'accentSelectedBorder', 'accentSelectedText', 'accentOutline']],
];
const TOKEN_LABELS: Partial<Record<keyof ThemeTokens, string>> = {
  background: m('Page background'), surface: m('Surface'), surfaceSecondary: m('Surface 2'), elevated: m('Raised'), selected: m('Selected'), hover: m('Hover'), studioCard: m('Card'),
  border: m('Border'), borderSubtle: m('Border, subtle'), studioBorder: m('Card border'), text: m('Text color'), secondary: m('Secondary text'), muted: m('Muted text'),
  sidebarBg: m('Sidebar'), topbarBg: m('Top bar'), primaryBg: m('Primary button'), primaryText: m('Primary button text'), primaryHover: m('Primary button hover'), focus: m('Focus ring'),
  accent: m('Accent color'), accentStrong: m('Accent, strong'), accentText: m('Text on accent'), accentDim: m('Accent, dim'), accentSoft: m('Accent surface'), accentSoftBorder: m('Accent surface border'),
  accentPanel: m('Accent panel'), accentPanelBorder: m('Accent panel border'), accentSelected: m('Pressed'), accentSelectedBorder: m('Pressed border'), accentSelectedText: m('Pressed text'), accentOutline: m('Outline'),
};

/** What every token looks like, drawn with the editor's current tokens only. */
export function ThemePreview({tokens, icon}: {tokens: ThemeTokens; icon: ThemeIcon}) {
  const t = useT();
  return <div className="theme-preview" style={tokensStyle(tokens)} aria-label={t('Theme preview')}>
    <div className="theme-preview-sidebar">
      <div className="brand"><span className="brand-mark" aria-hidden="true"><BrandMark theme={icon} light={tokensAreLight(tokens)}/></span><div>Deadlock<span>Mod Builder</span></div></div>
      <button type="button" className="nav-item nav-step nav-done" tabIndex={-1}><span className="nav-step-number">✓</span>{t('Character & model')}</button>
      <button type="button" className="nav-item nav-step selected" tabIndex={-1}><span className="nav-step-number">2</span>{t('Prepare model')}</button>
      <button type="button" className="nav-item nav-step" tabIndex={-1}><span className="nav-step-number">3</span>{t('Appearance')}</button>
    </div>
    <div className="theme-preview-page studio-workspace">
      <header className="page-title"><div><span className="studio-eyebrow">{t('Step {step} of {total}',{step:2,total:6})}</span><h1>{t('Prepare model')}</h1><p>{t("Your model is fitted to the hero's skeleton.")}</p></div></header>
      <div className="theme-preview-row"><button type="button" className="primary" tabIndex={-1}>{t('Primary')}</button><button type="button" tabIndex={-1}>{t('Default')}</button><button type="button" className="tertiary" tabIndex={-1}>{t('Tertiary')}</button><span className="prep-workspace"><span className="prep-badge">{t('Badge')}</span></span><span className="segmented" role="presentation"><button type="button" aria-checked="true" role="radio" tabIndex={-1}>{t('Still')}</button><button type="button" aria-checked="false" role="radio" tabIndex={-1}>{t('Movement')}</button></span></div>
      <div className="theme-preview-card"><div className="section-heading"><h2>{t('Your model')}</h2><span className="muted">BLEND · GLB</span></div><div className="theme-preview-row"><span className="prep-workspace"><button type="button" className="prep-primary" tabIndex={-1}>{t('Prepare automatically')}</button></span><button type="button" tabIndex={-1}>{t('Load and check only')}</button></div><label className="checkbox checkbox-line"><input type="checkbox" defaultChecked readOnly tabIndex={-1}/> {t("Keep the hero's cloth")}</label><p className="hint"><T text="Secondary text looks like this; muted text like <muted>this</muted>." tags={{muted: chunk => <span className="muted">{chunk}</span>}}/></p></div>
      <div className="theme-preview-row"><span className="build-completed">{t('Completed')}</span><span className="prep-workspace"><span className="prep-matched" style={{margin: 0, padding: '4px 10px'}}>✓ {t('Matched')}</span></span><span className="capability-notice" style={{margin: 0, padding: '4px 10px'}}>{t('Warning')}</span><span className="statusbar-progress" style={{flex: '1 1 120px', height: 6, background: 'var(--elevated)', borderRadius: 3, overflow: 'hidden'}}><span className="statusbar-progress-fill" style={{display: 'block', width: '60%'}}/></span></div>
    </div>
  </div>;
}

/** The editor: start from any theme, set the three base colors (or any token
 * under Advanced), pick the window icon, name it and save it as a preset. */
export function ThemeCustomizer({start, editing, customs, disabled, onSave, onCancel}: {start: Theme; editing?: ThemePreset; customs: ThemePreset[]; disabled: boolean; onSave: (preset: ThemePreset) => void; onCancel: () => void}) {
  const t = useT();
  const seed = editing ? themeById(editing.id, customs) : start;
  const [base, setBase] = useState<BaseColors>(seed.base ?? {accent: seed.tokens.accent, background: seed.tokens.background, text: seed.tokens.text});
  const [overrides, setOverrides] = useState<Partial<ThemeTokens>>(() => {
    // A built-in theme keeps its hand-tuned tokens until a base color changes; an
    // edited custom theme keeps whatever its tokens differ from the derivation.
    if (!seed.custom) return {...seed.tokens};
    const derived = deriveTokens(seed.base ?? {accent: seed.tokens.accent, background: seed.tokens.background, text: seed.tokens.text});
    return Object.fromEntries(TOKEN_KEYS.filter(key => String(seed.tokens[key]) !== String(derived[key])).map(key => [key, seed.tokens[key]])) as Partial<ThemeTokens>;
  });
  // The suggested name is saved as it stands, so it stays English whatever the interface language.
  const [name, setName] = useState(editing?.name ?? (seed.custom ? seed.name : `My ${seed.name}`));
  const [icon, setIcon] = useState<ThemeIcon>(seed.icon);
  const [advanced, setAdvanced] = useState(false);
  const tokens = useMemo(() => ({...deriveTokens(base), ...overrides}), [base, overrides]);
  const setBaseColor = (key: keyof BaseColors, hex: string) => {
    setBase(current => ({...current, [key]: hex}));
    // A changed base color re-derives everything that was not set by hand under Advanced.
    setOverrides(current => { const kept = {...current}; for (const k of TOKEN_KEYS) if (!(handSet.has(k))) delete kept[k]; return kept; });
  };
  const [handSet] = useState(() => new Set<keyof ThemeTokens>());
  const setToken = (key: keyof ThemeTokens, value: string) => { handSet.add(key); setOverrides(current => ({...current, [key]: key === 'hue' ? Number(value) : value})); };
  const names = new Set(allThemes(customs).filter(theme => theme.id !== editing?.id).map(theme => theme.name.toLowerCase()));
  const trimmed = name.trim();
  const nameProblem = !trimmed ? t('Give the theme a name.') : names.has(trimmed.toLowerCase()) ? t('A theme with this name exists.') : trimmed.length > 40 ? t('Up to 40 characters.') : '';
  const save = () => onSave({id: editing?.id ?? newPresetId(), name: trimmed, icon, base: {accent: base.accent, background: base.background, text: base.text}, tokens: tokensToMap(tokens)});
  return <div className="theme-editor" role="region" aria-label={t('Theme editor')}>
    <div className="theme-editor-head">
      <strong>{editing ? t('Editing {name}', {name: editing.name}) : t('New theme from {name}', {name: shownThemeName(seed)})}</strong>
      <label className="theme-editor-name">{t('Name')} <input type="text" value={name} maxLength={40} disabled={disabled} aria-label={t('Theme name')} onChange={event => setName(event.target.value)}/></label>
      <button type="button" className="primary" disabled={disabled || Boolean(nameProblem)} onClick={save}>{editing ? t('Save changes') : t('Save as preset')}</button>
      <button type="button" disabled={disabled} onClick={onCancel}>{t('Cancel')}</button>
      {nameProblem && <span className="muted">{nameProblem}</span>}
    </div>
    <div className="theme-editor-body">
      <div className="theme-editor-fields">
        <h3>{t('Colors')}</h3>
        <ColorField label={t('Accent')} value={base.accent} disabled={disabled} onChange={hex => setBaseColor('accent', hex)}/>
        <ColorField label={t('Background')} value={base.background} disabled={disabled} onChange={hex => setBaseColor('background', hex)}/>
        <ColorField label={t('Text')} value={base.text} disabled={disabled} onChange={hex => setBaseColor('text', hex)}/>
        <p className="hint">{t('Surfaces, borders, buttons and the accent shades follow these three. Success stays green and errors red.')}</p>
        <h3>{t('Window icon')}</h3>
        <div className="theme-icon-choice" role="radiogroup" aria-label={t('Window icon')}>{BUILT_IN_THEMES.map(option => <label key={option.id} className="checkbox"><input type="radio" name="theme-icon" value={option.icon} checked={icon === option.icon} disabled={disabled} onChange={() => setIcon(option.icon)}/>{option.name === 'Original' ? tc('theme name', 'Grey D') : tc('theme name', option.name)}</label>)}</div>
        <details className="technical" open={advanced} onToggle={event => setAdvanced((event.target as HTMLDetailsElement).open)}><summary>{t('Advanced: every color')}</summary>
          {GROUPS.map(([group, keys]) => <div key={group}><h3>{t(group)}</h3>{keys.map(key => <ColorField key={key} label={t(TOKEN_LABELS[key] ?? key)} value={String(tokens[key])} disabled={disabled} onChange={hex => setToken(key, hex)}/>)}</div>)}
          <h3>{t('Tint')}</h3>
          <label className="color-field"><span>{t('Hue of the grey shades')}</span><input type="range" min={0} max={360} value={tokens.hue} disabled={disabled} aria-label={t('Hue of the grey shades')} onChange={event => setToken('hue', event.target.value)}/><output>{tokens.hue}°</output></label>
        </details>
      </div>
      <ThemePreview tokens={tokens} icon={iconOf(icon)}/>
    </div>
  </div>;
}
