//! Where a hem piece hangs. A joint that hangs below the last linked row of a
//! long skirt with no transverse link of its own (`sheet_frames::Frame` with
//! `width_of`) has its cloth line from its parent row's node to its own: on a
//! piece modelled diagonally below that row, the line is far from straight down
//! while the fabric below the joint is not. Standing, the line swings down until
//! its points meet their travel limits, and a base taken at the modelled pose
//! turns the drawn piece with that swing (it hung slanted). How far it swings
//! depends on the values in effect (pose pull, gravity, travel, after
//! Fine-tune): with a stiffer setting it hardly swings at all.
//!
//! So the base's fixed turn is taken where the cloth hangs settled: the whole
//! connected cloth is settled at its bind pose under its own values (the
//! movement preview's solver step without colliders, at a fixed damping, a
//! fixed number of ticks, its rods in a fixed order), and the piece's rest
//! basis is chosen so that, settled, it is drawn as it is modelled against the
//! row it hangs from (that row's own settled turn; for a short chain of such
//! joints, the row above the chain, so the chain hangs in its modelled shape). The nodes, rods, values and
//! every other base are unchanged; only the piece's `qAdjust` differs, and the
//! fitting audit checks it against the recorded turn.
//!
//! The settle exists twice and must stay identical: here and in the movement
//! preview (`src/preview/clothHang.ts`), checked by the shared fixture
//! `deadlock-cloth/tests/fixtures/hang-settle.json`.
use super::{fitting::{dot,rotation,sub,unit,vector},number,roll_lock,usize_field};
use crate::{field,field_mut,invalid,strings,Result};
use deadlock_resource::{Kind,Value};
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet};

/// The settle's tick rate (per second), constraint passes per tick and ticks:
/// the movement preview's solver rate and passes; 1000 ticks leave a hanging
/// skirt still to within float precision.
pub const SETTLE_HZ:f64=60.;
pub const SETTLE_PASSES:usize=4;
pub const SETTLE_TICKS:usize=1000;
/// The settle's damping per second, the same for every node: the hang must not
/// depend on the Damping slider, and without damping a chain does not settle.
pub const SETTLE_DAMPING:f64=10.;

type Mat3=[[f64;3];3];
#[derive(Clone,Debug,Serialize,Deserialize,PartialEq)]
pub struct Rod {pub a:usize,pub b:usize,pub min:f64,pub max:f64,pub weight0:f64}
/// The cloth model as the settle reads it: nodes below `static_nodes` stay at
/// their bind positions; the others carry the game's values (attraction per
/// step, gravity in inches per second squared, travel in inches, 0 = free).
#[derive(Clone,Debug,Default,Serialize,Deserialize,PartialEq)]
pub struct Model {
    pub static_nodes:usize,
    pub positions:Vec<[f64;3]>,
    pub attraction:Vec<f64>,
    pub gravity:Vec<f64>,
    pub travel:Vec<f64>,
    pub rods:Vec<Rod>,
}

/// Node positions after settling the cloth connected to `from` at its bind
/// pose (other nodes stay at their bind positions). Connection runs through
/// rods between simulated nodes; a fixed node ends it.
pub fn settle(m:&Model,from:&[usize])->Vec<[f64;3]> {
    let n=m.positions.len();
    let mut adjacent=vec![Vec::new();n];
    for r in &m.rods {if r.a<n && r.b<n {adjacent[r.a].push(r.b);adjacent[r.b].push(r.a);}}
    let mut inside=vec![false;n];
    let mut todo:Vec<usize>=from.iter().copied().filter(|&i|i<n).collect();
    while let Some(i)=todo.pop() {
        if inside[i] {continue;}
        inside[i]=true;
        if i>=m.static_nodes {todo.extend(adjacent[i].iter().copied());}
    }
    let nodes:Vec<usize>=(m.static_nodes..n).filter(|&i|inside[i]).collect();
    let mut rods:Vec<&Rod>=m.rods.iter().filter(|r|r.a<n && r.b<n && inside[r.a] && inside[r.b]).collect();
    rods.sort_by(|p,q|(p.a.min(p.b),p.a.max(p.b),p.a).cmp(&(q.a.min(q.b),q.a.max(q.b),q.a))
        .then(p.min.total_cmp(&q.min)).then(p.max.total_cmp(&q.max)).then(p.weight0.total_cmp(&q.weight0)));
    let rest=&m.positions;
    let dt=1./SETTLE_HZ;let g=dt*dt;let keep=(1.-SETTLE_DAMPING*dt).max(0.);
    let mut x=rest.clone();let mut prev=rest.clone();
    for _ in 0..SETTLE_TICKS {
        for &i in &nodes {
            let v=[(x[i][0]-prev[i][0])*keep,(x[i][1]-prev[i][1])*keep,(x[i][2]-prev[i][2])*keep];
            prev[i]=x[i];
            x[i]=[x[i][0]+v[0],x[i][1]+v[1],x[i][2]+v[2]-m.gravity[i]*g];
        }
        for &i in &nodes {
            let a=m.attraction[i];
            if a<=0. {continue;}
            for k in 0..3 {x[i][k]+=a*(rest[i][k]-x[i][k]);}
        }
        for _ in 0..SETTLE_PASSES {
            for r in &rods {
                let d=[x[r.b][0]-x[r.a][0],x[r.b][1]-x[r.a][1],x[r.b][2]-x[r.a][2]];
                let l=(d[0]*d[0]+d[1]*d[1]+d[2]*d[2]).sqrt();
                if l<1e-9 {continue;}
                let goal=if l>r.max {r.max} else if l<r.min {r.min} else {continue};
                let c=(l-goal)/l;let w=r.weight0;let w1=1.-w;
                for k in 0..3 {x[r.a][k]+=d[k]*c*w;}
                for k in 0..3 {x[r.b][k]-=d[k]*c*w1;}
            }
            for &i in &nodes {
                let t=m.travel[i];
                if t<=0. {continue;}
                let d=[x[i][0]-rest[i][0],x[i][1]-rest[i][1],x[i][2]-rest[i][2]];
                let l=(d[0]*d[0]+d[1]*d[1]+d[2]*d[2]).sqrt();
                if l>t {let f=t/l;for k in 0..3 {x[i][k]=rest[i][k]+d[k]*f;}}
            }
        }
    }
    x
}

