/** Extras → Colors, ready for a click: a material's colors can be picked as soon as it is chosen,
 * on it or on another material; what the pointer is on is said and lit before the click; and a
 * new color shows as it is once it is chosen. The 3D view is a stub that records its props (no
 * WebGL here), and the images are small fake textures (jsdom has no 2D canvas): rows of blue,
 * blue, red and grey for every material but the belt, whose image is one flat color. */
import { useState } from "react";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../models";
import type { ComponentCatalog, HeroMaterialEntry } from "../components/AssetCatalog";
import { ExtrasWorkspace } from "./ExtrasPage";
import { clearExtraMediaCache } from "./media";
import { RANGE_DEFAULTS } from "./heroColorRanges";
import type { Highlight, ScenePick, ScenePoint } from "./ColorScene";
import reference from "../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json";

const native = vi.hoisted(() => ({ validateAssetPath: vi.fn(), previewExtra: vi.fn(), previewImage: vi.fn(), preview: vi.fn() }));
vi.mock("../api", async (original) => ({ ...(await original<typeof import("../api")>()), api: native }));
const texture = vi.hoisted(() => {
  const pixels = (rows: number[][], across: number) => {
    const image = { data: new Uint8ClampedArray(rows.flatMap((p) => Array.from({ length: across }, () => [...p, 255]).flat())), width: across, height: rows.length };
    return { width: image.width, height: image.height, scaled: false, full: image, small: image, source: null as unknown };
  };
  return { usual: pixels([[61, 111, 214], [61, 111, 214], [200, 50, 58], [128, 128, 128]], 4), flat: pixels([[240, 240, 240]], 1) };
});
vi.mock("./colorImages", async (original) => {
  const actual = await original<typeof import("./colorImages")>();
  return {
    ...actual,
    usePixels: (urls: Record<string, string>) => Object.fromEntries(Object.entries(urls).filter(([, url]) => url).map(([id]) => [id, id.endsWith("/belt.vmat_c") ? texture.flat : texture.usual])),
    useColorTextures: () => ({ textures: {}, selection: undefined, version: 0, stats: { lastMs: 0, updates: 0, size: "" } }),
  };
});
const at = (name: string) => `models/hero/materials/${name}.vmat_c`;
/** The coat and the boots can be picked on; the belt is one flat color, the hair holds eight
 * ranges already (in the projects below), the visor's colors cannot be changed, and the buckle
 * has a plain color and no image. */
const coat = at("coat"), boots = at("boots"), belt = at("belt"), hair = at("hair"), visor = at("visor"), buckle = at("buckle");
const onModel = [coat, boots, belt, hair, visor, buckle];
/** The scene: ready, one mesh per material (one object for as long as the meshes stay, as the
 * page keeps a loaded scene). */
const view = vi.hoisted(() => ({ meshes: [] as { material: string; target: string }[], scene: null as null | { of: unknown; packet: unknown }, props: null as null | Record<string, unknown> }));
vi.mock("./colorScenes", async (original) => {
  const actual = await original<typeof import("./colorScenes")>();
  const uvs = new Float32Array([0.1, 0.1, 0.1, 0.1, 0.1, 0.1]);
  return {
    ...actual,
    useScene: () => {
      if (view.scene?.of !== view.meshes) view.scene = { of: view.meshes, packet: { buffer: uvs.buffer, dataOffset: 0, metadata: { meshes: view.meshes.map((m) => ({ ...m, uvs: { offset: 0, count: 6 }, positions: { offset: 0, count: 6 } })), bounds: { min: [0, 0, 0], max: [1, 1, 2] } } } };
      return { status: "ready", message: "", scene: view.scene.packet };
    },
  };
});
vi.mock("./ColorScene", () => ({
  default: (props: Record<string, unknown>) => {
    view.props = props;
    return <div data-testid="scene" />;
  },
}));

