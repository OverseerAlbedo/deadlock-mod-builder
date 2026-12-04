// i18n-area: selectscreen
import { useT } from '../i18n';

/** The parts of the game's hero select screen this page changes, numbered as on the page. */
export type ScreenPart = 'roster' | 'pose' | 'name' | 'tags' | 'abilities';

/** A simplified drawing of the game's hero select screen (`citadel_popup_roster_select`): the hero
 * grid on the left, the hero in the scene, the name picture, the three tags and the ability circles
 * at the bottom right. Positions are on a 320 × 180 canvas, read from the game's layout files; when a
 * game update moves a part, only this table changes. */
export const SCREEN_PARTS: readonly {id: ScreenPart; mark: string; at: [number, number]; shapes: readonly Shape[]}[] = [
  {id: 'pose', mark: '1', at: [205, 42], shapes: [{kind: 'circle', x: 178, y: 46, r: 11, tone: 'hero'}, {kind: 'path', d: 'M162 60 Q178 54 194 60 L198 112 L188 112 L186 150 L180 150 L178 116 L176 150 L170 150 L168 112 L158 112 Z', tone: 'hero'}]},
  {id: 'roster', mark: '2', at: [48, 72], shapes: [{kind: 'rect', x: 34, y: 58, w: 18, h: 29, r: 2, tone: 'card'}]},
  {id: 'name', mark: '3', at: [210, 108], shapes: [{kind: 'rect', x: 218, y: 112, w: 84, h: 16, r: 2, tone: 'name'}]},
  {id: 'tags', mark: '4', at: [302, 137], shapes: [0, 1, 2].map(i => ({kind: 'rect' as const, x: 216 + i * 30, y: 133, w: 26, h: 8, r: 1.5, tone: 'tag'}))},
  {id: 'abilities', mark: '5', at: [309, 162], shapes: [0, 1, 2, 3].map(i => ({kind: 'circle' as const, x: 228 + i * 20, y: 156, r: 6.5, tone: 'ability'}))},
];
type Shape = {kind: 'rect'; x: number; y: number; w: number; h: number; r: number; tone: string} | {kind: 'circle'; x: number; y: number; r: number; tone: string} | {kind: 'path'; d: string; tone: string};

/** The colours of the tags and ability circles as the project sets them (CSS colours; absent: the drawing's own). */
export interface MapColors { background?: string; words?: string; icons?: string }

function Shapes({shapes, className, colors}: {shapes: readonly Shape[]; className: string; colors?: MapColors}) {
  const paint = (tone: string) => tone === 'tag' && colors?.background ? {fill: colors.background} : tone === 'ability' && colors?.icons ? {stroke: colors.icons, fill: colors.icons} : undefined;
  return <>{shapes.map((shape, i) => shape.kind === 'rect'
    ? <g key={i}><rect className={`${className} ss-map-${shape.tone}`} style={paint(shape.tone)} x={shape.x} y={shape.y} width={shape.w} height={shape.h} rx={shape.r}/>
      {shape.tone === 'tag' && colors?.words && <rect className="ss-map-tag-words" style={{fill: colors.words}} x={shape.x + 4} y={shape.y + shape.h / 2 - 1} width={shape.w - 8} height="2" rx="1"/>}</g>
    : shape.kind === 'circle' ? <circle key={i} className={`${className} ss-map-${shape.tone}`} style={paint(shape.tone)} cx={shape.x} cy={shape.y} r={shape.r}/>
      : <path key={i} className={`${className} ss-map-${shape.tone}`} d={shape.d}/>)}</>;
}

/** The drawing, with the selected part's box lit. A click on a part selects it. The tags and the
 * ability circles take the project's colours (`colors`). */
export function ScreenMap({lit, select, colors}: {lit: ScreenPart | null; select?: (part: ScreenPart) => void; colors?: MapColors}) {
  const t = useT();
  return <svg className="ss-map" viewBox="0 0 320 180" role="img" aria-label={t('The hero select screen, simplified')} data-lit={lit ?? ''}>
    <rect className="ss-map-frame" x="0.5" y="0.5" width="319" height="179" rx="6"/>
    <path className="ss-map-bg" d="M150 0 L262 0 L210 180 L118 180 Z"/>
    <text className="ss-map-title" x="12" y="16">{t('SELECT HERO')}</text>
    {Array.from({length: 12}, (_, i) => i === 5 ? null : <rect key={i} className="ss-map-card" x={12 + (i % 4) * 22} y={24 + Math.floor(i / 4) * 34} width="18" height="29" rx="2"/>)}
    <rect className="ss-map-play" x="12" y="134" width="84" height="14" rx="3"/>
    {[0, 1, 2, 3].map(i => <circle key={`s${i}`} className="ss-map-ability" cx="306" cy={60 + i * 12} r="3.5"/>)}
    {SCREEN_PARTS.map(part => <g key={part.id} className={`ss-map-part ${lit === part.id ? 'lit' : ''} ${lit && lit !== part.id ? 'dim' : ''}`} data-part={part.id}
      onClick={select ? () => select(part.id) : undefined}>
      <Shapes shapes={part.shapes} className="ss-map-shape" colors={colors}/>
      <g className="ss-map-mark"><circle cx={part.at[0]} cy={part.at[1]} r="7"/><text x={part.at[0]} y={part.at[1] + 3.2} textAnchor="middle">{part.mark}</text></g>
    </g>)}
  </svg>;
}
