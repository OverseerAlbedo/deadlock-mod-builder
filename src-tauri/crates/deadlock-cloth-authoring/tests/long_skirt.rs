use deadlock_cloth_authoring::{parts::Kind, secondary::{self, Setup}, surface};
use deadlock_core::CancellationToken;
use deadlock_dmx::{Dmx, Rewrite};
use deadlock_project::{customization::SecondaryMotion, Project};
use deadlock_skeleton::extensions::SourceBinding;
use sha2::{Digest,Sha256};
use std::collections::{BTreeMap,BTreeSet};

fn binding(d: &Dmx) -> SourceBinding {
    let mut skeleton = surface::binds(d).unwrap().skeleton;
    skeleton.flags.fill(64);
    let extra = skeleton.names.iter().filter(|n| n.starts_with("dmb_secondary_")).cloned().collect::<Vec<_>>();
    SourceBinding { source_sha256: format!("{:x}",Sha256::digest(d.bytes())), original_sha256:"0".repeat(64),
        skeleton, extra_names:extra.clone(), required_extra_names:extra }
}
fn fixture() -> (Dmx,Project) {
    let d = Dmx::parse(include_bytes!("fixtures/long_skirt/panels.dmx").to_vec()).unwrap();
    let oracle: serde_json::Value = serde_json::from_str(include_str!("fixtures/long_skirt/oracle.json")).unwrap();
    let mut p = Project::default();
    p.original_model = "models/heroes/independent_fixture/model.vmdl".into();
    p.customization.enabled = Some(true);
    p.customization.secondary_motion = Some(SecondaryMotion { enabled:Some(true), preset:Some("automatic".into()), ..Default::default() });
    p.preparation_options.values.insert("preserve_physics_bones".into(),true.into());
    p.preparation_options.values.insert("physics_roots".into(),oracle["roots"].clone());
    (d,p)
}
fn setup(d: &Dmx,p: &Project) -> Setup {
    secondary::setup(p,d,Some(&binding(d)),&CancellationToken::new()).unwrap().unwrap()
}
fn values(d: &Dmx, name: &str) -> Option<Vec<f32>> {
    d.elements.iter().find_map(|e| e.attributes.iter().find(|a| a.name==name))
        .map(|a|d.raw_attribute(a)[4..].chunks_exact(4).map(|v|f32::from_le_bytes(v.try_into().unwrap())).collect())
}
fn maps(d: &Dmx) -> BTreeMap<String,Vec<[f32;8]>> {
    let bind = surface::binds(d).unwrap();
    let vertex = d.elements.iter().find(|e| e.get("cloth_enable$0").is_some()).unwrap();
    let attr = |key| d.raw_attribute(vertex.attributes.iter().find(|a| a.name==key).unwrap());
    let slots = i32::from_le_bytes(attr("jointCount").try_into().unwrap()) as usize;
    let joints:Vec<_> = attr("blendindices$0")[4..].chunks_exact(4).map(|v|i32::from_le_bytes(v.try_into().unwrap()) as usize).collect();
    let enabled = values(d,"cloth_enable$0").unwrap();
    let streams = ["cloth_goal_strength$0","cloth_drag$0","cloth_antishrink$0","cloth_gravity$0",
        "cloth_stray_radius$0","cloth_stray_radius_stretchiness$0","cloth_suspenders$0","cloth_stretch$0"]
        .map(|k|values(d,k).unwrap_or_else(||vec![0.;enabled.len()]));
    let mut result = BTreeMap::<String,Vec<[f32;8]>>::new();
    for (i,js) in joints.chunks_exact(slots).enumerate() {
        if enabled[i] > 0. {
            result.entry(d.elements[bind.palette[js[0]]].name.clone()).or_default()
                .push(std::array::from_fn(|k|streams[k][i]));
        }
    }
    result
}

/// The rules as they were before the cloth switches: `f` with every switch off
/// (`cloth_switches::with`, built with the feature `cloth-test-switches`, as the
/// workspace tests are; without it the tests that need it are ignored).
#[cfg(feature = "cloth-test-switches")]
fn switches_off<T>(f: impl FnOnce() -> T) -> T {
    use deadlock_cloth_authoring::cloth_switches::{with, Switches};
    with(Switches::OFF, f)
}
#[cfg(not(feature = "cloth-test-switches"))]
fn switches_off<T>(f: impl FnOnce() -> T) -> T {
    f()
}

