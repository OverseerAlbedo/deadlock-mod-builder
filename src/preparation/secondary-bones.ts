import type { Bone, PreparationAnalysis, PreparationOptions, Vec3 } from './models';
import type { Project, SecondaryMotionChoices } from '../models';
export const PHYSICS_BINDING_POLICY='verified-rigid-body-bone-binding-v1';
export const SECONDARY_PREFIX='dmb_secondary_';
export interface PhysicsGroup {root:string;source_anchor:string;target_anchor:string;source_bones:string[];weighted_bones:string[]}
/** Keep in sync with secondary_bones.rs (HINTS) and secondary_bones.py. */
export const SECONDARY_HINTS=['hair','ponytail','braid','ribbon','streamer','skirt','cloth','cape','tail','robe','sash','scarf','shawl','mantle','cloak','tassel','veil','髪','发','髮','尻尾','しっぽ','耳','リボン','裙','マント','スカート','スカーフ'];
const namedSecondary=(name:string)=>SECONDARY_HINTS.some(s=>name.toLowerCase().includes(s))||name.toLowerCase().split(/[^a-z0-9]+/).some(s=>['ear','ears'].includes(s))||charmNamed(name);
/** Rigid head and body accessories. Hair and ear names do not make these move (hairpin, hair ornament, 髪飾り, ear ornament);
 * other motion names such as ribbon or tassel still win. Keep in sync with secondary_bones.rs (RIGID_HINTS) and secondary_bones.py. */
export const RIGID_HINTS=['halo','hat','cap','pin','pins','clip','clips','crown','tiara','circlet','horn','horns','helmet','helm','glasses','goggles','goggle','spectacles','visor','mask','earring','earrings','piercing','hairpin','hairclip','barrette','hairband','headband','ornament','accessory','acc','飾','冠','帽','角','眼鏡','メガネ','輪'];
/** Breast bones move only when breast motion is turned on. */
export const BREAST_HINTS=['breast','bust','boob','pectoral','oppai','おっぱい','乳'];
/** Breast names in pinyin, spelled by whole name parts in a row (XiongBu.L, xiong_bu_l, Xiongbu_R; never inside another
 * word). 乳房 (rufang) is a breast on its own; 胸 and 胸部 (xiong, xiongbu) also name the chest, so like 胸 they count only
 * with a side, which must follow them directly (xiong_L_01, Xiongbu.R; not XiongMao_L) or come directly before them when
 * they end the name (L_XiongBu, R_Xiong_Bu_01; not L_XiongMao, L_Xiong_Spine). Keep in sync with secondary_bones.rs and
 * secondary_bones.py. */
export const PINYIN_BREAST_HINTS=['rufang'];
export const PINYIN_SIDED_BREAST_HINTS=['xiong','xiongbu'];
const SIDE_WORDS=['l','r','left','right'];
/** A named breast bone may carry a larger branch (a base bone and a ring of surface bones): at most this many bones, all
 * within NAMED_BREAST_REACH torso lengths of it, none named as another part. Same as secondary_bones.rs. */
export const NAMED_BREAST_BONES=24;
export const NAMED_BREAST_REACH=0.4;
/** Butt bones move only when butt motion is turned on (off by default). ASCII words match whole name parts (Butt_L, glute_r;
 * not Button); 尻 also counts on its own, but never inside 尻尾 (tail). Keep in sync with secondary_bones.rs and secondary_bones.py. */
export const BUTT_HINTS=['butt','buttock','buttocks','glute','glutes','gluteus','booty','bum','ass','pigu','tunbu','臀','屁股','お尻','おしり','ケツ'];
/** The pinyin butt words also match as whole name parts in a row, so joined syllables count (PiGu_L, Tun_Bu_R; not PiGuan).
 * Only these two: a run of the English words would find "bum" in XiongBu_M. Same as secondary_bones.rs. */
export const PINYIN_BUTT_HINTS=['pigu','tunbu'];
/** Charms and other small hanging pieces, matched without separators (Key_Chain is keychain). They move anywhere and
 * override the rigid accessory words (a dangle earring moves). Keep in sync with secondary_bones.rs (CHARM_HINTS) and secondary_bones.py. */
export const CHARM_HINTS=['charm','keychain','keyring','pendant','lanyard','dangle','チャーム','キーホルダー','ペンダント','根付','挂件','掛件','吊坠','吊墜','挂坠','掛墜','吊饰','吊飾'];
/** Straps count as charms only when they hang from a gun bone. */
export const GUN_STRAP_HINTS=['strap','ストラップ'];
/** Moving gun parts (slide, magazine, trigger ...) are never charms. */
export const GUN_PART_HINTS=['slide','mag','magazine','clip','bullet','bullets','shell','shells','ammo','round','rounds','cartridge','casing','trigger','hammer','bolt','barrel','muzzle','cylinder','chamber','breech','sight','sights','scope','stock','grip','handle','safety','lever','pump','drum','receiver','rail','laser','silencer','suppressor','bayonet','blade','spring','guard','hopper','弾','弹','マガジン','スライド','トリガー','引き金','銃口','枪口'];
const isAscii=(text:string)=>/^[\x00-\x7f]*$/.test(text);
/** Split on separators and camel case: HatBrim_L -> hat, brim, l. */
function tokens(name:string):string[]{
  const out:string[]=[];let word='',previousLower=false;
  for(const c of name){
    if(!/[\p{L}\p{N}]/u.test(c)){if(word)out.push(word.toLowerCase());word='';previousLower=false;continue;}
    if(/\p{Lu}/u.test(c)&&previousLower&&word){out.push(word.toLowerCase());word='';}
    previousLower=/\p{Ll}/u.test(c)||/[0-9]/.test(c);word+=c;
  }
  if(word)out.push(word.toLowerCase());
  return out.map(t=>t.replace(/[0-9]+$/,'')).filter(Boolean);
}
export function rigidNamed(name:string):boolean{
  const words=tokens(name),n=name.toLowerCase();
  const rigid=RIGID_HINTS.some(h=>isAscii(h)?words.includes(h)||(h.length>=6&&n.includes(h)):n.includes(h));
  const moving=SECONDARY_HINTS.filter(h=>!['hair','髪','发','髮','耳'].includes(h)).some(h=>n.includes(h))||charmNamed(name);
  return rigid&&!moving;
}
export const charmNamed=(name:string)=>{const n=name.toLowerCase().replace(/[^\p{L}\p{N}]/gu,'');return CHARM_HINTS.some(h=>n.includes(h));};
const gunPartNamed=(name:string)=>{const words=tokens(name),n=name.toLowerCase();return GUN_PART_HINTS.some(h=>isAscii(h)?words.includes(h):n.includes(h));};
/** Bones of a gun candidate carry the candidate ids under `weapon` (marked at inspection). */
const gunMarks=(bone:Bone|undefined)=>Array.isArray(bone?.weapon)?bone!.weapon!.filter(m=>typeof m==='string'):[];
/** Charms on a gun: a chain hanging from a bone of a gun candidate. Two to four bones in one line whose tip hangs below
 * their top by at least 40% of their length, without gun-part names; a strap on the gun qualifies in any shape. */
function gunCharm(bone:Bone,names:Map<string,Bone>,children:Map<string,string[]>,sourceRoles:Partial<Record<string,string>>):boolean{
  const roles=new Set(Object.values(sourceRoles)),parent=bone.parent?names.get(bone.parent):undefined;
  if(!parent||roles.has(bone.name)||roles.has(parent.name)||!gunMarks(parent).length)return false;
  if(GUN_STRAP_HINTS.some(h=>bone.name.toLowerCase().includes(h)))return true;
  const chain=[bone];let cursor=bone.name;
  while(children.get(cursor)?.length){const next=children.get(cursor)!;if(next.length!==1||chain.length>4||!names.has(next[0]))return false;cursor=next[0];chain.push(names.get(cursor)!);}
  const path=chain.slice(1).reduce((s,b,i)=>s+distance(chain[i].position,b.position),0);
  return chain.length>=2&&chain.length<=4&&path>1e-6&&!chain.some(b=>roles.has(b.name)||gunPartNamed(b.name))&&chain[0].position[2]-chain[chain.length-1].position[2]>=0.4*path;
}
/** Whether the moving part at `root` hangs from a gun: a bone between the root and its body anchor belongs to the gun
 * candidate `gun` (any gun when omitted). */
export function hangsFromGun(root:string,bones:Bone[],sourceRoles:Partial<Record<string,string>>,gun?:string):boolean{
  const names=new Map(bones.map(b=>[b.name,b])),roles=new Set(Object.values(sourceRoles));let steps=0;
  let cursor=names.get(names.get(root)?.parent??'');
  while(cursor){if(roles.has(cursor.name)||steps>=512)return false;const marks=gunMarks(cursor);if(gun===undefined?marks.length>0:marks.includes(gun))return true;cursor=names.get(cursor.parent??'');steps++;}
  return false;
}
/** What the names of a gun file's objects and bones start with once they are in the model (`weapon_source.py`). */
export const GUN_FILE_PREFIX='gun_file_';
/** Guns this conversion leaves out, as candidate ids (as weapon.rs plan_choice): both hands when the guns are left out,
 * and gun-file guns that no hand uses (a pair's second gun on a hero with one gun). Gun-file candidates are the
 * bone marks whose objects carry the gun_file_ prefix. */
export function removedGuns(options:PreparationOptions,bones:Bone[]):string[]{
  const weapon=options.weapon;
  if(!weapon?.enabled||!['remove','replace'].includes(weapon.action??''))return [];
  const fileGuns=[...new Set(bones.flatMap(b=>gunMarks(b)).filter(id=>id.startsWith(GUN_FILE_PREFIX)))];
  const right=(weapon.objects??[]).join('+'),left=weapon.left?.keep?'':(weapon.left?.objects??[]).join('+');
  if(weapon.action==='remove')return [...new Set([right,left,...fileGuns].filter(Boolean))];
  return fileGuns.filter(id=>id!==right&&id!==left);
}
export const namedButt=(name:string)=>{const words=tokens(name),n=name.toLowerCase();return BUTT_HINTS.some(h=>isAscii(h)?words.includes(h):n.includes(h))||(n.includes('尻')&&!n.includes('尻尾'))
  ||words.some((_,i)=>words.slice(i).some((__,k)=>PINYIN_BUTT_HINTS.includes(words.slice(i,i+k+1).join(''))));};
