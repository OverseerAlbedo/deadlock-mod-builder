//! A clip taken from another hero is authored at build from the game's files
//! only, goes through the same checks as a compiled clip, and its receipt
//! lets the install check see a changed game file or a changed row. The
//! archive is made up: one humanoid skeleton shared by a test hero and a
//! roster hero's model path, rest-pose clips, and a clip of the other hero
//! that turns the left upper arm.
use deadlock_components::{hero_clips, motion, CancellationToken};
use deadlock_preparation::clip_decode::{normalize, product, Clip, Local, Skeleton};
use deadlock_project::customization::ResourceReplacement;
use deadlock_project::taken_clip::{TakenArms, TakenClip};
use deadlock_resource::{binary, container, Kind, Value};
use deadlock_vpk::Vpk;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

const MODEL: &str = "models/heroes_wip/test/test.vmdl_c";
const TARGET: &str = "models/heroes_wip/test/idle.vnmclip_c";
/// A roster hero's model path (the hero itself is made up here).
const OTHER: &str = "models/heroes_staging/hornet_v3/hornet.vmdl";
const OTHER_CLIP: &str = "models/heroes_staging/hornet_v3/wave.vnmclip_c";
const OTHER_LAYER: &str = "models/heroes_staging/hornet_v3/lean.vnmclip_c";
/// A clip of the roster hero at rest: replaced by that hero's own waving clip.
const OTHER_STAND: &str = "models/heroes_staging/hornet_v3/stand.vnmclip_c";
/// The roster hero's hero select pose (a held menu clip), at rest.
const OTHER_SELECT: &str = "models/heroes_staging/hornet_v3/ui_hero_select.vnmclip_c";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}
fn turn(axis: usize, angle: f64) -> [f64; 4] {
    let mut q = [0., 0., 0., (angle / 2.).cos()];
    q[axis] = (angle / 2.).sin();
    q
}
const HALF: f64 = std::f64::consts::FRAC_PI_2;

/// The made-up humanoid: (name, parent, position, rotation) in parent space.
fn bones() -> Vec<(&'static str, &'static str, [f64; 3], [f64; 4])> {
    let i = [0., 0., 0., 1.];
    vec![
        ("root_motion", "", [0., 0., 0.], i),
        ("pelvis", "root_motion", [0., 0., 40.], i),
        ("spine_0", "pelvis", [5., 0., 0.], turn(1, -HALF)),
        ("spine_1", "spine_0", [5., 0., 0.], i),
        ("spine_2", "spine_1", [5., 0., 0.], i),
        ("spine_3", "spine_2", [5., 0., 0.], i),
        ("neck_0", "spine_3", [5., 0., 0.], i),
        ("head", "neck_0", [4., 0., 0.], i),
        ("clavicle_L", "spine_3", [3., 2., 0.], turn(2, 1.2)),
        ("arm_upper_L", "clavicle_L", [4., 0., 0.], i),
        ("arm_lower_L", "arm_upper_L", [10., 0., 0.], i),
        ("hand_L", "arm_lower_L", [10., 0., 0.], i),
        ("finger_middle_0_L", "hand_L", [3., 0., 0.], i),
        ("clavicle_R", "spine_3", [3., -2., 0.], turn(2, -1.2)),
        ("arm_upper_R", "clavicle_R", [-4., 0., 0.], i),
        ("arm_lower_R", "arm_upper_R", [-10., 0., 0.], i),
        ("hand_R", "arm_lower_R", [-10., 0., 0.], i),
        ("leg_upper_L", "pelvis", [0., 4., -2.], turn(1, HALF)),
        ("leg_lower_L", "leg_upper_L", [18., 0., 0.], i),
        ("ankle_L", "leg_lower_L", [18., 0., 0.], i),
        ("ball_L", "ankle_L", [3., 0., 3.], i),
        ("leg_upper_R", "pelvis", [0., -4., -2.], turn(1, HALF)),
        ("leg_lower_R", "leg_upper_R", [-18., 0., 0.], i),
        ("ankle_R", "leg_lower_R", [-18., 0., 0.], i),
        ("ball_R", "ankle_R", [-3., 0., 3.], i),
    ]
}
fn rest() -> Vec<Local> {
    bones().iter().map(|b| Local { position: b.2, rotation: b.3, scale: 1. }).collect()
}
fn arm() -> usize {
    bones().iter().position(|b| b.0 == "arm_upper_L").unwrap()
}

/// The fixture's clip re-encoded with one track per bone and `frames`
/// (per frame, per bone), additive when asked.
fn clip_bytes(one: &[u8], frames: &[Vec<Local>], additive: bool) -> Vec<u8> {
    let layout = container::layout(one).unwrap();
    let block = container::unique(&layout.blocks, "DATA").unwrap();
    let mut doc = binary::decode(container::payload(one, block).unwrap()).unwrap();
    let guid = doc.format_guid;
    {
        let Kind::Object(rows) = &mut doc.root.kind else { panic!() };
        let (_, settings) = rows.iter_mut().find(|(k, _)| k == "m_trackCompressionSettings").unwrap();
        let Kind::Array(tracks) = &mut settings.kind else { panic!() };
        let first = tracks[0].clone();
        tracks.truncate(1);
        while tracks.len() < frames[0].len() {
            tracks.push(first.clone());
        }
        let (_, flag) = rows.iter_mut().find(|(k, _)| k == "m_bIsAdditive").unwrap();
        *flag = Value::new(Kind::Bool(additive));
    }
    deadlock_preparation::clip_encode::encode_with(&mut doc.root, frames, deadlock_preparation::clip_encode::Ranges::Fresh, deadlock_preparation::clip_encode::Statics::Rewrite).unwrap();
    container::rebuild(one, &BTreeMap::from([("DATA".to_string(), binary::encode(&doc.root, guid).unwrap())])).unwrap()
}
fn skeleton_bytes(one: &[u8], id: &str, reach: f64) -> Vec<u8> {
    let layout = container::layout(one).unwrap();
    let guid = binary::decode(container::payload(one, container::unique(&layout.blocks, "DATA").unwrap()).unwrap()).unwrap().format_guid;
    let s = |t: &str| Value::new(Kind::String(t.into()));
    let list = bones();
    let row = |b: &(&str, &str, [f64; 3], [f64; 4])| {
        let p = if b.0 == "arm_lower_L" { [b.2[0] * reach, b.2[1], b.2[2]] } else { b.2 };
        let values = [p[0], p[1], p[2], 1., b.3[0], b.3[1], b.3[2], b.3[3]];
        Value::new(Kind::Array(values.iter().map(|x| Value::new(Kind::F32(*x as f32))).collect()))
    };
    let parent = |b: &(&str, &str, [f64; 3], [f64; 4])| list.iter().position(|o| o.0 == b.1).map_or(-1, |p| p as i64);
    let root = Value::new(Kind::Object(vec![
        ("m_ID".into(), s(id)),
        ("m_boneIDs".into(), Value::new(Kind::Array(list.iter().map(|b| s(b.0)).collect()))),
        ("m_parentIndices".into(), Value::new(Kind::Array(list.iter().map(|b| Value::new(Kind::I64(parent(b)))).collect()))),
        ("m_parentSpaceReferencePose".into(), Value::new(Kind::Array(list.iter().map(row).collect()))),
    ]));
    container::rebuild(one, &BTreeMap::from([("DATA".to_string(), binary::encode(&root, guid).unwrap())])).unwrap()
}

