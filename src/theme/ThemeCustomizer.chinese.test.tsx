import { act, cleanup, render } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { ThemeChooser } from './ThemeCustomizer';
import { MIRROR_KEY, setLanguage } from '../i18n';

// The note under the theme effects: two sentences, the first in bold, joined as `sentences` joins them.
const note = (active: string) => {
  render(<ThemeChooser active={active} customs={[]} disabled={false} onChoose={vi.fn()} onEdit={vi.fn()} onDelete={vi.fn()} onCustomize={vi.fn()}
    effects={{choices: {effect: true, strength: 'quiet', motion: true, gradient: true}, save: vi.fn()}}/>);
  return document.querySelector('.theme-effects-note') as HTMLElement;
};

describe('Theme effects note', () => {
  afterEach(async () => { cleanup(); await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); });
  it('keeps the space between the sentences in English', () => {
    expect(note('violet').textContent).toContain('gradient. This theme');
  });
  it('joins the sentences with no space after the full stop in Chinese, for a theme with effects and one without', async () => {
    await act(() => setLanguage('zh-CN'));
    const withEffects = note('indigo-hour');
    expect(withEffects.textContent).toContain('渐变。内置主题');
    expect(withEffects.querySelector('strong')).toHaveTextContent('3D 视图从不显示效果或渐变。');
    cleanup();
    expect(note('violet').textContent).toContain('渐变。此主题');
  });
});