/** PINYIN_BREAST_HINTS anywhere as whole name parts in a row, or PINYIN_SIDED_BREAST_HINTS followed directly by a side
 * (or 左/右 in the name with the hint at its end), or ending the name directly after a side. Same as secondary_bones.rs
 * pinyin_breast. */
function pinyinBreast(name:string):boolean{
  const words=tokens(name),sided=name.includes('左')||name.includes('右');
  for(let i=0;i<words.length;i++)for(let j=i+1;j<=words.length;j++){
    const run=words.slice(i,j).join('');
    if(PINYIN_BREAST_HINTS.includes(run))return true;
    if(PINYIN_SIDED_BREAST_HINTS.includes(run)&&((j<words.length?SIDE_WORDS.includes(words[j])||/^[左右]/.test(words[j]):sided)
      ||(j===words.length&&i>0&&SIDE_WORDS.includes(words[i-1]))))return true;
  }
  return false;
}
export const namedBreast=(name:string)=>{const n=name.toLowerCase();return !namedButt(name)&&(BREAST_HINTS.some(h=>n.includes(h))||(n.includes('胸')&&(n.includes('左')||n.includes('右')||tokens(name).some(t=>SIDE_WORDS.includes(t))))||pinyinBreast(name));};
const distance=(a:Vec3,b:Vec3)=>Math.sqrt(a.reduce((s,v,k)=>s+(v-b[k])**2,0));
/** A closed loop (halo, crown band, hat brim): the single chain that contains the bone, from below its body anchor, ends close to where it starts. */
function ringChain(bone:Bone,names:Map<string,Bone>,children:Map<string,string[]>,sourceRoles:Partial<Record<string,string>>):boolean{
  const roles=new Set(Object.values(sourceRoles));let steps=0;
  while(bone.parent&&names.has(bone.parent)&&!roles.has(bone.parent)&&steps<512){bone=names.get(bone.parent)!;steps++;}
  const chain=[bone];let cursor=bone.name;
  while(children.get(cursor)?.length){const next=children.get(cursor)!;if(next.length!==1||chain.length>=512||!names.has(next[0]))return false;cursor=next[0];chain.push(names.get(cursor)!);}
  const path=chain.slice(1).reduce((s,b,i)=>s+distance(chain[i].position,b.position),0);
  return chain.length>=4&&path>1e-6&&distance(chain[0].position,chain[chain.length-1].position)<0.3*path;
}
/** Facing direction in the ground plane, from the feet to the toes (default -Y). Only each foot's lowest child counts:
 * the toes are on the ground, while boot straps, heels and pendants hanging from the foot can point anywhere. */
function facing(names:Map<string,Bone>,children:Map<string,string[]>,sourceRoles:Partial<Record<string,string>>):[number,number]{
  const f:[number,number]=[0,0];
  for(const side of ['foot_L','foot_R']){const foot=names.get(sourceRoles[side]??'');if(!foot)continue;
    let toe:Bone|undefined;for(const child of children.get(foot.name)??[]){const c=names.get(child);if(c&&(!toe||c.position[2]<toe.position[2]))toe=c;}
    if(toe){f[0]+=toe.position[0]-foot.position[0];f[1]+=toe.position[1]-foot.position[1];}}
  const n=Math.sqrt(f[0]**2+f[1]**2);return n<1e-6?[0,-1]:[f[0]/n,f[1]/n];
}
/** Torso bones between the pelvis and the neck (or head), where breast bones hang. */
function torsoChain(names:Map<string,Bone>,sourceRoles:Partial<Record<string,string>>):string[]{
  const chain:string[]=[];const start=names.get(sourceRoles.neck??sourceRoles.head??'');
  let cursor=start?.parent?names.get(start.parent):undefined;
  while(cursor&&chain.length<64){chain.push(cursor.name);if(cursor.name===sourceRoles.pelvis)break;cursor=cursor.parent?names.get(cursor.parent):undefined;}
  return chain;
}
/** Short, weighted, non-role children of torso bones: where breast and butt bones hang. */
function bodyPairOptions(bones:Bone[],names:Map<string,Bone>,children:Map<string,string[]>,weighted:Set<string>,sourceRoles:Partial<Record<string,string>>):{options:Bone[];torso:number;pelvis:number;high:number}|null{
  const roleNames=new Set(Object.values(sourceRoles).filter((n):n is string=>Boolean(n)));
  const pelvis=names.get(sourceRoles.pelvis??''),head=names.get(sourceRoles.head??'');if(!pelvis||!head)return null;
  const torso=distance(pelvis.position,head.position);if(torso<=1e-6)return null;
  const parents=torsoChain(names,sourceRoles),high=(names.get(sourceRoles.neck??'')??head).position[2];
  const short=(bone:Bone)=>{const branch=[bone.name];for(let at=0;at<branch.length;at++){if(branch.length>3)return false;branch.push(...(children.get(branch[at])??[]));}
    return branch.length<=3&&branch.every(n=>!roleNames.has(n)&&names.has(n)&&distance(names.get(n)!.position,bone.position)<=0.17*torso);};
  const options=bones.filter(b=>b.parent!==null&&parents.includes(b.parent)&&!roleNames.has(b.name)&&weighted.has(b.name)&&short(b));
  return {options,torso,pelvis:pelvis.position[2],high};
}
/** Mirrored pairs among `options`: same parent, same height and depth, opposite sides; `keep(forward, height)` filters by placement. */
function mirroredPairs(options:Bone[],names:Map<string,Bone>,children:Map<string,string[]>,sourceRoles:Partial<Record<string,string>>,torso:number,keep:(forward:number,z:number)=>boolean):Set<string>{
  const forward=facing(names,children,sourceRoles),lateral=[-forward[1],forward[0]],output=new Set<string>();
  const place=(b:Bone)=>{const p=names.get(b.parent!)!,d=[b.position[0]-p.position[0],b.position[1]-p.position[1]];return [d[0]*forward[0]+d[1]*forward[1],d[0]*lateral[0]+d[1]*lateral[1],b.position[2]];};
  options.forEach((a,i)=>{
    const [fa,la,za]=place(a);
    const partners=options.filter((b,j)=>{if(j===i||b.parent!==a.parent)return false;const [fb,lb,zb]=place(b);
      return keep(fa,za)&&keep(fb,zb)&&Math.abs(fa-fb)<=0.03*torso&&Math.abs(za-zb)<=0.03*torso&&la*lb<0&&Math.abs(la+lb)<=0.04*torso&&Math.abs(la-lb)>=0.06*torso&&Math.abs(la-lb)<=0.5*torso;});
    if(partners.length===1&&!rigidNamed(a.name))output.add(a.name);
  });
  return output;
}
/** A breast word anywhere in the name, side or not: BREAST_HINTS, 胸, or a pinyin breast word as whole name parts in a row. */
function breastWord(name:string):boolean{
  const n=name.toLowerCase(),words=tokens(name),pinyin=[...PINYIN_BREAST_HINTS,...PINYIN_SIDED_BREAST_HINTS];
  if(BREAST_HINTS.some(h=>n.includes(h))||n.includes('胸'))return true;
  for(let i=0;i<words.length;i++)for(let j=i+1;j<=words.length;j++)if(pinyin.includes(words.slice(i,j).join('')))return true;
  return false;
}
/** Named breast bones that carry a larger branch (a base bone and a ring of surface bones): at most NAMED_BREAST_BONES
 * bones, all within NAMED_BREAST_REACH torso lengths, none a role, every bone below the root named with a breast word and
 * not as another part (a breast bone carrying anything else stays as it was). Same as secondary_bones.rs. */
function branchedBreasts(bones:Bone[],names:Map<string,Bone>,children:Map<string,string[]>,weighted:Set<string>,sourceRoles:Partial<Record<string,string>>,torso:number):Set<string>{
  const roleNames=new Set(Object.values(sourceRoles).filter((n):n is string=>Boolean(n))),parents=torsoChain(names,sourceRoles);
  const compact=(bone:Bone)=>{const branch=[bone.name];for(let at=0;at<branch.length;at++){if(branch.length>NAMED_BREAST_BONES)return false;branch.push(...(children.get(branch[at])??[]));}
    return branch.length<=NAMED_BREAST_BONES&&branch.every(n=>!roleNames.has(n)&&names.has(n)&&distance(names.get(n)!.position,bone.position)<=NAMED_BREAST_REACH*torso)
      &&branch.slice(1).every(n=>breastWord(n)&&!namedSecondary(n)&&!rigidNamed(n)&&!namedButt(n));};
  return new Set(bones.filter(b=>b.parent!==null&&parents.includes(b.parent)&&!roleNames.has(b.name)&&weighted.has(b.name)&&namedBreast(b.name)&&compact(b)).map(b=>b.name));
}
/** A sided chest name: exactly the word chest and one side word, in either order, trailing digits ignored (Chest_L, L_Chest,
 * ChestLeft01; never Chest, Chest_Mid or ChestArmor_L). The word chest also names the body role, so the name alone never makes a
 * breast (namedBreast does not use it): only a mirrored pair so named on the upper chest counts. Same as secondary_bones.rs. */
export function sidedChest(name:string):boolean{
  const w=tokens(name);
  return w.length===2&&((w[0]==='chest'&&SIDE_WORDS.includes(w[1]))||(w[1]==='chest'&&SIDE_WORDS.includes(w[0])));
}
/** The breast floor: the spine role bone or 35% of the way from the pelvis to the shoulders, whichever is higher. */
function breastFloor(names:Map<string,Bone>,sourceRoles:Partial<Record<string,string>>,pelvis:number,high:number):number{
  const spine=names.get(sourceRoles.spine??''),low=spine?spine.position[2]:pelvis;return Math.max(low,pelvis+0.35*(high-pelvis));
}
/** Options that may form an unnamed pair: not on the pelvis, and not named as a butt or as another moving part (chest ribbons
 * over the breasts, hair, a cape). */
