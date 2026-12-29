import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
vi.mock('@tauri-apps/plugin-dialog', () => ({open: vi.fn()}));
vi.mock('@tauri-apps/plugin-opener', () => ({openUrl: vi.fn()}));
import { api } from './api';
import type { Settings } from './models';
import { APP_VOLUME_KEY, appOutput, appVolume, clampAppVolume, forgetAppOutput, setAppVolume } from './appVolume';
import { SettingsPage } from './components/SettingsPage';

/** A stand-in for the browser's audio that records the nodes made and how they are joined. */
class FakeContext {
  static made: FakeContext[] = [];
  currentTime = 3;
  destination = {name: 'speakers'};
  gains: {gain: {value: number; setTargetAtTime: ReturnType<typeof vi.fn>}; connect: ReturnType<typeof vi.fn>; disconnect: ReturnType<typeof vi.fn>}[] = [];
  sources: {buffer: unknown; onended: unknown; connect: ReturnType<typeof vi.fn>; disconnect: ReturnType<typeof vi.fn>; start: ReturnType<typeof vi.fn>; stop: ReturnType<typeof vi.fn>}[] = [];
  constructor() { FakeContext.made.push(this); }
  async resume() {}
  async decodeAudioData() { return {duration: 1}; }
  createGain() {
    const node = {gain: {value: 1, setTargetAtTime: vi.fn()}, connect: vi.fn(), disconnect: vi.fn()};
    this.gains.push(node);
    return node;
  }
  createBufferSource() {
    const node = {buffer: null, onended: null, connect: vi.fn(), disconnect: vi.fn(), start: vi.fn(), stop: vi.fn()};
    this.sources.push(node);
    return node;
  }
}
const asContext = (context: FakeContext) => context as unknown as AudioContext;

beforeEach(() => { localStorage.removeItem(APP_VOLUME_KEY); forgetAppOutput(); FakeContext.made = []; });
afterEach(() => { localStorage.removeItem(APP_VOLUME_KEY); forgetAppOutput(); vi.unstubAllGlobals(); vi.restoreAllMocks(); });

