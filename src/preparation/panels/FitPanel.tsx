// i18n-area: prepare
import { useId, type Dispatch, type ReactNode, type SetStateAction } from 'react';
import { m, t, tp, useT } from '../../i18n';
import type { DefaultArms, Project } from '../../models';
import { floorFor, FLOOR_HELP, HIP_FIX_KEYS, LEGS_ON_HERO_JOINTS, LEG_JOINT_CHOICES, LEG_JOINT_HELP, nextSentence, ownArmsBlocked, ownArmsExtremeHero, ownArmsFallbackLine, type FLOOR_CHOICES, type FloorFit, type LegJointFit, type FaceReach, type OwnArmsSummary, type PreparationAnalysis, type PreparationOptions, type PreparationResult } from '../models';
import { Check } from '../../components/CustomizationPages';
import { NumberField } from '../../components/MaterialEditor';
import { StudioCard } from '../../studio/Studio';
import { StudioChipPanel, StudioChips, StudioOptionCards, type StudioChip, type StudioOption } from '../../studio/StudioChoices';
import { PrepIcon } from '../PreparationChrome';
import { BUTTON_NAMES } from '../pageNames';
import { faceChipDetail, FacePanel, faceRowsUsed } from './FacePanel';
import { hipsChipWord, SmootherHips } from './SmootherHips';

/** The groups of Fit & review, one open at a time (Face in the game: rigged models only). The
 * shape keys have their own tab (`ShapeKeysPanel`). */
export type FitGroup='proportions'|'feet'|'legs'|'arms'|'face';
type FitMode=NonNullable<PreparationOptions['fit_mode']>;
/** Model fitting → Preserve source proportions → Arms: `fit_own_arms` true or false. */
type ArmsChoice=DefaultArms;
type ArmSkinning=NonNullable<PreparationOptions['arm_skinning']>;
// The option cards: the stored value is the identifier; the title, badge and help are English
// here and translated where the cards are drawn. Each radio group keeps its English name in
// English (tests and messages find the groups by it).
// Preserve source proportions comes first; its help is shorter while another card is chosen
// (the arms are then not shown inside it).
const FIT_OPTIONS:StudioOption<FitMode>[]=[
  {value:'preserve_proportions',title:m('Preserve source proportions'),help:m('Keeps the source torso, neck, head and leg proportions after overall scale and alignment.')},
  {value:'match_target',title:m('Match hero proportions'),help:m('Fits body regions to the hero’s joint positions. This can change the source silhouette, including the neck and clothing.')},
];
const PRESERVE_SHORT=m('Keeps your model’s torso, neck, head, leg and arm proportions.');
const ARMS_TITLES:Record<ArmsChoice,string>={own:m('Your model’s own arms'),fitted:m('Arms fitted to the hero')};
const ARMS_HELP:Record<ArmsChoice,string>={own:m('Keeps your model’s shoulders and arm lengths. Its hands follow the hero’s hands, so guns sit in its palms.'),fitted:m('Shoulders, elbows and wrists go on the hero’s joints, so the arms take the hero’s lengths and keep their thickness.')};
/** Saved fitted arms with Align arms to hero joints off: the arms keep their lengths. */
const FITTED_ALIGN_OFF=m('As saved: your model’s arm lengths, with Align arms to hero joints off (Arms & hands). The hands do not follow the hero’s hands.');
const ARM_OPTIONS:StudioOption<ArmSkinning>[]=[
  {value:'smooth_twist',title:m('Smooth twist weights (reference style)'),help:m('Smooth twist weights spread arm movement over the hero’s twist joints; heroes without them keep your weights.')},
  {value:'source',title:m('Keep mapped source weights'),help:m('Your model’s own arm weights, moved to the hero’s bones they are matched to.')},
];
/** The titles and badges of the Feet on the floor and Leg joints cards (`models.ts` keeps the
 * same choices as one label each). */
