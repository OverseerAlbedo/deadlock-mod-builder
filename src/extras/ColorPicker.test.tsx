import { useState } from "react";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ColorPicker, squareKey } from "./ColorPicker";
import { RECENT_KEY, toHex } from "./colorMath";
import type { Rgb } from "./colorAdapter";

function Harness({ initial = null as Rgb | null, square = false, drag = undefined as ((active: boolean) => void) | undefined, note = "" }) {
  const [color, setColor] = useState<Rgb | null>(initial);
  return (
    <>
      <ColorPicker label="Tint" value={color ?? [0.8, 0.2, 0.1]} original={[0.8, 0.2, 0.1]} originalLabel="Game" originalNote={note} changed={Boolean(color)} disabled={false} onChange={setColor} onReset={() => setColor(null)} square={square} onDrag={drag} />
      <output data-testid="color">{color ? toHex(color) : "game"}</output>
    </>
  );
}
const shown = () => screen.getByTestId("color").textContent;
beforeEach(() => localStorage.clear());
afterEach(() => vi.restoreAllMocks());

describe("Tint picker", () => {
  it("shows the game color beside yours and goes back to it", () => {
    render(<Harness initial={[0, 0, 1]} />);
    expect(screen.getByRole("img", { name: "Game #CC331A, yours #0000FF" })).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Game color" }));
    expect(shown()).toBe("game");
    expect(screen.getByRole("button", { name: "Game color" })).toBeDisabled();
  });
  it("sets a typed hex color and puts invalid text back", () => {
    render(<Harness />);
    const hex = screen.getByLabelText("Tint hex color");
    fireEvent.focus(hex);
    fireEvent.change(hex, { target: { value: "5600d8" } });
    fireEvent.keyDown(hex, { key: "Enter" });
    expect(shown()).toBe("#5600D8");
    expect(hex).toHaveValue("#5600D8");
    fireEvent.focus(hex);
    fireEvent.change(hex, { target: { value: "#12" } });
    fireEvent.blur(hex);
    expect(shown()).toBe("#5600D8");
    expect(hex).toHaveValue("#5600D8");
    // A typed color is a recent color.
    expect(JSON.parse(localStorage.getItem(RECENT_KEY)!)).toEqual(["#5600D8"]);
  });
  it("edits with HSB or RGB sliders, typed values and keys", () => {
    render(<Harness initial={[1, 0, 0]} />);
    expect(screen.getByRole("slider", { name: "Tint hue" })).toHaveAttribute("aria-valuetext", "0°");
    fireEvent.focus(screen.getByLabelText("Tint hue value"));
    fireEvent.change(screen.getByLabelText("Tint hue value"), { target: { value: "120" } });
    fireEvent.keyDown(screen.getByLabelText("Tint hue value"), { key: "Enter" });
    expect(shown()).toBe("#00FF00");
    fireEvent.keyDown(screen.getByRole("slider", { name: "Tint brightness" }), { key: "Home" });
    expect(shown()).toBe("#000000");
    // Black keeps the hue: brightness back up returns the green.
    fireEvent.keyDown(screen.getByRole("slider", { name: "Tint brightness" }), { key: "End" });
    expect(shown()).toBe("#00FF00");
    fireEvent.click(screen.getByRole("radio", { name: "RGB" }));
    expect(screen.getByRole("slider", { name: "Tint green" })).toHaveAttribute("aria-valuetext", "255");
    fireEvent.change(screen.getByRole("slider", { name: "Tint red" }), { target: { value: "128" } });
    expect(shown()).toBe("#80FF00");
    fireEvent.keyDown(screen.getByRole("slider", { name: "Tint blue" }), { key: "ArrowRight", shiftKey: true });
    expect(shown()).toBe("#80FF01");
  });
  it("remembers the color a typed value or a key sets, not the one before", () => {
    render(<Harness initial={[1, 0, 0]} />);
    const box = screen.getByLabelText("Tint hue value");
    fireEvent.focus(box);
    fireEvent.change(box, { target: { value: "120" } });
    fireEvent.keyDown(box, { key: "Enter" });
    expect(JSON.parse(localStorage.getItem(RECENT_KEY)!)[0]).toBe("#00FF00");
    fireEvent.keyDown(screen.getByRole("slider", { name: "Tint brightness" }), { key: "Home" });
    expect(JSON.parse(localStorage.getItem(RECENT_KEY)!)[0]).toBe("#000000");
  });
  it("offers the recent colors and Black", () => {
    localStorage.setItem(RECENT_KEY, JSON.stringify(["#123456", "#ABCDEF"]));
    render(<Harness />);
    fireEvent.click(screen.getByRole("button", { name: "Use #ABCDEF" }));
    expect(shown()).toBe("#ABCDEF");
    expect(JSON.parse(localStorage.getItem(RECENT_KEY)!)).toEqual(["#ABCDEF", "#123456"]);
    fireEvent.click(screen.getByRole("button", { name: "Black" }));
    expect(shown()).toBe("#000000");
    expect(screen.getAllByRole("listitem").map((item) => item.querySelector("button")!.title)).toEqual(["#000000", "#ABCDEF", "#123456"]);
  });
  it("copies the hex value", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    render(<Harness initial={[0, 0, 1]} />);
    fireEvent.click(screen.getByRole("button", { name: "Copy #0000FF" }));
    expect(writeText).toHaveBeenCalledWith("#0000FF");
    expect(await screen.findByText("Copied")).toBeInTheDocument();
  });
});