const upperOptions=(options:Bone[],sourceRoles:Partial<Record<string,string>>)=>options.filter(b=>b.parent!==sourceRoles.pelvis&&!namedButt(b.name)&&!namedSecondary(b.name));
/** Breasts named Chest_L / Chest_R (sidedChest): among the unnamed pair options, a mirrored pair so named that is not behind its
 * torso bone, between the breast floor and the neck. Same as secondary_bones.rs sided_chest_pairs. */
function sidedChestPairs(bones:Bone[],names:Map<string,Bone>,children:Map<string,string[]>,weighted:Set<string>,sourceRoles:Partial<Record<string,string>>):Set<string>{
  const found=bodyPairOptions(bones,names,children,weighted,sourceRoles);if(!found)return new Set();
  const {options,torso,pelvis,high}=found,floor=breastFloor(names,sourceRoles,pelvis,high);
  return mirroredPairs(upperOptions(options,sourceRoles).filter(b=>sidedChest(b.name)),names,children,sourceRoles,torso,(forward,z)=>forward>=0&&z>floor&&z<high);
}
/** The wider moving-part detection for models without physics data (deadlock-preparation wider_detection.rs; switched on).
 * The same values as wider_detection.rs (SWITCH and the same names) and secondary_bones.py (deadlock-preparation
 * tests/wider_detection.rs reads these lines). With it on: pieces hanging from arm and leg joints (LIMB_LINES) that hang
 * (LIMB_HANG_SHARE) and stand clear of the limb (LIMB_GAP, LIMB_TIP_GAP; from a hand or foot also EXTREMITY_DEGREES off its
 * direction and no finger or toe by name, DIGIT_HINTS and the words after it), pieces with short side pieces (SIDE_PIECE_BONES,
 * SIDE_PIECE_REACH) or several chains from one shared joint, pieces named with WIDER_HINTS, and breasts carried by a joint
 * (breastHubs), never collarbones (COLLARBONE_HINTS). */
export const WIDER_DETECTION=true;
export const WIDER_HINTS=['coat','sleeve'];
export const COLLARBONE_HINTS=['clavicle','clav','collarbone','collar','鎖骨','锁骨'];
export const SIDE_PIECE_BONES=3;
export const SIDE_PIECE_REACH=0.2;
export const LIMB_HANG_SHARE=0.4;
export const LIMB_GAP=0.1;
export const LIMB_TIP_GAP=0.25;
export const EXTREMITY_DEGREES=30;
/** A piece on a hand or foot is no finger or toe (digitLine). The rule reads names by their own parts (digitWords): ASCII words
 * count as whole name parts (or anywhere from five letters on), the others anywhere. DIGIT_HINTS always name a finger or toe;
 * PINYIN_DIGIT_HINTS too, ending name parts joined in a row (MuZhi, Shi_Zhi, Jt_XiaoMuZhi, damuzhi). The everyday words
 * EVERYDAY_DIGIT_HINTS name a finger only when another bone below the same hand or foot, off the piece's main line, carries a
 * word of FINGER_NAME_HINTS that the line does not, and the line has no name of its own (ownPieceName); a name part ending in PINYIN_EVERYDAY_DIGIT_HINTS (ShuZhi) only when a bone
 * below the same hand or foot outside the piece has such a part too. */
export const DIGIT_HINTS=['thumb','finger','pinky','pinkie','toe','toes','指','趾'];
export const PINYIN_DIGIT_HINTS=['muzhi','shizhi','zhongzhi','wumingzhi','xiaozhi','shouzhi','jiaozhi'];
export const EVERYDAY_DIGIT_HINTS=['index','middle','mid','ring','little'];
export const FINGER_NAME_HINTS=['thumb','index','middle','mid','ring','pinky','pinkie','little'];
export const PINYIN_EVERYDAY_DIGIT_HINTS=['zhi'];
/** The limb roles a piece may hang from, each with the two role joints whose line is that limb. */
const LIMB_LINES:Record<string,[string,string]>=Object.fromEntries(['_L','_R'].flatMap(side=>([
  ['upperarm','upperarm','forearm'],['forearm','forearm','hand'],['hand','forearm','hand'],
  ['thigh','thigh','shin'],['shin','shin','foot'],['foot','shin','foot'],
] as const).map(([role,a,b])=>[role+side,[a+side,b+side]])));
/** Named as a moving part by WIDER_HINTS (anywhere in the name). Same as secondary_bones.rs wider_named. */
const widerNamed=(name:string)=>{const n=name.toLowerCase();return WIDER_HINTS.some(h=>n.includes(h));};
const asciiLower=(name:string)=>name.replace(/[A-Z]/g,c=>c.toLowerCase());
/** The name parts the finger and toe rule reads: ASCII letters and digits only (any other character separates), split on camel
 * case, in lower case, without trailing digits. Same as secondary_bones.rs digit_words. */
function digitWords(name:string):string[]{
  const out:string[]=[];let word='',previousLower=false;
  for(const c of name){
    const upper=c>='A'&&c<='Z',lower=c>='a'&&c<='z',digit=c>='0'&&c<='9';
    if(!(upper||lower||digit)){if(word)out.push(word);word='';previousLower=false;continue;}
    if(upper&&previousLower&&word){out.push(word);word='';}
    previousLower=lower||digit;word+=asciiLower(c);
  }
  if(word)out.push(word);
  return out.map(t=>t.replace(/[0-9]+$/,'')).filter(Boolean);
}
/** The ASCII word `hint` in a name: a whole name part, or from five letters on anywhere. */
const digitWord=(words:string[],lower:string,hint:string)=>words.includes(hint)||(hint.length>=5&&lower.includes(hint));
/** Always named as a finger or a toe (DIGIT_HINTS, PINYIN_DIGIT_HINTS). Same as secondary_bones.rs digit_named. */
export const digitNamed=(name:string)=>{const words=digitWords(name),lower=asciiLower(name);
  return DIGIT_HINTS.some(h=>isAscii(h)?digitWord(words,lower,h):name.includes(h))
    ||words.some((_,j)=>{const run=words.slice(0,j+1).join('');return PINYIN_DIGIT_HINTS.some(h=>run.endsWith(h));});};
/** The finger words (FINGER_NAME_HINTS) a name carries. */
const fingerWords=(name:string)=>{const words=digitWords(name),lower=asciiLower(name);return FINGER_NAME_HINTS.filter(h=>digitWord(words,lower,h));};
/** A name part ends in the pinyin word PINYIN_EVERYDAY_DIGIT_HINTS. */
const zhiNamed=(name:string)=>digitWords(name).some(w=>PINYIN_EVERYDAY_DIGIT_HINTS.some(h=>w.endsWith(h)));
/** Named with an everyday word that also names a finger (EVERYDAY_DIGIT_HINTS, PINYIN_EVERYDAY_DIGIT_HINTS). Same as
 * secondary_bones.rs everyday_digit_named. */
export const everydayDigitNamed=(name:string)=>fingerWords(name).some(w=>EVERYDAY_DIGIT_HINTS.includes(w))||zhiNamed(name);
/** The name parts of a bone named with finger words, without those words, in order: what the names of one hand's fingers have in
 * common (LeftHandRing1 and LeftHandIndex1: hand, left). */
const fingerFrame=(name:string)=>digitWords(name).filter(w=>!FINGER_NAME_HINTS.some(h=>w===h||(h.length>=5&&w.includes(h)))).sort();
/** Whether a line with everyday finger words is a piece with a name of its own after all: `line` are the names of its bones,
 * `off` those of the other bones below the hand or foot. Every bone of the line with a finger word also has a name part (three
 * letters or more: Ring_Chain, Middle_Tie) that no bone named after another finger has; and either the hand has no fingers by
 * name (no digitNamed bone, no two different finger words in names alike but for them), or each everyday word of the line
 * already names one of the hand's fingers: another bone carries it in a name like that of a different finger (fingerFrame).
 * Same as secondary_bones.rs own_piece_name. */
function ownPieceName(line:string[],off:string[]):boolean{
  const read=(names:string[])=>names.map(n=>({words:fingerWords(n),frame:fingerFrame(n)})).filter(n=>n.words.length);
  const own=read(line),others=read(off),lineWords=new Set(own.flatMap(n=>n.words));
  const taken=new Set(others.filter(n=>n.words.some(w=>!lineWords.has(w))).flatMap(n=>n.frame));
  if(!own.every(n=>n.frame.some(part=>part.length>=3&&!taken.has(part))))return false;
  // The finger words of the bones named like a bone of a different finger.
  const alike=(a:string[],b:string[])=>a.length===b.length&&a.every((part,at)=>part===b[at]);
  const fingers=new Set(others.filter(n=>others.some(more=>alike(more.frame,n.frame)&&more.words.some(w=>!n.words.includes(w)))).flatMap(n=>n.words));
  if(!fingers.size&&!off.some(digitNamed))return true;
  return [...lineWords].every(w=>fingers.has(w));
}
/** Whether the main line `chain` of the piece `branch` hanging from the hand or foot `extremity` is a finger or toe: a bone of the
 * line is named as one (digitNamed); or the line carries an everyday finger word (EVERYDAY_DIGIT_HINTS) and another bone below
 * the hand or foot, off the line, carries a finger word the line does not (FINGER_NAME_HINTS), unless the line has a name of its
 * own (ownPieceName); or a name part of the line ends in zhi (PINYIN_EVERYDAY_DIGIT_HINTS) and a bone below the hand or foot outside the piece has such a part too. Same as
 * secondary_bones.rs digit_line. */
