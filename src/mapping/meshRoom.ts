/** How many meshes a lane card names beside its Actions: the chips that fit whole in one line, and a count for the rest
 * ("+3"). The stylesheet lays the chips out in a line that hides what wraps out of it; here the same line is reckoned
 * from their widths and the count is written on the card's row (`data-more`), which the stylesheet draws. */

/** Room the count takes in the row (px): its box, and the row's gap before it less the box's own pull to the chips. */
const MORE_ROOM = 34 + 8 - 3;
/** The gap between two chips (px), as in the stylesheet. */
const CHIP_GAP = 5;

/** How many of the chips (their widths) are shown whole in `room` px, leaving room for the count when some are not, and
 * the px those take. A mesh that is the card's only one always counts as shown. */
export function chipsShown(widths: number[], room: number, gap = CHIP_GAP, more = MORE_ROOM): {shown: number; used: number} {
  const fitting = (space: number) => {
    let used = 0, shown = 0;
    for (const width of widths) { const next = used + (shown ? gap : 0) + width; if (next > space + 0.5) break; used = next; shown += 1; }
    return {shown, used};
  };
  const all = fitting(room);
  if (all.shown >= widths.length) return all;
  const some = fitting(room - more);
  return widths.length === 1 ? {shown: 1, used: Math.min(widths[0], room)} : some;
}

/** Writes the count on every card's row under `root` (and how far it moves back to stand right after the last chip);
 * all reads come first, and only a changed value is written. Neither changes any width, so a card never moves for it. */
export function countMeshes(root: HTMLElement): void {
  const rows = [...root.querySelectorAll<HTMLElement>('.mapping-lane-card-row')].map(row => {
    const list = row.querySelector<HTMLElement>('.mapping-lane-meshes');
    if (!list || !row.clientWidth) return {row, more: '', back: '', none: false};
    const room = row.getBoundingClientRect().right - list.getBoundingClientRect().left;
    const {shown, used} = chipsShown([...list.children].map(chip => chip.getBoundingClientRect().width), room);
    const left = list.children.length - shown;
    return left > 0 ? {row, more: `+${left}`, back: `${Math.min(0, Math.round(used - (room - MORE_ROOM)))}px`, none: !shown} : {row, more: '', back: '', none: false};
  });
  for (const {row, more, back, none} of rows) {
    if (row.hasAttribute('data-none') !== none) row.toggleAttribute('data-none', none);
    if ((row.dataset.more ?? '') !== more) { if (more) row.dataset.more = more; else delete row.dataset.more; }
    if (row.style.getPropertyValue('--more-back') !== back) { if (back) row.style.setProperty('--more-back', back); else row.style.removeProperty('--more-back'); }
  }
}
