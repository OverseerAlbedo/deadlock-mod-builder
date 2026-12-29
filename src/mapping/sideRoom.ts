/** Mesh mapping's two columns in a tall, wide window, fitted to the room above the foot bar.
 * - Left: the column takes the widest square view it has room for beside the rows above and under it, which need fewer
 *   lines the wider it is. When not even a square of 440 px fits, the column stays that wide and the view gives up
 *   height (never under 300 px); then the notes under the view scroll in their own box. Height the square leaves
 *   goes to the view, so the column ends where the right one may.
 * - Right: the suggestion, the board's head and foot and the detail levels keep their height; the lanes and the
 *   opened part share the rest by need. Each takes its natural height while both fit; when they do not, the opened
 *   part keeps what it needs up to half the room and the lanes get the rest (the opened part never under its Action
 *   and mesh rows, the lanes never under two lanes unless those rows would then leave the screen), and only a box
 *   that is still too tall scrolls (it then carries `mapping-scrolls`). The lanes' box always ends under a whole lane:
 *   the height that takes comes from the suggestion's opened text first, then from the opened part, which shows its
 *   head and its whole Action row or its head alone. A lane of several rows of cards that has no room beside that
 *   Action row shows whole rows of them in its frame; they pass in it on the lanes' own scroll bar (see holdLanes).
 *   Where even that leaves the opened part its head alone, the meshes no part shows fold to two lines with a count
 *   and the opened text keeps three lines; once the user opened them all they scroll in a box of their own. Where that
 *   is not enough either, as with a notice over the page, the columns end lower by what is missing and the page scrolls.
 * - Room left over in the right column goes to its lanes and the opened part's rows: see LANES_THAT_GROW.
 * All of it is measured and written before the paint of the page's own changes, and in one animation frame after
 * any other (a window, a fold; calls in between are merged). A value is written only when it changes, so the page's
 * resize observers (the foot bar's included) see one change per frame. In a lower or narrower window no height is set and the page scrolls; the cards' mesh counts
 * (meshRoom.ts) are kept in every window. */

import { placeFootBar } from '../studio/Studio';
import { countMeshes } from './meshRoom';

/** The window the fitted columns apply to; the same as the page's two-column, sticky-bar rules. */
export const sharesRoom = () => window.innerWidth > 1100 && window.innerHeight >= 1000;

/** How often the columns are fitted at most until they have the room they need: the page's scroll bar changes their width. */
const FIT_PASSES = 4;
/** Space kept between the columns' foot and the window's edge when no bar sticks there. */
const FOOT_GAP = 14;
/** The view's column: never narrower than the first (px), and as wide as the stylesheet lets it be (900 px, 40 % of the
 * page). The view itself is never lower than VIEW_LOW, nor its notes than NOTES_LOW. */
export const SQUARE_MIN = 440;
const SQUARE_MAX = 900, SQUARE_SHARE = .4, VIEW_LOW = 300, NOTES_LOW = 40;

/** Which lanes take room left over in the right column:
 * - 'cards': only lanes that hold cards, each up to LANE_COMFORT; then the opened part's rows loosen (they stand closer where that saves it a scroll bar); the
 *   last few px go in its frame. The frame of a part with little in it ends with its contents, and the detail levels
 *   stand at the left column's foot. An empty lane stays slim.
 * - 'all': every lane, up to one common height, so the column always ends where the left one does; one lane alone,
 *   chosen as the filter, keeps its own height in a box that keeps the room. */
const LANES_THAT_GROW = 'cards' as 'cards' | 'all';
/** A lane with one row of cards at its most comfortable (px): a card of 64 px with 15 px above and under it. A lane with
 * more rows than that keeps its own height. */
export const LANE_COMFORT = 96;
/** The most the opened part's frame takes of the room that is left (px): about one line under its contents. */
const FRAME_TAKES = 48;
/** What the lanes and the opened part each keep in a window too short for their floors: about one row of cards. */
const BOX_LEAST = 96;
/** The opened part's head, its Action and a line of its meshes; and the least height of the suggestion's opened text. */
const PART_LOW = 150, TEXT_LEAST = 80;
/** The same where the opened part would otherwise keep its head alone: its first line and two more. */
const TEXT_LOW = 60;
/** The space between the opened part's rows (px): a box that ends this far under a row shows nothing of the next. */
const ROW_GAP = 8;
/** Less than this of the row under the Action (px) is only its edge. */
const ROW_SEEN = 28;
/** What the stylesheet adds above and under a lane's scrolling cards, for the open card's ring (px). */
const CARDS_ROUND = 6;

