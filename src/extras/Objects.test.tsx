import { useEffect, useRef, useState } from "react";
import { act, cleanup, fireEvent, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../models";
import type { ComponentCatalog } from "../components/AssetCatalog";
import { HistoryContext, useProjectHistory, useUndoKeys } from "../history/useProjectHistory";
import { ExtrasWorkspace } from "./ExtrasPage";
import { COLLISION_NOTE, FIRST_KIND_KEPT, forgetObjects, NO_GAME_LINE, OWN_COLORS_SHOW, SCENERY_LINE } from "./Objects";
import { CANISTER, canisterAnswer, mcginnisObjects, motionAnswer, blockPacket, BREAK_PIECES_REASON, FOLDERS_REASON, DAGGER, daggerPacket, fitAnswer, greyTalonObjects, hazeObjects, hollidayObjects, KEG, kegAnswer, KEG_KIND, kelvinObjects, solomonObjects, wandPacket, ICE_DOME, NOT_DRAWN_REASON, CUBE, CUBE_KIND, cubeAnswer, viscousObjects, OWL_KIND, TRIANGLE, KEPT_GAME_COLLISION, BISHOP_KIND, KEPT_BREAK_PIECES, FILE_DETAIL_LINES, mcginnisTurretObjects, TURRET_KIND, KEPT_RANGE_MARKERS, KEPT_BODY_GROUP_PARTS } from "./objectFixtures";
import { BRIEFCASE, BRIEFCASE_KIND, KEPT_GLOW_SHELL, pocketObjects } from "./objectFixtures";
import { ICE_PATH, ICE_PATH_KIND, KEPT_SHAPE } from "./objectFixtures";
import { HELPER, HELPER_ATTACHED, HELPER_KIND, KEPT_GAME_CLOTH, remObjects } from "./objectFixtures";
import { babaObjects, calicoObjects, CAT_FORM, CAT_FORM_KIND, KEPT_SHAWL, PIGEON, PIGEON_KIND } from "./objectFixtures";
import { ASSISTANT, ASSISTANT_KIND, KEPT_COLLISION, sinclairObjects } from "./objectFixtures";
import { deadmanDannyObjects, MISSILE, MISSILE_KIND, missileAnswer, PER_STATE_LINE } from "./objectFixtures";
import { abramsObjects, doormanObjects, DOOR, DOOR_FRAME_KIND, DOOR_KIND, GROUND_IMPACT, GROUND_IMPACT_KIND, gravesHandObjects, HAND, HAND_KIND, KEPT_DOOR_FRAME, KEPT_DOOR_PORTAL, KEPT_PIECES } from "./objectFixtures";
import { GAME_LOOK_ALWAYS, GAME_LOOK_SOMETIMES, KEPT_GAME_ANIMATIONS, KEPT_MATERIAL_ANIMATION_JITTER, LAUNCHPAD, LAUNCHPAD_KIND, mcginnisWallObjects, WALL, WALL_FOUND_BY, WALL_KIND, WALL_PHYSICS } from "./objectFixtures";
import { OBJECTS_NO_GAME, OBJECT_MODEL_FILE_GONE, OBJECT_MOTION_NOT_READ, OBJECT_NOT_PREPARED, SCENERY_NOTE, type AbilityObjectRow, type ObjectFit, type ObjectMovingView } from "./objectTypes";
import { OBJECT_MOTION_KEPT, ObjectPlayer } from "./ObjectMoving";
import { itemCatalogFixture } from "./itemFixtures";
import { useAskedRow } from "../askedRow";
import { forgetGoneFiles } from "./goneFiles";
import { MIRROR_KEY, setLanguage } from "../i18n";
import { EFFECTS_UNREAD } from "./effectTypes";
import { gameFileHeld, HELD_CHINESE, HELD_DETAILS } from "./gameFileHeld";
import reference from "../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json";

const native = vi.hoisted(() => ({ abilityObjectCatalog: vi.fn(), prepareAbilityObject: vi.fn(), abilityObjectFit: vi.fn(), abilityObjectMotion: vi.fn(), filesGone: vi.fn(), fileStamps: vi.fn(), rowStates: vi.fn(), validateAssetPath: vi.fn(), previewExtra: vi.fn(), itemCatalog: vi.fn() }));
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), api: native }));
const dialog = vi.hoisted(() => ({ openFor: vi.fn() }));
vi.mock("../dialogs", async (original) => ({ ...(await original<typeof import("../dialogs")>()), openFor: dialog.openFor }));
// WebGL cannot run here: the view counts its mounts and shows what it was given.
const scene = vi.hoisted(() => ({ mounts: 0, last: null as null | { mode: string; yours: boolean; collision: boolean }, ownLook: false }));
vi.mock("./ObjectScene", async () => {
  const { useEffect } = await import("react");
  return {
    default: ({ answer, mode, collision, ownLook }: { ownLook?: boolean; answer: { yours: ArrayBuffer | null; view: { target: string } }; mode: string; collision?: boolean }) => {
      useEffect(() => { scene.mounts++; }, []);
      scene.ownLook = Boolean(ownLook);
      scene.last = { mode, yours: Boolean(answer.yours), collision: Boolean(collision) };
      return <div data-testid="object-scene">{answer.view.target} {mode} {answer.yours ? "yours" : "game only"}{collision ? " collision" : ""}</div>;
    },
  };
});

const haze = { ...reference.cases[1].expected, original_model: "models/heroes_staging/haze/haze.vmdl", hero_name: "Haze", customization: { enabled: true } } as unknown as Project;
const heroCatalog: ComponentCatalog = { hero_path: haze.original_model, icons: [], audio: [], effects: [], animations: [], variants: [], animation_unavailable: null, warnings: [] };
const withRows = (rows: AbilityObjectRow[]) => ({ ...haze, customization: { enabled: true, ability_objects: rows } }) as Project;
const order: string[] = [];
let operate: ReturnType<typeof vi.fn>;

function Harness({ start = haze, auto = false, given }: { start?: Project; auto?: boolean; /** The open project, where another one is opened on the page. */ given?: Project }) {
  const [own, set] = useState(() => structuredClone(given ?? start));
  const [opened, setOpened] = useState(given);
  if (given !== opened) { setOpened(given); set(structuredClone(given!)); }
  const p = own;
  const current = useRef(p);
  if (given) current.current = p;
  const write = (next: Project) => { current.current = next; set(next); return true; };
  const { controls, record } = useProjectHistory({ read: () => current.current, write });
  useUndoKeys(controls);
  const update = (next: Project) => { order.push("write"); record(current.current, next); write(next); };
  useEffect(() => { (window as unknown as { controls: typeof controls }).controls = controls; });
  return (
    <HistoryContext.Provider value={controls}>
      <ExtrasWorkspace project={p} update={update} disabled={false} catalog={heroCatalog} canDiscover discover={vi.fn()} fail={vi.fn()} openSetup={vi.fn()} reviewBuild={vi.fn()} operate={operate as never} autoPreviews={auto} />
      <output data-testid="saved">{JSON.stringify(p)}</output>
    </HistoryContext.Provider>
  );
}
const saved = () => JSON.parse(screen.getByTestId("saved").textContent!) as Project;
const rows = () => saved().customization.ability_objects;
const controls = () => (window as unknown as { controls: { canUndo: boolean; undo: () => void } }).controls;
const panel = () => within(screen.getByRole("complementary", { name: "Object details" }));
async function open(props: { start?: Project; auto?: boolean } = {}) {
  render(<Harness {...props} />);
  fireEvent.click(screen.getByRole("tab", { name: /^Objects/ }));
  return within(await screen.findByRole("region", { name: "Objects" }));
}
const fitOf = (call: unknown[]) => call[3] as ObjectFit;
// The view is loaded lazily: its picture can be on screen before React has run its mount effect, so a count of
// mounts waits for the first one.
const mounted = () => waitFor(() => expect(scene.mounts).toBeGreaterThan(0));

beforeEach(() => {
  vi.clearAllMocks();
  forgetObjects();
  forgetGoneFiles();
  order.length = 0;
  scene.mounts = 0;
  operate = vi.fn(async (_label: string, op: () => Promise<unknown>) => { order.push("operate"); return op(); });
  native.abilityObjectCatalog.mockImplementation(async () => hazeObjects());
  native.prepareAbilityObject.mockImplementation(async (_p, target, source) => ({ target, source, root: "models/dmb_objects/x", prepared: { counts: { meshes: 1, vertices: 24, triangles: 12, materials: 1 }, warnings: [] } }));
  native.abilityObjectFit.mockImplementation(async (_p, target, source) => fitAnswer(target, [daggerPacket()], source ? wandPacket() : null));
  native.validateAssetPath.mockImplementation(async (p) => p);
  native.rowStates.mockRejectedValue({ kind: "validation", message: "Choose a workspace" });
  native.filesGone.mockImplementation(async (paths: string[]) => paths.map(() => false));
  native.fileStamps.mockImplementation(async (paths: string[]) => paths.map(() => ({ len: 10, modified_ms: 1 })));
  native.itemCatalog.mockImplementation(async () => itemCatalogFixture());
  dialog.openFor.mockResolvedValue("C:\\art\\my_wand.blend");
});

