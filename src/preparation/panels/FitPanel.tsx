// i18n-area: prepare
import { useId, type Dispatch, type ReactNode, type SetStateAction } from 'react';
import { m, t, tp, useT } from '../../i18n';
import type { DefaultArms, Project } from '../../models';
import { floorFor, FLOOR_HELP, HIP_FIX_KEYS, LEGS_ON_HERO_JOINTS, LEG_JOINT_CHOICES, LEG_JOINT_HELP, nextSentence, ownArmsBlocked, ownArmsExtremeHero, ownArmsFallbackLine, type FLOOR_CHOICES, type FloorFit, type LegJointFit, type FaceReach, type OwnArmsSummary, type PreparationAnalysis, type PreparationOptions, type PreparationResult } from '../models';
import { Check } from '../../components/CustomizationPages';
import { NumberField } from '../../components/MaterialEditor';
import { StudioCard } from '../../studio/Studio';
import { chipId, chipPanelId, StudioChipPanel, StudioOptionCards, type StudioChip, type StudioOption } from '../../studio/StudioChoices';
import { StudioPlaces } from '../../studio/StudioPlaces';
import { BUTTON_NAMES } from '../pageNames';
import { faceChipDetail, FacePanel, faceRowsUsed } from './FacePanel';
import { hipsChipWord, SmootherHips } from './SmootherHips';
import { Explain, useExplanations } from '../../studio/Explanations';
import { EndMark, ExplainedLine } from './ExplainedLine';
import { CharacterSize } from './CharacterSize';
import { jointsChoice, savedSize } from '../characterSize';
import { shortLegsHero } from '../pelvisPlace';
import { FitDrawing, type FitDrawingOf } from '../FitDrawing';

/** Each card with the small drawing of its choice, before the card's own controls. */
function drawn<T extends string>(group:FitDrawingOf['group'],options:StudioOption<T>[]):StudioOption<T>[]{
  return options.map(option=>({...option,extra:<>{FitDrawing({group,value:option.value} as FitDrawingOf)}{option.extra}</>}));
}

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
/** The cards in each group's closed fold "Less used" (open while one of them is the value). */
const LEGS_LESS_USED:readonly LegJointFit[]=['hips','scaled','scaled_joints'];
const ARMS_LESS_USED:readonly ArmSkinning[]=['source'];
const FLOOR_WORDS:Record<FloorFit,string>={ankles:m('Ankles'),legs:m('Legs'),lift:m('Lift'),shins:m('Shins')};
const LEG_WORDS:Record<LegJointFit,string>={pelvis:m('Pelvis bone'),joints:m('Hero’s joints'),hips:m('Hip joints'),scaled:m('Resized'),scaled_joints:m('Resized, hero’s joints')};

/** The Fit & review tab: chips (Proportions, Feet, Legs, Arms & hands, Face in the game) that each
 * show their current choice and open their group beside the viewer, option cards where the app had
 * drop-downs (each keeps the drop-down's name as a radio group), the last conversion's leg
 * measurements, what Prepare model confirms, Save mapping preset and the repeat actions. */
