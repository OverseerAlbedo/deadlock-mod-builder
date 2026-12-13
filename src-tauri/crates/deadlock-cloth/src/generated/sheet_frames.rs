//! Shared cloth orientation, as opposed to independently rotating bone patches.
//! Only source-evidenced neighbors may supply axes. Positions, offsets, masses,
//! rods and motion maps are unchanged; every rest rotation is reconstructed.
use super::{fitting::{cross,dot,rotation,sub,unit,vector},number,roll_lock,usize_field};
use crate::{field,field_mut,invalid,strings,Result};
use deadlock_resource::{Kind,Value};
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Clone,Debug,Serialize,Deserialize,PartialEq,Eq)]
pub struct Frame {
    pub bone:String,
    /// Immediate parent/child pair; includes this bone's position support.
    pub along:[String;2],
    /// One-sided at a real edge, spanning both neighbors inside the sheet.
    pub across:[String;2],
    /// For a joint with no transverse link of its own hanging below a framed
    /// sheet joint (a hem piece below the last linked row): the nearest
    /// ancestor with a frame of its own, whose width `across` is; `along` is
    /// then [its parent, the joint]. Its rest basis is taken where the cloth
    /// hangs settled (`hang`), not at its modelled pose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width_of:Option<String>,
}
#[derive(Clone,Debug,Serialize,Deserialize)]
pub struct FrameProof {
    pub bone:String,
    pub along:[usize;2],
    pub across:[usize;2],
    pub rest_axis_angle_degrees:f64,
    /// A hanging frame's turn (x, y, z, w): its compact basis at rest times its
    /// adjustment is this turn times the native rest orientation (`hang`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hang_turn:Option<[f64;4]>,
}
/// A long garment's joint whose width runs too nearly along its length; the
/// message is `"{AXES_TOO_PARALLEL}: {bone}"` (the build then names the bone as
/// the prepared model does, `generated::planned_sheet`).
pub const AXES_TOO_PARALLEL: &str = "Fabric surface axes are too nearly parallel";
/// The switch of the app, on in this version: a joint whose width runs too
/// nearly along its length on the fit points keeps its own fit, as a hanging
/// joint in the same case does, and is named in the proof
/// (`sheet_stability::Proof::skipped_frames`). Off, such a joint stops the
/// build ([`AXES_TOO_PARALLEL`]).
pub const SWITCH: bool = true;
/// The switch in force: [`SWITCH`].
pub fn switched_on() -> bool {
    SWITCH
}
fn pair<T:Ord>(a:T,b:T)->[T;2] {if a<b {[a,b]}else{[b,a]}}


/// What one frame gives: its fitted basis row (row, control, row value, proof),
/// or its own fit kept, silently (a hanging joint) or named (`Skip`).
enum Fit {Row(usize,usize,Value,FrameProof),Own(usize),Skip(usize)}

