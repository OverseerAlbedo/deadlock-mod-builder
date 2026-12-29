import { useState } from "react";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../models";
import { ARCHIVE, archiveUnread, expectBeside, FAILURES } from "../components/archiveUnread";
import type { ComponentCatalog } from "../components/AssetCatalog";
import { ExtrasWorkspace } from "./ExtrasPage";
import { clearExtraMediaCache } from "./media";
import { forgetScene, heroSceneKey } from "./colorScenes";
import { forgetTrees } from "./effectTreesLoad";
import { EFFECTS_UNREAD } from "./effectTypes";
import { gameFileHeld } from "./gameFileHeld";
import { effectTrees, SMOKE } from "./effectFixtures";
import { openTabs } from "./extrasTabs";
import reference from "../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json";

const native = vi.hoisted(() => ({
  extrasReadable: vi.fn(), previewExtra: vi.fn(), validateAssetPath: vi.fn(), discoverExtras: vi.fn(), heroScene: vi.fn(),
  effectTrees: vi.fn(), effectPreview: vi.fn(), cancel: vi.fn(),
}));
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), api: native }));

const initial = { ...reference.cases[1].expected, hero_name: "Test hero", customization: { enabled: true, model_enabled: false } } as unknown as Project;
const row = (target: string) => ({ path: target, target, label: target, supported: true, original_sha256: "a".repeat(64) });
const whole: ComponentCatalog = { hero_path: initial.original_model, icons: [], audio: [row("sounds/a.vsnd_c")], effects: [row(SMOKE)], animations: [], variants: [], animation_unavailable: null, warnings: [], unread: 0 };
const half: ComponentCatalog = { ...whole, audio: [], effects: [], warnings: ["Some of the game's files could not be read, so this list is not complete."], unread: 3 };
const discover = vi.fn();
/** The page as the app holds it: loading the assets greys the page until the new lists are there. */
function Page({ start, next }: { start: ComponentCatalog; next: ComponentCatalog }) {
  const [catalog, setCatalog] = useState(start), [loading, setLoading] = useState(false);
  const load = async () => { setLoading(true); try { await discover(); setCatalog(next); } finally { setLoading(false); } };
  return <ExtrasWorkspace project={initial} update={vi.fn()} disabled={loading} catalog={catalog} discover={load} discovering={loading} fail={vi.fn()} />;
}
const tab = (name: RegExp) => fireEvent.click(screen.getByRole("tab", { name }));
const settle = () => act(async () => { await new Promise((done) => setTimeout(done, 0)); });
const note = () => screen.queryByText(/Discovery notes/);
beforeEach(() => {
  vi.clearAllMocks(); forgetTrees(); clearExtraMediaCache(); localStorage.clear(); openTabs.clear();
  native.previewExtra.mockRejectedValue({ message: "no preview" });
  native.extrasReadable.mockResolvedValue(false);
  native.effectTrees.mockResolvedValue(effectTrees);
  native.heroScene.mockReturnValue(new Promise(() => undefined));
  native.discoverExtras.mockResolvedValue(whole);
  discover.mockResolvedValue(undefined);
});

