import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../models";
import type { CatalogEntry, ComponentCatalog } from "../components/AssetCatalog";
import { setLanguage } from "../i18n";
import { ExtrasWorkspace } from "./ExtrasPage";
import { clearExtraMediaCache } from "./media";
import { forgetTrees } from "./effectTreesLoad";
import { EFFECTS_UNREAD } from "./effectTypes";
import { effectTrees } from "./effectFixtures";
import { openTabs } from "./extrasTabs";
import { reasonText } from "./soundTags";
import { LIST_NOTES, LIST_PARTS, PART_NOTES, UNREAD_REASON, WITHOUT_NOTES, showUnreadNote } from "./unreadNotes";
import reference from "../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json";

const native = vi.hoisted(() => ({
  extrasReadable: vi.fn(), previewExtra: vi.fn(), validateAssetPath: vi.fn(), discoverExtras: vi.fn(), heroScene: vi.fn(),
  effectTrees: vi.fn(), effectPreview: vi.fn(), cancel: vi.fn(),
}));
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), api: native }));

/** A Rust source of the components without its tests. */
const rust = (name: string) => readFileSync(resolve(process.cwd(), "src-tauri/crates/deadlock-components/src", name), "utf8").split(/^#\[cfg\(test\)\]/m)[0];
const UNREAD = rust("unread.rs"), SERVICE = rust("service.rs");
const CHINESE = "无法读取游戏的某些文件，例如因为游戏正在更新";
const listed = (parts: string[]) => {
  const line = /format!\("(Some of the game's files[^"]*)"\)/.exec(UNREAD)![1];
  return line.replace("{of}", parts.length ? ` (${parts.join(", ")})` : "");
};
/** The notes as the back end writes them while game files cannot be read, made from its sources. */
const HEROES = `Could not read heroes image references: ${EFFECTS_UNREAD}. Name-based images are still shown.`;
const NOTES: [string, string][] = [
  [HEROES, `无法读取英雄的图片引用：${CHINESE}。按名称找到的图片仍会显示。`],
  [HEROES.replace("heroes", "abilities"), `无法读取技能的图片引用：${CHINESE}。按名称找到的图片仍会显示。`],
  [EFFECTS_UNREAD, CHINESE],
  [`effects discovery: ${EFFECTS_UNREAD}`, `查找特效：${CHINESE}`],
  [`audio discovery: ${EFFECTS_UNREAD}`, `查找声音：${CHINESE}`],
  [`hero colors discovery: ${EFFECTS_UNREAD}`, `查找英雄颜色：${CHINESE}`],
  [listed(["images", "animations", "effects", "sounds", "colors"]), "无法读取游戏的某些文件，因此此列表不完整（图片、动画、特效、声音、颜色）。游戏可能正在更新。更新完成后请点击“重新加载资源”。"],
  [listed([]), "无法读取游戏的某些文件，因此此列表不完整。游戏可能正在更新。更新完成后请点击“重新加载资源”。"],
];

