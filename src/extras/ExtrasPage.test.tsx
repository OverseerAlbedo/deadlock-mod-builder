import { useState } from "react";
import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../models";
import type { ComponentCatalog } from "../components/AssetCatalog";
import { ExtrasWorkspace } from "./ExtrasPage";
import { clearExtraMediaCache } from "./media";
import { NOT_A_PICTURE, NOT_A_PICTURE_STATUS, clearPictureChecks } from "./pictureChecks";
import reference from "../../src-tauri/crates/deadlock-project/tests/fixtures/reference.json";
const native = vi.hoisted(() => ({
  validateAssetPath: vi.fn(),
  previewExtra: vi.fn(),
  // Items reads the game's item list when its tab opens; it stays loading here.
  itemCatalog: vi.fn(() => new Promise(() => undefined)),
}));
vi.mock("../api", async (original) => ({
  ...(await original<typeof import("../api")>()),
  api: native,
}));
vi.mock("./AudioPlayer", () => ({
  AudioPlayer: ({ label, volume }: { label: string; volume: number }) => (
    <div data-testid={`player-${label}`}>{volume ?? 100}% audition</div>
  ),
}));
const original = "panorama/images/heroes/hero_test.vtex_c",
  sound = "sounds/heroes/test/voice.vsnd_c";
const initial = {
  ...reference.cases[1].expected,
  hero_name: "Test hero",
  customization: {
    enabled: true,
    future: { keep: 1 },
    physics: { enabled: true, source: "cloth.vmdl_c" },
  },
} as unknown as Project;
const catalog: ComponentCatalog = {
  hero_path: initial.original_model,
  icons: [
    {
      path: original,
      target: original,
      label: "Hero portrait",
      width: 128,
      height: 128,
      supported: true,
      original_sha256: "a".repeat(64),
    },
    {
      path: "panorama/images/atlas.vtex_c",
      target: "panorama/images/atlas.vtex_c",
      label: "Ability atlas",
      supported: false,
      reason: "This is a sprite sheet.",
    },
  ],
  audio: [
    {
      path: sound,
      target: sound,
      label: "Voice line",
      supported: true,
      shared: true,
      metadata: { duration: 2.5, channels: 1 },
      original_sha256: "b".repeat(64),
    },
  ],
  effects: [],
  animations: [],
  variants: [],
  animation_unavailable: null,
  warnings: [],
};
function packet(mime_type: string) {
  const h = new TextEncoder().encode(
    JSON.stringify({ mime_type, details: {} }),
  );
  const buffer = new ArrayBuffer(4 + h.length + 8);
  new DataView(buffer).setUint32(0, h.length, true);
  new Uint8Array(buffer, 4, h.length).set(h);
  return buffer;
}
beforeEach(() => {
  vi.clearAllMocks();
  clearExtraMediaCache();
  clearPictureChecks();
  native.validateAssetPath.mockImplementation(async (path) => path);
  native.previewExtra.mockImplementation(async ({ kind }) =>
    packet(kind === "icons" ? "image/png" : "audio/wav"),
  );
  vi.stubGlobal(
    "URL",
    Object.assign(URL, {
      createObjectURL: vi.fn(() => `blob:test`),
      revokeObjectURL: vi.fn(),
    }),
  );
});
function Harness({
  start = initial,
  busy = false,
  assets = catalog,
}: {
  start?: Project;
  busy?: boolean;
  assets?: ComponentCatalog;
}) {
  const [p, set] = useState(structuredClone(start));
  return (
    <>
      <ExtrasWorkspace
        project={p}
        update={set}
        disabled={busy}
        catalog={assets}
        fail={vi.fn()}
      />
      <output data-testid="saved">{JSON.stringify(p)}</output>
    </>
  );
}
const saved = () =>
  JSON.parse(screen.getByTestId("saved").textContent!) as Project;
