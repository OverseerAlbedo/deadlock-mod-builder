//! Hanging hem pieces (`generated::hang`): a made-up skirt of two linked columns
//! of three rows, held by four fixed points at the waist, with a hem piece
//! hanging diagonally below the last row of the first column and a second
//! piece hanging below that one.
use deadlock_cloth::generated::{fitting,hang,sheet_frames::Frame,sheet_stability::{self,Plan}};
use deadlock_resource::{Kind,Value};
use serde_json::json;
use std::collections::{BTreeMap,BTreeSet};

fn value(v:serde_json::Value)->Value {Value::new(match v {
    serde_json::Value::Null=>Kind::Null,serde_json::Value::Bool(v)=>Kind::Bool(v),
    serde_json::Value::String(v)=>Kind::String(v),serde_json::Value::Array(v)=>Kind::Array(v.into_iter().map(value).collect()),
    serde_json::Value::Object(v)=>Kind::Object(v.into_iter().map(|(k,v)|(k,value(v))).collect()),
    serde_json::Value::Number(v)=>if let Some(i)=v.as_i64(){Kind::I64(i)}else{Kind::F32(v.as_f64().unwrap() as f32)},
})}

const BONES:[&str;8]=["a0","a1","a2","b0","b1","b2","h1","h2"];
const STATIC:usize=4;
const DRIVEN:usize=STATIC+8*4;
/// Joint positions: two columns hanging straight down, then the hem pieces
/// diagonally out and down from the first column's last row.
fn joint(bone:usize)->[f64;3] {
    match bone {
        0..=5=>[2.*(bone/3) as f64,0.,-((bone%3) as f64)],
        6=>[-0.8,0.3,-2.8],
        _=>[-1.4,0.5,-3.4],
    }
}
fn parent_of(bone:usize)->Option<usize> {match bone {0|3=>None,6=>Some(2),7=>Some(6),_=>Some(bone-1)}}
/// The model: `hem` holds the hem nodes' attraction, gravity and travel; the
/// rows above hold firmly to their pose, so the hem pieces' own values decide
/// how far they swing.
fn fixture(hem:[f64;3])->(Value,Plan) {
    let mut positions:Vec<[f64;3]>=vec![];let mut parents:Vec<i64>=vec![];
    // The waist: two fixed points above each column.
    for col in 0..2 {for side in [-0.2,0.2] {positions.push([2.*col as f64+side,0.,0.5]);parents.push(-1);}}
    let mut edges:Vec<[usize;2]>=vec![[0,STATIC],[1,STATIC+1],[1,STATIC]];
    edges.extend([[2,STATIC+12],[3,STATIC+13],[3,STATIC+12]]);
    for bone in 0..8 {
        let p=joint(bone);let at=STATIC+bone*4;
        let down=match parent_of(bone) {Some(q) if bone>=6=>{let d=[p[0]-joint(q)[0],p[1]-joint(q)[1],p[2]-joint(q)[2]];d.map(|v|v*0.5)},_=>[0.,0.,-0.5]};
        for (side,k) in [(-0.2,0.),(0.2,0.),(-0.2,1.),(0.2,1.)] {
            positions.push([p[0]+side+down[0]*k,p[1]+down[1]*k,p[2]+down[2]*k]);parents.push((DRIVEN+bone) as i64);
        }
        edges.extend([[0,1],[0,2],[1,2],[1,3],[2,3]].map(|e|[e[0]+at,e[1]+at]));
        if let Some(q)=parent_of(bone) {let pq=STATIC+q*4;edges.extend([[pq+2,at],[pq+3,at+1],[pq+3,at]]);}
        if (3..6).contains(&bone) {let pa=STATIC+(bone-3)*4;edges.extend([[pa+1,at],[pa+3,at+2],[pa+3,at]]);}
    }
    let mut rods=vec![];
    for [a,b] in edges {
        let d=(0..3).map(|i|(positions[a][i]-positions[b][i]).powi(2)).sum::<f64>().sqrt();
        let w=if a<STATIC {0.} else {0.5};
        rods.push(json!({"nNode":[a,b],"flMinDist":d,"flMaxDist":d,"flWeight0":w,"flRelaxationFactor":1.}));
    }
    let simd=rods.iter().map(|r|json!({"nNode":[vec![r["nNode"][0].clone();4],vec![r["nNode"][1].clone();4]],
        "f4MinDist":vec![r["flMinDist"].clone();4],"f4MaxDist":vec![r["flMaxDist"].clone();4],
        "f4Weight0":vec![r["flWeight0"].clone();4],"f4RelaxationFactor":vec![1.;4]})).collect::<Vec<_>>();
    let mut poses:Vec<Vec<f64>>=positions.iter().map(|p|vec![p[0],p[1],p[2],1.,0.,0.,0.,1.]).collect();
    for bone in 0..8 {let p=joint(bone);poses.push(vec![p[0],p[1],p[2],1.,0.,0.,0.,1.]);parents.push(parent_of(bone).map_or(-1,|q|(DRIVEN+q) as i64));}
    let count=DRIVEN+8;
    let hem_node=|i:usize|i>=STATIC+24 && i<DRIVEN;
    let integrators=(0..count).map(|i|{
        let (a,g)=if i<STATIC || i>=DRIVEN {(0.,0.)} else if hem_node(i) {(hem[0],hem[1])} else {(0.9,360.)};
        json!({"flAnimationForceAttraction":a,"flAnimationVertexAttraction":a,"flGravity":g,"flPointDamping":4.5})
    }).collect::<Vec<_>>();
    let strays=(STATIC..DRIVEN).map(|i|json!({"nNode":[i,i],"flMaxDist":if hem_node(i) {hem[2]} else {0.3},"flRelaxationFactor":1.})).collect::<Vec<_>>();
    let bases=(0..8).map(|b|json!({"nNode":DRIVEN+b,"nDummy":[0,0,0],"nNodeX0":STATIC+b*4,"nNodeX1":STATIC+b*4+1,
        "nNodeY0":STATIC+b*4,"nNodeY1":STATIC+b*4+2,"qAdjust":[0.,0.,0.,1.]})).collect::<Vec<_>>();
    let reverse=(0..8).map(|b|{let p=joint(b);let q=positions[STATIC+b*4];
        json!({"nBoneCtrl":DRIVEN+b,"nTargetNode":STATIC+b*4,"vOffset":[q[0]-p[0],q[1]-p[1],q[2]-p[2]]})}).collect::<Vec<_>>();
    let names=(0..DRIVEN).map(|i|format!("$cloth_m0p{i}")).chain(BONES.iter().map(|s|s.to_string())).collect::<Vec<_>>();
    let masses=(0..count).map(|i|if i<STATIC {0.} else {1.}).collect::<Vec<_>>();
    let fe=value(json!({"m_CtrlName":names,"m_InitPose":poses,"m_SkelParents":parents,"m_NodeInvMasses":masses,
        "m_nNodeCount":count,"m_nStaticNodes":STATIC,"m_nFirstPositionDrivenNode":DRIVEN,
        "m_NodeBases":bases,"m_SimdNodeBases":[],"m_FitMatrices":[],"m_FitWeights":[],"m_ReverseOffsets":reverse,
        "m_Rods":rods,"m_SimdRods":simd,"m_NodeIntegrator":integrators,"m_AnimStrayRadii":strays,"m_SimdAnimStrayRadii":[]}));
    let s=|v:&str|v.to_string();
    let mut frames:Vec<Frame>=(0..6).map(|i|Frame{bone:s(BONES[i]),
        along:if i%3==2 {[s(BONES[i-1]),s(BONES[i])]}else{[s(BONES[i]),s(BONES[i+1])]},
        across:[s(BONES[i%3]),s(BONES[i%3+3])],width_of:None}).collect();
    frames.push(Frame{bone:s("h1"),along:[s("a2"),s("h1")],across:[s("a2"),s("b2")],width_of:Some(s("a2"))});
    frames.push(Frame{bone:s("h2"),along:[s("h1"),s("h2")],across:[s("a2"),s("b2")],width_of:Some(s("a2"))});
    let seams=(0..3).map(|i|[s(BONES[i]),s(BONES[i+3])]).collect();
    (fe,Plan{bones:BONES.map(s).to_vec(),hinges:vec![],seams,frames,..Default::default()})
}
/// The skirt's own values for the hem pieces: almost no pose pull, full
/// gravity and the skirt's long travel.
const AUTOMATIC:[f64;3]=[0.0009,360.,1.2];
fn degrees(q:[f64;4])->f64 {2.*q[3].abs().min(1.).acos().to_degrees()}
fn row<'a>(fe:&'a Value,bone:usize)->&'a Value {
    fe.get("m_NodeBases").unwrap().array().unwrap().iter().find(|r|r.get("nNode").unwrap().integer().unwrap() as usize==DRIVEN+bone).unwrap()
}
fn selected()->(Vec<String>,BTreeSet<String>) {let names=BONES.map(str::to_owned).to_vec();let set=names.iter().cloned().collect();(names,set)}
fn turns(proof:&sheet_stability::Proof)->BTreeMap<String,[f64;4]> {
    proof.surface_frames.iter().filter_map(|f|f.hang_turn.map(|t|(f.bone.clone(),t))).collect()
}

