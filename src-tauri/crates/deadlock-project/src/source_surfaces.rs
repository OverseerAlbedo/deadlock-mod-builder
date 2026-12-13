//! Surface values taken from the model's own file, each behind its own switch;
//! all three are ON in this version. Each changes what a preparation or a
//! build writes; with a switch off each prepared material, material file and
//! 3D view is what it was without it.
//!
//! - `plain_metal`: a material imported from an FBX file keeps no plain
//!   Metallic value (Blender's FBX importer makes one from the file's
//!   reflection factor, often 1, and a fully metal material shows only tinted
//!   reflections). The material's preset decides instead, unless a metal
//!   picture is linked. Preparation (`material_textures.py`) and preparing
//!   again (`deadlock-preparation service.rs refreshed_material`).
//! - `two_sided`: a material the model's file draws from both sides (an MMD
//!   material's "Double Sided", a glTF material's `doubleSided`) is marked
//!   `two_sided` at preparation, and the build draws its back faces
//!   (`F_RENDER_BACKFACES`, as the game's own hair materials do), so a single
//!   layer of cloth shows no holes from behind. The 3D views draw both sides.
//! - `color_alpha`: a material whose file uses its colour picture's alpha as
//!   its transparency is marked `color_alpha` at preparation (never one from
//!   an FBX file: Blender's FBX importer joins that alpha whenever the file
//!   names the picture for transparency), and the build
//!   carries that alpha into the material ([`alpha_kind`]): a picture with
//!   hard edges is cut out (`F_ALPHA_TEST`, as the game's own cut-out
//!   materials are), a soft one is see-through (`F_TRANSLUCENT`, as the game's
//!   lace and glass are). The 3D views show it the same way.
//!
//! The switches and the numbers are mirrored in `src/preview/sourceSurfaces.ts`
//! (`SOURCE_SURFACES` and the same names); a test reads that file. The worker
//! is told the switches with every conversion (`blender::Request::Prepare`).
use serde::{Deserialize, Serialize};

/// The switches of the surface values taken from the model's file (see the module).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Switches {
    pub plain_metal: bool,
    pub two_sided: bool,
    pub color_alpha: bool,
}
impl Switches {
    pub const OFF: Self = Self { plain_metal: false, two_sided: false, color_alpha: false };
    pub const ALL: Self = Self { plain_metal: true, two_sided: true, color_alpha: true };
}
/// The switches of the app: all three on.
pub const SWITCHES: Switches = Switches { plain_metal: true, two_sided: true, color_alpha: true };
/// The switches in force: [`SWITCHES`]. A test build turns one off by
/// changing [`SWITCHES`] here and `SOURCE_SURFACES` in
/// `src/preview/sourceSurfaces.ts`; the functions that act on them also take
/// them as an argument (`..._with`), which is how tests reach them.
pub fn switches() -> Switches {
    SWITCHES
}

/// The prepared material's mark of a two-sided source material.
pub const TWO_SIDED: &str = "two_sided";
/// The prepared material's mark of a source material that uses its colour
/// picture's alpha as its transparency.
pub const COLOR_ALPHA: &str = "color_alpha";

/// An alpha at or below this is clear...
pub const CLEAR_ALPHA: u8 = 8;
/// ...and at or above this opaque; between them it is partly see-through.
pub const OPAQUE_ALPHA: u8 = 247;
/// A picture with less than this share of pixels that are not opaque keeps no
/// transparency (soft edges of a few details, padding between its parts).
pub const ALPHA_FLOOR: f64 = 0.01;
/// A picture is see-through (translucent) only when at least this share of
/// its pixels is partly see-through and they outnumber the clear ones.
pub const BLEND_FLOOR: f64 = 0.05;
/// The alpha below which a cut-out material is not drawn (0 to 1).
pub const ALPHA_TEST_REFERENCE: f64 = 0.5;