/** How the lanes and the opened part share `room` (px): the height each is given, or null when it keeps its own. */
export function shareRoom({room, lanes, drawer, lanesFloor, drawerFloor}: {room: number; lanes: number; drawer: number; lanesFloor: number; drawerFloor: number}): {lanes: number | null; drawer: number | null} {
  if (lanes + drawer <= room) return {lanes: null, drawer: null};
  const drawerMin = Math.min(drawer, drawerFloor);
  // Two lanes, unless that would push the opened part's first rows off the screen (never under 160 px then).
  const lanesMin = Math.min(lanesFloor, Math.max(160, room - drawerMin));
  let drawerRoom = Math.min(drawer, Math.max(room / 2, room - lanes));
  let lanesRoom = room - drawerRoom;
  // Lanes short of only a little keep their height: the opened part scrolls anyway, one box less does.
  if (lanes - lanesRoom <= 24 && lanes > lanesRoom && room - lanes >= drawerMin) { lanesRoom = lanes; drawerRoom = room - lanes; }
  if (lanesRoom < lanesMin) { lanesRoom = Math.min(lanes, lanesMin); drawerRoom = room - lanesRoom; }
  drawerRoom = Math.max(drawerRoom, drawerMin);
  // Floors too tall for the room (many meshes, or a long text opened above them): the lanes go down to two whole ones,
  // the opened part to its Action and a line of meshes; then both boxes give half of what is still over.
  let over = lanesRoom + drawerRoom - room;
  if (over > 0) {
    const fromLanes = Math.min(over, Math.max(0, lanesRoom - lanesMin));
    lanesRoom -= fromLanes; over -= fromLanes;
    const fromDrawer = Math.min(over, Math.max(0, drawerRoom - PART_LOW));
    drawerRoom -= fromDrawer; over -= fromDrawer;
    drawerRoom = Math.max(Math.min(drawerRoom, BOX_LEAST), drawerRoom - over / 2);
    lanesRoom = Math.max(Math.min(lanesRoom, BOX_LEAST), room - drawerRoom);
    drawerRoom = Math.max(Math.min(drawerRoom, BOX_LEAST), room - lanesRoom);
  }
  const give = (natural: number, height: number) => natural > height + 1 ? Math.max(0, Math.floor(height)) : null;
  return {lanes: give(lanes, lanesRoom), drawer: give(drawer, drawerRoom)};
}

/** Shares `room` px as `shareRoom` does, with the lanes' box ending under a whole lane. `ends` are the heights at which
 * it ends under each of its lanes (the last one is all of them), `rows` those under the whole rows of cards of a lane too
 * high to stand beside the opened part's Action (none otherwise), `least` the first of them that shows a card, `text` is what the suggestion's opened text can give
 * up, `drawerLow` the opened part's head with its whole Action row and `drawerHead` its head alone. Returns the two
 * boxes' heights (null: their own), what the text gives up, and the px that are left over (under 0: missing). */
export function shareWhole({room, text, ends, rows = [], least, drawer, lanesFloor, drawerFloor, drawerLow, drawerHead}: {room: number; text: number; ends: number[]; rows?: number[]; least: number; drawer: number; lanesFloor: number; drawerFloor: number; drawerLow: number; drawerHead: number}): {lanes: number | null; drawer: number | null; text: number; left: number} {
  const all = ends[ends.length - 1] ?? 0;
  if (all + drawer <= room) return {lanes: null, drawer: null, text: 0, left: room - all - drawer};
  const most = Math.min(text, all + drawer - room);
  const stops = rows.length ? [...ends, ...rows].sort((a, b) => a - b) : ends;
  const wholeIn = (height: number) => stops.filter(end => end <= height).pop() ?? 0;
  // The text gives until two lanes and the opened part's first rows fit.
  let given = Math.max(0, Math.min(most, lanesFloor + Math.min(drawer, drawerFloor) - room));
  const share = shareRoom({room: room + given, lanes: all, drawer, lanesFloor, drawerFloor}).lanes ?? all;
  // The lane the share would cut is shown whole when the text, then the opened part above its first rows, can give it.
  let lanes = wholeIn(share);
  const next = stops.find(end => end >= share) ?? all, more = Math.max(0, Math.min(most - given, next - share));
  if (room + given + more - next >= Math.min(drawer, drawerFloor)) { lanes = next; given += more; }
  // Two whole lanes, or as much of them as leaves the opened part its Action, but never no card at all.
  const low = Math.min(drawer, drawerLow), first = Math.max(least, Math.min(wholeIn(lanesFloor), wholeIn(room + most - low)));
  if (lanes < first) { given = most; lanes = first; }
  let part = Math.min(drawer, room + given - lanes);
  if (part < low) { given = most; lanes = first; part = Math.min(drawer, room + given - lanes); }
  if (part < low) { part = Math.min(drawer, drawerHead); lanes = Math.max(least, wholeIn(room + given - part)); }
  // Only the edge of the row under the Action would show: the text keeps that height. So does what the whole lanes leave.
  if (part > low && part - low < ROW_SEEN && given >= part - low) part = low;
  const left = room + given - lanes - part, back = Math.max(0, Math.min(given, left));
  return {lanes: lanes < all ? lanes : null, drawer: part < drawer ? Math.floor(part) : null, text: given - back, left: left - back};
}

/** The height every lane is raised to so that together they take `spare` px more: the lowest rise first, a lane already
 * higher keeps its own. */
export function levelLanes(heights: number[], spare: number): number {
  const sorted = [...heights].sort((a, b) => a - b);
  let sum = 0;
  for (let at = 0; at < sorted.length; at++) {
    sum += sorted[at];
    const level = (sum + spare) / (at + 1);
    if (at === sorted.length - 1 || level <= sorted[at + 1]) return Math.floor(level);
  }
  return 0;
}

/** The widest column whose contents fit in `room` px, and the height left for the view in it. `rest(width)` is the
 * height of everything in the column but the view; it only grows when the column narrows, so a step down by what is
 * over never passes a width that fits. */
export function squareRoom({room, widest, rest}: {room: number; widest: number; rest: (width: number) => number}): {width: number; view: number} {
  const least = Math.min(SQUARE_MIN, widest);
  let width = widest, other = rest(width);
  while (width + other > room && width > least) { width = Math.max(least, Math.min(width - 1, Math.floor(room - other))); other = rest(width); }
  return {width, view: Math.floor(room - other)};
}

/** The height lanes with cards are raised to: as `levelLanes`, never past LANE_COMFORT. */
export const comfortableLanes = (heights: number[], spare: number): number => Math.min(levelLanes(heights, spare), LANE_COMFORT);

