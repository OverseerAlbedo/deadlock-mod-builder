/** The Texture view while a color can be picked: the image under the pointer is read once per
 * frame as the pointer moves and once more when it has come to rest, and the outline of what the
 * pointer is on is the soft one. The image is a small fake texture (jsdom has no 2D canvas). */
import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ColorTextureView } from "./ColorTextureView";
import { REST_MS } from "./colorHover";
import { PLAIN } from "./colorPixels";
import { withDefaults } from "./heroColorRanges";
import type { Pixels } from "./colorImages";

/** Rows of blue, blue, red and grey (4 × 4), drawn in a 40 × 40 box: 10 × larger. */
const rows = [[61, 111, 214], [61, 111, 214], [200, 50, 58], [128, 128, 128]];
const image = { data: new Uint8ClampedArray(rows.flatMap((p) => [...p, 255, ...p, 255, ...p, 255, ...p, 255])), width: 4, height: 4 };
const pixels = { width: 4, height: 4, scaled: false, full: image, small: image, source: null } as unknown as Pixels;
/** One animation frame of the fake clock. */
const FRAME = 16;
const pass = (ms: number) => act(() => { vi.advanceTimersByTime(ms); });

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "requestAnimationFrame", "cancelAnimationFrame"] });
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue({ left: 0, top: 0, width: 40, height: 40, right: 40, bottom: 40, x: 0, y: 0, toJSON: () => ({}) } as DOMRect);
});
afterEach(() => { cleanup(); vi.useRealTimers(); vi.restoreAllMocks(); });

type Props = Parameters<typeof ColorTextureView>[0];
function show(props: Partial<Props> = {}) {
  const point = vi.fn<NonNullable<Props["point"]>>();
  const pick = vi.fn<Props["pick"]>();
  const { container } = render(
    <ColorTextureView label="coat" originalLabel="Game" url="blob:test" pixels={pixels} original={PLAIN} yours={PLAIN} tint={[1, 1, 1]} originalTint={[1, 1, 1]}
      picking pick={pick} point={point} loading={false} error="" live={false} approximate={false} cssFilter={() => undefined} {...props} />,
  );
  return { point, pick, container, stages: container.querySelectorAll<HTMLElement>(".color-texture-stage") };
}
const red = { color: [200, 50, 58], u: 0.375, v: 0.625, clientX: 15, clientY: 25 };

describe("Colors: pointing at the image in the Texture view", () => {
  it("reads what the pointer is on once per frame while it moves, and once more when it rests", () => {
    const { point, pick, stages } = show();
    fireEvent.pointerMove(stages[0], { clientX: 5, clientY: 5 });
    fireEvent.pointerMove(stages[0], { clientX: 15, clientY: 25 });
    expect(point).not.toHaveBeenCalled();
    pass(FRAME);
    // One reading for the frame, of the place the pointer has reached: read as a click reads it.
    expect(point).toHaveBeenCalledTimes(1);
    expect(point).toHaveBeenLastCalledWith({ ...red, resting: false });
    pass(REST_MS - 1);
    expect(point).toHaveBeenCalledTimes(1);
    pass(1);
    expect(point).toHaveBeenCalledTimes(2);
    expect(point).toHaveBeenLastCalledWith({ ...red, resting: true });
    // Pointing picks nothing.
    expect(pick).not.toHaveBeenCalled();
  });
  it("waits anew when the pointer moves on before it has rested", () => {
    const { point, stages } = show();
    fireEvent.pointerMove(stages[0], { clientX: 5, clientY: 5 });
    pass(FRAME);
    pass(REST_MS / 2);
    fireEvent.pointerMove(stages[0], { clientX: 15, clientY: 25 });
    pass(FRAME);
    expect(point).toHaveBeenCalledTimes(2);
    expect(point).toHaveBeenLastCalledWith({ ...red, resting: false });
    // The first place is never read at rest: its wait ended with the move.
    pass(REST_MS - FRAME);
    expect(point).toHaveBeenCalledTimes(2);
    pass(FRAME);
    expect(point).toHaveBeenCalledTimes(3);
    expect(point).toHaveBeenLastCalledWith({ ...red, resting: true });
  });
  it("reports nothing once the pointer leaves an image, and drops the reading it was waiting for", () => {
    const { point, stages } = show();
    fireEvent.pointerMove(stages[0], { clientX: 5, clientY: 5 });
    pass(FRAME);
    expect(point).toHaveBeenLastCalledWith({ color: [61, 111, 214], u: 0.125, v: 0.125, clientX: 5, clientY: 5, resting: false });
    fireEvent.pointerLeave(stages[0]);
    expect(point).toHaveBeenCalledTimes(2);
    expect(point).toHaveBeenLastCalledWith(null);
    pass(REST_MS * 2);
    expect(point).toHaveBeenCalledTimes(2);
    // The same on the Yours image, also when the pointer leaves before the frame.
    fireEvent.pointerMove(stages[1], { clientX: 5, clientY: 35 });
    fireEvent.pointerLeave(stages[1]);
    expect(point).toHaveBeenCalledTimes(3);
    expect(point).toHaveBeenLastCalledWith(null);
    pass(REST_MS * 2);
    expect(point).toHaveBeenCalledTimes(3);
    // A pointer that was never on the image has nothing to take back.
    fireEvent.pointerLeave(stages[1]);
    expect(point).toHaveBeenCalledTimes(3);
  });
  it("reads nothing while a button is held or no color can be picked, and nothing beside the image", () => {
    const { point, stages } = show();
    fireEvent.pointerMove(stages[0], { clientX: 5, clientY: 5, buttons: 1 });
    pass(FRAME + REST_MS);
    expect(point).not.toHaveBeenCalled();
    // In the image's box but off the image itself.
    fireEvent.pointerMove(stages[0], { clientX: 45, clientY: 5 });
    pass(FRAME);
    expect(point).toHaveBeenLastCalledWith(null);
    cleanup();
    const off = show({ picking: false });
    expect(off.stages[0]).not.toHaveClass("picking");
    fireEvent.pointerMove(off.stages[0], { clientX: 5, clientY: 5 });
    pass(FRAME + REST_MS);
    expect(off.point).not.toHaveBeenCalled();
  });
  it("outlines what the pointer is on with the soft outline, and a pick with the usual one", () => {
    const range = withDefaults({ hue: 220, hue_width: 20 });
    const pointed = show({ selection: { range, color: [0.24, 0.95, 1], soft: true } });
    const soft = pointed.container.querySelectorAll("canvas.color-texture-selection");
    expect(soft).toHaveLength(2);
    for (const canvas of soft) expect(canvas).toHaveClass("soft");
    cleanup();
    const picked = show({ selection: { range, color: [0.24, 0.95, 1] } });
    const usual = picked.container.querySelectorAll("canvas.color-texture-selection");
    expect(usual).toHaveLength(2);
    for (const canvas of usual) expect(canvas).not.toHaveClass("soft");
    cleanup();
    expect(show().container.querySelector("canvas.color-texture-selection")).toBeNull();
  });
});
