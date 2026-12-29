import { useState } from "react";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../models";
import { MIRROR_KEY, setLanguage } from "../i18n";
import { forgetGameNames, loadGameNames } from "../i18n/gameNames";
import { forgetObjects, Objects } from "./Objects";
import { hazeObjects } from "./objectFixtures";
import reference from "../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json";

// Objects → "Also used by" in Chinese: the other heroes are named as the game names them in the
// interface language (made-up names stand in for the game's), joined the Chinese way; in English
// the names stay as the catalog gives them.
const native = vi.hoisted(() => ({ abilityObjectCatalog: vi.fn(), gameNames: vi.fn() }));
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), api: native }));

const NAMES = { language: "zh-CN", heroes: { Mina: "测试甲", Vyper: "测试乙" }, items: {}, missing: [] };
const base = { ...reference.cases[1].expected, original_model: "models/heroes_staging/haze/haze.vmdl", hero_name: "Haze", customization: { enabled: true, model_enabled: false } } as unknown as Project;

function Page() {
  const [p, set] = useState(() => structuredClone(base));
  return <Objects project={p} update={set} disabled={false} canLoad hero="Haze" revision={0} shown operate={vi.fn() as never} fail={vi.fn()} />;
}

beforeEach(async () => {
  vi.clearAllMocks();
  forgetObjects();
  native.abilityObjectCatalog.mockImplementation(async () => hazeObjects());
  native.gameNames.mockResolvedValue(NAMES);
  await act(() => setLanguage("zh-CN"));
  await act(() => loadGameNames("zh-CN"));
});
afterEach(async () => {
  cleanup();
  forgetGameNames();
  await act(() => setLanguage("en"));
  localStorage.removeItem(MIRROR_KEY);
});

describe("Objects → an object whose file cannot be read, in Chinese", () => {
  it("gives the reason in the row, its hover text and the details, and in English as the back end wrote it", async () => {
    const REASON = "The game's file of this model could not be read.", CHINESE = "无法读取此模型的游戏文件。";
    native.abilityObjectCatalog.mockImplementation(async () => {
      const catalog = hazeObjects();
      Object.assign(catalog.rows[0], { offered: false, reason: REASON, kind: undefined });
      return catalog;
    });
    const { container } = render(<Page />);
    const row = () => container.querySelector(".objects-row.off .objects-reason")!.closest("button")!;
    await waitFor(() => expect(row().querySelector(".objects-reason")).toHaveTextContent(CHINESE));
    expect(row().title).toBe(CHINESE);
    fireEvent.click(row());
    await waitFor(() => expect(screen.getAllByRole("note").some((note) => note.textContent?.includes(CHINESE))).toBe(true));
    expect(container.textContent).not.toContain("could not be read");
    await act(() => setLanguage("en"));
    expect(row().title).toBe(REASON);
    expect(row().querySelector(".objects-reason")!.textContent).toBe(REASON);
  });
});

describe("Objects → a click the moment the list is drawn", () => {
  it("keeps the clicked object: the first selection of the page does not replace it", async () => {
    const { container } = render(<Page />);
    const rows = () => [...container.querySelectorAll<HTMLButtonElement>(".objects-row")];
    let clicked = "";
    // Runs right after the drawing, before the page's effects.
    const seen = new MutationObserver(() => {
      const last = rows().at(-1);
      if (clicked || !last) return;
      clicked = last.textContent!;
      last.click();
    });
    seen.observe(container, { childList: true, subtree: true });
    await waitFor(() => expect(rows().some((row) => row.getAttribute("aria-pressed") === "true")).toBe(true));
    seen.disconnect();
    await act(async () => {});
    expect(clicked).not.toBe("");
    expect(rows().filter((row) => row.getAttribute("aria-pressed") === "true").map((row) => row.textContent)).toEqual([clicked]);
  });
});

describe("Objects → Also used by in Chinese", () => {
  it("names the other heroes by the game's Chinese names in the row and in the details, and by the catalog's in English", async () => {
    render(<Page />);
    const row = await screen.findByRole("button", { name: /Dagger/ });
    expect(within(row).getByText("也被测试甲和测试乙使用")).toBeInTheDocument();
    expect(row.querySelector('[data-reach="also-used"]')?.textContent).toMatch(/^共用/);
    fireEvent.click(row);
    const usedBy = () => screen.queryAllByRole("note").find((p) => p.textContent?.includes("也被以下英雄使用"));
    await waitFor(() => expect(usedBy()).toBeDefined());
    const note = usedBy();
    expect(note?.querySelector('[data-reach="also-used"]')).not.toBeNull();
    expect(note?.querySelector("strong")?.textContent).toBe("也被以下英雄使用：测试甲和测试乙。");
    expect(note?.textContent).not.toMatch(/Mina|Vyper/);
    await act(() => setLanguage("en"));
    await act(() => loadGameNames("en"));
    expect(within(screen.getByRole("button", { name: /Dagger/ })).getByText("also used by Mina and Vyper")).toBeInTheDocument();
    expect(screen.getAllByRole("note").some((p) => p.querySelector("strong")?.textContent === "Also used by: Mina and Vyper.")).toBe(true);
  });
});