describe("Extras lists made while the game's files could not be read", () => {
  it("are read again when a tab opens and they can be read now, and the note goes", async () => {
    render(<Page start={half} next={whole} />);
    await settle();
    // Asked on opening the page; the files are still away: nothing loads.
    expect(native.extrasReadable).toHaveBeenCalledTimes(1);
    expect(discover).not.toHaveBeenCalled();
    native.extrasReadable.mockResolvedValue(true);
    tab(/^Sounds/);
    await waitFor(() => expect(note()).toBeNull());
    expect(discover).toHaveBeenCalledTimes(1);
    expect(native.extrasReadable).toHaveBeenCalledTimes(2);
    // Whole lists ask nothing more.
    tab(/^Icons/); act(() => { window.dispatchEvent(new Event("focus")); }); await settle();
    expect(native.extrasReadable).toHaveBeenCalledTimes(2);
  });
  it("are loaded once by themselves: half-read again, they are asked about only after Reload assets", async () => {
    native.extrasReadable.mockResolvedValue(true);
    const again = { ...half }, byHand = { ...half };
    const first = render(<Page start={half} next={again} />);
    await waitFor(() => expect(discover).toHaveBeenCalledTimes(1));
    await settle(); await settle();
    expect(note()).not.toBeNull();
    // Another tab, the window and the page opened anew ask nothing more.
    tab(/^Sounds/); await settle();
    act(() => { window.dispatchEvent(new Event("focus")); }); await settle();
    first.unmount();
    render(<Page start={again} next={byHand} />); await settle();
    expect(native.extrasReadable).toHaveBeenCalledTimes(1);
    expect(discover).toHaveBeenCalledTimes(1);
    // Reload assets by hand: its lists are new, and the next opening asks about them.
    fireEvent.click(screen.getAllByRole("button", { name: /Reload assets/ })[0]);
    await waitFor(() => expect(discover).toHaveBeenCalledTimes(2)); await settle();
    expect(native.extrasReadable).toHaveBeenCalledTimes(1);
    tab(/^Icons/); await settle();
    expect(native.extrasReadable).toHaveBeenCalledTimes(2);
    await waitFor(() => expect(discover).toHaveBeenCalledTimes(3)); await settle();
  });
  it("a load by itself that fails leaves lists that come later alone", async () => {
    native.extrasReadable.mockResolvedValue(true);
    const start = { ...half }, later = { ...half };
    // The load ends without new lists, as after a failure.
    const first = render(<Page start={start} next={start} />);
    await waitFor(() => expect(discover).toHaveBeenCalledTimes(1)); await settle();
    first.unmount();
    render(<Page start={later} next={whole} />);
    await waitFor(() => expect(note()).toBeNull());
    expect(discover).toHaveBeenCalledTimes(2);
  });
  it("are asked about again when the window comes back to the front", async () => {
    render(<Page start={{ ...half }} next={whole} />); await settle();
    expect(discover).not.toHaveBeenCalled();
    native.extrasReadable.mockResolvedValue(true);
    act(() => { window.dispatchEvent(new Event("focus")); });
    await waitFor(() => expect(note()).toBeNull());
    expect(discover).toHaveBeenCalledTimes(1);
  });
  it.each([[/^Effects/, native.effectTrees], [/^Colors/, native.heroScene]])("the tab %s reads nothing itself until its lists are there: one operation at a time", async (name, own) => {
    render(<Page start={half} next={whole} />);
    await settle();
    let answer: (more: boolean) => void = () => undefined, finish: () => void = () => undefined;
    native.extrasReadable.mockReturnValue(new Promise((done) => { answer = done; }));
    discover.mockReturnValue(new Promise<void>((done) => { finish = done; }));
    tab(name); await settle();
    expect(own).not.toHaveBeenCalled();
    await act(async () => answer(true)); await settle();
    expect(discover).toHaveBeenCalledTimes(1);
    expect(own).not.toHaveBeenCalled();
    await act(async () => finish());
    await waitFor(() => expect(own).toHaveBeenCalledTimes(1));
    expect(note()).toBeNull();
  });
  it("a tab reads from the half-read lists when no more can be read, also when the question fails", async () => {
    render(<Page start={half} next={whole} />);
    await settle();
    native.extrasReadable.mockRejectedValue(new Error("no such command"));
    tab(/^Effects/);
    await waitFor(() => expect(native.effectTrees).toHaveBeenCalledTimes(1));
    expect(discover).not.toHaveBeenCalled();
  });
  it("Effects asks for its list once while the files cannot be read, and again on Try again, on Reload assets and when they can", async () => {
    const start = { ...half }, byHand = { ...half };
    native.effectTrees.mockRejectedValue({ kind: "validation", message: EFFECTS_UNREAD, details: "pak01_010.vpk: os error 32" });
    openTabs.set(initial.id, "effects");
    const effects = () => within(screen.getByRole("region", { name: "Effects" })), refused = () => effects().findByRole("alert");
    const first = render(<Page start={start} next={byHand} />);
    // One question: the backend itself has just tried the lists again.
    expect(await refused()).toHaveTextContent(EFFECTS_UNREAD); await settle();
    expect(native.effectTrees).toHaveBeenCalledTimes(1);
    expect(native.discoverExtras).not.toHaveBeenCalled();
    // The tab and the page opened again ask only whether the files can be read now.
    tab(/^Icons/); await settle(); tab(/^Effects/); expect(await refused()).toHaveTextContent(EFFECTS_UNREAD); await settle();
    first.unmount();
    openTabs.set(initial.id, "effects");
    const again = render(<Page start={start} next={byHand} />); expect(await refused()).toHaveTextContent(EFFECTS_UNREAD); await settle();
    expect(native.extrasReadable).toHaveBeenCalledTimes(4);
    expect(native.effectTrees).toHaveBeenCalledTimes(1);
    fireEvent.click(effects().getByRole("button", { name: "Try again" })); await settle();
    expect(await refused()).toHaveTextContent(EFFECTS_UNREAD);
    expect(native.effectTrees).toHaveBeenCalledTimes(2);
    expect(native.discoverExtras).not.toHaveBeenCalled();
    fireEvent.click(effects().getByRole("button", { name: "Reload assets" }));
    await waitFor(() => expect(native.effectTrees).toHaveBeenCalledTimes(3)); await settle();
    expect(discover).toHaveBeenCalledTimes(1);
    // The files can be read: the lists load, then the effects are asked for once more.
    native.extrasReadable.mockResolvedValue(true); native.effectTrees.mockResolvedValue(effectTrees);
    again.rerender(<Page start={start} next={whole} />);
    tab(/^Icons/); await waitFor(() => expect(discover).toHaveBeenCalledTimes(2)); await settle();
    tab(/^Effects/); await screen.findByRole("option", { name: /Explode/ });
    expect(native.effectTrees).toHaveBeenCalledTimes(4);
  });
  it("a preview whose file cannot be read loads nothing again, at any opening of the page, and Effects keeps its refusal", async () => {
    const icons = { ...half, icons: [{ ...row("panorama/images/heroes/a_psd.vtex_c"), group: "hero" }] } as unknown as ComponentCatalog;
    native.previewExtra.mockRejectedValue({ kind: "validation", message: "Reload character assets", details: "" });
    native.effectTrees.mockRejectedValue(gameFileHeld());
    const first = render(<Page start={icons} next={{ ...icons }} />);
    await waitFor(() => expect(native.previewExtra).toHaveBeenCalled()); await settle(); await settle();
    expect(discover).not.toHaveBeenCalled();
    tab(/^Effects/);
    await waitFor(() => expect(native.effectTrees).toHaveBeenCalledTimes(1)); await settle();
    fireEvent.click(await screen.findByRole("button", { name: "Try again" }));
    await waitFor(() => expect(native.effectTrees).toHaveBeenCalledTimes(2)); await settle();
    // Icons, the page left and opened on it, and Effects once more.
    tab(/^Icons/); await settle(); first.unmount(); clearExtraMediaCache(); native.previewExtra.mockClear();
    render(<Page start={icons} next={{ ...icons }} />);
    await waitFor(() => expect(native.previewExtra).toHaveBeenCalled()); await settle(); await settle();
    tab(/^Effects/); await settle(); await settle();
    expect(discover).not.toHaveBeenCalled();
    expect(native.effectTrees).toHaveBeenCalledTimes(2);
    expect(screen.getByText("The effects could not be read.")).toBeInTheDocument();
    // The files are back: the lists load at the next opening of a tab.
    native.extrasReadable.mockResolvedValue(true);
    tab(/^Icons/);
    await waitFor(() => expect(discover).toHaveBeenCalledTimes(1));
  });
  it("whole lists, and lists without the count, ask nothing", async () => {
    const first = render(<Page start={whole} next={whole} />); await settle(); tab(/^Sounds/); await settle(); first.unmount();
    const { unread: _none, ...old } = half;
    render(<Page start={old} next={whole} />); await settle(); tab(/^Icons/); await settle();
    expect(native.extrasReadable).not.toHaveBeenCalled();
    expect(discover).not.toHaveBeenCalled();
  });
});