async function drop(path: string) {
  const node = document.querySelector("[data-native-drop]");
  expect(node).toBeTruthy();
  await act(async () =>
    node!.dispatchEvent(new CustomEvent("dmb-file-drop", { detail: [path] })),
  );
}
describe("Extras workspace", () => {
  it("displays vector originals as preview-only images", async () => {
    native.previewExtra.mockResolvedValue(packet("image/svg+xml"));
    const target = "panorama/images/heroes/hero_names/abrams.vsvg_c";
    render(<ExtrasWorkspace project={initial} update={vi.fn()} disabled={false} fail={vi.fn()} catalog={{...catalog,icons:[{path:target,target,label:"Abrams logo",supported:false,reason:"Vector image: preview available. Replacing compiled vector artwork is not supported yet.",original_sha256:"c".repeat(64)}]}}/>);
    fireEvent.click(screen.getByRole("button",{name:/Abrams logo/}));
    expect(await screen.findByAltText(/icon preview/)).toHaveAttribute("src","blob:test");
    expect(screen.getByText(/Replacing compiled vector artwork/)).toBeInTheDocument();
    expect(screen.queryByText("Drop replacement here")).not.toBeInTheDocument();
  });
  it("enables replacement after a reload qualifies a previously view-only Panorama icon", async () => {
    const entry = {...catalog.icons[0], supported: false, reason: "Unsupported texture processing flags"};
    const view = render(<Harness assets={{...catalog, icons: [entry]}} />);
    fireEvent.click(screen.getByRole("button", {name: /Hero portrait/}));
    expect(document.querySelector("[data-native-drop]")).toBeNull();
    view.rerender(<Harness assets={{...catalog, icons: [{...entry, supported: true, reason: "", metadata: {format: 4, flags: 395, extra_types: [1,3], display_width: 137, display_height: 137}}]}} />);
    await drop("C:\\Art\\ability.png");
    await waitFor(() => expect(saved().customization.icons?.[0]).toMatchObject({target: original, source: "C:\\Art\\ability.png", fit: "contain"}));
    expect(screen.queryByText("Original kept")).not.toBeInTheDocument();
    expect(saved().customization.physics).toEqual(initial.customization.physics);
  });
  it("loads current-character assets automatically once and keeps explicit reload available", async () => {
    const discover = vi.fn();
    const props = {
      project: initial,
      update: vi.fn(),
      disabled: false,
      fail: vi.fn(),
      discover,
    };
    const view = render(<ExtrasWorkspace {...props} />);
    await waitFor(() => expect(discover).toHaveBeenCalledTimes(1));
    view.rerender(<ExtrasWorkspace {...props} discover={() => discover()} />);
    expect(discover).toHaveBeenCalledTimes(1);
    fireEvent.click(
      screen.getAllByRole("button", { name: /Load character assets/ })[0],
    );
    expect(discover).toHaveBeenCalledTimes(2);
  });
  it("asks for the hero first and reads nothing while none is chosen", async () => {
    const discover = vi.fn();
    const fail = vi.fn();
    const none = { ...initial, original_model: "", hero_name: "" } as Project;
    render(
      <ExtrasWorkspace project={none} update={vi.fn()} disabled={false} fail={fail} discover={discover} />,
    );
    expect(screen.getByRole("heading", { name: "Choose the hero first" })).toBeInTheDocument();
    expect(screen.getByText(/in Character & model, then return here/)).toBeInTheDocument();
    expect(screen.queryByRole("tablist", { name: "Extras categories" })).not.toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Load character assets/ })).toBeDisabled();
    await act(async () => { await new Promise((r) => setTimeout(r, 20)); });
    expect(discover).not.toHaveBeenCalled();
    expect(native.itemCatalog).not.toHaveBeenCalled();
    expect(fail).not.toHaveBeenCalled();
  });
  it("previews the original before importing and saves a validated drop without losing other choices", async () => {
    render(<Harness />);
    fireEvent.click(screen.getByRole("button", { name: /Hero portrait/ }));
    await waitFor(() =>
      expect(screen.getByAltText("Original icon preview")).toBeVisible(),
    );
    await drop("C:\\Art\\portrait.png");
    await waitFor(() =>
      expect(saved().customization.icons?.[0]).toMatchObject({
        source: "C:\\Art\\portrait.png",
        target: original,
        original_sha256: "a".repeat(64),
        fit: "contain",
      }),
    );
    expect(native.validateAssetPath).toHaveBeenCalledWith(
      "C:\\Art\\portrait.png",
      "icon",
    );
    expect(saved().customization.future).toEqual({ keep: 1 });
    expect(saved().customization.physics?.source).toBe("cloth.vmdl_c");
    fireEvent.click(screen.getByRole("button", { name: /Fill & crop/ }));
    expect(saved().customization.icons?.[0].fit).toBe("cover");
    await waitFor(() =>
      expect(native.previewExtra).toHaveBeenCalledWith(
        expect.objectContaining({
          source: "C:\\Art\\portrait.png",
          fit: "cover",
        }),
      ),
    );
    fireEvent.click(screen.getByLabelText("Include in build"));
    expect(saved().customization.icons?.[0].enabled).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: "Remove replacement" }));
    expect(saved().customization.icons).toEqual([]);
    expect(saved().customization.physics?.enabled).toBe(true);
  });
  it("says plainly when a chosen picture file is not a picture, and does not show it as Replaced", async () => {
    native.previewExtra.mockImplementation(async ({ kind, source }) => {
      if (source) throw { kind: "validation", message: "Integrity check failed: A replacement picture is not a PNG or JPEG image the app can read: C:\\Art\\not-a-picture.png. The image format could not be determined", details: "" };
      return packet(kind === "icons" ? "image/png" : "audio/wav");
    });
    render(<Harness />);
    fireEvent.click(screen.getByRole("button", { name: /Hero portrait/ }));
    await drop("C:\\Art\\not-a-picture.png");
    expect(await screen.findByText(NOT_A_PICTURE)).toBeVisible();
    expect(screen.getByText(/The image format could not be determined/)).toBeVisible();
    // The row in the list and the editor's state say it too; nothing calls it Replaced.
    const row = screen.getByRole("button", { name: /Hero portrait/ });
    await waitFor(() => expect(row).toHaveTextContent(NOT_A_PICTURE_STATUS));
    expect(row.querySelector(".extra-asset-state.attention")).not.toBeNull();
    expect(screen.queryByText("Replaced")).toBeNull();
    // The chosen file's own row says so too, with no tick.
    const file = document.querySelector(".extra-dropzone") as HTMLElement;
    await waitFor(() => expect(file).toHaveClass("unreadable"));
    expect(file).toHaveTextContent("not-a-picture.png");
    expect(file).toHaveTextContent(NOT_A_PICTURE_STATUS);
    expect(file).not.toHaveTextContent("Drop another file to replace it");
    // A real picture for the same row is Replaced again.
    native.previewExtra.mockImplementation(async ({ kind }) => packet(kind === "icons" ? "image/png" : "audio/wav"));
    await drop("C:\\Art\\portrait.png");
    await waitFor(() => expect(row).toHaveTextContent("Replaced"));
    expect(screen.queryByText(NOT_A_PICTURE)).toBeNull();
    expect(document.querySelector(".extra-dropzone")).not.toHaveClass("unreadable");
    expect(document.querySelector(".extra-dropzone")).toHaveTextContent("Drop another file to replace it");
  });
  it("keeps a picture Replaced when its preview fails for another reason (busy, a moved file)", async () => {
    native.previewExtra.mockImplementation(async ({ kind, source }) => {
      if (source) throw { kind: "busy", message: "Another operation is running", details: "" };
      return packet(kind === "icons" ? "image/png" : "audio/wav");
    });
    render(<Harness />);
    fireEvent.click(screen.getByRole("button", { name: /Hero portrait/ }));
    await drop("C:\\Art\\portrait.png");
    expect(await screen.findByText("Another operation is running")).toBeVisible();
    expect(screen.getByText("Preview unavailable")).toBeVisible();
    expect(screen.queryByText(NOT_A_PICTURE)).toBeNull();
    expect(screen.getByRole("button", { name: /Hero portrait/ })).toHaveTextContent("Replaced");
  });
  it("opens the tab that was open when the page was left, per project, for the session", () => {
    const first = render(<Harness />);
    fireEvent.click(document.getElementById("extras-tab-items")!);
    expect(document.getElementById("extras-tab-items")).toHaveAttribute("aria-selected", "true");
    first.unmount();
    const again = render(<Harness />);
    expect(document.getElementById("extras-tab-items")).toHaveAttribute("aria-selected", "true");
    again.unmount();
    // Another project starts on the first tab.
    render(<Harness start={{ ...initial, id: "another-project" } as Project} />);
    expect(document.getElementById("extras-tab-icons")).toHaveAttribute("aria-selected", "true");
  });
  it("does not say the replacement model stays included when none is chosen", () => {
    const view = render(<Harness start={{ ...initial, dmx: "", preparation_source: "" } as Project} />);
    expect(screen.getByText(/^No replacement model is chosen yet/)).toBeInTheDocument();
    expect(screen.queryByText(/Your replacement model stays included/)).toBeNull();
    view.unmount();
    // A model chosen but not prepared (as after a hero change) is chosen: the line says what is missing.
    const chosen = render(<Harness start={{ ...initial, dmx: "", preparation_source: "C:\\Models\\hero.fbx" } as Project} />);
    expect(screen.queryByText(/No replacement model is chosen/)).toBeNull();
    expect(screen.getByText("Your replacement model is not prepared yet: prepare it, or untick Include replacement model and textures in Build options to build only the extras")).toBeInTheDocument();
    chosen.unmount();
    render(<Harness start={{ ...initial, dmx: "C:\\Models\\hero.dmx" } as Project} />);
    expect(screen.getByText("Your replacement model stays included")).toBeInTheDocument();
  });
  it("saves sound gain from zero to two hundred with unity as default and previews the same gain", async () => {
    render(<Harness />);
    fireEvent.click(screen.getByRole("tab", { name: /Sounds/ }));
    fireEvent.click(screen.getByRole("button", { name: /Voice line/ }));
    await drop("C:\\voices\\new.mp3");
    await waitFor(() =>
      expect(saved().customization.audio?.[0]).toMatchObject({
        volume_percent: 100,
        audio_fit: "pad",
        allow_shared: false,
      }),
    );
    fireEvent.change(screen.getByLabelText("Replacement volume"), {
      target: { value: "200" },
    });
    expect(saved().customization.audio?.[0].volume_percent).toBe(200);
    await waitFor(() =>
      expect(screen.getByTestId("player-replacement")).toHaveTextContent(
        "200% audition",
      ),
    );
    fireEvent.change(screen.getByLabelText("Replacement volume percent"), {
      target: { value: "0" },
    });
    expect(saved().customization.audio?.[0].volume_percent).toBe(0);
    fireEvent.click(screen.getByRole("button", { name: "Reset" }));
    expect(saved().customization.audio?.[0].volume_percent).toBe(100);
    fireEvent.change(screen.getByLabelText("Replacement volume percent"), {
      target: { value: "999" },
    });
    fireEvent.blur(screen.getByLabelText("Replacement volume percent"));
    expect(saved().customization.audio?.[0].volume_percent).toBe(200);
    fireEvent.click(screen.getByLabelText("Include this shared replacement"));
    expect(saved().customization.audio?.[0].allow_shared).toBe(true);
    fireEvent.change(screen.getByLabelText("Sound timing"), {
      target: { value: "trim" },
    });
    expect(saved().customization.audio?.[0].audio_fit).toBe("trim");
    expect(saved().customization.physics?.enabled).toBe(true);
  });
  it("keeps unsupported originals without a warning or unusable replacement controls", async () => {
    render(<Harness />);
    fireEvent.click(screen.getByRole("button", { name: /Ability atlas/ }));
    await waitFor(() =>
      expect(screen.getByAltText("Original icon preview")).toBeVisible(),
    );
    expect(screen.getByText("Original kept")).toBeVisible();
    expect(screen.getByText(/No action needed/)).toBeVisible();
    expect(screen.getByText("This is a sprite sheet.")).not.toBeVisible();
    expect(document.querySelector(".extra-editor-notice")).toBeNull();
    fireEvent.click(screen.getByText("File details"));
    expect(screen.getByText("This is a sprite sheet.")).toBeVisible();
    expect(screen.queryByText("Your replacement")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Choose file" })).not.toBeInTheDocument();
    expect(document.querySelector("[data-native-drop]")).toBeNull();
    expect(saved()).toEqual(initial);
  });
  it("keeps an unsupported saved replacement visible and removable", () => {
    const start = {
      ...initial,
      customization: {
        ...initial.customization,
        icons: [{ target: catalog.icons[1].target, source: "C:\\Art\\atlas.png", enabled: true }],
      },
    };
    render(<Harness start={start} />);
    fireEvent.click(screen.getByRole("button", { name: /Ability atlas/ }));
    expect(screen.getByText("This saved replacement is unavailable")).toBeVisible();
    expect(screen.queryByText("Original kept")).not.toBeInTheDocument();
    expect(screen.getByLabelText("Include in build")).toBeChecked();
    fireEvent.click(screen.getByLabelText("Include in build"));
    expect(saved().customization.icons?.[0].enabled).toBe(false);
    fireEvent.click(screen.getByRole("button", { name: /Remove replacement/ }));
    expect(saved().customization.icons).toEqual([]);
    expect(screen.getByText("Original kept")).toBeVisible();
    expect(saved().customization.physics).toEqual(initial.customization.physics);
  });
  it("bounds large catalogs, filters replacements and supports keyboard category navigation", () => {
    const icons = Array.from({ length: 1200 }, (_, i) => ({
      path: `icons/${i}.vtex_c`,
      target: `icons/${i}.vtex_c`,
      label: `Artwork ${i}`,
      supported: true,
    }));
    render(<Harness assets={{ ...catalog, icons }} />);
    const library = within(
      screen.getByRole("region", { name: "Icons assets" }),
    );
    expect(library.getAllByRole("listitem")).toHaveLength(48);
    fireEvent.change(screen.getByLabelText("Search icons"), {
      target: { value: "Artwork 1199" },
    });
    expect(library.getAllByRole("listitem")).toHaveLength(1);
    fireEvent.keyDown(screen.getByRole("tab", { name: /Icons/ }), {
      key: "ArrowRight",
    });
    expect(screen.getByRole("tab", { name: /Sounds/ })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    // Sounds has its own library: "Changed" is "Replaced only" there.
    fireEvent.click(screen.getByRole("button", { name: /^Replaced only/ }));
    expect(screen.getByText("No replacements yet")).toBeVisible();
  });
  it("keeps missing saved destinations recoverable without inventing a game path", () => {
    const start = {
      ...initial,
      customization: {
        ...initial.customization,
        icons: [
          {
            source: "old.png",
            target: "panorama/images/missing.vtex_c",
            enabled: true,
          },
        ],
      },
    };
    render(<Harness start={start} />);
    fireEvent.click(screen.getByRole("button", { name: "Changed (1)" }));
    fireEvent.click(screen.getByRole("button", { name: /missing/ }));
    fireEvent.click(screen.getByRole("button", { name: "Choose destination" }));
    fireEvent.click(screen.getByRole("button", { name: /Hero portrait/ }));
    expect(saved().customization.icons?.[0]).toMatchObject({
      source: "old.png",
      target: original,
      allow_shared: false,
      original_sha256: "a".repeat(64),
    });
  });
  it("cannot import while a build is running and never displays a different hero catalog", () => {
    const view = render(<Harness busy />);
    fireEvent.click(screen.getByRole("button", { name: /Hero portrait/ }));
    expect(screen.getByRole("button", { name: "Choose file" })).toBeDisabled();
    expect(document.querySelector("[data-native-drop]")).toBeNull();
    view.unmount();
    render(
      <ExtrasWorkspace
        project={{ ...initial, original_model: "models/another.vmdl" }}
        update={vi.fn()}
        disabled={false}
        catalog={catalog}
        fail={vi.fn()}
      />,
    );
    expect(
      screen.queryByRole("button", { name: /Hero portrait/ }),
    ).not.toBeInTheDocument();
  });
});

