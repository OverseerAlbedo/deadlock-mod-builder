// i18n-area: prepare
import { m, useT } from '../../i18n';
import { Check } from '../../components/CustomizationPages';
import { HIP_FIX_KEYS, type HipFixKey, type PreparationOptions } from '../models';
import { Explain } from '../../studio/Explanations';

/** Each hip fix of Hip details: its title and one short line (English here, translated where drawn). */
const HIP_FIXES:Record<HipFixKey,{title:string;help:string}>={
  fit_hip_helpers:{title:m('Hip helper joints follow the thigh'),help:m('For models that have their own hip helper joints.')},
  fit_hip_blend:{title:m('Wider skin hand-over from hips to thighs'),help:m('Also for models without hip helper joints.')},
  fit_hip_push:{title:m('Push-out helper at the front of the hip'),help:m('Only for models that get their own arm or ankle bones.')},
};

/** The Legs chip's word for Smoother hips: all three fixes ticked, some, or none (English; translated where drawn). */
export function hipsChipWord(options:PreparationOptions):string{
  const chosen=HIP_FIX_KEYS.filter(key=>options[key]===true).length;
  return chosen===HIP_FIX_KEYS.length?m('Smoother hips'):chosen?m('Smoother hips partly on'):m('Smoother hips off');
}

/** Fit & review → Legs → Smoother hips: one main box for the three hip fixes (`fitting.rs HIP_HELPERS`,
 * `HIP_BLEND`, `HIP_PUSH`), each also in Hip details, a section closed by default whose open state is not
 * saved. Ticking the main box ticks all three, unticking unticks all three; some ticked shows it partly on.
 * A model new to its project starts with all three ticked (`PreparationPage newHipChoice`); a ticked fix is
 * stored as true, an unticked one as false, so the choice stays as made after saving and opening again. A
 * project saved before has none stored, which is off: it prepares exactly as before, and the box carries the
 * recommended mark and a line saying so while not all three are ticked. `ownBones`: the current choices give the
 * model its own arm or ankle bones (the push-out helper is made only with them); `ownArms` and
 * `shins` are the page's names of the choices that would give them. */
export function SmootherHips({options,busy,rigged,ownBones,ownArms,shins,changeOptions}:{options:PreparationOptions;busy:boolean;rigged:boolean;ownBones:boolean;ownArms:string;shins:string;changeOptions:(values:Partial<PreparationOptions>)=>void}){
  const t=useT();
  const chosen=HIP_FIX_KEYS.filter(key=>options[key]===true);
  const all=chosen.length===HIP_FIX_KEYS.length,some=chosen.length>0&&!all;
  const disabled=busy||!rigged;
  const set=(keys:readonly HipFixKey[],on:boolean)=>changeOptions({...Object.fromEntries(keys.map(key=>[key,on])),reviewed:false});
  return <div className="prep-fit-switches prep-fit-hips">
    <h4 className="prep-fit-heading">{t('Smoother hips')}</h4>
    <label className={`checkbox checkbox-line prep-fit-hips-main ${all?'selected':''}`}>
      <input type="checkbox" checked={all} disabled={disabled} ref={element=>{if(element)element.indeterminate=some;}} onChange={event=>set(HIP_FIX_KEYS,event.target.checked)}/>
      <span className="prep-fit-arm-title"><strong>{t('Smoother hips when a thigh rises high')}</strong><small className="studio-option-badge ok">{t('recommended')}</small></span>
    </label>
    <Explain label={t('Smoother hips when a thigh rises high')}><p className="hint">{t('Keeps the shape of the top of the thigh by the hip when the thigh is raised; without it, that part can stand out or dent in. Prepare the model again after changing it.')}</p></Explain>
    {rigged&&!all&&<p className="prep-fit-note prep-fit-hips-advice" role="note">{t('Recommended: tick Smoother hips, then prepare the model again.')}</p>}
    {!rigged&&<p className="hint">{t('Applies to models with their own skeleton.')}</p>}
    <details className="prep-fit-hip-details">
      <summary>{t('Hip details')}<small className="prep-fit-hip-count">{t('{on} of {count} on',{on:chosen.length,count:HIP_FIX_KEYS.length})}</small></summary>
      {HIP_FIX_KEYS.map(key=><div key={key} className="prep-fit-hip-fix">
        <Check label={t(HIP_FIXES[key].title)} value={options[key]===true} disabled={disabled} onChange={on=>set([key],on)}/>
        <Explain label={t(HIP_FIXES[key].title)}><p className="hint">{t(HIP_FIXES[key].help)}</p></Explain>
        {key==='fit_hip_push'&&rigged&&!ownBones&&<p className="hint prep-fit-hip-none" role="note">{t('Not with the current choices: choose Proportions → Arms → {arms}, or Feet → {shins}.',{arms:ownArms,shins})}</p>}
      </div>)}
    </details>
  </div>;
}

