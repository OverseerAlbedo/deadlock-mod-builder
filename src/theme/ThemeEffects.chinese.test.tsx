import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ThemeChooser } from './ThemeCustomizer';
import { MIRROR_KEY, setLanguage } from '../i18n';

// The strength of a theme's effect reads as a strength in Chinese: "Clear" here means clearly
// visible, not "clear a list"; the saved value stays the English id.
beforeEach(async () => { await act(() => setLanguage('zh-CN')); });
afterEach(async () => { cleanup(); await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); });

describe('Theme effects in Chinese', () => {
  it('names the three strengths as strengths and saves the English value', () => {
    const save = vi.fn();
    render(<ThemeChooser active="indigo-hour" customs={[]} disabled={false} onChoose={vi.fn()} onEdit={vi.fn()} onDelete={vi.fn()} onCustomize={vi.fn()} effects={{choices: {effect: true, strength: 'quiet', motion: true, gradient: true}, save}}/>);
    const strength = screen.getByRole('radiogroup', {name: '强度'});
    expect(within(strength).getAllByRole('radio').map(radio => radio.textContent)).toEqual(['淡', '中', '明显']);
    fireEvent.click(within(strength).getByRole('radio', {name: '明显'}));
    expect(save).toHaveBeenLastCalledWith({theme_effect_strength: 'clear'});
  });
});
