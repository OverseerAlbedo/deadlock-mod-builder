// i18n-area: selectscreen
import { useRef, useState } from 'react';
import { useT } from '../i18n';
import type { Project } from '../models';
import type { CatalogEntry } from '../components/AssetCatalog';
import { AssetPreview } from '../extras/AssetPreview';
import { ExtraDropzone } from '../extras/Dropzone';
import { ExtraIcon } from '../extras/Icons';
import { GAME_CHANGED, gameFileChanged, sameTarget } from '../extras/models';
import { GameChangedNotice } from '../extras/GameChanged';
import { GoneFile } from '../extras/GoneFile';
import { FILE_GONE, isFileGone } from '../extras/goneFiles';
import { NAME_MODES, NAME_PLACES, nameLayout, nameModeSized, namePictureRow, savedNameLayout, savedNamePictures, withNameLayout, withNamePictureEnabled, withNamePictureRows, type FullNameLayout, type NameMode, type NamePlace } from '../extras/namePicture';
import type { ExtraPreviewRequest } from '../extras/models';
import { useExtraMedia } from '../extras/media';
import { GradientSlider, type Unit } from '../extras/GradientSlider';
import { useExplanations } from '../studio/Explanations';
import { NameAreaControl, useNameAreaQuestion } from './NameArea';
import { TAG_ROW, areaKnown, nameSize, nameSizeMax, savedNameArea, shownArea, sizedName, underName, withNameArea, type FullArea, type NameAreaState } from './heroNameArea';

/** The hero's name picture replaced by the user's SVG (`customization.name_pictures`). Shown only
 * when Rust offers the English name picture as replaceable (the backend's switch). The page
 * writes nothing on open; choosing a file, the Include switch and Remove are one step each. All
 * checking and fitting of the SVG is the backend's (its preview is exactly what a build writes: the
 * picture's own page, which the preview box scales to fit by its shape as the game does). */
/** What the game does with a name picture and which files it can be made from. In Explanations Full
 * under the drop zone; in Short the page's title line holds it behind its "?". */
export function NamePictureRules() {
  const t = useT();
  return <>
    <p className="hint">{t('The game fits your picture into the name’s area, keeping its shape and centring it: a wide, flat picture is drawn wide and low, a tall one narrow. Your SVG is written into both name pictures: the English one and the one for other languages. Vector shapes only (text turned into paths): the game does not draw a picture inside the name picture, so an embedded or linked picture is refused. No scripts, no links to other files, no animation; at most 2 MB.')}</p>
    <p className="hint">{t('A PNG is traced into vector shapes when you choose it: the lettering is found by its transparency (in a picture without transparency, by its brightness) and drawn in its own colour, in one colour. The app keeps the traced SVG, so the PNG can change or move afterwards; choose it again to trace it again.')}</p>
  </>;
}

