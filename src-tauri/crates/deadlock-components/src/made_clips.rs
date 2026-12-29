//! Clips made from an animation (`ResourceReplacement.made`): the one place
//! that turns a row into the clip's bytes, used by the build (`motion::stage`),
//! the Motion page's preview and report, and the tests. No
//! Blender: the packet was made on the Motion page
//! (`deadlock_preparation::clip_making`); a missing or stale one stops with
//! `clip_making::NOT_MADE`.
use crate::{fail, motion, read, sha, CancellationToken, Result};
use deadlock_preparation::clip_decode::{Clip, Skeleton};
use deadlock_preparation::clip_making::{self as making, Made, MadeReport, Switches, SWITCHES};
use deadlock_project::customization::ResourceReplacement;
use deadlock_project::made_clip::{Blink, MadeClip};
use deadlock_vpk::Vpk;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The install check's refusal when a made clip's row differs from the build.
pub const CHANGED_SINCE_BUILD: &str = "A clip made from an animation changed since this build. Rebuild before installing.";

/// Where a build finds packets and the prepared model's fit.
#[derive(Debug, Clone)]
pub struct MadeInputs {
    /// The project's workspace folder.
    pub project_root: PathBuf,
    /// The prepared model's fit, or why there is none (`clip_making::fit_path`).
    pub fit: std::result::Result<PathBuf, String>,
    /// The project's blink for every clip made from an animation
    /// (`project_blink`; None: no blink, the clips as before).
    pub blink: Option<Blink>,
    /// The hero's jaw put at its reference pose where the action leaves it to
    /// the game's clip (`project_jaw_at_rest`).
    pub jaw_at_rest: bool,
}
impl MadeInputs {
    pub fn for_project(project_root: PathBuf, project: &deadlock_project::Project) -> Self {
        Self { project_root, fit: making::fit_path(project).map_err(|e| e.to_string()), blink: project_blink(&crate::face_clips::played_options(project)), jaw_at_rest: project_jaw_at_rest(project) }
    }
}

/// Whether the build puts the hero's jaw at its reference pose (`face_clips::chosen`'s `jaw_at_rest`).
pub fn project_jaw_at_rest(project: &deadlock_project::Project) -> bool {
    crate::face_clips::chosen(project).ok().flatten().is_some_and(|m| m.jaw_at_rest)
}

/// The preparation choice that blinks every clip made from an animation
/// (Prepare model → Fit & review → Face in the game; absent: off).
pub const BLINK_CHOICE: &str = "face_blink";
/// The project's blink (None when absent, off or not a blink). A blink made
/// from the model's shape key without a saved angle closes by
/// `SHAPE_BLINK_DEGREES`, the angle its lid weights are made for.
pub fn project_blink(options: &deadlock_project::PreparationOptions) -> Option<Blink> {
    let value = options.values.get(BLINK_CHOICE).filter(|v| !v.is_null())?;
    let mut blink: Blink = serde_json::from_value(value.clone()).ok()?;
    if value.get("closed_degrees").is_none() && shape_blink(options) {
        blink.closed_degrees = deadlock_project::made_clip::SHAPE_BLINK_DEGREES;
    }
    Some(blink)
}
/// The blink is made from the model's shape key (as `made_lids.chosen`).
fn shape_blink(options: &deadlock_project::PreparationOptions) -> bool {
    let values = &options.values;
    let lid_left_out = |side: &str| values.get("face_bones").and_then(|b| b.get(side)).and_then(|v| v.as_str()) == Some("");
    values.get("face_follows_hero").and_then(|v| v.as_bool()) == Some(true)
        && values.get(BLINK_CHOICE).is_some_and(|v| v.is_object())
        && values.get("face_blink_shape").and_then(|v| v.as_str()).is_some_and(|name| !name.is_empty())
        && !lid_left_out("lid_L")
        && !lid_left_out("lid_R")
}
/// The row's choices as the clip is made: its own blink, else the project's.
pub fn effective(made: &MadeClip, blink: Option<Blink>) -> MadeClip {
    MadeClip { blink: made.blink.or(blink), ..made.clone() }
}
/// `effective` with the jaw at rest when the project puts it there.
pub fn effective_with(made: &MadeClip, blink: Option<Blink>, jaw_at_rest: bool) -> MadeClip {
    MadeClip { jaw_at_rest: made.jaw_at_rest || jaw_at_rest, ..effective(made, blink) }
}

