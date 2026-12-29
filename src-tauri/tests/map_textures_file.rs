//! The app's map textures file, through its own steps with a stand-in engine
//! (a small list of two sheets, a small game and a builder that counts its
//! calls): the record, the stored pictures, the rebuild per sheet with the
//! digest skip, a game update, take back, Reset, the pack and the list. None
//! of these steps reads the switch; the commands that do are tested apart.
use deadlock_components::map_pictures::{Catalog, MapBuild, Picture, PictureRequest, Sheet, SheetOutput, SHEET_CHANGED};
use deadlock_core::{safety, CancellationToken};
use deadlock_desktop::items_file::Place;
use deadlock_desktop::map_textures_file::{self as maps, GameSheets, Painter, Reason};
use deadlock_pipeline::map_package;
use deadlock_project::map_textures::MapTextureRow;
use deadlock_project::Project;
use deadlock_vpk::{write_vpk, Vpk};
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

const A: &str = "materials/test/sheet_a_color_psd_1.vtex_c";
const B: &str = "materials/test/sheet_b_color_psd_2.vtex_c";

struct World {
    _temp: tempfile::TempDir,
    root: PathBuf,
    place: Place,
    catalog: Catalog,
    /// The sheets built, per builder call.
    calls: RefCell<Vec<Vec<String>>>,
}

