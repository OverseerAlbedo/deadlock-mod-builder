import { useState } from "react";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { StudioModeProvider } from "../studio/Explanations";
import { MIRROR_KEY, setLanguage } from "../i18n";
import { EFFECTS_UNREAD } from "./effectTypes";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MapCheck, MapPictureList, Project } from "../models";
import type { ComponentCatalog } from "../components/AssetCatalog";
import { ExtrasWorkspace } from "./ExtrasPage";
import { forceMapTextures } from "../build/mapTexturesSwitch";
import { resetMapTexturesFile } from "../build/mapTexturesCheck";
import { forgetMapPictureList } from "../build/MapTexturesRow";
import { forgetMapThumbnails, forgetMapYours, packedThumbnails } from "./MapTextures";
import { ARCHIVE, archiveUnread, expectBeside, FAILURES } from "../components/archiveUnread";
import { forgetGoneFiles } from "./goneFiles";
import { forgetReachNotices, NOTICES_ACCEPTED } from "../components/reachNotices";
import reference from "../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json";

const native = vi.hoisted(() => ({
  validateAssetPath: vi.fn(), previewExtra: vi.fn(), itemCatalog: vi.fn(), checkItemsFile: vi.fn(), projectItemsState: vi.fn(),
  mapPictureList: vi.fn(), mapSheetThumbnails: vi.fn(), mapPicturePreview: vi.fn(), previewSource: vi.fn(),
  checkMapTexturesFile: vi.fn(), projectMapTexturesState: vi.fn(), applyProjectMapTextures: vi.fn(), mapSourceSize: vi.fn(), rewriteMapTexturesFile: vi.fn(), fileStamps: vi.fn(), filesGone: vi.fn(),
}));
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), api: native }));
const dialog = vi.hoisted(() => ({ openFor: vi.fn() }));
vi.mock("../dialogs", async (original) => ({ ...(await original<typeof import("../dialogs")>()), openFor: dialog.openFor }));

const MB = 1048576;
const POSTERS = "materials/overlays/sample_posters_color_png_1.vtex_c";
const PORTRAIT = "models/hideout/materials/sample_portrait_color_psd_2.vtex_c";
const BADGES = "materials/overlays/sample_badges_color_png_3.vtex_c";
const place = (where: string, count: number) => ({ where_en: where, where_zh: `${where}（中）`, count });
const LIST: MapPictureList = {
  version: 1, states: {}, sizes: { [POSTERS]: 5.6 * MB, [PORTRAIT]: 1.4 * MB, [BADGES]: 0.4 * MB },
  sheets: [
    { texture: PORTRAIT, material: "models/hideout/materials/sample_portrait.vmat", group: "hideout", width: 512, height: 1024, crc32: "00000002",
      companions: [{ input: "g_tSelfIllumMask", texture: "models/hideout/materials/sample_portrait_selfillum.vtex_c", note_en: "The eyes keep their glow.", note_zh: "眼睛保留发光。" }],
      pictures: [{ id: "sample_portrait/1", label_en: "Large portrait", label_zh: "大幅肖像", rect: [0, 0, 512, 1024], places: [place("Hideout, main hall", 1)], notes: ["tiles"] }] },
    { texture: POSTERS, material: "materials/overlays/sample_posters.vmat", group: "match_map", width: 2048, height: 2048, crc32: "00000001", companions: [], pictures: [
      { id: "sample_posters/2", label_en: "Theater poster 2 of 8", label_zh: "剧院海报 2", rect: [609, 7, 1096, 840], places: [place("Times Square", 6), place("Theater", 2), place("Central Park", 1)], notes: ["crop_varies", "mixed_orientation"] },
      { id: "sample_posters/1", label_en: "Theater poster 1 of 8", label_zh: "剧院海报 1", rect: [17, 16, 593, 840], places: [place("Theater", 3)], notes: [] },
    ] },
    { texture: BADGES, material: "materials/overlays/sample_badges.vmat", group: "match_map", width: 1024, height: 1024, crc32: "00000003", companions: [], pictures: [
      { id: "sample_badges/1", label_en: "Voted badge", label_zh: "投票徽章", rect: [0, 0, 512, 512], places: [], notes: ["unverified"] },
      { id: "sample_badges/2", label_en: "Lying sign", label_zh: "平放的牌子", rect: [512, 0, 1024, 512], places: [place("Uptown", 1)], notes: ["lies_flat", "vote_face"] },
    ] },
  ],
};
const CHECK: MapCheck = { state: "none", reasons: [], file: null, size: 0, holders: [], doubt: null, room: true, rows: [], counts: { pictures: 0, projects: 0 }, sheets: [] };
const base = { ...reference.cases[1].expected, hero_name: "Sample", customization: { enabled: true } } as unknown as Project;
const withRows = (rows: unknown[]) => ({ ...base, customization: { enabled: true, map_textures: rows } } as unknown as Project);
const heroCatalog: ComponentCatalog = { hero_path: base.original_model, icons: [], audio: [], effects: [], animations: [], variants: [], animation_unavailable: null, warnings: [] };
let latest: Project | null = null;
function Harness({ start, expert = false, disabled = false, discovering = false }: { start: Project; expert?: boolean; disabled?: boolean; discovering?: boolean }) {
  const [p, set] = useState(structuredClone(start));
  latest = p;
  return <ExtrasWorkspace project={p} update={set} disabled={disabled} discovering={discovering} expert={expert} catalog={heroCatalog} canDiscover discover={vi.fn()} fail={vi.fn()} openSetup={vi.fn()} />;
}
const notice = () => screen.queryByRole("region", { name: "Changes here change the map on this PC" });
async function openMaps(start: Project, expert = false) {
  render(<Harness start={start} expert={expert} />);
  fireEvent.click(screen.getByRole("tab", { name: /^Map textures/ }));
  await waitFor(() => expect(native.mapPictureList).toHaveBeenCalled());
}
const accept = () => fireEvent.click(within(notice()!).getByRole("button", { name: "Turn on map texture changes" }));

