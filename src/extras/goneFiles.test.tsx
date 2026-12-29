import { useState } from "react";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../models";
import type { ComponentCatalog } from "../components/AssetCatalog";
import { setLanguage, t } from "../i18n";
import { ExtrasWorkspace } from "./ExtrasPage";
import { clearExtraMediaCache, forgetIconFiles } from "./media";
import { itemCatalogFixture, itemsFileAnswers } from "./itemFixtures";
import { forgetItemCatalog } from "./Items";
import { forgetObjects } from "./Objects";
import { hazeObjects, DAGGER } from "./objectFixtures";
import { forceItemsFile } from "../build/itemsFileSwitch";
import { soundCatalog } from "./soundFixtures";
import { forgetGoneFiles } from "./goneFiles";
import { clearPictureChecks, markPicture, PICTURE_NOT_READABLE } from "./pictureChecks";
import reference from "../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json";

const native = vi.hoisted(() => ({
  filesGone: vi.fn(), validateAssetPath: vi.fn(), previewExtra: vi.fn(), previewImage: vi.fn(), preview: vi.fn(), fileStamps: vi.fn(),
  itemCatalog: vi.fn(), itemNamesState: vi.fn(), projectItemsState: vi.fn(), checkItemsFile: vi.fn(), abilityObjectCatalog: vi.fn(), soundEditPreview: vi.fn(),
}));
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), api: native }));

const GONE = "File not found", SENTENCE = "Your file is not where it was: it was moved, renamed or deleted. Put it back, or click Change file and choose it where it is now.";
const NOW = "a".repeat(64), BEFORE = "b".repeat(64);
const HERO = (reference.cases[1].expected as unknown as Project).original_model;
const asset = (target: string, extra = {}) => ({ path: target, target, label: target.split("/").pop()!, supported: true, original_sha256: NOW, ...extra });
const BADGE = asset("panorama/images/heroes/badge.vtex_c"), FRAME = asset("panorama/images/heroes/frame.vtex_c"), PORTRAIT = asset("panorama/images/heroes/portrait.vtex_c");
const TRAIL = asset("particles/hero/trail.vpcf_c");
const [SHOT, OTHER_SHOT] = soundCatalog.filter((entry) => entry.supported && !entry.shared);
const catalog: ComponentCatalog = { hero_path: HERO, icons: [PORTRAIT, BADGE, FRAME], audio: soundCatalog, effects: [TRAIL], animations: [], variants: [], animation_unavailable: null, warnings: [], materials: [] };
const ITEM_CATALOG = itemCatalogFixture(), ITEMS = ITEM_CATALOG.items;
const row = (target: string, source: string, extra = {}) => ({ enabled: true, source, target, original_sha256: NOW, allow_shared: true, ...extra });
/** The answer of a preview: a header, then the picture's bytes. */
function picture() {
  const head = new TextEncoder().encode(JSON.stringify({ mime_type: "image/png", details: {} })), out = new ArrayBuffer(4 + head.length);
  new DataView(out).setUint32(0, head.length, true); new Uint8Array(out, 4).set(head);
  return out;
}
/** What is not on the disk. */
let gone: string[] = [];
function Harness({ customization }: { customization: Record<string, unknown> }) {
  const [project, set] = useState({ ...reference.cases[1].expected, hero_name: "One", customization: { enabled: true, model_enabled: false, ...customization } } as unknown as Project);
  return <ExtrasWorkspace project={project} update={set} disabled={false} catalog={catalog} discover={vi.fn()} fail={vi.fn()} />;
}
beforeEach(() => {
  vi.clearAllMocks();
  clearExtraMediaCache(); forgetItemCatalog(); forgetObjects(); forgetGoneFiles(); clearPictureChecks(); forgetIconFiles();
  localStorage.clear();
  gone = [];
  native.filesGone.mockImplementation(async (paths: string[]) => paths.map((path) => gone.includes(path)));
  native.validateAssetPath.mockImplementation(async (path: string) => path);
  // The game's own picture is not drawn here; a replacement is refused with the reason of a file that is gone.
  native.previewExtra.mockImplementation((request: { source?: string }) => request.source ? Promise.reject({ message: "Unsupported replacement file" }) : Promise.reject({ message: "busy" }));
  native.fileStamps.mockImplementation(async (paths: string[]) => paths.map(() => null));
  native.preview.mockRejectedValue(new Error("No model"));
  native.soundEditPreview.mockRejectedValue({ message: "Unsupported replacement file" });
  native.itemCatalog.mockImplementation(async () => ITEM_CATALOG);
  native.itemNamesState.mockImplementation(async () => ({ found: false, names: {}, languages: [], rows: [], unknown: [] }));
  native.abilityObjectCatalog.mockImplementation(async () => ({ ...hazeObjects(), hero_path: HERO }));
  itemsFileAnswers(native);
});
afterEach(async () => { cleanup(); forceItemsFile(null); await act(() => setLanguage("en")); });
const press = (name: string | RegExp) => fireEvent.click(screen.getByRole("button", { name }));
const box = (name: RegExp) => screen.getByRole("tab", { name });
const openTab = async (name: RegExp) => { fireEvent.click(box(name)); await act(async () => {}); };
const settle = () => act(async () => {});
const back = async () => { fireEvent.focus(window); await settle(); };
const list = (name: string) => within(screen.getByRole("region", { name }));
const editor = () => within(screen.getByRole("complementary", { name: "Replacement editor" }));