function digitLine(chain:Bone[],branch:string[],extremity:string,children:Map<string,string[]>):boolean{
  if(chain.some(b=>digitNamed(b.name)))return true;
  const lineWords=new Set(chain.flatMap(b=>fingerWords(b.name)));
  const everyday=[...lineWords].some(w=>EVERYDAY_DIGIT_HINTS.includes(w)),zhi=chain.some(b=>zhiNamed(b.name));
  if(!everyday&&!zhi)return false;
  const line=new Set(chain.map(b=>b.name)),piece=new Set(branch);
  // Every bone below the hand or foot.
  const below:string[]=[],seen=new Set([extremity]),following=[...(children.get(extremity)??[])];
  for(let at=0;at<following.length;at++){const name=following[at];if(seen.has(name))continue;seen.add(name);below.push(name);following.push(...(children.get(name)??[]));}
  const off=below.filter(n=>!line.has(n));
  return (everyday&&off.some(n=>fingerWords(n).some(w=>!lineWords.has(w)))&&!ownPieceName([...line],off))||(zhi&&below.some(n=>!piece.has(n)&&zhiNamed(n)));
}
/** Drape fans (deadlock-preparation wider_detection.rs DRAPE_FANS; switched on): single weighted end joints hung side by side
 * under a helper joint of a limb (drapeFans) are kept as one chain under the helper's other weighted child above them. The same
 * values as wider_detection.rs and secondary_bones.py (tests/wider_detection.rs reads these lines). */
export const DRAPE_FANS=true;
export const FAN_JOINTS=3;
export const FAN_SPAN=0.25;
export const FAN_LINE=0.15;
export const FAN_OFF_LIMB=0.5;
/** Drape fans: each fan joint and the joint it hangs from as a chain. A fan is at least FAN_JOINTS weighted end joints (no
 * children, no role) under one joint that is no role and whose nearest role ancestor is an arm or leg joint (LIMB_LINES); taken
 * by distance from that joint, their heads go down, lie on one line (each within FAN_LINE of the first-to-last span), span at
 * least FAN_SPAN torso lengths, and the last lies at least FAN_OFF_LIMB limb lengths from the limb's line. The chain hangs under
 * the joint's other weighted child (no role) nearest the first head and above it; with none, the fan stays as it is. Same as
 * secondary_bones.rs drape_fans. */
export function drapeFans(bones:Bone[],weighted:string[],sourceRoles:Partial<Record<string,string>>):Map<string,string>{
  const names=new Map(bones.map(b=>[b.name,b])),children=new Map<string,string[]>(),result=new Map<string,string>();
  for(const bone of bones){if(bone.parent)children.set(bone.parent,[...(children.get(bone.parent)??[]),bone.name]);}
  const roles=new Set(Object.values(sourceRoles).filter((n):n is string=>Boolean(n))),weights=new Set(weighted);
  const distance=(a:number[],b:number[])=>Math.sqrt((a[0]-b[0])**2+(a[1]-b[1])**2+(a[2]-b[2])**2);
  const offLine=(p:number[],start:number[],axis:number[])=>{const d=[p[0]-start[0],p[1]-start[1],p[2]-start[2]],along=d[0]*axis[0]+d[1]*axis[1]+d[2]*axis[2];
    return Math.sqrt(Math.max(0,d[0]*d[0]+d[1]*d[1]+d[2]*d[2]-along*along));};
  const pelvis=names.get(sourceRoles.pelvis??''),head=names.get(sourceRoles.head??'');
  if(!pelvis||!head)return result;
  const torso=distance(pelvis.position,head.position);
  if(torso<=1e-6)return result;
  const order=(a:string,b:string)=>a<b?-1:a>b?1:0;
  for(const parent of [...children.keys()].sort(order)){
    if(roles.has(parent)||!names.has(parent))continue;
    let cursor=names.get(parent)!.parent;const seen=new Set([parent]);
    while(cursor&&!roles.has(cursor)&&names.has(cursor)&&!seen.has(cursor)){seen.add(cursor);cursor=names.get(cursor)!.parent;}
    const limb=cursor?Object.keys(LIMB_LINES).find(r=>sourceRoles[r as keyof typeof sourceRoles]===cursor):undefined;
    if(!limb)continue;
    const at=names.get(parent)!.position,kids=children.get(parent)!;
    const leaves=kids.filter(c=>names.has(c)&&weights.has(c)&&!roles.has(c)&&!children.get(c)?.length)
      .map(c=>[distance(names.get(c)!.position,at),c] as const).sort((a,b)=>a[0]-b[0]||order(a[1],b[1])).map(([,c])=>c);
    if(leaves.length<FAN_JOINTS)continue;
    const points=leaves.map(c=>names.get(c)!.position);
    if(points.slice(1).some((b,i)=>b[2]>=points[i][2]))continue;
    const span=distance(points[0],points[points.length-1]);
    if(span<FAN_SPAN*torso)continue;
    const unit=[0,1,2].map(k=>(points[points.length-1][k]-points[0][k])/span);
    if(points.some(p=>offLine(p,points[0],unit)>FAN_LINE*span))continue;
    const [a,b]=LIMB_LINES[limb],first=names.get(sourceRoles[a as keyof typeof sourceRoles]??''),second=names.get(sourceRoles[b as keyof typeof sourceRoles]??'');
    if(!first||!second)continue;
    const size=distance(first.position,second.position);
    if(size<=1e-6)continue;
    const axis=[0,1,2].map(k=>(second.position[k]-first.position[k])/size);
    if(offLine(points[points.length-1],first.position,axis)<FAN_OFF_LIMB*size)continue;
    const above=kids.filter(c=>names.has(c)&&!leaves.includes(c)&&weights.has(c)&&!roles.has(c)&&names.get(c)!.position[2]>points[0][2]);
    if(!above.length)continue;
    const top=above.map(c=>[distance(names.get(c)!.position,points[0]),c] as const).sort((x,y)=>x[0]-y[0]||order(x[1],y[1]))[0][1];
    result.set(leaves[0],top);
    leaves.slice(1).forEach((lower,i)=>result.set(lower,leaves[i]));
  }
  return result;
}
/** Named as a collarbone (ASCII words as whole name parts, or anywhere from six letters). Same as secondary_bones.rs collarbone_named. */
const collarboneNamed=(name:string)=>{const words=tokens(name),n=name.toLowerCase();return COLLARBONE_HINTS.some(h=>isAscii(h)?words.includes(h)||(h.length>=6&&n.includes(h)):n.includes(h));};
/** Breasts carried by a joint (the wider detection). Same as secondary_bones.rs breast_hubs. */
function breastHubs(bones:Bone[],names:Map<string,Bone>,children:Map<string,string[]>,weighted:Set<string>,sourceRoles:Partial<Record<string,string>>,torso:number,floor:number,high:number):Set<string>{
  const roleNames=new Set(Object.values(sourceRoles).filter((n):n is string=>Boolean(n)));
  const parents=torsoChain(names,sourceRoles).filter(n=>n!==sourceRoles.pelvis);
  const bodies=(b:Bone)=>Boolean(b.physics?.dynamic_bodies?.length||b.physics?.kinematic_bodies?.length);
  const branch=(name:string)=>{const out=[name];for(let at=0;at<out.length&&out.length<=NAMED_BREAST_BONES;at++)out.push(...(children.get(out[at])??[]));return out;};
  const centres=new Map<string,Vec3>();
  for(const b of bones){
    if(!b.parent||!parents.includes(b.parent)||roleNames.has(b.name)||(children.get(b.name)??[]).length<2)continue;
    const all=branch(b.name),used=all.filter(n=>weighted.has(n)&&names.has(n));
    if(all.length>NAMED_BREAST_BONES||used.length<2||!all.every(n=>{const x=names.get(n);return x!==undefined&&!roleNames.has(n)&&!namedSecondary(n)&&!widerNamed(n)
      &&!rigidNamed(n)&&!namedButt(n)&&!collarboneNamed(n)&&!bodies(x)&&distance(x.position,b.position)<=NAMED_BREAST_REACH*torso;}))continue;
    centres.set(b.name,[0,1,2].map(k=>used.reduce((s,n)=>s+names.get(n)!.position[k],0)/used.length) as Vec3);
  }
  const forward=facing(names,children,sourceRoles),lateral=[-forward[1],forward[0]],output=new Set<string>();
  const place=(name:string)=>{const p=names.get(names.get(name)!.parent!)!.position,c=centres.get(name)!,d=[c[0]-p[0],c[1]-p[1]];
    return [d[0]*forward[0]+d[1]*forward[1],d[0]*lateral[0]+d[1]*lateral[1],c[2]];};
  for(const a of centres.keys()){
    const [fa,la,za]=place(a);let partners=0;
    for(const b of centres.keys()){if(b===a||names.get(b)!.parent!==names.get(a)!.parent)continue;const [fb,lb,zb]=place(b);
      if(Math.min(fa,fb)>=0.02*torso&&za>floor&&za<high&&zb>floor&&zb<high&&Math.abs(fa-fb)<=0.03*torso&&Math.abs(za-zb)<=0.03*torso
        &&la*lb<0&&Math.abs(la+lb)<=0.04*torso&&Math.abs(la-lb)>=0.06*torso&&Math.abs(la-lb)<=0.5*torso)partners++;}
    if(partners===1)output.add(a);
  }
  return output;
}
/** Breast bones: weighted, short, non-role children of a torso bone that are named as breasts (or carry a compact branch),
 * or form a mirrored pair in front of the chest in the upper torso, or a mirrored pair named Chest_L / Chest_R on the upper
 * chest (never on the pelvis, never a butt). `wider`: the wider detection's breast rule (breastHubs; collarbones and unnamed
 * pairs above the hubs are not breasts). */
