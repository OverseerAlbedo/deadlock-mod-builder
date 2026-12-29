import type { Customization, SecondaryMotionChoices } from '../models';
import { ROLES, type Bone, type PreparationAnalysis, type PreparationOptions, type Suggestions } from './models';
import { applySuggestions } from './mapping';
import { automaticPhysicsOptions, GUN_FILE_PREFIX, hangsFromGun, heldBreastRoots, physicsGroups, removedGuns, type PhysicsGroup } from './secondary-bones';
import { partSprings } from './springs';

/** Saved choices that the body roles decide, kept consistent with them. Which groups exist is
 * decided by the moving-part detectors (secondary-bones.ts); this module only changes what is
 * saved. */

/** Saved moving-part roots that the current source roles make part of the body: the root is a
 * role bone, or a role bone hangs below it (it lies on a chain between role bones). Such a root
 * can never be a detected group. Roots that are not bones of this rig (another source file) are
 * not touched. */
export function bodyRoots(bones:Bone[],options:PreparationOptions):string[]{
  const roles=new Set(Object.values(options.source_roles??{}).filter((n):n is string=>Boolean(n)));
  const names=new Set(bones.map(b=>b.name)),parent=new Map(bones.map(b=>[b.name,b.parent??null]));
  // Every role bone and every bone above one.
  const body=new Set<string>();
  for(const role of roles){let cursor:string|null|undefined=role;const seen=new Set<string>();while(cursor&&!seen.has(cursor)){seen.add(cursor);body.add(cursor);cursor=parent.get(cursor);}}
  return (options.physics_roots??[]).filter(root=>names.has(root)&&body.has(root));
}

/** Saved roots inside another detected group that is kept (for example a part that hung from a
 * chain the roles took for a leg, once that chain is a moving part of its own): their bones move
 * with that group, and the root can never be a group of its own. */
export function absorbedRoots(bones:Bone[],weighted:string[],options:PreparationOptions):string[]{
  const saved=options.physics_roots??[],kept=options.preserve_physics_bones?physicsGroups(bones,weighted,options).filter(g=>saved.includes(g.root)):[];
  return saved.filter(root=>kept.some(g=>g.root!==root&&g.source_bones.includes(root)));
}
/** Saved roots the current roles rule out: part of the body, or inside another kept group. */
export const rootsRuledOut=(bones:Bone[],weighted:string[],options:PreparationOptions)=>[...new Set([...bodyRoots(bones,options),...absorbedRoots(bones,weighted,options)])];

function without(options:PreparationOptions,dropped:Set<string>):PreparationOptions{
  if(!dropped.size)return options;
  const keep=(root:string)=>!dropped.has(root);
  const next={...options,physics_roots:(options.physics_roots??[]).filter(keep)};
  if(options.physics_kinds)next.physics_kinds=Object.fromEntries(Object.entries(options.physics_kinds).filter(([root])=>keep(root)));
  if(Array.isArray(options.physics_offered))next.physics_offered=options.physics_offered.filter(root=>typeof root!=='string'||keep(root));
  return next;
}
/** Saved roots that went with their gun: parts of a gun file's gun (their names carry GUN_FILE_PREFIX) that the present
 * model does not have, because another file or none is chosen now, and parts on a gun that is left out. Nobody chose
 * them one by one: they were added with the gun. */
export function rootsOfLeftGuns(bones:Bone[],options:PreparationOptions):string[]{
  const names=new Set(bones.map(b=>b.name)),removed=removedGuns(options,bones);
  return (options.physics_roots??[]).filter(root=>names.has(root)?removed.some(id=>hangsFromGun(root,bones,options.source_roles??{},id)):root.startsWith(GUN_FILE_PREFIX));
}
/** Drops saved roots that became part of the body or went with their gun (with their part types and the record that
 * they were offered, so they count as new if a later role change frees them again), adds newly
 * detected groups under the rule every inspection uses (`automaticPhysicsOptions`: groups you
 * were shown and left off stay off), then drops saved roots now inside another kept group.
 * Every role change goes through this. */
export function physicsForRoles(bones:Bone[],weighted:string[],options:PreparationOptions):PreparationOptions{
  const next=automaticPhysicsOptions(bones,weighted,without(options,new Set([...bodyRoots(bones,options),...rootsOfLeftGuns(bones,options)])));
  return without(next,new Set(absorbedRoots(bones,weighted,next)));
}

