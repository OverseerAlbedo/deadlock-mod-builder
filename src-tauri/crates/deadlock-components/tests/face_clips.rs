//! Fit & review → Face in the game (Beta): the face movement the app adds to
//! a hero's own clips (`face_clips`, `face_track`).
use deadlock_components::{face_clips, motion, CancellationToken};
use deadlock_preparation::clip_decode::{Clip, Local};
use deadlock_preparation::face_track::{self, Moves};
use deadlock_project::made_clip::Blink;
use deadlock_project::PreparationOptions;
use deadlock_vpk::Vpk;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const TARGET: &str = "models/heroes_wip/test/idle.vnmclip_c";
const ABRAMS: &str = "models/heroes_wip/abrams/abrams.vmdl_c";
const NAMES: [&str; 7] = ["root", "head", "eye_L", "eye_R", "jaw", "lid_upper_mid_pivot_L", "lid_upper_mid_pivot_R"];

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}
fn options(value: serde_json::Value) -> PreparationOptions {
    serde_json::from_value(value).unwrap()
}

/// The fixture archive with its clip made six seconds long on a head with
/// eyes, a jaw and upper lids (every face track still), and its skeleton.
fn with_face(dir: &Path) -> Vpk {
    use deadlock_resource::{binary, container, Kind, Value};
    let fixture_archive = Vpk::open(fixture("components_dir.vpk")).unwrap();
    let one = fixture_archive.read(TARGET).unwrap();
    let layout = container::layout(&one).unwrap();
    let block = container::unique(&layout.blocks, "DATA").unwrap();
    let mut doc = binary::decode(container::payload(&one, block).unwrap()).unwrap();
    let guid = doc.format_guid;
    let first = Clip::from_value(&doc.root).unwrap();
    {
        let Kind::Object(rows) = &mut doc.root.kind else { panic!() };
        let (_, settings) = rows.iter_mut().find(|(k, _)| k == "m_trackCompressionSettings").unwrap();
        let Kind::Array(tracks) = &mut settings.kind else { panic!() };
        let mut copy = tracks[0].clone();
        let Kind::Object(fields) = &mut copy.kind else { panic!() };
        fields.iter_mut().find(|(k, _)| k == "m_bIsRotationStatic").unwrap().1 = Value::new(Kind::Bool(true));
        for _ in 1..NAMES.len() {
            tracks.push(copy.clone());
        }
    }
    let rest: [[f64; 3]; 7] = [[0.; 3], [0., 0., 60.], [2., 1.2, 3.], [2., -1.2, 3.], [0.5, 0., -1.], [2., 1.2, 3.2], [2., -1.2, 3.2]];
    let at = |p: [f64; 3]| Local { position: p, rotation: [0., 0., 0., 1.], scale: 1. };
    let frames: Vec<Vec<Local>> = first.frames.iter().map(|f| std::iter::once(Local { scale: 1., ..f[0] }).chain(rest[1..].iter().map(|p| at(*p))).collect()).collect();
    deadlock_preparation::clip_encode::encode_with(&mut doc.root, &frames, deadlock_preparation::clip_encode::Ranges::Fresh, deadlock_preparation::clip_encode::Statics::Rewrite).unwrap();
    let raw = container::rebuild(&one, &BTreeMap::from([("DATA".to_string(), binary::encode(&doc.root, guid).unwrap())])).unwrap();
    let raw = deadlock_preparation::clip_encode::retime(&raw, 181, 6.).unwrap();
    let clip = Clip::decode(&raw).unwrap();
    assert_eq!(clip.frames[0].len(), NAMES.len());
    let s = |t: &str| Value::new(Kind::String(t.into()));
    let pose = |p: [f64; 3]| Value::new(Kind::Array([0., 0., 0., 1., p[0], p[1], p[2], 1.].map(|x| Value::new(Kind::F32(x as f32))).to_vec()));
    let root = Value::new(Kind::Object(vec![
        ("m_ID".into(), s(&clip.skeleton)),
        ("m_boneIDs".into(), Value::new(Kind::Array(NAMES.iter().map(|n| s(n)).collect()))),
        ("m_parentIndices".into(), Value::new(Kind::Array([-1i64, 0, 1, 1, 1, 1, 1].map(|i| Value::new(Kind::I64(i))).to_vec()))),
        ("m_parentSpaceReferencePose".into(), Value::new(Kind::Array(rest.iter().map(|p| pose(*p)).collect()))),
    ]));
    let skeleton = container::rebuild(&raw, &BTreeMap::from([("DATA".to_string(), binary::encode(&root, guid).unwrap())])).unwrap();
    let folder = dir.join("archive");
    let mut files = vec![];
    for entry in fixture_archive.entries.values() {
        let place = folder.join(&entry.path);
        fs::create_dir_all(place.parent().unwrap()).unwrap();
        let bytes = if entry.path.eq_ignore_ascii_case(TARGET) { raw.clone() } else { fixture_archive.read(&entry.path).unwrap() };
        fs::write(&place, bytes).unwrap();
        files.push(entry.path.clone());
    }
    let id = format!("{}_c", clip.skeleton.trim_end_matches("_c"));
    fs::create_dir_all(folder.join(&id).parent().unwrap()).unwrap();
    fs::write(folder.join(&id), skeleton).unwrap();
    if !files.iter().any(|f| f.eq_ignore_ascii_case(&id)) {
        files.push(id);
    }
    let destination = dir.join("pak02_dir.vpk");
    deadlock_vpk::write_vpk(&folder, &files, &destination, None, 2, &mut || Ok(())).unwrap();
    Vpk::open(destination).unwrap()
}

