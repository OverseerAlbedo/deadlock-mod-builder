/** Extras → Colors in the whole app, against a backend that runs one operation at a time. */
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import reference from "../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json";
import type { Project } from "../models";
import { ARCHIVE, archiveUnread, expectBeside } from "../components/archiveUnread";

const native = vi.hoisted(() => {
  const made = new Map<string, ReturnType<typeof vi.fn>>();
  return new Proxy({} as Record<string, ReturnType<typeof vi.fn>>, { get: (_, name: string) => { if (!made.has(name)) made.set(name, vi.fn()); return made.get(name); } });
});
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), isDesktop: () => true, api: native }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => vi.fn()) }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ onDragDropEvent: async () => vi.fn(), onCloseRequested: async () => vi.fn(), destroy: vi.fn() }) }));
vi.mock("./ColorScene", () => ({ default: () => <div data-testid="scene" /> }));
import { App } from "../App";
import { openTabs } from "./extrasTabs";

const project = { ...(reference.cases[1].expected as unknown as Project), hero_name: "Test hero", customization: { enabled: true, model_enabled: false } } as unknown as Project;
const target = "models/heroes/sample/materials/body.vmat_c";
const lists = { hero_path: project.original_model, icons: [], audio: [], effects: [], animations: [], variants: [], animation_unavailable: null, warnings: [], unread: 0,
  materials: [{ path: target, target, label: "body", shader: "pbr.vfx", supported: true, reason: "", tint: [1, 1, 1], albedo: [1, 1, 1], tint_masked: false, color_texture: null, used_by: [], shared: false, original_sha256: "a".repeat(64) }] };
function packet() {
  const json = new TextEncoder().encode(JSON.stringify({ schema_version: 1, source: "m/hero.vmdl", source_sha256: "", up_axis: "Z", warnings: [], bounds: { min: [0, 0, 0], max: [1, 1, 2] }, meshes: [], bones: [] }));
  const buffer = new ArrayBuffer(16 + Math.ceil(json.length / 4) * 4), header = new DataView(buffer);
  header.setUint32(0, 0x50424d44, true); header.setUint32(4, 1, true); header.setUint32(8, json.length, true);
  new Uint8Array(buffer, 16).set(json);
  return buffer;
}
/** The operations started; one started while another runs is refused, as the backend refuses it. */
let started: string[], refused: string[], running: boolean, finish: () => void;
const operation = (name: string, answer: () => unknown) => async () => {
  if (running) { refused.push(name); throw { kind: "busy", message: "Another operation is running", details: "" }; }
  running = true; started.push(name);
  await new Promise<void>((done) => { finish = done; });
  running = false;
  return answer();
};
const end = () => act(async () => { finish(); await new Promise((done) => setTimeout(done, 0)); });
beforeEach(() => {
  started = []; refused = []; running = false; localStorage.clear(); localStorage.setItem("dmb.setupGuideSeen", "1"); openTabs.clear();
  native.settings.mockResolvedValue({ ...Object.fromEntries(["steam", "deadlock", "csdk", "resourcecompiler", "cswin", "cswin_resourcecompiler", "model_game", "optional_cs2", "source2viewer", "vpk_tool", "ag2_adapter", "workspace", "last_project", "blender"].map((name) => [name, ""])),
    model_backend: "auto", model_format: "auto", vpk_backend: "builtin", pak: "C:\\Deadlock\\pak01_dir.vpk" });
  native.newProject.mockResolvedValue({ path: null, project });
  native.logs.mockResolvedValue([]);
  native.latestTimings.mockResolvedValue(null);
  native.previewExtra.mockRejectedValue({ message: "no preview" });
  native.discoverExtras.mockImplementation(operation("lists", () => ({ ...lists })));
  native.heroScene.mockImplementation(operation("view", packet));
});

it("Reload assets with Colors open loads the lists, then the hero's 3D view, one after the other and once each", async () => {
  render(<App />);
  await screen.findByLabelText("Project name");
  const page = (name: string) => fireEvent.click(within(screen.getByRole("navigation")).getByRole("button", { name }));
  page("Extras");
  await waitFor(() => expect(started).toEqual(["lists"])); await end();
  fireEvent.click(screen.getByRole("tab", { name: /^Colors/ }));
  // The lists are there: the view needs no load of its own of them.
  await waitFor(() => expect(started).toEqual(["lists", "view"])); await end();
  expect(await screen.findByTestId("scene")).toBeInTheDocument();
  fireEvent.click(screen.getAllByRole("button", { name: /Reload assets/ })[0]);
  await waitFor(() => expect(started).toEqual(["lists", "view", "lists"]));
  await act(async () => { await new Promise((done) => setTimeout(done, 0)); });
  // The old view stays meanwhile.
  expect(refused).toEqual([]);
  expect(screen.getByTestId("scene")).toBeInTheDocument();
  await end();
  await waitFor(() => expect(started).toEqual(["lists", "view", "lists", "view"])); await end();
  expect(screen.getByTestId("scene")).toBeInTheDocument();
  expect(screen.queryByText("The hero's model could not be shown")).toBeNull();
  // The page opened again shows the new view, and reads nothing.
  page("Logs"); page("Extras");
  expect(await screen.findByTestId("scene")).toBeInTheDocument();
  expect(started).toHaveLength(4);
  expect(refused).toEqual([]);
});

it("Open Settings of a failure on a page of the app opens Settings at Folders and tools, for every page under the app", async () => {
  localStorage.setItem("dmb.uiMode", "expert");
  native.motionCatalog.mockRejectedValue(archiveUnread());
  render(<App />);
  await screen.findByLabelText("Project name");
  fireEvent.click(within(screen.getByRole("navigation")).getByRole("button", { name: "Motion" }));
  const line = await screen.findByText(`The hero’s animation list could not be read: ${ARCHIVE}`);
  fireEvent.click(expectBeside(line.parentElement!, true)!);
  await waitFor(() => expect(document.getElementById("settings-section-tab-tools")).toHaveAttribute("aria-selected", "true"));
  // The field the message is about is marked.
  await waitFor(() => expect(screen.getByLabelText("Deadlock game archive", { selector: ".settings-path-field input" }).closest(".settings-path-field")).toHaveClass("asked"));
});