#[test]
#[cfg_attr(not(feature = "cloth-test-switches"), ignore = "needs the feature cloth-test-switches")]
fn detects_unnamed_branched_long_panels_without_closing_slits_or_changing_other_parts_with_the_cloth_rules_off() {
    switches_off(|| {
        let (d,mut p) = fixture();
        let after = setup(&d,&p);
        let plan = after.long_skirt.as_ref().unwrap();
        assert_eq!(plan.groups.iter().map(|g|g.root.as_str()).collect::<Vec<_>>(),["spring0","spring1","spring2","spring3"]);
        assert!(after.parts.iter().find(|p|p.root=="spring0").unwrap().weighted_chain.is_empty());
        assert!(after.requires_animation_limits());
        assert!(!plan.links.is_empty());
        assert!(plan.shear_cells.is_empty(),"Separate horizontal strips have no rendered vertical edges; skeleton proximity cannot fill their gaps.");
        let bind=surface::binds(&d).unwrap();let indices=bind.skeleton.indices();
        let links:BTreeSet<_>=plan.links.iter().map(|l|l.bones.iter().cloned().collect::<BTreeSet<_>>()).collect();
        for [pa,pb,b,a] in &plan.shear_cells {
            assert!(links.contains(&BTreeSet::from([pa.clone(),pb.clone()])));
            assert!(links.contains(&BTreeSet::from([a.clone(),b.clone()])));
            assert_eq!(bind.skeleton.parents[indices[a.as_str()]],indices[pa.as_str()] as i32);
            assert_eq!(bind.skeleton.parents[indices[b.as_str()]],indices[pb.as_str()] as i32);
            assert!([pa,pb,b,a].iter().all(|n|n.contains("spring0")||n.contains("spring1")) ||
                    [pa,pb,b,a].iter().all(|n|n.contains("spring2")||n.contains("spring3")),"Cell closes a slit");
        }
        for link in &plan.links {
            let [a,b] = &link.bones;
            assert!(link.supporting_render_triangles>=2);
            assert!((a.contains("spring0")&&b.contains("spring1")) || (a.contains("spring2")&&b.contains("spring3")),"Unexpected slit/other-part connection: {a} to {b}");
        }
        let changed:BTreeSet<_> = after.groups.iter().filter(|g|g.source_root.starts_with("spring")).flat_map(|g|g.bones.iter().cloned()).collect();
        p.customization.secondary_motion.as_mut().unwrap().part_kinds = Some(plan.groups.iter().map(|g|(g.root.clone(),"cloth".into())).collect());
        let before = setup(&d,&p);
        assert!(before.long_skirt.is_none());
        let a = Dmx::parse(before.proxy).unwrap();
        let b = Dmx::parse(after.proxy).unwrap();
        assert_eq!(surface::binds(&a).unwrap().skeleton,surface::binds(&b).unwrap().skeleton);
        let old = maps(&a);let new = maps(&b);
        for (bone,rows) in &new {
            if changed.contains(bone) {
                assert_eq!(rows.len(),4,"Open patch: {bone}");
                for row in rows { assert!(row[4]>0.);assert_eq!(row[6],1.);assert_eq!(row[7],0.);
                    assert!(row[0]==1. || row[0]<=0.12,"Free garment rows must not inherit the rigid cloth goal"); }
            } else { assert_eq!(rows,&old[bone],"Untouched group changed: {bone}"); }
        }
        assert_eq!(d.bytes(),include_bytes!("fixtures/long_skirt/panels.dmx"));
        assert_eq!(plan.policy,"surface-fitted-long-skirt-v7");
        assert!(!plan.stability.frames.is_empty());
        for frame in &plan.stability.frames {
            assert!(frame.along.contains(&frame.bone));
            // A hanging joint's width is the evidenced width of the joint it borrows it from.
            let owner=frame.width_of.as_ref().unwrap_or(&frame.bone);
            for neighbor in frame.across.iter().filter(|n|*n!=owner) {
                assert!(links.contains(&BTreeSet::from([owner.clone(),neighbor.clone()])),"Surface fit closes an unevidenced gap");
            }
        }
        let hanging:Vec<_>=plan.stability.frames.iter().filter(|f|f.width_of.is_some()).map(|f|(f.bone.as_str(),f.along[0].as_str(),f.width_of.as_deref().unwrap())).collect();
        // Every panel's last joint has no link of its own (each panel ends a row
        // lower than its neighbor's links reach), and the side branch hangs off a
        // linked joint: each borrows the width of the linked joint above it.
        assert_eq!(hanging,[("dmb_secondary_side_branch","dmb_secondary_spring0_2","dmb_secondary_spring0_2"),
            ("dmb_secondary_spring0_4","dmb_secondary_spring0_3","dmb_secondary_spring0_3"),("dmb_secondary_spring1_4","dmb_secondary_spring1_3","dmb_secondary_spring1_3"),
            ("dmb_secondary_spring2_4","dmb_secondary_spring2_3","dmb_secondary_spring2_3"),("dmb_secondary_spring3_4","dmb_secondary_spring3_3","dmb_secondary_spring3_3")]);
        for frame in plan.stability.frames.iter().filter(|f|f.width_of.is_some()) {
            assert!(!links.iter().any(|l|l.contains(&frame.bone)),"A hanging joint has no link of its own: {}",frame.bone);
        }
        assert!(!plan.stability.seams.is_empty());
        for [a,b] in &plan.stability.seams {
            assert!((a.contains("spring0")&&b.contains("spring1")) || (a.contains("spring2")&&b.contains("spring3")),"Cohesion closes a slit: {a} / {b}");
        }
        assert!(!plan.stability.hinges.is_empty());
        for h in &plan.stability.hinges {assert!(h.iter().all(|n|plan.stability.bones.contains(n)));}
    })
}