/// The archive: the test hero and the other hero (the test hero's model
/// under the roster path), the skeleton, rest clips of the test hero, the
/// other hero's waving clip (its left upper arm turns a quarter turn about
/// z, by `wave`) and an additive one. `reach` scales one bone of the
/// skeleton (a game update that changes the skeleton).
fn archive(dir: &Path, wave: f64, reach: f64) -> Vpk {
    archive_with(dir, wave, reach, &|_, _, _| vec![])
}
/// `archive` with more files: `extra(one, count, waving)` gets the fixture's
/// clip, its frame count and the waving frames.
fn archive_with(dir: &Path, wave: f64, reach: f64, extra: &dyn Fn(&[u8], usize, &[Vec<Local>]) -> Vec<(String, Vec<u8>)>) -> Vpk {
    let fixture_archive = Vpk::open(fixture("components_dir.vpk")).unwrap();
    let one = fixture_archive.read(TARGET).unwrap();
    let count = Clip::decode(&one).unwrap().frames.len().max(2);
    let skeleton_id = Clip::decode(&one).unwrap().skeleton;
    let still: Vec<Vec<Local>> = vec![rest(); count];
    let waving: Vec<Vec<Local>> = (0..count)
        .map(|k| {
            let mut f = rest();
            f[arm()].rotation = normalize(product(f[arm()].rotation, turn(2, wave * k as f64 / (count - 1) as f64)));
            f
        })
        .collect();
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for entry in fixture_archive.entries.values() {
        files.insert(entry.path.clone(), fixture_archive.read(&entry.path).unwrap());
    }
    files.insert(TARGET.into(), clip_bytes(&one, &still, false));
    files.insert("models/heroes_wip/test/layer.vnmclip_c".into(), clip_bytes(&one, &still, true));
    files.insert(format!("{OTHER}_c"), fixture_archive.read(MODEL).unwrap());
    files.insert(OTHER_CLIP.into(), clip_bytes(&one, &waving, false));
    files.insert(OTHER_LAYER.into(), clip_bytes(&one, &still, true));
    files.insert(OTHER_STAND.into(), clip_bytes(&one, &still, false));
    files.insert(OTHER_SELECT.into(), clip_bytes(&one, &still, false));
    for (path, frames) in sized_clips(count) {
        files.insert(path.into(), clip_bytes(&one, &frames, false));
    }
    files.insert(format!("{}_c", skeleton_id.trim_end_matches("_c")), skeleton_bytes(&one, &skeleton_id, reach));
    files.extend(extra(&one, count, &waving));
    let folder = dir.join("archive");
    for (path, bytes) in &files {
        let place = folder.join(path);
        fs::create_dir_all(place.parent().unwrap()).unwrap();
        fs::write(&place, bytes).unwrap();
    }
    let destination = dir.join("pak02_dir.vpk");
    deadlock_vpk::write_vpk(&folder, &files.keys().cloned().collect::<Vec<_>>(), &destination, None, 2, &mut || Ok(())).unwrap();
    Vpk::open(destination).unwrap()
}

const PROP_SIZED: &str = "models/heroes_wip/test/prop_sized.vnmclip_c";
const BODY_SIZED: &str = "models/heroes_wip/test/body_sized.vnmclip_c";
const BODY_BELOW: &str = "models/heroes_wip/test/body_below.vnmclip_c";
const SIZE_MOVES: &str = "models/heroes_wip/test/size_moves.vnmclip_c";
/// Rest clips of the test hero with bone sizes: a finger (not a body bone)
/// at one size; a hand at one size; the root above the pelvis at one size;
/// the finger's size changing over the clip.
fn sized_clips(count: usize) -> Vec<(&'static str, Vec<Vec<Local>>)> {
    let at = |name: &str| bones().iter().position(|b| b.0 == name).unwrap();
    let sized = |bone: usize, size: &dyn Fn(usize) -> f64| -> Vec<Vec<Local>> {
        (0..count)
            .map(|k| {
                let mut f = rest();
                f[bone].scale = size(k);
                f
            })
            .collect()
    };
    vec![
        (PROP_SIZED, sized(at("finger_middle_0_L"), &|_| 0.5)),
        (BODY_SIZED, sized(at("hand_L"), &|_| 0.5)),
        (BODY_BELOW, sized(at("root_motion"), &|_| 0.5)),
        (SIZE_MOVES, sized(at("finger_middle_0_L"), &|k| 0.5 + 0.25 * k as f64 / (count - 1) as f64)),
    ]
}

fn row(taken: TakenClip) -> ResourceReplacement {
    ResourceReplacement { enabled: Some(true), target: Some(TARGET.into()), allow_shared: Some(false), taken: Some(taken), ..Default::default() }
}
/// Model-space rotation of bone `i` in frame `f` of `clip`.
fn world(clip: &Clip, skeleton: &Skeleton, f: usize, i: usize) -> [f64; 4] {
    deadlock_preparation::clip_author::worlds(skeleton, &clip.frames[f]).unwrap()[i].0
}

#[test]
fn a_taken_row_is_built_from_the_games_files_and_checked_like_a_compiled_clip() {
    let dir = tempfile::tempdir().unwrap();
    let archive = archive(dir.path(), HALF, 1.);
    let cancel = CancellationToken::new();
    let taken = TakenClip::new(OTHER, OTHER_CLIP);
    let before = hero_clips::other_hero_reads();
    let (content, game) = (dir.path().join("content"), dir.path().join("game"));
    let receipt = motion::stage_with(&archive, MODEL, &[row(taken.clone())], &content, &game, &cancel, false, None).unwrap();
    assert!(hero_clips::other_hero_reads() > before, "the other hero's files are read");
    assert_eq!(receipt.files, vec![TARGET.to_string()]);
    let entry = &receipt.replacements[0];
    assert_eq!(entry.status, "verified");
    assert!(entry.made.is_none());
    let kept = entry.taken.as_ref().unwrap();
    assert_eq!((&kept.taken, kept.switches, kept.policy.as_str()), (&taken, hero_clips::TAKING, hero_clips::POLICY));
    assert_eq!(entry.source, PathBuf::from(OTHER_CLIP));
    assert_eq!(entry.source_sha256, kept.source_clip_sha256);
    assert!(kept.source_skeleton.ends_with(".vnmskel_c") && kept.source_skeleton_sha256.len() == 64 && kept.target_skeleton_sha256.len() == 64);
    // The same checks as a compiled clip, and the staged clip turns the arm as the other hero's does.
    assert_eq!(motion::verify_compiled(&archive, &receipt, &game, &cancel).unwrap().len(), 1);
    let staged = Clip::decode(&fs::read(game.join(TARGET)).unwrap()).unwrap();
    let source = Clip::decode(&archive.read(OTHER_CLIP).unwrap()).unwrap();
    let skeleton = deadlock_components::made_clips::clip_skeleton(&archive, &archive.read(TARGET).unwrap()).unwrap();
    let last = staged.frames.len() - 1;
    let a = world(&staged, &skeleton, last, arm());
    let b = world(&source, &skeleton, source.frames.len() - 1, arm());
    assert!(deadlock_preparation::clip_author::degrees(a, b) < 0.1, "{}", deadlock_preparation::clip_author::degrees(a, b));
    // The receipt says it was taken; rows and entries must agree.
    assert!(serde_json::to_string(&receipt).unwrap().contains("\"taken\""));
    assert!(hero_clips::same_rows(&[row(taken.clone())], &receipt.replacements));
    let mut own = taken.clone();
    own.arms = TakenArms::Own;
    assert!(!hero_clips::same_rows(&[row(own)], &receipt.replacements), "a changed choice");
    let plain = ResourceReplacement { source: Some("a.vnmclip_c".into()), target: Some(TARGET.into()), ..Default::default() };
    assert!(!hero_clips::same_rows(&[plain.clone()], &receipt.replacements), "a compiled file for a taken clip");
    assert!(deadlock_components::made_clips::same_rows(&[plain], &[], None, false), "made rows are not the taken check's business");
    // Nothing changed in the game: the install check passes.
    hero_clips::verify_entries(&archive, &receipt.replacements, &cancel).unwrap();
}

#[test]
fn own_arms_keep_this_heros_arm_and_the_whole_body_follows_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let archive = archive(dir.path(), HALF, 1.);
    let cancel = CancellationToken::new();
    let mut taken = TakenClip::new(OTHER, OTHER_CLIP);
    let whole = hero_clips::author_row(&archive, MODEL, TARGET, &taken, &cancel).unwrap();
    assert!(whole.driven.iter().any(|b| b == "arm_upper_L") && whole.own.is_empty());
    taken.arms = TakenArms::Own;
    let own = hero_clips::author_row(&archive, MODEL, TARGET, &taken, &cancel).unwrap();
    assert!(!own.driven.iter().any(|b| hero_clips::ARMS.contains(&b.as_str())));
    assert_eq!(own.own.len(), hero_clips::ARMS.len());
    let skeleton = deadlock_components::made_clips::clip_skeleton(&archive, &own.original).unwrap();
    let (game, made) = (Clip::decode(&own.original).unwrap(), Clip::decode(&own.bytes).unwrap());
    let last = made.frames.len() - 1;
    // The arm keeps the game's clip (at rest here), not the other hero's wave.
    let d = deadlock_preparation::clip_author::degrees(world(&made, &skeleton, last, arm()), world(&game, &skeleton, last, arm()));
    assert!(d < 0.1, "{d}");
    let whole_clip = Clip::decode(&whole.bytes).unwrap();
    let d = deadlock_preparation::clip_author::degrees(world(&whole_clip, &skeleton, last, arm()), world(&game, &skeleton, last, arm()));
    assert!(d > 80., "{d}");
    // Own speed: the part from the start plays at its own speed; here both clips are as
    // long, so a later start leaves too little of the other clip.
    taken.arms = TakenArms::Source;
    taken.timing = deadlock_project::taken_clip::TakenTiming::OwnSpeed;
    let part = hero_clips::author_row(&archive, MODEL, TARGET, &taken, &cancel).unwrap();
    assert!((part.report.stretch - 1.).abs() < 1e-9 && part.report.plays_from == 0., "{:?}", part.report);
    taken.start_seconds = Some(0.5 * part.report.clip_seconds);
    let late = hero_clips::author_row(&archive, MODEL, TARGET, &taken, &cancel).err().unwrap().to_string();
    assert!(late.contains(hero_clips::PART_TOO_LONG), "{late}");
}