#[test]
fn the_face_moves_only_on_the_listed_heroes_and_only_what_is_chosen() {
    let on = |extra: serde_json::Value| {
        let mut value = serde_json::json!({"face_follows_hero": true});
        value.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        options(value)
    };
    let amounts = serde_json::json!({"face_motion": {"eyes_degrees": 10.0, "jaw_degrees": 5.0}});
    // Off: absent choices, another hero, the face not following the hero.
    assert_eq!(face_clips::moves(ABRAMS, &options(serde_json::json!({}))).unwrap(), None);
    // Following alone puts the jaw at its reference pose where a clip holds it elsewhere.
    assert_eq!(face_clips::moves(ABRAMS, &on(serde_json::json!({}))).unwrap(), Some(Moves { jaw_at_rest: true, ..Moves::default() }), "following alone rests the jaw");
    assert_eq!(face_clips::moves(ABRAMS, &on(serde_json::json!({"face_bones": {"jaw": ""}}))).unwrap(), None, "no jaw row, nothing");
    assert_eq!(face_clips::moves("models/heroes_staging/haze/haze.vmdl_c", &on(amounts.clone())).unwrap(), None);
    assert_eq!(face_clips::moves(ABRAMS, &options(amounts.clone())).unwrap(), None, "the face must follow the hero");
    // On: the amounts, the blink of the Blink row; a row left out (its bone "") is not moved.
    assert_eq!(face_clips::moves(ABRAMS, &on(amounts.clone())).unwrap(), Some(Moves { eyes_degrees: Some(10.), jaw_degrees: Some(5.), blink: None, jaw_at_rest: true }));
    assert!(face_clips::moves_hero("MODELS/HEROES_WIP/ABRAMS/ABRAMS.VMDL") && face_clips::moves_hero(ABRAMS));
    let mut both = amounts.clone();
    both.as_object_mut().unwrap().insert("face_blink".into(), serde_json::json!({}));
    both.as_object_mut().unwrap().insert("face_bones".into(), serde_json::json!({"jaw": ""}));
    assert_eq!(face_clips::moves(ABRAMS, &on(both)).unwrap(), Some(Moves { eyes_degrees: Some(10.), jaw_degrees: None, blink: Some(Blink::default()), jaw_at_rest: false }));
    // Amounts outside their limits stop the build with a sentence that has its help.
    let error = face_clips::moves(ABRAMS, &on(serde_json::json!({"face_motion": {"eyes_degrees": 90.0}}))).unwrap_err().to_string();
    assert!(error.contains(face_track::BAD_AMOUNTS), "{error}");
    let error = face_clips::moves(ABRAMS, &on(serde_json::json!({"face_motion": {"nose": 1.0}}))).unwrap_err().to_string();
    assert!(error.contains(face_track::BAD_AMOUNTS), "{error}");
}

