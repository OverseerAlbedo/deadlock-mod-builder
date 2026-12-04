import { useState } from "react";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../models";
import type { ComponentCatalog } from "../components/AssetCatalog";
import { ExtrasWorkspace } from "./ExtrasPage";
import { clearExtraMediaCache } from "./media";
import { forgetItemCatalog } from "./Items";
import { itemCatalogFixture } from "./itemFixtures";
import type { ItemNameRow } from "./itemNames";
import { forceItemsFile } from "../build/itemsFileSwitch";
import { resetItemsFile } from "../build/itemsFileCheck";
import { forgetReachNotices, NOTICES_ACCEPTED } from "../components/reachNotices";
import reference from "../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json";

const native = vi.hoisted(() => ({
  validateAssetPath: vi.fn(), previewExtra: vi.fn(), itemCatalog: vi.fn(), itemNamesState: vi.fn(),
  projectItemsState: vi.fn(), applyProjectItems: vi.fn(), checkItemsFile: vi.fn(),
}));
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), api: native }));

const empty = { ...reference.cases[1].expected, hero_name: "Sample", customization: { enabled: true } } as unknown as Project;
const TOKEN = "upgrade_clip_size";
const renamed = { ...empty, customization: { enabled: true, item_names: [{ item: TOKEN, enabled: true, name: "Long Breath" }] } } as unknown as Project;
const heroCatalog: ComponentCatalog = { hero_path: empty.original_model, icons: [], audio: [], effects: [], animations: [], variants: [], animation_unavailable: null, warnings: [] };
function Harness({ start }: { start: Project }) {
  const [p, set] = useState(structuredClone(start));
  return <ExtrasWorkspace project={p} update={set} disabled={false} catalog={heroCatalog} canDiscover discover={vi.fn()} fail={vi.fn()} openSetup={vi.fn()} />;
}
const notice = () => screen.queryByRole("region", { name: "Changes here are for every hero" });
async function openItems(start: Project) {
  render(<Harness start={start} />);
  fireEvent.click(screen.getByRole("tab", { name: /^Items/ }));
  await waitFor(() => expect(native.itemCatalog).toHaveBeenCalled());
}

beforeEach(() => {
  vi.clearAllMocks();
  clearExtraMediaCache();
  forgetItemCatalog();
  resetItemsFile();
  localStorage.removeItem(NOTICES_ACCEPTED);
  forgetReachNotices();
  forceItemsFile(true);
  native.validateAssetPath.mockImplementation(async (path) => path);
  native.previewExtra.mockRejectedValue(new Error("no preview"));
  native.itemCatalog.mockImplementation(async () => itemCatalogFixture());
  native.itemNamesState.mockImplementation(async (rows: ItemNameRow[]) => ({ found: true, names: {}, languages: ["english"], rows: rows.map((r) => ({ item: r.item, known: true })), unknown: [] }));
  native.projectItemsState.mockResolvedValue({ applied: [], taken_back: [], not_applied: 0 });
  native.checkItemsFile.mockResolvedValue({ state: "in_line", reasons: [], file: "pak99_dir.vpk", holders: [], doubt: null, room: true, rows: [], counts: { pictures: 0, names: 0, projects: 0 } });
});
afterEach(() => forceItemsFile(null));

