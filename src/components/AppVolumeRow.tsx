// i18n-area: settings
// Settings → General → App volume: how loud the app itself plays sounds (`src/appVolume.ts`), with a
// test button that plays one of Mina's voice lines from the game archive set in Settings. The app
// ships no game sound: without a game archive the button is off and one line says where it is set.
import { useEffect, useId, useRef, useState } from 'react';
import { api } from '../api';
import { appOutput, useAppVolume } from '../appVolume';
import { parseExtraMedia } from '../extras/media';
import { useT } from '../i18n';
import { Explain, useExplanations } from '../studio/Explanations';
import { StudioNote } from '../studio/StudioGrammar';

// Any other player of the app stops when this one starts, and this one when another starts.
const stopEvent = 'dmb-stop-extra-audio';
let context: AudioContext | null = null;

export function AppVolumeRow({ gameSet }: {
  /** Whether a game archive is set in Settings → Folders and tools (the test sound is read from it). */
  gameSet: boolean;
}) {
  const t = useT();
  const hintId = useId();
  const [volume, setVolume] = useAppVolume();
  // In Short the explanation is folded (not in the page), so the slider is described only in Full.
  const [explanations] = useExplanations();
  const [playing, setPlaying] = useState(false);
  const [failed, setFailed] = useState(false);
  const node = useRef<AudioBufferSourceNode | null>(null);
  // Each click is a request; only the newest may start the sound.
  const latest = useRef(0);
  function stop() {
    latest.current++;
    if (node.current) {
      node.current.onended = null;
      try { node.current.stop(); } catch { /* already ended */ }
      node.current.disconnect();
      node.current = null;
    }
    setPlaying(false);
  }
  const stopRef = useRef(stop);
  stopRef.current = stop;
  useEffect(() => {
    const onStop = () => stopRef.current();
    window.addEventListener(stopEvent, onStop);
    return () => { window.removeEventListener(stopEvent, onStop); stopRef.current(); };
  }, []);
  async function test() {
    if (playing) return stop();
    window.dispatchEvent(new Event(stopEvent));
    const mine = ++latest.current;
    setFailed(false);
    try {
      const media = parseExtraMedia(await api.appVolumeSample());
      if (mine !== latest.current) return;
      if (media.mime_type !== 'audio/wav' || !media.bytes.byteLength || typeof AudioContext === 'undefined') throw new Error('no sound');
      const ctx = (context ??= new AudioContext());
      await ctx.resume();
      const buffer = await ctx.decodeAudioData(media.bytes.slice(0));
      if (mine !== latest.current) return;
      const source = ctx.createBufferSource();
      source.buffer = buffer;
      source.connect(appOutput(ctx));
      source.onended = () => { if (node.current === source) { node.current = null; setPlaying(false); } };
      node.current = source;
      setPlaying(true);
      source.start();
    } catch {
      // A calm line, never an error: the test sound is a convenience.
      if (mine === latest.current) { setFailed(true); setPlaying(false); }
    }
  }
  // The name and its explanation, the notes (never folded), then the slider across the row with its
  // value as a chip and the test as a boxed button.
  return <div className="settings-row app-volume-row">
    <div>
      <label className="settings-row-label" htmlFor={`${hintId}-slider`}>{t('App volume')}</label>
      <Explain label={t('App volume')}><p className="hint" id={hintId}>{t('Only how loud this app plays sounds, such as a sound you listen to in Extras → Sounds. The sounds of your mod keep their own loudness, and the game is not changed.')}</p></Explain>
      {!gameSet
        ? <StudioNote>{t('To hear a voice line from the game, set the Deadlock game archive in Settings → Folders and tools.')}</StudioNote>
        : failed && <StudioNote live>{t('The voice line could not be read from the game. Check the Deadlock game archive in Settings → Folders and tools.')}</StudioNote>}
    </div>
    <div className="app-volume-controls">
      <input id={`${hintId}-slider`} type="range" min={0} max={100} step={1} value={volume} aria-describedby={explanations === 'full' ? hintId : undefined}
        aria-valuetext={`${volume}%`} onChange={event => setVolume(Number(event.target.value))}/>
      <output className="studio-value" htmlFor={`${hintId}-slider`}>{volume}%</output>
      <button type="button" className="studio-action-box" disabled={!gameSet} onClick={() => void test()}>{playing ? t('Stop') : t('Play a voice line')}</button>
    </div>
  </div>;
}
