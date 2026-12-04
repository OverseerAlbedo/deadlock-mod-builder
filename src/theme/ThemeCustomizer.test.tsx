import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { ThemeChooser, ThemeCustomizer } from './ThemeCustomizer';
import { THEMES, deriveTokens, presetToTheme, type ThemePreset } from './themes';

const mine: ThemePreset = {id: 'custom-1', name: 'Mine', icon: 'violet', base: {accent: '#ff00aa', background: '#101010', text: '#ffffff'}, tokens: {...Object.fromEntries(Object.entries(deriveTokens({accent: '#ff00aa', background: '#101010', text: '#ffffff'})).map(([k, v]) => [k, String(v)]))}};

const chooser = (props: Partial<Parameters<typeof ThemeChooser>[0]> = {}) => render(<ThemeChooser active="violet" customs={[]} disabled={false} onChoose={vi.fn()} onEdit={vi.fn()} onDelete={vi.fn()} onCustomize={vi.fn()} {...props}/>);
const cards = () => screen.queryAllByRole('button', {name: / theme$/});
const show = (name: RegExp) => fireEvent.click(screen.getByRole('radio', {name}));

describe('Theme chooser', () => {
  it('shows the current theme, then the cards in groups: built in, new, yours', () => {
    chooser({active: 'kelp-forest', customs: [mine]});
    expect(screen.getByText('Current theme').parentElement).toHaveTextContent('Kelp forest');
    expect(screen.getByRole('list', {name: 'Built in · 3'}).querySelectorAll('[role=listitem]')).toHaveLength(3);
    expect(screen.getByRole('list', {name: 'New · 20'}).querySelectorAll('[role=listitem]')).toHaveLength(20);
    expect(screen.getByRole('list', {name: 'Yours · 1'}).querySelectorAll('[role=listitem]')).toHaveLength(1);
    expect(screen.getByRole('button', {name: 'Kelp forest theme'})).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', {name: '+ Customize…'})).toBeInTheDocument();
  });
  it('filters by Dark and Light: sixteen dark and seven light themes', () => {
    chooser();
    expect(screen.getByRole('radio', {name: 'All 23'})).toHaveAttribute('aria-checked', 'true');
    show(/^Dark/);
    expect(screen.getByRole('radio', {name: 'Dark 16'})).toHaveAttribute('aria-checked', 'true');
    expect(cards()).toHaveLength(16);
    show(/^Light/);
    expect(screen.getByRole('radio', {name: 'Light 7'})).toHaveAttribute('aria-checked', 'true');
    expect(cards()).toHaveLength(7);
    show(/^Yours/);
    expect(cards()).toHaveLength(0);
  });
  it('finds themes by name', () => {
    chooser();
    fireEvent.change(screen.getByRole('searchbox', {name: 'Search themes'}), {target: {value: 'dusk'}});
    expect(cards().map(card => card.getAttribute('aria-label'))).toEqual(['Kyoto dusk theme', 'Lantern dusk theme']);
    expect(screen.getByText('2 of 23 themes')).toBeInTheDocument();
    fireEvent.change(screen.getByRole('searchbox', {name: 'Search themes'}), {target: {value: 'no such theme'}});
    expect(screen.getByText('No theme matches.')).toBeInTheDocument();
  });
  it('shows Effect with its strength, slow motion and Gradient behind the page, between the current theme and the filter, and saves each at once', () => {
    const save = vi.fn(), onChoose = vi.fn();
    chooser({active: 'indigo-hour', onChoose, effects: {choices: {effect: true, strength: 'quiet', motion: true, gradient: true}, save}});
    const panel = screen.getByRole('group', {name: 'Theme effects'});
    const effect = within(panel).getByRole('switch', {name: 'Effect'}), motion = within(panel).getByRole('switch', {name: 'Let the effect move slowly'}), gradient = within(panel).getByRole('switch', {name: 'Gradient behind the page'});
    for (const control of [effect, motion, gradient]) { expect(control).toBeChecked(); expect(control).toBeEnabled(); }
    const strength = within(panel).getByRole('radiogroup', {name: 'Strength'});
    expect(within(strength).getByRole('radio', {name: 'Quiet'})).toHaveAttribute('aria-checked', 'true');
    fireEvent.click(within(strength).getByRole('radio', {name: 'Clear'}));
    expect(save).toHaveBeenLastCalledWith({theme_effect_strength: 'clear'});
    fireEvent.click(effect); expect(save).toHaveBeenLastCalledWith({theme_effect: false});
    fireEvent.click(motion); expect(save).toHaveBeenLastCalledWith({theme_effect_motion: false});
    fireEvent.click(gradient); expect(save).toHaveBeenLastCalledWith({theme_gradient: false});
    expect(within(panel).getByText('The theme’s pattern, drawn faintly behind the pages: fine diagonal lines.')).toBeInTheDocument();
    expect(within(panel).getByText('3D views never show the effect or the gradient.')).toBeInTheDocument();
    expect(screen.queryByText('Effects and the gradient behind the page come in a later version.')).toBeNull();
    expect(screen.getByText('Current theme').parentElement).toHaveTextContent('Fine diagonal lines');
    expect(onChoose).not.toHaveBeenCalled();
    // Between the current theme and the filter.
    const current = screen.getByText('Current theme'), filter = screen.getByRole('radiogroup', {name: 'Show'});
    expect(current.compareDocumentPosition(panel) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(panel.compareDocumentPosition(filter) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
  it('greys the strength and the motion out while the effect is off', () => {
    chooser({active: 'indigo-hour', effects: {choices: {effect: false, strength: 'medium', motion: true, gradient: false}, save: vi.fn()}});
    const panel = screen.getByRole('group', {name: 'Theme effects'});
    expect(within(panel).getByRole('switch', {name: 'Effect'})).not.toBeChecked();
    for (const radio of within(panel).getAllByRole('radio')) expect(radio).toBeDisabled();
    expect(within(panel).getByRole('switch', {name: 'Let the effect move slowly'})).toBeDisabled();
    expect(within(panel).getByRole('switch', {name: 'Gradient behind the page'})).not.toBeChecked();
  });
  it('keeps the effect still when Windows asks for less motion, and says so', () => {
    const matchMedia = vi.fn((query: string) => ({matches: query.includes('reduce'), addEventListener: vi.fn(), removeEventListener: vi.fn()}));
    vi.stubGlobal('matchMedia', matchMedia);
    try {
      chooser({active: 'indigo-hour', effects: {choices: {effect: true, strength: 'quiet', motion: true, gradient: true}, save: vi.fn()}});
      const motion = screen.getByRole('switch', {name: 'Let the effect move slowly'});
      expect(motion).toBeDisabled();
      expect(motion).not.toBeChecked();
      expect(screen.getByText(/Windows asks for less motion/)).toBeInTheDocument();
    } finally { vi.unstubAllGlobals(); }
  });
  it('says which themes have no effect when a built-in theme is chosen', () => {
    chooser({active: 'violet', effects: {choices: {effect: true, strength: 'quiet', motion: true, gradient: true}, save: vi.fn()}});
    const panel = screen.getByRole('group', {name: 'Theme effects'});
    expect(within(panel).getByText(/This theme has no effect and no gradient/)).toBeInTheDocument();
    expect(within(panel).getByRole('switch', {name: 'Effect'})).toBeEnabled();
  });
  it('chooses the 3D views\' backdrop: follow the theme, dark or light, saved at once', () => {
    const save = vi.fn();
    chooser({active: 'original', effects: {choices: {effect: true, strength: 'quiet', motion: true, gradient: true}, view: '', save}});
    const backdrop = screen.getByRole('radiogroup', {name: '3D view backdrop'});
    expect(within(backdrop).getByRole('radio', {name: 'Follow the theme'})).toHaveAttribute('aria-checked', 'true');
    fireEvent.click(within(backdrop).getByRole('radio', {name: 'Always light'}));
    expect(save).toHaveBeenLastCalledWith({view_backdrop: 'light'});
    fireEvent.click(within(backdrop).getByRole('radio', {name: 'Follow the theme'}));
    expect(save).toHaveBeenLastCalledWith({view_backdrop: ''});
  });
  it('waits with the controls until the settings are read', () => {
    chooser({active: 'indigo-hour'});
    for (const control of within(screen.getByRole('group', {name: 'Theme effects'})).getAllByRole('switch')) expect(control).toBeDisabled();
  });
  it('chooses a theme by its card', () => {
    const onChoose = vi.fn();
    chooser({onChoose});
    fireEvent.click(screen.getByRole('button', {name: 'Kelp forest theme'}));
    expect(onChoose).toHaveBeenCalledWith('kelp-forest');
  });
  it('lists the built-in themes and the custom ones, which alone can be edited or deleted', () => {
    const onChoose = vi.fn(), onDelete = vi.fn(), onEdit = vi.fn();
    render(<ThemeChooser active="violet" customs={[mine]} disabled={false} onChoose={onChoose} onEdit={onEdit} onDelete={onDelete} onCustomize={() => undefined}/>);
    expect(screen.getAllByRole('button', {name: /^Edit /})).toHaveLength(1);
    expect(screen.getAllByRole('button', {name: /^Delete /})).toHaveLength(1);
    expect(within(screen.getByRole('list', {name: 'Yours · 1'})).getByRole('button', {name: 'Edit Mine'})).toBeInTheDocument();
    expect(screen.getByRole('button', {name: 'Violet D theme'})).toHaveAttribute('aria-pressed', 'true');
    expect(screen.queryByRole('button', {name: 'Delete Original'})).toBeNull();
    fireEvent.click(screen.getByRole('button', {name: 'Delete Mine'}));
    expect(onDelete).toHaveBeenCalledWith('custom-1');
    fireEvent.click(screen.getByRole('button', {name: 'Edit Mine'}));
    expect(onEdit).toHaveBeenCalledWith(mine);
    fireEvent.click(screen.getByRole('button', {name: 'Mint D theme'}));
    expect(onChoose).toHaveBeenCalledWith('mint');
  });
});

describe('Theme customizer', () => {
  it('derives the preview from the three base colors, accepts hex codes and saves a named preset', () => {
    const onSave = vi.fn();
    render(<ThemeCustomizer start={THEMES[0]} customs={[]} disabled={false} onSave={onSave} onCancel={() => undefined}/>);
    const preview = screen.getByLabelText('Theme preview');
    expect(preview.style.getPropertyValue('--accent')).toBe('#9fe4c5');
    // A hex typed into the field applies once it is complete and valid.
    const hex = screen.getByLabelText('Accent hex');
    fireEvent.change(hex, {target: {value: '#ff00'}});
    expect(preview.style.getPropertyValue('--accent')).toBe('#9fe4c5');
    fireEvent.change(hex, {target: {value: '#FF00AA'}});
    expect(preview.style.getPropertyValue('--accent')).toBe('#ff00aa');
    expect(preview.style.getPropertyValue('--primary-bg')).toBe('#ff00aa');
    // The picker works the same way.
    fireEvent.change(screen.getByLabelText('Background picker'), {target: {value: '#101010'}});
    expect(preview.style.getPropertyValue('--background')).toBe('#101010');
    expect(preview.style.getPropertyValue('--surface')).not.toBe('#101010');
    // Names must be unique and present.
    const save = screen.getByRole('button', {name: 'Save as preset'});
    fireEvent.change(screen.getByLabelText('Theme name'), {target: {value: 'Original'}});
    expect(save).toBeDisabled();
    fireEvent.change(screen.getByLabelText('Theme name'), {target: {value: 'Neon'}});
    // The window icon stays one of the three Ds.
    expect(within(screen.getByRole('radiogroup', {name: 'Window icon'})).getAllByRole('radio')).toHaveLength(3);
    fireEvent.click(screen.getByLabelText('Mint D'));
    fireEvent.click(save);
    expect(onSave).toHaveBeenCalledTimes(1);
    const preset = onSave.mock.calls[0][0] as ThemePreset;
    expect(preset.name).toBe('Neon');
    expect(preset.icon).toBe('mint');
    expect(preset.tokens.accent).toBe('#ff00aa');
    expect(preset.tokens.background).toBe('#101010');
    expect(preset.base).toEqual({accent: '#ff00aa', background: '#101010', text: '#f1f3f5'});
    // Saved presets come back as complete themes.
    const theme = presetToTheme(preset);
    expect(theme.custom).toBe(true);
    expect(theme.tokens.accent).toBe('#ff00aa');
    expect(theme.tokens.hue).toBe(320);
  });
  it('keeps a hand-set advanced color when a base color changes', () => {
    const onSave = vi.fn();
    render(<ThemeCustomizer start={THEMES[1]} customs={[]} disabled={false} onSave={onSave} onCancel={() => undefined}/>);
    const preview = screen.getByLabelText('Theme preview');
    fireEvent.change(screen.getByLabelText('Primary button hex'), {target: {value: '#123456'}});
    fireEvent.change(screen.getByLabelText('Accent hex'), {target: {value: '#00ff88'}});
    expect(preview.style.getPropertyValue('--accent')).toBe('#00ff88');
    expect(preview.style.getPropertyValue('--primary-bg')).toBe('#123456');
  });
});
