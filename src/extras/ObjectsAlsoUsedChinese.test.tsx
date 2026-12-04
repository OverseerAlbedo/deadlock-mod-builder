import { useState } from "react";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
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

describe("Objects → Also used by in Chinese", () => {
  it("names the other heroes by the game's Chinese names in the row and in the details, and by the catalog's in English", async () => {
    render(<Page />);
    const row = await screen.findByRole("button", { name: /Dagger/ });
    expect(within(row).getByText("也被测试甲和测试乙使用")).toBeInTheDocument();
    expect(row.querySelector('[data-reach="also-used"]')?.textContent).toMatch(/^共用/);
    fireEvent.click(row);
    const note = (await screen.findAllByRole("note")).find((p) => p.textContent?.includes("也被以下英雄使用"));
    expect(note?.querySelector('[data-reach="also-used"]')).not.toBeNull();
    expect(note?.querySelector("strong")?.textContent).toBe("也被以下英雄使用：测试甲和测试乙。");
    expect(note?.textContent).not.toMatch(/Mina|Vyper/);
    await act(() => setLanguage("en"));
    await act(() => loadGameNames("en"));
    expect(within(screen.getByRole("button", { name: /Dagger/ })).getByText("also used by Mina and Vyper")).toBeInTheDocument();
    expect(screen.getAllByRole("note").some((p) => p.querySelector("strong")?.textContent === "Also used by: Mina and Vyper.")).toBe(true);
  });
});
