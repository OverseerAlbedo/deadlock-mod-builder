import { render } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { SETTINGS_SECTIONS } from '../components/settingsSections';
import { LanguageCard, LanguageOffer, LanguageRow } from './LanguagePicker';

// The language is chosen in the Settings section "General" (the section whose sub-line names
// Language). The hints that send a person there name that section.
const home = SETTINGS_SECTIONS.find(section => section.sub.includes('Language'));

describe('the hints that say where the language is changed', () => {
  it('finds the Settings section that holds the language', () => {
    expect(home?.id).toBe('general');
  });

  it('names that section on the first card of New-user setup', () => {
    const {container} = render(<LanguageCard choose={vi.fn()} disabled={false}/>);
    expect(container.querySelector('.lang-hint')?.textContent).toContain(`Settings → ${home?.name} → Language`);
  });

  it('names that section in the one-time offer', () => {
    const {container} = render(<LanguageOffer choose={vi.fn()} disabled={false}/>);
    const foot = container.querySelector('.lang-offer-foot')?.textContent ?? '';
    expect(foot).toContain(`Settings → ${home?.name} → Language`);
    expect(foot).not.toContain('Appearance');
  });
});

describe('the hints beside the language', () => {
  const hints = (container: HTMLElement) => [...container.querySelectorAll('.lang-hint')].map(hint => hint.textContent ?? '').join(' ');

  it('in Settings → General say the choice is saved at once, not with the Appearance preferences', () => {
    const text = hints(render(<LanguageRow choose={vi.fn()} disabled={false}/>).container);
    expect(text).toContain('saved at once');
    expect(text).not.toContain('Appearance');
  });

  it('name what stays English: the build log, Technical details and Copy for support, not the error messages', () => {
    for (const view of [<LanguageRow key="row" choose={vi.fn()} disabled={false}/>, <LanguageCard key="card" choose={vi.fn()} disabled={false}/>]) {
      const text = hints(render(view).container);
      for (const name of ['build log', 'Technical details', 'Copy for support']) expect(text).toContain(name);
      // Not "Error messages stay in English": only the first line of some of them does.
      expect(text).not.toMatch(/(^|[.:]\s*)error messages/i);
    }
  });

  it('name the kinds of names and notes that stay English, and the names never translated', () => {
    const text = hints(render(<LanguageCard choose={vi.fn()} disabled={false}/>).container);
    for (const kind of ['The first line of some error messages', 'clip, sound and object names', 'game names in the Sounds group headings and in a few notes (where else an effect is used, for example)', 'a few notes from checks and steps', 'File, bone and material names are never translated.']) expect(text).toContain(kind);
  });
});
