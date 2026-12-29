import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ComponentCatalog } from "../components/AssetCatalog";
import type { Project } from "../models";

const native = vi.hoisted(() => ({ heroScene: vi.fn(), discoverExtras: vi.fn() }));
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), api: native }));
import { heroAssetsLoaded } from "./assetRound";
import { forgetScene, heroSceneKey, loadHeroScene, useScene } from "./colorScenes";

const PAK = "C:/game/pak01_dir.vpk";
let count = 0, project: Project, key: string;
const load = vi.fn();
const lists = (sum = "a", unread = 0) => ({ hero_path: project.original_model, icons: [], audio: [], effects: [{ original_sha256: sum }], unread }) as unknown as ComponentCatalog;
/** The page opened once; how often the view was loaded until now. */
async function open() {
  const page = renderHook(() => useScene(key, load, true));
  await act(async () => { await Promise.resolve(); });
  page.unmount();
  return load.mock.calls.length;
}
beforeEach(() => {
  cleanup(); vi.clearAllMocks();
  project = { original_model: `models/heroes/sample/sample${++count}.vmdl` } as Project; key = heroSceneKey(project)!;
  load.mockImplementation(() => new Promise<ArrayBuffer>(() => undefined));
});

describe("The hero's 3D view", () => {
  it("is kept over the first load of the lists and over another project of the same hero", async () => {
    expect(await open()).toBe(1);
    heroAssetsLoaded(lists(), PAK, false);
    expect(await open()).toBe(1);
    heroAssetsLoaded(lists(), PAK, false);
    expect(await open()).toBe(1);
  });
  it("is loaded anew after Reload assets, after half-read lists, for a changed game and for another game folder", async () => {
    heroAssetsLoaded(lists(), PAK, false);
    expect(await open()).toBe(1);
    heroAssetsLoaded(lists(), PAK, true);
    expect(await open()).toBe(2);
    heroAssetsLoaded(lists("b"), PAK, false);
    expect(await open()).toBe(3);
    heroAssetsLoaded(lists("b", 2), PAK, true);
    expect(await open()).toBe(4);
    // The project was closed meanwhile: its half-read lists are not on the page any more.
    heroAssetsLoaded(lists("b"), PAK, false);
    expect(await open()).toBe(5);
    heroAssetsLoaded(lists("b"), "D:/other/pak01_dir.vpk", false);
    expect(await open()).toBe(6);
    heroAssetsLoaded(lists("b"), "D:/other/pak01_dir.vpk", false);
    expect(await open()).toBe(6);
  });
  it("made with half-read lists before the first load on another page, is loaded anew after that load", async () => {
    native.heroScene.mockResolvedValue(new ArrayBuffer(8));
    native.discoverExtras.mockResolvedValueOnce(lists("c", 2));
    await loadHeroScene(project);
    expect(await open()).toBe(1);
    heroAssetsLoaded(lists("c"), "D:/other/pak01_dir.vpk", false);
    expect(await open()).toBe(2);
  });
  it("is asked for anew by an open page when the assets were loaded again", async () => {
    heroAssetsLoaded(lists(), PAK, false);
    renderHook(() => useScene(key, load, true));
    await waitFor(() => expect(load).toHaveBeenCalledTimes(1));
    act(() => heroAssetsLoaded(lists(), PAK, true));
    await waitFor(() => expect(load).toHaveBeenCalledTimes(2));
    forgetScene(key);
  });
  it("loads the hero's assets first only where they are not loaded, or when the backend holds another hero's", async () => {
    const view = new ArrayBuffer(8);
    native.heroScene.mockResolvedValue(view);
    expect(await loadHeroScene(project, true)).toBe(view);
    expect(native.discoverExtras).not.toHaveBeenCalled();
    native.heroScene.mockRejectedValueOnce({ message: "Load this character’s assets first" });
    expect(await loadHeroScene(project, true)).toBe(view);
    expect(native.discoverExtras).toHaveBeenCalledTimes(1);
    expect(await loadHeroScene(project)).toBe(view);
    expect(native.discoverExtras).toHaveBeenCalledTimes(2);
    native.heroScene.mockRejectedValueOnce({ message: "The hero could not be decompiled" });
    await expect(loadHeroScene(project, true)).rejects.toMatchObject({ message: "The hero could not be decompiled" });
    expect(native.discoverExtras).toHaveBeenCalledTimes(2);
  });
});
