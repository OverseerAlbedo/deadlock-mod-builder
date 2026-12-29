// i18n-area: prepare
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { m, tc, tp, tpc, useLanguage, useT } from '../i18n';
import { shownHero } from '../i18n/gameNames';
import { openFor } from '../dialogs';
import { api, basename } from '../api';
import { extensions } from '../components/FilePathInput';
import { isReferencePreset, type DefaultArms, type DefaultFit, type Project } from '../models';
import { idOf, useAutoLoad } from '../preview/autoLoad';
import { bringClear } from './bringClear';
import { conversionChoices, ordered } from './conversionChoices';
import { withoutAdjustments, withAutomaticSkin } from './gun';
import { EARLIER_VERSION, floorDefault, HIP_FIX_KEYS, floorFor, LEGS_ON_HERO_JOINTS, legFitLine, ownAnklesFor, ROLES, type EarlierLegWay, type FaceReach, type IssueKind, type MappingEntry, type PreparationAnalysis, type PreparationOptions, type PreparationResult, type ReviewIssue, type ResumedPreparation, type Role, type SourceProof, type Suggestions, type Vec3 } from './models';
import { earlierLines, earlierValues } from './earlierVersion';
import { applySuggestions, boneLabelText, changeRole, entryMatchesSearch, pendingFollowing, roleLabel, roleWarnings } from './mapping';
import type { ModelLabelSet } from '../studio/ModelLabels';
import type { LitBone } from './MappingViewport';
import { roleRegion, roleRowId } from './panels/RolesPanel';
import { matchRowId } from './panels/MappingPanel';
import { groupRowId } from './PhysicsBoneChoices';
import { samePath, weaponDefaults } from './WeaponPanel';
import { gunUnusable } from '../gunFile';
import { chestPairBones, breastMotionOptions, GENERATED_BREAST_BONES, GUN_FILE_PREFIX, heldBreastRoots, physicsGroups, keptPhysicsBones, ownBreastsSuggestion, staleAddedBreasts, switchToOwnBreasts } from './secondary-bones';
import { detectedChoices, foundSince, motionForKept, nothingToKeep, physicsForRoles, refreshWithRoles, rolesDiffer, rootsRuledOut, sameChoices, withPartSprings, withRoleChange } from './savedChoices';
import { SOURCE_EXTENSIONS } from './sourceFormats';
import { decodeGltfPreview, type GltfPreview } from '../preview/gltf-packet';
import { decodePreview, type PreviewScene } from '../preview/packet';
import { PrepIcon, type PrepPanel } from './PreparationChrome';
import { BUTTON_NAMES, TAB_NAMES } from './pageNames';
import { checkIsStale, choicesOfCheck, heldOf, isFileOf, projectAsMade, type HeldCheck } from './madeWith';
import { asOptions, type Operate } from './preparationShared';
import { askedTurnOf, sameTurn, turnChanged, turnOf, turnsOf } from './modelTurn';
import type { ProjectStep } from './projectStep';
import { noteAsideAlone, SceneObjects } from './SceneObjects';
import { undetectedRoots } from './savedChoices';
import { SourceFields, SourcePreview } from './panels/SourceCard';
import { FoundNotices, ModePanel, NotesPanel } from './panels/InspectionCard';
import { filesAsText, isAppCopy, isOwnCopyOf, modelOf, noteOwnCopy, noteSameModel, userFileOf } from './sameModel';
import { continueWithoutSkeleton, continuedWithoutSkeleton } from './skeletonChoice';
import { PrepTopBar, type PrepMenu } from './panels/PrepTopBar';
import { RolesPanel } from './panels/RolesPanel';
import { MovingPartsPanel } from './panels/MovingPartsPanel';
import { MappingPanel } from './panels/MappingPanel';
import { GunPanel } from './panels/GunPanel';
import { FitPanel, measuredLine, ownArmsMadeLine, type FitGroup } from './panels/FitPanel';
import { ShapeKeysPanel, shapeCardOf, shapeTabWord, type FaceChoice } from './panels/ShapeKeysPanel';
import { expressionOf } from './expression';
import { changeCustomization } from '../components/customization';
import { ViewColumn } from './panels/ViewColumn';
import type { HeldChoices } from './heldChoices';
import { CheckResults, NoNotes, issueSection } from './panels/CheckResults';
import { sizeNotes, sizeUsed } from './characterSize';
import { kneeSuggestion, pelvisSuggestion, shortLegsSuggestion } from './pelvisPlace';
import { withoutFace } from './faceInGame';
import { PreparedOutput } from './panels/PreparedOutput';
import { ActionBar } from './panels/ActionBar';
import { forgetRefused, useHandoffAnswer, wasRead } from '../build/handoffState';
import { FILE_GONE, fileIsThere, isFileGone, useGoneFiles } from '../extras/goneFiles';
import { NoGunNotice } from './panels/NoGunNotice';
import { CheckMissingNotice } from './panels/CheckMissingNotice';
import { checkMissing, saidOnPage, type CheckMissing } from './checkMissing';
import { CopyReadNotice, ModelFileChanged, ownChanges, UnreadFiles } from './panels/ModelFileChanged';
import { PLACE_NAMES, refusesPrepare, RESOLVE_NAMES, usePreparedRefusal, type ChosenPlace, type RefusalAction } from './choicesChanged';
import { StudioFrame, StudioTabPanel, type StudioTone } from '../studio/Studio';
import { PrepPlaces, type PrepPlace } from './panels/PrepPlaces';
import { useStudioBarMenus } from '../studio/StudioBarMenu';
import { Explanations } from '../studio/Explanations';
import './preparation.css';
import './prepStudio.css';

/** The event that brings a model from step 1 (or a drop): the path, and whether to prepare it automatically. */
export type ModelSourceEvent=string|{path:string;auto?:boolean};
// The expression is a choice of the preparation too (the Shape keys tab).
/** A prop, garment or gun file as chosen, its files compared as a model's are (`filesAsText`). */
const chosenFile=(file:{source_files?:SourceProof[]}|null|undefined)=>file?{...file,...(file.source_files?{source_files:filesAsText(file.source_files)}:{})}:null;
/** What identifies an inspection (not the expression, which a conversion takes from the project): the model (`modelOf`), the hero, the orientation, and the prop, clothing and
 * gun files as chosen, with their checksums (the app's own copies of them are in another folder for each inspection). */
/** The project puts a gun of its model file into the hand (not one of a gun file). */
const usesOwnGun=(options:PreparationOptions)=>!options.weapon_source&&options.weapon?.enabled===true&&options.weapon.action!=='remove';
/** The check found no gun, and the project has no gun file. */
const holdsNoGun=(value:PreparationAnalysis,project:Project)=>!value.analysis.weapons?.length&&!(project.preparation_options as PreparationOptions).weapon_source;
const inspectionOf=(a:PreparationAnalysis)=>[modelOf(a),a.target_model,a.target_sha256,a.rotation,(a.geometry_customization?.props??[]).map(prop=>chosenFile(prop.selection)),chosenFile(a.clothing?.selection),chosenFile(a.weapon_file?.selection)];
const keyOf=(project:Project,analysis:PreparationAnalysis|null)=>JSON.stringify([project.original_model,project.model_input_mode,project.preparation_options,analysis&&modelOf(analysis),ordered(expressionOf(project))]);
/** The key of what a conversion is made from: `keyOf` with the choices as the conversion reads them (`conversionChoices`). */
const conversionKey=(project:Project,analysis:PreparationAnalysis|null,made:Made|null|undefined)=>keyOf({...project,preparation_options:conversionChoices(project,made?.result.mouth_kept===true,made?.turns)} as Project,analysis);
/** A conversion's result with the turns of the model file that its check stands for (`modelTurn.ts`). */
type Made={result:PreparationResult;turns:readonly Vec3[]};
/** A conversion's key without the gun's adjustments (`withoutAdjustments`): two keys equal in this differ at most in them. */
const besideGunMoves=(key:string)=>{const parts=JSON.parse(key) as [unknown,unknown,PreparationOptions|undefined,...unknown[]];return JSON.stringify([parts[0],parts[1],{...parts[2],weapon:withoutAdjustments(parts[2]?.weapon)},...parts.slice(3)]);};
const besideGunMovesOf=(keys:string[],key:string)=>keys.some(held=>besideGunMoves(held)===besideGunMoves(key));
/** The project with new preparation choices; a moving part they no longer keep also leaves the Physics page's own
 * choices (`motionForKept`), in the same write and so in the same undo step. */
const withOptions=(project:Project,options:PreparationOptions):Project=>({...project,preparation_options:asOptions(options),customization:motionForKept(project.customization,options)});

/** Whether a project has preparation choices of its own: a check or a preparation was made
 * (`preparation_source`, `preparation_report`, `preparation_blend`) or a mapping or roles are
 * saved. Only a project without them takes Settings → Default fit for new models; any other
 * project keeps its saved fit, and an unset one keeps meaning Match hero proportions. */
export function hasPreparationChoices(project:Project):boolean{
  const options=project.preparation_options as PreparationOptions;
  return Boolean(project.preparation_source||project.preparation_report||project.preparation_blend||Object.keys(options.mapping??{}).length||Object.keys(options.source_roles??{}).length||Object.keys(options.target_roles??{}).length);
}

/** Whether a check takes Breast motion from Settings → Breast motion for new models: the project has no saved choice
 * (`breast_motion` absent; a saved on or off is kept) and its model is new to it: checked for the first time in the project
 * (`hasPreparationChoices`) or another model file than the one it was checked with (`sameSource` false). Gun projects never. */
export function newBreastChoice(project:Project,options:PreparationOptions,sameSource:boolean):boolean{
  return project.model_input_mode!=='weapon'&&options.breast_motion===undefined&&(!hasPreparationChoices(project)||!sameSource);
}

/** Whether a check gives a model Smoother hips ticked (all three hip fixes, `fitting.rs HIP_HELPERS`, `HIP_BLEND`,
 * `HIP_PUSH`): as `newBreastChoice`, the project has no saved hip choice (none of the three stored; a stored on or
 * off is kept) and its model is new to it, checked for the first time in the project or another model file. Gun
 * projects never. A project saved before has none stored and keeps them off: its model is not new to it. */
export function newHipChoice(project:Project,options:PreparationOptions,sameSource:boolean):boolean{
  return project.model_input_mode!=='weapon'&&HIP_FIX_KEYS.every(key=>options[key]===undefined)&&(!hasPreparationChoices(project)||!sameSource);
}
/** The hip choices a project stored (true or false), carried into a fresh set of choices as `breast_motion` is. */
const storedHips=(options:PreparationOptions):PreparationOptions=>Object.fromEntries(HIP_FIX_KEYS.filter(key=>typeof options[key]==='boolean').map(key=>[key,options[key]]));

