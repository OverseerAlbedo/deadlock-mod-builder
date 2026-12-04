//! A project prepared before Shorten the shins became the default Feet on the
//! floor way (with the legs on the hero's joints) keeps its prepared model until
//! it is prepared again. `earlier` tells such a project apart, so a page can mark
//! it "prepared with the earlier leg way" and offer to prepare it again. The same
//! mark names the moving parts a new preparation would hang from another bone
//! (`service::moving_parts_prepared_earlier`).
use crate::{invalid, Result};
use deadlock_project::Project;
use serde::Serialize;
use std::path::Path;

/// The Feet on the floor way the prepared model was made with, and the way a new
/// preparation would use now (the same way twice when only moving parts
/// changed), and the moving parts a new preparation would hang from another bone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EarlierLegWay {
    pub prepared: String,
    pub now: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub moving_parts: Vec<String>,
}

/// The mark from the Feet on the floor ways (prepared, now; `None` when the
/// way is not checked) and the moving parts prepared earlier: `Some` when the
/// ways differ or a moving part is named.
pub fn mark(way: Option<(String, String)>, moving_parts: Vec<String>) -> Option<EarlierLegWay> {
    match way {
        Some((prepared, now)) if prepared != now => Some(EarlierLegWay { prepared, now, moving_parts }),
        _ if moving_parts.is_empty() => None,
        Some((prepared, _)) => Some(EarlierLegWay { now: prepared.clone(), prepared, moving_parts }),
        None => Some(EarlierLegWay { prepared: String::new(), now: String::new(), moving_parts }),
    }
}

/// `Some` when the project's prepared model was made with another Feet on the
/// floor way than a new preparation would use, while the project's own choice is
/// the same as when it was prepared (no way stored then and now): only the
/// default moved. A way the project stores, or a choice changed since preparing
/// that moves the default (Proportions or Leg joints: the "Model fitting
/// changed" check), is never marked. A receipt from before the
/// floor record lined up the ankles. `None` without a prepared model. Moving
/// parts prepared earlier are marked whatever the leg way (`mark`).
pub fn earlier(project: &Project) -> Result<Option<EarlierLegWay>> {
    if project.preparation_report.is_empty() {
        return Ok(None);
    }
    let raw = std::fs::read(Path::new(&project.preparation_report))
        .map_err(|e| invalid(format!("The preparation receipt could not be read: {e}")))?;
    let receipt: serde_json::Value = serde_json::from_slice(&raw)
        .map_err(|e| invalid(format!("The preparation receipt could not be read: {e}")))?;
    let moving_parts = crate::service::moving_parts_prepared_earlier(project);
    let stored_then = receipt.get("options").and_then(|o| o.get("fit_floor"));
    let stored_now = project.preparation_options.values.get("fit_floor");
    if stored_then.is_some() || stored_now.is_some() {
        return Ok(mark(None, moving_parts));
    }
    let prepared = receipt
        .get("rest_alignment")
        .and_then(|r| r.get("floor"))
        .and_then(|f| f.get("mode"))
        .and_then(|m| m.as_str())
        .unwrap_or(crate::fitting::FLOOR_MODES[0]);
    let own_ankles = crate::service::own_ankles_default(project, false);
    let now = crate::fitting::floor_in_use(&project.preparation_options, own_ankles)?;
    // Like with like: the default of the receipt's own choices (Proportions, Leg
    // joints) must be the default of today's. When a choice changed since
    // preparing moved it, the change is the user's, not the version's.
    let options_then: deadlock_project::PreparationOptions = receipt
        .get("options")
        .and_then(|o| serde_json::from_value(o.clone()).ok())
        .unwrap_or_default();
    if crate::fitting::default_floor(&options_then, own_ankles) != now {
        return Ok(mark(None, moving_parts));
    }
    // Without the model's own ankles today (a model without a skeleton, a tested
    // cloth setup switched on since) the default is the ankles whatever the
    // version: a model prepared another way was prepared with them possible.
    if !own_ankles && prepared != now {
        return Ok(mark(None, moving_parts));
    }
    Ok(mark(Some((prepared.to_string(), now.to_string())), moving_parts))
}
