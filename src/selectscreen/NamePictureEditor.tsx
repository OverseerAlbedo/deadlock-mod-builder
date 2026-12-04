// i18n-area: selectscreen
import { useRef, useState } from 'react';
import { useT } from '../i18n';
import type { Project } from '../models';
import type { CatalogEntry } from '../components/AssetCatalog';
import { AssetPreview } from '../extras/AssetPreview';
import { ExtraDropzone } from '../extras/Dropzone';
import { ExtraIcon } from '../extras/Icons';
import { sameTarget } from '../extras/models';
import { NAME_MODES, NAME_PLACES, nameLayout, nameModeSized, namePictureRow, savedNameLayout, savedNamePictures, withNameLayout, withNamePictureEnabled, withNamePictureRows, type FullNameLayout, type NameMode, type NamePlace } from '../extras/namePicture';
import type { ExtraPreviewRequest } from '../extras/models';
import { useExtraMedia } from '../extras/media';
import { GradientSlider, type Unit } from '../extras/GradientSlider';
import { NameAreaControl, useNameAreaState } from './NameArea';
import { savedNameArea } from './heroNameArea';

/** The hero's name picture replaced by the user's SVG (`customization.name_pictures`). Shown only
 * when Rust offers the English name picture as replaceable (the backend's switch). The page
 * writes nothing on open; choosing a file, the Include switch and Remove are one step each. All
 * checking and fitting of the SVG is the backend's (its preview is exactly what a build writes: the
 * picture's own page, which the preview box scales to fit by its shape as the game does). */
export function NamePictureEditor({project, update, disabled, entry, active}: {
  project: Project; update: (project: Project) => void; disabled: boolean;
  /** The game's English name picture (the catalog row Rust offers). */
  entry: CatalogEntry; active: boolean;
}) {
  const t = useT();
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
  const areaState = useNameAreaState(project);
  const ownArea = areaState?.open ? savedNameArea(project) : {};
  const shaped = Object.keys(ownArea).length ? {...request, name_area: ownArea} : request;
  // The replacement as the build writes it: the saved way (none for the default).
  const written = row ? {...shaped, source: row.source, ...(row.layout ? {name_layout: row.layout} : {})} : null;
  const identity = entry.original_sha256 ?? '';
  const answers = useNameAnswers(shaped, written, `${identity}:${revision}:${row?.source ?? ''}`);
  const status = !row ? t('the game’s picture') : !active || row.enabled === false ? t('Paused') : t('Replaced');
  return <div className="extras-shell ss-editor ss-name-editor">
    <div className="extra-comparison">
      <section>
        <div className="extra-preview-label"><span>{t('Original')}</span><small>{entry.width ?? '—'} × {entry.height ?? '—'}</small></div>
        <AssetPreview request={request} identity={identity} kind="icons" label="Original" disabled={disabled}/>
      </section>
      {row && <section>
        <div className="extra-preview-label"><span>{t('Your replacement')}</span><small>{status}</small></div>
        <AssetPreview request={written} answer={answers.main} identity={`${identity}:${revision}:${row.source}`} kind="icons" label="Replacement" disabled={disabled}/>
      </section>}
    </div>
    <div className="extra-edit-controls">
      <ExtraDropzone kind="icons" vector source={row?.source ?? ''} disabled={disabled} change={choose}/>
      <p className="hint">{t('The game fits your picture into the name’s area, keeping its shape and centring it: a wide, flat picture is drawn wide and low, a tall one narrow. Your SVG is written into both name pictures: the English one and the one for other languages. Vector shapes only (text turned into paths): the game does not draw a picture inside the name picture, so an embedded or linked picture is refused. No scripts, no links to other files, no animation; at most 2 MB.')}</p>
      <p className="hint">{t('A PNG is traced into vector shapes when you choose it: the lettering is found by its transparency (in a picture without transparency, by its brightness) and drawn in its own colour, in one colour. The app keeps the traced SVG, so the PNG can change or move afterwards; choose it again to trace it again.')}</p>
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
    {row && written && <NameOptions {...answers} layout={nameLayout(row)} disabled={disabled} stage={!areaState?.open}
      save={layout => write(withNameLayout(savedNamePictures(projectRef.current), layout), true)}/>}
    <NameAreaControl project={project} update={update} disabled={disabled} state={areaState} picture={row && active && row.enabled !== false ? answers.main.url : undefined}/>
  </div>;
}