describe("Extras previews after the game's files changed", () => {
  // The backend's refusal when the game's files changed since the hero's assets were loaded.
  const STALE = { kind: "validation", message: "Reload character assets", details: "Package input changed: pak01_dir.vpk", help: { cause: "The game files changed.", steps: ["Reload assets."], action: null } };
  const SENTENCE = "The game’s files changed since this hero’s assets were loaded, usually by a game update.";
  /** The page as the app holds it: loading the assets greys the page until it finishes. */
  function Reloading({ discover, start = initial }: { discover: () => Promise<void>; start?: Project }) {
    const [p, set] = useState(structuredClone(start));
    const [loading, setLoading] = useState(false);
    const load = async () => {
      setLoading(true);
      try { await discover(); } finally { setLoading(false); }
    };
    return <ExtrasWorkspace project={p} update={set} disabled={loading} catalog={catalog} discover={load} discovering={loading} fail={vi.fn()} />;
  }
  const originalCalls = () => native.previewExtra.mock.calls.filter(([request]) => request.target === original && !request.source).length;
  it("loads the hero's assets again once by itself, then asks for the previews again and shows them", async () => {
    let fresh = false, finish = () => undefined as void;
    const discover = vi.fn(() => new Promise<void>((resolve) => { finish = () => { fresh = true; resolve(); }; }));
    native.previewExtra.mockImplementation(async ({ kind }) => {
      if (!fresh) throw STALE;
      return packet(kind === "icons" ? "image/png" : "audio/wav");
    });
    render(<Reloading discover={discover} />);
    fireEvent.click(screen.getByRole("button", { name: /Hero portrait/ }));
    await waitFor(() => expect(discover).toHaveBeenCalledTimes(1));
    // The thumbnail and the editor's original failed at once: one load for both, and the box waits for it.
    await waitFor(() => expect(document.querySelector(".extras-inspector")).toHaveTextContent("Loading assets…"));
    const asked = originalCalls();
    await act(async () => { finish(); await Promise.resolve(); });
    await waitFor(() => expect(screen.getByAltText("Original icon preview")).toBeVisible());
    expect(originalCalls()).toBeGreaterThan(asked);
    expect(screen.queryByText("Preview unavailable")).toBeNull();
    expect(screen.queryByText(SENTENCE)).toBeNull();
    expect(discover).toHaveBeenCalledTimes(1);
  });
  it("does not load the assets a second time when they are still stale, and offers Reload assets in the box", async () => {
    const discover = vi.fn(async () => undefined);
    native.previewExtra.mockRejectedValue({ ...STALE, message: "Load this character’s assets first", details: "The character or game archive changed." });
    render(<Reloading discover={discover} />);
    fireEvent.click(screen.getByRole("button", { name: /Hero portrait/ }));
    const inspector = document.querySelector(".extras-inspector") as HTMLElement;
    await waitFor(() => expect(within(inspector).getByText(SENTENCE)).toBeVisible());
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, 50)); });
    expect(discover).toHaveBeenCalledTimes(1);
    expect(within(inspector).queryByText("Preview unavailable")).toBeNull();
    fireEvent.click(within(inspector).getByRole("button", { name: "Reload assets" }));
    await waitFor(() => expect(discover).toHaveBeenCalledTimes(2));
  });
  it("loads nothing again for an unrelated preview error", async () => {
    const discover = vi.fn(async () => undefined);
    native.previewExtra.mockRejectedValue({ kind: "validation", message: "This asset is too large to preview", details: original });
    render(<Reloading discover={discover} />);
    fireEvent.click(screen.getByRole("button", { name: /Hero portrait/ }));
    const inspector = document.querySelector(".extras-inspector") as HTMLElement;
    await waitFor(() => expect(within(inspector).getByText("Preview unavailable")).toBeVisible());
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, 50)); });
    expect(discover).not.toHaveBeenCalled();
    expect(screen.queryByText(SENTENCE)).toBeNull();
  });
});
