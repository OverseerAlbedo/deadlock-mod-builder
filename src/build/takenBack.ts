// What a project has taken back on Installed mods. An install leaves such a change out (it is applied again only
// when its row changes or the user applies it again), so Build & install counts neither in "Beyond this hero"
// nor in "Extras included". Read only, no lease; asked again after each of the app's own writes of the items
// file or the map textures file (the counter the Installed mods list follows), so a take back shows at once.
import { useEffect, useRef, useState } from 'react';
import { api } from '../api';
import type { Project } from '../models';
import { itemsFileOn } from './itemsFileSwitch';
import { mapTexturesOn } from './mapTexturesSwitch';
import { useItemsFile } from './itemsFileCheck';
import { useMapTexturesFile } from './mapTexturesCheck';

/** Item keys (picture paths, item tokens) and map picture ids taken back. */
export interface Taken { items?: string[]; maps?: string[] }

type Row = { enabled?: boolean } & Record<string, unknown>;
const fold = (value: unknown) => String(value ?? '').toLowerCase();

/** The project's switched-on item icons, item names and map pictures: how many count, how many are taken back. */
export function countRows(project: Project, taken: Taken = {}) {
  const state = project.customization as unknown as Record<string, unknown>;
  const rowsOf = (key: string) => ((state[key] as Row[] | undefined) ?? []).filter(row => row.enabled !== false);
  const items = new Set((taken.items ?? []).map(fold));
  const maps = new Set(taken.maps ?? []);
  const icons = rowsOf('item_icons'), names = rowsOf('item_names'), pictures = rowsOf('map_textures');
  const iconsBack = icons.filter(row => items.has(fold(row.target))).length;
  const namesBack = names.filter(row => items.has(fold(row.item))).length;
  const picturesBack = pictures.filter(row => maps.has(String(row.picture))).length;
  return {
    icons: icons.length - iconsBack, iconsBack,
    names: names.length - namesBack, namesBack,
    pictures: pictures.length - picturesBack, picturesBack,
  };
}

/** Asks what the project has taken back (only while each file is switched on); `ask` false: asks nothing. */
export function useTakenBack(project: Project, ask = true): Taken {
  const [taken, setTaken] = useState<Taken>({});
  const c = project.customization as unknown as Record<string, unknown>;
  const key = JSON.stringify([project.id, c.item_icons ?? [], c.item_names ?? [], c.map_textures ?? []]);
  const writes = useItemsFile().writes + useMapTexturesFile().writes;
  const latest = useRef(project);
  latest.current = project;
  useEffect(() => {
    if (!ask) return;
    let alive = true;
    const items = itemsFileOn() ? Promise.resolve().then(() => api.projectItemsState(latest.current)).then(s => s?.taken_back ?? [], () => []) : Promise.resolve([]);
    const maps = mapTexturesOn() ? Promise.resolve().then(() => api.projectMapTexturesState(latest.current)).then(s => s?.taken_back ?? [], () => []) : Promise.resolve([]);
    void Promise.all([items, maps]).then(([i, mp]) => { if (alive) setTaken({ items: i, maps: mp }); });
    return () => { alive = false; };
  }, [key, writes, ask]);
  return taken;
}