function breastRoots(bones:Bone[],names:Map<string,Bone>,children:Map<string,string[]>,weighted:Set<string>,sourceRoles:Partial<Record<string,string>>,wider=false):Set<string>{
  const found=bodyPairOptions(bones,names,children,weighted,sourceRoles);if(!found)return new Set();
  const {options,torso,pelvis,high}=found,floor=breastFloor(names,sourceRoles,pelvis,high);
  const output=new Set(options.filter(b=>namedBreast(b.name)).map(b=>b.name));
  for(const name of branchedBreasts(bones,names,children,weighted,sourceRoles,torso))output.add(name);
  const unnamed=upperOptions(options,sourceRoles).filter(b=>!(wider&&collarboneNamed(b.name)));
  let pairs=mirroredPairs(unnamed,names,children,sourceRoles,torso,(forward,z)=>forward>=0.02*torso&&z>floor&&z<high);
  if(wider){
    const hubs=breastHubs(bones,names,children,weighted,sourceRoles,torso,floor,high);
    if(hubs.size){const top=Math.max(...[...hubs].map(n=>names.get(n)!.position[2]));pairs=new Set([...[...pairs].filter(n=>names.get(n)!.position[2]<=top),...hubs]);}
  }
  for(const name of pairs)output.add(name);
  for(const name of sidedChestPairs(bones,names,children,weighted,sourceRoles))output.add(name);
  return output;
}
/** Butt bones: short weighted children of a torso bone named as a butt, or a mirrored pair low on the hips that is not in front. */
function buttRoots(bones:Bone[],names:Map<string,Bone>,children:Map<string,string[]>,weighted:Set<string>,sourceRoles:Partial<Record<string,string>>,wider=false):Set<string>{
  const found=bodyPairOptions(bones,names,children,weighted,sourceRoles);if(!found)return new Set();
  const {options,torso,pelvis,high}=found,breasts=breastRoots(bones,names,children,weighted,sourceRoles,wider),hips=pelvis+0.25*(high-pelvis);
  const output=new Set(options.filter(b=>namedButt(b.name)).map(b=>b.name));
  for(const name of mirroredPairs(options,names,children,sourceRoles,torso,(forward,z)=>forward<=0.02*torso&&z>=pelvis-0.25*torso&&z<=hips))output.add(name);
  return new Set([...output].filter(n=>!breasts.has(n)&&!namedBreast(n)));
}
/** Detected butt bones (named, or a mirrored pair low on the hips). */
export function buttBones(bones:Bone[],weighted:string[],sourceRoles:Partial<Record<string,string>>,wider:boolean=WIDER_DETECTION):string[]{
  const names=new Map(bones.map(b=>[b.name,b])),children=new Map<string,string[]>();
  for(const bone of bones){if(bone.parent)children.set(bone.parent,[...(children.get(bone.parent)??[]),bone.name]);}
  return [...buttRoots(bones,names,children,new Set(weighted),sourceRoles,wider)].sort();
}
/** Breast pieces by name wherever they hang (also below a joint that is no torso bone): a bone named as a breast, no role,
 * whose parent is no bone named as a breast (a role may be; a breast's own tip is part of that breast), whose whole branch is as compact as a branched breast's (NAMED_BREAST_BONES, NAMED_BREAST_REACH, no role, every bone below it
 * named with a breast word and not as another part). A breast bone that carries anything else (a cape, a garment) is no breast
 * piece: it moves with that part. Same as secondary_bones.rs named_breast_pieces. */
function namedBreastPieces(bones:Bone[],names:Map<string,Bone>,children:Map<string,string[]>,sourceRoles:Partial<Record<string,string>>):Set<string>{
  const roleNames=new Set(Object.values(sourceRoles).filter((n):n is string=>Boolean(n)));
  const pelvis=names.get(sourceRoles.pelvis??''),head=names.get(sourceRoles.head??'');
  if(!pelvis||!head)return new Set();
  const torso=distance(pelvis.position,head.position);
  if(torso<=1e-6)return new Set();
  const compact=(bone:Bone)=>{const branch=[bone.name];for(let at=0;at<branch.length;at++){if(branch.length>NAMED_BREAST_BONES)return false;branch.push(...(children.get(branch[at])??[]));}
    return branch.every(n=>!roleNames.has(n)&&names.has(n)&&distance(names.get(n)!.position,bone.position)<=NAMED_BREAST_REACH*torso)
      &&branch.slice(1).every(n=>breastWord(n)&&!namedSecondary(n)&&!rigidNamed(n)&&!namedButt(n));};
  return new Set(bones.filter(b=>!roleNames.has(b.name)&&namedBreast(b.name)&&!(b.parent&&namedBreast(b.parent)&&!roleNames.has(b.parent))&&compact(b)).map(b=>b.name));
}
/** The bones that stay on the chest while breast motion is off or unset: every root a breast rule takes (breastRoots with and
 * without the wider detection, and namedBreastPieces), every bone below one, and every other bone (no role) whose weighted bones
 * below it, itself included, are all such bones (a joint the breasts hang from). None of them is a moving part then, not even
 * with the rig's own physics. Same as secondary_bones.rs still_breasts and secondary_bones.py still_breasts. */
function stillBreasts(bones:Bone[],names:Map<string,Bone>,children:Map<string,string[]>,weighted:Set<string>,sourceRoles:Partial<Record<string,string>>):Set<string>{
  const pending=[...breastRoots(bones,names,children,weighted,sourceRoles,false),...breastRoots(bones,names,children,weighted,sourceRoles,true),...namedBreastPieces(bones,names,children,sourceRoles)];
  const found=new Set<string>();
  while(pending.length){const n=pending.pop()!;if(found.size>4096||found.has(n))continue;found.add(n);pending.push(...(children.get(n)??[]));}
  const out=new Set([...found].filter(n=>names.has(n)));
  if(!out.size)return out;
  const roleNames=new Set(Object.values(sourceRoles).filter((n):n is string=>Boolean(n))),joints:string[]=[];
  for(const bone of bones){
    if(roleNames.has(bone.name)||out.has(bone.name))continue;
    const walk=[bone.name],seen=new Set<string>();let used=0,only=true;
    while(walk.length){const n=walk.pop()!;if(seen.size>4096||seen.has(n))continue;seen.add(n);
      if(weighted.has(n)){used++;only&&=out.has(n);}
      if(!only)break;walk.push(...(children.get(n)??[]));}
    if(only&&used>0)joints.push(bone.name);
  }
  for(const n of joints)out.add(n);
  return out;
}
/** The chest pair the check reports (the notices beside Breast motion): the breast bones (breastRoots with the wider
 * detection as switched) and the breast pieces by name (namedBreastPieces), sorted. Same as secondary_bones.rs
 * chest_pair_bones. */
export function chestPairBones(bones:Bone[],weighted:string[],sourceRoles:Partial<Record<string,string>>,wider:boolean=WIDER_DETECTION):string[]{
  const names=new Map(bones.map(b=>[b.name,b])),children=new Map<string,string[]>();
  for(const bone of bones){if(bone.parent)children.set(bone.parent,[...(children.get(bone.parent)??[]),bone.name]);}
  return [...new Set([...breastRoots(bones,names,children,new Set(weighted),sourceRoles,wider),...namedBreastPieces(bones,names,children,sourceRoles)])].sort();
}
/** stillBreasts: the bones no moving part may hold while breast motion is off or unset, sorted. */
export function stillBreastBones(bones:Bone[],weighted:string[],sourceRoles:Partial<Record<string,string>>):string[]{
  const names=new Map(bones.map(b=>[b.name,b])),children=new Map<string,string[]>();
  for(const bone of bones){if(bone.parent)children.set(bone.parent,[...(children.get(bone.parent)??[]),bone.name]);}
  return [...stillBreasts(bones,names,children,new Set(weighted),sourceRoles)].sort();
}
/** Saved moving-part roots that preparation leaves on the chest while Breast motion is off or unset (stillBreastBones; the
 * Rust and Python selection drop them, never as stale): the page does not report them as no longer detected. */
export function heldBreastRoots(bones:Bone[],weighted:string[],options:PreparationOptions):string[]{
  if(options.breast_motion===true)return [];
  const still=stillBreastBones(bones,weighted,options.source_roles??{});
  return (options.physics_roots??[]).filter(root=>still.includes(root));
}
/** The breast bones that move with Breast motion on: the roots a breast rule takes (stillBreastBones) that are moving parts
 * then, as `breastMotionOptions` keeps them. A named pair under a joint of its own that no rule moves is not among them.
 * Same as secondary_bones.rs (service.rs chest_pair_moves). */
export function movingBreasts(bones:Bone[],weighted:string[],options:PreparationOptions):string[]{
  const still=stillBreastBones(bones,weighted,options.source_roles??{});
  return physicsGroups(bones,weighted,{...options,breast_motion:true}).map(g=>g.root).filter(root=>still.includes(root));
}
/** Detected breast bones (named, or a mirrored pair in front of the chest). */
export function breastBones(bones:Bone[],weighted:string[],sourceRoles:Partial<Record<string,string>>,wider:boolean=WIDER_DETECTION):string[]{
  const names=new Map(bones.map(b=>[b.name,b])),children=new Map<string,string[]>();
  for(const bone of bones){if(bone.parent)children.set(bone.parent,[...(children.get(bone.parent)??[]),bone.name]);}
  return [...breastRoots(bones,names,children,new Set(weighted),sourceRoles,wider)].sort();
}
/** The model's own breast bones named Chest_L / Chest_R: the breast pairs found by their sided chest name, sorted.
 * Same as secondary_bones.rs own_chest_breasts. */
export function ownChestBreasts(bones:Bone[],weighted:string[],sourceRoles:Partial<Record<string,string>>):string[]{
  const names=new Map(bones.map(b=>[b.name,b])),children=new Map<string,string[]>();
  for(const bone of bones){if(bone.parent)children.set(bone.parent,[...(children.get(bone.parent)??[]),bone.name]);}
  return [...sidedChestPairs(bones,names,children,new Set(weighted),sourceRoles)].sort();
}
/** A short side piece of a hanging piece (the wider detection): the branch at `name` has at most SIDE_PIECE_BONES bones, none a
 * role, all within SIDE_PIECE_REACH torso lengths of the bone `start` it hangs from. Same as secondary_bones.rs side_piece. */
function sidePiece(name:string,start:string,names:Map<string,Bone>,children:Map<string,string[]>,roles:Set<string>,torso:number):boolean{
  const from=names.get(start);if(!from)return false;
  const branch=[name];for(let at=0;at<branch.length&&branch.length<=SIDE_PIECE_BONES;at++)branch.push(...(children.get(branch[at])??[]));
  return branch.length<=SIDE_PIECE_BONES&&branch.every(n=>!roles.has(n)&&names.has(n)&&distance(names.get(n)!.position,from.position)<=SIDE_PIECE_REACH*torso);
}
/** The main line of a hanging piece at `name` (the wider detection): from each bone it goes on to its only child, or to the one
 * child that is not a short side piece (sidePiece); it ends where every child is one. One joint may carry several children that
 * are not short side pieces (chains from one shared joint): each must then be such a line without another such joint, and the
 * line goes on along the one whose end lies farthest from `name` (the first of equals). Undefined for any other shape. Same as
 * secondary_bones.rs hanging_line. */
