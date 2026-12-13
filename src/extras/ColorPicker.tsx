/** The color picker: a wide swatch (the game's or the material's own color | yours), a hex box,
 * HSB or RGB sliders on gradient tracks, quick buttons and the recent colors. With `square` it
 * is the classic kind: a square of every saturation and brightness of one hue with the hue strip
 * under it, the hex box and the recent colors; the sliders with their exact values fold away
 * under "Exact values". Every picker of the app is drawn with `square` (Colors, Effects, the
 * hero tag colors); the square's look is in extras.css, which each of those pages loads. */
import { useEffect, useId, useRef, useState, type CSSProperties, type KeyboardEvent, type PointerEvent } from "react";
import { GradientSlider, percentUnit, degreeUnit, wholeUnit } from "./GradientSlider";
import { cssColor, fromHsb, keepHsb, parseHex, recentColors, rememberColor, textOn, toHex, type Hsb } from "./colorMath";
import type { Rgb } from "./colorAdapter";
import { m, useT } from "../i18n";
// i18n-area: colors

/** The label pill on a swatch: dark text on a light veil over light colors, white on a dark veil otherwise. */
const pill = (color: Rgb) => ({ background: textOn(color) === "#000" ? "rgb(255 255 255 / 0.6)" : "rgb(0 0 0 / 0.5)" });
export const HUE_TRACK = "linear-gradient(90deg, #f00 0%, #ff0 16.67%, #0f0 33.33%, #0ff 50%, #00f 66.67%, #f0f 83.33%, #f00 100%)";

const clamp = (value: number) => Math.min(1, Math.max(0, value));
/** The saturation and brightness a key moves the square's handle to (null for other keys):
 * Left and Right change the saturation, Up and Down the brightness, by 1% (10% with Shift);
 * Home and End go to the ends of the saturation. */
export function squareKey(key: string, shift: boolean, saturation: number, brightness: number): [number, number] | null {
  const by = shift ? 0.1 : 0.01;
  const round = (value: number) => Math.round(clamp(value) * 100) / 100;
  if (key === "ArrowRight") return [round(saturation + by), brightness];
  if (key === "ArrowLeft") return [round(saturation - by), brightness];
  if (key === "ArrowUp") return [saturation, round(brightness + by)];
  if (key === "ArrowDown") return [saturation, round(brightness - by)];
  if (key === "Home") return [0, brightness];
  if (key === "End") return [1, brightness];
  return null;
}

/** The color square: saturation from left to right, brightness from bottom to top, in one hue.
 * A press or a drag sets both; `onDrag` brackets the drag as a slider's does. */