export function FitPanel({barPrepares=false,hero,weaponOnly,options,busy,changeOptions,floorChoices,floor,floorDefaultWay,setFloorReset,legsOnJoints,floorConflict,floorReset,preserving,legJoints,changeLegJoints,legMeasured,kneesAway=null,analysis,followingCount,project,result,review,prepareModel,group,setGroup,defaultFit='preserve_proportions',defaultArms='own',changeFace,faceReach}:{/** The bar at the foot offers Check for problems and Prepare model: the card has no buttons of its own. */barPrepares?:boolean;
  /** Settings → Default fit for new models: the Model fitting card that carries the "default" badge. */defaultFit?:FitMode;
  /** Settings → Arms for new models: the Arms row that carries the "default" badge. */defaultArms?:ArmsChoice;hero:string;weaponOnly:boolean;options:PreparationOptions;busy:boolean;changeOptions:(values:Partial<PreparationOptions>)=>void;floorChoices:typeof FLOOR_CHOICES;/** The Feet on the floor way in use: the stored one, or the default when none was chosen. */floor:FloorFit;/** The way used when none is chosen (`floorDefault`). */floorDefaultWay:FloorFit;setFloorReset:Dispatch<SetStateAction<boolean>>;legsOnJoints:boolean;floorConflict:boolean;floorReset:boolean;preserving:boolean;legJoints:NonNullable<PreparationOptions['fit_leg_joints']>;changeLegJoints:(value:string)=>void;legMeasured:string|null;
  /** The last conversion's knees, when far enough from the hero's to suggest Leg joints "joints" (`kneeSuggestion`). */kneesAway?:{inches:number;share:number}|null;analysis:PreparationAnalysis;followingCount:number;project:Project;result:PreparationResult|null;review:()=>Promise<void>;prepareModel:()=>Promise<void>;
  /** The open group (the page keeps it, so Open section can choose it); null = the default. */group:FitGroup|null;setGroup:(group:FitGroup)=>void;
  /** Face in the game: stores its choices and refreshes the joint matches. */changeFace?:(values:Partial<PreparationOptions>)=>void;
  /** Where the last conversion put the model's eyes (kept until the next conversion, so a change of
   * another choice does not bring back rows the far eyes keep out). */faceReach?:FaceReach|null}){
  const t=useT();
  const base=useId().replace(/:/g,'');
  const morphs=analysis.analysis.morphs?.length??0;
  // What the groups are for: a line under their boxes; Short: the "?" at the end of the row of boxes.
  const short=useExplanations()[0]==='short';
  const intro=<p className="studio-card-sub prep-fit-intro">{t('Choose how your model fits {hero}. Prepare model checks everything, converts and uses the result.',{hero})}</p>;
  // A group's heading and its own sentence: under the heading in Full, behind the "?" at the heading's end in Short.
  const heading=(title:string,note?:string)=>{const line=note&&<p className="studio-note prep-fit-sub">{note}</p>;
    return <><div className="prep-fit-heading-line"><h4 className="prep-fit-heading">{title}</h4>{line&&<EndMark label={title}>{line}</EndMark>}</div>{!short&&line}</>;};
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
  // A size away from the automatic one takes the legs off the hero's joints, unless this hero's unusual proportions have their own fit.
  const sizeJoints=jointsChoice(options,ownArmsExtremeHero(analysis.target,options.target_roles)||(!ownArms&&shortLegsHero(analysis.target,options.target_roles)));
  // The reason is said unless the fitted arms were chosen.
  const fallbackReason=(options.fit_own_arms!==false?blocked:null)??converted;
  // Turn the feet toward the hero's measures the model's own foot skin: rigged sources only.
  const rigged=project.model_input_mode!=='unrigged_humanoid';
  // The Legs chip shows the Leg joints choice and, for a model with its own skeleton, Smoother hips (on, partly, off).
  const legWord=preserving?LEG_WORDS[legJoints]?t(LEG_WORDS[legJoints]):legJoints:null;
  const legsDetail=rigged?[legWord,t(hipsChipWord(options))].filter(Boolean).join(' · '):legWord??t('Not used');
  const chips:StudioChip<FitGroup>[]=[
    ...(!weaponOnly?[
      {id:'proportions' as const,label:t('Proportions'),detail:!preserve?t('Match hero'):`${ownArms?t('Preserve, own arms'):t('Preserve, arms fitted')} · ${savedSize(options)}%`},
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
  const armsAdvice=!fallbackReason&&options.fit_own_arms===undefined?<p className="hint">{t('Your model’s own arms are recommended: they keep its shoulders and arm lengths, and its hands follow the hero’s hands.')}</p>:null;
  const armsRows:ReactNode=preserve&&<div className="prep-fit-arms">
    <div className="prep-fit-arms-head"><div className="prep-fit-arms-label" id={`${base}-arms-label`}>{t('Arms')}</div>{armsAdvice&&<EndMark label={t('Arms')}>{armsAdvice}</EndMark>}</div>
    <div className="prep-fit-arms-rows" role="radiogroup" aria-labelledby={`${base}-arms-label`}>
      {(['own','fitted'] as const).map(value=>{const off=value==='own'&&Boolean(blocked);
        const help=value==='fitted'&&options.fit_arm_joints===false?FITTED_ALIGN_OFF:ARMS_HELP[value];
        return <label key={value} className={`prep-fit-arm-row ${armsShown===value?'selected':''} ${off||busy?'disabled':''}`}>
          <input type="radio" name={`${base}-own-arms`} value={value} checked={armsShown===value} disabled={off||busy} onChange={()=>chooseArms(value)}/>
          <span className="prep-fit-arm-text"><span className="prep-fit-arm-title"><strong>{t(ARMS_TITLES[value])}</strong>{value===defaultArms&&<small className="studio-option-badge quiet">{t('default')}</small>}</span>
            <span className="prep-fit-arm-help">{t(help)}</span></span>
        </label>;})}
    </div>
    {fallbackReason?<p className="prep-fit-note prep-fit-arms-notice" role="status">{fallbackReason==='no_skeleton'&&analysis.analysis.bones.length>0?t('Your model’s own arms need its skeleton, and the Preparation mode in use leaves it out, so the app fits the arms to the hero.'):ownArmsFallbackLine(fallbackReason,hero,fallbackReason===converted?result?.own_arms_fallback?.character_size:null)}</p>
      :!short&&armsAdvice}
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
  const floorOptions:StudioOption<FloorFit>[]=floorChoices.map(([value])=>({value,title:t(FLOOR_TITLES[value]),badge:value===floorDefaultWay?t('default'):undefined,badgeTone:'quiet',help:t(FLOOR_HELP[value])}));
  const armOptions:StudioOption<ArmSkinning>[]=ARM_OPTIONS.map(option=>({...option,title:t(option.title),help:t(option.help as string)}));
  const conversion=t('Changing this needs a new conversion.');
  const confirms=weaponOnly?t('Clicking Prepare model confirms the gun and its fit.'):t('Clicking Prepare model confirms the joint matches, the orientation and the moving parts shown in these tabs.');
  const following=followingCount>0?tp(followingCount,{one:'{count} small bone follows a body joint and loses its own movement (for example extra twist or cloth helpers).',other:'{count} small bones follow a body joint and lose their own movement (for example extra twist or cloth helpers).'}):'';
  const floorSub=nextSentence(t('Prepare model reports how far the soles were from the floor.'),conversion);
  return <div className="prep-fit">
    {open&&<StudioCard className="prep-fit-groups">
      <div className="prep-fit-places"><StudioPlaces size="small" label={t('Fit groups')} base={base} ids={{tab:id=>chipId(base,id),panel:()=>chipPanelId(base)}} groups={[{id:'groups',places:chips.map(chip=>({id:chip.id,label:chip.label,value:chip.detail??'',title:chip.detail||undefined,tone:chip.tone??'ok'}))}]} active={open} onSelect={setGroup}/>{short&&<Explain label={t('Fit groups')}>{intro}</Explain>}</div>
      {!short&&intro}
      {floorConflict&&<p className="prep-fit-alert" role="alert">{floor==='shins'?t('Feet on the floor → Shorten the shins needs a Leg joints choice that puts the legs on the hero’s joints (with Preserve source proportions). Choose another Feet on the floor option.')
        :t('Feet on the floor → {way} cannot be used with this Leg joints choice: it would take the legs off the hero’s joints again. Choose another Feet on the floor option.',{way:FLOOR_TITLES[floor]?t(FLOOR_TITLES[floor]):floor})}</p>}
      {floorReset&&!floorConflict&&<p className="prep-fit-note" role="status">{legsOnJoints?t('Feet on the floor was set back to {way}: the way chosen before would take the legs off the hero’s joints again.',{way:t(FLOOR_TITLES[floor])})
        :t('Feet on the floor was set back to {way}: Shorten the shins needs a Leg joints choice that puts the legs on the hero’s joints.',{way:t(FLOOR_TITLES[floor])})}</p>}
      <StudioChipPanel base={base} id={open}>
        {open==='proportions'&&<>
          {heading(t('Model fitting'),nextSentence(t('How your model is fitted to {hero}.',{hero}),conversion))}
          <StudioOptionCards explain label={t('Model fitting')} name={`${base}-fit`} options={drawn('fit',fitOptions)} value={fitMode} disabled={busy} onChange={chooseFit}/>
          <CharacterSize options={options} busy={busy} leg={result?.leg_fit} joints={sizeJoints} legTitle={choice=>t(LEG_TITLES[choice])} chooseJoints={choice=>{setGroup('legs');changeLegJoints(choice);}} changeOptions={changeOptions}/>
        </>}
        {open==='feet'&&<>
          {heading(t('Feet on the floor'),nextSentence(floorSub,legsOnJoints?t('Shorten or lengthen the legs and Move the whole character up or down are not offered while Leg joints puts the legs on the hero’s joints: they would take them off the joints again.')
            :t('Shorten the shins is offered when Leg joints puts the legs on the hero’s joints (Preserve source proportions).')))}
          <StudioOptionCards explain label={t('Feet on the floor')} name={`${base}-floor`} options={drawn('floor',floorOptions)} value={floor} disabled={busy} onChange={value=>{setFloorReset(false);changeOptions({fit_floor:value,reviewed:false});}}/>
          {options.fit_floor==='ankles'&&floorDefaultWay==='shins'&&<p className="hint">{t('Shorten the shins is recommended while Leg joints puts the legs on the hero’s joints: with Line up the ankles, shoes taller than the hero’s feet reach below the floor.')}</p>}
          {fitMode==='preserve_proportions'&&<div className="prep-fit-switches">
            <Check label={t('Turn the feet toward the hero’s (recommended)')} value={options.fit_foot_turn??true} disabled={busy||!rigged} onChange={fit_foot_turn=>changeOptions({fit_foot_turn,reviewed:false})}/>
            <Explain label={t('Turn the feet toward the hero’s (recommended)')}><p className="hint">{t('The hero’s animations are made for feet that point outward, so each foot is turned two thirds of the way toward the hero’s. Off keeps your model’s own foot direction; the soles can then look turned inward when the legs move. Match hero proportions and models without a skeleton keep their own foot direction.')}</p></Explain>
            {!rigged&&<p className="hint">{t('Applies to models with their own skeleton.')}</p>}
          </div>}
        </>}
        {open==='legs'&&<>
          {heading(t('Leg joints'),preserving?nextSentence(t('For knees that stretch in deep bends.'),conversion):undefined)}
          {preserving?<>
            <StudioOptionCards explain label={t('Leg joints')} name={`${base}-legs`} options={drawn('legs',legOptions)} value={legJoints} disabled={busy} onChange={changeLegJoints} fold={{label:t('Less used'),values:LEGS_LESS_USED}}/>
          </>:<p className="studio-note prep-fit-sub">{t('Leg joints is offered only with Model fitting → Preserve source proportions (under Proportions). Match hero proportions places the legs on the hero’s joints by itself.')}</p>}
          {/* With either fit: the push-out helper comes only with the model's own arm or ankle bones (own arms, or Shorten the shins in use). */}
          <SmootherHips options={options} busy={busy} rigged={rigged} ownBones={ownArms||(preserving&&floor==='shins'&&!floorConflict)} ownArms={t(ARMS_TITLES.own)} shins={t(FLOOR_TITLES.shins)} changeOptions={changeOptions}/>
        </>}
        {open==='arms'&&<>
          {heading(t('Arm skinning'))}
          <StudioOptionCards explain label={t('Arm skinning')} name={`${base}-arms`} options={drawn('arms',armOptions)} value={arms} disabled={busy} onChange={value=>changeOptions({arm_skinning:value,reviewed:false})} fold={{label:t('Less used'),values:ARMS_LESS_USED}}/>
          <div className="prep-fit-switches">
            {/* The own arms keep the model's arm lengths and finger joints: one line instead of the two switches (their saved values stay). */}
            {ownArms&&<p className="hint prep-fit-own-arms-set">{t('Arm lengths and finger joints: your model keeps its own (Proportions → Arms → Your model’s own arms).')}</p>}
            {preserve&&!ownArms&&<><Check label={t('Align arms to hero joints (recommended)')} value={options.fit_arm_joints??true} disabled={busy} onChange={fit_arm_joints=>changeOptions({fit_arm_joints,reviewed:false})}/><Explain label={t('Align arms to hero joints (recommended)')}><p className="hint">{t('Keeps limb width; turn off to keep your arm lengths (elbows can then clip).')}</p></Explain></>}
            <Check label={t('Bend fingers like the hero (recommended)')} value={options.fit_finger_curl??true} disabled={busy} onChange={fit_finger_curl=>changeOptions({fit_finger_curl,reviewed:false})}/><Explain label={t('Bend fingers like the hero (recommended)')}><p className="hint">{t('So the hero’s grip closes your model’s fingers around the gun.')}</p></Explain>
            {preserve&&!ownArms&&<><Check label={t('Put finger joints on the hero’s (recommended)')} value={options.fit_finger_joints??true} disabled={busy||!(options.fit_arm_joints??true)} onChange={fit_finger_joints=>changeOptions({fit_finger_joints,reviewed:false})}/><Explain label={t('Put finger joints on the hero’s (recommended)')}><p className="hint">{t('Fingers then bend at the hero’s knuckles and wrap the gun. The palm is lengthened or shortened to reach them. Off keeps your model’s own finger joints; fingers can then splay on the gun.')}</p></Explain>{!(options.fit_arm_joints??true)&&<p className="hint">{t('Applies when the arms are aligned to the hero’s joints.')}</p>}</>}
            <ExplainedLine label={t('Maximum skin influences')} explanation={<p className="hint">{t('Bones per vertex; 4 is the default.')}</p>}><NumberField label={t('Maximum skin influences')} value={options.influence_limit??4} min={1} max={4} step={1} whole disabled={busy} update={influence_limit=>changeOptions({influence_limit,reviewed:false})}/></ExplainedLine>
          </div>
        </>}
        {open==='face'&&changeFace&&<FacePanel hero={hero} project={project} options={options} analysis={analysis} busy={busy} change={changeFace} changeAmount={changeOptions} morphs={morphs} reach={faceReach}/>}
      </StudioChipPanel>
    </StudioCard>}
    {/* The measured lines are in the page's bottom bar, the open group's line there (`measuredLine`); the
        suggestion the knees can bring stays here. */}
    {/* Character size's own advice names the same choice while it shows. */}
    {legMeasured&&kneesAway&&!(open==='proportions'&&sizeJoints)&&<StudioCard className="prep-last-conversion">
      <div className="prep-check-suggestion" role="note"><p>{t('Your model’s knees sit {knee} in from the hero’s knee joints ({percent}% of the hero’s height), so they can fold when the knees bend deeply, as in a jump. “{choice}” puts the knees on the hero’s joints. Then prepare the model again.',{knee:kneesAway.inches.toFixed(1),percent:(kneesAway.share*100).toFixed(1),choice:t(LEG_TITLES.joints)})}</p><div className="row"><button disabled={busy} onClick={()=>{setGroup('legs');changeLegJoints('joints');}}>{t('Choose “{choice}”',{choice:t(LEG_TITLES.joints)})}</button></div></div>
    </StudioCard>}
    <StudioCard className="prep-confirmations" title={<>{t('What Prepare model confirms')}<EndMark label={t('What Prepare model confirms')}><p className="studio-note">{confirms}</p></EndMark></>}>
      {/* Short: the sentence is behind the "?"; the number of bones that lose their movement stays on the card. */}
      {(!short||following)&&<p className="studio-note">{short?following:following?nextSentence(confirms,following):confirms}</p>}
      {result&&!barPrepares&&<div className="prep-confirm-actions">
        {result&&<><button disabled={busy} onClick={()=>void review()}>{t(BUTTON_NAMES.checkForProblems)}</button><button disabled={busy} onClick={()=>void prepareModel()}>{t(BUTTON_NAMES.prepareAgain)}</button></>}
      </div>}
    </StudioCard>
  </div>;
}

/** The line about the own arms the last conversion made, while they are the arms in use (the panel's
 * `ownArms`: Preserve source proportions with the own arms chosen, possible, and made); else null. */
export function ownArmsMadeLine(project:Project,analysis:PreparationAnalysis,options:PreparationOptions,result:PreparationResult|null):string|null{
  if(!result?.own_arms||options.fit_mode!=='preserve_proportions'||options.fit_own_arms!==true)return null;
  if(ownArmsBlocked(project,ownArmsExtremeHero(analysis.target,options.target_roles))||result.own_arms_fallback?.reason)return null;
  return ownArmsSummaryLine(result.own_arms);
}
/** The measured line of the last conversion for the open Fit group (the bottom bar shows it): the
 * shoulders with Proportions and Arms & hands, the knees with Legs. A group without a line of its own
 * shows the other line, so no line is out of reach. `size` (percent): with Proportions, the shoulders' line ends with
 * the size the character really got, as the knees' line does. */
export function measuredLine(group:FitGroup,lines:{knees:string|null;shoulders:string|null;size?:number|null}):{text:string;label:string}|null{
  const knees=lines.knees?{text:lines.knees,label:m('Leg joints measured')}:null,shoulders=lines.shoulders?{text:lines.shoulders,label:m('Own arms made')}:null;
  if(group==='proportions'&&shoulders&&lines.size)return {...shoulders,text:nextSentence(shoulders.text,t('Character size {size}%.',{size:lines.size}))};
  return group==='legs'?knees??shoulders:group==='proportions'||group==='arms'?shoulders??knees:knees??shoulders;
}
/** One plain line about the own arms a conversion made (`PreparationResult.own_arms`). */
function ownArmsSummaryLine(own:OwnArmsSummary):string{
  const shoulders=t('This conversion: your model’s shoulders are {own} in apart ({hero} in on the hero), and its own arms follow the hero’s hands.',{own:own.shoulders_inches.toFixed(1),hero:own.hero_shoulders_inches.toFixed(1)});
  return own.parts_on_arms>0?nextSentence(shoulders,tp(own.parts_on_arms,{one:'{count} moving part hangs from them.',other:'{count} moving parts hang from them.'})):shoulders;
}
