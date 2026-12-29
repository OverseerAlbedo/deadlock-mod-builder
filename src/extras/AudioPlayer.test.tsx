import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { AudioPlayer } from "./AudioPlayer";
import { forgetAppOutput, setAppVolume } from "../appVolume";
const sources: {
  start: ReturnType<typeof vi.fn>;
  stop: ReturnType<typeof vi.fn>;
  disconnect: ReturnType<typeof vi.fn>;
  onended: null | (() => void);
  buffer: unknown;
  connect: ReturnType<typeof vi.fn>;
}[] = [];
const gains: {
  gain: { value: number; setTargetAtTime: ReturnType<typeof vi.fn> };
  connect: ReturnType<typeof vi.fn>;
  disconnect: ReturnType<typeof vi.fn>;
}[] = [];
let resume: () => Promise<void> = () => Promise.resolve();
class Context {
  currentTime = 0;
  destination = {};
  resume() {
    return resume();
  }
  async decodeAudioData() {
    return {
      duration: 2,
      numberOfChannels: 1,
      getChannelData: () => new Float32Array([0, 0.7, -0.6, 0.1]),
    };
  }
  createBufferSource() {
    const node = {
      start: vi.fn(),
      stop: vi.fn(),
      disconnect: vi.fn(),
      buffer: null,
      onended: null,
      connect: vi.fn((next) => next),
    };
    sources.push(node);
    return node;
  }
  createGain() {
    const node = {
      gain: { value: 1, setTargetAtTime: vi.fn() },
      connect: vi.fn((next) => next),
      disconnect: vi.fn(),
    };
    gains.push(node);
    return node;
  }
  createWaveShaper() {
    return { curve: null, connect: vi.fn((next) => next), disconnect: vi.fn() };
  }
}
const bytes = new ArrayBuffer(8);
beforeEach(() => {
  sources.length = 0;
  gains.length = 0;
  forgetAppOutput();
  localStorage.removeItem("dmb.appVolume");
  resume = () => Promise.resolve();
  vi.stubGlobal("AudioContext", Context);
});
it("warns about clipping only on the player whose volume goes into the build", async () => {
  // A sound whose peaks already reach past full scale at 100%.
  class Loud extends Context {
    async decodeAudioData() {
      return { duration: 2, numberOfChannels: 1, getChannelData: () => new Float32Array([0, 1.2, -1.1, 0.1]) };
    }
  }
  vi.stubGlobal("AudioContext", Loud);
  const view = render(<AudioPlayer bytes={bytes} label="original" />);
  await waitFor(() => expect(screen.getByRole("button", { name: "Play original" })).toBeEnabled());
  expect(screen.queryByText(/Peaks will clip/)).toBeNull();
  view.unmount();
  render(<AudioPlayer bytes={bytes} label="replacement" volume={100} />);
  expect(await screen.findByText(/Peaks will clip/)).toBeVisible();
});
it("auditions actual gain, updates a playing sound, mutes, and stops other players", async () => {
  const Pair = ({ volume }: { volume: number }) => (
    <>
      <AudioPlayer bytes={bytes} label="original" />
      <AudioPlayer bytes={bytes} label="replacement" volume={volume} />
    </>
  );
  const view = render(<Pair volume={150} />);
  await waitFor(() =>
    expect(
      screen.getByRole("button", { name: "Play replacement" }),
    ).toBeEnabled(),
  );
  fireEvent.click(screen.getByRole("button", { name: "Play replacement" }));
  await waitFor(() => expect(sources).toHaveLength(1));
  expect(gains[0].gain.value).toBe(1.5);
  expect(sources[0].start).toHaveBeenCalledWith(0, 0);
  view.rerender(<Pair volume={200} />);
  expect(gains[0].gain.setTargetAtTime).toHaveBeenLastCalledWith(2, 0, 0.008);
  expect(screen.getByText(/Peaks will clip/)).toBeVisible();
  view.rerender(<Pair volume={0} />);
  expect(gains[0].gain.setTargetAtTime).toHaveBeenLastCalledWith(0, 0, 0.008);
  fireEvent.click(screen.getByRole("button", { name: "Play original" }));
  await waitFor(() => expect(sources).toHaveLength(2));
  expect(sources[0].stop).toHaveBeenCalledTimes(1);
  // gains[1] is the app volume's master gain, made on the first play.
  expect(gains[2].gain.value).toBe(1);
  fireEvent.change(screen.getByLabelText("Seek original"), {
    target: { value: "1.25" },
  });
  await waitFor(() => expect(sources).toHaveLength(3));
  expect(sources[2].start).toHaveBeenCalledWith(0, 1.25);
  view.unmount();
  expect(sources[2].stop).toHaveBeenCalled();
  expect(sources[2].disconnect).toHaveBeenCalled();
});
it("does not start a pending audition after the asset is closed or a build begins", async () => {
  let release!: () => void;
  resume = () =>
    new Promise((resolve) => {
      release = resolve;
    });
  const view = render(<AudioPlayer bytes={bytes} label="replacement" />);
  await waitFor(() =>
    expect(
      screen.getByRole("button", { name: "Play replacement" }),
    ).toBeEnabled(),
  );
  fireEvent.click(screen.getByRole("button", { name: "Play replacement" }));
  view.unmount();
  await act(async () => release());
  expect(sources).toHaveLength(0);
  const next = render(<AudioPlayer bytes={bytes} label="replacement" />);
  await waitFor(() =>
    expect(
      screen.getByRole("button", { name: "Play replacement" }),
    ).toBeEnabled(),
  );
  fireEvent.click(screen.getByRole("button", { name: "Play replacement" }));
  next.rerender(<AudioPlayer bytes={bytes} label="replacement" disabled />);
  await act(async () => release());
  expect(sources).toHaveLength(0);
});
it("plays through the app volume after the row's own volume, which the app volume never changes", async () => {
  const played = async (appPercent: number) => {
    sources.length = 0;
    gains.length = 0;
    forgetAppOutput();
    setAppVolume(appPercent);
    const view = render(<AudioPlayer bytes={bytes} label="replacement" volume={80} />);
    await waitFor(() => expect(screen.getByRole("button", { name: "Play replacement" })).toBeEnabled());
    const bars = view.container.querySelector("svg")!.innerHTML;
    fireEvent.click(screen.getByRole("button", { name: "Play replacement" }));
    await waitFor(() => expect(sources).toHaveLength(1));
    const [level, master] = gains;
    const result = { level: level.gain.value, master: master.gain.value, bars, caution: screen.queryByText(/Peaks will clip/) !== null };
    // Source → the row's volume → limiter → the app volume → the speakers.
    expect(sources[0].connect).toHaveBeenCalledWith(level);
    expect(master.connect).toHaveBeenCalledTimes(1);
    expect(master.connect.mock.calls[0][0]).not.toBe(level);
    // A change of the app volume is heard at once by the playing sound, only on the master.
    setAppVolume(50);
    expect(master.gain.setTargetAtTime).toHaveBeenLastCalledWith(0.5, 0, expect.any(Number));
    expect(level.gain.setTargetAtTime).not.toHaveBeenCalled();
    view.unmount();
    return result;
  };
  const low = await played(20), full = await played(100);
  expect(low.master).toBeCloseTo(0.2);
  expect(full.master).toBe(1);
  // The row's own volume, its waveform and its clipping note are the same at 20 % and at 100 %.
  expect(low.level).toBe(0.8);
  expect(full.level).toBe(0.8);
  expect(low.bars).toBe(full.bars);
  expect(low.caution).toBe(full.caution);
});