/** The kept moving parts as one value: whether a change of the choices changed them. */
const groupsOf=(project:Project)=>{const {preserve_physics_bones,physics_roots}=project.preparation_options as PreparationOptions;return JSON.stringify([preserve_physics_bones===true,physics_roots??[]]);};
/** Why the page checks the model again. */
type CheckReason=''|'gun'|'no-gun'|'choices';
export function PreparationPage({project,update,busy,operate:runOperation,projectPath,saveProject,held=null,hold,checkBack,discardHeld,openPlace,tell,next,expert=true,defaultFit='preserve_proportions',defaultArms='own',defaultBreastMotion=false,active=true,autoPreviews=false,earlier=null,keepEarlier}:{project:Project;/** `step`: how a change made during an operation enters the undo history (`keepStep`). */update:(project:Project,step?:ProjectStep)=>void;busy:boolean;operate:Operate;
  /** Expert shows every table and tool; Simple shows joint and bone matching only when something needs a choice. */expert?:boolean;
  /** Settings → Default fit for new models: written into a project checked for the first time (`hasPreparationChoices`). */defaultFit?:DefaultFit;
  /** Settings → Arms for new models: written into a project checked for the first time, as `fit_own_arms`. */defaultArms?:DefaultArms;
  /** Settings → Breast motion for new models (off when absent): how `breast_motion` starts in a new model (`newBreastChoice`). */defaultBreastMotion?:boolean;
  /** The page is shown (App keeps it mounted while hidden). */active?:boolean;
  /** A prepared model made by an earlier version of the app (`useEarlierVersion`), and "Keep it as it is". */earlier?:EarlierLegWay|null;keepEarlier?:()=>void;
  /** Settings → Load 3D previews automatically: the shown 3D view loads by itself after a check. */autoPreviews?:boolean;
  /** Where the project is saved (a separate gun model's project is saved next to it). */projectPath?:string|null;
  /** Saves the project when it was never saved; resolves to its path. */saveProject?:()=>Promise<string|undefined>;
  /** What was chosen here for the next check before the page was made again (another hero, a saved copy), and where the page says what it holds now. */held?:HeldChoices|null;hold?:(held:HeldChoices|null)=>void;/** The missing check of the model file is no longer said here: it was made again, or another file is chosen. */checkBack?:()=>void;/** Asks before what is held is given up; false: it stays. */discardHeld?:()=>Promise<boolean>;/** Opens the page where an added file or the expression is chosen. */openPlace?:(place:ChosenPlace,prop?:string)=>void;/** Tells of a finished preparation without leaving the page, with the notes it wrote. */tell?:(notes:readonly string[])=>void;/** Continue to the next step (Appearance & weapons) once the model is prepared; after a conversion with the notes it wrote. */next?:(notes?:readonly string[])=>void}){
  const t=useT(),language=useLanguage();
  // Long operations update the project more than once: always use the newest updater.
  const updateRef=useRef(update);updateRef.current=update;
  const [preview,setPreview]=useState<GltfPreview|null>(null),[mappingPreview,setMappingPreview]=useState<GltfPreview|null>(null),[preparedPreview,setPreparedPreview]=useState<PreviewScene|null>(null);
  /** Opening the saved preparation, or taking a new one, stopped because the check of the model file is gone. Until a check is made. */
  const [checkGone,setCheckGone]=useState<CheckMissing|null>(null),wasGone=useRef(false);
  useEffect(()=>{if(!checkGone&&wasGone.current)checkBack?.();wasGone.current=Boolean(checkGone);},[checkGone]);
  /** Whatever stopped for it, the notice with the way to make it anew says so at the top of the page. */
  const operate:Operate=(label,task,...rest)=>runOperation(label,async()=>{try{await task();}catch(error){const gone=checkMissing(error);if(gone){setCheckGone(gone);noteAskedTurn(gone.askedTurn);saidOnPage(error);}throw error;}},...rest);
  const [source,setSource]=useState(held?.file??project.preparation_source),[foundTurn,setFoundTurn]=useState<Vec3>(held?.turn??[0,0,0]);
  // The file chosen by the user that no check has read yet, and the turn that a typed one replaced.
  const pickedFile=useRef(held?.file??''),turnBefore=useRef<Vec3>([0,0,0]);
  const [analysis,setAnalysis]=useState<PreparationAnalysis|null>(null),[issues,setIssues]=useState<ReviewIssue[]|null>(null),[reviewKey,setReviewKey]=useState(''),[convertedKey,setConvertedKey]=useState(''),[result,setResult]=useState<PreparationResult|null>(null);
  const [selectedRole,setSelectedRole]=useState<Role>('pelvis'),[selectedBone,setSelectedBone]=useState(''),[filter,setFilter]=useState('unmapped'),[group,setGroup]=useState('all'),[search,setSearch]=useState(''),[page,setPage]=useState(0);
  const [selectedBones,setSelectedBones]=useState<Set<string>>(new Set()),[batchTarget,setBatchTarget]=useState('');
  const [savedPreset,setSavedPreset]=useState('');
  const generation=useRef(0);
  // The moving parts that Load and check only, Check for problems, Prepare model or Add now added to the saved ones (Moving
  // parts says how many). A change of the groups, another check, reopened preparation, model file or hero forgets them.
  const [partsAdded,setPartsAdded]=useState<string[]>([]);
  useEffect(()=>setPartsAdded([]),[project.id,project.original_model]);
  /** Counts checks and reopened preparations: what Load 3D previews automatically loads once per. */
  const [inspections,setInspections]=useState(0);
  useEffect(()=>{generation.current++;setAnalysis(null);setMappingPreview(null);setPreparedPreview(null);setIssues(null);setResult(null);},[project.original_model]);
  // Face in the game: where the last conversion put the model's eyes. Kept until the next conversion
  // (another hero or model file forgets it), so a changed choice does not bring back the eyes and the
  // blink that the far eyes keep out (FacePanel).
  // The forgetting runs first, so a reopened preparation (a new source and its result at once) keeps its reach.
  const [heldReach,setHeldReach]=useState<FaceReach|null>(null);
  useEffect(()=>setHeldReach(null),[project.original_model,source]);
  useEffect(()=>{if(result)setHeldReach(result.face_reach??null);},[result]);
  useEffect(()=>()=>{generation.current++;},[]);
  const options=project.preparation_options as PreparationOptions;
  // The Physics & preview page's own selection, which the group limit counts as Analyze does (a reference preset moves every kept group).
  const motion=project.customization.secondary_motion,motionRoots=isReferencePreset(motion?.preset)?undefined:motion?.roots;
  const key=keyOf(project,analysis);
  // The current choices passed Check for problems (Prepare model checks them again).
  const reviewed=issues!==null&&issues.length===0&&reviewKey===key;
  // The check card's line only: a conversion writes its own review confirmation into the accepted choices (and the
  // backend saves them in its own form), so the check also holds for the project as that conversion left it.
  const checkStillHolds=reviewKey===key||(convertedKey!==''&&convertedKey===key);
  // The last conversion with its check and the key of the choices it was made for (the key of the accepted choices
  // once accepted). When the page's choices are those again (Undo, or a choice changed back by hand) it is shown
  // again, and a conversion shown that way is hidden again when they move away (Redo). Only the same inspection
  // brings it back (the same file, hero, orientation and scene objects): another inspection or model file never does.
  const sameInspection=(a:PreparationAnalysis,b:PreparationAnalysis|null)=>Boolean(b)&&JSON.stringify(inspectionOf(a))===JSON.stringify(inspectionOf(b!));
  // `keys`: the choices it was made with and, once accepted or opened again, other ones the saved-model check calls the same.
  type Conversion=Made&{keys:string[];analysis:PreparationAnalysis;issues:ReviewIssue[]|null;reviewKey:string};
  const lastConversion=useRef<Conversion|null>(null);
  function showAgain(held:Conversion,pageKey:string){restored.current=true;broughtBack.current=held.issues;setResult(held.result);setIssues(held.issues);setReviewKey(held.reviewKey);setConvertedKey(pageKey);}
  /** The key to compare with those of the conversion that gave `made`: whether the jaw's angle counts is known from it, and which turns of the model file are its own. */
  const conversionKeyOf=(project:Project,analysis:PreparationAnalysis|null,made:Made|null|undefined=lastConversion.current)=>conversionKey(project,analysis,made);
  /** Whether `path` is the model file that the project names, also by the user's own file of the app's copy. */
  const isProjectFile=(path:string)=>path===project.preparation_source||Boolean(path&&project.preparation_source)&&[analysis,lastConversion.current?.analysis].some(value=>value&&isFileOf(path,value)&&isFileOf(project.preparation_source,value));
  // The turn of the model file: the project's own, where one was typed for the project's file, else the one found with the saved
  // preparation or typed for a file that no check has read yet (`typedTurn`; the check then writes it into the project).
  const ownTurn=turnOf(project.preparation_options as PreparationOptions),typedTurn=useRef<Vec3|null>(held?.turn??null);
  // Where the project holds none, the turn that its prepared model was checked with (`asked_turn` of the saved-model check), kept
  // for that preparation and its file. It is only shown: a check or Prepare model started with it writes it into the project.
  const [askedTurn,setAskedTurn]=useState<{report:string;file:string;turn:Vec3}|null>(null);
  const recordedTurn=!ownTurn&&askedTurn&&askedTurn.report===project.preparation_report&&isProjectFile(askedTurn.file)?askedTurn.turn:undefined;
  // The check of the model file is gone, and its error still tells the turn: it is shown and used in the same way. An operation that is
  // running reads it from `toldTurn`, before the page is drawn with it.
  const toldTurn=useRef<{report:string;turn:Vec3}|null>(null);
  function noteAskedTurn(turn:Vec3|undefined){if(ownTurn||!turn?.some(Boolean))return;toldTurn.current={report:project.preparation_report,turn};setAskedTurn({...toldTurn.current,file:project.preparation_source});}
  // The turn shown for a project that held none, when another one was typed over it, and the preparation then: the same value typed
  // back leaves the project without one again. Any other is stored, also 0, 0, 0.
  const typedOver=useRef<{report:string;turn:Vec3}|null>(null);
  const rotation=!typedTurn.current&&isProjectFile(source)?ownTurn??recordedTurn??foundTurn:foundTurn;
  const heldTurn=typedTurn.current&&!sameTurn(typedTurn.current,turnBefore.current)?typedTurn.current:undefined;
  const heldFile=source&&source===pickedFile.current&&!analysis&&!isProjectFile(source)?source:undefined;
  // After every render: some of what it depends on is no state. The same answer again changes nothing.
  useEffect(()=>hold?.(heldFile||heldTurn?{...heldFile&&{file:heldFile},...heldTurn&&{turn:heldTurn}}:null));
  const madeFrom=conversionKeyOf(project,analysis);
  const shownKey=useRef(madeFrom),restored=useRef(false),broughtBack=useRef<ReviewIssue[]|null>(null);
  // The prepared model in use as this page knows it. Another place can give the project another one (Apply gun changes in
  // Appearance & weapons, a ready-made DMX, an autosave or the project file read again): the result shown here is then of a
  // model before it. It is put away in the same frame, so that it is never offered over the newer one, and the preparation in
  // use is opened again once the page is shown.
  const knownModel=useRef(project.dmx),[replaced,setReplaced]=useState(false);
  useLayoutEffect(()=>{
    if(knownModel.current===project.dmx)return;knownModel.current=project.dmx;
    generation.current++;lastConversion.current=null;restored.current=false;setResult(null);setIssues(null);setConvertedKey('');setPreparedPreview(null);
    setReplaced(Boolean(analysis&&project.dmx&&project.preparation_report));
  },[project.dmx]);// eslint-disable-line react-hooks/exhaustive-deps
  useEffect(()=>{if(replaced&&active&&!busy){setReplaced(false);if(analysis)void resume();}},[replaced,active,busy]);// eslint-disable-line react-hooks/exhaustive-deps
  /** Takes the project that accepting a conversion of this page gives. */
  function takeAccepted(accepted:Project){forgetRefused();knownModel.current=accepted.dmx;updateRef.current(accepted);}
  // Before the page is painted: a conversion comes back in the same frame as the choices it was made for.
  useLayoutEffect(()=>{
    if(shownKey.current===madeFrom)return;shownKey.current=madeFrom;
    const held=lastConversion.current;if(!held)return;
    if(held.keys.includes(madeFrom)&&sameInspection(held.analysis,analysis)){if(result!==held.result)showAgain(held,key);}
    else if(restored.current&&result===held.result){restored.current=false;setResult(null);if(!besideGunMovesOf(held.keys,madeFrom))setIssues(null);setConvertedKey('');setPreparedPreview(null);}
  },[madeFrom,analysis,result]);
  /** Remembers a conversion for the choices with the keys `made` (see `lastConversion`), the page's own being `shown`. */
  function holdConversion(made:string|string[],value:PreparationAnalysis,converted:Made,checked:ReviewIssue[]|null,checkedKey:string,shown=''){const keys=Array.isArray(made)?made:[made];noteOwnCopy(value);lastConversion.current={keys,analysis:value,...converted,issues:checked,reviewKey:checkedKey};shownKey.current=shown||keys[0];restored.current=false;}
  /** `keepList`: the check list stays shown (it then reads that the choices changed). */
  function invalidate(keepList=false){generation.current++;if(!keepList)setIssues(null);setResult(null);setConvertedKey('');setPreparedPreview(null);setSavedPreset('');}
  /** A change to `next` of values that the conversion does not read (they are not in its key) leaves the shown conversion as it is:
   * only an operation still running for the choices before is given up, and a check of those choices is no longer shown. */
  function staysMade(next:Project):boolean{
    if(!result||conversionKeyOf(next,analysis)!==madeFrom)return false;
    generation.current++;setSavedPreset('');if(convertedKey===key)setConvertedKey(keyOf(next,analysis));else setIssues(null);
    return true;
  }
  /** Simple mode's automatic preparation stopped before converting a file without its skeleton
   * (`missing_skeleton`): the notice offers to continue with automatic weights or choose another file. */
  const [skeletonAsk,setSkeletonAsk]=useState(false);
  function sourceChanged(path:string){
    // A turn typed for one file is not another file's.
    if(source&&typedTurn.current&&path!==source){typedTurn.current=null;setFoundTurn([0,0,0]);}
    pickedFile.current=path;setCheckGone(null);invalidate();heldCheck.current=null;setPartsAdded([]);setPreview(null);setMappingPreview(null);setSource(path);setAnalysis(null);setSkeletonAsk(false);}
  /** A turn typed for the model file, which has to be checked again with it. */
  function turnModel(turn:Vec3){
    invalidate();setAnalysis(null);setMappingPreview(null);
    if(source&&isProjectFile(source)&&!typedTurn.current){
      if(!ownTurn)typedOver.current={report:project.preparation_report,turn:rotation};
      const next:PreparationOptions={...options,source_rotation:turn},over=typedOver.current;
      if(over&&over.report===project.preparation_report&&sameTurn(turn,over.turn))delete next.source_rotation;
      update(withOptions(project,next));
    }else{if(!typedTurn.current)turnBefore.current=rotation;typedTurn.current=turn;setFoundTurn(turn);}
  }
  /** The user's model file that was not at its place, and the check (its own copy) that read the app's copy in its place. */
  const [copyRead,setCopyRead]=useState<{missing:string;copy:string}|null>(null);
  /** The same of the preview: the user's file that was not at its place when Your model was loaded ('' where it was read). */
  const [copyShown,setCopyShown]=useState('');
  /** The model (`modelOf`) whose check found no gun, while the project's gun was part of the model file before. */
  const [gunLeftIn,setGunLeftIn]=useState(''),gunJustLost=useRef(false);
  // A model chosen in step 1 is inspected and prepared automatically.
  const [autoSource,setAutoSource]=useState<string|null>(null);
  useEffect(()=>{const receive=(event:Event)=>{const detail=(event as CustomEvent<ModelSourceEvent>).detail;const path=typeof detail==='string'?detail:detail.path;sourceChanged(path);setAutoSource(typeof detail!=='string'&&detail.auto?path:null);};window.addEventListener('dmb-model-source',receive);return()=>window.removeEventListener('dmb-model-source',receive);},[]);
  useEffect(()=>{if(autoSource&&autoSource===source&&!busy&&project.original_model){setAutoSource(null);void inspect(true);}},[autoSource,source,busy,project.original_model]);// eslint-disable-line react-hooks/exhaustive-deps
  // A changed body role also brings the saved moving parts in line with it (savedChoices.ts).
  // A part no longer kept also leaves the Physics page's own choices, in the same step (`withOptions`).
  // Moving, turning or resizing the gun keeps the check list too, so the page stays as long as it is under the buttons.
  function changeOptions(values:Partial<PreparationOptions>):Project{const next={...options,...values};const changed=withOptions(project,analysis?withRoleChange(analysis.analysis.bones,analysis.analysis.weighted_bones,options,next):next);if(!staysMade(changed))invalidate(Boolean(values.weapon&&options.weapon)&&Object.keys(values).every(name=>name==='weapon'||name==='reviewed')&&JSON.stringify(withoutAdjustments(values.weapon))===JSON.stringify(withoutAdjustments(options.weapon)));if(groupsOf(changed)!==groupsOf(project))setPartsAdded([]);update(changed);return changed;}
  /** The Shape keys tab: the expression (`customization.face`; `activate` switches customization on)
   * and preparation choices beside it, in one write (one undo step). */
  function changeExpression(face:FaceChoice,activate:boolean,values:Partial<PreparationOptions>={}){const next=changeCustomization(project,{face},activate),changed=Object.keys(values).length?withOptions(next,{...options,...values}):next;if(!staysMade(changed))invalidate();update(changed);}
  /** `keepBone`: a movement in Joint check names its role and leaves the selected bone, its label and its lit skin. */
  function selectRole(role:Role,keepBone=false){setSelectedRole(role);if(!keepBone)setSelectedBone('');}
  function setRole(side:'source'|'target',role:Role,name:string){selectRole(role);changeOptions(changeRole(options,side,role,name));}
  // The file window's own title and filter name are only shown.
  const sourceDialog=()=>({title:t('Choose source for preparation'),multiple:false,filters:[{name:t('Source models'),extensions:[...SOURCE_EXTENSIONS]}]});
  async function browse(){const dialog=sourceDialog();await operate(m('Could not choose the source model'),async()=>{const path=await openFor('model-source',dialog);if(typeof path==='string')sourceChanged(path);});}
  async function loadPreview(mapping=false,auto=false){const version=generation.current;let started=false;await operate(m('Source preview did not complete'),async()=>{started=true;
    // Your model is the user's own file, as the checks read it (`fileToRead`): on a project just opened the page names the app's copy.
    if(!mapping&&!analysis&&isProjectFile(source))await holdSaved(version);if(version!==generation.current)return;
    const {file,missing}:{file:string;missing?:string}=mapping&&analysis?{file:analysis.source}:await fileToRead();if(version!==generation.current)return;
    const value=decodeGltfPreview(await api.previewSource(file));if(version!==generation.current)return;if(mapping&&analysis&&value.metadata.source_sha256!==analysis.source_sha256)throw new Error('Source changed since inspection. Inspect it again before reviewing the mapping.');if(mapping)setMappingPreview(value);else{setPreview(value);setCopyShown(missing??'');}},true,true,auto);return started;}
  // What the current analysis was made with, as far as only a new inspection brings a change into the model.
  const heldCheck=useRef<HeldCheck|null>(null);
  // The scene objects that the checks of this model file set aside by themselves: unticked again, one is as it was before.
  const aside=useRef({file:'',names:new Set<string>()}),asideAlone=useMemo(()=>{
    const scene=analysis?.analysis.scene;if(!analysis||!scene)return aside.current.names;
    const held=aside.current.file===analysis.source_original?aside.current.names:[],names=new Set(held),asked=heldCheck.current?JSON.parse(heldCheck.current.choices) as [string,[string[],string[],string]]:null;
    noteAsideAlone(names,scene,asked?.[1][1]??[]);aside.current={file:analysis.source_original,names};return names;
  },[analysis]);
  // A later check was made that the page did not take (a choice changed meanwhile, or its suggestions failed). The backend
  // keeps the files of the newest check and at most one before it, so those of the check on the page may be gone.
  const passedOver=useRef(false);
  // Set while an operation runs that only changes choices: its first change is a step of the undo history, or joins the
  // user's own, and any other of the same operation joins that one. One Undo then takes back all of it.
  const stepNow=useRef<ProjectStep|undefined>(undefined);
  function write(next:Project){const step=stepNow.current;if(!step){updateRef.current(next);return;}stepNow.current='join';updateRef.current(next,step);}
  /** Runs an operation that only changes choices (see `stepNow`). */
  const choosing=(label:string,task:()=>Promise<void>,cancel?:boolean,step:ProjectStep='step')=>operate(label,async()=>{stepNow.current=step;try{await task();}finally{stepNow.current=undefined;}},...(cancel?[true]:[]));
  // Undo and Redo bring back a project as it was, the same object: its own suggestions come back with it, and a check that
  // the page then makes by itself adds nothing to it.
  const seen=useRef(new WeakMap<Project,PreparationAnalysis|null>()),lastProject=useRef(project),broughtHere=useRef(false);
  useLayoutEffect(()=>{
    if(lastProject.current!==project){
      const before=lastProject.current;lastProject.current=project;const was=seen.current.get(project);broughtHere.current=was!==undefined;
      // Undo or Redo led past a check of another model file: the page goes to the project's own, unchecked. A file just chosen stays chosen.
      if(broughtHere.current&&!heldFile&&!isProjectFile(source)&&before.preparation_source!==project.preparation_source){typedTurn.current=null;sourceChanged(project.preparation_source);pickedFile.current='';setFoundTurn([0,0,0]);return;}
      if(was&&analysis&&was.suggestions!==analysis.suggestions&&sameInspection(was,analysis)){setAnalysis({...analysis,suggestions:was.suggestions});return;}
    }
    // The check on the page is of another turn than that project's: the page shows the project as before the check.
    if(broughtHere.current&&analysis&&heldCheck.current&&(turnChanged(project.preparation_options as PreparationOptions,heldCheck.current.turns)||(!ownTurn&&heldCheck.current.typed))){broughtHere.current=false;invalidate();setAnalysis(null);setMappingPreview(null);return;}
    seen.current.set(project,analysis);
  },[project,analysis]);
  /** Applies an inspection's suggestions; returns the analysis they now belong to and the updated project.
   * `keepRoles` (Refresh suggestions using my roles, and the refresh Prepare model and Check for problems
   * run after a role change) keeps the user's roles and the project's preparation mode. Where no choice comes out
   * otherwise, the project is not written. `asIs`: moving parts found since are not added. */
  function acceptSuggestions(value:PreparationAnalysis,reply:Suggestions,base:PreparationOptions,current:Project=project,keepRoles=false,breastsOn=false,asIs=false):{analysis:PreparationAnalysis;project:Project}{
    const {next,shown}=suggestedChoices(value,reply,base,keepRoles,breastsOn);
    setAnalysis(shown);setIssues(null);setResult(null);setPreparedPreview(null);setPage(0);setSelectedBones(new Set());
    const mode=keepRoles||current.model_input_mode==='weapon'?current.model_input_mode:value.analysis.suggested_mode;
    const updated={...withOptions(current,next),model_input_mode:mode,preparation_source:value.source_original} as Project;
    // The app's own copy of this file, which a conversion leaves the project naming, is no other model file.
    const sameFile=updated.model_input_mode===current.model_input_mode&&(updated.preparation_source===current.preparation_source||isOwnCopyOf(current.preparation_source,value));
    if(sameFile&&updated.customization===current.customization
      &&sameChoices(updated.preparation_options as PreparationOptions,current.preparation_options as PreparationOptions))return {analysis:shown,project:current};
    // Choices brought back by Undo or Redo stay as they were: the parts found since are offered, as for a preparation opened again.
    if(asIs&&sameFile&&onlyPartsAdded(value,current,updated))return {analysis:shown,project:current};
    // Undo never leads back past the first check of a project, nor past one that found the project's own file changed: the choices before
    // would not be those of the check on the page. Past the check of another model file it does: the page then goes back to the file before.
    if(!sameFile&&isProjectFile(updated.preparation_source)||!Object.keys((current.preparation_options as PreparationOptions).target_roles??{}).length)stepNow.current=undefined;
    write(updated);
    return {analysis:shown,project:updated};
  }
  /** Whether `next` is `before` with moving parts added, as far as the conversion reads it. */
  function onlyPartsAdded(value:PreparationAnalysis,before:Project,next:Project):boolean{
    const had=(before.preparation_options as PreparationOptions).physics_roots??[],now=(next.preparation_options as PreparationOptions).physics_roots??[];
    return had.every(root=>now.includes(root))&&conversionKeyOf({...next,preparation_options:asOptions({...next.preparation_options as PreparationOptions,physics_roots:had})} as Project,value)===conversionKeyOf(before,value);
  }
  /** The options and the shown analysis that a suggestion reply gives (no state changes). `breastsOn`: a new model with
   * Settings → Breast motion for new models on (`newBreastChoice`): Breast motion is turned on where a chest pair is found. */
  function suggestedChoices(value:PreparationAnalysis,reply:Suggestions,base:PreparationOptions,keepRoles:boolean,breastsOn=false):{next:PreparationOptions;shown:PreparationAnalysis}{
    const refreshed=keepRoles?refreshWithRoles(base,reply):{options:applySuggestions(base,reply),suggestions:reply},suggestions=refreshed.suggestions;
    // The gun first: which moving parts there are depends on the guns in use.
    const weapon=weaponDefaults(value,base.weapon),chosen={...refreshed.options};if(weapon)chosen.weapon=weapon;else delete chosen.weapon;
    let next=physicsForRoles(value.analysis.bones,value.analysis.weighted_bones,chosen);const humanoid=value.analysis.humanoid;
    // Only where this check found a chest pair, as the notices beside Breast motion say (chestPairBones): never on without
    // one, which would have the next check add breast bones (it adds none to a rig with breast bones of its own).
    if(breastsOn&&chestPairBones(value.analysis.bones,value.analysis.weighted_bones,next.source_roles??{}).length)next=breastMotionOptions(value.analysis.bones,value.analysis.weighted_bones,next,true);
    next=withPartSprings(value,next);
    if('landmarks' in humanoid&&!next.landmarks)next.landmarks=humanoid.landmarks;
    return {next,shown:{...value,suggestions}};
  }
  /** Before Prepare model and Check for problems: after a body-role change the matches are refreshed
   * with the user's roles (no Blender), and saved moving parts that the roles rule out are dropped.
   * A refresh that changes no saved choice (for example after Reopen the last preparation) only
   * updates the suggestions shown; one made for roles with errors is not applied (the check then
   * lists the role errors). Moving parts found since the choices were saved are added (`foundSince`).
   * Undefined when superseded. */
  async function consistentChoices(value:PreparationAnalysis,current:Project,version:number):Promise<{analysis:PreparationAnalysis;project:Project}|undefined>{
    const before=current.preparation_options as PreparationOptions,fresh=await choicesForRoles(value,current,version);
    if(!fresh||fresh.project.model_input_mode!=='rigged_humanoid')return fresh;
    const {options:next,added}=foundSince(fresh.analysis,fresh.project.preparation_options as PreparationOptions);
    if(added.length){
      fresh.project=withOptions(fresh.project,next);write(fresh.project);
      setResult(null);setConvertedKey('');setPreparedPreview(null);
    }
    const now=(next.physics_roots??[]).filter(root=>!before.physics_roots?.includes(root));
    if(before.preserve_physics_bones===true&&now.length)setPartsAdded(now);
    return fresh;
  }
  async function choicesForRoles(value:PreparationAnalysis,current:Project,version:number):Promise<{analysis:PreparationAnalysis;project:Project}|undefined>{
    // The source is checked again first where only a check brings a choice into the model (`checkIsStale`), and after
    // switching to the model's own breast bones: the held inspection still has the added ones, which a check no longer
    // adds, before any refresh could bring them back. So it is where the files of the held check may be gone (`passedOver`).
    const held=heldCheck.current,stale=Boolean(held&&checkIsStale(held,value,current));
    if(stale||passedOver.current||staleAddedBreasts(value,current.preparation_options as PreparationOptions)){
      const again=held?await fileToCheckAgain(held,value,current):undefined;if(version!==generation.current)return undefined;
      const fresh=await runInspect(version,again?.rotation,again?.file,current,false,false,again?.missing);
      if(!fresh)return undefined;
      ({analysis:value,project:current}=fresh);
    }
    const chosen=current.preparation_options as PreparationOptions;
    if(current.model_input_mode==='rigged_humanoid'&&rolesDiffer(chosen,value.suggestions)){
      const reply=await api.preparationSuggest(value,chosen);
      if(version!==generation.current)return undefined;
      if(reply.source?.errors.length||reply.target.errors.length)return {analysis:value,project:current};
      const {next,shown}=suggestedChoices(value,reply,chosen,true);
      if(sameChoices(next,chosen)){setAnalysis(shown);return {analysis:shown,project:current};}
      return acceptSuggestions(value,reply,chosen,current,true);
    }
    if(!rootsRuledOut(value.analysis.bones,value.analysis.weighted_bones,chosen).length)return {analysis:value,project:current};
    const updated=withOptions(current,physicsForRoles(value.analysis.bones,value.analysis.weighted_bones,chosen));
    write(updated);
    return {analysis:value,project:updated};
  }
  /** The file and orientation for a check made again before a conversion: the project's own file where the held check is of
   * another one, else the held check's, or the app's copy of it when the user's file is gone. */
  async function fileToCheckAgain(held:HeldCheck,value:PreparationAnalysis,current:Project):Promise<{file:string;rotation:Vec3;missing?:string}>{
    if(current.preparation_source!==held.named&&!isFileOf(current.preparation_source,value))return {file:current.preparation_source,rotation:turnOf(current.preparation_options as PreparationOptions)??[0,0,0]};
    const rotation=turnOf(current.preparation_options as PreparationOptions)??held.rotation;
    if(await there(held.file))return {file:held.file,rotation,...(copyRead&&copyRead.copy===value.source?{missing:copyRead.missing}:{})};
    return {file:value.source,rotation,...notFound(held.file)};
  }
  /** Inspects the source; returns the analysis and the updated project (undefined when superseded). `current`: the project
   * whose choices are checked. `bringBack`: the last conversion is shown again when it was made with these choices.
   * `asIs`: moving parts found since are not added. `missing`: the user's file, where `file` is the app's copy read in its place. */
  const [checking,setChecking]=useState<CheckReason>('');
  /** What a check of `current` takes in that the check on the page has not: another gun file, none any more, or other choices of Scene objects. */
  const newForCheck=(current:PreparationOptions):CheckReason=>!analysis?'':(current.weapon_source||inspectedGun)&&!samePath(current.weapon_source??'',inspectedGun)?current.weapon_source?'gun':'no-gun':heldCheck.current&&heldCheck.current.choices!==choicesOfCheck(current)?'choices':'';
  /** Says what a check reads for as long as it runs, whoever started it. */
  async function telling<T>(reason:CheckReason,check:()=>Promise<T>):Promise<T>{setChecking(reason);try{return await check();}finally{setChecking('');}}
  function runInspect(version:number,turn=rotation,file=source,current=project,bringBack=false,asIs=false,missing?:string){
    return telling(newForCheck(current.preparation_options as PreparationOptions),()=>inspectFile(version,turn,file,current,bringBack,asIs,missing));
  }
  async function inspectFile(version:number,turn:Vec3,file:string,current:Project,bringBack:boolean,asIs:boolean,missing?:string):Promise<{analysis:PreparationAnalysis;project:Project}|undefined>{
    const project=current,options=current.preparation_options as PreparationOptions,held=heldCheck.current;
    // Scene-object choices and the gun choice belong to one source file.
    const sameSource=file===project.preparation_source||file===analysis?.source_original||file===analysis?.source||Boolean(held&&(file===held.file||file===held.copy))||file===changedFile
      // The project names the app's copy of it (nothing is open on the page, the saved check is held: `holdSaved`).
      ||[lastConversion.current?.analysis].some(saved=>saved&&(samePath(file,saved.source_original)||samePath(file,userFileOf(saved)))&&isFileOf(project.preparation_source,saved));
    const sent=sameSource?project:{...project,preparation_options:asOptions({...options,scene:undefined,weapon:undefined})};
    const value=await api.preparationInspect(sent,file,turn);passedOver.current=true;if(version!==generation.current)return undefined;setCheckGone(null);
    // A saved fit is kept; unset means Match hero proportions in a project with preparation
    // choices of its own. A model checked for the first time in a project gets the setting's
    // fit, rigged or not (an unrigged model's automatic rig converts with either fit). Gun
    // projects keep their fit as it is: a gun-only preparation does not use it.
    const firstCheck=!hasPreparationChoices(project)&&project.model_input_mode!=='weapon';
    const fit=options.fit_mode??(firstCheck?defaultFit:'match_target');
    // The arms (Model fitting → Arms) stay as saved, whatever the fit; a model checked for the first
    // time gets the setting's arms, also with Match hero proportions (which keeps them unused). A
    // project without a saved choice keeps none: it is converted with the arms fitted to the hero.
    const ownArms=typeof options.fit_own_arms==='boolean'?options.fit_own_arms:firstCheck?defaultArms==='own':undefined;
    const newBreasts=newBreastChoice(project,options,sameSource),newHips=newHipChoice(project,options,sameSource);
    noteSameModel(analysis,value);noteSameModel(lastConversion.current?.analysis,value);noteOwnCopy(value);
    setInspections(n=>n+1);setPartsAdded([]);setCopyRead(missing?{missing,copy:value.source}:null);
    let choices=value.suggestions,base:PreparationOptions={influence_limit:options.influence_limit??4,fit_mode:fit,arm_skinning:options.arm_skinning??'smooth_twist',complete_mapping:true,...(ownArms!==undefined?{fit_own_arms:ownArms}:{}),...(sameSource&&options.scene?{scene:options.scene}:{}),...(sameSource&&options.weapon?{weapon:options.weapon}:{}),...(options.weapon_source?{weapon_source:options.weapon_source}:{}),...(options.breast_motion!==undefined?{breast_motion:options.breast_motion}:{}),...storedHips(options)};
    // A copy made for another hero, and a project given another one (its roles on the hero left empty, `withKeptChoices`), brings the body roles on the source's bones but no matches:
    // its first check makes the matches again from those roles, keeping every carried choice.
    const copiedRoles=(Boolean(project.copied_report)||Boolean(options.target_roles&&!Object.keys(options.target_roles).length))&&Object.keys(options.source_roles??{}).length>0;
    if(sameSource&&(Object.keys(options.mapping??{}).length||copiedRoles)){
      // Retain only choices that exist in this fresh pair of rigs.
      const validRoles=(roles:PreparationOptions['source_roles'],names:Set<string>)=>Object.fromEntries(Object.entries(roles??{}).filter(([,name])=>names.has(name)));
      base={...options,complete_mapping:true,arm_skinning:options.arm_skinning??'smooth_twist',source_roles:validRoles(options.source_roles,new Set(value.analysis.bones.map(b=>b.name))),target_roles:validRoles(options.target_roles,new Set(value.target.map(b=>b.name)))};
      choices=await api.preparationSuggest(value,base);if(version!==generation.current)return undefined;
    }
    // A turn belongs to its file: the project's own stays with it, one typed for a file not checked yet comes into the project now.
    // One typed and typed back is none.
    const given=typedTurn.current&&!sameTurn(typedTurn.current,turnBefore.current)?typedTurn.current:undefined;
    const typed=given??(sameSource?turnOf(options):undefined);typedTurn.current=null;pickedFile.current='';
    // The one that the project's prepared model was checked with comes into it with the first check made with it.
    const known=recordedTurn??(toldTurn.current?.report===project.preparation_report?toldTurn.current.turn:undefined),recorded=!typed&&sameSource&&known&&sameTurn(turn,known)?known:undefined,own=typed??recorded;
    if(own){base={...base,source_rotation:own};typedOver.current=null;}
    setMappingPreview(null);
    // A new model starts with Breast motion off; with the setting on, it is turned on where a chest pair is found.
    if(newBreasts)base={...base,breast_motion:false};
    // A new model with its own skeleton starts with Smoother hips ticked (the box is not used without one).
    if(newHips&&value.analysis.suggested_mode==='rigged_humanoid')base={...base,...Object.fromEntries(HIP_FIX_KEYS.map(key=>[key,true]))};
    passedOver.current=false;heldCheck.current={choices:choicesOfCheck(sent.preparation_options as PreparationOptions),breasts:(sent.preparation_options as PreparationOptions).breast_motion===true,file,copy:value.source,rotation:turn,turns:[turn,value.rotation],typed:Boolean(typed),named:value.source_original};
    if(bringBack)shownKey.current='';
    if(file!==source)setSource(value.source_original);
    const inspected=acceptSuggestions(value,choices,base,project,false,newBreasts&&defaultBreastMotion,asIs);
    if(usesOwnGun(options)&&holdsNoGun(value,inspected.project)){setGunLeftIn(modelOf(value));gunJustLost.current=true;}
    // The groups this check added to the saved ones (not the breast bones made in Blender
    // and the parts of a gun file, which the user asked for).
    const saved=sameSource&&options.preserve_physics_bones===true?options.physics_roots:undefined;
    if(saved)setPartsAdded(((inspected.project.preparation_options as PreparationOptions).physics_roots??[]).filter(root=>!saved.includes(root)&&!GENERATED_BREAST_BONES.includes(root)&&!root.startsWith(GUN_FILE_PREFIX)));
    return inspected;
  }
  /** The choices to prepare with from the check on the page: with the recorded turn (`recordedTurn`), where that check has it. */
  const withCheckedTurn=(chosen:PreparationOptions):PreparationOptions=>recordedTurn&&!turnOf(chosen)&&heldCheck.current&&sameTurn(heldCheck.current.rotation,recordedTurn)?{...chosen,source_rotation:recordedTurn}:chosen;
  /** One click: check the choices, convert and use the prepared model. Returns the conversion's notes, or null when something needs attention.
   * `askSkeleton` (Simple mode's automatic path): a file without its skeleton stops after the check,
   * before converting, until the user chose to continue with automatic weights (`skeletonChoice.ts`). */
  async function runPrepare(inspected:PreparationAnalysis,start:Project,version:number,askSkeleton=false):Promise<readonly string[]|null>{
    const fresh=await consistentChoices(inspected,start,version);
    if(!fresh)return null;
    const {analysis:value,project:current}=fresh;
    const chosen=current.preparation_options as PreparationOptions;
    // Clicking Prepare is the review: it confirms the fit and the joints that follow the body.
    const confirmed:PreparationOptions={...withCheckedTurn(chosen),reviewed:true,...(Object.keys(chosen.mapping_anchors??{}).length?{follow_motion_reviewed:true}:{})};
    const ready={...current,preparation_options:asOptions(confirmed)} as Project;
    const checked=await api.preparationReview(ready,value,confirmed);
    if(version!==generation.current)return null;
    if(checked.length){updateRef.current(ready);setIssues(checked);setReviewKey(keyOf(ready,value));return null;}
    if(askSkeleton&&value.analysis.missing_skeleton&&!continuedWithoutSkeleton(current.id,modelOf(value))){setSkeletonAsk(true);return null;}
    setIssues(checked);setReviewKey(keyOf(ready,value));setResult(null);setPreparedPreview(null);
    const converted=await api.preparationConvert(ready,value,confirmed,false);
    if(version!==generation.current)return null;
    setResult(converted);
    const accepted=await api.preparationAccept(ready,converted);
    if(version!==generation.current)return null;
    takeAccepted(accepted);setConvertedKey(keyOf(accepted,value));const made={result:converted,turns:turnsNow(value)};holdConversion(conversionKeyOf(accepted,value,made),value,made,checked,keyOf(ready,value));
    return converted.warnings;
  }
  /** The turns that the check on the page stands for. */
  const turnsNow=(value:PreparationAnalysis):readonly Vec3[]=>heldCheck.current?.turns??[value.rotation];
  /** After a check of the model file: the model in use is shown again where the saved-model check, asked once, calls the
   * checked choices the ones it was made with, although they read otherwise (the same model under another path). */
  async function stillInUse(version:number,checked:{analysis:PreparationAnalysis;project:Project}){
    const held=lastConversion.current,now=conversionKeyOf(checked.project,checked.analysis);
    if(!held||held.result.dmx!==checked.project.dmx||held.keys.includes(now)||!sameInspection(held.analysis,checked.analysis))return;
    const answer=await Promise.resolve().then(()=>api.preparationHandoffCheck(checked.project)).catch(()=>null);
    if(version!==generation.current||(answer?.state!=='passes'&&answer?.state!=='unread'))return;
    // With files left unread the model stays in use, but these choices are not remembered as its own.
    if(answer.state==='passes')held.keys.push(now);shownKey.current=now;showAgain(held,keyOf(checked.project,checked.analysis));
  }
  /** Before a check with no conversion held: the saved preparation is held, so that the check is compared with it as after
   * Change the preparation. Returns the orientation to check with: the saved one for its own file, also a renamed copy of it, while none was chosen. */
  async function holdSaved(version:number):Promise<Vec3>{
    if(lastConversion.current||!project.preparation_report||!project.dmx)return rotation;
    // One that cannot be opened is no error here: the check that follows is what makes it anew.
    let lost:Vec3|undefined;
    const value=await Promise.resolve().then(()=>api.preparationResume(project)).catch(error=>{lost=checkMissing(error)?.askedTurn;return null;});
    if(version!==generation.current)return rotation;
    if(lost&&!ownTurn&&!typedTurn.current&&isProjectFile(source)&&!rotation.some(Boolean)){noteAskedTurn(lost);return lost;}
    if(!value?.result)return rotation;
    const made={result:value.result,turns:turnsOf(value)},keys=[keyAsMade(value)],now=conversionKeyOf(project,value.analysis,made);
    // Choices that read otherwise and prepare the same, as in `reopen`: they are known again when a check has changed them since.
    if(keys[0]!==now){const same=await Promise.resolve().then(()=>api.preparationHandoffCheck(project)).catch(()=>null);if(version!==generation.current)return rotation;if(same?.state==='passes'&&isFileOf(project.preparation_source,value.analysis))keys.push(now);}
    holdConversion(keys,value.analysis,made,null,'',conversionKeyOf(project,analysis,made));
    if(typedTurn.current)return rotation;
    if(ownTurn&&isProjectFile(source))return ownTurn;
    if(analysis||rotation.some(Boolean))return rotation;
    // A copy of the file under another name is the same model: the saved-model check, asked about it, compares the content.
    if(!isFileOf(source,value.analysis)){const same=await Promise.resolve().then(()=>api.preparationHandoffCheck({...project,preparation_source:source,preparation_options:asOptions({...options,source_rotation:undefined})})).catch(()=>null);if(version!==generation.current||!(same?.state==='passes'||same?.state==='unread'&&wasRead(same,source,samePath)))return rotation;}
    const turn=askedTurnOf(value);setFoundTurn(turn);return turn;
  }
  /** The file to read for `source`: the user's own where the page has the app's copy of it (a conversion leaves the project
   * naming that), so that a change made to it since is read; the copy only where the user's file cannot be read. */
  async function fileToRead():Promise<{file:string;missing?:string}>{
    const saved=lastConversion.current?.analysis;
    if(!changedFile&&(!saved||!isFileOf(source,saved)))return {file:source};
    // The saved check can have read an app's copy itself: the user's file is the one behind it.
    const own=changedFile??userFileOf(saved!);if(await there(own))return {file:own};
    // Without it the app's copy of it: the one the page has, or the one of the saved check.
    const copy=!samePath(source,own)?source:saved&&await there(saved.source)?saved.source:null;
    return copy===null?{file:source}:{file:copy,...notFound(own)};
  }
  /** The user's file that a check could not read, to name it; a copy of the app's is none. */
  const notFound=(path:string)=>isAppCopy(path)?{}:{missing:path};
  const there=(path:string)=>Promise.resolve().then(()=>api.validateAssetPath(path,'weapon')).then(()=>true,()=>false);
  /** `byItself`: the page's own check after a changed choice, whose changes belong to that choice's undo step. `bringBack`: see `runInspect`; only a check that a conversion follows leaves the last one out. */
  async function inspect(auto=false,bringBack=true,byItself=false){const version=++generation.current,asIs=byItself&&broughtHere.current;setSkeletonAsk(false);const run=async()=>{
    const turn=auto||bringBack?await holdSaved(version):rotation;if(version!==generation.current)return;
    const {file,missing}=await fileToRead();if(version!==generation.current)return;
    if(auto){await readAndPrepare(version,turn,file,missing);return;}
    const checked=await runInspect(version,turn,file,project,bringBack,asIs,missing);
    if(checked&&bringBack)await stillInUse(version,checked);
  };
    const told=()=>telling(newForCheck(options),run);
    if(auto)await operate(m('Your model could not be prepared automatically'),told,true);else await choosing(m('Source preparation inspection did not complete'),told,true,byItself?'join':'step');
  }
  /** Load, check and prepare in one go (inside an operation). */
  async function readAndPrepare(version:number,turn=rotation,file=source,missing?:string){
    gunJustLost.current=false;
    const inspected=await runInspect(version,turn,file,project,false,false,missing);
    if(!inspected)return;
    const notes=await runPrepare(inspected.analysis,inspected.project,version,!expert);
    // The page stays where it says that the new file holds no gun: nobody has seen that check.
    if(notes&&gunJustLost.current){tell?.(notes);jump('prep-no-gun');}else if(notes)next?.(notes);
  }
  /** What makes a refused model in use usable again (`usePreparedRefusal`), from the card and the bar. */
  function resolveRefusal(action:RefusalAction){
    if(action==='model')void chooseAnother();
    else if(action==='gun')void chooseGun();
    else if(action==='read')void readAgain();
    else if(action==='choices')void resume();
    else void prepareAgain();
  }
  /** The model file read again and prepared. With no preparation open, the saved one gives the orientation where none was chosen (`holdSaved`). */
  async function readAgain(){const version=++generation.current;setPanel(null);setSkeletonAsk(false);await operate(m('Your model could not be prepared automatically'),async()=>{
    const turn=await holdSaved(version);if(version!==generation.current)return;
    const {file,missing}=await fileToRead();if(version!==generation.current)return;
    await readAndPrepare(version,turn,file,missing);
  },true);}
  /** A missing gun file chosen again (an open preparation is then checked again by itself). */
  async function chooseGun(){await operate(m('Could not select the gun file'),async()=>{const title=t('Gun from another file (optional)'),path=await openFor('gun-file',{title,multiple:false,directory:false,filters:[{name:title,extensions:extensions.weapon}]});if(typeof path==='string'){const weapon_source=await api.validateAssetPath(path,'weapon');fileIsThere(weapon_source);changeOptions({weapon_source,weapon:undefined,reviewed:false});}});}
  // Clicking Prepare model (or Continue with automatic weights) is the choice for a file without its skeleton.
  async function prepareModel(){if(!analysis)return;const version=generation.current;setSkeletonAsk(false);await operate(m('Your model could not be prepared'),()=>prepareWith(analysis,version),true);}
  /** The one Prepare model / Prepare again (inside an operation): the choice for a file without its skeleton, the
   * check, the conversion and its use, then the next step. */
  async function prepareWith(value:PreparationAnalysis,version:number,current=project){if(value.analysis.missing_skeleton)continueWithoutSkeleton(project.id,modelOf(value));const notes=await runPrepare(value,current,version);if(notes)next?.(notes);}
  /** Where the model has no moving part left to keep: Keep existing physics bones is switched off, and the model is prepared. */
  async function prepareWithoutParts(){if(!analysis)return;const value=analysis;invalidate();setPartsAdded([]);const version=generation.current;await operate(m('Your model could not be prepared'),async()=>{const current=withOptions(project,detectedChoices(value,options).options);updateRef.current(current);await prepareWith(value,version,current);},true);}
  /** The earlier-version card's Prepare again: prepares with the current choices in one operation, after reopening
   * the last preparation when no review is open (the review then shows a question or a failure). */
  async function prepareAgain(){if(analysis){await prepareModel();return;}const turn=heldFile||heldTurn?await ownFileAgain():rotation;if(!turn)return;const version=++generation.current;setSkeletonAsk(false);await operate(m('Your model could not be prepared'),async()=>{const value=await reopen(version);if(value==='other')await readAndPrepare(version,turn,project.preparation_source);else if(value)await prepareWith(value,version);},true);}
  /** Choose another model file from the no-skeleton stop: it is checked and prepared automatically, as from step 1. */
  async function chooseAnother(){const dialog=sourceDialog();await operate(m('Could not choose the source model'),async()=>{const path=await openFor('model-source',dialog);if(typeof path==='string'){sourceChanged(path);setAutoSource(path);}});}
  /** Re-detect body mapping (`resetRoles`) or Refresh suggestions using my roles (the roles stay). */
  /** Fit & review → Face in the game: the choices, then the joint matches again with the user's roles
   * (the face's own matches taken out first, so a part switched off goes back to the head). */
  async function changeFace(values:Partial<PreparationOptions>){if(!analysis)return;
    // Values the conversion does not read (the times of the blink) match no joint.
    if(conversionKeyOf({...project,preparation_options:asOptions({...options,...values})} as Project,analysis)===madeFrom){changeOptions({...values,reviewed:false});return;}
    invalidate();const version=++generation.current;const chosen={...withoutFace(options),...values,reviewed:false};
    await choosing(m('Automatic mapping did not complete'),async()=>{const reply=await api.preparationSuggest(analysis,chosen);if(version===generation.current)acceptSuggestions(analysis,reply,chosen,project,true);});}
  async function suggestions(resetRoles=true){if(!analysis)return;const version=++generation.current;await choosing(m('Automatic mapping did not complete'),async()=>{const value=await api.preparationSuggest(analysis,resetRoles?{...options,source_roles:{},target_roles:{}}:options);if(version===generation.current)acceptSuggestions(analysis,value,options,project,!resetRoles);});}
  async function review(){await checkAgain(project);}
  /** The one-click fix next to a check result, then the check again. */
  async function fixIssue(kind:IssueKind){if(!analysis)return;invalidate();const version=generation.current;await choosing(m('Preparation review did not complete'),async()=>{
    let value=analysis,current=project;
    // Stale body-following matches and arm twins on another joint: the suggestions again, with the user's roles.
    if(kind==='stale_following'||kind==='arm_twins'){const reply=await api.preparationSuggest(value,options);if(version!==generation.current)return;({analysis:value,project:current}=acceptSuggestions(value,reply,options,current,true));}
    else{current=withOptions(project,detectedChoices(value,options).options);setPartsAdded([]);write(current);}
    const checked=await api.preparationReview(current,value,current.preparation_options as PreparationOptions);
    if(version===generation.current){setIssues(checked);setReviewKey(keyOf(current,value));}
  });}
  async function savePreset(){if(!analysis||!reviewed)return;const version=generation.current;await operate(m('Mapping preset could not be saved'),async()=>{await api.preparationSaveMappingPreset(analysis,options);if(version===generation.current)setSavedPreset(key);});}
  async function convert(correction=false){if(!analysis)return;const version=generation.current,held=lastConversion.current;
    // Where the files of the check on the page may be gone (`passedOver`), the shown model's own check is sent: those of a model in use stay.
    const from=correction&&passedOver.current&&held&&held.result===result?held.analysis:analysis;
    await operate(m('Model conversion did not complete'),async()=>{const checked=correction?await api.preparationReview(project,from,options,true):await api.preparationReview(project,from,options);if(version!==generation.current)return;setIssues(checked);setReviewKey(key);if(checked.length)return;const confirmed={...withCheckedTurn(options),reviewed:true,...(Object.keys(options.mapping_anchors??{}).length?{follow_motion_reviewed:true}:{})};const correctionBlend=result?.blend,conversionProject={...(correction&&result?{...project,preparation_blend:result.blend,preparation_report:result.report}:project),preparation_options:asOptions(confirmed)} as Project;setResult(null);setPreparedPreview(null);const value=await api.preparationConvert(conversionProject,from,confirmed,correction,correction?correctionBlend:undefined);if(version===generation.current){setResult(value);const made={result:value,turns:from===held?.analysis?held.turns:turnsNow(from)};holdConversion(conversionKeyOf(project,from,made),from,made,checked,key);}},true);}
  async function accept(){if(result)await operate(m('Prepared model could not be accepted'),async()=>{const accepted=await api.preparationAccept({...project,preparation_options:asOptions(withCheckedTurn(options))},result);takeAccepted(accepted);setConvertedKey(keyOf(accepted,analysis));const made={result,turns:lastConversion.current?.turns??(analysis?turnsNow(analysis):[])};if(analysis)holdConversion(conversionKeyOf(accepted,analysis,made),analysis,made,lastConversion.current?.issues??issues,lastConversion.current?.reviewKey??reviewKey);},true);}
  /** Moving parts → Add now: what Check for problems and Prepare model add to a reopened preparation. */
  function addFoundParts(){if(!analysis)return;const {options:next,added}=foundSince(analysis,options);if(!added.length)return;changeOptions(next);setPartsAdded(added);}
  /** Before the saved preparation is opened: another file chosen here, or a turn typed for one, is given up for it, which is asked
   * first. The turn to check the project's file with; null where the choice stays. */
  async function ownFileAgain():Promise<Vec3|null>{
    if(discardHeld&&!await discardHeld())return null;
    typedTurn.current=null;pickedFile.current='';setFoundTurn([0,0,0]);showProjectFile();
    return ownTurn??recordedTurn??[0,0,0];
  }
  async function resume(){const turn=heldFile||heldTurn?await ownFileAgain():rotation;if(!turn)return;const version=++generation.current;setSkeletonAsk(false);await choosing(m('Saved preparation could not be resumed'),async()=>{if(await reopen(version)==='other')await runInspect(version,turn,project.preparation_source,project,true);},true);}
  /** The project's own model file on the page, not checked yet. */
  function showProjectFile(){const file=project.preparation_source;if(file===source)return;setSource(file);setPreview(null);}
  const madeBy=(value:ResumedPreparation):Made=>({result:value.result,turns:turnsOf(value)});
  /** The key of the choices that a saved preparation was made with. */
  const keyAsMade=(value:ResumedPreparation)=>conversionKeyOf(value.made_with?projectAsMade(project,value.made_with):project,value.analysis,madeBy(value));
  /** Reopens the last preparation (inside an operation); its analysis, or undefined when superseded. The saved result is
   * remembered for the choices it was made with (`made_with`), so the page tells a changed choice, and one brought back, as
   * it does after a conversion. 'other': it was made of another model file than the project's, whose check is then not shown. */
  async function reopen(version:number):Promise<PreparationAnalysis|'other'|undefined>{
    const value=await api.preparationResume(project);if(version!==generation.current)return undefined;setCheckGone(null);
    const made=value.made_with,now=conversionKeyOf(project,value.analysis,madeBy(value)),keys=[keyAsMade(value)];
    const moved=Boolean(made)&&!isFileOf(project.preparation_source,value.analysis);
    let other=false,same=false,unread=false;
    if(moved||keys[0]!==now){
      // Another path can be the same model, and other values can prepare the same: the saved-model check knows both.
      const check=await Promise.resolve().then(()=>api.preparationHandoffCheck(project)).catch(()=>null);if(version!==generation.current)return undefined;
      // Files left unread prove neither: the model stays in use, and its keys do not name these choices.
      same=check?.state==='passes';unread=check?.state==='unread';if(same)keys.push(now);else other=moved&&!unread;
    }
    if(other){if(value.result)holdConversion(keys,value.analysis,madeBy(value),null,'');showProjectFile();return 'other';}
    setInspections(n=>n+1);setPartsAdded([]);setSource(moved?project.preparation_source:userFileOf(value.analysis));typedTurn.current=null;pickedFile.current='';setFoundTurn(askedTurnOf(value));setAnalysis(value.analysis);passedOver.current=false;heldCheck.current=heldOf(value,project,same||unread);setAutoTried('');setMappingPreview(null);setPreparedPreview(null);setResult(value.result);setIssues(null);
    if(value.result)holdConversion(keys,value.analysis,madeBy(value),null,'',now);
    return value.analysis;
  }
  async function previewPrepared(auto=false){if(!result)return false;const version=generation.current;let started=false;await operate(m('Prepared model preview did not complete'),async()=>{started=true;const value=decodePreview(await api.preview(result.dmx));if(version===generation.current)setPreparedPreview(value);},true,true,auto);return started;}
  // The buttons' loads (the panels take a plain promise).
  const showSource=async(mapping=false)=>{await loadPreview(mapping);},showPrepared=async()=>{await previewPrepared();};
  const labels=analysis?.suggestions.assistance?.labels??{};
  const entries=useMemo(()=>{
    const assist=new Map((analysis?.suggestions.assistance?.entries??[]).map(e=>[e.source,e]));
    // A bone the suggestions left out: its group stays English (it is a filter value); its reason is only shown.
    return (analysis?.analysis.weighted_bones??[]).map(name=>assist.get(name)??{source:name,target:null,group:'Other bones',label:name,reason:t('Choose and review a target bone.'),automatic:false} as MappingEntry);
  },[analysis,language]);// eslint-disable-line react-hooks/exhaustive-deps
  const physics=physicsGroups(analysis?.analysis.bones??[],analysis?.analysis.weighted_bones??[],options),kept=keptPhysicsBones(physics,options);
  const bodyEntries=entries.filter(e=>!kept.has(e.source));
  const unmapped=bodyEntries.filter(e=>!options.mapping?.[e.source]).length,groups=[...new Set(entries.map(e=>e.group))].sort();
  const followingCount=Object.keys(options.mapping_anchors??{}).filter(n=>!kept.has(n)).length;
  const proposed=bodyEntries.filter(e=>e.follow&&!options.mapping?.[e.source]);
  const rolesChanged=Boolean(analysis)&&rolesDiffer(options,analysis!.suggestions);
  const staleMatches=issues?.find(issue=>issue.kind==='stale_following')?.bones?.length??0;
  const armTwins=issues?.find(issue=>issue.kind==='arm_twins')?.bones?.length??0;
  const roleProblems=[...(analysis?.suggestions.source?.errors??[]).map(error=>t('Source: {error}',{error})),...(analysis?.suggestions.target.errors??[]).map(error=>t('Hero: {error}',{error}))];
  const allFollowing=rolesChanged?[]:pendingFollowing(options,bodyEntries);
  const pelvisFollowing=!rolesChanged&&options.target_roles?.pelvis?pendingFollowing(options,bodyEntries,options.target_roles.pelvis):[];
  const offsetUpgrades=bodyEntries.filter(e=>e.follow?.automatic&&options.mapping?.[e.source]===e.follow.target&&!options.mapping_anchors?.[e.source]);
  const proposalGroups=[...new Set(proposed.map(e=>e.follow!.group))].sort();
  const visible=entries.filter(e=>(filter==='all'||(filter==='following'?!kept.has(e.source)&&Boolean(options.mapping_anchors?.[e.source]):!kept.has(e.source)&&!options.mapping?.[e.source]))&&(group==='all'||e.group===group)&&entryMatchesSearch(e,options.mapping?.[e.source],search));
  const pageCount=Math.max(1,Math.ceil(visible.length/30)),currentPage=Math.min(page,pageCount-1),warnings=roleWarnings(options);
  const boneLabel=(name:string)=>labels[name]?`${name} — ${boneLabelText(labels[name])}`:name;
  // Simple and Expert both open on the place that needs a choice, else Fit & review.
  const [panel,setPanel]=useState<PrepPanel|null>(null);
  const [matchesOpen,setMatchesOpen]=useState(false),[view,setView]=useState<'model'|'joints'|'result'>('joints');
  const [roleGroup,setRoleGroup]=useState('all');
  const weaponOnly=project.model_input_mode==='weapon',weaponTab=weaponOnly||(analysis?.analysis.weapons?.length??0)>0||(Boolean(analysis)&&project.model_input_mode!=='prepared');
  // Joint and bone matching tabs: always in Expert, otherwise only when something needs a choice.
  const needsMatches=unmapped>0||warnings.length>0||roleProblems.length>0;
  const showMatches=expert||needsMatches||matchesOpen;
  const hiddenPanels:PrepPanel[]=showMatches?[]:['roles','mapping'];
  // The Shape keys tab: only for a model with shape keys; it opens by itself while its choice is needed.
  const morphs=analysis?.analysis.morphs?.length??0,shapeCard=shapeCardOf(project,options),shapeNeeded=morphs>0&&!shapeCard;
  const wanted:PrepPanel=panel??(needsMatches?(unmapped>0&&project.model_input_mode==='rigged_humanoid'?'mapping':'roles'):shapeNeeded?'shapes':'review');
  const chosen:PrepPanel=hiddenPanels.includes(wanted)||(wanted==='shapes'&&!morphs)?'review':wanted;
  const activePanel:PrepPanel=weaponOnly?(chosen==='review'||chosen==='shapes'?chosen:'weapon'):project.model_input_mode!=='rigged_humanoid'&&(chosen==='physics'||chosen==='mapping')?'roles':chosen==='weapon'&&!weaponTab?'roles':chosen;
  const shownRoles=ROLES.filter(role=>roleGroup==='all'||roleRegion(role)===roleGroup);
  // Only shown: the game's name of the hero in the interface language.
  const hero=shownHero(project.hero_name)||basename(project.original_model).replace(/\.vmdl(_c)?$/,'');
  function jump(id:string){document.getElementById(id)?.scrollIntoView?.({block:'start',behavior:window.matchMedia?.('(prefers-reduced-motion: reduce)').matches?'auto':'smooth'});}
  function showPanel(next:PrepPanel){setPanel(next);}
  // The results of a check just made; those that come back with the last conversion leave the page where it is.
  useEffect(()=>{const results=issues&&issues!==broughtBack.current?document.getElementById('prep-check-results'):null;if(results)bringClear(results);},[issues]);
  // Choices that need a new inspection re-run it automatically: a changed gun file at once,
  // Scene objects after a short pause (several boxes are often changed together).
  const noGun=Boolean(analysis)&&gunLeftIn!==''&&modelOf(analysis!)===gunLeftIn&&holdsNoGun(analysis!,project);
  const inspectedGun=analysis?.weapon_file?.selection.source??'';
  const choices=choicesOfCheck(options);
  const reinspectReason=busy?'':newForCheck(options);
  // What a check was already started for by itself: when that check failed nothing runs any more, so nothing is said to be loading.
  const [autoTried,setAutoTried]=useState(''),attempt=reinspectReason+choices,said=checking||(autoTried!==attempt?reinspectReason:'');
  useEffect(()=>{
    if(!reinspectReason)return;
    if(autoTried===attempt)return;
    const timer=window.setTimeout(()=>{setAutoTried(attempt);void inspect(false,true,true);},reinspectReason==='choices'?1200:200);
    return ()=>window.clearTimeout(timer);
  },[reinspectReason,choices]);// eslint-disable-line react-hooks/exhaustive-deps
  // Load 3D previews automatically: after a check the shown view loads by itself, once per
  // inspection (Your model, Joint check) or conversion (Result), never while a re-check waits.
  // Leaving the page stops a load still running (Blender may be preparing the source).
  const autoKey=!analysis||reinspectReason||autoSource!==null?null
    :view==='model'?(!preview&&source?`model:${inspections}:${source}`:null)
    :view==='joints'?(!mappingPreview?`joints:${inspections}`:null)
    :result&&!preparedPreview?`result:${idOf(result)}`:null;
  useAutoLoad({on:autoPreviews&&active,key:autoKey,busy,cancelOnLeave:true,load:()=>view==='model'?loadPreview(false,true):view==='joints'?loadPreview(true,true):previewPrepared(true)});
  const prepared=project.preparation_report&&project.dmx;
  // Model fitting -> Leg joints (Preserve source proportions only). Choices that put the
  // legs on the hero's joints take only the floor ways that keep them there (`floorFor`).
  const preserving=options.fit_mode==='preserve_proportions',legJoints=options.fit_leg_joints??'pelvis';
  const legsOnJoints=preserving&&LEGS_ON_HERO_JOINTS.includes(legJoints);
  // A way never chosen is the default: Shorten the shins with the legs on the hero's joints where the model's own
  // ankles can be added, Line up the ankles elsewhere (`floorDefault`; the conversion resolves it the same way).
  const ownAnkles=ownAnklesFor(project),floorDefaultWay=floorDefault(legsOnJoints,ownAnkles),floor=options.fit_floor??floorDefaultWay;
  const {choices:floorChoices,conflict:floorConflict}=floorFor(legsOnJoints,floor);
  const [floorReset,setFloorReset]=useState(false);
  function changeLegJoints(value:string):Project{
    const fit_leg_joints=value as NonNullable<PreparationOptions['fit_leg_joints']>;
    // A chosen floor way the new choice cannot use (shortened or lengthened legs and a lift would leave
    // the hero's joints again; shortened shins need them) is taken out visibly: the default is used then.
    const reset=options.fit_floor!==undefined&&floorFor(preserving&&LEGS_ON_HERO_JOINTS.includes(fit_leg_joints),options.fit_floor).conflict;
    setFloorReset(reset);
    return changeOptions({fit_leg_joints,...(reset?{fit_floor:undefined}:{}),reviewed:false});
  }
  // The last conversion while only the gun was moved, turned or resized since: its card and measured lines stay, and say so.
  // They stay too in the render that finds the gun back in its place, before the effect above brings the conversion back.
  const heldNow=lastConversion.current,beforeGunMoves=!result&&heldNow&&sameInspection(heldNow.analysis,analysis)&&(!heldNow.keys.includes(madeFrom)||shownKey.current!==madeFrom)&&besideGunMovesOf(heldNow.keys,madeFrom)?heldNow.result:null;
  // Rigid gun skinning on a gun that follows one bone by itself: the prepared model is the same, so it stays in use.
  const automatic=withAutomaticSkin(options),onlySkin=Boolean(automatic&&analysis&&!result&&heldNow&&heldNow.result.dmx===project.dmx&&sameInspection(heldNow.analysis,analysis)&&!heldNow.keys.includes(madeFrom)&&heldNow.keys.includes(conversionKeyOf(withOptions(project,automatic),analysis)));
  useEffect(()=>{
    if(!onlySkin||busy||!heldNow)return;
    let live=true;
    void Promise.resolve().then(()=>api.preparationHandoffCheck(project)).then(check=>{if(live&&(check?.state==='passes'||check?.state==='unread')&&lastConversion.current===heldNow){if(check.state==='passes')heldNow.keys.push(madeFrom);shownKey.current=madeFrom;showAgain(heldNow,key);}},()=>undefined);
    return ()=>{live=false;};
  },[onlySkin,madeFrom,busy]);// eslint-disable-line react-hooks/exhaustive-deps
  const shownResult=result??beforeGunMoves;
  const legMeasured=preserving&&shownResult?legFitLine(shownResult.leg_fit):null;
  const leftOut=shownResult?sizeNotes(shownResult,options,hero):[];
  const usedResult=Boolean(result)&&project.dmx===result?.dmx;
  // The model in use cannot be used as it is (made with other choices, a missing file, another hero): the card before the
  // preparation is opened, the bar and Prepared output say so from this one answer (opening the preparation does not ask again).
  // Over an open preparation it is asked too where the earlier-version card would call the model fine as it is.
  const earlierMade=Boolean(project.dmx&&prepared&&earlier&&earlierLines(earlier).length>0);
  const asked=active&&(analysis?usedResult||earlierMade:Boolean(project.dmx))?project:null,answer=useHandoffAnswer(asked,busy);
  const told=!answer.waiting&&!ownTurn&&answer.check&&answer.check.state!=='nothing'?turnOf({source_rotation:answer.check.asked_turn}):undefined,toldKey=JSON.stringify(told);
  useEffect(()=>{if(told)setAskedTurn({report:project.preparation_report,file:project.preparation_source,turn:told});},[toldKey,project.preparation_report,project.preparation_source]);// eslint-disable-line react-hooks/exhaustive-deps
  const refused=usePreparedRefusal(asked,source,answer),refusal=!analysis||usedResult?refused:null;
  // The user's own model file has other content than the model in use was prepared from. Nothing is said while another file is chosen.
  const changed=(!analysis||usedResult)&&isProjectFile(source)?ownChanges(answer.check):null,changedFile=changed?.file??null;
  const unread=(!analysis||usedResult)&&isProjectFile(source)&&answer.check?.state==='unread'?answer.check:null;
  const fileNotice=!analysis&&(changed||unread)?<>{changed&&<ModelFileChanged changed={changed} busy={busy} check={()=>inspect()}/>}{unread&&<UnreadFiles unread={unread}/>}</>:null;
  // Knees the last conversion left far from the hero's: Fit & review suggests Leg joints "joints" (nothing changes by itself).
  const kneesAway=preserving&&usedResult?kneeSuggestion(analysis,project,options,result?.leg_fit):null;
  // The gun file's field and the Gun box say that the file is gone, whatever the model in use says.
  useGoneFiles([active?options.weapon_source:'']);
  // The frame: top-bar menus, the open Fit & review group, the tab strip with a status word each.
  const menus=useStudioBarMenus<PrepMenu>('prep');
  const [fitGroup,setFitGroup]=useState<FitGroup|null>(null);
  function openIssue(tab:string){if(/fitting/i.test(tab))setFitGroup('proportions');}
  // Opening the Shape keys tab shows Your model, the view that follows its sliders (the view stays a
  // choice: Joint check and Result can be chosen there and say what they show).
  useEffect(()=>{if(activePanel==='shapes')setView('model');},[activePanel]);
  // The buttons outside the tabs that show something in the 3D view (your model, the result): the Gun tab shows its own view in place of this one, so it gives
  // way to Fit & review. It stays mounted with everything it holds.
  const showView:typeof setView=next=>{if(analysis&&activePanel==='weapon')setPanel('review');setView(next);};
  // A tab the page opened by itself (no tab chosen yet: Shape keys while its choice is needed) stays
  // open once shown: choosing there settles the need, and the page must not then move on to Fit & review.
  useEffect(()=>{if(panel===null&&activePanel==='shapes')setPanel('shapes');},[panel,activePanel]);
  const [shapeFrame,setShapeFrame]=useState<'face'|'whole'>('face');
  // A pelvis bone far from the hip joints: the check results suggest Leg joints "joints" (nothing changes by itself).
  const pelvisShare=pelvisSuggestion(analysis,project,options);
  // A hero with short legs while the model keeps its own arms: the same suggestion, its own reason.
  const shortLegs=shortLegsSuggestion(analysis,project,options);
  // Chosen from the check results: the check runs again with the new choice, so an item still to fix stays listed.
  function chooseLegJoints(){const changed=changeLegJoints('joints');setPanel('review');setFitGroup('legs');jump('prep-review-workspace');void checkAgain(changed);}
  async function checkAgain(current:Project){if(!analysis)return;const version=generation.current;await choosing(m('Preparation review did not complete'),async()=>{const fresh=await consistentChoices(analysis,current,version);if(!fresh)return;const checked=await api.preparationReview(fresh.project,fresh.analysis,fresh.project.preparation_options as PreparationOptions);if(version===generation.current){setIssues(checked);setReviewKey(keyOf(fresh.project,fresh.analysis));}});}
  // A project that still uses the breast bones the app added, on a model with its own (Chest_L / Chest_R): the check
  // results suggest switching; nothing changes by itself. The switch is one write (one undo step); the next check or
  // Prepare model inspects the source again without adding bones (`consistentChoices`).
  const ownBreasts=analysis&&project.model_input_mode==='rigged_humanoid'?ownBreastsSuggestion(analysis.analysis.bones,analysis.analysis.weighted_bones,options):[];
  function chooseOwnBreasts(){if(!ownBreasts.length)return;const next=switchToOwnBreasts(project,ownBreasts);invalidate(true);update(withOptions(next,next.preparation_options as PreparationOptions));}
  const rigged=project.model_input_mode==='rigged_humanoid';
  const offered:PrepPanel[]=(['weapon','shapes','physics','review','roles','mapping'] as PrepPanel[]).filter(id=>!hiddenPanels.includes(id)&&(id!=='shapes'||morphs>0)&&(weaponOnly?id==='weapon'||id==='shapes'||id==='review':(rigged||(id!=='physics'&&id!=='mapping'))&&(id!=='weapon'||weaponTab)));
  const toFix=(id:PrepPanel)=>issues&&reviewKey===key?issues.filter(issue=>issueSection(issue.tab)===id).length:0;
  const missingGroups=analysis&&options.preserve_physics_bones?undetectedRoots(physics,options,heldBreastRoots(analysis.analysis.bones,analysis.analysis.weighted_bones,options)).length:0;
  const keptRoots=Array.isArray(options.physics_roots)?options.physics_roots.length:0;
  const word=(status:string,tone:StudioTone)=>({status,tone});
  const fixWord=(id:PrepPanel)=>{const n=toFix(id);return n?word(tp(n,{other:'{count} to fix'}),'attention'):null;};
  const tabWords:Record<PrepPanel,{status:string;tone:StudioTone}>={
    roles:fixWord('roles')??(roleProblems.length||warnings.length?word(t('Needs your choice'),'attention'):rolesChanged?word(t('changed'),'changed'):word('✓','ok')),
    physics:fixWord('physics')??(missingGroups?word(t('Needs your choice'),'attention'):options.preserve_physics_bones&&keptRoots?word(tp(keptRoots,{other:'{count} kept'}),'ok'):physics.length?word(t('Off'),'quiet'):word(t('None found'),'quiet')),
    mapping:fixWord('mapping')??(unmapped?word(tp(unmapped,{other:'{count} to match'}),'attention'):(staleMatches||armTwins)?word(tp(staleMatches+armTwins,{other:'{count} to refresh'}),'attention'):rolesChanged?word(t('refresh'),'changed'):word('✓','ok')),
    weapon:fixWord('weapon')??(isFileGone(options.weapon_source)?word(t(FILE_GONE),'attention'):gunUnusable(options.weapon_source,source)?word(tc('gun file','Cannot be used'),'attention'):noGun?word(t('None found'),'quiet'):word('✓','ok')),
    shapes:fixWord('shapes')??word(shapeTabWord(shapeCard),shapeNeeded?'attention':'ok'),
    review:fixWord('review')??(floorConflict?word(t('Needs your choice'),'attention'):word('✓','ok')),
  };
  // The line under a box's name: its state word, or where the word is only a tick, what is in place.
  const foundRoles=ROLES.filter(role=>options.source_roles?.[role]).length;
  const doneLines:Record<PrepPanel,string>={
    roles:rigged?t('{found} of {count} found',{found:foundRoles,count:ROLES.length}):t('Ready'),
    mapping:tp(bodyEntries.length-unmapped,{other:'{count} matched'},{count:(bodyEntries.length-unmapped).toLocaleString()}),
    weapon:t('Ready'),shapes:t('Ready'),physics:t('Ready'),
    review:weaponOnly?t('Ready'):options.fit_mode==='preserve_proportions'?t('Preserve source proportions'):t('Match hero proportions'),
  };
  const tabs:PrepPlace[]=offered.map(id=>({id,label:t(TAB_NAMES[id]),...tabWords[id],...(tabWords[id].status==='✓'?{value:doneLines[id]}:{})}));
  // English here; the top bar translates it where it is drawn.
  const attention=analysis?.analysis.missing_skeleton?m('No skeleton'):roleProblems.length?m('Needs your choice'):null;
  const notesShown=expert||showMatches;
  // Labels on the character and the lit bone for the open tab (shown only once the Joint check
  // view is loaded; nothing is loaded for them). Body roles labels the chosen region's joints and
  // always the selected one, hiding what would overlap; Joint matches labels the selected bone;
  // Moving parts one label per kept group. A click selects the joint or finds the row.
  const [markedGroup,setMarkedGroup]=useState('');
  const reveal=(id:string)=>document.getElementById(id)?.scrollIntoView?.({block:'nearest',behavior:window.matchMedia?.('(prefers-reduced-motion: reduce)').matches?'auto':'smooth'});
  const sourceOf=(role:Role)=>options.source_roles?.[role];
  const labelRoles=[...new Set<Role>([...shownRoles,selectedRole])].filter(role=>Boolean(sourceOf(role)));
  const keptGroups=options.preserve_physics_bones?physics.filter(g=>keptRoots&&(options.physics_roots as string[]).includes(g.root)):[];
  const viewLabels:ModelLabelSet|undefined=activePanel==='roles'?{label:t('Body joints on the model'),crowd:'hide',items:labelRoles.map(role=>({id:role,text:roleLabel(role),active:role===selectedRole,bones:[sourceOf(role)!]})),select:id=>{selectRole(id as Role);reveal(roleRowId(id as Role));}}
    :activePanel==='mapping'&&selectedBone?{label:t('Selected bone on the model'),items:[{id:selectedBone,text:selectedBone,detail:t('selected'),active:true,bones:[selectedBone]}],select:id=>reveal(matchRowId(id))}
    :activePanel==='physics'&&keptGroups.length?{label:t('Kept moving parts on the model'),crowd:'hide',items:keptGroups.map(g=>({id:g.root,text:g.root,detail:tpc('model label',g.source_bones.length,{other:'{count} bones'}),active:g.root===markedGroup,bones:g.source_bones})),select:id=>{setMarkedGroup(id);reveal(groupRowId(id));}}
    :undefined;
  const litRole=sourceOf(selectedRole);
  const lit:LitBone|null|undefined=activePanel==='roles'?(litRole?{bone:litRole,name:roleLabel(selectedRole)}:null):activePanel==='mapping'?(selectedBone?{bone:selectedBone,name:selectedBone}:null):undefined;
  const labelHint=activePanel==='roles'?t('click a label to select that joint'):activePanel==='physics'?t('click a label to find it in the list'):undefined;
  const sourceFields=<SourceFields turnHeld={Boolean(heldTurn)} analysis={analysis} source={source} busy={busy} sourceChanged={sourceChanged} browse={browse} options={options} operate={operate} changeOptions={changeOptions} rotation={rotation} turnModel={turnModel} project={project} setPanel={setPanel} expert={expert} inspect={inspect} setView={showView} loadPreview={showSource}/>;
  const menuContent={
    model:sourceFields,
    mode:analysis&&notesShown?<ModePanel project={project} busy={busy} invalidate={invalidate} update={update} options={options}/>:undefined,
    scene:analysis?.analysis.scene?<SceneObjects bare asideAlone={asideAlone} receipt={analysis.analysis.scene} choices={options.scene??{}} change={scene=>changeOptions({scene})} busy={busy} reinspect={()=>void inspect()}/>:undefined,
    notes:analysis?<NotesPanel details={notesShown} busy={busy} suggestions={suggestions} unmapped={unmapped} analysis={analysis} prepared={Boolean(result)}/>:null,
  };
  return <div className="prep-workspace">
    <header className="prep-heading"><div><span className="prep-eyebrow">{t('STEP {step} OF {count}',{step:2,count:6})}</span><h1>{t('Prepare model')}<span className="prep-hero-chip">{hero}</span></h1><p>{hero?t("Your model is fitted to {hero}'s skeleton so it moves with the hero's animations. Most models are ready in one click.",{hero}):t("Your model is fitted to the hero's skeleton so it moves with the hero's animations. Most models are ready in one click.")}</p></div><div className="prep-heading-end">{/* The file card (in the head beside Explanations): the model file, its counts, Reopen the last preparation and the four menus; their panels open under the head. */}<div className="prep-head-card"><PrepTopBar source={source} analysis={analysis} unmapped={unmapped} mode={project.model_input_mode} attention={attention} notesShown={notesShown} content={menuContent} menus={menus} sceneChoices={options.scene??{}} part="bar" extra={<button className="prep-secondary prep-reopen" disabled={busy||!project.preparation_report} onClick={()=>void resume()}><PrepIcon name="refresh" size={15}/>{t('Reopen the last preparation')}</button>}/></div><Explanations/></div></header>
    {checkGone&&<CheckMissingNotice gone={checkGone} busy={busy} check={()=>{setPanel(null);void inspect();}}/>}
    {earlierMade&&earlier&&!refused?<section className="prep-card prep-done prep-earlier" role="status" aria-label={t(EARLIER_VERSION.title)}><PrepIcon name="info"/><div><strong>{t(EARLIER_VERSION.title)}</strong> <span className="prep-badge prep-earlier-badge">{t(EARLIER_VERSION.badge)}</span><p className="hint">{t(EARLIER_VERSION.intro,{file:basename(project.dmx)})}</p><ul className="prep-earlier-lines">{earlierLines(earlier).map(line=><li key={line}>{t(line,earlierValues(earlier))}</li>)}</ul><p className="hint">{t(EARLIER_VERSION.outro)}</p>{fileNotice}</div><div className="row"><button className="prep-primary" disabled={busy} onClick={()=>void prepareAgain()}>{t(EARLIER_VERSION.prepare)}</button>{next&&<button className="prep-secondary" disabled={busy} onClick={()=>next()}>{t('Continue to Appearance & weapons')}<PrepIcon name="arrow" size={18}/></button>}<button className="tertiary" disabled={busy} onClick={()=>keepEarlier?.()}>{t(EARLIER_VERSION.keep)}</button></div></section>
    :!analysis&&refusal?<section className="prep-card prep-done prep-done-changed" role="status"><PrepIcon name="info"/><div><strong>{t(refusal.title)}</strong>{earlierMade&&<> <span className="prep-badge prep-earlier-badge">{t(EARLIER_VERSION.badge)}</span></>}<p className="hint">{refusal.text(t,earlierMade)}</p></div><div className="row"><button className="prep-primary" disabled={busy} onClick={()=>resolveRefusal(refusal.action)}>{refusal.action==='choices'?t('Change the preparation'):t(RESOLVE_NAMES[refusal.action])}<PrepIcon name="arrow" size={18}/></button>{refusal.action==='prepare'&&<button className="prep-secondary" disabled={busy} onClick={()=>void resume()}>{t('Change the preparation')}</button>}{refusal.action==='read'&&<button className="prep-secondary" disabled={busy} onClick={()=>void inspect()}>{t(BUTTON_NAMES.loadAndCheck)}</button>}{refusal.place&&openPlace&&<button className="prep-secondary" onClick={()=>openPlace(refusal.place!,refusal.prop)}>{t(PLACE_NAMES[refusal.place])}</button>}</div></section>
    :!analysis&&project.dmx&&<section className="prep-card prep-done" role="status"><PrepIcon name="check"/><div><strong>{prepared?t('Your model is prepared.'):t('Your model is already game-ready (DMX), so it does not need preparing.')}</strong><p className="hint">{prepared?t('{file} is in use. Prepare again only to change the fit, the gun or the moving parts.',{file:basename(project.dmx)}):t('You can go straight to Appearance & weapons.')}</p>{fileNotice}</div><div className="row">{next&&<button className="prep-primary" disabled={busy} onClick={()=>next()}>{t('Continue to Appearance & weapons')}<PrepIcon name="arrow" size={18}/></button>}{prepared&&<button className="prep-secondary" disabled={busy} onClick={()=>void resume()}>{t('Change the preparation')}</button>}</div></section>}
    <StudioFrame label={t('Prepare model')} className="prep-studio">
      <PrepTopBar source={source} analysis={analysis} unmapped={unmapped} mode={project.model_input_mode} attention={attention} notesShown={notesShown} content={menuContent} menus={menus} sceneChoices={options.scene??{}} part="panel"/>
      {preview&&copyShown&&(!analysis||(view==='model'&&copyRead?.copy!==analysis.source))&&<CopyReadNotice file={copyShown} shown/>}
      {preview&&!analysis&&<SourcePreview preview={preview} setPreview={setPreview}/>}
      {said&&<p className="prep-reinspect" role="status">{said==='gun'?t('Loading the gun file…'):said==='no-gun'?t('Checking your model again without the gun file…'):t('Checking your model again with the new Scene objects choices…')}</p>}
      {analysis&&<>
        <FoundNotices analysis={analysis} unmapped={unmapped} choice={skeletonAsk?{busy,proceed:()=>void prepareModel(),another:()=>void chooseAnother()}:undefined}/>
        {copyRead&&copyRead.copy===analysis.source&&<CopyReadNotice file={copyRead.missing}/>}
        {noGun&&<NoGunNotice open={()=>{setPanel('weapon');jump('prep-review-workspace');}}/>}
        <div id="prep-review-workspace" className="prep-review-workspace">
          <PrepPlaces label={t('Preparation review sections')} places={tabs} active={activePanel} onSelect={showPanel}
            found={!showMatches&&!weaponOnly?<><p className={analysis.analysis.missing_skeleton?'prep-matched prep-matched-warn':'prep-matched'} role="status"><PrepIcon name={analysis.analysis.missing_skeleton?'info':'check'} size={16}/>{analysis.analysis.missing_skeleton?t('No bones to match: this file has no skeleton.'):tp(bodyEntries.length,{other:'All {count} bones matched to {hero}.'},{count:bodyEntries.length.toLocaleString(),hero})}</p><button className="prep-place-edit" disabled={busy} onClick={()=>{setMatchesOpen(true);setPanel('roles');}}>{t('Edit matches')}</button></>:undefined}/>
          <div className="prep-studio-grid">
            <div className="prep-studio-view"><ViewColumn view={view} setView={setView} result={result} preparedPreview={preparedPreview} previewPrepared={showPrepared} mappingPreview={mappingPreview} analysis={analysis} options={options} selectedRole={selectedRole} selectRole={selectRole} selectedBone={selectedBone} busy={busy} loadPreview={showSource} preview={preview} source={source} project={project} rotation={rotation} labels={viewLabels} lit={lit} labelHint={labelHint} roleLine={activePanel!=='mapping'} shapes={activePanel==='shapes'?{card:shapeCard,weights:expressionOf(project)??{},frame:shapeFrame,setFrame:setShapeFrame,head:options.source_roles?.head}:undefined}/></div>
            <div className="prep-studio-panels">
              <StudioTabPanel base="prep" id="roles" active={activePanel==='roles'} className="prep-panel">
                <RolesPanel warnings={warnings} roleGroup={roleGroup} setRoleGroup={setRoleGroup} shownRoles={shownRoles} selectedRole={selectedRole} selectRole={selectRole} project={project} options={options} busy={busy} changeOptions={changeOptions} setRole={setRole} analysis={analysis} boneLabel={boneLabel}/>
              </StudioTabPanel>
              {rigged&&<StudioTabPanel base="prep" id="physics" active={activePanel==='physics'} className="prep-panel"><MovingPartsPanel partsAdded={partsAdded} barPrepares={!result||Boolean(refusal&&!refusesPrepare(refusal.action))} addFound={addFoundParts} motionRoots={motionRoots} physics={physics} analysis={analysis} options={options} changeOptions={changeOptions} busy={busy} inspect={inspect} marked={markedGroup}/></StudioTabPanel>}
              {rigged&&<StudioTabPanel base="prep" id="mapping" active={activePanel==='mapping'} className="prep-panel">
                <MappingPanel staleMatches={staleMatches} armTwins={armTwins} unmapped={unmapped} busy={busy} pelvisFollowing={pelvisFollowing} changeOptions={changeOptions} options={options} allFollowing={allFollowing} rolesChanged={rolesChanged} suggestions={suggestions} roleProblems={roleProblems} showPanel={showPanel} followingCount={followingCount} offsetUpgrades={offsetUpgrades} proposalGroups={proposalGroups} proposed={proposed} setSearch={setSearch} setPage={setPage} setGroup={setGroup} setFilter={setFilter} setSelectedBone={setSelectedBone} filter={filter} group={group} groups={groups} search={search} selectedBones={selectedBones} visible={visible} setSelectedBones={setSelectedBones} kept={kept} batchTarget={batchTarget} setBatchTarget={setBatchTarget} analysis={analysis} currentPage={currentPage} pageCount={pageCount} selectedBone={selectedBone} total={entries.length}/>
              </StudioTabPanel>}
              {weaponTab&&<StudioTabPanel base="prep" id="weapon" active={activePanel==='weapon'} className="prep-panel"><GunPanel project={project} analysis={analysis} options={options} changeOptions={changeOptions} busy={busy} operate={operate} inspect={inspect} projectPath={projectPath} saveProject={saveProject} update={update}/></StudioTabPanel>}
              {morphs>0&&<StudioTabPanel base="prep" id="shapes" active={activePanel==='shapes'} className="prep-panel"><ShapeKeysPanel analysis={analysis} options={options} project={project} busy={busy} changeOptions={changeOptions} changeExpression={changeExpression}/></StudioTabPanel>}
              <StudioTabPanel base="prep" id="review" active={activePanel==='review'} className="prep-panel">
                <FitPanel barPrepares={Boolean(refusal)} hero={hero} weaponOnly={weaponOnly} options={options} busy={busy} changeOptions={changeOptions} floorChoices={floorChoices} floor={floor} floorDefaultWay={floorDefaultWay} setFloorReset={setFloorReset} legsOnJoints={legsOnJoints} floorConflict={floorConflict} floorReset={floorReset} preserving={preserving} legJoints={legJoints} changeLegJoints={changeLegJoints} legMeasured={legMeasured} kneesAway={kneesAway} analysis={analysis} followingCount={followingCount} project={project} result={result} review={review} prepareModel={prepareModel} group={fitGroup} setGroup={setFitGroup} defaultFit={defaultFit} defaultArms={defaultArms} changeFace={v=>void changeFace(v)} faceReach={result?result.face_reach:heldReach}/>
              </StudioTabPanel>
            </div>
          </div>
        </div>
        {issues&&<CheckResults issues={issues} reviewKey={reviewKey} currentKey={key} stillHolds={checkStillHolds} setMatchesOpen={setMatchesOpen} setPanel={setPanel} jump={jump} fix={kind=>void fixIssue(kind)} withoutParts={rigged&&analysis&&nothingToKeep(analysis,options)?()=>void prepareWithoutParts():undefined} addedGroups={reviewKey===key&&analysis&&issues.some(issue=>issue.kind==='stale_physics_groups')?detectedChoices(analysis,options).added.length:0} busy={busy} open={openIssue} pelvisAway={pelvisShare} chooseJoints={chooseLegJoints} shortLegs={shortLegs} ownBreasts={ownBreasts} chooseOwnBreasts={chooseOwnBreasts}/>}
      </>}
      {shownResult&&!issues&&!shownResult.warnings.length&&!leftOut.length&&<NoNotes changed={!result}/>}
      {shownResult&&<PreparedOutput beforeGunMoves={!result} refusal={refusal} leftOut={leftOut} result={shownResult} busy={busy} setView={showView} jump={jump} preparedPreview={preparedPreview} previewPrepared={showPrepared} project={project} operate={operate} analysis={analysis} convert={convert} usedResult={project.dmx===shownResult.dmx}/>}
      {analysis&&<ActionBar gunGone={isFileGone(options.weapon_source)} gunBad={gunUnusable(options.weapon_source,source)} openPlace={openPlace} earlier={earlierMade} preset={expert?{disabled:busy||!reviewed||project.model_input_mode!=='rigged_humanoid',saved:savedPreset===key,save:()=>void savePreset()}:undefined} reviewed={reviewed} result={result} usedResult={usedResult} changed={changed} unread={unread} refusal={refusal} resolve={resolveRefusal} loadAndCheck={()=>inspect()} issues={issues} setView={showView} jump={jump} preparedPreview={preparedPreview} previewPrepared={showPrepared} next={next} busy={busy} accept={accept} setPanel={setPanel} review={review} prepareModel={prepareModel} measured={analysis?measuredLine(fitGroup??'proportions',{knees:legMeasured,shoulders:ownArmsMadeLine(project,analysis,options,shownResult),size:shownResult?.leg_fit?sizeUsed(shownResult.leg_fit):null}):null} atReview={activePanel==='review'}/>}
    </StudioFrame>
  </div>;
}
