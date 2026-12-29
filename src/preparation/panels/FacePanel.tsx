// i18n-area: prepare
import { useId } from 'react';
import { t, tp, useT } from '../../i18n';
import { nameList } from '../../build/words';
import { Check } from '../../components/CustomizationPages';
import { NumberField } from '../../components/MaterialEditor';
import type { Project } from '../../models';
import { nextSentence, type FaceReach, type PreparationAnalysis, type PreparationOptions } from '../models';
import { eyesAwayBySize, eyesSizeLine } from '../characterSize';
import { BETA, BETA_NOTE, EYES, JAW, closedDegrees, eyesAway, faceChoices, lipsCheck, type LipsCheck, faceMotion, movesHero, withMotion, faceReport, faceRows, heroBone, heroFace, REASONS, rowState, type Blink, type FacePart, type FaceReport, type FaceRows, type MeasuredPart, type RowState } from '../faceInGame';
import { Explain, useExplanations } from '../../studio/Explanations';
import { EndMark } from './ExplainedLine';

/** The rows in use: the eyes and the blink are not, while the last conversion put the model's eyes
 * too far from the hero's (`eyesAway`; the saved choice stays). */
export function faceRowsUsed(options:PreparationOptions,reach?:FaceReach|null):FaceRows{
  const rows=faceRows(options);
  return eyesAway(reach)?{...rows,eyes:false,blink:false}:rows;
}

/** The words of the chip (Fit & review → Face in the game): only the rows in use. */
export function faceChipDetail(options:PreparationOptions,reach?:FaceReach|null):string{
  const rows=faceRowsUsed(options,reach);
  const on=[rows.jaw&&t('Jaw'),rows.eyes&&t('Eyes'),rows.blink&&t('Blink')].filter((word):word is string=>Boolean(word));
  return on.length?nameList(on):t('Off');
}

function State({state,hero}:{state:RowState|'only'|'moved'|'chin'|'away';hero:string}){
  const text=state==='away'?t('Not used'):state==='chin'?t('Moves the chin only'):state==='moved'?t('Moved by the app'):state==='works'?t('Works in the game'):state==='still'?t('Not moved by {hero}’s animations',{hero}):state==='unmeasured'?t('Not measured for {hero}',{hero}):state==='only'?t('Only in animations the app makes'):t('Nothing to follow');
  const tone=state==='works'||state==='only'||state==='moved'?'ok':state==='cannot'||state==='chin'||state==='away'?'attention':'quiet';
  return <span className={`studio-badge ${tone}`} data-state={state}>{text}</span>;
}

/** The model bone for one part: the found one (the last suggestion) or the user's own choice. */
function BoneChoice({label,part,report,options,bones,busy,change}:{label:string;part:FacePart;report:FaceReport|null;options:PreparationOptions;bones:string[];busy:boolean;change:(values:Partial<PreparationOptions>)=>void}){
  const id=useId();
  const chosen=((options.face_bones??{}) as Record<string,string>)[part]??'';
  const found=report?.parts.find(p=>p.part===part);
  const automatic=found?.model&&!chosen?t('Found by name: {bone}',{bone:found.model}):t('Found by name');
  const choose=(value:string)=>{const next={...((options.face_bones??{}) as Record<string,string>)};if(value)next[part]=value;else delete next[part];change({face_bones:Object.keys(next).length?next:undefined});};
  return <div className="field prep-face-bone"><label htmlFor={id}>{label}</label>
    <select id={id} value={chosen} disabled={busy} onChange={event=>choose(event.target.value)}>
      <option value="">{automatic}</option>
      {bones.map(name=><option key={name} value={name}>{name}</option>)}
    </select>
    {found?.reason&&found.reason!=='left_out'&&<p className="prep-fit-alert" role="alert">{t(REASONS[found.reason])}</p>}
  </div>;
}

/** A widest angle from this value up is a measured outlier no reader believes: the line gives the usual angle only. */
const BELIEVABLE_WIDEST=90;
/** What the hero's own animations do with one part (measured); `moved`: the app moves the part too,
 * which is what moves it where the hero's own animations leave it still; `chin`: the model's lips do
 * not follow its jaw bone, so where the jaw moves only the chin moves (the Mouth row's badge says so). */
