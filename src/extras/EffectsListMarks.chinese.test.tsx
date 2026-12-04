import { useState } from "react";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../models";
import type { ComponentCatalog } from "../components/AssetCatalog";
import { MIRROR_KEY, setLanguage } from "../i18n";
import { ExtrasWorkspace } from "./ExtrasPage";
import { clearExtraMediaCache } from "./media";
import { forgetTrees } from "./effectTreesLoad";
import { forgetExtrasTabs } from "./extrasTabs";
import { resetSessionView } from "./EffectPlayer";
import { ambientList, type AmbientEffect } from "./effectEdits";
import { BOMB, effectTrees, previewAll } from "./effectFixtures";
import type { EffectTree } from "./effectTypes";
import reference from "../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json";

// Lists inside the Effects page's sentences: the Chinese list mark in Chinese, ", " in English.
const native = vi.hoisted(() => ({
  validateAssetPath: vi.fn(), previewExtra: vi.fn(), discoverExtras: vi.fn(), effectTrees: vi.fn(), effectPreview: vi.fn(), cancel: vi.fn(),
}));
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), api: native }));

const initial = { ...reference.cases[1].expected, hero_name: "Test hero", customization: { enabled: true } } as unknown as Project;
const catalog: ComponentCatalog = {
  hero_path: initial.original_model, icons: [], audio: [],
  effects: [{ path: "particles/x.vpcf_c", target: "particles/x.vpcf_c", label: "Smoke file", supported: true }],
  animations: [], variants: [], animation_unavailable: null, warnings: [],
};
const trees = { ...effectTrees, trees: effectTrees.trees.map((tree) => (tree.target === BOMB ? { ...tree, missing: ["particles/test/part_one.vpcf_c", "particles/test/part_two.vpcf_c"] } : tree)) };
function Harness() {
  const [p, set] = useState(structuredClone(initial));
  return <ExtrasWorkspace project={p} update={set} disabled={false} catalog={catalog} fail={vi.fn()} reviewBuild={vi.fn()} discover={async () => undefined} />;
}

beforeEach(() => {
  vi.clearAllMocks();
  forgetTrees();
  forgetExtrasTabs();
  clearExtraMediaCache();
  resetSessionView();
  localStorage.clear();
  native.previewExtra.mockRejectedValue({ message: "no preview" });
  native.discoverExtras.mockResolvedValue(catalog);
  native.effectTrees.mockResolvedValue(trees);
  native.cancel.mockResolvedValue(undefined);
  native.effectPreview.mockImplementation(async (_p, target) => previewAll(trees.trees.find((tree) => tree.target === target)!, [125, 77, 255]));
});
afterEach(async () => {
  cleanup();
  await act(() => setLanguage("en"));
  localStorage.removeItem(MIRROR_KEY);
});

describe("Effects → lists in a sentence", () => {
  it("names the files not in the game with the list mark", async () => {
    render(<Harness />);
    fireEvent.click(screen.getByRole("tab", { name: /^Effects/ }));
    expect(await screen.findByText("2 parts are not in your game files and cannot be shown: part_one.vpcf_c, part_two.vpcf_c.")).toBeInTheDocument();
    await act(() => setLanguage("zh-CN"));
    expect(screen.getByText(/part_one\.vpcf_c、part_two\.vpcf_c/)).toBeInTheDocument();
  });

  it("names the places an effect hangs from with the list mark", async () => {
    const effects = [{ tree: { label: "Glow" } as EffectTree, parts: [], places: ["Hat", "Cape"] }] as AmbientEffect[];
    expect(ambientList(effects)).toBe("Glow (at Hat, Cape)");
    await setLanguage("zh-CN");
    expect(ambientList(effects)).toBe("Glow（位于 Hat、Cape）");
  });
});
