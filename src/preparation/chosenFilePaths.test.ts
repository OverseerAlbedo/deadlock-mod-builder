import { expect, it } from 'vitest';
import { samePath } from './WeaponPanel';
// How a file chosen in a field is spelled, and the same file in a check of the model: src-tauri/tests/chosen_file_paths.rs.
import paths from '../../src-tauri/tests/fixtures/chosen-file-paths.json';

it.each(paths)('a chosen file $chosen is the checked file $checked', ({ chosen, checked }) => {
  expect(samePath(chosen, checked)).toBe(true);
  expect(samePath(checked, chosen)).toBe(true);
  expect(samePath(chosen, checked.replace('Gun', 'Other'))).toBe(false);
});