const entry = (target: string, values: Partial<HeroMaterialEntry> = {}): HeroMaterialEntry => ({
  path: target.replace(/_c$/, ""), target, label: target.split("/").pop()!.replace(".vmat_c", ""), shader: "pbr.vfx",
  supported: true, reason: "", tint: [1, 1, 1], albedo: [1, 1, 1], tint_masked: false,
  color_texture: target.replace(".vmat_c", "_color.vtex_c"), used_by: [], shared: false, original_sha256: "a".repeat(64), ...values,
});
const catalog: ComponentCatalog = {
  hero_path: "", icons: [], audio: [], effects: [], animations: [], variants: [], animation_unavailable: null, warnings: [],
  materials: [
    entry(coat),
    entry(boots, { tint: null }),
    entry(belt),
    entry(hair),
    entry(visor, { supported: false, shader: "glass.vfx", reason: "visor uses the glass.vfx shader. Hero colors support pbr.vfx materials only." }),
    entry(buckle, { color_texture: null }),
  ],
};
const start = { ...reference.cases[1].expected, hero_name: "Hero", customization: { enabled: true, model_enabled: false } } as unknown as Project;
const row = (target: string, values: Record<string, unknown> = {}) => ({ enabled: true, target, original_sha256: "a".repeat(64), allow_shared: false, ...values });
const fullHair = row(hair, { ranges: Array.from({ length: 8 }, () => ({ enabled: true, ...RANGE_DEFAULTS })) });
const blueRange = { enabled: true, hue: 220, hue_width: 20, saturation_range: [0.36, 1] as [number, number], brightness_range: [0.39, 1] as [number, number], softness: 0, hue_shift: -176, saturation: 1.1, brightness: 1.05 };
/** A project with these saved rows (the hair's eight ranges always). */
const projectWith = (...rows: ReturnType<typeof row>[]) => ({ ...start, customization: { enabled: true, model_enabled: false, hero_materials: { enabled: true, materials: [...rows, fullHair] } } }) as unknown as Project;

function packet() {
  const head = new TextEncoder().encode(JSON.stringify({ mime_type: "image/png", details: {} }));
  const buffer = new ArrayBuffer(4 + head.length + 8);
  new DataView(buffer).setUint32(0, head.length, true);
  new Uint8Array(buffer, 4, head.length).set(head);
  return buffer;
}
beforeEach(() => {
  vi.clearAllMocks();
  clearExtraMediaCache();
  localStorage.clear();
  view.meshes = onModel.map((target) => ({ material: target.replace(/_c$/, ""), target }));
  view.props = null;
  native.previewExtra.mockResolvedValue(packet());
  native.previewImage.mockResolvedValue(new ArrayBuffer(8));
  vi.stubGlobal("URL", Object.assign(URL, { createObjectURL: vi.fn(() => "blob:test"), revokeObjectURL: vi.fn() }));
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
  // Every element is a 40 × 40 box: the 4 × 4 texture is drawn 10 × larger.
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue({ left: 0, top: 0, width: 40, height: 40, right: 40, bottom: 40, x: 0, y: 0, toJSON: () => ({}) } as DOMRect);
});
afterEach(() => { cleanup(); vi.restoreAllMocks(); });

function Harness({ project }: { project: Project }) {
  const [p, set] = useState(() => structuredClone(project));
  return (
    <>
      <ExtrasWorkspace project={p} update={set} disabled={false} catalog={{ ...catalog, hero_path: p.original_model }} fail={vi.fn()} />
      <output data-testid="saved">{JSON.stringify(p)}</output>
    </>
  );
}
const saved = () => JSON.parse(screen.getByTestId("saved").textContent!) as Project;
const rangesOf = (target: string) => saved().customization.hero_materials?.materials?.find((item) => item.target === target)?.ranges;
const list = () => screen.getByRole("listbox", { name: "Materials" });
const option = (name: RegExp) => within(list()).getByRole("option", { name });
const chosen = () => within(list()).getByRole("option", { selected: true });
const tab = (name: RegExp) => screen.getByRole("tab", { name });
const chooser = () => screen.queryByRole("group", { name: "Choose the new color" });
const readyBox = () => document.querySelector(".color-pick-box.ready");
const label = () => document.querySelector(".color-point-label");
const highlight = () => view.props!.highlight as Highlight | null;
/** The spot of a material's image in row `v` (0.1 and 0.3 blue, 0.6 red, 0.9 grey). */
const spot = (id: string, v: number): ScenePick => ({ id, mesh: onModel.indexOf(id), u: 0.1, v, x: 50, y: 60, w: 400 });
/** A click on the character. */
const click = (id: string, v = 0.1) => act(() => (view.props!.pick as (hit: ScenePick) => void)(spot(id, v)));
/** The pointer on the character: moving (read from one ray), or at rest (read as a click reads
 * it); null once it is on nothing. */