#[test]
fn a_clip_gets_the_face_movement_inside_it_and_keeps_everything_else() {
    let dir = tempfile::tempdir().unwrap();
    let archive = with_face(dir.path());
    let raw = archive.read(TARGET).unwrap();
    let before = Clip::decode(&raw).unwrap();
    let moves = Moves { eyes_degrees: Some(12.), jaw_degrees: Some(6.), blink: Some(Blink::default()), ..Moves::default() };
    let (bytes, report) = face_clips::author(&archive, TARGET, &raw, &moves).unwrap().unwrap();
    assert_eq!(report, face_track::Report { glances: 2, mouth: 1, blinks: 2, ..Default::default() });
    motion::validate_clip(&raw, &bytes, &CancellationToken::new()).unwrap();
    let after = Clip::decode(&bytes).unwrap();
    assert_eq!((after.frames.len(), after.duration), (before.frames.len(), before.duration));
    let off = |a: &Local, b: &Local| deadlock_preparation::clip_encode::angle(a.rotation, b.rotation);
    let last = after.frames.len() - 1;
    for bone in 0..NAMES.len() {
        assert!(off(&after.frames[0][bone], &before.frames[0][bone]) < 2e-4, "{} starts as the game made it", NAMES[bone]);
        assert!(off(&after.frames[last][bone], &before.frames[last][bone]) < 2e-4, "{} ends as the game made it", NAMES[bone]);
        let widest = (0..=last).map(|f| off(&after.frames[f][bone], &before.frames[f][bone])).fold(0., f64::max).to_degrees();
        if bone < 2 {
            assert!(widest < 0.01, "{} keeps its motion ({widest}°)", NAMES[bone]);
        } else {
            assert!(widest > 3., "{} moves ({widest}°)", NAMES[bone]);
        }
    }
    // The same clip, the same bytes; nothing chosen, nothing made.
    assert_eq!(face_clips::author(&archive, TARGET, &raw, &moves).unwrap().unwrap().0, bytes);
    assert!(face_clips::author(&archive, TARGET, &raw, &Moves::default()).unwrap().is_none());
}

#[test]
fn the_install_check_sees_a_changed_face_choice() {
    let moves = Moves { eyes_degrees: Some(10.), jaw_degrees: None, blink: None, ..Moves::default() };
    let entry = |m: Moves| motion::AnimationEntry {
        target: TARGET.into(),
        source: face_track::POLICY.into(),
        source_sha256: String::new(),
        original_sha256: String::new(),
        output_sha256: None,
        status: "verified".into(),
        made: None,
        taken: None,
        face: Some(face_clips::FaceEntry { policy: face_track::POLICY.into(), moves: m, report: Default::default() }),
    };
    let plain = motion::AnimationEntry { face: None, ..entry(moves) };
    assert!(face_clips::same_choice(None, &[]));
    assert!(face_clips::same_choice(None, std::slice::from_ref(&plain)), "a build without it, nothing chosen");
    assert!(face_clips::same_choice(Some(&moves), &[entry(moves), plain.clone()]));
    assert!(!face_clips::same_choice(Some(&moves), &[plain]), "chosen after the build");
    assert!(!face_clips::same_choice(None, &[entry(moves)]), "switched off after the build");
    assert!(!face_clips::same_choice(Some(&Moves { eyes_degrees: Some(12.), ..moves }), &[entry(moves)]), "another amount");
    assert!(!serde_json::to_string(&motion::AnimationEntry { face: None, ..entry(moves) }).unwrap().contains("\"face\""), "absent for every other row");
    // A build made before the jaw was put at rest (its receipt has no `jaw_at_rest`) needs a new build.
    let older: Moves = serde_json::from_value(serde_json::json!({"jaw_degrees": 5.0})).unwrap();
    let now = Moves { jaw_at_rest: true, ..older };
    assert!(!face_clips::same_choice(Some(&now), &[entry(older)]), "built before the jaw at rest");
    assert!(face_clips::same_choice(Some(&now), &[entry(now)]));
    assert_eq!(serde_json::to_value(now).unwrap(), serde_json::json!({"jaw_degrees": 5.0, "jaw_at_rest": true}));
    assert_eq!(serde_json::to_value(face_track::Report::default()).unwrap(), serde_json::json!({"glances": 0, "mouth": 0, "blinks": 0}), "older receipts read the same");
}