describe("Extras → Objects", () => {
  it.each([
    ["The program chosen as Blender in Settings is not Blender", undefined, ["blender"]],
    ["The Workspace folder is too long for Blender: a file the app puts there would have a path of 260 characters, and Blender opens only paths shorter than 260.", "settings", ["workspace"]],
    ["The folder cannot be used", "settings", []],
    [OBJECTS_NO_GAME, undefined, []],
  ])("leads from the view to the setting that a failure is about (%s, help %s)", async (message, page, fields) => {
    const take = vi.fn(() => true);
    renderHook(() => useAskedRow("Setting", ".none", take));
    native.abilityObjectFit.mockRejectedValue({ kind: "validation", message, ...(page && { help: { cause: "x", steps: ["y"], action: { label: "Open", page } } }) });
    await open();
    fireEvent.click(await screen.findByRole("button", { name: "Show this object" }));
    await screen.findByText(/The view could not load/);
    fireEvent.click(within(document.querySelector<HTMLElement>(".objects-view-actions")!).getByRole("button", { name: "Open Settings" }));
    await act(async () => { await new Promise((done) => setTimeout(done, 20)); });
    expect(take.mock.calls).toEqual(fields.map((field) => [field]));
  });
  it.each([
    ["The Workspace folder is too long for Blender: x", "settings", true, [["workspace"]]],
    ["The list cannot be read", "settings", true, []],
    [OBJECTS_NO_GAME, undefined, true, []],
    ["The list cannot be read", "logs", false, []],
    ["The list cannot be read", undefined, false, []],
  ])("leads from a list that could not be read to Settings where that is what helps (%s, help %s)", async (message, page, offered, asked) => {
    const take = vi.fn(() => true);
    renderHook(() => useAskedRow("Setting", ".none", take));
    native.abilityObjectCatalog.mockRejectedValue({ kind: "validation", message, ...(page && { help: { cause: "x", steps: ["y"], action: { label: "Open", page } } }) });
    const list = await open();
    await waitFor(() => expect(document.querySelector(".objects-load .objects-line")).toHaveTextContent(message));
    const button = list.queryByRole("button", { name: "Open Settings" });
    expect(Boolean(button)).toBe(offered);
    if (button) fireEvent.click(button);
    await act(async () => { await new Promise((done) => setTimeout(done, 20)); });
    expect(take.mock.calls).toEqual(asked);
  });
  it("offers no Settings in the view for a failure whose help leads elsewhere", async () => {
    native.abilityObjectFit.mockRejectedValue({ kind: "validation", message: "The file has no mesh", help: { cause: "x", steps: ["y"], action: { label: "Open", page: "extras:objects" } } });
    await open();
    fireEvent.click(await screen.findByRole("button", { name: "Show this object" }));
    await screen.findByText(/The view could not load/);
    expect(within(document.querySelector<HTMLElement>(".objects-view-actions")!).queryByRole("button", { name: "Open Settings" })).toBeNull();
  });
  it("says in the interface language that the game's files could not be read, for the list and for one object, without the file", async () => {
    native.abilityObjectCatalog.mockRejectedValueOnce(gameFileHeld()).mockResolvedValue(hazeObjects());
    native.abilityObjectFit.mockRejectedValue(gameFileHeld());
    operate = vi.fn(async (_label: string, run: () => Promise<unknown>) => run());
    const region = await open();
    expect(await region.findByText(EFFECTS_UNREAD)).toBeInTheDocument();
    try {
      await act(() => setLanguage("zh-CN"));
      expect(document.body).toHaveTextContent(HELD_CHINESE);
      expect(document.body).not.toHaveTextContent(EFFECTS_UNREAD);
      expect(document.body).not.toHaveTextContent(HELD_DETAILS);
      await act(() => setLanguage("en"));
      fireEvent.click(region.getByRole("button", { name: "Load this hero's objects" }));
      fireEvent.click(await screen.findByRole("button", { name: "Show this object" }));
      expect(await screen.findByText(`The view could not load: ${EFFECTS_UNREAD}`)).toBeInTheDocument();
      await act(() => setLanguage("zh-CN"));
      expect(document.body).toHaveTextContent(HELD_CHINESE);
      expect(document.body).not.toHaveTextContent(HELD_DETAILS);
    } finally { await act(() => setLanguage("en")); localStorage.removeItem(MIRROR_KEY); }
  });
  it("asks for nothing until the tab opens, then once, and lists the objects under their ability", async () => {
    render(<Harness />);
    expect(screen.getByRole("tab", { name: /^Objects/ })).toHaveTextContent("—");
    fireEvent.click(screen.getByRole("tab", { name: /Sounds/ }));
    await act(async () => {});
    expect(native.abilityObjectCatalog).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("tab", { name: /^Objects/ }));
    const list = within(await screen.findByRole("region", { name: "Objects" }));
    expect(await list.findByRole("button", { name: "Dagger" })).toBeInTheDocument();
    expect(native.abilityObjectCatalog).toHaveBeenCalledTimes(1);
    expect(list.getByRole("region", { name: "1 · Sleep Dagger" })).toBeInTheDocument();
    expect(list.getByText("also used by Mina and Vyper")).toBeInTheDocument();
    // The triangle an effect draws, with one bone: offered with the engine's kind line.
    expect(list.getByRole("button", { name: "Triangle" })).toHaveTextContent("An object an effect draws, with one bone");
    // Every listed object can be replaced: the line says so without a count.
    expect(list.getByText(/^2 objects belong to Haze's abilities\. Plain shapes/)).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: /^Objects/ })).toHaveTextContent("2");
    fireEvent.click(screen.getByRole("tab", { name: /Icons/ }));
    fireEvent.click(screen.getByRole("tab", { name: /^Objects/ }));
    await act(async () => {});
    expect(native.abilityObjectCatalog).toHaveBeenCalledTimes(1);
    expect(native.abilityObjectFit).not.toHaveBeenCalled();
  });

  it("writes nothing when a row is selected, and offers no file for an object that is not offered", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...kelvinObjects(), hero_path: haze.original_model }));
    const list = await open();
    await list.findByRole("button", { name: "Bomb" });
    const before = screen.getByTestId("saved").textContent;
    // A row that is not offered says why, without hovering.
    expect(list.getByRole("button", { name: "Ice dome, not offered yet" })).toHaveTextContent(NOT_DRAWN_REASON);
    fireEvent.click(list.getByRole("button", { name: "Ice dome, not offered yet" }));
    fireEvent.click(list.getByRole("button", { name: "Bomb" }));
    fireEvent.click(list.getByRole("button", { name: "Ice dome, not offered yet" }));
    expect(screen.getByTestId("saved").textContent).toBe(before);
    expect(order).toEqual([]);
    expect(controls().canUndo).toBe(false);
    expect(panel().getByText(NOT_DRAWN_REASON)).toBeInTheDocument();
    expect(panel().queryByRole("button", { name: /Choose file/ })).toBeNull();
    expect(native.abilityObjectFit).not.toHaveBeenCalled();
  });

  it("writes the row as one step BEFORE the preparation starts, then refreshes the view by itself", async () => {
    await open();
    fireEvent.click(await panel().findByRole("button", { name: "Choose file…" }));
    await screen.findByTestId("object-scene");
    expect(order.slice(0, 2)).toEqual(["write", "operate"]);
    expect(order.filter((o) => o === "write")).toHaveLength(1);
    expect(rows()).toEqual([{ target: DAGGER, enabled: true, source: "C:\\art\\my_wand.blend", fit: {} }]);
    const [prepareProject, target, source] = native.prepareAbilityObject.mock.calls[0];
    expect((prepareProject as Project).customization.ability_objects).toHaveLength(1);
    expect([target, source]).toEqual([DAGGER, "C:\\art\\my_wand.blend"]);
    expect(screen.getByTestId("object-scene")).toHaveTextContent("yours");
    expect(native.abilityObjectFit).toHaveBeenCalledTimes(1);
    expect(panel().getByText("my_wand.blend")).toBeInTheDocument();
    act(() => controls().undo());
    expect(rows()).toBeUndefined();
  });

  it("after a failed preparation shows the game's object alone and offers to prepare again", async () => {
    await open({ start: withRows([{ target: DAGGER, enabled: true, source: "C:\\art\\first.fbx", fit: {} }]) });
    fireEvent.click(await screen.findByRole("button", { name: "Show this object" }));
    expect(await screen.findByTestId("object-scene")).toHaveTextContent("yours");
    native.prepareAbilityObject.mockRejectedValueOnce({ kind: "validation", message: "The object's file could not be prepared" });
    // As the engine answers: a file whose preparation failed has nothing prepared to draw.
    native.abilityObjectFit.mockImplementation(async (_p, target, source) => {
      if (source === "C:\\art\\my_wand.blend") throw { kind: "validation", message: `Integrity check failed: ${OBJECT_NOT_PREPARED}` };
      return fitAnswer(target, [daggerPacket()], source ? wandPacket() : null);
    });
    operate.mockImplementationOnce(async (_l: string, op: () => Promise<unknown>) => { order.push("operate"); try { return await op(); } catch { return undefined; } });
    fireEvent.click(panel().getByRole("button", { name: "Change file…" }));
    expect(await panel().findByRole("button", { name: "Prepare it again" })).toBeInTheDocument();
    expect(rows()![0].source).toBe("C:\\art\\my_wand.blend");
    // The view is asked again after the failed preparation; its answer arrives a render later.
    await waitFor(() => expect(screen.getByTestId("object-scene")).toHaveTextContent("game only"));
    expect(panel().queryByText(/^Prepared:/)).toBeNull();
  });

  it("shows what was counted for the file of this project, not for another project's file for the same object", async () => {
    native.prepareAbilityObject.mockImplementation(async (_p, target, source) => ({ target, source, root: "x", prepared: { counts: { meshes: 3, vertices: 9, triangles: 360, materials: 1 }, warnings: [] } }));
    const first = { ...withRows([{ target: DAGGER, enabled: true, source: "C:\\art\\first.fbx", fit: {} }]), id: "first" } as Project;
    await open({ start: first });
    fireEvent.click(await panel().findByRole("button", { name: "Change file…" }));
    expect(await panel().findByText(/^Prepared: 3 meshes, 360 triangles/)).toBeInTheDocument();
    cleanup();
    // Another project replaces the same object with a file of its own.
    await open({ start: { ...withRows([{ target: DAGGER, enabled: true, source: "C:\\art\\small.gltf", fit: {} }]), id: "second" } as Project });
    await panel().findByRole("button", { name: "Change file…" });
    expect(panel().queryByText(/^Prepared:/)).toBeNull();
    cleanup();
    await open({ start: { ...withRows([{ target: DAGGER, enabled: true, source: "C:\\art\\my_wand.blend", fit: {} }]), id: "first" } as Project });
    expect(await panel().findByText(/^Prepared: 3 meshes, 360 triangles/)).toBeInTheDocument();
  });

  describe("for two projects of one hero, one after the other", () => {
    const FIRST = "C:\\art\\first.glb", SECOND = "C:\\art\\second.glb";
    const of = (id: string, source: string) => ({ ...withRows([{ target: DAGGER, enabled: true, source, fit: {} }]), id }) as Project;
    const drawn = () => screen.queryByTestId("object-scene")?.closest("[aria-hidden]")?.getAttribute("aria-hidden") === "false" ? screen.getByTestId("object-scene").textContent : null;
    /** The first project's object is drawn with its own file; the second one is opened on the open page, or later. */
    async function toSecond(source: string, how: string) {
      const page = (project: Project) => <Harness key={how === "later" ? project.id : "one"} given={project} />;
      const view = render(page(of("first", FIRST)));
      fireEvent.click(screen.getByRole("tab", { name: /^Objects/ }));
      fireEvent.click(await screen.findByRole("button", { name: "Show this object" }));
      await waitFor(() => expect(drawn()).toMatch(/yours$/));
      return async () => {
        // Counted from here: the first may still ask again until it is left.
        native.abilityObjectFit.mockClear();
        view.rerender(page(of("second", source)));
        if (how === "later") fireEvent.click(screen.getByRole("tab", { name: /^Objects/ }));
        await waitFor(() => expect(native.abilityObjectFit).toHaveBeenCalled());
        expect(native.abilityObjectFit.mock.calls[0].slice(0, 3)).toEqual([expect.objectContaining({ id: "second" }), DAGGER, source]);
      };
    }
    it.each([[SECOND, "on the open page"], [FIRST, "on the open page"], [SECOND, "later"]])("draws nothing of the first in the second (%s, opened %s)", async (source, how) => {
      const open = await toSecond(source, how);
      let answer = () => {};
      native.abilityObjectFit.mockImplementation((_p, target) => new Promise((resolve) => { answer = () => resolve(fitAnswer(target, [daggerPacket()], wandPacket())); }));
      await open();
      expect(drawn()).toBeNull();
      expect(screen.getByText("Reading the game's object…")).toBeInTheDocument();
      await act(async () => { answer(); });
      await waitFor(() => expect(drawn()).toMatch(/yours$/));
    });
    it("says that the second could not be drawn, and not over the picture of the first", async () => {
      const open = await toSecond(SECOND, "later");
      native.abilityObjectFit.mockRejectedValue({ kind: "validation", message: "Unread." });
      await open();
      expect(await screen.findByText(/The view could not load: Unread\./)).toBeInTheDocument();
      expect(drawn()).toBeNull();
    });
    it("does not make the second's file anew because the first's lighter copy is an old one", async () => {
      native.abilityObjectFit.mockImplementation(async (_p, target, source) => fitAnswer(target, [daggerPacket()], source ? wandPacket() : null, {}, undefined, { yours_lighter: true, yours_older: true }));
      const open = await toSecond(SECOND, "later");
      await waitFor(() => expect(native.prepareAbilityObject).toHaveBeenCalledTimes(1));
      native.abilityObjectFit.mockImplementation(async (_p, target, source) => fitAnswer(target, [daggerPacket()], source ? wandPacket() : null));
      await open();
      await waitFor(() => expect(drawn()).toMatch(/yours$/));
      expect(native.prepareAbilityObject.mock.calls.map((call) => call[2])).toEqual([FIRST]);
    });
  });

  it("refuses a file of another kind without writing", async () => {
    dialog.openFor.mockResolvedValue("C:\\art\\model.pmx");
    await open();
    fireEvent.click(await panel().findByRole("button", { name: "Choose file…" }));
    expect(await panel().findByText(/An ability object comes from a Blender, FBX, GLB or glTF file/)).toBeInTheDocument();
    expect(order).toEqual([]);
  });

  it("loads the view only on a click, and draws a not-prepared file's object alone with Prepare it again", async () => {
    native.abilityObjectFit.mockImplementation(async (_p, target, source) => {
      if (source) throw { kind: "validation", message: `Integrity check failed: ${OBJECT_NOT_PREPARED}` };
      return fitAnswer(target, [daggerPacket()], null);
    });
    await open({ start: withRows([{ target: DAGGER, enabled: true, source: "C:\\art\\old.fbx", fit: {} }]) });
    await panel().findByText("old.fbx");
    await act(async () => {});
    expect(native.abilityObjectFit).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Show this object" }));
    expect(await screen.findByTestId("object-scene")).toHaveTextContent("game only");
    expect(operate).toHaveBeenCalledWith("The game's object could not be shown", expect.any(Function), true, true, false);
    expect(native.abilityObjectFit.mock.calls.map((c) => c[2])).toEqual(["C:\\art\\old.fbx", null]);
    for (const way of ["Both", "Yours", "The game's"]) {
      fireEvent.click(screen.getByRole("button", { name: way }));
      const note = document.querySelector(".objects-view > .studio-view-note");
      if (way === "The game's") expect(note).toBeNull();
      else expect(note).toHaveTextContent("Yours is not shown: its file is not prepared yet, or it changed.");
      // True in every way to look, also where the game's object is not drawn.
      expect(panel().getByText(/^Your file is not prepared yet/)).toHaveTextContent("Your file is not prepared yet, or it changed since it was prepared. The view can show it once it is prepared.");
    }
    fireEvent.click(panel().getByRole("button", { name: "Prepare it again" }));
    await waitFor(() => expect(native.prepareAbilityObject).toHaveBeenCalledTimes(1));
    // The same file again: nothing to write.
    expect(order.filter((o) => o === "write")).toHaveLength(0);
  });

  it("says on the row and in its details that its file is gone, before anything is loaded, and until it is back", async () => {
    let there = false;
    native.filesGone.mockImplementation(async (paths: string[]) => paths.map(() => !there));
    const list = await open({ start: withRows([{ target: DAGGER, enabled: true, source: "C:\\art\\gone.glb", fit: {} }]) });
    expect(await list.findByRole("button", { name: "Dagger, file not found" })).toHaveTextContent("File not found");
    expect(panel().getByText(/^Your file is not where it was: .* click Change file… and choose it where it is now\.$/)).toBeInTheDocument();
    expect(panel().getByRole("button", { name: "Change file…" })).toBeEnabled();
    expect(native.abilityObjectFit).not.toHaveBeenCalled();
    expect(screen.getByRole("tab", { name: /^Objects/ })).toHaveClass("attention");
    expect(screen.getByRole("tab", { name: /^Objects/ })).toHaveTextContent("1 changed");
    there = true;
    fireEvent.focus(window);
    expect(await list.findByRole("button", { name: "Dagger, replaced" })).toBeInTheDocument();
    expect(panel().queryByText(/^Your file is not where it was/)).toBeNull();
    expect(screen.getByRole("tab", { name: /^Objects/ })).toHaveClass("changed");
    expect(order).toEqual([]);
  });

  it("says in the details that the list is not loaded yet, and only then that the object is not in it", async () => {
    let answer: (value: unknown) => void = () => {};
    native.abilityObjectCatalog.mockImplementation(() => new Promise((done) => { answer = done; }));
    await open({ start: withRows([{ target: "models/other/gone_thing.vmdl_c", enabled: true, source: "C:\\art\\x.glb", fit: {} }]) });
    const line = () => document.querySelector(".objects-panel .objects-plain");
    await waitFor(() => expect(line()).toHaveTextContent("The hero's list is not loaded yet. Your saved replacement stays until you remove it."));
    expect(line()).not.toHaveTextContent("the game changed");
    await act(async () => { answer(hazeObjects()); });
    await waitFor(() => expect(line()).toHaveTextContent("This object is not in Haze's list now: the game changed. Your saved replacement stays until you remove it."));
  });

  it("says that the view draws a lighter copy of a large object, and only then", async () => {
    let lighter = true, there = true;
    native.filesGone.mockImplementation(async (paths: string[]) => paths.map(() => !there));
    native.abilityObjectFit.mockImplementation(async (_p, target, source) => {
      if (source && !there) throw { message: OBJECT_NOT_PREPARED };
      return fitAnswer(target, [daggerPacket()], source ? wandPacket() : null, {}, undefined, source && lighter ? { yours_lighter: true } : {});
    });
    const note = () => panel().queryByText("The view shows a lighter copy of your object. The game gets every triangle.");
    await open();
    await screen.findByRole("button", { name: "Choose file…" });
    expect(note()).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Choose file…" }));
    await waitFor(() => expect(note()).toBeInTheDocument());
    // Not beside another thing to say about the file.
    there = false;
    fireEvent.focus(window);
    expect(await panel().findByText(/^Your file is not where it was/)).toBeInTheDocument();
    expect(note()).toBeNull();
    there = true; lighter = false;
    fireEvent.focus(window);
    expect(await panel().findByText(/^Prepared: 1 mesh/)).toBeInTheDocument();
    await waitFor(() => expect(note()).toBeNull());
  });

  describe("a lighter copy made by an earlier version of the app", () => {
    const LINE = "The view shows a lighter copy of your object.", OLD = "An earlier version of the app made it, and parts may be missing in it.";
    let older = true;
    const drawn = () => {
      older = true;
      native.abilityObjectFit.mockImplementation(async (_p, target, source) => fitAnswer(target, [daggerPacket()], source ? wandPacket() : null, {}, undefined, source ? { yours_lighter: true, ...(older ? { yours_older: true } : {}) } : {}));
    };
    const WAND = "C:\\art\\my_wand.blend";
    const start = () => ({ ...haze, customization: { ...haze.customization, enabled: true, ability_objects: [{ target: DAGGER, source: WAND, enabled: true }] } }) as Project;
    const show = async () => fireEvent.click(await screen.findByRole("button", { name: "Show this object" }));
    it("is made anew by itself once the object is shown, with the usual line and without a change to the project", async () => {
      drawn();
      let finish = () => {};
      native.prepareAbilityObject.mockImplementation((_p, target, source) => new Promise((resolve) => { finish = () => { older = false; resolve({ target, source, root: "x", prepared: { counts: { meshes: 1, vertices: 24, triangles: 30000, materials: 1 }, warnings: [] } }); }; }));
      await open({ start: start() });
      const before = saved();
      let flashed = false;
      const watch = new MutationObserver((changes) => { flashed ||= changes.some((change) => [...change.addedNodes].some((node) => node.textContent!.includes(OLD))); });
      watch.observe(document.body, { childList: true, subtree: true, characterData: true });
      await show();
      expect(await panel().findByText("Preparing your file…")).toBeInTheDocument();
      watch.disconnect();
      expect(flashed).toBe(false);
      expect(native.prepareAbilityObject.mock.calls.map((call) => call.slice(1))).toEqual([[DAGGER, WAND]]);
      await act(async () => { finish(); });
      expect(await panel().findByText(/^Prepared: 1 mesh, 30000 triangles/)).toBeInTheDocument();
      expect(panel().getByText(`${LINE} The game gets every triangle.`)).toBeInTheDocument();
      expect(panel().queryByRole("button", { name: "Prepare it again" })).toBeNull();
      expect(native.prepareAbilityObject).toHaveBeenCalledTimes(1);
      expect(saved()).toEqual(before);
      expect(screen.getByRole("button", { name: "Dagger, replaced" })).toBeInTheDocument();
    });
    it.each([
      ["The program chosen as Blender in Settings could not be started", undefined, true, [["blender"]]],
      ["The Workspace folder is too long for Blender: x", "settings", true, [["workspace"]]],
      ["The folder cannot be used", "settings", true, []],
      ["The file has no mesh", "extras:objects", false, []],
      ["The file has no mesh", undefined, false, []],
    ])("leads to Settings where that is what helps (%s, help %s)", async (message, page, offered, asked) => {
      const take = vi.fn(() => true);
      renderHook(() => useAskedRow("Setting", ".none", take));
      drawn();
      native.prepareAbilityObject.mockRejectedValue({ kind: "validation", message, ...(page && { help: { cause: "x", steps: ["y"], action: { label: "Open", page } } }) });
      await open({ start: start() });
      await show();
      await panel().findByText(`It could not be made anew: ${message}`);
      const button = panel().queryByRole("button", { name: "Open Settings" });
      expect(Boolean(button)).toBe(offered);
      // Beside "Prepare it again", in one row.
      if (button) expect(button.parentElement).toBe(panel().getByRole("button", { name: "Prepare it again" }).parentElement);
      if (button) fireEvent.click(button);
      await act(async () => { await new Promise((done) => setTimeout(done, 20)); });
      expect(take.mock.calls).toEqual(asked);
    });
    it("gives no reason after a cancelled one, only the way to make it by hand", async () => {
      drawn();
      native.prepareAbilityObject.mockRejectedValue({ kind: "cancelled", message: "Operation cancelled" });
      await open({ start: start() });
      await show();
      expect(await panel().findByRole("button", { name: "Prepare it again" })).toBeInTheDocument();
      expect(panel().queryByText(/could not be made anew/)).toBeNull();
    });
    it("stays in the view where that fails, without a failed operation, and can be made anew by hand", async () => {
      drawn();
      native.prepareAbilityObject.mockRejectedValueOnce({ kind: "validation", message: "No Blender" });
      const failed = vi.fn();
      operate = vi.fn(async (_label: string, op: () => Promise<unknown>) => { try { return await op(); } catch (error) { failed(error); return undefined; } });
      await open({ start: start() });
      await show();
      const again = await panel().findByRole("button", { name: "Prepare it again" });
      expect(panel().getByText(`${LINE} ${OLD} The game gets every triangle.`)).toBeInTheDocument();
      expect(failed).not.toHaveBeenCalled();
      expect(panel().getByText("It could not be made anew: No Blender")).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Dagger, replaced" })).toBeInTheDocument();
      expect(screen.getByTestId("object-scene")).toHaveTextContent("yours");
      await act(async () => {});
      expect(native.prepareAbilityObject).toHaveBeenCalledTimes(1);
      // Asked for by hand it says why, and the object is still prepared.
      native.prepareAbilityObject.mockRejectedValueOnce({ kind: "validation", message: "No Blender" });
      fireEvent.click(again);
      await waitFor(() => expect(failed).toHaveBeenCalledTimes(1));
      expect(await panel().findByRole("button", { name: "Prepare it again" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Dagger, replaced" })).toBeInTheDocument();
      older = false;
      fireEvent.click(panel().getByRole("button", { name: "Prepare it again" }));
      await waitFor(() => expect(panel().queryByRole("button", { name: "Prepare it again" })).toBeNull());
      expect(native.prepareAbilityObject).toHaveBeenCalledTimes(3);
    });
  });

  it("asks for no other file, and says nothing of an earlier preparation, while the file of a shown object is gone", async () => {
    let there = true;
    native.filesGone.mockImplementation(async (paths: string[]) => paths.map(() => !there));
    await open();
    fireEvent.click(await screen.findByRole("button", { name: "Choose file…" }));
    expect(await panel().findByText(/^Prepared: 1 mesh/)).toBeInTheDocument();
    there = false;
    native.abilityObjectFit.mockImplementation(async (_p, target, source) => { if (source && !there) throw { message: OBJECT_NOT_PREPARED }; return fitAnswer(target, [daggerPacket()], source ? wandPacket() : null); });
    fireEvent.focus(window);
    expect(await panel().findByText(/^Your file is not where it was/)).toBeInTheDocument();
    expect(panel().queryByText(/^Prepared:/)).toBeNull();
    // A change of the fit asks for the view again: your object is not in it now.
    fireEvent.click(panel().getByRole("button", { name: /Roll 90°/ }));
    expect(await screen.findByText("Yours is not shown: its file was not found.")).toBeInTheDocument();
    expect(screen.queryByText(/Choose a file to see yours/)).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Yours" }));
    expect(screen.getByText("Yours is not shown: its file was not found.")).toBeInTheDocument();
    there = true;
    fireEvent.focus(window);
    expect(await panel().findByText(/^Prepared: 1 mesh/)).toBeInTheDocument();
  });

  /** As the engine answers: a file that is not there has nothing prepared to draw. */
  const engine = (is: () => boolean) => native.abilityObjectFit.mockImplementation(async (_p, target, source) => {
    if (source && !is()) throw { kind: "validation", message: `Integrity check failed: ${OBJECT_NOT_PREPARED}` };
    return fitAnswer(target, [daggerPacket()], source ? wandPacket() : null);
  });
  it("shows an object first shown while its file was gone by itself once the file is back, as if it had never been gone", async () => {
    let there = false;
    native.filesGone.mockImplementation(async (paths: string[]) => paths.map(() => !there));
    engine(() => there);
    const list = await open({ start: withRows([{ target: DAGGER, enabled: true, source: "C:\\art\\gone.glb", fit: {} }]) });
    await list.findByRole("button", { name: "Dagger, file not found" });
    fireEvent.click(screen.getByRole("button", { name: "Show this object" }));
    expect(await screen.findByTestId("object-scene")).toHaveTextContent("game only");
    expect(screen.getByText("Yours is not shown: its file was not found.")).toBeInTheDocument();
    there = true;
    fireEvent.focus(window);
    await waitFor(() => expect(screen.getByTestId("object-scene")).toHaveTextContent("yours"));
    expect(screen.getByText("Both: your object solid, the game's faint, with dashed edges.")).toBeInTheDocument();
    expect(panel().queryByText(/^Your file is not prepared yet/)).toBeNull();
    expect(panel().queryByRole("button", { name: "Prepare it again" })).toBeNull();
    expect(native.prepareAbilityObject).not.toHaveBeenCalled();
    expect(order).not.toContain("write");
  });

  it("asks again also where the view was asked for before the page knew that the file is gone", async () => {
    // The file goes after the page asked, before the object is shown.
    let there = false, asked = false;
    native.filesGone.mockImplementation(async (paths: string[]) => paths.map(() => asked && !there));
    engine(() => there);
    await open({ start: withRows([{ target: DAGGER, enabled: true, source: "C:\\art\\gone.glb", fit: {} }]) });
    fireEvent.click(await screen.findByRole("button", { name: "Show this object" }));
    expect(await panel().findByRole("button", { name: "Prepare it again" })).toBeInTheDocument();
    asked = true;
    fireEvent.focus(window);
    expect(await panel().findByText(/^Your file is not where it was/)).toBeInTheDocument();
    there = true;
    fireEvent.focus(window);
    await waitFor(() => expect(screen.getByTestId("object-scene")).toHaveTextContent("yours"));
    expect(panel().queryByRole("button", { name: "Prepare it again" })).toBeNull();
  });

  it("no longer draws an object of yours whose file goes while it is shown, says so, and draws it again when the file is back", async () => {
    let there = true;
    native.filesGone.mockImplementation(async (paths: string[]) => paths.map(() => !there));
    engine(() => there);
    await open({ start: withRows([{ target: DAGGER, enabled: true, source: "C:\\art\\wand.glb", fit: {} }]) });
    fireEvent.click(await screen.findByRole("button", { name: "Show this object" }));
    expect(await screen.findByTestId("object-scene")).toHaveTextContent("yours");
    there = false;
    fireEvent.focus(window);
    // Over the view, where it is in sight, in both ways to look; the line under it says only what is drawn.
    const note = () => document.querySelector(".objects-view > .studio-view-note");
    await waitFor(() => expect(note()).toHaveTextContent("Yours is not shown: its file was not found."));
    expect(note()!.nextElementSibling).toHaveClass("studio-view-stage");
    expect(screen.getByText("The game's object, faint, with dashed edges.")).toBeInTheDocument();
    expect(screen.getByTestId("object-scene")).toHaveTextContent("game only");
    fireEvent.click(screen.getByRole("button", { name: "Yours" }));
    expect(note()).toHaveTextContent("Yours is not shown: its file was not found.");
    fireEvent.click(screen.getByRole("button", { name: "The game's" }));
    expect(note()).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Yours" }));
    there = true;
    fireEvent.focus(window);
    expect(await screen.findByText("Your object alone, fitted as it will be built.")).toBeInTheDocument();
    expect(note()).toBeNull();
    expect(screen.getByTestId("object-scene")).toHaveTextContent("yours");
    await act(async () => {});
    expect(panel().queryByRole("button", { name: "Prepare it again" })).toBeNull();
  });

  it("notices a file saved again in its place on coming back, says one thing about it, and asks for nothing while it is as it was", async () => {
    let time = 1, prepared = 1;
    native.fileStamps.mockImplementation(async (paths: string[]) => paths.map(() => ({ len: 10, modified_ms: time })));
    native.abilityObjectFit.mockImplementation(async (_p, target, source) => {
      if (source && time !== prepared) throw { kind: "validation", message: `Integrity check failed: ${OBJECT_NOT_PREPARED}` };
      return fitAnswer(target, [daggerPacket()], source ? wandPacket() : null);
    });
    native.prepareAbilityObject.mockImplementation(async (_p, target, source) => { prepared = time; return { target, source, root: "x", prepared: { counts: { meshes: 1, vertices: 24, triangles: 12 * time, materials: 1 }, warnings: [] } }; });
    const back = async () => { fireEvent.focus(window); await act(async () => { for (let i = 0; i < 8; i++) await Promise.resolve(); }); };
    await open();
    fireEvent.click(await screen.findByRole("button", { name: "Choose file…" }));
    expect(await panel().findByText(/^Prepared: 1 mesh, 12 triangles/)).toBeInTheDocument();
    await waitFor(() => expect(screen.getByTestId("object-scene")).toHaveTextContent("yours"));
    const asked = native.abilityObjectFit.mock.calls.length;
    await back(); await back();
    expect(native.abilityObjectFit).toHaveBeenCalledTimes(asked);
    expect(native.fileStamps.mock.calls.at(-1)).toEqual([["C:\\art\\my_wand.blend"], "prop"]);
    time = 2;
    await back();
    expect(await panel().findByRole("button", { name: "Prepare it again" })).toBeInTheDocument();
    expect(screen.getByTestId("object-scene")).toHaveTextContent("game only");
    // The row, the head of the details and the box say it: a build stops there.
    expect(screen.getByRole("button", { name: "Dagger, prepare again" }).querySelector(".objects-badge.attention")).toHaveTextContent("Prepare again");
    expect(screen.getByRole("complementary", { name: "Object details" }).querySelector(".objects-panel-head .objects-badge.attention")).toHaveTextContent("Prepare again");
    expect(screen.getByRole("tab", { name: /^Objects/ })).toHaveClass("attention");
    expect(screen.getByRole("tab", { name: /^Objects/ })).toHaveAttribute("title", "Prepare again");
    // One thing is said, not the numbers of the file as it was, nor that no file is chosen.
    expect(panel().queryByText(/^Prepared:/)).toBeNull();
    expect(screen.getByText("Yours is not shown: its file is not prepared yet, or it changed.")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Yours" }));
    expect(screen.getByText("Yours is not shown: its file is not prepared yet, or it changed.")).toBeInTheDocument();
    expect(screen.queryByText(/Choose a file to see yours|choose one to see yours/)).toBeNull();
    fireEvent.click(panel().getByRole("button", { name: "Prepare it again" }));
    expect(await panel().findByText(/^Prepared: 1 mesh, 24 triangles/)).toBeInTheDocument();
    await waitFor(() => expect(screen.getByTestId("object-scene")).toHaveTextContent("yours"));
    expect(screen.getByRole("button", { name: "Dagger, replaced" })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: /^Objects/ })).toHaveClass("changed");
    // Saved again with the same contents: asked once, and it stays as it is.
    time = 3; prepared = 3;
    const before = native.abilityObjectFit.mock.calls.length;
    await back(); await back();
    expect(native.abilityObjectFit).toHaveBeenCalledTimes(before + 1);
    expect(screen.getByTestId("object-scene")).toHaveTextContent("yours");
  });

  /** As the app answers for a model one of whose own files may be missing: the reason stands in the details, alone; words before it change nothing. */
  const LOST = "D:\\models\\a folder with a long name\\textures\\wand_handle_with_a_long_name.png";
  const sideFile = (lost: () => string, time: () => number | null, before = "") => {
    native.filesGone.mockImplementation(async (paths: string[]) => paths.map((path) => path === lost()));
    native.fileStamps.mockImplementation(async (paths: string[]) => paths.map(() => (time() === null ? null : { len: 10, modified_ms: time() })));
    native.abilityObjectFit.mockImplementation(async (_p, target, source) => {
      if (source && lost()) throw { kind: "validation", message: OBJECT_NOT_PREPARED, details: `${before}${OBJECT_MODEL_FILE_GONE}: ${lost()}` };
      return fitAnswer(target, [daggerPacket()], source ? wandPacket() : null);
    });
  };
  it.each([
    ["a picture of a Blender file", "C:\\art\\wand.blend", 1, ""],
    ["a file a glTF names", "C:\\art\\wand.gltf", null, "Integrity check failed: "],
  ])("names the missing file of the object's model, offers no preparation, and returns by itself once it is back: %s", async (_name, source, timeWithout, before) => {
    let lost = LOST;
    sideFile(() => lost, () => (lost ? timeWithout : 1), before);
    await open({ start: withRows([{ target: DAGGER, enabled: true, source, fit: {} }]) });
    fireEvent.click(await screen.findByRole("button", { name: "Show this object" }));
    const line = await screen.findByText("Yours is not shown: a file of its model is missing: wand_handle_with_a_long_name.png");
    expect(line).toHaveAttribute("title", LOST);
    expect(panel().getByText("A file that your object’s model uses is missing:", { exact: false })).toHaveTextContent(/click Change file…/);
    expect(panel().getByText("wand_handle_with_a_long_name.png")).toHaveAttribute("title", LOST);
    expect(panel().queryByRole("button", { name: "Prepare it again" })).toBeNull();
    expect(screen.queryByText(/not prepared yet/)).toBeNull();
    expect(screen.getByRole("button", { name: "Dagger, file not found" })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: /^Objects/ })).toHaveAttribute("title", "File not found");
    // Still missing: the view is not asked for again.
    const asked = native.abilityObjectFit.mock.calls.length;
    fireEvent.focus(window);
    await act(async () => { for (let i = 0; i < 8; i++) await Promise.resolve(); });
    expect(native.abilityObjectFit).toHaveBeenCalledTimes(asked);
    lost = "";
    fireEvent.focus(window);
    await waitFor(() => expect(screen.getByTestId("object-scene")).toHaveTextContent("yours"));
    expect(screen.queryByText(/is missing/)).toBeNull();
    expect(screen.getByRole("button", { name: "Dagger, replaced" })).toBeInTheDocument();
  });

  it("still reports a glTF that could not be prepared for another reason", async () => {
    const failed = vi.fn();
    dialog.openFor.mockResolvedValue("C:\\art\\wand.gltf");
    native.prepareAbilityObject.mockRejectedValueOnce({ kind: "validation", message: "The object's file could not be prepared", details: "" });
    await open();
    native.abilityObjectFit.mockImplementation(async (_p, target, source) => { if (source) throw { kind: "validation", message: OBJECT_NOT_PREPARED, details: OBJECT_NOT_PREPARED }; return fitAnswer(target, [daggerPacket()], null); });
    operate.mockImplementationOnce(async (_l: string, op: () => Promise<unknown>) => { try { return await op(); } catch (error) { failed(error); return undefined; } });
    fireEvent.click(await screen.findByRole("button", { name: "Choose file…" }));
    expect(await panel().findByRole("button", { name: "Prepare it again" })).toBeInTheDocument();
    expect(failed).toHaveBeenCalledTimes(1);
  });

  it("names the missing file of a chosen glTF that could not be prepared, and offers no second try", async () => {
    const failed = vi.fn();
    let lost = LOST;
    sideFile(() => lost, () => (lost ? null : 1));
    dialog.openFor.mockResolvedValue("C:\\art\\wand.gltf");
    native.prepareAbilityObject.mockRejectedValue({ kind: "validation", message: "The object's file could not be prepared", details: "" });
    operate.mockImplementationOnce(async (_l: string, op: () => Promise<unknown>) => { try { return await op(); } catch (error) { failed(error); return undefined; } });
    await open();
    fireEvent.click(await screen.findByRole("button", { name: "Choose file…" }));
    expect(await panel().findByText("wand_handle_with_a_long_name.png")).toHaveAttribute("title", LOST);
    expect(panel().queryByRole("button", { name: "Prepare it again" })).toBeNull();
    // The details say it: it is no failed operation as well. Any other cause is one.
    expect(failed).not.toHaveBeenCalled();
    lost = "";
    fireEvent.focus(window);
    await waitFor(() => expect(screen.queryByText(/is missing/)).toBeNull());
  });

  it("notices a file a glTF names that goes while the object is shown", async () => {
    let lost = "";
    sideFile(() => lost, () => (lost ? null : 1));
    await open({ start: withRows([{ target: DAGGER, enabled: true, source: "C:\\art\\wand.gltf", fit: {} }]) });
    fireEvent.click(await screen.findByRole("button", { name: "Show this object" }));
    await waitFor(() => expect(screen.getByTestId("object-scene")).toHaveTextContent("yours"));
    lost = LOST;
    fireEvent.focus(window);
    expect(await screen.findByText(/^Yours is not shown: a file of its model is missing/)).toBeInTheDocument();
    expect(screen.getByTestId("object-scene")).toHaveTextContent("game only");
  });

  describe("what the app says of the saved objects before one is shown", () => {
    const WAND = "C:\\art\\wand.gltf";
    const start = () => withRows([{ target: DAGGER, enabled: true, source: WAND, fit: {} }]);
    const says = (state: () => object) => native.rowStates.mockImplementation(async () => ({ objects: [{ index: 0, target: DAGGER, source: WAND, ...state() }], clips: [] }));
    const box = () => screen.getByRole("tab", { name: /^Objects/ });
    const settle = () => act(async () => { for (let i = 0; i < 8; i++) await Promise.resolve(); });

    it("marks the box when the page opens, then the row and the details, and takes the mark away when the window is back", async () => {
      let state: object = { state: "again" };
      says(() => state);
      render(<Harness start={start()} />);
      await waitFor(() => expect(box()).toHaveAttribute("title", "Prepare again"));
      expect(native.rowStates).toHaveBeenCalledTimes(1);
      fireEvent.click(box());
      expect(await screen.findByRole("button", { name: "Dagger, prepare again" })).toBeInTheDocument();
      expect(panel().getByRole("button", { name: "Prepare it again" })).toBeInTheDocument();
      expect(native.abilityObjectFit).not.toHaveBeenCalled();
      expect(native.rowStates).toHaveBeenCalledTimes(1);
      state = { state: "fine" };
      fireEvent.focus(window);
      expect(await screen.findByRole("button", { name: "Dagger, replaced" })).toBeInTheDocument();
      expect(box()).toHaveClass("changed");
      expect(native.rowStates).toHaveBeenCalledTimes(2);
    });

    it("names a missing file of the model, and leaves the object's own missing file to the other question", async () => {
      let state: object = { state: "missing", file: LOST };
      says(() => state);
      await open({ start: start() });
      expect(await panel().findByText("wand_handle_with_a_long_name.png")).toHaveAttribute("title", LOST);
      expect(screen.getByRole("button", { name: "Dagger, file not found" })).toBeInTheDocument();
      // Nothing is missing any more, but a file that is only online was not read.
      state = { state: "unread" };
      fireEvent.focus(window);
      expect(await screen.findByRole("button", { name: "Dagger, replaced" })).toBeInTheDocument();
      state = { state: "missing", file: "c:/art/WAND.gltf" };
      fireEvent.focus(window);
      await settle();
      expect(screen.getByRole("button", { name: "Dagger, replaced" })).toBeInTheDocument();
    });

    it("marks nothing for a row whose file was not read", async () => {
      says(() => ({ state: "unread" }));
      await open({ start: start() });
      await settle();
      expect(screen.getByRole("button", { name: "Dagger, replaced" })).toBeInTheDocument();
      expect(box()).toHaveClass("changed");
    });

    it("says why an object is refused where preparing it again would not help, until a preparation or a newer answer says otherwise", async () => {
      let state: object = { state: "refused", reason: "No." };
      says(() => state);
      render(<Harness start={start()} />);
      await waitFor(() => expect(box()).toHaveAttribute("title", "Needs attention"));
      expect(box()).toHaveClass("attention");
      const bar = document.querySelector(".studio-action-bar")!;
      expect(bar).toHaveClass("attention");
      expect(bar).toHaveTextContent("1 active change");
      expect(bar).toHaveTextContent("Look at what is marked in Objects (Needs attention).");
      fireEvent.click(box());
      expect(await screen.findByRole("button", { name: "Dagger, needs attention" })).toHaveAttribute("title", "No.");
      const badge = screen.getByRole("complementary", { name: "Object details" }).querySelector(".objects-panel-head .objects-badge.attention");
      expect(badge).toHaveTextContent("Needs attention");
      expect(badge).toHaveAttribute("title", "No.");
      expect(panel().getByText("No.")).toBeInTheDocument();
      expect(panel().queryByRole("button", { name: "Prepare it again" })).toBeNull();
      state = { state: "again" };
      fireEvent.focus(window);
      expect(await screen.findByRole("button", { name: "Dagger, prepare again" })).not.toHaveAttribute("title");
      expect(panel().queryByText("No.")).toBeNull();
      state = { state: "refused", reason: "No." };
      fireEvent.focus(window);
      await screen.findByRole("button", { name: "Dagger, needs attention" });
      fireEvent.click(panel().getByRole("button", { name: "Change file…" }));
      expect(await screen.findByRole("button", { name: "Dagger, replaced" })).toBeInTheDocument();
    });

    it("the box names a missing file before a refusal, and a refusal before an object to prepare again", async () => {
      const other = "models/abilities/other_model.vmdl", third = "models/abilities/third_model.vmdl";
      const rows = [DAGGER, other, third].map((target) => ({ target, enabled: true, source: WAND, fit: {} }));
      let states: object[] = [{ state: "again" }, { state: "refused", reason: "No." }, { state: "missing", file: LOST }];
      native.rowStates.mockImplementation(async () => ({ objects: rows.map((row, index) => ({ index, target: row.target, source: WAND, ...states[index] })), clips: [] }));
      render(<Harness start={withRows(rows)} />);
      await waitFor(() => expect(box()).toHaveAttribute("title", "File not found"));
      states = [{ state: "again" }, { state: "refused", reason: "No." }, { state: "fine" }];
      fireEvent.focus(window);
      await waitFor(() => expect(box()).toHaveAttribute("title", "Needs attention"));
    });

    it("asks nothing without a saved object, and marks nothing when the question fails", async () => {
      await open();
      await settle();
      expect(native.rowStates).not.toHaveBeenCalled();
      cleanup();
      await open({ start: start() });
      await settle();
      expect(native.rowStates).toHaveBeenCalledTimes(1);
      expect(screen.getByRole("button", { name: "Dagger, replaced" })).toBeInTheDocument();
    });

    it("keeps what a preparation said against an answer that was asked for before it ended, and marks nothing while it runs", async () => {
      const answers: ((state: string) => void)[] = [];
      native.rowStates.mockImplementation(() => new Promise((resolve) => answers.push((state) => resolve({ objects: [{ index: 0, target: DAGGER, source: WAND, state }], clips: [] }))));
      let prepared = () => {};
      native.prepareAbilityObject.mockImplementation((_p, target, source) => new Promise((resolve) => { prepared = () => resolve({ target, source, root: "x", prepared: { counts: { meshes: 1, vertices: 24, triangles: 12, materials: 1 }, warnings: [] } }); }));
      await open({ start: start() });
      await settle();
      await act(async () => { answers[0]("again"); });
      fireEvent.click(await panel().findByRole("button", { name: "Prepare it again" }));
      fireEvent.focus(window);
      await settle();
      await act(async () => { answers[1]("fine"); });
      expect(screen.getByRole("button", { name: "Dagger, prepare again" })).toBeInTheDocument();
      fireEvent.focus(window);
      await settle();
      await act(async () => { prepared(); });
      expect(await screen.findByRole("button", { name: "Dagger, replaced" })).toBeInTheDocument();
      await act(async () => { answers[2]("again"); });
      expect(screen.getByRole("button", { name: "Dagger, replaced" })).toBeInTheDocument();
    });

    it("draws yours once its missing file is back while another tab was shown", async () => {
      let lost = LOST;
      sideFile(() => lost, () => (lost ? null : 1));
      says(() => (lost ? { state: "missing", file: lost } : { state: "fine" }));
      await open({ start: start() });
      fireEvent.click(await screen.findByRole("button", { name: "Show this object" }));
      expect(await screen.findByText(/^Yours is not shown: a file of its model is missing/)).toBeInTheDocument();
      fireEvent.click(screen.getByRole("tab", { name: /Icons/ }));
      lost = "";
      fireEvent.focus(window);
      await waitFor(() => expect(box()).toHaveClass("changed"));
      fireEvent.click(box());
      await waitFor(() => expect(screen.getByTestId("object-scene")).toHaveTextContent("yours"));
    });
  });

  it("notices it also when another object is chosen in between, or another tab", async () => {
    let time = 1;
    native.fileStamps.mockImplementation(async (paths: string[]) => paths.map(() => ({ len: 10, modified_ms: time })));
    native.abilityObjectFit.mockImplementation(async (_p, target, source) => {
      if (source && time !== 1) throw { kind: "validation", message: `Integrity check failed: ${OBJECT_NOT_PREPARED}` };
      return fitAnswer(target, [daggerPacket()], source ? wandPacket() : null);
    });
    const list = await open({ start: withRows([{ target: DAGGER, enabled: true, source: "C:\\art\\wand.glb", fit: {} }]) });
    fireEvent.click(await screen.findByRole("button", { name: "Show this object" }));
    await waitFor(() => expect(screen.getByTestId("object-scene")).toHaveTextContent("yours"));
    fireEvent.click(list.getByRole("button", { name: "Triangle" }));
    time = 2;
    fireEvent.click(list.getByRole("button", { name: "Dagger, replaced" }));
    expect(await panel().findByRole("button", { name: "Prepare it again" })).toBeInTheDocument();
    time = 1;
    fireEvent.click(screen.getByRole("tab", { name: /Icons/ }));
    fireEvent.click(screen.getByRole("tab", { name: /^Objects/ }));
    await waitFor(() => expect(panel().queryByRole("button", { name: "Prepare it again" })).toBeNull());
    expect(screen.getByTestId("object-scene")).toHaveTextContent("yours");
  });

  it("loads the view by itself with Load 3D previews automatically", async () => {
    await open({ auto: true });
    expect(await screen.findByTestId("object-scene")).toHaveTextContent("game only");
    expect(native.abilityObjectFit).toHaveBeenCalledTimes(1);
  });

  it("makes a slider drag one undo step and asks for the newest fit only", async () => {
    await open({ start: withRows([{ target: DAGGER, enabled: true, source: "C:\\art\\wand.fbx", fit: {} }]) });
    fireEvent.click(await screen.findByRole("button", { name: "Show this object" }));
    await screen.findByTestId("object-scene");
    expect(native.abilityObjectFit).toHaveBeenCalledTimes(1);
    const releases: (() => void)[] = [];
    native.abilityObjectFit.mockImplementation((_p, target, source, fit) => new Promise((resolve) => releases.push(() => resolve(fitAnswer(target, [daggerPacket()], source ? wandPacket(fit.scale ?? 1) : null, fit)))));
    const slider = panel().getByRole("slider", { name: "Adjust size" });
    fireEvent.pointerDown(slider);
    fireEvent.change(slider, { target: { value: "120" } });
    fireEvent.change(slider, { target: { value: "150" } });
    fireEvent.change(slider, { target: { value: "180" } });
    fireEvent.pointerUp(slider);
    expect(rows()![0].fit).toEqual({ scale: 1.8 });
    await act(async () => {});
    // One running (120%), the newest (180%) waiting; 150% was never asked.
    expect(native.abilityObjectFit.mock.calls.slice(1).map(fitOf)).toEqual([{ scale: 1.2 }]);
    await act(async () => { releases[0](); });
    await waitFor(() => expect(native.abilityObjectFit.mock.calls.slice(1).map(fitOf)).toEqual([{ scale: 1.2 }, { scale: 1.8 }]));
    act(() => controls().undo());
    expect(rows()![0].fit).toEqual({});
    expect(controls().canUndo).toBe(false);
  });

  it("turns, resizes and resets the fit, saving the default as {}", async () => {
    await open({ start: withRows([{ target: DAGGER, enabled: true, source: "a.fbx", fit: {} }]) });
    fireEvent.click(await panel().findByRole("button", { name: /Roll 90°/ }));
    fireEvent.click(panel().getByRole("button", { name: /Tip up 90°/ }));
    expect(rows()![0].fit).toEqual({ turns: { roll: 1, tip: 1 } });
    fireEvent.click(panel().getByRole("button", { name: "Keep my size" }));
    fireEvent.change(panel().getByRole("spinbutton", { name: "Adjust size percent" }), { target: { value: "1500" } });
    expect(rows()![0].fit).toEqual({ size: "keep", scale: 15, turns: { roll: 1, tip: 1 } });
    fireEvent.click(panel().getByRole("button", { name: "Reset turns" }));
    fireEvent.click(panel().getByRole("button", { name: "Match the game's object" }));
    fireEvent.change(panel().getByRole("spinbutton", { name: "Adjust size percent" }), { target: { value: "100" } });
    expect(rows()![0].fit).toEqual({});
  });

  it("never remounts the view for another object, a fit, the list filter, the view mode or another tab", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...kelvinObjects(), hero_path: haze.original_model }));
    const list = await open({ auto: true, start: withRows([{ target: "models/abilities/kelvin_fx_bomb_model.vmdl", enabled: true, source: "a.fbx", fit: {} }]) });
    await screen.findByTestId("object-scene");
    fireEvent.click(list.getByRole("button", { name: "Ice projectile" }));
    await waitFor(() => expect(native.abilityObjectFit).toHaveBeenCalledTimes(2));
    fireEvent.click(list.getByRole("button", { name: "Ice dome, not offered yet" }));
    fireEvent.click(list.getByRole("button", { name: "Bomb, replaced" }));
    fireEvent.click(panel().getByRole("button", { name: /Turn round 90°/ }));
    fireEvent.click(list.getByRole("button", { name: "Replaced" }));
    fireEvent.click(list.getByRole("button", { name: "All" }));
    fireEvent.click(screen.getByRole("button", { name: "The game's" }));
    expect(screen.getByTestId("object-scene")).toHaveTextContent("game");
    fireEvent.click(screen.getByRole("tab", { name: /Items/ }));
    fireEvent.click(screen.getByRole("tab", { name: /^Objects/ }));
    await act(async () => {});
    expect(scene.mounts).toBe(1);
  });

  it("counts the rows in the page header and the tab, and pauses and resumes them with the other extras", async () => {
    await open({ start: withRows([{ target: DAGGER, enabled: true, source: "a.fbx", fit: {} }]) });
    expect(screen.getByText("1 change")).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: /^Objects/ }).querySelector(".studio-place-value[title='Contains replacements']")).not.toBeNull();
    expect(screen.getByText("1 replaced")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Pause all extras" }));
    expect(rows()).toEqual([{ target: DAGGER, enabled: false, source: "a.fbx", fit: {} }]);
    expect(await screen.findByRole("button", { name: "Dagger, paused" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Resume all extras" }));
    expect(rows()![0].enabled).toBe(true);
  });

  it("asks before removing every replacement, and removes the key with the last row", async () => {
    await open({ start: withRows([{ target: DAGGER, enabled: true, source: "a.fbx", fit: {} }]) });
    fireEvent.click(screen.getByRole("button", { name: "Remove all replacements…" }));
    expect(rows()).toHaveLength(1);
    fireEvent.click(screen.getByRole("button", { name: "Remove all" }));
    expect("ability_objects" in saved().customization).toBe(false);
    expect(screen.getByText("Nothing replaced")).toBeInTheDocument();
  });

  it("says what material the game draws an object in", async () => {
    await open();
    expect(await panel().findByText(/The game draws this object in a material of its own \(gray metal\)\./)).toBeInTheDocument();
    expect(panel().getByText(/Your object's shape shows in game; its colors and images do not\./)).toBeInTheDocument();
    expect(panel().getByText(/Also used by: Mina and Vyper\./)).toBeInTheDocument();
    expect(panel().queryByText(OWN_COLORS_SHOW)).toBeNull();
  });

  it("says a material the game does not override shows in game", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...kelvinObjects(), hero_path: haze.original_model }));
    await open();
    expect(await panel().findByText(OWN_COLORS_SHOW)).toBeInTheDocument();
    expect(panel().queryByText(/a material of its own/)).toBeNull();
  });

  it("changes nothing for the objects offered today: no kind line, no collision, no Stands on, the same kept items", async () => {
    await open({ start: withRows([{ target: DAGGER, enabled: true, source: "C:\\art\\wand.fbx", fit: {} }]) });
    const list = within(screen.getByRole("region", { name: "Objects" }));
    expect(await list.findByRole("button", { name: "Dagger, replaced" })).toHaveTextContent("Simple object");
    fireEvent.click(screen.getByRole("button", { name: "Show this object" }));
    expect(await screen.findByTestId("object-scene")).toHaveTextContent("yours");
    expect(scene.last?.collision).toBe(false);
    expect(screen.queryByRole("button", { name: "Collision shown" })).toBeNull();
    expect(screen.queryByText(COLLISION_NOTE)).toBeNull();
    expect(panel().queryByText("Stands on")).toBeNull();
    expect(panel().getAllByRole("listitem").map((li) => li.textContent)).toEqual(FIRST_KIND_KEPT);
    expect(panel().queryByText(/the game's collision/)).toBeNull();
    // The fit the page saves for them never carries the new key.
    fireEvent.click(panel().getByRole("button", { name: /Turn round 90°/ }));
    expect(rows()![0].fit).toEqual({ turns: { turn: 1 } });
  });

  it("offers an effect-drawn object with one bone with its kind line, offers body groups, closes what cannot be built, and lists what a hero now offers", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...greyTalonObjects(), hero_path: haze.original_model }));
    const list = await open();
    const arrow = await list.findByRole("button", { name: "Arrow" });
    expect(arrow).toHaveTextContent("An object an effect draws, with one bone");
    // Offered since the game's own animation blocks are kept on graph-played objects.
    expect(list.getByRole("button", { name: "Owl" })).toHaveTextContent(OWL_KIND.label);
    expect(list.queryByText(FOLDERS_REASON)).toBeNull();
    cleanup();
    forgetObjects();
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...solomonObjects(), hero_path: haze.original_model }));
    const solomon = await open();
    expect(await solomon.findByRole("button", { name: "Chesspiece rook" })).toHaveTextContent("An object an effect draws, with collision, attachment points, hit areas and several materials");
    expect(solomon.getByRole("button", { name: "Knightshield" })).toHaveTextContent("An object an effect draws, with several materials");
    expect(solomon.getByRole("button", { name: "Tile" })).toHaveTextContent("An object an effect draws, with several materials and body groups");
    expect(solomon.getByRole("button", { name: "Rook crown" })).toHaveTextContent("An object an effect draws, with one bone and body groups");
    // Offered since the game's own break pieces and the order of its game data are written back.
    expect(solomon.getByRole("button", { name: "Chesspiece bishop" })).toHaveTextContent(BISHOP_KIND.label);
    expect(solomon.getByRole("button", { name: "Queen" })).toHaveTextContent(BISHOP_KIND.label);
    expect(solomon.getByRole("button", { name: "Rabbit" })).toHaveTextContent("Animated object · 49 moving parts");
    expect(solomon.queryByText(BREAK_PIECES_REASON)).toBeNull();
    expect(solomon.getByRole("button", { name: "Hand" })).toHaveTextContent("Animated object · 23 moving parts");
    // Every listed object can be replaced: the line names no smaller count.
    expect(solomon.getByText(/9 objects belong to Haze's abilities\./)).toBeInTheDocument();
    expect(solomon.queryByText(/can be replaced so far/)).toBeNull();
  });

  it("lists the game's own break pieces under what stays the game's, and none of the written file details", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...solomonObjects(), hero_path: haze.original_model }));
    const list = await open();
    fireEvent.click(await list.findByRole("button", { name: "Chesspiece bishop" }));
    const kept = panel().getAllByRole("listitem").map((li) => li.textContent);
    expect(kept).toEqual([...BISHOP_KIND.kept, FIRST_KIND_KEPT[1]]);
    expect(kept).toContain(KEPT_BREAK_PIECES);
    fireEvent.click(list.getByRole("button", { name: "Rabbit" }));
    for (const line of FILE_DETAIL_LINES) expect(screen.queryByText(line)).toBeNull();
  });

  it("lists a part kept as the game's own under what stays the game's, and none of the written file details", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...mcginnisTurretObjects(), hero_path: haze.original_model }));
    const list = await open();
    fireEvent.click(await list.findByRole("button", { name: "Turret" }));
    const kept = panel().getAllByRole("listitem").map((li) => li.textContent);
    expect(kept).toEqual([...TURRET_KIND.kept, FIRST_KIND_KEPT[1]]);
    expect(kept).toContain(KEPT_RANGE_MARKERS);
    expect(kept).toContain(KEPT_BODY_GROUP_PARTS);
    for (const line of FILE_DETAIL_LINES) expect(screen.queryByText(line)).toBeNull();
  });

  it("offers the door, the ground impact and the hand with the engine's kind line and kept items, and no control of their own", async () => {
    const inputs = () => ["button", "combobox", "checkbox", "slider", "spinbutton", "radio"].flatMap((role) => panel().queryAllByRole(role).map((c) => `${role}:${c.getAttribute("aria-label") ?? c.textContent}`));
    const all = { ...mcginnisTurretObjects(), hero_path: haze.original_model };
    all.rows = [...all.rows, ...doormanObjects().rows, ...abramsObjects().rows, ...gravesHandObjects().rows];
    native.abilityObjectCatalog.mockImplementation(async () => all);
    const list = await open();
    // An object of a kind offered before: its controls are what the new kinds may show.
    fireEvent.click(await list.findByRole("button", { name: "Turret" }));
    const before = inputs();
    const kept = () => panel().getAllByRole("listitem").map((li) => li.textContent);
    // The door: its leaves replaced, the frame and the portal surface the game's own.
    const door = list.getByRole("button", { name: "Door" });
    expect(door).toHaveTextContent(DOOR_KIND.label);
    fireEvent.click(door);
    expect(kept()).toEqual([...DOOR_KIND.kept, FIRST_KIND_KEPT[1]]);
    expect(kept()).toEqual(expect.arrayContaining([KEPT_DOOR_FRAME, KEPT_DOOR_PORTAL, KEPT_BODY_GROUP_PARTS]));
    // The green and red placement looks draw it in the game's materials: a quiet note, not a warning.
    expect(panel().queryByText(GAME_LOOK_ALWAYS)).toBeNull();
    expect(panel().getByText(GAME_LOOK_SOMETIMES)).toHaveClass("objects-note");
    // No file chosen yet: no "Replace" choice either.
    expect(inputs()).toEqual(before);
    // The ground impact: each state shows your object, the second one's other pieces the game's own.
    const ground = list.getByRole("button", { name: "Ground impact" });
    expect(ground).toHaveTextContent(GROUND_IMPACT_KIND.label);
    fireEvent.click(ground);
    expect(kept()).toEqual([FIRST_KIND_KEPT[0], ...GROUND_IMPACT_KIND.kept, FIRST_KIND_KEPT[1]]);
    expect(kept()).toContain(KEPT_PIECES);
    expect(kept()).not.toContain(KEPT_BODY_GROUP_PARTS);
    expect(inputs()).toEqual(before);
    // The hand: nothing beyond its kinds offered before (its bone constraints are file detail).
    const hand = list.getByRole("button", { name: "Hand" });
    expect(hand).toHaveTextContent(HAND_KIND.label);
    fireEvent.click(hand);
    expect(kept()).toEqual([FIRST_KIND_KEPT[0], KEPT_GAME_ANIMATIONS, "Its bones: each part of yours moves and turns with the bone it follows", FIRST_KIND_KEPT[1]]);
    expect(inputs()).toEqual(before);
    expect([DOOR, GROUND_IMPACT, HAND]).toEqual(["models/heroes_wip/doorman/doorman_door.vmdl", "models/particle/ground_impact_fx_model.vmdl", "models/heroes_wip/necro/hand/necro_hand.vmdl"]);
  });

  it("offers the door's frame only where the engine says so, writes the choice as one step, and leaves the frame out of what stays the game's", async () => {
    const door = (kind: typeof DOOR_KIND) => ({ ...doormanObjects(), hero_path: haze.original_model, rows: doormanObjects().rows.map((r) => ({ ...r, kind })) });
    const start = withRows([{ target: DOOR, enabled: true, source: "C:/art/door.gltf", fit: {} }]);
    native.abilityObjectCatalog.mockImplementation(async () => door(DOOR_FRAME_KIND));
    const list = await open({ start });
    fireEvent.click(await list.findByRole("button", { name: /^Door/ }));
    const choice = await panel().findByRole("radiogroup", { name: "Replace" });
    expect(within(choice).getAllByRole("radio").map((r) => r.querySelector("strong")?.textContent)).toEqual(["The door only", "The door and its frame"]);
    expect(within(choice).getByRole("radio", { name: /The door only/ })).toHaveAttribute("aria-checked", "true");
    expect(panel().getByText("The collision stays the game's own: 4 boxes.")).toBeInTheDocument();
    expect(panel().getByText("The glowing doorway plane stays the game's own (its opening is about 130 × 179 in).")).toBeInTheDocument();
    const kept = () => panel().getAllByRole("listitem").map((li) => li.textContent);
    expect(kept()).toContain(KEPT_DOOR_FRAME);
    // Choosing the frame is one step; the frame is then yours, the portal still the game's.
    fireEvent.click(within(choice).getByRole("radio", { name: /The door and its frame/ }));
    expect(rows()).toEqual([{ target: DOOR, enabled: true, source: "C:/art/door.gltf", fit: {}, with_frame: true }]);
    expect(kept()).not.toContain(KEPT_DOOR_FRAME);
    expect(kept()).toContain(KEPT_DOOR_PORTAL);
    act(() => controls().undo());
    expect(rows()![0].with_frame).toBeUndefined();
    expect(kept()).toContain(KEPT_DOOR_FRAME);
  });

  it("offers no frame choice without the engine's offer, and none before a file is chosen", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...doormanObjects(), hero_path: haze.original_model, rows: doormanObjects().rows.map((r) => ({ ...r, kind: DOOR_KIND })) }));
    const list = await open({ start: withRows([{ target: DOOR, enabled: true, source: "C:/art/door.gltf", fit: {} }]) });
    fireEvent.click(await list.findByRole("button", { name: /^Door/ }));
    await panel().findByText("Fit");
    expect(panel().queryByRole("radiogroup", { name: "Replace" })).toBeNull();
    cleanup();
    forgetObjects();
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...doormanObjects(), hero_path: haze.original_model, rows: doormanObjects().rows.map((r) => ({ ...r, kind: DOOR_FRAME_KIND })) }));
    const again = await open();
    fireEvent.click(await again.findByRole("button", { name: /^Door/ }));
    await panel().findByText("Your object");
    expect(panel().queryByRole("radiogroup", { name: "Replace" })).toBeNull();
  });

  it("lets a saved frame choice the engine no longer offers be set back to the door only", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...doormanObjects(), hero_path: haze.original_model, rows: doormanObjects().rows.map((r) => ({ ...r, kind: DOOR_KIND })) }));
    const list = await open({ start: withRows([{ target: DOOR, enabled: true, source: "C:/art/door.gltf", fit: {}, with_frame: true }]) });
    fireEvent.click(await list.findByRole("button", { name: /^Door/ }));
    const choice = await panel().findByRole("radiogroup", { name: "Replace" });
    expect(within(choice).getByRole("radio", { name: /The door and its frame/ })).toBeDisabled();
    fireEvent.click(within(choice).getByRole("radio", { name: /The door only/ }));
    expect(rows()).toEqual([{ target: DOOR, enabled: true, source: "C:/art/door.gltf", fit: {} }]);
    expect(panel().queryByRole("radiogroup", { name: "Replace" })).toBeNull();
  });

  it("keeps the frame and the way the user chose when the frame cannot follow in one piece, and shows the engine's sentence", async () => {
    // The engine's sentence (Rust `object_parts::FRAME_ONE_PIECE`), as the fit view answers it.
    const ONE_PIECE = "With its frame, your model is split between the frame and the parts that move, so it cannot follow in one piece; choose By parts or the same skeleton, or choose The door only under Replace";
    const moving = { carriers: [{ name: "doorhinge_r", points: 40, centre: [0, 26, 70] as [number, number, number], share: 0.5 }, { name: "doorhinge_l", points: 40, centre: [0, -26, 70] as [number, number, number], share: 0.45 }, { name: "root", points: 5, centre: [0, 0, 91] as [number, number, number], share: 0.05 }],
      default_bone: "doorhinge_r", parts: ["frame", "leaf_left", "leaf_right"], armature: [], same_skeleton_open: true };
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...doormanObjects(), hero_path: haze.original_model }));
    native.abilityObjectFit.mockImplementation(async (p: Project, _t: string, source: string | null) => {
      const way = p.customization.ability_objects?.[0]?.follow?.way;
      const parts: Record<string, string> = { frame: "root", leaf_left: "doorhinge_l", leaf_right: "doorhinge_r" };
      const view: ObjectMovingView = way === "one_piece"
        ? { ...moving, way: "one_piece", bound: {}, suggested: {}, refused: ONE_PIECE }
        : { ...moving, way: "by_parts", bound: parts, suggested: parts };
      return fitAnswer(DOOR, [blockPacket()], source ? blockPacket() : null, {}, { min: [-10, -70, -1], max: [7, 70, 186] }, source ? { moving: view } : {});
    });
    native.abilityObjectMotion.mockImplementation(async () => motionAnswer());
    const list = await open({ auto: true, start: withRows([{ target: DOOR, enabled: true, source: "C:/art/door.gltf", fit: {}, with_frame: true }]) });
    fireEvent.click(await list.findByRole("button", { name: /^Door/ }));
    const replace = await panel().findByRole("radiogroup", { name: "Replace" });
    expect(within(replace).getByRole("radio", { name: /The door and its frame/ })).toHaveAttribute("aria-checked", "true");
    const ways = await panel().findByRole("radiogroup", { name: "How your model moves" });
    await waitFor(() => expect(within(ways).getByRole("radio", { name: /By parts/ })).toHaveAttribute("aria-checked", "true"));
    expect(panel().queryByText(ONE_PIECE)).toBeNull();
    // In one piece: one step, the frame stays chosen, and the engine's sentence says why it cannot build.
    fireEvent.click(within(ways).getByRole("radio", { name: /In one piece/ }));
    expect(rows()).toEqual([{ target: DOOR, enabled: true, source: "C:/art/door.gltf", fit: {}, follow: { way: "one_piece" }, with_frame: true }]);
    expect(await panel().findByText(ONE_PIECE)).toHaveClass("objects-warn");
    expect(within(replace).getByRole("radio", { name: /The door and its frame/ })).toHaveAttribute("aria-checked", "true");
    // Pausing every extra keeps both choices.
    fireEvent.click(screen.getByRole("button", { name: "Pause all extras" }));
    expect(rows()).toEqual([{ target: DOOR, enabled: false, source: "C:/art/door.gltf", fit: {}, follow: { way: "one_piece" }, with_frame: true }]);
    fireEvent.click(screen.getByRole("button", { name: "Resume all extras" }));
    // Undo takes back one step at a time: the resume, the pause, then the way; the frame stays chosen.
    act(() => controls().undo());
    act(() => controls().undo());
    expect(rows()![0]).toEqual({ target: DOOR, enabled: true, source: "C:/art/door.gltf", fit: {}, follow: { way: "one_piece" }, with_frame: true });
    act(() => controls().undo());
    expect(rows()).toEqual([{ target: DOOR, enabled: true, source: "C:/art/door.gltf", fit: {}, with_frame: true }]);
    await waitFor(() => expect(panel().queryByText(ONE_PIECE)).toBeNull());
  });

  it("lists the glow shell made from your object under what stays the game's", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...pocketObjects(), hero_path: haze.original_model }));
    const list = await open();
    const briefcase = await list.findByRole("button", { name: "Briefcase" });
    expect(briefcase).toHaveTextContent(BRIEFCASE_KIND.label);
    fireEvent.click(briefcase);
    const kept = panel().getAllByRole("listitem").map((li) => li.textContent);
    expect(kept).toEqual([FIRST_KIND_KEPT[0], ...BRIEFCASE_KIND.kept, FIRST_KIND_KEPT[1]]);
    expect(kept).toContain(KEPT_GLOW_SHELL);
    expect(panel().getByRole("button", { name: /Choose file/ })).toBeInTheDocument();
    expect(BRIEFCASE).toBe("models/abilities/pocket_briefcase_model.vmdl");
  });

  it("offers an object animated on one bone with its kept animation listed first", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...hollidayObjects(), hero_path: haze.original_model }));
    const list = await open();
    const pad = await list.findByRole("button", { name: "Cowboy launchpad" });
    expect(pad).toHaveTextContent(LAUNCHPAD_KIND.label);
    fireEvent.click(pad);
    const kept = panel().getAllByRole("listitem").map((li) => li.textContent);
    expect(kept).toEqual([...LAUNCHPAD_KIND.kept, FIRST_KIND_KEPT[1]]);
    expect(kept[0]).toBe(KEPT_GAME_ANIMATIONS);
    expect(panel().getByRole("button", { name: /Choose file/ })).toBeInTheDocument();
    expect(LAUNCHPAD).toBe("models/particle/cowboy_launchpad.vmdl");
  });

  it("offers the travelling wall with the kept line about its animation, and no line about a file name", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...mcginnisWallObjects(), hero_path: haze.original_model }));
    const list = await open();
    fireEvent.click(await list.findByRole("button", { name: "Wall" }));
    const kept = panel().getAllByRole("listitem").map((li) => li.textContent);
    expect(kept).toEqual([FIRST_KIND_KEPT[0], ...WALL_KIND.kept, FIRST_KIND_KEPT[1]]);
    expect(kept).toContain(KEPT_MATERIAL_ANIMATION_JITTER);
    expect(screen.queryByText(WALL_FOUND_BY)).toBeNull();
    expect(WALL).toBe("models/abilities/engineer_wall.vmdl");
  });

  it("offers an object whose shape the game changes with the kept line about its shape, and no control of its own", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...kelvinObjects(), hero_path: haze.original_model }));
    const list = await open();
    const inputs = () => ["button", "combobox", "checkbox", "slider", "spinbutton", "radio"].flatMap((role) => panel().queryAllByRole(role).map((c) => `${role}:${c.getAttribute("aria-label") ?? c.textContent}`));
    fireEvent.click(await list.findByRole("button", { name: "Bomb" }));
    const plain = inputs();
    const path = list.getByRole("button", { name: "Ice path body" });
    expect(path).toHaveTextContent(ICE_PATH_KIND.label);
    fireEvent.click(path);
    const kept = panel().getAllByRole("listitem").map((li) => li.textContent);
    expect(kept).toEqual([...ICE_PATH_KIND.kept, FIRST_KIND_KEPT[1]]);
    expect(kept).toContain(KEPT_SHAPE);
    expect(screen.getAllByText(KEPT_SHAPE)).toHaveLength(1);
    // The same controls as a plain object an effect draws: nothing new to set for the shape.
    expect(panel().queryByRole("combobox")).toBeNull();
    expect(inputs()).toEqual(plain);
    expect(ICE_PATH).toBe("models/props_gameplay/ice_path_body.vmdl");
  });

  it("offers an object whose cloth the build keeps as the game's own with the kept line about its cloth, and no control of its own", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...remObjects(), hero_path: haze.original_model }));
    const list = await open();
    const inputs = () => ["button", "combobox", "checkbox", "slider", "spinbutton", "radio"].flatMap((role) => panel().queryAllByRole(role).map((c) => `${role}:${c.getAttribute("aria-label") ?? c.textContent}`));
    // An animated object with several bones and no cloth: the controls to compare with.
    fireEvent.click(await list.findByRole("button", { name: "Helper attached" }));
    const plain = inputs();
    expect(panel().queryByText(KEPT_GAME_CLOTH)).toBeNull();
    const helper = list.getByRole("button", { name: "Helper npc" });
    expect(helper).toHaveTextContent(HELPER_KIND.label);
    fireEvent.click(helper);
    const kept = panel().getAllByRole("listitem").map((li) => li.textContent);
    expect(kept).toEqual([...HELPER_KIND.kept, FIRST_KIND_KEPT[1]]);
    expect(screen.getAllByText(KEPT_GAME_CLOTH)).toHaveLength(1);
    // A physics block that holds only cloth is no collision: no collision toggle, no "sticks out" line.
    expect(panel().queryByText(KEPT_GAME_COLLISION)).toBeNull();
    expect(panel().queryByRole("checkbox", { name: /Collision/ })).toBeNull();
    // The same controls as the object without cloth: nothing new to set for the cloth.
    expect(inputs()).toEqual(plain);
    expect([HELPER, HELPER_ATTACHED]).toEqual(["models/abilities/familiar/familiar_helper_npc.vmdl", "models/abilities/familiar/familiar_helper_attached.vmdl"]);
  });

  it("offers the cat form with its shape, collision and cloth lines, each once, and no control of its own", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...calicoObjects(), hero_path: haze.original_model }));
    const list = await open();
    const cat = await list.findByRole("button", { name: "Catform" });
    expect(cat).toHaveTextContent(CAT_FORM_KIND.label);
    fireEvent.click(cat);
    const kept = panel().getAllByRole("listitem").map((li) => li.textContent);
    expect(kept).toEqual([...CAT_FORM_KIND.kept, FIRST_KIND_KEPT[1]]);
    for (const line of [KEPT_SHAPE, KEPT_GAME_COLLISION, KEPT_GAME_CLOTH]) expect(screen.getAllByText(line)).toHaveLength(1);
    // Nothing to set for the shape, the reordered collision or the cloth.
    expect(panel().queryAllByRole("checkbox").filter((c) => /shape|cloth|order/i.test(c.getAttribute("aria-label") ?? c.textContent ?? ""))).toEqual([]);
    expect(CAT_FORM).toBe("models/abilities/nano_catform_model.vmdl");
  });

  it("offers the pigeon with its cloth line and its shawl named once, and no control of its own", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...babaObjects(), hero_path: haze.original_model }));
    const list = await open();
    const pigeon = await list.findByRole("button", { name: "Pigeon transform" });
    expect(pigeon).toHaveTextContent(PIGEON_KIND.label);
    fireEvent.click(pigeon);
    const kept = panel().getAllByRole("listitem").map((li) => li.textContent);
    expect(kept).toEqual([...PIGEON_KIND.kept, FIRST_KIND_KEPT[1]]);
    expect(screen.getAllByText(KEPT_SHAWL)).toHaveLength(1);
    expect(screen.getAllByText(KEPT_GAME_CLOTH)).toHaveLength(1);
    // No collision: no collision toggle; nothing to set for the shawl or the levels.
    expect(panel().queryByText(KEPT_GAME_COLLISION)).toBeNull();
    expect(panel().queryByRole("checkbox", { name: /Collision/ })).toBeNull();
    expect(panel().queryAllByRole("checkbox").filter((c) => /shawl|level/i.test(c.getAttribute("aria-label") ?? c.textContent ?? ""))).toEqual([]);
    expect(PIGEON).toBe("models/heroes_wip/baba/baba_pigeon_transform.vmdl");
  });

  it("offers Sinclair's assistant with its collision and cloth lines, each once, and no control of its own", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...sinclairObjects(), hero_path: haze.original_model }));
    const list = await open();
    const assistant = await list.findByRole("button", { name: "Cloneturret" });
    expect(assistant).toHaveTextContent(ASSISTANT_KIND.label);
    fireEvent.click(assistant);
    const kept = panel().getAllByRole("listitem").map((li) => li.textContent);
    expect(kept).toEqual([...ASSISTANT_KIND.kept, FIRST_KIND_KEPT[1]]);
    for (const line of [KEPT_COLLISION, KEPT_GAME_CLOTH]) expect(screen.getAllByText(line)).toHaveLength(1);
    // Its collision is made again (capsules), not kept: no kept-collision line; nothing to set for the cloth.
    expect(panel().queryByText(KEPT_GAME_COLLISION)).toBeNull();
    expect(panel().queryAllByRole("checkbox").filter((c) => /cloth|proxy|name/i.test(c.getAttribute("aria-label") ?? c.textContent ?? ""))).toEqual([]);
    expect(ASSISTANT).toBe("models/abilities/magician_cloneturret_model.vmdl");
  });

  it("says when effects draw the object in one of the game's own looks, where the colors note goes", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...mcginnisWallObjects(), hero_path: haze.original_model }));
    const list = await open();
    fireEvent.click(await list.findByRole("button", { name: "Wall" }));
    const line = panel().getByText(GAME_LOOK_ALWAYS);
    expect(line).toHaveClass("objects-warn");
    expect(panel().queryByText(OWN_COLORS_SHOW)).toBeNull();
    // The view draws your object in its own colors only where the game shows them.
    fireEvent.click(await screen.findByRole("button", { name: "Show this object" }));
    await screen.findByTestId("object-scene");
    expect(scene.ownLook).toBe(false);
    cleanup();
    forgetObjects();
    // Sometimes: the colors note stays, with the line after it.
    const sometimes = mcginnisWallObjects();
    sometimes.rows[0] = { ...sometimes.rows[0], game_look: { always: false, line: GAME_LOOK_SOMETIMES } };
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...sometimes, hero_path: haze.original_model }));
    const again = await open();
    fireEvent.click(await again.findByRole("button", { name: "Wall" }));
    expect(panel().getByText(OWN_COLORS_SHOW)).toBeInTheDocument();
    expect(panel().getByText(GAME_LOOK_SOMETIMES)).toHaveClass("objects-note");
    expect(panel().queryByText(GAME_LOOK_ALWAYS)).toBeNull();
    fireEvent.click(await screen.findByRole("button", { name: "Show this object" }));
    await screen.findByTestId("object-scene");
    expect(scene.ownLook).toBe(true);
  });

  it("says where an object found by its file name comes from, in the engine's words", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...mcginnisWallObjects(true), hero_path: haze.original_model }));
    const list = await open();
    fireEvent.click(await list.findByRole("button", { name: "Wall, as placed" }));
    const line = panel().getByText(WALL_FOUND_BY);
    expect(line).toHaveClass("objects-found-by");
    expect(panel().getByRole("button", { name: /Choose file/ })).toBeInTheDocument();
    expect(WALL_PHYSICS).toBe("models/abilities/engineer_wall_physics.vmdl");
  });

  it("closes a model the game uses only as an invisible blocker, with the engine's reason", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...kelvinObjects(), hero_path: haze.original_model }));
    const list = await open();
    const dome = await list.findByRole("button", { name: "Ice dome, not offered yet" });
    expect(dome).toHaveTextContent(NOT_DRAWN_REASON);
    fireEvent.click(dome);
    expect(panel().getByText(NOT_DRAWN_REASON)).toBeInTheDocument();
    expect(panel().queryByRole("button", { name: /Choose file/ })).toBeNull();
    expect(screen.queryByRole("button", { name: "Show this object" })).toBeNull();
    expect(native.abilityObjectFit).not.toHaveBeenCalled();
    expect(ICE_DOME).toBe("models/abilities/ice_dome.vmdl");
  });

  it("says a scenery model may show in the map too, as the catalog marks it, whether or not it is replaced", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...hazeObjects(), scenery: [TRIANGLE] }));
    const list = await open();
    await list.findByRole("button", { name: "Dagger" });
    expect(panel().queryByText(SCENERY_NOTE)).toBeNull();
    fireEvent.click(list.getByRole("button", { name: "Triangle" }));
    const note = panel().getByText(SCENERY_NOTE);
    expect(note).toHaveClass("objects-plain");
    expect(note).toHaveAttribute("role", "note");
    expect(screen.getByText(SCENERY_NOTE)).toBe(note);
    cleanup();
    forgetObjects();
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...hazeObjects(), scenery: [TRIANGLE] }));
    await open({ start: withRows([{ target: TRIANGLE, enabled: true, source: "C:\\art\\block.gltf", fit: {} }]) });
    expect(await panel().findByText(SCENERY_NOTE)).toBeInTheDocument();
    cleanup();
    forgetObjects();
    // A catalog without the key marks nothing.
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...hazeObjects(), hero_path: haze.original_model }));
    const plain = await open();
    fireEvent.click(await plain.findByRole("button", { name: "Triangle" }));
    expect(screen.queryByText(SCENERY_NOTE)).toBeNull();
  });

  it("offers an object whose hull collision the build keeps as the game's own: the kind line, the kept item, the outline and the line", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...viscousObjects(), hero_path: haze.original_model }));
    native.abilityObjectFit.mockImplementation(async (_p, _target, source) => cubeAnswer(source ? blockPacket() : null));
    const list = await open({ start: withRows([{ target: CUBE, enabled: true, source: "C:\\art\\block.gltf", fit: {} }]) });
    expect(await list.findByRole("button", { name: "Cube, replaced" })).toHaveTextContent(CUBE_KIND.label);
    expect(panel().getAllByRole("listitem").map((li) => li.textContent)).toEqual([...CUBE_KIND.kept, FIRST_KIND_KEPT[1]]);
    expect(panel().getByText(KEPT_GAME_COLLISION)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Show this object" }));
    expect(await screen.findByTestId("object-scene")).toHaveTextContent("yours collision");
    expect(screen.getByRole("button", { name: "Collision shown" })).toHaveAttribute("aria-pressed", "true");
    expect(panel().getByText(/^Your object fits the game's collision/)).toHaveClass("objects-fits");
    await mounted();
    expect(scene.mounts).toBe(1);
  });

  describe("an object with collision (the keg, offered with the app's switches)", () => {
    const keg = (fit: ObjectFit = {}) => withRows([{ target: KEG, enabled: true, source: "C:\\art\\block.gltf", fit }]);
    beforeEach(() => {
      native.abilityObjectCatalog.mockImplementation(async () => ({ ...hollidayObjects(), hero_path: haze.original_model }));
      native.abilityObjectFit.mockImplementation(async (_p, _target, source, fit) => kegAnswer(source ? blockPacket() : null, fit));
    });
    it("says what kind it is in the engine's words and lists what stays the game's", async () => {
      const list = await open({ start: keg() });
      expect(await list.findByRole("button", { name: "Explosive, replaced" })).toHaveTextContent(KEG_KIND.label);
      expect(panel().getByText(`${KEG_KIND.label}.`)).toBeInTheDocument();
      expect(panel().getAllByRole("listitem").map((li) => li.textContent)).toEqual([...KEG_KIND.kept, FIRST_KIND_KEPT[1]]);
    });
    it("draws the collision with a toggle and shows the engine's line about how far yours sticks out", async () => {
      await open({ start: keg() });
      fireEvent.click(await screen.findByRole("button", { name: "Show this object" }));
      expect(await screen.findByTestId("object-scene")).toHaveTextContent("yours collision");
      const toggle = screen.getByRole("button", { name: "Collision shown" });
      expect(toggle).toHaveAttribute("aria-pressed", "true");
      expect(screen.getByText(COLLISION_NOTE)).toBeInTheDocument();
      expect(screen.getByText("your object inside the game's collision")).toBeInTheDocument();
      const line = panel().getByText(/sticks out of the game's collision by up to 24\.8 in/);
      expect(line).toHaveClass("objects-warn");
      const before = screen.getByTestId("saved").textContent;
      fireEvent.click(toggle);
      expect(toggle).toHaveAttribute("aria-pressed", "false");
      expect(scene.last?.collision).toBe(false);
      expect(screen.queryByText(COLLISION_NOTE)).toBeNull();
      expect(screen.getByTestId("saved").textContent).toBe(before);
      expect(scene.mounts).toBe(1);
    });
    it("calls a close fit calm", async () => {
      native.abilityObjectFit.mockImplementation(async (_p, _target, source, fit) => kegAnswer(source ? blockPacket() : null, fit, 18.4));
      await open({ start: keg() });
      fireEvent.click(await screen.findByRole("button", { name: "Show this object" }));
      await screen.findByTestId("object-scene");
      expect(panel().getByText(/^Your object fits the game's collision/)).toHaveClass("objects-fits");
    });
    it("offers Stands on and saves it as one step, absent when centred", async () => {
      await open({ start: keg() });
      const now = vi.spyOn(Date, "now").mockReturnValue(1_000_000);
      fireEvent.click(await panel().findByRole("button", { name: "The game's base" }));
      expect(rows()![0].fit).toEqual({ on_base: true });
      // A later click, so the two are two steps (edits of one choice within a second are one).
      now.mockReturnValue(1_000_000 + 5_000);
      fireEvent.click(panel().getByRole("button", { name: "Centred on the game's" }));
      expect(rows()![0].fit).toEqual({});
      now.mockRestore();
      act(() => controls().undo());
      expect(rows()![0].fit).toEqual({ on_base: true });
    });
  });

  it("does not say that a saved object is missing from a list that is not loaded", async () => {
    let answer!: (value: unknown) => void;
    native.abilityObjectCatalog.mockImplementation(() => new Promise((done) => { answer = done; }));
    const list = await open({ start: withRows([{ target: "models/abilities/gone.vmdl", enabled: true, source: "a.fbx", fit: {} }]) });
    const view = within(screen.getByRole("region", { name: "Object view" }));
    fireEvent.click(await list.findByRole("button", { name: "Gone, replaced" }));
    expect(view.getByRole("status")).toHaveTextContent("Reading Haze's objects from your game…");
    expect(view.queryByText("This object is not in the hero's list now.")).toBeNull();
    expect(list.queryByText("Not in the hero's list now")).toBeNull();
    await act(async () => answer(hazeObjects()));
    expect(view.getByText("This object is not in the hero's list now.")).toBeInTheDocument();
    expect(list.getByText("Not in the hero's list now")).toBeInTheDocument();
  });

  it("says that the list is not loaded where it could not be read", async () => {
    native.abilityObjectCatalog.mockRejectedValue({ message: "busy" });
    const list = await open({ start: withRows([{ target: "models/abilities/gone.vmdl", enabled: true, source: "a.fbx", fit: {} }]) });
    fireEvent.click(await list.findByRole("button", { name: "Gone, replaced" }));
    await waitFor(() => expect(within(screen.getByRole("region", { name: "Object view" })).getByText("The hero's list is not loaded yet.")).toBeInTheDocument());
    expect(list.getByText("The hero's list is not loaded yet.")).toBeInTheDocument();
  });

  it("keeps a saved row the list no longer has, removable", async () => {
    await open({ start: withRows([{ target: "models/abilities/gone.vmdl", enabled: true, source: "a.fbx", fit: {} }]) });
    const list = within(screen.getByRole("region", { name: "Objects" }));
    fireEvent.click(await list.findByRole("button", { name: "Gone, replaced" }));
    fireEvent.click(panel().getByRole("button", { name: "Remove" }));
    expect(rows()).toBeUndefined();
  });
});

describe("an object the game animates (several bones, opened for a test)", () => {
  const start = (follow?: AbilityObjectRow["follow"]) => withRows([{ target: CANISTER, enabled: true, source: "C:\art\parts.gltf", fit: {}, ...(follow ? { follow } : {}) }]);
  beforeEach(() => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...mcginnisObjects(), hero_path: haze.original_model }));
    native.abilityObjectFit.mockImplementation(async (_p, _t, source) => canisterAnswer(source ? blockPacket() : null));
    native.abilityObjectMotion.mockImplementation(async () => motionAnswer());
  });
  it("Short: the ? about the parts ends the title's line", async () => {
    localStorage.setItem("dmb.explanations", "short");
    const list = await open({ auto: true, start: start() });
    await list.findByRole("button", { name: /Healing canister/ });
    expect((await panel().findByRole("button", { name: "How your model moves" })).closest(".objects-title-line")).toHaveTextContent("How your model moves");
    localStorage.setItem("dmb.explanations", "full");
  });
  it("names the kind, offers the three ways, lists the parts with the suggestion, and writes one step per change", async () => {
    const list = await open({ auto: true, start: start() });
    expect(await list.findByRole("button", { name: /Healing canister/ })).toHaveTextContent("Animated object · 3 moving parts");
    const ways = await panel().findByRole("radiogroup", { name: "How your model moves" });
    // The three ways; the way the app takes for this file carries the badge.
    expect(within(ways).getAllByRole("radio").map((r) => r.querySelector("strong")?.firstChild?.textContent)).toEqual(["In one piece", "By parts", "My model has the same skeleton"]);
    await waitFor(() => expect(within(ways).getByRole("radio", { name: /By parts/ })).toHaveAttribute("aria-checked", "true"));
    expect(within(ways).getByRole("radio", { name: /By parts/ })).toHaveTextContent("suggested for this object");
    expect(within(ways).getByRole("radio", { name: /same skeleton/ })).toBeEnabled();
    expect(within(ways).getByRole("radio", { name: /same skeleton/ })).not.toHaveTextContent("Not offered yet.");
    expect(panel().getByText("3 separate objects found in the file: column, collar, bar.")).toBeInTheDocument();
    expect(panel().getByText("A part moves and turns with what it follows; it does not bend or stretch. The app suggests the nearest moving part; change any of them here.")).toBeInTheDocument();
    expect(panel().getByRole("combobox", { name: "bar follows" })).toHaveValue("main");
    const before = screen.getByTestId("saved").textContent;
    fireEvent.click(list.getByRole("button", { name: /Healing canister/ }));
    expect(screen.getByTestId("saved").textContent).toBe(before);
    fireEvent.change(panel().getByRole("combobox", { name: "collar follows" }), { target: { value: "full_top" } });
    expect(rows()![0].follow).toEqual({ way: "by_parts", parts: { collar: "full_top" } });
    fireEvent.click(within(ways).getByRole("radio", { name: /In one piece/ }));
    expect(rows()![0].follow).toEqual({ way: "one_piece" });
    // Undo takes back the way, one step: the part's bone stays as it was chosen.
    act(() => controls().undo());
    expect(rows()![0].follow).toEqual({ way: "by_parts", parts: { collar: "full_top" } });
    act(() => controls().undo());
    expect(rows()![0].follow).toBeUndefined();
    // The player under the view: the object's animations by readable name.
    const animation = await screen.findByRole("group", { name: "Animation" });
    expect(within(animation).getByRole("button", { name: "Deploy" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByRole("button", { name: /^(Pause|Play)$/ })).toBeInTheDocument();
    expect(screen.getByText(/^The game's own animations of this object, played on your model.*The game plays it once and holds its last pose\.$/)).toBeInTheDocument();
    expect(panel().getByText(/Drain liquid \(1\.0 s, played over the others\)/)).toBeInTheDocument();
    expect(panel().getByText("Its animations, and when the game plays them")).toBeInTheDocument();
  });
  it("never remounts the 3D view across the way, a part's bone, the animation and play / pause", async () => {
    native.abilityObjectMotion.mockImplementation(async (_p, _t, clip) => motionAnswer(clip ?? undefined));
    await open({ auto: true, start: start() });
    const ways = await panel().findByRole("radiogroup", { name: "How your model moves" });
    await screen.findByTestId("object-scene");
    const animation = await screen.findByRole("group", { name: "Animation" });
    await mounted();
    expect(scene.mounts).toBe(1);
    fireEvent.change(panel().getByRole("combobox", { name: "collar follows" }), { target: { value: "full_top" } });
    fireEvent.click(within(ways).getByRole("radio", { name: /In one piece/ }));
    fireEvent.click(within(ways).getByRole("radio", { name: /By parts/ }));
    fireEvent.click(within(animation).getByRole("button", { name: "Drain liquid" }));
    await waitFor(() => expect(native.abilityObjectMotion).toHaveBeenLastCalledWith(expect.anything(), CANISTER, "x/healing_canister_drain_liquid.vnmclip_c"));
    await waitFor(() => expect(within(screen.getByRole("group", { name: "Animation" })).getByRole("button", { name: "Drain liquid" })).toHaveAttribute("aria-pressed", "true"));
    const toggle = screen.getByRole("button", { name: /^(Pause|Play)$/ });
    const first = toggle.textContent;
    fireEvent.click(toggle);
    expect(screen.getByRole("button", { name: /^(Pause|Play)$/ }).textContent).not.toBe(first);
    fireEvent.click(screen.getByRole("button", { name: /^(Pause|Play)$/ }));
    await act(async () => {});
    expect(scene.mounts).toBe(1);
  });
  it("offers a states object the two ways that always build, with no bone to pick and the app's line", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => ({ ...deadmanDannyObjects(), hero_path: haze.original_model }));
    native.abilityObjectFit.mockImplementation(async (_p, _t, source) => missileAnswer(source ? blockPacket() : null));
    const list = await open({ auto: true, start: withRows([{ target: MISSILE, enabled: true, source: "C:\art\parts.gltf", fit: {} }]) });
    expect(await list.findByRole("button", { name: /Missile/ })).toHaveTextContent(MISSILE_KIND.label);
    const ways = await panel().findByRole("radiogroup", { name: "How your model moves" });
    await waitFor(() => expect(within(ways).getByRole("radio", { name: /By parts/ })).toHaveAttribute("aria-checked", "true"));
    // The three ways stay, the same skeleton with its existing help.
    expect(within(ways).getAllByRole("radio").map((r) => r.querySelector("strong")?.firstChild?.textContent)).toEqual(["In one piece", "By parts", "My model has the same skeleton"]);
    expect(within(ways).getByRole("radio", { name: /same skeleton/ })).toBeEnabled();
    // By parts: the parts are named, the app's line replaces the bone pick.
    expect(panel().getByText("2 separate objects found in the file: lower, upper.")).toBeInTheDocument();
    expect(panel().getByText(PER_STATE_LINE)).toBeInTheDocument();
    expect(panel().queryByRole("combobox")).toBeNull();
    expect(panel().getByText("A part moves and turns with what it follows; it does not bend or stretch.")).toBeInTheDocument();
    expect(panel().queryByText(/change any of them here/)).toBeNull();
    // In one piece: no "Follows" pick either; the choice is one step.
    fireEvent.click(within(ways).getByRole("radio", { name: /In one piece/ }));
    expect(rows()![0].follow).toEqual({ way: "one_piece" });
    expect(panel().queryByRole("combobox")).toBeNull();
    expect(panel().getByText(PER_STATE_LINE)).toBeInTheDocument();
    // The same skeleton uses the file's own weights: the line does not apply there.
    fireEvent.click(within(ways).getByRole("radio", { name: /same skeleton/ }));
    expect(rows()![0].follow).toEqual({ way: "same_skeleton" });
    expect(panel().queryByText(PER_STATE_LINE)).toBeNull();
    const kept = panel().getAllByRole("listitem").map((li) => li.textContent);
    for (const line of MISSILE_KIND.kept) expect(kept).toContain(line);
  });
  it("leaves the first kind and the round-2 kinds as they were: no ways, no player", async () => {
    native.abilityObjectCatalog.mockImplementation(async () => hazeObjects());
    const list = await open();
    await list.findByRole("button", { name: "Dagger" });
    expect(screen.queryByRole("radiogroup", { name: "How your model moves" })).toBeNull();
    expect(screen.queryByRole("group", { name: "Animation" })).toBeNull();
    expect(native.abilityObjectMotion).not.toHaveBeenCalled();
  });
});