function scrollArea(element: HTMLElement): HTMLElement {
  const main = element.closest('main');
  if (main) {
    const overflow = getComputedStyle(main).overflowY;
    if (overflow === 'auto' || overflow === 'scroll') return main;
  }
  return (document.scrollingElement as HTMLElement | null) ?? document.documentElement;
}

/** A box's own height when nothing caps it (its content, padding and borders). */
const natural = (box: HTMLElement | null) => !box ? 0 : box.classList.contains('mapping-scrolls') ? box.scrollHeight + box.offsetHeight - box.clientHeight : box.offsetHeight;

/** The heights at which the lanes' box ends under a whole lane, and when the first lane with cards ends lower than `most`
 * px, those it would end at with only the first rows of its cards in sight; `least` is the lowest that shows a card and has
 * room for every lane's frame with a row of its cards. */
function laneEnds(lanes: HTMLElement | null, most: number): {ends: number[]; rows: number[]; least: number; end: number; still: HTMLElement[]} {
  if (!lanes) return {ends: [0], rows: [], least: 0, end: 0, still: []};
  const top = lanes.getBoundingClientRect().top - lanes.scrollTop;
  const at = (item: HTMLElement) => Math.ceil(item.getBoundingClientRect().bottom - top - .05);
  const all = [...lanes.querySelectorAll<HTMLElement>(':scope > .mapping-lane')], ends = all.map(at);
  const first = Math.max(0, all.findIndex(lane => !lane.classList.contains('slim')));
  const under = !(ends[first] > most) ? [] : [...new Set([...all[first].querySelectorAll<HTMLElement>('.mapping-lane-card')].map(at))];
  const foot = ends[first] - under[under.length - 1], rows = under.slice(0, -1).map(end => end + foot);
  // Never lower than the frame of each lane with one row of its cards (but for the part of a px their heights differ by).
  const frame = Math.max(0, ...all.map(lane => frameEnds(lane)[0])), stops = [...ends.slice(0, -1), natural(lanes)];
  const least = Math.max(rows[0] ?? ends[first] ?? 0, frame);
  return {ends: stops, rows, least: [...stops, ...rows].sort((one, other) => one - other).find(end => end >= least - 1) ?? natural(lanes), end: ends[first] ?? 0, still: all.slice(0, first + 1)};
}

/** Brings the whole card of a control that got the focus into sight; the browser stops where the control itself shows. */
export function revealCard(lanes: HTMLElement, control: Element): void {
  const card = control.closest('.mapping-lane-card'), cards = card?.closest('.mapping-lane-cards');
  if (!card || !cards || !lanes.contains(card)) return;
  for (let pass = 0; pass < 3; pass++) {
    followLanes(lanes);
    const box = lanes.getBoundingClientRect(), at = card.getBoundingClientRect(), frame = cards.getBoundingClientRect(), inFrame = cards.closest('.mapping-held') !== null;
    const top = inFrame ? Math.max(box.top, frame.top + CARDS_ROUND / 2) : box.top, bottom = inFrame ? Math.min(box.bottom, frame.bottom - CARDS_ROUND / 2) : box.bottom;
    const by = at.bottom > bottom + .5 ? Math.ceil(at.bottom - bottom) : at.top < top - .5 ? -Math.ceil(top - at.top) : 0;
    if (!by) return;
    lanes.scrollTop += by;
  }
  followLanes(lanes);
}

/** The heights a lane's frame has with only the first rows of its cards in it, one row first and all of them last. */
function frameEnds(lane: HTMLElement): number[] {
  const top = lane.getBoundingClientRect().top, height = Math.ceil(lane.getBoundingClientRect().bottom - top - .05);
  const cards = [...lane.querySelectorAll<HTMLElement>('.mapping-lane-cards > *')].map(card => card.getBoundingClientRect()).filter(card => card.height > 0);
  const ends = [...new Set(cards.map(card => Math.ceil(card.bottom - top - .05)))].sort((one, other) => one - other)
    .filter(end => !cards.some(card => card.top - top < end - 1 && card.bottom - top > end + 1));
  return ends.length ? ends.map(end => end + height - ends[ends.length - 1]) : [height];
}

/** The cards of the lanes held in their frames: where the lanes' box is scrolled to when a lane begins to stand still, how
 * far its cards pass, and where the fit or the last scrolling left them. */
type Hold = {cards: HTMLElement; from: number; over: number; at: number};
const held = new WeakMap<HTMLElement, Hold[]>();
/** Shows every lane higher than the lanes' box (`room` px) up to one of its rows with its whole frame, on that box's one
 * scroll bar: the lane stands still while the bar passes the rest of its cards, which follow (`followLanes`), then all
 * lanes move on as they would. The first lane with cards does so where it is, with the slim ones over it (`still`), and
 * is `first` px too high there; a later one does so at the top of the box. */