#[test]
fn layers_other_heroes_and_missing_clips_are_refused_with_their_sentences() {
    let dir = tempfile::tempdir().unwrap();
    let archive = archive(dir.path(), HALF, 1.);
    let cancel = CancellationToken::new();
    let error = |taken: TakenClip, target: &str| hero_clips::author_row(&archive, MODEL, target, &taken, &cancel).err().unwrap().to_string();
    assert!(error(TakenClip::new(OTHER, OTHER_LAYER), TARGET).contains(hero_clips::SOURCE_ADDITIVE));
    assert!(error(TakenClip::new(OTHER, OTHER_CLIP), "models/heroes_wip/test/layer.vnmclip_c").contains(hero_clips::TARGET_ADDITIVE));
    let gone = error(TakenClip::new("models/heroes_wip/nobody/nobody.vmdl", OTHER_CLIP), TARGET);
    assert!(gone.contains(&format!("{}: models/heroes_wip/nobody/nobody.vmdl", hero_clips::NO_SOURCE_HERO)), "{gone}");
    let missing = error(TakenClip::new(OTHER, "models/heroes_staging/hornet_v3/gone.vnmclip_c"), TARGET);
    assert!(missing.contains(hero_clips::NO_SOURCE_CLIP), "{missing}");
    // A roster hero that is not in this game.
    let absent = error(TakenClip::new("models/heroes_wip/fencer/fencer.vmdl", OTHER_CLIP), TARGET);
    assert!(absent.contains(hero_clips::NO_SOURCE_HERO), "{absent}");
    // A clip of the test hero is not a clip of the other hero.
    assert!(error(TakenClip::new(OTHER, TARGET), TARGET).contains(hero_clips::NO_SOURCE_CLIP));
}

/// Model-space rotation and position of bone `i` in frame `f` of `clip`.
fn placed(clip: &Clip, skeleton: &Skeleton, f: usize, i: usize) -> ([f64; 4], [f64; 3]) {
    deadlock_preparation::clip_author::worlds(skeleton, &clip.frames[f]).unwrap()[i]
}

/// A hero's own animation as the source: the same skeleton on both sides, so
/// every body bone comes out as the source animation has it, frame by frame;
/// bones that are not carried (a finger) keep the replaced clip's.
#[test]
fn the_hero_s_own_animation_is_a_source_and_its_body_comes_out_as_the_source_has_it() {
    let dir = tempfile::tempdir().unwrap();
    let archive = archive(dir.path(), HALF, 1.);
    let cancel = CancellationToken::new();
    let taken = TakenClip::new(OTHER, OTHER_CLIP);
    let made = hero_clips::author_row(&archive, OTHER, OTHER_STAND, &taken, &cancel).unwrap();
    assert_eq!(made.entry.policy, hero_clips::POLICY);
    assert!((made.size - 1.).abs() < 1e-9, "{}", made.size);
    assert_eq!(made.driven.len(), hero_clips::BODY.len());
    assert!(made.own.is_empty());
    let skeleton = deadlock_components::made_clips::clip_skeleton(&archive, &made.original).unwrap();
    let (ours, source, game) = (Clip::decode(&made.bytes).unwrap(), Clip::decode(&archive.read(OTHER_CLIP).unwrap()).unwrap(), Clip::decode(&made.original).unwrap());
    assert_eq!(ours.frames.len(), source.frames.len(), "both clips are as long here");
    let at = |name: &str| bones().iter().position(|b| b.0 == name).unwrap();
    for f in 0..ours.frames.len() {
        for name in hero_clips::BODY {
            let ((qa, pa), (qb, pb)) = (placed(&ours, &skeleton, f, at(name)), placed(&source, &skeleton, f, at(name)));
            let d = deadlock_preparation::clip_author::degrees(qa, qb);
            assert!(d < 0.1, "frame {f} {name}: {d}");
            let gap = (0..3).map(|k| (pa[k] - pb[k]).powi(2)).sum::<f64>().sqrt();
            assert!(gap < 0.01, "frame {f} {name}: {gap}");
        }
        let finger = at("finger_middle_0_L");
        let d = deadlock_preparation::clip_author::degrees(ours.frames[f][finger].rotation, game.frames[f][finger].rotation);
        assert!(d < 0.1, "frame {f}: the finger keeps the replaced clip ({d})");
    }
    // The arm really moves: the source waves, the replaced clip stands still.
    let last = ours.frames.len() - 1;
    assert!(deadlock_preparation::clip_author::degrees(world(&ours, &skeleton, last, arm()), world(&game, &skeleton, last, arm())) > 80.);
    // The report names the hero itself, nothing unmatched, at its own size.
    let report = hero_clips::report(&archive, &taken, &made).unwrap();
    assert!(report.not_matched.is_empty() && report.own.is_empty(), "{report:?}");
    assert_eq!(report.source_name, hero_clips::hero_name(OTHER));
}

/// The hero's own animation as its hero select pose: placed as any held menu
/// pose taken from another hero is (where the hero's own pose stands), with
/// the held-menu policy.
#[test]
fn the_hero_s_own_animation_as_its_hero_select_pose_is_placed_as_a_held_menu_pose() {
    let dir = tempfile::tempdir().unwrap();
    let archive = archive(dir.path(), HALF, 1.);
    let cancel = CancellationToken::new();
    let made = hero_clips::author_row(&archive, OTHER, OTHER_SELECT, &TakenClip::new(OTHER, OTHER_CLIP), &cancel).unwrap();
    assert_eq!(made.entry.policy, hero_clips::HELD_MENU_POLICY);
    let held = made.report.held_pose.as_ref().expect("placed where the hero's own held pose stands");
    assert_eq!(held.head_bone, "head");
    assert!(made.report.held_pose_skipped.is_none(), "{:?}", made.report.held_pose_skipped);
    let skeleton = deadlock_components::made_clips::clip_skeleton(&archive, &made.original).unwrap();
    let (ours, game) = (Clip::decode(&made.bytes).unwrap(), Clip::decode(&made.original).unwrap());
    let last = ours.frames.len() - 1;
    assert!(deadlock_preparation::clip_author::degrees(world(&ours, &skeleton, last, arm()), world(&game, &skeleton, last, arm())) > 80.);
}

