//! Existing physics bindings authorize reviewed ordinary bone branches only.
//! No new runtime flags, simulation or motion are generated here.
use crate::{algorithms::Bone, invalid, Result};
use deadlock_project::PreparationOptions;
use deadlock_skeleton::{extensions, transforms::{self, PreparedBone}, Skeleton};
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const PREFIX: &str = deadlock_skeleton::aliases::KEPT_PREFIX;
pub const POLICY: &str = "preserve-source-physics-bones-v1";
pub const BINDING_POLICY: &str = "verified-rigid-body-bone-binding-v1";
/// Keep in sync with secondary_bones.py and src/preparation/secondary-bones.ts.
pub const HINTS: [&str; 28] = ["hair","ponytail","braid","ribbon","streamer","skirt","cloth","cape","tail","robe","sash","scarf","shawl","mantle","cloak","tassel","veil",
    "髪","发","髮","尻尾","しっぽ","耳","リボン","裙","マント","スカート","スカーフ"];
/// Rigid head and body accessories. Hair and ear names do not make these move
/// (hairpin, hair ornament, 髪飾り, ear ornament); other motion names such as
/// ribbon or tassel still win. Keep in sync with secondary_bones.py and
/// src/preparation/secondary-bones.ts.
pub const RIGID_HINTS: [&str; 38] = ["halo","hat","cap","pin","pins","clip","clips","crown","tiara","circlet","horn","horns","helmet","helm","glasses","goggles","goggle","spectacles","visor","mask","earring","earrings","piercing","hairpin","hairclip","barrette","hairband","headband","ornament","accessory","acc",
    "飾","冠","帽","角","眼鏡","メガネ","輪"];
/// Breast bones move only when breast motion is turned on.
pub const BREAST_HINTS: [&str; 7] = ["breast","bust","boob","pectoral","oppai","おっぱい","乳"];
/// Breast names in pinyin, spelled by whole name parts in a row (XiongBu.L,
/// xiong_bu_l, Xiongbu_R; never inside another word). 乳房 (rufang) is a breast
/// on its own; 胸 and 胸部 (xiong, xiongbu) also name the chest, so like 胸
/// they count only with a side, which must follow them directly (xiong_L_0,
/// XiongBu_R; not XiongMao_L) or come directly before them when they end the
/// name (L_XiongBu, R_Xiong_Bu_01; not L_XiongMao, L_Xiong_Spine). Keep in
/// sync with secondary_bones.py and src/preparation/secondary-bones.ts.
pub const PINYIN_BREAST_HINTS: [&str; 1] = ["rufang"];
pub const PINYIN_SIDED_BREAST_HINTS: [&str; 2] = ["xiong","xiongbu"];
const SIDE_WORDS: [&str; 4] = ["l","r","left","right"];
/// A breast at a branch: a named breast bone may carry more bones than the
/// three of `body_pair_options` (a rig whose breast has a base bone and a ring
/// of surface bones), up to this many, all within `NAMED_BREAST_REACH` torso
/// lengths of it and none named as another part (a ribbon or cape on the
/// breast makes it a carrier, not a breast).
pub const NAMED_BREAST_BONES: usize = 24;
pub const NAMED_BREAST_REACH: f64 = 0.4;
/// Butt bones move only when butt motion is turned on (off by default). ASCII
/// words match whole name parts (Butt_L, glute_r; not Button); 尻 also counts
/// on its own, but never inside 尻尾 (tail). Keep in sync with
/// secondary_bones.py and src/preparation/secondary-bones.ts.
pub const BUTT_HINTS: [&str; 16] = ["butt","buttock","buttocks","glute","glutes","gluteus","booty","bum","ass","pigu","tunbu",
    "臀","屁股","お尻","おしり","ケツ"];
/// The pinyin butt words also match as whole name parts in a row, so joined
/// syllables count (PiGu_L, Tun_Bu_R; not PiGuan). Only these two: a run of
/// the English words would find "bum" in XiongBu_M. Keep in sync with
/// secondary_bones.py and src/preparation/secondary-bones.ts.
pub const PINYIN_BUTT_HINTS: [&str; 2] = ["pigu","tunbu"];
/// Charms and other small hanging pieces, matched without separators (Key_Chain
/// is keychain). They move anywhere and override the rigid accessory words (a
/// dangle earring moves). Keep in sync with secondary_bones.py and
/// src/preparation/secondary-bones.ts.
pub const CHARM_HINTS: [&str; 18] = ["charm","keychain","keyring","pendant","lanyard","dangle",
    "チャーム","キーホルダー","ペンダント","根付","挂件","掛件","吊坠","吊墜","挂坠","掛墜","吊饰","吊飾"];
/// Straps count as charms only when they hang from a gun bone.
pub const GUN_STRAP_HINTS: [&str; 2] = ["strap","ストラップ"];
/// Moving gun parts (slide, magazine, trigger ...) are never charms.
pub const GUN_PART_HINTS: [&str; 49] = ["slide","mag","magazine","clip","bullet","bullets","shell","shells","ammo","round","rounds","cartridge",
    "casing","trigger","hammer","bolt","barrel","muzzle","cylinder","chamber","breech","sight","sights","scope","stock","grip","handle","safety",
    "lever","pump","drum","receiver","rail","laser","silencer","suppressor","bayonet","blade","spring","guard","hopper",
    "弾","弹","マガジン","スライド","トリガー","引き金","銃口","枪口"];