export function NamePictureEditor({project, update, disabled, entry, active, view}: {
  project: Project; update: (project: Project) => void; disabled: boolean;
  /** The game's English name picture (the catalog row Rust offers). */
  entry: CatalogEntry; active: boolean;
  /** Where the page shows the name area's drawing (NameAreaControl's `view`). */view?: HTMLElement | null;
}) {
  const t = useT();
  const short = useExplanations()[0] === 'short';
  const projectRef = useRef(project); projectRef.current = project;
  const [revision, setRevision] = useState(0);
  const rows = savedNamePictures(project);
  const row = rows.find(r => sameTarget(r.target, entry.target)) ?? null;
  const write = (next: typeof rows, activate: boolean) => update(withNamePictureRows(projectRef.current, next, activate));
  const choose = (source: string) => {
    const saved = savedNamePictures(projectRef.current);
    const existing = saved.find(r => sameTarget(r.target, entry.target));
    write([namePictureRow(entry, source, existing)], true);
    setRevision(v => v + 1);
  };
  const request = {hero_path: project.original_model, target: entry.target, kind: 'icons' as const, max_dimension: 512};
  // The hero's name area: when the app applies it, the project's own height and width shape the written picture.
  const {value: areaState, waiting} = useNameAreaQuestion(project);
  const ownArea = areaState?.open ? savedNameArea(project) : {};
  const shaped = Object.keys(ownArea).length ? {...request, name_area: ownArea} : request;
  // The replacement as the build writes it: the saved way (none for the default).
  const written = row ? {...shaped, source: row.source, ...(row.layout ? {name_layout: row.layout} : {})} : null;
  const identity = entry.original_sha256 ?? '';
  // A file that is not there now (the page asks) draws nothing; asked for again when it is back.
  const gone = isFileGone(row?.source);
  const answers = useNameAnswers(shaped, gone ? null : written, `${identity}:${revision}:${row?.source ?? ''}`);
  // A picture the app cannot measure: said beside the ways, under the name area's drawing, where that stands in its own column.
  const unmeasured = row && writtenDetails(answers.main, answers.minis)?.measurable === false;
  const beside = Boolean(view && areaState?.open);
  const gameChanged = Boolean(!gone && active && row && row.enabled !== false && gameFileChanged(row, entry));
  const status = !row ? t('the game’s picture') : !active || row.enabled === false ? t('Paused') : gone ? t(FILE_GONE) : gameChanged ? t(GAME_CHANGED) : t('Replaced');
  return <div className="extras-shell ss-editor ss-name-editor">
    <div className="ss-name-file">
    {gameChanged && <GameChangedNotice disabled={disabled} keep={() => write(savedNamePictures(projectRef.current).map(r => sameTarget(r.target, entry.target) ? {...r, original_sha256: entry.original_sha256 ?? undefined} : r), false)}/>}
    <div className="extra-comparison">
      <section>
        <div className="extra-preview-label"><span>{t('Original')}</span><small>{entry.width ?? '—'} × {entry.height ?? '—'}</small></div>
        <AssetPreview request={request} identity={identity} kind="icons" label="Original" disabled={disabled}/>
      </section>
      {row && <section>
        <div className="extra-preview-label"><span>{t('Your replacement')}</span><small>{status}</small></div>
        {gone ? <GoneFile kind="icons"/> : <AssetPreview request={written} answer={answers.main} identity={`${identity}:${revision}:${row.source}`} kind="icons" label="Replacement" disabled={disabled}/>}
      </section>}
    </div>
    <div className="extra-edit-controls">
      <ExtraDropzone kind="icons" vector source={row?.source ?? ''} disabled={disabled} change={choose}/>
      {!short && <NamePictureRules/>}
      {row && <div className="extra-replacement-actions">
        <label className="extra-toggle">
          <input type="checkbox" checked={row.enabled !== false} disabled={disabled} onChange={e => write(withNamePictureEnabled(savedNamePictures(projectRef.current), e.target.checked), true)}/>
          <span aria-hidden="true"/>
          <strong>{t('Include in build')}</strong>
        </label>
        <button className="extra-remove" disabled={disabled} onClick={() => write([], false)}>
          <ExtraIcon name="close" size={15}/>{t('Remove replacement')}
        </button>
      </div>}
    </div>
    </div>
    <div className="ss-name-sits">
    {row && written && <NameOptions {...answers} layout={nameLayout(row)} disabled={disabled} stage={!waiting && !areaState?.open} noted={waiting ? 'later' : beside ? 'last' : 'first'} awaited={waiting}
      grow={areaState?.open && areaKnown(areaState) ? {state: areaState, area: shownArea(savedNameArea(project), areaState.game)} : undefined}
      save={(layout, area) => {
        const next = withNamePictureRows(projectRef.current, withNameLayout(savedNamePictures(projectRef.current), layout), true);
        // The Size past the game's area saves the area with the picture's size, in one step.
        update(area && areaState ? withNameArea(next, area, areaState.game) : next);
      }}/>}
    <NameAreaControl project={project} update={update} disabled={disabled} state={areaState} picture={row && active && row.enabled !== false ? answers.main.url : undefined}
      shape={shapeOf(answers.main)} view={view} note={unmeasured && beside && <Unmeasured/>}/>
    {/* The drawing's place from the start: the card keeps its width, and in one column its height, when the area's answer comes. */}
    {waiting && view && <NameAreaControl project={project} update={update} disabled view={view} awaited/>}
    </div>
  </div>;
}