/// The four nodes of a compact base: x from X0 to X1, y from Y0 to Y1.
#[derive(Clone,Copy,Debug,Serialize,Deserialize,PartialEq)]
pub struct Nodes {pub x:[usize;2],pub y:[usize;2]}
/// A base's frame (columns x, y, z), or `None` when it collapses.
pub fn frame(p:&[[f64;3]],b:Nodes)->Option<Mat3> {
    let y=unit(sub(p[b.y[1]],p[b.y[0]])).ok()?;
    let raw=sub(p[b.x[1]],p[b.x[0]]);
    let x=unit(sub(raw,y.map(|v|v*dot(raw,y)))).ok()?;
    let z=[x[1]*y[2]-x[2]*y[1],x[2]*y[0]-x[0]*y[2],x[0]*y[1]-x[1]*y[0]];
    Some(std::array::from_fn(|r|[x[r],y[r],z[r]]))
}
fn mul(a:Mat3,b:Mat3)->Mat3 {std::array::from_fn(|r|std::array::from_fn(|c|(0..3).map(|k|a[r][k]*b[k][c]).sum()))}
fn transpose(a:Mat3)->Mat3 {std::array::from_fn(|r|std::array::from_fn(|c|a[c][r]))}
fn finite(a:&Mat3)->bool {a.iter().flatten().all(|v|v.is_finite())}

/// A hanging piece's adjustment and its turn: settled, the piece is drawn
/// rotated as the row it hangs from is (the row's base frame settled against
/// the same frame at rest; the row's own adjustment cancels out), so it hangs
/// from the row as it is modelled. `rest` and `settled` are node positions;
/// `row` is the row's base; `orientation` is the piece's rest orientation.
/// The turn T satisfies frame(rest) · adjustment = T · orientation. `None`
/// (keep the base as it is) when a frame collapses.
pub fn adjust(rest:&[[f64;3]],settled:&[[f64;3]],own:Nodes,row:Nodes,orientation:Mat3)->Option<(Mat3,Mat3)> {
    let (own_rest,own_settled)=(frame(rest,own)?,frame(settled,own)?);
    let row=mul(frame(settled,row)?,transpose(frame(rest,row)?));
    let adjustment=mul(transpose(own_settled),mul(row,orientation));
    let turn=mul(own_rest,mul(transpose(own_settled),row));
    (finite(&adjustment) && finite(&turn)).then_some((adjustment,turn))
}