type Answer = ReturnType<typeof useExtraMedia>;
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
/** Layout units of the name area to pixels in the drawing (the game's usual area, 500 × 160, is 300 × 96). */
const SCALE = 0.6;

/** One of the four ways, drawn small: the backend's written picture for it in the area's shape. */
function Mini({url, area}: {url: string; area: [number, number]}) {
  return <span className="ss-name-mini" style={{width: `${Math.round(30 * area[0] / area[1])}px`}}>{url && <img src={url} alt=""/>}</span>;
}

/** How the picture sits in the hero's name area: Fit, Fill, Stretch or As drawn, a size and a
 * place (size and place for Fit and As drawn), and the area drawn in the hero's shape with the
 * picture as the build writes it. The backend writes the picture and reads the area from the
 * game's files; one step per change (none for a choice already made), nothing on open. */
function NameOptions({main, minis, layout, disabled, save, stage = true}: {
  main: Answer; minis: Record<NameMode, Answer>; layout: FullNameLayout; disabled: boolean;
  /** Draw the area with the picture (the name area's own drawing takes its place when the app applies one). */
  stage?: boolean;
  save: (layout: FullNameLayout) => void;
}) {
  const t = useT();
  // The area and whether the picture can be measured: from the written picture, else from As drawn (always written).
  const details = main.media?.details ?? minis.as_drawn.media?.details;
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
    {!measurable && <p className="ss-refusal ss-name-unmeasured">{t('The app cannot measure this picture: it has text, styles, transforms, effects, reused shapes or a drawing program’s own data in it. It is drawn as it is, with its own margins. To use Fit, Fill and Stretch, turn text into shapes, apply the transforms and save as plain SVG in your drawing program.')}</p>}
    <div className="ss-name-ways" role="radiogroup" aria-label={t('How the picture sits in the name area')}>
      {ways.map(([id, label, what]) => {
        const off = disabled || (!measurable && id !== 'as_drawn');
        return <button key={id} type="button" role="radio" aria-checked={mode === id} disabled={off} className={`ss-name-way ${mode === id ? 'selected' : ''}`} onClick={() => set({mode: id})}>
          <Mini url={minis[id].url} area={area}/>
          <strong>{label}</strong><small>{what}</small>
        </button>;
      })}
    </div>
    <div className="ss-name-sizing">
      <div className="ss-name-size">
        <GradientSlider label={t('Size')} value={draft ?? layout.size} min={30} max={100} step={1} unit={percent} track="linear-gradient(90deg, hsl(calc(var(--hue) + 4) 10% 20%), hsl(calc(var(--hue) + 4) 8% 48%))" handle="var(--text)"
          disabled={disabled || !sized}
          onDrag={active => { dragging.current = active; if (!active && draft !== null) { set({size: draft}); setDraft(null); } }}
          onChange={value => { if (dragging.current) setDraft(value); else { setDraft(null); set({size: value}); } }}/>
      </div>
      <div className="ss-name-place"><span className="ss-name-place-label" aria-hidden="true">{t('Place')}</span>
        <div className="ss-name-place-grid" role="radiogroup" aria-label={t('Place in the name area')}>
          {NAME_PLACES.map(place => <button key={place} type="button" role="radio" aria-label={places[place]} title={places[place]} aria-checked={layout.place === place}
            disabled={disabled || !sized} className={layout.place === place ? 'selected' : ''} onClick={() => set({place})}><span/></button>)}
        </div>
      </div>
    </div>
    {!sized && <p className="hint">{t('Fill and Stretch always cover the whole name area, so Size and Place do not apply.')}</p>}
    {stage && <div className="ss-name-stage">
      <div className="ss-name-area" role="img" aria-label={areaName} style={{width: `${Math.round(area[0] * SCALE)}px`, height: `${Math.round(area[1] * SCALE)}px`}}>
        {main.url && <img src={main.url} alt=""/>}
        <span className="ss-name-area-label" aria-hidden="true">{areaName}</span>
      </div>
      <div className="ss-name-tags" aria-hidden="true">{[0, 1, 2].map(i => <span key={i} className="ss-name-tag"/>)}</div>
      <div className="ss-name-icons" aria-hidden="true">{[0, 1, 2, 3].map(i => <span key={i} className="ss-name-icon"/>)}</div>
    </div>}
    {main.error && <p className="ss-refusal">{main.error}</p>}
    {details && details.area_read === false && <p className="hint">{t('The game’s name area for this hero could not be read, so the usual 500 × 160 is used.')}</p>}
  </div>;
}