describe("The picker with a color square", () => {
  const theSquare = () => screen.getByRole("slider", { name: "Tint saturation and brightness" });
  it("shows a square of saturation and brightness over the hue strip, and folds the sliders under Exact values", () => {
    render(<Harness initial={[1, 0, 0]} square note="The game's own color." />);
    expect(theSquare()).toHaveClass("color-square");
    expect(theSquare().closest(".color-picker")).toHaveClass("with-square");
    expect(theSquare()).toHaveAttribute("aria-valuetext", "Saturation 100%, brightness 100%");
    expect(theSquare()).toHaveAttribute("aria-valuenow", "100");
    expect(theSquare()).toHaveAttribute("tabindex", "0");
    // The hue strip stays in reach under the square, alone.
    const strip = screen.getByRole("slider", { name: "Tint hue" }).closest(".color-picker-sliders")!;
    expect(strip).toHaveClass("hue-only");
    expect(within(strip as HTMLElement).getAllByRole("slider")).toHaveLength(1);
    // Saturation, brightness and the HSB | RGB switch fold away, shut at first.
    const exact = screen.getByText("Exact values").closest("details")!;
    expect(exact).toHaveClass("color-picker-exact");
    expect(exact.open).toBe(false);
    exact.open = true;
    expect(within(exact).getByRole("radiogroup", { name: "Tint sliders" })).toBeInTheDocument();
    expect(within(exact).getByRole("slider", { name: "Tint saturation" })).toBeInTheDocument();
    expect(within(exact).getByRole("slider", { name: "Tint brightness" })).toBeInTheDocument();
    expect(within(exact).queryByRole("slider", { name: "Tint hue" })).not.toBeInTheDocument();
    expect(screen.getByLabelText("Tint hex color").closest(".color-picker-row")!.querySelector("[role=radiogroup]")).toBeNull();
    fireEvent.click(within(exact).getByRole("radio", { name: "RGB" }));
    expect(within(exact).getByRole("slider", { name: "Tint red" })).toBeInTheDocument();
    expect(screen.getByRole("slider", { name: "Tint hue" })).toBeInTheDocument();
    // What the original half shows is said when it is pointed at.
    expect(screen.getByTitle("The game's own color.")).toHaveTextContent("Game");
  });
  it("sets saturation and brightness at once with a press or a drag on the square", () => {
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue({ left: 0, top: 0, width: 200, height: 100, right: 200, bottom: 100, x: 0, y: 0, toJSON: () => ({}) } as DOMRect);
    const drag = vi.fn();
    render(<Harness initial={[1, 0, 0]} square drag={drag} />);
    // Half way across and a quarter down: saturation 50%, brightness 75% of the same hue.
    fireEvent.pointerDown(theSquare(), { button: 0, pointerId: 1, clientX: 100, clientY: 25 });
    expect(drag).toHaveBeenLastCalledWith(true);
    expect(shown()).toBe("#BF6060");
    expect(theSquare()).toHaveAttribute("aria-valuetext", "Saturation 50%, brightness 75%");
    fireEvent.pointerMove(theSquare(), { pointerId: 1, clientX: 250, clientY: 100 });
    // Past the edge stays at the edge: full saturation, no brightness.
    expect(theSquare()).toHaveAttribute("aria-valuetext", "Saturation 100%, brightness 0%");
    fireEvent.pointerMove(theSquare(), { pointerId: 1, clientX: 200, clientY: 50 });
    expect(shown()).toBe("#800000");
    fireEvent.pointerUp(theSquare(), { pointerId: 1 });
    expect(drag).toHaveBeenLastCalledWith(false);
    expect(drag).toHaveBeenCalledTimes(2);
    // The color the drag ended on is a recent color; a move after the release changes nothing.
    expect(JSON.parse(localStorage.getItem(RECENT_KEY)!)[0]).toBe("#800000");
    fireEvent.pointerMove(theSquare(), { pointerId: 1, clientX: 0, clientY: 0 });
    expect(shown()).toBe("#800000");
    // Only the main button drags.
    fireEvent.pointerDown(theSquare(), { button: 2, pointerId: 1, clientX: 0, clientY: 0 });
    expect(shown()).toBe("#800000");
    expect(drag).toHaveBeenCalledTimes(2);
  });
  it("moves the square's handle with the keys", () => {
    expect(squareKey("ArrowRight", false, 0.5, 0.5)).toEqual([0.51, 0.5]);
    expect(squareKey("ArrowLeft", true, 0.5, 0.5)).toEqual([0.4, 0.5]);
    expect(squareKey("ArrowUp", false, 0.5, 0.5)).toEqual([0.5, 0.51]);
    expect(squareKey("ArrowDown", true, 0.5, 0.5)).toEqual([0.5, 0.4]);
    // The ends hold.
    expect(squareKey("ArrowRight", true, 0.95, 0.5)).toEqual([1, 0.5]);
    expect(squareKey("ArrowDown", true, 0.5, 0.05)).toEqual([0.5, 0]);
    expect(squareKey("Home", false, 0.5, 0.5)).toEqual([0, 0.5]);
    expect(squareKey("End", false, 0.5, 0.5)).toEqual([1, 0.5]);
    expect(squareKey("Enter", false, 0.5, 0.5)).toBeNull();
    expect(squareKey("a", true, 0.5, 0.5)).toBeNull();
    render(<Harness initial={[1, 0, 0]} square />);
    fireEvent.keyDown(theSquare(), { key: "ArrowDown", shiftKey: true });
    expect(theSquare()).toHaveAttribute("aria-valuetext", "Saturation 100%, brightness 90%");
    fireEvent.keyDown(theSquare(), { key: "Home" });
    expect(theSquare()).toHaveAttribute("aria-valuenow", "0");
    expect(shown()).toBe("#E6E6E6");
    // A grey keeps the hue it came from: saturation back up returns the red.
    fireEvent.keyDown(theSquare(), { key: "End" });
    expect(shown()).toBe("#E60000");
    expect(JSON.parse(localStorage.getItem(RECENT_KEY)!)[0]).toBe("#E60000");
    // Other keys are left to the page.
    fireEvent.keyDown(theSquare(), { key: "Enter" });
    expect(shown()).toBe("#E60000");
  });
  it("keeps the sliders as they were where no square is asked for", () => {
    render(<Harness initial={[1, 0, 0]} />);
    expect(document.querySelector(".color-square")).toBeNull();
    expect(screen.queryByRole("slider", { name: "Tint saturation and brightness" })).not.toBeInTheDocument();
    expect(screen.queryByText("Exact values")).not.toBeInTheDocument();
    expect(document.querySelector(".color-picker")).not.toHaveClass("with-square");
    const sliders = document.querySelectorAll(".color-picker-sliders");
    expect(sliders).toHaveLength(1);
    expect(sliders[0]).not.toHaveClass("hue-only");
    for (const name of ["Tint hue", "Tint saturation", "Tint brightness"]) expect(within(sliders[0] as HTMLElement).getByRole("slider", { name })).toBeInTheDocument();
    // The HSB | RGB switch sits beside the hex box.
    expect(screen.getByLabelText("Tint hex color").closest(".color-picker-row")).toContainElement(screen.getByRole("radiogroup", { name: "Tint sliders" }));
  });
});
