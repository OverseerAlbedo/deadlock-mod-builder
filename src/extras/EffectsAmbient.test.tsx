import { useState } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../models";
import type { ComponentCatalog } from "../components/AssetCatalog";
import { ExtrasWorkspace } from "./ExtrasPage";
import { clearExtraMediaCache } from "./media";
import { forgetTrees } from "./effectTreesLoad";
import { ambientNote, withAmbientHidden } from "./effectEdits";
import { BOMB, CORE, SMOKE, effectTrees, previewAll } from "./effectFixtures";
import reference from "../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json";

const native = vi.hoisted(() => ({
  validateAssetPath: vi.fn(),
  previewExtra: vi.fn(),
  discoverExtras: vi.fn(),
  effectTrees: vi.fn(),
  effectPreview: vi.fn(),
  ambientEffects: vi.fn(),
  cancel: vi.fn(),
}));
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), api: native }));

const initial = {
  ...reference.cases[1].expected,
  hero_name: "Test hero",
  dmx: "C:/projects/sample/prepared.dmx",
  customization: { enabled: true },
} as unknown as Project;
const catalog: ComponentCatalog = {
  hero_path: initial.original_model, icons: [], audio: [],
  effects: [{ path: SMOKE, target: SMOKE, label: "Smoke file", supported: true, original_sha256: "e".repeat(64) }],
  animations: [], variants: [], animation_unavailable: null, warnings: [],
};
const smokeOnLamp = { tree: BOMB, part: SMOKE, attachment: "lamp_fx", bone: "lamp" };
beforeEach(() => {
  vi.clearAllMocks();
  forgetTrees();
  clearExtraMediaCache();
  localStorage.clear();
  native.validateAssetPath.mockImplementation(async (p) => p);
  native.previewExtra.mockRejectedValue({ message: "no preview" });
  native.discoverExtras.mockResolvedValue(catalog);
  native.effectTrees.mockResolvedValue(effectTrees);
  native.ambientEffects.mockResolvedValue([smokeOnLamp]);
  native.cancel.mockResolvedValue(undefined);
  native.effectPreview.mockImplementation(async (_p, target) => previewAll(effectTrees.trees.find((t) => t.target === target)!, [125, 77, 255], {}));
});
const updates: Project[] = [];
function Harness({ start = initial }: { start?: Project }) {
  const [p, set] = useState(structuredClone(start));
  const update = (next: Project) => { updates.push(next); set(next); };
  return (
    <>
      <ExtrasWorkspace project={p} update={update} disabled={false} catalog={catalog} fail={vi.fn()} reviewBuild={vi.fn()} discover={async () => undefined} />
      <output data-testid="saved">{JSON.stringify(p)}</output>
    </>
  );
}
const saved = () => JSON.parse(screen.getByTestId("saved").textContent!) as Project;
async function openEffects(start?: Project) {
  updates.length = 0;
  render(<Harness start={start} />);
  fireEvent.click(screen.getByRole("tab", { name: /Effects/ }));
  await screen.findByRole("option", { name: /Explode/ });
}