/// The eyes and the blink turn about the hero's eye bones: where the conversion put the
/// model's eyes too far from them, a build leaves both out with a line, never refuses,
/// and the mouth still moves.
#[test]
fn eyes_too_far_from_the_heros_leave_out_the_eyes_and_the_blink_but_never_refuse() {
    use deadlock_preparation::face_track::EYES_REACH_INCHES;
    use deadlock_preparation::service::FaceReach;
    assert!(!FaceReach { eyes_inches: EYES_REACH_INCHES, up_inches: 0., ..Default::default() }.too_far());
    assert!(FaceReach { eyes_inches: EYES_REACH_INCHES + 0.1, up_inches: 0., ..Default::default() }.too_far());
    // As measured: a face that works (3.8 in, above) and one whose lids cannot close (6.7 in, below).
    assert!(!FaceReach { eyes_inches: 3.77, up_inches: 3.12, ..Default::default() }.too_far());
    assert!(FaceReach { eyes_inches: 6.72, up_inches: -6.51, ..Default::default() }.too_far());
    let dir = tempfile::tempdir().unwrap();
    let report = dir.path().join("preparation-report.json");
    let project = |reach: serde_json::Value| {
        fs::write(&report, serde_json::json!({"face_reach": reach}).to_string()).unwrap();
        let mut project = deadlock_project::Project::default();
        project.original_model = ABRAMS.into();
        project.model_input_mode = deadlock_project::ModelInputMode::RiggedHumanoid;
        project.preparation_report = report.to_string_lossy().into();
        project.preparation_options = options(serde_json::json!({"face_follows_hero": true, "face_blink": {"closed_degrees": 30.0}, "face_motion": {"eyes_degrees": 10.0, "jaw_degrees": 7.0}}));
        project
    };
    let all = Moves { eyes_degrees: Some(10.), jaw_degrees: Some(7.), blink: Some(Blink { closed_degrees: 30., ..Blink::default() }), jaw_at_rest: true };
    let near = project(serde_json::json!({"policy": "face-reach-v1", "eyes_inches": 3.77, "up_inches": 3.12}));
    assert_eq!(face_clips::chosen(&near).unwrap(), Some(all));
    assert_eq!(face_clips::left_out(&near), None);
    assert_eq!(face_clips::played_options(&near).values, near.preparation_options.values);
    let far = project(serde_json::json!({"policy": "face-reach-v1", "eyes_inches": 6.72, "up_inches": -6.51}));
    assert_eq!(face_clips::chosen(&far).unwrap(), Some(Moves { eyes_degrees: None, jaw_degrees: Some(7.), blink: None, jaw_at_rest: true }), "the mouth stays");
    assert_eq!(face_clips::left_out(&far).as_deref(), Some("Face in the game: your character's eyes sit about 7 in below the hero's, so this build leaves out the eyes and the blink, which turn about the hero's eye bones. The mouth still moves."));
    assert_eq!(deadlock_components::made_clips::MadeInputs::for_project(dir.path().into(), &far).blink, None, "nor in the clips made from an animation");
    assert!(face_clips::check_made_for(&far, &[]).is_ok(), "never a refusal");
    // Nothing chosen that would be left out: no line.
    let mut mouth_only = far.clone();
    mouth_only.preparation_options = options(serde_json::json!({"face_follows_hero": true, "face_bones": {"eye_L": "", "eye_R": ""}, "face_motion": {"jaw_degrees": 7.0}}));
    assert_eq!(face_clips::left_out(&mouth_only), None);
    // Only Eyes follow (the rows as found, or a bone chosen): a far fit is converted
    // without them, and the build says so.
    for bones in [serde_json::json!(null), serde_json::json!({"eye_L": "Eye_L", "eye_R": ""})] {
        let mut follow_only = far.clone();
        follow_only.preparation_options = options(serde_json::json!({"face_follows_hero": true, "face_bones": bones, "face_motion": {"jaw_degrees": 7.0}}));
        assert_eq!(face_clips::left_out(&follow_only), face_clips::left_out(&far), "{bones}");
        follow_only.preparation_options.values.remove("face_follows_hero");
        assert_eq!(face_clips::left_out(&follow_only), None, "the face does not follow the hero");
    }
    // An older receipt without the measure, or a prepared DMX: everything as chosen.
    let older = project(serde_json::Value::Null);
    assert_eq!(face_clips::chosen(&older).unwrap(), Some(all));
    let mut dmx = far.clone();
    dmx.model_input_mode = deadlock_project::ModelInputMode::Prepared;
    assert_eq!(face_clips::chosen(&dmx).unwrap(), Some(all));
}

