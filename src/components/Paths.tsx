// i18n-area: settings
import { useEffect, useId, useState, type KeyboardEventHandler } from 'react';
import { basename } from '../api';
import { FILE_GONE } from '../extras/goneFiles';
import { useT } from '../i18n';

/** A chosen path: its file name, opening to the whole path with a copy button. `empty`: shown when there is none (the caller's own text; Not selected by default). */
export function PathValue({ path, empty }: { path?: string | null; empty?: string }) {
  const t = useT();
  const [copied, setCopied] = useState(false), [copyError, setCopyError] = useState(false);
  useEffect(() => { setCopied(false); setCopyError(false); }, [path]);
  if (!path) return <span className="muted">{empty ?? t('Not selected')}</span>;
  async function copy() {
    try { await navigator.clipboard.writeText(path!); setCopied(true); setCopyError(false); }
    catch { setCopyError(true); }
  }
  return <details className="path-value"><summary title={path}>{basename(path)}</summary><div className="path-expanded"><code className="path">{path}</code><button className="tertiary" onClick={() => void copy()}>{copied ? t('Copied') : t('Copy path')}</button>{copyError && <p className="hint" role="status">{t('Copy unavailable. Select the full path above to copy it.')}</p>}</div></details>;
}

/** Presentation only. Callers retain their existing path validation and commit rules. */
export function CompactPathField({ label, value, committed = value, update, browse, disabled, placeholder, onBlur, onKeyDown, checking = false, folder = false, fullPath = false, gone = false, mark = '' }: {
  /** The chosen file is not on the disk now (the page asks: `useGoneFiles`). */ gone?: boolean;
  /** Why the chosen file cannot be used, in the interface language. */ mark?: string;
  label: string; value: string; committed?: string; update: (value: string) => void;
  browse: () => void | Promise<void>; disabled: boolean; placeholder?: string;
  onBlur?: () => void; onKeyDown?: KeyboardEventHandler<HTMLInputElement>; checking?: boolean; folder?: boolean;
  /** Show the whole path once chosen (Settings: the folder matters, not just the file name). */
  fullPath?: boolean;
}) {
  const t = useT(), id = useId(), [expanded, setExpanded] = useState(false);
  const selected = Boolean(committed);
  const name = selected && <span className={fullPath ? "file-name full-path" : "file-name"} title={committed}>{fullPath ? committed : basename(committed)}</span>;
  async function choose() { await browse(); setExpanded(false); }
  if (folder && !selected) return <div className="path-control folder-path-control">
    <label htmlFor={id}>{label}</label><div className="folder-picker"><div><strong>{t('Drop a folder here')}</strong><p>{t('No texture folder selected')}</p></div><button disabled={disabled} aria-label={t('Browse {label}', {label})} onClick={()=>void choose()}>{checking?t('Checking…'):t('Browse…')}</button></div>
    <details className="technical"><summary>{t('Enter folder path')}</summary><div className="path-editor"><input id={id} value={value} disabled={disabled} placeholder={placeholder} onChange={event=>update(event.target.value)} onBlur={onBlur} onKeyDown={onKeyDown}/></div></details>
  </div>;
  return <div className="path-control">
    <label htmlFor={id} onClick={() => setExpanded(true)}>{label}</label>
    {selected && <div className="selected-file">{gone || mark ? <span className="file-name-gone">{name}<small>{gone ? t(FILE_GONE) : mark}</small></span> : name}<div className="row"><button className="tertiary" disabled={disabled} aria-expanded={expanded} aria-controls={`${id}-editor`} onClick={() => setExpanded(!expanded)}>{expanded ? t('Hide path') : t('Edit path')}</button><button disabled={disabled} aria-label={t('Browse {label}', {label})} onClick={() => void choose()}>{checking ? t('Checking…') : folder ? t('Change folder') : t('Replace…')}</button></div></div>}
    <div id={`${id}-editor`} className="path-editor" hidden={selected && !expanded}>
      <div className="row"><input id={id} value={value} disabled={disabled} placeholder={placeholder} onFocus={() => setExpanded(true)} onChange={event => update(event.target.value)} onBlur={onBlur} onKeyDown={onKeyDown} />{!selected && <button disabled={disabled} aria-label={t('Browse {label}', {label})} onClick={() => void choose()}>{checking ? t('Checking…') : t('Browse…')}</button>}</div>
      {selected && <p className="hint">{t('Full path — select to copy, or edit to change the source.')}</p>}
    </div>
  </div>;
}

/** A file name or path that may wrap in a narrow column: it breaks after `/`, `\`, `_` and `-`, while its last three
 * letters and its extension stay together, and a short name stays whole (".vpk" or "mat" alone on a line said nothing). */
export function FileName({ name }: { name: string }) {
  const dot = name.lastIndexOf('.');
  const cut = name.length <= 16 ? 0 : Math.max(0, (dot > 0 && name.length - dot <= 8 ? dot : name.length) - 3);
  const parts = name.slice(0, cut).split(/(?<=[/\_-])/);
  return <>{parts.map((part, i) => <span key={i}>{part}{i < parts.length - 1 && <wbr/>}</span>)}<span className="file-name-end">{name.slice(cut)}</span></>;
}
