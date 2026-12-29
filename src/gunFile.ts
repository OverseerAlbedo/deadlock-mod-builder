import { isWrongKind } from './components/FilePathInput';
import { samePath } from './paths';

/** Why the chosen gun file cannot be used, as far as its path tells: it is of another kind (`kind`), or it is the character's own
 * model file (`own`; Rust `service.rs GUN_IS_MODEL`). Null where nothing speaks against it. */
export const gunUnusable = (gun: unknown, model: string | null | undefined): 'kind' | 'own' | null => {
  const file = typeof gun === 'string' ? gun.trim() : '';
  return !file ? null : isWrongKind(file, 'weapon') ? 'kind' : model?.trim() && samePath(file, model) ? 'own' : null;
};