#[test]
fn a_hanging_piece_takes_its_base_where_it_hangs_settled_and_the_audit_checks_the_turn() {
    let (fe,plan)=fixture(AUTOMATIC);
    let (out,proof)=sheet_stability::apply(&fe,&plan).unwrap();
    let t=turns(&proof);
    assert_eq!(t.keys().cloned().collect::<Vec<_>>(),["h1","h2"]);
    // The diagonal piece swings down under gravity: a real turn.
    assert!(degrees(t["h1"])>10. && degrees(t["h2"])>10.,"{t:?}");
    // Its frame borrows the row's width and runs from its parent to itself.
    let h1=row(&out,6);
    assert_eq!(["nNodeX0","nNodeX1","nNodeY0","nNodeY1"].map(|k|h1.get(k).unwrap().integer().unwrap() as usize),[STATIC+8,STATIC+20,STATIC+8,STATIC+24]);
    let (names,set)=selected();
    // The audit checks each hanging base against its recorded turn ...
    fitting::audit_with_turns(&out,&names,&set,&set,&t).unwrap();
    // ... refuses it without the turn, and with a wrong turn.
    assert!(fitting::audit(&out,&names,&set,&set).unwrap_err().to_string().contains("Compact joint basis disagrees with native rest orientation: h1"));
    let mut wrong=t.clone();
    let (s,c)=(1_f64.to_radians()/2.).sin_cos();let q=wrong["h2"];
    wrong.insert("h2".into(),[q[3]*s+q[0]*c,q[1]*c+q[2]*s,q[2]*c-q[1]*s,q[3]*c-q[0]*s]);
    assert!(fitting::audit_with_turns(&out,&names,&set,&set,&wrong).unwrap_err().to_string().contains("disagrees with native rest orientation: h2"));
    // A turn recorded for a bone that has no compact basis is refused.
    let mut extra=t.clone();extra.insert("nobody".into(),[0.,0.,0.,1.]);
    assert!(fitting::audit_with_turns(&out,&names,&set,&set,&extra).is_err());
    // Applying again from the same native model gives the same result.
    assert!(sheet_stability::apply(&fe,&plan).unwrap().0.canonical_eq(&out));
}