function holdLanes(lanes: HTMLElement, room: number, still: HTMLElement[], first: number): void {
  const box = lanes.getBoundingClientRect().top - lanes.scrollTop, all = [...lanes.querySelectorAll<HTMLElement>(':scope > .mapping-lane')];
  const tops = all.map(lane => lane.getBoundingClientRect().top - box), px = (value: number) => `${Number(value.toFixed(2))}px`;
  const heights = all.map(lane => lane.getBoundingClientRect().height), foot = Math.max(...tops.map((top, at) => top + heights[at])), group = first > 0 ? still.length : 0, holds: Hold[] = [], holding: Array<() => void> = [];
  all.forEach((lane, at) => {
    const cards = lane.querySelector<HTMLElement>('.mapping-lane-cards');
    const over = at < group ? at === group - 1 ? first : 0 : heights[at] > room + 1 ? Math.ceil(heights[at]) - (frameEnds(lane).filter(end => end <= room).pop() ?? Math.ceil(heights[at])) : 0;
    if (at >= group && over <= 0) return;
    const cap = cards && over > 0 ? cards.offsetHeight - over + CARDS_ROUND : 0;
    if (cards && over > 0) holds.push({cards, from: at < group ? 0 : tops[at], over, at: 0});
    holding.push(() => {
      lane.classList.add('mapping-held');
      if (at < group) { lane.classList.add('mapping-held-over'); setProperty(lane, '--held-at', px(tops[at])); }
      if (cap) setProperty(cards, 'max-height', `${cap}px`);
      // A lane that stands still is bounded by the whole list, not by its row: the room kept free under it lets it go in time.
      const end = at < group ? tops[at] + heights[at] + (at === group - 1 ? 0 : first) : tops[at] + heights[at];
      setProperty(lane, '--held-below', px(Math.max(0, foot - end)));
    });
  });
  if (!holds.length) return;
  const rows = group ? [tops[group - 1] + heights[group - 1], ...heights.slice(group)] : heights;
  holding.forEach(hold => hold());
  setProperty(lanes, '--held-lanes', rows.map(px).join(' '));
  lanes.classList.add('holds-lane');
  held.set(lanes, holds);
}
function releaseLanes(lanes: HTMLElement | null): void {
  if (!lanes || !held.has(lanes)) return;
  for (const {cards} of held.get(lanes)!) setProperty(cards, 'max-height', null);
  setProperty(lanes, '--held-lanes', null); lanes.classList.remove('holds-lane');
  for (const lane of lanes.querySelectorAll<HTMLElement>('.mapping-held')) { lane.classList.remove('mapping-held', 'mapping-held-over'); setProperty(lane, '--held-at', null); setProperty(lane, '--held-below', null); }
  held.delete(lanes);
}
/** Brings the held lanes' cards to where the lanes' scroll bar is; cards the browser scrolled themselves (to the one that
 * got the focus) take the bar along. */
export function followLanes(lanes: HTMLElement): void {
  const holds = held.get(lanes) ?? [];
  const led = holds.find(hold => Math.abs(hold.cards.scrollTop - hold.at) > 1);
  if (led) lanes.scrollTop = led.from + led.cards.scrollTop;
  for (const hold of holds) {
    hold.cards.scrollTop = Math.max(0, Math.min(lanes.scrollTop - hold.from, hold.over));
    hold.at = hold.cards.scrollTop;
  }
}

/** The heights at which a box of text ends under a whole line, nothing of the next one in sight, from the first line on
 * (as it stands, scrolled or not). */
function lineEnds(box: HTMLElement): number[] {
  const top = box.getBoundingClientRect().top + box.clientTop - box.scrollTop, lines: Array<{top: number; bottom: number}> = [];
  const texts = document.createTreeWalker(box, NodeFilter.SHOW_TEXT), range = document.createRange();
  while (texts.nextNode()) {
    range.selectNodeContents(texts.currentNode);
    for (const line of range.getClientRects?.() ?? []) if (line.width > 0) lines.push({top: line.top - top, bottom: line.bottom - top});
  }
  const ends = [...new Set(lines.map(line => Math.ceil(line.bottom)))].sort((a, b) => a - b);
  // (The boxes of two lines may touch by a px.)
  return ends.filter(end => !lines.some(line => line.top < end - 1.5 && line.bottom > end + .5));
}
/** The highest of `ends` in `height` px: the first where none is, `height` itself for a text without lines. */
const wholeLines = (ends: number[], height: number) => !ends.length ? height : ends.filter(end => end <= height).pop() ?? ends[0];

/** Ends the text's box at `height`; with all its lines in sight, only the space under them cut, it needs no scroll bar. */
function capText(text: HTMLElement, lines: number[], height: number): void {
  setProperty(text, 'max-height', `${Math.floor(height)}px`);
  setProperty(text, 'overflow-y', lines.length > 0 && height >= lines[lines.length - 1] ? 'hidden' : null);
}

/** Where the n-th of a box's items ends, from the box's top (its natural height when it has fewer). */
function endOf(box: HTMLElement, selector: string, count: number, after = 0): number {
  const items = [...box.querySelectorAll<HTMLElement>(selector)];
  const item = items[Math.min(count, items.length) - 1];
  if (!item) return natural(box);
  return Math.min(natural(box), item.getBoundingClientRect().bottom - box.getBoundingClientRect().top + box.scrollTop + after);
}

function setCap(box: HTMLElement | null, height: number | null) {
  if (!box) return;
  const value = height === null ? '' : `${height}px`;
  if (box.style.maxHeight !== value) box.style.maxHeight = value;
  if (box.classList.contains('mapping-scrolls') !== (height !== null)) box.classList.toggle('mapping-scrolls', height !== null);
}

function setProperty(element: HTMLElement | null, name: string, value: string | null) {
  if (!element) return;
  if (value === null) { if (element.style.getPropertyValue(name)) element.style.removeProperty(name); }
  else if (element.style.getPropertyValue(name) !== value) element.style.setProperty(name, value);
}

