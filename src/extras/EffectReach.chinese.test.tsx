// Extras → Effects in Chinese: the greyed line under a 3D part's Size or Opacity that cannot be changed,
// and the line under the swatches when the main color cannot reach a pick, say why in Chinese.
import { useState } from "react";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../models";
import type { ComponentCatalog } from "../components/AssetCatalog";
import { setLanguage } from "../i18n";
import { ExtrasWorkspace } from "./ExtrasPage";
import { clearExtraMediaCache } from "./media";
import { forgetTrees } from "./effectTreesLoad";
import { forgetExtrasTabs } from "./extrasTabs";
import { MODE_KEY } from "./effectEdits";
import { resetSessionView } from "./EffectPlayer";
import { DAGGER, DAGGER_MODEL, effectTreesWithControls, previewAll } from "./effectFixtures";
import reference from "../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json";

const native = vi.hoisted(() => ({
  validateAssetPath: vi.fn(),
  previewExtra: vi.fn(),
  discoverExtras: vi.fn(),
  effectTrees: vi.fn(),
  effectPreview: vi.fn(),
  cancel: vi.fn(),
}));
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), api: native }));

const initial = { ...reference.cases[1].expected, hero_name: "Test hero", customization: { enabled: true } } as unknown as Project;
const catalog: ComponentCatalog = { hero_path: initial.original_model, icons: [], audio: [], effects: [], animations: [], variants: [], animation_unavailable: null, warnings: [] };
function Harness() {
  const [p, set] = useState(structuredClone(initial));
  return <ExtrasWorkspace project={p} update={set} disabled={false} catalog={catalog} fail={vi.fn()} reviewBuild={vi.fn()} discover={async () => undefined} />;
}
async function openDagger() {
  render(<Harness />);
  fireEvent.click(screen.getByRole("tab", { name: /^特效/ }));
  fireEvent.click(await screen.findByRole("option", { name: /Dagger/ }));
  await screen.findByRole("heading", { name: "Sleep · dagger" });
}
const view = () => within(screen.getByRole("region", { name: "已选中的特效" }));
const editor = () => within(screen.getByRole("complementary", { name: "特效编辑器" }));

beforeEach(async () => {
  vi.clearAllMocks();
  forgetTrees();
  forgetExtrasTabs();
  clearExtraMediaCache();
  resetSessionView();
  localStorage.clear();
  native.previewExtra.mockRejectedValue({ message: "no preview" });
  native.discoverExtras.mockResolvedValue(catalog);
  native.cancel.mockResolvedValue(undefined);
  await act(() => setLanguage("zh-CN"));
});
afterEach(async () => {
  cleanup();
  await act(() => setLanguage("en"));
});

describe("Extras → Effects in Chinese: why a setting or a color cannot be reached", () => {
  it("greys a part's Size and Opacity with the reason in Chinese", async () => {
    localStorage.setItem(MODE_KEY, "advanced");
    const trees = structuredClone(effectTreesWithControls);
    const model = trees.trees.find((tree) => tree.target === DAGGER)!.parts.find((part) => part.path === DAGGER_MODEL)!;
    model.controls.size = { offered: false, reason: "this kind of part (a model) has no size setting to change", player_shows: true };
    model.controls.opacity = { offered: false, reason: "the game sets its opacity while the effect plays", player_shows: true };
    model.controls.tint = { offered: true, player_shows: false };
    native.effectTrees.mockResolvedValue(trees);
    native.effectPreview.mockImplementation(async (_p, target) => previewAll(trees.trees.find((tree) => tree.target === target)!, [125, 77, 255], {}));
    await openDagger();
    const row = within(view().getByText("Dagger model", { selector: "strong" }).closest("li")!);
    fireEvent.click(row.getByRole("button", { name: /此部件/ }));
    const panel = within(row.getByRole("group", { name: "此部件" }));
    expect(panel.getByText("大小：这类部件（模型）没有可更改的大小设置。")).toHaveClass("hint");
    expect(panel.getByText("不透明度：游戏在特效播放时设置它的不透明度。")).toHaveClass("hint");
  });

  it("says in Chinese when the main color cannot reach the pick, and warns about black", async () => {
    native.effectTrees.mockResolvedValue(effectTreesWithControls);
    native.effectPreview.mockImplementation(async (_p, target, _edit, pick) =>
      previewAll(effectTreesWithControls.trees.find((tree) => tree.target === target)!, [10, 10, 10], pick ? { pick: {
        hue: 0, saturation: 1, brightness: 0.1, result: [10, 10, 10], result_hex: "#0A0A0A", exact: false,
        reason: "This color cannot be reached exactly from the effect's main color.", warning: "Black makes glowing (additive) parts invisible.",
      } } : {}),
    );
    await openDagger();
    fireEvent.click(editor().getByRole("button", { name: "黑色" }));
    expect(await screen.findByText("主色最多只能达到 #0A0A0A：无法从特效的主色准确得到这个颜色。")).toBeVisible();
    expect(screen.getByText("黑色会让发光（叠加）部件看不见。")).toBeVisible();
  });
});