/// The movement preview's packet marks each hanging joint's base with the row
/// it hangs from, and its predicted base is the build's: the same function
/// turned it, checked against the recorded turn.
#[test]
#[cfg_attr(not(feature = "cloth-test-switches"), ignore = "needs the feature cloth-test-switches")]
fn the_preview_packet_marks_hanging_joints_with_their_row_with_the_cloth_rules_off() {
    switches_off(|| {
        use deadlock_cloth_authoring::preview_cloth;
        let (d,p) = fixture();
        let setup = setup(&d,&p);
        let prediction = preview_cloth::predict(&setup).unwrap().unwrap();
        let packet = &prediction.packet;
        let name = |b:u32|packet.bones[b as usize].name.as_str();
        let mut hanging:Vec<_>=packet.bases.iter().filter_map(|b|Some((name(b.bone),name(b.hang?)))).collect();
        hanging.sort();
        // The side branch's cloth line runs too nearly along the width it would
        // borrow once its fabric patches are placed: it keeps its own fit.
        assert_eq!(hanging,[("dmb_secondary_spring0_4","dmb_secondary_spring0_3"),
            ("dmb_secondary_spring1_4","dmb_secondary_spring1_3"),("dmb_secondary_spring2_4","dmb_secondary_spring2_3"),("dmb_secondary_spring3_4","dmb_secondary_spring3_3")]);
        // The build's own functions on the predicted model give the same bases.
        let patch = deadlock_cloth::generated::roll_lock::apply(&prediction.native, &surface::binds(&Dmx::parse(setup.proxy.clone()).unwrap()).unwrap().skeleton, &setup.roll_lock_chains).unwrap();
        let (built, proof) = deadlock_cloth::generated::sheet_stability::apply(&patch.fe, &setup.fabric_stability()).unwrap();
        assert!(built.canonical_eq(&prediction.built));
        let turns:BTreeMap<String,[f64;4]>=proof.surface_frames.iter().filter_map(|f|f.hang_turn.map(|t|(f.bone.clone(),t))).collect();
        assert_eq!(turns.len(),4);
        assert!(proof.surface_frames.iter().all(|f|f.bone!="dmb_secondary_side_branch"));
        // Each turned base, at rest, gives its rest orientation turned by its
        // recorded turn (the check the fitting audit makes after compiling).
        let get=|key:&str|built.get(key).unwrap().array().unwrap().to_vec();
        let (names,poses,bases)=(get("m_CtrlName"),get("m_InitPose"),get("m_NodeBases"));
        let num=|v:&deadlock_resource::Value|v.number().unwrap();
        let pose=|i:usize|->Vec<f64>{poses[i].array().unwrap().iter().map(num).collect()};
        let at=|i:usize|{let p=pose(i);[p[0],p[1],p[2]]};
        let mul=|a:[f64;4],b:[f64;4]|[a[3]*b[0]+a[0]*b[3]+a[1]*b[2]-a[2]*b[1],a[3]*b[1]-a[0]*b[2]+a[1]*b[3]+a[2]*b[0],a[3]*b[2]+a[0]*b[1]-a[1]*b[0]+a[2]*b[3],a[3]*b[3]-a[0]*b[0]-a[1]*b[1]-a[2]*b[2]];
        for (bone,turn) in &turns {
            let ctrl=names.iter().position(|n|n.string().unwrap()==bone).unwrap();
            let row=bases.iter().find(|r|r.get("nNode").unwrap().integer().unwrap() as usize==ctrl).unwrap();
            let node=|k:&str|row.get(k).unwrap().integer().unwrap() as usize;
            let frame=preview_cloth::base_frame(at(node("nNodeX0")),at(node("nNodeX1")),at(node("nNodeY0")),at(node("nNodeY1"))).unwrap();
            let q:Vec<f64>=row.get("qAdjust").unwrap().array().unwrap().iter().map(num).collect();
            let p=pose(ctrl);
            let drawn=mul(frame,[q[0],q[1],q[2],q[3]]);let expected=mul(*turn,[p[4],p[5],p[6],p[7]]);
            let dot=(0..4).map(|k|drawn[k]*expected[k]).sum::<f64>().abs();
            assert!(dot>1.-1e-7,"{bone}: {dot}");
            // ... and the turn is a real one: the piece swings when it settles.
            assert!(2.*turn[3].abs().min(1.).acos().to_degrees()>1.,"{bone}");
        }
    })
}

