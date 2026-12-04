//! The saved choice for a hero's reload prop (`Customization.reload_door`; the
//! little door a hero shows at a reload): ONE three-way choice, stored once.
//! Extras → Objects shows and writes it, and Mesh mapping's door line writes the
//! same field. The build derives the prop's render nodes from it
//! (`deadlock_components::reload_doors`). Absent means left out, so a project
//! saved before the choice existed opens with the prop left out.
use crate::ability_objects::{ObjectFit, SOURCE_SUFFIXES};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};

/// The longest source path.
pub const MAX_PATH: usize = 1024;

/// What shows where the hero's reload prop was.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReloadDoorShow {
    /// Nothing: no prop and none of the effect drawn around it.
    #[default]
    LeftOut,
    /// The game's own prop, whole, with its effect.
    GameDoor,
    /// The user's own object in the prop's place (its file in `source`).
    Own,
}

fn is_default_fit(fit: &ObjectFit) -> bool {
    *fit == ObjectFit::default()
}

/// The saved choice.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReloadDoor {
    #[serde(default)]
    pub show: ReloadDoorShow,
    /// The user's file (`.blend`, `.fbx`, `.glb`, `.gltf`); kept when another
    /// choice is picked, so choosing the own object again needs no new file.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// How the user's object is fitted into the prop's place (absent: the prop's own size).
    #[serde(default, skip_serializing_if = "is_default_fit")]
    pub fit: ObjectFit,
}

impl ReloadDoor {
    pub fn validate(&self) -> Result<()> {
        if self.source.len() > MAX_PATH || self.source.contains('\0') {
            return Err(Error::Validation("Invalid reload door object path.".into()));
        }
        if !self.source.is_empty() {
            let suffix = std::path::Path::new(&self.source).extension().and_then(|s| s.to_str()).unwrap_or_default().to_ascii_lowercase();
            if !SOURCE_SUFFIXES.contains(&suffix.as_str()) {
                return Err(Error::Validation("An object for the reload door comes from a Blender, FBX, GLB or glTF file.".into()));
            }
        }
        self.fit.validate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::customization::Customization;

    #[test]
    fn an_old_project_opens_with_the_prop_left_out_and_the_choice_is_stored_once() {
        let old: Customization = serde_json::from_value(serde_json::json!({"enabled": true})).unwrap();
        assert_eq!(old.reload_door.clone().unwrap_or_default().show, ReloadDoorShow::LeftOut);
        assert!(!serde_json::to_string(&old).unwrap().contains("reload_door"));
        let game: ReloadDoor = serde_json::from_value(serde_json::json!({"show": "game_door"})).unwrap();
        assert_eq!(game.show, ReloadDoorShow::GameDoor);
        assert_eq!(serde_json::to_value(&game).unwrap(), serde_json::json!({"show": "game_door"}));
        let own: ReloadDoor = serde_json::from_value(serde_json::json!({"show": "own", "source": "D:/files/sign.glb", "fit": {"scale": 1.5}})).unwrap();
        assert_eq!(own.show, ReloadDoorShow::Own);
        own.validate().unwrap();
        assert!(serde_json::from_value::<ReloadDoor>(serde_json::json!({"show": "both"})).is_err());
        assert!(serde_json::from_value::<ReloadDoor>(serde_json::json!({"show": "own", "extra": 1})).is_err());
        assert!(ReloadDoor { source: "D:/files/sign.pmx".into(), ..Default::default() }.validate().is_err());
        assert!(ReloadDoor { fit: ObjectFit { scale: 100., ..Default::default() }, ..Default::default() }.validate().is_err());
    }
}