fn tokens(name:&str)->Vec<String> {
    // Split on separators and camel case: HatBrim_L -> hat, brim, l.
    let mut out=vec![];let mut word=String::new();let mut previous_lower=false;
    for c in name.chars() {
        if !c.is_alphanumeric() {if !word.is_empty(){out.push(std::mem::take(&mut word).to_lowercase());}previous_lower=false;continue;}
        if c.is_uppercase()&&previous_lower&&!word.is_empty(){out.push(std::mem::take(&mut word).to_lowercase());}
        previous_lower=c.is_lowercase()||c.is_ascii_digit();word.push(c);
    }
    if !word.is_empty(){out.push(word.to_lowercase());}
    out.into_iter().map(|t|t.trim_end_matches(|c:char|c.is_ascii_digit()).to_owned()).filter(|t|!t.is_empty()).collect()
}
pub fn rigid_named(name:&str)->bool {
    let words=tokens(name);let n=name.to_lowercase();
    let rigid=RIGID_HINTS.iter().any(|h|if h.is_ascii(){words.iter().any(|w|w==h)||(h.len()>=6&&n.contains(h))}else{n.contains(h)});
    // Moving names other than hair and ears keep their motion (a ribbon on a hat).
    let moving=HINTS.iter().filter(|h|!["hair","髪","发","髮","耳"].contains(h)).any(|h|n.contains(h))||charm_named(name);
    rigid&&!moving
}
pub fn charm_named(name:&str)->bool {
    let n:String=name.to_lowercase().chars().filter(|c|c.is_alphanumeric()).collect();
    CHARM_HINTS.iter().any(|h|n.contains(h))
}
fn gun_part_named(name:&str)->bool {
    let words=tokens(name);let n=name.to_lowercase();
    GUN_PART_HINTS.iter().any(|h|if h.is_ascii(){words.iter().any(|w|w==h)}else{n.contains(h)})
}
/// Bones of a gun candidate carry the candidate ids under `weapon` (see
/// `weapon::mark_gun_bones`).
fn gun_marks(bone:&Bone)->Vec<&str> {
    bone.details.get("weapon").and_then(|v|v.as_array()).map(|a|a.iter().filter_map(|v|v.as_str()).collect()).unwrap_or_default()
}
/// Charms on a gun: a chain hanging from a bone of a gun candidate. Two to four
/// bones in one line whose tip hangs below their top by at least 40% of their
/// length, without gun-part names (slide, magazine, trigger); a strap hanging from
/// the gun qualifies in any shape.
fn gun_charm(bone:&Bone,names:&BTreeMap<&str,&Bone>,children:&BTreeMap<&str,Vec<&str>>,source_roles:&BTreeMap<String,String>)->bool {
    let roles:BTreeSet<&str>=source_roles.values().map(String::as_str).collect();
    let Some(parent)=bone.parent.as_deref().and_then(|p|names.get(p)) else {return false;};
    if roles.contains(bone.name.as_str())||roles.contains(parent.name.as_str())||gun_marks(parent).is_empty() {return false;}
    let lower=bone.name.to_lowercase();
    if GUN_STRAP_HINTS.iter().any(|h|lower.contains(h)) {return true;}
    let distance=|a:&[f64;3],b:&[f64;3]|(0..3).map(|k|(a[k]-b[k]).powi(2)).sum::<f64>().sqrt();
    let mut chain=vec![bone];let mut cursor=bone.name.as_str();
    while let Some(next)=children.get(cursor) {
        if next.len()!=1||chain.len()>4 {return false;}
        cursor=next[0];let Some(child)=names.get(cursor) else {return false;};chain.push(child);
    }
    let path:f64=chain.windows(2).map(|w|distance(&w[0].position,&w[1].position)).sum();
    (2..=4).contains(&chain.len())&&path>1e-6&&!chain.iter().any(|b|roles.contains(b.name.as_str())||gun_part_named(&b.name))
        &&chain[0].position[2]-chain[chain.len()-1].position[2]>=0.4*path
}
/// Whether the moving part at `root` hangs from the gun candidate `gun`: a bone
/// between the root and its body anchor belongs to that gun.
pub fn on_gun(root:&str,source:&[Bone],source_roles:&BTreeMap<String,String>,gun:&str)->bool {
    let names:BTreeMap<&str,&Bone>=source.iter().map(|b|(b.name.as_str(),b)).collect();
    let mut cursor=names.get(root).and_then(|b|b.parent.as_deref()).and_then(|p|names.get(p));let mut steps=0;
    while let Some(bone)=cursor {
        if source_roles.values().any(|r|r==&bone.name)||steps>=512 {return false;}
        if gun_marks(bone).contains(&gun) {return true;}
        cursor=bone.parent.as_deref().and_then(|p|names.get(p));steps+=1;
    }
    false
}
pub fn named_breast(name:&str)->bool {
    let n=name.to_lowercase();
    !named_butt(name) && (BREAST_HINTS.iter().any(|h|n.contains(h)) || (n.contains('胸')&&(n.contains('左')||n.contains('右')||tokens(name).iter().any(|t|SIDE_WORDS.contains(&t.as_str()))))
        || pinyin_breast(name))
}
/// `PINYIN_BREAST_HINTS` anywhere as whole name parts in a row, or
/// `PINYIN_SIDED_BREAST_HINTS` followed directly by a side (or 左/右 in the name
/// with the hint at its end), or ending the name directly after a side.
fn pinyin_breast(name:&str)->bool {
    let words=tokens(name);let sided=name.contains('左')||name.contains('右');
    (0..words.len()).any(|i|(i+1..=words.len()).any(|j|{
        let run=words[i..j].concat();
        PINYIN_BREAST_HINTS.contains(&run.as_str()) || (PINYIN_SIDED_BREAST_HINTS.contains(&run.as_str())
            && (words.get(j).map_or(sided,|next|SIDE_WORDS.contains(&next.as_str())||next.starts_with('左')||next.starts_with('右'))
                || (j==words.len()&&i>0&&SIDE_WORDS.contains(&words[i-1].as_str()))))
    }))
}
pub fn named_butt(name:&str)->bool {
    let words=tokens(name);let n=name.to_lowercase();
    BUTT_HINTS.iter().any(|h|if h.is_ascii(){words.iter().any(|w|w==h)}else{n.contains(h)}) || (n.contains('尻')&&!n.contains("尻尾"))
        || (0..words.len()).any(|i|(i+1..=words.len()).any(|j|PINYIN_BUTT_HINTS.contains(&words[i..j].concat().as_str())))
}
fn named_secondary(name:&str)->bool {
    let n=name.to_lowercase();HINTS.iter().any(|s|n.contains(s)) || n.split(|c:char|!c.is_alphanumeric()).any(|s|["ear","ears"].contains(&s)) || charm_named(name)
}
/// Named as a moving part by the words of the wider detection
/// (`wider_detection::HINTS`, anywhere in the name). Same as
/// secondary_bones.py wider_named.
pub fn wider_named(name:&str)->bool {
    let n=name.to_lowercase();crate::wider_detection::HINTS.iter().any(|h|n.contains(h))
}
/// The name parts the finger and toe rule reads: ASCII letters and digits
/// only (any other character separates), split on camel case, in lower case,
/// without trailing digits. Same as secondary_bones.py digit_words.
fn digit_words(name:&str)->Vec<String> {
    let mut out=vec![];let mut word=String::new();let mut previous_lower=false;
    for c in name.chars() {
        if !c.is_ascii_alphanumeric() {if !word.is_empty(){out.push(std::mem::take(&mut word));}previous_lower=false;continue;}
        if c.is_ascii_uppercase()&&previous_lower&&!word.is_empty(){out.push(std::mem::take(&mut word));}
        previous_lower=c.is_ascii_lowercase()||c.is_ascii_digit();word.push(c.to_ascii_lowercase());
    }
    if !word.is_empty(){out.push(word);}
    out.into_iter().map(|t|t.trim_end_matches(|c:char|c.is_ascii_digit()).to_owned()).filter(|t|!t.is_empty()).collect()
}
/// The ASCII word `hint` in a name: a whole name part, or from five letters on anywhere.
fn digit_word(words:&[String],lower:&str,hint:&str)->bool {
    words.iter().any(|w|w==hint)||(hint.len()>=5&&lower.contains(hint))
}
/// Always named as a finger or a toe (`wider_detection::DIGIT_HINTS`,
/// `PINYIN_DIGIT_HINTS`). Same as secondary_bones.py digit_named.
pub fn digit_named(name:&str)->bool {
    use crate::wider_detection::{DIGIT_HINTS,PINYIN_DIGIT_HINTS};
    let words=digit_words(name);let lower=name.to_ascii_lowercase();
    DIGIT_HINTS.iter().any(|h|if h.is_ascii(){digit_word(&words,&lower,h)}else{name.contains(h)})
        || (0..words.len()).any(|j|{let run=words[..=j].concat();PINYIN_DIGIT_HINTS.iter().any(|h|run.ends_with(h))})
}
/// The finger words (`wider_detection::FINGER_NAME_HINTS`) a name carries.
fn finger_words(name:&str)->BTreeSet<&'static str> {
    let words=digit_words(name);let lower=name.to_ascii_lowercase();
    crate::wider_detection::FINGER_NAME_HINTS.iter().copied().filter(|h|digit_word(&words,&lower,h)).collect()
}
/// A name part ends in the pinyin word `wider_detection::PINYIN_EVERYDAY_DIGIT_HINTS`.
fn zhi_named(name:&str)->bool {
    digit_words(name).iter().any(|w|crate::wider_detection::PINYIN_EVERYDAY_DIGIT_HINTS.iter().any(|h|w.ends_with(h)))
}
/// Named with an everyday word that also names a finger
/// (`wider_detection::EVERYDAY_DIGIT_HINTS`, `PINYIN_EVERYDAY_DIGIT_HINTS`).
/// Same as secondary_bones.py everyday_digit_named.
pub fn everyday_digit_named(name:&str)->bool {
    finger_words(name).iter().any(|w|crate::wider_detection::EVERYDAY_DIGIT_HINTS.contains(w))||zhi_named(name)
}
/// The name parts of a bone named with finger words, without those words, in
/// order: what the names of one hand's fingers have in common
/// (LeftHandRing1 and LeftHandIndex1: hand, left).
fn finger_frame(name:&str)->Vec<String> {
    let mut frame:Vec<String>=digit_words(name).into_iter()
        .filter(|w|!crate::wider_detection::FINGER_NAME_HINTS.iter().any(|h|w==h||(h.len()>=5&&w.contains(h)))).collect();
    frame.sort();frame
}
/// Whether a line with everyday finger words is a piece with a name of its own
/// after all: `line` are the names of its bones, `off` those of the other bones
/// below the hand or foot. Every bone of the line with a finger word also has a
/// name part (three letters or more: Ring_Chain, Middle_Tie) that no bone named
/// after another finger has; and either the hand has no fingers by name (no
/// `digit_named` bone, no two different finger words in names alike but for
/// them), or each everyday word of the line already names one of the hand's
/// fingers: another bone carries it in a name like that of a different finger
/// (`finger_frame`). Same as secondary_bones.py own_piece_name.
fn own_piece_name(line:&[&str],off:&[&str])->bool {
    let read=|n:&str|(finger_words(n),finger_frame(n));
    let own:Vec<_>=line.iter().map(|n|read(n)).filter(|(words,_)|!words.is_empty()).collect();
    let others:Vec<_>=off.iter().map(|n|read(n)).filter(|(words,_)|!words.is_empty()).collect();
    let line_words:BTreeSet<&str>=own.iter().flat_map(|(words,_)|words.iter().copied()).collect();
    let taken:BTreeSet<&str>=others.iter().filter(|(words,_)|words.iter().any(|w|!line_words.contains(w)))
        .flat_map(|(_,frame)|frame.iter().map(String::as_str)).collect();
    if !own.iter().all(|(_,frame)|frame.iter().any(|part|part.len()>=3&&!taken.contains(part.as_str()))) {return false;}
    // The finger words of the bones named like a bone of a different finger.
    let fingers:BTreeSet<&str>=others.iter().filter(|(words,frame)|others.iter().any(|(more,like)|like==frame&&more.iter().any(|w|!words.contains(w))))
        .flat_map(|(words,_)|words.iter().copied()).collect();
    if fingers.is_empty()&&!off.iter().any(|n|digit_named(n)) {return true;}
    line_words.iter().all(|w|fingers.contains(w))
}
/// Whether the main line `chain` of the piece `branch` hanging from the hand or
/// foot `extremity` is a finger or toe: a bone of the line is named as one
/// (`digit_named`); or the line carries an everyday finger word
/// (`wider_detection::EVERYDAY_DIGIT_HINTS`) and another bone below the hand or
/// foot, off the line, carries a finger word the line does not
/// (`FINGER_NAME_HINTS`), unless the line has a name of its own
/// (`own_piece_name`); or a name part of the line ends in zhi
/// (`PINYIN_EVERYDAY_DIGIT_HINTS`) and a bone below the hand or foot outside
/// the piece has such a part too. Same as secondary_bones.py digit_line.
fn digit_line(chain:&[&Bone],branch:&[&str],extremity:&str,children:&BTreeMap<&str,Vec<&str>>)->bool {
    if chain.iter().any(|b|digit_named(&b.name)) {return true;}
    let line_words:BTreeSet<&str>=chain.iter().flat_map(|b|finger_words(&b.name)).collect();
    let everyday=line_words.iter().any(|w|crate::wider_detection::EVERYDAY_DIGIT_HINTS.contains(w));
    let zhi=chain.iter().any(|b|zhi_named(&b.name));
    if !everyday&&!zhi {return false;}
    let line:BTreeSet<&str>=chain.iter().map(|b|b.name.as_str()).collect();
    let piece:BTreeSet<&str>=branch.iter().copied().collect();
    // Every bone below the hand or foot.
    let mut below:Vec<&str>=vec![];let mut seen:BTreeSet<&str>=BTreeSet::from([extremity]);let mut at=0;
    let mut next:Vec<&str>=children.get(extremity).cloned().unwrap_or_default();
    while at<next.len() {
        let name=next[at];at+=1;
        if !seen.insert(name) {continue;}
        below.push(name);next.extend(children.get(name).into_iter().flatten().copied());
    }
    let off:Vec<&str>=below.iter().copied().filter(|n|!line.contains(n)).collect();
    (everyday&&off.iter().any(|n|finger_words(n).iter().any(|w|!line_words.contains(w)))&&!own_piece_name(&line.iter().copied().collect::<Vec<_>>(),&off))
        || (zhi&&below.iter().any(|n|!piece.contains(n)&&zhi_named(n)))
}
/// Named as a collarbone (`wider_detection::COLLARBONE_HINTS`; ASCII words as
/// whole name parts, or anywhere from six letters). Same as secondary_bones.py
/// collarbone_named.
pub fn collarbone_named(name:&str)->bool {
    let words=tokens(name);let n=name.to_lowercase();
    crate::wider_detection::COLLARBONE_HINTS.iter().any(|h|if h.is_ascii(){words.iter().any(|w|w==h)||(h.len()>=6&&n.contains(h))}else{n.contains(h)})
}
/// A closed loop (halo, crown band, hat brim): the single chain that contains the
/// bone, from below its body anchor, ends close to where it starts.
fn ring_chain(bone:&Bone,names:&BTreeMap<&str,&Bone>,children:&BTreeMap<&str,Vec<&str>>,roles:&BTreeMap<String,String>)->bool {
    let distance=|a:&[f64;3],b:&[f64;3]|(0..3).map(|k|(a[k]-b[k]).powi(2)).sum::<f64>().sqrt();
    let mut bone=bone;let mut steps=0;
    while let Some(parent)=bone.parent.as_deref().and_then(|p|names.get(p)) {
        if roles.values().any(|r|r==&parent.name)||steps>=512 {break;}
        bone=parent;steps+=1;
    }
    let mut chain=vec![bone];let mut cursor=bone.name.as_str();
    while let Some(next)=children.get(cursor) {
        if next.len()!=1||chain.len()>=512 {return false;}
        cursor=next[0];let Some(child)=names.get(cursor) else {return false;};chain.push(child);
    }
    let path:f64=chain.windows(2).map(|w|distance(&w[0].position,&w[1].position)).sum();
    chain.len()>=4 && path>1e-6 && distance(&chain[0].position,&chain[chain.len()-1].position)<0.3*path
}
/// Facing direction in the ground plane, from the feet to the toes (default -Y).
/// Only each foot's lowest child counts: the toes are on the ground, while boot
/// straps, heels and pendants hanging from the foot can point anywhere.
fn facing(names:&BTreeMap<&str,&Bone>,children:&BTreeMap<&str,Vec<&str>>,roles:&BTreeMap<String,String>)->[f64;2] {
    let mut f=[0.,0.];
    for side in ["foot_L","foot_R"] {
        let Some(foot)=roles.get(side).and_then(|n|names.get(n.as_str())) else {continue};
        let toe=children.get(foot.name.as_str()).into_iter().flatten().filter_map(|c|names.get(c))
            .fold(None::<&&Bone>,|low,c|match low {Some(l) if l.position[2]<=c.position[2]=>Some(l),_=>Some(c)});
        if let Some(child)=toe {
            f[0]+=child.position[0]-foot.position[0];f[1]+=child.position[1]-foot.position[1];
        }
    }
    let n=(f[0]*f[0]+f[1]*f[1]).sqrt();
    if n<1e-6 {[0.,-1.]} else {[f[0]/n,f[1]/n]}
}
/// Torso bones between the pelvis and the neck (or head), where breast bones hang.
fn torso_chain<'a>(names:&BTreeMap<&str,&'a Bone>,roles:&BTreeMap<String,String>)->Vec<&'a str> {
    let mut chain=vec![];
    let mut cursor=roles.get("neck").or_else(||roles.get("head")).and_then(|n|names.get(n.as_str())).and_then(|b|b.parent.as_deref()).and_then(|p|names.get(p));
    while let Some(bone)=cursor {
        if chain.len()>=64 {break;}
        chain.push(bone.name.as_str());
        if roles.get("pelvis").is_some_and(|p|p==&bone.name) {break;}
        cursor=bone.parent.as_deref().and_then(|p|names.get(p));
    }
    chain
}
/// Short, weighted, non-role children of torso bones: where breast and butt
/// bones hang. Returns the options, the torso length and the pelvis and
/// shoulder (neck or head) heights.
fn body_pair_options<'a>(source:&'a [Bone],names:&BTreeMap<&str,&'a Bone>,children:&BTreeMap<&str,Vec<&str>>,weighted:&BTreeSet<&str>,roles:&BTreeMap<String,String>)->Option<(Vec<&'a Bone>,f64,f64,f64)> {
    let role_names:BTreeSet<&str>=roles.values().map(String::as_str).collect();
    let (pelvis,head)=(roles.get("pelvis").and_then(|n|names.get(n.as_str()))?,roles.get("head").and_then(|n|names.get(n.as_str()))?);
    let distance=|a:&[f64;3],b:&[f64;3]|(0..3).map(|k|(a[k]-b[k]).powi(2)).sum::<f64>().sqrt();
    let torso=distance(&pelvis.position,&head.position);
    if torso<=1e-6 {return None;}
    let parents=torso_chain(names,roles);
    let high=roles.get("neck").and_then(|n|names.get(n.as_str())).unwrap_or(head).position[2];
    let short=|bone:&Bone|{
        let mut branch=vec![bone.name.as_str()];let mut at=0;
        while at<branch.len() {if branch.len()>3 {return false;}branch.extend(children.get(branch[at]).into_iter().flatten().copied());at+=1;}
        branch.len()<=3 && branch.iter().all(|n|!role_names.contains(n)&&names.get(n).is_some_and(|b|distance(&b.position,&bone.position)<=0.17*torso))
    };
    let options=source.iter().filter(|b|b.parent.as_deref().is_some_and(|p|parents.contains(&p))&&!role_names.contains(b.name.as_str())
        &&weighted.contains(b.name.as_str())&&short(b)).collect();
    Some((options,torso,pelvis.position[2],high))
}
/// Mirrored pairs among `options`: same parent, same height and depth,
/// opposite sides. `keep(forward offset, height)` filters by placement.
fn mirrored_pairs<'a>(options:&[&'a Bone],names:&BTreeMap<&str,&'a Bone>,children:&BTreeMap<&str,Vec<&str>>,roles:&BTreeMap<String,String>,torso:f64,keep:impl Fn(f64,f64)->bool)->BTreeSet<&'a str> {
    let forward=facing(names,children,roles);let lateral=[-forward[1],forward[0]];
    let place=|b:&Bone|{let p=names[b.parent.as_deref().unwrap()];let d=[b.position[0]-p.position[0],b.position[1]-p.position[1]];
        (d[0]*forward[0]+d[1]*forward[1],d[0]*lateral[0]+d[1]*lateral[1],b.position[2])};
    let mut output=BTreeSet::new();
    for (i,a) in options.iter().enumerate() {
        let partners=options.iter().enumerate().filter(|(j,b)|*j!=i&&b.parent==a.parent&&{
            let ((fa,la,za),(fb,lb,zb))=(place(a),place(b));
            keep(fa,za)&&keep(fb,zb)&&(fa-fb).abs()<=0.03*torso&&(za-zb).abs()<=0.03*torso&&la*lb<0.
                &&(la+lb).abs()<=0.04*torso&&(la-lb).abs()>=0.06*torso&&(la-lb).abs()<=0.5*torso
        }).count();
        if partners==1 && !rigid_named(&a.name) {output.insert(a.name.as_str());}
    }
    output
}
/// Butt bones: short weighted children of a torso bone named as a butt, or a
/// mirrored pair low on the hips that is not in front of the body. They move
/// only with butt motion on, with their own gentle bounce.
fn butt_roots<'a>(source:&'a [Bone],names:&BTreeMap<&str,&'a Bone>,children:&BTreeMap<&str,Vec<&str>>,weighted:&BTreeSet<&str>,roles:&BTreeMap<String,String>,wider:bool)->BTreeSet<&'a str> {
    let Some((options,torso,pelvis,high))=body_pair_options(source,names,children,weighted,roles) else {return BTreeSet::new();};
    let breasts=breast_roots(source,names,children,weighted,roles,wider);
    let mut output:BTreeSet<&str>=options.iter().filter(|b|named_butt(&b.name)).map(|b|b.name.as_str()).collect();
    let hips=pelvis+0.25*(high-pelvis);
    output.extend(mirrored_pairs(&options,names,children,roles,torso,|forward,z|forward<=0.02*torso&&z<=hips&&z>=pelvis-0.25*torso));
    output.retain(|n|!breasts.contains(n)&&!named_breast(n));
    output
}
/// A breast word anywhere in the name, side or not: `BREAST_HINTS`, 胸, or a
/// pinyin breast word as whole name parts in a row (Xiongbu_Mid.L, 胸先.L).
fn breast_word(name:&str)->bool {
    let n=name.to_lowercase();let words=tokens(name);
    BREAST_HINTS.iter().any(|h|n.contains(h)) || n.contains('胸')
        || (0..words.len()).any(|i|(i+1..=words.len()).any(|j|{let run=words[i..j].concat();PINYIN_BREAST_HINTS.contains(&run.as_str())||PINYIN_SIDED_BREAST_HINTS.contains(&run.as_str())}))
}
/// Named breast bones that carry a larger branch (a base bone and a ring of
/// surface bones): weighted, non-role children of a torso bone named as
/// breasts whose whole branch has at most `NAMED_BREAST_BONES` bones, all
/// within `NAMED_BREAST_REACH` torso lengths, none a role, and every bone
/// below the root named with a breast word (`breast_word`) and not as another
/// part. A breast bone that carries anything else (a cape or a streamer, also
/// one named in a way no hint knows) stays as it was. Unnamed pairs keep the
/// three-bone limit.
fn branched_breasts<'a>(source:&'a [Bone],names:&BTreeMap<&str,&'a Bone>,children:&BTreeMap<&str,Vec<&str>>,weighted:&BTreeSet<&str>,roles:&BTreeMap<String,String>,torso:f64)->BTreeSet<&'a str> {
    let role_names:BTreeSet<&str>=roles.values().map(String::as_str).collect();
    let parents=torso_chain(names,roles);
    let distance=|a:&[f64;3],b:&[f64;3]|(0..3).map(|k|(a[k]-b[k]).powi(2)).sum::<f64>().sqrt();
    let compact=|bone:&Bone|{
        let mut branch=vec![bone.name.as_str()];let mut at=0;
        while at<branch.len() {if branch.len()>NAMED_BREAST_BONES {return false;}branch.extend(children.get(branch[at]).into_iter().flatten().copied());at+=1;}
        branch.len()<=NAMED_BREAST_BONES && branch.iter().all(|n|!role_names.contains(n)&&names.get(n).is_some_and(|b|distance(&b.position,&bone.position)<=NAMED_BREAST_REACH*torso))
            && branch[1..].iter().all(|n|breast_word(n)&&!named_secondary(n)&&!rigid_named(n)&&!named_butt(n))
    };
    source.iter().filter(|b|b.parent.as_deref().is_some_and(|p|parents.contains(&p))&&!role_names.contains(b.name.as_str())
        &&weighted.contains(b.name.as_str())&&named_breast(&b.name)&&compact(b)).map(|b|b.name.as_str()).collect()
}
/// A sided chest name: exactly the word chest and one side word, in either
/// order, trailing digits ignored (Chest_L, L_Chest, ChestLeft01; never Chest,
/// Chest_Mid or ChestArmor_L). The word chest also names the body role, so the
/// name alone never makes a breast (`named_breast` does not use it): only a
/// mirrored pair so named on the upper chest counts (`breast_roots`).
pub fn sided_chest(name:&str)->bool {
    let w=tokens(name);
    w.len()==2&&((w[0]=="chest"&&SIDE_WORDS.contains(&w[1].as_str()))||(w[1]=="chest"&&SIDE_WORDS.contains(&w[0].as_str())))
}
/// The placement every unnamed breast pair needs: the breast floor and the
/// shoulder height (`body_pair_options`).
fn breast_floor(names:&BTreeMap<&str,&Bone>,roles:&BTreeMap<String,String>,pelvis:f64,high:f64)->f64 {
    let low=roles.get("spine").and_then(|n|names.get(n.as_str())).map_or(pelvis,|b|b.position[2]);
    low.max(pelvis+0.35*(high-pelvis))
}
/// Breast options that may form an unnamed pair: not on the pelvis, and not
/// named as a butt or as another moving part (chest ribbons over the breasts,
/// hair, a cape).
fn upper_options<'a>(options:&[&'a Bone],roles:&BTreeMap<String,String>)->Vec<&'a Bone> {
    options.iter().copied().filter(|b|roles.get("pelvis").is_none_or(|p|b.parent.as_deref()!=Some(p.as_str()))&&!named_butt(&b.name)&&!named_secondary(&b.name)).collect()
}
/// Breasts named Chest_L / Chest_R (`sided_chest`): among the unnamed pair
/// options, a mirrored pair so named that is not behind its torso bone, between
/// the breast floor and the neck. Such rigs often put the bone on the chest wall
/// with its tail forward, so the pair need not stand out in front.
fn sided_chest_pairs<'a>(source:&'a [Bone],names:&BTreeMap<&str,&'a Bone>,children:&BTreeMap<&str,Vec<&str>>,weighted:&BTreeSet<&str>,roles:&BTreeMap<String,String>)->BTreeSet<&'a str> {
    let Some((options,torso,pelvis,high))=body_pair_options(source,names,children,weighted,roles) else {return BTreeSet::new();};
    let floor=breast_floor(names,roles,pelvis,high);
    let chest:Vec<&Bone>=upper_options(&options,roles).into_iter().filter(|b|sided_chest(&b.name)).collect();
    mirrored_pairs(&chest,names,children,roles,torso,|forward,z|forward>=0.&&z>floor&&z<high)
}
/// Breast bones: weighted, short, non-role children of a torso bone that
/// are named as breasts (or carry a compact branch, `branched_breasts`), or form a mirrored pair in front of the chest in the
/// upper torso, or a mirrored pair named Chest_L / Chest_R on the upper chest (`sided_chest_pairs`; never on the pelvis,
/// never a butt). `sided`: false leaves out the Chest_L / Chest_R pairs (the rule as it was before them, which decides
/// breast bone generation for a project that already uses generated breast bones; see `generation_breast_bones`).
/// `wider`: the wider detection's breast rule (`wider_detection`): breasts
/// carried by a joint (`breast_hubs`) count, while bones named as collarbones
/// and unnamed pairs above those joints do not.
fn breast_roots_with<'a>(source:&'a [Bone],names:&BTreeMap<&str,&'a Bone>,children:&BTreeMap<&str,Vec<&str>>,weighted:&BTreeSet<&str>,roles:&BTreeMap<String,String>,sided:bool,wider:bool)->BTreeSet<&'a str> {
    let Some((options,torso,pelvis,high))=body_pair_options(source,names,children,weighted,roles) else {return BTreeSet::new();};
    let floor=breast_floor(names,roles,pelvis,high);
    let mut output:BTreeSet<&str>=options.iter().filter(|b|named_breast(&b.name)).map(|b|b.name.as_str()).collect();
    output.extend(branched_breasts(source,names,children,weighted,roles,torso));
    let above:Vec<&Bone>=upper_options(&options,roles).into_iter().filter(|b|!(wider&&collarbone_named(&b.name))).collect();
    let mut pairs=mirrored_pairs(&above,names,children,roles,torso,|forward,z|forward>=0.02*torso&&z>floor&&z<high);
    if wider {
        let hubs=breast_hubs(source,names,children,weighted,roles,torso,floor,high);
        if let Some(top)=hubs.iter().map(|n|names[n].position[2]).reduce(f64::max) {
            pairs.retain(|n|names[n].position[2]<=top);
            pairs.extend(hubs);
        }
    }
    output.extend(pairs);
    if sided {output.extend(sided_chest_pairs(source,names,children,weighted,roles));}
    output
}
fn breast_roots<'a>(source:&'a [Bone],names:&BTreeMap<&str,&'a Bone>,children:&BTreeMap<&str,Vec<&str>>,weighted:&BTreeSet<&str>,roles:&BTreeMap<String,String>,wider:bool)->BTreeSet<&'a str> {
    breast_roots_with(source,names,children,weighted,roles,true,wider)
}
/// Breast pieces by name wherever they hang (also below a joint that is no
/// torso bone, as a rig's 左胸 under a joint of its own): a bone named as a
/// breast (`named_breast`), no role, whose parent is no bone named as a breast
/// (a role may be; a breast's own tip is part of that breast), and whose whole
/// branch is as compact as a branched breast's (`NAMED_BREAST_BONES`, `NAMED_BREAST_REACH`, no role, every bone
/// below it named with a breast word and not as another part). A breast bone
/// that carries anything else (a cape, a garment) is no breast piece: it moves
/// with that part. Same as secondary_bones.py named_breast_pieces.
fn named_breast_pieces<'a>(source:&'a [Bone],names:&BTreeMap<&str,&'a Bone>,children:&BTreeMap<&str,Vec<&str>>,roles:&BTreeMap<String,String>)->BTreeSet<&'a str> {
    let role_names:BTreeSet<&str>=roles.values().map(String::as_str).collect();
    let distance=|a:&[f64;3],b:&[f64;3]|(0..3).map(|k|(a[k]-b[k]).powi(2)).sum::<f64>().sqrt();
    let (Some(pelvis),Some(head))=(roles.get("pelvis").and_then(|n|names.get(n.as_str())),roles.get("head").and_then(|n|names.get(n.as_str()))) else {return BTreeSet::new();};
    let torso=distance(&pelvis.position,&head.position);
    if torso<=1e-6 {return BTreeSet::new();}
    let compact=|bone:&Bone|{
        let mut branch=vec![bone.name.as_str()];let mut at=0;
        while at<branch.len() {if branch.len()>NAMED_BREAST_BONES {return false;}branch.extend(children.get(branch[at]).into_iter().flatten().copied());at+=1;}
        branch.iter().all(|n|!role_names.contains(n)&&names.get(n).is_some_and(|b|distance(&b.position,&bone.position)<=NAMED_BREAST_REACH*torso))
            && branch[1..].iter().all(|n|breast_word(n)&&!named_secondary(n)&&!rigid_named(n)&&!named_butt(n))
    };
    source.iter().filter(|b|!role_names.contains(b.name.as_str())&&named_breast(&b.name)&&!b.parent.as_deref().is_some_and(|p|named_breast(p)&&!role_names.contains(p))&&compact(b)).map(|b|b.name.as_str()).collect()
}
/// The bones that stay on the chest while breast motion is off or unset: every
/// root a breast rule takes (`breast_roots` with and without the wider
/// detection, so a pair that only one of them takes counts, and
/// `named_breast_pieces`), every bone below one, and every other bone (no
/// role) whose weighted bones below it, itself included, are all such bones (a
/// joint the breasts hang from). None of them is a moving part then, not even
/// with the rig's own physics; a pair inside another moving part (a garment, a
/// joint with skin of its own) moves with that part. Same as secondary_bones.py still_breasts and
/// secondary-bones.ts stillBreasts.
fn still_breasts<'a>(source:&'a [Bone],names:&BTreeMap<&str,&'a Bone>,children:&BTreeMap<&str,Vec<&str>>,weighted:&BTreeSet<&str>,roles:&BTreeMap<String,String>)->BTreeSet<&'a str> {
    let mut pending:Vec<&str>=breast_roots(source,names,children,weighted,roles,false).into_iter()
        .chain(breast_roots(source,names,children,weighted,roles,true))
        .chain(named_breast_pieces(source,names,children,roles)).collect();
    let mut out=BTreeSet::new();
    while let Some(n)=pending.pop() {
        if out.len()>4096||!out.insert(n) {continue;}
        pending.extend(children.get(n).into_iter().flatten().copied());
    }
    let mut out:BTreeSet<&'a str>=out.into_iter().filter_map(|n|names.get(n).map(|b|b.name.as_str())).collect();
    if out.is_empty() {return out;}
    let role_names:BTreeSet<&str>=roles.values().map(String::as_str).collect();
    let mut joints=vec![];
    for bone in source.iter().filter(|b|!role_names.contains(b.name.as_str())&&!out.contains(b.name.as_str())) {
        let (mut pending,mut seen,mut used,mut only)=(vec![bone.name.as_str()],BTreeSet::new(),0usize,true);
        while let Some(n)=pending.pop() {
            if seen.len()>4096||!seen.insert(n) {continue;}
            if weighted.contains(n) {used+=1;only&=out.contains(n);}
            if !only {break;}
            pending.extend(children.get(n).into_iter().flatten().copied());
        }
        if only&&used>0 {joints.push(bone.name.as_str());}
    }
    out.extend(joints);
    out
}
/// The chest pair the check reports (the notices beside Breast motion): the
/// breast bones (`breast_roots` with the wider detection as switched) and the
/// breast pieces by name (`named_breast_pieces`), sorted. Same as
/// secondary_bones.py chest_pair_bones and secondary-bones.ts chestPairBones.
pub fn chest_pair_bones(source: &[Bone], weighted: &[String], source_roles: &BTreeMap<String,String>) -> Vec<String> {
    let names: BTreeMap<_,_> = source.iter().map(|b| (b.name.as_str(),b)).collect();
    let mut children=BTreeMap::<&str,Vec<&str>>::new();
    for bone in source{if let Some(parent)=bone.parent.as_deref(){children.entry(parent).or_default().push(&bone.name);}}
    let weighted:BTreeSet<&str>=weighted.iter().map(String::as_str).collect();
    let mut found=breast_roots(source,&names,&children,&weighted,source_roles,crate::wider_detection::switched_on());
    found.extend(named_breast_pieces(source,&names,&children,source_roles));
    found.into_iter().map(str::to_owned).collect()
}
/// `still_breasts`: the bones no moving part may hold while breast motion is
/// off or unset (the roots of every breast rule and the bones below them), sorted.
pub fn still_breast_bones(source: &[Bone], weighted: &[String], source_roles: &BTreeMap<String,String>) -> Vec<String> {
    let names: BTreeMap<_,_> = source.iter().map(|b| (b.name.as_str(),b)).collect();
    let mut children=BTreeMap::<&str,Vec<&str>>::new();
    for bone in source{if let Some(parent)=bone.parent.as_deref(){children.entry(parent).or_default().push(&bone.name);}}
    let weighted:BTreeSet<&str>=weighted.iter().map(String::as_str).collect();
    still_breasts(source,&names,&children,&weighted,source_roles).into_iter().map(str::to_owned).collect()
}
/// Breasts carried by a joint (the wider detection): non-role children of a
/// torso bone above the pelvis, weighted or not, with at least two children,
/// whose branch has at most `NAMED_BREAST_BONES` bones, all within
/// `NAMED_BREAST_REACH` torso lengths, at least two of them weighted, none a
/// role, named as another part or as a collarbone, or with rigid bodies; a
/// mirrored pair of them whose weighted bones lie, on average, in front of
/// their torso bone by 0.02 torso lengths, between the breast floor and the
/// neck (placed as in `mirrored_pairs`, by that average). Same as
/// secondary_bones.py breast_hubs.
fn breast_hubs<'a>(source:&'a [Bone],names:&BTreeMap<&str,&'a Bone>,children:&BTreeMap<&str,Vec<&str>>,weighted:&BTreeSet<&str>,roles:&BTreeMap<String,String>,torso:f64,floor:f64,high:f64)->BTreeSet<&'a str> {
    let role_names:BTreeSet<&str>=roles.values().map(String::as_str).collect();
    let pelvis=roles.get("pelvis").map(String::as_str);
    let parents:Vec<&str>=torso_chain(names,roles).into_iter().filter(|n|Some(*n)!=pelvis).collect();
    let distance=|a:&[f64;3],b:&[f64;3]|(0..3).map(|k|(a[k]-b[k]).powi(2)).sum::<f64>().sqrt();
    let bodies=|b:&Bone|b.details.get("physics").is_some_and(|p|["dynamic_bodies","kinematic_bodies"].iter().any(|k|p[k].as_array().is_some_and(|a|!a.is_empty())));
    let branch=|root:&str|->Vec<String>{
        let mut out=vec![root.to_owned()];let mut at=0;
        while at<out.len()&&out.len()<=NAMED_BREAST_BONES {let next:Vec<String>=children.get(out[at].as_str()).into_iter().flatten().map(|c|c.to_string()).collect();out.extend(next);at+=1;}
        out
    };
    let mut centres:Vec<(&'a Bone,[f64;3])>=vec![];
    for b in source {
        if !b.parent.as_deref().is_some_and(|p|parents.contains(&p))||role_names.contains(b.name.as_str())||children.get(b.name.as_str()).is_none_or(|c|c.len()<2) {continue;}
        let all=branch(&b.name);
        let used:Vec<&Bone>=all.iter().filter(|n|weighted.contains(n.as_str())).filter_map(|n|names.get(n.as_str()).copied()).collect();
        if all.len()>NAMED_BREAST_BONES||used.len()<2||!all.iter().all(|n|names.get(n.as_str()).is_some_and(|x|!role_names.contains(n.as_str())&&!named_secondary(n)&&!wider_named(n)
            &&!rigid_named(n)&&!named_butt(n)&&!collarbone_named(n)&&!bodies(x)&&distance(&x.position,&b.position)<=NAMED_BREAST_REACH*torso)) {continue;}
        let centre=std::array::from_fn(|k|used.iter().map(|x|x.position[k]).sum::<f64>()/used.len() as f64);
        centres.push((b,centre));
    }
    let forward=facing(names,children,roles);let lateral=[-forward[1],forward[0]];
    let place=|b:&Bone,c:&[f64;3]|{let p=names[b.parent.as_deref().unwrap()].position;let d=[c[0]-p[0],c[1]-p[1]];
        (d[0]*forward[0]+d[1]*forward[1],d[0]*lateral[0]+d[1]*lateral[1],c[2])};
    let mut output=BTreeSet::new();
    for (a,ca) in &centres {
        let (fa,la,za)=place(a,ca);
        let partners=centres.iter().filter(|(b,cb)|b.name!=a.name&&b.parent==a.parent&&{
            let (fb,lb,zb)=place(b,cb);
            fa.min(fb)>=0.02*torso&&za>floor&&za<high&&zb>floor&&zb<high&&(fa-fb).abs()<=0.03*torso&&(za-zb).abs()<=0.03*torso
                &&la*lb<0.&&(la+lb).abs()<=0.04*torso&&(la-lb).abs()>=0.06*torso&&(la-lb).abs()<=0.5*torso
        }).count();
        if partners==1 {output.insert(a.name.as_str());}
    }
    output
}
/// Unnamed hanging parts (sashes, streamers, chains named in another language):
/// a non-role chain of at least three weighted bones attached directly to the
/// pelvis, spine, chest, neck or head that spans a quarter of the torso.
/// Limb chains (fingers, toes) never qualify because they hang off hands and feet.
/// `wider`: the wider detection (`wider_detection`, `hanging_line`,
/// `limb_piece`): also on an arm or leg joint, with short side pieces or
/// several chains from one shared joint.
fn hanging_chain<'a>(bone:&'a Bone,names:&BTreeMap<&'a str,&'a Bone>,children:&BTreeMap<&'a str,Vec<&'a str>>,weighted:&BTreeSet<&str>,source_roles:&BTreeMap<String,String>,wider:bool)->bool {
    let roles:BTreeSet<&str>=source_roles.values().map(String::as_str).collect();
    if roles.contains(bone.name.as_str()) {return false;}
    let Some(parent)=bone.parent.as_deref() else {return false;};
    let is=|r:&str|source_roles.get(r).is_some_and(|n|n==parent);
    let body=["pelvis","spine","chest","neck","head"].iter().any(|r|is(r));
    let limb=if wider&&!body {crate::wider_detection::LIMB_LINES.iter().find(|(r,_,_)|is(r))} else {None};
    if !body&&limb.is_none() {return false;}
    let (Some(pelvis),Some(head))=(source_roles.get("pelvis").and_then(|n|names.get(n.as_str())),source_roles.get("head").and_then(|n|names.get(n.as_str()))) else {return false;};
    let distance=|a:&[f64;3],b:&[f64;3]|(0..3).map(|k|(a[k]-b[k]).powi(2)).sum::<f64>().sqrt();
    let torso=distance(&pelvis.position,&head.position);
    if torso<=1e-6 {return false;}
    if wider {
        let Some(line)=hanging_line(bone.name.as_str(),names,children,&roles,torso,true) else {return false;};
        let mut branch=vec![bone.name.as_str()];let mut at=0;
        while at<branch.len()&&branch.len()<=512 {branch.extend(children.get(branch[at]).into_iter().flatten().copied());at+=1;}
        let chain:Vec<&Bone>=line.iter().map(|n|names[n]).collect();
        if !(chain.len()>=3&&chain.iter().filter(|b|weighted.contains(b.name.as_str())).count()>=3&&!branch.iter().any(|n|roles.contains(n))
            &&distance(&chain[0].position,&chain[chain.len()-1].position)>=0.25*torso) {return false;}
        return limb.is_none_or(|l|limb_piece(&chain,&branch,*l,names,children,source_roles));
    }
    let mut chain=vec![bone];
    let mut cursor=bone.name.as_str();
    while let Some(next)=children.get(cursor) {
        if next.len()!=1 || chain.len()>=512 {return false;}
        cursor=next[0];
        let Some(child)=names.get(cursor) else {return false;};
        chain.push(child);
    }
    chain.len()>=3 && chain.iter().filter(|b|weighted.contains(b.name.as_str())).count()>=3
        && !chain.iter().any(|b|roles.contains(b.name.as_str()))
        && distance(&chain[0].position,&chain[chain.len()-1].position)>=0.25*torso
}
/// A short side piece of a hanging piece (the wider detection): the branch at
/// `name` has at most `SIDE_PIECE_BONES` bones, none a role, all within
/// `SIDE_PIECE_REACH` torso lengths of the bone `start` it hangs from. Same as
/// secondary_bones.py side_piece.
fn side_piece(name:&str,start:&str,names:&BTreeMap<&str,&Bone>,children:&BTreeMap<&str,Vec<&str>>,roles:&BTreeSet<&str>,torso:f64)->bool {
    use crate::wider_detection::{SIDE_PIECE_BONES,SIDE_PIECE_REACH};
    let distance=|a:&[f64;3],b:&[f64;3]|(0..3).map(|k|(a[k]-b[k]).powi(2)).sum::<f64>().sqrt();
    let Some(from)=names.get(start) else {return false;};
    let mut branch=vec![name];let mut at=0;
    while at<branch.len()&&branch.len()<=SIDE_PIECE_BONES {branch.extend(children.get(branch[at]).into_iter().flatten().copied());at+=1;}
    branch.len()<=SIDE_PIECE_BONES&&branch.iter().all(|n|!roles.contains(n)&&names.get(n).is_some_and(|b|distance(&b.position,&from.position)<=SIDE_PIECE_REACH*torso))
}
/// The main line of a hanging piece at `name` (the wider detection): from each
/// bone it goes on to its only child, or to the one child that is not a short
/// side piece (`side_piece`); it ends where every child is one. One joint may
/// carry several children that are not short side pieces (chains hanging from
/// one shared joint): each must then be such a line without another such
/// joint, and the line goes on along the one whose end lies farthest from
/// `name` (the first of equals). `None` for any other shape. Same as
/// secondary_bones.py hanging_line.
fn hanging_line<'a>(name:&'a str,names:&BTreeMap<&'a str,&'a Bone>,children:&BTreeMap<&'a str,Vec<&'a str>>,roles:&BTreeSet<&str>,torso:f64,split:bool)->Option<Vec<&'a str>> {
    let distance=|a:&[f64;3],b:&[f64;3]|(0..3).map(|k|(a[k]-b[k]).powi(2)).sum::<f64>().sqrt();
    let mut path=vec![name];let mut cursor=name;
    while path.len()<512 {
        let kids:&[&'a str]=children.get(cursor).map_or(&[],Vec::as_slice);
        if kids.iter().any(|k|!names.contains_key(k)) {return None;}
        if kids.len()==1 {cursor=kids[0];path.push(cursor);continue;}
        let long:Vec<&'a str>=kids.iter().copied().filter(|k|!side_piece(k,cursor,names,children,roles,torso)).collect();
        if long.is_empty() {return Some(path);}
        if long.len()==1 {cursor=long[0];path.push(cursor);continue;}
        if !split {return None;}
        let reach=|line:&[&str]|distance(&names[line[line.len()-1]].position,&names[name].position);
        let mut far:Option<Vec<&'a str>>=None;
        for kid in long {
            let line=hanging_line(kid,names,children,roles,torso,false)?;
            if far.as_ref().is_none_or(|f|reach(&line)>reach(f)) {far=Some(line);}
        }
        path.extend(far?);
        return Some(path);
    }
    None
}
/// A piece hanging from the limb role `limb` (the wider detection; its role,
/// and the two role joints whose line is the limb, from
/// `wider_detection::LIMB_LINES`) hangs and stands clear of the limb: the end
/// of its main line (`chain`) lies below its root by at least `LIMB_HANG_SHARE`
/// of the line's length; every bone of the line after the root lies at least
/// `LIMB_GAP` limb lengths from the limb's line and its end at least
/// `LIMB_TIP_GAP`, and a root on the limb's line lies within `LIMB_GAP` limb
/// lengths of one of its joints, so twist and helper bones along the limb never
/// count (not as the root of a piece either, unless it sits at one of the
/// limb's joints); from a
/// hand or foot it leaves the limb's direction by at least `EXTREMITY_DEGREES`
/// and its line is no finger or toe (`digit_line`: a thumb leaves the hand's
/// direction too); and no bone of its `branch` belongs to a gun. Same as
/// secondary_bones.py limb_piece.
fn limb_piece(chain:&[&Bone],branch:&[&str],limb:(&str,&str,&str),names:&BTreeMap<&str,&Bone>,children:&BTreeMap<&str,Vec<&str>>,source_roles:&BTreeMap<String,String>)->bool {
    use crate::wider_detection::{EXTREMITY_DEGREES,LIMB_GAP,LIMB_HANG_SHARE,LIMB_TIP_GAP};
    let at=|r:&str|source_roles.get(r).and_then(|n|names.get(n.as_str())).map(|b|b.position);
    let (Some(start),Some(end))=(at(limb.1),at(limb.2)) else {return false;};
    let axis=[end[0]-start[0],end[1]-start[1],end[2]-start[2]];
    let size=(axis[0]*axis[0]+axis[1]*axis[1]+axis[2]*axis[2]).sqrt();
    if size<=1e-6 {return false;}
    let unit=axis.map(|v|v/size);
    let off=|p:&[f64;3]|{
        let d=[p[0]-start[0],p[1]-start[1],p[2]-start[2]];let along=d[0]*unit[0]+d[1]*unit[1]+d[2]*unit[2];
        (0..3).map(|k|(d[k]-along*unit[k]).powi(2)).sum::<f64>().sqrt()/size
    };
    let along=|p:&[f64;3]|(0..3).map(|k|(p[k]-start[k])*unit[k]).sum::<f64>()/size;
    let length:f64=chain.windows(2).map(|w|(0..3).map(|k|(w[1].position[k]-w[0].position[k]).powi(2)).sum::<f64>().sqrt()).sum();
    let (first,last)=(chain[0].position,chain[chain.len()-1].position);
    if length<=1e-6||first[2]-last[2]<LIMB_HANG_SHARE*length {return false;}
    if chain[1..].iter().any(|b|off(&b.position)<LIMB_GAP)||off(&last)<LIMB_TIP_GAP {return false;}
    // A root on the limb's line away from both of its joints is a twist or helper joint.
    if off(&first)<LIMB_GAP&&along(&first)>LIMB_GAP&&along(&first)<1.-LIMB_GAP {return false;}
    if limb.0.starts_with("hand_")||limb.0.starts_with("foot_") {
        if source_roles.get(limb.0).is_none_or(|hand|digit_line(chain,branch,hand,children)) {return false;}
        let d=[last[0]-first[0],last[1]-first[1],last[2]-first[2]];
        let n=(d[0]*d[0]+d[1]*d[1]+d[2]*d[2]).sqrt();
        if n<=1e-9||((d[0]*unit[0]+d[1]*unit[1]+d[2]*unit[2])/n).clamp(-1.,1.).acos().to_degrees()<EXTREMITY_DEGREES {return false;}
    }
    !branch.iter().any(|n|names.get(n).is_some_and(|b|!gun_marks(b).is_empty()))
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PhysicsGroup {
    pub root: String,
    pub source_anchor: String,
    pub target_anchor: String,
    pub source_bones: Vec<String>,
    pub weighted_bones: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PreservationPlan {
    pub policy: String,
    pub groups: Vec<PhysicsGroup>,
    pub exported_bones: BTreeMap<String, String>,
    pub new_physics: bool,
    pub in_game_motion_tested: bool,
}
/// The optional breast motion choice of model preparation.
pub fn breast_motion(options: &PreparationOptions) -> Result<Option<bool>> {
    options.values.get("breast_motion").map(|v| v.as_bool().ok_or_else(|| invalid("Breast motion must be on or off."))).transpose()
}
/// The butt motion choice of model preparation. New models get `false` (off by
/// default, set at the first inspection); unset keeps projects from before butt
/// motion existed unchanged (their saved groups stay valid).
pub fn butt_motion(options: &PreparationOptions) -> Result<Option<bool>> {
    options.values.get("butt_motion").map(|v| v.as_bool().ok_or_else(|| invalid("Butt motion must be on or off."))).transpose()
}
/// Detected butt bones (named, or a mirrored pair low on the hips).
pub fn butt_bones(source: &[Bone], weighted: &[String], source_roles: &BTreeMap<String,String>) -> Vec<String> {
    let names: BTreeMap<_,_> = source.iter().map(|b| (b.name.as_str(),b)).collect();
    let mut children=BTreeMap::<&str,Vec<&str>>::new();
    for bone in source{if let Some(parent)=bone.parent.as_deref(){children.entry(parent).or_default().push(&bone.name);}}
    let weighted:BTreeSet<&str>=weighted.iter().map(String::as_str).collect();
    butt_roots(source,&names,&children,&weighted,source_roles,crate::wider_detection::switched_on()).into_iter().map(str::to_owned).collect()
}
/// Detected breast bones (named or a mirrored pair in front of the chest).
/// What Blender needs to add breast bones where the chest has breasts, for a
/// rig without them (see resources/blender/breast_bones.py).
pub fn breast_request(source: &[Bone], source_roles: &BTreeMap<String,String>) -> Option<serde_json::Value> {
    breast_request_with(source, source_roles, false)
}
/// `breast_request`; `earlier`: the chest bones the request counted before a
/// rig's own chest-front pairs with rigid bodies were counted and non-deforming
/// bones were left out (`chest_carried_bones`), for a project that keeps using
/// the breast bones added to it (`earlier_generation`).
pub fn breast_request_with(source: &[Bone], source_roles: &BTreeMap<String,String>, earlier: bool) -> Option<serde_json::Value> {
    let names: BTreeMap<_,_> = source.iter().map(|b| (b.name.as_str(),b)).collect();
    let mut children=BTreeMap::<&str,Vec<&str>>::new();
    for bone in source{if let Some(parent)=bone.parent.as_deref(){children.entry(parent).or_default().push(&bone.name);}}
    let chest=source_roles.get("chest").or_else(||source_roles.get("spine"))?;
    let (pelvis,head)=(source_roles.get("pelvis")?,source_roles.get("head")?);
    let high=source_roles.get("neck").unwrap_or(head);
    let mut chain=vec![high.clone()];
    chain.extend(torso_chain(&names,source_roles).into_iter().map(str::to_owned));
    if chain.last()!=Some(pelvis) || !chain.contains(chest) {return None;}
    let mut request=serde_json::json!({"chest":chest,"pelvis":pelvis,"head":head,"high":high,"torso":chain,"forward":facing(&names,&children,source_roles)});
    let carried=chest_carried_bones(source,&names,&children,source_roles,earlier);
    if !carried.is_empty() {request["carried"]=serde_json::json!(carried);}
    Some(request)
}
/// Bones of the rig's own that hang on the chest and carry its skin there,
/// without being recognised as breasts (a breast with a base and surface bones
/// named in another language): the branches of a left/right pair of non-role
/// children of a torso bone above the pelvis (same parent, mirrored sideways),
/// with no role bone in them (never a shoulder or an arm), none named as another
/// part (ribbons, capes, accessories, butts) and no rigid-body physics, each
/// branch as compact as a branched breast (`NAMED_BREAST_BONES`,
/// `NAMED_BREAST_REACH`; a sash or cape reaches farther). breast_bones.py counts their skin as chest surface and
/// can move it to the bones it adds. A single bone (a bow in the middle) never
/// counts. A pair whose branches have rigid bodies (an MMD rig's own breast
/// bones) counts too when it is not behind its torso bone and sits between the
/// breast floor and the neck. Bones that do not deform (an MMD rig's
/// `_shadow_` helpers) are left out: they carry no skin. Sorted; empty for most
/// rigs, and then the request is as before. `earlier`: the rule before the last
/// two sentences (`breast_request_with`).
fn chest_carried_bones(source:&[Bone],names:&BTreeMap<&str,&Bone>,children:&BTreeMap<&str,Vec<&str>>,roles:&BTreeMap<String,String>,earlier:bool)->Vec<String> {
    let role_names:BTreeSet<&str>=roles.values().map(String::as_str).collect();
    let (Some(pelvis),Some(head))=(roles.get("pelvis").and_then(|n|names.get(n.as_str())),roles.get("head").and_then(|n|names.get(n.as_str()))) else {return vec![];};
    let torso=(0..3).map(|k|(pelvis.position[k]-head.position[k]).powi(2)).sum::<f64>().sqrt();
    if torso<=1e-6 {return vec![];}
    let parents:Vec<&str>=torso_chain(names,roles).into_iter().filter(|n|*n!=pelvis.name).collect();
    let branch=|root:&str|->Vec<String>{
        let mut out=vec![root.to_owned()];let mut at=0;
        while at<out.len()&&out.len()<=512 {let next:Vec<String>=children.get(out[at].as_str()).into_iter().flatten().map(|c|c.to_string()).collect();out.extend(next);at+=1;}
        out
    };
    let bodies=|b:&Bone|b.details.get("physics").is_some_and(|p|["dynamic_bodies","kinematic_bodies"].iter().any(|k|p[k].as_array().is_some_and(|a|!a.is_empty())));
    let distance=|a:&[f64;3],b:&[f64;3]|(0..3).map(|k|(a[k]-b[k]).powi(2)).sum::<f64>().sqrt();
    // `with_bodies`: Some(false) = no bone of the branch has rigid bodies, Some(true) = at least one has.
    let candidates=|with_bodies:bool|->Vec<&Bone>{source.iter().filter(|b|b.parent.as_deref().is_some_and(|p|parents.contains(&p))&&!role_names.contains(b.name.as_str())&&{
        let all=branch(&b.name);
        all.len()<=NAMED_BREAST_BONES && all.iter().all(|n|!role_names.contains(n.as_str())&&!named_secondary(n)&&!rigid_named(n)&&!named_butt(n)
            &&names.get(n.as_str()).is_some_and(|x|(with_bodies||!bodies(x))&&distance(&x.position,&b.position)<=NAMED_BREAST_REACH*torso))
            && (!with_bodies||all.iter().any(|n|names.get(n.as_str()).is_some_and(|x|bodies(x))))
    }).collect()};
    let mut paired=mirrored_pairs(&candidates(false),names,children,roles,torso,|_,_|true);
    if !earlier {
        // Pairs with rigid bodies: only on the front of the upper chest.
        let high=roles.get("neck").and_then(|n|names.get(n.as_str())).unwrap_or(head).position[2];
        let floor=breast_floor(names,roles,pelvis.position[2],high);
        paired.extend(mirrored_pairs(&candidates(true),names,children,roles,torso,|forward,z|forward>=0.&&z>floor&&z<high));
    }
    // A bone without the deform detail (an older inspection) counts as deforming.
    let deforms=|n:&str|earlier||names.get(n).is_none_or(|b|b.details.get("deform").and_then(|v|v.as_bool())!=Some(false));
    let mut out:Vec<String>=paired.into_iter().flat_map(|r|branch(r)).filter(|n|deforms(n)).collect();
    out.sort();out.dedup();
    out
}
/// Breast-named bones that carry skin weight themselves or below them, even when
/// other parts hang from them. A rig with these is never given added breast bones.
pub fn breast_named_bones(source: &[Bone], weighted: &[String]) -> Vec<String> {
    let weighted: BTreeSet<&str> = weighted.iter().map(String::as_str).collect();
    let mut children = BTreeMap::<&str, Vec<&str>>::new();
    for bone in source { if let Some(parent) = bone.parent.as_deref() { children.entry(parent).or_default().push(&bone.name); } }
    source.iter().filter(|b| named_breast(&b.name) && {
        let mut pending = vec![b.name.as_str()];
        let mut seen = BTreeSet::new();
        let mut found = false;
        while let Some(n) = pending.pop() {
            if !seen.insert(n) || seen.len() > 512 { break; }
            if weighted.contains(n) { found = true; break; }
            pending.extend(children.get(n).into_iter().flatten().copied());
        }
        found
    }).map(|b| b.name.clone()).collect()
}
pub fn breast_bones(source: &[Bone], weighted: &[String], source_roles: &BTreeMap<String,String>) -> Vec<String> {
    let names: BTreeMap<_,_> = source.iter().map(|b| (b.name.as_str(),b)).collect();
    let mut children=BTreeMap::<&str,Vec<&str>>::new();
    for bone in source{if let Some(parent)=bone.parent.as_deref(){children.entry(parent).or_default().push(&bone.name);}}
    let weighted:BTreeSet<&str>=weighted.iter().map(String::as_str).collect();
    breast_roots(source,&names,&children,&weighted,source_roles,crate::wider_detection::switched_on()).into_iter().map(str::to_owned).collect()
}
/// `breast_bones`; `sided`: false leaves out the pairs named Chest_L / Chest_R
/// (`sided_chest_pairs`), as the rule was before them.
pub fn breast_bones_with(source: &[Bone], weighted: &[String], source_roles: &BTreeMap<String,String>, sided: bool) -> Vec<String> {
    breast_bones_switched(source, weighted, source_roles, sided, crate::wider_detection::switched_on())
}
/// `breast_bones_with`; `wider`: the wider detection's breast rule
/// (`breast_roots_with`), given.
pub fn breast_bones_switched(source: &[Bone], weighted: &[String], source_roles: &BTreeMap<String,String>, sided: bool, wider: bool) -> Vec<String> {
    let names: BTreeMap<_,_> = source.iter().map(|b| (b.name.as_str(),b)).collect();
    let mut children=BTreeMap::<&str,Vec<&str>>::new();
    for bone in source{if let Some(parent)=bone.parent.as_deref(){children.entry(parent).or_default().push(&bone.name);}}
    let weighted:BTreeSet<&str>=weighted.iter().map(String::as_str).collect();
    breast_roots_with(source,&names,&children,&weighted,source_roles,sided,wider).into_iter().map(str::to_owned).collect()
}
/// The model's own breast bones named Chest_L / Chest_R: the breast pairs found
/// by their sided chest name (`sided_chest_pairs`), sorted. The same rule is
/// `ownChestBreasts` in src/preparation/secondary-bones.ts.
pub fn own_chest_breasts(source: &[Bone], weighted: &[String], source_roles: &BTreeMap<String,String>) -> Vec<String> {
    let names: BTreeMap<_,_> = source.iter().map(|b| (b.name.as_str(),b)).collect();
    let mut children=BTreeMap::<&str,Vec<&str>>::new();
    for bone in source{if let Some(parent)=bone.parent.as_deref(){children.entry(parent).or_default().push(&bone.name);}}
    let weighted:BTreeSet<&str>=weighted.iter().map(String::as_str).collect();
    sided_chest_pairs(source,&names,&children,&weighted,source_roles).into_iter().map(str::to_owned).collect()
}
/// The breast bones Blender adds to a rig without its own (breast_bones.py `NAMES`).
pub const GENERATED_BREAST_BONES: [&str; 2] = ["DMB_Breast_L", "DMB_Breast_R"];
/// A project uses breast bones added by the builder: breast motion is on
/// (`breast_motion`) and the kept moving parts (`physics_roots`) hold
/// `DMB_Breast_L` or `DMB_Breast_R`. The same rule is `usesGeneratedBreasts` in
/// src/preparation/secondary-bones.ts.
pub fn uses_generated_breasts(options: &PreparationOptions) -> bool {
    options.values.get("breast_motion").and_then(|v| v.as_bool()) == Some(true)
        && options.values.get("physics_roots").and_then(|v| v.as_array())
            .is_some_and(|roots| roots.iter().any(|r| r.as_str().is_some_and(|r| GENERATED_BREAST_BONES.contains(&r))))
}
/// A project prepared with added breast bones on a rig that also has its own
/// pair named Chest_L / Chest_R (`own_chest_breasts`): such a project keeps
/// being given the added bones, exactly as before, until the user switches to
/// the model's own (Prepare model suggests it). Its breast bone generation is
/// decided and requested by the earlier rules (`breast_bones_with` without the
/// sided pairs, `breast_request_with` earlier).
pub fn earlier_generation(source: &[Bone], weighted: &[String], source_roles: &BTreeMap<String,String>, options: &PreparationOptions) -> bool {
    uses_generated_breasts(options) && !own_chest_breasts(source, weighted, source_roles).is_empty()
}
/// Kept moving parts that are the model's own breast bones named Chest_L /
/// Chest_R (`own_chest_breasts`) and have no part type yet (`physics_kinds`),
/// with breast motion on: preparation gives them the breast part type, as the
/// page does (`withCharmKinds` in src/preparation/secondary-bones.ts). A part
/// type the user chose is never replaced. Sorted.
pub fn own_breast_kinds(source: &[Bone], weighted: &[String], options: &PreparationOptions) -> Vec<String> {
    if options.values.get("breast_motion").and_then(|v| v.as_bool()) != Some(true) { return vec![]; }
    let Ok(source_roles) = roles(options, "source_roles") else { return vec![] };
    let kept: Vec<String> = serde_json::from_value(options.values.get("physics_roots").cloned().unwrap_or_default()).unwrap_or_default();
    let chosen = options.values.get("physics_kinds").and_then(|v| v.as_object());
    own_chest_breasts(source, weighted, &source_roles).into_iter()
        .filter(|root| kept.contains(root) && !chosen.is_some_and(|k| k.contains_key(root)))
        .collect()
}
fn roles(options: &PreparationOptions, key: &str) -> Result<BTreeMap<String,String>> {
    serde_json::from_value(options.values.get(key).cloned().unwrap_or_default())
        .map_err(|_| invalid("Review the source and target body roles before keeping physics bones."))
}
pub fn candidates(source: &[Bone], weighted: &[String], source_roles: &BTreeMap<String,String>, target_roles: &BTreeMap<String,String>) -> Result<Vec<PhysicsGroup>> {
    candidates_with(source, weighted, source_roles, target_roles, None)
}
/// `breasts`: Some(true) adds breast bones as moving parts; Some(false) and None
/// leave them on the body even when the source gives them physics
/// (`still_breasts`).
pub fn candidates_with(source: &[Bone], weighted: &[String], source_roles: &BTreeMap<String,String>, target_roles: &BTreeMap<String,String>, breasts: Option<bool>) -> Result<Vec<PhysicsGroup>> {
    candidates_motion(source, weighted, source_roles, target_roles, breasts, None)
}
/// `butts`: Some(true) adds butt bones as moving parts, Some(false) leaves them
/// on the hips even when the source gives them physics, None keeps the earlier
/// behavior (butt bones move only when the source gives them physics or names).
pub fn candidates_motion(source: &[Bone], weighted: &[String], source_roles: &BTreeMap<String,String>, target_roles: &BTreeMap<String,String>, breasts: Option<bool>, butts: Option<bool>) -> Result<Vec<PhysicsGroup>> {
    candidates_switched(source, weighted, source_roles, target_roles, breasts, butts, crate::cloak_rules::switches())
}
/// `candidates_motion` with the cloak rules' switches given (`cloak_rules`).
pub fn candidates_switched(source: &[Bone], weighted: &[String], source_roles: &BTreeMap<String,String>, target_roles: &BTreeMap<String,String>, breasts: Option<bool>, butts: Option<bool>, switches: crate::cloak_rules::Switches) -> Result<Vec<PhysicsGroup>> {
    candidates_wider(source, weighted, source_roles, target_roles, breasts, butts, switches, crate::wider_detection::switched_on())
}
/// `candidates_switched` with the wider detection given (`wider_detection`).
#[allow(clippy::too_many_arguments)]
pub fn candidates_wider(source: &[Bone], weighted: &[String], source_roles: &BTreeMap<String,String>, target_roles: &BTreeMap<String,String>, breasts: Option<bool>, butts: Option<bool>, switches: crate::cloak_rules::Switches, wider: bool) -> Result<Vec<PhysicsGroup>> {
    candidates_fans(source, weighted, source_roles, target_roles, breasts, butts, switches, wider, crate::wider_detection::DRAPE_FANS)
}
/// Drape fans: each fan joint and the joint it hangs from as a chain. A fan is
/// at least `FAN_JOINTS` weighted end joints (no children, no role) side by side
/// under one joint that is no role and whose nearest role ancestor is an arm or
/// leg joint (`LIMB_LINES`); taken by distance from that joint, their heads go
/// down, lie on one line (each within `FAN_LINE` of the first-to-last span from
/// it), span at least `FAN_SPAN` torso lengths, and the last lies at least
/// `FAN_OFF_LIMB` limb lengths from the limb's line (twist joints along the limb
/// never count). The chain hangs under the joint's other weighted child (no role)
/// nearest the first head and above it; with none, the fan stays as it is. Same
/// as secondary_bones.py drape_fans and secondary-bones.ts drapeFans.
pub fn drape_fans(source: &[Bone], weighted: &[String], source_roles: &BTreeMap<String,String>) -> BTreeMap<String,String> {
    use crate::wider_detection::{FAN_JOINTS,FAN_LINE,FAN_OFF_LIMB,FAN_SPAN,LIMB_LINES};
    let names: BTreeMap<&str,&Bone> = source.iter().map(|b| (b.name.as_str(),b)).collect();
    let mut children = BTreeMap::<&str,Vec<&str>>::new();
    for bone in source { if let Some(parent) = bone.parent.as_deref() { children.entry(parent).or_default().push(&bone.name); } }
    let roles: BTreeSet<&str> = source_roles.values().map(String::as_str).collect();
    let weighted: BTreeSet<&str> = weighted.iter().map(String::as_str).collect();
    let distance = |a: &[f64;3], b: &[f64;3]| (0..3).map(|k| (a[k]-b[k]).powi(2)).sum::<f64>().sqrt();
    let off_line = |p: &[f64;3], start: &[f64;3], axis: &[f64;3]| {
        let d: [f64;3] = std::array::from_fn(|k| p[k]-start[k]);
        let along: f64 = (0..3).map(|k| d[k]*axis[k]).sum();
        ((0..3).map(|k| d[k]*d[k]).sum::<f64>() - along*along).max(0.).sqrt()
    };
    let role_bone = |role: &str| source_roles.get(role).and_then(|n| names.get(n.as_str()).copied());
    let mut result = BTreeMap::new();
    let (Some(pelvis), Some(head)) = (role_bone("pelvis"), role_bone("head")) else { return result; };
    let torso = distance(&pelvis.position, &head.position);
    if torso <= 1e-6 { return result; }
    let nearest = |x: &(f64,&str), y: &(f64,&str)| x.0.total_cmp(&y.0).then(x.1.cmp(y.1));
    for (&parent, kids) in &children {
        if roles.contains(parent) { continue; }
        let Some(bone) = names.get(parent) else { continue; };
        let (mut cursor, mut seen) = (bone.parent.as_deref(), BTreeSet::from([parent]));
        while let Some(name) = cursor {
            if roles.contains(name) || !names.contains_key(name) || !seen.insert(name) { break; }
            cursor = names[name].parent.as_deref();
        }
        let Some(&(_, a, b)) = cursor.and_then(|c| LIMB_LINES.iter().find(|(r,_,_)| source_roles.get(*r).is_some_and(|n| n == c))) else { continue; };
        let mut leaves: Vec<(f64,&str)> = kids.iter().copied()
            .filter(|c| names.contains_key(c) && weighted.contains(c) && !roles.contains(c) && !children.contains_key(c))
            .map(|c| (distance(&names[c].position, &bone.position), c)).collect();
        leaves.sort_by(nearest);
        if leaves.len() < FAN_JOINTS { continue; }
        let fan: Vec<&str> = leaves.iter().map(|(_,c)| *c).collect();
        let points: Vec<[f64;3]> = fan.iter().map(|c| names[c].position).collect();
        if points.windows(2).any(|w| w[1][2] >= w[0][2]) { continue; }
        let (first_head, last_head) = (points[0], points[points.len()-1]);
        let span = distance(&first_head, &last_head);
        if span < FAN_SPAN*torso { continue; }
        let unit: [f64;3] = std::array::from_fn(|k| (last_head[k]-first_head[k])/span);
        if points.iter().any(|p| off_line(p, &first_head, &unit) > FAN_LINE*span) { continue; }
        let (Some(first), Some(second)) = (role_bone(a), role_bone(b)) else { continue; };
        let size = distance(&first.position, &second.position);
        if size <= 1e-6 { continue; }
        let axis: [f64;3] = std::array::from_fn(|k| (second.position[k]-first.position[k])/size);
        if off_line(&last_head, &first.position, &axis) < FAN_OFF_LIMB*size { continue; }
        let top = kids.iter().copied()
            .filter(|c| names.contains_key(c) && !fan.contains(c) && weighted.contains(c) && !roles.contains(c) && names[c].position[2] > first_head[2])
            .map(|c| (distance(&names[c].position, &first_head), c)).min_by(nearest);
        let Some((_, top)) = top else { continue; };
        result.insert(fan[0].to_owned(), top.to_owned());
        for pair in fan.windows(2) { result.insert(pair[1].to_owned(), pair[0].to_owned()); }
    }
    result
}
/// The parent a bone hangs from in the kept chain: a drape fan's (`moved`, `drape_fans`) or its own.
fn chained_parent<'a>(moved: &'a BTreeMap<String,String>, names: &BTreeMap<&str,&'a Bone>, name: &str) -> Option<&'a str> {
    moved.get(name).map(String::as_str).or_else(|| names.get(name).and_then(|b| b.parent.as_deref()))
}
/// `candidates_wider` with drape fans given (`wider_detection::DRAPE_FANS`): each
/// fan's joints are kept as the chain `drape_fans` gives. Whether a joint is a
/// moving part is judged on the model's own joints; only the bones a part takes
/// along follow the chain, so the joint a fan hangs from never becomes a moving
/// part by it.
#[allow(clippy::too_many_arguments)]
pub fn candidates_fans(source: &[Bone], weighted: &[String], source_roles: &BTreeMap<String,String>, target_roles: &BTreeMap<String,String>, breasts: Option<bool>, butts: Option<bool>, switches: crate::cloak_rules::Switches, wider: bool, fans: bool) -> Result<Vec<PhysicsGroup>> {
    let names: BTreeMap<_,_> = source.iter().map(|b| (b.name.as_str(),b)).collect();
    if names.len() != source.len() { return Err(invalid("Duplicate source bone identities.")); }
    let mut children=BTreeMap::<&str,Vec<&str>>::new();
    for bone in source{if let Some(parent)=bone.parent.as_deref(){children.entry(parent).or_default().push(&bone.name);}}
    let mut physical: BTreeSet<_> = source.iter().filter(|b| b.details.get("physics").is_some_and(|p| p["policy"] == BINDING_POLICY && p["dynamic_bodies"].as_array().is_some_and(|v| !v.is_empty() && v.iter().all(|n| n.as_str().is_some_and(|n| !n.is_empty()))))).map(|b| b.name.as_str()).collect();
    let weighted_set:BTreeSet<&str>=weighted.iter().map(String::as_str).collect();
    let breast_set=breast_roots(source,&names,&children,&weighted_set,source_roles,wider);
    let butt_set=butt_roots(source,&names,&children,&weighted_set,source_roles,wider);
    // With breast motion off or unset no breast rule's bone moves, also with the rig's own physics.
    let still=if breasts==Some(true) {BTreeSet::new()} else {still_breasts(source,&names,&children,&weighted_set,source_roles)};
    physical.retain(|n|!still.contains(n));
    if butts==Some(false) {physical.retain(|n|!butt_set.contains(n));}
    let verified=physical.clone();
    let moved = if fans { drape_fans(source, weighted, source_roles) } else { BTreeMap::new() };
    let mut chained=BTreeMap::<&str,Vec<&str>>::new();
    for bone in source{if let Some(parent)=chained_parent(&moved,&names,&bone.name){chained.entry(parent).or_default().push(&bone.name);}}
    // FBX/GLB rigs often have usable secondary chains without rigid bodies.
    // Require a semantic hint (or a long hanging chain) PLUS multiple weighted, spatially separated
    // joints. Existing physical rigs always retain their original boundaries.
    let automatic=source.iter().filter(|b|(named_secondary(&b.name)||(wider&&wider_named(&b.name))||hanging_chain(b,&names,&children,&weighted_set,source_roles,wider)||gun_charm(b,&names,&children,source_roles))
        && !rigid_named(&b.name) && !ring_chain(b,&names,&children,source_roles) && !breast_set.contains(b.name.as_str()) && !still.contains(b.name.as_str()) && !(butts==Some(false) && butt_set.contains(b.name.as_str())));
    for bone in automatic {
        let mut branch=BTreeSet::new();let mut pending=vec![bone.name.as_str()];
        while let Some(n)=pending.pop(){if !branch.insert(n)||branch.len()>512{return Err(invalid("Secondary chain is cyclic or exceeds 512 bones."));}pending.extend(chained.get(n).into_iter().flatten().copied());}
        if branch.iter().any(|n|verified.contains(n)||source_roles.values().any(|r|r==n)
            || names[n].details.get("physics").is_some_and(|p|["dynamic_bodies","kinematic_bodies"].iter().any(|k|p[k].as_array().is_some_and(|a|!a.is_empty())))){continue;}
        let used=weighted.iter().filter(|n|branch.contains(n.as_str())).map(|n|names[n.as_str()]).collect::<Vec<_>>();
        if used.len()>=2 && used.iter().skip(1).any(|b|(0..3).map(|k|(b.position[k]-used[0].position[k]).powi(2)).sum::<f64>()>1e-10){physical.insert(bone.name.as_str());}
    }
    // A breast (or butt) is usually one weighted bone; it moves as a whole.
    let unbound=|root:&str|!names[root].details.get("physics").is_some_and(|p|["dynamic_bodies","kinematic_bodies"].iter().any(|k|p[k].as_array().is_some_and(|a|!a.is_empty())));
    if breasts==Some(true) {
        for root in &breast_set { if unbound(root) {physical.insert(root);} }
    }
    if butts==Some(true) {
        for root in &butt_set { if unbound(root) {physical.insert(root);} }
    }
    let mut groups = vec![];
    for &root in &physical {
        let mut cursor = chained_parent(&moved, &names, root);
        let mut seen = BTreeSet::from([root]);
        let mut dynamic_parent = false;
        let mut anchor = None;
        while let Some(name) = cursor {
            if !seen.insert(name) || !names.contains_key(name) { return Err(invalid("Invalid source physics bone ancestry.")); }
            dynamic_parent |= physical.contains(name);
            if anchor.is_none() && source_roles.values().any(|n| n == name) { anchor = Some(name); }
            cursor = chained_parent(&moved, &names, name);
        }
        let Some(anchor) = anchor else { continue; };
        if dynamic_parent { continue; }
        let mut branch = vec![];
        let mut queue = VecDeque::from([root]);
        while let Some(name) = queue.pop_front() {
            if branch.iter().any(|n| n == name) || branch.len() >= 512 { return Err(invalid("Source physics branch is cyclic or exceeds 512 bones.")); }
            branch.push(name.to_string());
            for &child in names.keys() { if chained_parent(&moved, &names, child) == Some(name) { queue.push_back(child); } }
        }
        if branch.iter().any(|n| source_roles.values().any(|r| r == n)) { continue; }
        let used: Vec<_> = weighted.iter().filter(|n| branch.contains(n)).cloned().collect::<BTreeSet<_>>().into_iter().collect();
        if used.is_empty() { continue; }
        let Some((role,_)) = source_roles.iter().find(|(_,n)| n.as_str() == anchor) else { continue; };
        let Some(destination) = target_roles.get(role).filter(|n| !n.is_empty()) else { continue; };
        // A long piece hanging from the shoulder is carried by the chest (cloak_rules).
        if switches.chest_anchor {
            if let Some((chest, target_chest)) = crate::cloak_rules::chest_carrier(role, root, &used, &names, source_roles, target_roles) {
                groups.push(PhysicsGroup { root: root.into(), source_anchor: chest.clone(), target_anchor: target_chest.clone(), source_bones: branch, weighted_bones: used });
                continue;
            }
        }
        groups.push(PhysicsGroup { root: root.into(), source_anchor: anchor.into(), target_anchor: destination.clone(), source_bones: branch, weighted_bones: used });
    }
    Ok(groups)
}
/// The review issue kind of `stale_groups_message` (the page offers its one-click fix).
pub const STALE_GROUPS_KIND: &str = "stale_physics_groups";
/// Saved moving-part roots that are no longer detected groups. The same text is in
/// secondary_bones.py (`tests/page_names.rs` checks it).
pub fn stale_groups_message() -> String {
    use crate::page_names::{LOAD_AND_CHECK, MOVING_PARTS_TAB, USE_DETECTED_GROUPS};
    format!("Some saved moving parts are no longer found in your model. On the {MOVING_PARTS_TAB} tab, press {USE_DETECTED_GROUPS} (or {LOAD_AND_CHECK} if you changed the model file).")
}
/// The most moving-part bones one preparation keeps, all kept groups together.
/// The same number is `MAX_KEPT_BONES` in secondary_bones.py and in
/// src/preparation/secondary-bones.ts (`tests/kept_bone_limit.rs` compares the
/// three). The per-chain walk guards (512 steps) are a separate bound.
pub const MAX_KEPT_BONES: usize = 1024;
/// How many of the largest kept groups `too_many_bones_message` names.
pub const LARGEST_NAMED: usize = 5;
/// One group in `too_many_bones_message`: its root bone and its bone count.
pub const KEPT_GROUP_SIZE: &str = "{root} ({count})";
/// Two kept groups that share bones. `{first}` and `{second}` are their root
/// bones. The same text is SHARED_KEPT_BONES in secondary_bones.py.
pub fn shared_bones_template() -> String {
    use crate::page_names::MOVING_PARTS_TAB;
    format!("The moving parts {{first}} and {{second}} share bones, so they cannot both be kept. On the {MOVING_PARTS_TAB} tab, keep only one of them.")
}
/// More kept bones than `MAX_KEPT_BONES`. The same text is TOO_MANY_KEPT_BONES
/// in secondary_bones.py.
pub fn too_many_bones_template() -> String {
    use crate::page_names::MOVING_PARTS_TAB;
    format!("The kept moving parts have {{total}} bones, more than the limit of {{limit}}. The largest, with their bone counts: {{largest}}. On the {MOVING_PARTS_TAB} tab, leave some of them out until the total is {{limit}} or less; a part that is left out follows the body and stays still.")
}
/// Fills `{key}` placeholders in one pass (as Python's str.format does), so a
/// bone name that holds braces is never filled again.
fn fill(template: &str, values: &[(&str, String)]) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('}').map(|end| (&after[..end], end)).and_then(|(key, end)| values.iter().find(|(k, _)| *k == key).map(|(_, v)| (v, end))) {
            Some((value, end)) => { out.push_str(value); rest = &after[end + 1..]; }
            None => { out.push('{'); rest = after; }
        }
    }
    out.push_str(rest);
    out
}
pub fn shared_bones_message(first: &str, second: &str) -> String {
    fill(&shared_bones_template(), &[("first", first.into()), ("second", second.into())])
}
/// `groups`: the kept groups; the largest `LARGEST_NAMED` are named, by bone
/// count and then by root name, so Rust and Python give the same line.
pub fn too_many_bones_message(total: usize, groups: &[PhysicsGroup]) -> String {
    too_many_bones_message_for(total, groups.iter().map(|g| (g.root.as_str(), g.source_bones.len())))
}
/// `too_many_bones_message` from each kept group's root and bone count (what
/// the check behind the review has: deadlock-cloth-authoring `secondary.rs`).
pub fn too_many_bones_message_for<'a>(total: usize, groups: impl IntoIterator<Item = (&'a str, usize)>) -> String {
    let mut largest: Vec<(&str, usize)> = groups.into_iter().collect();
    largest.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let largest = largest.iter().take(LARGEST_NAMED)
        .map(|(root, count)| fill(KEPT_GROUP_SIZE, &[("root", (*root).to_owned()), ("count", count.to_string())]))
        .collect::<Vec<_>>().join(", ");
    fill(&too_many_bones_template(), &[("total", total.to_string()), ("limit", MAX_KEPT_BONES.to_string()), ("largest", largest)])
}
/// The check on the kept groups as a whole: groups that share bones (the first
/// pair in the groups' order), then the total against `MAX_KEPT_BONES`. The
/// same check is kept_bones_problem in secondary_bones.py.
pub fn kept_bones_problem(groups: &[PhysicsGroup]) -> Option<String> {
    for (at, first) in groups.iter().enumerate() {
        let bones: BTreeSet<&String> = first.source_bones.iter().collect();
        if let Some(second) = groups[at + 1..].iter().find(|g| g.source_bones.iter().any(|b| bones.contains(b))) {
            return Some(shared_bones_message(&first.root, &second.root));
        }
    }
    let total: usize = groups.iter().map(|g| g.source_bones.len()).sum();
    (total > MAX_KEPT_BONES).then(|| too_many_bones_message(total, groups))
}
/// The most kept groups automatic secondary motion moves (Physics & preview →
/// Automatic). Kept bones without automatic motion have no such limit. The same
/// number is `MAX_KEPT_GROUPS` in secondary_bones.py and in
/// src/preparation/secondary-bones.ts (`tests/kept_bone_limit.rs` compares the three),
/// and the project's own limit on the groups it names (`MAX_MOTION_GROUPS`).
pub const MAX_KEPT_GROUPS: usize = deadlock_project::customization::MAX_MOTION_GROUPS;
/// The name stem of a group's root: the root without its trailing ASCII digits
/// and separators (`_`, `.`, `-`, space), or the whole root when nothing else is
/// left. A number before a side mark (`numbered_side`) goes too and the mark
/// stays, so left and right are two stems (`Sleeve10_0.R` is `Sleeve.R`, as
/// `Sleeve.R.010` is). The same rule is `groupStem` in
/// src/preparation/secondary-bones.ts (both tests use the same cases).
pub fn group_stem(root: &str) -> std::borrow::Cow<'_, str> {
    let bare = |name: &'_ str| name.trim_end_matches(|c: char| c.is_ascii_digit() || SEPARATORS.contains(&c)).len();
    let stem = &root[..bare(root)];
    if stem.is_empty() { return root.into(); }
    match numbered_side(stem) {
        Some(at) if bare(&stem[..at]) > 0 => format!("{}{}", &stem[..bare(&stem[..at])], &stem[at..]).into(),
        _ => stem.into(),
    }
}
const SEPARATORS: [char; 4] = ['_', '.', '-', ' '];
/// Where the side mark after a name's last number starts: a side word
/// (`SIDE_WORDS`, 左, 右) with nothing but separators or brackets around it.
fn numbered_side(name: &str) -> Option<usize> {
    let at = name.rfind(|c: char| c.is_ascii_digit())? + 1;
    let word = name[at..].trim_matches(|c: char| SEPARATORS.contains(&c) || matches!(c, '[' | ']' | '(' | ')')).to_lowercase();
    (SIDE_WORDS.contains(&word.as_str()) || word == "左" || word == "右").then_some(at)
}
/// Groups with one anchor bone and one name stem (`group_stem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupFamily {
    pub anchor: String,
    pub stem: String,
    pub roots: Vec<String>,
}
/// The families of `groups` (root, anchor bone), the largest first, then by stem
/// and anchor. Same order as `groupFamilies` in secondary-bones.ts.
pub fn group_families<'a>(groups: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<GroupFamily> {
    let mut families = BTreeMap::<(String, String), Vec<String>>::new();
    for (root, anchor) in groups {
        families.entry((group_stem(root).to_string(), anchor.to_string())).or_default().push(root.to_string());
    }
    let mut out: Vec<GroupFamily> = families.into_iter().map(|((stem, anchor), roots)| GroupFamily { anchor, stem, roots }).collect();
    out.sort_by(|a, b| b.roots.len().cmp(&a.roots.len()).then_with(|| a.stem.cmp(&b.stem)).then_with(|| a.anchor.cmp(&b.anchor)));
    out
}
/// One family in `too_many_groups_message`.
pub const GROUP_FAMILY_SIZE: &str = "{stem} on {anchor} ({count})";
/// More kept groups than `MAX_KEPT_GROUPS`, for automatic motion.
pub fn too_many_groups_template() -> String {
    use crate::page_names::MOVING_PARTS_TAB;
    format!("Automatic motion can move at most {{limit}} moving-part groups, and {{total}} are kept. The largest families of groups (one body bone and one name), with their group counts: {{families}}. On the {MOVING_PARTS_TAB} tab, untick whole families or other groups until {{limit}} or fewer are kept; a part that is left out follows the body and stays still.")
}
/// `groups`: every kept group as (root, anchor bone); the largest `LARGEST_NAMED`
/// families are named. The review (with the hero-side anchors of the plan) and
/// Analyze (the anchors in the prepared model, the same bones) give the same line.
pub fn too_many_groups_message<'a>(groups: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let families = group_families(groups);
    let total: usize = families.iter().map(|f| f.roots.len()).sum();
    let named = families.iter().take(LARGEST_NAMED)
        .map(|f| fill(GROUP_FAMILY_SIZE, &[("stem", f.stem.clone()), ("anchor", f.anchor.clone()), ("count", f.roots.len().to_string())]))
        .collect::<Vec<_>>().join(", ");
    fill(&too_many_groups_template(), &[("total", total.to_string()), ("limit", MAX_KEPT_GROUPS.to_string()), ("families", named)])
}
/// The roots of the groups kept in both plans whose hero bone differs: the
/// groups of a model `prepared` under earlier moving-part rules (such as the
/// chest anchor) that this version (`current`) would hang elsewhere. A group
/// kept in only one plan is left to the kept-choice check. Sorted by root.
pub fn carriers_changed(prepared: &[PhysicsGroup], current: &[PhysicsGroup]) -> Vec<String> {
    prepared.iter()
        .filter(|old| current.iter().any(|now| now.root == old.root && now.target_anchor != old.target_anchor))
        .map(|old| old.root.clone()).collect::<BTreeSet<_>>().into_iter().collect()
}
/// The `carriers_changed` groups that hung from an upper arm of the hero
/// (`target_roles` upperarm_L / upperarm_R) and now hang from its chest: the
/// one change the earlier-version card's Moving parts line describes.
pub fn arm_panels_moved_to_chest(prepared: &[PhysicsGroup], current: &[PhysicsGroup], target_roles: &BTreeMap<String, String>) -> Vec<String> {
    let role = |r: &str| target_roles.get(r).filter(|n| !n.is_empty());
    let Some(chest) = role("chest") else { return vec![] };
    let arms: Vec<&String> = ["upperarm_L", "upperarm_R"].into_iter().filter_map(role).collect();
    carriers_changed(prepared, current).into_iter().filter(|root| {
        prepared.iter().any(|old| &old.root == root && arms.contains(&&old.target_anchor))
            && current.iter().any(|now| &now.root == root && &now.target_anchor == chest)
    }).collect()
}
/// The kept groups automatic motion moves, in the order Analyze takes them
/// (deadlock-cloth-authoring `secondary::setup_with`): the Physics page's saved
/// selection (`selection`) narrowed to the kept groups when any of it is kept,
/// else every kept group.
pub fn moving_groups(kept: &[PhysicsGroup], selection: Option<&[String]>) -> Vec<PhysicsGroup> {
    let chosen: Vec<PhysicsGroup> = selection.unwrap_or_default().iter()
        .filter_map(|root| kept.iter().find(|g| &g.root == root).cloned()).collect();
    if chosen.is_empty() { kept.to_vec() } else { chosen }
}
/// The group count against `MAX_KEPT_GROUPS` (only automatic motion has the limit).
pub fn kept_groups_problem(groups: &[PhysicsGroup]) -> Option<String> {
    (groups.len() > MAX_KEPT_GROUPS).then(|| too_many_groups_message(groups.iter().map(|g| (g.root.as_str(), g.target_anchor.as_str()))))
}
/// Bones of saved groups that hang from a gun this conversion leaves out: they
/// leave the model with the gun, so they need no body mapping.
pub fn bones_on_removed_guns(source: &[Bone], options: &PreparationOptions, gun: Option<&crate::weapon::Plan>) -> BTreeSet<String> {
    let Some(gun) = gun else { return BTreeSet::new() };
    if options.values.get("preserve_physics_bones").and_then(|v| v.as_bool()) != Some(true) { return BTreeSet::new(); }
    let removed = gun.removed_ids();
    if removed.is_empty() { return BTreeSet::new(); }
    let roots: Vec<String> = serde_json::from_value(options.values.get("physics_roots").cloned().unwrap_or_default()).unwrap_or_default();
    let source_roles = roles(options, "source_roles").unwrap_or_default();
    let mut children = BTreeMap::<&str, Vec<&str>>::new();
    for bone in source { if let Some(parent) = bone.parent.as_deref() { children.entry(parent).or_default().push(&bone.name); } }
    let mut out = BTreeSet::new();
    for root in roots.iter().filter(|r| removed.iter().any(|id| on_gun(r, source, &source_roles, id))) {
        let mut pending = vec![root.as_str()];
        while let Some(name) = pending.pop() {
            if !out.insert(name.to_string()) { continue; }
            pending.extend(children.get(name).into_iter().flatten().copied());
        }
    }
    out
}
pub fn selection(source: &[Bone], weighted: &[String], target: &[Bone], options: &PreparationOptions) -> Result<Option<PreservationPlan>> {
    selection_for(source, weighted, target, options, None)
}
/// `gun`: the fitted or removed gun of this conversion. Moving parts hanging from
/// a replaced gun hang from its main weapon bone (`Plan::anchor`); those on a gun
/// that is left out are left out with it. Keep in sync with secondary_bones.py.
pub fn selection_for(source: &[Bone], weighted: &[String], target: &[Bone], options: &PreparationOptions, gun: Option<&crate::weapon::Plan>) -> Result<Option<PreservationPlan>> {
    let enabled = match options.values.get("preserve_physics_bones") {
        None => false,
        Some(v) => v.as_bool().ok_or_else(|| invalid("Keep existing physics bones must be on or off."))?,
    };
    if !enabled { return Ok(None); }
    let roots: Vec<String> = serde_json::from_value(options.values.get("physics_roots").cloned().unwrap_or_default()).map_err(|_| invalid("Choose the detected physics groups to keep."))?;
    if roots.is_empty() || roots.iter().collect::<BTreeSet<_>>().len() != roots.len() { return Err(invalid("Choose the detected physics groups to keep.")); }
    let source_roles = roles(options,"source_roles")?;
    // Guns left out (a left-out hand or an unused gun-file gun) take their moving parts with them.
    let removed = gun.map(crate::weapon::Plan::removed_ids).unwrap_or_default();
    let roots: Vec<String> = roots.into_iter().filter(|r| !removed.iter().any(|id| on_gun(r, source, &source_roles, id))).collect();
    // Breast groups saved with breast motion on (or before it was asked) stay on the chest while it is off or unset.
    let breasts = breast_motion(options)?;
    let chest = if breasts == Some(true) { vec![] } else { still_breast_bones(source, weighted, &source_roles) };
    let roots: Vec<String> = roots.into_iter().filter(|r| !chest.contains(r)).collect();
    // Butt groups saved with butt motion on stay on the hips once it is off.
    let butts = butt_motion(options)?;
    let butt_set = if butts == Some(false) { butt_bones(source, weighted, &source_roles) } else { vec![] };
    let roots: Vec<String> = roots.into_iter().filter(|r| !butt_set.contains(r)).collect();
    if roots.is_empty() { return Ok(None); }
    let groups = candidates_motion(source, weighted, &source_roles, &roles(options,"target_roles")?, breasts, butts)?;
    if roots.iter().any(|r| !groups.iter().any(|g| &g.root == r)) { return Err(invalid(stale_groups_message())); }
    let mut groups: Vec<_> = groups.into_iter().filter(|g| roots.contains(&g.root)).collect();
    // Each fitted gun carries its own charms (a copied gun's charms stay on the original gun).
    for hand in gun.map(crate::weapon::Plan::hands).unwrap_or_default().into_iter().filter(|h| h.action == "replace" && !h.copy) {
        let id = hand.objects.join("+");
        for group in groups.iter_mut().filter(|g| on_gun(&g.root, source, &source_roles, &id)) {
            if hand.anchor.is_empty() { return Err(invalid("The fitted gun has no weapon bone for its charms. Inspect the source again.")); }
            group.target_anchor = hand.anchor.clone();
        }
    }
    if let Some(problem) = kept_bones_problem(&groups) { return Err(invalid(problem)); }
    let mut exported = BTreeMap::new();
    let names = exported_names(&groups.iter().flat_map(|g| g.source_bones.iter().cloned()).collect::<Vec<_>>());
    for group in &groups {
        if !target.iter().any(|b| b.name == group.target_anchor) { return Err(invalid("Choose a valid target attachment for source physics bones.")); }
        for name in &group.source_bones {
            let output = names[name].clone();
            if output.len() > 63 || output.chars().any(char::is_control) || target.iter().any(|b| b.name == output) { return Err(invalid(format!("A preserved physics bone has a conflicting or unsupported name: {name}"))); }
            exported.insert(name.clone(), output);
        }
    }
    let compiled = target.iter().map(|b| &b.name).chain(exported.values());
    if let Some((first, second)) = deadlock_skeleton::aliases::compiled_name_collision(compiled) {
        return Err(invalid(deadlock_skeleton::aliases::compiled_name_error(&first, &second)));
    }
    Ok(Some(PreservationPlan { policy: POLICY.into(), groups, exported_bones: exported, new_physics: false, in_game_motion_tested: false }))
}
/// The prepared names of kept moving-part bones: PREFIX and the source name.
/// The model compiler writes every byte other than ASCII letters, digits and _
/// as _, so names that differ only there would become one bone (skirt
/// panels such as 侧裙_0_0, 前裙_0_0 and 后裙_0_0, two Chinese characters each).
/// Those take `distinct_name`; every other name is unchanged.
/// Keep in sync with secondary_bones.py exported_names.
pub fn exported_names(names: &[String]) -> BTreeMap<String, String> {
    let spelled = |n: &str| deadlock_skeleton::aliases::compiler_spelling(&format!("{PREFIX}{n}"));
    let mut counts = BTreeMap::<String, usize>::new();
    for name in names { *counts.entry(spelled(name)).or_default() += 1; }
    names.iter().map(|n| (n.clone(), if counts[&spelled(n)] > 1 { distinct_name(n) } else { format!("{PREFIX}{n}") })).collect()
}
/// A kept bone whose plain name the compiler would merge with another's keeps
/// its name and gets the first six hex digits of its name's SHA-256 (UTF-8).
pub fn distinct_name(name: &str) -> String {
    let digest = sha2::Sha256::digest(name.as_bytes());
    format!("{PREFIX}{name}_{:02x}{:02x}{:02x}", digest[0], digest[1], digest[2])
}
/// Previous direct/following choices stay saved for an off/on toggle.
pub fn body_options(options: &PreparationOptions, plan: Option<&PreservationPlan>) -> PreparationOptions {
    let mut result = options.clone();
    if let Some(plan) = plan {
        for key in ["mapping", "mapping_anchors"] {
            if let Some(values) = result.values.get_mut(key).and_then(|v| v.as_object_mut()) {
                for name in plan.exported_bones.keys() { values.remove(name); }
            }
        }
    }
    result
}
pub fn export_skeleton(original: &Skeleton, original_target: &[PreparedBone], output: &[PreparedBone], source: &[Bone], plan: Option<&PreservationPlan>) -> Result<Skeleton> {
    export_chained_skeleton(original, original_target, output, source, plan, &BTreeMap::new())
}
/// The drape fans the preparation hangs as one chain (`drape_fans`) for the kept
/// choices in `options`: none unless `DRAPE_FANS` is on and existing physics
/// bones are kept. The worker hangs the same joints so (`kept_parents`).
pub fn kept_fans(source: &[Bone], weighted: &[String], options: &PreparationOptions) -> Result<BTreeMap<String,String>> {
    if !crate::wider_detection::DRAPE_FANS || options.values.get("preserve_physics_bones").and_then(serde_json::Value::as_bool) != Some(true) { return Ok(BTreeMap::new()); }
    Ok(drape_fans(source, weighted, &roles(options, "source_roles")?))
}
/// `export_skeleton` where a drape fan's joints hang from their kept chain
/// (`fans`, from `kept_fans`) instead of the model's parent.
pub fn export_chained_skeleton(original: &Skeleton, original_target: &[PreparedBone], output: &[PreparedBone], source: &[Bone], plan: Option<&PreservationPlan>, fans: &BTreeMap<String,String>) -> Result<Skeleton> {
    let count = original_target.len();
    let added = plan.map_or(0, |p| p.exported_bones.len());
    if output.len() != count + added || serde_json::to_value(&output[..count])? != serde_json::to_value(original_target)? { return Err(invalid("Preparation changed original hero bones or returned unexpected physics bones.")); }
    let mut skeleton = original.clone();
    if let Some(plan) = plan {
        let byname: BTreeMap<_,_> = source.iter().map(|b| (&b.name,b)).collect();
        let expected = plan.groups.iter().flat_map(|g| g.source_bones.iter().map(move |n| (g,n)));
        for (bone,(group,name)) in output[count..].iter().zip(expected) {
            let parent = if name == &group.root { &group.target_anchor } else {
                let parent = fans.get(name).or_else(|| byname.get(name).and_then(|b| b.parent.as_ref())).ok_or_else(|| invalid("Missing preserved source parent."))?;
                plan.exported_bones.get(parent).ok_or_else(|| invalid("Physics bone parent escaped its reviewed branch."))?
            };
            if bone.name != plan.exported_bones[name] || bone.parent.as_ref() != Some(parent) { return Err(invalid("Preserved physics hierarchy differs from the reviewed source branches.")); }
            skeleton.parents.push(skeleton.names.iter().position(|n| n == parent).ok_or_else(|| invalid("Missing prepared physics bone attachment."))? as i32);
            skeleton.names.push(bone.name.clone());
            skeleton.positions.push(bone.local_position);
            skeleton.rotations.push(bone.local_rotation);
            skeleton.scales.push(bone.local_scale);
            skeleton.flags.push(0x40);
        }
        extensions::extension_identity(&skeleton,original).map_err(|e| invalid(e.to_string()))?;
    }
    let (canonical,_) = transforms::prepare_target(&skeleton).map_err(|e| invalid(e.to_string()))?;
    for (a,b) in canonical.iter().zip(output) {
        if a.matrix.iter().flatten().zip(b.matrix.iter().flatten()).chain(a.inverse_bind_matrix.iter().flatten().zip(b.inverse_bind_matrix.iter().flatten())).any(|(x,y)| !y.is_finite() || (x-y).abs() > 1e-8 * x.abs().max(1.)) { return Err(invalid("Preserved bind matrices do not match their authored local transforms.")); }
    }
    Ok(skeleton)
}