/// A set-up model under the shipped cloth rules: it has moving points, no more
/// than the cloth takes, the preview predicts it, and every proxy value is a
/// number inside its range (pull and drag 0 to 1, travel and gravity not below
/// 0, gravity at most one and a half g in the game's unit).
fn within_limits(setup: &Setup, what: &str) {
    assert!(setup.dynamic_positions > 0 && setup.dynamic_positions <= secondary::MAX_CLOTH_POINTS, "{what}: {} points", setup.dynamic_positions);
    deadlock_cloth_authoring::preview_cloth::predict(setup).unwrap_or_else(|e| panic!("{what}: {e}"));
    let proxy = Dmx::parse(setup.proxy.clone()).unwrap();
    for (key, low, high) in [("cloth_goal_strength$0", 0., 1.), ("cloth_drag$0", 0., 1.), ("cloth_stray_radius$0", 0., f32::MAX), ("cloth_gravity$0", 0., 540.)] {
        assert!(values(&proxy, key).unwrap().iter().all(|v| v.is_finite() && *v >= low && *v <= high), "{what}: {key}");
    }
}
/// The long panels of the tests with the cloth rules off, under the shipped
/// cloth rules: they set up, predict and stay inside the limits.
#[test]
fn the_long_panels_set_up_and_predict_inside_the_limits_under_the_shipped_cloth_rules() {
    let (d,p) = fixture();
    within_limits(&setup(&d,&p), "panels");
}

#[test]
fn the_travel_a_body_cap_took_is_reported_beside_the_setup_never_in_it() {
    let (d,p) = fixture();
    let setup = setup(&d,&p);
    let plan = setup.long_skirt.as_ref().unwrap();
    let capped: BTreeMap<_,_> = plan.groups.iter().flat_map(|g|g.travel_radius_by_bone.iter()).collect();
    for (bone,free) in &setup.travel_before_body {
        let node = setup.preview_nodes.iter().find(|n|&n.bone==bone).unwrap();
        assert!(*free > node.travel, "{bone}: {free} against {}", node.travel);
        if let Some(limit) = capped.get(bone) { assert!(*free > **limit); }
    }
    // The setup's JSON is hashed for build freshness: the note's value stays out of it.
    let json = serde_json::to_string(&setup).unwrap();
    assert!(!json.contains("before_body"));
}