/// A row taken from the hero's own animation goes through Analyze, the build
/// and the install check like any other taken row.
#[test]
fn a_row_taken_from_the_hero_s_own_animation_builds_and_passes_the_install_check() {
    use deadlock_components::service::ComponentService;
    use deadlock_core::{process::{Runner, RunnerOptions}, TimingRecorder};
    let dir = tempfile::tempdir().unwrap();
    let archive = archive(dir.path(), HALF, 1.);
    let settings = deadlock_project::Settings { workspace: dir.path().join("workspace").to_string_lossy().into(), pak: archive.path.to_string_lossy().into(), ..Default::default() };
    let cancel = CancellationToken::new();
    let runner = Runner::new(dir.path().join("logs"), cancel.clone(), RunnerOptions::default()).unwrap();
    let clock = TimingRecorder::new("taken clips");
    let log = |_: &str| {};
    let service = ComponentService { settings: &settings, runner: &runner, cancel: &cancel, clock: &clock, log: &log };
    let mut project = deadlock_project::Project::default();
    project.original_model = OTHER.into();
    project.customization.enabled = Some(true);
    project.customization.model_enabled = Some(false);
    let own = ResourceReplacement { enabled: Some(true), target: Some(OTHER_STAND.into()), allow_shared: Some(false), taken: Some(TakenClip::new(OTHER, OTHER_CLIP)), ..Default::default() };
    project.customization.animations = Some(vec![own]);
    let inspection = service.inspect(&project).unwrap();
    assert!(inspection.animations[0].taken.is_some());
    let output = dir.path().join("output");
    let receipt = service.compile(&project, &output).unwrap().unwrap();
    assert_eq!(receipt.files.keys().collect::<Vec<_>>(), [OTHER_STAND]);
    service.verify_snapshot(&project, &receipt, &output).unwrap();
    let package = dir.path().join("pak18_dir.vpk");
    deadlock_vpk::write_vpk(&output, &receipt.files.keys().cloned().collect::<Vec<_>>(), &package, Some(&receipt.files), 2, &mut || Ok(())).unwrap();
    service.verify_install(&project, &receipt, &Vpk::open(&package).unwrap(), &archive).unwrap();
}

/// A project names its hero by the compiled model (`….vmdl_c`); a row of the
/// hero's own animation names it by the model (`….vmdl`, the saved format),
/// and such a project is analysed and built, its menu pose too. The compiled
/// model in the row is refused (the page writes the model).
#[test]
fn a_project_naming_its_hero_by_the_compiled_model_builds_a_menu_pose_of_its_own_animation() {
    use deadlock_components::service::ComponentService;
    use deadlock_core::{process::{Runner, RunnerOptions}, TimingRecorder};
    let dir = tempfile::tempdir().unwrap();
    let archive = archive(dir.path(), HALF, 1.);
    let settings = deadlock_project::Settings { workspace: dir.path().join("workspace").to_string_lossy().into(), pak: archive.path.to_string_lossy().into(), ..Default::default() };
    let cancel = CancellationToken::new();
    let runner = Runner::new(dir.path().join("logs"), cancel.clone(), RunnerOptions::default()).unwrap();
    let clock = TimingRecorder::new("taken clips");
    let log = |_: &str| {};
    let service = ComponentService { settings: &settings, runner: &runner, cancel: &cancel, clock: &clock, log: &log };
    let mut project = deadlock_project::Project::default();
    project.original_model = format!("{OTHER}_c");
    project.customization.enabled = Some(true);
    project.customization.model_enabled = Some(false);
    let own = |hero: &str| ResourceReplacement { enabled: Some(true), target: Some(OTHER_SELECT.into()), allow_shared: Some(false), taken: Some(TakenClip::new(hero, OTHER_CLIP)), ..Default::default() };
    project.customization.animations = Some(vec![own(OTHER)]);
    let inspection = service.inspect(&project).unwrap();
    assert!(inspection.animations[0].taken.is_some());
    let receipt = service.compile(&project, &dir.path().join("output")).unwrap().unwrap();
    assert_eq!(receipt.files.keys().collect::<Vec<_>>(), [OTHER_SELECT]);
    let compiled = project.original_model.clone();
    project.customization.animations = Some(vec![own(&compiled)]);
    assert!(project.customization.validate().unwrap_err().to_string().contains(deadlock_project::taken_clip::BAD_SOURCE));
}

#[test]
fn the_page_learns_before_any_row_whether_a_clip_can_be_taken() {
    let dir = tempfile::tempdir().unwrap();
    let archive = archive(dir.path(), HALF, 1.);
    assert_eq!(hero_clips::target_refusal(&archive, TARGET).unwrap(), None);
    assert_eq!(hero_clips::target_refusal(&archive, "models/heroes_wip/test/layer.vnmclip_c").unwrap(), Some(hero_clips::TARGET_ADDITIVE));
}

#[test]
fn a_prop_bone_s_steady_size_is_carried_and_other_sizes_are_refused() {
    use deadlock_preparation::clip_making;
    let dir = tempfile::tempdir().unwrap();
    let archive = archive(dir.path(), HALF, 1.);
    let cancel = CancellationToken::new();
    let taken = TakenClip::new(OTHER, OTHER_CLIP);
    // A finger at one size the whole clip: offered, taken, and read back with the game's sizes.
    assert_eq!(hero_clips::target_refusal(&archive, PROP_SIZED).unwrap(), None);
    let made = hero_clips::author_row(&archive, MODEL, PROP_SIZED, &taken, &cancel).unwrap();
    let (game, ours) = (Clip::decode(&archive.read(PROP_SIZED).unwrap()).unwrap(), Clip::decode(&made.bytes).unwrap());
    let finger = bones().iter().position(|b| b.0 == "finger_middle_0_L").unwrap();
    assert!((game.frames[0][finger].scale - 0.5).abs() < 1e-3, "{}", game.frames[0][finger].scale);
    assert_eq!(ours.frames.len(), game.frames.len());
    for (a, b) in ours.frames.iter().zip(&game.frames) {
        for (x, y) in a.iter().zip(b) {
            assert_eq!(x.scale, y.scale);
        }
    }
    // The arm still follows the other hero's wave.
    let skeleton = deadlock_components::made_clips::clip_skeleton(&archive, &made.original).unwrap();
    let last = ours.frames.len() - 1;
    let d = deadlock_preparation::clip_author::degrees(world(&ours, &skeleton, last, arm()), world(&game, &skeleton, last, arm()));
    assert!(d > 80., "{d}");
    // A body bone sized, a body bone below a sized bone, and a size that changes: refused up front and when taken.
    for target in [BODY_SIZED, BODY_BELOW, SIZE_MOVES] {
        assert_eq!(hero_clips::target_refusal(&archive, target).unwrap(), Some(hero_clips::TARGET_SCALED), "{target}");
        let error = hero_clips::author_row(&archive, MODEL, target, &taken, &cancel).err().unwrap().to_string();
        assert!(error.contains(hero_clips::TARGET_SCALED), "{target}: {error}");
    }
    // Made from an animation: only a changing size is refused before the bones are known.
    let made_refusal = |target: &str| clip_making::refusal(&archive.read(target).unwrap()).unwrap();
    assert_eq!(made_refusal(PROP_SIZED), None);
    assert_eq!(made_refusal(BODY_SIZED), None);
    assert_eq!(made_refusal(SIZE_MOVES), Some(clip_making::SCALED));
}

#[test]
fn the_install_check_refuses_a_changed_clip_or_skeleton_of_the_game() {
    let dir = tempfile::tempdir().unwrap();
    let archive = archive(dir.path(), HALF, 1.);
    let cancel = CancellationToken::new();
    let (content, game) = (dir.path().join("content"), dir.path().join("game"));
    let receipt = motion::stage_with(&archive, MODEL, &[row(TakenClip::new(OTHER, OTHER_CLIP))], &content, &game, &cancel, true, None).unwrap();
    for (name, wave, reach) in [("clip", HALF / 2., 1.), ("skeleton", HALF, 1.25)] {
        let other = dir.path().join(name);
        let updated = self::archive(&other, wave, reach);
        let error = hero_clips::verify_entries(&updated, &receipt.replacements, &cancel).unwrap_err().to_string();
        assert!(error.contains(hero_clips::GAME_CHANGED), "{name}: {error}");
    }
    // Entries without `taken` read nothing.
    let plain: Vec<motion::AnimationEntry> = receipt.replacements.iter().cloned().map(|mut e| { e.taken = None; e }).collect();
    hero_clips::verify_entries(&archive, &plain, &cancel).unwrap();
}

