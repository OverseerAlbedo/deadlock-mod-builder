// i18n-area: build
// The size of a built or installed mod: the total, a bar split by group with its
// legend and, for a mod made here whose textures the backend found much larger
// than the hero's own, the textures hint (the numbers are all measured: mod_size.rs).
import { useState } from 'react';
import { tp, useT } from '../i18n';
import type { ModSize } from '../models';
import { basename } from '../api';
import { megabytes } from './installedModsText';
import { groupRows, hintFor, largerThanHero, pixelsText, sizeText } from './modSizeText';
import './modSize.css';

function SizeBar({size, thin = false}: {size: ModSize; thin?: boolean}) {
  const parts = groupRows(size).filter(row => row.bytes > 0 && size.total > 0);
  return <div className={`mod-size-bar${thin ? ' thin' : ''}`} data-testid="mod-size-bar" aria-hidden="true">
    {parts.map(row => <span key={row.group} className={`mod-size-part ${row.group}`} style={{width: `${(row.bytes / size.total) * 100}%`}}/>)}
  </div>;
}

function LargestFiles({size}: {size: ModSize}) {
  const t = useT();
  return <table className="mod-size-largest" aria-label={t('Largest files')}>
    <thead><tr><th scope="col">{t('Largest files')}</th><th scope="col">{t('Pixels')}</th><th scope="col" className="num">{t('Size')}</th></tr></thead>
    <tbody>{size.largest.map(file => <tr key={file.path} className={largerThanHero(file, size) ? 'larger' : undefined} title={file.path}>
      <td className="mono">{basename(file.path)}</td><td className="px">{file.pixels ? pixelsText(file.pixels) : ''}</td><td className="num">{sizeText(file.bytes)}</td>
    </tr>)}</tbody>
  </table>;
}

/** The Size row of Last completed build and of an installed mod's details. */
export function SizeDetails({size, madeHere}: {size: ModSize; madeHere: boolean}) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const hint = hintFor(size, madeHere);
  return <div className="mod-size">
    <div className="mod-size-line"><b>{sizeText(size.total)}</b>{size.textures > 0 && <span className="muted">{tp(size.textures, {one: '{count} texture', other: '{count} textures'})}</span>}</div>
    <SizeBar size={size}/>
    <ul className="mod-size-legend" aria-label={t('What takes the space')}>
      {groupRows(size).map(row => <li key={row.group} className={row.bytes > 0 ? undefined : 'none'}>
        <i className={`mod-size-part ${row.group}`} aria-hidden="true"/>{row.bytes >= 1048576 && row.percent >= 1 ? t('{name} {size} ({percent}%)', {name: row.name, size: row.text, percent: row.percent}) : t('{name} {size}', {name: row.name, size: row.text})}
      </li>)}
    </ul>
    {hint && <div className="mod-size-hint" role="note">
      <strong>{hint.title}</strong>
      {hint.lines.map(line => <p key={line}>{line}</p>)}
      <div className="row"><button type="button" aria-expanded={open} onClick={() => setOpen(!open)}>{open ? t('Hide the large textures') : t('Show the large textures')}</button></div>
      {open && <LargestFiles size={size}/>}
    </div>}
  </div>;
}

/** The size under the file name of an installed row: the total, a thin bar and "Large textures" when the hint shows. */
export function RowSize({size, bytes, madeHere}: {size?: ModSize; bytes: number; madeHere: boolean}) {
  const t = useT();
  if (!size) return <small>{megabytes(bytes)}</small>;
  const hint = hintFor(size, madeHere);
  return <>
    <small>{sizeText(size.total)}</small>
    <SizeBar size={size} thin/>
    {hint && <small className="mod-size-warn" title={hint.short}>{t('Large textures')}</small>}
  </>;
}