/** The lanes' cards, or the opened part's rows, at their looser measures (the stylesheet's), or not. */
function loosen(side: HTMLElement, what: 'roomy-lanes' | 'roomy-part' | 'snug-part', on: boolean) { if (side.classList.contains(what) !== on) side.classList.toggle(what, on); }
/** The suggestion's text, while its fold is open. */
const openedText = (side: HTMLElement) => side.querySelector<HTMLElement>('.mapping-apply .disclosure[open] > .disclosure-content');
/** Shows every mesh no part shows again (`foldMissing` hid some, or `scrollMissing` gave them a box that scrolls). */
function unfoldMissing(side: HTMLElement): void {
  setCap(side.querySelector<HTMLElement>('.mapping-missing-chips'), null);
  const lane = side.querySelector<HTMLElement>('.mapping-lane.missing.folded');
  if (!lane) return;
  lane.classList.remove('folded');
  for (const chip of lane.querySelectorAll('.mapping-chip[data-over]')) chip.removeAttribute('data-over');
}
/** Puts the meshes no part shows on two lines, with a count of those left out and the lane's button on them; says
 * whether that took any height. Not once the user asked to see them all. */
function foldMissing(side: HTMLElement): boolean {
  const lane = side.querySelector<HTMLElement>('.mapping-lane.missing:not([data-all])'), cards = lane?.querySelector<HTMLElement>('.mapping-lane-cards');
  const more = cards?.querySelector<HTMLElement>('.mapping-more'), chips = [...cards?.querySelectorAll<HTMLElement>('.mapping-chip') ?? []];
  if (!lane || !cards || !more || chips.length < 2) return false;
  const two = 2 * chips[0].offsetHeight + (parseFloat(getComputedStyle(cards).rowGap) || 0) + 2;
  if (cards.offsetHeight <= two) return false;
  lane.classList.add('folded');
  for (let shown = chips.length - 1; shown > 0; shown--) {
    chips[shown].setAttribute('data-over', '');
    more.textContent = `+${chips.length - shown}`;
    if (cards.offsetHeight <= two) break;
  }
  return true;
}
/** Gives the opened list of the meshes no part shows a box of whole lines that scrolls, its two buttons under it, with
 * as many lines as `fits` allows (one at least). */
function scrollMissing(side: HTMLElement, fits: () => boolean): void {
  const box = side.querySelector<HTMLElement>('.mapping-lane.missing[data-all] .mapping-missing-chips'), chip = box?.querySelector<HTMLElement>('.mapping-chip');
  if (!box || !chip) return;
  // (Its rows are read once it is a box: before, its chips stand in the lane's own rows.)
  setCap(box, 0);
  const line = chip.offsetHeight, gap = parseFloat(getComputedStyle(box).rowGap) || 0;
  let lines = Math.round((box.scrollHeight + gap) / (line + gap));
  if (lines < 2) { setCap(box, null); return; }
  do { lines -= 1; setCap(box, lines * line + (lines - 1) * gap); } while (!fits() && lines > 1);
}
/** Takes off everything an earlier fit gave the right column's boxes beyond their own heights. */
/** What stands in the opened part as one row and is never shown in part, and the frames round several of them. */
const PART_ROWS = 'h3, button, label, summary, p, li, strong, small, .mapping-drawer-none', PART_FRAMES = '.mapping-drawer-own, .mapping-own-parts, .mapping-lod-fold';
/** Ends an opened part that scrolls under a whole row, be it a line of meshes, a piece or a fold: what would show of the
 * next one is covered (`--part-rest`), so that room stands empty at its lower edge. */
function endPartWhole(drawer: HTMLElement): void {
  const height = drawer.clientHeight, top = drawer.getBoundingClientRect().top + drawer.clientTop - drawer.scrollTop;
  const span = (element: Element) => { const at = element.getBoundingClientRect(); return {top: at.top - top, bottom: at.bottom - top}; };
  const seen = (element: Element) => element.checkVisibility?.() ?? true;
  const rows = [...drawer.querySelectorAll(PART_ROWS)].filter(seen).map(span);
  // A frame shows with its first row, a folded one as a whole.
  for (const frame of drawer.querySelectorAll(PART_FRAMES)) {
    const {top: from, bottom: to} = span(frame), inside = rows.filter(row => row.top >= from && row.bottom <= to + .5);
    const first = Math.min(...inside.map(row => row.bottom)), more = inside.some(row => row.top >= first - .5);
    rows.push({top: from, bottom: more ? first : to});
  }
  let end = height;
  for (let cut; (cut = rows.filter(row => row.top < end - .5 && row.bottom > end + .5)).length;) end = Math.min(...cut.map(row => row.top));
  // (A row higher than the part itself has no whole end.)
  if (end <= 0) return;
  if (end < height) setProperty(drawer, '--part-rest', `${Math.ceil(height - end)}px`);
  // The label of a row that goes on under the edge stands at its first line, not across the edge at its middle.
  for (const row of drawer.querySelectorAll(':scope > .mapping-drawer-row')) if (span(row).top < end && span(row).bottom > end + .5) row.classList.add('mapping-row-cut');
}
function tighten(side: HTMLElement, lanes: HTMLElement | null, drawer: HTMLElement | null) {
  setProperty(drawer, 'min-height', null); setProperty(drawer, '--part-rest', null); for (const row of drawer?.querySelectorAll('.mapping-row-cut') ?? []) row.classList.remove('mapping-row-cut'); setProperty(side.querySelector<HTMLElement>(':scope > .mapping-levels'), 'margin-top', null); for (const name of ['max-height', 'margin-bottom', 'overflow-y']) setProperty(openedText(side), name, null);
  for (const name of ['--lane-height', '--slim-lane-height', '--lanes-room']) setProperty(lanes, name, null);
  loosen(side, 'roomy-lanes', false); loosen(side, 'roomy-part', false); loosen(side, 'snug-part', false);
  unfoldMissing(side);
  releaseLanes(lanes);
}

/** The left column as it was last fitted: for what room and contents, and how high it came out. */
const lefts = new WeakMap<HTMLElement, {key: string; height: number}>();
/** Fits the view's column to `available` px. It measures the column at a few widths, so it does nothing while the
 * room, the texts and the height are those of the last time. */
