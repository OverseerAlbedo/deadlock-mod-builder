// i18n-area: build
// Build & install → "Beyond this hero": what the next build holds that reaches beyond the hero, grouped by
// its reach badge (`components/reach.ts`). Shown only when something does. Simple: one line per badge;
// Expert: plus the game files. Counted from the project like "Extras included", so it shows before any Analyze.
import type { Project } from '../models';
import { countRows, useTakenBack, type Taken } from './takenBack';
import { m, t, tp, useT } from '../i18n';
import { ReachBadge } from '../components/ReachBadge';
import { kindBadge, rowBadge, type BadgeKind } from '../components/reach';
import { tagColorCount } from '../selectscreen/heroTagColors';
import { nameAreaSet } from '../selectscreen/heroNameArea';
import { AREA_FILES, OWN_FILES } from './installedModsText';
import { itemsFileOn } from './itemsFileSwitch';
import { mapTexturesOn } from './mapTexturesSwitch';
import './beyondHero.css';

type Row = { enabled?: boolean };
/** Under the item line when the build renames items. */
export const ITEM_NAMES_ONE_SHOWS = m('Of two installed mods that rename items, only one mod’s names show.');
/** Under the item line while the items file is switched on: the hero mod holds none of them. */
export const ITEMS_NOT_IN_MOD = m('Not in this mod file. Apply item changes, or installing it, puts them into the app’s items file.');
/** Under the map line (the same look as the items line): the hero mod holds none of them. */
export const MAPS_NOT_IN_MOD = m('Not in this mod file. Apply map texture changes, or installing it, puts them into the app’s map textures file.');
const ITEM_FILES =['panorama/images/items/…', 'citadel_gc_mod_names_*.txt'];
/** Expert, while the items file is switched on: where they go instead. */
const ITEMS_FILE_FILES = m('panorama/images/items/… · citadel_gc_mod_names_*.txt → the app’s items file');
/** Expert: where map pictures go. */
const MAP_FILES = m('materials/…, models/hideout/materials/… (.vtex_c) → the app’s map textures file');

export interface BeyondGroup {
  kind: BadgeKind;
  /** "3 hero tags · 1 tag or icon color", in the interface language. */
  line: string;
  /** The game files (Expert). */
  files: string[];
  /** A plain line under it, when there is one. */
  note?: string;
  /** Item changes kept in the app's items file (the badge says so). */
  items?: boolean;
}

/** Under a line of changes all taken back: this install leaves them out. */
export const TAKEN_NOT_APPLIED = m('This install applies none of them: changes taken back stay out until you apply them again.');

/** The groups of the next build that reach beyond the hero (empty while extras are paused or none do). */
export function beyondHero(project: Project, taken: Taken = {}): BeyondGroup[] {
  const state = project.customization as unknown as Record<string, unknown>;
  if (!state.enabled) return [];
  const on = (key: string) => ((state[key] as Row[] | undefined) ?? []).filter(row => row.enabled !== false).length;
  const words = (parts: [number, (n: number) => string][]) => parts.filter(([n]) => n > 0).map(([n, say]) => say(n)).join(' · ');
  const out: BeyondGroup[] = [];
  const tags = on('hero_tags'), colors = tagColorCount(project), area = nameAreaSet(project) ? 1 : 0;
  const mods = kindBadge('hero_tags');
  if (mods && tags + colors + area > 0) out.push({
    kind: mods,
    line: words([
      [tags, n => tp(n, { one: '{count} hero tag', other: '{count} hero tags' })],
      [colors, n => tp(n, { one: '{count} tag or icon color', other: '{count} tag and icon colors' })],
      [area, n => tp(n, { one: '{count} name area', other: '{count} name areas' })],
    ]),
    files: area ? [...OWN_FILES, ...AREA_FILES] : OWN_FILES,
  });
  // Changes taken back on Installed mods stay out of an install (`takenBack.ts`), so they are not counted here.
  const { icons, iconsBack, names, namesBack, pictures, picturesBack } = countRows(project, taken);
  const every = kindBadge('item_icons');
  if (every && icons + names === 0 && iconsBack + namesBack > 0 && itemsFileOn()) out.push({
    kind: every,
    line: tp(iconsBack + namesBack, { one: '{count} item change taken back on Installed mods', other: '{count} item changes taken back on Installed mods' }),
    files: [ITEMS_FILE_FILES],
    note: TAKEN_NOT_APPLIED,
    items: true,
  });
  else if (every && icons + names > 0) out.push({
    kind: every,
    line: words([
      [icons, n => tp(n, { one: '{count} item icon', other: '{count} item icons' })],
      [names, n => tp(n, { one: '{count} item name', other: '{count} item names' })],
    ]),
    files: itemsFileOn() ? [t(ITEMS_FILE_FILES)] : ITEM_FILES.filter((_, i) => i === 0 ? icons > 0 : names > 0),
    note: itemsFileOn() ? ITEMS_NOT_IN_MOD : names > 0 ? ITEM_NAMES_ONE_SHOWS : undefined,
    items: itemsFileOn(),
  });
  // Map pictures (only while map textures are switched on): never in the hero mod; the app's map textures file.
  const match = kindBadge('map_textures');
  if (mapTexturesOn() && match && pictures === 0 && picturesBack > 0) out.push({
    kind: match,
    line: tp(picturesBack, { one: '{count} map picture taken back on Installed mods', other: '{count} map pictures taken back on Installed mods' }),
    files: [t(MAP_FILES)],
    note: TAKEN_NOT_APPLIED,
  });
  else if (mapTexturesOn() && match && pictures > 0) out.push({
    kind: match,
    line: tp(pictures, { one: '{count} map picture', other: '{count} map pictures' }),
    files: [t(MAP_FILES)],
    note: MAPS_NOT_IN_MOD,
  });
  // A hero color recolored "everywhere it is used": offered only for a material the game's data names for other
  // models, so it is proven (the only "Also used" group here: its badge speaks of models). Objects and effects
  // others use are known only from their pages' catalogs.
  const materials = project.customization.hero_materials;
  const everywhere = materials?.enabled === false ? [] : (materials?.materials ?? []).filter(row => row.enabled !== false && row.allow_shared === true && row.target);
  const also = rowBadge('hero_materials', 'proven');
  if (also && everywhere.length > 0) out.push({
    kind: also,
    line: tp(everywhere.length, { one: '{count} material recolored where other models use it', other: '{count} materials recolored where other models use them' }),
    files: everywhere.map(row => row.target!),
  });
  return out;
}

/** `taken`: what the project has taken back, when the page reads it already (else this asks for it). */
export function BeyondHero({project, expert, taken}: {project: Project; expert: boolean; taken?: Taken}) {
  const t = useT();
  const own = useTakenBack(project, !taken);
  const groups = beyondHero(project, taken ?? own);
  if (!groups.length) return null;
  return <section className="beyond-hero" aria-label={t('Beyond this hero')}>
    <span className="eyebrow">{t('Beyond this hero')}</span>
    <ul>{groups.map(group => <li key={group.kind}>
      <div className="beyond-head"><ReachBadge kind={group.kind} models={group.kind === 'also-used'} items={group.items}/><span>{group.line}</span></div>
      {group.note && <p className="beyond-note">{t(group.note)}</p>}
      {expert && <p className="beyond-files mono">{group.files.join(' · ')}</p>}
    </li>)}</ul>
  </section>;
}
