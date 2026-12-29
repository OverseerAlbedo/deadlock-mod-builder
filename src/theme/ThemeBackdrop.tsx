/** The layer behind the pages: one fixed element under the app frame with two canvases, the
 * palette theme's gradient (drawn once per size or theme) and its pattern (drawn by its own
 * function of time, at most 20 frames a second, 5 while a 3D view is on screen). The pattern
 * is only drawn over the workspace, fades in below the page title, and is cut out around
 * every 3D view. It stops while the window is hidden or an operation runs, and stands
 * still when Windows asks for less motion or the user turned motion off. */
import { useEffect, useRef, useState } from 'react';
import { EFFECT_FADE_PX, FRAME_MS, FRAME_MS_WITH_3D, MOTION_SPEED, backdropMode, effectAlpha, gradientAlpha, type BackdropChoices } from './backdrop';
import { CellField, PATTERNS, makeEnv, parseParams, type Pen } from './backdropEffects';
import type { Theme } from './themes';
import { useReducedMotion } from './reducedMotion';
import './themeBackdrop.css';

const pen = (canvas: HTMLCanvasElement | null): Pen | null => { try { return canvas?.getContext('2d') ?? null; } catch { return null; } };

export interface Box { x: number; y: number; w: number; h: number }
const boxOf = (element: Element): Box => { const r = element.getBoundingClientRect(); return {x: r.left, y: r.top, w: r.width, h: r.height}; };
const visible = (box: Box) => box.w > 0 && box.h > 0;
/** Where the pattern may show: the workspace (the pattern fading in below its page title) minus
 * every 3D view (a canvas other than the layer's own, or a `.viewport`). */
/** Text that sits straight on the workspace with no card under it: Settings' row of section boxes,
 * Mesh mapping's first card, Extras' bottom bar and the New-user setup footer. The pattern
 * stays out of them, so their text reads on the gradient alone (layerContrast's bare rows). */
export const QUIET_AREAS = '.settings-studio > .studio-head, .settings-places, .mapping-start, .extras-bottom-bar, .onboarding-footer';
export function patternArea(root: ParentNode = document, own?: Element | null): {workspace: Box | null; fadeFrom: number; cutouts: Box[]} {
  const workspace = root.querySelector('.workspace');
  const box = workspace ? boxOf(workspace) : null;
  // A page's heading: the shared page title, or Prepare model's and Extras' own heading.
  const title = workspace?.querySelector('.page-title, .prep-heading, .extras-heading');
  const fadeFrom = title ? boxOf(title).y + boxOf(title).h : (box?.y ?? 0);
  // The 3D views, and the places where text sits straight on the workspace (QUIET_AREAS).
  const cutouts = [...root.querySelectorAll(`canvas, .viewport, ${QUIET_AREAS}`)].filter(element => !own?.contains(element)).map(boxOf).filter(visible);
  return {workspace: box, fadeFrom, cutouts};
}
/** Lay the area over a drawn pattern: keep the workspace with the fade, clear the 3D views. */
export function maskPattern(target: Pen, area: ReturnType<typeof patternArea>, w: number, h: number) {
  if (area.workspace) {
    const {x, y, w: ww, h: wh} = area.workspace;
    // Everything outside the workspace goes; inside it the pattern fades in below the title.
    target.clearRect(0, 0, w, y); target.clearRect(0, y + wh, w, h); target.clearRect(0, y, x, wh); target.clearRect(x + ww, y, w, wh);
    target.globalCompositeOperation = 'destination-in';
    const fade = target.createLinearGradient(0, area.fadeFrom - 10, 0, area.fadeFrom + EFFECT_FADE_PX);
    fade.addColorStop(0, 'rgba(0,0,0,0)'); fade.addColorStop(1, 'rgba(0,0,0,1)');
    target.fillStyle = fade; target.fillRect(x, y, ww, wh);
  } else target.clearRect(0, 0, w, h);
  target.globalCompositeOperation = 'source-over';
  for (const cut of area.cutouts) target.clearRect(cut.x - 2, cut.y - 2, cut.w + 4, cut.h + 4);
}
export function drawGradient(target: Pen, theme: Theme, w: number, h: number, on: boolean) {
  target.clearRect(0, 0, w, h);
  target.fillStyle = theme.tokens.surface; target.fillRect(0, 0, w, h);
  if (!on || !theme.stops) return;
  // Top to bottom (0 % at the top, as on the theme's card), tilted to about 165°.
  const tilt = h * 0.13, gradient = target.createLinearGradient(w / 2 - tilt, 0, w / 2 + tilt, h);
  theme.stops.forEach((stop, i) => gradient.addColorStop(i / (theme.stops!.length - 1), stop));
  target.globalAlpha = gradientAlpha(theme); target.fillStyle = gradient; target.fillRect(0, 0, w, h); target.globalAlpha = 1;
}
const signature = (area: ReturnType<typeof patternArea>) => JSON.stringify(area);