/// The settle's model from a solver value (`m_pFeModel`): bind positions,
/// vertex attraction, gravity, animation travel limits and rods.
pub fn model(fe:&Value)->Result<Model> {
    let poses=field(fe,"m_InitPose")?.array()?;
    let static_=usize_field(fe,"m_nStaticNodes")?;
    let driven=usize_field(fe,"m_nFirstPositionDrivenNode")?;
    let integrators=field(fe,"m_NodeIntegrator")?.array()?;
    if static_>driven || driven>poses.len() || integrators.len()<driven {return Err(invalid("Invalid hanging cloth partitions."));}
    let mut m=Model {static_nodes:static_,..Default::default()};
    for i in 0..driven {
        let p=vector::<8>(&poses[i])?;
        m.positions.push([p[0],p[1],p[2]]);
        let (a,g)=if i>=static_ {
            (number(field(&integrators[i],"flAnimationVertexAttraction")?)?,number(field(&integrators[i],"flGravity")?)?)
        } else {(0.,0.)};
        m.attraction.push(a);m.gravity.push(g);
    }
    m.travel=vec![0.;driven];
    for row in field(fe,"m_AnimStrayRadii")?.array()? {
        let nodes=field(row,"nNode")?.array()?;
        if nodes.len()!=2 {return Err(invalid("Malformed animation travel limit."));}
        let (a,b)=(nodes[0].integer()?,nodes[1].integer()?);
        if a!=b {continue;}
        let a=usize::try_from(a).map_err(|_|invalid("Invalid animation travel limit."))?;
        if a<static_ || a>=driven {continue;}
        let t=number(field(row,"flMaxDist")?)?;
        m.travel[a]=if m.travel[a]>0. {m.travel[a].min(t)} else {t};
    }
    for rod in field(fe,"m_Rods")?.array()? {
        let nodes=field(rod,"nNode")?.array()?;
        if nodes.len()!=2 {return Err(invalid("Malformed hanging cloth rod."));}
        let a=usize::try_from(nodes[0].integer()?).map_err(|_|invalid("Invalid hanging cloth rod."))?;
        let b=usize::try_from(nodes[1].integer()?).map_err(|_|invalid("Invalid hanging cloth rod."))?;
        if a>=driven || b>=driven {return Err(invalid("Hanging cloth rod uses a fitted output."));}
        m.rods.push(Rod {a,b,min:number(field(rod,"flMinDist")?)?,max:number(field(rod,"flMaxDist")?)?,weight0:number(field(rod,"flWeight0")?)?});
    }
    Ok(m)
}

fn base_nodes(row:&Value)->Result<Nodes> {
    Ok(Nodes {x:[usize_field(row,"nNodeX0")?,usize_field(row,"nNodeX1")?],y:[usize_field(row,"nNodeY0")?,usize_field(row,"nNodeY1")?]})
}

/// Rewrites the adjustment of every hanging frame (`Frame::width_of`) of a
/// solver value after the build's own changes, and returns each one's turn
/// (x, y, z, w) by bone. The row a piece hangs from is the joint whose width
/// it borrows (`width_of`: its parent, or the row above a chain of such
/// joints), which has a frame of its own. A frame whose row has no compact
/// base, or whose frames collapse, keeps the base it has.
pub fn apply(fe:&mut Value,frames:&[super::sheet_frames::Frame])->Result<BTreeMap<String,[f64;4]>> {
    let hanging:Vec<&super::sheet_frames::Frame>=frames.iter().filter(|f|f.width_of.is_some()).collect();
    let mut turns=BTreeMap::new();
    if hanging.is_empty() {return Ok(turns);}
    let names=strings(field(fe,"m_CtrlName")?)?;
    let lookup:BTreeMap<&str,usize>=names.iter().enumerate().map(|(i,n)|(n.as_str(),i)).collect();
    let poses=field(fe,"m_InitPose")?.array()?.to_vec();
    let mut bases=field(fe,"m_NodeBases")?.array()?.to_vec();
    let mut rows=BTreeMap::new();
    for (k,row) in bases.iter().enumerate() {rows.insert(usize_field(row,"nNode")?,k);}
    let ctrl=|name:&str|lookup.get(name).copied().ok_or_else(||invalid(format!("Missing hanging cloth control: {name}")));
    let orientation=|c:usize|->Result<Mat3>{let p=vector::<8>(&poses[c])?;rotation([p[4],p[5],p[6],p[7]])};
    let model=model(fe)?;
    let mut from=BTreeSet::new();
    for f in &hanging {
        let k=*rows.get(&ctrl(&f.bone)?).ok_or_else(||invalid("A hanging fabric frame has no compact bone basis."))?;
        let b=base_nodes(&bases[k])?;
        from.extend(b.x.into_iter().chain(b.y));
    }
    if from.iter().any(|&i|i>=model.positions.len()) {return Err(invalid("A hanging fabric frame uses a fitted output."));}
    let settled=settle(&model,&from.into_iter().collect::<Vec<_>>());
    for f in &hanging {
        let Some(owner)=&f.width_of else {continue};
        let (own_ctrl,owner_ctrl)=(ctrl(&f.bone)?,ctrl(owner)?);
        let (Some(&own_row),Some(&owner_row))=(rows.get(&own_ctrl),rows.get(&owner_ctrl)) else {continue};
        let Some((adjustment,turn))=adjust(&model.positions,&settled,base_nodes(&bases[own_row])?,base_nodes(&bases[owner_row])?,orientation(own_ctrl)?) else {continue};
        *field_mut(&mut bases[own_row],"qAdjust")?=Value::new(Kind::Array(roll_lock::quat(adjustment).into_iter().map(|q|Value::new(Kind::F32(q as f32))).collect()));
        turns.insert(f.bone.clone(),roll_lock::quat(turn));
    }
    *field_mut(fe,"m_NodeBases")?=Value::new(Kind::Array(bases));
    Ok(turns)
}