/// What a receipt keeps about a made clip (absent for every other row).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MadeEntry {
    pub made: MadeClip,
    pub switches: Switches,
    pub packet_sha256: String,
    pub fit_sha256: String,
    /// A clip played once or in a loop on a menu screen (`MadeClip::way`):
    /// the frame count and seconds it was written with, the action's own
    /// (the install check makes the game's clip as long, `compared_clip`).
    /// Absent for every other made clip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<(usize, f64)>,
}

/// One made clip: its bytes (checked with `validate_clip`), the game's
/// clip, the packet's stamp, the report and, for a way that plays the whole
/// action, its `MadeEntry::shape`.
pub struct Authored {
    /// The row's choices as made (`effective`).
    pub made: MadeClip,
    pub bytes: Vec<u8>,
    pub original: Vec<u8>,
    pub stamp: Made,
    pub report: MadeReport,
    pub shape: Option<(usize, f64)>,
}

/// A made clip may play on a menu screen as its row's `way` says (the whole
/// action at its own speed once or in a loop, or one moment held, where the
/// game's menu graph allows that way: `hero_clips::way_refusal_at`). On in
/// the app. Off, a row with a way is refused (`WAYS_OFF`); rows without one
/// are made as before either way.
pub const MENU_WAYS: bool = true;
pub const WAYS_OFF: &str = "This version of the app cannot yet play a clip made from an animation in a loop, once, or held at one moment. Remove that choice from the clip where it is listed: on the Motion page, or on the Select screen page for an animation of a menu screen.";
/// The start of the refusal of a way where the game plays the clip (the
/// reason follows).
pub const WAY_NOT_HERE: &str = "This way of playing a clip made from an animation does not suit where the game plays this clip:";
pub const HOLD_PAST_END: &str = "The moment to hold is past the end of the animation the clip is made from. Choose a moment within its length.";

/// What the Motion page may offer for a clip made onto this hero's clip
/// `target`: its places and the ways they allow (`hero_clips::way_refusal_at`),
/// never a turn; nothing while `ways` (the app's `MENU_WAYS`) is off.
pub fn menu_offer(archive: &Vpk, target_model: &str, target: &str, ways: bool, cancel: &CancellationToken) -> Result<crate::hero_clips::MenuOffer> {
    if !ways {
        return Ok(crate::hero_clips::MenuOffer::default());
    }
    use deadlock_project::taken_clip::TakenWay;
    let places = crate::hero_clips::menu_places(archive, target_model, target, cancel)?;
    let hover_loop = crate::hero_clips::taken_switches().hover_loop;
    let ways: Vec<TakenWay> = [TakenWay::Loop, TakenWay::Once, TakenWay::Hold].into_iter().filter(|&way| crate::hero_clips::way_refusal_at(&places, way, hover_loop).is_none()).collect();
    Ok(if ways.is_empty() { crate::hero_clips::MenuOffer::default() } else { crate::hero_clips::MenuOffer { places, ways, ..Default::default() } })
}

/// The reason a way does not suit the clip's places (`hero_clips::way_refusal_at`).
fn way_reason(reason: &str) -> &'static str {
    use crate::hero_clips as h;
    match reason {
        r if r == h::WAY_LOOP_HELD => "on the hero selection screen the game plays it once and keeps its last pose, so it cannot loop there. Choose to play it once.",
        r if r == h::WAY_LOOP_PICKED => "at the moment the hero is picked on the hero selection screen the app cannot make it repeat. Choose to play it once.",
        r if r == h::WAY_ONCE_LOOPING => "in the shop during a match the game repeats it, so it cannot play once and stop there. Choose to play it in a loop.",
        r if r == h::WAY_HOLD_NOT_OFFERED => "holding one moment is offered only while the hero is hovered on the hero selection screen. Choose another way.",
        r if r == h::WAY_NO_SHARED => "it plays in the shop, where the game repeats it, and on the hero selection screen, where the game plays it once, so no way suits every place. It keeps the game's length.",
        _ => "only the hero selection screen and the shop during a match play a clip to its end, so this clip keeps the game's length.",
    }
}

/// The clip's own skeleton from the game archive.
pub fn clip_skeleton(archive: &Vpk, original: &[u8]) -> Result<Skeleton> {
    let clip = Clip::decode(original).map_err(fail)?;
    let id = if clip.skeleton.ends_with("_c") { clip.skeleton.clone() } else { format!("{}_c", clip.skeleton) };
    Skeleton::decode(&read(archive, &id)?).map_err(fail)
}

/// Why the game's clip `target` cannot be made from an animation, or None.
pub fn refusal(archive: &Vpk, target: &str) -> Result<Option<&'static str>> {
    making::refusal(&read(archive, &crate::compiled(target)?)?).map_err(fail)
}