fn picture(id: &str) -> Picture {
    Picture { id: id.into(), label_en: "A".into(), label_zh: "甲".into(), rect: [0, 0, 8, 8], turn: 0, mirror: false, places: vec![], notes: vec![] }
}
fn sheet(texture: &str, name: &str, crc: u32) -> Sheet {
    Sheet {
        texture: texture.into(),
        material: format!("materials/test/{name}.vmat"),
        group: "match_map".into(),
        width: 64,
        height: 64,
        crc32: format!("{crc:08x}"),
        other_crc32: vec![],
        companions: vec![],
        pictures: vec![picture(&format!("{name}/1")), picture(&format!("{name}/2"))],
    }
}
/// The game's package with both sheets (`a` as the bytes of sheet A).
fn write_game(root: &Path, a: &[u8]) -> PathBuf {
    let tree = root.join("game-tree");
    safety::atomic_write(&tree.join(A), a).unwrap();
    safety::atomic_write(&tree.join(B), b"the game's sheet B").unwrap();
    let pak = root.join("deadlock/game/citadel/pak01_dir.vpk");
    fs::create_dir_all(pak.parent().unwrap()).unwrap();
    let spare = pak.with_file_name("pak42_dir.vpk");
    let _ = fs::remove_file(&spare);
    write_vpk(&tree, &[A.to_owned(), B.to_owned()], &spare, None, 2, &mut || Ok(())).unwrap();
    let _ = fs::remove_file(&pak);
    fs::rename(&spare, &pak).unwrap();
    pak
}
fn world() -> World {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().to_owned();
    let pak = write_game(&root, b"the game's sheet A");
    let addons = root.join("deadlock/game/citadel/addons");
    fs::create_dir_all(&addons).unwrap();
    let vpk = Vpk::open(&pak).unwrap();
    let crc = |t: &str| vpk.entries[t].crc;
    let catalog = Catalog { version: 1, sheets: vec![sheet(A, "sheet_a", crc(A)), sheet(B, "sheet_b", crc(B))] };
    drop(vpk);
    World { place: Place { state: root.join("state"), addons, archive: pak }, root, _temp: temp, catalog, calls: RefCell::new(vec![]) }
}
impl World {
    /// The stand-in engine: one file per sheet naming its pictures, contents and fits, in painted order.
    fn build(&self, requests: &[PictureRequest]) -> deadlock_core::Result<MapBuild> {
        let mut out = MapBuild::default();
        let mut built = vec![];
        for sheet in &self.catalog.sheets {
            let mine: Vec<&PictureRequest> = requests.iter().filter(|r| sheet.pictures.iter().any(|p| p.id == r.id)).collect();
            if mine.is_empty() {
                continue;
            }
            let mut bytes = format!("painted {}", sheet.texture);
            for r in &mine {
                bytes.push_str(&format!(" | {} {:?} {}", r.id, r.fit, String::from_utf8_lossy(&fs::read(&r.picture).unwrap())));
            }
            out.sheets.push(SheetOutput {
                texture: sheet.texture.clone(),
                pictures: mine.iter().map(|r| r.id.clone()).collect(),
                compressed: true,
                note: None,
                bytes: bytes.len(),
                game_bytes: 18,
                seconds: 0.0,
            });
            out.files.push((sheet.texture.clone(), bytes.into_bytes()));
            built.push(sheet.texture.clone());
        }
        self.calls.borrow_mut().push(built);
        Ok(out)
    }
    fn with<T>(&self, work: impl FnOnce(&mut Painter<'_>) -> T) -> T {
        let game = GameSheets::read(&self.place.archive, &self.catalog);
        let mut build = |requests: &[PictureRequest]| self.build(requests);
        let mut painter = Painter { catalog: &self.catalog, game: &game, build: &mut build, compiler: true };
        work(&mut painter)
    }
    fn apply(&self, project: &Project, again: &[&str]) -> (Option<String>, maps::Painted) {
        let again: Vec<String> = again.iter().map(|s| s.to_string()).collect();
        self.with(|p| maps::apply_project(&self.place, project, None, &again, p, &CancellationToken::new()))
    }
    fn file(&self) -> Option<PathBuf> {
        let found = map_package::look(&self.place.addons, &Default::default()).unwrap();
        found.own.into_iter().next()
    }
    fn sheet(&self, texture: &str) -> Option<String> {
        let file = self.file()?;
        let vpk = Vpk::open(&file).unwrap();
        vpk.read(texture).ok().map(|b| String::from_utf8(b).unwrap())
    }
    fn picture(&self, name: &str, text: &str) -> String {
        let path = self.root.join("pictures").join(name);
        safety::atomic_write(&path, text.as_bytes()).unwrap();
        path.display().to_string()
    }
    fn check(&self) -> maps::MapCheck {
        let game = GameSheets::read(&self.place.archive, &self.catalog);
        maps::check(&self.place, &|_, _| true, &self.catalog, &game)
    }
    fn calls(&self) -> Vec<Vec<String>> {
        std::mem::take(&mut *self.calls.borrow_mut())
    }
}
fn project(name: &str, rows: &[(&str, &str, &str)]) -> Project {
    let mut project = Project::default();
    project.name = name.into();
    project.customization.enabled = Some(true);
    project.customization.map_textures = Some(rows.iter().map(|(picture, source, fit)| MapTextureRow { picture: (*picture).into(), source: Some((*source).into()), fit: (*fit).into(), enabled: true }).collect());
    project
}

#[test]
fn apply_writes_one_file_and_an_unchanged_sheet_is_carried_over_without_a_build() {
    let w = world();
    let red = w.picture("red.png", "red");
    let blue = w.picture("blue.png", "blue");
    let first = project("First sample", &[("sheet_a/1", &red, "fill"), ("sheet_b/2", &blue, "fit")]);
    let (line, painted) = w.apply(&first, &[]);
    let line = line.unwrap();
    assert!(line.contains("pak99_dir.vpk") && line.contains("2 map pictures on 2 sheets") && line.contains("First sample"), "{line}");
    assert_eq!(painted.built, [A, B]);
    assert_eq!(w.calls(), [vec![A.to_owned(), B.to_owned()]], "one build for both sheets");
    assert_eq!(w.sheet(A).unwrap(), "painted materials/test/sheet_a_color_psd_1.vtex_c | sheet_a/1 Fill red");
    assert_eq!(w.check().state, maps::CheckState::InLine);
    // The pictures are kept by content in the state folder.
    let store = w.place.state.join(maps::STORE);
    assert_eq!(fs::read_dir(&store).unwrap().count(), 2);

    // The same project again (every install applies): nothing is built, the bytes stay.
    let before = fs::read(w.file().unwrap()).unwrap();
    let (_, painted) = w.apply(&first, &[]);
    assert_eq!((painted.carried.clone(), painted.built.clone()), (vec![A.to_owned(), B.to_owned()], vec![]));
    assert!(w.calls().is_empty(), "no build when no sheet changed");
    assert_eq!(fs::read(w.file().unwrap()).unwrap(), before);

    // One picture changed: only its sheet is built again.
    fs::write(&red, "darker red").unwrap();
    let (_, painted) = w.apply(&first, &[]);
    assert_eq!((painted.built.clone(), painted.carried.clone()), (vec![A.to_owned()], vec![B.to_owned()]));
    assert_eq!(w.calls(), [vec![A.to_owned()]]);
    assert!(w.sheet(A).unwrap().ends_with("darker red"));
    assert_eq!(fs::read_dir(&store).unwrap().count(), 2, "the older picture is pruned");

    // Without a picture compiler now, a compressed sheet is still carried over.
    let game = GameSheets::read(&w.place.archive, &w.catalog);
    let mut build = |requests: &[PictureRequest]| w.build(requests);
    let mut painter = Painter { catalog: &w.catalog, game: &game, build: &mut build, compiler: false };
    let (_, painted) = maps::apply_project(&w.place, &first, None, &[], &mut painter, &CancellationToken::new());
    assert_eq!(painted.carried, [A, B]);
}

/// The game's package held by another program: which sheets the game changed is not known, so the
/// check does not name them all as changed, and a write leaves the file as it is instead of taking
/// the pictures out of it.
#[cfg(windows)]
#[test]
fn a_package_that_cannot_be_opened_is_not_a_game_with_other_sheets() {
    use std::os::windows::fs::OpenOptionsExt;
    let w = world();
    let red = w.picture("red.png", "red");
    let blue = w.picture("blue.png", "blue");
    w.apply(&project("First sample", &[("sheet_a/1", &red, "fill")]), &[]);
    let written = fs::read(w.file().unwrap()).unwrap();
    let held = fs::OpenOptions::new().read(true).share_mode(0).open(&w.place.archive).unwrap();
    let unread = deadlock_components::unread::UNREAD;
    let found = w.check();
    assert_eq!(found.state, maps::CheckState::Unknown, "{found:?}");
    assert!(found.reasons.is_empty() && found.doubt.as_deref().is_some_and(|d| d.contains(unread)), "{found:?}");
    let second = project("Second sample", &[("sheet_b/1", &blue, "fill")]);
    let (line, _) = w.apply(&second, &[]);
    let line = line.unwrap();
    assert!(line.contains(maps::NOT_APPLIED) && line.contains(unread), "{line}");
    assert_eq!(fs::read(w.file().unwrap()).unwrap(), written);
    drop(held);
    w.with(|p| maps::rewrite(&w.place, p, &CancellationToken::new()));
    assert_eq!(w.check().state, maps::CheckState::InLine);
    assert!(w.sheet(A).is_some() && w.sheet(B).is_some(), "both projects are painted once the package opens");
}

#[test]
fn the_later_applied_project_is_painted_and_the_same_change_of_two_projects_is_one_row() {
    let w = world();
    let red = w.picture("red.png", "red");
    let green = w.picture("green.png", "green");
    let first = project("First sample", &[("sheet_a/1", &red, "fill")]);
    let second = project("Second sample", &[("sheet_a/1", &green, "fill")]);
    w.apply(&first, &[]);
    w.apply(&second, &[]);
    assert!(w.sheet(A).unwrap().ends_with("green"));
    let rows = w.check().rows;
    let shown: Vec<_> = rows.iter().map(|r| (r.projects[0].name.as_str(), r.shows, r.shown_by.as_deref())).collect();
    assert_eq!(shown, [("Second sample", true, None), ("First sample", false, Some("Second sample"))]);

    // A copy of the first project with the same picture: one row naming both.
    let mut copy = project("Copied sample", &[("sheet_a/1", &red, "fill")]);
    copy.customization.map_textures.as_mut().unwrap()[0].source = Some(w.picture("red-copy.png", "red"));
    w.apply(&copy, &[]);
    let rows = w.check().rows;
    assert_eq!(rows.len(), 2, "{rows:?}");
    let red_row = rows.iter().find(|r| r.shows).unwrap();
    assert_eq!(red_row.projects.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Copied sample", "First sample"]);
    assert!(w.sheet(A).unwrap().ends_with("red"), "the copy was applied later");

    // Take back that row: both projects' change leaves; the second shows again.
    let ids: Vec<(String, bool)> = red_row.projects.iter().map(|p| (p.project.clone(), true)).collect();
    w.with(|p| maps::take_back(&w.place, &ids, "sheet_a/1", p, &CancellationToken::new())).unwrap();
    assert!(w.sheet(A).unwrap().ends_with("green"));
    assert_eq!(w.check().rows.len(), 1);
    // A taken-back row stays out over its project's next apply, and comes back when applied again.
    w.apply(&copy, &[]);
    assert!(w.sheet(A).unwrap().ends_with("green"));
    let record = maps::load(&w.place).unwrap();
    let state = maps::project_state(&record, &copy);
    assert_eq!((state.taken_back.clone(), state.not_applied), (vec!["sheet_a/1".to_owned()], 0));
    w.apply(&copy, &["sheet_a/1"]);
    assert!(w.sheet(A).unwrap().ends_with("red"));
    // A changed row is a new change: it is applied.
    w.with(|p| maps::take_back(&w.place, &[(copy.id.clone(), true)], "sheet_a/1", p, &CancellationToken::new())).unwrap();
    copy.customization.map_textures.as_mut().unwrap()[0].fit = "stretch".into();
    w.apply(&copy, &[]);
    assert!(w.sheet(A).unwrap().contains("sheet_a/1 Stretch red"));
}

#[test]
fn a_sheet_the_game_changed_is_found_by_the_check_and_taken_out_by_the_fix() {
    let w = world();
    let red = w.picture("red.png", "red");
    let blue = w.picture("blue.png", "blue");
    let first = project("First sample", &[("sheet_a/1", &red, "fill"), ("sheet_b/1", &blue, "fill")]);
    w.apply(&first, &[]);
    w.calls();
    // The game updates sheet A (another CRC32 in its package).
    write_game(&w.root, b"the game's NEW sheet A");
    let found = w.check();
    assert_eq!(found.state, maps::CheckState::OutOfLine);
    assert_eq!(found.reasons, [Reason::GameUpdated { sheets: vec![A.to_owned()] }]);
    let locked: Vec<_> = found.rows.iter().map(|r| (r.picture.as_str(), r.locked.as_deref())).collect();
    assert_eq!(locked, [("sheet_a/1", Some(SHEET_CHANGED)), ("sheet_b/1", None)]);
    // The check never wrote.
    assert!(w.sheet(A).is_some());
    // The fix: sheet A leaves the file, sheet B is carried over, nothing is built.
    let (line, painted) = w.with(|p| maps::rewrite(&w.place, p, &CancellationToken::new()));
    assert!(w.calls().is_empty());
    assert_eq!(painted.carried, [B]);
    assert_eq!(painted.skipped, [("sheet_a/1".to_owned(), SHEET_CHANGED.to_owned())]);
    assert!(line.unwrap().contains(SHEET_CHANGED));
    assert!(w.sheet(A).is_none() && w.sheet(B).is_some());
    let after = w.check();
    assert_eq!(after.state, maps::CheckState::InLine, "{after:?}");
    assert_eq!(after.rows[0].locked.as_deref(), Some(SHEET_CHANGED), "its row shows locked");
    // When the only sheet leaves, the file goes.
    let only_a = project("First sample", &[("sheet_a/1", &red, "fill")]);
    let mut again = only_a.clone();
    again.id = first.id.clone();
    w.apply(&again, &[]);
    assert!(w.file().is_none());
}

/// The game puts other pictures on a sheet for a season, and the list knows both: the file is made
/// again on the sheet the game has now, and nothing is left out.
#[test]
fn a_sheet_with_the_pictures_of_a_season_is_painted_again() {
    let mut w = world();
    let red = w.picture("red.png", "red");
    w.apply(&project("First sample", &[("sheet_a/1", &red, "fill")]), &[]);
    w.calls();
    let usual = w.catalog.sheets[0].crc32.clone();
    write_game(&w.root, b"sheet A in winter");
    w.catalog.sheets[0].crc32 = format!("{:08x}", Vpk::open(&w.place.archive).unwrap().entries[A].crc);
    w.catalog.sheets[0].other_crc32 = vec![usual];
    for season in [&b"sheet A in winter"[..], b"the game's sheet A"] {
        write_game(&w.root, season);
        let found = w.check();
        assert_eq!(found.reasons, [Reason::SheetsReady { sheets: vec![A.to_owned()] }]);
        assert_eq!(found.rows[0].locked, None, "its pictures can still be painted");
        let (_, painted) = w.with(|p| maps::rewrite(&w.place, p, &CancellationToken::new()));
        assert_eq!(painted.skipped, []);
        assert_eq!(w.calls(), [[A]]);
        assert!(w.sheet(A).is_some());
        assert_eq!(w.check().state, maps::CheckState::InLine);
    }
}

/// A picture that was left out because the list did not know the game's sheet is not in the file.
/// Once the sheet is known, the check says so, until the changes are applied.
#[test]
fn a_picture_left_out_with_its_sheet_is_told_once_the_sheet_is_known() {
    let mut w = world();
    let red = w.picture("red.png", "red");
    let blue = w.picture("blue.png", "blue");
    let first = project("First sample", &[("sheet_a/1", &red, "fill"), ("sheet_b/1", &blue, "fill")]);
    w.apply(&first, &[]);
    write_game(&w.root, b"the game's NEW sheet A");
    w.with(|p| maps::rewrite(&w.place, p, &CancellationToken::new()));
    assert!(w.sheet(A).is_none());
    assert_eq!(w.check().state, maps::CheckState::InLine, "nothing to do while the sheet is not known");
    w.catalog.sheets[0].crc32 = format!("{:08x}", Vpk::open(&w.place.archive).unwrap().entries[A].crc);
    let found = w.check();
    assert_eq!(found.state, maps::CheckState::OutOfLine, "{found:?}");
    assert_eq!(found.reasons, [Reason::SheetsReady { sheets: vec![A.to_owned()] }]);
    w.with(|p| maps::rewrite(&w.place, p, &CancellationToken::new()));
    assert!(w.sheet(A).is_some());
    assert_eq!(w.check().state, maps::CheckState::InLine);
    // A picture that is no longer stored cannot be painted by a new write: nothing is asked for.
    write_game(&w.root, b"another sheet A");
    w.with(|p| maps::rewrite(&w.place, p, &CancellationToken::new()));
    let red_file = w.place.state.join(maps::STORE);
    for entry in fs::read_dir(red_file).unwrap().map(|e| e.unwrap().path()) {
        if fs::read(&entry).unwrap() == b"red" {
            fs::remove_file(entry).unwrap();
        }
    }
    w.catalog.sheets[0].crc32 = format!("{:08x}", Vpk::open(&w.place.archive).unwrap().entries[A].crc);
    assert_eq!(w.check().state, maps::CheckState::InLine);
}

#[test]
fn reset_takes_every_change_back_and_keeps_them_out() {
    let w = world();
    let red = w.picture("red.png", "red");
    let first = project("First sample", &[("sheet_a/1", &red, "fill"), ("sheet_a/2", &red, "fit")]);
    let second = project("Second sample", &[("sheet_b/1", &red, "fill")]);
    w.apply(&first, &[]);
    w.apply(&second, &[]);
    let record = maps::load(&w.place).unwrap();
    assert_eq!(maps::counts(&record), maps::Counts { pictures: 3, projects: 2 });
    let (done, line) = w.with(|p| maps::reset(&w.place, p, &CancellationToken::new())).unwrap();
    assert_eq!(done, maps::Counts { pictures: 3, projects: 2 });
    assert!(line.unwrap().contains("removed"));
    assert!(w.file().is_none());
    assert_eq!(fs::read_dir(w.place.state.join(maps::STORE)).unwrap().count(), 0, "no row names a stored picture");
    // The next apply keeps them out; the rows say taken back.
    w.apply(&first, &[]);
    assert!(w.file().is_none());
    let record = maps::load(&w.place).unwrap();
    assert_eq!(maps::project_state(&record, &first).taken_back.len(), 2);
    assert_eq!(w.check().state, maps::CheckState::None);
}

#[test]
fn a_stored_picture_that_is_gone_is_left_out_with_its_reason() {
    let w = world();
    let red = w.picture("red.png", "red");
    let blue = w.picture("blue.png", "blue");
    let first = project("First sample", &[("sheet_a/1", &red, "fill")]);
    let second = project("Second sample", &[("sheet_a/2", &blue, "fill")]);
    w.apply(&first, &[]);
    for entry in fs::read_dir(w.place.state.join(maps::STORE)).unwrap() {
        fs::remove_file(entry.unwrap().path()).unwrap();
    }
    let (line, painted) = w.apply(&second, &[]);
    assert_eq!(painted.skipped, [("sheet_a/1".to_owned(), maps::PICTURE_NOT_KEPT.to_owned())]);
    assert!(line.unwrap().contains(maps::PICTURE_NOT_KEPT));
    assert!(w.sheet(A).unwrap().ends_with("blue") && !w.sheet(A).unwrap().contains("red"));
}

#[test]
fn the_pack_holds_the_sheets_without_the_marker_and_never_goes_into_addons() {
    let w = world();
    let out = w.root.join("out/pak40_dir.vpk");
    let empty = maps::make_pack(&w.place, &out, &CancellationToken::new()).unwrap_err().to_string();
    assert!(empty.contains(map_package::PACK_EMPTY), "{empty}");
    let red = w.picture("red.png", "red");
    w.apply(&project("First sample", &[("sheet_a/1", &red, "fill")]), &[]);
    let pack = maps::make_pack(&w.place, &out, &CancellationToken::new()).unwrap();
    assert_eq!(Vpk::open(&pack.path).unwrap().entries.keys().cloned().collect::<Vec<_>>(), [A]);
    assert!(!map_package::holds_own_map(&pack.path));
    for (dest, message) in [(w.place.addons.join("pak40_dir.vpk"), map_package::PACK_IN_ADDONS), (w.root.join("out/my pack.vpk"), map_package::PACK_NAME), (w.root.join("out/pak100_dir.vpk"), map_package::PACK_NAME)] {
        let refused = maps::make_pack(&w.place, &dest, &CancellationToken::new()).unwrap_err().to_string();
        assert!(refused.contains(message), "{refused}");
    }
}

#[test]
fn another_makers_file_with_the_same_sheet_is_named_and_the_file_goes_below_it() {
    let w = world();
    let tree = w.root.join("other-maker");
    safety::atomic_write(&tree.join(A), b"their sheet").unwrap();
    write_vpk(&tree, &[A.to_owned()], &w.place.addons.join("pak50_dir.vpk"), None, 2, &mut || Ok(())).unwrap();
    let red = w.picture("red.png", "red");
    let (line, _) = w.apply(&project("First sample", &[("sheet_a/1", &red, "fill")]), &[]);
    assert_eq!(w.file().unwrap().file_name().unwrap(), "pak49_dir.vpk");
    let line = line.unwrap();
    assert!(line.contains(&format!("{} pak50_dir.vpk", maps::HOLDERS)), "{line}");
    let found = w.check();
    assert_eq!(found.holders.iter().map(|h| h.file.as_str()).collect::<Vec<_>>(), ["pak50_dir.vpk"]);
    assert_eq!(Vpk::open(w.place.addons.join("pak50_dir.vpk")).unwrap().read(A).unwrap(), b"their sheet", "never touched");
}

#[test]
fn a_picture_left_out_of_this_version_is_never_painted_and_its_row_says_why() {
    let mut w = world();
    w.catalog.sheets[1].pictures[1].notes = vec![deadlock_components::map_pictures::UNVERIFIED_NOTE.into()];
    let red = w.picture("red.png", "red");
    let (_, painted) = w.apply(&project("First sample", &[("sheet_a/1", &red, "fill"), ("sheet_b/2", &red, "fill")]), &[]);
    let reason = deadlock_components::map_pictures::NOT_IN_THIS_VERSION;
    assert_eq!(painted.skipped, [("sheet_b/2".to_owned(), reason.to_owned())]);
    assert_eq!(w.calls(), [vec![A.to_owned()]]);
    assert!(w.sheet(B).is_none());
    let found = w.check();
    assert_eq!(found.state, maps::CheckState::InLine, "{found:?}");
    assert_eq!(found.rows.iter().map(|r| r.locked.as_deref()).collect::<Vec<_>>(), [None, Some(reason)]);
}

#[test]
fn a_record_that_cannot_be_read_changes_nothing() {
    let w = world();
    let red = w.picture("red.png", "red");
    let first = project("First sample", &[("sheet_a/1", &red, "fill")]);
    w.apply(&first, &[]);
    let before = fs::read(w.file().unwrap()).unwrap();
    fs::write(w.place.state.join(maps::VALUES_FILE), "{ not json").unwrap();
    let (line, _) = w.apply(&first, &[]);
    assert!(line.unwrap().contains(maps::RECORD_UNREADABLE));
    assert_eq!(fs::read(w.file().unwrap()).unwrap(), before);
    assert_eq!(w.check().state, maps::CheckState::Unknown);
}