#[test]
fn the_turn_follows_the_values_in_effect() {
    let turn=|hem:[f64;3]|{let (fe,plan)=fixture(hem);turns(&sheet_stability::apply(&fe,&plan).unwrap().1)["h1"]};
    let automatic=degrees(turn(AUTOMATIC));
    // A firm pose pull (Stiffness raised) holds the piece near its modelled
    // pose (on this small model the pull still lets it sag 0.1 in).
    let stiff=degrees(turn([0.5,360.,1.2]));
    assert!(stiff<automatic*0.3,"{stiff} {automatic}");
    // No gravity on the piece: it only follows its row's slight sag.
    assert!(degrees(turn([0.0009,0.,1.2]))<1.,"{}",degrees(turn([0.0009,0.,1.2])));
    // A shorter travel limit (Swing range lowered) lets it swing less.
    let short=degrees(turn([0.0009,360.,0.4]));
    assert!(short>1. && short<automatic-5.,"{short} {automatic}");
}

#[test]
fn every_other_base_and_record_stays_as_before() {
    let (fe,plan)=fixture(AUTOMATIC);
    let (out,_)=sheet_stability::apply(&fe,&plan).unwrap();
    let mut before=plan.clone();before.frames.retain(|f|f.width_of.is_none());
    let (old,proof)=sheet_stability::apply(&fe,&before).unwrap();
    assert!(proof.surface_frames.iter().all(|f|f.hang_turn.is_none()));
    for (key,value) in old.object().unwrap() {if key!="m_NodeBases" {assert!(out.get(key).unwrap().canonical_eq(value),"{key}");}}
    for bone in 0..6 {assert!(row(&out,bone).canonical_eq(row(&old,bone)),"{}",BONES[bone]);}
    // Without hanging frames nothing is settled: the proof records no turn
    // and serializes as before.
    assert!(!serde_json::to_string(&proof).unwrap().contains("hang_turn"));
    assert!(!serde_json::to_string(&before).unwrap().contains("width_of"));
}