const point = (id: string | null, v = 0.1, rest = false) => act(() => (view.props!.point as (at: ScenePoint | null) => void)(id === null ? null : { ...spot(id, v), ...(rest ? { samples: [{ u: 0.1, v }] } : {}) }));
/** Types a new color into the open chooser (nothing is kept yet). */
function typeColor(hex: string) {
  const box = within(chooser()!).getByLabelText("New color hex color");
  fireEvent.change(box, { target: { value: hex } });
  fireEvent.blur(box);
}
const done = () => within(chooser()!).getByRole("button", { name: "Done" });
async function open(project: Project, material: RegExp) {
  render(<Harness project={project} />);
  fireEvent.click(screen.getByRole("tab", { name: /Colors/ }));
  fireEvent.click(option(material));
  await screen.findByTestId("scene");
  // Every material's image is read (its thumbnail shows): before that a click on it only says
  // the texture is still loading.
  await waitFor(() => { for (const name of [/coat/, /boots/, /belt/, /hair/]) expect(option(name).querySelector("img")).not.toBeNull(); });
}

describe("Colors: ready for a click", () => {
  it("is ready as soon as a material is chosen, and a click on a color opens its new color", async () => {
    await open(projectWith(), /coat/);
    // No button starts a pick: the character takes the click at once and says so.
    expect(view.props!.picking).toBe(true);
    expect(view.props!.point).toBeTypeOf("function");
    expect(readyBox()).toHaveTextContent("Ready. Point at the character: what a click recolors lights up. Click it and choose its new color here.");
    expect(screen.getByText("0 of 8 colors")).toBeInTheDocument();
    expect(screen.getByText("Click a color on coat")).toBeInTheDocument();
    expect(screen.getByText(/^Point at a color to see what a click recolors, then click it/)).toBeInTheDocument();
    click(coat);
    expect(readyBox()).toBeNull();
    expect(within(chooser()!).getByText("Now choose the new color.")).toBeInTheDocument();
    // Nothing to keep until the new color differs from the picked one.
    expect(done()).toBeDisabled();
    expect(within(chooser()!).getByText("Choose a color different from the picked one.")).toBeInTheDocument();
    typeColor("#E2B23A");
    expect(done()).toBeEnabled();
    expect(within(chooser()!).queryByText("Now choose the new color.")).not.toBeInTheDocument();
    expect(within(chooser()!).getByText("Enter keeps it · Esc cancels")).toBeInTheDocument();
    fireEvent.click(done());
    expect(rangesOf(coat)).toHaveLength(1);
    // Ready for the next color at once.
    expect(chooser()).toBeNull();
    expect(readyBox()).not.toBeNull();
    expect(screen.getByText("1 of 8 colors")).toBeInTheDocument();
    expect(view.props!.picking).toBe(true);
  });
  it("brings the hue strip of the color square into view when the chooser opens, and scrolls no more while the color is chosen", async () => {
    const seen: Element[] = [];
    const own = Object.getOwnPropertyDescriptor(Element.prototype, "scrollIntoView");
    Element.prototype.scrollIntoView = function (this: Element) { seen.push(this); };
    try {
      await open(projectWith(), /coat/);
      seen.length = 0;
      click(coat);
      expect(seen).toHaveLength(1);
      expect(seen[0]).toHaveClass("hue-only");
      expect(chooser()!.contains(seen[0])).toBe(true);
      typeColor("#E2B23A");
      expect(seen).toHaveLength(1);
    } finally {
      if (own) Object.defineProperty(Element.prototype, "scrollIntoView", own);
      else delete (Element.prototype as { scrollIntoView?: unknown }).scrollIntoView;
    }
  });
  it("keeps the new color with Enter, though not before it differs, nor from a text field or a button", async () => {
    await open(projectWith(), /coat/);
    click(coat);
    fireEvent.keyDown(document.body, { key: "Enter" });
    expect(chooser()).not.toBeNull();
    expect(rangesOf(coat)).toBeUndefined();
    typeColor("#E2B23A");
    // Enter in a text field belongs to the field, and on a button to the button.
    fireEvent.keyDown(within(chooser()!).getByLabelText("New color hex color"), { key: "Enter" });
    fireEvent.keyDown(within(chooser()!).getByRole("button", { name: "Cancel" }), { key: "Enter" });
    expect(chooser()).not.toBeNull();
    expect(rangesOf(coat)).toBeUndefined();
    fireEvent.keyDown(document.body, { key: "Enter" });
    expect(chooser()).toBeNull();
    expect(rangesOf(coat)).toHaveLength(1);
  });
  it("cancels with Esc, saves nothing, and is ready again", async () => {
    await open(projectWith(), /coat/);
    click(coat);
    typeColor("#E2B23A");
    fireEvent.keyDown(window, { key: "Escape" });
    expect(chooser()).toBeNull();
    expect(rangesOf(coat)).toBeUndefined();
    expect(readyBox()).not.toBeNull();
    expect(view.props!.picking).toBe(true);
  });
  it("ends an open pick when another tab is opened: kept with its new color, dropped without one", async () => {
    await open(projectWith(), /coat/);
    click(coat);
    typeColor("#E2B23A");
    fireEvent.click(tab(/^2\. Whole material/));
    expect(rangesOf(coat)).toHaveLength(1);
    fireEvent.click(tab(/^1\. Recolor parts/));
    expect(chooser()).toBeNull();
    expect(readyBox()).not.toBeNull();
    // A pick without a new color leaves nothing behind.
    click(coat, 0.6);
    expect(chooser()).not.toBeNull();
    fireEvent.click(tab(/^3\. Tint/));
    fireEvent.click(tab(/^1\. Recolor parts/));
    expect(chooser()).toBeNull();
    expect(rangesOf(coat)).toHaveLength(1);
  });
});