describe("Extras → Effects: effects of hero parts the replacement removes", () => {
  it("names them, hides them in one change on the click and offers to show them again", async () => {
    await openEffects();
    expect(await screen.findByText(/Your replacement model leaves out the part of Test hero that 1 effect part hangs from/)).toBeVisible();
    expect(screen.getByText(/Explode \(at lamp_fx\)/)).toBeVisible();
    // Opening the page wrote nothing.
    expect(updates).toHaveLength(0);
    expect(native.ambientEffects).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "Hide them" }));
    expect(updates).toHaveLength(1);
    expect(saved().customization.effect_edits).toEqual([{ target: BOMB, edit: { parts: { [SMOKE]: { hidden: true } } } }]);
    expect(await screen.findByText(/1 effect part that hung from a part of Test hero your replacement model leaves out is hidden/)).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "Show them again" }));
    expect(updates).toHaveLength(2);
    expect(saved().customization.effect_edits).toBeUndefined();
    expect(await screen.findByRole("button", { name: "Hide them" })).toBeVisible();
  });
  it("shows no note without a replacement model, or when there is nothing to hide", async () => {
    await openEffects({ ...initial, customization: { enabled: true, model_enabled: false } } as Project);
    await waitFor(() => expect(native.effectTrees).toHaveBeenCalled());
    expect(native.ambientEffects).not.toHaveBeenCalled();
    expect(screen.queryByRole("button", { name: "Hide them" })).toBeNull();
  });
  it("asks again when a piece of the hero kept beside the model is switched", async () => {
    const props = { update: vi.fn(), disabled: false, catalog, fail: vi.fn(), reviewBuild: vi.fn(), discover: async () => undefined };
    const { rerender } = render(<ExtrasWorkspace project={initial} {...props} />);
    fireEvent.click(screen.getByRole("tab", { name: /Effects/ }));
    expect(await screen.findByRole("button", { name: "Hide them" })).toBeVisible();
    expect(native.ambientEffects).toHaveBeenCalledTimes(1);
    // Keeping the lamp beside the model keeps what hangs from it: nothing left to hide.
    native.ambientEffects.mockResolvedValue([]);
    rerender(<ExtrasWorkspace project={{ ...initial, mesh_pieces: { body: { "lamp:lamp": true } } } as Project} {...props} />);
    await waitFor(() => expect(native.ambientEffects).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(screen.queryByRole("button", { name: "Hide them" })).toBeNull());
  });
  it("shows no note when the answer fails", async () => {
    native.ambientEffects.mockRejectedValue({ message: "no" });
    await openEffects();
    await waitFor(() => expect(native.ambientEffects).toHaveBeenCalled());
    expect(screen.queryByRole("button", { name: "Hide them" })).toBeNull();
  });
});

describe("the note's rows", () => {
  const bomb = effectTrees.trees.find((t) => t.target === BOMB)!;
  it("lists only parts the Shown / Hidden switch can hide, and keeps the effect's other settings", () => {
    // The top part draws nothing, so it cannot be hidden: it is left out.
    const note = ambientNote([bomb], [smokeOnLamp, { ...smokeOnLamp, part: BOMB }, { tree: "particles/other.vpcf_c", part: "particles/other.vpcf_c", attachment: "x", bone: "y" }], []);
    expect(note?.effects.map((e) => e.parts.map((p) => p.path))).toEqual([[SMOKE]]);
    expect(note?.hidden).toBe(false);
    expect(ambientNote([bomb], [], [])).toBeNull();
    const start = { ...initial, customization: { enabled: true, effect_edits: [{ target: BOMB, edit: { hue: 40, parts: { [CORE]: { size: 2 } } } }] } } as unknown as Project;
    const hidden = withAmbientHidden(start, note!.effects, true);
    expect(hidden.customization.effect_edits).toEqual([{ target: BOMB, edit: { hue: 40, parts: { [CORE]: { size: 2 }, [SMOKE]: { hidden: true } } } }]);
    expect(ambientNote([bomb], [smokeOnLamp], hidden.customization.effect_edits!)?.hidden).toBe(true);
    const shown = withAmbientHidden(hidden, note!.effects, false);
    expect(shown.customization.effect_edits).toEqual(start.customization.effect_edits);
  });
  it("counts a paused row, or extras switched off, as not hidden, and Hide puts the row back in use", () => {
    const paused = [{ target: BOMB, enabled: false, edit: { parts: { [SMOKE]: { hidden: true } } } }];
    expect(ambientNote([bomb], [smokeOnLamp], paused)?.hidden).toBe(false);
    expect(ambientNote([bomb], [smokeOnLamp], [{ target: BOMB, edit: { parts: { [SMOKE]: { hidden: true } } } }], false)?.hidden).toBe(false);
    const start = { ...initial, customization: { enabled: false, effect_edits: paused } } as unknown as Project;
    const note = ambientNote([bomb], [smokeOnLamp], paused)!;
    const hidden = withAmbientHidden(start, note.effects, true);
    expect(hidden.customization.enabled).toBe(true);
    expect(hidden.customization.effect_edits).toEqual([{ target: BOMB, edit: { parts: { [SMOKE]: { hidden: true } } } }]);
    expect(ambientNote([bomb], [smokeOnLamp], hidden.customization.effect_edits!, true)?.hidden).toBe(true);
  });
});