#[test]
fn the_page_learns_the_heroes_and_the_report_of_a_pair() {
    let dir = tempfile::tempdir().unwrap();
    let archive = archive(dir.path(), HALF, 1.);
    let cancel = CancellationToken::new();
    let heroes = hero_clips::source_heroes(&archive, MODEL, &cancel).unwrap();
    assert_eq!(heroes.len(), deadlock_components::heroes::roster().unwrap().len(), "every roster hero (the test hero is not one)");
    let other = heroes.iter().find(|h| h.hero == OTHER).unwrap();
    assert!(other.usable && other.reason.is_none(), "{other:?}");
    // Heroes this game does not have are listed with the reason.
    let absent = heroes.iter().find(|h| h.hero != OTHER).unwrap();
    assert!(!absent.usable && absent.reason.as_deref().unwrap().starts_with(hero_clips::NO_SOURCE_HERO), "{absent:?}");
    // From the other hero itself, the test hero is listed and this hero is not.
    let back = hero_clips::source_heroes(&archive, OTHER, &cancel).unwrap();
    assert!(!back.iter().any(|h| h.hero == OTHER));
    // The report of a pair: what follows, what stays, the speed and the lift.
    let taken = TakenClip::new(OTHER, OTHER_CLIP);
    let made = hero_clips::author_row(&archive, MODEL, TARGET, &taken, &cancel).unwrap();
    let report = hero_clips::report(&archive, &taken, &made).unwrap();
    assert_eq!(report.driven.len(), hero_clips::BODY.len());
    assert!(report.own.is_empty() && report.not_matched.is_empty(), "{report:?}");
    assert_eq!(report.speed_percent, 0., "both clips are as long");
    assert_eq!(report.made.follow, made.report.follow);
    assert_eq!(report.floor_lift_inches, made.report.floor_lift_inches);
    let json = serde_json::to_value(&report).unwrap();
    assert!(json.get("made").is_some() && json.get("source_name").is_some());
}

/// The build's own path (Analyze, build, the frozen-build check and install)
/// with a taken row: a row without a file of its own is accepted, and the
/// install check refuses a changed row, a changed clip of the other hero and
/// a changed skeleton, each with the sentence the user sees.
#[test]
fn a_taken_row_goes_through_the_component_service_and_its_install_check() {
    use deadlock_components::service::ComponentService;
    use deadlock_core::{process::{Runner, RunnerOptions}, TimingRecorder};
    let dir = tempfile::tempdir().unwrap();
    let archive = archive(dir.path(), HALF, 1.);
    let settings = deadlock_project::Settings { workspace: dir.path().join("workspace").to_string_lossy().into(), pak: archive.path.to_string_lossy().into(), ..Default::default() };
    let cancel = CancellationToken::new();
    let runner = Runner::new(dir.path().join("logs"), cancel.clone(), RunnerOptions::default()).unwrap();
    let clock = TimingRecorder::new("taken clips");
    let log = |_: &str| {};
    let service = ComponentService { settings: &settings, runner: &runner, cancel: &cancel, clock: &clock, log: &log };
    let mut project = deadlock_project::Project::default();
    project.original_model = MODEL.trim_end_matches("_c").into();
    project.customization.enabled = Some(true);
    project.customization.model_enabled = Some(false);
    project.customization.animations = Some(vec![row(TakenClip::new(OTHER, OTHER_CLIP))]);
    let inspection = service.inspect(&project).unwrap();
    assert!(inspection.animations[0].taken.is_some());
    assert!(!inspection.native_compile_required, "a taken clip needs no compiler");
    let output = dir.path().join("output");
    let receipt = service.compile(&project, &output).unwrap().unwrap();
    assert_eq!(receipt.files.keys().collect::<Vec<_>>(), [TARGET]);
    service.verify_snapshot(&project, &receipt, &output).unwrap();
    let package = dir.path().join("pak18_dir.vpk");
    deadlock_vpk::write_vpk(&output, &receipt.files.keys().cloned().collect::<Vec<_>>(), &package, Some(&receipt.files), 2, &mut || Ok(())).unwrap();
    let candidate = Vpk::open(&package).unwrap();
    service.verify_install(&project, &receipt, &candidate, &archive).unwrap();
    // A changed row.
    let mut changed = project.clone();
    changed.customization.animations.as_mut().unwrap()[0].taken.as_mut().unwrap().arms = TakenArms::Own;
    let error = service.verify_install(&changed, &receipt, &candidate, &archive).unwrap_err().to_string();
    assert_eq!(error, format!("Integrity check failed: {}", hero_clips::CHANGED_SINCE_BUILD));
    // The other hero's clip changed in the game: GAME_CHANGED.
    let updated = self::archive(&dir.path().join("clip"), HALF / 2., 1.);
    let error = service.verify_install(&project, &receipt, &candidate, &updated).unwrap_err().to_string();
    assert_eq!(error, format!("Integrity check failed: {}", hero_clips::GAME_CHANGED));
    // The skeleton changed: here both heroes share it, and this hero's clip names
    // it, so the check of the replaced clip's own dependencies refuses first.
    let updated = self::archive(&dir.path().join("skeleton"), HALF, 1.25);
    let error = service.verify_install(&project, &receipt, &candidate, &updated).unwrap_err().to_string();
    assert!(error.contains("Original character component dependencies changed"), "{error}");
}

/// The roster hero's hero info clip (a menu screen that repeats), at rest and
/// four times as long as the other clips.
const OTHER_INFO: &str = "models/heroes_staging/hornet_v3/ui_hero_info.vnmclip_c";
/// The roster hero's main menu pose, a single frame at rest.
const OTHER_MAIN: &str = "models/heroes_staging/hornet_v3/ui_main_menu.vnmclip_c";
/// A waving clip of the roster hero three times as long as the others.
const OTHER_LONG: &str = "models/heroes_staging/hornet_v3/wave_long.vnmclip_c";

/// `clip` (a clip of the fixture's tracks) made `count` frames long, with
/// `frames(count)` written.
fn sized_clip(clip: &[u8], count: usize, seconds: f64, frames: &dyn Fn(usize) -> Vec<Vec<Local>>) -> Vec<u8> {
    use deadlock_preparation::clip_encode::{encode_with, retime, Ranges, Statics};
    let raw = if count >= 2 { retime(clip, count, seconds).unwrap() } else { clip.to_vec() };
    let layout = container::layout(&raw).unwrap();
    let mut doc = binary::decode(container::payload(&raw, container::unique(&layout.blocks, "DATA").unwrap()).unwrap()).unwrap();
    if count < 2 {
        let Kind::Object(rows) = &mut doc.root.kind else { panic!() };
        for (key, value) in rows.iter_mut() {
            if key == "m_nNumFrames" {
                *value = Value::new(Kind::I64(1));
            }
            if key == "m_compressedPoseOffsets" {
                let Kind::Array(offsets) = &mut value.kind else { panic!() };
                offsets.truncate(1);
            }
        }
    }
    encode_with(&mut doc.root, &frames(count), Ranges::Fresh, Statics::Rewrite).unwrap();
    container::rebuild(&raw, &BTreeMap::from([("DATA".to_string(), binary::encode(&doc.root, doc.format_guid).unwrap())])).unwrap()
}
/// The waving motion over `count` frames (the arm turns `HALF` by the end).
fn waving(count: usize) -> Vec<Vec<Local>> {
    (0..count)
        .map(|k| {
            let mut f = rest();
            f[arm()].rotation = normalize(product(f[arm()].rotation, turn(2, HALF * k as f64 / (count - 1) as f64)));
            f
        })
        .collect()
}
/// The roster hero's shop clip (a place that repeats), at rest and four
/// times as long as the other clips.
const OTHER_SHOP: &str = "models/heroes_staging/hornet_v3/ui_shop.vnmclip_c";
/// The roster hero's menu graph (the model names it under "ui").
const MENU_GRAPH: &str = "animgraphs/animgraph2/hero/hero_ui.vnmgraph+hornet.vnmgraph";

#[path = "support/menu_graph.rs"]
mod menu_graph;

