import { revealSection } from './components/workflowNavigation';

/** The tab rows a help button can open, by page: `<base>-tab-<id>` are their buttons' ids (`StudioPlaces`). */
const TAB_BASES: Record<string, string> = {extras: 'extras', select: 'ss', prepare: 'prep'};
/** Selects a tab of a page that has just been opened, once it is drawn, and there a view (Effects: "colors" or
 * "replace"). A tab that is not on the page (Map textures while it is off, Gun before the model is checked) leaves the page as it opens; one that is
 * selected already is not pressed again, because that would clear its list's search and selection. */
export function openPageTab(page: string, tab: string, view?: string): void {
  // Motion has no tabs: its Other saved rows stand at the bottom of the page, when there are any.
  if (page === 'motion' && tab === 'others') { requestAnimationFrame(() => revealSection('motion-other-rows')); return; }
  // The ids of Appearance & weapons' tabs begin with one that React makes.
  const base = TAB_BASES[page], find = () => page === 'appearance' ? document.querySelector<HTMLElement>(`.appearance-places [id$="-tab-${tab}"]`) : document.getElementById(`${base}-tab-${tab}`);
  if (!base && page !== 'appearance') return;
  requestAnimationFrame(() => {
    const button = find();
    if (!button) return;
    if (button.getAttribute('aria-selected') !== 'true') button.click();
    if (view) requestAnimationFrame(() => document.querySelector<HTMLElement>(`.effects-view-switch [data-view="${view}"]`)?.click());
  });
}
