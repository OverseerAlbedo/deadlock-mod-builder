import { useState } from "react";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../models";
import type { ComponentCatalog, HeroMaterialEntry } from "../components/AssetCatalog";
import { setLanguage } from "../i18n";
import { ExtrasWorkspace } from "./ExtrasPage";
import { clearExtraMediaCache } from "./media";
import { itemCatalogFixture, itemsFileAnswers } from "./itemFixtures";
import { forgetItemCatalog } from "./Items";
import { forceItemsFile } from "../build/itemsFileSwitch";
import { soundCatalog } from "./soundFixtures";
import reference from "../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json";

const native = vi.hoisted(() => ({
  validateAssetPath: vi.fn(), previewExtra: vi.fn(), previewImage: vi.fn(), preview: vi.fn(), fileStamps: vi.fn(),
  itemCatalog: vi.fn(), itemNamesState: vi.fn(), projectItemsState: vi.fn(), checkItemsFile: vi.fn(),
}));
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), api: native }));

const MARK = "Changed by a game update";
const NOW = "a".repeat(64), BEFORE = "b".repeat(64);
const HERO = (reference.cases[1].expected as unknown as Project).original_model;
const asset = (target: string, extra = {}) => ({ path: target, target, label: target.split("/").pop()!, supported: true, original_sha256: NOW, ...extra });
const PORTRAIT = asset("panorama/images/heroes/portrait.vtex_c", { shared: true }), BADGE = asset("panorama/images/heroes/badge.vtex_c"), FRAME = asset("panorama/images/heroes/frame.vtex_c");
const TRAIL = asset("particles/hero/trail.vpcf_c"), SMOKE = asset("particles/hero/smoke.vpcf_c");
const material = (name: string): HeroMaterialEntry => ({
  path: `models/heroes/one/materials/${name}.vmat`, target: `models/heroes/one/materials/${name}.vmat_c`, label: name, shader: "pbr.vfx", supported: true, reason: "", tint: [1, 1, 1],
  albedo: [1, 1, 1], tint_masked: false, color_texture: null, used_by: [], shared: false, original_sha256: NOW,
});
const CLOTH = material("cloth"), SKIN = material("skin");
const [SHOT, OTHER_SHOT] = soundCatalog.filter((entry) => entry.supported && !entry.shared);
const catalog: ComponentCatalog = {
  hero_path: HERO, icons: [PORTRAIT, BADGE, FRAME], audio: soundCatalog, effects: [TRAIL, SMOKE], animations: [], variants: [], animation_unavailable: null, warnings: [], materials: [CLOTH, SKIN],
};
const ITEM_CATALOG = itemCatalogFixture();
const ITEMS = ITEM_CATALOG.items;
/** Every write of the page (one write is one undo step). */
const writes: Project[] = [];
function Harness({ customization }: { customization: Record<string, unknown> }) {
  const [project, set] = useState({ ...reference.cases[1].expected, hero_name: "One", customization: { enabled: true, model_enabled: false, ...customization } } as unknown as Project);
  return <ExtrasWorkspace project={project} update={(next) => { writes.push(next); set(next); }} disabled={false} catalog={catalog} discover={vi.fn()} fail={vi.fn()} />;
}
function packet() {
  const head = new TextEncoder().encode(JSON.stringify({ mime_type: "image/png", details: {} }));
  const buffer = new ArrayBuffer(4 + head.length + 8);
  new DataView(buffer).setUint32(0, head.length, true);
  new Uint8Array(buffer, 4, head.length).set(head);
  return buffer;
}
beforeEach(() => {
  vi.clearAllMocks();
  clearExtraMediaCache();
  forgetItemCatalog();
  localStorage.clear();
  writes.length = 0;
  native.previewExtra.mockImplementation(async () => packet());
  native.fileStamps.mockImplementation(async (paths: string[]) => paths.map(() => null));
  native.preview.mockRejectedValue(new Error("No model"));
  native.itemCatalog.mockImplementation(async () => ITEM_CATALOG);
  native.itemNamesState.mockImplementation(async () => ({ found: false, names: {}, languages: [], rows: [], unknown: [] }));
  itemsFileAnswers(native);
  vi.stubGlobal("URL", Object.assign(URL, { createObjectURL: vi.fn(() => "blob:test"), revokeObjectURL: vi.fn() }));
});
afterEach(async () => { cleanup(); forceItemsFile(null); await act(() => setLanguage("en")); });
const press = (name: string | RegExp) => fireEvent.click(screen.getByRole("button", { name }));
const openTab = (name: RegExp) => fireEvent.click(screen.getByRole("tab", { name }));