function ColorSquare({ hue, saturation, brightness, name, disabled, onChange, onDrag, onCommit }: {
  hue: number; saturation: number; brightness: number; name: string; disabled: boolean;
  onChange: (saturation: number, brightness: number) => void;
  onDrag: (active: boolean) => void;
  onCommit: () => void;
}) {
  const t = useT();
  const dragging = useRef(false);
  const latest = useRef(onDrag);
  latest.current = onDrag;
  // A drag still open when the picker goes ends there.
  useEffect(() => () => { if (dragging.current) latest.current(false); }, []);
  const at = (event: PointerEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    if (!box.width || !box.height) return;
    onChange(Math.round(clamp((event.clientX - box.left) / box.width) * 100) / 100, Math.round(clamp(1 - (event.clientY - box.top) / box.height) * 100) / 100);
  };
  const end = (event: PointerEvent<HTMLDivElement>) => {
    if (!dragging.current) return;
    dragging.current = false;
    if (event.currentTarget.hasPointerCapture?.(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
    onDrag(false);
  };
  function keys(event: KeyboardEvent<HTMLDivElement>) {
    const next = squareKey(event.key, event.shiftKey, saturation, brightness);
    if (!next) return;
    event.preventDefault();
    onChange(next[0], next[1]);
    onCommit();
  }
  return (
    <div
      className="color-square"
      role="slider"
      tabIndex={disabled ? -1 : 0}
      aria-label={name}
      aria-disabled={disabled || undefined}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(saturation * 100)}
      aria-valuetext={t("Saturation {saturation}, brightness {brightness}", { saturation: percentUnit.format(saturation), brightness: percentUnit.format(brightness) })}
      style={{ "--pure": cssColor(fromHsb([hue, 1, 1])), "--white": "#fff", "--x": saturation, "--y": 1 - brightness, "--handle": cssColor(fromHsb([hue, saturation, brightness])) } as CSSProperties}
      onPointerDown={(event) => {
        if (disabled || event.button !== 0) return;
        dragging.current = true;
        event.currentTarget.setPointerCapture?.(event.pointerId);
        onDrag(true);
        at(event);
      }}
      onPointerMove={(event) => { if (dragging.current) at(event); }}
      onPointerUp={end}
      onPointerCancel={end}
      onKeyDown={disabled ? undefined : keys}
    >
      <span className="color-square-handle" aria-hidden="true" />
    </div>
  );
}

/** The channel names of the RGB sliders. */
const CHANNELS = [m("Red"), m("Green"), m("Blue")] as const;
export function ColorPicker({ label, value, original, originalLabel, originalNote = "", changed, disabled, onChange, onReset, onDrag, quick = true, yoursLabel, square = false }: {
  /** English (marked with `m`); shown in the language shown, also inside the picker's own names. */
  label: string;
  /** The color shown as yours (the saved tint, or the original when none is saved). */
  value: Rgb;
  original: Rgb;
  /** "Game" for a hero material, "Original" for the replacement's. */
  originalLabel: string;
  /** What the original half shows, said when it is pointed at (empty: nothing to add). */
  originalNote?: string;
  changed: boolean;
  disabled: boolean;
  onChange: (color: Rgb) => void;
  /** Back to the original color (the saved tint is removed). */
  onReset: () => void;
  onDrag?: (active: boolean) => void;
  /** Show Black and "<original> color" (false for the new color of a picked range). */
  quick?: boolean;
  /** The label on your half of the swatch (default "Yours"). */
  yoursLabel?: string;
  /** The classic layout: a color square and the hue strip, the sliders under "Exact values" (every picker of the app). */
  square?: boolean;
}) {
  const t = useT();
  const shown = t(label);
  const recentId = useId();
  const [mode, setMode] = useState<"hsb" | "rgb">("hsb");
  const [hsb, setHsb] = useState<Hsb>(() => keepHsb(value, null));
  const [hexDraft, setHexDraft] = useState<string | null>(null);
  const [recent, setRecent] = useState<string[]>(recentColors);
  const [copied, setCopied] = useState(false);
  // Follow the color when it changes from outside (another material, Reset, a recent color).
  useEffect(() => setHsb((current) => keepHsb(value, current)), [value]);
  const hex = toHex(value);
  const remember = (color: Rgb) => setRecent(rememberColor(color));
  // The color last set here (the props catch up a render later; a commit right after a change must remember the new one).
  const latest = useRef(value);
  latest.current = value;
  const set = (color: Rgb, commit = false) => {
    latest.current = color;
    onChange(color);
    if (commit) remember(color);
  };
  const setFromHsb = (next: Hsb) => {
    setHsb(next);
    latest.current = fromHsb(next);
    onChange(latest.current);
  };
  const drag = (active: boolean) => {
    onDrag?.(active);
    if (!active) remember(latest.current);
  };
  const [h, s, b] = hsb;
  function commitHex(text: string) {
    setHexDraft(null);
    const parsed = parseHex(text);
    if (parsed) set(parsed, true);
  }
  async function copy() {
    try {
      await navigator.clipboard?.writeText(hex);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      /* no clipboard: nothing to do */
    }
  }
  const hueSlider = <GradientSlider key="h" label={t("Hue")} name={t("{label} hue", { label: shown })} value={Math.round(h)} min={0} max={360} step={1} unit={degreeUnit} track={HUE_TRACK} handle={cssColor(fromHsb([h, 1, 1]))} disabled={disabled} onDrag={drag} onCommit={() => remember(latest.current)} onChange={(v) => setFromHsb([v, s, b])} />;
  const hsbSliders = [
    <GradientSlider key="s" label={t("Saturation")} name={t("{label} saturation", { label: shown })} value={Math.round(s * 100) / 100} min={0} max={1} step={0.01} unit={percentUnit} track={`linear-gradient(90deg, ${cssColor(fromHsb([h, 0, b]))}, ${cssColor(fromHsb([h, 1, b]))})`} handle={cssColor(value)} disabled={disabled} onDrag={drag} onCommit={() => remember(latest.current)} onChange={(v) => setFromHsb([h, v, b])} />,
    <GradientSlider key="b" label={t("Brightness")} name={t("{label} brightness", { label: shown })} value={Math.round(b * 100) / 100} min={0} max={1} step={0.01} unit={percentUnit} track={`linear-gradient(90deg, #000, ${cssColor(fromHsb([h, s, 1]))})`} handle={cssColor(value)} disabled={disabled} onDrag={drag} onCommit={() => remember(latest.current)} onChange={(v) => setFromHsb([h, s, v])} />,
  ];
  const rgbSliders = CHANNELS.map((channel, i) => {
    const at = (byte: number) => cssColor(value.map((v, j) => (j === i ? byte / 255 : v)) as Rgb);
    return (
      <GradientSlider key={channel} label={t(channel)} name={channel === "Red" ? t("{label} red", { label: shown }) : channel === "Green" ? t("{label} green", { label: shown }) : t("{label} blue", { label: shown })} value={Math.round(value[i] * 255)} min={0} max={255} step={1} unit={wholeUnit}
        track={`linear-gradient(90deg, ${at(0)}, ${at(255)})`} handle={cssColor(value)} disabled={disabled} onDrag={drag} onCommit={() => remember(latest.current)}
        onChange={(v) => set(value.map((x, j) => (j === i ? v / 255 : x)) as Rgb)} />
    );
  });
  const modes = (
    <div className="color-segmented" role="radiogroup" aria-label={t("{label} sliders", { label: shown })}>
      {(["hsb", "rgb"] as const).map((key) => (
        <button key={key} type="button" role="radio" aria-checked={mode === key} onClick={() => setMode(key)}>{key.toUpperCase()}</button>
      ))}
    </div>
  );
  const recents = recent.length > 0 && (
    <div className="color-recent">
      <span className="color-section-label" id={recentId}>{t("Recent colors")}</span>
      <div role="list" aria-labelledby={recentId}>
        {recent.map((color) => {
          const rgb = parseHex(color)!;
          return (
            <span role="listitem" key={color}>
              <button type="button" className="color-recent-swatch" aria-label={t("Use {color}", { color })} title={color} disabled={disabled} style={{ background: cssColor(rgb) }} onClick={() => set(rgb, true)} />
            </span>
          );
        })}
      </div>
    </div>
  );
  return (
    <div className={`color-picker ${disabled ? "disabled" : ""} ${square ? "with-square" : ""}`}>
      <div className="color-picker-swatch" role="img" aria-label={t("{original} {originalHex}, {yours} {hex}", { original: originalLabel, originalHex: toHex(original), yours: (yoursLabel ?? t("yours")).toLowerCase(), hex })}>
        <span style={{ background: cssColor(original), color: textOn(original) }} title={originalNote || undefined}><b style={pill(original)}>{originalLabel}</b></span>
        <span style={{ background: cssColor(value), color: textOn(value) }}><b style={pill(value)}>{yoursLabel ?? (changed ? t("Yours") : t("Yours (unchanged)"))}</b></span>
      </div>
      <div className="color-picker-body">
        {square && (
          <>
            <ColorSquare hue={h} saturation={s} brightness={b} name={t("{label} saturation and brightness", { label: shown })} disabled={disabled} onChange={(saturation, brightness) => setFromHsb([h, saturation, brightness])} onDrag={drag} onCommit={() => remember(latest.current)} />
            <div className="color-picker-sliders hue-only">{hueSlider}</div>
          </>
        )}
        <div className="color-picker-row">
          <input
            className="color-hex"
            aria-label={t("{label} hex color", { label: shown })}
            spellCheck={false}
            maxLength={7}
            disabled={disabled}
            value={hexDraft ?? hex}
            onFocus={(event) => { setHexDraft(hex); const box = event.currentTarget; setTimeout(() => box.select()); }}
            onChange={(event) => setHexDraft(event.target.value)}
            onBlur={() => { if (hexDraft !== null) commitHex(hexDraft); }}
            onKeyDown={(event) => {
              if (event.key === "Enter") { event.preventDefault(); if (hexDraft !== null) commitHex(hexDraft); }
              else if (event.key === "Escape") { if (hexDraft !== null && hexDraft !== hex) event.preventDefault(); setHexDraft(null); }
            }}
          />
          {!square && modes}
          <button type="button" className="color-icon-button" aria-label={t("Copy {hex}", { hex })} title={copied ? t("Copied") : t("Copy hex")} onClick={() => void copy()}>
            <svg viewBox="0 0 16 16" width="15" height="15" aria-hidden="true"><rect x="5" y="5" width="8.5" height="8.5" rx="1.5" fill="none" stroke="currentColor" strokeWidth="1.5" /><path d="M3 10.5V3.5A1 1 0 0 1 4 2.5h6.5" fill="none" stroke="currentColor" strokeWidth="1.5" /></svg>
          </button>
          {copied && <span className="color-copied" role="status">{t("Copied")}</span>}
          <span className="color-picker-spacer" />
          {quick && <button type="button" className="extra-text-button" disabled={disabled} onClick={() => set([0, 0, 0], true)}>{t("Black")}</button>}
          {quick && <button type="button" className="extra-text-button" disabled={disabled || !changed} onClick={onReset}>{t("{label} color", { label: originalLabel })}</button>}
        </div>
        {square ? (
          <>
            {recents}
            <details className="color-picker-exact">
              <summary>{t("Exact values")}</summary>
              <div className="color-picker-row">{modes}</div>
              <div className="color-picker-sliders">{mode === "hsb" ? hsbSliders : rgbSliders}</div>
            </details>
          </>
        ) : (
          <>
            <div className="color-picker-sliders">{mode === "hsb" ? [hueSlider, ...hsbSliders] : rgbSliders}</div>
            {recents}
          </>
        )}
      </div>
    </div>
  );
}