describe("Colors: a click on another material", () => {
  it("chooses the other material and picks its color there", async () => {
    await open(projectWith(), /coat/);
    click(boots);
    expect(chosen()).toHaveTextContent("boots");
    expect(highlight()).toMatchObject({ kind: "selection", id: boots });
    await waitFor(() => expect(chooser()).toHaveTextContent("This blue · selects 50% of boots."));
    typeColor("#E2B23A");
    fireEvent.click(done());
    expect(rangesOf(boots)).toHaveLength(1);
    expect(rangesOf(coat)).toBeUndefined();
  });
  it("drops a pick left open on the first material", async () => {
    await open(projectWith(), /coat/);
    click(coat);
    typeColor("#E2B23A");
    click(boots);
    // The new color belonged to the first pick: the pick on the other material starts from its own.
    expect(chosen()).toHaveTextContent("boots");
    expect(done()).toBeDisabled();
    expect(rangesOf(coat)).toBeUndefined();
  });
  it("picks another color of the same material instead, and keeps the new color already chosen", async () => {
    await open(projectWith(), /coat/);
    click(coat);
    typeColor("#E2B23A");
    click(coat, 0.6);
    expect(chooser()).toHaveTextContent("This red");
    expect(within(chooser()!).getByLabelText("New color hex color")).toHaveValue("#E2B23A");
    expect(done()).toBeEnabled();
    expect(rangesOf(coat)).toBeUndefined();
  });
  it("only chooses a material whose colors cannot be picked: one flat color, eight ranges, colors that cannot be changed, no image", async () => {
    await open(projectWith(), /coat/);
    click(belt);
    expect(chosen()).toHaveTextContent("belt");
    expect(chooser()).toBeNull();
    expect(screen.getByText("This material's image is one flat color, so there is no color in it to pick out.")).toBeInTheDocument();
    click(hair);
    expect(chosen()).toHaveTextContent("hair");
    expect(chooser()).toBeNull();
    expect(screen.getByText("A material holds at most 8 color ranges.")).toBeInTheDocument();
    click(visor);
    expect(chosen()).toHaveTextContent("visor");
    expect(chooser()).toBeNull();
    expect(screen.queryByRole("tablist", { name: "What to change" })).not.toBeInTheDocument();
    click(buckle);
    expect(chosen()).toHaveTextContent("buckle");
    expect(chooser()).toBeNull();
    expect(tab(/^1\. Recolor parts: not available$/)).toBeInTheDocument();
    expect(saved().customization.hero_materials?.materials).toHaveLength(1);
  });
  it("picks on another material from one whose own colors cannot be picked", async () => {
    await open(projectWith(), /belt/);
    // The flat material is not ready itself, but the character still takes a click for the others.
    expect(readyBox()).toBeNull();
    expect(screen.getByText("belt selected")).toBeInTheDocument();
    expect(view.props!.picking).toBe(true);
    click(belt);
    expect(chooser()).toBeNull();
    click(coat);
    expect(chosen()).toHaveTextContent("coat");
    expect(chooser()).not.toBeNull();
    fireEvent.keyDown(window, { key: "Escape" });
    // The same from a material whose colors cannot be changed at all.
    fireEvent.click(option(/visor/));
    expect(view.props!.picking).toBe(true);
    click(boots);
    expect(chosen()).toHaveTextContent("boots");
    expect(chooser()).not.toBeNull();
  });
  it("takes no click for a color while another tab of the flat material is open", async () => {
    await open(projectWith(), /belt/);
    fireEvent.click(screen.getByRole("button", { name: "Open Tint" }));
    expect(tab(/^3\. Tint/)).toHaveAttribute("aria-selected", "true");
    expect(view.props!.picking).toBe(false);
    expect(view.props!.point).toBeUndefined();
  });
  it("picks nothing on another material while a range picks its color again, and says so", async () => {
    await open(projectWith(row(coat, { ranges: [blueRange] })), /coat/);
    const card = screen.getByRole("group", { name: "Range 1" });
    fireEvent.click(within(card).getByRole("button", { name: "Pick another color on the character" }));
    expect(within(card).getByRole("button", { name: "Picking… click a color" })).toBeDisabled();
    expect(screen.getByText("Click the new color for Range 1.")).toBeInTheDocument();
    point(boots);
    expect(label()).toHaveTextContent("boots");
    expect(label()).toHaveTextContent("Another material: a click here picks nothing for Range 1.");
    click(boots);
    expect(chosen()).toHaveTextContent("coat");
    expect(chooser()).toBeNull();
    expect(screen.getByText("That part is boots: click coat to pick its color.")).toBeInTheDocument();
    // On the range's own material the click gives the range its color.
    point(coat, 0.6);
    expect(label()).toHaveTextContent("Click to use this color for Range 1.");
    click(coat, 0.6);
    expect(screen.queryByText("That part is boots: click coat to pick its color.")).not.toBeInTheDocument();
    typeColor("#00C040");
    fireEvent.click(done());
    const ranges = rangesOf(coat)!;
    expect(ranges).toHaveLength(1);
    expect(ranges[0].hue! > 340 || ranges[0].hue! < 20).toBe(true);
  });
});