export function measuredLine(part:'jaw'|'eyes',state:RowState,measured:MeasuredPart|null|undefined,hero:string,moved=false,chin=false):string{
  if(state==='still'&&moved)return part==='jaw'?t('{hero} has a jaw bone, but none of {hero}’s own animations moves it: only the app moves it, as set below.',{hero}):t('{hero} has eye bones, but none of {hero}’s own animations moves them: only the app moves them, as set below.',{hero});
  if(state==='works'&&measured){
    const values={hero,typical:measured.typical_degrees.toFixed(0),widest:measured.widest_degrees.toFixed(0)};
    if(measured.widest_degrees>=BELIEVABLE_WIDEST)return part==='jaw'
      ?chin?tp(measured.clips,{other:'{hero}’s jaw moves in {count} of {hero}’s animations, about {typical}°. Your model’s chin moves there with it.'},values)
        :tp(measured.clips,{other:'{hero}’s jaw moves in {count} of {hero}’s animations, about {typical}°. Your model’s mouth opens and closes there with it.'},values)
      :tp(measured.clips,{other:'{hero}’s eyes move in {count} of {hero}’s animations, about {typical}°. Your model’s eyes turn there with them.'},values);
    return part==='jaw'
      ?chin?tp(measured.clips,{other:'{hero}’s jaw moves in {count} of {hero}’s animations, about {typical}° (up to {widest}°). Your model’s chin moves there with it.'},values)
        :tp(measured.clips,{other:'{hero}’s jaw moves in {count} of {hero}’s animations, about {typical}° (up to {widest}°). Your model’s mouth opens and closes there with it.'},values)
      :tp(measured.clips,{other:'{hero}’s eyes move in {count} of {hero}’s animations, about {typical}° (up to {widest}°). Your model’s eyes turn there with them.'},values);
  }
  if(state==='still')return part==='jaw'?t('{hero} has a jaw bone, but none of {hero}’s animations moves it: your model’s mouth stays as it is.',{hero}):t('{hero} has eye bones, but none of {hero}’s animations moves them: your model’s eyes stay as they are.',{hero});
  if(state==='unmeasured')return part==='jaw'?chin?t('How far {hero}’s jaw moves is not measured. Your model’s chin moves wherever {hero}’s own animations move the jaw.',{hero}):t('How far {hero}’s jaw moves is not measured. Your model’s mouth moves wherever {hero}’s own animations move the jaw.',{hero}):t('How far {hero}’s eyes move is not measured. Your model’s eyes move wherever {hero}’s own animations move them.',{hero});
  return part==='jaw'?t('{hero} has no jaw bone, so your model’s mouth stays as the expression.',{hero}):t('{hero} has no eye bones, so your model’s eyes stay as the expression.',{hero});
}

/** The blink from the model's own blink shape key (a model without eyelid bones, the listed heroes). */
function ShapeChoice({shapes,value,busy,change}:{shapes:string[];value:string;busy:boolean;change:(values:Partial<PreparationOptions>)=>void}){
  const id=useId();
  return <div className="field prep-face-bone"><label htmlFor={id}>{t('Blink from your model’s shape key')}</label>
    <select id={id} value={value} disabled={busy||!shapes.length} onChange={event=>change({face_blink_shape:event.target.value||undefined})}>
      <option value="">{t('None')}</option>
      {shapes.map(name=><option key={name} value={name}>{name}</option>)}
    </select>
    <p className="hint">{shapes.length?t('Your model has no eyelid bones the game can turn, and the game moves no shape key during a match. The app makes the nearest blink it can from the shape key you choose: the points it moves follow the hero’s upper eyelids. Only the upper lids move, and up close the lid turns as one piece, so its edge can cut a little into the eye or leave a gap at the corners. The lid turns about the hero’s own eye: where your model’s eyes sit higher or wider than the hero’s, it closes only part of the way and slides forward a little. For this blink How far the lids close starts at 60 degrees, the most it allows; a smaller value closes it less. Choosing it needs a new conversion.'):t('Your model has no shape keys, so a blink cannot be made from one.')}</p>
  </div>;
}

/** The mouth from the model's own open-mouth shape key (lips that do not follow the jaw bone, the listed heroes). */
function MouthChoice({shapes,value,busy,change}:{shapes:string[];value:string;busy:boolean;change:(values:Partial<PreparationOptions>)=>void}){
  const id=useId();
  return <div className="field prep-face-bone"><label htmlFor={id}>{t('Mouth from your model’s shape key')}</label>
    <select id={id} value={value} disabled={busy||!shapes.length} onChange={event=>change({face_mouth_shape:event.target.value||undefined})}>
      <option value="">{t('None')}</option>
      {shapes.map(name=><option key={name} value={name}>{name}</option>)}
    </select>
    <p className="hint">{shapes.length?t('The game moves no shape key during a match, but the app turns the hero’s jaw. From the shape key you choose, the app makes the points it moves follow the hero’s jaw, and gives the jaw bone’s hold on the chin back to the head. It is an approximation: the lower lip opens, the upper lip stays, and the inside of the mouth may not follow. It is made for How far the mouth opens: changing that or the shape key needs a new conversion.'):t('Your model has no shape keys, so a mouth cannot be made from one.')}</p>
  </div>;
}

