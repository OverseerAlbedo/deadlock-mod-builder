//! Refusals of one row of the extras name it: "Sound sounds/x.vsnd_c: This game asset changed …",
//! the row's kind and the game's file as the pages list it. The app's error titles are translated
//! without the name (`split`; the pages' `errorTitles.ts` knows the same form).
use crate::CoreError;
use deadlock_core::text::casefold;
use deadlock_project::customization::ResourceReplacement;
use std::path::Path;

pub const ICON: &str = "Icon";
pub const ITEM_ICON: &str = "Item icon";
pub const ANIMATION: &str = "Animation";
pub const EFFECT: &str = "Effect";
pub const SOUND: &str = "Sound";
pub const OBJECT: &str = "Object";
/// An icon row that is changed on the Select screen page (`icons::of_select_screen`).
pub const ROSTER: &str = "Roster picture";
pub const ABILITY: &str = "Ability picture";
pub const KINDS: [&str; 8] = [ICON, ITEM_ICON, ANIMATION, EFFECT, SOUND, OBJECT, ROSTER, ABILITY];

/// `error` with the row it is about in front of it. An error that names the game's file already, a
/// cancel and the system's words about one of the game's packages stay as they are.
pub(crate) fn of_row(kind: &str, name: &str, error: CoreError) -> CoreError {
    match error {
        CoreError::Integrity(text) if !crate::unread::is_file_text(&text) && !casefold(&text).contains(&casefold(name)) => CoreError::Integrity(format!("{kind} {name}: {text}")),
        other => other,
    }
}
/// `error` with the row in front of it also where its text names the game's file already: a refusal
/// of the user's picture says what the picture replaces, not what kind of row it is.
pub(crate) fn of_picture(kind: &str, name: &str, error: CoreError) -> CoreError {
    match error {
        CoreError::Integrity(text) => CoreError::Integrity(format!("{kind} {name}: {text}")),
        other => other,
    }
}
/// What a row is called: the game's file it replaces, else the user's file, else its number in the
/// saved list.
pub(crate) fn name(target: &str, source: &str, index: usize) -> String {
    if !target.trim().is_empty() {
        return target.into();
    }
    Path::new(source.trim()).file_name().map_or_else(|| (index + 1).to_string(), |n| n.to_string_lossy().into_owned())
}
/// `name` of a saved replacement.
pub(crate) fn replacement(row: &ResourceReplacement, index: usize) -> String {
    name(row.target.as_deref().unwrap_or_default(), row.source.as_deref().unwrap_or_default(), index)
}
/// The kind, the name and the reason of a refusal `of_row` named; None for any other text.
pub fn split(text: &str) -> Option<(&'static str, &str, &str)> {
    KINDS.into_iter().find_map(|kind| {
        let (name, reason) = text.strip_prefix(kind)?.strip_prefix(' ')?.split_once(": ")?;
        let file = name.rsplit_once('.').is_some_and(|(_, end)| !end.is_empty() && end.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'));
        (file || name.bytes().all(|b| b.is_ascii_digit())).then_some((kind, name, reason))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_names_its_row_once_and_is_read_back() {
        let named = |text: &str| match of_row(SOUND, "sounds/a.vsnd_c", CoreError::Integrity(text.into())) {
            CoreError::Integrity(text) => text,
            other => panic!("{other:?}"),
        };
        assert_eq!(named("It changed."), "Sound sounds/a.vsnd_c: It changed.");
        assert_eq!(split(&named("It changed.")), Some((SOUND, "sounds/a.vsnd_c", "It changed.")));
        for own in ["Not a sound of this hero: Sounds/A.vsnd_c", r"C:\game\citadel\pak01_010.vpk: held (os error 32)"] {
            assert_eq!(named(own), own);
        }
        assert!(matches!(of_row(SOUND, "a", CoreError::Cancelled), CoreError::Cancelled));
        assert!(matches!(of_picture(ICON, "a", CoreError::Cancelled), CoreError::Cancelled));
        assert_eq!([name("a/b.vsnd_c", "C:/x/y.wav", 4), name("", "C:/x/y z.wav", 4), name(" ", "", 4)], ["a/b.vsnd_c", "y z.wav", "5"]);
        assert_eq!(split("Item icon 5: Add a picture."), Some((ITEM_ICON, "5", "Add a picture.")));
        assert_eq!(split("Animation y z.glb: No."), Some((ANIMATION, "y z.glb", "No.")));
        for other in ["Animation clip refused: no reason", "Sound: no name", "Build failed"] {
            assert_eq!(split(other), None);
        }
    }
}