describe('App volume', () => {
  it('is 100 % until changed, a whole percent from 0 to 100, and kept on this PC at once', () => {
    expect(appVolume()).toBe(100);
    for (const [value, expected] of [[null, 100], ['', 100], ['abc', 100], ['-5', 0], ['250', 100], ['37.6', 38], [55, 55]] as const) expect(clampAppVolume(value), String(value)).toBe(expected);
    setAppVolume(20);
    expect(localStorage.getItem(APP_VOLUME_KEY)).toBe('20');
    expect(appVolume()).toBe(20);
    localStorage.setItem(APP_VOLUME_KEY, 'not a number');
    expect(appVolume()).toBe(100);
  });

  it('puts one master gain per audio context in front of the speakers, and a change reaches a playing sound at once', () => {
    setAppVolume(40);
    const first = new FakeContext(), second = new FakeContext();
    const master = appOutput(asContext(first));
    expect(appOutput(asContext(first))).toBe(master);
    expect(first.gains).toHaveLength(1);
    expect(first.gains[0].gain.value).toBeCloseTo(0.4);
    expect(first.gains[0].connect).toHaveBeenCalledWith(first.destination);
    appOutput(asContext(second));
    setAppVolume(75);
    for (const context of [first, second]) expect(context.gains[0].gain.setTargetAtTime).toHaveBeenLastCalledWith(0.75, 3, expect.any(Number));
  });

  it('is read only by the app volume module, the players and the Settings row, never by project or build code', () => {
    const root = join(__dirname);
    const files = (dir: string): string[] => readdirSync(dir).flatMap(name => {
      const path = join(dir, name);
      if (statSync(path).isDirectory()) return name === 'locales' ? [] : files(path);
      return /\.(ts|tsx)$/.test(name) && !/\.test\./.test(name) ? [path] : [];
    });
    const users = files(root).filter(file => /from ['"][./]+appVolume['"]/.test(readFileSync(file, 'utf8'))).map(file => relative(root, file).replaceAll('\\', '/')).sort();
    expect(users).toEqual(['components/AppVolumeRow.tsx', 'extras/AudioPlayer.tsx', 'extras/SoundEditor.tsx', 'extras/Sounds.tsx']);
    const keyed = files(root).filter(file => readFileSync(file, 'utf8').includes('dmb.appVolume')).map(file => relative(root, file).replaceAll('\\', '/'));
    expect(keyed).toEqual(['appVolume.ts']);
    // No sound reaches the speakers past the app volume: only its master connects to a destination.
    const direct = files(root).filter(file => /\.connect\([^)]*\.destination\)/.test(readFileSync(file, 'utf8'))).map(file => relative(root, file).replaceAll('\\', '/'));
    expect(direct).toEqual(['appVolume.ts']);
  });
});

const saved: Settings = {steam:'',deadlock:'',pak:'',csdk:'',resourcecompiler:'',cswin:'',cswin_resourcecompiler:'',model_backend:'auto',model_game:'',model_format:'auto',optional_cs2:'',source2viewer:'',vpk_tool:'',vpk_backend:'builtin',ag2_adapter:'',workspace:'',last_project:'',blender:''};
const props = {update: vi.fn(), persist: vi.fn(), busy: false, dirty: false, fail: vi.fn(), detect: vi.fn(), status: null, check: vi.fn(), fields: [], chooseTheme: vi.fn(), sectioned: true};
function packet(mime_type: string, body = 16) {
  const head = new TextEncoder().encode(JSON.stringify({mime_type, details: {}}));
  const buffer = new ArrayBuffer(4 + head.length + body);
  new DataView(buffer).setUint32(0, head.length, true);
  new Uint8Array(buffer, 4, head.length).set(head);
  return buffer;
}

describe('Settings → General → App volume', () => {
  it('a slider at 100 % that saves at once, apart from the settings and the project', () => {
    const update = vi.fn(), persist = vi.fn(), savePreference = vi.fn();
    render(<SettingsPage {...props} update={update} persist={persist} settings={saved} savePreference={savePreference}/>);
    const slider = screen.getByLabelText('App volume');
    expect(slider).toHaveValue('100');
    expect(screen.getByText('100%')).toBeVisible();
    expect(screen.getByText(/The sounds of your mod keep their own loudness/)).toBeVisible();
    fireEvent.change(slider, {target: {value: '35'}});
    expect(localStorage.getItem(APP_VOLUME_KEY)).toBe('35');
    expect(slider).toHaveValue('35');
    expect(screen.getByText('35%')).toBeVisible();
    expect(update).not.toHaveBeenCalled();
    expect(persist).not.toHaveBeenCalled();
    expect(savePreference).not.toHaveBeenCalled();
  });

  it('without a game archive the test button is off and one line says where the archive is set', () => {
    const sample = vi.spyOn(api, 'appVolumeSample');
    render(<SettingsPage {...props} settings={saved} savePreference={vi.fn()}/>);
    expect(screen.getByRole('button', {name: 'Play a voice line'})).toBeDisabled();
    expect(screen.getByText(/set the Deadlock game archive in Settings → Folders and tools/)).toBeVisible();
    expect(sample).not.toHaveBeenCalled();
  });

  it('plays the game line through the app volume, and says one calm line when it cannot be read', async () => {
    vi.stubGlobal('AudioContext', FakeContext);
    setAppVolume(30);
    const sample = vi.spyOn(api, 'appVolumeSample').mockResolvedValue(packet('audio/wav'));
    render(<SettingsPage {...props} settings={{...saved, pak: 'D:\\Game\\citadel\\pak01_dir.vpk'}} savePreference={vi.fn()}/>);
    expect(screen.queryByText(/set the Deadlock game archive/)).toBeNull();
    fireEvent.click(screen.getByRole('button', {name: 'Play a voice line'}));
    await waitFor(() => expect(screen.getByRole('button', {name: 'Stop'})).toBeVisible());
    expect(sample).toHaveBeenCalledTimes(1);
    const context = FakeContext.made[0];
    const [master] = context.gains;
    expect(master.gain.value).toBeCloseTo(0.3);
    expect(context.sources[0].connect).toHaveBeenCalledWith(master);
    expect(context.sources[0].start).toHaveBeenCalled();
    // The slider is heard at once by the playing line.
    fireEvent.change(screen.getByLabelText('App volume'), {target: {value: '60'}});
    expect(master.gain.setTargetAtTime).toHaveBeenLastCalledWith(0.6, 3, expect.any(Number));
    fireEvent.click(screen.getByRole('button', {name: 'Stop'}));
    expect(context.sources[0].stop).toHaveBeenCalled();
    // A refusal (no line in this game, an archive that cannot be read) is a calm line, not an error.
    sample.mockRejectedValue({kind: 'validation', message: 'This game asset is missing', details: ''});
    await act(async () => { fireEvent.click(screen.getByRole('button', {name: 'Play a voice line'})); });
    expect(await screen.findByText(/The voice line could not be read from the game/)).toBeVisible();
    expect(props.fail).not.toHaveBeenCalled();
    expect(screen.getByRole('button', {name: 'Play a voice line'})).toBeEnabled();
  });
});