describe("A saved row whose game file a game update changed", () => {
  const icon = { enabled: true, source: "C:/art/portrait.png", target: PORTRAIT.target, allow_shared: true, original_sha256: BEFORE, fit: "cover", note: 1 };

  it("is marked in Icons, and one click keeps it: the fingerprint is written and nothing else", async () => {
    const customization = { icons: [icon, { enabled: true, source: "C:/art/badge.png", target: BADGE.target, original_sha256: NOW, fit: "contain" }] };
    render(<Harness customization={customization} />);
    const rows = within(screen.getByRole("region", { name: "Icons assets" }));
    expect(rows.getByRole("button", { name: /portrait/ })).toHaveTextContent(MARK);
    expect(rows.getByRole("button", { name: /badge/ })).toHaveTextContent("Replaced");
    // One marked row has no button over the list.
    expect(screen.queryByRole("button", { name: /^Keep my/ })).toBeNull();
    press(/portrait/);
    await act(async () => {});
    expect(writes).toEqual([]);
    press("Keep my replacement");
    expect(writes).toHaveLength(1);
    expect(writes[0].customization).toEqual({ enabled: true, model_enabled: false, ...customization, icons: [{ ...icon, original_sha256: NOW }, customization.icons[1]] });
    expect(rows.getByRole("button", { name: /portrait/ })).toHaveTextContent("Replaced");
    expect(screen.queryByRole("button", { name: "Keep my replacement" })).toBeNull();
  });

  it("keeps all marked rows of a list in one step, and leaves the rows that are not marked", async () => {
    const customization = {
      icons: [
        icon,
        // Paused: the build leaves it out, so it is not marked until it is switched on again.
        { enabled: false, source: "C:/art/badge.png", target: BADGE.target, original_sha256: BEFORE },
        { enabled: true, source: "C:/art/frame.png", target: FRAME.target, original_sha256: BEFORE },
        // Without a fingerprint nothing is known of the file it was made for.
        { enabled: true, source: "C:/art/gone.png", target: "panorama/images/heroes/gone.vtex_c", original_sha256: BEFORE },
      ],
    };
    render(<Harness customization={customization} />);
    expect(screen.getByText("A game update changed 2 files you replaced.")).toBeInTheDocument();
    press("Keep my 2 replacements");
    await act(async () => {});
    expect(writes).toHaveLength(1);
    expect(writes[0].customization.icons).toEqual(customization.icons.map((row, i) => (i === 0 || i === 2 ? { ...row, original_sha256: NOW } : row)));
    expect(screen.queryByText(/A game update changed/)).toBeNull();
  });

  it("says first what else a row needs, and marks nothing without a saved fingerprint", () => {
    render(<Harness customization={{ icons: [{ ...icon, allow_shared: false }, { enabled: true, source: "C:/art/badge.png", target: BADGE.target }] }} />);
    const rows = within(screen.getByRole("region", { name: "Icons assets" }));
    expect(rows.getByRole("button", { name: /portrait/ })).toHaveTextContent("Needs attention");
    expect(rows.getByRole("button", { name: /badge/ })).toHaveTextContent("Replaced");
  });

  it("is marked and kept in Sounds, a silenced sound too, with its volume and timing", async () => {
    const rows = [
      { enabled: true, source: "C:/art/shot.wav", target: SHOT.target, allow_shared: false, original_sha256: BEFORE, volume_percent: 140, audio_fit: "trim" },
      { enabled: true, target: OTHER_SHOT.target, allow_shared: false, original_sha256: BEFORE, silence: true },
    ];
    render(<Harness customization={{ audio: rows }} />);
    openTab(/Sounds/);
    const library = within(screen.getByRole("region", { name: "Sounds assets" }));
    const marked = library.getAllByText(MARK);
    expect(marked.length).toBeGreaterThan(0);
    fireEvent.click(marked[0]);
    await act(async () => {});
    press("Keep my replacement");
    expect(writes).toHaveLength(1);
    const kept = (row: (typeof rows)[number]) => ({ ...row, original_sha256: soundCatalog.find((entry) => entry.target === row.target)!.original_sha256 });
    const first = writes[0].customization.audio!;
    expect(first.filter((row, i) => row.original_sha256 !== rows[i].original_sha256)).toHaveLength(1);
    fireEvent.click(library.getAllByText(MARK)[0]);
    press("Keep my replacement");
    expect(writes[1].customization.audio).toEqual(rows.map(kept));
    expect(library.queryByText(MARK)).toBeNull();
  });

  it("keeps all marked sounds in one step", async () => {
    const rows = [SHOT, OTHER_SHOT].map((entry) => ({ enabled: true, source: "C:/art/shot.wav", target: entry.target, original_sha256: BEFORE, volume_percent: 100 }));
    render(<Harness customization={{ audio: rows }} />);
    openTab(/Sounds/);
    press("Keep my 2 replacements");
    await act(async () => {});
    expect(writes).toHaveLength(1);
    expect(writes[0].customization.audio).toEqual([SHOT, OTHER_SHOT].map((entry, i) => ({ ...rows[i], original_sha256: entry.original_sha256 })));
  });

  it("is marked and kept among the effect files", async () => {
    const row = { enabled: true, source: "C:/art/trail.vpcf_c", target: TRAIL.target, allow_shared: false, original_sha256: BEFORE };
    render(<Harness customization={{ effects: [row] }} />);
    openTab(/Effects/);
    fireEvent.click(screen.getByRole("radio", { name: "Replace a file" }));
    const tile = within(screen.getByRole("region", { name: "Effects assets" })).getByRole("button", { name: /trail/ });
    expect(tile).toHaveTextContent(MARK);
    fireEvent.click(tile);
    await act(async () => {});
    press("Keep my replacement");
    expect(writes.map((p) => p.customization.effects)).toEqual([[{ ...row, original_sha256: NOW }]]);
  });

  it("is marked and kept in Items", async () => {
    const rows = ITEMS.slice(0, 2).map((entry) => ({ enabled: true, source: "C:/art/item.png", target: entry.target, allow_shared: false, original_sha256: BEFORE, fit: "contain" }));
    render(<Harness customization={{ item_icons: rows }} />);
    openTab(/^Items/);
    const tile = await screen.findByRole("button", { name: new RegExp(`${ITEMS[0].label}.*${MARK}`, "i") });
    fireEvent.click(tile);
    await act(async () => {});
    press("Keep my replacement");
    expect(writes.at(-1)!.customization.item_icons).toEqual([{ ...rows[0], original_sha256: ITEMS[0].original_sha256 }, rows[1]]);
    expect(writes).toHaveLength(1);
  });

  it.each([[true, "Apply item changes stops here."], [false, "Analyze and the build stop here."]])("says in Items what stops until it is kept (own items file: %s)", async (on, stops) => {
    forceItemsFile(on);
    render(<Harness customization={{ item_icons: [{ enabled: true, source: "C:/art/item.png", target: ITEMS[0].target, allow_shared: false, original_sha256: BEFORE, fit: "contain" }] }} />);
    openTab(/^Items/);
    fireEvent.click(await screen.findByRole("button", { name: new RegExp(`${ITEMS[0].label}.*${MARK}`, "i") }));
    await act(async () => {});
    expect(screen.getByText(/^Compare it with the original as it is now/)).toHaveTextContent(`Until you keep it or remove it, ${stops}`);
  });

  it("is marked and kept in Colors, one material or all, with its colors as they are", async () => {
    const rows = [CLOTH, SKIN].map((entry, i) => ({ enabled: true, target: entry.target, original_sha256: BEFORE, allow_shared: false, color: [1, 0, i], brightness: 1.2 }));
    render(<Harness customization={{ hero_materials: { materials: rows } }} />);
    openTab(/Colors/);
    const list = screen.getByRole("listbox", { name: "Materials" });
    const option = within(list).getByRole("option", { name: /cloth/ });
    expect(option).toHaveTextContent(MARK);
    expect(screen.getByText("A game update changed 2 materials you recolored.")).toBeInTheDocument();
    fireEvent.click(option);
    await act(async () => {});
    press("Keep my color");
    expect(writes).toHaveLength(1);
    expect(writes[0].customization.hero_materials).toEqual({ materials: [{ ...rows[0], original_sha256: NOW }, rows[1]] });
    expect(within(list).getByRole("option", { name: /cloth/ })).not.toHaveTextContent(MARK);
    expect(within(list).getByRole("option", { name: /skin/ })).toHaveTextContent(MARK);
  });

  it("keeps all marked colors in one step", async () => {
    const rows = [CLOTH, SKIN].map((entry) => ({ enabled: true, target: entry.target, original_sha256: BEFORE, color: [1, 0, 0] }));
    render(<Harness customization={{ hero_materials: { enabled: true, materials: rows } }} />);
    openTab(/Colors/);
    press("Keep my 2 colors");
    await act(async () => {});
    expect(writes.map((p) => p.customization.hero_materials)).toEqual([{ enabled: true, materials: rows.map((row) => ({ ...row, original_sha256: NOW })) }]);
  });

  it("reads the items for the box again after Reload assets, with their tab closed", async () => {
    const box = () => screen.getByRole("tab", { name: /^Items/ });
    render(<Harness customization={{ item_icons: [{ enabled: true, source: "C:/art/own.png", target: ITEMS[0].target, original_sha256: ITEMS[0].original_sha256, allow_shared: true }] }} />);
    await act(async () => {});
    expect(box()).toHaveClass("changed");
    native.itemCatalog.mockImplementation(async () => ({ ...ITEM_CATALOG, items: ITEMS.map((item) => ({ ...item, original_sha256: "c".repeat(64) })) }));
    press("Reload assets");
    await waitFor(() => expect(box()).toHaveClass("attention"));
    expect(native.itemCatalog).toHaveBeenCalledTimes(2);
  });

  it("reads the items for the box only where a saved item icon could be marked", async () => {
    const saved = { enabled: true, source: "C:/art/own.png", target: ITEMS[0].target, original_sha256: BEFORE, allow_shared: true };
    for (const customization of [{}, { item_icons: [{ ...saved, enabled: false }] }, { item_icons: [{ ...saved, original_sha256: undefined }] }, { enabled: false, item_icons: [saved] }]) {
      render(<Harness customization={customization} />);
      await act(async () => {});
      expect(native.itemCatalog).not.toHaveBeenCalled();
      cleanup();
    }
  });

  it("marks the box of every tab that holds one, whichever tab is open, and only while the row is marked", async () => {
    const row = (target: string, original_sha256 = BEFORE) => ({ enabled: true, source: "C:/art/own.png", target, original_sha256, allow_shared: true });
    const all = { icons: [row(BADGE.target)], audio: [row(SHOT.target)], effects: [row(TRAIL.target)], hero_materials: { materials: [{ enabled: true, target: CLOTH.target, original_sha256: BEFORE, color: [1, 0, 0] }] }, item_icons: [row(ITEMS[0].target)] };
    render(<Harness customization={all} />);
    const box = (name: RegExp) => screen.getByRole("tab", { name });
    for (const name of [/^Icons/, /^Sounds/, /^Effects/, /^Colors/]) {
      expect(box(name)).toHaveClass("attention");
      expect(within(box(name)).getByTitle(MARK)).toHaveTextContent(/· 1 changed$/);
    }
    // The items are read for that beside the page, before their tab is opened.
    await waitFor(() => expect(box(/^Items/)).toHaveClass("attention"));
    expect(native.itemCatalog.mock.calls).toEqual([[false]]);
    openTab(/^Items/);
    await act(async () => {});
    expect(box(/^Items/)).toHaveClass("attention");
    openTab(/^Icons/);
    press(/badge/);
    await act(async () => {});
    press("Keep my replacement");
    expect(box(/^Icons/)).toHaveClass("changed");
    expect(within(box(/^Icons/)).getByTitle("Contains replacements")).toBeInTheDocument();
    expect(box(/^Items/)).toHaveClass("attention");
    cleanup();
    // Paused: no row is marked, so no box is.
    render(<Harness customization={{ ...all, enabled: false }} />);
    for (const name of [/^Icons/, /^Sounds/, /^Effects/, /^Colors/, /^Items/]) expect(box(name)).not.toHaveClass("attention");
  });

  it("leaves a picture of the Select screen page to that page's boxes", () => {
    const roster = { ...asset("panorama/images/heroes/card.vtex_c"), select_screen: "roster" };
    catalog.icons.push(roster as (typeof catalog.icons)[number]);
    try {
      render(<Harness customization={{ icons: [{ enabled: true, source: "C:/art/card.png", target: roster.target, original_sha256: BEFORE }] }} />);
      expect(screen.getByRole("tab", { name: /^Icons/ })).toHaveClass("quiet");
    } finally { catalog.icons.pop(); }
  });

  it("reads in Chinese", async () => {
    await act(() => setLanguage("zh-CN"));
    render(<Harness customization={{ icons: [icon, { enabled: true, source: "C:/art/badge.png", target: BADGE.target, original_sha256: BEFORE }] }} />);
    expect(screen.getAllByText("因游戏更新而更改")).toHaveLength(2);
    expect(screen.getByText("游戏更新更改了你替换过的 2 个文件。")).toBeInTheDocument();
    press(/portrait/);
    await act(async () => {});
    expect(screen.getByRole("button", { name: "保留我的替换" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "保留我的 2 项替换" })).toBeInTheDocument();
  });
});
