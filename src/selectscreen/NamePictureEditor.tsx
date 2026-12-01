// i18n-area: selectscreen
import { useRef, useState } from 'react';
import { useT } from '../i18n';
import type { Project } from '../models';
import type { CatalogEntry } from '../components/AssetCatalog';
import { AssetPreview } from '../extras/AssetPreview';
import { ExtraDropzone } from '../extras/Dropzone';
import { ExtraIcon } from '../extras/Icons';
import { sameTarget } from '../extras/models';
import { namePictureRow, savedNamePictures, withNamePictureEnabled, withNamePictureRows } from '../extras/namePicture';

/** The hero's name picture replaced by the user's SVG (`customization.name_pictures`). Shown only
 * when Rust offers the English name picture as replaceable (the backend's switch). The page
 * writes nothing on open; choosing a file, the Include switch and Remove are one step each. All
 * checking and fitting of the SVG is the backend's (its preview is exactly what a build writes). */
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
  const identity = entry.original_sha256 ?? '';
  const status = !row ? t('the game’s picture') : !active || row.enabled === false ? t('Paused') : t('Replaced');
  return <div className="extras-shell ss-editor ss-name-editor">
    <div className="extra-comparison">
      <section>
        <div className="extra-preview-label"><span>{t('Original')}</span><small>{entry.width ?? '—'} × {entry.height ?? '—'}</small></div>
        <AssetPreview request={request} identity={identity} kind="icons" label="Original" disabled={disabled}/>
      </section>
      {row && <section>
        <div className="extra-preview-label"><span>{t('Your replacement')}</span><small>{status}</small></div>
        <AssetPreview request={{...request, source: row.source}} identity={`${identity}:${revision}:${row.source}`} kind="icons" label="Replacement" disabled={disabled}/>
      </section>}
    </div>
    <div className="extra-edit-controls">
      <ExtraDropzone kind="icons" vector source={row?.source ?? ''} disabled={disabled} change={choose}/>
      <p className="hint">{t('Your SVG is fitted into the game picture’s box ({width} × {height}), centred and keeping its shape, and written into both name pictures: the English one and the one for other languages. Vector shapes only (text turned into paths): the game does not draw a picture inside the name picture, so an embedded or linked picture is refused. No scripts, no links to other files, no animation; at most 2 MB.', {width: entry.width ?? '—', height: entry.height ?? '—'})}</p>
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
  </div>;
}
