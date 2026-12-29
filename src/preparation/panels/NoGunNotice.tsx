// i18n-area: prepare
import { useT } from '../../i18n';
import { PrepIcon } from '../PreparationChrome';
import { TAB_NAMES } from '../pageNames';

/** That the check of this model file found no gun, while the project's gun was part of the file before; and where to give one. */
export function NoGunNotice({open}:{open:()=>void}){
  const t=useT(),tab=t(TAB_NAMES.weapon);
  return <div className="prep-file-changed prep-file-note" id="prep-no-gun" role="status"><span className="prep-file-changed-text"><PrepIcon name="info" size={16}/><span className="prep-file-changed-line">{t('No gun was found in this model file; your gun was part of the file before. To use a gun, choose its file on the {tab} tab.',{tab})}</span></span><button className="prep-secondary" onClick={open}>{t('Open the {tab} tab',{tab})}</button></div>;
}