/// The weights made from a shape key are made for one angle: a build that would
/// play the lids or the jaw by another one is refused until the model is prepared again.
#[test]
fn a_build_never_plays_another_angle_than_the_shape_key_weights_were_made_for() {
    use deadlock_preparation::service::SHAPE_AMOUNT_CHANGED;
    use deadlock_project::customization::ResourceReplacement;
    use deadlock_project::made_clip::MadeClip;
    let dir = tempfile::tempdir().unwrap();
    let report = dir.path().join("preparation-report.json");
    let project = |values: serde_json::Value, receipt: serde_json::Value| {
        fs::write(&report, receipt.to_string()).unwrap();
        let mut project = deadlock_project::Project::default();
        project.original_model = ABRAMS.into();
        project.model_input_mode = deadlock_project::ModelInputMode::RiggedHumanoid;
        project.preparation_report = report.to_string_lossy().into();
        project.preparation_options = options(values);
        project
    };
    let face = |extra: serde_json::Value| {
        let mut value = serde_json::json!({"face_follows_hero": true, "face_blink_shape": "Body/Blink", "face_mouth_shape": "Body/Open", "face_blink": {}, "face_motion": {"jaw_degrees": 7.0}});
        value.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        value
    };
    let made = |blink: f64, jaw: f64, kept: bool| serde_json::json!({
        "blink_from_shape_key": {"policy": "lids-from-shape-key-v1", "closed_degrees": blink},
        "mouth_from_shape_key": {"policy": "mouth-from-shape-key-v1", "jaw_degrees": jaw, "kept": kept},
    });
    let check = |values: serde_json::Value, receipt: serde_json::Value, rows: &[ResourceReplacement]| face_clips::check_made_for(&project(values, receipt), rows).map_err(|e| e.to_string().replace("Integrity check failed: ", ""));
    let refused = Err(SHAPE_AMOUNT_CHANGED.to_string());
    // The blink without a saved angle closes by 60, the angle of its weights; integers and decimals alike.
    assert_eq!(check(face(serde_json::json!({})), made(60., 7., false), &[]), Ok(()));
    assert_eq!(check(face(serde_json::json!({"face_motion": {"jaw_degrees": 7}})), made(60., 7., false), &[]), Ok(()));
    assert_eq!(check(face(serde_json::json!({"face_motion": {"jaw_degrees": 20.0}})), made(60., 7., false), &[]), refused, "the mouth opened wider than made for");
    assert_eq!(check(face(serde_json::json!({"face_blink": {"closed_degrees": 40.0}})), made(60., 7., false), &[]), refused, "the lids closed by another angle");
    // The shape key switched off without preparing again: the weights are still in the model.
    assert_eq!(check(face(serde_json::json!({"face_mouth_shape": null, "face_motion": {"jaw_degrees": 20.0}})), made(60., 7., false), &[]), refused);
    assert_eq!(check(face(serde_json::json!({"face_blink_shape": null})), made(60., 7., false), &[]), refused, "a blink without the shape key closes by its own default");
    // Lips that already followed the jaw kept their weights: any angle plays.
    assert_eq!(check(face(serde_json::json!({"face_motion": {"jaw_degrees": 20.0}})), made(60., 7., true), &[]), Ok(()));
    // A part that is not played is not compared, and nothing made from a shape key compares nothing.
    assert_eq!(check(face(serde_json::json!({"face_blink": null, "face_motion": null})), made(60., 7., false), &[]), Ok(()));
    assert_eq!(check(face(serde_json::json!({"face_motion": {"jaw_degrees": 20.0}})), serde_json::json!({}), &[]), Ok(()));
    // A clip made from an animation with a blink of its own closes the lids too.
    let row = |closed_degrees: f64| ResourceReplacement { enabled: Some(true), target: Some(TARGET.into()), made: Some(MadeClip { blink: Some(Blink { closed_degrees, ..Blink::default() }), ..MadeClip::new("blink") }), ..Default::default() };
    assert_eq!(check(face(serde_json::json!({})), made(60., 7., false), &[row(60.)]), Ok(()));
    assert_eq!(check(face(serde_json::json!({})), made(60., 7., false), &[row(35.)]), refused);
    // Another hero: no face movement there, but a made clip's blink still closes the lids.
    let mut other = project(face(serde_json::json!({"face_motion": {"jaw_degrees": 20.0}})), made(60., 7., false));
    other.original_model = "models/heroes_staging/haze/haze.vmdl".into();
    assert!(face_clips::check_made_for(&other, &[]).is_ok());
    assert!(face_clips::check_made_for(&other, &[row(35.)]).is_err());
}

