//! How far each hero's own jaw, eyes and eyelids move in the hero's clips
//! (`resources/catalog/hero_face_motion.json`): measured from the installed
//! game by the ignored test, checked against the roster by the plain ones.
use deadlock_components::face_motion::{self, FaceMotion, Part, MOVES_FROM_DEGREES};
use deadlock_core::CancellationToken;
use deadlock_preparation::clip_decode::{Clip, Skeleton};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn the_face_facts_cover_the_roster_and_say_how_they_were_measured() {
    let facts = face_motion::facts().unwrap();
    assert_eq!(facts.measure, face_motion::MEASURE);
    let roster: BTreeSet<String> = deadlock_components::heroes::roster().unwrap().into_iter().map(|h| h.name).collect();
    let listed: BTreeSet<String> = facts.heroes.iter().map(|h| h.hero.clone()).collect();
    assert_eq!(listed, roster, "one row per roster hero");
    for hero in &facts.heroes {
        for part in [&hero.jaw, &hero.eyes, &hero.lids].into_iter().flatten() {
            assert!(!part.bones.is_empty(), "{}: a part is listed with its bones", hero.hero);
            assert!(part.widest_degrees.is_finite() && part.widest_degrees >= 0. && part.widest_degrees <= 180., "{}", hero.hero);
            assert_eq!(part.moves(), part.clips > 0, "{}: it moves when some clip moves it", hero.hero);
            assert!(part.clips == 0 || part.widest_degrees >= MOVES_FROM_DEGREES, "{}", hero.hero);
            assert!(part.typical_degrees <= part.widest_degrees && (part.clips == 0) == (part.typical_degrees == 0.), "{}", hero.hero);
            assert!(part.clips == 0 || !part.widest_clip.is_empty(), "{}", hero.hero);
        }
    }
}

#[test]
fn a_hero_is_found_by_its_name_or_model_and_a_part_it_lacks_is_none() {
    let facts = face_motion::facts().unwrap();
    let first = &facts.heroes[0];
    assert_eq!(face_motion::hero(&first.hero).unwrap().hero, first.hero);
    assert_eq!(face_motion::hero(&first.model.to_uppercase()).unwrap().hero, first.hero, "the model path, any case");
    assert_eq!(face_motion::hero(&format!("{}_c", first.model)).unwrap().hero, first.hero, "compiled or not");
    assert!(face_motion::hero("not a hero").is_none());
}

/// The widest turn between two frames of one clip, in degrees.
fn widest(clip: &Clip, bone: usize) -> f64 {
    let mut out: f64 = 0.;
    for a in &clip.frames {
        for b in &clip.frames {
            let (p, q) = (a[bone].rotation, b[bone].rotation);
            let dot = (0..4).map(|k| p[k] * q[k]).sum::<f64>().abs().min(1.);
            out = out.max(2. * dot.acos().to_degrees());
        }
    }
    out
}

/// The installed game (`DMB_PAK`): every roster hero's face bones and how far
/// its clips move them, printed; with `DMB_FACE_OUT` set, written as the data
/// file (then reviewed and committed by hand).
#[test]
#[ignore = "needs the game (DMB_PAK)"]
fn measure_the_game_s_face_motion() {
    let Some(pak) = std::env::var("DMB_PAK").ok().filter(|v| !v.is_empty()) else { return };
    let archive = deadlock_vpk::Vpk::open(std::path::Path::new(&pak)).unwrap();
    let read = |path: &str| -> Option<Vec<u8>> {
        let entry = archive.entries.get(&deadlock_core::text::casefold(path))?;
        archive.read(&entry.path).ok()
    };
    let mut heroes = vec![];
    for hero in deadlock_components::heroes::roster().unwrap() {
        let listed = deadlock_components::motion::catalog(&archive, &hero.path, &CancellationToken::new(), |_| {}).unwrap_or_default();
        // The clips, by skeleton.
        let mut skeletons: BTreeMap<String, Skeleton> = BTreeMap::new();
        // Per part: the clips that move it (with their widest turn), the widest clip.
        let mut moved: BTreeMap<&'static str, (BTreeMap<String, f64>, f64, String)> = BTreeMap::new();
        let mut bones_of: BTreeMap<&'static str, BTreeSet<String>> = BTreeMap::new();
        for row in &listed {
            let Some(raw) = read(&format!("{}_c", row.row.target.trim_end_matches("_c"))) else { continue };
            let Ok(clip) = Clip::decode(&raw) else { continue };
            if clip.additive || clip.model_space_bones > 0 || clip.frames.len() < 2 {
                continue;
            }
            let id = if clip.skeleton.ends_with("_c") { clip.skeleton.clone() } else { format!("{}_c", clip.skeleton) };
            if !skeletons.contains_key(&id) {
                let Some(skeleton) = read(&id).and_then(|raw| Skeleton::decode(&raw).ok()) else { continue };
                skeletons.insert(id.clone(), skeleton);
            }
            let skeleton = &skeletons[&id];
            for (kind, bones) in face_motion::route_bones(&skeleton.names) {
                bones_of.entry(kind).or_default().extend(bones.iter().cloned());
                let entry = moved.entry(kind).or_insert_with(|| (BTreeMap::new(), 0., String::new()));
                for name in bones {
                    let Some(i) = skeleton.names.iter().position(|n| *n == name) else { continue };
                    if i >= clip.frames[0].len() {
                        continue;
                    }
                    let degrees = widest(&clip, i);
                    if degrees >= MOVES_FROM_DEGREES {
                        let best = entry.0.entry(row.row.label.clone()).or_insert(0.);
                        *best = best.max(degrees);
                    }
                    if degrees > entry.1 {
                        entry.1 = degrees;
                        entry.2 = row.row.label.clone();
                    }
                }
            }
        }
        // Skeletons with face bones that no usable clip reached still list them.
        let part = |kind: &'static str| -> Option<Part> {
            let bones: Vec<String> = bones_of.get(kind)?.iter().cloned().collect();
            let round = |d: f64| (d * 10.).round() / 10.;
            let (clips, typical, degrees, clip) = moved.get(kind).map(|m| {
                let mut each: Vec<f64> = m.0.values().copied().collect();
                each.sort_by(f64::total_cmp);
                (each.len(), each.get(each.len() / 2).copied().unwrap_or(0.), m.1, m.2.clone())
            }).unwrap_or((0, 0., 0., String::new()));
            Some(Part { bones, clips, typical_degrees: round(typical), widest_degrees: round(degrees), widest_clip: if clips > 0 { clip } else { String::new() } })
        };
        let row = FaceMotion { hero: hero.name.clone(), model: hero.path.clone(), clips: listed.len(), jaw: part("jaw"), eyes: part("eyes"), lids: part("lids") };
        println!("{}: {} clips; jaw {:?}; eyes {:?}; lids {:?}", row.hero, row.clips, row.jaw, row.eyes, row.lids);
        heroes.push(row);
    }
    if let Some(out) = std::env::var("DMB_FACE_OUT").ok().filter(|v| !v.is_empty()) {
        let facts = face_motion::Facts { measure: face_motion::MEASURE.into(), heroes };
        std::fs::write(out, serde_json::to_string_pretty(&facts).unwrap() + "\n").unwrap();
    }
}