const sameRoles=(a:PreparationOptions,b:PreparationOptions)=>ROLES.every(role=>(a.source_roles?.[role]??'')===(b.source_roles?.[role]??'')&&(a.target_roles?.[role]??'')===(b.target_roles?.[role]??''));
/** An option change: when it changed a body role, the saved moving parts follow the new roles. */
export function withRoleChange(bones:Bone[],weighted:string[],previous:PreparationOptions,next:PreparationOptions):PreparationOptions{
  return sameRoles(previous,next)?next:physicsForRoles(bones,weighted,next);
}

/** The roles in the options differ from the ones the shown suggestions were made with. */
export function rolesDiffer(options:PreparationOptions,suggestions:Suggestions):boolean{
  return ROLES.some(role=>options.source_roles?.[role]!==suggestions.source?.roles[role]||options.target_roles?.[role]!==suggestions.target.roles[role]);
}

/** Refresh suggestions using my roles: the backend's new mapping and body-following matches,
 * with the user's own roles kept as they are (never the reply's) and every role bone mapped to
 * its role's target, as `changeRole` keeps them. The returned suggestions carry the same roles,
 * so the page no longer reports that the roles changed. */
export function refreshWithRoles(options:PreparationOptions,reply:Suggestions):{options:PreparationOptions;suggestions:Suggestions}{
  const source_roles={...options.source_roles},target_roles={...options.target_roles};
  const next=applySuggestions(options,reply);
  const mapping={...next.mapping},mapping_anchors={...next.mapping_anchors};
  for(const role of ROLES){const s=source_roles[role],t=target_roles[role];if(s&&t){mapping[s]=t;delete mapping_anchors[s];}}
  const suggestions:Suggestions={...reply,mapping,target:{...reply.target,roles:target_roles},...(reply.source?{source:{...reply.source,roles:source_roles}}:{}),...(reply.assistance?{assistance:{...reply.assistance,anchors:mapping_anchors}}:{})};
  return {options:{...next,source_roles,target_roles,mapping,mapping_anchors},suggestions};
}

/** The same saved choices, ignoring key order and the two review confirmations. */
export function sameChoices(a:PreparationOptions,b:PreparationOptions):boolean{
  const canonical=(value:unknown):unknown=>Array.isArray(value)?value.map(canonical):value&&typeof value==='object'?Object.fromEntries(Object.entries(value).filter(([,v])=>v!==undefined).sort(([x],[y])=>x<y?-1:x>y?1:0).map(([k,v])=>[k,canonical(v)])):value;
  const plain=(o:PreparationOptions)=>JSON.stringify(canonical({...o,reviewed:undefined,follow_motion_reviewed:undefined}));
  return plain(a)===plain(b);
}
/** The groups the choices already count with: the ones recorded as offered, or the saved roots in a
 * project without that record (the same reading as `automaticPhysicsOptions`), and the kept roots. */
const knownRoots=(options:PreparationOptions)=>new Set<unknown>([...(Array.isArray(options.physics_offered)?options.physics_offered:[]),...(options.physics_roots??[])]);
/** The record of offered groups (`physics_offered`) after a change to `next`: the detected groups that
 * were known before, that `next` keeps, or that the change itself acted on (`touched`). A detected group
 * that was never added nor acted on is left out, so the next check still adds it as new. With groups
 * detected but none of them known there is no record (an empty one says that nothing was detected). */
export function offeredGroups(groups:PhysicsGroup[],before:PreparationOptions,next:PreparationOptions,touched:string[]=[]):string[]|undefined{
  const known=knownRoots(before),kept=new Set([...(next.physics_roots??[]),...touched]);
  const offered=groups.map(g=>g.root).filter(root=>known.has(root)||kept.has(root));
  return groups.length&&!offered.length?undefined:offered;
}
/** The saved groups that are still detected stay chosen, the others are dropped; when none is left,
 * every detected group is kept except the ones offered before and left off. */
export function keepDetectedGroups(groups:PhysicsGroup[],options:PreparationOptions):Partial<PreparationOptions>{
  const detected=groups.map(g=>g.root),saved=options.physics_roots??[],kept=saved.filter(root=>detected.includes(root)),known=knownRoots(options);
  const physics_roots=kept.length?kept:detected.filter(root=>!known.has(root));
  return {physics_roots,physics_offered:offeredGroups(groups,options,{physics_roots}),reviewed:false};
}
/** The source rig's own MMD/VRM springs per kept moving part (used only when chosen on the Physics tab). */
export function withPartSprings(value:PreparationAnalysis,options:PreparationOptions):PreparationOptions{
  const {bones,weighted_bones,springs:own}=value.analysis,kept=new Set(options.physics_roots??[]),next={...options};
  const springs=partSprings(physicsGroups(bones,weighted_bones,next).filter(g=>kept.has(g.root)),own);
  if(Object.keys(springs).length)next.physics_springs=springs as unknown as PreparationOptions[string];else delete next.physics_springs;
  return next;
}
/** The choices with the springs of their kept parts. An inspection without the rig's springs (made by an
 * older version) leaves the saved ones. A key left without a value is set to undefined, so that it also
 * goes when the result is merged over the options. */