#[test]
fn detection_and_limits_follow_body_rotation_translation_and_scale() {
    let (d,p) = fixture();
    let before = setup(&d,&p);
    let mut rewrite = Rewrite::default();
    let pelvis = d.elements.iter().position(|e|e.kind=="DmeTransform"&&e.name=="pelvis").unwrap();
    rewrite.attributes.insert((pelvis,"scale".into()),3_f32.to_le_bytes().to_vec());
    rewrite.attributes.insert((pelvis,"position".into()),[17_f32,-12.,7.].into_iter().flat_map(f32::to_le_bytes).collect());
    rewrite.attributes.insert((pelvis,"orientation".into()),[0_f32,0.,std::f32::consts::FRAC_1_SQRT_2,std::f32::consts::FRAC_1_SQRT_2].into_iter().flat_map(f32::to_le_bytes).collect());
    for (i,e) in d.elements.iter().enumerate().filter(|(_,e)|e.kind=="DmeVertexData") {
        if let Some(attr) = e.attributes.iter().find(|a|a.name=="position$0") {
            let raw = d.raw_attribute(attr);let mut next = raw[..4].to_vec();
            for v in raw[4..].chunks_exact(12) {
                let xyz:[f32;3]=std::array::from_fn(|k|f32::from_le_bytes(v[k*4..k*4+4].try_into().unwrap()));
                for n in [-xyz[1]*3.+17.,xyz[0]*3.-12.,xyz[2]*3.+7.] { next.extend(n.to_le_bytes()); }
            }
            rewrite.attributes.insert((i,"position$0".into()),next);
        }
    }
    let rotated = Dmx::parse(d.rewrite_binary9(&rewrite).unwrap()).unwrap();
    let after = setup(&rotated,&p);
    let (a,b)=(before.long_skirt.unwrap(),after.long_skirt.unwrap());
    assert_eq!(a.shear_cells,b.shear_cells);
    assert_eq!(a.stability.frames,b.stability.frames);
    assert_eq!(a.links.iter().map(|l|&l.bones).collect::<Vec<_>>(),b.links.iter().map(|l|&l.bones).collect::<Vec<_>>());
    for (a,b) in a.groups.iter().zip(&b.groups) {
        assert_eq!(a.root,b.root);
        assert!((a.weighted_height_inches*3.-b.weighted_height_inches).abs()<1e-4);
        for (name,radius) in &a.travel_radius_by_bone {
            assert!((radius*3.-b.travel_radius_by_bone[name]).abs()<1e-4);
        }
    }
}

#[test]
fn explicit_types_and_isolated_columns_require_review_instead_of_invented_seams() {
    let (d,mut p) = fixture();
    let cfg = p.customization.secondary_motion.as_mut().unwrap();
    cfg.roots = Some(vec!["spring0".into()]);
    assert!(setup(&d,&p).long_skirt.is_none());
    p.customization.secondary_motion.as_mut().unwrap().part_kinds = Some(BTreeMap::from([("spring0".into(),"long_skirt".into())]));
    assert!(secondary::setup(&p,&d,Some(&binding(&d)),&CancellationToken::new()).is_err());
    let (_,mut p) = fixture();
    p.customization.secondary_motion.as_mut().unwrap().part_kinds = Some(BTreeMap::from([("hair_a".into(),"long_skirt".into())]));
    assert!(secondary::setup(&p,&d,Some(&binding(&d)),&CancellationToken::new()).is_err());
    let (_,mut p) = fixture();
    p.customization.secondary_motion.as_mut().unwrap().part_kinds = Some(BTreeMap::from([("spring0".into(),"long_skirt".into())]));
    assert_eq!(setup(&d,&p).parts.iter().find(|p|p.root=="spring0").unwrap().kind,Kind::LongSkirt);
}