/// Why the build refuses the saved choices of a clip made onto `target`, whatever it is made from: how it plays where the
/// game plays this clip, or the height of its pose. None where nothing speaks against them. `lists` keeps the hero's
/// clips between several questions; they are read only for a row with a way.
pub fn choice_refusal(archive: &Vpk, target_model: &str, target: &str, made: &MadeClip, lists: &crate::hero_clips::Lists, cancel: &CancellationToken) -> Result<Option<String>> {
    let places = if made.way.is_some() { lists.menu_places(archive, target_model, target, cancel)? } else { vec![] };
    Ok(choice_refusal_at(&places, target, SWITCHES, made))
}
/// `choice_refusal` where the clip's `places` are known.
fn choice_refusal_at(places: &[motion::MenuPlace], target: &str, switches: Switches, made: &MadeClip) -> Option<String> {
    let Some(way) = made.way else { return placement(target, switches, made).err().map(str::to_owned) };
    if let Some(reason) = crate::hero_clips::way_refusal_at(places, way, crate::hero_clips::taken_switches().hover_loop) {
        return Some(format!("{WAY_NOT_HERE} {}", way_reason(reason)));
    }
    (has_height(made) && !places.contains(&motion::MenuPlace::Hover)).then(|| HEIGHT_NOT_HELD.to_owned())
}

/// The clip `target` made from `row` (which must carry `made`) with `SWITCHES`.
/// `target_model`: the hero's model, whose menu graph says where a `way` may play.
pub fn author_row(archive: &Vpk, target_model: &str, target: &str, row: &ResourceReplacement, inputs: &MadeInputs, cancel: &CancellationToken) -> Result<Authored> {
    author_opened(archive, target_model, target, row, inputs, SWITCHES, MENU_WAYS, cancel)
}

/// `author_row` with other switches (tests and comparisons only), without the
/// hero's model: a row with a way finds no menu screen and is refused.
pub fn author_with(archive: &Vpk, target: &str, row: &ResourceReplacement, inputs: &MadeInputs, switches: Switches, cancel: &CancellationToken) -> Result<Authored> {
    author_opened(archive, "", target, row, inputs, switches, MENU_WAYS, cancel)
}

/// `author_row` with other switches and `ways` in place of `MENU_WAYS`.
#[allow(clippy::too_many_arguments)]
pub fn author_opened(archive: &Vpk, target_model: &str, target: &str, row: &ResourceReplacement, inputs: &MadeInputs, switches: Switches, ways: bool, cancel: &CancellationToken) -> Result<Authored> {
    let places = match row.made.as_ref().and_then(|m| m.way) {
        None => vec![],
        Some(_) if !ways => return Err(fail(WAYS_OFF)),
        Some(_) => crate::hero_clips::menu_places(archive, target_model, target, cancel)?,
    };
    author_in(archive, target, row, inputs, switches, &places, cancel)
}

/// The making itself. `places`: where the game plays the clip (its menu
/// graph's states; none off the menu screens). A row with a way plays as it
/// says where the places allow it, whatever `MENU_WAYS` says: once or in a
/// loop over the game's clip made as long as the action (at the game's frame
/// rate), one moment over the game's last frame in every frame; where the
/// hero is hovered it stands like a held pose (not turned), elsewhere on the
/// floor; a helper bone on a still template follows the nearest changed bone.
pub fn author_in(archive: &Vpk, target: &str, row: &ResourceReplacement, inputs: &MadeInputs, switches: Switches, places: &[motion::MenuPlace], cancel: &CancellationToken) -> Result<Authored> {
    let made = &effective_with(row.made.as_ref().ok_or_else(|| fail("This row is not made from an animation."))?, inputs.blink, inputs.jaw_at_rest);
    made.validate().map_err(fail)?;
    let source = row.source.as_deref().unwrap_or_default();
    if source.trim().is_empty() {
        return Err(fail(format!("{}: {}", making::NOT_MADE, made.action)));
    }
    let fit = inputs.fit.as_ref().map_err(|e| fail(e))?;
    let original = read(archive, &crate::compiled(target)?)?;
    // Before whether it is made: to make it (again) is no way out for a clip that cannot be made. The same for a row with
    // a way, although its template gets frames of its own: a single pose is refused in every way, as the pages say.
    if let Some(reason) = making::refusal(&original).map_err(fail)? {
        return Err(fail(reason));
    }
    if let Some(reason) = choice_refusal_at(places, target, switches, made) {
        return Err(fail(reason));
    }
    let (stamp, export) = making::load(&inputs.project_root, Path::new(source), fit, made, cancel).map_err(|e| cancel.cancelled_or(fail(e)))?;
    cancel.check()?;
    let skeleton = clip_skeleton(archive, &original)?;
    let (template, shape, place) = match made.way {
        None => (original.clone(), None, placement(target, switches, made).map_err(fail)?),
        Some(way) => {
            if let Some(at) = made.held_at() {
                if at > export.length + 1e-6 {
                    return Err(fail(format!("{HOLD_PAST_END} (at {at:.3} s, the animation has {:.3} s)", export.length)));
                }
            }
            let shape = (way != deadlock_project::taken_clip::TakenWay::Hold).then(|| action_shape(&original, export.length)).transpose()?;
            let template = crate::hero_clips::way_template(&original, way, shape.unwrap_or((2, export.length)))?;
            let held = places.contains(&motion::MenuPlace::Hover);
            let place = making::Placement {
                held_pose: held,
                one_frame: false,
                facing: deadlock_preparation::clip_author::Facing::AsMade,
                held_height: held_height(made),
                held_offset: made.height_offset_inches.unwrap_or(0.),
                hold_at: made.held_at(),
                still_leaders: true,
            };
            (template, shape, place)
        }
    };
    let (bytes, report) = making::author_placed(&template, &skeleton, &export, made, switches, place).map_err(fail)?;
    motion::validate_clip(&template, &bytes, cancel)?;
    Ok(Authored { made: made.clone(), bytes, original, stamp, report, shape })
}