function hangingLine(name:string,names:Map<string,Bone>,children:Map<string,string[]>,roles:Set<string>,torso:number,split=true):string[]|undefined{
  const path=[name];let cursor=name;
  while(path.length<512){
    const kids=children.get(cursor)??[];
    if(kids.some(k=>!names.has(k)))return undefined;
    if(kids.length===1){cursor=kids[0];path.push(cursor);continue;}
    const long=kids.filter(k=>!sidePiece(k,cursor,names,children,roles,torso));
    if(!long.length)return path;
    if(long.length===1){cursor=long[0];path.push(cursor);continue;}
    if(!split)return undefined;
    const reach=(line:string[])=>distance(names.get(line[line.length-1])!.position,names.get(name)!.position);
    let far:string[]|undefined;
    for(const kid of long){const line=hangingLine(kid,names,children,roles,torso,false);if(!line)return undefined;if(!far||reach(line)>reach(far))far=line;}
    return [...path,...far!];
  }
  return undefined;
}
/** A piece hanging from the limb role `limb` (the wider detection) hangs and stands clear of the limb: the end of its main
 * line (`chain`) lies below its root by at least LIMB_HANG_SHARE of the line's length; every bone of the line after the root
 * lies at least LIMB_GAP limb lengths from the limb's line (LIMB_LINES) and its end at least LIMB_TIP_GAP; a root on the limb's line
 * lies within LIMB_GAP limb lengths of one of its joints (no twist or helper joint along the limb); from a hand or foot
 * it leaves the limb's direction by at least EXTREMITY_DEGREES and its line is no finger or toe (digitLine: a thumb leaves the
 * hand's direction too); and no bone of its `branch` belongs to a gun. Same as secondary_bones.rs limb_piece. */
function limbPiece(chain:Bone[],branch:string[],limb:string,names:Map<string,Bone>,children:Map<string,string[]>,sourceRoles:Partial<Record<string,string>>):boolean{
  const [a,b]=LIMB_LINES[limb],first=names.get(sourceRoles[a]??''),second=names.get(sourceRoles[b]??'');
  if(!first||!second)return false;
  const start=first.position,axis=[0,1,2].map(k=>second.position[k]-start[k]),size=Math.sqrt(axis.reduce((s,v)=>s+v*v,0));
  if(size<=1e-6)return false;
  const unit=axis.map(v=>v/size);
  const off=(p:Vec3)=>{const d=[0,1,2].map(k=>p[k]-start[k]),along=d.reduce((s,v,k)=>s+v*unit[k],0);return Math.sqrt(d.reduce((s,v,k)=>s+(v-along*unit[k])**2,0))/size;};
  const positions=chain.map(x=>x.position),length=positions.slice(1).reduce((s,p,i)=>s+distance(positions[i],p),0);
  const top=positions[0],end=positions[positions.length-1];
  if(length<=1e-6||top[2]-end[2]<LIMB_HANG_SHARE*length)return false;
  if(positions.slice(1).some(p=>off(p)<LIMB_GAP)||off(end)<LIMB_TIP_GAP)return false;
  // A root on the limb's line away from both of its joints is a twist or helper joint.
  const along=(p:Vec3)=>[0,1,2].reduce((s,k)=>s+(p[k]-start[k])*unit[k],0)/size;
  if(off(top)<LIMB_GAP&&along(top)>LIMB_GAP&&along(top)<1-LIMB_GAP)return false;
  if(limb.startsWith('hand_')||limb.startsWith('foot_')){
    const extremity=sourceRoles[limb];
    if(extremity===undefined||digitLine(chain,branch,extremity,children))return false;
    const d=[0,1,2].map(k=>end[k]-top[k]),n=Math.sqrt(d.reduce((s,v)=>s+v*v,0));
    if(n<=1e-9||Math.acos(Math.max(-1,Math.min(1,d.reduce((s,v,k)=>s+v*unit[k],0)/n)))*180/Math.PI<EXTREMITY_DEGREES)return false;
  }
  return !branch.some(n=>gunMarks(names.get(n)).length>0);
}
/** Unnamed hanging part: a non-role chain of at least three weighted bones on the pelvis/spine/chest/neck/head spanning a quarter of the torso.
 * `wider`: the wider detection (hangingLine, limbPiece): also on an arm or leg joint, with short side pieces or several chains
 * from one shared joint. */
function hangingChain(bone:Bone,names:Map<string,Bone>,children:Map<string,string[]>,weighted:Set<string>,sourceRoles:Partial<Record<string,string>>,wider=false):boolean{
  const roles=new Set(Object.values(sourceRoles).filter((n):n is string=>Boolean(n)));
  if(roles.has(bone.name)||!bone.parent)return false;
  const body=['pelvis','spine','chest','neck','head'].some(r=>sourceRoles[r]===bone.parent);
  const limb=wider&&!body?Object.keys(LIMB_LINES).find(r=>sourceRoles[r]===bone.parent):undefined;
  if(!body&&limb===undefined)return false;
  const pelvis=names.get(sourceRoles.pelvis??''),head=names.get(sourceRoles.head??'');if(!pelvis||!head)return false;
  const distance=(a:Vec3,b:Vec3)=>Math.sqrt(a.reduce((s,v,k)=>s+(v-b[k])**2,0)),torso=distance(pelvis.position,head.position);
  if(torso<=1e-6)return false;
  if(wider){
    const line=hangingLine(bone.name,names,children,roles,torso);if(!line)return false;
    const branch=[bone.name];for(let at=0;at<branch.length&&branch.length<=512;at++)branch.push(...(children.get(branch[at])??[]));
    const chain=line.map(n=>names.get(n)!);
    if(!(chain.length>=3&&chain.filter(b=>weighted.has(b.name)).length>=3&&!branch.some(n=>roles.has(n))&&distance(chain[0].position,chain[chain.length-1].position)>=0.25*torso))return false;
    return limb===undefined||limbPiece(chain,branch,limb,names,children,sourceRoles);
  }
  const chain=[bone];let cursor=bone.name;
  while(children.get(cursor)?.length){const next=children.get(cursor)!;if(next.length!==1||chain.length>=512||!names.has(next[0]))return false;cursor=next[0];chain.push(names.get(cursor)!);}
  return chain.length>=3&&chain.filter(b=>weighted.has(b.name)).length>=3&&!chain.some(b=>roles.has(b.name))&&distance(chain[0].position,chain[chain.length-1].position)>=0.25*torso;
}
/** Verified physics first; otherwise named, weighted chains with distinct pivots. Breast bones join only with breast motion on
 * (`breast_motion: false` also leaves source-physics breasts on the body; unset keeps the earlier behavior). */
/** The chest anchor of cloak_rules.rs (switched on). The same value as CHEST_ANCHOR in secondary_bones.py and
 * SWITCHES.chest_anchor in cloak_rules.rs (deadlock-preparation tests/cloak_rules.rs reads this line). */
export const CHEST_ANCHOR=true;
export const CHEST_HANG_DEGREES=30;
export const CHEST_SHOULDER_SHARE=0.5;
/** The chest's source and hero bones when the group rooted at root, found under the upper arm of role, is carried by
 * the chest instead: its root lies in the upper half of the upper arm, it hangs within CHEST_HANG_DEGREES of straight
 * down and reaches below that side's hand (same as cloak_rules.rs chest_carrier). Undefined keeps the arm. */
function chestCarrier(role:string,root:string,used:string[],names:Map<string,Bone>,sourceRoles:Partial<Record<string,string>>,targetRoles:Partial<Record<string,string>>):[string,string]|undefined{
  if(!role.startsWith('upperarm_'))return undefined;
  const side=role.slice('upperarm_'.length),p=(n:string|undefined)=>n===undefined?undefined:names.get(n)?.position;
  const r=p(root),shoulder=p(sourceRoles['upperarm_'+side]),elbow=p(sourceRoles['forearm_'+side]),hand=p(sourceRoles['hand_'+side]);
  if(!r||!shoulder||!elbow||!hand)return undefined;
  let lowest:Vec3|undefined;for(const n of used){const q=p(n);if(q&&(!lowest||q[2]<lowest[2]))lowest=q;}
  const low=lowest??r;
  const d=[low[0]-r[0],low[1]-r[1],low[2]-r[2]],l=Math.sqrt(d[0]*d[0]+d[1]*d[1]+d[2]*d[2]);
  const down=l>1e-9?Math.acos(Math.max(-1,Math.min(1,-d[2]/l)))*180/Math.PI:180;
  const a=[elbow[0]-shoulder[0],elbow[1]-shoulder[1],elbow[2]-shoulder[2]];
  const along=((r[0]-shoulder[0])*a[0]+(r[1]-shoulder[1])*a[1]+(r[2]-shoulder[2])*a[2])/Math.max(a[0]*a[0]+a[1]*a[1]+a[2]*a[2],1e-12);
  if(!(down<=CHEST_HANG_DEGREES&&low[2]<hand[2]&&along<CHEST_SHOULDER_SHARE))return undefined;
  const chest=sourceRoles.chest,target=targetRoles.chest;
  return chest&&target?[chest,target]:undefined;
}
/** `wider`: the wider moving-part detection (WIDER_DETECTION). `fans`: drape fans (DRAPE_FANS): each fan's joints are kept as
 * the chain drapeFans gives; whether a joint is a moving part is judged on the model's own joints, so the joint a fan hangs from
 * never becomes a moving part by it. */
