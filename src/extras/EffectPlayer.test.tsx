import { readFileSync } from "node:fs";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../models";
import { ARCHIVE, archiveUnread, expectBeside, FAILURES } from "../components/archiveUnread";
import { SettingsDoor } from "../components/OpenSettings";
import { EffectPlayer, FPS_KEY, nothingToDraw, playerNotes, resetSessionView, savedFps, type PlayerBridge } from "./EffectPlayer";
import { BOMB, effectTrees } from "./effectFixtures";
import { FRAME_PREFIX, PLAYER_FILE_LINES, parseFrame, type PlayerAnswer, type PlayerEvent, type PlayerFrame, type PlayerLoaded } from "./effectPlayerTypes";
import { missingInRust } from "../i18n/backendTextRust";
import { EFFECTS_GAME_CHANGED, EFFECTS_NOT_LOADED, type EffectEdit } from "./effectTypes";
import { MIRROR_KEY, setLanguage } from "../i18n";

const project = { id: "a".repeat(32), original_model: "models/heroes_wip/test/test.vmdl" } as unknown as Project;
const tree = effectTrees.trees.find((t) => t.target === BOMB)!;
const ready = { state: "ready", driver: "Test GPU" } as const;
const answer = (extra: Partial<PlayerAnswer> = {}): PlayerAnswer => ({ state: ready, generation: 1, overlay: [], superseded: false, overlay_ms: 1, reply_ms: 1, loaded: { effect: BOMB, notes: {} }, ...extra });

/** A frame as the bridge sends it: 16-byte header, 32-byte helper header, a fake JPEG. */
function frameBytes(counter: number, generation: number, opts: { time?: number; coverage?: number; flags?: number } = {}) {
  const buffer = new ArrayBuffer(FRAME_PREFIX + 32 + 4);
  const v = new DataView(buffer);
  [0x44, 0x4d, 0x42, 0x46].forEach((b, i) => v.setUint8(i, b));
  v.setUint32(4, counter, true);
  v.setFloat64(8, Date.now(), true);
  v.setUint32(16, counter, true);
  v.setUint32(20, generation, true);
  v.setFloat32(24, opts.time ?? counter / 30, true);
  v.setUint16(32, 640, true);
  v.setUint16(34, 360, true);
  v.setFloat32(36, opts.coverage ?? 0.2, true);
  v.setUint8(40, opts.flags ?? 0);
  return buffer;
}

function mockBridge() {
  const frames: ArrayBuffer[] = [];
  let handler: ((e: PlayerEvent) => void) | null = null;
  const drawn: PlayerFrame[] = [];
  const bridge = {
    play: vi.fn(async (_p: Project, _t: string, _e: EffectEdit, _v: unknown) => answer()),
    edit: vi.fn(async (_p: Project, _t: string, _e: EffectEdit) => answer({ generation: 2 })),
    control: vi.fn(async (_c: { command: string }) => answer({ loaded: undefined })),
    stop: vi.fn(async () => undefined),
    frame: vi.fn(async (after: number) => {
      const next = frames.findIndex((f) => new DataView(f).getUint32(4, true) > after);
      if (next >= 0) {
        // A burst: everything waiting, the newest wins (as the Rust slot does).
        const newest = frames.splice(0).pop()!;
        return newest;
      }
      await new Promise((r) => setTimeout(r, 10));
      return new ArrayBuffer(0);
    }),
    listen: vi.fn((h: (e: PlayerEvent) => void) => {
      handler = h;
      return () => { handler = null; };
    }),
    draw: vi.fn(async (_c: HTMLCanvasElement, f: PlayerFrame) => { drawn.push(f); }),
  };
  return { bridge: bridge as unknown as PlayerBridge & typeof bridge, frames, drawn, emit: (e: PlayerEvent) => act(() => handler?.(e)) };
}

beforeEach(() => {
  localStorage.clear();
  resetSessionView();
});