/// The compiled `model` naming the menu graph `graph` under the identifier
/// "ui" (its DATA's graph list and its references).
/// A resource container holding `blocks` in this order.
fn container_of(blocks: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0u8; 16 + 12 * blocks.len()];
    out[4..6].copy_from_slice(&12u16.to_le_bytes());
    out[8..12].copy_from_slice(&8u32.to_le_bytes());
    out[12..16].copy_from_slice(&(blocks.len() as u32).to_le_bytes());
    for (n, (name, bytes)) in blocks.iter().enumerate() {
        out.resize((out.len() + 15) & !15, 0);
        let start = out.len();
        out.extend_from_slice(bytes);
        let entry = 16 + 12 * n;
        out[entry..entry + 4].copy_from_slice(name.as_bytes());
        out[entry + 4..entry + 8].copy_from_slice(&((start - entry - 4) as u32).to_le_bytes());
        out[entry + 8..entry + 12].copy_from_slice(&(bytes.len() as u32).to_le_bytes());
    }
    let size = out.len() as u32;
    out[..4].copy_from_slice(&size.to_le_bytes());
    out
}
/// The fixture model has no DATA block, so its graph list is a fresh DATA
/// (in the format of `clip`'s DATA), added after its own blocks.
fn with_menu_graph(model: &[u8], clip: &[u8], graph: &str) -> Vec<u8> {
    let mut refs = deadlock_vpk::resource_references(model).unwrap();
    refs.push(graph.into());
    let rerl = deadlock_components::texture_recolor::reference_table(&refs.iter().enumerate().map(|(n, r)| (n as u64 + 1, r.clone())).collect::<Vec<_>>());
    let layout = container::layout(clip).unwrap();
    let guid = binary::decode(container::payload(clip, container::unique(&layout.blocks, "DATA").unwrap()).unwrap()).unwrap().format_guid;
    let s = |t: &str| Value::new(Kind::String(t.into()));
    let data = Value::new(Kind::Object(vec![("m_animGraph2Refs".into(), Value::new(Kind::Array(vec![Value::new(Kind::Object(vec![("m_sIdentifier".into(), s("ui")), ("m_hGraph".into(), s(graph))]))])))]));
    let mut blocks: Vec<(String, Vec<u8>)> = container::layout(model).unwrap().blocks.iter().map(|b| (b.name.clone(), if b.name == "RERL" { rerl.clone() } else { container::payload(model, b).unwrap().to_vec() })).collect();
    assert!(blocks.iter().any(|b| b.0 == "RERL") && !blocks.iter().any(|b| b.0 == "DATA"));
    blocks.push(("DATA".into(), binary::encode(&data, guid).unwrap()));
    container_of(&blocks)
}
/// A compiled menu graph (on the container of `base`, a compiled clip) whose
/// states play `states`' clips; its references list the clips.
fn graph_file(base: &[u8], states: &[menu_graph::State]) -> Vec<u8> {
    let data = menu_graph::graph(states);
    let clips: Vec<String> = data.get("m_resources").unwrap().array().unwrap().iter().map(|r| r.string().unwrap().to_string()).collect();
    let rerl = deadlock_components::texture_recolor::reference_table(&clips.iter().enumerate().map(|(n, r)| (n as u64 + 1, r.clone())).collect::<Vec<_>>());
    let layout = container::layout(base).unwrap();
    let guid = binary::decode(container::payload(base, container::unique(&layout.blocks, "DATA").unwrap()).unwrap()).unwrap().format_guid;
    container::rebuild(base, &BTreeMap::from([("RERL".to_string(), rerl), ("DATA".to_string(), binary::encode(&data, guid).unwrap())])).unwrap()
}

/// The archive with the menu clips, the long wave and the roster hero's menu
/// graph, shaped as the game's: the shop clip on the shop, the hero info clip
/// at the moment of the pick (and on the intro, under follow-bone nodes),
/// the hero select pose hovered (and on the main menu state), and the
/// single-frame main menu pose on the matchmaking state only (no place).
fn menu_archive(dir: &Path) -> Vpk {
    menu_archive_with(dir, OTHER_SELECT)
}
/// `menu_archive` with `hovered` as the clip of the hovered hero.
fn menu_archive_with(dir: &Path, hovered: &'static str) -> Vpk {
    archive_with(dir, HALF, 1., &|one, count, _| {
        let still = clip_bytes(one, &vec![rest(); count], false);
        let seconds = Clip::decode(&still).unwrap().duration;
        let fixture_archive = Vpk::open(fixture("components_dir.vpk")).unwrap();
        let states = menu_graph::game_shape(OTHER_SHOP, OTHER_INFO, OTHER_SELECT, OTHER_MAIN, hovered, OTHER_INFO);
        vec![
            (OTHER_INFO.to_string(), sized_clip(&still, 4 * count, 4. * seconds, &|n| vec![rest(); n])),
            (OTHER_SHOP.to_string(), sized_clip(&still, 4 * count, 4. * seconds, &|n| vec![rest(); n])),
            (OTHER_MAIN.to_string(), sized_clip(&still, 1, seconds, &|n| vec![rest(); n])),
            (OTHER_LONG.to_string(), sized_clip(&still, 3 * count, 3. * seconds, &waving)),
            (format!("{OTHER}_c"), with_menu_graph(&fixture_archive.read(MODEL).unwrap(), one, MENU_GRAPH)),
            (format!("{MENU_GRAPH}_c"), graph_file(one, &states)),
        ]
    })
}
fn way(clip: &str, way: deadlock_project::taken_clip::TakenWay, hold: Option<f64>) -> TakenClip {
    let mut taken = TakenClip::new(OTHER, clip);
    taken.way = Some(way);
    taken.hold_seconds = hold;
    taken
}
/// The taken-clip switches with the ways and the turn towards the camera off.
fn ways_off() -> hero_clips::TakenSwitches {
    hero_clips::TakenSwitches { menu_ways: false, held_toward_camera: false, ..hero_clips::TAKEN_SWITCHES }
}
/// The same with the ways on and the turn off.
fn ways_on() -> hero_clips::TakenSwitches {
    hero_clips::TakenSwitches { menu_ways: true, ..ways_off() }
}

/// The app's own set plays the ways and lets a row ask for the turn.
#[test]
fn the_app_plays_the_menu_ways_and_offers_the_turn() {
    assert!(hero_clips::TAKEN_SWITCHES.menu_ways && hero_clips::TAKEN_SWITCHES.held_toward_camera);
    assert_eq!(hero_clips::TakenSwitches { held_toward_camera: true, ..ways_on() }, hero_clips::TAKEN_SWITCHES);
    assert!(deadlock_components::made_clips::MENU_WAYS);
}

/// On a menu screen a way plays the whole taken animation at its own speed:
/// the clip is as long as the animation, longer or shorter than the game's,
/// and every frame is the animation's own frame, not a squeezed one.
#[test]
fn a_menu_way_plays_the_whole_taken_animation_at_its_own_length() {
    use deadlock_project::taken_clip::TakenWay;
    let dir = tempfile::tempdir().unwrap();
    let archive = menu_archive(dir.path());
    let cancel = CancellationToken::new();
    let made = |target: &str, taken: &TakenClip| hero_clips::author_opened(&archive, OTHER, target, taken, deadlock_preparation::clip_making::SWITCHES, ways_on(), &cancel).unwrap();
    for (target, source, kind) in [(OTHER_SELECT, OTHER_LONG, TakenWay::Once), (OTHER_INFO, OTHER_LONG, TakenWay::Once), (OTHER_SHOP, OTHER_CLIP, TakenWay::Loop)] {
        let taken = way(source, kind, None);
        let out = made(target, &taken);
        let (ours, src, game) = (Clip::decode(&out.bytes).unwrap(), Clip::decode(&archive.read(source).unwrap()).unwrap(), Clip::decode(&out.original).unwrap());
        assert_ne!(game.frames.len(), src.frames.len(), "{target}: the lengths differ here");
        assert_eq!(ours.frames.len(), src.frames.len(), "{target}");
        assert!((ours.duration - src.duration).abs() < 1e-4, "{target}: {} s, the animation {} s", ours.duration, src.duration);
        assert_eq!(out.original, archive.read(target).unwrap(), "the game's clip is kept as the game has it");
        assert_eq!(out.entry.policy, hero_clips::policy_of(target, &taken, false));
        assert!(out.entry.policy.contains(kind.name()), "{}", out.entry.policy);
        for f in 0..ours.frames.len() {
            let d = deadlock_preparation::clip_author::degrees(ours.frames[f][arm()].rotation, src.frames[f][arm()].rotation);
            assert!(d < 0.5, "{target} frame {f}: {d}");
        }
    }
}