function fitView(grid: HTMLElement, view: HTMLElement, available: number): void {
  const canvas = view.querySelector<HTMLElement>('.mapping-canvas, .studio-view-wait');
  if (!canvas) return;
  const notes = view.querySelector<HTMLElement>('.mapping-view-notes');
  // (The column's content, not its box: the grid row stretches the box to the taller column.)
  const height = () => Math.max(0, ...[...view.children].map(child => child.getBoundingClientRect().bottom)) - view.getBoundingClientRect().top;
  const key = `${available} ${grid.clientWidth} ${canvas.className} ${view.textContent}`, last = lefts.get(grid);
  if (last && last.key === key && Math.abs(last.height - height()) < 1 && grid.style.getPropertyValue('--mapping-fit')) return;
  setCap(notes, null); setProperty(grid, '--mapping-view-height', null);
  const {width, view: left} = squareRoom({
    room: available, widest: Math.min(SQUARE_MAX, Math.floor(grid.clientWidth * SQUARE_SHARE)),
    rest: width => { setProperty(grid, '--mapping-fit', `${width}px`); return height() - canvas.offsetHeight; },
  });
  setProperty(grid, '--mapping-fit', `${width}px`);
  if (notes && left < VIEW_LOW) setCap(notes, Math.max(NOTES_LOW, Math.floor(notes.offsetHeight - (VIEW_LOW - left))));
  setProperty(grid, '--mapping-view-height', `${Math.max(VIEW_LOW, left)}px`);
  lefts.set(grid, {key, height: height()});
}

/** How far under the window's room the columns ended when they were last fitted, for the same window and contents. */
const lowered = new WeakMap<HTMLElement, {key: string; more: number; bar: boolean}>();
/** Measures both columns and writes what changed (call through requestFit). */
export function fitSide(side: HTMLElement | null): void {
  if (!side) return;
  const grid = side.closest<HTMLElement>('.mapping-grid');
  const view = grid?.querySelector<HTMLElement>(':scope > .mapping-view-slot') ?? null;
  const lanes = side.querySelector<HTMLElement>('.mapping-lanes');
  const drawer = side.querySelector<HTMLElement>(':scope > .mapping-drawer');
  if (!sharesRoom()) {
    setCap(lanes, null); setCap(drawer, null); tighten(side, lanes, drawer); setProperty(grid, '--mapping-fit', null);
    setProperty(grid, '--mapping-view-height', null); setCap(view?.querySelector<HTMLElement>('.mapping-view-notes') ?? null, null);
    countMeshes(side);
    return;
  }
  const area = scrollArea(side);
  // The fit takes the height of a scrolled box off and gives it back: each stays where it was scrolled to.
  const scrolled = [...side.querySelectorAll<HTMLElement>('.mapping-lanes, .mapping-missing-chips, .disclosure-content')].filter(box => box.scrollTop > 0).map(box => [box, box.scrollTop] as const);
  // Measured at the width the fitted page has: a scroll bar the page shows only until it is fitted takes none of it.
  // (Where the page has to scroll, its bar is there while the columns are measured.)
  const overflow = area.style.overflowY, at = area.scrollTop;
  try {
    const page = area === document.scrollingElement || area === document.documentElement;
    const top = side.getBoundingClientRect().top - (page ? 0 : area.getBoundingClientRect().top) + area.scrollTop;
    const key = `${Math.round(top)} ${window.innerHeight} ${area.clientHeight} ${area.clientWidth} ${side.querySelectorAll('[open]').length} ${side.textContent} ${view?.textContent}`;
    const last = lowered.get(side);
    let more = last?.key === key ? last.more : 0, bar = last?.key === key ? last.bar : true;
    const width = () => { area.style.overflowY = more > 0 && bar ? 'scroll' : 'hidden'; };
    for (let pass = 1; pass <= FIT_PASSES; pass++) {
      width();
      const missing = fitColumns(side, area, grid, view, lanes, drawer, more, pass === FIT_PASSES);
      if (missing <= 0) break;
      more += Math.ceil(missing);
    }
    // The foot bar may give those px itself: then the page shows no scroll bar. Columns that end apart in
    // the width that leaves are fitted to it.
    const over = () => area.scrollHeight - area.clientHeight;
    const again = (shown: boolean, under: number) => { bar = shown; more = under; width(); fitColumns(side, area, grid, view, lanes, drawer, more, true); };
    const whole = more;
    const apart = () => {
      area.style.overflowY = 'hidden';
      const off = Math.abs(((grid && lefts.get(grid)?.height) || 0) - side.getBoundingClientRect().height);
      width();
      return off > 2;
    };
    // (Those px were rounded up, which alone can make the page one px too high.)
    if (more > 0 && bar && over() <= 1 && apart()) again(false, whole);
    if (more > 1 && !bar && over() > 0) again(false, more - 1);
    if (more > 0 && !bar && over() > 0) again(true, whole);
    lowered.set(side, {key, more, bar});
  } finally { area.style.overflowY = overflow; }
  if (area.scrollTop !== at) area.scrollTop = at;
  for (const [box, top] of scrolled) if (box.scrollTop !== top) box.scrollTop = top;
  // (Where the fit left the held cards is no scrolling of theirs: they come to the bar, not the bar to them.)
  if (lanes) { for (const hold of held.get(lanes) ?? []) hold.at = hold.cards.scrollTop; followLanes(lanes); }
  countMeshes(side);
}

/** Fits the columns to the window's room and `more` px under it (the page scrolls by those). Returns the px missing for the
 * least each box keeps, having set no height then, or 0 when it has fitted them; the `last` call always fits. */
