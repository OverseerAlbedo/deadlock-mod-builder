// i18n-area: build
// Words for the size of a built or installed mod (backend mod_size.rs). Nothing
// here measures or decides whether the textures are worth a hint: the backend's
// `texture_hint` does; the page adds only that the hint is for a mod made here.
import { t, tc, tp } from '../i18n';
import { countList } from './words';
import type { ModSize, ModSizeGroup } from '../models';
import { megabytes } from './installedModsText';

export const GROUP_ORDER: ModSizeGroup[] = ['textures', 'model', 'sounds', 'animations', 'other'];

const MB = 1048576;

/** "none", "under 1 MB", or megabytes. */
export const sizeText = (bytes: number): string =>
  bytes <= 0 ? tc('mod size', 'none') : bytes < MB ? t('under 1 MB') : megabytes(bytes);

const groupName = (group: ModSizeGroup): string => {
  switch (group) {
    case 'textures': return tc('mod size', 'Textures');
    case 'model': return tc('mod size', 'Model');
    case 'sounds': return tc('mod size', 'Sounds');
    case 'animations': return tc('mod size', 'Animations');
    default: return tc('mod size', 'Other');
  }
};
const groupInLine = (group: ModSizeGroup): string => {
  switch (group) {
    case 'textures': return tc('mod size, in a sentence', 'textures');
    case 'model': return tc('mod size, in a sentence', 'model');
    case 'sounds': return tc('mod size, in a sentence', 'sounds');
    case 'animations': return tc('mod size, in a sentence', 'animations');
    default: return tc('mod size, in a sentence', 'other');
  }
};

const share = (bytes: number, total: number) => (total > 0 ? Math.round((bytes / total) * 100) : 0);

export interface GroupRow { group: ModSizeGroup; name: string; bytes: number; text: string; percent: number }
/** The five groups in a fixed order with their size and share of the mod. */
export const groupRows = (size: ModSize): GroupRow[] =>
  GROUP_ORDER.map(group => {
    const bytes = size.groups[group] ?? 0;
    return { group, name: groupName(group), bytes, text: sizeText(bytes), percent: share(bytes, size.total) };
  });

/** "507 MB: textures 486 MB, model 21 MB, other under 1 MB" (only the groups that hold something). */
export const oneLine = (size: ModSize): string => {
  const parts = groupRows(size).filter(r => r.bytes > 0).map(r => t('{group} {size}', { group: groupInLine(r.group), size: r.text }));
  return parts.length ? t('{total}: {parts}', { total: sizeText(size.total), parts: countList(parts) }) : sizeText(size.total);
};

export const pixelsText = ([width, height]: [number, number]): string => t('{width} × {height} px', { width, height });

export interface SizeHint { title: string; lines: string[]; short: string }
/** The textures hint, only when the backend found one and the mod was made here. */
export function hintFor(size: ModSize, madeHere: boolean): SizeHint | null {
  const hint = size.hint;
  if (!hint || !madeHere) return null;
  const side = hint.hero_side;
  return {
    title: t('Textures are {percent}% of this mod', { percent: share(size.groups.textures, size.total) }),
    lines: [
      tp(hint.count, {
        one: '{count} texture is larger than the hero’s own textures in the game ({side} px): {size}.',
        other: '{count} of its textures are larger than the hero’s own textures in the game ({side} px): {size} together.',
      }, { side, size: megabytes(hint.bytes) }),
      t('To make it smaller: save those images with their longer side at {side} px in your model’s folder, then prepare the model again and build. That takes about {saving} off the mod.', { side, saving: megabytes(hint.saving) }),
    ],
    short: tp(hint.count, {
      one: '{count} texture is larger than the hero’s own ({side} px).',
      other: '{count} textures are larger than the hero’s own ({side} px).',
    }, { side }),
  };
}

/** Whether one of the largest files is a texture larger than the hero's own (only with a hint). */
export function largerThanHero(file: ModSize['largest'][number], size: ModSize): boolean {
  if (!size.hint || !file.pixels) return false;
  return Math.max(file.pixels[0], file.pixels[1]) > size.hint.hero_side;
}