describe("EffectPlayer", () => {
  it("starts with the saved frame rate and session view, then draws only the newest frame", async () => {
    localStorage.setItem(FPS_KEY, "144");
    const m = mockBridge();
    render(<EffectPlayer project={project} tree={tree} edit={{ hue: 115 }} bridge={m.bridge} />);
    expect(screen.getByRole("status")).toHaveTextContent("Starting the effect player…");
    await waitFor(() => expect(m.bridge.play).toHaveBeenCalled());
    const [, target, edit, view] = m.bridge.play.mock.calls[0];
    expect(target).toBe(BOMB);
    expect(edit).toEqual({ hue: 115 });
    expect(view).toMatchObject({ fps: 144, compare: false, loop: true, speed: 1, background: "0b0c10", brightness: 0 });
    await screen.findByRole("img", { name: /Moving preview of .*your version/ });
    m.frames.push(frameBytes(1, 1), frameBytes(2, 1), frameBytes(3, 1, { time: 0.5 }));
    await waitFor(() => expect(m.drawn.length).toBeGreaterThan(0));
    expect(m.drawn.map((f) => f.counter)).toEqual([3]);
    await waitFor(() => expect(screen.getByText("0.50 s")).toBeInTheDocument());
    expect(screen.getByText("Yours")).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Frame rate" })).toHaveValue("144");
  });

  it("an invalid or unreadable saved frame rate falls back to 30", () => {
    localStorage.setItem(FPS_KEY, "75");
    expect(savedFps()).toBe(30);
    localStorage.setItem(FPS_KEY, "nonsense");
    expect(savedFps()).toBe(30);
    const get = vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => { throw new Error("blocked"); });
    expect(savedFps()).toBe(30);
    get.mockRestore();
    localStorage.setItem(FPS_KEY, "60");
    expect(savedFps()).toBe(60);
  });

  it("a refused frame rate plays at what the helper takes and keeps the saved preference", async () => {
    const m = mockBridge();
    m.bridge.control.mockImplementation(async (c: { command: string }) =>
      c.command === "fps" ? answer({ loaded: undefined, notice: "This effect player cannot play at 144 frames per second here, so it plays at 120." }) : answer({ loaded: undefined }),
    );
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    await screen.findByRole("img", { name: /Moving preview/ });
    fireEvent.change(screen.getByRole("combobox", { name: "Frame rate" }), { target: { value: "144" } });
    await screen.findByText(/plays at 120/);
    expect(m.bridge.control).toHaveBeenCalledWith({ command: "fps", value: 144 });
    expect(localStorage.getItem(FPS_KEY)).toBe("144");
    // Storage that throws does not break the choice.
    const set = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => { throw new Error("blocked"); });
    fireEvent.change(screen.getByRole("combobox", { name: "Frame rate" }), { target: { value: "60" } });
    await waitFor(() => expect(m.bridge.control).toHaveBeenCalledWith({ command: "fps", value: 60 }));
    set.mockRestore();
  });

  it("no helper: one quiet line, no player", async () => {
    const m = mockBridge();
    m.bridge.play.mockResolvedValue(answer({ state: { state: "unavailable", reason: "missing", message: "x" }, generation: undefined }));
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    const note = await screen.findByRole("note");
    expect(note).toHaveTextContent("The moving preview is not part of this copy of the app. The color strips below show your edit.");
    expect(screen.queryByRole("img")).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("no OpenGL 4.6: the helper's sentence, no error", async () => {
    const m = mockBridge();
    m.bridge.play.mockResolvedValue(answer({ state: { state: "unavailable", reason: "opengl", message: "OpenGL 4.6 is not available on this computer." }, generation: undefined }));
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    expect(await screen.findByRole("note")).toHaveTextContent("The moving preview cannot run on this computer: OpenGL 4.6 is not available on this computer. The color strips below show your edit.");
  });

  it("stopped after an error: one line and Try again, which plays again", async () => {
    const m = mockBridge();
    m.bridge.play.mockResolvedValueOnce(answer({ state: { state: "failed", message: "The effect player stopped again." }, generation: undefined }));
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("The effect player stopped again. The color strips below still show your edit.");
    // Drawn as a small button, not as text.
    expect(screen.getByRole("button", { name: "Try again" })).toHaveClass("extra-secondary", "small");
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await screen.findByRole("img", { name: /Moving preview/ });
    expect(m.bridge.play).toHaveBeenCalledTimes(2);
  });

  it("the helper dying later: a restarted line, then failed on the event", async () => {
    const m = mockBridge();
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    await screen.findByRole("img", { name: /Moving preview/ });
    m.emit({ type: "restarted", message: "The effect player stopped unexpectedly. It was started again." });
    expect(await screen.findByText(/It was started again/)).toBeInTheDocument();
    m.emit({ type: "failed", message: "The effect player stopped again." });
    expect(await screen.findByRole("alert")).toHaveTextContent("stopped again");
  });

  it("what happened stands in the picture, above the controls under it, until a control is used or another effect plays", async () => {
    const m = mockBridge(), other = effectTrees.trees.find((t) => t.target !== BOMB)!;
    const page = (shown: typeof tree) => <EffectPlayer project={project} tree={shown} edit={{}} bridge={m.bridge} />;
    const { rerender } = render(page(tree));
    await screen.findByRole("img", { name: /Moving preview/ });
    const said = () => screen.queryByText(PLAYER_FILE_LINES[0]);
    m.emit({ type: "restarted", message: PLAYER_FILE_LINES[0] });
    expect(said()!.closest(".effects-player-stage")).not.toBeNull();
    expect(said()).toHaveAttribute("role", "status");
    fireEvent.click(screen.getByRole("button", { name: "Pause" }));
    await waitFor(() => expect(said()).toBeNull());
    m.emit({ type: "restarted", message: PLAYER_FILE_LINES[0] });
    m.bridge.play.mockResolvedValue(answer({ notice: "Your own file for a.vpcf could not be read." }));
    rerender(page(other));
    expect((await screen.findByText(/^Your own file for/)).closest(".effects-player-stage")).not.toBeNull();
    expect(said()).toBeNull();
    m.bridge.play.mockResolvedValue(answer());
    rerender(page(tree));
    await waitFor(() => expect(screen.queryByText(/^Your own file for/)).toBeNull());
  });

  it("a refused command shows one line and keeps the picture", async () => {
    const m = mockBridge();
    m.bridge.play.mockResolvedValue(answer({ error: "The effect was not found." }));
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    expect(await screen.findByText("The preview could not show this: The effect was not found.")).toBeInTheDocument();
    expect(screen.getByRole("img", { name: /Moving preview/ })).toBeInTheDocument();
  });

  it("edits while dragging: one call at a time, the newest edit wins", async () => {
    const m = mockBridge();
    let finish: (a: PlayerAnswer) => void = () => undefined;
    m.bridge.edit.mockImplementation(() => new Promise<PlayerAnswer>((r) => { finish = r; }));
    const { rerender } = render(<EffectPlayer project={project} tree={tree} edit={{ hue: 10 }} bridge={m.bridge} />);
    await screen.findByRole("img", { name: /Moving preview/ });
    rerender(<EffectPlayer project={project} tree={tree} edit={{ hue: 20 }} bridge={m.bridge} />);
    await waitFor(() => expect(m.bridge.edit).toHaveBeenCalledTimes(1));
    expect(screen.getByText("Updating yours…")).toBeInTheDocument();
    for (const hue of [30, 40, 50]) rerender(<EffectPlayer project={project} tree={tree} edit={{ hue }} bridge={m.bridge} />);
    await new Promise((r) => setTimeout(r, 40));
    expect(m.bridge.edit).toHaveBeenCalledTimes(1);
    await act(async () => finish(answer({ generation: 2 })));
    await waitFor(() => expect(m.bridge.edit).toHaveBeenCalledTimes(2));
    expect(m.bridge.edit.mock.calls[1][2]).toEqual({ hue: 50 });
    await act(async () => finish(answer({ generation: 3 })));
    await waitFor(() => expect(screen.queryByText("Updating yours…")).toBeNull());
    expect(m.bridge.play).toHaveBeenCalledTimes(1);
  });

  it("an edit that changes and comes back while one is on its way leaves no updating label", async () => {
    const m = mockBridge();
    let finish: (a: PlayerAnswer) => void = () => undefined;
    m.bridge.edit.mockImplementation(() => new Promise<PlayerAnswer>((r) => { finish = r; }));
    const { rerender } = render(<EffectPlayer project={project} tree={tree} edit={{ hue: 10 }} bridge={m.bridge} />);
    await screen.findByRole("img", { name: /Moving preview/ });
    rerender(<EffectPlayer project={project} tree={tree} edit={{ hue: 20 }} bridge={m.bridge} />);
    await waitFor(() => expect(m.bridge.edit).toHaveBeenCalledTimes(1));
    expect(screen.getByText("Updating yours…")).toBeInTheDocument();
    // The edit moves on and comes back to what is already on its way: the waiting call has nothing to send.
    for (const hue of [30, 20]) rerender(<EffectPlayer project={project} tree={tree} edit={{ hue }} bridge={m.bridge} />);
    await new Promise((r) => setTimeout(r, 40));
    await act(async () => finish(answer({ generation: 2 })));
    await waitFor(() => expect(screen.queryByText("Updating yours…")).toBeNull());
    expect(m.bridge.edit).toHaveBeenCalledTimes(1);
  });

  it("controls send their commands; compare labels both halves", async () => {
    const m = mockBridge();
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    await screen.findByRole("img", { name: /Moving preview/ });
    fireEvent.click(screen.getByRole("button", { name: "Pause" }));
    expect(m.bridge.control).toHaveBeenLastCalledWith({ command: "pause" });
    fireEvent.click(screen.getByRole("button", { name: "Play" }));
    expect(m.bridge.control).toHaveBeenLastCalledWith({ command: "resume" });
    fireEvent.click(screen.getByRole("button", { name: "Loop" }));
    expect(m.bridge.control).toHaveBeenLastCalledWith({ command: "loop", on: false });
    fireEvent.click(screen.getByRole("radio", { name: "¼×" }));
    expect(m.bridge.control).toHaveBeenLastCalledWith({ command: "speed", value: 0.25 });
    fireEvent.click(screen.getByRole("checkbox", { name: "Compare with the game effect" }));
    expect(m.bridge.control).toHaveBeenLastCalledWith({ command: "compare", on: true });
    expect(screen.getByText("Game")).toBeInTheDocument();
    expect(screen.getByRole("img", { name: /the game's version on the left, yours on the right/ })).toBeInTheDocument();
    expect(screen.getByText("The game's version and yours play in step.")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("radio", { name: "Slate background" }));
    expect(m.bridge.control).toHaveBeenLastCalledWith({ command: "background", color: "2a2e3a" });
    expect(screen.getAllByRole("radio", { name: /background/ })).toHaveLength(2);
    fireEvent.change(screen.getByRole("slider", { name: "View brightness" }), { target: { value: "2.5" } });
    expect(m.bridge.control).toHaveBeenLastCalledWith({ command: "brightness", stops: 2.5 });
    fireEvent.click(screen.getByRole("button", { name: "Fit to effect" }));
    expect(m.bridge.control).toHaveBeenLastCalledWith({ command: "fit" });
    fireEvent.click(screen.getByRole("button", { name: "Reset view" }));
    expect(m.bridge.control).toHaveBeenLastCalledWith({ command: "reset_view" });
    // Drag, wheel and keys: deltas summed per animation frame.
    const picture = screen.getByRole("img", { name: /Moving preview/ });
    fireEvent.pointerDown(picture, { clientX: 10, clientY: 10, pointerId: 1 });
    fireEvent.pointerMove(picture, { clientX: 20, clientY: 6, pointerId: 1 });
    fireEvent.pointerMove(picture, { clientX: 30, clientY: 6, pointerId: 1 });
    fireEvent.pointerUp(picture, { pointerId: 1 });
    await waitFor(() => expect(m.bridge.control).toHaveBeenCalledWith({ command: "orbit", dx: 20, dy: 4 }));
    fireEvent.wheel(picture, { deltaY: -200 });
    await waitFor(() => expect(m.bridge.control).toHaveBeenCalledWith({ command: "zoom", steps: 2 }));
    fireEvent.keyDown(picture, { key: "ArrowLeft" });
    await waitFor(() => expect(m.bridge.control).toHaveBeenCalledWith({ command: "orbit", dx: -12, dy: 0 }));
    // The session keeps these choices for the next effect shown (not the project).
    const { unmount } = render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={mockBridge().bridge} />);
    unmount();
  });

  it("the session remembers the view choices; leaving stops the helper", async () => {
    const m = mockBridge();
    const first = render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    await screen.findByRole("img", { name: /Moving preview/ });
    fireEvent.click(screen.getByRole("checkbox", { name: "Compare with the game effect" }));
    fireEvent.click(screen.getByRole("radio", { name: "½×" }));
    first.unmount();
    expect(m.bridge.stop).toHaveBeenCalled();
    const n = mockBridge();
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={n.bridge} />);
    await waitFor(() => expect(n.bridge.play).toHaveBeenCalled());
    expect(n.bridge.play.mock.calls[0][3]).toMatchObject({ compare: true, speed: 0.5 });
    expect(localStorage.length).toBe(0);
  });

  it("a finished effect offers Play again, which restarts it", async () => {
    const m = mockBridge();
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    await screen.findByRole("img", { name: /Moving preview/ });
    m.emit({ type: "finished", generation: 1 });
    fireEvent.click(await screen.findByRole("button", { name: "Play again" }));
    expect(m.bridge.control).toHaveBeenLastCalledWith({ command: "restart" });
  });

  it("says so when nothing can be drawn instead of a black box", async () => {
    const m = mockBridge();
    m.bridge.play.mockResolvedValue(answer({ loaded: { bounds: { empty: true }, notes: { cannotShow: ["This effect only gives off light, which has nothing to light here."] } } }));
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    expect(await screen.findByText("Nothing to draw here")).toBeInTheDocument();
    expect(screen.getAllByText("This effect only gives off light, which has nothing to light here.").length).toBeGreaterThan(0);
  });

  it("an edit made while the player starts is sent once it plays", async () => {
    const m = mockBridge();
    let started: (a: PlayerAnswer) => void = () => undefined;
    m.bridge.play.mockImplementation(() => new Promise<PlayerAnswer>((r) => { started = r; }));
    const { rerender } = render(<EffectPlayer project={project} tree={tree} edit={{ hue: 10 }} bridge={m.bridge} />);
    await waitFor(() => expect(m.bridge.play).toHaveBeenCalled());
    rerender(<EffectPlayer project={project} tree={tree} edit={{ hue: 99 }} bridge={m.bridge} />);
    expect(m.bridge.edit).not.toHaveBeenCalled();
    await act(async () => started(answer()));
    await waitFor(() => expect(m.bridge.edit).toHaveBeenCalledTimes(1));
    expect(m.bridge.edit.mock.calls[0][2]).toEqual({ hue: 99 });
  });

  it("a refused play (effects not loaded, the game changed) stops with one line and Try again", async () => {
    const m = mockBridge();
    m.bridge.play.mockRejectedValueOnce({ message: "The game files changed since the effects were loaded. Click Reload assets in Extras" });
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    expect(await screen.findByRole("alert")).toHaveTextContent("The game files changed since the effects were loaded.");
    expect(screen.getByRole("button", { name: "Try again" })).toBeInTheDocument();
  });

  it("pulls at most one frame per animation frame, whatever the stream's rate", async () => {
    const ticks: (() => void)[] = [];
    const raf = vi.spyOn(window, "requestAnimationFrame").mockImplementation((cb) => { ticks.push(() => cb(performance.now())); return ticks.length; });
    const m = mockBridge();
    let n = 0;
    m.bridge.frame.mockImplementation(async () => frameBytes(++n, 1)); // a frame is always waiting (a fast stream)
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    await waitFor(() => expect(m.bridge.frame).toHaveBeenCalled());
    let fired = 0;
    for (let i = 0; i < 10; i++) {
      await act(async () => { const due = ticks.splice(0); fired++; due.forEach((t) => t()); await new Promise((r) => setTimeout(r, 5)); });
    }
    expect(m.bridge.frame.mock.calls.length).toBeLessThanOrEqual(fired + 1);
    expect(m.drawn.length).toBeLessThanOrEqual(fired);
    raf.mockRestore();
  });

  it("a finished effect plays again when new frames come (an edit restarts it)", async () => {
    const m = mockBridge();
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    await screen.findByRole("img", { name: /Moving preview/ });
    m.frames.push(frameBytes(1, 1, { flags: 4 }));
    expect(await screen.findByRole("button", { name: "Play again" })).toBeInTheDocument();
    m.frames.push(frameBytes(2, 1));
    expect(await screen.findByRole("button", { name: "Pause" })).toBeInTheDocument();
  });

  it("a new effect loads in the same player", async () => {
    const m = mockBridge();
    const other = effectTrees.trees.find((t) => t.target !== BOMB)!;
    const { rerender } = render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    await screen.findByRole("img", { name: /Moving preview/ });
    rerender(<EffectPlayer project={project} tree={other} edit={{}} bridge={m.bridge} />);
    await waitFor(() => expect(m.bridge.play).toHaveBeenCalledTimes(2));
    expect(m.bridge.play.mock.calls[1][1]).toBe(other.target);
    expect(m.bridge.stop).not.toHaveBeenCalled();
  });
});

describe("notes and frames", () => {
  it("names what the preview cannot show, in plain words", () => {
    const loaded: PlayerLoaded = {
      notes: {
        untintedModels: { renderers: 2, parts: ["particles/a/ghost_bomb_model.vpcf_c"], note: "x" },
        decals: { renderers: 1, parts: ["particles/a/ghost_bomb_proj.vpcf_c"], surface: "floor", note: "x" },
        cannotShow: ["Parts placed on a character have no model here."],
      },
      compareNote: "They match particle for particle.",
    };
    expect(playerNotes(loaded, false)).toEqual([
      "3D model parts (ghost bomb model) are drawn without their colors here; in the game they keep their own colors.",
      "Decals are shown on a flat floor; in the game they also land on walls and slopes.",
      "Parts placed on a character have no model here.",
    ]);
    expect(playerNotes(loaded, true).at(-1)).toBe("They match particle for particle.");
    expect(playerNotes(null, false)).toEqual([]);
    expect(nothingToDraw({ bounds: { size: "1,1,1" } }, 0.3)).toBeNull();
    expect(nothingToDraw({ notes: { cannotShow: ["Only light."] } }, 0)).toBe("Only light.");
  });
  it("reads the frame layout", () => {
    const f = parseFrame(frameBytes(7, 3, { time: 1.25, coverage: 0.5, flags: 1 | 4 }))!;
    expect(f).toMatchObject({ counter: 7, sequence: 7, generation: 3, time: 1.25, width: 640, height: 360, coverage: 0.5, compare: true, paused: false, finished: true });
    expect(f.jpeg.byteLength).toBe(4);
    expect(parseFrame(new ArrayBuffer(0))).toBeNull();
  });
});

describe("the backend's line and the page's sentence, in either language", () => {
  afterEach(async () => {
    cleanup();
    await act(() => setLanguage("en"));
    localStorage.removeItem(MIRROR_KEY);
  });

  it("a game update while the preview is open: the lines the backend sends, translated", async () => {
    expect(missingInRust(PLAYER_FILE_LINES, ["src-tauri/src/effect_player.rs"])).toEqual([]);
    const [again, changing] = PLAYER_FILE_LINES;
    const m = mockBridge();
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    await screen.findByRole("img", { name: /Moving preview/ });
    m.emit({ type: "restarted", message: again });
    const line = await screen.findByText(again);
    await act(() => setLanguage("zh-CN"));
    expect(line).toHaveTextContent("预览打开期间游戏文件发生了变化，因此预览已重新启动。");
    m.emit({ type: "failed", message: changing });
    const alert = await screen.findByRole("alert");
    expect(alert.querySelector("span")!.textContent).toBe("游戏文件正在变化，预览暂时无法读取。请在游戏更新完成后重试。下方的颜色条仍会显示你的编辑。");
    await act(() => setLanguage("en"));
    expect(alert.querySelector("span")!.textContent).toBe(`${changing} The color strips below still show your edit.`);
  });

  it("a refused play without a final stop reads as two sentences", async () => {
    const m = mockBridge();
    m.bridge.play.mockRejectedValue({ message: EFFECTS_GAME_CHANGED });
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    const alert = await screen.findByRole("alert");
    expect(alert.querySelector("span")!.textContent).toBe(`${EFFECTS_GAME_CHANGED}. The color strips below still show your edit.`);
    await act(() => setLanguage("zh-CN"));
    expect(alert.querySelector("span")!.textContent).toBe(`${EFFECTS_GAME_CHANGED}. 下方的颜色条仍会显示你的编辑。`);
  });

  it("the list-not-loaded line reads as two sentences", async () => {
    const m = mockBridge();
    m.bridge.play.mockRejectedValue({ message: EFFECTS_NOT_LOADED });
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    const alert = await screen.findByRole("alert");
    expect(alert.querySelector("span")!.textContent).toBe("The effect list is not loaded. Open Extras → Effects again. The color strips below still show your edit.");
    await act(() => setLanguage("zh-CN"));
    expect(alert.querySelector("span")!.textContent).toBe("特效列表尚未加载，请重新打开“附加内容 → 特效”。下方的颜色条仍会显示你的编辑。");
  });

  it("a play refused because the effect list is not loaded asks the page to load it, and plays again once it is", async () => {
    const m = mockBridge();
    m.bridge.play.mockRejectedValueOnce({ message: EFFECTS_NOT_LOADED });
    const unlisted = vi.fn();
    const view = render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} listed={1} onUnlisted={unlisted} />);
    await screen.findByRole("alert");
    expect(unlisted).toHaveBeenCalledTimes(1);
    // The page's list answered again: the player plays by itself, no Try again needed.
    view.rerender(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} listed={2} onUnlisted={unlisted} />);
    await waitFor(() => expect(m.bridge.play).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
    // A new answer while it plays starts nothing.
    view.rerender(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} listed={3} onUnlisted={unlisted} />);
    await act(() => new Promise((r) => setTimeout(r, 30)));
    expect(m.bridge.play).toHaveBeenCalledTimes(2);
  });

  it("the helper's failure without a final stop reads as two sentences", async () => {
    const m = mockBridge();
    m.bridge.play.mockResolvedValue(answer({ state: { state: "failed", message: "The effect player stopped (exit code 3)" }, generation: undefined }));
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    const alert = await screen.findByRole("alert");
    expect(alert.querySelector("span")!.textContent).toBe("The effect player stopped (exit code 3). The color strips below still show your edit.");
  });

  it("the helper's reason it cannot run, without a final stop, ends the page's sentence", async () => {
    const m = mockBridge();
    m.bridge.play.mockResolvedValue(answer({ state: { state: "unavailable", reason: "opengl", message: "OpenGL 4.6 is missing" }, generation: undefined }));
    render(<EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} />);
    const note = await screen.findByRole("note");
    expect(note.textContent).toBe("The moving preview cannot run on this computer: OpenGL 4.6 is missing. The color strips below show your edit.");
    await act(() => setLanguage("zh-CN"));
    expect(note.textContent).toBe("动态预览无法在此电脑上运行：OpenGL 4.6 is missing。下方的颜色条会显示你的编辑。");
  });

  it("names the untinted model parts with the list mark", async () => {
    const loaded: PlayerLoaded = { notes: { untintedModels: { renderers: 2, parts: ["particles/a/one_model.vpcf_c", "particles/a/two_model.vpcf_c"], note: "x" } } };
    expect(playerNotes(loaded, false)[0]).toContain("(one model, two model)");
    await setLanguage("zh-CN");
    expect(playerNotes(loaded, false)[0]).toContain("one model、two model");
  });
});