describe("A saved row whose own file is not on the disk", () => {
  const all = {
    icons: [row(BADGE.target, "C:/art/badge.png"), row(FRAME.target, "C:/art/frame.png")], audio: [row(SHOT.target, "C:/art/shot.wav", { original_sha256: undefined })],
    effects: [row(TRAIL.target, "C:/art/trail.vpcf_c")], item_icons: [row(ITEMS[0].target, "C:/art/item.png", { original_sha256: undefined })],
    ability_objects: [{ target: DAGGER, enabled: true, source: "C:/art/dagger.glb", fit: {} }],
  };
  const FILES = ["C:/art/badge.png", "C:/art/frame.png", "C:/art/shot.wav", "C:/art/trail.vpcf_c", "C:/art/item.png"];

  it("reads File not found in Icons with what to do beside it, never that the file is not supported, until it is back", async () => {
    gone = ["C:/art/badge.png"];
    render(<Harness customization={all} />);
    await settle();
    const rows = list("Icons assets");
    expect(rows.getByRole("button", { name: /badge/ })).toHaveTextContent(GONE);
    expect(rows.getByRole("button", { name: /badge/ }).querySelector(".extra-asset-state")).toHaveClass("attention");
    expect(rows.getByRole("button", { name: /frame/ })).toHaveTextContent("Replaced");
    press(/badge/);
    await settle();
    expect(editor().getByText(SENTENCE)).toBeInTheDocument();
    expect(editor().queryByText("Unsupported replacement file")).toBeNull();
    expect(editor().getByRole("button", { name: "Change file" })).toBeEnabled();
    // The file's own line has no tick.
    expect(document.querySelector(".extra-dropzone")).toHaveClass("unreadable");
    expect(document.querySelector(".extra-dropzone")).toHaveTextContent(GONE);
    gone = [];
    native.previewExtra.mockClear();
    await back();
    expect(rows.getByRole("button", { name: /badge/ })).toHaveTextContent("Replaced");
    expect(editor().queryByText(SENTENCE)).toBeNull();
    // The preview is asked for again.
    await waitFor(() => expect(native.previewExtra).toHaveBeenCalledWith(expect.objectContaining({ source: "C:/art/badge.png" })));
  });

  it("reads so in Sounds, Effects and Items too, and marks the box of every tab whose count stays", async () => {
    gone = [...FILES, "C:/art/dagger.glb"];
    render(<Harness customization={all} />);
    await settle();
    for (const [name, count] of [[/^Icons/, "· 2 changed"], [/^Sounds/, "· 1 changed"], [/^Effects/, "· 1 changed"], [/^Items/, "· 1 changed"], [/^Objects/, "· 1 changed"]] as const) {
      expect(box(name)).toHaveClass("attention");
      expect(box(name)).toHaveTextContent(count);
      // The tooltip is the whole box's.
      expect(box(name)).toHaveAttribute("title", GONE);
    }
    await openTab(/^Sounds/);
    const state = document.querySelector(".sounds-state.attention")!;
    expect(state).toHaveTextContent(GONE);
    fireEvent.click(state.closest("button")!);
    await settle();
    expect(editor().getByText(SENTENCE)).toBeInTheDocument();
    // Its variation is the one shown, and the list of variations names it so. The sound editor gives the same reason.
    expect((screen.getByLabelText("Variation") as HTMLSelectElement).selectedOptions[0]).toHaveTextContent("1 of 5 · file not found");
    press("Edit the part, volume and fades");
    await settle();
    expect(document.querySelector(".sound-wave-empty")).toHaveTextContent(GONE);
    expect(document.body).not.toHaveTextContent("Unsupported replacement file");
    expect(native.soundEditPreview).not.toHaveBeenCalled();
    await openTab(/^Effects/);
    fireEvent.click(screen.getByRole("radio", { name: "Replace a file" }));
    await settle();
    expect(list("Effects assets").getByRole("button", { name: /trail/ })).toHaveTextContent(GONE);
    press(/trail/);
    expect(editor().getByText(SENTENCE)).toBeInTheDocument();
    await openTab(/^Items/);
    expect(box(/^Items/)).toHaveClass("attention");
    const tile = await screen.findByRole("button", { name: /, file not found$/ });
    expect(tile.title).toMatch(/. · File not found$/);
    fireEvent.click(tile);
    await settle();
    expect(editor().getByText(SENTENCE)).toBeInTheDocument();
    expect(editor().getAllByText(GONE).length).toBeGreaterThan(0);
    gone = [];
    await back();
    for (const name of [/^Icons/, /^Sounds/, /^Effects/, /^Items/, /^Objects/]) await waitFor(() => expect(box(name)).toHaveClass("changed"));
  });

  it("marks the box for a file that is no picture as for one that is gone, once a preview has found it", async () => {
    render(<Harness customization={{ icons: all.icons }} />);
    await settle();
    expect(box(/^Icons/)).toHaveClass("changed");
    act(() => markPicture(FILES[0], false));
    expect(box(/^Icons/)).toHaveClass("attention");
    expect(box(/^Icons/)).toHaveAttribute("title", "Not a picture");
    expect(document.querySelector(".studio-action-bar")).toHaveClass("attention");
    expect(document.querySelector(".studio-action-text")).toHaveTextContent(/Look at what is marked in .*Icons \(Not a picture\)/);
    expect(box(/^Icons/)).toHaveTextContent("· 2 changed");
    act(() => markPicture(FILES[0], true));
    expect(box(/^Icons/)).toHaveClass("changed");
  });

  it("learns by itself which replacement of Icons is no picture, once for each file, and again only for a file that changed", async () => {
    let time = 1, readable = false;
    native.fileStamps.mockImplementation(async (paths: string[]) => paths.map(() => ({ len: 10, modified_ms: time })));
    native.previewExtra.mockImplementation((request: { source?: string }) => Promise.reject({ message: request.source === FILES[1] && !readable ? `${PICTURE_NOT_READABLE}: ${FILES[1]}.` : "busy" }));
    const asked = () => native.previewExtra.mock.calls.filter(([request]) => request.source).map(([request]) => request.source);
    render(<Harness customization={{ icons: [...all.icons, row(PORTRAIT.target, "C:/art/off.png", { enabled: false })] }} />);
    await waitFor(() => expect(box(/^Icons/)).toHaveClass("attention"));
    expect(box(/^Icons/)).toHaveAttribute("title", "Not a picture");
    expect(document.querySelector(".studio-action-bar")).toHaveClass("attention");
    expect(document.querySelector(".studio-action-text")).toHaveTextContent(/Look at what is marked in .*Icons \(Not a picture\)/);
    expect(asked().sort()).toEqual([FILES[0], FILES[1]].sort());
    // What could not be told for another reason is asked for again; a file that is known is not.
    await back(); await back();
    expect(asked().filter((path) => path === FILES[1])).toHaveLength(1);
    time = 2; readable = true;
    native.previewExtra.mockImplementation((request: { source?: string }) => request.source ? Promise.resolve(picture()) : Promise.reject({ message: "busy" }));
    await back();
    await waitFor(() => expect(box(/^Icons/)).toHaveClass("changed"));
    const now = asked().length;
    await back();
    expect(asked()).toHaveLength(now);
  });

  it("reaches the rows of a tab the page opens on, which are there before the answer", async () => {
    for (const [tab, row] of [[/^Sounds/, () => document.querySelector(".sounds-state.attention")], [/^Items/, () => screen.queryByRole("button", { name: /, file not found$/ })]] as const) {
      gone = [];
      render(<Harness customization={all} />);
      await openTab(tab);
      cleanup();
      forgetGoneFiles();
      render(<Harness customization={all} />);
      await settle();
      expect(box(tab)).toHaveAttribute("aria-selected", "true");
      expect(row()).toBeNull();
      gone = FILES;
      await back();
      expect(row()).not.toBeNull();
      gone = [];
      await back();
      expect(row()).toBeNull();
      cleanup();
    }
  });

  it("asks once, for each file once, when the page is opened, when a tab is opened and when the window is back", async () => {
    // One file for every variation: 128 sounds, two files.
    const audio = Array.from({ length: 128 }, (_, i) => row(`sounds/n${i}.vsnd_c`, i % 2 ? "C:/art/one.wav" : "C:/art/two.wav"));
    render(<Harness customization={{ ...all, audio }} />);
    await settle();
    const asked = ["C:/art/badge.png", "C:/art/frame.png", "C:/art/two.wav", "C:/art/one.wav", "C:/art/trail.vpcf_c", "C:/art/item.png", "C:/art/dagger.glb"];
    expect(native.filesGone.mock.calls).toEqual([[asked]]);
    // Not by the check of a chosen file, one call each.
    expect(native.validateAssetPath).not.toHaveBeenCalled();
    await openTab(/^Sounds/);
    expect(native.filesGone.mock.calls).toEqual([[asked], [asked]]);
    // Drawn again without a new question.
    fireEvent.change(screen.getByRole("textbox", { name: "Search sounds" }), { target: { value: "x" } });
    await settle();
    expect(native.filesGone).toHaveBeenCalledTimes(2);
    await back();
    expect(native.filesGone).toHaveBeenCalledTimes(3);
  });

  it("says nothing when the question fails, nor for a file that is there with an ending the app does not take", async () => {
    native.filesGone.mockRejectedValue(new Error("busy"));
    render(<Harness customization={{ icons: [row(BADGE.target, "C:/art/badge.webp")] }} />);
    await settle();
    expect(list("Icons assets").getByRole("button", { name: /badge/ })).toHaveTextContent("Replaced");
    expect(box(/^Icons/)).toHaveClass("changed");
    // The check for a chosen file, which refuses an ending, is not the question.
    expect(native.validateAssetPath).not.toHaveBeenCalled();
  });

  it("says it before the mark of a game update, which comes when the file is back and can be compared", async () => {
    gone = ["C:/art/badge.png"];
    render(<Harness customization={{ icons: [row(BADGE.target, "C:/art/badge.png", { original_sha256: BEFORE })] }} />);
    await settle();
    const tile = () => list("Icons assets").getByRole("button", { name: /badge/ });
    expect(tile()).toHaveTextContent(GONE);
    expect(box(/^Icons/)).toHaveAttribute("title", GONE);
    press(/badge/);
    expect(screen.queryByRole("button", { name: "Keep my replacement" })).toBeNull();
    gone = [];
    await back();
    expect(tile()).toHaveTextContent("Changed by a game update");
    expect(box(/^Icons/)).toHaveAttribute("title", "Changed by a game update");
    expect(screen.getByRole("button", { name: "Keep my replacement" })).toBeEnabled();
  });

  it("leaves the words of a row switched off, paused or without a file, and marks no box for them", async () => {
    gone = FILES;
    const off = { icons: [row(BADGE.target, "C:/art/badge.png", { enabled: false }), row(FRAME.target, "")], audio: [{ enabled: true, target: OTHER_SHOT.target, silence: true }] };
    render(<Harness customization={off} />);
    await settle();
    expect(list("Icons assets").getByRole("button", { name: /badge/ })).toHaveTextContent("Paused");
    expect(list("Icons assets").getByRole("button", { name: /frame/ })).toHaveTextContent("Needs attention");
    expect(box(/^Icons/)).not.toHaveClass("attention");
    await openTab(/^Sounds/);
    expect(document.querySelector(".sounds-state.changed")).toHaveTextContent(/silenced/i);
    cleanup();
    render(<Harness customization={{ ...all, enabled: false }} />);
    await openTab(/^Icons/);
    expect(list("Icons assets").getByRole("button", { name: /badge/ })).toHaveTextContent("Paused");
    for (const name of [/^Icons/, /^Sounds/, /^Effects/, /^Items/, /^Objects/]) expect(box(name)).not.toHaveClass("attention");
  });

  it("takes no room from the name in the list of objects: the badges' column is as wide as its widest badge", () => {
    const css = readFileSync(join(process.cwd(), "src/extras/objects.css"), "utf8");
    expect(/button\.objects-row \{[^}]*grid-template-columns: ([^;]+);/.exec(css)![1]).toBe("minmax(0, 1fr) min-content");
    expect(/\.objects-marks \{([^}]*)\}/.exec(css)![1]).toContain("flex-wrap: wrap");
  });

  it("is said in Chinese, and names the button of the file's own box as that box does", async () => {
    gone = FILES;
    render(<Harness customization={all} />);
    const source = readFileSync(join(process.cwd(), "src/extras/Dropzone.tsx"), "utf8");
    const button = /\{source \? t\("([^"]+)"\) : t\("Choose file"\)\}/.exec(source)![1];
    expect(SENTENCE).toContain(`click ${button} and`);
    await act(() => setLanguage("zh-CN"));
    await settle();
    expect(document.querySelectorAll(".extra-asset-state.attention")[0]).toHaveTextContent("找不到文件");
    expect(t(SENTENCE)).toContain(`“${t(button)}”`);
    await openTab(new RegExp(`^${t("Items")}`));
    fireEvent.click(await screen.findByRole("button", { name: /找不到文件$/ }));
    await settle();
    expect(document.body).toHaveTextContent(t(SENTENCE));
    expect(document.body).not.toHaveTextContent(GONE);
  });
});