describe("The notes about game files that could not be read", () => {
  afterEach(() => setLanguage("en"));

  it("are known by the back end's own words", () => {
    expect(UNREAD).toContain(`pub const UNREAD: &str = "${UNREAD_REASON}";`);
    expect(EFFECTS_UNREAD).toBe(UNREAD_REASON);
    const icons = rust("icon_catalog.rs");
    expect(icons).toContain('format!("Could not read {name} image references: {{}}. Name-based images are still shown.")');
    expect([...icons.matchAll(/load\("(\w+)"\)\?/g)].map((found) => found[1])).toEqual(["heroes", "abilities"]);
    expect(PART_NOTES.slice(0, 2)).toEqual(["heroes", "abilities"].map((name) => `Could not read ${name} image references: {reason}. Name-based images are still shown.`));
    expect(SERVICE).toContain('format!("{} discovery: {{}}", kind.name())');
    expect(rust("resources.rs")).toMatch(/Self::Effects => "effects",\s*Self::Audio => "audio"/);
    expect(SERVICE).toContain('note_of("hero colors discovery: {}", &error)');
    expect(LIST_NOTES).toEqual([listed([]), listed(["{parts}"])]);
    expect(UNREAD).toContain('format!(" ({})", parts.join(", "))');
    // Every part of the list that can be missing has its word.
    const parts = new Set([...SERVICE.matchAll(/part\((?:if [^{]*\{ )?"(\w+)"(?: \} else \{ "(\w+)")?/g)].flatMap((found) => found.slice(1).filter(Boolean)));
    expect([...parts].sort()).toEqual(Object.keys(LIST_PARTS).sort());
    expect(rust("effect_trees.rs")).toContain('format!("The hero\'s model could not be read for the effects it names: {e}")');
    const sources = rust("effect_trees.rs") + rust("item_icons.rs");
    for (const note of WITHOUT_NOTES) expect(sources).toContain(`"${note}".into()`);
  });

  it("read in Chinese, and in English as they came", async () => {
    for (const [note] of NOTES) expect(showUnreadNote(note)).toBe(note);
    await setLanguage("zh-CN");
    for (const [note, chinese] of NOTES) expect(showUnreadNote(note)).toBe(chinese);
    for (const note of WITHOUT_NOTES) expect(showUnreadNote(note)).not.toBe(note);
    // The reason behind a sound that can only be looked at.
    expect(reasonText(`View only: ${EFFECTS_UNREAD}`)).toBe(`仅供查看：${CHINESE}`);
    // Another reason comes as it is.
    expect(showUnreadNote("The game definition references an image absent from this archive: a.vtex.")).toBe("The game definition references an image absent from this archive: a.vtex.");
  });
});

describe("Extras while a package file of the game cannot be read", () => {
  const project = { ...reference.cases[1].expected, hero_name: "Test hero", customization: { enabled: true, model_enabled: false } } as unknown as Project;
  const ICON = "panorama/images/heroes/test_card_psd.vtex_c";
  const icon = { path: ICON, target: ICON, label: "Hero card", supported: false, reason: EFFECTS_UNREAD, original_sha256: null } as unknown as CatalogEntry;
  const catalog: ComponentCatalog = { hero_path: project.original_model, icons: [icon], audio: [], effects: [], animations: [], variants: [], animation_unavailable: null, warnings: NOTES.map(([note]) => note), unread: 3 };
  beforeEach(() => {
    vi.clearAllMocks(); forgetTrees(); clearExtraMediaCache(); localStorage.clear(); openTabs.clear();
    native.previewExtra.mockRejectedValue({ message: "no preview" });
    native.extrasReadable.mockResolvedValue(false);
    native.effectTrees.mockResolvedValue(effectTrees);
    native.heroScene.mockReturnValue(new Promise(() => undefined));
    native.discoverExtras.mockResolvedValue(catalog);
  });
  afterEach(() => setLanguage("en"));

  it("shows the notes over the lists and an icon's reason under File details in both languages", async () => {
    const { container } = render(<ExtrasWorkspace project={project} update={vi.fn()} disabled={false} catalog={catalog} discover={vi.fn()} fail={vi.fn()} />);
    fireEvent.click((await screen.findAllByText("Hero card"))[0]);
    const details = () => container.querySelector<HTMLElement>(".extra-file-details")!;
    await waitFor(() => expect(details()).not.toBeNull());
    expect(details().querySelector("dd")!.textContent).toBe(EFFECTS_UNREAD);
    for (const [note] of NOTES) expect(screen.getAllByText(note).length).toBeGreaterThan(0);
    await act(() => setLanguage("zh-CN"));
    await waitFor(() => expect(details().querySelector("dd")!.textContent).toBe(CHINESE));
    for (const [note, chinese] of NOTES) {
      expect(screen.getAllByText(chinese).length).toBeGreaterThan(0);
      expect(screen.queryByText(note)).toBeNull();
    }
  });

  it("shows the notes about the effects in both languages", async () => {
    native.effectTrees.mockResolvedValue({ ...effectTrees, warnings: [WITHOUT_NOTES[0]] });
    native.effectPreview.mockRejectedValue({ message: "no preview" });
    render(<ExtrasWorkspace project={project} update={vi.fn()} disabled={false} catalog={{ ...catalog, warnings: [] }} discover={vi.fn()} fail={vi.fn()} />);
    fireEvent.click(screen.getByRole("tab", { name: /^Effects/ }));
    expect(await screen.findByText(WITHOUT_NOTES[0])).toBeInTheDocument();
    await act(() => setLanguage("zh-CN"));
    expect(await screen.findByText("无法读取游戏的技能定义，因此特效没有按技能分组。")).toBeInTheDocument();
  });
});
