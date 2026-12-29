import { describe, expect, it } from "vitest";
import { roomToBar } from "./roomToBar";

const rect = (top: number, bottom: number) => ({ top, bottom, left: 0, right: 100, width: 100, height: bottom - top, x: 0, y: top, toJSON: () => ({}) }) as DOMRect;

/** A scroll area 1000 px high (scrolled 200 px) holding a card with 20 px padding, the element in it, and the bar. */
function page(sticking: boolean) {
  const area = document.createElement("main");
  const card = document.createElement("div");
  card.style.paddingBottom = "20px";
  card.style.borderBottom = "1px solid";
  const element = document.createElement("div");
  const bar = document.createElement("footer");
  bar.className = "studio-action-bar at-foot";
  bar.style.marginTop = "18px";
  card.append(element);
  area.append(card, bar);
  document.body.append(area);
  Object.defineProperty(area, "clientHeight", { value: 1000 });
  Object.defineProperty(area, "scrollTop", { value: 200 });
  area.getBoundingClientRect = () => rect(0, 1000);
  element.getBoundingClientRect = () => rect(100, 400); // 300 px into the page at its top position
  element.getClientRects = () => [rect(100, 400)] as unknown as DOMRectList;
  bar.getClientRects = () => [rect(934, 1000)] as unknown as DOMRectList;
  if (sticking) area.style.setProperty("--studio-foot-h", "66px");
  return { area, element, bar };
}

describe("The room above the page's foot bar", () => {
  it("is the area's height less the bar, its top margin, the element's top in the page and the boxes closing below it", () => {
    const { area, element } = page(true);
    // 1000 - 66 bar - 18 margin - 300 top - 21 (card padding and border) - 40 below
    expect(roomToBar(element, 40)).toBe(555);
    area.remove();
  });

  it("goes down to the bar itself where the boxes around the element may lie behind the bar", () => {
    const { area, element } = page(true);
    // 1000 - 66 bar - 300 top - 6 below; no bar margin, no padding or border of the card
    expect(roomToBar(element, 6, true)).toBe(628);
    area.style.removeProperty("--studio-foot-h");
    expect(roomToBar(element, 6, true)).toBeNull();
    area.remove();
  });

  it("does not count the room the kit adds above the bar on a short page", () => {
    const { area, element, bar } = page(true);
    bar.style.marginTop = "118px";
    bar.dataset.footTop = "100";
    expect(roomToBar(element)).toBe(595);
    area.remove();
  });

  it("is not given while the bar does not stick", () => {
    const { area, element } = page(false);
    expect(roomToBar(element)).toBeNull();
    area.remove();
  });
});

describe("The lines under a view", () => {
  it("count each later sibling's height, its margins and the box's row gap; one drawn out of the flow does not count", async () => {
    const { followingHeight } = await import("./roomToBar");
    const box = document.createElement("section");
    box.style.rowGap = "10px";
    const view = document.createElement("div"), line = document.createElement("p"), mark = document.createElement("span");
    line.style.marginTop = "2px";
    mark.style.position = "absolute";
    box.append(view, line, mark);
    document.body.append(box);
    line.getBoundingClientRect = () => rect(0, 19);
    line.getClientRects = () => [rect(0, 19)] as unknown as DOMRectList;
    mark.getClientRects = () => [rect(0, 30)] as unknown as DOMRectList;
    expect(followingHeight(view)).toBe(31);
    box.remove();
  });
});