const FLOOR_TITLES:Record<FloorFit,string>={ankles:m('Line up the ankles'),legs:m('Shorten or lengthen the legs'),lift:m('Move the whole character up or down'),shins:m('Shorten the shins')};
export const LEG_TITLES:Record<LegJointFit,string>={pelvis:m('As before (body placed by the pelvis bone)'),joints:m('Hip joints, and legs on the hero’s joints (no resizing)'),hips:m('Place the body by the hip joints'),scaled:m('Hip joints, and resize the character to the hero’s leg length'),scaled_joints:m('Hip joints, resize, and legs on the hero’s joints')};
const LEG_BADGES:Partial<Record<LegJointFit,string>>={pelvis:m('default'),joints:m('recommended if the knees stretch')};
const RESIZES:readonly LegJointFit[]=['scaled','scaled_joints'];
const FLOOR_WORDS:Record<FloorFit,string>={ankles:m('Ankles'),legs:m('Legs'),lift:m('Lift'),shins:m('Shins')};
const LEG_WORDS:Record<LegJointFit,string>={pelvis:m('Pelvis bone'),joints:m('Hero’s joints'),hips:m('Hip joints'),scaled:m('Resized'),scaled_joints:m('Resized, hero’s joints')};

/** The Fit & review tab: chips (Proportions, Feet, Legs, Arms & hands, Face in the game) that each
 * show their current choice and open their group beside the viewer, option cards where the app had
 * drop-downs (each keeps the drop-down's name as a radio group), the last conversion's leg
 * measurements, what Prepare model confirms, Save mapping preset and the repeat actions. */