type Answer = ReturnType<typeof useExtraMedia>;
/** What the backend says of the picture: from the written one, else from As drawn (always written). */
const writtenDetails = (main: Answer, minis: Record<NameMode, Answer>) => main.media?.details ?? minis.as_drawn.media?.details;
const UNMEASURED = 'ss-name-unmeasured';
/** Why only As drawn can be chosen. */
function Unmeasured({last}: {/** The second one of the card. */last?: boolean}) {
  const t = useT();
  return <p id={last ? undefined : UNMEASURED} className="ss-refusal ss-name-unmeasured">{t('The app cannot measure this picture: it has text, styles, transforms, effects, reused shapes or a drawing program’s own data in it. It is drawn as it is, with its own margins. To use Fit, Fill and Stretch, turn text into shapes, apply the transforms and save as plain SVG in your drawing program.')}</p>;
}
/** The page of a written picture (width, height), when the answer says it. */
function shapeOf(answer: Answer): [number, number] | undefined {
  const details = answer.media?.details;
  const width = Number(details?.width), height = Number(details?.height);
  return width > 0 && height > 0 ? [width, height] : undefined;
}
/** The card's previews: each way at full size in the middle (its small drawing) and the picture as
 * the build writes it (`written`, shown in the replacement box and on the stage). A request equal to
 * another is sent once and shares its answer. */
function useNameAnswers(request: ExtraPreviewRequest, written: ExtraPreviewRequest | null, identity: string) {
  // The default way has no layout.
  const way = (mode: NameMode): ExtraPreviewRequest | null => written && {...request, source: written.source, ...(mode === 'fit' ? {} : {name_layout: {mode}})};
  const minis: Record<NameMode, Answer> = {
    fit: useExtraMedia(way('fit'), identity), fill: useExtraMedia(way('fill'), identity),
    stretch: useExtraMedia(way('stretch'), identity), as_drawn: useExtraMedia(way('as_drawn'), identity),
  };
  const same = NAME_MODES.find(mode => JSON.stringify(way(mode)) === JSON.stringify(written));
  const own = useExtraMedia(same ? null : written, identity);
  return {main: same ? minis[same] : own, minis};
}

/** The size slider's unit: whole percent. */
const percent: Unit = {
  format: value => `${Math.round(value)}%`,
  parse: text => { const n = Number.parseFloat(text.replace('%', '').trim()); return Number.isFinite(n) ? n : null; },
};
/** Layout units of the name area to pixels in the drawing at most (the game's usual area, 500 × 160, is
 * 300 × 96); a narrower card draws the whole of it smaller. */
const SCALE = 0.6;
/** Room round the drawing, and above the area for its label, in layout units. */
const MARGIN = 20, LABEL = 30;

/** A drawing of the select screen round the name (not the game), in the game's layout units: the
 * hero's name area with the written picture drawn whole and centred in it, as the game draws the page,
 * and the tags and ability icons under it at the game's sizes and gaps. */
function NameStage({url, area, label}: {url: string; area: [number, number]; label: string}) {
  const width = Math.max(area[0], TAG_ROW) + 2 * MARGIN;
  const centre = width / 2, top = MARGIN + LABEL, x = centre - area[0] / 2;
  const {tags, icons, end} = underName(centre, top + area[1]);
  return <div className="ss-name-stage">
    <svg role="img" aria-label={label} viewBox={`0 0 ${width} ${end + MARGIN}`} style={{width: `${width * SCALE}px`}}>
      <rect className="ss-name-area" x={x} y={top} width={area[0]} height={area[1]}/>
      {url && <image href={url} x={x} y={top} width={area[0]} height={area[1]} preserveAspectRatio="xMidYMid meet"/>}
      <text className="ss-name-area-label" x={x + area[0]} y={top - 9} textAnchor="end" aria-hidden="true">{label}</text>
      {tags.map((tag, i) => <rect key={i} className="ss-name-tag" {...tag} rx={3}/>)}
      {icons.map((icon, i) => <circle key={i} className="ss-name-icon" {...icon}/>)}
    </svg>
  </div>;
}