/// The hero's clips with the face movement, from the game (`DMB_PAK`): every
/// clip the graphs play is made and passes the clip check; additive clips are
/// left out and clips sampled at one moment (the aim poses) get only the jaw at
/// rest. No written clip holds the jaw off its reference outside an opening.
#[test]
#[ignore = "needs the game (DMB_PAK)"]
fn the_heroes_clips_take_the_face_movement() {
    let Some(pak) = std::env::var("DMB_PAK").ok().filter(|v| !v.is_empty()) else { return };
    let archive = Vpk::open(Path::new(&pak)).unwrap();
    let cancel = CancellationToken::new();
    for hero in face_clips::HEROES {
        let sampled = face_clips::pose_sampled(&archive, hero, &cancel).unwrap();
        assert!(!sampled.is_empty(), "{hero}: the aim poses");
        let moves = Moves { eyes_degrees: Some(face_track::EYES_DEFAULT), jaw_degrees: Some(face_track::JAW_DEFAULT), blink: Some(Blink::default()), jaw_at_rest: true };
        let dir = tempfile::tempdir().unwrap();
        let entries = face_clips::stage(&archive, hero, &moves, &Default::default(), dir.path(), &cancel, false).unwrap();
        let (mut glances, mut mouth, mut blinks, mut rested, mut poses) = (0, 0, 0, 0, 0);
        let skeleton = deadlock_preparation::clip_decode::Skeleton::decode(&archive.read("models/heroes_wip/abrams/abrams.vnmskel_c").unwrap()).unwrap();
        let jaw = skeleton.names.iter().position(|n| n == "jaw").unwrap();
        for e in &entries {
            let r = e.face.as_ref().unwrap().report;
            if sampled.contains(&deadlock_core::text::casefold(&e.target)) {
                assert_eq!(r, face_track::Report { jaw_rested: true, ..Default::default() }, "{}: a pose gets only the jaw at rest", e.target);
                poses += 1;
            }
            rested += r.jaw_rested as usize;
            // Every frame holds the jaw at its reference pose, or turns it in place from there.
            let clip = Clip::decode(&fs::read(dir.path().join(&e.target)).unwrap()).unwrap();
            // An additive clip adds nothing to the jaw.
            let rest = if clip.additive { Local { position: [0.; 3], rotation: [0., 0., 0., 1.], scale: 1. } } else { skeleton.reference[jaw] };
            for frame in &clip.frames {
                let held = frame[jaw];
                let distance = (0..3).map(|k| (held.position[k] - rest.position[k]).powi(2)).sum::<f64>().sqrt();
                let degrees = deadlock_preparation::clip_encode::angle(held.rotation, rest.rotation).to_degrees();
                assert!(distance < 0.01 && degrees < face_track::JAW_DEFAULT + 0.05, "{}: the jaw {degrees}° {distance} from its reference", e.target);
            }
            glances += r.glances;
            mouth += r.mouth;
            blinks += r.blinks;
        }
        let bytes: u64 = entries.iter().map(|e| fs::metadata(dir.path().join(&e.target)).unwrap().len()).sum();
        println!("{hero}: {} clips, {glances} glances, {mouth} mouth, {blinks} blinks, {rested} with the jaw put at rest ({poses} poses), {bytes} bytes; {} sampled", entries.len(), sampled.len());
        // The idles hold the jaw off its reference; the select screen and the aim poses too.
        assert!(rested >= 26 && poses == 4, "{rested} rested, {poses} poses (the corner leans)");
        assert!(entries.iter().any(|e| e.target.ends_with("/ui_hero_select.vnmclip_c") && e.face.as_ref().unwrap().report.jaw_rested), "the select screen");
        // Standing still the hero plays a looping idle long enough for a glance, an opening and a blink.
        let idle = entries.iter().find(|e| e.target.ends_with("/weapon_stand_idle.vnmclip_c")).expect("the standing idle");
        assert_eq!(idle.face.as_ref().unwrap().report, face_track::Report { glances: 1, mouth: 1, blinks: 1, jaw_rested: true });
        assert!(glances > 0 && mouth > 0 && blinks > 0);
    }
}