describe("The player's stage", () => {
  // The canvas inside has its own size (320 x 180 until the first frame): the stage must not shrink to it.
  it("takes its frame's width, at most what keeps its 16:9 height under the limit, centred", () => {
    const css = readFileSync("src/extras/effects.css", "utf8");
    const rule = css.match(/\.effects-player-stage \{[^}]*\}/)![0];
    expect(rule).toContain("width: min(100%, calc((62vh - var(--studio-foot-h, 0px)) * 16 / 9))");
    expect(rule).toContain("aspect-ratio: 16 / 9");
    expect(rule).toContain("margin-inline: auto");
    expect(rule).not.toMatch(/max-height/);
    expect(css).toMatch(/\.effects-player-stage canvas \{[^}]*width: 100%; height: 100%/);
  });
});

describe("The notes under the player's control row", () => {
  afterEach(() => vi.restoreAllMocks());

  it("count with their whole height for the view, and end above the page's foot bar in a box that scrolls", async () => {
    const m = mockBridge();
    const isNotes = (e: Element) => e.classList.contains("effects-player-notes");
    // 700 px of player: 230 of view, 420 of rows, and a notes box of 50 that holds 250.
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(function (this: HTMLElement) { return isNotes(this) ? 50 : this.classList.contains("effects-player-stage") ? 230 : this.classList.contains("effects-player") ? 700 : 0; });
    vi.spyOn(Element.prototype, "scrollHeight", "get").mockImplementation(function (this: Element) { return isNotes(this) ? 250 : 0; });
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(1000);
    vi.spyOn(HTMLElement.prototype, "getClientRects").mockReturnValue([{}] as unknown as DOMRectList);
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) { return { top: isNotes(this) ? 880 : this.tagName === "MAIN" ? 0 : 180, height: 0 } as DOMRect; });
    render(<main style={{ "--studio-foot-h": "66px" } as React.CSSProperties}><EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} /></main>);
    await screen.findByRole("img", { name: /Moving preview of/ });
    const player = document.querySelector<HTMLElement>(".effects-player")!, notes = document.querySelector<HTMLElement>(".effects-player-notes")!;
    expect(player.style.getPropertyValue("--player-notes")).toBe("250px");
    // 1000 - 66 bar - 14 its margin - 180 top - (420 rows + 250 notes)
    expect(player.style.getPropertyValue("--room-to-bar")).toBe("70px");
    // 1000 - 66 bar - 880 top - 6
    expect(notes.style.getPropertyValue("--room-to-bar")).toBe("48px");
    expect(notes.dataset.room).toBe("");
    const css = readFileSync("src/extras/extrasStudio.css", "utf8");
    expect(css).toContain(".effects-player-notes[data-room] { max-height: calc(var(--room-to-bar) + max(0px, (30px - var(--room-to-bar)) * 9999)); overflow-y: auto; }");
  });
});

it.each(FAILURES)("a play that was refused offers Settings beside Try again where the help %s", async (_, page, there) => {
  const m = mockBridge(), open = vi.fn();
  m.bridge.play.mockRejectedValueOnce(archiveUnread(page));
  render(<SettingsDoor value={open}><EffectPlayer project={project} tree={tree} edit={{}} bridge={m.bridge} /></SettingsDoor>);
  const line = await screen.findByRole("alert"), button = expectBeside(line.parentElement!, there);
  expect(line).toHaveTextContent(ARCHIVE);
  if (button) { fireEvent.click(button); expect(open).toHaveBeenCalledTimes(1); }
  fireEvent.click(screen.getByRole("button", { name: "Try again" }));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Open Settings" })).toBeNull());
});