describe("Colors: the explanations of a chosen material", () => {
  const PARTS = "Recolors the colors you pick and their close shades. The material's other colors stay as they are.";
  const WHOLE = "Sets the saturation and brightness of all the material's colors together.";
  const ORDER = "Applied in this order: recolored parts first, then the whole material, then the tint on top.";
  afterEach(() => localStorage.setItem("dmb.explanations", "full"));
  it("Short: one ? ends the tabs' line and tells about the open tab; Full: every explanation in its place", async () => {
    localStorage.setItem("dmb.explanations", "short");
    await open(projectWith(), /coat/);
    const editor = document.querySelector(".color-editor") as HTMLElement;
    for (const [name, own] of [[/Recolor parts/, PARTS], [/Whole material/, WHOLE + "For black clothes, set the tint to black or the brightness to 0%."], [/Tint/, "The color the game multiplies this material by."]] as const) {
      fireEvent.click(tab(name));
      const marks = editor.querySelectorAll(".studio-explain-button");
      expect(marks).toHaveLength(1);
      expect(marks[0].closest(".color-tabs-line")).toContainElement(screen.getByRole("tablist", { name: "What to change" }));
      fireEvent.focus(marks[0]);
      expect(screen.getByRole("note")).toHaveTextContent(own + ORDER);
      fireEvent.blur(marks[0]);
    }
    act(() => { localStorage.setItem("dmb.explanations", "full"); fireEvent.click(screen.getByRole("radio", { name: "Full" })); });
    expect(editor.querySelector(".studio-explain-button")).toBeNull();
    expect(screen.getByText(ORDER)).toBeVisible();
    expect(screen.getByText("The color the game multiplies this material by.")).toBeVisible();
    fireEvent.click(tab(/Whole material/));
    expect(screen.getByText(WHOLE)).toBeVisible();
    fireEvent.click(tab(/Recolor parts/));
    expect(screen.getByText(PARTS)).toBeVisible();
  });
});