beforeEach(() => {
  vi.clearAllMocks();
  localStorage.removeItem(NOTICES_ACCEPTED);
  forgetReachNotices(); resetMapTexturesFile(); forgetMapPictureList(); forgetMapThumbnails(); forgetMapYours(); forgetGoneFiles();
  forceMapTextures(true);
  latest = null;
  native.mapPictureList.mockResolvedValue(LIST);
  native.mapSheetThumbnails.mockResolvedValue(new ArrayBuffer(0));
  native.mapPicturePreview.mockResolvedValue(new ArrayBuffer(0));
  native.fileStamps.mockImplementation(async (paths: string[]) => paths.map(() => ({ len: 10, modified_ms: 1000 })));
  native.filesGone.mockImplementation(async (paths: string[]) => paths.map(() => false));
  native.previewSource.mockResolvedValue(new ArrayBuffer(0));
  native.checkMapTexturesFile.mockResolvedValue(CHECK);
  native.projectMapTexturesState.mockResolvedValue({ applied: [], taken_back: [], not_applied: 0 });
});
afterEach(() => forceMapTextures(null));

describe("Extras → Map textures", () => {
  it("is a tab only while map textures are switched on", () => {
    forceMapTextures(false);
    render(<Harness start={base} />);
    expect(screen.queryByRole("tab", { name: /^Map textures/ })).toBeNull();
    expect(native.mapPictureList).not.toHaveBeenCalled();
  });

  it("locks and frees a sheet that a game update changed when the tab opens again, and shows the last list until then", async () => {
    const again = async (list: MapPictureList | Error) => {
      cleanup();
      let answer = () => {};
      native.mapPictureList.mockReset().mockReturnValue(new Promise((resolve, reject) => { answer = () => list instanceof Error ? reject(list) : resolve(structuredClone(list)); }));
      await openMaps(base);
      return async () => { await act(async () => answer()); };
    };
    const replace = () => within(screen.getByText("Large portrait").closest("li")!).getByRole("button", { name: "Replace…" });
    await openMaps(base); accept(); await screen.findByText("Large portrait");
    expect(replace()).toBeEnabled();
    let come = await again({ ...LIST, states: { [PORTRAIT]: { state: "locked", reason: "The game changed this sheet." } } } as MapPictureList);
    expect(replace()).toBeEnabled();
    await come(); expect(replace()).toBeDisabled();
    come = await again(new Error("held")); await come(); expect(replace()).toBeDisabled();
    come = await again(LIST); await come(); expect(replace()).toBeEnabled();
  });

  it("greys the pictures under the notice until it is accepted once on this PC; Expert names the files", async () => {
    await openMaps(base, true);
    expect(notice()).toHaveTextContent("Map textures are pictures of the map itself");
    expect(notice()).toHaveTextContent("Other players see the game’s own pictures.");
    expect(notice()).toHaveTextContent("To give them away, make a map texture pack on Installed mods.");
    expect(notice()).toHaveTextContent("materials/…, models/hideout/materials/… (.vtex_c)");
    expect(notice()!.querySelector('[data-reach="every-match"]')).not.toBeNull();
    accept();
    expect(localStorage.getItem(NOTICES_ACCEPTED)).toBe('["every-match"]');
    expect(await screen.findByRole("button", { name: "Apply map texture changes" })).toBeDisabled();
  });

  it("lists one entry per picture in two groups, with its places and size; the unverified ones only as a count", async () => {
    await openMaps(base);
    accept();
    const list = await screen.findByRole("region", { name: "Map pictures" });
    expect(within(list).getByRole("heading", { name: /^Hideout pictures/ })).toBeVisible();
    expect(within(list).getByRole("heading", { name: /^Match map/ })).toBeVisible();
    expect(within(list).getByText("Large portrait")).toBeVisible();
    expect(within(list).getByText("Theater poster 2 of 8")).toBeVisible();
    expect(within(list).queryByText("Voted badge")).toBeNull();
    expect(within(list).getByText("Times Square ×6, Theater ×2, Central Park")).toBeVisible();
    expect(within(list).getAllByText("on a 2048 sheet · 5.6 MB")).toHaveLength(2);
    expect(within(list).getByText("512 × 1024 · 1.4 MB")).toBeVisible();
    expect(within(list).getByText("The eyes keep their glow.")).toBeVisible();
    expect(screen.getByText("More kinds exist: not in this version")).toBeVisible();
    // Search, the group chips and Changed only.
    fireEvent.change(screen.getByRole("searchbox", { name: "Search pictures, rooms or districts…" }), { target: { value: "central" } });
    expect(within(list).queryByText("Large portrait")).toBeNull();
    expect(within(list).getByText("Theater poster 2 of 8")).toBeVisible();
    fireEvent.change(screen.getByRole("searchbox", { name: "Search pictures, rooms or districts…" }), { target: { value: "" } });
    fireEvent.click(screen.getByRole("button", { name: "Hideout pictures" }));
    expect(within(list).queryByText("Theater poster 2 of 8")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Changed only" }));
    expect(within(list).queryByText("Large portrait")).toBeNull();
  });

  it("asks for the thumbnails sheet by sheet once the tab is open", async () => {
    await openMaps(base);
    await waitFor(() => expect(native.mapSheetThumbnails).toHaveBeenCalledTimes(3));
    expect(native.mapSheetThumbnails.mock.calls.map(c => c[0])).toEqual([PORTRAIT, POSTERS, BADGES]);
  });

  it("asks again for the pictures of a sheet that could not be read when the tab opens next, and only for those", async () => {
    native.mapSheetThumbnails.mockImplementation(async (texture: string) => { if (texture === POSTERS) throw new Error("held"); return new ArrayBuffer(0); });
    await openMaps(base);
    await waitFor(() => expect(native.mapSheetThumbnails).toHaveBeenCalledTimes(3));
    await act(async () => { await new Promise(done => setTimeout(done, 0)); });
    cleanup(); native.mapSheetThumbnails.mockClear();
    await openMaps(base);
    await waitFor(() => expect(native.mapSheetThumbnails).toHaveBeenCalledTimes(1));
    expect(native.mapSheetThumbnails.mock.calls[0][0]).toBe(POSTERS);
  });

  it("reads the packed thumbnails answer", () => {
    const enc = new TextEncoder();
    const id = enc.encode("a/1"), png = new Uint8Array([1, 2, 3]);
    const bytes = new Uint8Array(4 + id.length + 4 + png.length);
    const view = new DataView(bytes.buffer);
    view.setUint32(0, id.length, true); bytes.set(id, 4); view.setUint32(4 + id.length, png.length, true); bytes.set(png, 8 + id.length);
    expect(packedThumbnails(bytes.buffer).map(([key, data]) => [key, [...data]])).toEqual([["a/1", [1, 2, 3]]]);
    expect(packedThumbnails(new ArrayBuffer(3))).toEqual([]);
  });

  it("replaces a picture: the chosen entry's panel, its notes, the fit, the sizes, and Use the game’s own", async () => {
    dialog.openFor.mockResolvedValue("C:\\art\\poster.png");
    await openMaps(base);
    accept();
    const list = await screen.findByRole("region", { name: "Map pictures" });
    fireEvent.click(within(list).getByText("Theater poster 2 of 8"));
    const panel = screen.getByRole("complementary", { name: "Map picture" });
    expect(within(panel).getByText("Part of a sheet of 2 pictures: the app paints yours into its place; the other stays the game’s.")).toBeVisible();
    expect(within(panel).getByText("Hangs in 9 places: Times Square ×6, Theater ×2, Central Park. One change shows in all 9.")).toBeVisible();
    expect(within(panel).getByText("A few of those places show a little less at the edges: keep faces and words away from them.")).toBeVisible();
    expect(within(panel).getByText("Some of its places show it mirrored (the back of a banner or of a paper): words read backwards there.")).toBeVisible();
    expect(within(panel).getByText("Writes its whole sheet: 2048 × 2048, about 5.6 MB. Other pictures of this sheet then add nothing.")).toBeVisible();
    expect(panel.querySelector('[data-reach="every-match"]')).not.toBeNull();
    fireEvent.click(within(panel).getByRole("button", { name: "Replace…" }));
    await waitFor(() => expect(latest?.customization.map_textures).toEqual([{ picture: "sample_posters/2", source: "C:\\art\\poster.png" }]));
    // Its sibling on the sheet adds nothing now.
    expect(await within(list).findByText("+0 MB: its sheet is already changed")).toBeVisible();
    fireEvent.click(within(panel).getByRole("radio", { name: /Fit/ }));
    expect(latest?.customization.map_textures).toEqual([{ picture: "sample_posters/2", source: "C:\\art\\poster.png", fit: "fit" }]);
    fireEvent.click(within(panel).getByRole("button", { name: "Use the game’s own" }));
    expect(latest?.customization.map_textures).toEqual([]);
  });

  it("writes the other notes, one sentence each", async () => {
    await openMaps(base);
    accept();
    const list = await screen.findByRole("region", { name: "Map pictures" });
    fireEvent.click(within(list).getByText("Lying sign"));
    const panel = screen.getByRole("complementary", { name: "Map picture" });
    expect(within(panel).getByText("It lies flat, so you see it from above and at an angle.")).toBeVisible();
    expect(within(panel).getByText("The game shows one of six stickers at this spot: yours shows when the game picks this one.")).toBeVisible();
    fireEvent.click(within(list).getByText("Large portrait"));
    expect(within(screen.getByRole("complementary", { name: "Map picture" })).getByText("The game repeats this picture side by side across its surface: yours repeats the same way.")).toBeVisible();
  });

  it("counts what is not applied, with the file's size after applying; shows it is applying, then the new state", async () => {
    native.projectMapTexturesState.mockResolvedValue({ applied: [], taken_back: [], not_applied: 2 });
    await openMaps(withRows([{ picture: "sample_posters/2", source: "a.png" }, { picture: "sample_portrait/1", source: "b.png" }]));
    expect(notice()).toBeNull();
    expect(await screen.findByText("2 changes not applied yet · the map textures file after applying: about 7.0 MB")).toBeVisible();
    let finish: (line: string | null) => void = () => undefined;
    native.applyProjectMapTextures.mockImplementation(() => new Promise(resolve => { finish = resolve; }));
    native.projectMapTexturesState.mockResolvedValue({ applied: ["sample_posters/2", "sample_portrait/1"], taken_back: [], not_applied: 0 });
    fireEvent.click(screen.getByRole("button", { name: "Apply map texture changes" }));
    await waitFor(() => expect(native.applyProjectMapTextures).toHaveBeenCalledTimes(1));
    expect(screen.queryByText(/2 changes not applied yet/)).toBeNull();
    finish("Map textures: applied.");
    expect(await screen.findByText("Every map texture change of this project is applied.")).toBeVisible();
  });

  it("never says every change is applied while one is taken back, and applies it again only when asked", async () => {
    native.projectMapTexturesState.mockResolvedValue({ applied: [], taken_back: ["sample_posters/2"], not_applied: 0 });
    native.applyProjectMapTextures.mockResolvedValue(null);
    await openMaps(withRows([{ picture: "sample_posters/2", source: "a.png" }]));
    expect(await screen.findByText("Taken back on Installed mods: Theater poster 2 of 8. It stays out until you apply it again.")).toBeVisible();
    expect(screen.queryByText("Every map texture change of this project is applied.")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Apply it again" }));
    await waitFor(() => expect(native.applyProjectMapTextures).toHaveBeenCalledTimes(1));
    expect(native.applyProjectMapTextures.mock.calls[0][1]).toEqual(["sample_posters/2"]);
  });

  it("draws a changed entry's own picture as it will be painted, beside the game's", async () => {
    const created = vi.fn(() => "blob:yours");
    const keep = URL.createObjectURL;
    URL.createObjectURL = created as unknown as typeof URL.createObjectURL;
    try {
      native.mapPicturePreview.mockResolvedValue(new Uint8Array([1, 2, 3]).buffer);
      await openMaps(withRows([{ picture: "sample_posters/2", source: "C:\\art\\a.png", fit: "fit" }]));
      const list = await screen.findByRole("region", { name: "Map pictures" });
      await waitFor(() => expect(native.mapPicturePreview).toHaveBeenCalledWith("sample_posters/2", "C:\\art\\a.png", "fit", 64));
      const row = within(list).getByText("Theater poster 2 of 8").closest("li")!;
      await waitFor(() => expect(row.querySelector(".map-thumb.yours img")).not.toBeNull());
    } finally { URL.createObjectURL = keep; }
  });

  describe("a picture painted again in another program", () => {
    const SOURCE = "C:\\art\\again.png";
    const keep = URL.createObjectURL;
    let made = 0;
    beforeEach(() => { made = 0; URL.createObjectURL = vi.fn(() => `blob:${++made}`) as unknown as typeof URL.createObjectURL; native.mapPicturePreview.mockImplementation(async (_id, source) => (source ? new Uint8Array([1]).buffer : new ArrayBuffer(0))); });
    afterEach(() => { URL.createObjectURL = keep; });
    const thumb = () => within(screen.getByRole("region", { name: "Map pictures" })).getByText("Theater poster 2 of 8").closest("li")!.querySelector(".map-thumb.yours img")?.getAttribute("src");
    const panel = () => [...screen.getByRole("complementary", { name: "Map picture" }).querySelectorAll("img")].map(img => img.getAttribute("src"));
    const reads = () => native.mapPicturePreview.mock.calls.filter(call => call[1] === SOURCE).length;
    const back = () => act(async () => { window.dispatchEvent(new Event("focus")); await new Promise(done => setTimeout(done, 20)); });
    async function opened() {
      await openMaps(withRows([{ picture: "sample_posters/2", source: SOURCE }]));
      await screen.findByRole("region", { name: "Map pictures" });
      await waitFor(() => expect(thumb()).toBeTruthy());
    }
    const paint = () => native.fileStamps.mockImplementation(async (paths: string[]) => paths.map(() => ({ len: 11, modified_ms: 2000 })));

    it("is read again when the window comes back, in the list and in the open panel; the old one stays until then", async () => {
      native.mapSourceSize.mockResolvedValue([600, 800]);
      await opened();
      fireEvent.click(within(screen.getByRole("region", { name: "Map pictures" })).getByText("Theater poster 2 of 8"));
      await waitFor(() => expect(panel()).toContain(thumb()));
      const old = thumb(), before = reads();
      await back();
      expect(reads()).toBe(before);
      paint();
      native.mapSourceSize.mockResolvedValue([1200, 500]);
      let answer: (png: ArrayBuffer) => void = () => undefined;
      native.mapPicturePreview.mockImplementation((_id, source) => (source ? new Promise(done => { answer = done; }) : Promise.resolve(new ArrayBuffer(0))));
      native.projectMapTexturesState.mockResolvedValue({ applied: [], taken_back: [], not_applied: 1 });
      await back();
      expect(thumb()).toBe(old);
      expect(panel()).toContain(old);
      await act(async () => { answer(new Uint8Array([2]).buffer); await Promise.resolve(); });
      await waitFor(() => expect(thumb()).not.toBe(old));
      expect(panel()).toContain(thumb());
      expect(await within(screen.getByRole("complementary", { name: "Map picture" })).findByText(/1200 × 500/)).toBeInTheDocument();
      // The painted picture is not the applied one any more.
      expect(await screen.findByText(/1 change not applied yet/)).toBeInTheDocument();
      const after = reads();
      await back();
      expect(reads()).toBe(after);
    });

    it("keeps the old one when it cannot be read now, and asks for it at the next return", async () => {
      await opened();
      const old = thumb();
      paint();
      native.mapPicturePreview.mockRejectedValue({ kind: "io", message: "locked", details: "" });
      await back();
      expect(thumb()).toBe(old);
      native.mapPicturePreview.mockImplementation(async (_id, source) => (source ? new Uint8Array([3]).buffer : new ArrayBuffer(0)));
      await back();
      await waitFor(() => expect(thumb()).not.toBe(old));
    });

    it("is read again when the tab opens next", async () => {
      await opened();
      const old = thumb();
      paint();
      cleanup();
      await opened();
      await waitFor(() => expect(thumb()).not.toBe(old));
    });
  });

  it("says on the row, its box and in the panel that your picture's file is gone, and draws it again when it is back", async () => {
    const keep = URL.createObjectURL;
    URL.createObjectURL = vi.fn(() => "blob:yours") as unknown as typeof URL.createObjectURL;
    try {
      let gone = true;
      const [poster, other] = ["C:\\art\\poster.png", "C:\\art\\other.png"];
      native.filesGone.mockImplementation(async (paths: string[]) => paths.map((path) => gone && path === poster));
      native.mapPicturePreview.mockImplementation(async (_id, source) => { if (source === poster && gone) throw { message: "not there" }; return source ? new Uint8Array([1]).buffer : new ArrayBuffer(0); });
      await openMaps(withRows([{ picture: "sample_posters/2", source: poster }, { picture: "sample_posters/1", source: other }]));
      const list = await screen.findByRole("region", { name: "Map pictures" });
      const row = (name: string) => within(list).getByText(name).closest("li")!;
      const box = () => screen.getByRole("tab", { name: /^Map textures/ });
      await waitFor(() => expect(row("Theater poster 2 of 8")).toHaveTextContent("File not found"));
      expect(row("Theater poster 1 of 8")).not.toHaveTextContent("File not found");
      expect(box()).toHaveClass("attention");
      expect(box()).toHaveAttribute("title", "File not found");
      expect(native.filesGone).toHaveBeenCalledWith([poster, other]);
      fireEvent.click(within(list).getByText("Theater poster 2 of 8"));
      const panel = within(screen.getByRole("complementary", { name: "Map picture" }));
      const sentence = "Your file is not where it was: it was moved, renamed or deleted. Put it back, or click Replace… and choose it where it is now.";
      expect(panel.getByText(sentence)).toBeVisible();
      expect(panel.getByRole("button", { name: "Replace…" })).toBeEnabled();
      gone = false;
      const states = native.projectMapTexturesState.mock.calls.length;
      fireEvent.focus(window);
      await waitFor(() => expect(row("Theater poster 2 of 8")).not.toHaveTextContent("File not found"));
      expect(box()).toHaveClass("changed");
      expect(panel.queryByText(sentence)).toBeNull();
      await waitFor(() => expect(row("Theater poster 2 of 8").querySelector(".map-thumb.yours img")).not.toBeNull());
      await waitFor(() => expect(document.querySelectorAll(".map-pair img")).toHaveLength(1));
      // What is not applied is counted again with the file there.
      expect(native.projectMapTexturesState.mock.calls.length).toBeGreaterThan(states);
    } finally { URL.createObjectURL = keep; }
  });

  it("takes the word off when the same file, put back, is chosen again", async () => {
    const poster = "C:\\art\\poster.png";
    native.filesGone.mockImplementation(async (paths: string[]) => paths.map(() => true));
    dialog.openFor.mockResolvedValue(poster);
    await openMaps(withRows([{ picture: "sample_posters/2", source: poster }]));
    const list = await screen.findByRole("region", { name: "Map pictures" });
    const row = within(list).getByText("Theater poster 2 of 8").closest("li")!;
    await waitFor(() => expect(row).toHaveTextContent("File not found"));
    fireEvent.click(within(row).getByRole("button", { name: "Replace…" }));
    await waitFor(() => expect(row).not.toHaveTextContent("File not found"));
  });

  it("says nothing of a file that is gone for a map picture no build would use", async () => {
    native.filesGone.mockImplementation(async (paths: string[]) => paths.map(() => true));
    await openMaps(withRows([{ picture: "sample_posters/2", source: "C:\\art\\poster.png", enabled: false }]));
    await screen.findByText("Theater poster 2 of 8");
    await waitFor(() => expect(native.filesGone).toHaveBeenCalled());
    expect(document.body).not.toHaveTextContent("File not found");
    expect(screen.getByRole("tab", { name: /^Map textures/ })).not.toHaveClass("attention");
  });

  it("keeps the note of an entry in a quiet box of its own, outside the row's button", async () => {
    await openMaps(base);
    accept();
    const list = await screen.findByRole("region", { name: "Map pictures" });
    const note = within(list).getByText("The eyes keep their glow.");
    expect(note).toHaveClass("map-entry-note");
    expect(note.closest("button")).toBeNull();
  });

  it("gives a further changed picture of a changed sheet +0 MB: the first one keeps the sheet's size", async () => {
    await openMaps(withRows([{ picture: "sample_posters/2", source: "a.png" }, { picture: "sample_posters/1", source: "b.png" }]));
    const list = await screen.findByRole("region", { name: "Map pictures" });
    const size = (label: string) => within(within(list).getByText(label).closest("li")!).getByText(/MB/).textContent;
    expect(size("Theater poster 2 of 8")).toBe("on a 2048 sheet · 5.6 MB");
    expect(size("Theater poster 1 of 8")).toBe("+0 MB: its sheet is already changed");
    fireEvent.click(within(list).getByText("Theater poster 1 of 8"));
    expect(within(screen.getByRole("complementary", { name: "Map picture" })).getByText("+0 MB: its sheet is already changed")).toBeVisible();
  });

  it("names your picture's size and shape beside the frame's, with a drawing on each way to fill it", async () => {
    native.mapSourceSize.mockResolvedValue([1600, 900]);
    await openMaps(withRows([{ picture: "sample_posters/2", source: "C:\\art\\a.png" }]));
    const list = await screen.findByRole("region", { name: "Map pictures" });
    fireEvent.click(within(list).getByText("Theater poster 2 of 8"));
    const panel = screen.getByRole("complementary", { name: "Map picture" });
    expect(await within(panel).findByText("The frame is 487 × 833 (tall, about 4 : 7). Your picture is 1600 × 900 (wide, 16 : 9).")).toBeVisible();
    expect(native.mapSourceSize).toHaveBeenCalledWith("C:\\art\\a.png");
    expect(native.previewSource).not.toHaveBeenCalled();
    const fits = within(panel).getByRole("radiogroup", { name: "How your picture fills the frame" });
    expect(fits.querySelectorAll("svg.map-fit-drawing")).toHaveLength(3);
    expect(within(fits).getByText("All of it shows; black bars above and below")).toBeVisible();
    expect(within(fits).getByText("Fills the frame; the sides are cut off")).toBeVisible();
  });

  it("checks the chosen card's radio (Fill when none is chosen), also with the same panel mounted elsewhere", async () => {
    const start = withRows([{ picture: "sample_posters/2", source: "C:\\art\\a.png" }]);
    render(<><Harness start={start} /><Harness start={start} /></>);
    for (const tab of screen.getAllByRole("tab", { name: /^Map textures/ })) fireEvent.click(tab);
    await waitFor(() => expect(screen.getAllByRole("region", { name: "Map pictures" })).toHaveLength(2));
    for (const list of screen.getAllByRole("region", { name: "Map pictures" })) fireEvent.click(within(list).getByText("Theater poster 2 of 8"));
    const panels = screen.getAllByRole("complementary", { name: "Map picture" });
    for (const panel of panels) {
      const fill = within(panel).getByRole("radio", { name: /^Fill/ });
      expect(fill).toBeChecked();
      expect(fill.closest("label")).toHaveClass("on");
    }
    fireEvent.click(within(panels[0]).getByRole("radio", { name: /^Stretch/ }));
    expect(within(panels[0]).getByRole("radio", { name: /^Stretch/ })).toBeChecked();
    expect(within(panels[1]).getByRole("radio", { name: /^Fill/ })).toBeChecked();
  });

  it("reads as Chinese in Chinese: places under one group name, full-width brackets, no stray space in the bar", async () => {
    const zhPlace = (where_zh: string, count: number) => ({ where_en: where_zh, where_zh, count });
    const posters = LIST.sheets[1];
    native.mapPictureList.mockResolvedValue({ ...LIST, sheets: [LIST.sheets[0], { ...posters, pictures: [
      { ...posters.pictures[0], places: [zhPlace("对局地图：剧院", 3), zhPlace("对局地图：百老汇：时代广场", 2), zhPlace("对局地图：格林威治：中央公园", 1)] },
      posters.pictures[1],
    ] }, LIST.sheets[2]] });
    await act(() => setLanguage("zh-CN"));
    try {
      render(<Harness start={withRows([{ picture: "sample_posters/2", source: "C:\\art\\a.png" }])} />);
      fireEvent.click(screen.getByRole("tab", { name: /^地图纹理/ }));
      const list = await screen.findByRole("region", { name: "地图图片" });
      expect(within(list).getByText("对局地图：剧院 ×3、百老汇·时代广场 ×2、格林威治·中央公园")).toBeVisible();
      fireEvent.click(within(list).getByText("剧院海报 2"));
      const panel = screen.getByRole("complementary", { name: "地图图片" });
      expect(within(panel).getByText(/^挂在 6 个位置：对局地图：剧院 ×3、百老汇·时代广场 ×2、格林威治·中央公园。/)).toBeVisible();
      expect(within(panel).getByRole("radio", { name: /^填充（默认）/ })).toBeChecked();
      const bar = await screen.findByRole("group", { name: "应用地图纹理更改" });
      await waitFor(() => expect(within(bar).getByRole("status").textContent).not.toBe(""));
      const words = bar.querySelector("p")!.textContent!;
      expect(words).not.toMatch(/。 /);
      expect(words).toMatch(/^[^ ]+。根据你所有项目的地图纹理更改/);
    } finally { await act(() => setLanguage("en")); }
  });

  it("says why Apply waits while another operation runs", async () => {
    render(<Harness start={withRows([{ picture: "sample_posters/2", source: "a.png" }])} disabled discovering />);
    fireEvent.click(screen.getByRole("tab", { name: /^Map textures/ }));
    const bar = await screen.findByRole("group", { name: "Apply map texture changes" });
    expect(within(bar).getByRole("button", { name: "Apply map texture changes" })).toBeDisabled();
    expect(within(bar).getByText("Loading assets…")).toBeVisible();
  });

  it("shows the file's missing state and its fix on the tab, as Installed mods does", async () => {
    native.checkMapTexturesFile.mockResolvedValue({ ...CHECK, state: "out_of_line", file: "pak99_dir.vpk", reasons: [{ kind: "missing_or_changed" }] });
    native.rewriteMapTexturesFile.mockResolvedValue("written");
    native.projectMapTexturesState.mockResolvedValue({ applied: ["sample_posters/2"], taken_back: [], not_applied: 0 });
    await openMaps(withRows([{ picture: "sample_posters/2", source: "a.png" }]));
    expect(await screen.findByText("The map textures file is missing or was changed")).toBeVisible();
    await waitFor(() => expect(native.projectMapTexturesState).toHaveBeenCalled());
    // The bar never claims "applied" while the file is missing or changed.
    expect(screen.queryByText("Every map texture change of this project is applied.")).toBeNull();
    const fixes = screen.getAllByRole("button", { name: "Apply map texture changes" });
    expect(fixes).toHaveLength(2);
    fireEvent.click(fixes[1]);
    await waitFor(() => expect(native.rewriteMapTexturesFile).toHaveBeenCalledTimes(1));
  });

  it("says that the file was not written while game files cannot be read, with what to do, and nothing that reads as a success", async () => {
    const doubt = `${EFFECTS_UNREAD}. The app's map textures file was left as it is.`;
    const stale: MapCheck = { ...CHECK, state: "out_of_line", reasons: [{ kind: "game_updated", sheets: [POSTERS] }], file: "pak98_dir.vpk" };
    native.checkMapTexturesFile.mockResolvedValue(stale);
    native.applyProjectMapTextures.mockResolvedValue(`Map texture changes are not applied: ${doubt}`);
    native.projectMapTexturesState.mockResolvedValue({ applied: [], taken_back: [], not_applied: 1 });
    await openMaps(withRows([{ picture: "sample_posters/2", source: "a.png" }]));
    expect(await screen.findByText("The map textures file is out of date")).toBeInTheDocument();
    native.checkMapTexturesFile.mockResolvedValue({ ...stale, state: "unknown", reasons: [], doubt });
    // The changes are in the app's record already: nothing is left to count, and nothing is in the file.
    native.projectMapTexturesState.mockResolvedValue({ applied: ["sample_posters/2"], taken_back: [], not_applied: 0 });
    fireEvent.click(within(screen.getByRole("group", { name: "Apply map texture changes" })).getByRole("button", { name: "Apply map texture changes" }));
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("The map texture changes are not applied yet. Some of the game’s files could not be read, for example because the game is being updated. The app’s map textures file was left as it is.");
    const panel = document.querySelector("#extras-panel")!;
    expect(panel).toHaveTextContent("Wait until Steam has finished updating the game.");
    await waitFor(() => expect(screen.queryByText("The map textures file is out of date")).toBeNull());
    expect(panel).not.toHaveTextContent(/Every map texture change of this project is applied|Deadlock was updated and changed/);
    expect(document.querySelector(".ok-text")).toBeNull();
    await act(async () => { await setLanguage("zh-CN"); });
    try { expect(panel).toHaveTextContent("无法读取游戏的某些文件，例如因为游戏正在更新"); expect(panel).not.toHaveTextContent(/could not be read|left as it is|Steam has finished/); }
    finally { await act(async () => { await setLanguage("en"); }); localStorage.removeItem(MIRROR_KEY); }
  });

  it("warns above the list when the file would pass 250 MB", async () => {
    native.mapPictureList.mockResolvedValue({ ...LIST, sizes: { [POSTERS]: 200 * MB, [PORTRAIT]: 90 * MB, [BADGES]: 1 } });
    await openMaps(withRows([{ picture: "sample_posters/2", source: "a.png" }, { picture: "sample_portrait/1", source: "b.png" }]));
    expect(await screen.findByText("Large: the map textures file would be about 290 MB after applying (2 changed sheets and pictures). It takes that much room in the addons folder, and a map texture pack is as large. More pictures on a sheet you already changed add nothing.")).toBeVisible();
  });
});

describe("Extras → Map textures in the studio look", () => {
  afterEach(() => localStorage.removeItem("dmb.explanations"));
  const SENTENCE = "Writes the app’s map textures file again from the map texture changes of all your projects. No hero mod is built again.";
  async function openIn(level: "full" | "short") {
    localStorage.setItem("dmb.explanations", level);
    localStorage.setItem(NOTICES_ACCEPTED, JSON.stringify(["every-match"]));
    render(<StudioModeProvider expert><Harness start={base} expert /></StudioModeProvider>);
    fireEvent.click(screen.getByRole("tab", { name: /^Map textures/ }));
    await waitFor(() => expect(native.mapPictureList).toHaveBeenCalled());
    return screen.findByRole("group", { name: "Apply map texture changes" });
  }
  it("carries its own root class, so its look reaches no other tab", async () => {
    await openIn("full");
    expect(document.querySelector("#extras-panel")).toHaveClass("maps-studio");
  });
  it("shows the bar's explanation in Full and folds it behind a ? in Short; the state line always shows", async () => {
    const full = await openIn("full");
    expect(within(full).getByText(SENTENCE, { exact: false })).toBeVisible();
    cleanup();
    const short = await openIn("short");
    expect(within(short).queryByText(SENTENCE, { exact: false })).toBeNull();
    fireEvent.click(within(short).getByRole("button", { name: "Explanation" }));
    expect(screen.getByRole("note")).toHaveTextContent(SENTENCE);
    expect(within(short).getByRole("status")).toBeInTheDocument();
  });
});

describe("A list of map pictures that cannot be read", () => {
  const TITLE = "The list of map pictures could not be read", READING = "Reading the list of map pictures…";
  async function open(start: Project) {
    const openSetup = vi.fn();
    render(<ExtrasWorkspace project={start} update={vi.fn()} disabled={false} catalog={heroCatalog} canDiscover discover={vi.fn()} fail={vi.fn()} openSetup={openSetup} />);
    fireEvent.click(screen.getByRole("tab", { name: /^Map textures/ }));
    return { openSetup, place: (await screen.findByText(TITLE)).parentElement! };
  }
  it.each(FAILURES)("says why, with Try again, and Settings beside it where the help %s", async (_, page, there) => {
    native.mapPictureList.mockRejectedValue(archiveUnread(page));
    const { openSetup, place } = await open(withRows([{ picture: "sample_posters/2", source: "a.png" }]));
    expect(screen.getByRole("region", { name: "Map pictures" })).toContainElement(place);
    expect(place).toHaveTextContent(ARCHIVE);
    expect(screen.queryByText(READING)).toBeNull();
    const button = expectBeside(place, there);
    if (button) { fireEvent.click(button); expect(openSetup).toHaveBeenCalledTimes(1); }
    native.mapPictureList.mockResolvedValue(LIST);
    fireEvent.click(within(place).getByRole("button", { name: "Try again" }));
    expect(await screen.findByText("Large portrait")).toBeInTheDocument();
    expect(screen.queryByText(TITLE)).toBeNull();
    expect(native.mapPictureList).toHaveBeenLastCalledWith(true);
  });
  it("is said above the notice before that is accepted, with buttons that can be used, and in its list after", async () => {
    native.mapPictureList.mockRejectedValue(archiveUnread());
    const { openSetup, place } = await open(base);
    expect(place.closest("[inert]")).toBeNull();
    fireEvent.click(expectBeside(place, true)!);
    expect(openSetup).toHaveBeenCalledTimes(1);
    accept();
    expect(screen.getByRole("region", { name: "Map pictures" })).toContainElement(screen.getByText(TITLE));
  });
  it("says above the notice that no game is chosen, with the way to Settings", async () => {
    const message = "Choose the current Deadlock pak01_dir.vpk in Settings to see the map pictures";
    native.mapPictureList.mockRejectedValue({ ...archiveUnread(), message });
    const { openSetup, place } = await open(base);
    expect(place).toHaveTextContent(message);
    expect(place.closest("[inert]")).toBeNull();
    fireEvent.click(expectBeside(place, true)!);
    expect(openSetup).toHaveBeenCalledTimes(1);
  });
  it.each(FAILURES)("keeps the list read earlier and says under it why it could not be read anew, where the help %s", async (_, page, there) => {
    const start = withRows([{ picture: "sample_posters/2", source: "a.png" }]);
    await openMaps(start); await screen.findByText("Large portrait"); cleanup();
    native.mapPictureList.mockRejectedValue(archiveUnread(page));
    const openSetup = vi.fn();
    render(<ExtrasWorkspace project={start} update={vi.fn()} disabled={false} catalog={heroCatalog} canDiscover discover={vi.fn()} fail={vi.fn()} openSetup={openSetup} />);
    fireEvent.click(screen.getByRole("tab", { name: /^Map textures/ }));
    const line = await screen.findByRole("alert"), last = screen.getByText("Large portrait");
    expect(line).toHaveTextContent(ARCHIVE);
    expect(screen.queryByText(TITLE)).toBeNull();
    expect(last.compareDocumentPosition(line) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    const button = expectBeside(line, there);
    if (button) { fireEvent.click(button); expect(openSetup).toHaveBeenCalledTimes(1); }
    native.mapPictureList.mockResolvedValue(LIST);
    fireEvent.click(within(line).getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(native.mapPictureList).toHaveBeenLastCalledWith(true));
    await act(async () => {});
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.getByText("Large portrait")).toBeInTheDocument();
  });
  it("is in the interface language", async () => {
    native.mapPictureList.mockRejectedValue(archiveUnread());
    const { place } = await open(withRows([{ picture: "sample_posters/2", source: "a.png" }]));
    await act(async () => { await setLanguage("zh-CN"); });
    try { expect(place.isConnected).toBe(true); expect(place).toHaveTextContent("无法读取地图图片列表"); expect(within(place).getAllByRole("button").map((b) => b.textContent)).toEqual(["重试", "打开“设置”"]); }
    finally { await act(async () => { await setLanguage("en"); }); localStorage.removeItem(MIRROR_KEY); }
  });
});