export function physicsGroups(bones:Bone[],weighted:string[],options:PreparationOptions,chestAnchor:boolean=CHEST_ANCHOR,wider:boolean=WIDER_DETECTION,fans:boolean=DRAPE_FANS):PhysicsGroup[]{
  const names=new Map(bones.map(b=>[b.name,b])),sourceRoles=options.source_roles??{},targetRoles=options.target_roles??{};
  if(names.size!==bones.length)return [];
  const children=new Map<string,string[]>();for(const bone of bones){if(bone.parent)children.set(bone.parent,[...(children.get(bone.parent)??[]),bone.name]);}
  const physical=new Set(bones.filter(b=>b.physics?.policy===PHYSICS_BINDING_POLICY&&Array.isArray(b.physics.dynamic_bodies)&&b.physics.dynamic_bodies.length&&b.physics.dynamic_bodies.every(n=>typeof n==='string'&&n.length)).map(b=>b.name));
  const weightedSet=new Set(weighted),breasts=options.breast_motion,breastSet=breastRoots(bones,names,children,weightedSet,sourceRoles,wider);
  const butts=options.butt_motion,buttSet=buttRoots(bones,names,children,weightedSet,sourceRoles,wider);
  // With breast motion off or unset no breast rule's bone moves, also with the rig's own physics.
  const still=breasts===true?new Set<string>():stillBreasts(bones,names,children,weightedSet,sourceRoles);
  for(const n of still)physical.delete(n);
  if(butts===false)for(const n of buttSet)physical.delete(n);
  const verified=new Set(physical);
  const moved=fans?drapeFans(bones,weighted,sourceRoles):new Map<string,string>(),chainedParent=(n:string)=>moved.get(n)??names.get(n)?.parent;
  const chained=new Map<string,string[]>();for(const bone of bones){const parent=chainedParent(bone.name);if(parent)chained.set(parent,[...(chained.get(parent)??[]),bone.name]);}
  for(const bone of bones.filter(b=>(namedSecondary(b.name)||(wider&&widerNamed(b.name))||hangingChain(b,names,children,weightedSet,sourceRoles,wider)||gunCharm(b,names,children,sourceRoles))&&!rigidNamed(b.name)&&!ringChain(b,names,children,sourceRoles)&&!breastSet.has(b.name)&&!still.has(b.name)&&!(butts===false&&buttSet.has(b.name)))){
    const branch=new Set<string>(),pending=[bone.name];let invalid=false;
    while(pending.length){const n=pending.pop()!;if(branch.has(n)||branch.size>=512){invalid=true;break;}branch.add(n);pending.push(...(chained.get(n)??[]));}
    if(invalid||[...branch].some(n=>verified.has(n)||Object.values(sourceRoles).includes(n)||Boolean(names.get(n)?.physics?.dynamic_bodies?.length||names.get(n)?.physics?.kinematic_bodies?.length)))continue;
    const used=weighted.filter(n=>branch.has(n)).map(n=>names.get(n)!);
    if(used.length>=2&&used.slice(1).some(b=>b.position.reduce((s,v,k)=>s+(v-used[0].position[k])**2,0)>1e-10))physical.add(bone.name);
  }
  // A breast (or butt) is usually one weighted bone; it moves as a whole.
  for(const [enabled,found] of [[breasts===true,breastSet],[butts===true,buttSet]] as const){if(!enabled)continue;
    for(const root of found){const p=names.get(root)?.physics;if(!(p?.dynamic_bodies?.length||p?.kinematic_bodies?.length))physical.add(root);}}
  const roles=new Set(Object.values(sourceRoles)),weights=new Set(weighted),groups:PhysicsGroup[]=[];
  for(const root of [...physical].sort()){
    let cursor=chainedParent(root),anchor:string|undefined,dynamicParent=false,invalid=false;const seen=new Set([root]);
    while(cursor){if(seen.has(cursor)||!names.has(cursor)){invalid=true;break;}seen.add(cursor);dynamicParent||=physical.has(cursor);if(!anchor&&roles.has(cursor))anchor=cursor;cursor=chainedParent(cursor);}
    if(invalid||dynamicParent||!anchor)continue;
    const branch:string[]=[],pending=[root];
    while(pending.length){const name=pending.shift()!;if(branch.includes(name)||branch.length>=512){invalid=true;break;}branch.push(name);pending.push(...bones.filter(b=>chainedParent(b.name)===name).map(b=>b.name).sort());}
    if(invalid||branch.some(n=>roles.has(n)))continue;
    const used=branch.filter(n=>weights.has(n)).sort(),role=Object.keys(sourceRoles).find(r=>sourceRoles[r as keyof typeof sourceRoles]===anchor) as keyof typeof targetRoles|undefined,destination=role?targetRoles[role]:undefined;
    const carrier=used.length&&destination&&chestAnchor&&role?chestCarrier(role,root,used,names,sourceRoles,targetRoles):undefined;
    if(used.length&&destination)groups.push({root,source_anchor:carrier?carrier[0]:anchor,target_anchor:carrier?carrier[1]:destination,source_bones:branch,weighted_bones:used});
  }
  // Moving parts on a gun that is left out go with it (as in secondary_bones.rs selection_for).
  const removed=removedGuns(options,bones);
  return removed.length?groups.filter(g=>!removed.some(id=>hangsFromGun(g.root,bones,sourceRoles,id))):groups;
}
/** Moving parts on a gun that is left out are dropped from the kept groups; choosing the gun again keeps them again
 * (when motion is automatic). `values` is the Gun tab's change; the result adds the matching physics roots. */
export function gunChoiceOptions(bones:Bone[],weighted:string[],options:PreparationOptions,values:Partial<PreparationOptions>):Partial<PreparationOptions>{
  const next={...options,...values},before=removedGuns(options,bones),after=removedGuns(next,bones),roles=next.source_roles??{};
  const same=before.length===after.length&&before.every(id=>after.includes(id));
  if(same||!next.preserve_physics_bones)return values;
  const on=(ids:string[])=>(root:string)=>ids.some(id=>hangsFromGun(root,bones,roles,id));
  const gone=after.filter(id=>!before.includes(id)),back=before.filter(id=>!after.includes(id));
  let roots=(next.physics_roots??[]).filter(root=>!on(gone)(root));
  if(back.length&&next.automatic_secondary_motion){
    const returning=physicsGroups(bones,weighted,{...next,physics_roots:roots}).map(g=>g.root).filter(root=>on(back)(root)&&!roots.includes(root));
    roots=[...roots,...returning];
  }
  const unchanged=roots.length===(next.physics_roots??[]).length&&roots.every((root,i)=>root===(next.physics_roots??[])[i]);
  return unchanged?values:{...values,physics_roots:roots};
}
/** Groups hanging from a gun get the light charm part type, kept butt bones (butt motion on) the butt part type, and the
 * model's own breast bones named Chest_L / Chest_R (ownChestBreasts, kept with breast motion on) the breast part type, unless
 * a type was already chosen. Preparation types those breasts the same way (secondary_bones.rs own_breast_kinds). */
function withCharmKinds(bones:Bone[],weighted:string[],options:PreparationOptions,groups:PhysicsGroup[]):PreparationOptions{
  const roles=options.source_roles??{},kinds=options.physics_kinds??{};
  const kept=groups.map(g=>g.root).filter(root=>options.physics_roots?.includes(root)&&!kinds[root]);
  const charms=kept.filter(root=>hangsFromGun(root,bones,roles));
  const butts=options.butt_motion===true?kept.filter(root=>!charms.includes(root)&&buttBones(bones,groups.flatMap(g=>g.weighted_bones),roles).includes(root)):[];
  const own=options.breast_motion===true?ownChestBreasts(bones,weighted,roles):[];
  const breasts=kept.filter(root=>!charms.includes(root)&&!butts.includes(root)&&own.includes(root));
  const added=[...charms.map(root=>[root,'charm']),...butts.map(root=>[root,'butt']),...breasts.map(root=>[root,'breast'])];
  return added.length?{...options,physics_kinds:{...kinds,...Object.fromEntries(added)}}:options;
}
/** New models keep every detected group. When automatic motion is already on, groups detected for the
 * first time (for example after detection improves) are added; groups you were shown and left off stay off. `wider`: the
 * wider moving-part detection (WIDER_DETECTION): with it, a breast pair detected for the first time in a project with
 * breast motion on is added with the breast part type, as turning breast motion on gives it (breastMotionOptions). */
export function automaticPhysicsOptions(bones:Bone[],weighted:string[],options:PreparationOptions,wider:boolean=WIDER_DETECTION):PreparationOptions{
  if(options.preserve_physics_bones===false)return options;
  const groups=physicsGroups(bones,weighted,options,CHEST_ANCHOR,wider);
  // A new model starts with butt motion off (projects from before it existed keep their saved groups).
  if(options.preserve_physics_bones===undefined){
    const fresh=options.butt_motion===undefined?{...options,butt_motion:false}:options,kept=physicsGroups(bones,weighted,fresh,CHEST_ANCHOR,wider);
    return kept.length?withCharmKinds(bones,weighted,{...fresh,preserve_physics_bones:true,physics_roots:kept.map(g=>g.root),automatic_secondary_motion:true},kept):fresh;
  }
  if(!options.automatic_secondary_motion)return options;
  const roots=options.physics_roots??[],offered=new Set(Array.isArray(options.physics_offered)?options.physics_offered.filter((n):n is string=>typeof n==='string'):roots);
  // A project that uses the added breast bones keeps them: the model's own Chest_L / Chest_R pair is only suggested
  // (ownBreastsSuggestion), never kept by itself. Once it uses its own pair, the added bones that an inspection made
  // before the switch still shows never come back by themselves either.
  const own=ownChestBreasts(bones,weighted,options.source_roles??{});
  const held=usesGeneratedBreasts(options)?own:options.breast_motion===true&&own.some(root=>roots.includes(root))?GENERATED_BREAST_BONES:[];
  const fresh=groups.map(g=>g.root).filter(root=>!offered.has(root)&&!roots.includes(root)&&!held.includes(root));
  const next=withCharmKinds(bones,weighted,fresh.length?{...options,physics_roots:[...roots,...fresh]}:options,groups);
  if(!wider||options.breast_motion!==true)return next;
  const breasts=breastBones(bones,weighted,options.source_roles??{},true),kinds=next.physics_kinds??{};
  const typed=fresh.filter(root=>breasts.includes(root)&&!kinds[root]);
  return typed.length?{...next,physics_kinds:{...kinds,...Object.fromEntries(typed.map(root=>[root,'breast']))}}:next;
}
/** The breast bones the builder adds in Blender (resources/blender/breast_bones.py NAMES). */
export const GENERATED_BREAST_BONES=['DMB_Breast_L','DMB_Breast_R'];
/** A project uses breast bones added by the builder: breast motion is on and the kept moving parts (`physics_roots`) hold
 * DMB_Breast_L or DMB_Breast_R. Same as secondary_bones.rs uses_generated_breasts. */