/// The hem rule adds frames for hanging joints and nothing else: with those
/// frames left out, the setup (every part's proxy, maps and plan) is byte for
/// byte what it was before the rule (digests taken before it).
#[test]
#[cfg_attr(not(feature = "cloth-test-switches"), ignore = "needs the feature cloth-test-switches")]
fn every_other_part_and_skirt_joint_authors_exactly_what_it_did_before_the_hem_rule_with_the_cloth_rules_off() {
    switches_off(|| {
        let (d,p) = fixture();
        let mut s = setup(&d,&p);
        let proxy = format!("{:x}",Sha256::digest(&s.proxy));
        s.long_skirt.as_mut().unwrap().stability.frames.retain(|f|f.width_of.is_none());
        let setup = format!("{:x}",Sha256::digest(serde_json::to_vec(&s).unwrap()));
        assert_eq!((proxy.as_str(),setup.as_str()),("95f3f4d94a98991ed27b46b9c291f4758263dda65119c362e2e4192d8a4a8a0b","394761b991eed3c5cba040b8e4b7fe331db193918dfcf97d2dab319ec1849df0"));
    })
}

/// The panels' fixture as a forearm: the body bone renamed `arm_lower_L`, the
/// head renamed `hand_L` and moved to 45 in straight out along +z, so the
/// chosen panels (roots 4 in along it, 24 in long) hang all round the limb's
/// axis as cloth.
fn forearm(roots: &[&str]) -> (Dmx,Project) {
    let (d,mut p) = fixture();
    let mut rewrite = Rewrite::default();
    for (i,e) in d.elements.iter().enumerate() {
        match e.name.as_str() { "pelvis"=>{rewrite.names.insert(i,"arm_lower_L".into());} "head"=>{rewrite.names.insert(i,"hand_L".into());} _=>{} }
    }
    let head = d.elements.iter().position(|e|e.kind=="DmeTransform"&&e.name=="head").unwrap();
    rewrite.attributes.insert((head,"position".into()),[0_f32,0.,45.].into_iter().flat_map(f32::to_le_bytes).collect());
    let arm = Dmx::parse(d.rewrite_binary9(&rewrite).unwrap()).unwrap();
    p.preparation_options.values.insert("physics_roots".into(),serde_json::to_value(roots).unwrap());
    p.customization.secondary_motion.as_mut().unwrap().part_kinds = Some(roots.iter().map(|r|(r.to_string(),"cloth".into())).collect());
    (arm,p)
}

/// The pieces hung all round a forearm under the shipped cloth rules: they
/// set up, predict and stay inside the limits.
#[test]
fn cloth_pieces_hung_all_round_a_forearm_set_up_and_predict_inside_the_limits_under_the_shipped_cloth_rules() {
    let (d,p) = forearm(&["spring1","spring2","spring3"]);
    within_limits(&setup(&d,&p), "forearm");
}

#[test]
#[cfg_attr(not(feature = "cloth-test-switches"), ignore = "needs the feature cloth-test-switches")]
fn cloth_pieces_hung_all_round_a_forearm_hold_their_roots_and_keep_their_tips_from_each_other_with_the_cloth_rules_off() {
    switches_off(|| {
        let travel = |s: &Setup, bone: &str| { let n = s.preview_nodes.iter().find(|n|n.bone==bone).unwrap(); (n.travel,n.max_travel) };
        let (d,p) = forearm(&["spring1","spring2","spring3"]);
        let s = setup(&d,&p);
        assert!(s.parts.iter().all(|p|p.kind==Kind::Cloth));
        // Tips 24 in below the roots at x = -2, 2 and 6: each is 4 in from its nearer neighbour.
        for piece in ["spring1","spring2","spring3"] {
            assert_eq!(travel(&s,&format!("dmb_secondary_{piece}")),(0.03,Some(0.03)),"{piece} root");
            let (tip,cap) = travel(&s,&format!("dmb_secondary_{piece}_4"));
            assert!((tip-2.).abs()<1e-4 && cap.is_none(),"{piece} tip: {tip}");
        }
        // Two pieces on the forearm are no ring: cloth swings freely.
        let (d,p) = forearm(&["spring1","spring2"]);
        let s = setup(&d,&p);
        for piece in ["spring1","spring2"] {
            assert_eq!(travel(&s,&format!("dmb_secondary_{piece}")),(0.,None),"{piece} root");
            assert_eq!(travel(&s,&format!("dmb_secondary_{piece}_4")),(0.,None),"{piece} tip");
        }
    })
}

