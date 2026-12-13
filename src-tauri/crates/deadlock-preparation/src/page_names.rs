//! Names of the Prepare model page's tabs and buttons that preparation messages
//! mention, so a message names what is on the page. They must equal the labels in
//! `src/preparation/pageNames.ts` (checked by `tests/page_names.rs`); rename a tab
//! or button in both places. The help steps in `src-tauri/src/troubleshooting.rs`
//! (rule on these messages) spell them out too; its test reads these constants.
/// The step of the app that holds the mesh mapping (step 4 of 6): its name in the sidebar and
/// on its page (`STEP_NAMES.meshMapping` in `pageNames.ts`). Analyze's notes send the user there.
pub const MESH_MAPPING_STEP: &str = "Mesh mapping";
/// The step of the app that prepares the model (step 2 of 6): its name in the sidebar and on
/// its page, and the button on it that prepares (`BUTTON_NAMES.prepareModel` in `pageNames.ts`).
/// One click checks the choices, makes the prepared model and puts it to use.
pub const PREPARE_MODEL: &str = "Prepare model";
/// Fit & review after a preparation, and the earlier-version card: prepares again with the
/// current choices (`BUTTON_NAMES.prepareAgain`). Messages say "click Prepare model again".
pub const PREPARE_MODEL_AGAIN: &str = "Prepare model again";
/// Moving parts tab: the switch that keeps the hair, cloth and tail bones of the model's own
/// rig (`BUTTON_NAMES.keepPhysicsBones`).
pub const KEEP_PHYSICS_BONES: &str = "Keep existing physics bones (rig only)";
pub const MOVING_PARTS_TAB: &str = "Moving parts";
pub const JOINT_MATCHES_TAB: &str = "Joint matches";
pub const GUN_TAB: &str = "Gun";
/// The tab of the shape key choice and the expression's sliders (`TAB_NAMES.shapes`).
pub const SHAPE_KEYS_TAB: &str = "Shape keys";
/// The tab of the fit choices, Feet, Legs and the check results (`TAB_NAMES.review`).
pub const FIT_REVIEW_TAB: &str = "Fit & review";
/// Fit & review: the group of the feet choices (`FIT_NAMES.feet`), and its cards (`FIT_NAMES.feetOnTheFloor`).
pub const FEET_GROUP: &str = "Feet";
pub const FEET_ON_THE_FLOOR: &str = "Feet on the floor";
/// Joint matches tab: suggestions again from the current body roles.
pub const REFRESH_MATCHES: &str = "Refresh suggestions using my roles";
/// Check results: the one-click fix of stale body-following matches (the same refresh).
pub const REFRESH_THE_MATCHES: &str = "Refresh the matches";
/// Moving parts tab and check results: keep only the saved groups that are still detected.
pub const USE_DETECTED_GROUPS: &str = "Use the detected groups";
/// Model file & orientation (open before a check, a top-bar menu after it): inspect the model file again.
pub const LOAD_AND_CHECK: &str = "Load and check only";