/** What the measure of the lips says on the Mouth row. */
function lipsLine(lips:LipsCheck,made:boolean,offered:boolean):string{
  if(made)return t('The mouth is made from the shape key {key}: the lower lip opens, the upper lip stays, and the inside of the mouth may not follow.',{key:lips.key??''});
  if(lips.state==='apart')return offered
    ?t('Your model’s lips do not follow its jaw bone (measured with the shape key {key}): when the jaw moves, only the chin moves, and the mouth does not open. Choose your model’s open-mouth shape key below to make the mouth from it.',{key:lips.key??''})
    :t('Your model’s lips do not follow its jaw bone (measured with the shape key {key}): when the jaw moves, only the chin moves, and the mouth does not open.',{key:lips.key??''});
  if(lips.state==='unknown')return t('Whether your model’s lips follow its jaw bone could not be checked: that needs a shape key that opens the mouth. On some models the jaw bone moves only the chin.');
  return '';
}

/** One movement the app adds to the hero's own animations: off, or on with its amount. */
function Movement({label,amount,limits,value,busy,update}:{label:string;amount:string;limits:{min:number;max:number;start:number};value:number|undefined;busy:boolean;update:(value:number|null)=>void}){
  return <div className="prep-fit-switches">
    <Check label={label} value={value!=null} disabled={busy} onChange={on=>update(on?limits.start:null)}/>
    {value!=null&&<NumberField label={amount} value={value} min={limits.min} max={limits.max} step={1} disabled={busy} update={update}/>}
  </div>;
}

/** Why the eyes and the blink are not offered: the last conversion put the model's eyes too far
 * from the hero's, about whose eye bones they turn (`eyesAway`). */
function awayLine(away:NonNullable<ReturnType<typeof eyesAway>>,hero:string){
  const values={inches:away.inches,hero};
  return away.place==='below'?t('Your character’s eyes sit about {inches} in below {hero}’s: the eyes and the blink cannot follow there. The mouth still can.',values)
    :away.place==='above'?t('Your character’s eyes sit about {inches} in above {hero}’s: the eyes and the blink cannot follow there. The mouth still can.',values)
    :t('Your character’s eyes sit about {inches} in away from {hero}’s: the eyes and the blink cannot follow there. The mouth still can.',values);
}

/** Fit & review → Face in the game (Beta). Every row off unless switched on; `change` stores the
 * choices and refreshes the joint matches; `changeAmount` stores an amount of the movement the
 * app adds (a build choice: the joint matches stay). `reach`: where the last conversion put the model’s
 * eyes; too far from the hero’s, the eyes the app moves and the blink are not offered (a build leaves them out). */
