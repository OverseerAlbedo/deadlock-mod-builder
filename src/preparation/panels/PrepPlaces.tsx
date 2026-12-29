// i18n-area: prepare
import type { ReactNode } from 'react';
import { useT } from '../../i18n';
import type { StudioTone } from '../../studio/Studio';
import { StudioPlaces, type StudioPlace } from '../../studio/StudioPlaces';
import type { PrepPanel } from '../PreparationChrome';

/** One place of the page: its name, the state word the page computes for it (`status`, with its
 * tone), and the line shown under the name (`value`; the state word when not given). */
export interface PrepPlace { id: PrepPanel; label: string; status: string; tone: StudioTone; value?: string }
/** The places the app finds by itself; the others are the ones the user sets. */
export const FOUND_PLACES: readonly PrepPanel[] = ['roles', 'mapping'];

/** The page's places as the shared row of boxes in two groups, "You set" (numbered) and "Found
 * automatically" (ids `prep-tab-<id>` / `prep-panel-<id>`). `found` takes the place of the found
 * boxes while they are hidden (Simple mode with everything matched). */
export function PrepPlaces({label, places, active, onSelect, found}: {label: string; places: PrepPlace[]; active: PrepPanel; onSelect: (id: PrepPanel) => void; found?: ReactNode}) {
  const t = useT();
  const box = (place: PrepPlace): StudioPlace<PrepPanel> => ({id: place.id, label: place.label, value: place.value ?? place.status, tone: place.tone});
  return <StudioPlaces label={label} base="prep" active={active} onSelect={onSelect} groups={[
    {id: 'set', label: t('You set'), numbered: true, places: places.filter(place => !FOUND_PLACES.includes(place.id)).map(box)},
    {id: 'found', label: t('Found automatically'), places: found ? [] : places.filter(place => FOUND_PLACES.includes(place.id)).map(box), summary: found},
  ]}/>;
}
