import { readFileSync } from 'node:fs';
import { act, cleanup, render } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { setLanguage } from '../i18n';
import { eventItems, type AppEvent } from './Notifications';
import { preparedEvent } from './preparedEvent';

const file = 'C:\\work\\first\\report.json';
// The sentences as Rust writes them, their `{}` filled in: a copy's, and that of a project given another hero.
const rust = [...readFileSync('src-tauri/crates/deadlock-preparation/src/service.rs', 'utf8').matchAll(/"(The material choices and Physics & preview settings [^"]*)"/g)].map(found => found[1].replace('{}', file));
const shown = (notes?: string[]) => render(<>{eventItems([{ ...preparedEvent('My copy', notes), id: 'e', at: 0 } as AppEvent], { go: () => undefined, dismiss: () => undefined, showDetails: () => undefined })[0].body}</>).container;
afterEach(async () => { cleanup(); await act(() => setLanguage('en')); });

it('is a plain success without the note', () => {
  for (const notes of [undefined, [], ['Surface normals were recomputed.']]) {
    const event = preparedEvent('My copy', notes);
    expect(event.kind).toBe('success');
    expect(event.lines).toEqual(['The model was prepared. Check the gun fit and the materials on Appearance & weapons.']);
  }
});
it('knows both notes', () => expect(rust.map(note => /this copy|another hero/.exec(note)?.[0]).sort()).toEqual(['another hero', 'this copy']));
it.each(rust)('is a warning in the note\'s own words when the choices were not carried over: %s', note => {
  expect(preparedEvent('My copy', ['Another note.', note]).kind).toBe('warning');
  const words = [...shown([note]).querySelectorAll('p')].map(line => line.textContent);
  expect(words.slice(1, 4).join(' ')).toBe(note);
});
it.each(rust)('says it in Chinese, the file as it comes: %s', async note => {
  await act(() => setLanguage('zh-CN'));
  const text = shown([note]).textContent!;
  expect(text).toContain(file);
  expect(text.replace(file, '').replace('My copy', '')).not.toMatch(/[A-Za-z]/);
});
