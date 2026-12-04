import { act, cleanup, render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { StudioBarMenuButton } from './StudioBarMenu';
import { MIRROR_KEY, setLanguage } from '../i18n';

// A bar menu button whose label is a value reads "what it is" first; in Chinese the two are
// joined by the full-width colon, in English by ": ".
afterEach(async () => { cleanup(); await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); });
const button = () => render(<StudioBarMenuButton base="b" id="tint" open={false} onToggle={vi.fn()} label="Original" hiddenLabel="Tint"/>);

describe('a bar menu button with a hidden label', () => {
  it('joins the hidden label and the label with a full-width colon in Chinese', async () => {
    await act(() => setLanguage('zh-CN'));
    button();
    expect(screen.getByRole('button', {name: 'Tint：Original'}).textContent).toBe('Tint：Original▾');
  });

  it('keeps ": " in English', () => {
    button();
    expect(screen.getByRole('button').textContent).toBe('Tint: Original▾');
  });
});
