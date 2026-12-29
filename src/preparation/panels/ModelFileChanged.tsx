// i18n-area: prepare
import { tp, useT } from '../../i18n';
import { basename } from '../../api';
import type { HandoffCheck, UnreadCheck } from '../../build/handoffState';
import { PrepIcon } from '../PreparationChrome';
import { BUTTON_NAMES } from '../pageNames';

/** What the saved-model check tells of the user's own files, where they have other content than the model in use was prepared from. */
export interface OwnChanges {/** The model file. */file?:string;/** Images outside it: the first ones, and how many there are. */images?:{files:string[];count:number}}
/** Those changes in an answer that refuses nothing; null where it tells none. */
export function ownChanges(check:HandoffCheck|null):OwnChanges|null{
  if(check?.state!=='passes'&&check?.state!=='unread')return null;
  const {own_model_file_changed:file,own_images_changed:images}=check;
  return file||images?{...file&&{file},...images&&{images}}:null;
}
/** One line for them, which names at most the model file or two images; the full paths are its tooltip. */
export function ModelFileChangedLine({changed:{file,images}}:{changed:OwnChanges}){
  const t=useT(),more=images?images.count-images.files.length:0;
  const paths=[...(file?[file]:[]),...(images?.files??[]),...(more>0?[tp(more,{one:'and {count} more',other:'and {count} more'})]:[])].join('\n');
  const named=()=>{const [first,second]=images!.files.map(basename),rest=images!.count-2;return !second?first:rest>0?tp(rest,{one:'{first}, {second} and {count} more',other:'{first}, {second} and {count} more'},{first,second}):t('{first}, {second}',{first,second});};
  const text=!images?t('Your model file {file} has changed since this model was prepared.',{file:basename(file!)})
    :file?tp(images.count,{one:'Your model file {file} and {count} image file of it have changed since this model was prepared.',other:'Your model file {file} and {count} image files of it have changed since this model was prepared.'},{file:basename(file)})
    :tp(images.count,{one:'{count} image file of your model has changed since this model was prepared: {names}.',other:'{count} image files of your model have changed since this model was prepared: {names}.'},{names:named()});
  return <span className="prep-file-changed-line" title={paths}>{text}</span>;
}
/** The files that the saved-model check left unread, since they are only online: it says neither that they changed nor that they did not. */
export function UnreadFilesLine({unread:{files,count}}:{unread:UnreadCheck}){
  const t=useT(),[first='',second='']=files.map(basename),more=count-files.length,rest=count-2;
  const text=count===1?t('{file} is only online, so the app did not check it. A build downloads and checks it.',{file:first})
    :rest>0?tp(rest,{one:'{first}, {second} and {count} more are only online, so the app did not check them. A build downloads and checks them.',other:'{first}, {second} and {count} more are only online, so the app did not check them. A build downloads and checks them.'},{first,second})
    :t('{first} and {second} are only online, so the app did not check them. A build downloads and checks them.',{first,second});
  return <span className="prep-file-changed-line" title={[...files,...(more>0?[tp(more,{one:'and {count} more',other:'and {count} more'})]:[])].join('\n')}>{text}</span>;
}
/** The same as a notice on the card of the model in use. */
export function UnreadFiles({unread}:{unread:UnreadCheck}){
  return <div className="prep-file-changed prep-file-note"><span className="prep-file-changed-text"><PrepIcon name="info" size={16}/><UnreadFilesLine unread={unread}/></span></div>;
}
/** The changes as a notice on the card of the model in use, with the check that reads the user's model file and the images. */
export function ModelFileChanged({changed,busy,check}:{changed:OwnChanges;busy:boolean;check:()=>Promise<void>}){
  const t=useT();
  return <div className="prep-file-changed"><span className="prep-file-changed-text"><PrepIcon name="info" size={16}/><ModelFileChangedLine changed={changed}/></span><button className="prep-secondary" disabled={busy} onClick={()=>void check()}>{t(BUTTON_NAMES.loadAndCheck)}</button></div>;
}
/** That a check read the copy the app kept, since the user's own file was not at its place; `shown`: that the preview did. */
export function CopyReadNotice({file,shown=false}:{file:string;shown?:boolean}){
  const t=useT();
  return <div className="prep-file-changed prep-file-note" role="status"><span className="prep-file-changed-text"><PrepIcon name="info" size={16}/><span className="prep-file-changed-line">{shown?t('Your model file was not found at {path}. The copy the app kept of it is shown.',{path:file}):t('Your model file was not found at {path}. The copy the app kept of it was checked.',{path:file})}</span></span></div>;
}
