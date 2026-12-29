import { useState } from "react";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { Project } from "../models";
import { askRow, failedRow } from "../askedRow";
import { ReloadDoorCard } from "./ReloadDoorCard";

const native = vi.hoisted(() => ({ prepareReloadDoor: vi.fn() }));
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), api: native }));
const dialog = vi.hoisted(() => ({ openFor: vi.fn() }));
vi.mock("../dialogs", async (original) => ({ ...(await original<typeof import("../dialogs")>()), openFor: dialog.openFor }));

const start = { original_model: "models/heroes_wip/doorman_v2/doorman.vmdl", meshes: { reload_door: "@disable" }, customization: { enabled: false } } as unknown as Project;

let failure: unknown;
function Card({ door, shown }: { door?: object; shown?: boolean }) {
  const [project, setProject] = useState<Project>(door ? ({ ...start, customization: { ...start.customization, reload_door: door } } as Project) : start);
  const run = async <T,>(_label: string, operation: () => Promise<T>) => operation().catch((error) => { failure = error; return undefined; });
  return (
    <>
      <ReloadDoorCard project={project} update={setProject} busy={false} run={run} fail={vi.fn()} shown={shown} />
      <output data-testid="stored">{JSON.stringify(project.customization.reload_door ?? null)}</output>
    </>
  );
}
const stored = () => JSON.parse(screen.getByTestId("stored").textContent!);
const radio = (name: string) => screen.getByRole("radio", { name });

describe("Objects: the reload door's one choice", () => {
  it("a project saved before the choice is left out, and says the outline goes too", () => {
    render(<Card />);
    expect(radio("Left out").getAttribute("aria-checked")).toBe("true");
    expect(screen.getByText("Nothing shows there: the game's door and its glowing outline are left out.")).toBeTruthy();
    expect(stored()).toBeNull();
  });

  it("draws the chosen option as chosen: checked and marked selected, the others not", () => {
    render(<Card />);
    fireEvent.click(radio("Your own object"));
    for (const [name, chosen] of [["Left out", false], ["The game's door", false], ["Your own object", true]] as const) {
      expect(radio(name).getAttribute("aria-checked"), name).toBe(String(chosen));
      expect(radio(name).classList.contains("selected"), name).toBe(chosen);
    }
  });

  it("the game's door is stored once, with its outline", () => {
    render(<Card />);
    fireEvent.click(radio("The game's door"));
    expect(stored()).toEqual({ show: "game_door" });
    expect(screen.getByText("The game's door shows, with its glowing outline.")).toBeTruthy();
  });

  it("your own object asks for a file, stores it and prepares it; the outline is left out", async () => {
    dialog.openFor.mockResolvedValueOnce("C:/objects/sign.glb");
    native.prepareReloadDoor.mockResolvedValueOnce({});
    render(<Card />);
    fireEvent.click(radio("Your own object"));
    expect(stored()).toEqual({ show: "own" });
    expect(screen.getByText("Your object shows where the door was, at a reload and at a parry. The glowing outline is left out.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Choose file…" }));
    await waitFor(() => expect(native.prepareReloadDoor).toHaveBeenCalledTimes(1));
    expect(native.prepareReloadDoor.mock.calls[0][1]).toBe("C:/objects/sign.glb");
    expect(stored()).toEqual({ show: "own", source: "C:/objects/sign.glb" });
    fireEvent.click(screen.getByRole("button", { name: "⟳ Turn round 90°" }));
    expect(stored()).toEqual({ show: "own", source: "C:/objects/sign.glb", fit: { turns: { turn: 1 } } });
  });

  it("is brought into sight by the help of its failure, once its tab is open", async () => {
    dialog.openFor.mockResolvedValueOnce("C:/objects/sign.glb");
    native.prepareReloadDoor.mockRejectedValueOnce({ kind: "validation", message: "The object's file could not be prepared" });
    const page = (shown: boolean) => <main><Card door={{ show: "own" }} shown={shown} /></main>;
    const view = render(page(true)), main = document.querySelector("main")!;
    Object.defineProperty(main, "clientHeight", { value: 500 });
    const rect = vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) { const top = this.classList.contains("objects-door") ? 900 - main.scrollTop : 0; return { top, bottom: top + 200, height: 200 } as DOMRect; });
    const frames = () => act(async () => { for (let i = 0; i < 4; i++) await new Promise((done) => requestAnimationFrame(done)); });
    try {
      fireEvent.click(screen.getByRole("button", { name: "Choose file…" }));
      await waitFor(() => expect(failure).toBeTruthy());
      view.rerender(page(false));
      await act(async () => askRow("The object's file could not be prepared", failedRow(failure))); await frames();
      expect(main.scrollTop).toBe(0);
      view.rerender(page(true)); await frames();
      expect(main.scrollTop).toBe(900 - (500 - 200) / 2);
    } finally { rect.mockRestore(); askRow(null); }
  });

  it("an unsupported file is refused before anything is stored", async () => {
    dialog.openFor.mockResolvedValueOnce("C:/objects/sign.txt");
    render(<Card door={{ show: "own" }} />);
    fireEvent.click(screen.getByRole("button", { name: "Choose file…" }));
    await waitFor(() => expect(screen.getByRole("alert")).toBeTruthy());
    expect(stored()).toEqual({ show: "own" });
  });
});
