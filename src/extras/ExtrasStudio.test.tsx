import { useState } from "react";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../models";
import type { ComponentCatalog } from "../components/AssetCatalog";
import { setLanguage } from "../i18n";
import { StudioModeProvider } from "../studio/Explanations";
import { ExtrasWorkspace } from "./ExtrasPage";
import { clearExtraMediaCache } from "./media";
import { forgetExtrasTabs } from "./extrasTabs";
import { NOTICES_ACCEPTED, acceptNotice, forgetReachNotices } from "../components/reachNotices";
import reference from "../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json";

// The Extras page in the studio design: the head, the boxes in two groups, the bottom bar, and
// the page's explanations under Full and Short.
const native = vi.hoisted(() => ({ validateAssetPath: vi.fn(), previewExtra: vi.fn(), itemCatalog: vi.fn(() => new Promise(() => undefined)) }));
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), api: native }));
vi.mock("./AudioPlayer", () => ({ AudioPlayer: () => <div /> }));

const initial = {
  ...reference.cases[1].expected,
  hero_name: "Test hero",
  customization: { enabled: true, icons: [{ source: "C:\\art\\star.png", target: "panorama/images/hero.vtex_c", enabled: true }] },
} as unknown as Project;
const catalog: ComponentCatalog = {
  hero_path: initial.original_model,
  icons: [
    { path: "panorama/images/hero.vtex_c", target: "panorama/images/hero.vtex_c", label: "Hero portrait", supported: true, width: 128, height: 128 },
    { path: "panorama/images/card.vtex_c", target: "panorama/images/card.vtex_c", label: "Hero card", supported: true, width: 280, height: 380 },
  ],
  audio: [{ path: "sounds/hero/voice.vsnd_c", target: "sounds/hero/voice.vsnd_c", label: "Voice line", supported: true, metadata: { duration: 1, channels: 1 } }],
  effects: [],
  animations: [],
  variants: [],
  animation_unavailable: null,
  warnings: [],
};
function Harness({ expert = false, review = vi.fn() }: { expert?: boolean; review?: () => void }) {
  const [p, set] = useState(structuredClone(initial));
  return (
    <StudioModeProvider expert={expert}>
      <ExtrasWorkspace project={p} update={set} disabled={false} catalog={catalog} fail={vi.fn()} reviewBuild={review} />
    </StudioModeProvider>
  );
}
const tabs = () => within(screen.getByRole("tablist", { name: "Extras categories" })).getAllByRole("tab");

beforeEach(() => {
  vi.clearAllMocks();
  clearExtraMediaCache();
  forgetExtrasTabs();
  native.previewExtra.mockReturnValue(new Promise(() => undefined));
});
afterEach(() => localStorage.removeItem("dmb.explanations"));

