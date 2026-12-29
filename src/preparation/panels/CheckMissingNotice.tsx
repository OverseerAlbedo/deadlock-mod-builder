// i18n-area: prepare
import { useEffect, useRef } from 'react';
import { useT } from '../../i18n';
import { checkMissingText, type CheckMissing } from '../checkMissing';
import { PrepIcon } from '../PreparationChrome';
import { BUTTON_NAMES } from '../pageNames';

/** The saved preparation could not be opened, or a new one not taken, because the check of the model file is gone; the button makes it anew.
 * It stands at the top of the page and is brought into sight, wherever the page was scrolled to. */
export function CheckMissingNotice({gone,busy,check}:{gone:CheckMissing;busy:boolean;check:()=>void}){
  const t=useT(),notice=useRef<HTMLDivElement>(null);
  // In braces: scrollIntoView can return a Promise (WebView2 159), and React would call what an effect returns when the notice goes.
  useEffect(()=>{notice.current?.scrollIntoView?.({block:'center'});},[gone]);
  return <div ref={notice} className="prep-file-changed prep-file-note" id="prep-check-missing" role="status"><span className="prep-file-changed-text"><PrepIcon name="info" size={16}/><span className="prep-file-changed-line">{checkMissingText(gone)}</span></span><button className="prep-secondary" disabled={busy} onClick={check}>{t(BUTTON_NAMES.loadAndCheck)}</button></div>;
}
