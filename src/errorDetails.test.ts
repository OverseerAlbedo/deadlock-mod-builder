import { describe, expect, it } from 'vitest';
import { withoutIntegrityHead } from './errorDetails';

const error = (message: string, details: string) => JSON.stringify({kind: 'validation', message, details, help: {cause: 'c', steps: [], action: null}}, null, 2);

describe('withoutIntegrityHead', () => {
  it('drops the words when the details only repeat the title after them', () => {
    const title = 'The file C:\\Models\\a "b".fbx is too long';
    const shown = withoutIntegrityHead(error(title, `Integrity check failed: ${title}`), title);
    expect(shown).not.toContain('Integrity check failed');
    expect(JSON.parse(shown).details).toBe(title);
  });
  it('keeps everything after the title', () => {
    const title = '2 moving parts do not hang from one of the hero\'s bones';
    const shown = withoutIntegrityHead(error(title, `Integrity check failed: ${title}\nHair_02 (hangs from Hair_01)`), title);
    expect(JSON.parse(shown).details).toBe(`${title}\nHair_02 (hangs from Hair_01)`);
  });
  it('leaves details that do not repeat the title alone', () => {
    const text = error('Compiler stopped', 'Integrity check failed: line 7: unknown material');
    expect(withoutIntegrityHead(text, 'Compiler stopped')).toBe(text);
    expect(withoutIntegrityHead('plain words', 'plain')).toBe('plain words');
  });
  it('drops the words at the head of a plain text that repeats the title', () => {
    expect(withoutIntegrityHead('Integrity check failed: Bones overlap. More.', 'Bones overlap.')).toBe('Bones overlap. More.');
  });
  it('drops the words at the head of a reason without a title', () => {
    expect(withoutIntegrityHead('Integrity check failed: The game format cannot be replaced.')).toBe('The game format cannot be replaced.');
    expect(withoutIntegrityHead('The game format cannot be replaced.')).toBe('The game format cannot be replaced.');
  });
});