export function ThemeBackdrop({theme, choices, busy}: {theme: Theme; choices: BackdropChoices; busy: boolean}) {
  const holder = useRef<HTMLDivElement>(null), under = useRef<HTMLCanvasElement>(null), over = useRef<HTMLCanvasElement>(null);
  const [hidden, setHidden] = useState(() => typeof document !== 'undefined' && document.hidden);
  const reduced = useReducedMotion();
  const [size, setSize] = useState(() => ({w: window.innerWidth, h: window.innerHeight}));
  const mode = backdropMode({theme, choices, hidden, busy, reducedMotion: reduced}), drawn = mode !== 'none';
  // The pattern's own clock, kept across a pause so it goes on where it stopped.
  const clock = useRef(0);

  useEffect(() => {
    const shown = () => setHidden(document.hidden);
    document.addEventListener('visibilitychange', shown);
    let timer = 0;
    const resized = () => { window.clearTimeout(timer); timer = window.setTimeout(() => setSize({w: window.innerWidth, h: window.innerHeight}), 150); };
    window.addEventListener('resize', resized);
    return () => { document.removeEventListener('visibilitychange', shown); window.removeEventListener('resize', resized); window.clearTimeout(timer); };
  }, []);

  // The gradient: once per theme, size and choice.
  useEffect(() => {
    if (!drawn) return;
    const canvas = under.current, target = pen(canvas);
    if (!canvas || !target) return;
    canvas.width = size.w; canvas.height = size.h;
    drawGradient(target, theme, size.w, size.h, choices.gradient);
  }, [drawn, theme, size, choices.gradient]);

  // The pattern: a loop while moving, one picture when still, the last picture while paused.
  useEffect(() => {
    const canvas = over.current, target = pen(canvas);
    if (!canvas || !target || mode === 'none' || mode === 'paused') return;
    canvas.width = size.w; canvas.height = size.h;
    if (!choices.effect || !theme.effect) { target.clearRect(0, 0, size.w, size.h); return; }
    const pattern = PATTERNS[theme.effect.name];
    if (!pattern) return;
    const sheet = document.createElement('canvas'); sheet.width = size.w; sheet.height = size.h;
    const sheetPen = pen(sheet);
    if (!sheetPen) return;
    const env = makeEnv(theme, size.w, size.h), params = parseParams(theme.effect.value);
    const cells = pattern.kind === 'cells' ? new CellField(pattern, env, params) : null;
    if (cells) cells.drawAll(sheetPen);
    let last = 0, frame = 0, drawnArea = '';
    const compose = (area: ReturnType<typeof patternArea>) => {
      target.clearRect(0, 0, size.w, size.h); target.drawImage(sheet, 0, 0); maskPattern(target, area, size.w, size.h);
    };
    const paint = (seconds: number) => {
      if (pattern.kind === 'cells') cells?.step(sheetPen, seconds);
      else { sheetPen.clearRect(0, 0, size.w, size.h); pattern.draw(sheetPen, env, params, clock.current); }
    };
    const area = patternArea(document, holder.current);
    paint(0); compose(area); drawnArea = signature(area);
    if (mode === 'still' || !pattern.moves) {
      // Still: drawn again only when the page under it moves (a scroll, another page, a 3D view).
      const watch = window.setInterval(() => { const now = patternArea(document, holder.current); if (signature(now) !== drawnArea) { drawnArea = signature(now); compose(now); } }, 500);
      return () => window.clearInterval(watch);
    }
    const tick = (now: number) => {
      frame = window.requestAnimationFrame(tick);
      const latest = patternArea(document, holder.current);
      if (now - last < (latest.cutouts.length ? FRAME_MS_WITH_3D : FRAME_MS)) return;
      const seconds = last ? Math.min(0.25, (now - last) / 1000) : 0;
      last = now; clock.current += seconds * MOTION_SPEED;
      paint(seconds * MOTION_SPEED); compose(latest);
    };
    frame = window.requestAnimationFrame(tick);
    return () => window.cancelAnimationFrame(frame);
  }, [mode, theme, size, choices.effect]);

  if (!drawn) return null;
  const alpha = choices.effect ? effectAlpha(theme, choices.strength, choices.gradient) : 0;
  return <div className="theme-backdrop" ref={holder} aria-hidden="true" data-mode={mode}>
    <canvas ref={under}/>
    <canvas ref={over} style={{opacity: alpha}}/>
  </div>;
}
