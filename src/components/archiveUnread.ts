/** For the tests: what the backend answers when the game archive chosen in Settings cannot be read, or, with another
 * `page`, a failure of the same words whose help leads there (`null`: nowhere). */
import { within } from '@testing-library/react';
import { expect } from 'vitest';

export const ARCHIVE = 'Could not read the game archive';
export const archiveUnread = (page: string | null = 'settings') => ({
  kind: 'validation', message: ARCHIVE, details: '',
  help: { cause: 'The game archive chosen in Settings is another kind of file, or it is damaged.', steps: ['Choose the pak01_dir.vpk of your Deadlock installation.'], action: page ? { label: 'Open it', page } : null },
});
/** Each failure, and whether its line has the way to Settings. */
export const FAILURES: [string, string | null, boolean][] = [['leads to Settings', 'settings', true], ['leads elsewhere', 'motion', false], ['leads nowhere', null, false]];
/** The buttons at the line, in their order: "Try again" and, where the help leads there, "Open Settings" right after it. */
export function expectBeside(place: HTMLElement, settings: boolean, again = 'Try again') {
  const button = within(place).getByRole('button', { name: again }), next = within(place).queryByRole('button', { name: 'Open Settings' });
  if (!settings) { expect(next).toBeNull(); return null; }
  expect(next).toBeInTheDocument();
  expect(button.nextElementSibling).toBe(next);
  return next!;
}
