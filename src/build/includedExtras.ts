// i18n-area: build
import type { Project } from '../models';
import { tp } from '../i18n';
import { effectEditCounts } from '../extras/effectEdits';
import { objectCounts } from '../extras/objectRows';
import { tagColorCount } from '../selectscreen/heroTagColors';
import { nameAreaSet } from '../selectscreen/heroNameArea';
import { mapTexturesOn } from './mapTexturesSwitch';
import { countRows, type Taken } from './takenBack';

type Row = { enabled?: boolean };

/**
 * The extras the project asks the next build to include, in words ("1 ability object · 2
 * sounds", in the interface language: only ever drawn): the saved rows that are switched on.
 * Empty while extras are paused or there are none. The game hero's colors are not part of a build with a replacement model, so `model`
 * leaves them out. Counted from the project, so it shows before any Analyze.
 */
export function includedExtras(project: Project, model: boolean, taken: Taken = {}): string {
  const state = project.customization as unknown as Record<string, unknown>;
  if (!state.enabled) return '';
  // Changes taken back on Installed mods: an install leaves them out, as "Beyond this hero" says.
  const counted = countRows(project, taken);
  const on = (key: string) => ((state[key] as Row[] | undefined) ?? []).filter(row => row.enabled !== false).length;
  const colors = state.hero_materials as { enabled?: boolean; materials?: Row[] } | undefined;
  const parts: [number, (n: number) => string][] = [
    [on('icons'), n => tp(n, { one: '{count} icon', other: '{count} icons' })],
    [counted.icons, n => tp(n, { one: '{count} item icon', other: '{count} item icons' })],
    [counted.names, n => tp(n, { one: '{count} item name', other: '{count} item names' })],
    [mapTexturesOn() ? counted.pictures : 0, n => tp(n, { one: '{count} map picture', other: '{count} map pictures' })],
    [on('hero_tags'), n => tp(n, { one: '{count} hero tag', other: '{count} hero tags' })],
    [tagColorCount(project), n => tp(n, { one: '{count} tag or icon color', other: '{count} tag and icon colors' })],
    [on('name_pictures'), n => tp(n, { one: '{count} name picture', other: '{count} name pictures' })],
    [nameAreaSet(project) ? 1 : 0, n => tp(n, { one: '{count} name area', other: '{count} name areas' })],
    [on('audio'), n => tp(n, { one: '{count} sound', other: '{count} sounds' })],
    [on('animations'), n => tp(n, { one: '{count} animation', other: '{count} animations' })],
    [on('effects'), n => tp(n, { one: '{count} effect file', other: '{count} effect files' })],
    [effectEditCounts(project).enabled, n => tp(n, { one: '{count} effect edit', other: '{count} effect edits' })],
    [objectCounts(project).enabled, n => tp(n, { one: '{count} ability object', other: '{count} ability objects' })],
    [model || colors?.enabled === false ? 0 : (colors?.materials ?? []).filter(row => row.enabled !== false).length, n => tp(n, { one: '{count} hero color', other: '{count} hero colors' })],
  ];
  return parts.filter(([n]) => n > 0).map(([n, words]) => words(n)).join(' · ');
}
