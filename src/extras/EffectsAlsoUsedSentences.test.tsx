import { useState } from "react";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../models";
import type { ComponentCatalog } from "../components/AssetCatalog";
import { MIRROR_KEY, setLanguage } from "../i18n";
import { ExtrasWorkspace } from "./ExtrasPage";
import { clearExtraMediaCache } from "./media";
import { forgetTrees } from "./effectTreesLoad";
import { forgetExtrasTabs } from "./extrasTabs";
import { resetSessionView } from "./EffectPlayer";
import { effectTrees, previewAll } from "./effectFixtures";
import reference from "../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json";

// The "Also used by" line of an effect: the backend's note as it comes, then the page's own
// sentence, read as two sentences in either language.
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
function Harness() {
  const [p, set] = useState(structuredClone(initial));
  return <ExtrasWorkspace project={p} update={set} disabled={false} catalog={catalog} fail={vi.fn()} reviewBuild={vi.fn()} discover={async () => undefined} />;
}
const noteLine = () => within(screen.getByRole("region", { name: /^(已选中的特效|Selected effect)$/ })).getByText(/^Also used by: /);

beforeEach(() => {
  vi.clearAllMocks();
  forgetTrees();
  forgetExtrasTabs();
  clearExtraMediaCache();
  resetSessionView();
  localStorage.clear();
  native.previewExtra.mockRejectedValue({ message: "no preview" });
  native.discoverExtras.mockResolvedValue(catalog);
  native.effectTrees.mockResolvedValue(effectTrees);
  native.cancel.mockResolvedValue(undefined);
  native.effectPreview.mockImplementation(async (_p, target) => previewAll(effectTrees.trees.find((tree) => tree.target === target)!, [125, 77, 255]));
});
afterEach(async () => {
  cleanup();
  await act(() => setLanguage("en"));
  localStorage.removeItem(MIRROR_KEY);
});

describe("Effects → the Also used by line", () => {
  it("ends the backend's note with a full stop before the page's sentence, in Chinese and in English", async () => {
    await act(() => setLanguage("zh-CN"));
    render(<Harness />);
    fireEvent.click(screen.getByRole("tab", { name: /^特效/ }));
    await screen.findByRole("option", { name: /Explode/ });
    expect(noteLine().textContent).toBe("Also used by: Another ability (Other hero). 你的更改在那里也会显示。");
    await act(() => setLanguage("en"));
    expect(noteLine().textContent).toBe("Also used by: Another ability (Other hero). Your change shows there too.");
  });
});
