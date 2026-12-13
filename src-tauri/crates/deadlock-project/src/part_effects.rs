//! The saved choice for a hero's ability effects that sit on a hero part
//! (`Customization.part_effects`; Extras → Effects, for example a jetpack's
//! fire): which of them the user keeps as the game has them. Such an effect is
//! hidden by default with a replacement model (`deadlock_components::part_effects`),
//! so only the effects turned on are stored, by their top `.vpcf_c`; an absent
//! choice, and a project saved before it existed, keep every one hidden, unless
//! Mesh mapping keeps the hero's part: then an absent choice shows every one, and
//! a saved choice (an empty one too) is used as saved.
use crate::effect_edit::{effect_path, MAX_EFFECT_EDITS};
use crate::{Error, Result};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartEffects {
    /// The effects (tops, compiled `.vpcf_c` paths, case-blind) turned on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shown: Vec<String>,
}

impl PartEffects {
    pub fn validate(&self) -> Result<()> {
        if self.shown.len() > MAX_EFFECT_EDITS {
            return Err(Error::Validation(format!("Effect edits support at most {MAX_EFFECT_EDITS} effects.")));
        }
        for top in &self.shown {
            effect_path(top, "target")?;
        }
        Ok(())
    }
    /// Whether the effect `top` is turned on (case-blind).
    pub fn is_shown(&self, top: &str) -> bool {
        let key = deadlock_core::text::casefold(top);
        self.shown.iter().any(|s| deadlock_core::text::casefold(s) == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::customization::Customization;

    #[test]
    fn an_old_project_keeps_every_effect_hidden_and_only_the_effects_turned_on_are_stored() {
        let old: Customization = serde_json::from_value(serde_json::json!({"enabled": true})).unwrap();
        assert_eq!(old.part_effects, None);
        assert!(!old.part_effects.clone().unwrap_or_default().is_shown("particles/a/jet.vpcf_c"));
        assert!(!serde_json::to_string(&old).unwrap().contains("part_effects"));
        // Nothing turned on: nothing but the empty object.
        assert_eq!(serde_json::to_value(PartEffects::default()).unwrap(), serde_json::json!({}));
        let on: Customization = serde_json::from_value(serde_json::json!({"part_effects": {"shown": ["Particles/A/Jet.vpcf_c"]}})).unwrap();
        let choice = on.part_effects.clone().unwrap();
        assert!(choice.is_shown("particles/a/jet.vpcf_c"));
        assert!(!choice.is_shown("particles/a/fire.vpcf_c"));
        on.validate().unwrap();
        // Unknown keys, paths that are no effect, and too many are refused.
        assert!(serde_json::from_value::<PartEffects>(serde_json::json!({"hidden": []})).is_err());
        for bad in [vec!["particles/a/jet.vmat_c".to_owned()], vec!["../jet.vpcf_c".to_owned()], vec![String::new()]] {
            assert!(PartEffects { shown: bad.clone() }.validate().is_err(), "{bad:?}");
        }
        assert!(PartEffects { shown: (0..=MAX_EFFECT_EDITS).map(|i| format!("particles/a{i}.vpcf_c")).collect() }.validate().is_err());
        // Cleared with the other hero-bound choices.
        let mut cleared = on.clone();
        cleared.clear_targets();
        assert_eq!(cleared.part_effects, None);
    }
}