describe("the player of an object whose animation the build keeps as the game's own", () => {
  const still = () => {
    const json = new TextEncoder().encode(JSON.stringify({ mime_type: "application/x-dmb-object-motion", details: { bones: [], clips: [], fps: 30, frames: 0, note: OBJECT_MOTION_NOT_READ } }));
    const out = new Uint8Array(4 + json.length);
    new DataView(out.buffer).setUint32(0, json.length, true);
    out.set(json, 4);
    return out.buffer;
  };
  it("says calmly that the game's animation is kept and cannot be played here", async () => {
    const motion = vi.fn();
    render(<ObjectPlayer target="models/abilities/sample_trap.vmdl" load={async () => still()} onMotion={motion} onFrame={() => {}} onClips={() => {}} keptAnimation />);
    expect((await screen.findByRole("status")).textContent).toBe(OBJECT_MOTION_KEPT);
    // With or without a file of your own, it is the object that stands at rest.
    expect(OBJECT_MOTION_KEPT).toBe("Your build keeps the game's own animation of this object unchanged. It cannot be played here, so the object is shown at rest.");
    expect(screen.queryByRole("alert")).toBeNull();
    expect(motion).toHaveBeenCalledWith(null);
    cleanup();
    render(<ObjectPlayer target="models/abilities/sample_trap.vmdl" load={async () => still()} onMotion={() => {}} onFrame={() => {}} onClips={() => {}} />);
    expect((await screen.findByRole("status")).textContent).toBe(OBJECT_MOTION_NOT_READ);
  });
  it("says the game's own object plays until a file is chosen, and your model once it plays", async () => {
    const load = async () => motionAnswer();
    render(<ObjectPlayer target="models/abilities/sample_trap.vmdl" load={load} onMotion={() => {}} onFrame={() => {}} onClips={() => {}} />);
    expect(await screen.findByText(/^The game's own animations of this object\. Choose a file to see them played on your model\./)).toBeInTheDocument();
    expect(screen.queryByText(/played on your model, so you can see/)).toBeNull();
    cleanup();
    render(<ObjectPlayer target="models/abilities/sample_trap.vmdl" load={load} onMotion={() => {}} onFrame={() => {}} onClips={() => {}} plays="game" />);
    expect(await screen.findByText(/^The game's own animations of this object, played on the game's object\./)).toBeInTheDocument();
    cleanup();
    render(<ObjectPlayer target="models/abilities/sample_trap.vmdl" load={load} onMotion={() => {}} onFrame={() => {}} onClips={() => {}} plays="yours" />);
    expect(await screen.findByText(/^The game's own animations of this object, played on your model, so you can see each part move before you build\./)).toBeInTheDocument();
  });
});

describe("Objects' own lines", () => {
  it("draw the scenery note and the missing-game line as the back end and the tests name them", () => {
    expect(SCENERY_LINE).toBe(SCENERY_NOTE);
    expect(NO_GAME_LINE).toBe(`${OBJECTS_NO_GAME}.`);
  });
});
