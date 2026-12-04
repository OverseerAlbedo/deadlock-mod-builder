/** The error as the backend sent it, without the translations it carries beside the English
 * (troubleshooting.rs): what Technical details shows and Copy for support copies stays English. */
export function withoutTranslations(error: unknown): unknown {
  if (typeof error !== 'object' || error === null || Array.isArray(error) || !('translations' in error)) return error;
  const { translations: _translations, ...rest } = error as Record<string, unknown>;
  return rest;
}

/** The words a backend check puts in front of its message (`CoreError::Integrity` in
 * deadlock-core `error.rs`). The title of the error no longer carries them. */
const INTEGRITY_HEAD = 'Integrity check failed: ';

/** `text` as it is drawn, without "Integrity check failed: " at its head. With a `title`, only
 * when what follows repeats the title, at the head of the text or of the "details" value of a
 * backend error written out as JSON (Technical details); without one (a reason shown on its own),
 * always. The copied and saved text keeps the words. */
export function withoutIntegrityHead(text: string, title?: string): string {
  if (title === undefined) return text.replace(/^Integrity check failed:\s*/, '');
  if (!title) return text;
  if (text.startsWith(INTEGRITY_HEAD + title)) return text.slice(INTEGRITY_HEAD.length);
  const escaped = JSON.stringify(title).slice(1, -1);
  return text.replace(`"details": "${INTEGRITY_HEAD}${escaped}`, () => `"details": "${escaped}`);
}