#[test]
fn the_page_offers_the_same_heroes_and_amounts() {
    use deadlock_preparation::face_track::{EYES, EYES_DEFAULT, JAW, JAW_DEFAULT};
    let page = include_str!("../../../../src/preparation/faceInGame.ts");
    let heroes = face_clips::HEROES.iter().map(|h| format!("'{h}'")).collect::<Vec<_>>().join(",");
    assert!(page.contains(&format!("MOVING_HEROES:readonly string[]=[{heroes}];")), "faceInGame.ts MOVING_HEROES differs from face_clips::HEROES");
    assert!(page.contains(&format!("EYES={{min:{},max:{},start:{}}}", EYES.0, EYES.1, EYES_DEFAULT)), "faceInGame.ts EYES differs from face_track");
    assert!(page.contains(&format!("JAW={{min:{},max:{},start:{}}}", JAW.0, JAW.1, JAW_DEFAULT)), "faceInGame.ts JAW differs from face_track");
    let degrees = deadlock_project::made_clip::SHAPE_BLINK_DEGREES;
    assert!(page.contains(&format!("SHAPE_BLINK_DEGREES={degrees};")), "faceInGame.ts SHAPE_BLINK_DEGREES differs from made_clip");
    let worker = include_str!("../../deadlock-preparation/resources/blender/made_lids.py");
    assert!(worker.contains(&format!("SHAPE_BLINK_DEGREES={degrees}\n")), "made_lids.py SHAPE_BLINK_DEGREES differs from made_clip");
    // The mouth from a shape key: one option name and one threshold in the Blender script, the page and the hero copy.
    let mouth = include_str!("../../deadlock-preparation/resources/blender/made_mouth.py");
    let value = |text: &str, start: &str, end: char| {
        text.lines()
            .find_map(|l| l.trim().strip_prefix(start))
            .map(|rest| rest.split(end).next().unwrap().trim().trim_matches('\'').to_string())
            .unwrap_or_else(|| panic!("{start}"))
    };
    let choice = value(mouth, "CHOICE=", '\n');
    assert_eq!(choice, value(page, "export const MOUTH_SHAPE_CHOICE=", ';'), "made_mouth.py CHOICE differs from faceInGame.ts");
    assert_eq!(value(mouth, "LIPS_FOLLOW=", '\n'), value(page, "export const LIPS_FOLLOW=", ';'), "made_mouth.py LIPS_FOLLOW differs from faceInGame.ts");
    assert!(include_str!("../../deadlock-project/src/hero_copy.rs").contains(&format!("(\"{choice}\", Dropped)")), "hero_copy.rs does not drop the mouth from a shape key");
    // The eyes too far from the hero's: one limit on the page and in the build; the receipt names its policy.
    let limit = deadlock_preparation::face_track::EYES_REACH_INCHES;
    assert_eq!(value(page, "export const EYES_REACH_INCHES=", ';').parse::<f64>().unwrap(), limit, "faceInGame.ts EYES_REACH_INCHES differs from face_track");
    assert_eq!(value(worker, "REACH_POLICY=", '\n'), "face-reach-v1");
}
