import { act, cleanup, render } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SETTINGS_SECTIONS } from '../components/settingsSections';
import { LanguageCard, LanguageOffer, LanguageRow } from './LanguagePicker';
import { MIRROR_KEY, setLanguage, t } from './index';

// The Chinese hints that say where the language is changed name the Settings section that holds
// it exactly as the Chinese interface shows that section.
const home = SETTINGS_SECTIONS.find(section => section.sub.includes('Language'))!;
const appearance = SETTINGS_SECTIONS.find(section => section.id === 'appearance')!;

beforeEach(async () => { await act(() => setLanguage('zh-CN')); });
afterEach(async () => { cleanup(); await act(() => setLanguage('en')); localStorage.removeItem(MIRROR_KEY); });

describe('the Chinese hints that say where the language is changed', () => {
  it('the section holding the language has its own Chinese name', () => {
    expect(t(home.name)).not.toBe(home.name);
    expect(t(home.name)).not.toBe(t(appearance.name));
  });

  it('names that section on the first card of New-user setup', () => {
    const {container} = render(<LanguageCard choose={vi.fn()} disabled={false}/>);
    const hint = container.querySelector('.lang-hint')?.textContent ?? '';
    expect(hint).toContain(`设置 → ${t(home.name)} → 语言`);
    expect(hint).not.toContain(t(appearance.name));
  });

  it('names that section in the Chinese half of the one-time offer', () => {
    const {container} = render(<LanguageOffer choose={vi.fn()} disabled={false}/>);
    const chinese = container.querySelector('.lang-offer-foot [lang]')?.textContent ?? '';
    expect(chinese).toContain(`设置 → ${t(home.name)} → 语言`);
    expect(chinese).not.toContain(t(appearance.name));
  });
});

describe('the Chinese hints beside the language', () => {
  const hints = (container: HTMLElement) => [...container.querySelectorAll('.lang-hint')].map(hint => hint.textContent ?? '').join(' ');

  it('in Settings → General do not send the reader to Appearance', () => {
    expect(hints(render(<LanguageRow choose={vi.fn()} disabled={false}/>).container)).not.toContain(t(appearance.name));
  });

  it('name what stays English with the labels the Chinese interface shows, not the error messages', () => {
    const text = hints(render(<LanguageCard choose={vi.fn()} disabled={false}/>).container);
    for (const label of ['Technical details', 'Copy for support']) expect(text).toContain(t(label));
    // Only the first line of some error messages stays English; its help is Chinese.
    expect(text).toContain('部分错误信息的第一行');
    expect(text).not.toMatch(/错误信息(?!的第一行)/);
    // This app is 应用; 程序 means other programs.
    expect(text).toContain('应用自动生成的名称');
    expect(text).not.toContain('程序');
  });
});