/// Fine-tune's Long skirts settings reach the skirt: each of the four moves its
/// own value on the skirt's joints in its own direction and nothing else, and
/// another type's settings leave the skirt as it was.
#[test]
fn long_skirt_fine_tuning_moves_each_value_of_the_skirt_and_nothing_else() {
    use deadlock_project::customization::MotionTuning;
    let (d,p) = fixture();
    let plain = setup(&d,&p);
    let roots: BTreeSet<&str> = plain.long_skirt.as_ref().unwrap().groups.iter().map(|g|g.root.as_str()).collect();
    let skirt: BTreeSet<String> = plain.groups.iter().filter(|g|roots.contains(g.source_root.as_str())).flat_map(|g|g.bones.iter().cloned()).collect();
    let base = maps(&Dmx::parse(plain.proxy.clone()).unwrap());
    let tuned = |kind: &str, t: MotionTuning| {
        let mut p = p.clone();
        p.customization.secondary_motion.as_mut().unwrap().tuning = Some(BTreeMap::from([(kind.to_string(),t)]));
        maps(&Dmx::parse(setup(&d,&p).proxy).unwrap())
    };
    // Stiffness is the pose pull, Damping the drag, Gravity the gravity and Swing range the travel.
    for (column,setting) in [(0,"stiffness"),(1,"damping"),(3,"gravity"),(4,"swing")] {
        for value in [0.5,-0.5] {
            let mut t = MotionTuning::default();
            *match setting { "stiffness"=>&mut t.stiffness, "damping"=>&mut t.damping, "gravity"=>&mut t.gravity, _=>&mut t.swing } = Some(value);
            let after = tuned("long_skirt",t);
            let mut moved = 0;
            for (bone,rows) in &base {
                if !skirt.contains(bone) { assert_eq!(&after[bone],rows,"{setting} {value} changed {bone}"); continue; }
                for (old,new) in rows.iter().zip(&after[bone]) {
                    for k in (0..8).filter(|&k|k!=column) { assert_eq!(old[k],new[k],"{setting} {value}: {bone} value {k}"); }
                    assert!(if value > 0. { new[column] >= old[column] } else { new[column] <= old[column] },"{setting} {value}: {bone} {} -> {}",old[column],new[column]);
                    if new[column] != old[column] { moved += 1; }
                }
            }
            assert!(moved > 0,"{setting} {value} moved nothing");
        }
    }
    // The Cloth settings reach the cloth parts, never the skirt.
    let after = tuned("cloth",MotionTuning { stiffness:Some(0.5), damping:Some(0.5), gravity:Some(0.5), swing:Some(0.5), ..Default::default() });
    assert!(base.iter().any(|(bone,rows)|!skirt.contains(bone)&&&after[bone]!=rows));
    for bone in &skirt { assert_eq!(after[bone],base[bone],"{bone}"); }
}

/// A project with no Long skirts values, an empty tuning or every value at
/// automatic makes the skirt byte for byte as before.
#[test]
fn long_skirt_values_at_automatic_build_byte_identical() {
    use deadlock_project::customization::MotionTuning;
    let (d,p) = fixture();
    let plain = setup(&d,&p);
    let (proxy,json) = (plain.proxy.clone(),serde_json::to_vec(&plain).unwrap());
    let zero = MotionTuning { stiffness:Some(0.), damping:Some(0.), gravity:Some(0.), swing:Some(0.), ..Default::default() };
    for tuning in [BTreeMap::new(),BTreeMap::from([("long_skirt".to_string(),MotionTuning::default())]),BTreeMap::from([("long_skirt".to_string(),zero)])] {
        let mut p = p.clone();
        p.customization.secondary_motion.as_mut().unwrap().tuning = Some(tuning.clone());
        let s = setup(&d,&p);
        assert!(s.proxy == proxy,"{tuning:?}");
        assert!(serde_json::to_vec(&s).unwrap() == json,"{tuning:?}");
    }
}