/** One of the four ways, drawn small: the backend's written picture for it in the area's shape. */
function Mini({url, area}: {url: string; area: [number, number]}) {
  return <span className="ss-name-mini" style={{width: `${Math.round(30 * area[0] / area[1])}px`}}>{url && <img src={url} alt=""/>}</span>;
}

/** How the picture sits in the hero's name area: Fit, Fill, Stretch or As drawn, a size and a
 * place (size and place for Fit and As drawn), and the area drawn in the hero's shape with the
 * picture as the build writes it. The backend writes the picture and reads the area from the
 * game's files; one step per change (none for a choice already made), nothing on open. */
function NameOptions({main, minis, layout, disabled, save, stage = true, noted = 'first', awaited = false, grow}: {
  main: Answer; minis: Record<NameMode, Answer>; layout: FullNameLayout; disabled: boolean;
  /** Draw the area with the picture (the name area's own drawing takes its place when the app applies one). */
  stage?: boolean;
  /** Where it is said that a picture cannot be measured: over the ways; last here, seen only in one column (beside this column it
   * stands under the name area's drawing, which in one column stands over these fields); or not yet. */
  noted?: 'first' | 'last' | 'later';
  /** The name area's answer is on its way: `grow` may follow. */
  awaited?: boolean;
  /** The hero's name area when the app applies it: the Size then goes past 100, growing the area with the picture. */
  grow?: {state: NameAreaState; area: FullArea};
  /** Save the way; with an area, the name area too (in the same step). */
  save: (layout: FullNameLayout, area?: FullArea) => void;
}) {
  const t = useT();
  // The area and whether the picture can be measured.
  const details = writtenDetails(main, minis);
  const area: [number, number] = [Number(details?.area_width) || 500, Number(details?.area_height) || 160];
  const measurable = details?.measurable !== false;
  // A picture that cannot be measured is drawn as it is, whatever way is saved (the row is not rewritten).
  const mode: NameMode = measurable ? layout.mode : 'as_drawn';
  const shown: FullNameLayout = {...layout, mode};
  const sized = nameModeSized(mode);
  const [draft, setDraft] = useState<number | null>(null);
  const dragging = useRef(false);
  const set = (change: Partial<FullNameLayout>) => {
    const next = {...shown, ...change};
    if (JSON.stringify(savedNameLayout(next)) !== JSON.stringify(savedNameLayout(shown))) save(next);
  };
  // Past the game's area: the Size measured against the game's area, for the picture's own shape (the
  // way's full-size page: Fit's cropped page, As drawn's whole page), and where the box and limits end it.
  const picture = sized && grow ? shapeOf(minis[mode]) : undefined;
  const growing = grow && picture ? {game: grow.state.game, limits: grow.state.limits, area: grow.area, picture} : null;
  // Whether the Size goes past 100 is known once the picture is read: its sentence keeps its place until then.
  const waiting = Boolean(sized && (awaited || grow && !picture && minis[mode].loading));
  const size = growing ? nameSize(layout.size, growing.area, growing.picture, growing.game) : layout.size;
  const most = growing ? nameSizeMax(growing.area, growing.picture, growing.game, growing.limits) : 100;
  const setSize = (value: number) => {
    if (!growing) { set({size: value}); return; }
    const out = sizedName(value, growing.area, growing.picture, growing.game, growing.limits);
    const next = {...shown, size: out.size};
    const area = growing.area;
    const same = (Object.keys(area) as (keyof FullArea)[]).every(key => area[key] === out.area[key]);
    if (same) set({size: out.size}); else save(next, out.area);
  };
  const ways: [NameMode, string, string][] = [
    ['fit', t('Fit'), t('The whole drawing, as large as the area allows')],
    ['fill', t('Fill'), t('Covers the area; what sticks out is cut off')],
    ['stretch', t('Stretch'), t('Pulled to the area’s shape')],
    ['as_drawn', t('As drawn'), t('Your page with its margins')],
  ];
  const places: Record<NamePlace, string> = {
    top_left: t('Top left'), top: t('Top'), top_right: t('Top right'), left: t('Left'), center: t('Middle'),
    right: t('Right'), bottom_left: t('Bottom left'), bottom: t('Bottom'), bottom_right: t('Bottom right'),
  };
  const areaName = t('Name area {width} × {height}', {width: area[0], height: area[1]});
  return <div className="ss-name-options">
    <h4 className="ss-name-options-title">{t('How the picture sits in the name area')}</h4>
    {!measurable && noted === 'first' && <Unmeasured/>}
    <div className="ss-name-ways" role="radiogroup" aria-label={t('How the picture sits in the name area')}>
      {ways.map(([id, label, what]) => {
        const off = disabled || (!measurable && id !== 'as_drawn');
        return <button key={id} type="button" role="radio" aria-checked={mode === id} disabled={off} aria-describedby={!measurable && off ? UNMEASURED : undefined} className={`ss-name-way ${mode === id ? 'selected' : ''}`} onClick={() => set({mode: id})}>
          <Mini url={minis[id].url} area={area}/>
          <strong>{label}</strong><small>{what}</small>
        </button>;
      })}
    </div>
    <div className="ss-name-sizing">
      <div className="ss-name-size">
        <GradientSlider label={t('Size')} value={draft ?? size} min={30} max={most} step={1} unit={percent} track="linear-gradient(90deg, hsl(calc(var(--hue) + 4) 10% 20%), hsl(calc(var(--hue) + 4) 8% 48%))" handle="var(--text)"
          disabled={disabled || !sized}
          onDrag={active => { dragging.current = active; if (!active && draft !== null) { setSize(draft); setDraft(null); } }}
          onChange={value => { if (dragging.current) setDraft(value); else { setDraft(null); setSize(value); } }}/>
        {(waiting || growing && most > 100 && sized) && <small className={waiting ? 'hint waiting' : 'hint'} aria-hidden={waiting || undefined}>{t('Past 100% the name area grows with the picture, up to {width} × {height}: the largest area the game’s box holds where the area is now. Beside the hero badge the game may squeeze the name a little narrower.', growing ? sizedName(most, growing.area, growing.picture, growing.game, growing.limits).area : {width: grow?.state.limits.width[1] ?? '', height: grow?.state.limits.height[1] ?? ''})}</small>}
      </div>
      <div className="ss-name-place"><span className="ss-name-place-label" aria-hidden="true">{t('Place')}</span>
        <div className="ss-name-place-grid" role="radiogroup" aria-label={t('Place in the name area')}>
          {NAME_PLACES.map(place => <button key={place} type="button" role="radio" aria-label={places[place]} title={places[place]} aria-checked={layout.place === place}
            disabled={disabled || !sized} className={layout.place === place ? 'selected' : ''} onClick={() => set({place})}><span/></button>)}
        </div>
      </div>
    </div>
    {!sized && <p className="hint">{t('Fill and Stretch always cover the whole name area, so Size and Place do not apply.')}</p>}
    {stage && <NameStage url={main.url} area={area} label={areaName}/>}
    {main.error && <p className="ss-refusal">{main.error}</p>}
    {details && details.area_read === false && <p className="hint">{t('The game’s name area for this hero could not be read, so the usual 500 × 160 is used.')}</p>}
    {!measurable && noted === 'last' && <div className="ss-name-last-note"><Unmeasured last/></div>}
  </div>;
}