/// How a colour picture's alpha is carried into the material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlphaKind {
    /// Hard edges: cut out where the alpha is below [`ALPHA_TEST_REFERENCE`].
    Test,
    /// Soft: drawn see-through by its alpha.
    Blend,
}
/// The kind of transparency a picture's alpha values give (none when the
/// picture is opaque or nearly: [`ALPHA_FLOOR`]).
pub fn alpha_kind(alpha: impl IntoIterator<Item = u8>) -> Option<AlphaKind> {
    let (mut all, mut clear, mut partial) = (0usize, 0usize, 0usize);
    for a in alpha {
        all += 1;
        if a <= CLEAR_ALPHA {
            clear += 1;
        } else if a < OPAQUE_ALPHA {
            partial += 1;
        }
    }
    if all == 0 || ((clear + partial) as f64) < ALPHA_FLOOR * all as f64 {
        return None;
    }
    Some(if partial as f64 >= BLEND_FLOOR * all as f64 && partial > clear { AlphaKind::Blend } else { AlphaKind::Test })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of 10,000 pixels with this many clear and partly see-through ones.
    fn picture(clear: usize, partial: usize) -> Vec<u8> {
        let mut out = vec![255u8; 10_000];
        out[..clear].fill(0);
        out[clear..clear + partial].fill(128);
        out
    }

    #[test]
    fn every_surface_switch_is_on_in_this_version() {
        assert_eq!(SWITCHES, Switches { plain_metal: true, two_sided: true, color_alpha: true });
        assert_eq!(switches(), SWITCHES);
    }

    /// The 3D views follow the same switches and numbers; this test says when one was forgotten.
    #[test]
    fn the_views_have_the_same_switches_and_numbers() {
        let page = include_str!("../../../../src/preview/sourceSurfaces.ts");
        let has = |line: String| assert!(page.lines().any(|l| l.trim() == line), "sourceSurfaces.ts lacks: {line}");
        has(format!(
            "export const SOURCE_SURFACES: SourceSurfaceSwitches = {{ plain_metal: {}, two_sided: {}, color_alpha: {} }};",
            SWITCHES.plain_metal, SWITCHES.two_sided, SWITCHES.color_alpha
        ));
        has(format!("export const CLEAR_ALPHA = {CLEAR_ALPHA};"));
        has(format!("export const OPAQUE_ALPHA = {OPAQUE_ALPHA};"));
        has(format!("export const ALPHA_FLOOR = {ALPHA_FLOOR};"));
        has(format!("export const BLEND_FLOOR = {BLEND_FLOOR};"));
        has(format!("export const ALPHA_TEST_REFERENCE = {ALPHA_TEST_REFERENCE};"));
    }

    #[test]
    fn hard_edges_are_cut_out_soft_ones_see_through_and_a_trace_is_opaque() {
        // An opaque picture, and one with soft edges on less than one percent of it.
        assert_eq!(alpha_kind(picture(0, 0)), None);
        assert_eq!(alpha_kind(picture(0, 66)), None);
        assert_eq!(alpha_kind(Vec::new()), None);
        // Mostly clear with soft edges (a cheek, an overlay): cut out.
        assert_eq!(alpha_kind(picture(8_703, 1_297)), Some(AlphaKind::Test));
        assert_eq!(alpha_kind(picture(9_244, 88)), Some(AlphaKind::Test));
        // Mostly partly see-through (a veil, a shade): see-through.
        assert_eq!(alpha_kind(picture(558, 8_977)), Some(AlphaKind::Blend));
        assert_eq!(alpha_kind(picture(142, 9_858)), Some(AlphaKind::Blend));
        // Soft edges on a few percent only stay cut out.
        assert_eq!(alpha_kind(picture(0, 300)), Some(AlphaKind::Test));
        // The limits.
        assert_eq!(alpha_kind(picture(0, 100)), Some(AlphaKind::Test));
        assert_eq!(alpha_kind(picture(0, 99)), None);
        assert_eq!(alpha_kind(picture(0, 500)), Some(AlphaKind::Blend));
        assert_eq!(alpha_kind(picture(500, 500)), Some(AlphaKind::Test));
        // Clear, partly see-through twice, opaque.
        assert_eq!(alpha_kind([CLEAR_ALPHA, CLEAR_ALPHA + 1, OPAQUE_ALPHA - 1, OPAQUE_ALPHA]), Some(AlphaKind::Blend));
        assert_eq!(alpha_kind([CLEAR_ALPHA, CLEAR_ALPHA, OPAQUE_ALPHA - 1, OPAQUE_ALPHA]), Some(AlphaKind::Test));
    }
}
