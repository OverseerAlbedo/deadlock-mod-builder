// i18n-area: prepare
import { useCallback, useEffect, useState } from 'react';
import { api } from '../api';
import { nameList } from '../build/words';
import type { Project } from '../models';
import { EARLIER_VERSION, type EarlierLegWay } from './models';

/** One line per change since the preparation that applies to this model and that the app can tell (English;
 * translated where drawn). A mark without such a line is not shown. */
export function earlierLines(mark:EarlierLegWay):string[]{
  return [...mark.now==='shins'&&mark.prepared!=='shins'?[EARLIER_VERSION.shins]:[],...mark.moving_parts?.length?[EARLIER_VERSION.moving]:[]];
}
/** The values of the lines' placeholders: the moving parts' names, as the model names them (the language's list mark). */
export const earlierValues=(mark:EarlierLegWay)=>({names:nameList(mark.moving_parts??[])});
const KEY=(id:string)=>`dmb.keptPrepared.${id}`;
const signature=(mark:EarlierLegWay)=>`${mark.prepared}>${mark.now}${mark.moving_parts?.length?`|${mark.moving_parts.join(',')}`:''}`;
function kept(id:string):string|null{try{return localStorage.getItem(KEY(id));}catch{return null;}}
function storeKept(id:string,value:string){try{localStorage.setItem(KEY(id),value);}catch{/* storage unavailable: the mark comes back next time */}}

/** The mark on a prepared model made by an earlier version of the app (Rust \`leg_way::earlier\`): asked again whenever
 * the project's preparation or choices change. "Keep it as it is" (\`keep\`) clears it for this project until another
 * default change gives a different mark. A check that fails shows no mark. */
export function useEarlierVersion(project:Project|null|undefined):{mark:EarlierLegWay|null;keep:()=>void}{
  const [mark,setMark]=useState<EarlierLegWay|null>(null);
  const id=project?.id??'',prepared=Boolean(project?.preparation_report&&project?.dmx);
  const key=project&&prepared?JSON.stringify([project.id,project.preparation_report,project.dmx,project.model_input_mode,project.preparation_options,project.original_model,project.customization?.enabled,project.customization?.physics]):'';
  useEffect(()=>{
    if(!key||!project){setMark(null);return;}
    let live=true;
    Promise.resolve().then(()=>api.preparationEarlierLegWay(project)).then(found=>{
      if(!live)return;
      setMark(found&&earlierLines(found).length>0&&kept(id)!==signature(found)?found:null);
    },()=>{if(live)setMark(null);});
    return ()=>{live=false;};
  },[key]);// eslint-disable-line react-hooks/exhaustive-deps
  const keep=useCallback(()=>{if(mark&&id)storeKept(id,signature(mark));setMark(null);},[mark,id]);
  return {mark,keep};
}
