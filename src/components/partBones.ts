// i18n-area: physics
/** The ticks of a moving part's bones on Physics & preview → Moving parts (`left_out_bones`). */

/** One bone of a kept moving part, as the saved preparation lists it: its name in the user's model and the bone of the
 * part it hangs from (null for the part's first bone). */
export interface PartBone {name:string;parent:string|null}
/** A kept moving part and its bones, each before the bones below it (`service::kept_part_bones`). */
export interface PartBones {root:string;bones:PartBone[]}
/** Bones left out of each part, by the part's root (`customization.secondary_motion.left_out_bones`). */
export type LeftOutBones=Record<string,string[]>;

/** The bones of `part` that are left out, as saved: never its first bone, only bones it still has. */
export function leftOutOf(part:PartBones,saved:LeftOutBones|undefined):Set<string>{
  const names=new Set(saved?.[part.root]??[]);
  return new Set(part.bones.slice(1).map(b=>b.name).filter(name=>names.has(name)));
}
/** The bone a left-out bone moves with: the nearest bone above it that is not left out (the part's first bone at the
 * latest). */
export function carrierOf(part:PartBones,bone:string,out:Set<string>):string{
  const parents=new Map(part.bones.map(b=>[b.name,b.parent]));
  let at=parents.get(bone)??null;
  while(at!==null&&out.has(at))at=parents.get(at)??null;
  return at??part.root;
}
/** The saved left-out bones after one bone of `root` is left out (`out`) or ticked again. A part with nothing left out
 * has no entry, and with no entry left the whole choice is absent (undefined), so the project is saved as before. */
export function withBone(saved:LeftOutBones|undefined,root:string,bone:string,out:boolean):LeftOutBones|undefined{
  const now=(saved?.[root]??[]).filter(name=>name!==bone);
  if(out)now.push(bone);
  const next:LeftOutBones={...saved};
  if(now.length)next[root]=now;else delete next[root];
  return Object.keys(next).length?next:undefined;
}
/** The saved left-out bones of the parts in `roots` only (the others leave with their part). */
export function forParts(saved:LeftOutBones|undefined,roots:string[]):LeftOutBones|undefined{
  if(!saved)return undefined;
  const next=Object.fromEntries(Object.entries(saved).filter(([root])=>roots.includes(root)));
  return Object.keys(next).length?next:undefined;
}