export function FitPanel({hero,weaponOnly,options,busy,changeOptions,floorChoices,floor,floorDefaultWay,setFloorReset,legsOnJoints,floorConflict,floorReset,preserving,legJoints,changeLegJoints,legMeasured,kneesAway=null,analysis,expert,followingCount,reviewed,project,savePreset,savedPreset,presetKey:key,result,review,prepareModel,group,setGroup,defaultFit='preserve_proportions',defaultArms='own',changeFace,faceReach}:{
  /** Settings → Default fit for new models: the Model fitting card that carries the "default" badge. */defaultFit?:FitMode;
  /** Settings → Arms for new models: the Arms row that carries the "default" badge. */defaultArms?:ArmsChoice;hero:string;weaponOnly:boolean;options:PreparationOptions;busy:boolean;changeOptions:(values:Partial<PreparationOptions>)=>void;floorChoices:typeof FLOOR_CHOICES;/** The Feet on the floor way in use: the stored one, or the default when none was chosen. */floor:FloorFit;/** The way used when none is chosen (`floorDefault`). */floorDefaultWay:FloorFit;setFloorReset:Dispatch<SetStateAction<boolean>>;legsOnJoints:boolean;floorConflict:boolean;floorReset:boolean;preserving:boolean;legJoints:NonNullable<PreparationOptions['fit_leg_joints']>;changeLegJoints:(value:string)=>void;legMeasured:string|null;
  /** The last conversion's knees, when far enough from the hero's to suggest Leg joints "joints" (`kneeSuggestion`). */kneesAway?:{inches:number;share:number}|null;analysis:PreparationAnalysis;expert:boolean;followingCount:number;reviewed:boolean;project:Project;savePreset:()=>Promise<void>;savedPreset:string;/** The current choices' key (the page's `key`). */presetKey:string;result:PreparationResult|null;review:()=>Promise<void>;prepareModel:()=>Promise<void>;
  /** The open group (the page keeps it, so Open section can choose it); null = the default. */group:FitGroup|null;setGroup:(group:FitGroup)=>void;
  /** Face in the game: stores its choices and refreshes the joint matches. */changeFace?:(values:Partial<PreparationOptions>)=>void;
  /** Where the last conversion put the model's eyes (kept until the next conversion, so a change of
   * another choice does not bring back rows the far eyes keep out). */faceReach?:FaceReach|null}){
  const t=useT();
  const base=useId().replace(/:/g,'');
  const morphs=analysis.analysis.morphs?.length??0;
  const fitMode=options.fit_mode??'match_target',arms=options.arm_skinning??'source';
  // Model fitting → Arms (Preserve source proportions only): the choice as saved (none saved is the
  // fitted arms, as such a project was prepared), and the arms in use: where the page knows the own
  // arms cannot be made, the conversion fits the arms to the hero and the page says why.
  const preserve=fitMode==='preserve_proportions';
  const armsChoice:ArmsChoice=options.fit_own_arms===true?'own':'fitted';
  // A reason the conversion found keeps the choice shown, but the arms of that conversion were the fitted ones.
  const blocked=preserve?ownArmsBlocked(project,ownArmsExtremeHero(analysis.target,options.target_roles)):null;
  const converted=preserve&&armsChoice==='own'&&!blocked?result?.own_arms_fallback?.reason??null:null;
  const ownArms=preserve&&armsChoice==='own'&&!blocked&&!converted;
  const armsShown:ArmsChoice=armsChoice==='own'&&!blocked?'own':'fitted';
  // The reason is said unless the fitted arms were chosen.
  const fallbackReason=(options.fit_own_arms!==false?blocked:null)??converted;
  // Turn the feet toward the hero's measures the model's own foot skin: rigged sources only.
  const rigged=project.model_input_mode!=='unrigged_humanoid';
  // The Legs chip shows the Leg joints choice and, for a model with its own skeleton, Smoother hips (on, partly, off).
  const legWord=preserving?LEG_WORDS[legJoints]?t(LEG_WORDS[legJoints]):legJoints:null;
  const legsDetail=rigged?[legWord,t(hipsChipWord(options))].filter(Boolean).join(' · '):legWord??t('Not used');
  const chips:StudioChip<FitGroup>[]=[
    ...(!weaponOnly?[
      {id:'proportions' as const,label:t('Proportions'),detail:!preserve?t('Match hero'):ownArms?t('Preserve, own arms'):t('Preserve, arms fitted')},
      {id:'feet' as const,label:t('Feet'),detail:FLOOR_WORDS[floor]?t(FLOOR_WORDS[floor]):floor,tone:floorConflict?'attention' as const:undefined},
      {id:'legs' as const,label:t('Legs'),detail:legsDetail,tone:preserving||(rigged&&HIP_FIX_KEYS.every(key=>options[key]===true))?undefined:'quiet' as const},
      {id:'arms' as const,label:t('Arms & hands'),detail:arms==='smooth_twist'?t('Smooth twist'):t('Your weights')},
    ]:[]),
    ...(!weaponOnly&&project.model_input_mode==='rigged_humanoid'&&changeFace?[{id:'face' as const,label:t('Face in the game'),detail:faceChipDetail(options,faceReach),tone:Object.values(faceRowsUsed(options,faceReach)).some(Boolean)?undefined:'quiet' as const}]:[]),
  ];
  const fallback:FitGroup|undefined=chips[0]?.id;
  const open=chips.some(chip=>chip.id===group)?group!:fallback;
  // The badge tone follows the English badge (default is quiet, the recommendation ok, a resize a caution).
  const legOptions:StudioOption<LegJointFit>[]=LEG_JOINT_CHOICES.map(([value])=>{const badge=LEG_BADGES[value]??(RESIZES.includes(value)?m('resizes'):undefined);return {value,title:t(LEG_TITLES[value]),badge:badge&&t(badge),badgeTone:badge==='default'?'quiet':LEG_BADGES[value]?'ok':'attention',help:t(LEG_JOINT_HELP[value])};});
  // The arms rows inside Preserve source proportions while it is chosen; the badge follows
  // Settings → Arms for new models. Where the own arms cannot be made their row cannot be chosen.
  const chooseArms=(value:ArmsChoice)=>{if(value==='own'&&blocked)return;changeOptions({fit_own_arms:value==='own',reviewed:false});};
  const armsRows:ReactNode=preserve&&<div className="prep-fit-arms">
    <div className="prep-fit-arms-label" id={`${base}-arms-label`}>{t('Arms')}</div>
    <div className="prep-fit-arms-rows" role="radiogroup" aria-labelledby={`${base}-arms-label`}>
      {(['own','fitted'] as const).map(value=>{const off=value==='own'&&Boolean(blocked);
        const help=value==='fitted'&&options.fit_arm_joints===false?FITTED_ALIGN_OFF:ARMS_HELP[value];
        return <label key={value} className={`prep-fit-arm-row ${armsShown===value?'selected':''} ${off||busy?'disabled':''}`}>
          <input type="radio" name={`${base}-own-arms`} value={value} checked={armsShown===value} disabled={off||busy} onChange={()=>chooseArms(value)}/>
          <span className="prep-fit-arm-text"><span className="prep-fit-arm-title"><strong>{t(ARMS_TITLES[value])}</strong>{value===defaultArms&&<small className="studio-option-badge quiet">{t('default')}</small>}</span>
            <span className="prep-fit-arm-help">{t(help)}</span></span>
        </label>;})}
    </div>
    {fallbackReason?<p className="prep-fit-note prep-fit-arms-notice" role="status">{ownArmsFallbackLine(fallbackReason,hero)}</p>
      :options.fit_own_arms===undefined&&<p className="hint">{t('Your model’s own arms are recommended: they keep its shoulders and arm lengths, and its hands follow the hero’s hands.')}</p>}
  </div>;
  // The badge follows Settings → Default fit for new models.
  const fitOptions:StudioOption<FitMode>[]=FIT_OPTIONS.map(option=>({...option,title:t(option.title),help:t(option.value==='preserve_proportions'&&!preserve?PRESERVE_SHORT:option.help as string),...(option.value===defaultFit?{badge:t('default'),badgeTone:'quiet' as const}:{}),...(option.value==='preserve_proportions'&&preserve?{extra:armsRows}:{})}));
  // A fit change keeps the arms (Match hero proportions does not use them).
  // A chosen Feet on the floor way the new card cannot use is taken out, visibly (as a Leg joints change does):
  // the default for the new card is then used (`floorDefault`), never a refused one.
  const chooseFit=(card:FitMode)=>{
    const reset=options.fit_floor!==undefined&&floorFor(card!=='match_target'&&LEGS_ON_HERO_JOINTS.includes(legJoints),options.fit_floor).conflict;
    setFloorReset(reset);
    changeOptions({fit_mode:card,...(reset?{fit_floor:undefined}:{}),reviewed:false});
  };
  const ownArmsLine=ownArms&&result?.own_arms?ownArmsSummaryLine(result.own_arms):null;
  const floorOptions:StudioOption<FloorFit>[]=floorChoices.map(([value])=>({value,title:t(FLOOR_TITLES[value]),badge:value===floorDefaultWay?t('default'):undefined,badgeTone:'quiet',help:t(FLOOR_HELP[value])}));
  const armOptions:StudioOption<ArmSkinning>[]=ARM_OPTIONS.map(option=>({...option,title:t(option.title),help:t(option.help as string)}));
  const conversion=t('Changing this needs a new conversion.');
  const confirms=weaponOnly?t('Clicking Prepare model confirms the gun and its fit.'):t('Clicking Prepare model confirms the joint matches, the orientation and the moving parts shown in these tabs.');
  const floorSub=nextSentence(t('Prepare model reports how far the soles were from the floor.'),conversion);
  return <div className="prep-fit">
    {open&&<StudioCard className="prep-fit-groups">
      <p className="studio-card-sub prep-fit-intro">{t('Choose how your model fits {hero}. Prepare model checks everything, converts and uses the result.',{hero})}</p>
      <StudioChips label={t('Fit groups')} base={base} chips={chips} active={open} onSelect={setGroup}/>
      {floorConflict&&<p className="prep-fit-alert" role="alert">{floor==='shins'?t('Feet on the floor → Shorten the shins needs a Leg joints choice that puts the legs on the hero’s joints (with Preserve source proportions). Choose another Feet on the floor option.')
        :t('Feet on the floor → {way} cannot be used with this Leg joints choice: it would take the legs off the hero’s joints again. Choose another Feet on the floor option.',{way:FLOOR_TITLES[floor]?t(FLOOR_TITLES[floor]):floor})}</p>}
      {floorReset&&!floorConflict&&<p className="prep-fit-note" role="status">{legsOnJoints?t('Feet on the floor was set back to {way}: the way chosen before would take the legs off the hero’s joints again.',{way:t(FLOOR_TITLES[floor])})
        :t('Feet on the floor was set back to {way}: Shorten the shins needs a Leg joints choice that puts the legs on the hero’s joints.',{way:t(FLOOR_TITLES[floor])})}</p>}
      <StudioChipPanel base={base} id={open}>
        {open==='proportions'&&<>
          <h4 className="prep-fit-heading">{t('Model fitting')}</h4>
          <p className="studio-note prep-fit-sub">{nextSentence(t('How your model is fitted to {hero}.',{hero}),conversion)}</p>
          <StudioOptionCards label={t('Model fitting')} name={`${base}-fit`} options={fitOptions} value={fitMode} disabled={busy} onChange={chooseFit}/>
        </>}
        {open==='feet'&&<>
          <h4 className="prep-fit-heading">{t('Feet on the floor')}</h4>
          <p className="studio-note prep-fit-sub">{nextSentence(floorSub,legsOnJoints?t('Shorten or lengthen the legs and Move the whole character up or down are not offered while Leg joints puts the legs on the hero’s joints: they would take them off the joints again.')
            :t('Shorten the shins is offered when Leg joints puts the legs on the hero’s joints (Preserve source proportions).'))}</p>
          <StudioOptionCards label={t('Feet on the floor')} name={`${base}-floor`} options={floorOptions} value={floor} disabled={busy} onChange={value=>{setFloorReset(false);changeOptions({fit_floor:value,reviewed:false});}}/>
          {options.fit_floor==='ankles'&&floorDefaultWay==='shins'&&<p className="hint">{t('Shorten the shins is recommended while Leg joints puts the legs on the hero’s joints: with Line up the ankles, shoes taller than the hero’s feet reach below the floor.')}</p>}
          {fitMode==='preserve_proportions'&&<div className="prep-fit-switches">
            <Check label={t('Turn the feet toward the hero’s (recommended)')} value={options.fit_foot_turn??true} disabled={busy||!rigged} onChange={fit_foot_turn=>changeOptions({fit_foot_turn,reviewed:false})}/>
            <p className="hint">{t('The hero’s animations are made for feet that point outward, so each foot is turned two thirds of the way toward the hero’s. Off keeps your model’s own foot direction; the soles can then look turned inward when the legs move. Match hero proportions and models without a skeleton keep their own foot direction.')}</p>
            {!rigged&&<p className="hint">{t('Applies to models with their own skeleton.')}</p>}
          </div>}
        </>}
        {open==='legs'&&<>
          <h4 className="prep-fit-heading">{t('Leg joints')}</h4>
          {preserving?<>
            <p className="studio-note prep-fit-sub">{nextSentence(t('For knees that stretch in deep bends.'),conversion)}</p>
            <StudioOptionCards label={t('Leg joints')} name={`${base}-legs`} options={legOptions} value={legJoints} disabled={busy} onChange={changeLegJoints}/>
          </>:<p className="studio-note prep-fit-sub">{t('Leg joints is offered only with Model fitting → Preserve source proportions (under Proportions). Match hero proportions places the legs on the hero’s joints by itself.')}</p>}
          {/* With either fit: the push-out helper comes only with the model's own arm or ankle bones (own arms, or Shorten the shins in use). */}
          <SmootherHips options={options} busy={busy} rigged={rigged} ownBones={ownArms||(preserving&&floor==='shins'&&!floorConflict)} ownArms={t(ARMS_TITLES.own)} shins={t(FLOOR_TITLES.shins)} changeOptions={changeOptions}/>
        </>}
        {open==='arms'&&<>
          <h4 className="prep-fit-heading">{t('Arm skinning')}</h4>
          <StudioOptionCards label={t('Arm skinning')} name={`${base}-arms`} options={armOptions} value={arms} disabled={busy} onChange={value=>changeOptions({arm_skinning:value,reviewed:false})}/>
          <div className="prep-fit-switches">
            {/* The own arms keep the model's arm lengths and finger joints: one line instead of the two switches (their saved values stay). */}
            {ownArms&&<p className="hint prep-fit-own-arms-set">{t('Arm lengths and finger joints: your model keeps its own (Proportions → Arms → Your model’s own arms).')}</p>}
            {preserve&&!ownArms&&<><Check label={t('Align arms to hero joints (recommended)')} value={options.fit_arm_joints??true} disabled={busy} onChange={fit_arm_joints=>changeOptions({fit_arm_joints,reviewed:false})}/><p className="hint">{t('Keeps limb width; turn off to keep your arm lengths (elbows can then clip).')}</p></>}
            <Check label={t('Bend fingers like the hero (recommended)')} value={options.fit_finger_curl??true} disabled={busy} onChange={fit_finger_curl=>changeOptions({fit_finger_curl,reviewed:false})}/><p className="hint">{t('So the hero’s grip closes your model’s fingers around the gun.')}</p>
            {preserve&&!ownArms&&<><Check label={t('Put finger joints on the hero’s (recommended)')} value={options.fit_finger_joints??true} disabled={busy||!(options.fit_arm_joints??true)} onChange={fit_finger_joints=>changeOptions({fit_finger_joints,reviewed:false})}/><p className="hint">{t('Fingers then bend at the hero’s knuckles and wrap the gun. The palm is lengthened or shortened to reach them. Off keeps your model’s own finger joints; fingers can then splay on the gun.')}</p>{!(options.fit_arm_joints??true)&&<p className="hint">{t('Applies when the arms are aligned to the hero’s joints.')}</p>}</>}
            <NumberField label={t('Maximum skin influences')} value={options.influence_limit??4} min={1} max={4} step={1} disabled={busy} update={influence_limit=>changeOptions({influence_limit,reviewed:false})}/><p className="hint">{t('Bones per vertex; 4 is the default.')}</p>
          </div>
        </>}
        {open==='face'&&changeFace&&<FacePanel hero={hero} project={project} options={options} analysis={analysis} busy={busy} change={changeFace} changeAmount={changeOptions} morphs={morphs} reach={faceReach}/>}
      </StudioChipPanel>
    </StudioCard>}
    {(legMeasured||ownArmsLine)&&<StudioCard className="prep-last-conversion" title={t('Last conversion')} actions={<small className="studio-note">{t('measured after the fit')}</small>}>
      {legMeasured&&<p className="prep-fit-measured" role="status" aria-label={t('Leg joints measured')}>{legMeasured}</p>}
      {kneesAway&&<div className="prep-check-suggestion" role="note"><p>{t('Your model’s knees sit {knee} in from the hero’s knee joints ({percent}% of the hero’s height), so they can fold when the knees bend deeply, as in a jump. “{choice}” puts the knees on the hero’s joints. Then prepare the model again.',{knee:kneesAway.inches.toFixed(1),percent:(kneesAway.share*100).toFixed(1),choice:t(LEG_TITLES.joints)})}</p><div className="row"><button disabled={busy} onClick={()=>{setGroup('legs');changeLegJoints('joints');}}>{t('Choose “{choice}”',{choice:t(LEG_TITLES.joints)})}</button></div></div>}
      {ownArmsLine&&<p className="prep-fit-measured" role="status" aria-label={t('Own arms made')}>{ownArmsLine}</p>}
    </StudioCard>}
    <StudioCard className="prep-confirmations" title={t('What Prepare model confirms')}>
      <p className="studio-note">{followingCount>0?nextSentence(confirms,tp(followingCount,{other:'{count} small bones follow a body joint and lose their own movement (for example extra twist or cloth helpers).'})):confirms}</p>
      {(result||expert)&&<div className="prep-confirm-actions">
        {result&&<><button disabled={busy} onClick={()=>void review()}>{t(BUTTON_NAMES.checkForProblems)}</button><button disabled={busy} onClick={()=>void prepareModel()}>{t(BUTTON_NAMES.prepareAgain)}</button></>}
        {expert&&<button className="prep-preset-button" disabled={busy||!reviewed||project.model_input_mode!=='rigged_humanoid'} onClick={()=>void savePreset()}><PrepIcon name="folder" size={17}/>{t('Save mapping preset')}</button>}
      </div>}
      {expert&&<p className="hint">{t('Offered automatically next time for the same rig, bones, orientation and hero.')}</p>}
      {expert&&savedPreset===key&&<p role="status">{t('Mapping preset saved for this rig pair.')}</p>}
    </StudioCard>
  </div>;
}

/** One plain line about the own arms a conversion made (`PreparationResult.own_arms`). */
function ownArmsSummaryLine(own:OwnArmsSummary):string{
  const shoulders=t('This conversion: your model’s shoulders are {own} in apart ({hero} in on the hero), and its own arms follow the hero’s hands.',{own:own.shoulders_inches.toFixed(1),hero:own.hero_shoulders_inches.toFixed(1)});
  return own.parts_on_arms>0?nextSentence(shoulders,tp(own.parts_on_arms,{one:'{count} moving part hangs from them.',other:'{count} moving parts hang from them.'})):shoulders;
}
