import type { PreparationAnalysis, SourceProof } from './models';
import { pathKey, samePath } from './WeaponPanel';

/** The checks that read the app's own copy of an earlier check's file, by what they read, with that earlier check's file. */
const copies=new Map<string,string>();
/** The app's own copies of model files, by their path: what the check that made each read, and the user's file it read. */
const ownCopies=new Map<string,{files:string;original:string}>();
/** A file outside the folder of the model file, by its path as the check says it. */
const OUTSIDE=/^(\.\.[\\/]|[A-Za-z]:|[\\/]{2})/;
/** The files that went into a model, in any order, as text to compare. One outside the model's folder counts by its name: its
 * path changes when the model's folder is moved, and that of the pictures Blender brings along changes with its version. */
export const filesAsText=(files:readonly SourceProof[])=>JSON.stringify([...new Set(files.map(({relative,sha256})=>JSON.stringify(OUTSIDE.test(relative)?['outside',relative.split(/[\\/]/).pop()!.toLowerCase(),sha256]:[relative,sha256])))].sort());
/** What a check read: the user's model file and the files beside it that went into the model, each with its checksum, in any
 * order. `source_sha256` is the app's own copy, which Blender does not save with the same bytes each time; it only stands in
 * where the check does not say its files. */
const filesOf=(value:PreparationAnalysis)=>value.source_files?filesAsText(value.source_files):value.source_sha256;
/** Tells the model of a check from another one: equal for two checks of the same model. */
export function modelOf(value:PreparationAnalysis):string{return modelOfFiles(filesOf(value));}
const modelOfFiles=(files:string)=>copies.get(files)??files;
/** Whether two checks, `later` made after `earlier`, are of the same model. The later one's file may be the app's copy of the
 * earlier one's: only then does the copy's checksum count, since a copy that is not made by Blender has the checksum of the
 * user's file, whatever happened to the files beside it. */
export function sameModel(earlier:PreparationAnalysis,later:PreparationAnalysis):boolean{
  if(!earlier.source_files||!later.source_files)return earlier.source_sha256===later.source_sha256;
  return modelOf(earlier)===modelOf(later)
    ||(samePath(later.source_original,earlier.source)&&later.source_files.some(file=>file.relative===''&&file.sha256===earlier.source_sha256));
}
/** The user's own model file of a check, also where it read the app's copy of it. */
export const userFileOf=(value:PreparationAnalysis)=>value.own_model_file?.path||value.source_original;
/** Whether a path lies among the app's own copies (Rust `own_file.rs app_copy`): it is no file of the user's to name. */
export const isAppCopy=(path:string)=>path.split(/[\\/]/).some(part=>part.toLowerCase()==='humanoid_preparation');
/** Remembers the app's own copy that a check made. */
export function noteOwnCopy(value:PreparationAnalysis){ownCopies.set(pathKey(value.source),{files:filesOf(value),original:userFileOf(value)});}
/** Whether `file` is the app's own copy that another check made of the same file and the same model: a conversion leaves the
 * project naming its copy, and each check makes one in a folder of its own. */
export function isOwnCopyOf(file:string,value:PreparationAnalysis):boolean{
  const copy=ownCopies.get(pathKey(file));
  return Boolean(copy)&&samePath(copy!.original,userFileOf(value))&&modelOfFiles(copy!.files)===modelOf(value);
}
/** Lets `modelOf` give the later check what it gives the earlier one, where they are of the same model. */
export function noteSameModel(earlier:PreparationAnalysis|null|undefined,later:PreparationAnalysis){
  if(earlier&&modelOf(earlier)!==modelOf(later)&&sameModel(earlier,later))copies.set(filesOf(later),modelOf(earlier));
}