function withSprings(value:PreparationAnalysis,before:PreparationOptions,next:PreparationOptions):PreparationOptions{
  const done=value.analysis.springs?withPartSprings(value,next):next;
  return before.physics_springs&&!done.physics_springs?{...done,physics_springs:undefined}:done;
}
const addedRoots=(before:PreparationOptions,next:PreparationOptions)=>(next.physics_roots??[]).filter(root=>!(before.physics_roots??[]).includes(root));
/** The groups found since the choices were saved, added as a check adds them (`physicsForRoles`): what Check for
 * problems and Prepare model do on a reopened preparation, which shows its saved choices without a check. Nothing is
 * added while a saved group is no longer detected (Use the detected groups adds them then), nor with Keep existing
 * physics bones off. `options` is the same object when nothing is added. */
export function foundSince(value:PreparationAnalysis,options:PreparationOptions):{options:PreparationOptions;added:string[]}{
  const {bones,weighted_bones}=value.analysis,none={options,added:[]};
  if(options.preserve_physics_bones!==true||undetectedRoots(physicsGroups(bones,weighted_bones,options),options,heldBreastRoots(bones,weighted_bones,options)).length)return none;
  const next=physicsForRoles(bones,weighted_bones,options),added=addedRoots(options,next);
  return added.length?{options:withSprings(value,options,{...next,reviewed:false}),added}:none;
}
/** Use the detected groups: the groups never offered before are added first, as every check adds them
 * (`physicsForRoles`), then only detected groups are kept. A reopened preparation shows its saved
 * choices without a check, so this gives the same choices with and without one. `added`: the groups
 * that were not in the saved choices. With no group detected at all there is nothing to keep: Keep existing physics
 * bones is switched off, and the saved groups stay stored for a model that has them again. */
export function detectedChoices(value:PreparationAnalysis,options:PreparationOptions):{options:PreparationOptions;added:string[]}{
  const {bones,weighted_bones}=value.analysis,checked=physicsForRoles(bones,weighted_bones,options),groups=physicsGroups(bones,weighted_bones,checked);
  if(!groups.length)return {options:{...options,preserve_physics_bones:false,reviewed:false},added:[]};
  const next={...checked,...keepDetectedGroups(groups,checked)};
  return {options:withSprings(value,options,next),added:addedRoots(options,next)};
}
/** Keep existing physics bones is on and the model has no group to keep: preparing goes on only without moving parts. */
export const nothingToKeep=(value:PreparationAnalysis,options:PreparationOptions)=>options.preserve_physics_bones===true&&detectedChoices(value,options).options.preserve_physics_bones===false;
/** The Physics page's own choices (`customization.secondary_motion`: its roots, and the profiles, part types and left-out bones per root)
 * without the roots the preparation no longer keeps (a part unticked on Prepare model). Every kept root stays, in its
 * order; a list or map left empty by this is removed (with no roots list, every kept part moves). With Keep existing
 * physics bones off nothing is kept to compare with, so nothing changes. Returns the same object when nothing changes,
 * and a project without these choices gets none. The same rule is service.rs keep_motion_roots (the prepared model's
 * handoff). */
export function motionForKept(customization:Customization,options:PreparationOptions):Customization{
  const choice=customization.secondary_motion;
  if(!choice||options.preserve_physics_bones!==true)return customization;
  const kept=new Set(options.physics_roots??[]),next:SecondaryMotionChoices={...choice};let changed=false;
  if(choice.roots){const roots=choice.roots.filter(r=>kept.has(r));if(roots.length!==choice.roots.length){changed=true;if(roots.length)next.roots=roots;else delete next.roots;}}
  for(const key of ['profiles','part_kinds','left_out_bones'] as const){
    const map=choice[key];if(!map)continue;
    const entries=Object.entries(map).filter(([root])=>kept.has(root));
    if(entries.length===Object.keys(map).length)continue;
    changed=true;
    if(entries.length)(next as Record<string,unknown>)[key]=Object.fromEntries(entries);else delete next[key];
  }
  return changed?{...customization,secondary_motion:next}:customization;
}
/** Saved roots that are not detected groups now. */
export const undetectedRoots=(groups:PhysicsGroup[],options:PreparationOptions,held:string[]=[])=>(options.physics_roots??[]).filter(root=>!groups.some(g=>g.root===root)&&!held.includes(root));