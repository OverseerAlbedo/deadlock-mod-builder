import { useState } from "react";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { setLanguage } from "../i18n";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MapCheck, MapPictureList, Project } from "../models";
import type { ComponentCatalog } from "../components/AssetCatalog";
import { ExtrasWorkspace } from "./ExtrasPage";
import { forceMapTextures } from "../build/mapTexturesSwitch";
import { resetMapTexturesFile } from "../build/mapTexturesCheck";
import { forgetMapPictureList } from "../build/MapTexturesRow";
import { forgetMapThumbnails, packedThumbnails } from "./MapTextures";
import { forgetReachNotices, NOTICES_ACCEPTED } from "../components/reachNotices";
import reference from "../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json";

const native = vi.hoisted(() => ({
  validateAssetPath: vi.fn(), previewExtra: vi.fn(), itemCatalog: vi.fn(), checkItemsFile: vi.fn(), projectItemsState: vi.fn(),
  mapPictureList: vi.fn(), mapSheetThumbnails: vi.fn(), mapPicturePreview: vi.fn(), previewSource: vi.fn(),
  checkMapTexturesFile: vi.fn(), projectMapTexturesState: vi.fn(), applyProjectMapTextures: vi.fn(), mapSourceSize: vi.fn(), rewriteMapTexturesFile: vi.fn(),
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
  forgetReachNotices(); resetMapTexturesFile(); forgetMapPictureList(); forgetMapThumbnails();
  forceMapTextures(true);
  latest = null;
  native.mapPictureList.mockResolvedValue(LIST);
  native.mapSheetThumbnails.mockResolvedValue(new ArrayBuffer(0));
  native.mapPicturePreview.mockResolvedValue(new ArrayBuffer(0));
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

  it("warns above the list when the file would pass 250 MB", async () => {
    native.mapPictureList.mockResolvedValue({ ...LIST, sizes: { [POSTERS]: 200 * MB, [PORTRAIT]: 90 * MB, [BADGES]: 1 } });
    await openMaps(withRows([{ picture: "sample_posters/2", source: "a.png" }, { picture: "sample_portrait/1", source: "b.png" }]));
    expect(await screen.findByText("Large: the map textures file would be about 290 MB after applying (2 changed sheets and pictures). It takes that much room in the addons folder, and a map texture pack is as large. More pictures on a sheet you already changed add nothing.")).toBeVisible();
  });
});