it.each(FAILURES)("the 3D view of Colors that failed offers Settings beside Try again where the help %s, also on its Texture tab", async (_, page, there) => {
  // An earlier test leaves a view that is still loading.
  forgetScene(heroSceneKey(initial)!); native.heroScene.mockRejectedValue(archiveUnread(page));
  const openSetup = vi.fn(), press = (button: HTMLElement | null) => { openSetup.mockClear(); if (button) { fireEvent.click(button); expect(openSetup).toHaveBeenCalledTimes(1); } };
  const materials = [{ ...row("models/heroes/sample/materials/body.vmat_c"), shader: "pbr.vfx", reason: "", tint: [1, 1, 1], albedo: [1, 1, 1], tint_masked: false, color_texture: null, used_by: [], shared: false }];
  render(<ExtrasWorkspace project={initial} update={vi.fn()} disabled={false} catalog={{ ...whole, materials } as unknown as ComponentCatalog} discover={vi.fn()} fail={vi.fn()} openSetup={openSetup} />);
  tab(/^Colors/);
  // The failure opens the Texture tab by itself.
  const line = await screen.findByText(/could not be shown in 3D/);
  expect(line).toHaveTextContent(ARCHIVE);
  press(expectBeside(line, there));
  fireEvent.click(screen.getByRole("radio", { name: "Character" }));
  const place = (await screen.findByText("The hero's model could not be shown")).closest<HTMLElement>("[role=alert]")!;
  expect(place).toHaveTextContent(ARCHIVE);
  press(expectBeside(place, there));
});