#[test]
fn a_hanging_frame_must_run_from_its_parent_and_borrow_a_connected_width() {
    let (fe,mut plan)=fixture(AUTOMATIC);plan.frames[6].along=["h1".into(),"h2".into()];
    assert!(sheet_stability::apply(&fe,&plan).unwrap_err().to_string().contains("Invalid borrowed fabric surface frame"));
    let (fe,mut plan)=fixture(AUTOMATIC);plan.frames[6].across=["a2".into(),"b1".into()];
    assert!(sheet_stability::apply(&fe,&plan).unwrap_err().to_string().contains("render evidence"));
}

/// The settle exists twice (here and `src/preview/clothHang.ts`). The shared
/// fixture holds this model's settle and adjustments; both must reproduce it.
#[derive(serde::Serialize,serde::Deserialize)]
struct Fixture {model:hang::Model,from:Vec<usize>,settled:Vec<[f64;3]>,
    cases:Vec<Case>}
#[derive(serde::Serialize,serde::Deserialize)]
struct Case {own:hang::Nodes,row:hang::Nodes,orientation:[f64;4],adjust:[f64;4],turn:[f64;4]}
fn shared()->Fixture {
    let (fe,plan)=fixture(AUTOMATIC);
    let (out,_)=sheet_stability::apply(&fe,&plan).unwrap();
    let model=hang::model(&out).unwrap();
    let nodes=|b:usize|{let r=row(&out,b);hang::Nodes{x:[0,1].map(|k|r.get(["nNodeX0","nNodeX1"][k]).unwrap().integer().unwrap() as usize),
        y:[0,1].map(|k|r.get(["nNodeY0","nNodeY1"][k]).unwrap().integer().unwrap() as usize)}};
    let from:Vec<usize>=[6,7].iter().flat_map(|&b|{let n=nodes(b);[n.x[0],n.x[1],n.y[0],n.y[1]]}).collect::<BTreeSet<_>>().into_iter().collect();
    let settled=hang::settle(&model,&from);
    // A turned bind orientation, so the case is not the identity.
    let (s,c)=(0.3_f64).sin_cos();let orientation=[s*0.6,s*0.8,0.,c];
    let rot=|q:[f64;4]|{let [x,y,z,w]=q;[[1.-2.*(y*y+z*z),2.*(x*y-z*w),2.*(x*z+y*w)],[2.*(x*y+z*w),1.-2.*(x*x+z*z),2.*(y*z-x*w)],[2.*(x*z-y*w),2.*(y*z+x*w),1.-2.*(x*x+y*y)]]};
    let quat=|m:[[f64;3];3]|->[f64;4]{
        let t=m[0][0]+m[1][1]+m[2][2];
        let q=if t>0. {let s=(t+1.).sqrt()*2.;[(m[2][1]-m[1][2])/s,(m[0][2]-m[2][0])/s,(m[1][0]-m[0][1])/s,s/4.]} else {
            let i=(0..3).max_by(|&a,&b|m[a][a].total_cmp(&m[b][b])).unwrap();let (j,k)=((i+1)%3,(i+2)%3);
            let s=(1.+m[i][i]-m[j][j]-m[k][k]).max(0.).sqrt()*2.;let mut q=[0.;4];
            q[i]=s/4.;q[j]=(m[j][i]+m[i][j])/s;q[k]=(m[k][i]+m[i][k])/s;q[3]=(m[k][j]-m[j][k])/s;q};
        let n=q.iter().map(|v|v*v).sum::<f64>().sqrt();q.map(|v|(v/n) as f32 as f64)};
    let cases=[6,7].map(|b|{
        let (adjust,turn)=hang::adjust(&model.positions,&settled,nodes(b),nodes(2),rot(orientation)).unwrap();
        Case{own:nodes(b),row:nodes(2),orientation,adjust:quat(adjust),turn:quat(turn)}
    }).into_iter().collect();
    Fixture{model,from,settled,cases}
}
const FIXTURE:&str=concat!(env!("CARGO_MANIFEST_DIR"),"/tests/fixtures/hang-settle.json");
#[test]
fn the_settle_matches_the_shared_fixture() {
    let stored:Fixture=serde_json::from_slice(&std::fs::read(FIXTURE).unwrap()).unwrap();
    let now=shared();
    // The JSON reader may round the last bit, so values are compared closely.
    let near=|a:&[f64],b:&[f64]|a.len()==b.len() && a.iter().zip(b).all(|(x,y)|(x-y).abs()<1e-12);
    assert!(near(&stored.model.positions.concat(),&now.model.positions.concat()));
    assert!(near(&stored.model.attraction,&now.model.attraction) && near(&stored.model.gravity,&now.model.gravity) && near(&stored.model.travel,&now.model.travel));
    assert!(stored.model.rods.len()==now.model.rods.len() && stored.model.rods.iter().zip(&now.model.rods).all(|(a,b)|a.a==b.a && a.b==b.b && near(&[a.min,a.max,a.weight0],&[b.min,b.max,b.weight0])));
    assert_eq!((stored.model.static_nodes,&stored.from),(now.model.static_nodes,&now.from));
    for (a,b) in stored.settled.iter().zip(&now.settled) {for k in 0..3 {assert!((a[k]-b[k]).abs()<1e-12,"{a:?} {b:?}");}}
    for (a,b) in stored.cases.iter().zip(&now.cases) {
        for k in 0..4 {assert!((a.adjust[k]-b.adjust[k]).abs()<1e-7 && (a.turn[k]-b.turn[k]).abs()<1e-7);}
    }
}
#[test]
#[ignore="writes the shared fixture"]
fn write_the_shared_fixture() {
    std::fs::write(FIXTURE,serde_json::to_vec_pretty(&shared()).unwrap()).unwrap();
}