/// The fitted bases and their proofs, the joints left with their own fit
/// because their axes are too nearly parallel (only with `skip_parallel`;
/// without it such a joint is refused by name), and the seamed frames
/// (`seamed`, after the others) that do not hold on this model. A seamed
/// frame's width may cross a seam (`seams`) that no native rod joins, since the
/// fabric pass adds a rod there; any seamed frame that does not hold keeps its
/// joint's own fit and is named, it never refuses the model.
pub(super) fn apply(fe:&Value,selected:&[String],seams:&[[String;2]],frames:&[Frame],seamed:&[Frame],skip_parallel:bool)
    ->Result<(Option<Value>,Vec<FrameProof>,Vec<String>,Vec<String>)> {
    if frames.is_empty() && seamed.is_empty(){return Ok((None,vec![],vec![],vec![]));}
    let names=strings(field(fe,"m_CtrlName")?)?;
    let poses=field(fe,"m_InitPose")?.array()?;
    let parents=field(fe,"m_SkelParents")?.array()?;
    let masses=field(fe,"m_NodeInvMasses")?.array()?;
    let static_=usize_field(fe,"m_nStaticNodes")?;
    let driven=usize_field(fe,"m_nFirstPositionDrivenNode")?;
    if names.len()!=poses.len() || names.len()!=parents.len() || names.len()!=masses.len()
        || static_>driven || driven>names.len() {return Err(invalid("Invalid surface fitting partitions."));}
    if !field(fe,"m_SimdNodeBases")?.array()?.is_empty() {
        return Err(invalid("Surface fitting needs verified scalar native bone bases."));
    }
    let lookup=names.iter().enumerate().map(|(i,n)|(n.as_str(),i)).collect::<BTreeMap<_,_>>();
    let selected=selected.iter().map(String::as_str).collect::<BTreeSet<_>>();
    let seams=seams.iter().map(|s|pair(s[0].as_str(),s[1].as_str())).collect::<BTreeSet<_>>();
    let mut reverse=BTreeMap::new();
    for row in field(fe,"m_ReverseOffsets")?.array()? {
        if reverse.insert(usize_field(row,"nBoneCtrl")?,usize_field(row,"nTargetNode")?).is_some() {
            return Err(invalid("Duplicate surface position fit."));
        }
    }
    let mut connected=BTreeSet::new();
    for rod in field(fe,"m_Rods")?.array()? {
        let nodes=field(rod,"nNode")?.array()?;
        if nodes.len()!=2 {return Err(invalid("Invalid surface support rod."));}
        let a=usize::try_from(nodes[0].integer()?).map_err(|_|invalid("Invalid surface support."))?;
        let b=usize::try_from(nodes[1].integer()?).map_err(|_|invalid("Invalid surface support."))?;
        if a>=driven || b>=driven {return Err(invalid("Surface rod uses a fitted output."));}
        if number(field(rod,"flRelaxationFactor")?)?>0. {
            connected.insert(pair(parents[a].integer()?,parents[b].integer()?));
        }
    }
    // The controls each seam joins (only seamed frames may count them).
    let seamed_pairs=seams.iter().filter_map(|s|Some(pair(*lookup.get(s[0])? as i128,*lookup.get(s[1])? as i128))).collect::<BTreeSet<_>>();
    let mut bases=field(fe,"m_NodeBases")?.array()?.to_vec();
    let mut rows=BTreeMap::new();
    for (i,row) in bases.iter().enumerate() {
        if rows.insert(usize_field(row,"nNode")?,i).is_some(){return Err(invalid("Duplicate surface bone basis."));}
    }
    let pos=|i:usize|->Result<[f64;3]>{let p=vector::<8>(&poses[i])?;Ok([p[0],p[1],p[2]])};
    let control=|name:&str|->Result<(usize,usize)>{
        let &ctrl=lookup.get(name).ok_or_else(||invalid(format!("Missing surface control: {name}")))?;
        let &point=reverse.get(&ctrl).ok_or_else(||invalid(format!("Missing compact surface position fit: {name}")))?;
        if !selected.contains(name) || ctrl<driven || point<static_ || point>=driven
            || parents[point].integer()?!=ctrl as i128 || number(&masses[point])?<=0. {
            return Err(invalid("Surface fit escapes its selected fabric supports."));
        }
        Ok((ctrl,point))
    };
    let fit=|f:&Frame,is_seamed:bool,seen:&BTreeSet<usize>,skipped:&[String],bases:&[Value]|->Result<Fit>{
        let (ctrl,point)=control(&f.bone)?;
        if seen.contains(&ctrl) || f.along[0]==f.along[1] || f.across[0]==f.across[1]
            || !f.along.contains(&f.bone) {return Err(invalid("Invalid or duplicate fabric surface frame."));}
        let joined=|a:usize,b:usize|connected.contains(&pair(a as i128,b as i128)) || (is_seamed && seamed_pairs.contains(&pair(a as i128,b as i128)));
        let mut along=[0;2];let mut across=[0;2];
        for (i,name) in f.along.iter().enumerate() {
            let (other,p)=control(name)?;along[i]=p;
            if other!=ctrl && (parents[ctrl].integer()?!=other as i128 && parents[other].integer()?!=ctrl as i128) {
                return Err(invalid("Surface tangent crosses an unrelated skeleton branch."));
            }
        }
        // A borrowed width is checked against the joint whose width it is.
        let width_owner=f.width_of.as_ref().unwrap_or(&f.bone);
        if f.width_of.is_some() && f.along[1]!=f.bone {return Err(invalid("Invalid borrowed fabric surface frame."));}
        let (width_ctrl,_)=control(width_owner)?;
        for (i,name) in f.across.iter().enumerate() {
            let (_,p)=control(name)?;across[i]=p;
            if name!=width_owner && !seams.contains(&pair(width_owner.as_str(),name.as_str())) {
                return Err(invalid("Surface width crosses a seam without render evidence."));
            }
        }
        for name in f.along.iter().filter(|n|*n!=&f.bone) {
            let (other,_)=control(name)?;
            if !joined(ctrl,other) {
                return Err(invalid("Surface frame crosses disconnected native fabric."));
            }
        }
        for name in f.across.iter().filter(|n|*n!=width_owner) {
            let (other,_)=control(name)?;
            if !joined(width_ctrl,other) {
                return Err(invalid("Surface frame crosses disconnected native fabric."));
            }
        }
        if !along.contains(&point){return Err(invalid("Surface frame lost its own position support."));}
        // A hanging joint whose width belongs to a skipped joint keeps its own
        // fit with it.
        if f.width_of.as_ref().is_some_and(|owner|skipped.contains(owner)) {return Ok(Fit::Skip(ctrl));}
        let raw_x=sub(pos(across[1])?,pos(across[0])?);
        let y=unit(sub(pos(along[1])?,pos(along[0])?))?;
        let transverse=sub(raw_x,y.map(|v|v*dot(raw_x,y)));
        let ratio=dot(transverse,transverse)/dot(raw_x,raw_x);
        if !ratio.is_finite() || ratio<0.25 {
            // A hanging joint whose line runs nearly along the width it would
            // borrow keeps its own fit (no proof, no turn).
            if f.width_of.is_some() {return Ok(Fit::Own(ctrl));}
            // With the switch a joint with a width of its own does the same,
            // and is named; a seamed frame always does.
            if skip_parallel || is_seamed {return Ok(Fit::Skip(ctrl));}
            return Err(invalid(format!("{AXES_TOO_PARALLEL}: {}",f.bone)));
        }
        let x=unit(transverse)?;let z=cross(x,y);
        let basis:[[f64;3];3]=std::array::from_fn(|r|[x[r],y[r],z[r]]);
        let rest=vector::<8>(&poses[ctrl])?;
        let r=rotation([rest[4],rest[5],rest[6],rest[7]])?;
        let adjust=roll_lock::quat(std::array::from_fn(|a|std::array::from_fn(|c|
            (0..3).map(|k|basis[k][a]*r[k][c]).sum())));
        let at=*rows.get(&ctrl).ok_or_else(||invalid("Fabric surface lacks a native compact bone basis."))?;
        let mut row=bases[at].clone();
        for (key,node) in ["nNodeX0","nNodeX1","nNodeY0","nNodeY1"].into_iter().zip([across[0],across[1],along[0],along[1]]) {
            *field_mut(&mut row,key)?=Value::new(Kind::I64(node as i64));
        }
        *field_mut(&mut row,"qAdjust")?=Value::new(Kind::Array(adjust.into_iter().map(|q|Value::new(Kind::F32(q as f32))).collect()));
        Ok(Fit::Row(at,ctrl,row,FrameProof{bone:f.bone.clone(),along,across,rest_axis_angle_degrees:ratio.clamp(0.,1.).sqrt().asin().to_degrees(),hang_turn:None}))
    };
    let mut seen=BTreeSet::new();let mut proofs=Vec::new();let mut skipped:Vec<String>=Vec::new();
    // With the switch, the joints with a width of their own come first, so a
    // hanging joint knows whether the width it borrows was skipped.
    let order:Vec<&Frame>=if skip_parallel {
        frames.iter().filter(|f|f.width_of.is_none()).chain(frames.iter().filter(|f|f.width_of.is_some())).collect()
    } else {frames.iter().collect()};
    for f in order {
        match fit(f,false,&seen,&skipped,&bases)? {
            Fit::Row(at,ctrl,row,proof) => {seen.insert(ctrl);bases[at]=row;proofs.push(proof);}
            Fit::Own(ctrl) => {seen.insert(ctrl);}
            Fit::Skip(ctrl) => {seen.insert(ctrl);skipped.push(f.bone.clone());}
        }
    }
    let mut skipped_seamed=Vec::new();
    for f in seamed {
        match fit(f,true,&seen,&skipped,&bases) {
            Ok(Fit::Row(at,ctrl,row,proof)) => {seen.insert(ctrl);bases[at]=row;proofs.push(proof);}
            _ => skipped_seamed.push(f.bone.clone()),
        }
    }
    Ok((Some(Value::new(Kind::Array(bases))),proofs,skipped,skipped_seamed))
}
