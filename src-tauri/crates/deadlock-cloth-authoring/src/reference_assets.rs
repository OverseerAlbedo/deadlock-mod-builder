//! The reviewed data behind the two reference presets (Tuned Haze conversion and
//! Reference hair and cloth): the 38 accepted groups and the two proxies. It is optional data
//! (see `build.rs`), compiled in only when the files were present at build
//! time. Without them every preset answers with [`NOT_INCLUDED`] and
//! Automatic authors the movement as for any other model.

/// Whether this build carries the reference presets.
pub const AVAILABLE: bool = cfg!(reference_assets);
/// The error for a reference preset in a build without the data.
pub const NOT_INCLUDED: &str =
    "The reference presets are not included in this build. Choose Automatic for the movement.";

/// `tangtang-r2-groups.json`: the accepted groups with their fit ranges.
#[cfg(reference_assets)]
pub const GROUPS: Option<&str> =
    Some(include_str!(concat!(env!("DMB_REFERENCE_ASSETS"), "/tangtang-r2-groups.json")));
#[cfg(not(reference_assets))]
pub const GROUPS: Option<&str> = None;

/// `tangtang-r2-proxy.dmx`: the Tuned Haze conversion's proxy (`TUNED_HAZE_PROXY_SHA256`).
#[cfg(reference_assets)]
pub const R2_PROXY: Option<&[u8]> =
    Some(include_bytes!(concat!(env!("DMB_REFERENCE_ASSETS"), "/tangtang-r2-proxy.dmx")));
#[cfg(not(reference_assets))]
pub const R2_PROXY: Option<&[u8]> = None;

/// `tangtang-hinged-streamers-proxy.dmx`: the reference hair, cloth and
/// hinged streamers (`REFERENCE_PROXY_SHA256`).
#[cfg(reference_assets)]
pub const REFERENCE_PROXY: Option<&[u8]> = Some(include_bytes!(concat!(
    env!("DMB_REFERENCE_ASSETS"),
    "/tangtang-hinged-streamers-proxy.dmx"
)));
#[cfg(not(reference_assets))]
pub const REFERENCE_PROXY: Option<&[u8]> = None;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_data_is_all_there_or_all_absent() {
        assert_eq!(GROUPS.is_some(), AVAILABLE);
        assert_eq!(R2_PROXY.is_some(), AVAILABLE);
        assert_eq!(REFERENCE_PROXY.is_some(), AVAILABLE);
        if let Some(groups) = GROUPS {
            let saved: serde_json::Value = serde_json::from_str(groups).unwrap();
            assert_eq!(saved["groups"].as_array().unwrap().len(), 38);
        }
    }
}
