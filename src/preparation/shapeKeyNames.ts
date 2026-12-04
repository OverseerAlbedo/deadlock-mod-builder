// The readable names, groups and order of a model's shape keys (Prepare model → Shape keys).
// The words are data (`shapeKeyWords.json`), in English and Chinese; the file's own name is
// always shown beside a readable name, so an unsure word never hides what the key is.
import data from './shapeKeyWords.json';
import type { PreparationAnalysis } from './models';

export type KeyGroup='brows'|'eyes'|'mouth'|'other';
/** The groups in the order the list shows them. */
export const KEY_GROUPS:readonly KeyGroup[]=['brows','eyes','mouth','other'];
/** The language of the readable names: Chinese for the Chinese interface, else English. */
export type NameLanguage='en'|'zh';
export interface Word {key:string;/** Used only for keys of this panel of an MMD file. */panel?:KeyGroup;en:string;zh:string;group:KeyGroup;/** The whole name only: no side is taken off. */whole?:boolean;unsure?:boolean}
export const WORDS=data.words as Word[];
const SIDES=data.sides as Record<string,{en:string;zh:string}>;
const general=new Map(WORDS.filter(word=>!word.panel).map(word=>[word.key,word]));
const panelled=new Map(WORDS.filter(word=>word.panel).map(word=>[`${word.panel}:${word.key}`,word]));
/** NFKC folding: half-width katakana to full width, full-width digits and letters to plain ones. */
export const fold=(text:string)=>text.normalize('NFKC').trim();

export interface Readable {text:string;unsure:boolean;group:KeyGroup;/** Orders a group the same way in every language. */sort:string}
/** The readable name of a key (its shape key name), or null when the word list has no word for it.
 * A whole-name entry wins; else a side (左 / 右) and then a number come off the end. A word listed
 * with its side (ウィンク右: the right eye, where ウィンク alone is the left) keeps that word for a
 * numbered key too (ウィンク2右), with no side added. */
export function readableName(name:string,panel:KeyGroup|undefined,language:NameLanguage):Readable|null{
  let rest=fold(name),side:{en:string;zh:string}|null=null,number:string|null=null;
  const look=(key:string)=>(panel&&panelled.get(`${panel}:${key}`))||general.get(key);
  let word=look(rest);
  if(!word){
    const last=rest.slice(-1);
    if(SIDES[last]&&rest.length>1){side=SIDES[last];rest=rest.slice(0,-1);}
    const numbered=/^(.+?)(\d+)$/.exec(rest);
    if(numbered){number=numbered[2];rest=numbered[1];}
    const sided=side?look(rest+last):undefined;
    if(sided&&!sided.whole){word=sided;side=null;}
    else word=look(rest);
    if(word?.whole)word=undefined;
  }
  if(!word)return null;
  const sort=`${word.en}\u0001${(number??'0').padStart(3,'0')}\u0001${side?side.en:''}`;
  const text=language==='zh'?word.zh+(number?' '+number:'')+(side?`（${side.zh}）`:''):word.en+(number?' '+number:'')+(side?`, ${side.en}`:'');
  return {text,unsure:Boolean(word.unsure)||Boolean(number),group:word.group,sort};
}

type Morph=PreparationAnalysis['analysis']['morphs'][number];
/** One row of the list: `name` is stored in the weights (`<mesh>/<key>`), `label` is the file's
 * name as shown (the key alone when all keys are on one mesh). */
export interface KeyRow {name:string;shape:string;label:string;/** The readable name; null when there is none. */text:string|null;
  /** No word, and not a name in Latin letters: the own name is shown with the "not translated" mark. */noWord:boolean;group:KeyGroup;sort:string}
const latin=(name:string)=>/^[\x20-\x7e]+$/.test(name);
/** The rows of the model file's own keys (as the sliders always offered them), grouped in
 * `KEY_GROUPS` order and ordered by the readable name in each group; keys without a word last. */
export function keyRows(morphs:Morph[],language:NameLanguage):KeyRow[]{
  const own=morphs.filter(morph=>morph.own!==false);
  const oneMesh=new Set(own.map(morph=>morph.mesh)).size<=1;
  const rows=own.map(morph=>{
    const readable=readableName(morph.shape,morph.panel,language);
    const group=morph.panel??readable?.group??'other';
    return {name:morph.name,shape:morph.shape,label:oneMesh?morph.shape:morph.name,text:readable?.text??null,noWord:!readable&&!latin(fold(morph.shape)),group,sort:`${readable?.sort??fold(morph.shape)}\u0001${morph.mesh}`};
  });
  const order=(row:KeyRow)=>KEY_GROUPS.indexOf(row.group);
  return rows.sort((a,b)=>order(a)-order(b)||Number(a.text===null)-Number(b.text===null)||(a.sort<b.sort?-1:a.sort>b.sort?1:0));
}
/** Whether a row matches the search: by its readable name or by the file's name, folded, case ignored. */
export function keyMatches(row:KeyRow,query:string):boolean{
  const wanted=fold(query).toLowerCase();
  return !wanted||(row.text??'').toLowerCase().includes(wanted)||fold(row.label).toLowerCase().includes(wanted);
}