function fitColumns(side: HTMLElement, area: HTMLElement, grid: HTMLElement | null, view: HTMLElement | null, lanes: HTMLElement | null, drawer: HTMLElement | null, more: number, last: boolean): number {
  const page = area === document.scrollingElement || area === document.documentElement;
  const top = side.getBoundingClientRect().top - (page ? 0 : area.getBoundingClientRect().top) + area.scrollTop;
  const seen = page ? window.innerHeight : area.clientHeight;
  // The sticking bar takes its height and its top margin as the page's CSS has it (data-foot-top is what the kit's
  // placeFootBar added to it, or took from it), plus the grid's bottom margin.
  const bar = side.closest('.mapping-step')?.querySelector<HTMLElement>('.studio-action-bar.at-foot');
  const sticks = Boolean(bar && getComputedStyle(bar).position === 'sticky');
  const px = (value: string) => parseFloat(value) || 0;
  const gap = bar && sticks ? px(getComputedStyle(bar).marginTop) - (Number(bar.dataset.footTop) || 0) + (grid ? px(getComputedStyle(grid).marginBottom) : 0) : FOOT_GAP;
  // (One px less, for the parts of a px the boxes' whole heights leave out.)
  let available = Math.floor(seen - top - (bar && sticks ? bar.offsetHeight : 0) - gap) - 1 + more;

  // Left first: its width is what the right column's rows wrap at.
  if (grid && view) fitView(grid, view, available);
  // (A view at its lowest may end under the window: the page scrolls by that too, and the right column has the room.)
  const under = ((grid && lefts.get(grid)?.height) || 0) - available;
  if (under >= 1) { if (!last) return under; available += Math.floor(under); }

  // Right: the column with its boxes at their natural heights (what an earlier fit added is taken off first).
  tighten(side, lanes, drawer);
  const lanesH = natural(lanes);
  let drawerH = natural(drawer);
  const roomNow = () => available - (side.offsetHeight - (lanes?.offsetHeight ?? 0) - (drawer?.offsetHeight ?? 0));
  // (The suggestion's opened text shows whole lines, also at the most the stylesheet gives it.)
  const text = openedText(side), lines = text ? lineEnds(text) : [];
  if (text && text.scrollHeight > text.clientHeight) capText(text, lines, wholeLines(lines, text.offsetHeight));
  let room = roomNow();
  const low = drawer ? endOf(drawer, ':scope > .mapping-drawer-row', 1, ROW_GAP) : 0;
  let least = wholeLines(lines, TEXT_LEAST);
  const give = () => text ? Math.max(0, text.offsetHeight - least) : 0;
  let stops = laneEnds(lanes, 0);
  const shareNow = () => {
    stops = laneEnds(lanes, room + give() - low);
    return shareWhole({
      room, text: give(), drawer: drawerH, ends: stops.ends, rows: stops.rows, least: stops.least,
      lanesFloor: lanes ? endOf(lanes, ':scope > .mapping-lane', 2) : 0,
      drawerFloor: drawer ? endOf(drawer, ':scope > .mapping-drawer-row', 2, 14) : 0,
      drawerLow: low, drawerHead: drawer ? endOf(drawer, ':scope > .mapping-drawer-head', 1, ROW_GAP) : 0,
    });
  };
  let share = shareNow();
  // An opened part short of a few px: its rows stand closer instead, where that shows it whole.
  if (drawer && share.drawer !== null) {
    loosen(side, 'snug-part', true);
    const own = drawerH, snug = natural(drawer);
    if (snug <= share.drawer) { drawerH = snug; share = shareNow(); }
    if (share.drawer !== null) { loosen(side, 'snug-part', false); if (drawerH !== own) { drawerH = own; share = shareNow(); } }
  }
  // An opened part left with its head alone: the meshes no part shows go on two lines, then the
  // opened text gives a little more, if that gives it its Action row.
  const headOnly = () => share.drawer !== null && share.drawer < Math.floor(low);
  if (headOnly()) {
    if (foldMissing(side)) { room = roomNow(); share = shareNow(); }
    if (headOnly()) { least = wholeLines(lines, TEXT_LOW); share = shareNow(); }
    if (headOnly()) scrollMissing(side, () => { room = roomNow(); share = shareNow(); return !headOnly(); });
  }
  // Still too little (a notice stands over the page, or the window is low): the page scrolls by what is missing.
  // (A head alone is always short of something, be it a part of a px.)
  const missing = headOnly() ? Math.max(1, stops.least + Math.min(drawerH, low) - room - give()) : -share.left;
  if (missing >= 1 && !last) return missing;

  // The text ends under a whole line. What that leaves goes to the opened part where it shows more of it than an edge,
  // or else stays under the text.
  let part = share.drawer, left = share.left;
  if (text && share.text > 0) {
    const height = text.offsetHeight - share.text, whole = Math.min(height, wholeLines(lines, height)), rest = height - whole;
    capText(text, lines, whole);
    if (part === null) left += rest;
    else if (part + rest >= drawerH) { left += part + rest - drawerH; part = null; }
    else if (part + rest - low >= ROW_SEEN) part = Math.floor(part + rest);
    else if (rest >= 1) setProperty(text, 'margin-bottom', `${Math.floor(rest)}px`);
  }

  // Then writes, each only when it changes.
  setCap(lanes, share.lanes);
  // (A lane higher than the box ends under one of its rows with its frame, and its cards pass in it.)
  if (lanes && share.lanes !== null) holdLanes(lanes, share.lanes, stops.still, stops.rows.includes(share.lanes) ? stops.end - share.lanes : 0);
  setCap(drawer, part);
  if (drawer && part !== null) endPartWhole(drawer);
  // An opened part shown whole under a list or a text that is cut: its frame takes what those leave.
  if (drawer && (share.lanes !== null || share.text > 0) && part === null && left >= 1) setProperty(drawer, 'min-height', `${Math.floor(drawerH + left)}px`);
  let spare = room - lanesH - drawerH;
  if (!lanes || spare <= 0) return 0;
  // Looser measures only where all of them fit.
  const boxes = () => lanes.offsetHeight + (drawer?.offsetHeight ?? 0);
  const loosened = (...what: Array<'roomy-lanes' | 'roomy-part'>) => {
    const before = boxes();
    for (const name of what) loosen(side, name, true);
    const more = boxes() - before;
    if (more <= spare) spare -= more; else for (const name of what) loosen(side, name, false);
  };
  if (LANES_THAT_GROW === 'all') loosened('roomy-lanes', 'roomy-part'); else loosened('roomy-lanes');
  const all = [...lanes.querySelectorAll<HTMLElement>(':scope > .mapping-lane')];
  const growing = LANES_THAT_GROW === 'all' ? all : all.filter(lane => !lane.classList.contains('slim'));
  if (LANES_THAT_GROW === 'all' && all.length === 1) setProperty(lanes, '--lanes-room', `${Math.floor(lanes.offsetHeight + spare)}px`);
  else if (growing.length) {
    const before = lanes.offsetHeight, heights = growing.map(lane => lane.offsetHeight);
    const level = LANES_THAT_GROW === 'all' ? levelLanes(heights, spare) : comfortableLanes(heights, spare);
    setProperty(lanes, '--lane-height', `${level}px`);
    if (LANES_THAT_GROW === 'all') setProperty(lanes, '--slim-lane-height', `${level}px`);
    spare -= lanes.offsetHeight - before;
  }
  if (LANES_THAT_GROW !== 'cards') return 0;
  if (!side.classList.contains('snug-part')) loosened('roomy-part');
  const foot = grid ? lefts.get(grid)?.height ?? 0 : 0, short = foot - side.getBoundingClientRect().height;
  if (drawer && short > 0 && short <= FRAME_TAKES) setProperty(drawer, 'min-height', `${drawer.getBoundingClientRect().height + short}px`);
  else if (short > 0) setProperty(side.querySelector<HTMLElement>(':scope > .mapping-levels'), 'margin-top', `${short}px`);
  return 0;
}