export const usesGeneratedBreasts=(options:PreparationOptions)=>options.breast_motion===true&&(options.physics_roots??[]).some(root=>GENERATED_BREAST_BONES.includes(root));
/** The model's own breast bones (Chest_L / Chest_R) to suggest instead of the added ones: a project that uses the added
 * breast bones (usesGeneratedBreasts) on a rig that has its own pair (ownChestBreasts). Empty otherwise. Nothing changes by
 * itself: preparation keeps adding the bones until the user switches (switchToOwnBreasts). */
export function ownBreastsSuggestion(bones:Bone[],weighted:string[],options:PreparationOptions):string[]{
  return usesGeneratedBreasts(options)?ownChestBreasts(bones,weighted,options.source_roles??{}):[];
}
/** The held inspection added breast bones while the choices now keep the model's own Chest_L / Chest_R pair with breast
 * motion and no longer the added bones (after switchToOwnBreasts): the source must be checked again, which adds none. */
export function staleAddedBreasts(analysis:PreparationAnalysis,options:PreparationOptions):boolean{
  if(!analysis.breast_generation||options.breast_motion!==true||usesGeneratedBreasts(options))return false;
  const kept=options.physics_roots??[];
  return ownChestBreasts(analysis.analysis.bones,analysis.analysis.weighted_bones,options.source_roles??{}).some(root=>kept.includes(root));
}
/** The side word of a sided chest name ('L' or 'R'), or null. */
function chestSide(name:string):'L'|'R'|null{
  const w=tokens(name).find(t=>SIDE_WORDS.includes(t));
  return w===undefined?null:w==='l'||w==='left'?'L':'R';
}
/** Switches a project from the added breast bones to the model's own (`own`, from ownBreastsSuggestion), in one write:
 * the own pair is kept (in the added bones' places in `physics_roots`) and typed as breasts unless a type was chosen; the
 * added pair leaves the kept roots, the offered list, the part types, the joint matches and their anchors; the Physics
 * page's own choices for the added bones (`secondary_motion` roots, profiles and part types) move to the own bones of the
 * same side. The next check then adds no breast bones. */
export function switchToOwnBreasts(project:Project,own:string[]):Project{
  const options=project.preparation_options as PreparationOptions;
  const bySide=new Map(own.map(name=>[chestSide(name),name] as const));
  const rename=(root:string)=>GENERATED_BREAST_BONES.includes(root)?bySide.get(root.endsWith('_L')?'L':'R')??null:root;
  const generated=(root:string)=>GENERATED_BREAST_BONES.includes(root);
  const renamed=(roots:string[])=>{const out:string[]=[];for(const root of roots){const next=rename(root);if(next&&!out.includes(next))out.push(next);}return out;};
  const roots=renamed(options.physics_roots??[]);
  for(const name of own)if(!roots.includes(name))roots.push(name);
  const kinds:Record<string,string>=Object.fromEntries(Object.entries(options.physics_kinds??{}).filter(([root])=>!generated(root)));
  for(const name of own)if(!kinds[name])kinds[name]='breast';
  const next:PreparationOptions={...options,physics_roots:roots,physics_kinds:kinds,reviewed:false};
  if(Array.isArray(options.physics_offered)){const offered=options.physics_offered.filter(root=>typeof root!=='string'||!generated(root));for(const name of own)if(!offered.includes(name))offered.push(name);next.physics_offered=offered;}
  for(const key of ['mapping','mapping_anchors'] as const){const map=options[key];if(map)next[key]=Object.fromEntries(Object.entries(map).filter(([name])=>!generated(name))) as typeof map;}
  const choice=project.customization.secondary_motion;
  let customization=project.customization;
  if(choice){
    const motion:SecondaryMotionChoices={...choice};
    if(choice.roots)motion.roots=renamed(choice.roots);
    for(const key of ['profiles','part_kinds'] as const){
      const map=choice[key];if(!map)continue;
      // The added bone's setting is the one in use: it wins over a leftover one of the own bone.
      const entries=Object.entries(map),out:Record<string,unknown>={};
      for(const [root,value] of [...entries.filter(([r])=>!generated(r)),...entries.filter(([r])=>generated(r))]){const name=rename(root);if(name)out[name]=value;}
      (motion as Record<string,unknown>)[key]=out;
    }
    customization={...customization,secondary_motion:motion};
  }
  return {...project,preparation_options:next as Project['preparation_options'],customization};
}
/** The most moving-part bones one preparation keeps, all kept groups together (the Moving parts tab counts against it;
 * Prepare model's own check decides). The same number is MAX_KEPT_BONES in secondary_bones.rs and secondary_bones.py
 * (deadlock-preparation tests/kept_bone_limit.rs reads this line). The 512-step chain walks above are a separate bound. */
export const MAX_KEPT_BONES=1024;
export function keptPhysicsBones(groups:PhysicsGroup[],options:PreparationOptions):Set<string>{
  return new Set(options.preserve_physics_bones?groups.filter(g=>options.physics_roots?.includes(g.root)).flatMap(g=>g.source_bones):[]);
}
/** The most kept groups automatic motion moves (kept bones without it have no such limit; Prepare model's review and
 * Analyze check it). The same number is MAX_KEPT_GROUPS in secondary_bones.rs and secondary_bones.py
 * (deadlock-preparation tests/kept_bone_limit.rs reads this line). */
export const MAX_KEPT_GROUPS=1024;
/** The name stem of a group's root: without its trailing digits and separators (_ . - and space), or the whole root when
 * nothing else is left. A number before a side mark (SIDE_WORDS, 左, 右) goes too and the mark stays, so left and right are
 * two stems (Sleeve10_0.R is Sleeve.R). Same as secondary_bones.rs group_stem (shared cases in
 * tests/fixtures/group-stems.json). */
export function groupStem(root:string):string{
  const bare=(name:string)=>name.replace(/[0-9_.\- ]+$/,''),stem=bare(root);
  if(!stem)return root;
  const mark=/[0-9]([^0-9]*)$/.exec(stem)?.[1]??'',word=mark.replace(/^[_.\- [\]()]+|[_.\- [\]()]+$/g,'').toLowerCase();
  if(![...SIDE_WORDS,'左','右'].includes(word))return stem;
  const name=bare(stem.slice(0,stem.length-mark.length));
  return name?name+mark:stem;
}
/** Groups with one anchor bone and one name stem, as the review's message names them. */
export interface GroupFamily {anchor:string;stem:string;roots:string[]}
/** The families of `groups`, the largest first, then by stem and anchor (as secondary_bones.rs group_families). */
export function groupFamilies(groups:PhysicsGroup[]):GroupFamily[]{
  const families=new Map<string,GroupFamily>();
  for(const g of groups){const stem=groupStem(g.root),key=JSON.stringify([stem,g.target_anchor]);
    const family=families.get(key)??{anchor:g.target_anchor,stem,roots:[]};family.roots.push(g.root);families.set(key,family);}
  const order=(a:string,b:string)=>a<b?-1:a>b?1:0;
  return [...families.values()].sort((a,b)=>b.roots.length-a.roots.length||order(a.stem,b.stem)||order(a.anchor,b.anchor));
}
/** Optional breast motion, off by default. Turning it on keeps the detected breast bones as moving parts with the gentle
 * breast part type (other groups are unchanged); turning it off returns them to the body. Convert again afterwards. */
/** Names of breast bones the builder adds in Blender (resources/blender/breast_bones.py). */
export const GENERATED_BREAST_PREFIX='DMB_Breast_';
export function breastMotionOptions(bones:Bone[],weighted:string[],options:PreparationOptions,enabled:boolean):PreparationOptions{
  // Every bone a breast rule takes (stillBreastBones), so a pair kept only by the rig's own physics comes back with it too.
  const breasts=stillBreastBones(bones,weighted,options.source_roles??{});
  const roots=(options.physics_roots??[]).filter(r=>!breasts.includes(r));
  const kinds=Object.fromEntries(Object.entries(options.physics_kinds??{}).filter(([root])=>!breasts.includes(root)));
  const next:PreparationOptions={...options,breast_motion:enabled,physics_roots:roots,physics_kinds:kinds,reviewed:false};
  if(!enabled){
    // Breast bones the builder added go back to the chest until the next inspection removes them.
    const chest=options.target_roles?.chest??options.target_roles?.spine,added=bones.map(b=>b.name).filter(n=>n.startsWith(GENERATED_BREAST_PREFIX));
    return chest&&added.length?{...next,mapping:{...options.mapping,...Object.fromEntries(added.map(n=>[n,chest]))}}:next;
  }
  const added=physicsGroups(bones,weighted,next).map(g=>g.root).filter(root=>breasts.includes(root));
  const kept=options.preserve_physics_bones===undefined?physicsGroups(bones,weighted,next).map(g=>g.root):[...roots,...added];
  return {...next,preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:kept,physics_kinds:{...kinds,...Object.fromEntries(added.map(root=>[root,'breast']))}};
}
/** Optional butt motion, off by default and separate from breast motion. Turning it on keeps the detected butt bones as
 * moving parts with their own gentle bounce (part type butt); turning it off returns them to the hips. Convert again afterwards. */
export function buttMotionOptions(bones:Bone[],weighted:string[],options:PreparationOptions,enabled:boolean):PreparationOptions{
  const butts=buttBones(bones,weighted,options.source_roles??{});
  const roots=(options.physics_roots??[]).filter(r=>!butts.includes(r));
  const kinds=Object.fromEntries(Object.entries(options.physics_kinds??{}).filter(([root])=>!butts.includes(root)));
  const next:PreparationOptions={...options,butt_motion:enabled,physics_roots:roots,physics_kinds:kinds,reviewed:false};
  if(!enabled)return next;
  const added=physicsGroups(bones,weighted,next).map(g=>g.root).filter(root=>butts.includes(root));
  const kept=options.preserve_physics_bones===undefined?physicsGroups(bones,weighted,next).map(g=>g.root):[...roots,...added];
  return {...next,preserve_physics_bones:true,automatic_secondary_motion:true,physics_roots:kept,physics_kinds:{...kinds,...Object.fromEntries(added.map(root=>[root,'butt']))}};
}
