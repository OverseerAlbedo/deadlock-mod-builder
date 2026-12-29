import { renderHook, waitFor } from "@testing-library/react";
import { Texture } from "three";
import { beforeEach, expect, it, vi } from "vitest";
import type { FitAnswer } from "./objectCatalog";
import { objectLook, useObjectTextures } from "./objectLook";
import type { ObjectFitView } from "./objectTypes";

const native = vi.hoisted(() => ({ previewImage: vi.fn(), fileStamps: vi.fn() }));
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), api: native }));
const [WOOD, PLAIN] = ["models/x/wood.vmat", "models/x/plain.vmat"];
const answer = (target: string): FitAnswer => ({
  view: { target, yours_materials: { [WOOD]: { image: "C:/p/wood.png", color: [1, 1, 1] }, [PLAIN]: { color: [0.2, 0.4, 0.6] } } } as unknown as ObjectFitView,
  game: [], yours: new ArrayBuffer(4),
});
let time = 1;
beforeEach(() => {
  time = 1;
  native.previewImage.mockReset().mockResolvedValue(new ArrayBuffer(1));
  native.fileStamps.mockReset().mockImplementation(async (paths: string[]) => paths.map(() => ({ len: 1, modified_ms: time })));
});

it("draws each material with its image or its colour, and the plain colour where neither can be told", () => {
  const map = new Texture(), a = answer("a");
  expect(objectLook(a, WOOD, true, { [WOOD]: map }, true)).toEqual({ map, color: [1, 1, 1] });
  expect(objectLook(a, PLAIN, true, {}, false)).toEqual({ map: null, color: [0.2, 0.4, 0.6] });
  expect(objectLook(a, WOOD, true, {}, true)).toBeNull();
  expect(objectLook(a, WOOD, true, { [WOOD]: map }, false)).toBeNull();
  expect(objectLook(a, "other", true, {}, true)).toBeNull();
  expect(objectLook(a, PLAIN, false, {}, true)).toBeNull();
});
it("keeps an image over a new answer and reads it again once its file is another", async () => {
  const decode = vi.fn(async () => new Texture());
  const view = renderHook(({ a }) => useObjectTextures(a, true, decode), { initialProps: { a: answer("b") } });
  await waitFor(() => expect(view.result.current[WOOD]).toBeDefined());
  const first = view.result.current[WOOD];
  expect(native.previewImage.mock.calls.map((call) => call[0])).toEqual(["C:/p/wood.png"]);
  view.rerender({ a: answer("b") });
  await waitFor(() => expect(native.fileStamps).toHaveBeenCalledTimes(2));
  expect(view.result.current[WOOD]).toBe(first);
  time = 2;
  view.rerender({ a: answer("b") });
  await waitFor(() => expect(view.result.current[WOOD]).not.toBe(first));
  expect(native.previewImage).toHaveBeenCalledTimes(2);
});
it("reads no image where the game draws a material of its own, and draws without one that cannot be read", async () => {
  const off = renderHook(() => useObjectTextures(answer("c"), false, async () => new Texture()));
  expect(off.result.current).toEqual({});
  expect(native.fileStamps).not.toHaveBeenCalled();
  native.previewImage.mockRejectedValue({ kind: "validation", message: "No image" });
  const a = answer("d");
  const failed = renderHook(() => useObjectTextures(a, true, async () => new Texture()));
  await waitFor(() => expect(native.previewImage).toHaveBeenCalled());
  expect(failed.result.current).toEqual({});
});