export function FacePanel({hero,project,options,analysis,busy,change,changeAmount,morphs,reach}:{hero:string;project:Project;options:PreparationOptions;analysis:PreparationAnalysis;busy:boolean;change:(values:Partial<PreparationOptions>)=>void;changeAmount?:(values:Partial<PreparationOptions>)=>void;morphs:number;reach?:FaceReach|null}){
  const t=useT();
  const rows=faceRows(options),report=faceReport(analysis.suggestions),target=analysis.target;
  const facts=heroFace(project.original_model||analysis.target_model);
  const hasJaw=!!heroBone(target,'jaw'),hasEyes=!!heroBone(target,'eye_L')&&!!heroBone(target,'eye_R'),hasLids=!!heroBone(target,'lid_L')&&!!heroBone(target,'lid_R');
  const jawState=rowState(hasJaw,facts?.jaw,!!facts),eyesState=rowState(hasEyes,facts?.eyes,!!facts);
  const set=(next:Partial<FaceRows>)=>change(faceChoices(options,{...rows,...next}));
  const bones=analysis.analysis.bones.map(bone=>bone.name);
  const blink:Blink=options.face_blink&&typeof options.face_blink==='object'?options.face_blink as Blink:{};
  const setBlink=(values:Blink)=>change({face_blink:{...blink,...values}});
  const made=(project.customization.animations??[]).filter(row=>row.made&&row.enabled!==false).length;
  const whole=report?.reason;
  const lid=(part:FacePart)=>!!report?.parts.find(p=>p.part===part)?.model;
  const ownLids=lid('lid_L')&&lid('lid_R'),shape=typeof options.face_blink_shape==='string'?options.face_blink_shape:'';
  const shapes=(analysis.analysis.morphs??[]).filter(m=>m.own!==false).map(m=>m.name);
  const moving=movesHero(project.original_model||analysis.target_model)&&!!changeAmount,motion=faceMotion(options);
  const mouthShape=typeof options.face_mouth_shape==='string'?options.face_mouth_shape:'';
  // The mouth made from a shape key is made for one amount at conversion: its amount is a conversion choice then.
  const amount=(part:'eyes_degrees'|'jaw_degrees')=>(value:number|null)=>part==='jaw_degrees'&&mouthShape?change(withMotion(options,part,value)):changeAmount?.(withMotion(options,part,value));
  const jawBone=((options.face_bones??{}) as Record<string,string>).jaw||report?.parts.find(p=>p.part==='jaw')?.model;
  const lips=lipsCheck(analysis.analysis.morphs,jawBone,mouthShape||undefined);
  const mouthOffered=moving&&rows.jaw&&motion.jaw_degrees!=null&&(lips.state!=='follow'||!!mouthShape);
  const lipsText=rows.jaw&&hasJaw?lipsLine(lips,!!mouthShape&&mouthOffered,mouthOffered):'';
  // Only the chin moves: the lips do not follow the jaw bone, and something moves the jaw (the hero's
  // own animations, or the app). Where nothing moves it, the row says the mouth stays as it is.
  const jawMoved=moving&&rows.jaw&&motion.jaw_degrees!=null;
  const chin=rows.jaw&&lips.state==='apart'&&!(mouthShape&&mouthOffered)&&(jawState==='works'||jawState==='unmeasured'||jawMoved);
  const away=eyesAway(reach),bySize=eyesAwayBySize(reach),awayText=away?bySize?nextSentence(awayLine(away,hero),eyesSizeLine(bySize)):awayLine(away,hero):'';
  const short=useExplanations()[0]==='short';
  const about=<p className="studio-note prep-fit-sub">{t('What can move on your model’s face during a match. The expression under Shape keys is the face it starts from. Changing this needs a new conversion.')}</p>;
  return <div className="prep-face">
    <div className="prep-fit-heading-line"><h4 className="prep-fit-heading">{t('Face in the game')} <span className="studio-badge" data-beta="">{t(BETA)}</span></h4><EndMark label={t('Face in the game')}>{about}</EndMark></div>
    <p className="prep-fit-note">{t(BETA_NOTE)}</p>
    {!short&&about}
    {whole&&<p className="prep-fit-alert" role="alert">{t(REASONS[whole])}</p>}
    {moving&&<p className="hint">{t('On {hero} the app can also move the face in {hero}’s own animations: the eyes, the mouth and the blink. While moving, the face moves less than standing still, because most of {hero}’s movement animations are too short for a calm movement, and a blink can show as half a blink. A mod that replaces {hero}’s animations cannot be used together with this. The mod grows by about 3 MB.',{hero})}</p>}
    <section className="prep-face-row" aria-label={t('Mouth')}>
      <div className="prep-face-title"><Check label={t('Mouth follows {hero}’s jaw',{hero})} value={rows.jaw} disabled={busy||!hasJaw} onChange={jaw=>set({jaw})}/><State state={chin?'chin':jawMoved?'moved':jawState} hero={hero}/></div>
      <p className="hint">{measuredLine('jaw',jawState,facts?.jaw,hero,jawMoved,chin)}{jawState==='works'?` ${t('It does not follow talking: no file of the game ties a jaw to voice lines.')}`:''}</p>
      {rows.jaw&&<BoneChoice label={t('Your model’s jaw bone')} part="jaw" report={report} options={options} bones={bones} busy={busy} change={change}/>}
      {lipsText&&<p className="hint" data-lips={lips.state}>{lipsText}</p>}
      {moving&&rows.jaw&&<Movement label={t('The app moves the mouth: it opens a little now and then')} amount={t('How far the mouth opens (degrees)')} limits={JAW} value={motion.jaw_degrees} busy={busy} update={amount('jaw_degrees')}/>}
      {mouthOffered&&<MouthChoice shapes={shapes} value={mouthShape} busy={busy} change={change}/>}
    </section>
    <section className="prep-face-row" aria-label={t('Eyes')}>
      <div className="prep-face-title"><Check label={t('Eyes follow {hero}’s eyes',{hero})} value={rows.eyes&&!away} disabled={busy||!hasEyes||!!away} onChange={eyes=>set({eyes})}/><State state={away&&rows.eyes?'away':moving&&rows.eyes&&motion.eyes_degrees!=null?'moved':eyesState} hero={hero}/></div>
      <p className="hint">{measuredLine('eyes',eyesState,facts?.eyes,hero,moving&&rows.eyes&&!away&&motion.eyes_degrees!=null)}</p>
      {rows.eyes&&<>
        <BoneChoice label={t('Your model’s left eye bone')} part="eye_L" report={report} options={options} bones={bones} busy={busy||!!away} change={change}/>
        <BoneChoice label={t('Your model’s right eye bone')} part="eye_R" report={report} options={options} bones={bones} busy={busy||!!away} change={change}/>
        {moving&&<Movement label={t('The app moves the eyes: they look around a little now and then')} amount={t('How far the eyes move (degrees)')} limits={EYES} value={away?undefined:motion.eyes_degrees} busy={busy||!!away} update={amount('eyes_degrees')}/>}
      </>}
      {hasEyes&&awayText&&<p className="prep-fit-alert" data-reach="eyes">{awayText}</p>}
    </section>
    <section className="prep-face-row" aria-label={t('Blink')}>
      <div className="prep-face-title"><Check label={t('Blink')} value={rows.blink&&!away} disabled={busy||!hasLids||!!away} onChange={on=>set({blink:on})}/><State state={hasLids?(away&&rows.blink?'away':moving?'works':'only'):'cannot'} hero={hero}/></div>
      {hasLids?<>
        <p className="hint">{moving?t('Blinks in {hero}’s own animations: the app adds the blink to {hero}’s own animations, and to the animations this mod makes from your own animations (Motion page).',{hero}):made?tp(made,{one:'Blinks in the {count} animation this mod makes from your own animations (Motion page). {hero}’s own animations never blink, so in every other animation the eyes stay open.',other:'Blinks in the {count} animations this mod makes from your own animations (Motion page). {hero}’s own animations never blink, so in every other animation the eyes stay open.'},{hero})
          :t('This mod makes no animation from your own animations yet (Motion page), so nothing blinks. {hero}’s own animations never blink.',{hero})}</p>
        {awayText&&<p className="prep-fit-alert" data-reach="blink">{awayText}</p>}
        {rows.blink&&!away&&<div className="prep-fit-switches">
          {moving&&(!ownLids||shape)&&<ShapeChoice shapes={shapes} value={shape} busy={busy} change={change}/>}
          {!shape&&<>
            <BoneChoice label={t('Your model’s left upper eyelid bone')} part="lid_L" report={report} options={options} bones={bones} busy={busy} change={change}/>
            <BoneChoice label={t('Your model’s right upper eyelid bone')} part="lid_R" report={report} options={options} bones={bones} busy={busy} change={change}/>
          </>}
          <NumberField label={t('Blink every (seconds)')} value={blink.every_seconds??4} min={1} max={30} step={.5} disabled={busy} update={every_seconds=>setBlink({every_seconds})}/>
          <NumberField label={t('Closed for (seconds)')} value={blink.closed_seconds??.12} min={.03} max={1} step={.01} disabled={busy} update={closed_seconds=>setBlink({closed_seconds})}/>
          <NumberField label={t('How far the lids close (degrees)')} value={closedDegrees(options)} min={5} max={60} step={1} disabled={busy} update={closed_degrees=>setBlink({closed_degrees})}/>
        </div>}
      </>:<p className="hint">{t('{hero} has no eyelid bones of its own. A blink turns the hero’s upper eyelid bones, so it cannot be made for {hero}.',{hero})}</p>}
    </section>
    {morphs>0&&<section className="prep-face-row" aria-label={t('Shape keys during a match')}>
      <div className="prep-face-title"><strong>{t('Shape keys during a match')}</strong><span className="studio-badge quiet">{t('Stays as the expression')}</span></div>
      <Explain label={t('Shape keys during a match')}><p className="hint">{t('No file of the game moves a shape key during a match: no animation, voice line or hit drives one. Your shape keys stay as the expression chosen under Shape keys.')}</p></Explain>
    </section>}
  </div>;
}