/// The frame count and seconds of a clip as long as the action (`seconds`),
/// at the game's clip's own frame rate (30 a second when it has no length).
fn action_shape(original: &[u8], seconds: f64) -> Result<(usize, f64)> {
    let game = Clip::decode(original).map_err(fail)?;
    let rate = if game.duration > 0. && game.frames.len() > 1 { (game.frames.len() - 1) as f64 / game.duration } else { 30. };
    Ok((((seconds * rate).round() as usize + 1).max(2), seconds))
}

/// The clip the install check compares a staged made clip with: the game's
/// clip `original`, made as long as the receipt's entry says for a way that
/// plays the whole action.
pub fn compared_clip(kept: &MadeEntry, original: &[u8]) -> Result<Vec<u8>> {
    match kept.shape {
        Some((count, seconds)) => deadlock_preparation::clip_encode::retime(original, count, seconds).map_err(fail),
        None => Ok(original.to_vec()),
    }
}

/// Where a clip made onto the game's clip `target` stands: with
/// `Switches::held_menu_pose` on, a held menu clip is placed like a held pose
/// (not turned; the head, or with `MadeClip::pose_height` feet the lowest
/// foot, where the hero's own pose has it, then `height_offset_inches` up);
/// every other clip, and every clip while it is off, by the floor lift as
/// before. A row that sets the height where it would do nothing is refused
/// (`HEIGHT_OFF`, `HEIGHT_NOT_HELD`). A menu pose of a single frame stays
/// refused.
pub fn placement(target: &str, switches: Switches, made: &MadeClip) -> std::result::Result<making::Placement, &'static str> {
    let held_clip = crate::hero_clips::is_held_menu_clip(target);
    if height_offered(target, switches) {
        return Ok(making::Placement {
            held_pose: true,
            facing: deadlock_preparation::clip_author::Facing::AsMade,
            held_height: held_height(made),
            held_offset: made.height_offset_inches.unwrap_or(0.),
            ..Default::default()
        });
    }
    if has_height(made) {
        return Err(if held_clip { HEIGHT_OFF } else { HEIGHT_NOT_HELD });
    }
    Ok(making::Placement::default())
}
/// Whether the Motion page may offer the height of the pose for a clip made
/// onto `target`: only where `placement` places it as a held pose.
pub fn height_offered(target: &str, switches: Switches) -> bool {
    switches.held_menu_pose && crate::hero_clips::is_held_menu_clip(target)
}
/// The row's height rule: the head unless it says the feet.
fn held_height(made: &MadeClip) -> deadlock_preparation::clip_author::HeldHeight {
    match made.pose_height {
        Some(deadlock_project::made_clip::PoseHeight::Feet) => deadlock_preparation::clip_author::HeldHeight::Feet,
        _ => deadlock_preparation::clip_author::HeldHeight::Head,
    }
}
/// Whether the row sets the height of its pose.
fn has_height(made: &MadeClip) -> bool {
    made.pose_height.is_some() || made.height_offset_inches.is_some()
}
pub const HEIGHT_OFF: &str = "This version of the app cannot yet set the height of your pose on a menu screen. Remove the height choice from this clip where it is listed: on the Motion page, or on the Select screen page for an animation of a menu screen.";
pub const HEIGHT_NOT_HELD: &str = "The height of your pose is set only for a pose the hero holds on a menu screen, such as the hero selection screen. This clip is not one, so remove the height choice from it where it is listed: on the Motion page, or on the Select screen page for an animation of a menu screen.";