describe("Colors: the open tab", () => {
  it("stays open when another material is chosen, where that material has it", async () => {
    await open(projectWith(), /coat/);
    fireEvent.click(tab(/^2\. Whole material/));
    // With another tab open a click on the character chooses a material, as before.
    expect(view.props!.picking).toBe(false);
    act(() => (view.props!.select as (id: string) => void)(hair));
    expect(chosen()).toHaveTextContent("hair");
    expect(tab(/^2\. Whole material/)).toHaveAttribute("aria-selected", "true");
    // A tab the next material does not have gives way to its first one; the material it was
    // opened on keeps it.
    fireEvent.click(option(/coat/));
    fireEvent.click(tab(/^3\. Tint/));
    fireEvent.click(option(/boots/));
    expect(tab(/^3\. Tint: not available$/)).toHaveAttribute("aria-selected", "false");
    expect(tab(/^1\. Recolor parts/)).toHaveAttribute("aria-selected", "true");
    fireEvent.click(option(/coat/));
    expect(tab(/^3\. Tint/)).toHaveAttribute("aria-selected", "true");
  });
});

describe("Colors: pointing before a click", () => {
  it("says at the pointer what a click recolors, lights it softly, and lets go when the pointer leaves", async () => {
    await open(projectWith(), /coat/);
    expect(label()).toBeNull();
    expect(highlight()).toBeNull();
    point(coat);
    expect(label()).toHaveAttribute("aria-hidden", "true");
    expect(label()).toHaveTextContent("This blue everywhere");
    expect(label()).toHaveTextContent("Click to choose its new color.");
    expect(highlight()).toMatchObject({ kind: "selection", id: coat, soft: true });
    expect(highlight()!.steady).toBeUndefined();
    // The legend under the view says the same, with the share once it is measured.
    await waitFor(() => expect(screen.getByText("what a click here recolors · 50% of coat")).toBeInTheDocument());
    expect(label()).toHaveTextContent("50% of coat");
    point(coat, 0.6);
    expect(label()).toHaveTextContent("This red everywhere");
    await waitFor(() => expect(screen.getByText("what a click here recolors · 25% of coat")).toBeInTheDocument());
    point(coat, 0.9);
    expect(label()).toHaveTextContent("It has no hue of its own, so it is given the new color.");
    point(null);
    expect(label()).toBeNull();
    expect(highlight()).toBeNull();
    expect(screen.queryByText(/^what a click here recolors/)).not.toBeInTheDocument();
    // Nothing was picked or saved by pointing.
    expect(chooser()).toBeNull();
    expect(rangesOf(coat)).toBeUndefined();
  });
  it("says what a click does: on another material, in place of the open pick, and after Esc", async () => {
    await open(projectWith(), /coat/);
    point(boots);
    expect(label()).toHaveTextContent("This blue everywhere");
    expect(label()).toHaveTextContent("Click to recolor boots: it becomes the chosen material.");
    expect(highlight()).toMatchObject({ kind: "selection", id: boots, soft: true });
    point(null);
    click(coat);
    // While the new color is chosen another color lights only once the pointer rests on it.
    point(coat, 0.6);
    expect(label()).toBeNull();
    point(coat, 0.6, true);
    expect(label()).toHaveTextContent("This red everywhere");
    expect(label()).toHaveTextContent("Click to pick this color instead.");
    // The pick is cancelled under the resting pointer: a click there is a new pick again.
    fireEvent.keyDown(window, { key: "Escape" });
    expect(label()).toHaveTextContent("Click to choose its new color.");
    expect(label()).not.toHaveTextContent("instead");
  });
  it("says nothing on what the open pick covers already", async () => {
    await open(projectWith(), /coat/);
    click(coat);
    point(coat, 0.3, true);
    expect(label()).toBeNull();
    // The pick's own light stays (not the soft one of the pointer).
    expect(highlight()).toMatchObject({ kind: "selection", id: coat, soft: false });
  });
  it("says why a click picks no color on a material, and that it chooses it", async () => {
    await open(projectWith(), /coat/);
    point(belt);
    expect(label()).toHaveTextContent("belt");
    expect(label()).toHaveTextContent("One flat color: there is no color in it to pick out. Click to choose it.");
    expect(highlight()).toBeNull();
    point(hair);
    expect(label()).toHaveTextContent("It already holds 8 color ranges. Click to choose it.");
    point(visor);
    expect(label()).toHaveTextContent("visor");
    expect(label()).toHaveTextContent("Its colors cannot be picked. Click to choose it.");
    point(buckle);
    expect(label()).toHaveTextContent("buckle");
    expect(label()).toHaveTextContent("Its colors cannot be picked. Click to choose it.");
    // On the chosen material itself there is nothing to add: the editor says why already.
    click(belt);
    point(belt);
    expect(label()).toBeNull();
    point(coat);
    expect(label()).toHaveTextContent("Click to recolor coat: it becomes the chosen material.");
  });
  it("does the same on the Texture tab, where the color is outlined in both images", async () => {
    await open(projectWith(), /coat/);
    fireEvent.click(screen.getByRole("radio", { name: "Texture" }));
    expect(readyBox()).toHaveTextContent("Ready. Point at the Game or Yours image: what a click recolors is outlined. Click it and choose its new color here.");
    expect(screen.getByText("Point at a color in the image to see what a click recolors, then click it.")).toBeInTheDocument();
    const image = document.querySelectorAll(".color-texture-stage")[0];
    fireEvent.pointerMove(image, { clientX: 5, clientY: 25 });
    await waitFor(() => expect(label()).toHaveTextContent("This red everywhere"));
    expect(label()).toHaveTextContent("Click to choose its new color.");
    expect(document.querySelectorAll("canvas.color-texture-selection.soft")).toHaveLength(2);
    await waitFor(() => expect(screen.getByText("what a click here recolors · 25% of coat")).toBeInTheDocument());
    fireEvent.pointerLeave(image);
    expect(label()).toBeNull();
    expect(document.querySelector("canvas.color-texture-selection")).toBeNull();
    // A click picks what was outlined; the pick's outline is not the soft one.
    fireEvent.click(image, { clientX: 5, clientY: 25 });
    expect(chooser()).toHaveTextContent("This red");
    expect(document.querySelectorAll("canvas.color-texture-selection")).toHaveLength(2);
    expect(document.querySelector("canvas.color-texture-selection.soft")).toBeNull();
  });
});