/// Holding one moment writes that moment of the taken animation in every
/// frame of the game's clip (its length kept); a moment past the end is
/// refused.
#[test]
fn holding_a_moment_writes_that_moment_in_every_frame() {
    use deadlock_project::taken_clip::TakenWay;
    let dir = tempfile::tempdir().unwrap();
    let archive = menu_archive(dir.path());
    let cancel = CancellationToken::new();
    let src = Clip::decode(&archive.read(OTHER_LONG).unwrap()).unwrap();
    let middle = src.duration / 2.;
    let half_turn = normalize(product(rest()[arm()].rotation, turn(2, HALF / 2.)));
    // The hovered hero's clip, of several frames and of a single frame.
    let one_frame = menu_archive_with(&dir.path().join("one"), OTHER_MAIN);
    for (archive, target) in [(&archive, OTHER_SELECT), (&one_frame, OTHER_MAIN)] {
        let out = hero_clips::author_opened(archive, OTHER, target, &way(OTHER_LONG, TakenWay::Hold, Some(middle)), deadlock_preparation::clip_making::SWITCHES, ways_on(), &cancel).unwrap();
        let (ours, game) = (Clip::decode(&out.bytes).unwrap(), Clip::decode(&out.original).unwrap());
        assert_eq!(ours.frames.len(), game.frames.len(), "{target}");
        for f in 0..ours.frames.len() {
            let d = deadlock_preparation::clip_author::degrees(ours.frames[f][arm()].rotation, half_turn);
            assert!(d < 0.5, "{target} frame {f}: {d}");
            for (a, b) in ours.frames[f].iter().zip(&ours.frames[0]) {
                assert!(deadlock_preparation::clip_author::degrees(a.rotation, b.rotation) < 0.01, "{target} frame {f}: every frame is the same");
            }
        }
    }
    let late = hero_clips::author_opened(&archive, OTHER, OTHER_SELECT, &way(OTHER_LONG, TakenWay::Hold, Some(src.duration + 1.)), deadlock_preparation::clip_making::SWITCHES, ways_on(), &cancel).err().unwrap().to_string();
    assert!(late.contains(hero_clips::HOLD_PAST_END), "{late}");
}

/// Each refusal of a way, with its own sentence, by the place the game plays
/// the clip (its menu graph's states), never by the clip's file name; rows
/// without a way are written as before whatever the switches.
#[test]
fn a_way_is_refused_off_the_menu_and_against_its_place_with_its_own_sentence() {
    use deadlock_project::taken_clip::TakenWay;
    let dir = tempfile::tempdir().unwrap();
    let archive = menu_archive(dir.path());
    let one_frame = menu_archive_with(&dir.path().join("one"), OTHER_MAIN);
    let cancel = CancellationToken::new();
    let try_in = |archive: &Vpk, opened: hero_clips::TakenSwitches, target: &str, taken: &TakenClip| hero_clips::author_opened(archive, OTHER, target, taken, deadlock_preparation::clip_making::SWITCHES, opened, &cancel);
    let try_with = |opened: hero_clips::TakenSwitches, target: &str, taken: &TakenClip| try_in(&archive, opened, target, taken);
    let refused = |opened, target: &str, taken: &TakenClip| try_with(opened, target, taken).err().unwrap().to_string();
    let once = way(OTHER_CLIP, TakenWay::Once, None);
    let looped = way(OTHER_CLIP, TakenWay::Loop, None);
    let hold = way(OTHER_CLIP, TakenWay::Hold, Some(0.));
    assert!(refused(ways_off(), OTHER_SELECT, &once).contains(hero_clips::WAYS_OFF));
    assert!(refused(ways_on(), OTHER_STAND, &once).contains(hero_clips::WAY_NOT_MENU));
    assert!(refused(ways_on(), OTHER_STAND, &hold).contains(hero_clips::WAY_NOT_MENU));
    // A held name on no place a player sees (only the matchmaking state).
    assert!(refused(ways_on(), OTHER_MAIN, &hold).contains(hero_clips::WAY_NOT_MENU));
    assert!(refused(ways_on(), OTHER_SELECT, &looped).contains(hero_clips::WAY_LOOP_HELD));
    // The hero info clip plays at the moment of the pick: once, never a loop or a hold.
    assert!(refused(ways_on(), OTHER_INFO, &looped).contains(hero_clips::WAY_LOOP_HELD));
    assert!(refused(ways_on(), OTHER_INFO, &hold).contains(hero_clips::WAY_HOLD_NOT_OFFERED));
    assert!(refused(ways_on(), OTHER_SHOP, &once).contains(hero_clips::WAY_ONCE_LOOPING));
    assert!(refused(ways_on(), OTHER_SHOP, &hold).contains(hero_clips::WAY_HOLD_NOT_OFFERED));
    let refused_one = try_in(&one_frame, ways_on(), OTHER_MAIN, &once).err().unwrap().to_string();
    assert!(refused_one.contains(hero_clips::WAY_ONE_FRAME), "{refused_one}");
    // A single-frame pose plays the animation once only with its own switch.
    let one = hero_clips::TakenSwitches { ways_on_one_frame: true, ..ways_on() };
    let out = try_in(&one_frame, one, OTHER_MAIN, &once).unwrap();
    assert_eq!(Clip::decode(&out.bytes).unwrap().frames.len(), Clip::decode(&archive.read(OTHER_CLIP).unwrap()).unwrap().frames.len());
    // The places come from the graph: the hovered pose stands where the hero's own pose does, the moment of the pick on the floor.
    let (hovered, picked) = (try_with(ways_on(), OTHER_SELECT, &once).unwrap(), try_with(ways_on(), OTHER_INFO, &once).unwrap());
    assert!(hovered.report.held_pose.is_some() && picked.report.held_pose.is_none() && picked.report.held_pose_skipped.is_none());
    // A row without a way: the same bytes and policy with the ways on or off.
    let plain = TakenClip::new(OTHER, OTHER_CLIP);
    for target in [OTHER_SELECT, OTHER_STAND, OTHER_INFO] {
        let (a, b) = (try_with(ways_on(), target, &plain).unwrap(), try_with(ways_off(), target, &plain).unwrap());
        assert_eq!((a.bytes, a.entry.policy), (b.bytes, b.entry.policy), "{target}");
    }
}

#[path = "support/menu_map.rs"]
mod menu_map;

/// A row may ask for its pose held while the hero is hovered to be turned so
/// its chest faces the camera of the hero's selection map (read beside the
/// game archive), under its own policy. With the switch off the ask is
/// refused, as it is on a place that is not hovered; without the map the
/// pose is not turned and says why. A row that does not ask is never turned.
#[test]
fn a_hovered_pose_can_be_turned_to_face_the_camera_of_the_hero_s_selection_map() {
    use deadlock_preparation::clip_author::{chest_facing, worlds, HELD_NO_CAMERA, SHOULDERS};
    use deadlock_project::taken_clip::{TakenTurn, TakenWay};
    let dir = tempfile::tempdir().unwrap();
    let archive = menu_archive(dir.path());
    let cancel = CancellationToken::new();
    let open = hero_clips::TakenSwitches { held_toward_camera: true, ..ways_on() };
    let made = |opened, target: &str, taken: &TakenClip| hero_clips::author_opened(&archive, OTHER, target, taken, deadlock_preparation::clip_making::SWITCHES, opened, &cancel);
    let src = Clip::decode(&archive.read(OTHER_LONG).unwrap()).unwrap();
    let hold = way(OTHER_LONG, TakenWay::Hold, Some(src.duration / 2.));
    let toward = TakenClip { turn: Some(TakenTurn::Camera), ..hold.clone() };
    let plain = made(ways_on(), OTHER_SELECT, &hold).unwrap();
    assert!(made(ways_on(), OTHER_SELECT, &toward).err().unwrap().to_string().contains(hero_clips::TURN_OFF));
    let no_map = made(open, OTHER_SELECT, &toward).unwrap();
    assert_eq!(no_map.report.held_pose.as_ref().unwrap().turn_skipped.as_deref(), Some(HELD_NO_CAMERA));
    assert_eq!(no_map.bytes, plain.bytes, "not turned without a camera");
    // The hero's selection map: the camera 80 in to the hero's left and 80 in behind.
    menu_map::write_map(dir.path(), "hornet", &[menu_map::entity("prop_dynamic", OTHER, [0.; 3], 0.), menu_map::entity("point_camera", "", [-80., 80., 70.], 315.)]);
    assert_eq!(made(open, OTHER_SELECT, &hold).unwrap().bytes, plain.bytes, "a row that does not ask is not turned");
    let turned = made(open, OTHER_SELECT, &toward).unwrap();
    assert_eq!(turned.entry.policy, hero_clips::policy_of(OTHER_SELECT, &toward, false));
    assert!(turned.entry.policy.contains("camera") && turned.entry.policy != plain.entry.policy, "{}", turned.entry.policy);
    let held = turned.report.held_pose.clone().unwrap();
    assert!(held.turn_skipped.is_none() && held.turned_degrees.abs() > 1., "{held:?}");
    let ours = Clip::decode(&turned.bytes).unwrap();
    let skeleton = Skeleton::decode(&archive.read(&format!("{}_c", ours.skeleton.trim_end_matches("_c"))).unwrap()).unwrap();
    let last = worlds(&skeleton, ours.frames.last().unwrap()).unwrap();
    let at = |name: &str| skeleton.names.iter().position(|n| n == name).unwrap();
    let pelvis = last[at("pelvis")].1;
    let want = (80. - pelvis[1]).atan2(-80. - pelvis[0]);
    let facing = chest_facing(last[at(SHOULDERS.0)].1, last[at(SHOULDERS.1)].1).unwrap();
    assert!((facing - want).sin().abs() < 1e-3 && (facing - want).cos() > 0., "the chest faces the camera: {facing} against {want}");
    // The moment of the pick is not hovered: the ask is refused.
    let picked = TakenClip { turn: Some(TakenTurn::Camera), ..way(OTHER_LONG, TakenWay::Once, None) };
    assert!(made(open, OTHER_INFO, &picked).err().unwrap().to_string().contains(hero_clips::TURN_NOT_HOVERED));
}

