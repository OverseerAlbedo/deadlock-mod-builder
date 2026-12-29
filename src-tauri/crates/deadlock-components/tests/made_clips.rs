//! A clip made from an animation is authored from its kept packet at build,
//! with no Blender, and goes through the same checks as a compiled clip.
use deadlock_components::{made_clips, motion};
use deadlock_core::CancellationToken;
use deadlock_preparation::clip_author::{BoneRow, Export, Sample, SampleBone, POLICY};
use deadlock_preparation::clip_decode::{Clip, Skeleton};
use deadlock_preparation::clip_making::{self, Switches, SWITCHES};
use deadlock_project::customization::ResourceReplacement;
use deadlock_project::made_clip::MadeClip;
use deadlock_vpk::Vpk;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

const MODEL: &str = "models/heroes_wip/test/test.vmdl_c";
const TARGET: &str = "models/heroes_wip/test/idle.vnmclip_c";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}
fn turn(z: f64) -> [f64; 4] {
    [0., 0., (z / 2.).sin(), (z / 2.).cos()]
}

/// The fixture archive with its clip given a second (child) track and a
/// readable skeleton for it (a chain of bones at rest, one per track).
fn with_skeleton(dir: &Path) -> Vpk {
    with_clip(dir, false)
}
/// `with_skeleton`, with the clip marked additive when `additive`. The child
/// track's rotation is stored as a fixed value (a still track).
fn with_clip(dir: &Path, additive: bool) -> Vpk {
    with_frames(dir, additive, usize::MAX)
}
/// `with_clip`, with at most `most` of the clip's frames.
fn with_frames(dir: &Path, additive: bool, most: usize) -> Vpk {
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
        tracks.push(copy);
        let (_, flag) = rows.iter_mut().find(|(k, _)| k == "m_bIsAdditive").unwrap();
        *flag = Value::new(Kind::Bool(additive));
        if most < first.frames.len() {
            let list = |value: &mut Value| if let Kind::Array(list) = &mut value.kind { list.truncate(most) };
            for (key, value) in rows.iter_mut() {
                match (key.as_str(), &mut value.kind) {
                    ("m_nNumFrames", kind) => *kind = Kind::I64(most as i64),
                    ("m_compressedPoseOffsets", _) => list(value),
                    ("m_rootMotion", Kind::Object(motion)) => {
                        for (key, value) in motion {
                            match key.as_str() {
                                "m_nNumFrames" => value.kind = Kind::I64(most as i64),
                                "m_transforms" => list(value),
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    let child = deadlock_preparation::clip_decode::Local { position: [0., 0., 10.], rotation: [0., 0., 0., 1.], scale: 1. };
    let frames: Vec<Vec<_>> = first.frames.iter().take(most).map(|f| vec![deadlock_preparation::clip_decode::Local { scale: 1., ..f[0] }, child]).collect();
    deadlock_preparation::clip_encode::encode_with(&mut doc.root, &frames, deadlock_preparation::clip_encode::Ranges::Fresh, deadlock_preparation::clip_encode::Statics::Rewrite).unwrap();
    let raw = container::rebuild(&one, &BTreeMap::from([("DATA".to_string(), binary::encode(&doc.root, guid).unwrap())])).unwrap();
    let clip = Clip::decode(&raw).unwrap();
    let tracks = clip.frames[0].len();
    assert_eq!(tracks, 2);
    let s = |t: &str| Value::new(Kind::String(t.into()));
    let row = Value::new(Kind::Array([0., 0., 0., 1., 0., 0., 0., 1.].map(|x| Value::new(Kind::F32(x))).to_vec()));
    let root = Value::new(Kind::Object(vec![
        ("m_ID".into(), s(&clip.skeleton)),
        ("m_boneIDs".into(), Value::new(Kind::Array((0..tracks).map(|i| s(&format!("bone_{i}"))).collect()))),
        ("m_parentIndices".into(), Value::new(Kind::Array((0..tracks).map(|i| Value::new(Kind::I64(i as i64 - 1))).collect()))),
        ("m_parentSpaceReferencePose".into(), Value::new(Kind::Array(vec![row; tracks]))),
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

/// A project folder with a fit file and a Blender file, and a packet that
/// turns the clip's first non-root bone a quarter turn over one second.
fn setup(dir: &Path, archive: &Vpk) -> (made_clips::MadeInputs, ResourceReplacement, String) {
    let original = archive.read(TARGET).unwrap();
    let skeleton: Skeleton = made_clips::clip_skeleton(archive, &original).unwrap();
    let clip = Clip::decode(&original).unwrap();
    let bone = skeleton.names.iter().enumerate().find(|(i, _)| skeleton.parents[*i] >= 0).unwrap().1.clone();
    let fit = dir.join("prepared-x").join(clip_making::FIT_FILE);
    fs::create_dir_all(fit.parent().unwrap()).unwrap();
    fs::write(&fit, br#"{"policy":"animation-fit-v1"}"#).unwrap();
    let blend = dir.join("moves.blend");
    fs::write(&blend, b"a Blender file").unwrap();
    let samples = (0..5)
        .map(|k| {
            let t = k as f64 / 4.;
            let q = turn(t * std::f64::consts::FRAC_PI_2);
            Sample { time: t, bones: BTreeMap::from([(bone.clone(), SampleBone { y: q, delta: q, position: None })]) }
        })
        .collect();
    let export = Export {
        policy: POLICY.into(),
        action: "Turn".into(),
        fps: 4.,
        length: 1.,
        bones: vec![BoneRow { hero: bone.clone(), source: "Bone".into(), anchor: None, keyed: true, bind_rotation: [0., 0., 0., 1.], shoulder_bridge: false }],
        samples,
        unmatched_hero_bones: vec![],
        mode: "as_it_looks".into(),
        keyed_source_bones: vec!["Bone".into()],
        feet: vec![],
    };
    let made = MadeClip::new("Turn");
    let cancel = CancellationToken::new();
    clip_making::store_packet(dir, &blend, &fit, &made, &export, &cancel).unwrap();
    let row = ResourceReplacement { enabled: Some(true), source: Some(blend.to_string_lossy().into()), target: Some(TARGET.into()), made: Some(made), ..Default::default() };
    assert!(clip.frames.len() >= 2);
    (made_clips::MadeInputs { project_root: dir.to_path_buf(), fit: Ok(fit), blink: None, jaw_at_rest: false }, row, bone)
}

#[test]
fn a_made_row_is_authored_from_its_packet_and_checked_like_a_compiled_clip() {
    let dir = tempfile::tempdir().unwrap();
    let archive = with_skeleton(dir.path());
    let cancel = CancellationToken::new();
    let (inputs, row, bone) = setup(dir.path(), &archive);
    let (content, game) = (dir.path().join("content"), dir.path().join("game"));
    let receipt = motion::stage_with(&archive, MODEL, &[row.clone()], &content, &game, &cancel, false, Some(&inputs)).unwrap();
    assert_eq!(receipt.files, vec![TARGET.to_string()]);
    assert!(receipt.compile_sources.is_empty());
    let entry = &receipt.replacements[0];
    assert_eq!(entry.status, "verified");
    let made = entry.made.as_ref().unwrap();
    assert_eq!((made.made.action.as_str(), made.switches), ("Turn", SWITCHES));
    // The same checks as a compiled clip, and the staged bytes play the turn.
    assert_eq!(motion::verify_compiled(&archive, &receipt, &game, &cancel).unwrap().len(), 1);
    let staged = Clip::decode(&fs::read(game.join(TARGET)).unwrap()).unwrap();
    let skeleton = made_clips::clip_skeleton(&archive, &archive.read(TARGET).unwrap()).unwrap();
    let i = skeleton.names.iter().position(|n| *n == bone).unwrap();
    let last = staged.frames.last().unwrap()[i].rotation;
    let parent = skeleton.parents[i] as usize;
    let world_parent = deadlock_preparation::clip_author::worlds(&skeleton, staged.frames.last().unwrap()).unwrap()[parent].0;
    let world = deadlock_preparation::clip_decode::product(world_parent, last);
    assert!(deadlock_preparation::clip_author::degrees(world, turn(std::f64::consts::FRAC_PI_2)) < 0.01);
    // The receipt of a made row names its choices; every other row has no key.
    assert!(serde_json::to_string(&receipt).unwrap().contains("\"made\""));
    assert!(made_clips::same_rows(&[row.clone()], &receipt.replacements, None, false));
    let mut changed = row.clone();
    changed.made.as_mut().unwrap().in_place = false;
    assert!(!made_clips::same_rows(&[changed], &receipt.replacements, None, false));
    let plain = ResourceReplacement { source: Some("a.vnmclip_c".into()), target: Some(TARGET.into()), ..Default::default() };
    assert!(!made_clips::same_rows(&[plain], &receipt.replacements, None, false));
    // No taken key in its receipt, and no other hero's file was read (no
    // test in this file takes a clip from another hero).
    assert!(!serde_json::to_string(&receipt).unwrap().contains("\"taken\""));
    deadlock_components::hero_clips::verify_entries(&archive, &receipt.replacements, &cancel).unwrap();
    assert_eq!(deadlock_components::hero_clips::other_hero_reads(), 0);
}

#[test]
fn a_made_row_without_a_current_packet_stops_with_the_sentence() {
    let dir = tempfile::tempdir().unwrap();
    let archive = with_skeleton(dir.path());
    let cancel = CancellationToken::new();
    let (inputs, row, _) = setup(dir.path(), &archive);
    let (content, game) = (dir.path().join("content"), dir.path().join("game"));
    // No inputs (a caller that does not know the workspace).
    let error = motion::stage_with(&archive, MODEL, &[row.clone()], &content, &game, &cancel, true, None).unwrap_err().to_string();
    assert!(error.contains(clip_making::NOT_MADE), "{error}");
    // The Blender file changed since the packet was made.
    fs::write(row.source.as_deref().unwrap(), b"a changed Blender file").unwrap();
    let error = motion::stage_with(&archive, MODEL, &[row.clone()], &content, &game, &cancel, true, Some(&inputs)).unwrap_err().to_string();
    assert!(error.contains(clip_making::NOT_MADE), "{error}");
    // A preparation without a fit.
    let none = made_clips::MadeInputs { project_root: dir.path().into(), fit: Err(clip_making::NO_FIT.into()), blink: None, jaw_at_rest: false };
    let error = motion::stage_with(&archive, MODEL, &[row], &content, &game, &cancel, true, Some(&none)).unwrap_err().to_string();
    assert!(error.contains(clip_making::NO_FIT), "{error}");
}

#[test]
fn switches_off_keep_still_tracks_still_and_ranges_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let archive = with_skeleton(dir.path());
    let cancel = CancellationToken::new();
    let (inputs, row, _) = setup(dir.path(), &archive);
    let off = clip_making::Switches { new_fixed_values: false, refit_ranges: false, still_to_moving: false, ..SWITCHES };
    let authored = made_clips::author_with(&archive, TARGET, &row, &inputs, off, &cancel).unwrap();
    let r = &authored.report;
    assert!(r.still_made_moving.is_empty() && r.still_new_fixed_value.is_empty() && r.ranges_refitted.is_empty(), "{r:?}");
    // The turned bone's rotation is a still track in the game's clip: held at its first frame.
    assert_eq!(r.still_held, vec!["bone_1".to_string()], "{r:?}");
    let held = Clip::decode(&authored.bytes).unwrap();
    assert!(held.frames.iter().all(|f| deadlock_preparation::clip_author::degrees(f[1].rotation, held.frames[0][1].rotation) < 1e-6));
    // On (the default): it moves.
    let on = made_clips::author_with(&archive, TARGET, &row, &inputs, SWITCHES, &cancel).unwrap();
    assert_eq!(on.report.switches, Some(SWITCHES));
    assert_eq!(on.report.still_made_moving, vec!["bone_1".to_string()], "{:?}", on.report);
    assert!(on.report.still_held.is_empty());
    // Only the moving switch off: still held, so no still track starts moving.
    let still = Switches { still_to_moving: false, ..SWITCHES };
    let only = made_clips::author_with(&archive, TARGET, &row, &inputs, still, &cancel).unwrap();
    assert!(only.report.still_made_moving.is_empty() && only.report.still_held == vec!["bone_1".to_string()], "{:?}", only.report);
}

/// The made clip's bytes with the app's switches, pinned: the digest was
/// taken with the code before the floor lift and the off hand existed. With
/// the floor lift on (the app's switches) and the off hand on as well, a clip
/// that has no feet and no gun hand is made exactly the same (nothing to
/// lift, the pass says why it did not run).
#[test]
fn the_new_switches_change_nothing_while_off_or_where_they_do_not_apply() {
    let dir = tempfile::tempdir().unwrap();
    let archive = with_skeleton(dir.path());
    let cancel = CancellationToken::new();
    let (inputs, row, _) = setup(dir.path(), &archive);
    let app = made_clips::author_with(&archive, TARGET, &row, &inputs, SWITCHES, &cancel).unwrap();
    assert!(SWITCHES.floor_lift && !SWITCHES.off_hand);
    assert_eq!(made_clips::digest(&app.bytes), "13254547f1a9660f8e128b9b3edb5a2ed72ddf3525ba2c7b80e3fa1a5163f026", "the made clip's bytes changed");
    assert_eq!(app.report.floor_lift_inches, None, "no feet: nothing lifted");
    let report = serde_json::to_value(&app.report).unwrap();
    assert_eq!(report["switches"]["floor_lift"], serde_json::json!(true));
    assert!(report["switches"].get("off_hand").is_none() && report.get("floor_lift_inches").is_none() && report.get("off_hand").is_none());
    let lift_off = made_clips::author_with(&archive, TARGET, &row, &inputs, Switches { floor_lift: false, ..SWITCHES }, &cancel).unwrap();
    assert_eq!(lift_off.bytes, app.bytes);
    let held = made_clips::author_with(&archive, TARGET, &row, &inputs, Switches { still_to_moving: false, ..SWITCHES }, &cancel).unwrap();
    assert_eq!(made_clips::digest(&held.bytes), "e518478c69138ff37fc72e6d2c6c4a4683b2eb500019864b3f95bddd76f94c19", "the made clip's bytes changed (still tracks held)");
    let on = Switches { floor_lift: true, off_hand: true, ..SWITCHES };
    let both = made_clips::author_with(&archive, TARGET, &row, &inputs, on, &cancel).unwrap();
    assert_eq!(both.bytes, app.bytes);
    // The held menu pose (on in the app) applies to held menu clips only: this clip is made as before.
    assert!(SWITCHES.held_menu_pose);
    let held_menu = made_clips::author_with(&archive, TARGET, &row, &inputs, Switches { held_menu_pose: false, ..SWITCHES }, &cancel).unwrap();
    assert_eq!(held_menu.bytes, app.bytes);
    assert!(app.report.held_pose.is_none() && app.report.held_pose_skipped.is_none(), "{:?}", app.report);
    assert_eq!(both.report.floor_lift_inches, None);
    assert_eq!((both.report.off_hand.as_ref(), both.report.off_hand_skipped.as_deref()), (None, Some(deadlock_preparation::clip_author::OFF_HAND_NO_GUN_HAND)));
}

#[test]
fn an_additive_clip_is_refused_before_and_while_making() {
    let dir = tempfile::tempdir().unwrap();
    let archive = with_clip(dir.path(), true);
    let cancel = CancellationToken::new();
    assert_eq!(made_clips::refusal(&archive, TARGET).unwrap(), Some(clip_making::ADDITIVE));
    let (inputs, row, _) = setup(dir.path(), &archive);
    let error = made_clips::author_row(&archive, MODEL, TARGET, &row, &inputs, &cancel).err().unwrap().to_string();
    assert!(error.contains(clip_making::ADDITIVE), "{error}");
    // The same where nothing was made for it: making it is no way out.
    let bare = ResourceReplacement { made: Some(MadeClip::new("another")), ..row.clone() };
    let error = made_clips::author_row(&archive, MODEL, TARGET, &bare, &inputs, &cancel).err().unwrap().to_string();
    assert!(error.contains(clip_making::ADDITIVE), "{error}");
    // The ordinary clip can be made.
    let other = tempfile::tempdir().unwrap();
    assert_eq!(made_clips::refusal(&with_skeleton(other.path()), TARGET).unwrap(), None);
}

/// A single pose is refused in every way of playing, also where the menu screen allows the way and the clip was made.
#[test]
fn a_single_pose_is_refused_whatever_its_way() {
    use deadlock_components::motion::MenuPlace;
    use deadlock_project::taken_clip::TakenWay;
    let (dir, whole) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let cancel = CancellationToken::new();
    let (inputs, row, _) = setup(dir.path(), &with_skeleton(whole.path()));
    let archive = with_frames(dir.path(), false, 1);
    assert_eq!(made_clips::refusal(&archive, TARGET).unwrap(), Some(clip_making::SINGLE_POSE));
    for way in [None, Some(TakenWay::Loop), Some(TakenWay::Once), Some(TakenWay::Hold)] {
        let mut asked = row.clone();
        asked.made.as_mut().unwrap().way = way;
        for places in [&[MenuPlace::Hover][..], &[]] {
            let error = made_clips::author_in(&archive, TARGET, &asked, &inputs, SWITCHES, places, &cancel).err().map(|e| e.to_string());
            assert!(error.as_ref().is_some_and(|e| e.contains(clip_making::SINGLE_POSE)), "{way:?} {places:?}: {error:?}");
        }
    }
}

/// A clip made from an animation on a menu screen plays as its row's `way`
/// says, only with its switch (on in the app): the whole action at its own
/// speed and length once or in a loop, or one moment held; checked against
/// the game's clip made as long, which the receipt records.
#[test]
fn a_made_clip_plays_on_a_menu_screen_as_its_way_says_only_with_its_switch() {
    use deadlock_components::motion::MenuPlace;
    use deadlock_project::taken_clip::TakenWay;
    let dir = tempfile::tempdir().unwrap();
    let archive = with_skeleton(dir.path());
    let cancel = CancellationToken::new();
    let (inputs, row, bone) = setup(dir.path(), &archive);
    let original = archive.read(TARGET).unwrap();
    let game = Clip::decode(&original).unwrap();
    // The action made twice as long as the game's clip: the same quarter turn over 2 s.
    assert!((game.duration - 1.).abs() < 1e-6, "the game's clip is 1 s ({} s)", game.duration);
    {
        let fit = inputs.fit.clone().unwrap();
        let blend = std::path::PathBuf::from(row.source.clone().unwrap());
        let made = row.made.clone().unwrap();
        let (_, mut export) = clip_making::load(dir.path(), &blend, &fit, &made, &cancel).unwrap();
        export.length = 2.;
        for s in &mut export.samples {
            s.time *= 2.;
        }
        clip_making::store_packet(dir.path(), &blend, &fit, &made, &export, &cancel).unwrap();
    }
    let with = |way: TakenWay, at: Option<f64>| {
        let mut r = row.clone();
        let made = r.made.as_mut().unwrap();
        made.way = Some(way);
        made.hold_seconds = at;
        r
    };
    let error = |r: std::result::Result<made_clips::Authored, deadlock_components::CoreError>| r.err().unwrap().to_string();
    // Off: refused with its sentence.
    assert!(error(made_clips::author_opened(&archive, MODEL, TARGET, &with(TakenWay::Once, None), &inputs, SWITCHES, false, &cancel)).contains(made_clips::WAYS_OFF));
    // On in the app: the clip must play on a menu screen that allows the way, at build and in the app's making.
    assert!(made_clips::MENU_WAYS);
    assert!(error(made_clips::author_row(&archive, MODEL, TARGET, &with(TakenWay::Once, None), &inputs, &cancel)).contains(made_clips::WAY_NOT_HERE));
    let (content, staged) = (dir.path().join("content"), dir.path().join("game"));
    let stopped = motion::stage_with(&archive, MODEL, &[with(TakenWay::Once, None)], &content, &staged, &cancel, false, Some(&inputs)).unwrap_err().to_string();
    assert!(stopped.contains(made_clips::WAY_NOT_HERE), "{stopped}");
    assert!(error(made_clips::author_opened(&archive, MODEL, TARGET, &with(TakenWay::Once, None), &inputs, SWITCHES, true, &cancel)).contains(made_clips::WAY_NOT_HERE));
    // Once where the hero is hovered: the whole action (2 s) at its own speed, its last pose the turn.
    let once = made_clips::author_in(&archive, TARGET, &with(TakenWay::Once, None), &inputs, SWITCHES, &[MenuPlace::Hover], &cancel).unwrap();
    let played = Clip::decode(&once.bytes).unwrap();
    let rate = (game.frames.len() - 1) as f64 / game.duration;
    let frames = (rate * 2.).round() as usize + 1;
    assert_eq!((played.frames.len(), played.duration), (frames, 2.));
    assert_eq!(once.shape, Some((frames, 2.)));
    assert!(once.report.held_pose_skipped.is_some(), "placed as a held pose where the hero is hovered (this skeleton has no hips)");
    let skeleton = made_clips::clip_skeleton(&archive, &original).unwrap();
    let i = skeleton.names.iter().position(|n| *n == bone).unwrap();
    let world = |f: &[deadlock_preparation::clip_decode::Local]| deadlock_preparation::clip_author::worlds(&skeleton, f).unwrap()[i].0;
    assert!(deadlock_preparation::clip_author::degrees(world(played.frames.last().unwrap()), turn(std::f64::consts::FRAC_PI_2)) < 0.01);
    assert!(deadlock_preparation::clip_author::degrees(world(&played.frames[frames / 2]), turn(std::f64::consts::FRAC_PI_4)) < 0.5, "at its own speed");
    // The receipt records the length; the install check compares with the game's clip made as long.
    let entry = made_clips::entry(&once, SWITCHES);
    assert_eq!(entry.shape, Some((frames, 2.)));
    motion::validate_clip(&made_clips::compared_clip(&entry, &original).unwrap(), &once.bytes, &cancel).unwrap();
    assert!(motion::validate_clip(&original, &once.bytes, &cancel).is_err(), "not the game's length");
    // A loop in the shop: as long as the action too.
    let looped = made_clips::author_in(&archive, TARGET, &with(TakenWay::Loop, None), &inputs, SWITCHES, &[MenuPlace::Shop], &cancel).unwrap();
    assert_eq!(Clip::decode(&looped.bytes).unwrap().duration, 2.);
    assert!(looped.report.held_pose.is_none() && looped.report.held_pose_skipped.is_none(), "on the floor in the shop");
    // One moment held: the game's length, every frame the pose at 1 s (an eighth turn).
    let held = made_clips::author_in(&archive, TARGET, &with(TakenWay::Hold, Some(1.)), &inputs, SWITCHES, &[MenuPlace::Hover], &cancel).unwrap();
    let still = Clip::decode(&held.bytes).unwrap();
    assert_eq!((still.frames.len(), still.duration, held.shape), (game.frames.len(), game.duration, None));
    assert!(still.frames.iter().all(|f| deadlock_preparation::clip_author::degrees(world(f), turn(std::f64::consts::FRAC_PI_4)) < 0.01));
    let entry = made_clips::entry(&held, SWITCHES);
    assert!(!serde_json::to_string(&entry).unwrap().contains("shape"));
    assert_eq!(made_clips::compared_clip(&entry, &original).unwrap(), original);
    assert!(error(made_clips::author_in(&archive, TARGET, &with(TakenWay::Hold, Some(2.5)), &inputs, SWITCHES, &[MenuPlace::Hover], &cancel)).contains(made_clips::HOLD_PAST_END));
    // A way that does not fit the other choices.
    let mut part = with(TakenWay::Once, None);
    part.made.as_mut().unwrap().part_start_seconds = Some(0.25);
    assert!(error(made_clips::author_in(&archive, TARGET, &part, &inputs, SWITCHES, &[MenuPlace::Hover], &cancel)).contains(deadlock_project::made_clip::BAD_WAY));
    // The height of the pose: only where it is held (here, where the hero is hovered).
    let mut high = with(TakenWay::Loop, None);
    high.made.as_mut().unwrap().height_offset_inches = Some(2.);
    assert!(error(made_clips::author_in(&archive, TARGET, &high, &inputs, SWITCHES, &[MenuPlace::Shop], &cancel)).contains(made_clips::HEIGHT_NOT_HELD));
    let mut plain = row.clone();
    plain.made.as_mut().unwrap().pose_height = Some(deadlock_project::made_clip::PoseHeight::Head);
    assert!(error(made_clips::author_with(&archive, TARGET, &plain, &inputs, SWITCHES, &cancel)).contains(made_clips::HEIGHT_NOT_HELD), "not a held menu clip");
    // A made clip may loop where the hero is hovered: it is the clip "once"
    // makes, also on a file that plays at the pick too; a clip that plays only
    // at the pick still refuses it, and so does one the shop plays as well.
    {
        let make = |way: TakenWay, places: &[MenuPlace]| made_clips::author_in(&archive, TARGET, &with(way, None), &inputs, SWITCHES, places, &cancel);
        let hovered = make(TakenWay::Loop, &[MenuPlace::Hover]).unwrap();
        assert_eq!(hovered.bytes, once.bytes, "the loop is the once clip");
        assert_eq!(hovered.shape, once.shape);
        assert_eq!(made_clips::entry(&hovered, SWITCHES).made.way, Some(TakenWay::Loop), "the receipt tells the way");
        assert_eq!(make(TakenWay::Loop, &[MenuPlace::Hover, MenuPlace::Click]).unwrap().bytes, make(TakenWay::Once, &[MenuPlace::Hover, MenuPlace::Click]).unwrap().bytes, "hovered and picked: as once");
        let refused = error(make(TakenWay::Loop, &[MenuPlace::Click]));
        assert!(refused.contains(made_clips::WAY_NOT_HERE) && refused.contains("picked"), "{refused}");
        assert!(error(make(TakenWay::Loop, &[MenuPlace::Hover, MenuPlace::Shop])).contains(made_clips::WAY_NOT_HERE));
    }
    // With that loop closed, a loop where the hero is hovered is refused.
    #[cfg(feature = "taken-clip-test-switches")]
    {
        use deadlock_components::hero_clips;
        hero_clips::open_for_test(Some(hero_clips::TakenSwitches { hover_loop: false, ..hero_clips::TAKEN_SWITCHES }));
        let closed = made_clips::author_in(&archive, TARGET, &with(TakenWay::Loop, None), &inputs, SWITCHES, &[MenuPlace::Hover], &cancel);
        hero_clips::open_for_test(None);
        assert!(error(closed).contains(made_clips::WAY_NOT_HERE));
    }
}

/// A blink on a made row (off unless set) needs the hero's own upper eyelid
/// bones: on a hero without them the build stops with the sentence. The
/// blink is one of the row's choices, so the receipt sees it change.
#[test]
fn a_blink_on_a_hero_without_upper_lids_stops_and_counts_as_a_choice() {
    let dir = tempfile::tempdir().unwrap();
    let archive = with_skeleton(dir.path());
    let cancel = CancellationToken::new();
    let (inputs, row, _) = setup(dir.path(), &archive);
    let mut blinking = row.clone();
    blinking.made.as_mut().unwrap().blink = Some(deadlock_project::made_clip::Blink::default());
    let error = made_clips::author_row(&archive, MODEL, TARGET, &blinking, &inputs, &cancel).err().unwrap();
    assert!(error.to_string().contains(deadlock_preparation::blink::NO_LIDS), "{error}");
    let (content, game) = (dir.path().join("content"), dir.path().join("game"));
    let receipt = motion::stage_with(&archive, MODEL, &[row.clone()], &content, &game, &cancel, false, Some(&inputs)).unwrap();
    assert!(made_clips::same_rows(&[row.clone()], &receipt.replacements, None, false));
    assert!(!made_clips::same_rows(&[blinking], &receipt.replacements, None, false));
    assert!(!serde_json::to_string(&receipt).unwrap().contains("blink"), "absent without one");
    // The project's blink (Face in the game) blinks every made clip the same way.
    let project = made_clips::MadeInputs { blink: Some(deadlock_project::made_clip::Blink::default()), ..inputs.clone() };
    let error = made_clips::author_row(&archive, MODEL, TARGET, &row, &project, &cancel).err().unwrap();
    assert!(error.to_string().contains(deadlock_preparation::blink::NO_LIDS), "{error}");
    assert!(!made_clips::same_rows(&[row.clone()], &receipt.replacements, project.blink, false), "switching the blink on needs a new build");
    let options: deadlock_project::PreparationOptions = serde_json::from_value(serde_json::json!({"face_blink": {"every_seconds": 3.0}})).unwrap();
    assert_eq!(made_clips::project_blink(&options).map(|b| b.every_seconds), Some(3.0));
    assert_eq!(made_clips::project_blink(&Default::default()), None);
    // A blink made from the model's shape key closes by 60 degrees unless an angle is saved.
    let shape = |blink: serde_json::Value, extra: serde_json::Value| {
        let mut json = serde_json::json!({"face_follows_hero": true, "face_blink": blink, "face_blink_shape": "Body/Blink"});
        json.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        made_clips::project_blink(&serde_json::from_value(json).unwrap()).map(|b| b.closed_degrees)
    };
    let none = serde_json::json!({});
    assert_eq!(shape(serde_json::json!({}), none.clone()), Some(deadlock_project::made_clip::SHAPE_BLINK_DEGREES));
    assert_eq!(shape(serde_json::json!({"closed_degrees": 45.0}), none.clone()), Some(45.0), "a saved angle stays");
    assert_eq!(shape(serde_json::json!({}), serde_json::json!({"face_blink_shape": ""})), Some(30.0), "no shape key: the lid bones' default");
    assert_eq!(shape(serde_json::json!({}), serde_json::json!({"face_bones": {"lid_L": ""}})), Some(30.0), "lids left on the head");
    assert_eq!(shape(serde_json::json!({}), serde_json::json!({"face_follows_hero": false})), Some(30.0));
}

/// A clip made from an animation that leaves the jaw to the game's clip: the
/// hero's standing idle holds the jaw 6.73 degrees off its reference; with the
/// face following the hero (`jaw_at_rest`) the made clip holds it at the
/// reference on every frame, and the receipt sees the choice (`DMB_PAK`).
#[test]
#[ignore = "needs the game (DMB_PAK)"]
fn a_made_clip_puts_the_jaw_at_rest_where_the_action_leaves_it() {
    let Some(pak) = std::env::var("DMB_PAK").ok().filter(|v| !v.is_empty()) else { return };
    let archive = Vpk::open(Path::new(&pak)).unwrap();
    let target = "models/heroes_wip/abrams/clips/hideout_stand_idle.vnmclip_c";
    let dir = tempfile::tempdir().unwrap();
    let original = archive.read(target).unwrap();
    let skeleton = made_clips::clip_skeleton(&archive, &original).unwrap();
    let jaw = skeleton.names.iter().position(|n| n == "jaw").unwrap();
    let off = |clip: &Clip| clip.frames.iter().map(|f| deadlock_preparation::clip_encode::angle(f[jaw].rotation, skeleton.reference[jaw].rotation).to_degrees()).fold(0., f64::max);
    assert!((off(&Clip::decode(&original).unwrap()) - 6.73).abs() < 0.01);
    let fit = dir.path().join("prepared-x").join(clip_making::FIT_FILE);
    fs::create_dir_all(fit.parent().unwrap()).unwrap();
    fs::write(&fit, br#"{"policy":"animation-fit-v1"}"#).unwrap();
    let blend = dir.path().join("moves.blend");
    fs::write(&blend, b"a Blender file").unwrap();
    let bone = "spine_1".to_string();
    let samples = (0..5).map(|k| {
        let q = turn(k as f64 / 4. * 0.3);
        Sample { time: k as f64 / 4., bones: BTreeMap::from([(bone.clone(), SampleBone { y: q, delta: q, position: None })]) }
    }).collect();
    let export = Export {
        policy: POLICY.into(), action: "Turn".into(), fps: 4., length: 1.,
        bones: vec![BoneRow { hero: bone.clone(), source: "Bone".into(), anchor: None, keyed: true, bind_rotation: [0., 0., 0., 1.], shoulder_bridge: false }],
        samples, unmatched_hero_bones: vec![], mode: "as_it_looks".into(), keyed_source_bones: vec!["Bone".into()], feet: vec![],
    };
    let made = MadeClip { bones: deadlock_project::made_clip::ClipBones::Keyed, ..MadeClip::new("Turn") };
    let cancel = CancellationToken::new();
    clip_making::store_packet(dir.path(), &blend, &fit, &made, &export, &cancel).unwrap();
    let row = ResourceReplacement { enabled: Some(true), source: Some(blend.to_string_lossy().into()), target: Some(target.into()), made: Some(made), ..Default::default() };
    let inputs = made_clips::MadeInputs { project_root: dir.path().to_path_buf(), fit: Ok(fit), blink: None, jaw_at_rest: false };
    let before = made_clips::author_with(&archive, target, &row, &inputs, SWITCHES, &cancel).unwrap();
    assert!((off(&Clip::decode(&before.bytes).unwrap()) - 6.73).abs() < 0.01, "without the rest the jaw stays where the game's clip holds it");
    assert!(!before.report.jaw_rested);
    let resting = made_clips::MadeInputs { jaw_at_rest: true, ..inputs.clone() };
    let after = made_clips::author_with(&archive, target, &row, &resting, SWITCHES, &cancel).unwrap();
    assert!(off(&Clip::decode(&after.bytes).unwrap()) < 0.01, "the jaw at its reference");
    assert!(after.report.jaw_rested && after.made.jaw_at_rest);
    // The receipt keeps the choice: a build made before the rest needs a new build.
    let entry = deadlock_components::motion::AnimationEntry { target: target.into(), source: blend.clone(), source_sha256: String::new(), original_sha256: String::new(), output_sha256: None, status: "verified".into(), made: Some(made_clips::entry(&before, SWITCHES)), taken: None, face: None };
    assert!(made_clips::same_rows(&[row.clone()], std::slice::from_ref(&entry), None, false));
    assert!(!made_clips::same_rows(&[row.clone()], &[entry], None, true));
}

/// Reading a made animation's file: stopped, it says so and not that the
/// animation has to be made again.
#[test]
fn a_made_clip_stopped_while_it_is_read_is_cancelled() {
    let dir = tempfile::tempdir().unwrap();
    let archive = with_skeleton(dir.path());
    let (inputs, row, _) = setup(dir.path(), &archive);
    let cancel = CancellationToken::new();
    cancel.cancel();
    let stopped = made_clips::author_with(&archive, TARGET, &row, &inputs, SWITCHES, &cancel).err().unwrap();
    assert!(matches!(stopped, deadlock_components::CoreError::Cancelled), "{stopped:?}");
}
