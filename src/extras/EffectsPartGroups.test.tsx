import { useState } from "react";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../models";
import type { ComponentCatalog } from "../components/AssetCatalog";
import type { EffectTrees } from "./effectTypes";
import { ExtrasWorkspace } from "./ExtrasPage";
import { clearExtraMediaCache } from "./media";
import { forgetTrees } from "./effectTreesLoad";
import { partEffectsHidden, shownPartEffects, withPartEffectsHidden, withPartEffectsShown } from "./effectEdits";
import { BOMB, CORE, DEBRIS, SMOKE, TRACER, effectTrees, previewAll } from "./effectFixtures";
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

/** A made-up group of two effects on a part of the hero. */
const withGroup: EffectTrees = {
  ...effectTrees,
  part_groups: [{ id: "pack", name: "Jetpack effects", effects: [{ target: BOMB, label: "Standing fire", parts: [CORE] }, { target: TRACER, label: "Thrust while flying", parts: [DEBRIS] }] }],
};
const initial = {
  ...reference.cases[1].expected,
  hero_name: "Test hero",
  dmx: "C:/projects/sample/prepared.dmx",
  customization: { enabled: true },
} as unknown as Project;
const catalog: ComponentCatalog = {
  hero_path: initial.original_model, icons: [], audio: [], effects: [],
  animations: [], variants: [], animation_unavailable: null, warnings: [],
};
beforeEach(() => {
  vi.clearAllMocks();
  forgetTrees();
  clearExtraMediaCache();
  localStorage.clear();
  native.validateAssetPath.mockImplementation(async (p) => p);
  native.previewExtra.mockRejectedValue({ message: "no preview" });
  native.discoverExtras.mockResolvedValue(catalog);
  native.effectTrees.mockResolvedValue(withGroup);
  native.ambientEffects.mockResolvedValue([]);
  native.cancel.mockResolvedValue(undefined);
  native.effectPreview.mockImplementation(async (_p, target) => previewAll(withGroup.trees.find((t) => t.target === target)!, [125, 77, 255], {}));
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
const card = () => screen.getByRole("group", { name: "Jetpack effects" });
const switchOf = (name: string) => within(card()).getByRole("switch", { name });

describe("Extras → Effects: effects on a part of the hero, hidden by default", () => {
  it("shows the group with every effect off; one press turns all on, another turns them off again", async () => {
    await openEffects();
    expect(await screen.findByRole("group", { name: "Jetpack effects" })).toBeVisible();
    expect(switchOf("Standing fire")).toHaveAttribute("aria-checked", "false");
    expect(switchOf("Thrust while flying")).toHaveAttribute("aria-checked", "false");
    // Opening the page wrote nothing: off is the default, not a saved choice.
    expect(updates).toHaveLength(0);
    fireEvent.click(within(card()).getByRole("button", { name: "Turn all on" }));
    expect(updates).toHaveLength(1);
    expect(saved().customization.part_effects).toEqual({ shown: [BOMB, TRACER] });
    expect(saved().customization.effect_edits).toBeUndefined();
    expect(switchOf("Standing fire")).toHaveAttribute("aria-checked", "true");
    fireEvent.click(within(card()).getByRole("button", { name: "Turn all off" }));
    expect(updates).toHaveLength(2);
    expect(saved().customization.part_effects).toBeUndefined();
  });
  it("turns any one effect on by itself", async () => {
    await openEffects();
    await screen.findByRole("group", { name: "Jetpack effects" });
    fireEvent.click(switchOf("Thrust while flying"));
    expect(saved().customization.part_effects).toEqual({ shown: [TRACER] });
    expect(switchOf("Thrust while flying")).toHaveAttribute("aria-checked", "true");
    expect(switchOf("Standing fire")).toHaveAttribute("aria-checked", "false");
    expect(within(card()).getByRole("button", { name: "Turn all on" })).toBeVisible();
    fireEvent.click(switchOf("Standing fire"));
    expect(saved().customization.part_effects).toEqual({ shown: [TRACER, BOMB] });
    expect(within(card()).getByRole("button", { name: "Turn all off" })).toBeVisible();
  });
  it("says on the selected effect that it is hidden in the mod while it is off", async () => {
    await openEffects();
    await screen.findByRole("group", { name: "Jetpack effects" });
    fireEvent.click(screen.getByRole("option", { name: /Explode/ }));
    expect(await screen.findByText(/Hidden in your mod: Jetpack effects above turns it on\./)).toBeVisible();
    fireEvent.click(switchOf("Standing fire"));
    await waitFor(() => expect(screen.queryByText(/Hidden in your mod: /)).toBeNull());
  });
  it("says the default holds for a mod with a replacement model, true before a model is chosen too", async () => {
    await openEffects({ ...initial, dmx: "" } as Project);
    expect(await within(await screen.findByRole("group", { name: "Jetpack effects" })).findByText("Hidden by default in a mod with a replacement model, which has no such part. Turn on any of them to keep it as the game has it.")).toBeVisible();
  });
  it("shows the parts an effect off hides as Hidden in Advanced, not as Shown", async () => {
    await openEffects();
    await screen.findByRole("group", { name: "Jetpack effects" });
    fireEvent.click(screen.getByRole("option", { name: /Explode/ }));
    fireEvent.click(screen.getByRole("radio", { name: "Advanced" }));
    const core = await screen.findByRole("button", { name: "Hidden: Core" });
    expect(core).toBeDisabled();
    expect(core).toHaveAttribute("title", "Hidden in your mod: Jetpack effects above turns it on.");
    // A part the effect's row does not hide keeps its own switch.
    expect(screen.getByRole("button", { name: "Shown: Smoke" })).toBeEnabled();
    fireEvent.click(switchOf("Standing fire"));
    expect(await screen.findByRole("button", { name: "Shown: Core" })).toBeEnabled();
  });
  it("says a part outside the hero's folders that an effect off hides is hidden, not left out with the game's look", async () => {
    await openEffects();
    await screen.findByRole("group", { name: "Jetpack effects" });
    fireEvent.click(screen.getByRole("option", { name: /Tracer/ }));
    const view = within(screen.getByRole("region", { name: "Selected effect" }));
    const editor = within(screen.getByRole("complementary", { name: "Effect editor" }));
    // Simple: no "keeps the game's look" beside the hidden note.
    expect(editor.queryByText(/keeps the game's look because/)).toBeNull();
    fireEvent.click(screen.getByRole("radio", { name: "Advanced" }));
    expect(await screen.findByRole("button", { name: "Hidden: Impact debris" })).toBeDisabled();
    expect(view.queryByText(/so it keeps the game's look/)).toBeNull();
    expect(view.getAllByText("Hidden in your mod: Jetpack effects above turns it on.").length).toBeGreaterThan(0);
    expect(screen.getByRole("checkbox", { name: "Recolor Impact debris" })).toBeDisabled();
    // The sliders' line counts it hidden, not left out.
    expect(editor.queryByText(/outside the hero's folders is left out/)).toBeNull();
    fireEvent.click(switchOf("Thrust while flying"));
    expect(await view.findByText(/so it keeps the game's look/)).toBeVisible();
  });
  it("says on the sliders of an effect whose drawn parts the mod hides by default that it is hidden, not left out", async () => {
    const none = { changes: 0, adds: 0, no_setting: 0, game_input: 0, parts_reached: 0, visible_parts: 0 };
    const onlyOutside = { ...withGroup, trees: withGroup.trees.map((tr) => (tr.target === TRACER ? { ...tr, parts: [{ ...tr.parts[0], visible: false, strips: [] }, tr.parts[1]], multipliers: { size: none, glow: none, opacity: none } } : tr)) };
    native.effectTrees.mockResolvedValue(onlyOutside);
    await openEffects();
    await screen.findByRole("group", { name: "Jetpack effects" });
    fireEvent.click(screen.getByRole("option", { name: /Tracer/ }));
    const editor = within(screen.getByRole("complementary", { name: "Effect editor" }));
    // The effect's own note and the line under each of the three sliders.
    expect(editor.getAllByText("Hidden in your mod: Jetpack effects above turns it on.")).toHaveLength(4);
    expect(editor.queryByText(/are left out; Advanced can include them/)).toBeNull();
  });
  it("shows no group without a replacement model", async () => {
    await openEffects({ ...initial, customization: { enabled: true, model_enabled: false } } as Project);
    await waitFor(() => expect(native.effectTrees).toHaveBeenCalled());
    expect(screen.queryByRole("group", { name: "Jetpack effects" })).toBeNull();
  });
});

describe("what the moving preview plays for an effect hidden by default", () => {
  it("the parts its default row hides, unless the user's edit sets that part itself, as the build merges them", () => {
    const project = { ...initial, customization: { enabled: true } } as unknown as Project;
    const hidden = partEffectsHidden(project, withGroup, BOMB);
    expect(hidden).toEqual([CORE]);
    expect(partEffectsHidden(withPartEffectsShown(project, [BOMB], true), withGroup, BOMB)).toEqual([]);
    expect(partEffectsHidden({ ...project, customization: { enabled: true, model_enabled: false } } as unknown as Project, withGroup, BOMB)).toEqual([]);
    expect(withPartEffectsHidden({ hue: 30 }, hidden)).toEqual({ hue: 30, parts: { [CORE]: { hidden: true } }, shared: [CORE] });
    expect(withPartEffectsHidden({ parts: { [CORE.toUpperCase()]: { size: 2 } }, shared: [SMOKE] }, hidden)).toEqual({ parts: { [CORE.toUpperCase()]: { size: 2 } }, shared: [SMOKE] });
    expect(withPartEffectsHidden({ hue: 30 }, [])).toEqual({ hue: 30 });
  });
});

describe("the saved choice", () => {
  it("stores only the effects turned on, case-blind, and nothing when none is", () => {
    const on = withPartEffectsShown(initial, [BOMB, TRACER], true);
    expect(on.customization.part_effects).toEqual({ shown: [BOMB, TRACER] });
    expect(on.customization.enabled).toBe(initial.customization.enabled);
    expect(shownPartEffects(on)).toEqual([BOMB, TRACER]);
    const again = withPartEffectsShown(on, [BOMB.toUpperCase()], true);
    expect(again.customization.part_effects).toEqual({ shown: [BOMB, TRACER] });
    const one = withPartEffectsShown(on, [BOMB.toUpperCase()], false);
    expect(one.customization.part_effects).toEqual({ shown: [TRACER] });
    expect(withPartEffectsShown(one, [TRACER], false).customization).not.toHaveProperty("part_effects");
    // Paused extras stay paused: the default belongs to the replacement model.
    const paused = { ...initial, customization: { enabled: false } } as unknown as Project;
    expect(withPartEffectsShown(paused, [BOMB], true).customization.enabled).toBe(false);
  });
});