describe("Colors: the new color on the character", () => {
  it("lights what the pick covers until a new color is chosen, then shows the new color without the light", async () => {
    await open(projectWith(), /coat/);
    click(coat);
    expect(highlight()).toMatchObject({ kind: "selection", id: coat, soft: false });
    expect(highlight()!.key).toMatch(/^pick:/);
    expect(highlight()!.steady).toBeUndefined();
    expect(screen.getByText("Showing what this color covers")).toBeInTheDocument();
    await waitFor(() => expect(screen.getByText("what this color covers · 50% of coat")).toBeInTheDocument());
    const key = highlight()!.key;
    typeColor("#E2B23A");
    // The same highlight (it does not pulse again), let down to nothing after its pulses.
    expect(highlight()).toMatchObject({ kind: "selection", id: coat, key, steady: 0 });
    expect(screen.getByText("Showing its new color")).toBeInTheDocument();
    expect(screen.getByText("recolored now · 50% of coat")).toBeInTheDocument();
    expect(screen.queryByText("Showing what this color covers")).not.toBeInTheDocument();
    // What the pointer rests on meanwhile is lit as usual, and the new color shows again after.
    point(coat, 0.6, true);
    expect(highlight()).toMatchObject({ soft: true });
    expect(highlight()!.steady).toBeUndefined();
    point(null);
    expect(highlight()).toMatchObject({ key, steady: 0 });
    // Back to the picked color itself: there is no new color to show, so the light returns.
    typeColor("#3D6FD6");
    expect(highlight()!.steady).toBeUndefined();
    expect(screen.getByText("Showing what this color covers")).toBeInTheDocument();
    expect(done()).toBeDisabled();
  });
});

