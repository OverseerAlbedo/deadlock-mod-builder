import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { Disclosure, ErrorNotice } from './Primitives';

describe('Disclosure', () => {
  it('reads its title and hint as two words, not run together', () => {
    const { container } = render(<Disclosure title="Model orientation" hint="Optional: turn the model">x</Disclosure>);
    expect(container.querySelector('summary')!.textContent).toBe('Model orientation Optional: turn the model');
    const plain = render(<Disclosure title="Build settings">x</Disclosure>);
    expect(plain.container.querySelector('summary')!.textContent).toBe('Build settings');
  });
});

describe('ErrorNotice', () => {
  it('does not repeat "Integrity check failed:" before the title under Technical details, and copies the full text', async () => {
    const title = 'Bones Hair_0 and Hair_1 would get the same name in the compiled model.';
    const details = JSON.stringify({kind: 'validation', message: title, details: `Integrity check failed: ${title}`}, null, 2);
    const writeText = vi.fn((_text: string) => Promise.resolve());
    Object.assign(navigator, {clipboard: {writeText}});
    const { container } = render(<ErrorNotice title={title} details={details}/>);
    const shown = container.querySelector('pre')!.textContent!;
    expect(shown).not.toContain('Integrity check failed');
    expect(shown).toContain(`"details": "${title}"`);
    fireEvent.click(screen.getByRole('button', {name: 'Copy for support'}));
    await waitFor(() => expect(writeText).toHaveBeenCalledOnce());
    expect(writeText.mock.calls[0]).toEqual([`${title}\n\n${details}`]);
  });
});