describe("Extras → Items with the items file on", () => {
  it("greys the items under the notice until it is accepted once on this PC", async () => {
    await openItems(empty);
    expect(notice()).toHaveTextContent("They are never put into this project’s mod file.");
    expect(notice()).toHaveTextContent("To give them away, make an item pack on Installed mods.");
    expect(screen.queryByRole("region", { name: "Item icons" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Apply item changes" })).toBeNull();
    fireEvent.click(within(notice()!).getByRole("button", { name: "Turn on item changes" }));
    expect(screen.getByRole("region", { name: "Item icons" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Apply item changes" })).toBeDisabled();
    expect(screen.getByText("This project changes no item.")).toBeInTheDocument();
    expect(localStorage.getItem(NOTICES_ACCEPTED)).toBe('["every-hero"]');
  });

  it("names the files in Expert only", async () => {
    const { unmount } = render(<ExtrasWorkspace project={empty} update={vi.fn()} disabled={false} expert catalog={heroCatalog} canDiscover discover={vi.fn()} fail={vi.fn()} openSetup={vi.fn()} />);
    fireEvent.click(screen.getByRole("tab", { name: /^Items/ }));
    await waitFor(() => expect(native.itemCatalog).toHaveBeenCalled());
    expect(notice()).toHaveTextContent("the app’s items file pak99_dir.vpk · panorama/images/items/…vtex_c · citadel_gc_mod_names_*.txt");
    unmount();
    await openItems(empty);
    expect(notice()).not.toHaveTextContent("panorama/images/items");
  });

  it("counts a project with item changes as accepted, with how many are not applied yet and the one Apply", async () => {
    native.projectItemsState.mockResolvedValue({ applied: [], taken_back: [], not_applied: 1 });
    native.applyProjectItems.mockResolvedValue("Items: the app’s items file pak99_dir.vpk now holds 0 item pictures and 1 item name of Sample.");
    await openItems(renamed);
    expect(notice()).toBeNull();
    expect(screen.getByRole("note")).toHaveTextContent("This project already has item changes, so it counts as accepted");
    expect(await screen.findByText("1 change not applied yet")).toBeInTheDocument();
    native.projectItemsState.mockResolvedValue({ applied: [TOKEN], taken_back: [], not_applied: 0 });
    fireEvent.click(screen.getByRole("button", { name: "Apply item changes" }));
    await waitFor(() => expect(native.applyProjectItems).toHaveBeenCalledTimes(1));
    expect(native.applyProjectItems.mock.calls[0][1]).toEqual([]);
    expect(await screen.findByText(/now holds 0 item pictures and 1 item name/)).toBeInTheDocument();
    expect(await screen.findByText("Every item change of this project is applied.")).toBeInTheDocument();
  });

  it("shows the changes taken back on Installed mods, applied again only when asked", async () => {
    native.projectItemsState.mockResolvedValue({ applied: [], taken_back: [TOKEN], not_applied: 0 });
    native.applyProjectItems.mockResolvedValue(null);
    await openItems(renamed);
    expect(await screen.findByText(/Taken back on Installed mods: .+\. It stays out until you apply it again\./)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Apply it again" }));
    await waitFor(() => expect(native.applyProjectItems).toHaveBeenCalledTimes(1));
    expect(native.applyProjectItems.mock.calls[0][1]).toEqual([TOKEN]);
  });

  it("never says every change is applied while one is taken back", async () => {
    native.projectItemsState.mockResolvedValue({ applied: [], taken_back: [TOKEN], not_applied: 0 });
    await openItems(renamed);
    expect(await screen.findByText(/Taken back on Installed mods:/)).toBeInTheDocument();
    expect(screen.queryByText("Every item change of this project is applied.")).toBeNull();
  });

  it("shows that it is applying, then the new state, never the old count meanwhile", async () => {
    native.projectItemsState.mockResolvedValue({ applied: [], taken_back: [], not_applied: 1 });
    await openItems(renamed);
    expect(await screen.findByText("1 change not applied yet")).toBeInTheDocument();
    let finish: (line: string | null) => void = () => undefined;
    native.applyProjectItems.mockImplementation(() => new Promise((resolve) => { finish = resolve; }));
    let answer: (state: unknown) => void = () => undefined;
    native.projectItemsState.mockImplementation(() => new Promise((resolve) => { answer = resolve; }));
    fireEvent.click(screen.getByRole("button", { name: "Apply item changes" }));
    await waitFor(() => expect(native.applyProjectItems).toHaveBeenCalledTimes(1));
    expect(screen.queryByText("1 change not applied yet")).toBeNull();
    expect(screen.getAllByText("Applying…").length).toBeGreaterThan(0);
    finish(null);
    // Written, the new state not answered yet: still applying, never the old count.
    await waitFor(() => expect(native.projectItemsState).toHaveBeenCalled());
    expect(screen.queryByText("1 change not applied yet")).toBeNull();
    answer({ applied: [TOKEN], taken_back: [], not_applied: 0 });
    expect(await screen.findByText("Every item change of this project is applied.")).toBeInTheDocument();
  });

  it("loads the bar of a new project (a copy for another hero) at once, even while an operation runs", async () => {
    native.projectItemsState.mockImplementation(async (p: Project) => ({ applied: [], taken_back: [], not_applied: p.id === "copy" ? 2 : 1 }));
    const two = { ...renamed, customization: { enabled: true, item_names: [{ item: TOKEN, enabled: true, name: "Long Breath" }, { item: "upgrade_other", enabled: true, name: "Other" }] } } as unknown as Project;
    const { rerender } = render(<ExtrasWorkspace project={renamed} update={vi.fn()} disabled={false} catalog={heroCatalog} canDiscover discover={vi.fn()} fail={vi.fn()} openSetup={vi.fn()} />);
    fireEvent.click(screen.getByRole("tab", { name: /^Items/ }));
    expect(await screen.findByText("1 change not applied yet")).toBeInTheDocument();
    const copy = { ...two, id: "copy" } as unknown as Project;
    rerender(<ExtrasWorkspace project={copy} update={vi.fn()} disabled catalog={heroCatalog} canDiscover discover={vi.fn()} fail={vi.fn()} openSetup={vi.fn()} />);
    expect(await screen.findByText("2 changes not applied yet")).toBeInTheDocument();
    rerender(<ExtrasWorkspace project={copy} update={vi.fn()} disabled={false} catalog={heroCatalog} canDiscover discover={vi.fn()} fail={vi.fn()} openSetup={vi.fn()} />);
    expect(screen.getByRole("button", { name: "Apply item changes" })).toBeEnabled();
  });

  it("says why Apply waits while another operation runs", async () => {
    native.projectItemsState.mockResolvedValue({ applied: [], taken_back: [], not_applied: 1 });
    render(<ExtrasWorkspace project={renamed} update={vi.fn()} disabled catalog={heroCatalog} canDiscover discover={vi.fn()} fail={vi.fn()} openSetup={vi.fn()} />);
    fireEvent.click(screen.getByRole("tab", { name: /^Items/ }));
    expect(await screen.findByText("1 change not applied yet")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Apply item changes" })).toBeDisabled();
    expect(screen.getByText("Another operation is running")).toHaveClass("items-apply-wait");
  });

  it("shows the state of a missing or changed items file on the tab too", async () => {
    native.projectItemsState.mockResolvedValue({ applied: [TOKEN], taken_back: [], not_applied: 0 });
    native.checkItemsFile.mockResolvedValue({ state: "out_of_line", reasons: [{ kind: "missing_or_changed" }], file: "pak99_dir.vpk", holders: [], doubt: null, room: true, rows: [], counts: { pictures: 0, names: 1, projects: 1 } });
    await openItems(renamed);
    expect(await screen.findByText("The items file is missing or was changed")).toBeInTheDocument();
    await waitFor(() => expect(native.projectItemsState).toHaveBeenCalled());
    // The bar never claims "applied" while the file is missing or changed.
    expect(screen.queryByText("Every item change of this project is applied.")).toBeNull();
  });

  it("says when the project's installed mod was built by an earlier version with its item changes inside", async () => {
    native.projectItemsState.mockResolvedValue({ applied: [], taken_back: [], not_applied: 1, older_build: "pak30_dir.vpk" });
    await openItems(renamed);
    expect(await screen.findByText("This project’s mod pak30_dir.vpk was built by an earlier version with its item changes inside: they keep working, and its next build and install moves them into the items file.")).toBeInTheDocument();
  });
});

describe("Extras → Items with the items file off", () => {
  it("is as before: no notice, no Apply, nothing asked about the items file", async () => {
    forceItemsFile(false);
    await openItems(empty);
    expect(await screen.findByRole("region", { name: "Item icons" })).toBeInTheDocument();
    expect(notice()).toBeNull();
    expect(screen.queryByRole("button", { name: "Apply item changes" })).toBeNull();
    expect(native.projectItemsState).not.toHaveBeenCalled();
  });
});