describe("Colors: before a material is chosen", () => {
  async function openPage(project: Project) {
    render(<Harness project={project} />);
    fireEvent.click(screen.getByRole("tab", { name: /Colors/ }));
    await screen.findByTestId("scene");
    await waitFor(() => { for (const name of [/coat/, /boots/, /belt/, /hair/]) expect(option(name).querySelector("img")).not.toBeNull(); });
  }
  it("is ready as well: pointing says what a click recolors, and the click chooses the material and opens its new color", async () => {
    await openPage(projectWith());
    expect(within(list()).queryByRole("option", { selected: true })).toBeNull();
    expect(view.props!.picking).toBe(true);
    expect(view.props!.point).toBeTypeOf("function");
    expect(screen.getByText("Click a color on the character")).toBeInTheDocument();
    expect(screen.getByText(/^Point at a color to see what a click recolors, then click it/)).toBeInTheDocument();
    expect(screen.getByText(/^Click a color on the character to recolor it, or pick one of the hero's materials in the list/)).toBeInTheDocument();
    point(coat, 0.1, true);
    expect(label()).toHaveTextContent("Click to recolor coat: it becomes the chosen material.");
    expect(highlight()).toMatchObject({ kind: "selection", id: coat, soft: true });
    click(coat);
    expect(chosen()).toHaveTextContent("coat");
    expect(within(chooser()!).getByText("Now choose the new color.")).toBeInTheDocument();
    typeColor("#E2B23A");
    fireEvent.click(done());
    expect(rangesOf(coat)).toHaveLength(1);
  });
  it("only chooses a material whose colors cannot be picked", async () => {
    await openPage(projectWith());
    point(belt, 0.1, true);
    expect(label()).toHaveTextContent("One flat color: there is no color in it to pick out. Click to choose it.");
    click(belt);
    expect(chosen()).toHaveTextContent("belt");
    expect(chooser()).toBeNull();
    expect(rangesOf(belt)).toBeUndefined();
  });
});

describe("Colors: a material whose color ranges are all in use", () => {
  it("says so in its tab and at the pointer, and a click on it picks nothing", async () => {
    await open(projectWith(), /hair/);
    const full = "All 8 of its color ranges are in use. Remove one to recolor another color.";
    expect(readyBox()).toBeNull();
    expect(screen.getByText(full)).toBeInTheDocument();
    point(hair, 0.1, true);
    expect(label()).toHaveTextContent("hair");
    expect(label()).toHaveTextContent(full);
    click(hair);
    expect(chooser()).toBeNull();
    expect(rangesOf(hair)).toHaveLength(8);
    // Another material's colors can still be picked from here.
    click(coat);
    expect(chosen()).toHaveTextContent("coat");
    expect(chooser()).not.toBeNull();
  });
});