/// What the page may offer for a clip: the places it plays on, the ways
/// those places allow and whether the turn towards the camera can be asked;
/// nothing while the ways are switched off.
#[test]
fn the_page_is_offered_the_ways_of_the_clip_s_places_and_the_turn_where_a_camera_is_known() {
    use deadlock_components::motion::MenuPlace;
    use deadlock_project::taken_clip::TakenWay;
    let dir = tempfile::tempdir().unwrap();
    let archive = menu_archive(dir.path());
    let cancel = CancellationToken::new();
    let offer = |opened, target: &str| hero_clips::menu_offer(&archive, OTHER, target, opened, &cancel).unwrap();
    assert_eq!(offer(ways_off(), OTHER_SELECT), hero_clips::MenuOffer::default());
    let open = hero_clips::TakenSwitches { held_toward_camera: true, ..ways_on() };
    assert_eq!(offer(ways_on(), OTHER_SELECT), hero_clips::MenuOffer { places: vec![MenuPlace::Hover], ways: vec![TakenWay::Once, TakenWay::Hold], turn: false });
    assert!(!offer(open, OTHER_SELECT).turn, "no camera known yet");
    menu_map::write_map(dir.path(), "hornet", &[menu_map::entity("prop_dynamic", OTHER, [0.; 3], 0.), menu_map::entity("point_camera", "", [-80., 80., 70.], 315.)]);
    assert!(offer(open, OTHER_SELECT).turn);
    assert!(!offer(ways_on(), OTHER_SELECT).turn, "the turn's switch is off");
    assert_eq!(offer(open, OTHER_INFO), hero_clips::MenuOffer { places: vec![MenuPlace::Click], ways: vec![TakenWay::Once], turn: false });
    assert_eq!(offer(open, OTHER_SHOP), hero_clips::MenuOffer { places: vec![MenuPlace::Shop], ways: vec![TakenWay::Loop], turn: false });
    assert_eq!(offer(open, OTHER_STAND), hero_clips::MenuOffer::default());
    let json = serde_json::to_value(offer(open, OTHER_SELECT)).unwrap();
    assert_eq!(json, serde_json::json!({"places": ["hover"], "ways": ["once", "hold"], "turn": true}));
    // A clip made from an animation: the same places and ways, never a turn; nothing while its switch is off.
    let made = |ways, target: &str| deadlock_components::made_clips::menu_offer(&archive, OTHER, target, ways, &cancel).unwrap();
    assert_eq!(made(false, OTHER_SELECT), hero_clips::MenuOffer::default());
    assert_eq!(made(true, OTHER_SELECT), hero_clips::MenuOffer { places: vec![MenuPlace::Hover], ways: vec![TakenWay::Once, TakenWay::Hold], turn: false });
    assert_eq!(made(true, OTHER_SHOP), hero_clips::MenuOffer { places: vec![MenuPlace::Shop], ways: vec![TakenWay::Loop], turn: false });
    assert_eq!(made(true, OTHER_STAND), hero_clips::MenuOffer::default());
}

/// A hero's own animation on its own skeleton, with that switch on: every
/// bone as the animation has it (no carry), under its own policy; off, the
/// row is carried as before.
#[test]
fn with_the_same_skeleton_every_bone_is_copied_from_the_animation() {
    let dir = tempfile::tempdir().unwrap();
    let archive = menu_archive(dir.path());
    let cancel = CancellationToken::new();
    let taken = TakenClip::new(OTHER, OTHER_CLIP);
    let opened = hero_clips::TakenSwitches { same_skeleton: true, ..hero_clips::TAKEN_SWITCHES };
    let copy = hero_clips::author_opened(&archive, OTHER, OTHER_STAND, &taken, deadlock_preparation::clip_making::SWITCHES, opened, &cancel).unwrap();
    assert_eq!(copy.entry.policy, hero_clips::COPIED_POLICY);
    let (ours, src) = (Clip::decode(&copy.bytes).unwrap(), Clip::decode(&archive.read(OTHER_CLIP).unwrap()).unwrap());
    for f in 0..ours.frames.len() {
        for (i, (a, b)) in ours.frames[f].iter().zip(&src.frames[f]).enumerate().skip(1) {
            assert!(deadlock_preparation::clip_author::degrees(a.rotation, b.rotation) < 0.5, "frame {f} bone {i}");
        }
    }
    let held = hero_clips::author_opened(&archive, OTHER, OTHER_SELECT, &taken, deadlock_preparation::clip_making::SWITCHES, opened, &cancel).unwrap();
    assert_eq!(held.entry.policy, hero_clips::COPIED_HELD_MENU_POLICY);
    let carried = hero_clips::author_opened(&archive, OTHER, OTHER_STAND, &taken, deadlock_preparation::clip_making::SWITCHES, hero_clips::TAKEN_SWITCHES, &cancel).unwrap();
    assert_eq!(carried.entry.policy, hero_clips::POLICY);
}

/// A lengthened menu clip goes through the build's checks and the install
/// check (against the game's clip made as long, never the staged file), and
/// the receipt tells the ways and the held moments apart.
#[cfg(feature = "taken-clip-test-switches")]
#[test]
fn a_lengthened_menu_clip_passes_the_build_and_install_checks_and_its_way_is_compared() {
    use deadlock_project::taken_clip::TakenWay;
    let dir = tempfile::tempdir().unwrap();
    let archive = menu_archive(dir.path());
    let cancel = CancellationToken::new();
    hero_clips::open_for_test(Some(ways_on()));
    let model = format!("{OTHER}_c");
    let menu_row = |taken: TakenClip| ResourceReplacement { enabled: Some(true), target: Some(OTHER_SELECT.into()), allow_shared: Some(false), taken: Some(taken), ..Default::default() };
    let once = way(OTHER_LONG, TakenWay::Once, None);
    let (content, game) = (dir.path().join("content"), dir.path().join("game"));
    let receipt = motion::stage_with(&archive, &model, &[menu_row(once.clone())], &content, &game, &cancel, false, None).unwrap();
    let staged = Clip::decode(&fs::read(game.join(OTHER_SELECT)).unwrap()).unwrap();
    assert_eq!(staged.frames.len(), Clip::decode(&archive.read(OTHER_LONG).unwrap()).unwrap().frames.len());
    assert_eq!(motion::verify_compiled(&archive, &receipt, &game, &cancel).unwrap().len(), 1);
    hero_clips::verify_entries(&archive, &receipt.replacements, &cancel).unwrap();
    assert!(hero_clips::same_rows(&[menu_row(once.clone())], &receipt.replacements));
    assert!(!hero_clips::same_rows(&[menu_row(way(OTHER_LONG, TakenWay::Hold, Some(0.)))], &receipt.replacements), "another way");
    assert!(!hero_clips::same_rows(&[menu_row(TakenClip::new(OTHER, OTHER_LONG))], &receipt.replacements), "no way");
    let held = motion::stage_with(&archive, &model, &[menu_row(way(OTHER_LONG, TakenWay::Hold, Some(0.1)))], &dir.path().join("c2"), &dir.path().join("g2"), &cancel, false, None).unwrap();
    assert!(hero_clips::same_rows(&[menu_row(way(OTHER_LONG, TakenWay::Hold, Some(0.1)))], &held.replacements));
    assert!(!hero_clips::same_rows(&[menu_row(way(OTHER_LONG, TakenWay::Hold, Some(0.2)))], &held.replacements), "another moment");
    hero_clips::open_for_test(None);
}