/// The receipt's record of an authored row (its choices as made).
pub fn entry(authored: &Authored, switches: Switches) -> MadeEntry {
    MadeEntry { made: authored.made.clone(), switches, packet_sha256: authored.stamp.packet_sha256.clone(), fit_sha256: authored.stamp.fit_sha256.clone(), shape: authored.shape }
}

/// Whether the rows' made clips are the ones a receipt's entries were built
/// from (rows matched by target, case-blind). Rows and entries without
/// `made` always agree here. `blink` and `jaw_at_rest` are the project's
/// (`MadeInputs`).
pub fn same_rows(rows: &[ResourceReplacement], entries: &[motion::AnimationEntry], blink: Option<Blink>, jaw_at_rest: bool) -> bool {
    rows.iter().all(|row| {
        let target = deadlock_core::text::casefold(row.target.as_deref().unwrap_or_default());
        let entry = entries.iter().find(|e| deadlock_core::text::casefold(&e.target) == target || deadlock_core::text::casefold(&e.target) == format!("{target}_c"));
        match (&row.made, entry.and_then(|e| e.made.as_ref())) {
            (None, None) => true,
            (Some(made), Some(kept)) => effective_with(made, blink, jaw_at_rest) == kept.made && kept.switches == SWITCHES,
            _ => false,
        }
    })
}

/// A short digest of the bytes (the preview's cache key).
pub fn digest(bytes: &[u8]) -> String {
    sha(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use deadlock_preparation::clip_author::{Facing, HeldHeight};
    use deadlock_preparation::clip_making::Placement;

    #[test]
    fn a_made_clip_stands_like_a_held_pose_on_a_held_menu_clip_only_with_its_switch() {
        let select = "models/heroes_staging/x/menu/ui_hero_select.vnmclip_c";
        let idle = "models/heroes_staging/x/idle.vnmclip_c";
        let plain = MadeClip::new("Wave");
        let off = Switches { held_menu_pose: false, ..SWITCHES };
        assert_eq!(placement(select, off, &plain), Ok(Placement::default()), "off: the floor lift");
        let on = SWITCHES;
        assert!(on.held_menu_pose, "on in the app");
        assert_eq!(placement(select, on, &plain), Ok(Placement { held_pose: true, facing: Facing::AsMade, held_height: HeldHeight::Head, ..Placement::default() }));
        assert!(!placement(select, on, &plain).unwrap().one_frame, "a menu pose of a single frame stays refused");
        assert_eq!(placement(idle, on, &plain), Ok(Placement::default()));
    }

    #[test]
    fn the_height_of_a_made_menu_pose_is_its_rule_and_offset_only_where_it_is_held() {
        use deadlock_project::made_clip::PoseHeight;
        let select = "models/heroes_staging/x/menu/ui_hero_select.vnmclip_c";
        let idle = "models/heroes_staging/x/idle.vnmclip_c";
        let (on, off) = (SWITCHES, Switches { held_menu_pose: false, ..SWITCHES });
        let feet = MadeClip { pose_height: Some(PoseHeight::Feet), height_offset_inches: Some(-4.5), ..MadeClip::new("Wave") };
        assert_eq!(placement(select, on, &feet), Ok(Placement { held_pose: true, facing: Facing::AsMade, held_height: HeldHeight::Feet, held_offset: -4.5, ..Placement::default() }));
        let head = MadeClip { pose_height: Some(PoseHeight::Head), ..MadeClip::new("Wave") };
        assert_eq!(placement(select, on, &head), placement(select, on, &MadeClip::new("Wave")), "the head is the default");
        // Refused where it would do nothing: with the switch off, or on a clip that is not held.
        assert_eq!(placement(select, off, &feet), Err(HEIGHT_OFF));
        assert_eq!(placement(select, off, &head), Err(HEIGHT_OFF));
        assert_eq!(placement(idle, on, &feet), Err(HEIGHT_NOT_HELD));
        // The page offers the height only where it would be built.
        assert!(height_offered(select, on) && !height_offered(select, off) && !height_offered(idle, on));
    }
}