describe("Extras in the studio design", () => {
  it("says Map textures are off on this PC until their notice is accepted", () => {
    localStorage.removeItem(NOTICES_ACCEPTED); forgetReachNotices();
    const first = render(<Harness />);
    expect(document.getElementById("extras-tab-maps")!.querySelector(".studio-place-value")).toHaveTextContent(/^Off$/);
    first.unmount();
    acceptNotice("every-match");
    render(<Harness />);
    expect(document.getElementById("extras-tab-maps")!.querySelector(".studio-place-value")).not.toHaveTextContent(/^Off$/);
    localStorage.removeItem(NOTICES_ACCEPTED); forgetReachNotices();
  });

  it("puts the hero's mod first and what is applied for every hero last, each box with its count and changes", () => {
    render(<Harness />);
    const names = tabs().map((tab) => tab.querySelector(".studio-place-title")!.textContent);
    expect(names.slice(0, 7).filter((name) => name !== "Map textures")).toEqual(["Icons", "Sounds", "Effects", "Colors", "Objects", "Items"]);
    expect(screen.getByText("In the hero’s mod")).toBeInTheDocument();
    expect(screen.getByText("For every hero · applied on this PC")).toBeInTheDocument();
    const icons = document.getElementById("extras-tab-icons")!;
    expect(icons).toHaveTextContent("2 found · 1 changed");
    expect(icons.querySelector(".studio-place-value")).toHaveAttribute("title", "Contains replacements");
    expect(icons).toHaveAttribute("aria-controls", "extras-panel");
    expect(document.getElementById("extras-tab-objects")).toHaveAttribute("aria-controls", "extras-panel-objects");
    expect(document.getElementById("extras-tab-audio")).toHaveTextContent("1 found");
    expect(document.getElementById("extras-tab-audio")!.querySelector(".studio-place-value")).not.toHaveAttribute("title", "Contains replacements");
  });

  it("walks the boxes with the arrow keys across both groups, and a click by id still opens a tab", () => {
    render(<Harness />);
    fireEvent.click(document.getElementById("extras-tab-objects")!);
    expect(document.getElementById("extras-tab-objects")).toHaveAttribute("aria-selected", "true");
    fireEvent.keyDown(document.getElementById("extras-tab-objects")!, { key: "ArrowRight" });
    expect(document.getElementById("extras-tab-items")).toHaveAttribute("aria-selected", "true");
    expect(document.activeElement).toBe(document.getElementById("extras-tab-items"));
    fireEvent.keyDown(document.getElementById("extras-tab-items")!, { key: "Home" });
    expect(document.getElementById("extras-tab-icons")).toHaveAttribute("aria-selected", "true");
    // The app opens a tab this way.
    act(() => document.getElementById("extras-tab-colors")?.click());
    expect(document.getElementById("extras-tab-colors")).toHaveAttribute("aria-selected", "true");
  });

  it("ends the page with the bar: Pause all extras, Build options, then Build & install as the main button", () => {
    const review = vi.fn();
    render(<Harness review={review} />);
    const bar = document.querySelector(".studio-action-bar") as HTMLElement;
    expect(bar).toHaveTextContent("1 active change");
    const buttons = within(bar.querySelector(".studio-action-buttons") as HTMLElement).getAllByRole("button");
    expect(buttons.map((b) => b.textContent)).toEqual(["Pause all extras", "Build & install"]);
    const build = buttons[buttons.length - 1];
    expect(build).toHaveClass("primary");
    expect(build.querySelector("svg")).toBeNull();
    fireEvent.click(build);
    expect(review).toHaveBeenCalledTimes(1);
    expect(within(bar).getByText("Build options").closest("details")).toBeTruthy();
    // Reload assets sits in the head's card with the steps.
    const head = document.querySelector(".studio-head-card") as HTMLElement;
    expect(within(head).getByRole("button", { name: "Reload assets" })).toBeInTheDocument();
    expect(head).toHaveTextContent("Choose an asset");
  });

  it("folds the page's explanations behind a ? in Short and shows them in Full", () => {
    localStorage.setItem("dmb.explanations", "short");
    const short = render(<Harness expert />);
    expect(screen.queryByText("Portraits, abilities and character artwork.")).toBeNull();
    expect(screen.getByRole("button", { name: "Icons library" })).toHaveTextContent("?");
    expect(screen.getByRole("radiogroup", { name: "Explanations" })).toBeInTheDocument();
    short.unmount();
    localStorage.setItem("dmb.explanations", "full");
    render(<Harness expert />);
    expect(screen.getByText("Portraits, abilities and character artwork.")).toBeVisible();
  });

  it("names the two groups in Chinese", async () => {
    await act(async () => setLanguage("zh-CN"));
    try {
      render(<Harness />);
      expect(screen.getByText("在英雄的模组中")).toBeInTheDocument();
      expect(screen.getByText("适用于所有英雄 · 在本机应用")).toBeInTheDocument();
      expect(document.getElementById("extras-tab-icons")).toHaveTextContent("找到 2 个 · 已更改 1 项");
    } finally {
      await act(async () => setLanguage("en"));
    }
  });
});