const heights = new WeakMap<HTMLElement, number>();
/** Fits the columns at once, for a layout effect: when that changes the page's height, the foot bar (which was placed
 * for the page before the fit) is placed again before the paint too, so no frame shows a scroll bar. */
export function fitNow(side: HTMLElement | null): void {
  fitSide(side);
  const grid = side?.closest<HTMLElement>('.mapping-grid'), area = side?.closest('main');
  const bar = side?.closest('.mapping-step')?.querySelector<HTMLElement>('.studio-action-bar.at-foot');
  if (!grid || !area || !bar || !sharesRoom() || heights.get(grid) === grid.offsetHeight) return;
  heights.set(grid, grid.offsetHeight);
  if (getComputedStyle(bar).position === 'sticky' && placeFootBar(bar, area, true)) fitSide(side);
}

const pending = new WeakMap<HTMLElement, number>();
/** Fits the columns in the next animation frame; calls before it runs are merged into one. */
export function requestFit(side: HTMLElement | null): void {
  if (!side || pending.has(side) || typeof requestAnimationFrame !== 'function') return;
  pending.set(side, requestAnimationFrame(() => { pending.delete(side); fitSide(side); }));
}

/** Keeps the columns fitted while the window, the columns' boxes or a fold inside them change; returns the undo. */
export function keepSideFitted(side: HTMLElement): () => void {
  const later = () => requestFit(side);
  const resize = typeof ResizeObserver === 'function' ? new ResizeObserver(later) : null;
  // (What stands over the page, such as a notice, takes its height from the columns.)
  const area = side.closest('main'), over = [...area?.children ?? []].filter(element => !element.contains(side));
  const view = side.closest('.mapping-grid')?.querySelector(':scope > .mapping-view-slot');
  for (const element of [side, ...side.children, ...(view ? [view, ...view.children] : []), ...over]) resize?.observe(element);
  // A fold is fitted as it opens or closes: its attribute is seen before the paint, its event only after it.
  const folds = typeof MutationObserver === 'function' ? new MutationObserver(() => fitNow(side)) : null;
  folds?.observe(side, {attributes: true, attributeFilter: ['open'], subtree: true});
  const notices = typeof MutationObserver === 'function' ? new MutationObserver(later) : null;
  if (area) notices?.observe(area, {childList: true});
  const follow = () => { const lanes = side.querySelector<HTMLElement>('.mapping-lanes'); if (lanes) followLanes(lanes); };
  side.addEventListener('scroll', follow, true);
  // (Not for a click: the card would move from under the pointer before the button is let go.)
  const reveal = (event: FocusEvent) => {
    const control = event.target as HTMLElement, lanes = control.closest<HTMLElement>('.mapping-lanes');
    if (lanes && control.matches(':focus-visible')) revealCard(lanes, control);
  };
  side.addEventListener('focusin', reveal);
  window.addEventListener('resize', later);
  return () => {
    const frame = pending.get(side);
    if (frame !== undefined) { cancelAnimationFrame(frame); pending.delete(side); }
    resize?.disconnect(); folds?.disconnect(); notices?.disconnect(); side.removeEventListener('scroll', follow, true); side.removeEventListener('focusin', reveal); window.removeEventListener('resize', later);
  };
}
